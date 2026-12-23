//! Spec PR 40 (three build readings for the cheapest form, §5a) and the
//! spec PR 39 build review's Minors (`whole-diff-mr-pr39-r1.md`) in the
//! library: the bare-constant warning per constant in pre-order, named by
//! its unit's `mr units` number or "outside every branch"; leaves-up
//! lowering with X read on its written form (the nested `and_v` composite,
//! a lowering-pass unit test); the written-form assertion's text, naming
//! the member, and recovery's note; and a member whose checked form fails
//! is not lowered (M-1). Each test is one TRACE row (its name is the
//! row's).

use crate::pr39_common;

use std::collections::BTreeMap;

use md_codec::tag::Tag;
use mr_codec::Error;
use mr_codec::describe::{OpMark, bare_constant_warnings, op_mark_lowered};
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row, member_analysis};
use mr_codec::guard;
use mr_codec::template::{Keys, parse_template};
use mr_codec::tree::{EBody, ENode, Ids};
use mr_codec::walk::{UnitKind, unit_walk};
use pr39_common::*;

/// A height axis with an anchor and a time axis, so every lock kind has a
/// delta (as `pr39_cheapest_form`).
const AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_700_000_000),
};

/// Letter keys → `@i` placeholders, in order of first appearance.
fn placeholders(text: &str) -> String {
    let mut map: BTreeMap<char, usize> = BTreeMap::new();
    let b: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, &c) in b.iter().enumerate() {
        let lone = c.is_ascii_uppercase()
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != '_')
            && b.get(i + 1).is_none_or(|n| !n.is_ascii_alphanumeric());
        if lone {
            let n = map.len();
            let k = *map.entry(c).or_insert(n);
            out.push_str(&format!("@{k}"));
        } else {
            out.push(c);
        }
    }
    out
}

/// The bare-constant warnings of `template` (without the `warning: ` the
/// CLI's report adds).
fn bare(template: &str) -> Vec<String> {
    let t = parse_template(template, Keys::Synthetic, mr_codec::Network::Testnet)
        .unwrap_or_else(|e| panic!("{template}: {e}"));
    bare_constant_warnings(&unit_walk(&t.descriptor).unwrap())
}

fn at_unit(n: usize) -> String {
    format!("template has a bare 0 or 1 at unit {n}: Coldcard's parser refuses it")
}

const OUTSIDE: &str =
    "template has a bare 0 or 1 outside every branch: Coldcard's parser refuses it";

// ---- (1) the bare-constant warning -----------------------------------------

/// §5a L6638-6640 (spec PR 40 (1)): "once for each such constant, in the
/// template's pre-order, with <n> the `mr units` number of the branch whose
/// subtree holds it": two constants in one branch warn twice; a constant
/// outside every branch before one in a branch warns first.
#[test]
fn pr40_bare_warning_per_constant_preorder() {
    // Unit 1 is the branch `and_b(and_b(pk(@1),a:0),a:0)`.
    assert_eq!(
        bare("wsh(or_d(pk(@0),and_b(and_b(pk(@1),a:0),a:0)))"),
        vec![at_unit(1), at_unit(1)]
    );
    // Units: 0 `pk(@1)`, 1 `pk(@2),0`, 2 `pk(@3)`; the `a:0` of the
    // `and_b` on the root's conjunction comes first in pre-order.
    assert_eq!(
        bare("wsh(and_v(v:and_b(pk(@0),a:0),or_d(pk(@1),andor(pk(@2),0,pk(@3)))))"),
        vec![OUTSIDE.to_owned(), at_unit(1)]
    );
    // Two branches, each with one constant, in pre-order.
    assert_eq!(
        bare("wsh(or_d(andor(pk(@0),0,pk(@1)),andor(pk(@2),0,pk(@3))))"),
        vec![at_unit(0), at_unit(2)]
    );
}

/// §5a L6641-6646 (spec PR 40 (1), r150 I-2): "a constant inside no branch
/// of a template with branches is named \"warning: template has a bare 0
/// or 1 outside every branch: Coldcard's parser refuses it\", whether or
/// not the template has a root unit".
#[test]
fn pr40_bare_warning_outside_every_branch() {
    // With a root unit (the locks outside every branch: `older(144)`).
    let t = "wsh(and_v(v:and_b(pk(@0),a:0),and_v(v:or_d(pk(@1),pk(@2)),older(144))))";
    let tp = parse_template(t, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let walk = unit_walk(&tp.descriptor).unwrap();
    assert!(walk.units.iter().any(|u| u.kind == UnitKind::RootLocks));
    assert_eq!(bare(t), vec![OUTSIDE.to_owned()]);
    // Without one.
    let t = "wsh(and_b(or_d(pk(@0),pk(@1)),a:0))";
    let tp = parse_template(t, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let walk = unit_walk(&tp.descriptor).unwrap();
    assert!(walk.units.iter().all(|u| u.kind == UnitKind::Branch));
    assert_eq!(bare(t), vec![OUTSIDE.to_owned()]);
}

/// §5a L6640-6641 (spec PR 40 (1)): "or of the whole-script root unit of a
/// template with no branch (a template with no miniscript has no constant
/// and never warns)".
#[test]
fn pr40_bare_warning_whole_script_root_unit() {
    assert_eq!(bare("wsh(and_b(pk(@0),a:0))"), vec![at_unit(0)]);
    assert_eq!(
        bare("wsh(and_b(and_b(pk(@0),a:0),a:1))"),
        vec![at_unit(0), at_unit(0)]
    );
    for t in ["wpkh(@0)", "pkh(@0)", "sh(wpkh(@0))", "tr(@0)"] {
        assert!(bare(t).is_empty(), "{t}");
    }
}

// ---- (2) leaves-up lowering, X read on its written form --------------------

/// §5a L6484-6491 (spec PR 40 (2), r150 M-3): the unit test of the lowering
/// pass, "the checked input `wsh(and_v(v:older(9),and_v(v:older(5),pk(@0))))`,
/// both `older()` being inserted locks, whose inner site is written
/// `and_v(v:pk(@0),older(5))` … so the outer site is kept,
/// `and_v(v:older(9),and_v(v:pk(@0),older(5)))`, never swapped": X's last
/// opcode is read on the written X, sites lowered leaves-up.
#[test]
fn pr40_lower_vec_nested_and_v_composite() {
    assert_eq!(
        lower_body("wsh", "and_v(v:@older(9),and_v(v:@older(5),pk(A)))"),
        "and_v(v:older(9),and_v(v:pk(A),older(5)))"
    );
    assert_ne!(
        lower_body("wsh", "and_v(v:@older(9),and_v(v:@older(5),pk(A)))"),
        "and_v(v:and_v(v:pk(A),older(5)),older(9))"
    );
    // In a tap leaf the same.
    assert_eq!(
        lower_body("tr", "and_v(v:@older(9),and_v(v:@older(5),pk(A)))"),
        "and_v(v:older(9),and_v(v:pk(A),older(5)))"
    );
}

// ---- (3) the written-form assertion's text ---------------------------------

/// The faulty lowering of `pr39_cheapest_form` (the test's stand-in for an
/// implementation error): an `or_c` X site's `v:` dropped, which does not
/// type.
fn faulty(checked: &ENode, limit: u32, ids: &mut Ids) -> ENode {
    fn go(n: &mut ENode, limit: u32) {
        if n.tag == Tag::AndOr {
            let kids = n.children_mut();
            if kids[1].tag == Tag::Verify
                && matches!(kids[1].children()[0].body, EBody::Lock(_))
                && kids[1].children()[0].id >= limit
            {
                kids[1] = kids[1].children()[0].clone();
            }
        }
        for c in n.children_mut() {
            go(c, limit);
        }
    }
    let _ = ids;
    let mut t = checked.clone();
    go(&mut t, limit);
    t
}

/// A recovery evaluator whose slot 1 has a written form that fails (the
/// faulty lowering) and whose slot 2 derives.
fn faulty_recovery() -> Evaluator {
    let t = parse_template(
        "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))",
        Keys::Synthetic,
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let rows: Vec<Row> = vec![
        "add-wait:144 keep".parse().unwrap(),
        "keep off".parse().unwrap(),
    ];
    let walk = unit_walk(&t.descriptor).unwrap();
    Evaluator::from_walk_lowered(walk, AXIS, rows, false, faulty).unwrap()
}

fn assertion(e: u64, s: usize) -> String {
    format!(
        "internal error (a bug): the written form of the member at epoch {e}, slot {s} fails its type or sanity check; please report it"
    )
}

/// §5a L6501-6505 (spec PR 40 (3)): `member` and `address` exit with "mr:
/// internal error (a bug): the written form of the member at epoch <e>,
/// slot <s> fails its type or sanity check; please report it" (the CLI
/// adds the "mr: "), naming the member asked for.
#[test]
fn pr40_written_form_error_text() {
    let ev = faulty_recovery();
    for e in [0u64, 2, 5] {
        let err = ev.member(e, 1).unwrap_err();
        assert!(
            matches!(err, Error::WrittenFormInvalid { epoch, slot: 1, .. } if epoch == e),
            "{err:?}"
        );
        assert_eq!(err.to_string(), assertion(e, 1));
        let err = guard::row_check(&ev, 1, &[e]).unwrap_err();
        assert_eq!(err.to_string(), assertion(e, 1));
    }
    // A writer (`create`): the same internal error, never a row refusal.
    let t = parse_template(
        "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))",
        Keys::Synthetic,
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let walk = unit_walk(&t.descriptor).unwrap();
    let err = Evaluator::from_walk_lowered(
        walk,
        AXIS,
        vec!["add-wait:144 keep".parse().unwrap()],
        true,
        faulty,
    )
    .unwrap_err();
    // Spec PR 41 (1): found by the check run once per slot, it names the
    // slot.
    assert_eq!(
        err.to_string(),
        "internal error (a bug): the written form of every valid member of slot 1 fails its type or sanity check; please report it"
    );
}

/// §5a (spec PR 40 (3), review M-2; spec PR 44 (2)): `export` "skips that
/// member … and derives the others, and the recovery verbs name it,
/// printing the same line on stderr with \"note: \" in place of \"mr:
/// \"": the note names the slot (spec PR 41 (1)), and the
/// owner-policy warnings do not carry it (never "owner policy, which
/// `create` refuses").
#[test]
fn pr40_recovery_note_written_form() {
    let ev = faulty_recovery();
    // Spec PR 41 (1): the slot-wide failure is noted by its slot.
    assert_eq!(
        guard::written_form_notes(&ev),
        vec![
            "note: internal error (a bug): the written form of every valid member of slot 1 fails its type or sanity check; please report it"
                .to_owned()
        ]
    );
    let table = mr_codec::header::SlotTable::Rows(vec![
        "add-wait:144 keep".parse().unwrap(),
        "keep off".parse().unwrap(),
    ]);
    let w = guard::policy_warnings(&ev, &table);
    for l in &w.lines {
        assert!(!l.contains("internal error"), "{l}");
        assert!(!l.starts_with("slot 1"), "{l}");
    }
    // Slot 2 derives.
    assert!(ev.member(0, 2).is_ok());
}

// ---- review M-1: a member whose checked form fails is not lowered ----------

/// §5a L6455-6461 (review M-1): "A member whose checked form passes is then
/// **written** … A member whose checked form fails is refused as before":
/// over the rows property's templates, every member whose checked form
/// fails its type or sanity check keeps its checked script.
#[test]
fn pr39m_checked_fail_not_lowered() {
    let mut templates = Vec::new();
    for (_, p) in B_POS {
        for x in WSH_X {
            templates.push(format!("wsh({})", placeholders(&p.replace('#', x))));
        }
        for x in TR_X {
            templates.push(placeholders(&format!("tr(Z,{})", p.replace('#', x))));
        }
    }
    let ops = [
        Op::AddWait(144),
        Op::AddDeadlineHeight(1),
        Op::AddDeadlineTime(1),
    ];
    let (mut failing, mut bad) = (0usize, Vec::new());
    for t in &templates {
        let Ok(tp) = parse_template(t, Keys::Synthetic, mr_codec::Network::Testnet) else {
            continue;
        };
        let Ok(walk) = unit_walk(&tp.descriptor) else {
            continue;
        };
        let n = walk.units.len();
        for u in 0..n {
            for op in ops {
                let mut rows = vec![
                    (0..n)
                        .map(|i| if i == u { op } else { Op::Keep })
                        .collect::<Vec<_>>(),
                ];
                for v in 0..n {
                    if v != u && walk.units[v].kind == UnitKind::Branch {
                        let mut r = rows[0].clone();
                        r[v] = Op::Off;
                        rows.push(r);
                    }
                }
                for r in rows {
                    let Ok(ev) = Evaluator::new(&tp.descriptor, AXIS, vec![Row(r)]) else {
                        continue;
                    };
                    let Ok(m) = ev.member(0, 1) else { continue };
                    let Ok(c) = m.checked_tree() else { continue };
                    let a = member_analysis(c);
                    if a.type_error.is_none() && a.sanity_error.is_none() {
                        continue;
                    }
                    failing += 1;
                    if m.script != m.checked_script() {
                        bad.push(format!("{t}: {} vs {}", m.script, m.checked_script()));
                    }
                }
            }
        }
    }
    assert!(failing > 100, "{failing} failing members");
    assert!(
        bad.is_empty(),
        "{} lowered:\n{}",
        bad.len(),
        bad[..bad.len().min(10)].join("\n")
    );
}

/// §5a L6497-6501 (review M-2): the written-form assertion's failure "is an
/// implementation error, never a refusal of the row": `mr units` marks an
/// operation whose probe meets it with the internal error itself, never as
/// refused by the member row check.
#[test]
fn pr39m_units_mark_internal_error() {
    let t = parse_template(
        "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))",
        Keys::Synthetic,
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let walk = unit_walk(&t.descriptor).unwrap();
    let mark = op_mark_lowered(&t.descriptor, &walk.units, 0, Op::AddWait(144), faulty);
    // Spec PR 41 (4): the mark leaves the slot and epoch out.
    let text =
        "internal error (a bug): its written form fails its type or sanity check; please report it";
    assert_eq!(mark, OpMark::InternalError(text.to_owned()));
    assert_eq!(mark.text(), text);
    // The real lowering: available.
    let mark = op_mark_lowered(
        &t.descriptor,
        &walk.units,
        0,
        Op::AddWait(144),
        mr_codec::lower::lower_member,
    );
    assert_eq!(mark, OpMark::Available);
}

/// Spec §5 "Member (e, s) is valid" (review N-4 of the PR 39 build:
/// `member_valid` reads the member's locks without building its tree or
/// text): it agrees with `member(e, s)` and its `valid` everywhere,
/// including past the last valid epoch, at an epoch that does not exist, a
/// slot outside the table and a slot whose written form fails.
#[test]
fn pr39m_member_valid_agrees_with_member() {
    let t = parse_template(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
        Keys::Synthetic,
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let rows: Vec<Row> = [
        "add-wait:3 keep",
        "keep shift:200",
        "add-deadline-height:5 keep",
    ]
    .iter()
    .map(|r| r.parse().unwrap())
    .collect();
    let ev = Evaluator::new(&t.descriptor, AXIS, rows).unwrap();
    let last = ev.last_existing_epoch().unwrap();
    let mut epochs: Vec<u64> = (0..12).collect();
    epochs.extend([last.saturating_sub(1), last, last + 1, last + 1_000]);
    for s in 0..=ev.slot_count() {
        for &e in &epochs {
            assert_eq!(
                ev.member_valid(e, s),
                ev.member(e, s).is_ok_and(|m| m.valid),
                "({e}, {s})"
            );
        }
    }
    let ev = faulty_recovery();
    for s in 0..=ev.slot_count() {
        for e in 0..4 {
            assert_eq!(
                ev.member_valid(e, s),
                ev.member(e, s).is_ok_and(|m| m.valid),
                "({e}, {s})"
            );
        }
    }
}
