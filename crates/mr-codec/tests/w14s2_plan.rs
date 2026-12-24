//! Public-plan behavioral tests. All declarations are synthetic and Signet-only.
//! Independent expected values come from the accepted focused specification.

use mr_codec::api::plan::*;
use mr_codec::api::{self, Network};

const Q: PlanTip = PlanTip {
    id: PlanId(900),
    height: 1_250_000,
    median_time: 1_800_000_000,
};

fn seat(i: u8) -> PlanId {
    PlanId(100 + u64::from(i))
}

fn group(i: u8) -> PlanId {
    PlanId(200 + u64::from(i))
}

fn custom(text: &str, source: u64) -> PlanTemplate {
    PlanTemplate::Custom(PlanText {
        id: PlanId(source),
        text: text.into(),
    })
}

fn refuge(id: u64, template: PlanTemplate) -> PlanRefuge {
    PlanRefuge {
        id: PlanId(id),
        name: PlanInput::Declared(None),
        template: PlanInput::Declared(template),
        slots: PlanInput::Declared(PlanSlots::None),
        axis: PlanInput::Declared(PlanAxis {
            delta_blocks: None,
            delta_seconds: None,
            anchor_height: None,
            anchor_time: None,
            epochs: false,
        }),
        own_wallet: PlanInput::Declared(vec![]),
    }
}

fn request(template: PlanTemplate, seats: u8) -> PlanRequest {
    PlanRequest {
        id: PlanId(0),
        context: PlanInput::Declared(PlanContext::FirstCard),
        tip: PlanInput::Declared(Q),
        policy: PlanInput::Declared(PlanPolicy {
            room: None,
            horizon: None,
            min_lead_days: 30,
            accept_tip: false,
        }),
        refuges: vec![refuge(1_000, template)],
        seats: PlanInput::Declared(
            (0..seats)
                .map(|i| PlanSeat {
                    id: seat(i),
                    typed: i,
                    group: PlanInput::Declared(group(i)),
                })
                .collect(),
        ),
        groups: PlanInput::Declared(
            (0..seats)
                .map(|i| PlanGroup {
                    id: group(i),
                    letter: PlanInput::Declared(Some(char::from(b'A' + i % 16))),
                    origin: PlanInput::Declared(PlanSeedOrigin::Independent),
                })
                .collect(),
        ),
        people: PlanInput::Declared(vec![PlanPerson {
            id: PlanId(300),
            name: "alice".into(),
        }]),
        roles: PlanInput::Declared(vec![PlanRole {
            person: PlanId(300),
            kind: PlanRoleKind::Creator,
            held_groups: PlanInput::Declared((0..seats).map(group).collect()),
        }]),
    }
}

fn entered<T>(input: &mut PlanInput<T>) -> &mut T {
    match input {
        PlanInput::Declared(value) => value,
        PlanInput::Unentered => panic!("fixture expected an entered declaration"),
    }
}

fn known<T: std::fmt::Debug>(fact: &PlanFact<T>) -> &T {
    assert!(
        matches!(fact, PlanFact::KnownUnderPlan(_)),
        "assertion failed: supported public fixture must produce this known fact: {fact:?}"
    );
    match fact {
        PlanFact::KnownUnderPlan(value) => value,
        _ => unreachable!("asserted above"),
    }
}

fn analyze(req: &PlanRequest) -> PlanAnalysis {
    analyze_on(req, Network::Signet)
}

fn analyze_on(req: &PlanRequest, network: Network) -> PlanAnalysis {
    let req = req.clone();
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || api::analyze_create_plan(&req, network))
        .unwrap()
        .join()
        .unwrap()
}

fn path_sets(value: &PlanRefugeAnalysis) -> Vec<(Vec<PlanId>, usize)> {
    known(&value.paths)
        .iter()
        .map(|p| (p.seats.clone(), p.quorum))
        .collect()
}

fn invalid<T: std::fmt::Debug>(fact: &PlanFact<T>, code: PlanIssueCode) {
    assert!(
        matches!(fact, PlanFact::Invalid(issues) if !issues.is_empty() && issues.iter().any(|i| i.code == code)),
        "assertion failed: expected invalid {code:?}, got {fact:?}"
    );
}

fn incomplete<T: std::fmt::Debug>(fact: &PlanFact<T>) {
    assert!(
        matches!(fact, PlanFact::Incomplete(issues) if !issues.is_empty()),
        "assertion failed: expected incomplete fact, got {fact:?}"
    );
}

fn invalid_at<T: std::fmt::Debug>(
    fact: &PlanFact<T>,
    code: PlanIssueCode,
    field: &str,
    index: usize,
) {
    assert!(
        matches!(fact, PlanFact::Invalid(issues) if issues.iter().any(|i| i.code == code && i.field == field && i.input_index == Some(index))),
        "assertion failed: expected invalid {code:?} at {field}[{index}], got {fact:?}"
    );
}

#[test]
fn w14s2_plan_catalogue() {
    use PlanCatalogue::*;
    // Explicit seat sets/quorums, not values derived from production reporting.
    type CatalogueCase<'a> = (PlanCatalogue, u8, &'a [(&'a [u8], usize)]);
    let cases: &[CatalogueCase<'_>] = &[
        (OwnerHeir, 2, &[(&[0], 1), (&[1], 1)]),
        (OwnerHeirTr, 2, &[(&[0], 1), (&[1], 1)]),
        (TwoOfThreeHeir, 4, &[(&[0, 1, 2], 2), (&[3], 1)]),
        (TwoOfThreeHeirTr, 4, &[(&[0, 1, 2], 2), (&[3], 1)]),
        (
            ThreeOfFiveTwoHeirs,
            7,
            &[(&[0, 1, 2, 3, 4], 3), (&[5], 1), (&[6], 1)],
        ),
        (
            ThreeOfFiveTwoHeirsTr,
            7,
            &[(&[0, 1, 2, 3, 4], 3), (&[5], 1), (&[6], 1)],
        ),
    ];
    for &(preset, seats, expected) in cases {
        let req = request(PlanTemplate::Catalogue(preset), seats);
        let result = analyze(&req);
        let wanted: Vec<(Vec<PlanId>, usize)> = expected
            .iter()
            .map(|(keys, quorum)| (keys.iter().copied().map(seat).collect(), *quorum))
            .collect();
        assert_eq!(path_sets(&result.refuges[0]), wanted, "{preset:?}");
        assert_eq!(result.counts.refuges, PlanFact::KnownUnderPlan(1));
        assert_eq!(known(&result.layout).total_slots, 17);
        assert_eq!(
            known(&result.refuges[0].timing).epoch,
            PlanEpoch::Selected(0)
        );
        assert_eq!(
            known(&result.refuges[0].normalized).delta_blocks,
            PlanValue {
                value: Some(52_560),
                source: PlanValueSource::CatalogueDefault,
            }
        );
        // Independent wrapper column (review r1 s2 I-1): the three Tr presets,
        // named here, not read back from anything production reports.
        let is_tr = matches!(
            preset,
            OwnerHeirTr | TwoOfThreeHeirTr | ThreeOfFiveTwoHeirsTr
        );
        let text = known(&result.refuges[0].normalized).template.clone();
        assert_eq!(text.starts_with("tr("), is_tr, "{preset:?} -> {text}");
        assert_eq!(text.starts_with("wsh("), !is_tr, "{preset:?} -> {text}");
        let mut raw = req.clone();
        raw.refuges[0].template =
            PlanInput::Declared(custom(&known(&result.refuges[0].normalized).template, 800));
        invalid(
            &analyze(&raw).refuges[0].normalized,
            PlanIssueCode::InvalidAxis,
        );
    }
    // Independent lock pin (review r1 s2 I-1): owner-heir's two paths differ in
    // their locks.
    let owner_heir = analyze(&request(PlanTemplate::Catalogue(OwnerHeir), 2));
    assert!(
        known(&owner_heir.refuges[0].paths)
            .iter()
            .any(|p| p.conditions.is_empty()),
        "owner-heir has an immediately-open owner path"
    );
    // §4: absent custom delta is Explicit(None); an explicit catalogue delta is Explicit.
    assert_eq!(
        known(&analyze(&request(custom("wsh(pk(@0))", 800), 1)).refuges[0].normalized).delta_blocks,
        PlanValue {
            value: None,
            source: PlanValueSource::Explicit
        }
    );
    let mut explicit = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    entered(&mut explicit.refuges[0].axis).delta_blocks = Some(52_560);
    assert_eq!(
        known(&analyze(&explicit).refuges[0].normalized).delta_blocks,
        PlanValue {
            value: Some(52_560),
            source: PlanValueSource::Explicit
        }
    );
}

#[test]
fn w14s2_plan_mapping() {
    let mut req = request(
        custom("wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))", 800),
        3,
    );
    entered(&mut req.refuges[0].axis).delta_blocks = Some(52_560);
    req.refuges
        .push(refuge(1_001, custom("wsh(sortedmulti(1,@2,@1))", 801)));
    req.refuges.push(refuge(
        1_002,
        custom("tr(@0,{pk(@2),and_v(v:pk(@1),older(52560))})", 802),
    ));
    let result = analyze(&req);
    let expected = vec![
        PlanMapping {
            id: seat(1),
            typed: 1,
            stored: 0,
        },
        PlanMapping {
            id: seat(0),
            typed: 0,
            stored: 1,
        },
        PlanMapping {
            id: seat(2),
            typed: 2,
            stored: 2,
        },
    ];
    assert_eq!(result.mappings, PlanFact::KnownUnderPlan(expected.clone()));
    let local: Vec<_> = result
        .refuges
        .iter()
        .map(|r| known(&r.normalized).local_to_stored.clone())
        .collect();
    assert_eq!(local, [vec![0, 1], vec![0, 2], vec![1, 0, 2]]);
    assert_eq!(result.counts.paths, PlanFact::KnownUnderPlan(6));
    assert_eq!(known(&result.layout).total_slots, 19);
    entered(&mut req.seats).reverse();
    assert_eq!(analyze(&req).mappings, PlanFact::KnownUnderPlan(expected));

    let before = req.clone();
    req.refuges.swap(0, 2);
    let reordered = analyze(&req);
    assert_ne!(reordered.basis, analyze(&before).basis);
    assert_ne!(reordered.mappings, analyze(&before).mappings);
    assert_eq!(known(&reordered.mappings).len(), 3);

    // The second shape's otherwise-unmapped literal @0 already names the
    // first shape's stored seat 0. Its effective typed binding remains @2.
    let mut alias = request(custom("wsh(pk(@2))", 800), 1);
    entered(&mut alias.seats)[0].typed = 2;
    alias
        .refuges
        .push(refuge(1_001, custom("wsh(pk(@0))", 801)));
    let result = analyze(&alias);
    assert_eq!(
        result.mappings,
        PlanFact::KnownUnderPlan(vec![PlanMapping {
            id: seat(0),
            typed: 2,
            stored: 0
        },])
    );
    assert_eq!(path_sets(&result.refuges[0]), path_sets(&result.refuges[1]));

    // Zero is legal in every separate identity namespace.
    let mut zero = request(custom("wsh(pk(@0))", 0), 1);
    zero.refuges[0].id = PlanId(0);
    entered(&mut zero.tip).id = PlanId(0);
    entered(&mut zero.seats)[0].id = PlanId(0);
    entered(&mut zero.seats)[0].group = PlanInput::Declared(PlanId(0));
    entered(&mut zero.groups)[0].id = PlanId(0);
    entered(&mut zero.people)[0].id = PlanId(0);
    entered(&mut zero.roles)[0].person = PlanId(0);
    entered(&mut zero.roles)[0].held_groups = PlanInput::Declared(vec![PlanId(0)]);
    assert_eq!(
        analyze(&zero).mappings,
        PlanFact::KnownUnderPlan(vec![PlanMapping {
            id: PlanId(0),
            typed: 0,
            stored: 0,
        }])
    );

    // Review r1 s2 I-5: a later shape's multi-key path lists seats in ascending
    // STORED order even though its local order (2, 1) differs from the stored one.
    let mut later = request(custom("wsh(pk(@0))", 800), 3);
    later
        .refuges
        .push(refuge(1_001, custom("wsh(multi(2,@2,@1))", 801)));
    let result = analyze(&later);
    assert_eq!(
        known(&result.refuges[1].normalized).local_to_stored,
        vec![2, 1]
    );
    assert_eq!(
        path_sets(&result.refuges[1]),
        vec![(vec![seat(1), seat(2)], 2)]
    );
}

fn three_people() -> PlanRequest {
    let mut req = request(custom("wsh(sortedmulti(2,@0,@1,@2))", 800), 3);
    req.people = PlanInput::Declared(vec![
        PlanPerson {
            id: PlanId(300),
            name: "alice".into(),
        },
        PlanPerson {
            id: PlanId(301),
            name: "bob".into(),
        },
        PlanPerson {
            id: PlanId(302),
            name: "carol".into(),
        },
    ]);
    req.roles = PlanInput::Declared(vec![
        PlanRole {
            person: PlanId(300),
            kind: PlanRoleKind::Creator,
            held_groups: PlanInput::Declared(vec![group(0)]),
        },
        PlanRole {
            person: PlanId(301),
            kind: PlanRoleKind::Cosigner,
            held_groups: PlanInput::Declared(vec![group(1)]),
        },
        PlanRole {
            person: PlanId(301),
            kind: PlanRoleKind::Executor,
            held_groups: PlanInput::Declared(vec![]),
        },
        PlanRole {
            person: PlanId(302),
            kind: PlanRoleKind::Cosigner,
            held_groups: PlanInput::Declared(vec![group(2)]),
        },
    ]);
    req
}

#[test]
fn w14s2_plan_people_groups() {
    let mut req = three_people();
    let result = analyze(&req);
    assert_eq!(result.counts.people, PlanFact::KnownUnderPlan(3));
    assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(3));
    assert_eq!(known(&result.refuges[0].alone).len(), 3);
    assert_eq!(entered(&mut req.roles).len(), 4);
    entered(&mut req.groups).push(PlanGroup {
        id: PlanId(999),
        letter: PlanInput::Declared(Some('F')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    assert_eq!(analyze(&req).counts.groups, PlanFact::KnownUnderPlan(4));
    entered(&mut req.groups)[0].origin = PlanInput::Unentered;
    assert_eq!(analyze(&req).counts.groups, PlanFact::KnownUnderPlan(4));
    req.groups = PlanInput::Declared(vec![]);
    req.people = PlanInput::Declared(vec![]);
    let empty = analyze(&req);
    assert_eq!(empty.counts.groups, PlanFact::KnownUnderPlan(0));
    assert_eq!(empty.counts.people, PlanFact::KnownUnderPlan(0));
    req.groups = PlanInput::Unentered;
    req.people = PlanInput::Unentered;
    let missing = analyze(&req);
    incomplete(&missing.counts.groups);
    incomplete(&missing.counts.people);

    let mut shared = request(custom("wsh(multi(2,@0,@1,@2))", 800), 3);
    for binding in entered(&mut shared.seats) {
        binding.group = PlanInput::Declared(group(0));
    }
    entered(&mut shared.groups).truncate(1);
    entered(&mut shared.groups)[0].letter = PlanInput::Declared(Some('B'));
    entered(&mut shared.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
    shared
        .refuges
        .push(refuge(1_001, custom("wsh(pk(@0))", 801)));
    let result = analyze(&shared);
    assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(1));
    assert_eq!(result.counts.refuges, PlanFact::KnownUnderPlan(2));
    assert_eq!(known(&result.refuges[0].seats).len(), 3);
    let mut distinct = request(custom("wsh(multi(2,@0,@1))", 800), 2);
    for g in entered(&mut distinct.groups) {
        g.letter = PlanInput::Declared(Some('B'));
    }
    assert_eq!(
        analyze(&distinct).counts.groups,
        PlanFact::KnownUnderPlan(2)
    );
    let mut rooted = root_hot_request();
    assert_eq!(analyze(&rooted).counts.groups, PlanFact::KnownUnderPlan(4));
    entered(&mut rooted.groups).push(PlanGroup {
        id: PlanId(999),
        letter: PlanInput::Declared(Some('F')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    let result = analyze(&rooted);
    assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(5));
    known(&result.refuges[0].creator);

    // Review r1 s2 I-5: one person with two roles that list the same group keeps
    // both (person, role) matches, in role order.
    let mut both = request(custom("wsh(pk(@0))", 800), 1);
    entered(&mut both.roles)[0].held_groups = PlanInput::Declared(vec![]);
    add_person(
        &mut both,
        301,
        "bob",
        PlanRoleKind::Cosigner,
        vec![group(0)],
    );
    entered(&mut both.roles).push(PlanRole {
        person: PlanId(301),
        kind: PlanRoleKind::Executor,
        held_groups: PlanInput::Declared(vec![group(0)]),
    });
    let result = analyze(&both);
    assert_eq!(
        known(&result.refuges[0].seats)[0].holders,
        vec![
            PlanHolder {
                person: PlanId(301),
                role: 1
            },
            PlanHolder {
                person: PlanId(301),
                role: 2
            }
        ]
    );
}

#[test]
fn w14s2_plan_partial() {
    let complete = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    let control = analyze(&complete);
    assert_eq!(
        control.context,
        PlanFact::KnownUnderPlan(PlanContext::FirstCard)
    );
    assert_eq!(
        path_sets(&control.refuges[0]),
        vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
    );
    for field in 0..9 {
        let mut req = complete.clone();
        match field {
            0 => req.context = PlanInput::Unentered,
            1 => req.tip = PlanInput::Unentered,
            2 => req.policy = PlanInput::Unentered,
            3 => req.refuges[0].template = PlanInput::Unentered,
            4 => req.refuges[0].slots = PlanInput::Unentered,
            5 => entered(&mut req.seats)[0].group = PlanInput::Unentered,
            6 => entered(&mut req.groups)[0].origin = PlanInput::Unentered,
            7 => entered(&mut req.roles)[0].held_groups = PlanInput::Unentered,
            8 => req.groups = PlanInput::Unentered,
            _ => unreachable!(),
        }
        let result = analyze(&req);
        assert_eq!(result.counts.people, PlanFact::KnownUnderPlan(1));
        if field <= 4 {
            incomplete(&result.refuges[0].paths);
        } else {
            assert_eq!(
                path_sets(&result.refuges[0]),
                vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
            );
            incomplete(&result.refuges[0].alone);
            incomplete(&result.refuges[0].needs);
            incomplete(&result.refuges[0].creator);
        }
    }
    for context in [
        PlanContext::Addendum,
        PlanContext::Successor,
        PlanContext::Upgrade,
    ] {
        let mut req = complete.clone();
        req.context = PlanInput::Declared(context);
        let result = analyze(&req);
        assert!(
            matches!(result.context, PlanFact::Unavailable(ref issues) if issues.iter().any(|i| i.code == PlanIssueCode::UnsupportedContext))
        );
        assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(2));
    }
    for field in 0..6 {
        let mut req = complete.clone();
        match field {
            0 => req.refuges[0].axis = PlanInput::Unentered,
            1 => req.refuges[0].own_wallet = PlanInput::Unentered,
            2 => req.refuges[0].name = PlanInput::Unentered,
            3 => req.seats = PlanInput::Unentered,
            4 => req.people = PlanInput::Unentered,
            5 => req.roles = PlanInput::Unentered,
            _ => unreachable!(),
        }
        let result = analyze(&req);
        incomplete(&result.refuges[0].creator);
        if field >= 4 {
            assert_eq!(
                path_sets(&result.refuges[0]),
                path_sets(&control.refuges[0])
            );
        }
    }
    let mut mixed = complete;
    mixed.refuges[0].template = PlanInput::Declared(custom("bad template", 800));
    entered(&mut mixed.groups)[0].origin =
        PlanInput::Declared(PlanSeedOrigin::Unsupported(PlanDependency::OwnRoot));
    entered(&mut mixed.roles)[0].held_groups = PlanInput::Unentered;
    let result = analyze(&mixed);
    invalid(&result.refuges[0].creator, PlanIssueCode::InvalidTemplate);
    if let PlanFact::Invalid(issues) = &result.refuges[0].creator {
        let positions: Vec<_> = [
            PlanIssueCode::InvalidTemplate,
            PlanIssueCode::UnsupportedDependency,
            PlanIssueCode::Missing,
        ]
        .iter()
        .map(|code| {
            issues
                .iter()
                .position(|i| i.code == *code)
                .expect("all blocking categories retained")
        })
        .collect();
        assert!(
            positions.windows(2).all(|p| p[0] < p[1]),
            "request declaration order"
        );
        for (i, issue) in issues.iter().enumerate() {
            assert!(!issues[..i].contains(issue), "deduplicated issues");
        }
    }

    // Review r1 s2 I-6(a): counts.paths never omits an unavailable refuge. Refuge 2's
    // absolute lock has no qualifying epoch at this tip.
    let mut aggregate = request(custom("wsh(pk(@0))", 800), 1);
    let mut second = refuge(1_001, custom("wsh(and_v(v:pk(@0),after(499999999)))", 801));
    second.axis = PlanInput::Declared(PlanAxis {
        delta_blocks: Some(52_560),
        delta_seconds: None,
        anchor_height: None,
        anchor_time: None,
        epochs: false,
    });
    aggregate.refuges.push(second);
    entered(&mut aggregate.tip).height = 499_999_999;
    let result = analyze(&aggregate);
    unavailable(&result.refuges[1].paths, PlanIssueCode::NoQualifyingEpoch);
    unavailable(&result.counts.paths, PlanIssueCode::NoQualifyingEpoch);

    // Review r1 s2 I-6(b): issues order by request field declaration order, then
    // list index. Discovery order inside the analyzer is refuges, policy, tip;
    // declaration order is tip, policy, refuges.
    let mut ordered = request(custom("not a template", 800), 1);
    entered(&mut ordered.policy).horizon = Some(10);
    entered(&mut ordered.tip).height = 500_000_000;
    match &analyze(&ordered).refuges[0].creator {
        PlanFact::Invalid(issues) => {
            let mut fields: Vec<&str> = Vec::new();
            for i in issues {
                let head = i.field.split('.').next().unwrap();
                if fields.last() != Some(&head) {
                    fields.push(head);
                }
            }
            assert_eq!(fields, vec!["tip", "policy", "refuges"], "{issues:?}");
        }
        other => panic!("{other:?}"),
    }
    // Field order outranks list index: groups[1] before roles[0] although 0 < 1.
    let mut by_field = three_people();
    entered(&mut by_field.groups)[1].letter = PlanInput::Declared(Some('Q'));
    entered(&mut by_field.roles)[0].held_groups = PlanInput::Declared(vec![group(0), group(0)]);
    match &analyze(&by_field).refuges[0].creator {
        PlanFact::Invalid(issues) => {
            let g = issues
                .iter()
                .position(|i| i.field == "groups.letter" && i.input_index == Some(1))
                .expect("group issue");
            let r = issues
                .iter()
                .position(|i| i.field == "roles.held_groups" && i.input_index == Some(0))
                .expect("role issue");
            assert!(g < r, "{issues:?}");
        }
        other => panic!("{other:?}"),
    }

    // Review r1 s2 I-6(c): locations are a machine predicate.
    // 1: unentered holdings of the role at index 3.
    let mut req = three_people();
    entered(&mut req.roles)[3].held_groups = PlanInput::Unentered;
    match &analyze(&req).refuges[0].creator {
        PlanFact::Incomplete(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::Missing
                && i.field == "roles.held_groups"
                && i.input_index == Some(3)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 2: unentered seat group binding of seat index 1.
    let mut req = three_people();
    entered(&mut req.seats)[1].group = PlanInput::Unentered;
    match &analyze(&req).refuges[0].creator {
        PlanFact::Incomplete(issues) => assert!(
            issues
                .iter()
                .any(|i| i.field == "seats.group" && i.input_index == Some(1)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 3: undeclared group on seat 2.
    let mut req = three_people();
    entered(&mut req.seats)[2].group = PlanInput::Declared(PlanId(999));
    match &analyze(&req).refuges[0].creator {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::InvalidGroups
                && i.field == "seats.group"
                && i.input_index == Some(2)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 4: a bad template in refuge index 1 carries refuge id, list index, source id
    // and one-based line.
    let mut req = three_people();
    req.refuges
        .push(refuge(1_001, custom("not a template", 801)));
    match &analyze(&req).refuges[1].normalized {
        PlanFact::Invalid(issues) => assert!(
            issues
                .iter()
                .any(|i| i.code == PlanIssueCode::InvalidTemplate
                    && i.refuge == Some(PlanId(1_001))
                    && i.field == "refuges.template"
                    && i.input_index == Some(1)
                    && i.source == Some(PlanId(801))
                    && i.line == Some(1)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 5: duplicate refuge ids: index-qualified and with no (ambiguous) refuge id.
    let mut req = three_people();
    let dup = req.refuges[0].clone();
    req.refuges.push(dup);
    match &analyze(&req).counts.refuges {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::DuplicateId
                && i.input_index == Some(1)
                && i.field == "refuges.id"
                && i.refuge.is_none()),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 5b: with duplicate refuge ids the refuge id is ambiguous and must not be
    // attached to a template issue.
    let mut req = three_people();
    req.refuges[0].template = PlanInput::Declared(custom("not a template", 800));
    let dup = req.refuges[0].clone();
    req.refuges.push(dup);
    match &analyze(&req).refuges[0].normalized {
        PlanFact::Invalid(issues) => assert!(
            issues
                .iter()
                .any(|i| i.code == PlanIssueCode::InvalidTemplate
                    && i.refuge.is_none()
                    && i.input_index == Some(0)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 6: unsupported dependency on group index 1.
    let mut req = three_people();
    entered(&mut req.groups)[1].origin =
        PlanInput::Declared(PlanSeedOrigin::Unsupported(PlanDependency::SeatGrown));
    match &analyze(&req).refuges[0].creator {
        PlanFact::Unavailable(issues) => assert!(
            issues
                .iter()
                .any(|i| i.code == PlanIssueCode::UnsupportedDependency
                    && i.field == "groups.origin"
                    && i.input_index == Some(1)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 6b: an unentered group list is reported under its own field.
    let mut req = three_people();
    req.groups = PlanInput::Unentered;
    match &analyze(&req).counts.groups {
        PlanFact::Incomplete(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::Missing
                && i.field == "groups"
                && i.input_index.is_none()),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // 7: a duplicated refuge name carries the second refuge's index.
    let mut req = three_people();
    req.refuges[0].name = PlanInput::Declared(Some("Family".into()));
    let mut other = req.refuges[0].clone();
    other.id = PlanId(1_001);
    req.refuges.push(other);
    match &analyze(&req).refuges[1].normalized {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::DuplicateName
                && i.refuge == Some(PlanId(1_001))
                && i.input_index == Some(1)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    // §5/§2: missing role holdings or a missing seat binding stay Incomplete, never Invalid.
    let mut missing_holdings = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut missing_holdings.roles)[1].held_groups = PlanInput::Unentered;
    incomplete(&analyze(&missing_holdings).refuges[0].creator);
    let mut missing_binding = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut missing_binding.roles)[1].held_groups = PlanInput::Declared(vec![group(1)]);
    entered(&mut missing_binding.seats)[1].group = PlanInput::Unentered;
    incomplete(&analyze(&missing_binding).refuges[0].creator);
    // §2: a single refuge with a unique id is named by its issues.
    let mut one = request(custom("wsh(pk(@0))", 800), 1);
    one.refuges[0].name = PlanInput::Declared(Some(String::new()));
    match &analyze(&one).counts.refuges {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.field == "refuges.name"
                && i.input_index == Some(0)
                && i.refuge == Some(PlanId(1_000))),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn w14s2_plan_invalid() {
    let complete = request(custom("wsh(pk(@0))", 800), 1);
    let control = analyze(&complete);
    assert_eq!(path_sets(&control.refuges[0]), vec![(vec![seat(0)], 1)]);
    let mut req = complete.clone();
    entered(&mut req.people).push(PlanPerson {
        id: PlanId(300),
        name: "second".into(),
    });
    invalid(&analyze(&req).counts.people, PlanIssueCode::DuplicateId);
    let mut req = complete.clone();
    entered(&mut req.people).push(PlanPerson {
        id: PlanId(301),
        name: "alice".into(),
    });
    invalid(&analyze(&req).counts.people, PlanIssueCode::DuplicateName);
    let mut req = complete.clone();
    let duplicate = entered(&mut req.groups)[0].clone();
    entered(&mut req.groups).push(duplicate);
    invalid(&analyze(&req).counts.groups, PlanIssueCode::DuplicateId);
    let mut req = complete.clone();
    entered(&mut req.seats)[0].typed = 1;
    invalid(&analyze(&req).mappings, PlanIssueCode::InvalidMapping);
    let mut req = complete.clone();
    req.refuges[0].template = PlanInput::Declared(custom("not a template", 800));
    invalid(
        &analyze(&req).refuges[0].normalized,
        PlanIssueCode::InvalidTemplate,
    );
    let mut req = complete.clone();
    req.refuges.clear();
    let result = analyze(&req);
    assert!(result.refuges.is_empty());
    assert_eq!(result.counts.refuges, PlanFact::KnownUnderPlan(0));
    incomplete(&result.layout);

    let mut repeated = complete.clone();
    repeated
        .refuges
        .push(refuge(1_001, custom("wsh(pk(@0))", 800)));
    assert_eq!(analyze(&repeated).counts.paths, PlanFact::KnownUnderPlan(2));
    repeated.refuges[1].template =
        PlanInput::Declared(custom("wsh(and_v(v:pk(@0),older(144)))", 800));
    let result = analyze(&repeated);
    assert_eq!(result.refuges.len(), 2, "do not prune an invalid refuge");
    invalid(
        &result.refuges[1].normalized,
        PlanIssueCode::InvalidTemplate,
    );

    for case in 0..8 {
        let mut req = complete.clone();
        match case {
            0 => {
                let copy = entered(&mut req.roles)[0].clone();
                entered(&mut req.roles).push(copy);
            }
            1 => entered(&mut req.roles)[0].person = PlanId(999),
            2 => entered(&mut req.roles).clear(),
            3 => add_person(&mut req, 301, "bob", PlanRoleKind::Creator, vec![]),
            4 => entered(&mut req.roles).push(PlanRole {
                person: PlanId(300),
                kind: PlanRoleKind::Executor,
                held_groups: PlanInput::Declared(vec![]),
            }),
            5 => add_person(&mut req, 301, "bob", PlanRoleKind::Helper, vec![group(0)]),
            6 => entered(&mut req.people)[0].name = "bad name".into(),
            7 => entered(&mut req.people).push(PlanPerson {
                id: PlanId(301),
                name: "orphan".into(),
            }),
            _ => unreachable!(),
        }
        invalid(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::InvalidPeople,
        );
    }
    for case in 0..5 {
        let mut req = complete.clone();
        match case {
            0 => entered(&mut req.seats)[0].group = PlanInput::Declared(PlanId(999)),
            1 => entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![PlanId(999)]),
            2 => {
                entered(&mut req.roles)[0].held_groups =
                    PlanInput::Declared(vec![group(0), group(0)])
            }
            3 => entered(&mut req.groups)[0].letter = PlanInput::Declared(None),
            4 => entered(&mut req.groups)[0].letter = PlanInput::Declared(Some('Q')),
            _ => unreachable!(),
        }
        invalid(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::InvalidGroups,
        );
    }
    let mut many = complete.clone();
    many.refuges = (0..8)
        .map(|id| refuge(1_000 + id, custom("wsh(pk(@0))", 800)))
        .collect();
    assert_eq!(analyze(&many).counts.paths, PlanFact::KnownUnderPlan(8));
    many.refuges.push(refuge(1_008, custom("wsh(pk(@0))", 800)));
    let result = analyze(&many);
    assert_eq!(result.refuges.len(), 9);
    assert!(matches!(result.layout, PlanFact::Invalid(_)));
    let mut duplicate = complete.clone();
    duplicate.refuges.push(duplicate.refuges[0].clone());
    invalid(
        &analyze(&duplicate).counts.refuges,
        PlanIssueCode::DuplicateId,
    );
    let mut mapping = complete.clone();
    entered(&mut mapping.seats).push(PlanSeat {
        id: seat(1),
        typed: 0,
        group: PlanInput::Declared(group(0)),
    });
    invalid(&analyze(&mapping).mappings, PlanIssueCode::InvalidMapping);
    entered(&mut mapping.seats)[1].typed = 32;
    invalid(&analyze(&mapping).mappings, PlanIssueCode::InvalidMapping);

    // Test the full stored-seat limit across individually valid shapes.
    // A single 33-key multisig would instead fail its own template limit.
    let multi = |start: u8, end: u8| {
        format!(
            "wsh(multi(1,{}))",
            (start..end)
                .map(|i| format!("@{i}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let mut seats32 = request(custom(&multi(0, 16), 800), 32);
    seats32
        .refuges
        .push(refuge(1_001, custom(&multi(16, 32), 801)));
    let result = analyze(&seats32);
    assert_eq!(known(&result.mappings).len(), 32);
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![((0..16).map(seat).collect(), 1)]
    );
    assert_eq!(
        path_sets(&result.refuges[1]),
        vec![((16..32).map(seat).collect(), 1)]
    );
    let mut seats33 = seats32.clone();
    seats33
        .refuges
        .push(refuge(1_002, custom("wsh(pk(@32))", 802)));
    entered(&mut seats33.seats).push(PlanSeat {
        id: seat(32),
        typed: 32,
        group: PlanInput::Declared(group(0)),
    });
    invalid(&analyze(&seats33).mappings, PlanIssueCode::InvalidMapping);

    let branches = |n: u8| {
        let mut text = format!("pk(@{})", n - 1);
        for i in (0..n - 1).rev() {
            text = format!("or_i(pk(@{i}),{text})");
        }
        format!("wsh({text})")
    };
    let units16 = request(custom(&branches(16), 800), 16);
    assert_eq!(
        path_sets(&analyze(&units16).refuges[0]),
        (0..16).map(|i| (vec![seat(i)], 1)).collect::<Vec<_>>()
    );
    let units17 = request(custom(&branches(17), 800), 17);
    invalid(
        &analyze(&units17).refuges[0].normalized,
        PlanIssueCode::InvalidTemplate,
    );

    // Refuge names are unique by exact preserved text; different case is valid.
    let mut names = complete.clone();
    names.refuges[0].name = PlanInput::Declared(Some("Family".into()));
    let mut other = names.refuges[0].clone();
    other.id = PlanId(1_001);
    other.name = PlanInput::Declared(Some("family".into()));
    names.refuges.push(other);
    assert_eq!(analyze(&names).counts.refuges, PlanFact::KnownUnderPlan(2));
    names.refuges[1].name = names.refuges[0].name.clone();
    invalid(
        &analyze(&names).counts.refuges,
        PlanIssueCode::DuplicateName,
    );
    for origin in [
        PlanSeedOrigin::Root {
            origin: PlanOrigin::Current,
        },
        PlanSeedOrigin::RootChild {
            root: PlanId(700),
            origin: PlanOrigin::Current,
            index: PlanIndex::Undetermined,
        },
        PlanSeedOrigin::HotChild {
            parent: group(0),
            origin: PlanOrigin::Current,
            words: 12,
            index: PlanIndex::Undetermined,
        },
    ] {
        let mut req = root_request("wsh(pk(@0))", 1);
        entered(&mut req.groups).push(PlanGroup {
            id: PlanId(999),
            letter: PlanInput::Declared(Some('D')),
            origin: PlanInput::Declared(origin),
        });
        assert!(matches!(
            analyze(&req).refuges[0].creator,
            PlanFact::Invalid(_)
        ));
    }

    // Review r1 s2 I-3 / s1 I-3: heir and cosigner roles need nonempty explicit
    // holdings. Each kind starts from a passing control.
    for kind in [PlanRoleKind::Heir, PlanRoleKind::Cosigner] {
        let mut req = request(custom("wsh(multi(2,@0,@1))", 800), 2);
        entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
        add_person(&mut req, 301, "bob", kind, vec![group(1)]);
        assert!(
            matches!(
                analyze(&req).refuges[0].creator,
                PlanFact::KnownUnderPlan(_)
            ),
            "control {kind:?}"
        );
        entered(&mut req.roles)[1].held_groups = PlanInput::Declared(vec![]);
        invalid(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::InvalidPeople,
        );
    }
    // A missing creator alone: one person with a single non-creator role, so
    // nobody is orphaned and only the creator is absent.
    let mut no_creator = request(custom("wsh(pk(@0))", 800), 1);
    entered(&mut no_creator.roles)[0].kind = PlanRoleKind::Heir;
    invalid(
        &analyze(&no_creator).refuges[0].creator,
        PlanIssueCode::InvalidPeople,
    );
    // A role naming an undeclared person is refused, and no phantom person row
    // appears in a computed table.
    let mut unknown_person = request(custom("wsh(multi(2,@0,@1))", 800), 2);
    entered(&mut unknown_person.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
    entered(&mut unknown_person.roles).push(PlanRole {
        person: PlanId(999),
        kind: PlanRoleKind::Heir,
        held_groups: PlanInput::Declared(vec![group(1)]),
    });
    invalid(
        &analyze(&unknown_person).refuges[0].creator,
        PlanIssueCode::InvalidPeople,
    );
    assert!(!matches!(
        analyze(&unknown_person).refuges[0].alone,
        PlanFact::KnownUnderPlan(_)
    ));
    // Person names refuse each forbidden character, not only whitespace.
    for bad in ["a,b", "a:b", "a#b", "a=b", "a b", ""] {
        let mut req = request(custom("wsh(pk(@0))", 800), 1);
        entered(&mut req.people)[0].name = bad.into();
        invalid(&analyze(&req).counts.people, PlanIssueCode::InvalidPeople);
    }
    // A direct holding of a Root source is refused; the unmodified fixture is the control.
    let mut direct_root = root_request("wsh(multi(2,@0,@1))", 2);
    assert!(matches!(
        analyze(&direct_root).refuges[0].creator,
        PlanFact::KnownUnderPlan(_)
    ));
    entered(&mut direct_root.roles)[1].held_groups =
        PlanInput::Declared(vec![group(0), group(1), PlanId(700)]);
    invalid(
        &analyze(&direct_root).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
    );
    // §5: a RootChild must name a declared Root (undeclared id; a RootChild is not a Root).
    for target in [PlanId(999), group(0)] {
        let mut req = root_request("wsh(multi(2,@0,@1))", 2);
        if let PlanSeedOrigin::RootChild { root, .. } =
            entered(&mut entered(&mut req.groups)[1].origin)
        {
            *root = target;
        }
        invalid_at(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::InvalidRoot,
            "groups.origin",
            1,
        );
    }
    // §5: a RootChild whose root is an Independent or a HotChild group is InvalidRoot.
    let mut ind_root = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut ind_root.groups).push(PlanGroup {
        id: PlanId(900),
        letter: PlanInput::Declared(Some('F')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    if let PlanSeedOrigin::RootChild { root, .. } =
        entered(&mut entered(&mut ind_root.groups)[1].origin)
    {
        *root = PlanId(900);
    }
    invalid_at(
        &analyze(&ind_root).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        1,
    );
    let mut hot_root = root_hot_request();
    if let PlanSeedOrigin::RootChild { root, .. } =
        entered(&mut entered(&mut hot_root.groups)[1].origin)
    {
        *root = group(2);
    }
    invalid_at(
        &analyze(&hot_root).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        1,
    );
}

#[test]
fn w14s2_plan_holds_not_alone() {
    let req = three_people();
    let result = analyze(&req);
    assert_eq!(
        result.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Holds)
    );
    let alone = known(&result.refuges[0].alone);
    assert_eq!(alone[0].person, PlanId(300));
    assert!(!alone[0].signs_nothing);
    assert_eq!(
        alone[0].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::With(vec![PlanId(
            301
        )]))]
    );
    assert_eq!(alone[1].person, PlanId(301));
    assert_eq!(
        alone[1].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::With(vec![PlanId(
            300
        )]))]
    );
}

fn unavailable<T: std::fmt::Debug>(fact: &PlanFact<T>, code: PlanIssueCode) {
    assert!(
        matches!(fact, PlanFact::Unavailable(issues) if !issues.is_empty() && issues.iter().any(|i| i.code == code)),
        "assertion failed: expected unavailable {code:?}, got {fact:?}"
    );
}

fn add_person(req: &mut PlanRequest, id: u64, name: &str, kind: PlanRoleKind, held: Vec<PlanId>) {
    entered(&mut req.people).push(PlanPerson {
        id: PlanId(id),
        name: name.into(),
    });
    entered(&mut req.roles).push(PlanRole {
        person: PlanId(id),
        kind,
        held_groups: PlanInput::Declared(held),
    });
}

fn root_group(id: u64) -> PlanGroup {
    PlanGroup {
        id: PlanId(id),
        letter: PlanInput::Declared(None),
        origin: PlanInput::Declared(PlanSeedOrigin::Root {
            origin: PlanOrigin::Current,
        }),
    }
}

fn root_child(req: &mut PlanRequest, seat_index: usize, root: u64, letter: char) {
    let g = &mut entered(&mut req.groups)[seat_index];
    g.letter = PlanInput::Declared(Some(letter));
    g.origin = PlanInput::Declared(PlanSeedOrigin::RootChild {
        root: PlanId(root),
        origin: PlanOrigin::Current,
        index: PlanIndex::Undetermined,
    });
}

fn root_letters(root: u64, letters: &[char]) -> PlanRootLetters {
    PlanRootLetters {
        root: PlanId(root),
        letters: letters.to_vec(),
    }
}

fn root_request(template: &str, count: u8) -> PlanRequest {
    let mut req = request(custom(template, 800), count);
    entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![]);
    entered(&mut req.groups).push(root_group(700));
    for i in 0..count {
        root_child(&mut req, usize::from(i), 700, char::from(b'B' + i * 2));
    }
    add_person(
        &mut req,
        301,
        "bob",
        PlanRoleKind::Heir,
        (0..count).map(group).collect(),
    );
    req
}

fn root_hot_request() -> PlanRequest {
    let mut req = root_request("wsh(or_i(multi(2,@0,@1),pk(@2)))", 3);
    let hot = &mut entered(&mut req.groups)[2];
    hot.letter = PlanInput::Declared(Some('H'));
    hot.origin = PlanInput::Declared(PlanSeedOrigin::HotChild {
        parent: group(0),
        origin: PlanOrigin::Current,
        words: 12,
        index: PlanIndex::Undetermined,
    });
    entered(&mut req.roles)[1].held_groups = PlanInput::Declared(vec![group(0), group(1)]);
    add_person(
        &mut req,
        302,
        "carol",
        PlanRoleKind::Cosigner,
        vec![group(2)],
    );
    req
}

// The hot-parent fixture of the actual-parity test: group 0 is the hot child
// (letter `hot_letter`) of the unseated Independent parent 999 (letter B), which
// the creator holds; Bob is an Heir holding group 1.
fn hot_parent_request(hot_letter: char) -> PlanRequest {
    let mut req = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    entered(&mut req.groups)[0].letter = PlanInput::Declared(Some(hot_letter));
    entered(&mut req.groups)[0].origin = PlanInput::Declared(PlanSeedOrigin::HotChild {
        parent: PlanId(999),
        origin: PlanOrigin::Current,
        words: 24,
        index: PlanIndex::Declared(0),
    });
    entered(&mut req.groups)[1].letter = PlanInput::Declared(Some('P'));
    entered(&mut req.groups).push(PlanGroup {
        id: PlanId(999),
        letter: PlanInput::Declared(Some('B')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![PlanId(999)]);
    add_person(&mut req, 301, "bob", PlanRoleKind::Heir, vec![group(1)]);
    req
}

#[test]
fn w14s2_plan_regrow() {
    let one = root_request("wsh(pk(@0))", 1);
    let result = analyze(&one);
    assert_eq!(
        result.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Regrow {
            path: 1,
            roots: vec![root_letters(700, &['B'])],
        })
    );
    assert_eq!(
        known(&result.refuges[0].alone)[0].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::Alone)]
    );
    assert_eq!(known(&result.refuges[0].seats)[0].group, group(0));

    let mut two = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut two.groups).push(root_group(701));
    root_child(&mut two, 1, 701, 'D');
    assert_eq!(
        analyze(&two).refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Regrow {
            path: 1,
            roots: vec![root_letters(700, &['B']), root_letters(701, &['D'])],
        })
    );

    let mut threshold = root_request("wsh(multi(2,@0,@1,@2))", 3);
    entered(&mut threshold.groups)[2].origin = PlanInput::Declared(PlanSeedOrigin::Independent);
    entered(&mut threshold.roles)[1].held_groups = PlanInput::Declared(vec![group(0), group(1)]);
    add_person(
        &mut threshold,
        302,
        "carol",
        PlanRoleKind::Cosigner,
        vec![group(2)],
    );
    let result = analyze(&threshold);
    assert_eq!(
        known(&result.refuges[0].alone)[0].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::Alone)]
    );
    assert_eq!(
        result.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::NoHeldSeatOrRegrowPath)
    );

    let mut later = root_request("wsh(or_i(pk(@0),and_v(v:pk(@1),after(1260000))))", 2);
    entered(&mut later.refuges[0].axis).delta_blocks = Some(52_560);
    entered(&mut later.groups)[0].letter = PlanInput::Declared(Some('A'));
    entered(&mut later.groups)[0].origin = PlanInput::Declared(PlanSeedOrigin::Independent);
    entered(&mut later.groups)[1].letter = PlanInput::Declared(Some('B'));
    entered(&mut later.roles)[1].held_groups = PlanInput::Declared(vec![group(1)]);
    add_person(
        &mut later,
        302,
        "carol",
        PlanRoleKind::Cosigner,
        vec![group(0)],
    );
    let result = analyze(&later);
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
    );
    assert_eq!(
        result.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Regrow {
            path: 2,
            roots: vec![root_letters(700, &['B'])],
        })
    );
}

#[test]
fn w14s2_plan_root_hot() {
    let complete = root_hot_request();
    let result = analyze(&complete);
    assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(4));
    assert_eq!(
        result.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Regrow {
            path: 1,
            roots: vec![root_letters(700, &['B', 'D'])],
        })
    );
    let alone = known(&result.refuges[0].alone);
    assert_eq!(
        alone[0].cells,
        vec![
            PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
            PlanFact::KnownUnderPlan(PlanAloneCell::Never),
        ]
    );
    assert_eq!(
        alone[2].cells,
        vec![
            PlanFact::KnownUnderPlan(PlanAloneCell::Never),
            PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
        ]
    );
    // The creator's root-derived B,D satisfy the cold path, but do not supply H.
    assert_eq!(
        known(&result.refuges[0].needs)[0].from_roots,
        vec![root_letters(700, &['B', 'D'])]
    );
    for (held, expected) in [
        (vec![group(0)], PlanAloneCell::With(vec![PlanId(300)])),
        (vec![group(2)], PlanAloneCell::Never),
    ] {
        let mut req = complete.clone();
        entered(&mut req.roles)[1].held_groups = PlanInput::Declared(held);
        add_person(
            &mut req,
            303,
            "dana",
            PlanRoleKind::Heir,
            vec![group(0), group(1)],
        );
        assert_eq!(
            known(&analyze(&req).refuges[0].alone)[1].cells,
            vec![
                PlanFact::KnownUnderPlan(expected),
                PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
            ]
        );
    }
    for group_index in [0, 2, 3] {
        let mut req = complete.clone();
        entered(&mut req.groups)[group_index].origin = PlanInput::Unentered;
        let result = analyze(&req);
        incomplete(&result.refuges[0].alone);
        incomplete(&result.refuges[0].creator);
        assert_eq!(
            path_sets(&result.refuges[0]),
            vec![(vec![seat(0), seat(1)], 2), (vec![seat(2)], 1)]
        );
    }
    for dependency in [
        PlanDependency::SeatGrown,
        PlanDependency::Grandchild,
        PlanDependency::OwnRoot,
    ] {
        let mut req = complete.clone();
        entered(&mut req.groups)[0].origin =
            PlanInput::Declared(PlanSeedOrigin::Unsupported(dependency));
        unavailable(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::UnsupportedDependency,
        );
    }
    let mut unused = complete.clone();
    entered(&mut unused.groups).push(root_group(701));
    invalid(
        &analyze(&unused).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
    );

    // The public graph preserves the same structural hot boundary as create.
    // These are valid scripts, so holder refusal must not erase their paths.
    for (text, count) in [
        ("wsh(multi(2,@0,@1,@2))", 3),
        ("wsh(or_i(pk(@0),multi(2,@1,@2)))", 3),
        ("wsh(and_v(v:pk(@0),or_i(pk(@1),pk(@2))))", 3),
        ("wsh(thresh(2,pk(@0),a:or_d(pk(@2),pk(@1)),s:pk(@3)))", 4),
    ] {
        for pending_letter in [false, true] {
            let mut req = complete.clone();
            req.refuges[0].template = PlanInput::Declared(custom(text, 800));
            if count == 4 {
                entered(&mut req.seats).push(PlanSeat {
                    id: seat(3),
                    typed: 3,
                    group: PlanInput::Declared(group(3)),
                });
                entered(&mut req.groups).push(PlanGroup {
                    id: group(3),
                    letter: PlanInput::Declared(Some('F')),
                    origin: PlanInput::Declared(PlanSeedOrigin::Independent),
                });
            }
            if pending_letter {
                entered(&mut req.groups)[2].letter = PlanInput::Declared(None);
            } else if let PlanSeedOrigin::HotChild { index, .. } =
                entered(&mut entered(&mut req.groups)[2].origin)
            {
                *index = PlanIndex::Declared(0);
            }
            let result = analyze(&req);
            known(&result.refuges[0].normalized);
            assert!(!known(&result.refuges[0].paths).is_empty());
            assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(count + 1));
            invalid(&result.refuges[0].seats, PlanIssueCode::InvalidHot);
            invalid(&result.refuges[0].alone, PlanIssueCode::InvalidHot);
            invalid(&result.refuges[0].needs, PlanIssueCode::InvalidHot);
            invalid(&result.refuges[0].creator, PlanIssueCode::InvalidHot);
            if let PlanFact::Invalid(issues) = &result.refuges[0].creator {
                assert!(issues.iter().any(|i| i.code == PlanIssueCode::InvalidHot
                    && i.field == "groups.origin"
                    && i.input_index == Some(2)
                    && i.refuge == Some(PlanId(1_000))));
            }
        }
    }
    let mut repeated_hot = complete.clone();
    repeated_hot
        .refuges
        .push(refuge(1_001, custom("wsh(pk(@2))", 801)));
    let result = analyze(&repeated_hot);
    assert_eq!(result.counts.paths, PlanFact::KnownUnderPlan(3));
    for r in &result.refuges {
        invalid(&r.creator, PlanIssueCode::InvalidHot);
    }
    let mut unseated = complete;
    unseated.refuges[0].template = PlanInput::Declared(custom("wsh(multi(2,@0,@1))", 800));
    entered(&mut unseated.seats).remove(0);
    entered(&mut unseated.seats)[0].typed = 0;
    entered(&mut unseated.seats)[1].typed = 1;
    invalid(
        &analyze(&unseated).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
    );

    // Review r1 s2 I-3 / s1 I-3: root-made letters keep the T6 cosigner/no-role
    // restrictions. A heir holding the root-made seat is the passing control.
    for kind in [PlanRoleKind::Heir, PlanRoleKind::Cosigner] {
        let mut split = root_request("wsh(multi(2,@0,@1))", 2);
        entered(&mut split.roles)[1].held_groups = PlanInput::Declared(vec![group(1)]);
        add_person(&mut split, 302, "carol", kind, vec![group(0)]);
        let creator = &analyze(&split).refuges[0].creator;
        if kind == PlanRoleKind::Cosigner {
            invalid(creator, PlanIssueCode::InvalidRoot);
        } else {
            assert!(
                matches!(creator, PlanFact::KnownUnderPlan(_)),
                "{creator:?}"
            );
        }
    }
    // The only non-creator role becomes a cosigner holding both root children.
    let mut all_cosigner = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut all_cosigner.roles)[1].kind = PlanRoleKind::Cosigner;
    invalid(
        &analyze(&all_cosigner).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
    );
    // A root-made seat that no role lists is refused at groups.origin of that group.
    let mut unlisted = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut unlisted.roles)[1].held_groups = PlanInput::Declared(vec![group(0)]);
    invalid_at(
        &analyze(&unlisted).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        1,
    );
    // Bob becomes an executor holding nothing: both root-made seats are listed by nobody.
    let mut nobody = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut nobody.roles)[1].kind = PlanRoleKind::Executor;
    entered(&mut nobody.roles)[1].held_groups = PlanInput::Declared(vec![]);
    invalid(
        &analyze(&nobody).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
    );
    // At most one hot child: a second hot child group is refused.
    let mut two_hot = request(custom("wsh(or_i(pk(@0),or_i(pk(@1),pk(@2))))", 800), 3);
    entered(&mut two_hot.groups)[1] = PlanGroup {
        id: group(1),
        letter: PlanInput::Declared(Some('H')),
        origin: PlanInput::Declared(PlanSeedOrigin::HotChild {
            parent: group(0),
            origin: PlanOrigin::Current,
            words: 12,
            index: PlanIndex::Declared(0),
        }),
    };
    entered(&mut two_hot.groups)[2] = PlanGroup {
        id: group(2),
        letter: PlanInput::Declared(Some('I')),
        origin: PlanInput::Declared(PlanSeedOrigin::HotChild {
            parent: group(0),
            origin: PlanOrigin::Current,
            words: 24,
            index: PlanIndex::Declared(0),
        }),
    };
    entered(&mut two_hot.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
    // Control: one hot child only is accepted.
    let mut one_hot = two_hot.clone();
    entered(&mut one_hot.groups)[2].origin = PlanInput::Declared(PlanSeedOrigin::Independent);
    entered(&mut one_hot.groups)[2].letter = PlanInput::Declared(Some('C'));
    assert!(
        matches!(
            analyze(&one_hot).refuges[0].creator,
            PlanFact::KnownUnderPlan(_)
        ),
        "{:?}",
        analyze(&one_hot).refuges[0].creator
    );
    invalid(
        &analyze(&two_hot).refuges[0].creator,
        PlanIssueCode::InvalidHot,
    );
    // The hot letter must differ from every other occupied letter: from a non-parent
    // occupied letter (D is group 1's letter here)...
    let mut collide = root_hot_request();
    entered(&mut collide.groups)[2].letter = PlanInput::Declared(Some('D'));
    invalid(
        &analyze(&collide).refuges[0].creator,
        PlanIssueCode::InvalidHot,
    );
    // ...and from its UNSEATED independent parent's letter; letter M is the control.
    invalid(
        &analyze(&hot_parent_request('B')).refuges[0].creator,
        PlanIssueCode::InvalidHot,
    );
    // §5: a Root has no letter and never fills a seat; each alone is InvalidRoot at the Root.
    let mut root_letter = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut root_letter.groups)[2].letter = PlanInput::Declared(Some('F'));
    invalid_at(
        &analyze(&root_letter).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        2,
    );
    let mut root_seated = root_request("wsh(multi(3,@0,@1,@2))", 3);
    entered(&mut root_seated.groups).remove(2);
    entered(&mut root_seated.seats)[2].group = PlanInput::Declared(PlanId(700));
    entered(&mut root_seated.roles)[1].held_groups = PlanInput::Declared(vec![group(0), group(1)]);
    invalid_at(
        &analyze(&root_seated).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        2,
    );
    // §5: a HotChild parent must be a declared Independent or seated RootChild.
    let mut no_parent = hot_parent_request('M');
    entered(&mut no_parent.groups).pop();
    entered(&mut no_parent.roles)[0].held_groups = PlanInput::Declared(vec![]);
    invalid_at(
        &analyze(&no_parent).refuges[0].creator,
        PlanIssueCode::InvalidHot,
        "groups.origin",
        0,
    );
    let mut root_parent = root_hot_request();
    if let PlanSeedOrigin::HotChild { parent, .. } =
        entered(&mut entered(&mut root_parent.groups)[2].origin)
    {
        *parent = PlanId(700);
    }
    invalid_at(
        &analyze(&root_parent).refuges[0].creator,
        PlanIssueCode::InvalidHot,
        "groups.origin",
        2,
    );
}

#[test]
fn w14s2_plan_pending_indices() {
    let complete = root_hot_request();
    let pending = analyze(&complete);
    assert_eq!(
        path_sets(&pending.refuges[0]),
        vec![(vec![seat(0), seat(1)], 2), (vec![seat(2)], 1)]
    );
    assert_eq!(pending.counts.groups, PlanFact::KnownUnderPlan(4));
    let mut selected = complete.clone();
    for (position, index) in [(0, 274_124), (1, 274_125)] {
        if let PlanSeedOrigin::RootChild { index: value, .. } =
            entered(&mut entered(&mut selected.groups)[position].origin)
        {
            *value = PlanIndex::Declared(index);
        }
    }
    if let PlanSeedOrigin::HotChild { index, .. } =
        entered(&mut entered(&mut selected.groups)[2].origin)
    {
        *index = PlanIndex::Declared(15);
    }
    let chosen = analyze(&selected);
    assert_eq!(chosen.refuges[0].alone, pending.refuges[0].alone);
    assert_ne!(chosen.basis, pending.basis);
    let mut earlier = complete.clone();
    if let PlanSeedOrigin::RootChild { origin, .. } =
        entered(&mut entered(&mut earlier.groups)[0].origin)
    {
        *origin = PlanOrigin::Earlier;
    }
    assert_ne!(analyze(&earlier).basis, pending.basis);
    assert_eq!(analyze(&earlier).refuges[0].alone, pending.refuges[0].alone);

    for (first, second, origin) in [
        (
            PlanIndex::Undetermined,
            PlanIndex::Undetermined,
            PlanOrigin::Current,
        ),
        (
            PlanIndex::Declared(274_124),
            PlanIndex::Undetermined,
            PlanOrigin::Current,
        ),
        (
            PlanIndex::Declared(274_124),
            PlanIndex::Declared(274_125),
            PlanOrigin::Current,
        ),
        (
            PlanIndex::Undetermined,
            PlanIndex::Undetermined,
            PlanOrigin::Earlier,
        ),
    ] {
        let mut req = complete.clone();
        let groups = entered(&mut req.groups);
        groups[0].origin = PlanInput::Declared(PlanSeedOrigin::RootChild {
            root: PlanId(700),
            origin: PlanOrigin::Current,
            index: first,
        });
        groups[1].letter = PlanInput::Declared(Some('B'));
        groups[1].origin = PlanInput::Declared(PlanSeedOrigin::RootChild {
            root: PlanId(700),
            origin,
            index: second,
        });
        let result = analyze(&req);
        invalid(&result.refuges[0].creator, PlanIssueCode::InvalidRoot);
        if let PlanFact::Invalid(issues) = &result.refuges[0].creator {
            assert!(
                issues
                    .iter()
                    .any(|i| i.code == PlanIssueCode::InvalidRoot && i.input_index == Some(1))
            );
        }
        assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(4));
    }
    for bad_index in [274_123, 278_220] {
        let mut req = complete.clone();
        if let PlanSeedOrigin::RootChild { index, .. } =
            entered(&mut entered(&mut req.groups)[0].origin)
        {
            *index = PlanIndex::Declared(bad_index);
        }
        invalid(
            &analyze(&req).refuges[0].creator,
            PlanIssueCode::InvalidRoot,
        );
    }
    // Review r1 s1 I-2: two child groups of one root with DIFFERENT letters (B, D)
    // may not claim the same deterministic (root, 24 words, index) child. The
    // distinct-index fixture is the passing control.
    let mut distinct = complete.clone();
    let mut same_child = complete.clone();
    for (position, distinct_index) in [(0, 274_124), (1, 274_125)] {
        entered(&mut distinct.groups)[position].origin =
            PlanInput::Declared(PlanSeedOrigin::RootChild {
                root: PlanId(700),
                origin: PlanOrigin::Current,
                index: PlanIndex::Declared(distinct_index),
            });
        entered(&mut same_child.groups)[position].origin =
            PlanInput::Declared(PlanSeedOrigin::RootChild {
                root: PlanId(700),
                origin: PlanOrigin::Current,
                index: PlanIndex::Declared(274_124),
            });
    }
    assert_eq!(
        analyze(&distinct).refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Regrow {
            path: 1,
            roots: vec![root_letters(700, &['B', 'D'])],
        })
    );
    invalid_at(
        &analyze(&same_child).refuges[0].creator,
        PlanIssueCode::InvalidRoot,
        "groups.origin",
        1,
    );
    // Review r1 s2 I-3: both edges of the Walk-2b window, including the last legal
    // index 278219.
    for (index, ok) in [
        (274_124u32, true),
        (278_219, true),
        (274_123, false),
        (278_220, false),
    ] {
        let mut req = root_request("wsh(pk(@0))", 1);
        if let PlanSeedOrigin::RootChild { index: i, .. } =
            entered(&mut entered(&mut req.groups)[0].origin)
        {
            *i = PlanIndex::Declared(index);
        }
        let creator = &analyze(&req).refuges[0].creator;
        if ok {
            assert!(
                matches!(creator, PlanFact::KnownUnderPlan(_)),
                "{index}: {creator:?}"
            );
        } else {
            invalid(creator, PlanIssueCode::InvalidRoot);
        }
    }
    // Root masks are disjoint by letter: two roots may not both claim letter B.
    for (letter, ok) in [('D', true), ('B', false)] {
        let mut two_roots = root_request("wsh(multi(2,@0,@1))", 2);
        entered(&mut two_roots.groups).push(root_group(701));
        root_child(&mut two_roots, 1, 701, letter);
        let creator = &analyze(&two_roots).refuges[0].creator;
        if ok {
            assert!(
                matches!(creator, PlanFact::KnownUnderPlan(_)),
                "{letter}: {creator:?}"
            );
        } else {
            invalid(creator, PlanIssueCode::InvalidRoot);
        }
    }
    // An independent group may not reuse a root-made letter (B) on this card.
    for (letter, ok) in [('E', true), ('B', false)] {
        let mut reuse = root_request("wsh(multi(2,@0,@1))", 2);
        entered(&mut reuse.groups)[1].origin = PlanInput::Declared(PlanSeedOrigin::Independent);
        entered(&mut reuse.groups)[1].letter = PlanInput::Declared(Some(letter));
        entered(&mut reuse.roles)[0].held_groups = PlanInput::Declared(vec![group(1)]);
        let creator = &analyze(&reuse).refuges[0].creator;
        if ok {
            assert!(
                matches!(creator, PlanFact::KnownUnderPlan(_)),
                "{letter}: {creator:?}"
            );
        } else {
            invalid(creator, PlanIssueCode::InvalidRoot);
        }
    }
    // A root child letter is B..P: letter A is refused.
    for (letter, ok) in [('B', true), ('A', false)] {
        let mut req = root_request("wsh(pk(@0))", 1);
        entered(&mut req.groups)[0].letter = PlanInput::Declared(Some(letter));
        let creator = &analyze(&req).refuges[0].creator;
        if ok {
            assert!(
                matches!(creator, PlanFact::KnownUnderPlan(_)),
                "{letter}: {creator:?}"
            );
        } else {
            invalid(creator, PlanIssueCode::InvalidRoot);
        }
    }
    for (words, index, letter) in [(13, 0, Some('H')), (12, 16, Some('H')), (12, 0, Some('B'))] {
        let mut req = complete.clone();
        let hot = &mut entered(&mut req.groups)[2];
        hot.letter = PlanInput::Declared(letter);
        hot.origin = PlanInput::Declared(PlanSeedOrigin::HotChild {
            parent: group(0),
            origin: PlanOrigin::Current,
            words,
            index: PlanIndex::Declared(index),
        });
        invalid(&analyze(&req).refuges[0].creator, PlanIssueCode::InvalidHot);
    }
    let mut req = complete.clone();
    entered(&mut req.groups)[2].letter = PlanInput::Declared(None);
    assert_eq!(analyze(&req).refuges[0].alone, pending.refuges[0].alone);

    let mut shared = root_request("wsh(multi(2,@0,@1))", 2);
    entered(&mut shared.seats)[1].group = PlanInput::Declared(group(0));
    entered(&mut shared.groups).remove(1);
    entered(&mut shared.roles)[1].held_groups = PlanInput::Declared(vec![group(0)]);
    let result = analyze(&shared);
    assert_eq!(result.counts.groups, PlanFact::KnownUnderPlan(2));
    assert_eq!(
        known(&result.refuges[0].alone)[1].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::Alone)]
    );
    assert_eq!(
        known(&result.refuges[0].needs)[1].held_groups,
        vec![group(0)]
    );
}

#[test]
fn w14s2_plan_timing() {
    use mr_codec::api::typed::Opens;
    let mut timed = request(
        custom(
            "wsh(or_i(and_v(v:pk(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))",
            800,
        ),
        2,
    );
    entered(&mut timed.refuges[0].axis).delta_blocks = Some(52_560);
    let result = analyze(&timed);
    assert_eq!(
        known(&result.refuges[0].timing).epoch,
        PlanEpoch::Selected(0)
    );
    for (path, block) in known(&result.refuges[0].paths)
        .iter()
        .zip([1_260_000, 1_312_560])
    {
        assert_eq!(
            path.conditions,
            vec![PlanCondition::Height {
                block,
                reached: false
            }]
        );
    }
    entered(&mut timed.tip).height = 1_260_000;
    let result = analyze(&timed);
    assert_eq!(
        known(&result.refuges[0].timing).epoch,
        PlanEpoch::Selected(1)
    );
    for (path, block) in known(&result.refuges[0].paths)
        .iter()
        .zip([1_312_560, 1_365_120])
    {
        assert_eq!(
            path.conditions,
            vec![PlanCondition::Height {
                block,
                reached: false
            }]
        );
    }
    let mut req = request(custom("wsh(and_v(v:pk(@0),after(1250100)))", 800), 1);
    entered(&mut req.refuges[0].axis).delta_blocks = Some(52_560);
    entered(&mut req.policy).min_lead_days = 0;
    let result = analyze(&req);
    let paths = known(&result.refuges[0].paths);
    assert_eq!(
        paths[0].conditions,
        vec![PlanCondition::Height {
            block: 1_250_100,
            reached: false
        }]
    );
    assert_eq!(
        paths[0].opens,
        vec![Opens::Band {
            block: 1_250_100,
            early: "2027-01-15".into(),
            late: "2027-01-16".into(),
        }]
    );
    entered(&mut req.tip).height = 1_250_100;
    let result = analyze(&req);
    // The height deadline at the tip is past (E90), so the plan answers epoch 1.
    assert_eq!(
        known(&result.refuges[0].paths)[0].conditions,
        vec![PlanCondition::Height {
            block: 1_302_660,
            reached: false
        }]
    );
    assert_eq!(
        known(&result.refuges[0].paths)[0].opens,
        vec![Opens::Band {
            block: 1_302_660,
            early: "2027-12-28".into(),
            late: "2028-02-02".into(),
        }]
    );
    for (encoded, condition, display) in [
        (
            144,
            PlanCondition::WaitBlocks(144),
            "144 blocks (21 to 27 hours)",
        ),
        (
            4_194_305,
            PlanCondition::WaitSeconds(512),
            "less than 1 hour",
        ),
    ] {
        let req = request(
            custom(&format!("wsh(and_v(v:pk(@0),older({encoded})))"), 800),
            1,
        );
        let result = analyze(&req);
        assert_eq!(
            known(&result.refuges[0].paths)[0].conditions,
            vec![condition]
        );
        assert_eq!(
            known(&result.refuges[0].paths)[0].opens,
            vec![Opens::AfterEachDeposit(display.into())]
        );
        assert_eq!(known(&result.refuges[0].timing).delta_blocks_duration, None);
        assert_eq!(
            known(&result.refuges[0].timing).delta_seconds_duration,
            None
        );
    }
    let mut no_axis = request(custom("wsh(pk(@0))", 800), 1);
    entered(&mut no_axis.policy).min_lead_days = u32::MAX;
    let result = analyze(&no_axis);
    assert_eq!(
        known(&result.refuges[0].timing).epoch,
        PlanEpoch::Selected(0)
    );
    assert_eq!(known(&result.layout).lead_blocks, i64::from(u32::MAX) * 144);
    assert_eq!(
        known(&result.layout).lead_seconds,
        i64::from(u32::MAX) * 86_400
    );

    let mut combined = request(
        custom(
            "wsh(or_i(and_v(v:pk(@0),and_v(v:after(1250100),older(144))),and_v(v:pk(@1),and_v(v:after(1800000100),older(4194305)))))",
            800,
        ),
        2,
    );
    entered(&mut combined.policy).min_lead_days = 0;
    entered(&mut combined.refuges[0].axis).delta_blocks = Some(52_560);
    entered(&mut combined.refuges[0].axis).delta_seconds = Some(31_536_000);
    let result = analyze(&combined);
    let paths = known(&result.refuges[0].paths);
    assert_eq!(paths.len(), 2);
    assert_eq!(
        paths[0].conditions,
        vec![
            PlanCondition::Height {
                block: 1_250_100,
                reached: false
            },
            PlanCondition::WaitBlocks(144)
        ]
    );
    assert_eq!(
        paths[1].conditions,
        vec![
            PlanCondition::Time {
                seconds: 1_800_000_100,
                reached: false
            },
            PlanCondition::WaitSeconds(512)
        ]
    );
    assert_eq!(
        paths[0].opens.last(),
        Some(&Opens::AfterEachDeposit(
            "144 blocks (21 to 27 hours)".into()
        ))
    );
    assert_eq!(
        paths[1].opens,
        vec![
            Opens::TimeLock("2027-01-15".into()),
            Opens::AfterEachDeposit("less than 1 hour".into())
        ]
    );
    let timing = known(&result.refuges[0].timing);
    assert_eq!(
        timing.delta_blocks_duration,
        Some("1 epoch ≈ 347 … 383 days".into())
    );
    assert_eq!(
        timing.delta_seconds_duration,
        Some("1 epoch ≈ 365.0 days".into())
    );

    // Signet's discrepancy is a warning; consent never admits an impossible tip.
    let expected = mr_codec::tip::check_tip(
        Network::Signet,
        mr_codec::eval::Tip {
            height: i64::from(Q.height),
            time: i64::from(Q.median_time),
        },
        mr_codec::tip::TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(result.notes, expected.lines);
    for accept in [false, true] {
        let mut req = combined.clone();
        entered(&mut req.policy).accept_tip = accept;
        assert_eq!(analyze(&req).notes, result.notes);
        entered(&mut req.tip).median_time = 1_598_918_399;
        invalid(&analyze(&req).tip, PlanIssueCode::InvalidTip);
        entered(&mut req.tip).median_time = Q.median_time;
        entered(&mut req.tip).height = 500_000_000;
        invalid(&analyze(&req).tip, PlanIssueCode::InvalidTip);
    }

    // Review r1 s2 I-4: accept_tip is consent for a refusable discrepancy, never
    // unconditional approval. On Main, a tip 200 days off the 10-minute extrapolation
    // from the 840000 anchor needs the consent.
    let mut main_tip = request(custom("wsh(pk(@0))", 800), 1);
    main_tip.tip = PlanInput::Declared(PlanTip {
        id: PlanId(900),
        height: 900_000,
        median_time: 1_766_851_767,
    });
    entered(&mut main_tip.policy).accept_tip = false;
    invalid(
        &analyze_on(&main_tip, Network::Main).tip,
        PlanIssueCode::InvalidTip,
    );
    entered(&mut main_tip.policy).accept_tip = true;
    let consented = analyze_on(&main_tip, Network::Main);
    assert!(
        matches!(consented.tip, PlanFact::KnownUnderPlan(_)),
        "{:?}",
        consented.tip
    );
    assert!(!consented.notes.is_empty());
    // A tip below the mainnet anchor is never overridable.
    let mut below_anchor = main_tip.clone();
    below_anchor.tip = PlanInput::Declared(PlanTip {
        id: PlanId(900),
        height: 100_000,
        median_time: 1_400_000_000,
    });
    invalid(
        &analyze_on(&below_anchor, Network::Main).tip,
        PlanIssueCode::InvalidTip,
    );

    // Review r1 s2 I-7, FIX timelock-mtp-strict: a time lock equal to the tip's median
    // time is not reached (BIP 113: nLockTime below the tip's median time past) and
    // stays in Opens.
    let mut time_lock = request(custom("wsh(and_v(v:pk(@0),after(1800000000)))", 800), 1);
    entered(&mut time_lock.refuges[0].axis).delta_seconds = Some(31_536_000);
    entered(&mut time_lock.refuges[0].axis).epochs = true;
    entered(&mut time_lock.policy).min_lead_days = 0;
    let result = analyze(&time_lock);
    let path = &known(&result.refuges[0].paths)[0];
    assert_eq!(
        path.conditions,
        vec![PlanCondition::Time {
            seconds: 1_800_000_000,
            reached: false
        }],
        "{path:?}"
    );
    assert_eq!(
        path.opens,
        vec![Opens::TimeLock("2027-01-15".into())],
        "{:?}",
        path.opens
    );
    // Conditions keep the strongest (largest) lock of each kind, and Opens shows the
    // larger converted wait.
    let one = request(custom("wsh(and_v(v:pk(@0),older(288)))", 800), 1);
    let both = request(
        custom("wsh(and_v(v:pk(@0),and_v(v:older(144),older(288))))", 800),
        1,
    );
    let small = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    let (one, both, small) = (analyze(&one), analyze(&both), analyze(&small));
    let path_one = &known(&one.refuges[0].paths)[0];
    let path_both = &known(&both.refuges[0].paths)[0];
    let path_small = &known(&small.refuges[0].paths)[0];
    assert_eq!(path_both.conditions, vec![PlanCondition::WaitBlocks(288)]);
    assert_eq!(path_both.opens, path_one.opens);
    assert_ne!(path_both.opens, path_small.opens);
    // A time wait displays its decoded seconds: older(4194304 + 20) is 20 units of
    // 512 seconds = 10240 seconds, not 20 seconds.
    let req = request(custom("wsh(and_v(v:pk(@0),older(4194324)))", 800), 1);
    let result = analyze(&req);
    let path = &known(&result.refuges[0].paths)[0];
    assert_eq!(path.conditions, vec![PlanCondition::WaitSeconds(10_240)]);
    assert_eq!(path.opens.len(), 1);
    match &path.opens[0] {
        Opens::AfterEachDeposit(text) => assert!(
            text.contains("2 hours") || text.contains("3 hours") || text.contains("2.8"),
            "{text}"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn w14s2_plan_no_epoch() {
    let mut req = request(custom("wsh(and_v(v:pk(@0),after(499999999)))", 800), 1);
    entered(&mut req.refuges[0].axis).delta_blocks = Some(52_560);
    entered(&mut req.tip).height = 499_999_999;
    let result = analyze(&req);
    assert_eq!(
        known(&result.refuges[0].timing).epoch,
        PlanEpoch::NoQualifyingEpoch
    );
    unavailable(&result.refuges[0].paths, PlanIssueCode::NoQualifyingEpoch);
    match &result.refuges[0].paths {
        PlanFact::Unavailable(issues) => assert!(
            issues
                .iter()
                .any(|i| i.code == PlanIssueCode::NoQualifyingEpoch
                    && i.refuge == Some(PlanId(1_000))
                    && i.field == "refuges"
                    && i.input_index == Some(0)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    unavailable(&result.refuges[0].creator, PlanIssueCode::NoQualifyingEpoch);
    assert_eq!(result.counts.people, PlanFact::KnownUnderPlan(1));
    req.tip = PlanInput::Unentered;
    incomplete(&analyze(&req).refuges[0].timing);
    req.tip = PlanInput::Declared(PlanTip {
        height: 500_000_000,
        ..Q
    });
    invalid(&analyze(&req).tip, PlanIssueCode::InvalidTip);
    req.tip = PlanInput::Declared(Q);
    req.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(801),
        text: "shift:-1".into(),
    }));
    let control = analyze(&req);
    let normalized = known(&control.refuges[0].normalized);
    assert_eq!(normalized.slot_count, 2);
    assert_eq!(normalized.rows, vec!["shift:-1"]);
    // One unit: valid width reaches the member's height-range check.
    req.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(801),
        text: "shift:1".into(),
    }));
    let result = analyze(&req);
    invalid(&result.refuges[0].normalized, PlanIssueCode::InvalidRows);
    if let PlanFact::Invalid(issues) = &result.refuges[0].normalized {
        assert!(issues.iter().any(|issue| {
            issue.code == PlanIssueCode::InvalidRows
                && issue.source == Some(PlanId(801))
                && issue.line == Some(1)
        }));
    }
}

#[test]
fn w14s2_plan_limits() {
    let keys = (1..16)
        .map(|i| format!("s:pk(@{i})"))
        .collect::<Vec<_>>()
        .join(",");
    let req = request(custom(&format!("wsh(thresh(8,pk(@0),{keys}))"), 800), 16);
    let result = analyze(&req);
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![((0..16).map(seat).collect(), 8)]
    );
    assert_eq!(
        known(&result.refuges[0].alone)[0].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::Alone)]
    );
    let keys = (2..17)
        .map(|i| format!("s:pk(@{i})"))
        .collect::<Vec<_>>()
        .join(",");
    let mut req = request(
        custom(
            &format!("wsh(and_v(v:pk(@0),thresh(8,pk(@1),{keys})))"),
            801,
        ),
        17,
    );
    req.people = PlanInput::Declared(vec![]);
    req.roles = PlanInput::Declared(vec![]);
    let g = |r: std::ops::RangeInclusive<u8>| r.map(group).collect::<Vec<_>>();
    add_person(&mut req, 300, "alice", PlanRoleKind::Creator, g(0..=0));
    add_person(&mut req, 301, "bob", PlanRoleKind::Cosigner, g(1..=8));
    add_person(&mut req, 302, "carol", PlanRoleKind::Cosigner, g(0..=7));
    add_person(&mut req, 303, "dave", PlanRoleKind::Cosigner, g(0..=8));
    let result = analyze(&req);
    let rows = known(&result.refuges[0].alone);
    let cell = |i: usize| known(&rows[i].cells[0]).clone();
    assert_eq!(cell(3), PlanAloneCell::Alone); // mandatory seat + 8 of 16
    assert_eq!(cell(1), PlanAloneCell::With(vec![PlanId(300)])); // 8 of 16, no mandatory seat
    assert_eq!(cell(2), PlanAloneCell::With(vec![PlanId(301)])); // mandatory seat + 7 of 16
    assert_eq!(cell(0), PlanAloneCell::With(vec![PlanId(301)])); // mandatory seat only
    let keys = (1..15)
        .map(|i| format!("s:pk(@{i})"))
        .collect::<Vec<_>>()
        .join(",");
    let req = request(
        custom(&format!("wsh(thresh(8,pk(@0),{keys},sln:older(144)))"), 800),
        15,
    );
    let result = analyze(&req);
    let paths = known(&result.refuges[0].paths);
    assert_eq!(paths.len(), 2);
    let lockless = paths.iter().find(|p| p.conditions.is_empty()).unwrap();
    let waiting = paths.iter().find(|p| !p.conditions.is_empty()).unwrap();
    assert_eq!(lockless.quorum, 8);
    assert_eq!(waiting.quorum, 7);
    assert_eq!(waiting.conditions, vec![PlanCondition::WaitBlocks(144)]);
    assert_eq!(lockless.seats, (0..15).map(seat).collect::<Vec<_>>());
    assert_eq!(waiting.seats, lockless.seats);
    use mr_codec::api::typed::Who;
    let thresh16 = |first: u8| {
        let rest = (first + 1..first + 16)
            .map(|i| format!("s:pk(@{i})"))
            .collect::<Vec<_>>()
            .join(",");
        format!("thresh(8,pk(@{first}),{rest})")
    };
    let r = analyze(&request(custom(&format!("wsh({})", thresh16(0)), 800), 16));
    assert_eq!(known(&r.refuges[0].paths)[0].who, Who::AnyOf);
    let r = analyze(&request(
        custom(&format!("wsh(and_v(v:pk(@0),{}))", thresh16(1)), 801),
        17,
    ));
    assert_eq!(
        known(&r.refuges[0].paths)[0].who,
        Who::RequiredWith {
            required: vec![0],
            of: 8
        }
    );
    // A small path beside a past-cap thresh is read from the tree (Groups, no group):
    let r = analyze(&request(
        custom(&format!("wsh(or_d(pk(@0),{}))", thresh16(1)), 802),
        17,
    ));
    let p = known(&r.refuges[0].paths);
    assert_eq!(
        p.iter().find(|p| p.seats.len() == 1).unwrap().who,
        Who::Alone
    );
    let r = analyze(&request(
        custom(
            &format!("wsh(or_i(and_v(v:pk(@0),pk(@1)),{}))", thresh16(2)),
            803,
        ),
        18,
    ));
    let p = known(&r.refuges[0].paths);
    assert_eq!(
        p.iter().find(|p| p.seats.len() == 2).unwrap().who,
        Who::Together
    );
}

#[test]
fn w14s2_plan_invariants() {
    let req = request(custom("wsh(or_i(pk(@1),pk(@0)))", 800), 2);
    let result = analyze(&req);
    assert_eq!(
        result.mappings,
        PlanFact::KnownUnderPlan(vec![
            PlanMapping {
                id: seat(1),
                typed: 1,
                stored: 0
            },
            PlanMapping {
                id: seat(0),
                typed: 0,
                stored: 1
            },
        ])
    );
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![(vec![seat(1)], 1), (vec![seat(0)], 1)]
    );
    let repeated = analyze(&req);
    assert_eq!(
        repeated, result,
        "same immutable public input yields same facts"
    );
    for mapping in known(&result.mappings) {
        assert!(
            known(&result.refuges[0].normalized)
                .local_to_stored
                .contains(&mapping.stored)
        );
    }
    let mut missing = req.clone();
    entered(&mut missing.seats).pop();
    invalid(&analyze(&missing).mappings, PlanIssueCode::InvalidMapping);
    let mut alias = req;
    entered(&mut alias.seats)[1].id = seat(0);
    invalid(&analyze(&alias).mappings, PlanIssueCode::DuplicateId);
    // Caller-tree rejection is a real compile-fail client in the signature gate;
    // runtime fault injection belongs to the three private seam tests.
}

// Independent finite-set oracle: no production quorum or closure helper is used.
fn collaborator_oracle(
    holdings: &[u8],
    person: usize,
    quorum: u32,
    path: u8,
) -> Option<PlanAloneCell> {
    let mine = holdings[person] & path;
    if mine == 0 {
        return None;
    }
    if mine.count_ones() >= quorum {
        return Some(PlanAloneCell::Alone);
    }
    let others: Vec<_> = (0..holdings.len()).filter(|i| *i != person).collect();
    let mut candidates = Vec::new();
    for bits in 1usize..(1usize << others.len()) {
        let chosen: Vec<_> = others
            .iter()
            .enumerate()
            .filter_map(|(bit, &i)| (bits & (1 << bit) != 0).then_some(i))
            .collect();
        let union = chosen
            .iter()
            .fold(mine, |all, &i| all | (holdings[i] & path));
        if union.count_ones() >= quorum {
            candidates.push(chosen);
        }
    }
    candidates.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
    Some(candidates.first().map_or(PlanAloneCell::Never, |ids| {
        PlanAloneCell::With(ids.iter().map(|&i| PlanId(300 + i as u64)).collect())
    }))
}

// Review r1 s2 I-8(a) fixture: 18 people, a 10-of-10 multisig. Person 0 (creator)
// holds key 0 and needs the nine other key holders; the rest are helpers.
fn budget_fixture(holders_last: bool) -> PlanRequest {
    let keys = (0..10)
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let mut req = request(custom(&format!("wsh(multi(10,{keys}))"), 800), 10);
    req.people = PlanInput::Declared(
        (0..18u64)
            .map(|i| PlanPerson {
                id: PlanId(300 + i),
                name: format!("person{i}"),
            })
            .collect(),
    );
    // Either [9 key holders, 8 helpers] or [8 helpers, 9 key holders] after the creator.
    let mut roles = vec![PlanRole {
        person: PlanId(300),
        kind: PlanRoleKind::Creator,
        held_groups: PlanInput::Declared(vec![group(0)]),
    }];
    let holder_ids: Vec<u64> = if holders_last {
        (9..18).collect()
    } else {
        (1..10).collect()
    };
    for i in 1..18u64 {
        if let Some(k) = holder_ids.iter().position(|h| *h == i) {
            roles.push(PlanRole {
                person: PlanId(300 + i),
                kind: PlanRoleKind::Cosigner,
                held_groups: PlanInput::Declared(vec![group(1 + k as u8)]),
            });
        } else {
            roles.push(PlanRole {
                person: PlanId(300 + i),
                kind: PlanRoleKind::Helper,
                held_groups: PlanInput::Declared(vec![]),
            });
        }
    }
    req.roles = PlanInput::Declared(roles);
    req
}

#[test]
fn w14s2_plan_collaborators() {
    let control = analyze(&three_people());
    assert_eq!(
        known(&control.refuges[0].alone)[0].cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::With(vec![PlanId(
            301
        )]))]
    );
    // Every assignment of three seats to three people, including overlap,
    // nobody holding a seat, complete unions, and ties in first-role order.
    for a in 0u8..8 {
        for b in 0u8..8 {
            for c in 0u8..8 {
                let holdings = [a, b, c];
                let mut req = three_people();
                entered(&mut req.roles).remove(2);
                for (role, bits) in entered(&mut req.roles).iter_mut().zip(holdings) {
                    // Executor permits explicit empty holdings, unlike Cosigner.
                    if role.kind != PlanRoleKind::Creator {
                        role.kind = PlanRoleKind::Executor;
                    }
                    role.held_groups = PlanInput::Declared(
                        (0..3).filter(|i| bits & (1 << i) != 0).map(group).collect(),
                    );
                }
                let result = analyze(&req);
                for (i, row) in known(&result.refuges[0].alone).iter().enumerate() {
                    assert_eq!(row.person, PlanId(300 + i as u64));
                    match collaborator_oracle(&holdings, i, 2, 7) {
                        None => {
                            assert!(row.signs_nothing);
                            assert!(row.cells.is_empty());
                        }
                        Some(cell) => {
                            assert!(!row.signs_nothing);
                            assert_eq!(row.cells, vec![PlanFact::KnownUnderPlan(cell)]);
                        }
                    }
                }
            }
        }
    }

    // Review r1 s2 I-5: a person holding only another refuge's seat signs nothing
    // here, with empty cells. Refuge 1 uses seat 0 only; refuge 2 uses seat 1 only.
    let mut other_refuge = request(custom("wsh(pk(@0))", 800), 2);
    other_refuge
        .refuges
        .push(refuge(1_001, custom("wsh(pk(@1))", 801)));
    entered(&mut other_refuge.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
    add_person(
        &mut other_refuge,
        301,
        "bob",
        PlanRoleKind::Heir,
        vec![group(1)],
    );
    let result = analyze(&other_refuge);
    let first = known(&result.refuges[0].alone);
    assert_eq!(first[1].person, PlanId(301));
    assert!(
        first[1].signs_nothing,
        "bob holds no seat of refuge 1: {:?}",
        first[1]
    );
    assert!(first[1].cells.is_empty());
    let second = known(&result.refuges[1].alone);
    assert!(second[0].signs_nothing, "alice holds no seat of refuge 2");
    assert!(!second[1].signs_nothing);

    // Review r1 s2 I-8(a): the DEFAULT collaborator budget through the public API
    // (PLAN_COLLABORATOR_STEPS = 65536 candidate subsets per cell). Sizes 1..8 fail:
    // sum C(17,k) = 65535, so the first size-9 subset is candidate 65536. An answer
    // there is exact, not exhausted.
    let result = analyze(&budget_fixture(false));
    let row = &known(&result.refuges[0].alone)[0];
    assert_eq!(
        row.cells,
        vec![PlanFact::KnownUnderPlan(PlanAloneCell::With(
            (301..310).map(PlanId).collect()
        ))]
    );
    // The answer is the LAST size-9 subset (candidate 65535 + C(17,9) = 89845): the
    // default budget is exhausted.
    let result = analyze(&budget_fixture(true));
    let row = &known(&result.refuges[0].alone)[0];
    match &row.cells[0] {
        PlanFact::Unavailable(issues) => {
            assert!(
                issues
                    .iter()
                    .any(|i| i.code == PlanIssueCode::CollaboratorLimit
                        && i.refuge == Some(PlanId(1_000))
                        && i.field == "refuges"
                        && i.input_index == Some(0)),
                "{issues:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn w14s2_plan_needs() {
    let mut req = three_people();
    entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![group(0), group(1)]);
    entered(&mut req.groups)[0].letter = PlanInput::Declared(Some('D'));
    entered(&mut req.groups)[1].letter = PlanInput::Declared(Some('B'));
    entered(&mut req.groups)[2].letter = PlanInput::Declared(Some('F'));
    let result = analyze(&req);
    assert_eq!(
        known(&result.refuges[0].needs),
        &vec![PlanNeeds {
            path: 1,
            quorum: 2,
            person: PlanId(300),
            held_groups: vec![group(0), group(1)],
            from_roots: vec![],
        }]
    );
    let mut same_letter = req.clone();
    entered(&mut same_letter.groups)[0].letter = PlanInput::Declared(Some('B'));
    assert_eq!(
        known(&analyze(&same_letter).refuges[0].needs)[0].held_groups,
        vec![group(0), group(1)]
    );

    entered(&mut req.roles)[0].held_groups =
        PlanInput::Declared(vec![group(0), group(1), group(2)]);
    let result = analyze(&req);
    assert_eq!(
        known(&result.refuges[0].needs)[0].held_groups,
        vec![group(1), group(2)],
        "delete redundant seats in ascending stored order"
    );
    entered(&mut req.roles)[1].held_groups = PlanInput::Declared(vec![group(0)]);
    entered(&mut req.roles)[2].held_groups = PlanInput::Declared(vec![group(1)]);
    let result = analyze(&req);
    assert_eq!(
        known(&result.refuges[0].needs)
            .iter()
            .map(|n| n.person)
            .collect::<Vec<_>>(),
        vec![PlanId(300), PlanId(301)]
    );
    assert_eq!(
        known(&result.refuges[0].needs)[1].held_groups,
        vec![group(0), group(1)]
    );

    req.refuges[0].template = PlanInput::Declared(custom(
        "wsh(or_i(and_v(v:multi(2,@0,@1,@2),older(144)),and_v(v:multi(2,@3,@4,@5),older(288))))",
        800,
    ));
    // Distinct seats in signed alternatives; the three declared seed groups repeat.
    req.seats = PlanInput::Declared(
        (0..6)
            .map(|i| PlanSeat {
                id: seat(i),
                typed: i,
                group: PlanInput::Declared(group(i % 3)),
            })
            .collect(),
    );
    entered(&mut req.roles).swap(0, 1);
    let result = analyze(&req);
    assert_eq!(
        known(&result.refuges[0].normalized).local_to_stored,
        vec![0, 1, 2, 3, 4, 5]
    );
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![
            (vec![seat(0), seat(1), seat(2)], 2),
            (vec![seat(3), seat(4), seat(5)], 2),
        ]
    );
    assert_eq!(
        known(&result.refuges[0].paths)
            .iter()
            .map(|p| p.conditions.clone())
            .collect::<Vec<_>>(),
        vec![
            vec![PlanCondition::WaitBlocks(144)],
            vec![PlanCondition::WaitBlocks(288)],
        ]
    );
    assert_eq!(
        known(&result.refuges[0].needs),
        &vec![
            PlanNeeds {
                path: 1,
                quorum: 2,
                person: PlanId(301),
                held_groups: vec![group(0), group(1)],
                from_roots: vec![],
            },
            PlanNeeds {
                path: 1,
                quorum: 2,
                person: PlanId(300),
                held_groups: vec![group(1), group(2)],
                from_roots: vec![],
            },
            PlanNeeds {
                path: 2,
                quorum: 2,
                person: PlanId(301),
                held_groups: vec![group(0), group(1)],
                from_roots: vec![],
            },
            PlanNeeds {
                path: 2,
                quorum: 2,
                person: PlanId(300),
                held_groups: vec![group(1), group(2)],
                from_roots: vec![],
            },
        ]
    );

    let root = root_request("wsh(multi(2,@0,@1))", 2);
    let result = analyze(&root);
    assert_eq!(
        known(&result.refuges[0].needs),
        &vec![
            PlanNeeds {
                path: 1,
                quorum: 2,
                person: PlanId(300),
                held_groups: vec![],
                from_roots: vec![root_letters(700, &['B', 'D'])]
            },
            PlanNeeds {
                path: 1,
                quorum: 2,
                person: PlanId(301),
                held_groups: vec![group(0), group(1)],
                from_roots: vec![]
            },
        ]
    );

    let mut mixed = root.clone();
    entered(&mut mixed.groups)[1].origin = PlanInput::Declared(PlanSeedOrigin::Independent);
    entered(&mut mixed.roles)[0].held_groups = PlanInput::Declared(vec![group(1)]);
    assert_eq!(
        known(&analyze(&mixed).refuges[0].needs)[0],
        PlanNeeds {
            path: 1,
            quorum: 2,
            person: PlanId(300),
            held_groups: vec![group(1)],
            from_roots: vec![root_letters(700, &['B'])],
        }
    );
    let mut ordered_roots = root;
    entered(&mut ordered_roots.groups).push(root_group(701));
    root_child(&mut ordered_roots, 1, 701, 'D');
    entered(&mut ordered_roots.groups).swap(2, 3);
    assert_eq!(
        known(&analyze(&ordered_roots).refuges[0].needs)[0].from_roots,
        vec![root_letters(701, &['D']), root_letters(700, &['B'])]
    );

    let mut hot = request(custom("wsh(or_i(pk(@0),pk(@1)))", 800), 2);
    entered(&mut hot.groups)[0].letter = PlanInput::Declared(Some('H'));
    entered(&mut hot.groups)[0].origin = PlanInput::Declared(PlanSeedOrigin::HotChild {
        parent: PlanId(999),
        origin: PlanOrigin::Current,
        words: 12,
        index: PlanIndex::Undetermined,
    });
    entered(&mut hot.groups).push(PlanGroup {
        id: PlanId(999),
        letter: PlanInput::Declared(Some('D')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    entered(&mut hot.roles)[0].held_groups = PlanInput::Declared(vec![PlanId(999), group(1)]);
    let result = analyze(&hot);
    assert!(known(&result.refuges[0].needs).is_empty());
    assert_eq!(
        path_sets(&result.refuges[0]),
        vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
    );
    hot.refuges[0].template = PlanInput::Declared(custom("wsh(multi(2,@0,@1))", 800));
    let invalid_hot = analyze(&hot);
    invalid(&invalid_hot.refuges[0].needs, PlanIssueCode::InvalidHot);
    assert_eq!(
        path_sets(&invalid_hot.refuges[0]),
        vec![(vec![seat(0), seat(1)], 2)]
    );
    // The child-vs-parent witness assertion belongs to the private neutral
    // projection seam; no admitted hot/quorum2 fixture can reach Needs.

    // Review r1 s2 I-5: witness groups follow first retained-seat order, not group-ID
    // order. Seats 0,1,2 are bound to groups 2,1,0 and Alice holds groups 0 and 1.
    let mut by_seat = three_people();
    entered(&mut by_seat.seats)[0].group = PlanInput::Declared(group(2));
    entered(&mut by_seat.seats)[1].group = PlanInput::Declared(group(1));
    entered(&mut by_seat.seats)[2].group = PlanInput::Declared(group(0));
    entered(&mut by_seat.roles)[0].held_groups = PlanInput::Declared(vec![group(0), group(1)]);
    let result = analyze(&by_seat);
    let rows = known(&result.refuges[0].needs);
    assert_eq!(rows[0].person, PlanId(300));
    // Alice holds seats 2 and 1; the witness lists stored seat 1 (group 1) first.
    assert_eq!(rows[0].held_groups, vec![group(1), group(0)]);
}

#[test]
fn w14s2_plan_comparison_basis() {
    let original = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    let result = analyze(&original);
    assert_eq!(
        known(&result.refuges[0].normalized).local_to_stored,
        vec![0, 1]
    );
    assert_eq!(result.basis, original);
    assert_eq!(result.network, Network::Signet);
    // No keys/seeds are involved in this explicit-network snapshot check.
    let other_network = analyze_on(&original, Network::Testnet);
    assert_eq!(other_network.basis, original);
    assert_eq!(other_network.network, Network::Testnet);
    assert_ne!(other_network.network, result.network);
    for field in 0..18 {
        let mut changed = original.clone();
        match field {
            0 => changed.id = PlanId(1),
            1 => entered(&mut changed.tip).id = PlanId(901),
            2 => entered(&mut changed.tip).height += 1,
            3 => entered(&mut changed.tip).median_time += 1,
            4 => entered(&mut changed.policy).room = Some(0),
            5 => entered(&mut changed.policy).horizon = Some(11),
            6 => entered(&mut changed.policy).min_lead_days = 0,
            7 => changed.refuges[0].name = PlanInput::Declared(Some("Family".into())),
            8 => changed.refuges[0].slots = PlanInput::Declared(PlanSlots::Classic),
            9 => {
                changed.refuges[0].template =
                    PlanInput::Declared(custom("wsh(multi(2,@1,@0))", 800))
            }
            10 => entered(&mut changed.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]),
            11 => entered(&mut changed.people)[0].name = "Alice".into(),
            12 => changed.context = PlanInput::Declared(PlanContext::Successor),
            13 => entered(&mut changed.policy).accept_tip = true,
            14 => entered(&mut changed.refuges[0].axis).delta_blocks = Some(60_000),
            15 => changed.refuges[0].own_wallet = PlanInput::Declared(vec![1]),
            16 => entered(&mut changed.seats)[0].id = PlanId(700),
            17 => entered(&mut changed.groups)[0].letter = PlanInput::Declared(Some('D')),
            _ => unreachable!(),
        }
        let next = analyze(&changed);
        assert_eq!(next.basis, changed);
        assert_ne!(next.basis, result.basis);
        assert_eq!(
            result.basis, original,
            "later edits cannot mutate earlier output"
        );
    }
    let mut text = request(custom("wsh(pk(@0))", 800), 1);
    let saved = analyze(&text);
    if let PlanTemplate::Custom(source) = entered(&mut text.refuges[0].template) {
        source.text = "wsh(and_v(v:pk(@0),older(144)))".into();
    }
    let same_id_new_text = analyze(&text);
    assert_ne!(saved.basis, same_id_new_text.basis);
    if let PlanTemplate::Custom(source) = entered(&mut text.refuges[0].template) {
        source.id = PlanId(801);
    }
    let new_id = analyze(&text);
    assert_ne!(new_id.basis, same_id_new_text.basis);
    assert_eq!(new_id.refuges, same_id_new_text.refuges);

    let mut rows = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    rows.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "set-wait:1".into(),
    }));
    let before = analyze(&rows);
    assert_eq!(
        known(&before.refuges[0].normalized).rows,
        vec!["set-wait:1"]
    );
    rows.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "set-wait:2".into(),
    }));
    let after = analyze(&rows);
    assert_eq!(after.basis, rows);
    assert_ne!(after.basis, before.basis);
    assert_eq!(known(&after.refuges[0].normalized).rows, vec!["set-wait:2"]);
    assert_eq!(
        known(&before.refuges[0].normalized).rows,
        vec!["set-wait:1"]
    );

    let mut people = three_people();
    let before = analyze(&people);
    entered(&mut people.roles).swap(0, 1);
    let after = analyze(&people);
    assert_ne!(after.basis, before.basis);
    assert_eq!(known(&after.refuges[0].alone)[0].person, PlanId(301));
    assert_eq!(known(&before.refuges[0].alone)[0].person, PlanId(300));
}

#[test]
fn w14s2_plan_policy() {
    let control = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    let result = analyze(&control);
    assert_eq!(
        known(&result.layout),
        &PlanLayout {
            base: 0,
            room: PlanValue {
                value: 16,
                source: PlanValueSource::CreateDefault
            },
            total_slots: 17,
            horizon: PlanValue {
                value: 10,
                source: PlanValueSource::CreateDefault
            },
            min_lead_days: 30,
            lead_blocks: 4_320,
            lead_seconds: 2_592_000,
        }
    );
    let mut req = control.clone();
    entered(&mut req.policy).room = Some(0);
    assert_eq!(
        known(&analyze(&req).layout).room,
        PlanValue {
            value: 0,
            source: PlanValueSource::Explicit
        }
    );
    for (room, total) in [(0, 1), (255, 256)] {
        entered(&mut req.policy).room = Some(room);
        assert_eq!(known(&analyze(&req).layout).total_slots, total);
    }
    // Review r1 s1 I-1: the aggregate bound (shape slots + room <= 256) with room
    // itself in bounds. A second one-slot shape makes the total room + 2.
    let mut two = control.clone();
    two.refuges.push(refuge(1_001, custom("wsh(pk(@0))", 801)));
    entered(&mut two.policy).room = Some(254);
    assert_eq!(known(&analyze(&two).layout).total_slots, 256);
    entered(&mut two.policy).room = Some(255);
    let over = analyze(&two);
    invalid(&over.layout, PlanIssueCode::InvalidPolicy);
    invalid(&over.refuges[0].timing, PlanIssueCode::InvalidPolicy);
    entered(&mut req.policy).room = Some(256);
    invalid(&analyze(&req).layout, PlanIssueCode::InvalidPolicy);
    for horizon in [11, 63] {
        let mut req = control.clone();
        entered(&mut req.policy).horizon = Some(horizon);
        assert_eq!(
            known(&analyze(&req).layout).horizon,
            PlanValue {
                value: horizon,
                source: PlanValueSource::Explicit
            }
        );
        req.refuges.push(refuge(1_001, custom("wsh(pk(@0))", 801)));
        assert_eq!(known(&analyze(&req).layout).total_slots, 18);
    }
    for horizon in [0, 10, 64, u32::MAX] {
        let mut req = control.clone();
        entered(&mut req.policy).horizon = Some(horizon);
        invalid(&analyze(&req).layout, PlanIssueCode::InvalidPolicy);
    }
    let mut req = request(custom("wsh(pk(@0))", 800), 1);
    entered(&mut req.policy).horizon = Some(11);
    invalid(&analyze(&req).layout, PlanIssueCode::InvalidPolicy);
    for days in [0, 30, u32::MAX] {
        let mut req = control.clone();
        entered(&mut req.policy).min_lead_days = days;
        let result = analyze(&req);
        assert_eq!(known(&result.layout).lead_blocks, i64::from(days) * 144);
        assert_eq!(known(&result.layout).lead_seconds, i64::from(days) * 86_400);
    }

    let mut rows = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    rows.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "# resolved public rows\r\n\r\nscale:-1\r\nopen\r\n".into(),
    }));
    rows.refuges[0].own_wallet = PlanInput::Declared(vec![2, 1, 2]);
    let result = analyze(&rows);
    let normalized = known(&result.refuges[0].normalized);
    assert_eq!(normalized.slot_count, 3);
    assert_eq!(normalized.rows, vec!["scale:-1", "open"]);
    assert_eq!(normalized.own_wallet, vec![1, 2]);
    assert_eq!(normalized.slot_base, 0);
    rows.refuges.push(refuge(1_001, custom("wsh(pk(@0))", 801)));
    let result = analyze(&rows);
    assert_eq!(known(&result.refuges[1].normalized).slot_base, 3);
    assert_eq!(known(&result.layout).total_slots, 20);
    for text in [
        "# comment\n\nbogus\n",
        "# comment\n\nkeep keep\n",
        "# comment\n\nset-wait:0\n",
    ] {
        let mut req = rows.clone();
        req.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
            id: PlanId(810),
            text: text.into(),
        }));
        let result = analyze(&req);
        invalid(&result.refuges[0].normalized, PlanIssueCode::InvalidRows);
        if let PlanFact::Invalid(issues) = &result.refuges[0].normalized {
            assert!(
                issues
                    .iter()
                    .any(|i| i.source == Some(PlanId(810)) && i.line == Some(3))
            );
        }
    }
    for own in [vec![0], vec![3]] {
        let mut req = rows.clone();
        req.refuges[0].own_wallet = PlanInput::Declared(own);
        assert!(matches!(
            analyze(&req).refuges[0].normalized,
            PlanFact::Invalid(_)
        ));
    }
    let mut classic = rows.clone();
    classic.refuges[0].slots = PlanInput::Declared(PlanSlots::Classic);
    assert_eq!(
        known(&analyze(&classic).refuges[0].normalized).slot_count,
        17
    );

    let mut slots32 = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    use std::fmt::Write as _;
    let mut slot_text = String::new();
    for n in 1..=31 {
        writeln!(slot_text, "set-wait:{n}").unwrap();
    }
    slots32.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: slot_text.clone(),
    }));
    assert_eq!(
        known(&analyze(&slots32).refuges[0].normalized).slot_count,
        32
    );
    let mut slots33 = slots32.clone();
    slots33.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: format!("{slot_text}set-wait:32\n"),
    }));
    invalid(
        &analyze(&slots33).refuges[0].normalized,
        PlanIssueCode::InvalidRows,
    );

    // Text IDs compare exact content, including when two refuges reuse rows.
    let mut sources = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    sources.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "set-wait:1".into(),
    }));
    let mut second = sources.refuges[0].clone();
    second.id = PlanId(1_001);
    sources.refuges.push(second);
    assert_eq!(analyze(&sources).counts.paths, PlanFact::KnownUnderPlan(2));
    sources.refuges[1].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "set-wait:2".into(),
    }));
    invalid(
        &analyze(&sources).refuges[1].normalized,
        PlanIssueCode::InvalidRows,
    );

    for (height, time) in [
        (Some(1), None),
        (Some(499_999_999), None),
        (None, Some(500_000_000)),
        (None, Some(2_147_483_647)),
    ] {
        let mut req = request(custom("wsh(pk(@0))", 800), 1);
        req.refuges[0].axis = PlanInput::Declared(PlanAxis {
            delta_blocks: height.map(|_| 52_560),
            delta_seconds: time.map(|_| 31_536_000),
            anchor_height: height,
            anchor_time: time,
            epochs: true,
        });
        let result = analyze(&req);
        assert_eq!(known(&result.refuges[0].normalized).anchor_height, height);
        assert_eq!(known(&result.refuges[0].normalized).anchor_time, time);
    }
    for (height, time) in [
        (Some(0), None),
        (Some(500_000_000), None),
        (None, Some(499_999_999)),
        (None, Some(2_147_483_648)),
    ] {
        let mut req = request(custom("wsh(pk(@0))", 800), 1);
        req.refuges[0].axis = PlanInput::Declared(PlanAxis {
            delta_blocks: height.map(|_| 52_560),
            delta_seconds: time.map(|_| 31_536_000),
            anchor_height: height,
            anchor_time: time,
            epochs: true,
        });
        invalid(
            &analyze(&req).refuges[0].normalized,
            PlanIssueCode::InvalidAxis,
        );
    }

    // Both axes have positive controls before presence/zero/unused mutations.
    let mut axis_control = request(custom("wsh(pk(@0))", 800), 1);
    axis_control.refuges[0].axis = PlanInput::Declared(PlanAxis {
        delta_blocks: Some(52_560),
        delta_seconds: Some(31_536_000),
        anchor_height: Some(1_260_000),
        anchor_time: Some(1_800_000_100),
        epochs: true,
    });
    known(&analyze(&axis_control).refuges[0].normalized);
    for case in 0..7 {
        let mut req = axis_control.clone();
        let axis = entered(&mut req.refuges[0].axis);
        match case {
            0 => axis.delta_blocks = Some(0),
            1 => axis.delta_seconds = Some(0),
            2 => axis.anchor_height = None,
            3 => axis.anchor_time = None,
            4 => axis.delta_blocks = None,
            5 => axis.delta_seconds = None,
            6 => axis.epochs = false,
            _ => unreachable!(),
        }
        invalid(
            &analyze(&req).refuges[0].normalized,
            PlanIssueCode::InvalidAxis,
        );
    }
    let mut redundant = control.clone();
    entered(&mut redundant.refuges[0].axis).anchor_height = Some(1_260_000);
    invalid(
        &analyze(&redundant).refuges[0].normalized,
        PlanIssueCode::InvalidAxis,
    );

    let mut seconds_catalogue = control.clone();
    entered(&mut seconds_catalogue.refuges[0].axis).delta_seconds = Some(31_536_000);
    entered(&mut seconds_catalogue.refuges[0].axis).anchor_time = Some(1_800_000_100);
    entered(&mut seconds_catalogue.refuges[0].axis).epochs = true;
    let result = analyze(&seconds_catalogue);
    assert_eq!(
        known(&result.refuges[0].normalized).delta_blocks,
        PlanValue {
            value: Some(52_560),
            source: PlanValueSource::CatalogueDefault,
        }
    );
    let mut seconds_custom = seconds_catalogue;
    seconds_custom.refuges[0].template =
        PlanInput::Declared(custom(&known(&result.refuges[0].normalized).template, 800));
    invalid(
        &analyze(&seconds_custom).refuges[0].normalized,
        PlanIssueCode::InvalidAxis,
    );
    for name in [
        "é".to_string(),
        "界".repeat(40),
        "Family".to_string(),
        "family".to_string(),
    ] {
        let mut req = control.clone();
        req.refuges[0].name = PlanInput::Declared(Some(name.clone()));
        let result = analyze(&req);
        assert_eq!(known(&result.refuges[0].normalized).name, Some(name));
        assert_eq!(result.refuges[0].paths, analyze(&control).refuges[0].paths);
    }
    for name in [
        "".to_string(),
        "界".repeat(41),
        "bad\nname".to_string(),
        " bad".to_string(),
        "bad ".to_string(),
    ] {
        let mut req = control.clone();
        req.refuges[0].name = PlanInput::Declared(Some(name));
        assert!(matches!(
            analyze(&req).refuges[0].normalized,
            PlanFact::Invalid(_)
        ));
    }
    // §3: a row error's line follows its own slot; an axis error from rows names the axis, no line;
    // every issue of a bad argument keeps its line.
    let mut slot2 = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    slot2.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "# c\nset-wait:1\n\noff\n".into(),
    }));
    match &analyze(&slot2).refuges[0].normalized {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::InvalidRows
                && i.source == Some(PlanId(810))
                && i.line == Some(4)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    let mut no_delta = request(custom("wsh(and_v(v:pk(@0),after(1260000)))", 800), 1);
    no_delta.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "shift:1\n".into(),
    }));
    match &analyze(&no_delta).refuges[0].normalized {
        PlanFact::Invalid(issues) => assert!(
            issues.iter().any(|i| i.code == PlanIssueCode::InvalidAxis
                && i.field == "refuges.axis"
                && i.line.is_none()),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
    let mut arg = request(custom("wsh(and_v(v:pk(@0),older(144)))", 800), 1);
    arg.refuges[0].slots = PlanInput::Declared(PlanSlots::Rows(PlanText {
        id: PlanId(810),
        text: "# c\n\nset-wait:0\n".into(),
    }));
    match &analyze(&arg).refuges[0].normalized {
        PlanFact::Invalid(issues) => assert!(
            !issues.is_empty()
                && issues
                    .iter()
                    .all(|i| i.source == Some(PlanId(810)) && i.line == Some(3)),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
}

// Published, synthetic signet public keys already used by the API parity suite.
const PLAN_KEY_B: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const PLAN_KEY_P: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";

fn actual_request() -> api::CreateRequest {
    let mut req = api::CreateRequest::default();
    req.template_preset = Some("owner-heir".into());
    req.preset = Some("none".into());
    req.height = Some(Q.height);
    req.time = Some(Q.median_time);
    req.keys.keys = vec![PLAN_KEY_B.into(), PLAN_KEY_P.into()];
    req.seat_map = Some("B,P".into());
    req.role = vec!["alice=creator:B".into(), "bob=heir:P".into()];
    req.no_other_cards_on_these_paths = true;
    req
}

fn actual_needs_request(same_letter: bool) -> api::CreateRequest {
    let mut req = actual_request();
    req.template_preset = None;
    req.template = Some("wsh(multi(2,@0,@1))".into());
    req.accept_typed_letter = vec!["@0".into(), "@1".into()];
    if same_letter {
        // Match the preserved typed_qualified fixture: the zero qualifier is
        // explicitly unknown, not proof of two verified independent secrets.
        req.keys.keys[0] = PLAN_KEY_B.replace("9a6a2580", "00000000");
        req.seat_map = Some("B,B".into());
        req.same_seed = true;
        req.role = vec![
            "alice=creator:B#00000000,B#5d388376".into(),
            "bob=cosigner:B#5d388376".into(),
        ];
    } else {
        req.seat_map = Some("D,B".into());
        req.role = vec!["alice=creator:D,B".into(), "bob=cosigner:B".into()];
    }
    req
}

fn actual_hot_request() -> api::CreateRequest {
    let mut req = actual_request();
    req.seat_map = None;
    req.keys.keys = vec![PLAN_KEY_P.into()];
    req.hot = Some("@0".into());
    req.hot_child = Some("B:24".into());
    req.first_hot_child = vec!["B".into()];
    // Published synthetic signet inputs, identical to the preserved hot fixture.
    req.seeds.seeds = ["bacon", "zebra"]
        .iter()
        .map(|word| vec![*word; 24].join(" "))
        .collect();
    req
}

#[test]
fn w14s2_plan_actual_parity() {
    use mr_codec::api::typed::{CreatorVerdict, Who};
    let mut req = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    entered(&mut req.groups)[0].letter = PlanInput::Declared(Some('B'));
    entered(&mut req.groups)[1].letter = PlanInput::Declared(Some('P'));
    entered(&mut req.roles)[0].held_groups = PlanInput::Declared(vec![group(0)]);
    add_person(&mut req, 301, "bob", PlanRoleKind::Heir, vec![group(1)]);
    let draft = analyze(&req);
    assert_eq!(
        path_sets(&draft.refuges[0]),
        vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
    );
    assert_eq!(
        draft.refuges[0].creator,
        PlanFact::KnownUnderPlan(PlanCreator::Holds)
    );
    let (raw, raw_said, typed, typed_said, refusal) = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(|| {
            let mut raw_io = api::ScriptedIo::new("");
            let raw = api::create(actual_request(), Network::Signet, &mut raw_io);
            let mut typed_io = api::ScriptedIo::new("");
            let typed = api::create_typed(actual_request(), Network::Signet, &mut typed_io);
            let mut no_keys = actual_request();
            no_keys.keys.keys.clear();
            let refusal =
                api::create_typed(no_keys, Network::Signet, &mut api::ScriptedIo::new(""));
            (
                raw,
                raw_io.stderr().to_owned(),
                typed,
                typed_io.stderr().to_owned(),
                refusal,
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(
        raw.code(),
        0,
        "actual positive control: {}",
        raw.stderr().as_str()
    );
    assert_eq!(
        typed.outcome.code(),
        0,
        "actual typed positive control: {}",
        typed.outcome.stderr().as_str()
    );
    assert_eq!(raw.stdout(), typed.outcome.stdout());
    assert_eq!(
        format!("{raw_said}{}", raw.stderr().as_str()),
        format!("{typed_said}{}", typed.outcome.stderr().as_str())
    );
    assert_eq!(typed.kits.len(), 2);
    assert!(matches!(&typed.outcome.result, Ok((0, Some(_)))));
    for kit in &typed.kits {
        assert_eq!(kit.refuges.len(), 1);
        let actual = &kit.refuges[0];
        assert_eq!(actual.epoch, 0);
        assert_eq!(actual.creator, CreatorVerdict::Holds);
        assert_eq!(actual.shape, 0);
        assert_eq!(actual.name, None);
        assert!(actual.needs.is_empty());
        assert!(known(&draft.refuges[0].needs).is_empty());
        assert_eq!(actual.seats.len(), 2);
        let planned_seats = known(&draft.refuges[0].seats);
        assert_eq!(planned_seats.len(), 2);
        for (i, (name, role, letter)) in [
            ("alice", api::typed::RoleKind::Creator, 'B'),
            ("bob", api::typed::RoleKind::Heir, 'P'),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(actual.seats[i].seat, i as u8);
            assert_eq!(actual.seats[i].holder, Some((name.into(), role)));
            assert_eq!(actual.seats[i].seed, api::typed::SeedForm::Own(letter));
            assert_eq!(actual.seats[i].paths, vec![i + 1]);
            assert_eq!(
                planned_seats[i],
                PlanSeatView {
                    seat: seat(i as u8),
                    stored: i as u8,
                    group: group(i as u8),
                    holders: vec![PlanHolder {
                        person: PlanId(300 + i as u64),
                        role: i
                    }],
                    paths: vec![i + 1],
                }
            );
            let cells = if i == 0 {
                vec![api::typed::AloneCell::Alone, api::typed::AloneCell::Never]
            } else {
                vec![api::typed::AloneCell::Never, api::typed::AloneCell::Alone]
            };
            assert_eq!(
                actual.alone[i],
                api::typed::AloneRow {
                    person: name.into(),
                    cells
                }
            );
            let planned = known(&draft.refuges[0].alone);
            assert_eq!(planned[i].person, PlanId(300 + i as u64));
            assert!(!planned[i].signs_nothing);
            assert_eq!(
                planned[i].cells,
                if i == 0 {
                    vec![
                        PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
                        PlanFact::KnownUnderPlan(PlanAloneCell::Never),
                    ]
                } else {
                    vec![
                        PlanFact::KnownUnderPlan(PlanAloneCell::Never),
                        PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
                    ]
                }
            );
        }
        assert_eq!(actual.paths.len(), 2);
        for (i, (actual, planned)) in actual
            .paths
            .iter()
            .zip(known(&draft.refuges[0].paths))
            .enumerate()
        {
            assert_eq!(actual.number, i + 1);
            assert_eq!(actual.quorum, 1);
            assert_eq!(actual.who, Who::Alone);
            assert_eq!(
                actual.seats.iter().map(|s| s.0).collect::<Vec<_>>(),
                vec![i as u8]
            );
            assert_eq!(planned.quorum, actual.quorum);
            assert_eq!(planned.who, actual.who);
            assert_eq!(planned.opens, actual.opens);
        }
        assert_eq!(actual, &typed.kits[0].refuges[0], "all kit copies agree");
    }
    assert_ne!(refusal.outcome.code(), 0);
    assert!(refusal.kits.is_empty());
    assert!(refusal.outcome.result.is_err());

    for same_letter in [false, true] {
        let mut plan = request(custom("wsh(multi(2,@0,@1))", 800), 2);
        entered(&mut plan.groups)[0].letter =
            PlanInput::Declared(Some(if same_letter { 'B' } else { 'D' }));
        entered(&mut plan.groups)[1].letter = PlanInput::Declared(Some('B'));
        add_person(
            &mut plan,
            301,
            "bob",
            PlanRoleKind::Cosigner,
            vec![group(1)],
        );
        let draft = analyze(&plan);
        assert_eq!(
            path_sets(&draft.refuges[0]),
            vec![(vec![seat(0), seat(1)], 2)]
        );
        let expected = PlanNeeds {
            path: 1,
            quorum: 2,
            person: PlanId(300),
            held_groups: vec![group(0), group(1)],
            from_roots: vec![],
        };
        assert_eq!(known(&draft.refuges[0].needs), &vec![expected]);
        let typed = std::thread::Builder::new()
            .stack_size(mr_codec::par::STACK_BYTES)
            .spawn(move || {
                api::create_typed(
                    actual_needs_request(same_letter),
                    Network::Signet,
                    &mut api::ScriptedIo::new(""),
                )
            })
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(
            typed.outcome.code(),
            0,
            "admitted needs fixture: {}",
            typed.outcome.stderr().as_str()
        );
        assert_eq!(typed.kits.len(), 2);
        for kit in &typed.kits {
            let actual = &kit.refuges[0];
            assert_eq!(actual.needs.len(), 1);
            let needs = &actual.needs[0];
            assert_eq!(needs.path, 1);
            assert_eq!(needs.keys, 2);
            assert_eq!(needs.person, "alice");
            assert_eq!(
                needs.held,
                if same_letter {
                    vec!['B']
                } else {
                    vec!['B', 'D']
                }
            );
            assert!(needs.from_roots.is_empty());
            assert_eq!(
                actual, &typed.kits[0].refuges[0],
                "every kit repeats identical facts"
            );
        }
    }

    let mut hot_plan = request(PlanTemplate::Catalogue(PlanCatalogue::OwnerHeir), 2);
    entered(&mut hot_plan.groups)[0].letter = PlanInput::Declared(Some('M'));
    entered(&mut hot_plan.groups)[0].origin = PlanInput::Declared(PlanSeedOrigin::HotChild {
        parent: PlanId(999),
        origin: PlanOrigin::Current,
        words: 24,
        index: PlanIndex::Declared(0),
    });
    entered(&mut hot_plan.groups)[1].letter = PlanInput::Declared(Some('P'));
    entered(&mut hot_plan.groups).push(PlanGroup {
        id: PlanId(999),
        letter: PlanInput::Declared(Some('B')),
        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
    });
    entered(&mut hot_plan.roles)[0].held_groups = PlanInput::Declared(vec![PlanId(999)]);
    add_person(
        &mut hot_plan,
        301,
        "bob",
        PlanRoleKind::Heir,
        vec![group(1)],
    );
    let draft = analyze(&hot_plan);
    assert_eq!(
        path_sets(&draft.refuges[0]),
        vec![(vec![seat(0)], 1), (vec![seat(1)], 1)]
    );
    assert!(known(&draft.refuges[0].needs).is_empty());
    assert_eq!(known(&draft.refuges[0].seats)[0].group, group(0));
    assert_eq!(
        known(&draft.refuges[0].seats)[0].holders,
        vec![PlanHolder {
            person: PlanId(300),
            role: 0
        }]
    );
    assert_eq!(
        known(&draft.refuges[0].alone)[0].cells,
        vec![
            PlanFact::KnownUnderPlan(PlanAloneCell::Alone),
            PlanFact::KnownUnderPlan(PlanAloneCell::Never),
        ]
    );
    let typed = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(|| {
            api::create_typed(
                actual_hot_request(),
                Network::Signet,
                &mut api::ScriptedIo::new("Alice's phone\n"),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(
        typed.outcome.code(),
        0,
        "admitted hot fixture: {}",
        typed.outcome.stderr().as_str()
    );
    let minted = typed
        .outcome
        .result
        .as_ref()
        .unwrap()
        .1
        .as_ref()
        .expect("minted value");
    let card = mr_codec::chunked::decode_strings(&minted.strings, Network::Signet).unwrap();
    assert_eq!(
        card.seat_letters,
        vec![12, 15],
        "synthetic fixture chooses M and P"
    );
    assert_eq!(typed.kits.len(), 2);
    for kit in &typed.kits {
        let actual = &kit.refuges[0];
        assert_eq!(
            actual.paths.iter().map(|p| p.quorum).collect::<Vec<_>>(),
            vec![1, 1]
        );
        assert!(actual.needs.is_empty());
        assert_eq!(
            actual.seats[0].holder,
            Some(("alice".into(), api::typed::RoleKind::Creator))
        );
        assert_eq!(
            actual.seats[0].seed,
            api::typed::SeedForm::Hot {
                parent: 'B',
                len: 24,
                index: 0
            }
        );
        assert_eq!(
            actual.alone[0].cells,
            vec![api::typed::AloneCell::Alone, api::typed::AloneCell::Never]
        );
        assert_eq!(actual.creator, CreatorVerdict::Holds);
        assert_eq!(actual, &typed.kits[0].refuges[0]);
    }
}

#[test]
fn hmr_plan_rows_go_with_the_turned_leaves() {
    // Errata E-HMA-1: `create` stores @0's leaf first; the row takes @0's key
    // out, as `mr units` numbers the text as typed.
    let mut req = request(custom("wsh(or_d(pk(@0),pk(@1)))", 800), 3);
    let mut later = refuge(1_001, custom("tr(UNSPENDABLE(liana),{pk(@2),pk(@0)})", 801));
    let rows = |text: &str| {
        PlanInput::Declared(PlanSlots::Rows(PlanText {
            id: PlanId(802),
            text: text.into(),
        }))
    };
    later.slots = rows("keep off\nadd-wait:4320 keep");
    req.refuges.push(later);
    let result = analyze(&req);
    let normalized = known(&result.refuges[1].normalized);
    assert_eq!(
        normalized.template,
        "tr(UNSPENDABLE(liana),{pk(@0),pk(@1)})"
    );
    assert_eq!(normalized.local_to_stored, [0, 2]);
    assert_eq!(normalized.rows, ["off keep", "keep add-wait:4320"]);
    // A refused row is named by its typed unit.
    req.refuges[1].slots = rows("keep scale:-1");
    let PlanFact::Invalid(issues) = &analyze(&req).refuges[1].normalized else {
        panic!("a row with no older() to scale is refused");
    };
    assert!(
        issues
            .iter()
            .any(|i| i.line == Some(1) && i.detail.contains("slot 1, unit 1: scale:-1")),
        "{issues:?}"
    );
}
