//! Internal recurrence/fault fixtures are not admitted public templates or cards.

use crate::{
    Error, Network,
    eval::{EpochAxis, Evaluator},
    paths::{self, CountingFailure, Path},
    template::{self, Keys},
    tree::{AbsKind, AfterVal, EBody, ENode, Ids, Lock},
    walk::unit_walk,
};
use md_codec::tag::Tag;
use std::collections::BTreeSet;

fn path_request() -> crate::api::plan::PlanRequest {
    use crate::api::plan::*;
    PlanRequest {
        id: PlanId(0),
        context: PlanInput::Declared(PlanContext::FirstCard),
        tip: PlanInput::Declared(PlanTip {
            id: PlanId(900),
            height: 1_250_000,
            median_time: 1_800_000_000,
        }),
        policy: PlanInput::Declared(PlanPolicy {
            room: None,
            horizon: None,
            min_lead_days: 30,
            accept_tip: false,
        }),
        refuges: vec![PlanRefuge {
            id: PlanId(1000),
            name: PlanInput::Declared(None),
            template: PlanInput::Declared(PlanTemplate::Custom(PlanText {
                id: PlanId(800),
                text: "wsh(sortedmulti(2,@0,@1,@2))".into(),
            })),
            slots: PlanInput::Declared(PlanSlots::None),
            axis: PlanInput::Declared(PlanAxis {
                delta_blocks: None,
                delta_seconds: None,
                anchor_height: None,
                anchor_time: None,
                epochs: false,
            }),
            own_wallet: PlanInput::Declared(vec![]),
        }],
        seats: PlanInput::Declared(
            (0..3)
                .map(|i| PlanSeat {
                    id: PlanId(100 + u64::from(i)),
                    typed: i,
                    group: PlanInput::Declared(PlanId(200 + u64::from(i))),
                })
                .collect(),
        ),
        groups: PlanInput::Declared(
            (0..3)
                .map(|i| PlanGroup {
                    id: PlanId(200 + i),
                    letter: PlanInput::Declared(Some(char::from(b'A' + i as u8))),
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
            held_groups: PlanInput::Declared(vec![PlanId(200), PlanId(201), PlanId(202)]),
        }]),
    }
}

#[test]
fn w14s2_plan_invariant_faults() {
    use super::paths::{Fault, test_analyze};
    use crate::api::plan::*;
    std::thread::Builder::new()
        .stack_size(crate::par::STACK_BYTES)
        .spawn(|| {
            let req = path_request();
            let control = test_analyze(&req, None);
            assert!(matches!(
                control.refuges[0].normalized,
                PlanFact::KnownUnderPlan(_)
            ));
            assert!(matches!(
                control.refuges[0].timing,
                PlanFact::KnownUnderPlan(_)
            ));
            assert_eq!(
                control.counts.paths,
                PlanFact::KnownUnderPlan(1),
                "valid public 2-of-3 has one exact collapsed path before fault injection"
            );
            let PlanFact::KnownUnderPlan(paths) = &control.refuges[0].paths else {
                unreachable!()
            };
            assert_eq!(paths[0].seats, vec![PlanId(100), PlanId(101), PlanId(102)]);
            assert_eq!(paths[0].quorum, 2);
            assert_eq!(control.basis, req);
            for fault in [
                Fault::MissingMapping,
                Fault::ReusedId,
                Fault::IdBeyondLimit,
                Fault::ChangedSlotZero,
                Fault::Counting,
                Fault::NoWitness,
                Fault::Collapsed,
            ] {
                let result = test_analyze(&req, Some(fault));
                let expected = if matches!(fault, Fault::Collapsed) {
                    PlanIssueCode::CollapsedPathLimit
                } else {
                    PlanIssueCode::InternalInvariant
                };
                assert!(
                    matches!(&result.refuges[0].paths, PlanFact::Unavailable(issues)
                    if issues.iter().any(|issue| issue.code == expected)),
                    "assertion failed: {fault:?} must withhold paths: {:?}",
                    result.refuges[0].paths
                );
                assert!(
                    matches!(&result.counts.paths, PlanFact::Unavailable(issues)
                    if issues.iter().any(|issue| issue.code == expected)),
                    "assertion failed: {fault:?} must withhold aggregate paths"
                );
                assert!(
                    matches!(&result.refuges[0].creator, PlanFact::Unavailable(issues)
                    if issues.iter().any(|issue| issue.code == expected)),
                    "assertion failed: {fault:?} must propagate the original path failure"
                );
                assert_eq!(result.refuges[0].timing, control.refuges[0].timing);
                assert_eq!(result.basis, req);
            }
            // This supplied retained witness is below the public hot/quorum
            // admission predicate. Parent401/B grants seat0, whose group is402/H.
            // No admitted card is constructed and no hot/quorum2 claim is made.
            let projected =
                crate::spending::project_witness(&BTreeSet::from([0, 1]), |i| match i {
                    0 => Some((PlanId(402), Some('H'), None::<usize>)),
                    1 => Some((PlanId(403), Some('D'), None)),
                    _ => None,
                });
            assert_eq!(
                projected,
                Some(crate::spending::Witness {
                    held_groups: vec![PlanId(402), PlanId(403)],
                    held_letters: vec!['D', 'H'],
                    from_roots: vec![],
                }),
                "shared witness projection keeps the child, never parent401/B"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn lock(ids: &mut Ids) -> ENode {
    let id = ids.fresh();
    ENode {
        id,
        tag: Tag::After,
        body: EBody::Lock(Lock::After {
            kind: AbsKind::Height,
            val: AfterVal::Template {
                h: 1_260_000,
                shift: 0,
            },
        }),
    }
}

fn threshold(n: usize, k: u8) -> ENode {
    let mut ids = Ids(0);
    let children = (0..n).map(|_| lock(&mut ids)).collect();
    ENode {
        id: ids.fresh(),
        tag: Tag::Thresh,
        body: EBody::Variable { k, children },
    }
}

fn product(left: usize, right: usize) -> ENode {
    let mut ids = Ids(0);
    // Deliberately internal n-ary alternatives: not a miniscript admission fixture.
    let mut alternative = |n| {
        let children = (0..n).map(|_| lock(&mut ids)).collect();
        ENode {
            id: ids.fresh(),
            tag: Tag::OrI,
            body: EBody::Children(children),
        }
    };
    let a = alternative(left);
    let b = alternative(right);
    ENode {
        id: ids.fresh(),
        tag: Tag::AndV,
        body: EBody::Children(vec![a, b]),
    }
}

fn unrestricted_path(tree: &ENode) -> Path {
    fn ids(n: &ENode, out: &mut BTreeSet<u32>) {
        assert!(
            out.insert(n.id),
            "internal recurrence fixture IDs must be unique"
        );
        for child in n.children() {
            ids(child, out);
        }
    }
    let mut leaves = BTreeSet::new();
    ids(tree, &mut leaves);
    Path {
        leaves,
        keys: BTreeSet::new(),
        locks: Vec::new(),
        key_path: false,
    }
}

fn collapsed(tree: &ENode) -> Result<Vec<Path>, Error> {
    paths::tree_paths(tree, u32::MAX, &BTreeSet::new(), &|_, v| match v {
        AfterVal::Template { h, .. } => i64::from(h),
        _ => 0,
    })
}

#[test]
fn w14s2_plan_counting_boundaries() {
    std::thread::Builder::new()
        .stack_size(crate::par::STACK_BYTES)
        .spawn(|| {
            // Independent binomial pins: C(14,7)=3432 and C(15,7)=6435.
            // This exercises the production recurrence, with no public-admission claim.
            let tree = threshold(14, 7);
            let path = unrestricted_path(&tree);
            assert_eq!(collapsed(&tree).unwrap().len(), 3432);
            let counts = paths::signing_states(&tree, &path, &BTreeSet::new(), u32::MAX);
            assert_eq!(
                counts.as_ref().ok().map(|v| v.len()),
                Some(3432),
                "exact internal3432 states, got {counts:?}"
            );
            assert!(counts.unwrap().values().all(|n| *n == 0));
            for (n, k) in [(15, 7), (15, 15)] {
                let tree = threshold(n, k);
                let path = unrestricted_path(&tree);
                // Even 15-of-15's final one state cannot bypass the overflow in
                // an intermediate prefix/count state. Both walks enforce that bound.
                assert!(matches!(collapsed(&tree), Err(Error::TooManyPaths(4096))));
                assert!(matches!(
                    paths::signing_states(&tree, &path, &BTreeSet::new(), u32::MAX),
                    Err(CountingFailure::Limit)
                ));
            }
            for (right, expected) in [(64, Some(4096)), (65, None)] {
                let tree = product(64, right);
                let path = unrestricted_path(&tree);
                let counts = paths::signing_states(&tree, &path, &BTreeSet::new(), u32::MAX);
                match expected {
                    Some(n) => {
                        assert_eq!(collapsed(&tree).unwrap().len(), n);
                        assert_eq!(counts.unwrap().len(), n);
                    }
                    None => {
                        assert!(matches!(collapsed(&tree), Err(Error::TooManyPaths(4096))));
                        assert!(matches!(counts, Err(CountingFailure::Limit)));
                    }
                }
            }
            let parsed =
                template::parse_template("wsh(pk(@0))", Keys::Synthetic, Network::Signet).unwrap();
            let ev = Evaluator::from_walk(
                unit_walk(&parsed.descriptor).unwrap(),
                EpochAxis::none(),
                vec![],
            )
            .unwrap();
            let paths = ev.member_paths(0, 0).unwrap();
            let path = &paths[0];
            assert!(matches!(
                ev.min_signers_precise(0, path, &BTreeSet::from([0])),
                Ok(Some(1))
            ));
            assert!(
                matches!(ev.min_signers_precise(0, path, &BTreeSet::new()), Ok(None)),
                "no held witness is not exhaustion"
            );
            assert!(matches!(
                ev.min_signers_precise(99, path, &BTreeSet::from([0])),
                Err(CountingFailure::Tree(Error::SlotOutOfRange {
                    slot: 99,
                    ..
                }))
            ));
            assert_eq!(
                ev.min_signers_within(0, path, &BTreeSet::from([0]))
                    .unwrap(),
                Some(1)
            );
            assert_eq!(
                ev.min_signers_within(0, path, &BTreeSet::new()).unwrap(),
                None
            );
            assert!(matches!(
                ev.min_signers_within(99, path, &BTreeSet::new()),
                Err(Error::SlotOutOfRange { slot: 99, .. })
            ));
            let unsupported = ENode {
                id: 0,
                tag: Tag::Multi,
                body: EBody::Children(vec![]),
            };
            assert!(matches!(
                paths::signing_states(
                    &unsupported,
                    &unrestricted_path(&unsupported),
                    &BTreeSet::new(),
                    u32::MAX
                ),
                Err(CountingFailure::UnsupportedTree)
            ));
            let mut absent_lock = path.clone();
            absent_lock.locks.push(paths::PathLock {
                node: 999,
                kind: paths::LockKind::Height,
                value: 1,
                unclamped: 1,
                clamped: false,
                origin: paths::LockOrigin::Template,
            });
            assert!(
                matches!(
                    ev.min_signers_precise(0, &absent_lock, &BTreeSet::from([0])),
                    Ok(None)
                ),
                "missing lock witness stays distinct from failure"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn w14s2_plan_collaborator_budget() {
    use crate::api::plan::*;
    fn run(req: &PlanRequest, budget: u32) -> (PlanAnalysis, Vec<(PlanId, usize, u32)>) {
        let mut normalized = super::normalize::normalize(req, Network::Signet);
        super::paths::populate(&mut normalized, &super::paths::Options::default());
        let options = super::holders::Options {
            budget: Some(budget),
            observations: Default::default(),
        };
        super::holders::populate_with(&mut normalized, &options);
        (normalized.analysis, options.observations.into_inner())
    }
    fn rows(result: &PlanAnalysis) -> &[PlanAloneRow] {
        assert!(
            matches!(result.refuges[0].alone, PlanFact::KnownUnderPlan(_)),
            "assertion failed: complete supported budget fixture: {:?}",
            result.refuges[0].alone
        );
        match &result.refuges[0].alone {
            PlanFact::KnownUnderPlan(v) => v,
            _ => unreachable!(),
        }
    }
    std::thread::Builder::new()
        .stack_size(crate::par::STACK_BYTES)
        .spawn(|| {
            assert_eq!(PLAN_COLLABORATOR_STEPS, 65_536);
            assert_eq!(crate::spending::ACTUAL_COLLABORATOR_BUDGET, None);
            let mut req = path_request();
            req.refuges[0].template = PlanInput::Declared(PlanTemplate::Custom(PlanText {
                id: PlanId(800),
                text: format!(
                    "wsh(multi(10,{}))",
                    (0..10)
                        .map(|i| format!("@{i}"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            }));
            req.seats = PlanInput::Declared(
                (0..10u8)
                    .map(|i| PlanSeat {
                        id: PlanId(100 + u64::from(i)),
                        typed: i,
                        group: PlanInput::Declared(PlanId(200 + u64::from(i))),
                    })
                    .collect(),
            );
            req.groups = PlanInput::Declared(
                (0..10u8)
                    .map(|i| PlanGroup {
                        id: PlanId(200 + u64::from(i)),
                        letter: PlanInput::Declared(Some(char::from(b'A' + i))),
                        origin: PlanInput::Declared(PlanSeedOrigin::Independent),
                    })
                    .collect(),
            );
            req.people = PlanInput::Declared(
                (0..18u64)
                    .map(|i| PlanPerson {
                        id: PlanId(300 + i),
                        name: format!("person{i}"),
                    })
                    .collect(),
            );
            req.roles = PlanInput::Declared(
                (0..18u64)
                    .map(|i| PlanRole {
                        person: PlanId(300 + i),
                        kind: if i == 0 {
                            PlanRoleKind::Creator
                        } else if i < 10 {
                            PlanRoleKind::Cosigner
                        } else {
                            PlanRoleKind::Helper
                        },
                        held_groups: PlanInput::Declared(if i < 10 {
                            vec![PlanId(200 + i)]
                        } else {
                            vec![]
                        }),
                    })
                    .collect(),
            );
            // Own one key, need the first nine of 17 other people. All subsets of
            // sizes1..8 fail: sum C(17,k)=65535. First size9 is candidate65536.
            let (exact, steps) = run(&req, 65_536);
            assert_eq!(exact.counts.paths, PlanFact::KnownUnderPlan(1));
            assert_eq!(
                rows(&exact)[0].cells,
                vec![PlanFact::KnownUnderPlan(PlanAloneCell::With(
                    (301..310).map(PlanId).collect()
                ))],
                "the answer at candidate65536 is exact, not exhausted"
            );
            assert_eq!(
                steps.iter().find(|s| s.0 == PlanId(300)).map(|s| s.2),
                Some(65_536)
            );
            assert!(
                rows(&exact)[10..]
                    .iter()
                    .all(|r| r.signs_nothing && r.cells.is_empty())
            );
            let (exhausted, steps) = run(&req, 65_535);
            assert!(
                matches!(&rows(&exhausted)[0].cells[0], PlanFact::Unavailable(issues)
            if issues.iter().any(|i| i.code == PlanIssueCode::CollaboratorLimit)),
                "assertion failed: exhaustion one before the answer cannot be Never"
            );
            assert_eq!(
                steps.iter().find(|s| s.0 == PlanId(300)).map(|s| s.2),
                Some(65_535)
            );
            assert_eq!(exhausted.refuges[0].paths, exact.refuges[0].paths);
            assert_eq!(
                exhausted.refuges[0].creator,
                PlanFact::KnownUnderPlan(PlanCreator::Holds)
            );
            assert_eq!(exhausted.refuges[0].needs, PlanFact::KnownUnderPlan(vec![]));
            assert!(
                rows(&exhausted)[10..]
                    .iter()
                    .all(|r| r.signs_nothing && r.cells.is_empty())
            );
            let mut impossible = req.clone();
            if let PlanInput::Declared(roles) = &mut impossible.roles {
                roles[9].kind = PlanRoleKind::Helper;
                roles[9].held_groups = PlanInput::Declared(vec![]);
            }
            let (never, steps) = run(&impossible, 0);
            assert_eq!(
                rows(&never)[0].cells,
                vec![PlanFact::KnownUnderPlan(PlanAloneCell::Never)]
            );
            assert_eq!(
                steps.iter().find(|s| s.0 == PlanId(300)).map(|s| s.2),
                Some(0)
            );
            if let PlanInput::Declared(people) = &mut req.people {
                people.push(PlanPerson {
                    id: PlanId(999),
                    name: "allholder".into(),
                });
            }
            if let PlanInput::Declared(roles) = &mut req.roles {
                roles.push(PlanRole {
                    person: PlanId(999),
                    kind: PlanRoleKind::Executor,
                    held_groups: PlanInput::Declared((200..210).map(PlanId).collect()),
                });
            }
            let (partial, _) = run(&req, 0);
            assert!(
                matches!(&rows(&partial)[0].cells[0], PlanFact::Unavailable(issues)
            if issues.iter().any(|i| i.code == PlanIssueCode::CollaboratorLimit))
            );
            assert_eq!(
                rows(&partial).last().unwrap().cells,
                vec![PlanFact::KnownUnderPlan(PlanAloneCell::Alone)]
            );
            assert!(
                rows(&partial)[10..18]
                    .iter()
                    .all(|r| r.signs_nothing && r.cells.is_empty())
            );
            assert_eq!(partial.basis, req);
        })
        .unwrap()
        .join()
        .unwrap();
}
