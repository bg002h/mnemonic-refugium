//! Spec PR 41 (four PR 40 build questions, §5a, §6, §7) in the library: a
//! written-form failure found by the check run once per slot names the
//! slot ("the written form of every valid member of slot <s> …"), which a
//! writer refuses with and recovery notes, while `member` names the epoch
//! asked for; types and sanity, the script limits aside, do not depend on
//! lock values; `mr units`' mark leaves the slot and epoch out; and the
//! device-record placeholder `THEIR_KIT_MK1_PLATES "THEIR_DEVICE_RECORD"`.
//! Each test is one TRACE row (its name is the row's).

use crate::pr39_common;

use std::collections::BTreeMap;

use md_codec::tag::Tag;
use mr_codec::Error;
use mr_codec::describe::{OpMark, op_mark_lowered};
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row, member_analysis};
use mr_codec::guard::{self, PassphraseSeed, Unengraved, passphrase_seed_lines};
use mr_codec::template::{Keys, parse_template};
use mr_codec::tree::{EBody, ENode, Ids};
use mr_codec::walk::{UnitKind, unit_walk};
use pr39_common::*;

/// A height axis with an anchor and a time axis, so every lock kind has a
/// delta (as `pr40_build`).
const AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_700_000_000),
};

/// The faulty lowering of `pr40_build` (the test's stand-in for an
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

const T: &str = "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))";

fn rows() -> Vec<Row> {
    vec![
        "add-wait:144 keep".parse().unwrap(),
        "keep off".parse().unwrap(),
    ]
}

fn evaluator(strict: bool) -> Result<Evaluator, Error> {
    let t = parse_template(T, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let walk = unit_walk(&t.descriptor).unwrap();
    Evaluator::from_walk_lowered(walk, AXIS, rows(), strict, faulty)
}

fn slot_line(s: usize) -> String {
    format!(
        "internal error (a bug): the written form of every valid member of slot {s} fails its type or sanity check; please report it"
    )
}

fn member_line(e: u64, s: usize) -> String {
    format!(
        "internal error (a bug): the written form of the member at epoch {e}, slot {s} fails its type or sanity check; please report it"
    )
}

// ---- (1) a once-per-slot failure names the slot -----------------------------

/// §5a (spec PR 41 (1)): "A written-form failure found by a check run once
/// per slot names the slot, not an epoch, \"mr: internal error (a bug): the
/// written form of every valid member of slot <s> fails its type or sanity
/// check; please report it\": `create` and `upgrade` print it and exit 1
/// with nothing issued": the writer's evaluator refuses with the slot line
/// (the CLI adds "mr: "), never a row refusal.
#[test]
fn pr41_writer_slot_line() {
    let err = evaluator(true).unwrap_err();
    assert!(
        matches!(err, Error::WrittenFormInvalidSlot { slot: 1, .. }),
        "{err:?}"
    );
    assert_eq!(err.to_string(), slot_line(1));
    // The reason rust-miniscript gives is kept for `Debug`, not printed.
    assert!(!err.to_string().contains("type check"), "{err}");
}

/// §5a (spec PR 41 (1)): "`member` (with or without `--for-spend`) and
/// `address` print the per-member line above for the epoch they were asked
/// for": a slot-wide failure is named by the member asked for, and the
/// slot's refusal is the slot line.
#[test]
fn pr41_member_names_epoch_asked() {
    let ev = evaluator(false).unwrap();
    for e in [0u64, 3, 7] {
        let err = ev.member(e, 1).unwrap_err();
        assert!(
            matches!(err, Error::WrittenFormInvalid { epoch, slot: 1, .. } if epoch == e),
            "{err:?}"
        );
        assert_eq!(err.to_string(), member_line(e, 1));
    }
    assert_eq!(
        ev.slot_refusal(1).map(ToString::to_string),
        Some(slot_line(1))
    );
    // The other slots derive.
    assert!(ev.member(0, 0).is_ok());
    assert!(ev.member(0, 2).is_ok());
}

/// §5a (spec PR 41 (1)): "the other recovery verbs (`export`,
/// `--try-seatings`) and `verify` skip every member of the slot, derive the
/// other slots, and print the slot line with \"note: \" in place of \"mr:
/// \"": recovery's note is the slot line, the owner-policy warnings do not
/// carry it, and the slot is the one skipped.
#[test]
fn pr41_recovery_note_names_slot() {
    let ev = evaluator(false).unwrap();
    assert_eq!(
        guard::written_form_notes(&ev),
        vec![format!("note: {}", slot_line(1))]
    );
    assert_eq!(
        guard::written_form_note(&ev, 1),
        Some(format!("note: {}", slot_line(1)))
    );
    assert_eq!(guard::written_form_note(&ev, 2), None);
    // A slot-wide failure skips every member, so it names no member.
    assert_eq!(guard::written_form_member(&ev, 1), None);
    let table = mr_codec::header::SlotTable::Rows(rows());
    for l in &guard::policy_warnings(&ev, &table).lines {
        assert!(!l.contains("internal error"), "{l}");
    }
}

// ---- (2) types and sanity do not depend on lock values ---------------------

/// §5a (spec PR 41 (2)): "Types and sanity, the script limits aside, do not
/// depend on lock values … So an implementation may run the checked form's
/// type and sanity checks, the script limits aside, and the written form's
/// assertion once per slot": over the rows property's templates with an
/// added deadline or wait, a member's checked and written forms get the
/// same type and sanity verdict at epoch 0 and at its slot's last valid
/// epoch E_s (the build runs them once per slot, each lock at its kind's
/// minimum).
#[test]
fn pr41_type_sanity_value_free() {
    let mut templates = Vec::new();
    for (_, p) in B_POS {
        for x in WSH_X {
            templates.push(format!("wsh({})", placeholders(&p.replace('#', x))));
        }
    }
    let ops = [
        Op::AddWait(144),
        Op::AddDeadlineHeight(1),
        Op::AddDeadlineTime(1),
    ];
    let verdict = |t: &md_codec::tree::Node| {
        let a = member_analysis(t);
        (a.type_error.is_some(), a.sanity_error.is_some())
    };
    let (mut checked, mut bad) = (0usize, Vec::new());
    for t in &templates {
        let Ok(tp) = parse_template(t, Keys::Synthetic, mr_codec::Network::Testnet) else {
            continue;
        };
        let Ok(walk) = unit_walk(&tp.descriptor) else {
            continue;
        };
        let n = walk.units.len();
        for u in 0..n {
            if walk.units[u].kind != UnitKind::Branch && n > 1 {
                continue;
            }
            for op in ops {
                let row: Vec<Op> = (0..n).map(|i| if i == u { op } else { Op::Keep }).collect();
                let Ok(ev) = Evaluator::new(&tp.descriptor, AXIS, vec![Row(row)]) else {
                    continue;
                };
                let Some(last) = ev.last_valid_epoch(1) else {
                    continue;
                };
                let (Ok(m0), Ok(ml)) = (ev.member(0, 1), ev.member(last, 1)) else {
                    continue;
                };
                let (Ok(c0), Ok(cl), Ok(w0), Ok(wl)) =
                    (m0.checked_tree(), ml.checked_tree(), m0.tree(), ml.tree())
                else {
                    continue;
                };
                checked += 1;
                if verdict(c0) != verdict(cl) || verdict(w0) != verdict(wl) {
                    bad.push(format!("{t} unit {u} {op:?} at E_s {last}"));
                }
            }
        }
    }
    assert!(checked > 100, "{checked} members");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- (4) `mr units`' mark --------------------------------------------------

/// §5a (spec PR 41 (4)): "`mr units` and `decode` … mark a unit operation
/// whose written form would fail as a row's only operation … \"internal
/// error (a bug): its written form fails its type or sanity check; please
/// report it\"", the slot and epoch left out; with the real lowering, the
/// operation is available.
#[test]
fn pr41_units_mark_text() {
    let t = parse_template(T, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let walk = unit_walk(&t.descriptor).unwrap();
    let mark = op_mark_lowered(&t.descriptor, &walk.units, 0, Op::AddWait(144), faulty);
    assert!(matches!(mark, OpMark::InternalError(_)), "{mark:?}");
    assert_eq!(
        mark.text(),
        "internal error (a bug): its written form fails its type or sanity check; please report it"
    );
    // The other unit's mark is unchanged.
    let other = op_mark_lowered(&t.descriptor, &walk.units, 1, Op::Off, faulty);
    assert!(!matches!(other, OpMark::InternalError(_)), "{other:?}");
    let mark = op_mark_lowered(
        &t.descriptor,
        &walk.units,
        0,
        Op::AddWait(144),
        mr_codec::lower::lower_member,
    );
    assert_eq!(mark, OpMark::Available);
}

// ---- (3) the device-record placeholder -------------------------------------

/// §6 (spec PR 41 (3)): the closing checklist's co-signer line reads
/// "each co-signer, and each heir whose card is open, runs `mr verify
/// MR1_CARD --network <net> --seeds THEIR_OWN_SEED --keys
/// THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\"` at their kit" (the
/// `--seeds` placeholder double-quoted, §7).
#[test]
fn pr41_placeholder_unengraved_cosigner() {
    let u = Unengraved {
        set_id: "a1b2c3d4".into(),
        digest: "0011223344556677".into(),
        extra_plate_seeds: Vec::new(),
        non_english: Vec::new(),
        replaces_set: false,
        network: mr_codec::Network::Testnet,
        passphrase_seeds: Vec::new(),
        closed_heirs: false,
        sealed_heir: false,
        executor_heir: false,
        untied_possible: false,
        device_record: true,
        keys_may_be_empty: false,
        zero_seats: Vec::new(),
        root: false,
        new_roles: false,
        seedless_creator: false,
        one_seed_card: false,
    };
    let lines = guard::unengraved_lines(&u);
    let want = "each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag";
    assert!(lines.iter().any(|l| l == want), "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("THEIR_KIT_MK1_PLATES_AND_DEVICE_RECORD")),
        "{lines:?}"
    );
}

/// §6 (spec PR 41 (3)): the passphrase step's holder line, "its holder
/// runs `mr verify MR1_CARD --network <net> --keys THEIR_KIT_MK1_PLATES
/// \"THEIR_DEVICE_RECORD\"` at their kit".
#[test]
fn pr41_placeholder_passphrase_holder() {
    let lines = passphrase_seed_lines(
        mr_codec::Network::Signet,
        &[PassphraseSeed {
            seed: 2,
            letter: 'B',
            seats: vec![1, 3],
            hot_seat: None,
            closed_holder: false,
            loose_holder: true,
            zero_seats: Vec::new(),
            exact: false,
        }],
    );
    assert_eq!(
        lines,
        vec![
            "seed 2 (letter B) has a passphrase: each `mr verify` run above that types seed 2, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds".to_owned()
        ]
    );
}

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
