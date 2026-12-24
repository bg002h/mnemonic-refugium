//! Public snapshots through the same template, row and writer structure as create.

use super::issues::{Location as At, Problems, input, known, pending};
use crate::api::plan::*;
use crate::{
    Error, Network,
    app::create,
    describe,
    eval::{EpochAxis, Evaluator, Lead, Tip},
    guard, rows,
    template::{self, Keys},
    tree::AbsKind,
    walk::{Walk, unit_walk},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub(super) struct Template {
    pub walk: Walk,
    /// How the card turned a later refuge's leaves, when it did.
    pub turn: Option<create::shapes::Turn>,
    pub local_to_stored: Vec<u8>,
    pub catalogue: bool,
}

pub(super) struct Shape {
    pub template: Template,
    pub rows: Vec<crate::eval::Row>,
    pub axis: EpochAxis,
    pub evaluator: Evaluator,
    pub spending: Option<Vec<(crate::paths::Path, crate::paths::Quorum)>>,
}

pub(super) struct Normalized {
    pub analysis: PlanAnalysis,
    pub shapes: Vec<Option<Shape>>,
    pub templates: Vec<PlanFact<Template>>,
}

fn unique_ids(ids: impl IntoIterator<Item = PlanId>, field: &'static str) -> Problems {
    let mut seen = BTreeSet::new();
    let mut issues = Problems::default();
    for (i, id) in ids.into_iter().enumerate() {
        if !seen.insert(id) {
            issues.invalid(
                At::field(field).at(i),
                PlanIssueCode::DuplicateId,
                "duplicate identity in this list",
            );
        }
    }
    issues
}

fn refuge_location(req: &PlanRequest, i: usize, field: &'static str) -> At {
    let id = req.refuges[i].id;
    At::field(field)
        .at(i)
        .in_refuge((req.refuges.iter().filter(|r| r.id == id).count() == 1).then_some(id))
}

fn declaration_counts(req: &PlanRequest) -> PlanCounts {
    let mut refuge_issues = unique_ids(req.refuges.iter().map(|r| r.id), "refuges.id");
    let mut names = BTreeSet::new();
    for (i, r) in req.refuges.iter().enumerate() {
        let at = refuge_location(req, i, "refuges.name");
        if let Some(Some(name)) = input(&r.name, at, &mut refuge_issues) {
            validate_refuge_name(name, at, &mut refuge_issues);
            if !names.insert(name) {
                refuge_issues.invalid(at, PlanIssueCode::DuplicateName, "duplicate refuge name");
            }
        }
    }
    let mut people_issues = Problems::default();
    let people = input(&req.people, At::field("people"), &mut people_issues).map(|people| {
        people_issues.add(&unique_ids(people.iter().map(|p| p.id), "people.id"));
        let mut names = BTreeSet::new();
        for (i, p) in people.iter().enumerate() {
            let at = At::field("people.name").at(i);
            if p.name.is_empty()
                || p.name
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, ',' | ':' | '#' | '='))
            {
                people_issues.invalid(at, PlanIssueCode::InvalidPeople, "invalid role name");
            }
            if !names.insert(&p.name) {
                people_issues.invalid(at, PlanIssueCode::DuplicateName, "duplicate person name");
            }
        }
        people.len()
    });
    let mut group_issues = Problems::default();
    let groups = input(&req.groups, At::field("groups"), &mut group_issues).map(|groups| {
        group_issues.add(&unique_ids(groups.iter().map(|g| g.id), "groups.id"));
        groups.len()
    });
    PlanCounts {
        refuges: refuge_issues.fact(Some(req.refuges.len()), At::field("refuges")),
        people: people_issues.fact(people, At::field("people")),
        groups: group_issues.fact(groups, At::field("groups")),
        paths: pending(Problems::default(), At::field("refuges")),
    }
}

fn validate_refuge_name(name: &str, at: At, problems: &mut Problems) {
    if name.is_empty()
        || name.chars().count() > 40
        || name.chars().any(char::is_control)
        || name.starts_with(' ')
        || name.ends_with(' ')
    {
        problems.invalid(
            at,
            PlanIssueCode::InvalidTemplate,
            "refuge names require 1..40 characters, no controls or leading/trailing ASCII space",
        );
    }
}

fn template_text(t: &PlanTemplate) -> &str {
    match t {
        PlanTemplate::Custom(text) => &text.text,
        PlanTemplate::Catalogue(c) => {
            use PlanCatalogue::*;
            let i = match c {
                OwnerHeir => 0,
                OwnerHeirTr => 1,
                TwoOfThreeHeir => 2,
                TwoOfThreeHeirTr => 3,
                ThreeOfFiveTwoHeirs => 4,
                ThreeOfFiveTwoHeirsTr => 5,
            };
            create::TEMPLATE_PRESETS[i].1
        }
    }
}

#[derive(Default, Clone)]
struct SourceIssues {
    template: Problems,
    rows: Problems,
}

fn sources(req: &PlanRequest) -> Vec<SourceIssues> {
    let mut seen = BTreeMap::<PlanId, &str>::new();
    let mut out = vec![SourceIssues::default(); req.refuges.len()];
    for (i, r) in req.refuges.iter().enumerate() {
        let mut texts = Vec::new();
        if let PlanInput::Declared(PlanTemplate::Custom(t)) = &r.template {
            texts.push((t, "refuges.template", PlanIssueCode::InvalidTemplate, true));
        }
        if let PlanInput::Declared(PlanSlots::Rows(t)) = &r.slots {
            texts.push((t, "refuges.slots", PlanIssueCode::InvalidRows, false));
        }
        for (t, field, code, is_template) in texts {
            match seen.get(&t.id) {
                Some(old) if *old != t.text => {
                    let problems = if is_template {
                        &mut out[i].template
                    } else {
                        &mut out[i].rows
                    };
                    problems.invalid(
                        refuge_location(req, i, field).text(t.id, None),
                        code,
                        "source identity reused with different content",
                    );
                }
                Some(_) => {}
                None => {
                    seen.insert(t.id, &t.text);
                }
            }
        }
    }
    out
}

fn templates(req: &PlanRequest, network: Network) -> (Vec<PlanFact<Template>>, BTreeMap<u32, u8>) {
    let mut first = BTreeMap::new();
    let mut out = Vec::new();
    let id_issues = unique_ids(req.refuges.iter().map(|r| r.id), "refuges.id");
    let source_issues = sources(req);
    let mut preceding = Problems::default();
    for (i, r) in req.refuges.iter().enumerate() {
        let mut issues = id_issues.clone();
        issues.add(&source_issues[i].template);
        let at0 = refuge_location(req, i, "refuges.template");
        let t = input(&r.template, at0, &mut issues);
        let parsed = t.and_then(|t| {
            let at = match t {
                PlanTemplate::Custom(text) => at0.text(text.id, Some(1)),
                _ => at0,
            };
            let raw = template_text(t);
            let typed = if i == 0 {
                raw.to_owned()
            } else {
                create::shapes::later_typed_text(raw, &first)
            };
            let text = if i == 0 {
                typed.clone()
            } else {
                create::shapes::canonical_order(&typed)
            };
            match template::parse_template(&text, Keys::Synthetic, network) {
                Err(e) => {
                    issues.invalid(at, PlanIssueCode::InvalidTemplate, e.to_string());
                    None
                }
                Ok(parsed) => {
                    if i == 0 {
                        first = parsed.typed_to_stored.clone();
                    }
                    match unit_walk(&parsed.descriptor) {
                        Err(e) => {
                            issues.invalid(at, PlanIssueCode::InvalidTemplate, e.to_string());
                            None
                        }
                        Ok(walk) => {
                            if crate::eval::bare_sh_refused(&parsed.descriptor.tree) {
                                issues.invalid(
                                    at,
                                    PlanIssueCode::InvalidTemplate,
                                    Error::BareShTemplate { upgrade: false }.to_string(),
                                );
                            }
                            let analysis = crate::eval::member_analysis(&parsed.descriptor.tree);
                            for message in [
                                analysis.type_error,
                                analysis.size_error,
                                analysis.sanity_error,
                            ]
                            .into_iter()
                            .flatten()
                            {
                                issues.invalid(at, PlanIssueCode::InvalidTemplate, message);
                            }
                            if guard::sorted_fragment_misplaced(&parsed.descriptor.tree) {
                                issues.invalid(
                                    at,
                                    PlanIssueCode::InvalidTemplate,
                                    "misplaced sorted fragment",
                                );
                            }
                            let mut map = vec![0; parsed.typed_to_stored.len()];
                            for (&typed, &local) in &parsed.typed_to_stored {
                                map[usize::from(local)] = if i == 0 { local } else { typed as u8 };
                            }
                            let turn = if i == 0 {
                                None
                            } else {
                                match create::shapes::Turn::of(&typed, network) {
                                    Ok(turn) => turn,
                                    Err(e) => {
                                        issues.invalid(
                                            at,
                                            PlanIssueCode::InvalidTemplate,
                                            e.message,
                                        );
                                        None
                                    }
                                }
                            };
                            Some(Template {
                                walk,
                                turn,
                                local_to_stored: map,
                                catalogue: matches!(t, PlanTemplate::Catalogue(_)),
                            })
                        }
                    }
                }
            }
        });
        issues.add(&preceding);
        let fact = issues.fact(parsed, at0);
        preceding.add_fact(&fact);
        out.push(fact);
    }
    let used = out
        .iter()
        .filter_map(known)
        .flat_map(|t| t.local_to_stored.iter().copied())
        .collect::<Vec<_>>();
    let map = create::shapes::extend_first_numbering(&first, &used);
    (out, map)
}

fn mappings(
    req: &PlanRequest,
    templates: &[PlanFact<Template>],
    numbering: &BTreeMap<u32, u8>,
    context: &PlanFact<PlanContext>,
) -> PlanFact<Vec<PlanMapping>> {
    let mut issues = Problems::from_fact(context);
    for t in templates {
        issues.add_fact(t);
    }
    let at = At::field("seats");
    let seats = input(&req.seats, at, &mut issues);
    let mut result = Vec::new();
    if let Some(seats) = seats {
        issues.add(&unique_ids(seats.iter().map(|s| s.id), "seats.id"));
        let mut typed = BTreeSet::new();
        for (i, s) in seats.iter().enumerate() {
            if s.typed >= 32 || !typed.insert(s.typed) {
                issues.invalid(
                    At::field("seats.typed").at(i),
                    PlanIssueCode::InvalidMapping,
                    "typed seat must be unique and below32",
                );
            }
        }
        if templates.iter().all(|t| known(t).is_some()) {
            let used: BTreeSet<u8> = templates
                .iter()
                .filter_map(known)
                .flat_map(|t| t.local_to_stored.iter().copied())
                .collect();
            let expected: BTreeSet<u8> = (0..used.len())
                .filter_map(|x| u8::try_from(x).ok())
                .collect();
            let mapped: BTreeSet<u8> = numbering.values().copied().collect();
            if used.len() > 32
                || used != expected
                || mapped != used
                || numbering.len() != mapped.len()
                || seats.len() != used.len()
            {
                issues.invalid(
                    at,
                    PlanIssueCode::InvalidMapping,
                    "seat mapping has gaps, collisions, or an unreferenced/missing declaration",
                );
            }
            for (i, s) in seats.iter().enumerate() {
                match numbering.get(&u32::from(s.typed)) {
                    Some(&stored) if used.contains(&stored) => result.push(PlanMapping {
                        id: s.id,
                        typed: s.typed,
                        stored,
                    }),
                    _ => issues.invalid(
                        At::field("seats.typed").at(i),
                        PlanIssueCode::InvalidMapping,
                        "typed seat is not referenced by this plan",
                    ),
                }
            }
            result.sort_by_key(|m| m.stored);
        }
    }
    if req.refuges.is_empty() {
        issues.missing(At::field("refuges"));
    }
    issues.fact(Some(result), at)
}

fn error_slot(e: &Error) -> Option<usize> {
    match e {
        Error::RowWidth { slot, .. }
        | Error::OpRefused { slot, .. }
        | Error::AllKeepRow { slot }
        | Error::Epoch0Invalid { slot, .. }
        | Error::RowCheck { slot, .. }
        | Error::RowScriptSize { slot, .. }
        | Error::RowScriptSizeP2sh { slot, .. }
        | Error::WrittenFormInvalid { slot, .. }
        | Error::WrittenFormInvalidSlot { slot, .. }
        | Error::RowCreatesMix { slot, .. }
        | Error::DuplicateRow { slot, .. }
        | Error::SlotEndsBeforeReceivable { slot, .. }
        | Error::NoSpendingPath { slot }
        | Error::InvalidMember { slot, .. } => Some(*slot),
        _ => None,
    }
}

fn row_error(issues: &mut Problems, at: At, e: Error, lines: &[usize]) {
    let line = error_slot(&e)
        .and_then(|s| s.checked_sub(1))
        .and_then(|i| lines.get(i))
        .copied();
    let at = At { line, ..at };
    match e {
        Error::DeltaZero(_)
        | Error::DeltaMissing(_)
        | Error::AnchorWithoutDelta(_)
        | Error::AnchorBesideTemplateAfter(_)
        | Error::DeltaWithoutAnchor(_) => issues.invalid(
            At {
                field: "refuges.axis",
                ..at
            },
            PlanIssueCode::InvalidAxis,
            e.to_string(),
        ),
        Error::TooManyPaths(_) => {
            issues.unavailable(at, PlanIssueCode::CollapsedPathLimit, e.to_string())
        }
        _ => issues.invalid(at, PlanIssueCode::InvalidRows, e.to_string()),
    }
}

pub(super) fn normalize(req: &PlanRequest, network: Network) -> Normalized {
    let counts = declaration_counts(req);
    let mut context_issues = Problems::default();
    let context_value = input(&req.context, At::field("context"), &mut context_issues).copied();
    if context_value.is_some_and(|c| c != PlanContext::FirstCard) {
        context_issues.unavailable(
            At::field("context"),
            PlanIssueCode::UnsupportedContext,
            "only a prospective first card is supported",
        );
    }
    let context = context_issues.fact(context_value, At::field("context"));
    let mut policy_issues = Problems::default();
    let policy = input(&req.policy, At::field("policy"), &mut policy_issues);
    if let Some(policy) = policy {
        if policy.room.is_some_and(|v| v > 255) {
            policy_issues.invalid(
                At::field("policy.room"),
                PlanIssueCode::InvalidPolicy,
                "room plus shape slots must not exceed256",
            );
        }
        if policy.horizon.is_some_and(|v| !(11..=63).contains(&v)) {
            policy_issues.invalid(
                At::field("policy.horizon"),
                PlanIssueCode::InvalidPolicy,
                "explicit horizon is11..63; omit for the10-year default",
            );
        }
    }
    let mut tip_issues = Problems::default();
    let tip_value = input(&req.tip, At::field("tip"), &mut tip_issues);
    let mut notes = Vec::new();
    if let Some(t) = tip_value {
        match crate::tip::check_tip(
            network,
            Tip {
                height: i64::from(t.height),
                time: i64::from(t.median_time),
            },
            crate::tip::TipMode::Refuse,
        ) {
            Err(e) => {
                tip_issues.invalid(At::field("tip"), PlanIssueCode::InvalidTip, e.to_string())
            }
            Ok(v) => {
                if let Some(p) = policy {
                    match v.apply(p.accept_tip) {
                        Ok(lines) => notes = lines,
                        Err(e) => tip_issues.invalid(
                            At::field("tip"),
                            PlanIssueCode::InvalidTip,
                            e.to_string(),
                        ),
                    }
                }
            }
        }
    }
    if policy.is_none() {
        tip_issues.missing(At::field("policy"));
    }
    let tip = tip_issues.fact(tip_value.cloned(), At::field("tip"));
    let (template_facts, numbering) = templates(req, network);
    let mappings = mappings(req, &template_facts, &numbering, &context);
    let text_issues = sources(req);
    let mut shape_values = Vec::new();
    let mut normalized_facts = Vec::new();
    let mut structure_problems = Vec::new();
    let mut prefix_issues = Problems::default();
    let mut base = 0u16;
    for (i, r) in req.refuges.iter().enumerate() {
        let loc = |field| refuge_location(req, i, field);
        let mut issues = Problems::from_fact(&template_facts[i]);
        issues.add(&text_issues[i].rows);
        let slots = input(&r.slots, loc("refuges.slots"), &mut issues);
        let axis_input = input(&r.axis, loc("refuges.axis"), &mut issues);
        let template = known(&template_facts[i]);
        let row_at = match slots {
            Some(PlanSlots::Rows(text)) => loc("refuges.slots").text(text.id, None),
            _ => loc("refuges.slots"),
        };
        let mut lines = Vec::new();
        let mut parsed_rows = slots.and_then(|slots| match slots {
            PlanSlots::None => Some(Vec::new()),
            PlanSlots::Classic => template.map(|t| rows::Preset::Classic.rows(&t.walk.units)),
            PlanSlots::Rows(text) => {
                match create::parse_rows_text(&text.text, template.map(|t| t.walk.units.len())) {
                    Ok((rows, source_lines)) => {
                        lines = source_lines;
                        Some(rows)
                    }
                    Err(e) => {
                        issues.invalid(
                            At {
                                line: Some(e.line),
                                ..row_at
                            },
                            PlanIssueCode::InvalidRows,
                            e.message,
                        );
                        None
                    }
                }
            }
        });
        if let Some(rows) = &parsed_rows {
            for (n, row) in rows.iter().enumerate() {
                for op in &row.0 {
                    if let Err(e) = crate::eval::check_op_argument(*op) {
                        issues.invalid(
                            At {
                                line: lines.get(n).copied(),
                                ..row_at
                            },
                            PlanIssueCode::InvalidRows,
                            e,
                        );
                    }
                }
            }
        }
        // A rows text is written in the units of the template as typed.
        if let (Some(PlanSlots::Rows(_)), Some(turn)) =
            (slots, template.and_then(|t| t.turn.as_ref()))
        {
            parsed_rows = parsed_rows.and_then(|rows| {
                turn.stored_rows(rows)
                    .map_err(|e| row_error(&mut issues, row_at, e, &lines))
                    .ok()
            });
        }
        if let (Some(rows), Some(t)) = (&parsed_rows, template) {
            if let Err(e) = rows::canonical_table(&t.walk.units, rows.clone()) {
                row_error(&mut issues, row_at, e, &lines);
            }
        }
        if let Some(a) = axis_input {
            if a.delta_blocks == Some(0) || a.delta_seconds == Some(0) {
                issues.invalid(
                    loc("refuges.axis"),
                    PlanIssueCode::InvalidAxis,
                    "delta must be nonzero",
                );
            }
            if a.anchor_height
                .is_some_and(|h| !(1..500_000_000).contains(&h))
                || a.anchor_time
                    .is_some_and(|t| !(500_000_000..=2_147_483_647).contains(&t))
            {
                issues.invalid(
                    loc("refuges.axis"),
                    PlanIssueCode::InvalidAxis,
                    "anchor is outside its height/time range",
                );
            }
        }
        let mut computed = None;
        if let (Some(t), Some(a)) = (template, axis_input) {
            let axis = EpochAxis {
                delta_height: a
                    .delta_blocks
                    .or(t.catalogue.then_some(guard::SUGGESTED_DELTA_BLOCKS)),
                delta_time: a.delta_seconds,
                anchor_height: a.anchor_height,
                anchor_time: a.anchor_time,
            };
            if let Err(e) = create::axis_presence(&t.walk, &axis) {
                issues.invalid(loc("refuges.axis"), PlanIssueCode::InvalidAxis, e.message);
            }
            if let Some(rows) = parsed_rows {
                match rows::writer_structure(&t.walk, axis, rows) {
                    Err(e) => row_error(&mut issues, row_at, e, &lines),
                    Ok((table, count)) => match rows::resolve(&table, count, &t.walk.units) {
                        Err(e) => row_error(&mut issues, row_at, e, &lines),
                        Ok(rows) => {
                            for (kind, given) in [
                                (AbsKind::Height, axis.delta_height.is_some()),
                                (AbsKind::Time, axis.delta_time.is_some()),
                            ] {
                                if given
                                    && !a.epochs
                                    && !create::kind_used(&t.walk, axis, &rows, kind)
                                {
                                    issues.invalid(
                                        loc("refuges.axis"),
                                        PlanIssueCode::InvalidAxis,
                                        "unused delta requires epochs",
                                    );
                                }
                            }
                            computed = Some((t.clone(), axis, rows, count, lines));
                        }
                    },
                }
            }
        }
        let own = input(&r.own_wallet, loc("refuges.own_wallet"), &mut issues);
        let mut own_rows = own.cloned().unwrap_or_default();
        own_rows.sort_unstable();
        own_rows.dedup();
        if let (Some((_, _, _, count, _)), Some(own)) = (&computed, own) {
            if let Err(e) = create::policy::own_wallet(own, *count) {
                issues.invalid(
                    loc("refuges.own_wallet"),
                    PlanIssueCode::InvalidRows,
                    e.message,
                );
            }
        }
        let structure = issues.clone();
        structure_problems.push(structure.clone());
        issues.add(&prefix_issues);
        let name = input(&r.name, loc("refuges.name"), &mut issues);
        if let Some(Some(name)) = name {
            validate_refuge_name(name, loc("refuges.name"), &mut issues);
            if req.refuges[..i]
                .iter()
                .any(|other| matches!(&other.name,PlanInput::Declared(Some(old)) if old==name))
            {
                issues.invalid(
                    loc("refuges.name"),
                    PlanIssueCode::DuplicateName,
                    "duplicate refuge name",
                );
            }
        }
        issues.add_fact(&context);
        let normalized = computed.as_ref().and_then(|(t, axis, rows, count, _)| {
            Some(PlanNormalizedRefuge {
                id: r.id,
                shape: i,
                name: name?.clone(),
                template: describe::template_text(&t.walk),
                local_to_stored: t.local_to_stored.clone(),
                slot_base: base,
                slot_count: *count,
                rows: rows.iter().map(ToString::to_string).collect(),
                delta_blocks: PlanValue {
                    value: axis.delta_height,
                    source: if axis_input?.delta_blocks.is_none() && t.catalogue {
                        PlanValueSource::CatalogueDefault
                    } else {
                        PlanValueSource::Explicit
                    },
                },
                delta_seconds: axis.delta_time,
                anchor_height: axis.anchor_height,
                anchor_time: axis.anchor_time,
                epochs: axis_input?.epochs,
                own_wallet: own_rows,
            })
        });
        normalized_facts.push(issues.fact(normalized, loc("refuges")));
        if let Some((_, _, _, count, _)) = &computed {
            match base.checked_add(u16::from(*count)) {
                Some(next) => base = next,
                None => prefix_issues.invalid(
                    loc("refuges.slots"),
                    PlanIssueCode::InvalidPolicy,
                    "aggregate slot count overflows layout",
                ),
            }
        }
        prefix_issues.add(&structure);
        shape_values.push(computed);
    }
    let mut layout_issues = Problems::from_fact(&context);
    layout_issues.add(&policy_issues);
    for p in &structure_problems {
        layout_issues.add(p);
    }
    if req.refuges.is_empty() {
        layout_issues.missing(At::field("refuges"));
    }
    if req.refuges.len() > 8 {
        layout_issues.invalid(
            At::field("refuges"),
            PlanIssueCode::InvalidTemplate,
            "a plan has at most8refuges",
        );
    }
    let mut layout_value = None;
    if let Some(p) = policy {
        let room = p.room.unwrap_or(crate::layout::CREATE_ROOM);
        let total = u32::from(base) + u32::from(room);
        if total > 256 {
            layout_issues.invalid(
                At::field("policy.room"),
                PlanIssueCode::InvalidPolicy,
                "sum of shape slots and room exceeds256",
            );
        }
        if p.horizon.is_some()
            && shape_values.iter().all(Option::is_some)
            && !shape_values
                .iter()
                .flatten()
                .any(|(_, axis, _, _, _)| axis.has_axis())
        {
            layout_issues.invalid(
                At::field("policy.horizon"),
                PlanIssueCode::InvalidPolicy,
                "explicit horizon requires at least one epoch axis",
            );
        }
        layout_value = Some(PlanLayout {
            base: 0,
            room: PlanValue {
                value: room,
                source: if p.room.is_some() {
                    PlanValueSource::Explicit
                } else {
                    PlanValueSource::CreateDefault
                },
            },
            total_slots: if total <= 256 { total as u16 } else { 0 },
            horizon: PlanValue {
                value: p.horizon.unwrap_or(guard::DEFAULT_HORIZON_YEARS),
                source: if p.horizon.is_some() {
                    PlanValueSource::Explicit
                } else {
                    PlanValueSource::CreateDefault
                },
            },
            min_lead_days: p.min_lead_days,
            lead_blocks: i64::from(p.min_lead_days) * 144,
            lead_seconds: i64::from(p.min_lead_days) * 86400,
        });
    }
    let layout = layout_issues.fact(layout_value, At::field("policy"));
    let mut refuges = Vec::new();
    let mut shapes = Vec::new();
    for (i, (normalized, value)) in normalized_facts.into_iter().zip(shape_values).enumerate() {
        let loc = refuge_location(req, i, "refuges");
        let mut issues = Problems::from_fact(&normalized);
        issues.add_fact(&layout);
        issues.add_fact(&tip);
        let mut timing_value = None;
        let mut shape_value = None;
        if let (Some(norm), Some(layout), Some(tip), Some((template, axis, rows, _, lines))) =
            (known(&normalized), known(&layout), known(&tip), value)
        {
            match Evaluator::from_walk(template.walk.clone(), axis, rows.clone()) {
                Err(e) => row_error(&mut issues, loc, e, &lines),
                Ok(ev) => {
                    let ev = ev.with_chain(layout.total_slots, norm.slot_base);
                    let lead = Lead {
                        blocks: layout.lead_blocks,
                        seconds: layout.lead_seconds,
                    };
                    match ev.try_first_receivable_epoch(
                        Tip {
                            height: i64::from(tip.height),
                            time: i64::from(tip.median_time),
                        },
                        lead,
                    ) {
                        Err(e) => row_error(&mut issues, loc, e, &lines),
                        Ok(epoch) => {
                            if let Some(e) = epoch {
                                if let Err(error) = guard::writer_epoch_check(&ev, e) {
                                    row_error(&mut issues, loc, error, &lines);
                                }
                            }
                            timing_value = Some(PlanTiming {
                                tip: tip.clone(),
                                epoch: epoch
                                    .map_or(PlanEpoch::NoQualifyingEpoch, PlanEpoch::Selected),
                                delta_blocks_duration: axis.delta_height.map(|d| {
                                    guard::delta_duration(&EpochAxis {
                                        delta_height: Some(d),
                                        ..EpochAxis::none()
                                    })
                                }),
                                delta_seconds_duration: axis.delta_time.map(|d| {
                                    guard::delta_duration(&EpochAxis {
                                        delta_time: Some(d),
                                        ..EpochAxis::none()
                                    })
                                }),
                            });
                            shape_value = Some(Shape {
                                template,
                                rows,
                                axis,
                                evaluator: ev,
                                spending: None,
                            });
                        }
                    }
                }
            }
        }
        let timing = issues.fact(timing_value, loc);
        let mut paths_issues = Problems::from_fact(&timing);
        paths_issues.add_fact(&mappings);
        if matches!(
            known(&timing).map(|v| v.epoch),
            Some(PlanEpoch::NoQualifyingEpoch)
        ) {
            paths_issues.unavailable(
                loc,
                PlanIssueCode::NoQualifyingEpoch,
                "no first-receivable epoch qualifies",
            );
        }
        let paths = pending(paths_issues, loc);
        let dependent = Problems::from_fact(&paths);
        refuges.push(PlanRefugeAnalysis {
            id: req.refuges[i].id,
            normalized,
            timing,
            paths,
            seats: pending(dependent.clone(), loc),
            alone: pending(dependent.clone(), loc),
            needs: pending(dependent.clone(), loc),
            creator: pending(dependent, loc),
        });
        shapes.push(shape_value);
    }
    Normalized {
        analysis: PlanAnalysis {
            basis: req.clone(),
            network,
            context,
            tip,
            layout,
            mappings,
            counts,
            refuges,
            notes,
        },
        shapes,
        templates: template_facts,
    }
}
