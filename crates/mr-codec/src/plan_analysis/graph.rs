//! Explicit declaration identity and the supported stage-two holder graph.

use super::{
    issues::{Location as At, Problems, input, known},
    normalize::Template,
};
use crate::{api::plan::*, spending};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Person {
    pub id: PlanId,
    pub direct: BTreeSet<u8>,
    pub closed: BTreeSet<u8>,
}

pub(super) struct Graph {
    pub groups: BTreeMap<PlanId, PlanGroup>,
    pub seats: BTreeMap<u8, PlanId>,
    pub role_seats: Vec<BTreeSet<u8>>,
    pub people: Vec<Person>,
    pub creator: usize,
    pub roots: Vec<PlanId>,
    pub root_seats: BTreeMap<u8, usize>,
}

fn origin(group: &PlanGroup) -> Option<&PlanSeedOrigin> {
    match &group.origin {
        PlanInput::Declared(v) => Some(v),
        PlanInput::Unentered => None,
    }
}

fn letter(group: &PlanGroup) -> Option<char> {
    match &group.letter {
        PlanInput::Declared(v) => *v,
        PlanInput::Unentered => None,
    }
}

pub(super) fn validate(
    analysis: &PlanAnalysis,
    templates: &[PlanFact<Template>],
) -> PlanFact<Graph> {
    let req = &analysis.basis;
    let mut problems = Problems::from_fact(&analysis.counts.groups);
    problems.add_fact(&analysis.counts.people);
    problems.add_fact(&analysis.mappings);
    let groups = input(&req.groups, At::field("groups"), &mut problems);
    let people = input(&req.people, At::field("people"), &mut problems);
    let roles = input(&req.roles, At::field("roles"), &mut problems);
    let seats = input(&req.seats, At::field("seats"), &mut problems);
    let by_id: BTreeMap<PlanId, &PlanGroup> =
        groups.into_iter().flatten().map(|g| (g.id, g)).collect();
    let mut bound = BTreeMap::new();
    let mut all_bindings = seats.is_some();
    if let Some(seats) = seats {
        for (i, seat) in seats.iter().enumerate() {
            if let Some(group) = input(&seat.group, At::field("seats.group").at(i), &mut problems) {
                if groups.is_some() && !by_id.contains_key(group) {
                    problems.invalid(
                        At::field("seats.group").at(i),
                        PlanIssueCode::InvalidGroups,
                        "seat references an undeclared group",
                    );
                }
                if let Some(mapping) =
                    known(&analysis.mappings).and_then(|ms| ms.iter().find(|m| m.id == seat.id))
                {
                    bound.insert(mapping.stored, *group);
                }
            } else {
                all_bindings = false;
            }
        }
    }
    let used: BTreeSet<_> = bound.values().copied().collect();
    let all_origins = groups.is_some_and(|gs| {
        gs.iter()
            .all(|g| origin(g).is_some_and(|o| !matches!(o, PlanSeedOrigin::Unsupported(_))))
    });
    let mut roots = Vec::new();
    let mut hot_groups = Vec::new();
    let mut root_letters = BTreeMap::new();
    let mut root_masks = BTreeMap::new();
    let mut children = BTreeSet::new();
    let base = crate::root::base(analysis.network.coin_type());
    if let Some(groups) = groups {
        for (i, group) in groups.iter().enumerate() {
            let at = At::field("groups.origin").at(i);
            let declared_letter = input(
                &group.letter,
                At::field("groups.letter").at(i),
                &mut problems,
            );
            let provenance = input(&group.origin, at, &mut problems);
            if declared_letter.is_some_and(|l| l.is_some_and(|l| !('A'..='P').contains(&l))) {
                problems.invalid(
                    At::field("groups.letter").at(i),
                    PlanIssueCode::InvalidGroups,
                    "letter must be A through P",
                );
            }
            match provenance {
                Some(PlanSeedOrigin::Independent) => {
                    if declared_letter == Some(&None) {
                        problems.invalid(
                            At::field("groups.letter").at(i),
                            PlanIssueCode::InvalidGroups,
                            "independent group needs a letter",
                        );
                    }
                }
                Some(PlanSeedOrigin::Root { .. }) => {
                    roots.push(group.id);
                    if declared_letter.is_some_and(Option::is_some) || used.contains(&group.id) {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidRoot,
                            "root has no letter and cannot fill a seat",
                        );
                    }
                }
                Some(PlanSeedOrigin::RootChild { root, index, .. }) => {
                    if *root == group.id
                        || (groups.len() == by_id.len() && !by_id.contains_key(root))
                        || by_id.get(root).and_then(|g| origin(g)).is_some_and(|o| {
                            !matches!(
                                o,
                                PlanSeedOrigin::Root { .. } | PlanSeedOrigin::Unsupported(_)
                            )
                        })
                    {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidRoot,
                            "root child must name a declared Root",
                        );
                    }
                    if declared_letter.is_some_and(|l| !l.is_some_and(|l| ('B'..='P').contains(&l)))
                    {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidRoot,
                            "root child letter must be B through P",
                        );
                    }
                    if let Some(l) = declared_letter.copied().flatten() {
                        if root_letters.insert((*root, l), group.id).is_some() {
                            problems.invalid(
                                at,
                                PlanIssueCode::InvalidRoot,
                                "one root and letter identifies only one child group",
                            );
                        }
                        if root_masks.insert(l, *root).is_some_and(|old| old != *root) {
                            problems.invalid(at, PlanIssueCode::InvalidRoot, "root masks overlap");
                        }
                    }
                    if let PlanIndex::Declared(n) = index {
                        if !(base..base + crate::bip85::GROWN_WINDOW).contains(n)
                            || !children.insert((*root, 24, *n))
                        {
                            problems.invalid(
                                at,
                                PlanIssueCode::InvalidRoot,
                                "invalid or duplicate deterministic root child index",
                            );
                        }
                    }
                    if all_bindings
                        && known(&analysis.mappings).is_some()
                        && !used.contains(&group.id)
                    {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidRoot,
                            "root child must fill a non-hot seat",
                        );
                    }
                }
                Some(PlanSeedOrigin::HotChild {
                    parent,
                    words,
                    index,
                    ..
                }) => {
                    hot_groups.push((i, group.id, *parent));
                    if *parent == group.id
                        || !by_id.contains_key(parent)
                        || by_id.get(parent).and_then(|g| origin(g)).is_some_and(|o| {
                            !matches!(
                                o,
                                PlanSeedOrigin::Independent
                                    | PlanSeedOrigin::RootChild { .. }
                                    | PlanSeedOrigin::Unsupported(_)
                            )
                        })
                    {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidHot,
                            "hot parent must be Independent or a seated RootChild",
                        );
                    }
                    if !matches!(words, 12 | 24) {
                        problems.invalid(
                            at,
                            PlanIssueCode::InvalidHot,
                            "hot child length must be 12 or 24",
                        );
                    }
                    if let PlanIndex::Declared(n) = index {
                        if *n >= crate::bip85::HOT_RESERVED
                            || !children.insert((*parent, *words, *n))
                        {
                            problems.invalid(
                                at,
                                PlanIssueCode::InvalidHot,
                                "invalid or duplicate deterministic hot child index",
                            );
                        }
                    }
                    if let Some(l) = declared_letter.copied().flatten() {
                        if by_id.get(parent).and_then(|g| letter(g)) == Some(l)
                            || bound
                                .values()
                                .filter(|&&id| id != group.id)
                                .any(|id| by_id.get(id).and_then(|g| letter(g)) == Some(l))
                        {
                            problems.invalid(
                                at,
                                PlanIssueCode::InvalidHot,
                                "hot letter collides with parent or another occupied letter",
                            );
                        }
                    }
                }
                Some(PlanSeedOrigin::Unsupported(_)) => problems.unavailable(
                    at,
                    PlanIssueCode::UnsupportedDependency,
                    "dependency belongs to a later stage",
                ),
                None => {}
            }
        }
        for (i, group) in groups.iter().enumerate() {
            if matches!(origin(group), Some(PlanSeedOrigin::Independent))
                && letter(group).is_some_and(|l| root_masks.contains_key(&l))
            {
                problems.invalid(
                    At::field("groups.origin").at(i),
                    PlanIssueCode::InvalidRoot,
                    "independent group contradicts a root mask",
                );
            }
            if all_origins && all_bindings && known(&analysis.mappings).is_some()
                && matches!(origin(group), Some(PlanSeedOrigin::Root { .. }))
                && !groups.iter().any(|g| matches!(origin(g), Some(PlanSeedOrigin::RootChild { root, .. }) if *root == group.id) && used.contains(&g.id)) {
                problems.invalid(At::field("groups.origin").at(i), PlanIssueCode::InvalidRoot, "root must grow a seated cold child");
            }
        }
    }
    let mut hot = None;
    for &(i, child, parent) in &hot_groups {
        let at = At::field("groups.origin").at(i);
        if hot_groups.len() > 1 {
            problems.invalid(
                at,
                PlanIssueCode::InvalidHot,
                "only one active hot child is supported",
            );
        }
        let filled: Vec<u8> = bound
            .iter()
            .filter(|(_, id)| **id == child)
            .map(|(&seat, _)| seat)
            .collect();
        if all_bindings && known(&analysis.mappings).is_some() && filled.len() != 1 {
            problems.invalid(
                at,
                PlanIssueCode::InvalidHot,
                "hot child must fill exactly one seat",
            );
        }
        if let [seat] = filled.as_slice() {
            hot = Some((*seat, child, parent));
            let occurrences: Vec<_> = templates
                .iter()
                .enumerate()
                .filter_map(|(k, t)| {
                    known(t).and_then(|t| {
                        t.local_to_stored
                            .iter()
                            .position(|s| s == seat)
                            .map(|local| (k, t, local))
                    })
                })
                .collect();
            if templates.iter().all(|t| known(t).is_some()) && occurrences.len() != 1 {
                problems.invalid(
                    at,
                    PlanIssueCode::InvalidHot,
                    "hot seat must occur in exactly one refuge",
                );
            }
            for &(k, template, local) in &occurrences {
                if let Err(e) = crate::hot::hot_seat_test(&template.walk, local as u8) {
                    let refuge = req.refuges[k].id;
                    let at = at.in_refuge(
                        (occurrences.len() == 1
                            && req.refuges.iter().filter(|r| r.id == refuge).count() == 1)
                            .then_some(refuge),
                    );
                    problems.invalid(at, PlanIssueCode::InvalidHot, e.to_string());
                }
            }
        }
    }
    let mut people_order = Vec::new();
    let mut holdings = Vec::new();
    if let Some(roles) = roles {
        let creators: Vec<_> = roles
            .iter()
            .filter(|r| r.kind == PlanRoleKind::Creator)
            .collect();
        if creators.len() != 1 {
            problems.invalid(
                At::field("roles"),
                PlanIssueCode::InvalidPeople,
                "exactly one creator role is required",
            );
        }
        for (i, role) in roles.iter().enumerate() {
            let at = At::field("roles").at(i);
            if people.is_some_and(|ps| !ps.iter().any(|p| p.id == role.person)) {
                problems.invalid(
                    at,
                    PlanIssueCode::InvalidPeople,
                    "role references an undeclared person",
                );
            }
            if roles[..i]
                .iter()
                .any(|r| r.person == role.person && r.kind == role.kind)
                || (role.kind != PlanRoleKind::Creator
                    && creators.iter().any(|r| r.person == role.person))
            {
                problems.invalid(
                    at,
                    PlanIssueCode::InvalidPeople,
                    "duplicate role or a second role for the creator",
                );
            }
            if !people_order.contains(&role.person) {
                people_order.push(role.person);
            }
            let held = input(
                &role.held_groups,
                At::field("roles.held_groups").at(i),
                &mut problems,
            );
            if let Some(held) = held {
                if (role.kind == PlanRoleKind::Helper && !held.is_empty())
                    || (matches!(role.kind, PlanRoleKind::Heir | PlanRoleKind::Cosigner)
                        && held.is_empty())
                {
                    problems.invalid(
                        at,
                        PlanIssueCode::InvalidPeople,
                        "holdings do not match this role",
                    );
                }
                let mut seen = BTreeSet::new();
                for id in held {
                    if !seen.insert(*id) || (groups.is_some() && !by_id.contains_key(id)) {
                        problems.invalid(
                            At::field("roles.held_groups").at(i),
                            PlanIssueCode::InvalidGroups,
                            "duplicate or unknown held group",
                        );
                    }
                    match by_id.get(id).and_then(|g| origin(g)) {
                        Some(PlanSeedOrigin::Root { .. }) => problems.invalid(
                            at,
                            PlanIssueCode::InvalidRoot,
                            "roots belong implicitly to the creator; no direct root holdings",
                        ),
                        Some(PlanSeedOrigin::RootChild { .. })
                            if role.kind == PlanRoleKind::Cosigner =>
                        {
                            problems.invalid(
                                at,
                                PlanIssueCode::InvalidRoot,
                                "root-made seats cannot be cosigner seats",
                            )
                        }
                        _ => {}
                    }
                }
                holdings.push(seen);
            } else {
                holdings.push(BTreeSet::new());
            }
        }
        if people.is_some_and(|ps| ps.iter().any(|p| !people_order.contains(&p.id))) {
            problems.invalid(
                At::field("people"),
                PlanIssueCode::InvalidPeople,
                "every person needs at least one role",
            );
        }
        let complete_holdings = roles
            .iter()
            .all(|r| matches!(r.held_groups, PlanInput::Declared(_)));
        if complete_holdings && all_bindings {
            if let Some(groups) = groups {
                for (i, group) in groups.iter().enumerate() {
                    if matches!(origin(group), Some(PlanSeedOrigin::RootChild { .. }))
                        && used.contains(&group.id)
                        && !holdings.iter().any(|h| h.contains(&group.id))
                    {
                        problems.invalid(
                            At::field("groups.origin").at(i),
                            PlanIssueCode::InvalidRoot,
                            "root-made seat must be listed by a role",
                        );
                    }
                }
            }
        }
    }
    if !problems.is_empty() {
        return problems.fact(None, At::field("groups"));
    }
    let groups = groups.expect("checked group declarations");
    let roles = roles.expect("checked role declarations");
    let root_seats: BTreeMap<u8, usize> = bound
        .iter()
        .filter_map(|(&seat, id)| match origin(by_id[id]) {
            Some(PlanSeedOrigin::RootChild { root, .. }) => {
                roots.iter().position(|r| r == root).map(|r| (seat, r))
            }
            _ => None,
        })
        .collect();
    let cold: BTreeSet<u8> = root_seats.keys().copied().collect();
    let role_seats: Vec<BTreeSet<u8>> = holdings
        .iter()
        .map(|held| {
            spending::held_seats(
                bound.keys().copied(),
                hot.map(|h| h.0),
                hot.is_some_and(|(_, child, parent)| {
                    held.contains(&child) || held.contains(&parent)
                }),
                |seat| held.contains(&bound[&seat]),
            )
        })
        .collect();
    let creator_id = roles
        .iter()
        .find(|r| r.kind == PlanRoleKind::Creator)
        .expect("checked creator")
        .person;
    let creator = people_order
        .iter()
        .position(|id| *id == creator_id)
        .expect("creator has a person");
    let people = people_order
        .into_iter()
        .map(|id| {
            let indices: Vec<usize> = roles
                .iter()
                .enumerate()
                .filter(|(_, r)| r.person == id)
                .map(|(i, _)| i)
                .collect();
            let direct = indices
                .iter()
                .flat_map(|&i| role_seats[i].iter().copied())
                .collect();
            let closed = spending::closed_seats(&direct, &cold, id == creator_id);
            Person { id, direct, closed }
        })
        .collect();
    problems.fact(
        Some(Graph {
            groups: groups.iter().map(|g| (g.id, g.clone())).collect(),
            seats: bound,
            role_seats,
            people,
            creator,
            roots,
            root_seats,
        }),
        At::field("groups"),
    )
}
