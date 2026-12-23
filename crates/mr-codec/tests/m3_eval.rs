//! M3: the member evaluator (spec §5 epochs, §5a rows and evaluation). One
//! test per TRACE row.

use crate::m3_common;

use m3_common::*;
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Lead, MAX_SLOTS, Op, Row, Tip, scale};
use mr_codec::tree::{AbsKind, LOCKTIME_THRESHOLD, MAX_ABSOLUTE_LOCKTIME};

const DH: i64 = 52_560;
const DT: i64 = 31_536_000;
const OLDER_T: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))";
/// The same with a time-based older: (1 << 22) | 144.
const OLDER_TIME_T: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(4194448))))";
const TIME_AFTER_T: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1800000000))))";
const OR_I: &str = "wsh(or_i(pk(@0),pk(@1)))";

/// Both deltas; height anchor from the header, time anchor 1,700,000,000.
const BOTH: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_700_000_000),
};

fn refused_unit(t: &str, axis: EpochAxis, row: &str, unit: usize) {
    match refusal(t, axis, row) {
        Error::OpRefused { unit: u, .. } => assert_eq!(u, unit, "{t} [{row}]"),
        other => panic!("{t} [{row}]: {other:?}"),
    }
}

fn lock_values(t: &str, axis: EpochAxis, r: &[&str], e: u64, s: usize) -> Vec<i64> {
    ev_ok(t, axis, r)
        .member(e, s)
        .unwrap()
        .locks
        .iter()
        .map(|l| l.value)
        .collect()
}

// ---- the operations (spec §5a table) --------------------------------------

#[test]
fn m3_eval_op_keep() {
    // "keep | none | unchanged".
    for (t, axis) in [(OWNER_HEIR, H), (OWNER_HEIR_TR, H), (OR_C, NONE)] {
        let e = ev_ok(t, axis, &["keep keep"]);
        let ep = e.last_existing_epoch().unwrap().min(3);
        assert_eq!(
            e.member(ep, 1).unwrap().script,
            e.member(ep, 0).unwrap().script,
            "{t}"
        );
        assert_eq!(
            e.member(ep, 1).unwrap().tree().unwrap().clone(),
            e.member(ep, 0).unwrap().tree().unwrap().clone(),
            "{t}"
        );
    }
    assert_eq!(Row::identity(3), "keep keep keep".parse().unwrap());
    assert_eq!(
        Op::Keep.opcode(),
        None,
        "keep has no opcode (mask bit clear)"
    );
}

#[test]
fn m3_eval_op_off() {
    // "off | none | the branch is removed. Not valid on the root unit."
    assert_eq!(script(OWNER_HEIR, H, "keep off"), "wsh(pk(@0))");
    assert_eq!(
        script(OWNER_HEIR, H, "off keep"),
        "wsh(and_v(v:pkh(@1),after(1260000)))"
    );
    let m = member1(OWNER_HEIR, H, "keep off", 0);
    assert_eq!(m.removed_units, [1]);
    refused_unit(
        "wsh(and_v(v:older(144),or_d(pk(@0),pk(@1))))",
        NONE,
        "keep keep off",
        2,
    );
    assert_eq!(Op::Off.opcode(), Some(0));
}

#[test]
fn m3_eval_op_scale() {
    // "every older() value v (its 16-bit value field; the time flag is kept)
    // → min(65535, max(1, ⌊v · 2ᵏ⌋))".
    assert_eq!(scale(144, -1), 72);
    assert_eq!(scale(3, -1), 1);
    assert_eq!(scale(1, -15), 1, "never below 1");
    assert_eq!(scale(144, 15), 65535, "never above 65535");
    assert_eq!(scale(65535, 1), 65535);
    assert_eq!(scale(100, 2), 400);
    assert_eq!(
        script(OLDER_T, NONE, "keep scale:-1"),
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(72))))"
    );
    assert_eq!(
        script(OLDER_T, NONE, "keep scale:+15"),
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(65535))))"
    );
    assert_eq!(
        script(OLDER_T, NONE, "keep scale:-15"),
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1))))"
    );
    // Time flag kept: (1<<22)|144 → (1<<22)|72.
    assert_eq!(
        script(OLDER_TIME_T, NONE, "keep scale:-1"),
        format!(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older({}))))",
            (1 << 22) | 72
        )
    );
    for row in ["keep scale:0", "keep scale:16", "keep scale:-16"] {
        refused_unit(OLDER_T, NONE, row, 1);
    }
    refused_unit(OLDER_T, NONE, "scale:-1 keep", 0); // no older()
    assert_eq!(Op::Scale(-1).opcode(), Some(1));
}

#[test]
fn m3_eval_op_set_wait() {
    // "every older() value field → v, in that lock's own units".
    assert_eq!(
        script(OLDER_T, NONE, "keep set-wait:10"),
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(10))))"
    );
    assert_eq!(
        script(OLDER_TIME_T, NONE, "keep set-wait:10"),
        format!(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older({}))))",
            (1 << 22) | 10
        )
    );
    for row in ["keep set-wait:0", "keep set-wait:65536"] {
        refused_unit(OLDER_T, NONE, row, 1);
    }
    refused_unit(OLDER_T, NONE, "set-wait:10 keep", 0);
    assert_eq!(Op::SetWait(1).opcode(), Some(2));
}

#[test]
fn m3_eval_op_add_wait() {
    // "valid only on a branch, or a root unit that is the whole script, with
    // no older(), and never on a sortedmulti or sortedmulti_a unit".
    assert_eq!(
        script(OWNER_HEIR, H, "add-wait:65535 keep"),
        "wsh(andor(pk(@0),tv:older(65535),and_v(v:pkh(@1),after(1260000))))"
    );
    assert_eq!(
        script("wsh(multi(2,@0,@1,@2))", NONE, "add-wait:144"),
        "wsh(and_n(multi(2,@0,@1,@2),tv:older(144)))"
    );
    refused_unit(OLDER_T, NONE, "keep add-wait:10", 1); // has an older()
    refused_unit(
        "wsh(and_v(v:after(900000),or_d(pk(@0),pk(@1))))",
        H,
        "keep keep add-wait:1",
        2,
    );
    refused_unit("wsh(sortedmulti(2,@0,@1,@2))", NONE, "add-wait:144", 0);
    refused_unit(
        "tr(NUMS,{sortedmulti_a(2,@0,@1,@2),pk(@3)})",
        NONE,
        "add-wait:144 keep",
        0,
    );
    refused_unit("wpkh(@0)", NONE, "add-wait:144", 0);
    for row in ["add-wait:0 keep", "add-wait:65536 keep"] {
        refused_unit(OWNER_HEIR, H, row, 0);
    }
    assert_eq!(Op::AddWait(1).opcode(), Some(3));
}

#[test]
fn m3_eval_op_shift() {
    // "every after() of the unit moves j epochs: its epoch offset becomes
    // e + j".
    assert_eq!(
        lock_values(OWNER_HEIR, H, &["keep shift:+1"], 0, 1),
        [1_260_000 + DH]
    );
    assert_eq!(
        lock_values(OWNER_HEIR, H, &["keep shift:+1"], 2, 1),
        [1_260_000 + 3 * DH]
    );
    assert_eq!(
        lock_values(OWNER_HEIR, H, &["keep shift:-1"], 2, 1),
        [1_260_000 + DH]
    );
    for row in ["keep shift:0", "keep shift:65536", "keep shift:-65536"] {
        refused_unit(OWNER_HEIR, H, row, 1);
    }
    assert!(ev(OWNER_HEIR, H, &["keep shift:65535"]).is_ok());
    refused_unit(OWNER_HEIR, H, "shift:+1 keep", 0); // no after()
    assert_eq!(Op::Shift(1).opcode(), Some(4));
}

#[test]
fn m3_eval_op_open() {
    // "every lock → the minimum of its kind"; not shifted by the epoch.
    assert_eq!(lock_values(OWNER_HEIR, H, &["keep open"], 5, 1), [1]);
    assert_eq!(
        lock_values(OWNER_HEIR, H, &["keep open"], 5, 0),
        [1_260_000 + 5 * DH]
    );
    assert_eq!(
        script(OLDER_T, NONE, "keep open"),
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1))))"
    );
    assert_eq!(
        script(OLDER_TIME_T, NONE, "keep open"),
        format!("wsh(or_d(pk(@0),and_v(v:pk(@1),older({}))))", (1 << 22) | 1)
    );
    assert_eq!(
        lock_values(TIME_AFTER_T, T, &["keep open"], 3, 1),
        [500_000_000]
    );
    // Refused on a unit with no lock.
    refused_unit(OWNER_HEIR, H, "open keep", 0);
    assert_eq!(Op::Open.opcode(), Some(5));
}

#[test]
fn m3_eval_op_to_wait() {
    // "a height after becomes block older(v), a time after becomes time
    // older((1<<22) | v). Refused on a unit whose after()s are of both kinds."
    assert_eq!(
        script(OWNER_HEIR, H, "keep to-wait:144"),
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))"
    );
    assert_eq!(
        script(TIME_AFTER_T, T, "keep to-wait:10"),
        format!(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older({}))))",
            (1 << 22) | 10
        )
    );
    let both = "wsh(or_d(pk(@0),and_v(v:after(900000),and_v(v:pk(@1),after(1800000000)))))";
    refused_unit(both, BOTH, "keep to-wait:1", 1);
    refused_unit(OWNER_HEIR, H, "to-wait:1 keep", 0);
    refused_unit(OWNER_HEIR, H, "keep to-wait:0", 1);
    assert_eq!(Op::ToWait(1).opcode(), Some(6));
}

#[test]
fn m3_eval_op_to_deadline() {
    // "every older() → after() of the matching kind … at epoch offset e + j
    // of that kind's deadline function. j = 0 lands exactly on D_k(e)."
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))";
    let e = ev_ok(t, H, &["keep to-deadline:0", "keep to-deadline:+2"]);
    for epoch in [0, 3, 100] {
        let d = e.deadline(AbsKind::Height, epoch).unwrap();
        assert_eq!(d, 900_000 + epoch as i64 * DH);
        let m = e.member(epoch, 1).unwrap();
        assert_eq!(m.locks[0].value, d, "j = 0 lands on D(e)");
        assert_eq!(m.locks[0].kind, AbsKind::Height);
        assert_eq!(e.member(epoch, 2).unwrap().locks[0].value, d + 2 * DH);
    }
    // A time older becomes a time after.
    let tt = EpochAxis {
        anchor_time: Some(1_700_000_000),
        ..T
    };
    let m = ev_ok(OLDER_TIME_T, tt, &["keep to-deadline:0"])
        .member(1, 1)
        .unwrap();
    assert_eq!(m.locks[0].kind, AbsKind::Time);
    assert_eq!(m.locks[0].value, 1_700_000_000 + DT);
    refused_unit(t, H, "to-deadline:0 keep", 0); // no older()
    refused_unit(t, NONE, "keep to-deadline:0", 1); // no deadline function
    assert_eq!(Op::ToDeadline(0).opcode(), Some(7));
}

#[test]
fn m3_eval_op_add_deadline_height() {
    // "adds a height after(D_height(e + j)) … Needs the height deadline
    // function."
    let e = ev_ok(OWNER_HEIR, H, &["add-deadline-height:+1 keep"]);
    assert_eq!(
        e.member(0, 1).unwrap().checked_script(),
        "wsh(andor(pk(@0),tv:after(1312560),and_v(v:pkh(@1),after(1260000))))"
    );
    assert_eq!(e.member(1, 1).unwrap().locks[0].value, 1_260_000 + 2 * DH);
    assert_eq!(
        script(OR_I, H, "add-deadline-height:0 keep"),
        "wsh(or_i(and_n(pk(@0),tv:after(900000)),pk(@1)))"
    );
    refused_unit(OWNER_HEIR, H, "keep add-deadline-height:0", 1); // has an after()
    refused_unit(OR_I, T, "add-deadline-height:0 keep", 0); // no height function
    refused_unit(
        "wsh(sortedmulti(2,@0,@1,@2))",
        H,
        "add-deadline-height:0",
        0,
    );
    refused_unit(OR_I, H, "add-deadline-height:65536 keep", 0);
    assert_eq!(Op::AddDeadlineHeight(0).opcode(), Some(8));
}

#[test]
fn m3_eval_op_add_deadline_time() {
    // "the same for time: adds after(D_time(e + j)). Needs the time deadline
    // function."
    let tt = EpochAxis {
        anchor_time: Some(1_700_000_000),
        ..T
    };
    let e = ev_ok(OR_I, tt, &["add-deadline-time:0 keep"]);
    assert_eq!(
        e.member(0, 1).unwrap().checked_script(),
        "wsh(or_i(and_n(pk(@0),tv:after(1700000000)),pk(@1)))"
    );
    let l = e.member(1, 1).unwrap().locks[0];
    assert_eq!((l.kind, l.value), (AbsKind::Time, 1_700_000_000 + DT));
    refused_unit(OR_I, H, "add-deadline-time:0 keep", 0); // no time function
    refused_unit(OR_I, T, "add-deadline-time:0 keep", 0); // a delta but no anchor
    // "add-deadline on a unit that has an after() of either kind".
    refused_unit(OWNER_HEIR, BOTH, "keep add-deadline-time:0", 1);
    assert_eq!(Op::AddDeadlineTime(0).opcode(), Some(9));
}

// ---- evaluation ------------------------------------------------------------

#[test]
fn m3_eval_i64_kind_from_lock() {
    // "All lock arithmetic is in signed 64-bit integers, and a lock's kind
    // always comes from the lock … never from the number."
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(499990000))))";
    let e = ev_ok(t, BOTH, &[]);
    // Epoch 1 exists (the time function is in range) …
    assert!(e.epoch_exists(1));
    let l = e.member(1, 0).unwrap().locks[0];
    // … and the height lock that crossed 500,000,000 is still a height, out
    // of range, not a time.
    assert_eq!(l.kind, AbsKind::Height);
    assert_eq!(l.value, 499_990_000 + DH);
    assert!(!l.in_range);
    assert!(!e.member(1, 0).unwrap().valid);
    // A swap keeps the kind the swap made: a time older's deadline is a time.
    let tt = EpochAxis {
        anchor_time: Some(1_700_000_000),
        ..BOTH
    };
    let m = ev_ok(OLDER_TIME_T, tt, &["keep to-deadline:0"])
        .member(0, 1)
        .unwrap();
    assert_eq!(m.locks[0].kind, AbsKind::Time);
    // 64-bit: a shift far below zero is represented exactly before the clamp
    // (it does not fit 32 bits).
    let m = member1(OWNER_HEIR, H, "keep shift:-65535", 0);
    assert_eq!(m.locks[0].unclamped, 1_260_000 - 65_535 * DH);
    assert!(m.locks[0].unclamped < i64::from(i32::MIN));
    assert_eq!(m.locks[0].value, 1);
}

#[test]
fn m3_eval_step1_order() {
    // "removals (off) are applied last, innermost first, to the tree as
    // already rewritten by the same row": the add-wait that turned the or_d
    // into an andor survives the removal of its Z.
    let m = member1(OWNER_HEIR, H, "add-wait:144 off", 0);
    assert_eq!(m.checked_script(), "wsh(and_n(pk(@0),tv:older(144)))");
    assert_sane(&m);
    // Keyed by original unit identity: unit 2 is scaled although unit 1 is
    // removed.
    let t = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))";
    assert_eq!(
        script(t, NONE, "keep off scale:-1"),
        "wsh(or_d(pk(@0),and_v(v:pk(@2),older(144))))"
    );
    // Innermost first: emptying the inner or_i removes the or_d's Z.
    assert_eq!(script(t, NONE, "keep off off"), "wsh(pk(@0))");
    // A removal cascading into an add-wait's andor pair.
    assert_eq!(
        script(OR_C, NONE, "add-wait:144 off"),
        "wsh(and_v(and_v(v:pk(@0),v:older(144)),pk(@2)))"
    );
}

#[test]
fn m3_eval_step2_values() {
    // "A template after(H) of kind k, with shift j: H + (e + j)·Δ_k. A lock
    // made by to-deadline or add-deadline with argument j: A_k + (e + j)·Δ_k.
    // A lock set by open: its kind's minimum, not shifted."
    let two = "wsh(or_i(and_v(v:pk(@0),after(1300000)),and_v(v:pk(@1),after(1260000))))";
    assert_eq!(
        lock_values(two, H, &["shift:+2 keep"], 3, 1),
        [1_300_000 + 5 * DH, 1_260_000 + 3 * DH]
    );
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))";
    // Header anchor A = 900,000 (no height after in the template).
    assert_eq!(
        lock_values(t, H, &["keep to-deadline:-1"], 4, 1),
        [900_000 + 3 * DH]
    );
    assert_eq!(
        lock_values(OR_I, H, &["add-deadline-height:+2 keep"], 1, 1),
        [900_000 + 3 * DH]
    );
    // An add-deadline anchored on the template's smallest height after.
    assert_eq!(
        lock_values(OWNER_HEIR, H, &["add-deadline-height:0 keep"], 2, 1)[0],
        1_260_000 + 2 * DH
    );
    assert_eq!(lock_values(OWNER_HEIR, H, &["keep open"], 7, 1), [1]);
}

#[test]
fn m3_eval_step3_clamp() {
    // "a value below its kind's minimum becomes the minimum (the member is
    // then open)."
    let e = ev_ok(OWNER_HEIR, H, &["keep shift:-30"]);
    let l = e.member(0, 1).unwrap().locks[0];
    assert_eq!(
        (l.unclamped, l.value, l.clamped),
        (1_260_000 - 30 * DH, 1, true)
    );
    let l = e.member(30, 1).unwrap().locks[0];
    assert_eq!(
        (l.unclamped, l.value, l.clamped),
        (1_260_000, 1_260_000, false)
    );
    // A time lock clamps at 500,000,000, keeping its kind.
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(500000100))))";
    let axis = EpochAxis {
        delta_time: Some(9_830_400),
        ..NONE
    };
    let l = ev_ok(t, axis, &["keep shift:-1"])
        .member(0, 1)
        .unwrap()
        .locks[0];
    assert_eq!(l.kind, AbsKind::Time);
    assert_eq!(
        (l.unclamped, l.value, l.clamped),
        (500_000_100 - 9_830_400, 500_000_000, true)
    );
    assert!(
        ev_ok(t, axis, &["keep shift:-1"])
            .member(0, 1)
            .unwrap()
            .valid
    );
    // A value above its kind's range makes that member invalid, per member
    // (stress-2 ENC I2; V m3_eval_vec_epoch21_member_invalid): OWNER_HEIR,
    // Δ = 16,384, shift:+30420: member (21, 1) is invalid, (21, 0) valid.
    let e = ev_ok(OWNER_HEIR, hx16(), &["keep shift:+30420"]);
    assert!(!e.member(21, 1).unwrap().valid);
    assert!(e.member(21, 0).unwrap().valid);
}

#[test]
fn m3_eval_kind_minimums() {
    // "height after → after(1); time after → after(500000000); block older →
    // older(1); time older → one 512-s unit."
    assert_eq!(AbsKind::Height.minimum(), 1);
    assert_eq!(AbsKind::Time.minimum(), LOCKTIME_THRESHOLD);
    assert_eq!(LOCKTIME_THRESHOLD, 500_000_000);
    assert_eq!(lock_values(OWNER_HEIR, H, &["keep open"], 0, 1), [1]);
    assert_eq!(
        lock_values(TIME_AFTER_T, T, &["keep open"], 0, 1),
        [500_000_000]
    );
    assert!(script(OLDER_T, NONE, "keep open").contains("older(1)"));
    assert!(script(OLDER_TIME_T, NONE, "keep open").contains(&format!("older({})", (1 << 22) | 1)));
}

#[test]
fn m3_eval_removal_table() {
    // or_b / or_d / or_i: the survivor stands alone; or_b's s: is dropped.
    assert_eq!(
        script("wsh(or_b(pk(@0),s:pk(@1)))", NONE, "off keep"),
        "wsh(pk(@1))"
    );
    assert_eq!(script(OWNER_HEIR, H, "keep off"), "wsh(pk(@0))");
    assert_eq!(
        script(
            "wsh(or_i(and_v(v:pk(@0),older(144)),pk(@1)))",
            NONE,
            "keep off"
        ),
        "wsh(and_v(v:pk(@0),older(144)))"
    );
    // or_c(X,Z): a surviving X becomes v:X; a surviving Z stands alone.
    assert_eq!(
        script(OR_C, NONE, "keep off"),
        "wsh(and_v(v:pk(@0),pk(@2)))"
    );
    assert_eq!(
        script(OR_C, NONE, "off keep"),
        "wsh(and_v(v:pk(@1),pk(@2)))"
    );
    // andor: Z alone; a pair with a B Y → andor(X,Y,0); otherwise and_v(v:X,Y).
    let a = "wsh(andor(pk(@0),older(144),pk(@1)))";
    assert_eq!(script(a, NONE, "off keep"), "wsh(pk(@1))");
    assert_eq!(script(a, NONE, "keep off"), "wsh(and_n(pk(@0),older(144)))");
    let av = "wsh(and_v(andor(pk(@0),v:pk(@1),v:pk(@2)),pk(@3)))";
    assert_eq!(
        script(av, NONE, "keep off"),
        "wsh(and_v(and_v(v:pk(@0),v:pk(@1)),pk(@3)))"
    );
    // A constant 0 counts as removed and cascades: l: and and_n.
    let l = "wsh(or_d(pk(@0),l:and_v(v:pk(@1),older(144))))";
    assert_eq!(script(l, NONE, "keep keep off"), "wsh(pk(@0))");
    assert_eq!(
        script(
            "wsh(or_d(pk(@0),and_n(pk(@1),older(144))))",
            NONE,
            "keep off keep"
        ),
        "wsh(pk(@0))"
    );
    // No dead 0 is ever left standing.
    let s = script(l, NONE, "keep keep off");
    assert!(!s.contains("or_i(0,"), "{s}");
    // A constant takes only keep.
    refused_unit(l, NONE, "keep off keep", 1);
    // Empty splits cascade; no enclosing alternative: refused.
    let nested = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))";
    assert_eq!(script(nested, NONE, "keep off off"), "wsh(pk(@0))");
    assert!(matches!(
        refusal(nested, NONE, "off off off"),
        Error::NoSpendingPath { slot: 1 }
    ));
    // A removed tap leaf's sibling moves up.
    assert_eq!(
        script("tr(@0,{pk(@1),{pk(@2),pk(@3)}})", NONE, "keep off keep"),
        "tr(@0,{pk(@1),pk(@3)})"
    );
    assert_eq!(
        script(
            "tr(@0,{or_d(pk(@1),and_v(v:pk(@2),older(144))),pk(@3)})",
            NONE,
            "keep keep off"
        ),
        "tr(@0,or_d(pk(@1),and_v(v:pk(@2),older(144))))"
    );
    // Every removal above yields a sane member.
    for (t, axis, row) in [
        ("wsh(or_b(pk(@0),s:pk(@1)))", NONE, "off keep"),
        (OR_C, NONE, "keep off"),
        (a, NONE, "keep off"),
        (av, NONE, "keep off"),
        (l, NONE, "keep keep off"),
        (OWNER_HEIR, H, "off keep"),
    ] {
        assert_sane(&member1(t, axis, row, 0));
    }
}

#[test]
fn m3_eval_removal_tap_tree() {
    // "removing every leaf leaves a key-path-only tr()".
    assert_eq!(
        script("tr(@0,{pk(@1),{pk(@2),pk(@3)}})", NONE, "off off off"),
        "tr(@0)"
    );
    assert_eq!(
        script("tr(@0,and_v(v:pk(@1),after(900000)))", H, "off"),
        "tr(@0)"
    );
    assert_eq!(
        script(OWNER_HEIR_TR, H, "off keep"),
        "tr(UNSPENDABLE(liana),and_v(v:pk(@1),after(1260000)))"
    );
    // With an unspendable internal key that key-path-only tr() has no
    // spending path (§5a row check); the evaluator returns it, M9 refuses.
    assert_eq!(
        script("tr(NUMS,and_v(v:pk(@0),after(900000)))", H, "off"),
        "tr(NUMS)"
    );
}

#[test]
fn m3_eval_addwait_or_d() {
    // "the X of or_d(X,Z): the split becomes andor(X,tv:older(v),Z)" (the
    // checked form, spec PR 39).
    let m = member1(OWNER_HEIR, H, "add-wait:144 keep", 0);
    assert_eq!(
        m.checked_script(),
        "wsh(andor(pk(@0),tv:older(144),and_v(v:pkh(@1),after(1260000))))"
    );
    assert_sane(&m);
    // An n:-headed X takes the or_d rewrite, not a descent.
    let t = "wsh(or_d(n:pk(@0),and_v(v:pk(@1),after(900000))))";
    assert_eq!(
        script(t, H, "add-wait:144 keep"),
        "wsh(andor(n:pk(@0),tv:older(144),and_v(v:pk(@1),after(900000))))"
    );
}

#[test]
fn m3_eval_addwait_or_c() {
    // "the X of or_c(X,Z): the split becomes andor(X,v:older(v),Z)".
    let m = member1(OR_C, NONE, "add-wait:144 keep", 0);
    assert_eq!(
        m.script,
        "wsh(and_v(andor(pk(@0),v:older(144),v:pk(@1)),pk(@2)))"
    );
    assert_sane(&m);
}

#[test]
fn m3_eval_addwait_and_n_form() {
    // "a unit X that is B, u and e takes the and_n form: X becomes
    // and_n(X,tv:older(v))" (the checked form, spec PR 39).
    use mr_codec::tree::{ScriptCtx, type_of};
    let e = ev_ok("wsh(or_i(pk(@0),pkh(@1)))", NONE, &[]);
    let unit = e.walk().root.find(e.units()[1].alt.unwrap().id()).unwrap();
    let ty = type_of(unit, ScriptCtx::Segwitv0).unwrap();
    assert!(ty.b && ty.u && ty.e, "pkh is B, u, e");
    let m = member1("wsh(or_i(pk(@0),pkh(@1)))", NONE, "keep add-wait:144", 0);
    assert_eq!(
        m.checked_script(),
        "wsh(or_i(pk(@0),and_n(pkh(@1),tv:older(144))))"
    );
    assert_sane(&m);
    for (t, row, want) in [
        (
            "wsh(multi(2,@0,@1,@2))",
            "add-wait:144",
            "wsh(and_n(multi(2,@0,@1,@2),tv:older(144)))",
        ),
        (
            "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))",
            "add-wait:144",
            "wsh(and_n(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),tv:older(144)))",
        ),
        (
            "wsh(or_b(pk(@0),s:pk(@1)))",
            "keep add-wait:144",
            "wsh(or_b(pk(@0),s:and_n(pk(@1),tv:older(144))))",
        ),
    ] {
        let m = member1(t, NONE, row, 0);
        assert_eq!(m.checked_script(), want);
        assert_sane(&m);
    }
}

#[test]
fn m3_eval_addwait_and_v_form() {
    // "every other unit (including a B, e unit that is not u) takes the
    // and_v form … for the (X, Y) pair of an andor, Y becomes
    // and_v(v:older(v),Y); for any other X, and_v(v:older(v),X)", descending
    // through n: and v: only.
    use mr_codec::tree::{ScriptCtx, type_of};
    let t = "wsh(or_i(j:multi(2,@0,@1),pk(@2)))";
    let e = ev_ok(t, NONE, &[]);
    let ty = type_of(
        e.walk().root.find(e.units()[0].alt.unwrap().id()).unwrap(),
        ScriptCtx::Segwitv0,
    )
    .unwrap();
    assert!(ty.b && !ty.e, "j:multi is d but not e");
    for (t, axis, row, want) in [
        (
            t,
            NONE,
            "add-wait:144 keep",
            "wsh(or_i(and_v(v:older(144),j:multi(2,@0,@1)),pk(@2)))",
        ),
        (
            "wsh(or_i(thresh(2,pk(@0),s:pk(@1),sln:after(900000)),pk(@2)))",
            H,
            "add-wait:144 keep",
            "wsh(or_i(and_v(v:older(144),thresh(2,pk(@0),s:pk(@1),sln:after(900000))),pk(@2)))",
        ),
        (
            "wsh(or_i(j:and_v(v:pk(@0),after(900000)),pk(@1)))",
            H,
            "add-wait:144 keep",
            "wsh(or_i(and_v(v:older(144),j:and_v(v:pk(@0),after(900000))),pk(@1)))",
        ),
        (
            "wsh(andor(pk(@0),pk(@1),and_v(v:pk(@2),after(900000))))",
            H,
            "add-wait:144 keep",
            "wsh(andor(pk(@0),and_v(v:older(144),pk(@1)),and_v(v:pk(@2),after(900000))))",
        ),
        // Descent through v: (the Z of an or_c).
        (
            OR_C,
            NONE,
            "keep add-wait:144",
            "wsh(and_v(or_c(pk(@0),v:and_v(v:older(144),pk(@1))),pk(@2)))",
        ),
        // The non-d child of an or_i in the X of an or_d.
        (
            "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))",
            NONE,
            "add-wait:9 keep keep",
            "wsh(or_d(or_i(and_v(v:older(9),and_v(v:pk(@0),pk(@1))),pk(@2)),and_v(v:pk(@3),older(144))))",
        ),
    ] {
        let m = member1(t, axis, row, 0);
        assert_eq!(m.checked_script(), want, "{t}");
        assert_sane(&m);
    }
}

#[test]
fn m3_eval_add_deadline_rewrites() {
    // "inserts after(D_k(e + j)) by exactly the add-wait rewrites above".
    for (t, row, want) in [
        (
            OWNER_HEIR,
            "add-deadline-height:+1 keep",
            "wsh(andor(pk(@0),tv:after(1312560),and_v(v:pkh(@1),after(1260000))))",
        ),
        (
            OR_C,
            "add-deadline-height:0 keep",
            "wsh(and_v(andor(pk(@0),v:after(900000),v:pk(@1)),pk(@2)))",
        ),
        (
            "wsh(multi(2,@0,@1,@2))",
            "add-deadline-height:0",
            "wsh(and_n(multi(2,@0,@1,@2),tv:after(900000)))",
        ),
        (
            "wsh(or_i(j:multi(2,@0,@1),pk(@2)))",
            "add-deadline-height:0 keep",
            "wsh(or_i(and_v(v:after(900000),j:multi(2,@0,@1)),pk(@2)))",
        ),
        (
            "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))",
            "add-deadline-height:0",
            "wsh(and_v(v:after(900000),thresh(2,pk(@0),s:pk(@1),sln:older(144))))",
        ),
    ] {
        let m = member1(t, H, row, 0);
        assert_eq!(m.checked_script(), want, "{t}");
        assert_sane(&m);
    }
    // The lock moves with the epoch like a to-deadline lock.
    assert_eq!(
        lock_values(OR_C, H, &["add-deadline-height:0 keep"], 4, 1),
        [900_000 + 4 * DH]
    );
}

// ---- epochs (spec §5) ------------------------------------------------------

#[test]
fn m3_eval_s_range() {
    // "A card declares S slots, 1 ≤ S ≤ 32".
    assert_eq!(MAX_SLOTS, 32);
    assert_eq!(ev_ok(OWNER_HEIR, H, &[]).slot_count(), 1);
    let e = ev_ok(OWNER_HEIR, H, &["keep keep"; 31]);
    assert_eq!(e.slot_count(), 32);
    assert!(matches!(
        e.member(0, 32),
        Err(Error::SlotOutOfRange {
            slot: 32,
            slots: 32
        })
    ));
    assert!(matches!(
        ev(OWNER_HEIR, H, &["keep keep"; 32]),
        Err(Error::SlotCount(33))
    ));
    // A row of the wrong width.
    assert!(matches!(
        ev(OWNER_HEIR, H, &["keep"]),
        Err(Error::RowWidth {
            slot: 1,
            got: 1,
            want: 2
        })
    ));
}

#[test]
fn m3_eval_branch_formula() {
    // "c = 2·(S·e + s); epoch 0 slot 0 is <0;1> … exactly member (0, 0)".
    let e = ev_ok(OWNER_HEIR, H, &["keep off", "off keep"]);
    for (ep, s) in [(0u64, 0usize), (0, 1), (0, 2), (1, 0), (2, 2), (7, 1)] {
        assert_eq!(
            u64::from(e.member(ep, s).unwrap().chain),
            2 * (3 * ep + s as u64)
        );
    }
    let t = tpl(OWNER_HEIR);
    assert_eq!(
        mr_codec::render::member_use_site(0),
        t.descriptor.use_site_path,
        "(0,0) is <0;1>"
    );
    let m = e.member(0, 0).unwrap();
    assert_eq!(m.chain, 0);
    assert_eq!(
        m.tree().unwrap(),
        &t.descriptor.tree,
        "member (0, 0) is the md1 wallet's tree"
    );
}

#[test]
fn m3_eval_deadline_function() {
    // "D_k(e) = A_k + e·Δ_k, where … A_k is the smallest after() of kind k in
    // the template, or … the anchor the header carries."
    let two = "wsh(or_i(and_v(v:pk(@0),after(1300000)),and_v(v:pk(@1),after(1260000))))";
    let e = ev_ok(two, H, &[]);
    assert_eq!(
        e.anchor(AbsKind::Height),
        Some(1_260_000),
        "template minimum, header ignored"
    );
    assert_eq!(e.deadline(AbsKind::Height, 5), Some(1_260_000 + 5 * DH));
    assert_eq!(e.deadline(AbsKind::Time, 5), None);
    assert!(!e.has_deadline_function(AbsKind::Time));
    let e = ev_ok(OLDER_T, H, &[]);
    assert_eq!(e.anchor(AbsKind::Height), Some(900_000), "header anchor");
    assert!(e.has_deadline_function(AbsKind::Height));
    // A delta with no anchor: no deadline function.
    let e = ev_ok(OLDER_T, T, &[]);
    assert!(!e.has_deadline_function(AbsKind::Time));
    let e = ev_ok(TIME_AFTER_T, T, &[]);
    assert_eq!(e.deadline(AbsKind::Time, 2), Some(1_800_000_000 + 2 * DT));
}

#[test]
fn m3_eval_after_shift_epoch() {
    // "Every template after(H) of kind k at slot 0 becomes H + e·Δ_k".
    let two = "wsh(or_i(and_v(v:pk(@0),after(1300000)),and_v(v:pk(@1),after(1260000))))";
    for ep in [0, 1, 3, 9000] {
        assert_eq!(
            lock_values(two, H, &[], ep, 0),
            [1_300_000 + ep as i64 * DH, 1_260_000 + ep as i64 * DH]
        );
    }
    let mixed = "wsh(or_i(and_v(v:pk(@0),after(900000)),and_v(v:pk(@1),after(1800000000))))";
    assert_eq!(
        lock_values(mixed, BOTH, &[], 2, 0),
        [900_000 + 2 * DH, 1_800_000_000 + 2 * DT]
    );
}

#[test]
fn m3_eval_epoch_exists() {
    // "within the index limit … and at least one deadline function D_k(e)
    // the header carries is within its kind's range".
    let e = ev_ok(OLDER_T, H, &[]);
    let last = (LOCKTIME_THRESHOLD - 1 - 900_000) / DH;
    assert_eq!(last, 9495);
    assert!(e.epoch_exists(last as u64));
    assert!(!e.epoch_exists(last as u64 + 1));
    assert_eq!(e.last_existing_epoch(), Some(9495));
    // Both kinds: an epoch exists while either is in range.
    let e = ev_ok(OLDER_T, BOTH, &[]);
    let time_last = (MAX_ABSOLUTE_LOCKTIME - 1_700_000_000) / DT;
    assert_eq!(time_last, 14);
    assert!(e.epoch_exists(9495) && !e.epoch_exists(9496));
    // Only the time function: it ends the axis.
    let tt = EpochAxis {
        anchor_time: Some(1_700_000_000),
        ..T
    };
    assert_eq!(ev_ok(OLDER_T, tt, &[]).last_existing_epoch(), Some(14));
    // No axis: exactly e = 0.
    let e = ev_ok(OLDER_T, NONE, &[]);
    assert!(e.epoch_exists(0) && !e.epoch_exists(1));
    // The index limit bounds it too.
    let far = EpochAxis {
        delta_height: Some(1),
        ..NONE
    };
    let e = ev_ok("wsh(or_d(pk(@0),and_v(v:pk(@1),after(100))))", far, &[]);
    assert!(e.epoch_exists(e.index_limit_epoch()));
    assert!(!e.epoch_exists(e.index_limit_epoch() + 1));
}

#[test]
fn m3_eval_member_valid() {
    // "Member (e, s) is valid when epoch e exists and every absolute lock of
    // that member is within its kind's range. A member with no absolute lock
    // is valid in every epoch that exists." Per member and per kind.
    let e = ev_ok(TIME_AFTER_T, BOTH, &["keep off", "keep to-wait:10"]);
    assert!(e.epoch_exists(12), "the height function keeps epoch 12");
    assert!(e.member(11, 0).unwrap().valid);
    assert!(
        !e.member(12, 0).unwrap().valid,
        "its time lock left the range"
    );
    assert!(e.member(12, 1).unwrap().valid, "no absolute lock");
    assert!(e.member(12, 2).unwrap().valid, "an older() only");
    assert!(e.member_valid(9495, 1));
    assert!(!e.member_valid(9496, 1), "the epoch does not exist");
    assert!(matches!(
        e.member(9496, 1),
        Err(Error::EpochPastEnd {
            epoch: 9496,
            last: 9495
        })
    ));
}

#[test]
fn m3_eval_last_valid_epoch() {
    // "Slot s's last valid epoch E_s is the largest e for which members
    // (0, s) … (e, s) are all valid; the set's last valid epoch is the
    // largest E_s."
    let e = ev_ok(
        OWNER_HEIR,
        H,
        &[
            "keep shift:+1",
            "keep off",
            "keep shift:-3",
            "keep shift:+9489",
        ],
    );
    let last = ((LOCKTIME_THRESHOLD - 1 - 1_260_000) / DH) as u64;
    assert_eq!(last, 9488);
    assert_eq!(e.last_existing_epoch(), Some(last));
    assert_eq!(e.last_valid_epoch(0), Some(last));
    assert_eq!(e.last_valid_epoch(1), Some(last - 1));
    assert_eq!(e.last_valid_epoch(2), Some(last));
    assert_eq!(e.last_valid_epoch(3), Some(last));
    assert_eq!(e.last_valid_epoch(4), None, "(0, 4) is invalid");
    assert_eq!(e.set_last_valid_epoch(), Some(last));
    // Brute force agrees on slot 1 around the edge.
    for ep in last - 3..=last {
        assert_eq!(e.member_valid(ep, 1), ep < last);
    }
}

#[test]
fn m3_eval_first_receivable_epoch() {
    // "the smallest e whose deadlines D_k(e), for every kind the header
    // carries whose D_k(e) is in range, are all at least --min-lead after the
    // tip and not past (§6 Ranges and bounds: a height deadline at or below
    // --height is past) … With no delta … 0."
    let e = ev_ok(OWNER_HEIR, H, &[]);
    let lead = Lead {
        blocks: 4_320,
        seconds: 0,
    };
    let at = |h: i64| e.first_receivable_epoch(Tip { height: h, time: 0 }, lead);
    assert_eq!(at(1_200_000), Some(0));
    assert_eq!(at(1_260_000 - 4_320), Some(0), "exactly the lead");
    assert_eq!(at(1_260_000 - 4_319), Some(1));
    assert_eq!(at(1_300_000), Some(1));
    assert_eq!(at(1_260_000 + DH - 4_320), Some(1));
    assert_eq!(at(1_260_000 + DH - 4_319), Some(2));
    assert_eq!(at(499_990_000), None, "past the last epoch");
    // Brute force over a range of tips.
    for h in (1_000_000..3_000_000).step_by(7_919) {
        let want = (0..=e.last_existing_epoch().unwrap())
            .find(|&ep| e.deadline(AbsKind::Height, ep).unwrap() >= h + 4_320);
        assert_eq!(at(h), want, "tip {h}");
    }
    // Two kinds: a kind whose D_k(e) is out of range drops out.
    let e = ev_ok(OLDER_T, BOTH, &[]);
    let tip = Tip {
        height: 900_000 + 20 * DH,
        time: 1_700_000_000,
    };
    assert_eq!(
        e.first_receivable_epoch(
            tip,
            Lead {
                blocks: 0,
                seconds: 0
            }
        ),
        // The height deadline at the tip is past (E90).
        Some(21)
    );
    let tip = Tip {
        height: 900_000,
        time: 1_700_000_000 + 3 * DT,
    };
    assert_eq!(
        e.first_receivable_epoch(
            tip,
            Lead {
                blocks: 0,
                seconds: 0
            }
        ),
        Some(3)
    );
    // No delta: 0.
    let e = ev_ok(OLDER_T, NONE, &[]);
    assert_eq!(
        e.first_receivable_epoch(
            Tip {
                height: i64::from(u32::MAX),
                time: 0
            },
            lead
        ),
        Some(0)
    );
}

#[test]
fn m3_eval_epochless_single_epoch() {
    // "one epoch e = 0, S members, nothing ends".
    let e = ev_ok(
        "wsh(multi(2,@0,@1,@2))",
        NONE,
        &["add-wait:144", "add-wait:4320"],
    );
    assert_eq!(e.last_existing_epoch(), Some(0));
    for s in 0..3 {
        assert_eq!(e.last_valid_epoch(s), Some(0));
        assert_eq!(e.member(0, s).unwrap().chain, 2 * s as u32);
    }
    assert_eq!(e.set_last_valid_epoch(), Some(0));
    assert_eq!(
        e.first_receivable_epoch(
            Tip { height: 0, time: 0 },
            Lead {
                blocks: 0,
                seconds: 0
            }
        ),
        Some(0)
    );
}

#[test]
fn m3_eval_no_axis_e_ge1_refused() {
    // "chains c = 2s; e ≥ 1 refused by every verb".
    let e = ev_ok(OLDER_T, NONE, &["keep scale:-1"]);
    for ep in [1, 2, 1000] {
        for s in 0..2 {
            assert!(matches!(e.member(ep, s), Err(Error::NoEpochAxis(x)) if x == ep));
        }
    }
    assert_eq!(e.member(0, 1).unwrap().chain, 2);
    // No row can produce an after() without a delta.
    refused_unit(OLDER_T, NONE, "keep to-deadline:0", 1);
    refused_unit(OR_I, NONE, "add-deadline-height:0 keep", 0);
    // A template after() needs its kind's delta.
    assert!(matches!(
        ev(OWNER_HEIR, NONE, &[]),
        Err(Error::DeltaMissing(_))
    ));
}

#[test]
fn m3_eval_time_above_bound_invalid() {
    // "A time deadline or a member's time after() above it makes that member
    // invalid": above 2³¹ − 1.
    assert_eq!(MAX_ABSOLUTE_LOCKTIME, 0x7FFF_FFFF);
    let e = ev_ok(TIME_AFTER_T, T, &["keep shift:+1"]);
    assert_eq!(e.last_existing_epoch(), Some(11));
    let l = e.member(11, 1).unwrap().locks[0];
    assert_eq!(l.value, 1_800_000_000 + 12 * DT);
    assert!(l.value > MAX_ABSOLUTE_LOCKTIME && !l.in_range && !l.clamped);
    assert!(!e.member(11, 1).unwrap().valid);
    assert!(e.member(11, 0).unwrap().valid);
    assert_eq!(e.last_valid_epoch(1), Some(10));
    // Exactly 2³¹ − 1 is in range.
    assert!(AbsKind::Time.in_range(MAX_ABSOLUTE_LOCKTIME));
    assert!(!AbsKind::Time.in_range(MAX_ABSOLUTE_LOCKTIME + 1));
}

#[test]
fn m3_eval_deadline_u64() {
    // "D_k(e) is computed in 64-bit arithmetic": the largest anchor and delta
    // at the largest epoch the index allows do not overflow.
    let axis = EpochAxis {
        delta_height: Some(u32::MAX),
        delta_time: Some(u32::MAX),
        anchor_height: Some(u32::MAX),
        anchor_time: Some(u32::MAX),
    };
    let e = ev_ok(OR_I, axis, &[]);
    let ep = e.index_limit_epoch();
    let want = i128::from(u32::MAX) + i128::from(ep) * i128::from(u32::MAX);
    for k in [AbsKind::Height, AbsKind::Time] {
        assert_eq!(i128::from(e.deadline(k, ep).unwrap()), want);
    }
    assert!(
        want > i128::from(u32::MAX) * 1000,
        "a value no 32-bit type holds"
    );
    assert!(!e.epoch_exists(0), "no deadline in range: no epoch");
}

// ---- vectors -----------------------------------------------------------------

fn member_at(v: &serde_json::Value, e: u64, s: u64) -> &serde_json::Value {
    v["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["epoch"] == e && m["slot"] == s)
        .unwrap_or_else(|| panic!("{}: no member ({e}, {s})", v["name"]))
}

fn lock0(m: &serde_json::Value) -> (i64, i64, bool) {
    let l = &m["locks"][0];
    (
        l["unclamped"].as_i64().unwrap(),
        l["value"].as_i64().unwrap(),
        l["clamped"].as_bool().unwrap(),
    )
}

#[test]
fn m3_eval_vec_eval_family() {
    // Spec §5a: "a clamping shift, a to-deadline with −j > e, a time lock
    // whose unclamped value falls below 500,000,000, an open of a height
    // after at e = 5, add-wait on the X of an or_d with off on its Z …, and
    // add-wait on the X of an or_c with off on its Z …, and an add-deadline
    // with −j > e (clamped at the minimum)."
    const F: &str = "m3_eval_vec_eval_family";
    let v = corpus_vector("m3_eval_vec_clamp_shift", F);
    assert_eq!(lock0(member_at(&v, 0, 1)), (1_260_000 - 30 * DH, 1, true));
    assert_eq!(
        lock0(member_at(&v, 10, 1)),
        (1_260_000 - 20 * DH, 1_260_000 - 20 * DH, false)
    );
    assert_eq!(lock0(member_at(&v, 30, 1)), (1_260_000, 1_260_000, false));

    let v = corpus_vector("m3_eval_vec_to_deadline_neg_j", F);
    // e = 1, j = −3: A + (e + j)·Δ = 900,000 − 2·52,560.
    assert_eq!(
        lock0(member_at(&v, 1, 1)),
        (900_000 - 2 * DH, 900_000 - 2 * DH, false)
    );

    let v = corpus_vector("m3_eval_vec_time_below_threshold", F);
    let m = member_at(&v, 0, 1);
    assert_eq!(lock0(m), (500_000_100 - 9_830_400, 500_000_000, true));
    assert_eq!(m["locks"][0]["kind"], "time");
    assert_eq!(
        lock0(member_at(&v, 1, 1)),
        (500_000_100, 500_000_100, false)
    );

    let v = corpus_vector("m3_eval_vec_open_e5", F);
    assert_eq!(lock0(member_at(&v, 5, 0)).1, 1_260_000 + 5 * DH);
    assert_eq!(lock0(member_at(&v, 5, 1)), (1, 1, false));

    let v = corpus_vector("m3_eval_vec_addwait_or_d_off_z", F);
    assert_eq!(
        member_at(&v, 0, 1)["checked_script"],
        "wsh(and_n(pk(@0),tv:older(144)))"
    );
    // Its written form (spec PR 39, §5a: a root `and_n` site after a removal).
    assert_eq!(
        member_at(&v, 0, 1)["script"],
        "wsh(and_v(v:pk(@0),older(144)))"
    );

    let v = corpus_vector("m3_eval_vec_addwait_or_c_off_z", F);
    assert_eq!(
        member_at(&v, 0, 1)["script"],
        "wsh(and_v(and_v(v:pk(@0),v:older(144)),pk(@2)))"
    );

    let v = corpus_vector("m3_eval_vec_add_deadline_neg_j", F);
    // anchor 100,000, j = −5: at e = 1, 100,000 − 4·52,560 < 1 → clamped.
    assert_eq!(lock0(member_at(&v, 1, 1)), (100_000 - 4 * DH, 1, true));
    assert_eq!(
        lock0(member_at(&v, 6, 1)),
        (100_000 + DH, 100_000 + DH, false)
    );
    // Every family member is sane.
    for name in [
        "m3_eval_vec_clamp_shift",
        "m3_eval_vec_to_deadline_neg_j",
        "m3_eval_vec_time_below_threshold",
        "m3_eval_vec_open_e5",
        "m3_eval_vec_addwait_or_d_off_z",
        "m3_eval_vec_addwait_or_c_off_z",
        "m3_eval_vec_add_deadline_neg_j",
    ] {
        for m in corpus_vector(name, F)["members"].as_array().unwrap() {
            assert!(
                m["type_error"].is_null() && m["sanity_error"].is_null(),
                "{name}"
            );
        }
    }
}

#[test]
fn m3_eval_vec_root_addwait_multi() {
    // Spec §5a: "wsh(multi(2,@0,@1,@2)) becomes
    // wsh(and_n(multi(2,@0,@1,@2),tv:older(v)))" (the checked form).
    let v = corpus_vector(
        "m3_eval_vec_root_addwait_multi",
        "m3_eval_vec_root_addwait_multi",
    );
    assert_eq!(v["units"][0]["kind"], "root-whole-script");
    assert_eq!(member_at(&v, 0, 0)["script"], "wsh(multi(2,@0,@1,@2))");
    assert_eq!(
        member_at(&v, 0, 1)["checked_script"],
        "wsh(and_n(multi(2,@0,@1,@2),tv:older(144)))"
    );
    // Its written form (spec PR 39, §5a: an `and_n` site at the root).
    assert_eq!(
        member_at(&v, 0, 1)["script"],
        "wsh(and_v(v:multi(2,@0,@1,@2),older(144)))"
    );
    assert_sane(&member1("wsh(multi(2,@0,@1,@2))", NONE, "add-wait:144", 0));
}

#[test]
fn m3_eval_vec_include_every_path_keep_off() {
    // Spec §10: "or_d(multi(2,@0,@1,@2),and_v(v:pk(@3),after(H)))": units
    // multi / heir; row keep off gives the bare multi.
    let v = corpus_vector(
        "m3_eval_vec_include_every_path_keep_off",
        "m3_eval_vec_include_every_path_keep_off",
    );
    let units: Vec<_> = v["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        units,
        ["multi(2,@0,@1,@2)", "and_v(v:pk(@3),after(1260000))"]
    );
    assert_eq!(member_at(&v, 0, 1)["script"], "wsh(multi(2,@0,@1,@2))");
}

#[test]
fn m3_eval_vec_time_epochs_0_11() {
    // Spec §5: "after(1800000000) with a one-year delta has epochs 0 … 11".
    let v = corpus_vector(
        "m3_eval_vec_time_epochs_0_11",
        "m3_eval_vec_time_epochs_0_11",
    );
    assert_eq!(v["last_existing_epoch"], 11);
    assert_eq!(lock0(member_at(&v, 11, 0)).1, 1_800_000_000 + 11 * DT);
    let e = ev_ok(TIME_AFTER_T, T, &[]);
    assert_eq!(e.last_existing_epoch(), Some(11));
    assert!(e.deadline(AbsKind::Time, 12).unwrap() > MAX_ABSOLUTE_LOCKTIME);
    assert!(matches!(
        e.member(12, 0),
        Err(Error::EpochPastEnd {
            epoch: 12,
            last: 11
        })
    ));
}

#[test]
fn m3_eval_vec_height_epochs_9495() {
    // Spec §5: "after(900000), Δ = 52,560: epochs 0 … 9,495".
    let v = corpus_vector(
        "m3_eval_vec_height_epochs_9495",
        "m3_eval_vec_height_epochs_9495",
    );
    assert_eq!(v["last_existing_epoch"], 9495);
    assert_eq!(lock0(member_at(&v, 9495, 0)).1, 900_000 + 9495 * DH);
    let e = ev_ok("wsh(or_d(pk(@0),and_v(v:pk(@1),after(900000))))", H, &[]);
    assert_eq!(e.last_existing_epoch(), Some(9495));
    assert_eq!(e.last_valid_epoch(0), Some(9495));
}

#[test]
fn m3_eval_vec_index_limit() {
    // Spec §5: "⌊2²⁸ / S⌋ − 1: 8,388,607 at S = 32 (member (8388607, 31) is
    // <536870910;536870911>; md-codec encodes it and refuses 2²⁹),
    // 268,435,455 at S = 1."
    let v = corpus_vector("m3_eval_vec_index_limit", "m3_eval_vec_index_limit");
    assert_eq!(member_at(&v, 8_388_607, 31)["chain"], 536_870_910);
    let v1 = corpus_vector("m3_eval_vec_index_limit_s1", "m3_eval_vec_index_limit");
    assert_eq!(member_at(&v1, 268_435_455, 0)["chain"], 536_870_910);

    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(100))))";
    let axis = EpochAxis {
        delta_height: Some(1),
        ..NONE
    };
    let e = ev_ok(t, axis, &["keep keep"; 31]);
    assert_eq!(e.index_limit_epoch(), 8_388_607);
    let m = e.member(8_388_607, 31).unwrap();
    assert_eq!(m.chain, 536_870_910);
    assert!(matches!(
        e.member(8_388_608, 0),
        Err(Error::EpochPastEnd { .. })
    ));
    assert_eq!(ev_ok(t, axis, &[]).index_limit_epoch(), 268_435_455);
    // S = 3: ⌊2²⁸ / 3⌋ − 1 = 89,478,484. Member (89,478,485, 0) does not
    // exist, although its chains 2 · 89,478,485 · 3 = 536,870,910 and
    // 536,870,911 fit below 2²⁹ (the limit is normative, not whether a
    // chain fits; stress-2 ENC N2).
    let e3 = ev_ok(t, axis, &["keep keep"; 2]);
    assert_eq!(e3.index_limit_epoch(), 89_478_484);
    assert_eq!(2 * 89_478_485u64 * 3 + 1, 536_870_911);
    assert_eq!(536_870_911u64 >> 29, 0, "fits below 2^29");
    assert!(matches!(
        e3.member(89_478_485, 0),
        Err(Error::EpochPastEnd { .. })
    ));
    assert_eq!(
        e3.member(89_478_484, 2).unwrap().chain,
        2 * (89_478_484 * 3 + 2)
    );
    // md-codec encodes the member …
    let tp = tpl(t);
    let (d, _) = mr_codec::render::member_md1(&tp.descriptor, &m).unwrap();
    assert_eq!(
        d.use_site_path,
        mr_codec::render::member_use_site(536_870_910)
    );
    assert!(md_codec::encode_payload_unadmitted(&d).is_ok());
    // … and refuses a chain of 2²⁹.
    let mut over = d.clone();
    over.use_site_path = mr_codec::render::member_use_site(1 << 29);
    assert!(md_codec::encode_payload_unadmitted(&over).is_err());
}

// ---- RA stage C ---------------------------------------------------------------

/// Δ = 16,384 blocks, no anchor.
fn hx16() -> EpochAxis {
    EpochAxis {
        delta_height: Some(16_384),
        ..NONE
    }
}

/// Spec §5a L3016: row canonicality is syntactic: no-op operations are
/// accepted, and a row carrying one derives the same members as keep there;
/// only `open` on a unit with no lock is refused.
#[test]
fn m3_eval_noop_ops_accepted() {
    // Units: pk(@0); @1's branch with older(1); @2's with older(65535).
    let t = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(1)),and_v(v:pk(@2),older(65535)))))";
    let reference = |row: &str| script(t, NONE, row);
    for (noop, keep) in [
        // set-wait:v where every older() is already v.
        ("keep set-wait:1 set-wait:300", "keep keep set-wait:300"),
        ("keep set-wait:300 set-wait:65535", "keep set-wait:300 keep"),
        // scale:−k on older(1) and scale:+k on older(65535) clamp back.
        ("keep scale:-1 set-wait:300", "keep keep set-wait:300"),
        ("keep set-wait:300 scale:+1", "keep set-wait:300 keep"),
        // open on a unit whose only locks are older()s at their minimum.
        ("keep open set-wait:300", "keep keep set-wait:300"),
    ] {
        assert_eq!(reference(noop), reference(keep), "{noop}");
        // At every epoch (no axis: one epoch), both slots of a two-row set.
        let e = ev_ok(t, NONE, &[noop, keep]);
        assert_eq!(
            e.member(0, 1).unwrap().script,
            e.member(0, 2).unwrap().script
        );
    }
    // open on a unit with no lock is refused.
    refused_unit(t, NONE, "open keep keep", 0);
}

/// Spec §5a L3045 (V): OWNER_HEIR, Δ = 16,384, row 1 `shift:+30420`: slot
/// 1's last valid epoch is 20 (1,260,000 + 16,384 · 30,440 = 499,988,960 ≤
/// 499,999,999; one epoch more is 500,005,344), slot 0's 30,440; at epoch
/// 21 member (21, 1) is invalid and (21, 0) valid.
#[test]
fn m3_eval_vec_epoch21_member_invalid() {
    let e = ev_ok(OWNER_HEIR, hx16(), &["keep shift:+30420"]);
    assert_eq!(e.last_valid_epoch(1), Some(20));
    assert_eq!(e.last_valid_epoch(0), Some(30_440));
    assert!(!e.member(21, 1).unwrap().valid);
    assert!(e.member(21, 0).unwrap().valid);
    assert!(e.member(20, 1).unwrap().valid);
    let v = corpus_vector(
        "m3_eval_vec_epoch21_member_invalid",
        "m3_eval_vec_epoch21_member_invalid",
    );
    assert_eq!(v["template"], OWNER_HEIR);
    let m21 = member_at(&v, 21, 1);
    assert_eq!(m21["locks_in_range"], false);
    assert_eq!(lock0(m21), (500_005_344, 500_005_344, false));
    assert_eq!(member_at(&v, 21, 0)["locks_in_range"], true);
    assert_eq!(member_at(&v, 20, 1)["locks_in_range"], true);
}

/// Spec §5a L3109 (E4, folded): an `andor` pair's rewrite of Y is an
/// `and_v` form, so its insertion point descends through `n:` (and `v:`)
/// like any `and_v` form, never through `c:`.
#[test]
fn m3_eval_andor_y_descends() {
    let z = "and_v(v:pk(@2),after(900000))";
    // Y = n:pk(@1): the lock goes inside the n:.
    let t = format!("wsh(andor(pk(@0),n:pk(@1),{z}))");
    assert_eq!(
        script(&t, H, "add-wait:144 keep"),
        format!("wsh(andor(pk(@0),n:and_v(v:older(144),pk(@1)),{z}))")
    );
    // Y = pkh(@1) (c:pk_h): no descent through c:.
    let t = format!("wsh(andor(pk(@0),pkh(@1),{z}))");
    assert_eq!(
        script(&t, H, "add-wait:144 keep"),
        format!("wsh(andor(pk(@0),and_v(v:older(144),pkh(@1)),{z}))")
    );
}

/// Spec §5 "for every kind the header carries whose D_k(e) is in range":
/// a kind whose lead target lies past its range drops out at the epoch
/// where it leaves its range (whole-code review xr-s4 M-1).
#[test]
fn m3_eval_first_receivable_kind_past_range_drops_out() {
    let e = ev_ok(OLDER_T, BOTH, &[]);
    // Lead 4434 days. Time target 1,790,000,000 + 4434 × 86,400 =
    // 2,173,097,600, past 2^31 - 1: D_time(14) = 2,141,504,000 is in range
    // and short; D_time(15) = 2,173,040,000 is out of range and drops out.
    // Height target 900,000 + 4434 × 144 = 1,538,496 <= D_height(15) =
    // 1,688,400.
    let tip = Tip {
        height: 900_000,
        time: 1_790_000_000,
    };
    assert_eq!(
        e.first_receivable_epoch(tip, Lead::from_days(4434)),
        Some(15)
    );
}
