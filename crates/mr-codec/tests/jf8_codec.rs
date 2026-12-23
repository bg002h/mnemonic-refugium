//! Journeys round 8 fix log (phase JF8, errata E58), Part A, codec rows:
//! R8-11, slot 0's reference paths past its last valid epoch E_0. Each test
//! is one TRACE row; the function name is the row's name.

use crate::m3_common;
use crate::m9_common;

use m3_common::{T, tpl};
use mr_codec::Error;
use mr_codec::eval::{Evaluator, Op, Row};
use mr_codec::guard::{self, Outcome, Verb};

/// The r811 time card: two heirs on time locks, Δ one year.
const TIME_CARD: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1900000000)),and_v(v:pkh(@2),after(1950000000)))))";

#[test]
fn jf8_r8_11_reference_paths_continue_slot_0_past_its_last_epoch() {
    // R8-11: slot 1 (`keep keep off`) drops the latest time lock, so it
    // outlives slot 0. Slot 0's reference paths are its member's paths
    // wherever that member is valid, and continue past E_0 with every lock
    // kept at its value by §5's rule (one Δ per epoch), where
    // `member_paths(e, 0)` refuses.
    let ev = Evaluator::new(
        &tpl(TIME_CARD).descriptor,
        T,
        vec![Row(vec![Op::Keep, Op::Keep, Op::Off])],
    )
    .expect("evaluator");
    let e0 = ev.last_valid_epoch(0).expect("E_0");
    let e1 = ev.last_valid_epoch(1).expect("E_1");
    assert!(e1 > e0, "slot 1 outlives slot 0: {e0} {e1}");
    for e in 0..=e0 {
        assert_eq!(
            ev.reference_paths(e).expect("reference"),
            ev.member_paths(e, 0).expect("member"),
            "epoch {e}"
        );
    }
    for e in e0 + 1..=e1 {
        assert!(matches!(
            ev.member_paths(e, 0),
            Err(Error::InvalidMember { slot: 0, .. })
        ));
        let before = ev.reference_paths(e - 1).expect("reference before");
        let here = ev.reference_paths(e).expect("reference past E_0");
        assert_eq!(before.len(), here.len());
        for (p, q) in before.iter().zip(&here) {
            assert_eq!(p.leaves, q.leaves);
            for (a, b) in p.locks.iter().zip(&q.locks) {
                assert_eq!(b.value - a.value, 31_536_000, "epoch {e}");
            }
        }
    }
    // The other refusals stand: a slot-0 epoch that does not exist.
    assert!(ev.reference_paths(u64::MAX).is_err());
}

#[test]
fn jf8_a_r1_far_delays_past_slot_0_compare_with_its_reference_paths() {
    // Review r1 M-1: `create` never asks the far-lock test past E_0 (it
    // refuses a card whose slot 0 ends before the first receivable epoch),
    // but `guard::far_delays` is public and decides any member. On the r811
    // time card (row `keep keep off`, E_0 = 6) slot 1's member at E_0 + 1
    // compares with slot 0's reference paths: `Ok`, no far path (its
    // `member_paths(e, 0)` gave `InvalidMember { epoch: 7, slot: 0 }`).
    let ev = Evaluator::new(
        &tpl(TIME_CARD).descriptor,
        T,
        vec![Row(vec![Op::Keep, Op::Keep, Op::Off])],
    )
    .expect("evaluator");
    let e0 = ev.last_valid_epoch(0).expect("E_0");
    assert_eq!(e0, 6);
    let tip = m9_common::tip_at(916_000, 1_759_300_000);
    let r = guard::far_delays(&ev, e0 + 1, 1, tip, m9_common::L30, false);
    assert!(matches!(&r, Ok(f) if f.is_empty()), "{r:?}");
}

/// Slot 0 dies at E_0 = 1,302 (Δ 262,144 blocks); a row that turns the
/// latest `after()` off lives to 1,902.
const TWO_AFTERS: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(158546400)))))";

#[test]
fn jf8_a_r1_lockup_window_verdict_past_slot_0_names_its_epochs() {
    // Review r1 M-2: a lock-up row that outlives slot 0, whose window is
    // short at every epoch: `add-wait:4320` gives @0 a 4,320-block wait,
    // `to-wait:4320` gives @1 the same, `off` drops the latest heir. The
    // lock-up window verdict is a refusal over epochs 0-1902, past E_0 =
    // 1,302: a window test that went silent past E_0 would print 0-1302,
    // and one that read slot 0's member there would err.
    let ev = m9_common::ev(
        TWO_AFTERS,
        m9_common::hx(262_144),
        &["add-wait:4320 to-wait:4320 off"],
    );
    assert_eq!(ev.last_valid_epoch(0), Some(1_302));
    assert_eq!(ev.last_valid_epoch(1), Some(1_902));
    assert!(guard::is_lockup(&ev, 1).expect("lock-up"));
    let mut c = m9_common::ctx(m9_common::tip(900_000), Verb::Create);
    c.check_all_epochs = true;
    let v = guard::lockup_window_verdict(&ev, 1, &c).expect("verdict");
    assert_eq!(v.outcome, Outcome::Refuse, "{:?}", v.lines);
    assert_eq!(
        v.lines.first().map(String::as_str),
        Some(
            "slot 1, epochs 0-1902: the @0 path opens 0 blocks before the @1 path, less than --min-lead"
        ),
        "{:?}",
        v.lines
    );
}
