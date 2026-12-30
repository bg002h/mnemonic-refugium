//! M9: the guardrails of spec §6 and the §4/§5/§5a policy rules they share
//! with the writer (the member row check, the duplicate-row rule, epoch 0,
//! the set end), one test per TRACE row.
//!
//! Every expected number is derived by hand in the comments, from the
//! spec's worked numbers; none is computed with the code under test.

use crate::m9_common;

use m9_common::*;
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Lead, member_analysis};
use mr_codec::guard::{self, Guard, Outcome, Unengraved, Verb};
use mr_codec::header::OwnMark;
use mr_codec::paths::{Axis, LockKind, LockOrigin, Opening, Rate, decision_points};
use mr_codec::rows::{Preset, writer_table};

const MARKED: OwnMark = OwnMark::Marked {
    open_consent: false,
};
const CONSENTED: OwnMark = OwnMark::Marked { open_consent: true };

// ---- §3: the consent-bit warning -------------------------------------------

/// Spec §3 L1463: a consent bit on a row this release finds open nowhere
/// warns, with the pinned text, and takes no tip.
#[test]
fn m9_guard_unneeded_consent_warn() {
    // shift:+1 moves the heir's deadline one epoch out: the member's heir
    // path opens at D(e) + Δ, never before slot 0's D(e), and the owner's
    // path is unchanged, so no epoch's window opens anything.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::unneeded_consent_warning(&e, &[CONSENTED]).unwrap();
    assert_eq!(v.guard, Guard::UnneededConsent);
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec![
            "consent bit set on row 1, which this release finds never open: harmless, but no \
             release of this version writes it when it agrees; check this is the card you \
             engraved"
                .to_owned()
        ]
    );
    assert_eq!(v.flag(), None);

    // `open` on the heir opens it at the deposit while slot 0 waits for
    // 1,260,000: open somewhere, so the bit is needed and nothing warns.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    let v = guard::unneeded_consent_warning(&e, &[CONSENTED]).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(v.lines.is_empty());

    // set-wait:1 on EXACT opens only for deposits within 17,984 blocks of
    // the deadline (m9_guard_ownwallet_exact_decision): at a tip years
    // before it nothing is open, but the whole window finds it, so no
    // warning.
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    let v = guard::unneeded_consent_warning(&e, &[CONSENTED]).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);

    // A marked row without the bit, and an unmarked row, never warn.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    for m in [MARKED, OwnMark::Unmarked] {
        let v = guard::unneeded_consent_warning(&e, &[m]).unwrap();
        assert_eq!(v.outcome, Outcome::Pass);
        assert!(v.lines.is_empty());
    }
}

// ---- §4: owner policy ---------------------------------------------------------

/// The insane-member template: removing `pk(@2)` leaves `or_d` with an
/// `and_v` as its X, which is not dissatisfiable (spec §5a: "a removal inside
/// the X of an `or_d`").
const INSANE: &str = "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))";

/// Spec §4 L1983: policy rules refuse only at `create`/`upgrade`; recovery
/// verbs warn with the consequence.
#[test]
fn m9_guard_policy_warn_in_recovery() {
    // The writer refuses the table (the row check, P).
    let err = writer_table(&walk(INSANE), NONE, rows(&["keep off keep"])).unwrap_err();
    assert!(
        matches!(
            err,
            Error::RowCheck {
                slot: 1,
                epoch: 0,
                ..
            }
        ),
        "{err:?}"
    );
    // The decoder keeps it: the evaluator builds, member (0, 1) derives,
    // and member (0, 0) is untouched.
    let e = ev_lenient(INSANE, NONE, &["keep off keep"]).unwrap();
    assert!(e.member(0, 1).unwrap().tree().is_ok());
    assert!(e.member(0, 0).unwrap().tree().is_ok());
    // A recovery verb warns, naming the slot and the consequence.
    let table = mr_codec::header::SlotTable::Rows(rows(&["keep off keep"]));
    let v = guard::policy_warnings(&e, &table);
    assert_eq!(v.guard, Guard::RecoveryPolicy);
    assert_eq!(v.outcome, Outcome::Warn);
    assert!(!v.refuses());
    assert!(v.apply(false).is_ok());
    assert_eq!(v.lines.len(), 1, "{:?}", v.lines);
    assert!(
        v.lines[0].starts_with("slot 1, epoch 0: "),
        "{}",
        v.lines[0]
    );
    assert!(
        v.lines[0].ends_with(
            ": owner policy, which `create` refuses; recovery skips this row's members that \
             fail it and derives the rest"
        ),
        "{}",
        v.lines[0]
    );
    // A delta below the minimum is policy too: a warning, never a refusal.
    let e = ev_lenient(OWNER_HEIR, hx(1_000), &["keep shift:+1"]).unwrap();
    let table = mr_codec::header::SlotTable::Rows(rows(&["keep shift:+1"]));
    let v = guard::policy_warnings(&e, &table);
    assert_eq!(v.outcome, Outcome::Warn);
    assert!(
        v.lines
            .iter()
            .any(|l| l.starts_with("delta_blocks 1,000 is below the minimum of 16,384 blocks")),
        "{:?}",
        v.lines
    );
    // A card that breaks no rule prints nothing.
    let e = ev_lenient(OWNER_HEIR, hx(52_560), &["keep shift:+1"]).unwrap();
    let v = guard::policy_warnings(&e, &table);
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(v.lines.is_empty());
}

/// Spec §4 L2034: an insane member is owner policy, never a decode rule.
#[test]
fn m9_guard_insane_member_policy() {
    let e = ev_lenient(INSANE, NONE, &["keep off keep"]).unwrap();
    let m = e.member(0, 1).unwrap();
    let a = member_analysis(m.tree().unwrap());
    assert!(a.type_error.is_some(), "{a:?}");
    // The row check names it.
    let err = guard::check_member_tree(m.tree().unwrap(), 1, 0).unwrap_err();
    match err {
        Error::RowCheck {
            slot: 1,
            epoch: 0,
            reason,
        } => assert!(reason.starts_with("not well-typed: "), "{reason}"),
        e => panic!("{e:?}"),
    }
    // Slot 0 (the template) is sane and passes.
    let m0 = e.member(0, 0).unwrap();
    guard::check_member_tree(m0.tree().unwrap(), 0, 0).unwrap();
}

/// Spec §4 L2048: a delta below 16,384 blocks or 9,830,400 s, anchor-only
/// ones included, is refused unless `--small-delta`, which prints the scan
/// times.
#[test]
fn m9_guard_min_delta() {
    let t = tip(900_000);
    // At the minimum: passes.
    let e = ev(OWNER_HEIR, hx(16_384), &[]);
    assert_eq!(guard::min_delta_verdict(&e, t, 10).outcome, Outcome::Pass);
    // One below: refused. 16,383 · 570 / 86,400 = 108.08 → 108 and · 630 /
    // 86,400 = 119.46 → 119 days (spec §6 *Δ as a duration*, W-14 stage 2).
    let e = ev(OWNER_HEIR, hx(16_383), &[]);
    let v = guard::min_delta_verdict(&e, t, 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--small-delta"));
    assert_eq!(
        v.lines[0],
        "delta_blocks 16,383 is below the minimum of 16,384 blocks (1 epoch ≈ 108 … 119 days); \
         suggested: 52,560 blocks (or 31,536,000 s)"
    );
    // Seconds: 9,830,400 passes, 9,830,399 is refused (≈ 113.78 → 113.8 days).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    assert_eq!(
        guard::min_delta_verdict(&ev(time, tx(9_830_400), &[]), t, 10).outcome,
        Outcome::Pass
    );
    let v = guard::min_delta_verdict(&ev(time, tx(9_830_399), &[]), t, 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines[0],
        "delta_seconds 9,830,399 is below the minimum of 9,830,400 s (1 epoch ≈ 113.8 days); \
         suggested: 52,560 blocks (or 31,536,000 s)"
    );
    // Anchor-only: a template with no height after(), the header's anchor.
    let anchored = EpochAxis {
        delta_height: Some(16_000),
        anchor_height: Some(1_000_000),
        ..NONE
    };
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))",
        anchored,
        &["keep to-deadline:0"],
    );
    assert_eq!(guard::min_delta_verdict(&e, t, 10).outcome, Outcome::Refuse);

    // The override prints the heir's scan times. after(952560), Δ = 16,000,
    // tip 900,000, S = 2: the horizon target is 900,000 + 584,400 + 28,800 =
    // 1,513,200; D(e) = 952,560 + 16,000·e exceeds it first at e = 36
    // (16,000·36 = 576,000 > 560,640), so 37 epochs × 2 slots × 2 chains =
    // 148 descriptors, 148,000 scripts, one call: ⌈21.46⌉ + 30 = 52 s. The
    // last valid epoch is ⌊(499,999,999 − 952,560) / 16,000⌋ = 31,190, so
    // the exhaustive scan is 31,191 epochs, 124,764 descriptors,
    // 124,764,000 scripts, 125 calls: ⌈18,090.78⌉ + 3,750 = 21,841 s ≈ 6
    // hours.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))",
        hx(16_000),
        &["keep shift:+1"],
    );
    let v = guard::min_delta_verdict(&e, t, 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines[0],
        "delta_blocks 16,000 is below the minimum of 16,384 blocks (1 epoch ≈ 106 … 117 days); \
         suggested: 52,560 blocks (or 31,536,000 s)"
    );
    assert_eq!(
        v.on_override,
        vec![
            "the heir's default scan: 37 epochs, 148 descriptors, about 84 s; the exhaustive \
             scan: 31,191 epochs, 124,764 descriptors, about 7 hours"
                .to_owned()
        ]
    );
}

/// Spec §4 L2070: a row that creates a height/time mix on a path is refused.
#[test]
fn m9_guard_row_creates_mix() {
    // add-deadline-height on pk(@0) puts a height after() on the path that
    // also needs @3's time after(1800000000).
    let t = "wsh(and_v(v:or_d(pk(@0),pk(@1)),or_d(pk(@2),and_v(v:pk(@3),after(1800000000)))))";
    let axis = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(900_000),
        delta_time: Some(31_536_000),
        anchor_time: None,
    };
    let err = writer_table(
        &walk(t),
        axis,
        rows(&["add-deadline-height:0 keep keep keep"]),
    )
    .unwrap_err();
    assert_eq!(err, Error::RowCreatesMix { slot: 1, epoch: 0 });
    // The check itself, on the member's tree.
    let e = ev(t, axis, &["add-deadline-height:0 keep keep keep"]);
    let m = e.member(0, 1).unwrap();
    assert_eq!(
        guard::check_member_tree(m.tree().unwrap(), 1, 0),
        Err(Error::RowCreatesMix { slot: 1, epoch: 0 })
    );
    // Removing the time path instead creates no mix.
    writer_table(&walk(t), axis, rows(&["keep keep keep off"])).unwrap();
}

// ---- §5: the set end, epoch 0, the first receivable epoch -----------------------

/// Spec §5 L2347: a row whose slot cannot cover the horizon is refused
/// unless `--accept-set-end`.
#[test]
fn m9_guard_set_end() {
    // OWNER_HEIR, Δ = 52,560: D(e) = 1,260,000 + 52,560·e. A shift:+j row
    // is valid while D(e + j) ≤ 499,999,999, i.e. e + j ≤ 9,488, so E_1 =
    // 9,488 − j. Tip 900,000 + 10 years (584,400) = 1,484,400.
    //   j = 9,485: E_1 = 3, D(3) = 1,417,680 < 1,484,400: refused.
    //   j = 9,484: E_1 = 4, D(4) = 1,470,240 < 1,484,400: refused.
    //   j = 9,483: E_1 = 5, D(5) = 1,522,800 ≥ 1,484,400: passes.
    let t = tip(900_000);
    for (j, out) in [
        (9_485, Outcome::Refuse),
        (9_484, Outcome::Refuse),
        (9_483, Outcome::Pass),
    ] {
        let e = ev(OWNER_HEIR, hx(52_560), &[&format!("keep shift:+{j}")]);
        assert_eq!(e.last_valid_epoch(1), Some(9_488 - j as u64));
        let v = guard::set_end_verdict(&e, t, 10);
        assert_eq!(v.outcome, out, "shift:+{j}");
        assert_eq!(v.guard, Guard::SetEnd);
    }
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+9485"]);
    let v = guard::set_end_verdict(&e, t, 10);
    assert_eq!(v.flag(), Some("--accept-set-end"));
    assert_eq!(
        v.lines,
        vec![
            "slot 1 ends at epoch 3 (height 1,417,680, estimated between 2033-03-22 and 2034-03-16), before the tip plus the \
             horizon (10 years)"
                .to_owned()
        ]
    );
    // Slot 0 ends after the horizon; an epoch-less card never ends.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    assert_eq!(guard::set_end_verdict(&e, t, 10).outcome, Outcome::Pass);
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]);
    assert_eq!(guard::set_end_verdict(&e, t, 10).outcome, Outcome::Pass);
}

/// Spec §5 L2350: `--accept-set-end` prints the date and "funds at this row
/// then leave by a new set, §7a".
#[test]
fn m9_guard_set_end_override_print() {
    // D(3) = 1,417,680 is 517,680 blocks past the tip (900,000, T0): T0 +
    // 517,680 · 540 = 1,979,547,200 = 2032-09-23.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+9485"]);
    let v = guard::set_end_verdict(&e, tip(900_000), 10);
    assert_eq!(
        v.on_override,
        vec![
            "slot 1 ends at epoch 3 (height 1,417,680, estimated between 2033-03-22 and 2034-03-16): funds at this row then leave by a new set, §7a"
                .to_owned()
        ]
    );
    let with = v.apply(true).unwrap();
    assert_eq!(with.last().unwrap(), &v.on_override[0]);
    match v.apply(false) {
        Err(Error::Guardrail { flag, .. }) => assert_eq!(flag, "--accept-set-end"),
        r => panic!("{r:?}"),
    }
}

/// Spec §5 L2351: a time delta covers a 10-year horizon only while the tip
/// is before 2028-01-19 (2³¹ − 1 − 315,576,000 = 1,831,907,647).
#[test]
fn m9_guard_set_end_time_after_2028() {
    // after(1831907647) with Δ = 31,557,600: D(10) = 1,831,907,647 +
    // 315,576,000 = 2,147,483,647, the last in-range time. At a tip time of
    // 1,831,907,647 the tip plus the horizon is exactly D(10): not before it,
    // passes. One second later every time delta is refused.
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1831907647))))";
    let e = ev(t, tx(31_557_600), &[]);
    let ok = guard::set_end_verdict(&e, tip_at(1_000_000, 1_831_907_647), 10);
    assert_eq!(ok.outcome, Outcome::Pass);
    let v = guard::set_end_verdict(&e, tip_at(1_000_000, 1_831_907_648), 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines,
        vec![
            "the time delta's deadlines end at epoch 10 (time 2,147,483,647, ≈ 2038-01-19), before \
             the tip plus the horizon (10 years): use heights (a time delta covers a 10-year \
             horizon only while the tip is before 2028-01-19)"
                .to_owned()
        ]
    );
    assert_eq!(
        v.on_override,
        vec![
            "time locks end at epoch 10 (≈ 2038-01-19): funds at this row then leave by a new \
             set, §7a"
                .to_owned()
        ]
    );
}

/// Spec §5 L2355: a row whose epoch-0 member is invalid is refused, no
/// override.
#[test]
fn m9_guard_epoch0_invalid_row() {
    // shift:+9489: D(9489) = 1,260,000 + 52,560 · 9,489 = 500,001,840, a
    // height past 499,999,999.
    let err = writer_table(&walk(OWNER_HEIR), hx(52_560), rows(&["keep shift:+9489"])).unwrap_err();
    assert!(
        matches!(err, Error::Epoch0Invalid { slot: 1, .. }),
        "{err:?}"
    );
    // One less is valid at epoch 0 (D(9488) = 499,949,280).
    writer_table(&walk(OWNER_HEIR), hx(52_560), rows(&["keep shift:+9488"])).unwrap();
}

/// Spec §5 L2358: a slot whose last valid epoch is below the first
/// receivable epoch is refused, no override.
#[test]
fn m9_guard_slot_ends_before_receivable() {
    // shift:+9485 gives E_1 = 3 (m9_guard_set_end). At tip 1,450,000 the
    // first receivable epoch is the first e with D(e) ≥ 1,454,320: D(3) =
    // 1,417,680 < it, D(4) = 1,470,240 ≥ it, so 4 > 3.
    let w = walk(OWNER_HEIR);
    let c = ctx(tip(1_450_000), Verb::Create);
    let err = guard::writer_policy(&w, hx(52_560), rows(&["keep shift:+9485"]), &c).unwrap_err();
    assert_eq!(
        err,
        Error::SlotEndsBeforeReceivable {
            slot: 1,
            last: 3,
            first: 4
        }
    );
    // At tip 900,000 the first receivable epoch is 0.
    let c = ctx(tip(900_000), Verb::Create);
    let (_, s) = guard::writer_policy(&w, hx(52_560), rows(&["keep shift:+9485"]), &c).unwrap();
    assert_eq!(s, 2);
}

/// Spec §5 L2389: for `upgrade` every check run at the first receivable
/// epoch also runs at epoch 0, except §6's open, reorder, far-lock and
/// lock-up window tests on rows of slot 1 and up, which run from the first
/// receivable epoch on, as in `create` (changed by spec PR 24, journeys r3,
/// which retires r11 N3's epoch-0 run).
#[test]
fn m9_guard_upgrade_epoch0_checks() {
    // LONG_SLEEP, row shift:+1, --min-lead 70 days = 10,080 blocks, tip
    // 1,265,000 (past D(0) = 1,260,000). The first receivable epoch is 1
    // (D(1) = 1,312,560 ≥ 1,275,080).
    let lead = Lead::from_days(70);
    assert_eq!(
        lead,
        Lead {
            blocks: 10_080,
            seconds: 6_048_000
        }
    );
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let t = tip(1_265_000);
    let create = guard::Ctx {
        tip: t,
        lead,
        verb: Verb::Create,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    };
    let upgrade = guard::Ctx {
        verb: Verb::Upgrade,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
        ..create
    };
    // The other checks still run at epoch 0 for `upgrade`.
    assert_eq!(guard::first_epochs(&e, &create).unwrap(), vec![1]);
    assert_eq!(guard::first_epochs(&e, &upgrade).unwrap(), vec![0, 1]);
    // E_1 = 9,487 (the shifted heir lock leaves its range one epoch early).
    // Row 1's range tests run over the same epochs in both verbs.
    let ce = guard::row_epochs(&e, 1, &create).unwrap();
    assert_eq!((ce.len(), ce[0], *ce.last().unwrap()), (9_487, 1, 9_487));
    let ue = guard::row_epochs(&e, 1, &upgrade).unwrap();
    assert_eq!(ue, ce);
    // At e ≥ 1 the range ends at D(e) − 10,080, before the inversion's
    // D(e) − 10,000: both verbs pass. At epoch 0 the range would be the tip
    // alone, where slot 0's heir opens before the owner's t + 10,000 while
    // the member's heir waits for D(1): r11 N3's epoch-0 run refused there;
    // no upgraded coin sits at member (0, 1), so it is not run.
    for c in [&create, &upgrade] {
        let v = guard::reorder_verdict(&e, 1, c, false).unwrap();
        assert_eq!(v.outcome, Outcome::Pass, "{:?}", v.lines);
    }
    for (name, v) in [
        (
            "open",
            guard::open_verdict(&e, 1, &upgrade, MARKED).unwrap(),
        ),
        ("far", guard::far_lock_verdict(&e, 1, &upgrade).unwrap()),
        (
            "window",
            guard::lockup_window_verdict(&e, 1, &upgrade).unwrap(),
        ),
    ] {
        assert!(
            !v.lines
                .iter()
                .any(|l| l.contains("epoch 0") || l.contains("epochs 0")),
            "{name}: {:?}",
            v.lines
        );
    }
    // When epoch 0 is the first receivable epoch, `upgrade` tests it as
    // `create` does: the same epochs.
    let early = guard::Ctx {
        tip: tip(1_200_000),
        ..upgrade
    };
    let early_c = guard::Ctx {
        verb: Verb::Create,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
        ..early
    };
    assert_eq!(guard::first_epochs(&e, &early).unwrap(), vec![0]);
    assert_eq!(
        guard::row_epochs(&e, 1, &early).unwrap(),
        guard::row_epochs(&e, 1, &early_c).unwrap()
    );
    assert_eq!(guard::row_epochs(&e, 1, &early).unwrap()[0], 0);
}

/// Spec §5 L4925 (spec PR 24 review r1 M-1): the unmarked open test of a
/// row of slot 1 and up is not run at `upgrade`'s epoch 0 when the first
/// receivable epoch is later. LONG_SLEEP, row `keep to-deadline:0 keep`,
/// tip 1,265,000: at epoch 0 the @1 deadline D(0) = 1,260,000 is past, so
/// member (0, 1) is open at the tip; at epoch 1 (the first receivable) it
/// is not. Both verbs print "slot 1: not open". The far-lock test's
/// epoch-0 case is `m9_guard_upgrade_epoch0_far_lock_cross_kind` (review
/// r2 I-r2-1 corrected the r1 claim that none exists).
#[test]
fn m9_guard_upgrade_epoch0_open_unmarked() {
    let e = ev(LONG_SLEEP, hx(52_560), &["keep to-deadline:0 keep"]);
    let t = tip(1_265_000);
    assert!(!guard::open_at_tip(&e, 0, 1, t).unwrap().is_empty());
    assert!(guard::open_at_tip(&e, 1, 1, t).unwrap().is_empty());
    for verb in [Verb::Create, Verb::Upgrade] {
        let c = ctx(t, verb);
        assert_eq!(e.first_receivable_epoch(c.tip, c.lead), Some(1));
        let v = guard::open_verdict(&e, 1, &c, OwnMark::Unmarked).unwrap();
        assert_eq!(v.lines, vec!["slot 1: not open".to_owned()], "{verb:?}");
        assert_eq!(guard::window_first_epochs(&e, 1, &c).unwrap(), vec![1]);
    }
}

/// Spec §6 L7998 (spec PR 24 review r2 I-r2-1): the far-lock test of a row
/// of slot 1 and up is not run at `upgrade`'s epoch 0 when the first
/// receivable epoch is later, and a case exists where only epoch 0 is far:
/// a deadline of another kind than slot 0's path lock. Template
/// `wsh(and_v(v:after(1000000),or_d(pk(@0),pkh(@1))))`, row `keep
/// add-deadline-time:4 to-wait:10` (`to-wait` strips the root's height
/// `after` from the member, so a relative height wait and an absolute
/// time lock mix), axis Δ_h 157,680, Δ_t 31,557,600, anchor time
/// 1,763,115,200, tip (1,001,000, 1,700,000,000), L30 (4,320 blocks):
/// D_h(0) = 1,000,000 < 1,005,320, so epoch 0 is not receivable; D_h(1) =
/// 1,157,680 is, so the first receivable epoch is 1. The @1 path's time
/// lock is D_t(e + 4) = 1,763,115,200 + (e + 4) · 31,557,600:
/// - epoch 0: D_t(4) = 1,889,345,600; slot 0's height lock is past, so
///   the @1 path's delay is measured from the given tip: 1,889,345,600 −
///   1,700,000,000 = 189,345,600 s ≥ 157,788,000: far;
/// - epoch 1: D_t(5) = 1,920,903,200; slot 0's D_h(1) = 1,157,680 opens at
///   the earliest (ρ = 540) at 1,700,000,000 + 156,680 · 540 =
///   1,784,607,200, so the delay is 136,296,000 s: not far.
///
/// Both verbs pass, and nothing names epoch 0.
#[test]
fn m9_guard_upgrade_epoch0_far_lock_cross_kind() {
    let axis = EpochAxis {
        delta_height: Some(157_680),
        delta_time: Some(31_557_600),
        anchor_height: None,
        anchor_time: Some(1_763_115_200),
    };
    let e = ev(
        "wsh(and_v(v:after(1000000),or_d(pk(@0),pkh(@1))))",
        axis,
        &["keep add-deadline-time:4 to-wait:10"],
    );
    let t = tip_at(1_001_000, 1_700_000_000);
    let at = |ep, upgrade_zero| {
        let f = guard::far_delays(&e, ep, 1, t, L30, upgrade_zero).unwrap();
        let f: Vec<_> = f.into_iter().filter(|f| f.keys == keys(&[1])).collect();
        assert_eq!(f.len(), 1, "{f:?}");
        (f[0].axis, f[0].delay, f[0].far)
    };
    assert_eq!(at(0, true), (Axis::Time, 189_345_600, true));
    assert_eq!(at(1, false), (Axis::Time, 136_296_000, false));
    for verb in [Verb::Create, Verb::Upgrade] {
        let c = ctx(t, verb);
        assert_eq!(e.first_receivable_epoch(c.tip, c.lead), Some(1));
        assert_eq!(guard::window_first_epochs(&e, 1, &c).unwrap(), vec![1]);
        let v = guard::far_lock_verdict(&e, 1, &c).unwrap();
        assert_eq!(v.outcome, Outcome::Pass, "{verb:?}: {:?}", v.lines);
        assert!(
            v.lines.iter().all(|l| !l.contains("epoch 0")),
            "{verb:?}: {:?}",
            v.lines
        );
    }
}

// ---- §5a: the member row check ----------------------------------------------

/// Spec §5a L2556: a sorted fragment other than a whole body or tap leaf is
/// refused by the row check, as a backstop.
#[test]
fn m9_guard_rowcheck_sorted_fragment() {
    use md_codec::tag::Tag;
    use md_codec::tree::{Body, InternalKey, Node};
    let sm = |tag| Node {
        tag,
        body: Body::MultiKeys {
            k: 2,
            indices: vec![0, 1, 2],
        },
    };
    let wrap = |tag, n: Node| Node {
        tag,
        body: Body::Children(vec![n]),
    };
    let pk = |i| {
        wrap(
            Tag::Check,
            Node {
                tag: Tag::PkK,
                body: Body::KeyArg { index: i },
            },
        )
    };
    // Whole bodies and whole leaves are fine.
    assert!(!guard::sorted_fragment_misplaced(&wrap(
        Tag::Wsh,
        sm(Tag::SortedMulti)
    )));
    assert!(!guard::sorted_fragment_misplaced(&wrap(
        Tag::Sh,
        sm(Tag::SortedMulti)
    )));
    assert!(!guard::sorted_fragment_misplaced(&wrap(
        Tag::Sh,
        wrap(Tag::Wsh, sm(Tag::SortedMulti))
    )));
    let tr_leaf = Node {
        tag: Tag::Tr,
        body: Body::Tr {
            internal_key: InternalKey::NumsPoint,
            tree: Some(Box::new(Node {
                tag: Tag::TapTree,
                body: Body::Children(vec![sm(Tag::SortedMultiA), pk(3)]),
            })),
        },
    };
    assert!(!guard::sorted_fragment_misplaced(&tr_leaf));
    // Nested inside a split: refused.
    let nested = wrap(
        Tag::Wsh,
        Node {
            tag: Tag::OrD,
            body: Body::Children(vec![sm(Tag::SortedMulti), pk(3)]),
        },
    );
    assert!(guard::sorted_fragment_misplaced(&nested));
    match guard::check_member_tree(&nested, 2, 7) {
        Err(Error::RowCheck {
            slot: 2,
            epoch: 7,
            reason,
        }) => assert_eq!(
            reason,
            "a sortedmulti or sortedmulti_a other than as the whole of a wsh() / sh() body or of \
             a tap leaf"
        ),
        r => panic!("{r:?}"),
    }
}

/// Spec §5a L2584: every row is built at epoch 0, the first receivable
/// epoch and E_s and refused unless each member is valid miniscript.
#[test]
fn m9_guard_rowcheck_valid_members() {
    // A sane row passes the check at 0 and E_s, and the writer accepts it.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    guard::row_check(&e, 1, &[0, 9_487]).unwrap();
    writer_table(&walk(OWNER_HEIR), hx(52_560), rows(&["keep shift:+1"])).unwrap();
    // An ill-typed member is refused by row_check and by the writer.
    let bad = ev_lenient(INSANE, NONE, &["keep off keep"]).unwrap();
    assert!(matches!(
        guard::row_check(&bad, 1, &[0]),
        Err(Error::RowCheck {
            slot: 1,
            epoch: 0,
            ..
        })
    ));
    // writer_policy runs it too (it calls writer_table first).
    let c = ctx(tip(900_000), Verb::Create);
    assert!(matches!(
        guard::writer_policy(&walk(INSANE), NONE, rows(&["keep off keep"]), &c),
        Err(Error::RowCheck { .. })
    ));
    let (table, s) =
        guard::writer_policy(&walk(OWNER_HEIR), hx(52_560), rows(&["keep shift:+1"]), &c).unwrap();
    assert_eq!(s, 2);
    assert_eq!(
        table,
        mr_codec::header::SlotTable::Rows(rows(&["keep shift:+1"]))
    );
    // An epoch the set does not have is refused by the evaluator.
    assert!(guard::row_check(&e, 1, &[9_488]).is_err());
}

/// Spec §5a L2591: a key-path-only `tr()` with an unspendable internal key
/// has no spending path.
#[test]
fn m9_guard_rowcheck_nums_keypath_no_path() {
    for t in [
        "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})",
        "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
    ] {
        // `off off` removes every leaf: the evaluator leaves tr(NUMS) with
        // no tree (decode keeps it), and the writer refuses.
        let e = ev_lenient(t, hx(52_560), &["off off"]).unwrap();
        let m = e.member(0, 1).unwrap();
        assert_eq!(
            guard::check_member_tree(m.tree().unwrap(), 1, 0),
            Err(Error::NoSpendingPath { slot: 1 })
        );
        assert_eq!(
            writer_table(&walk(t), hx(52_560), rows(&["off off"])),
            Err(Error::NoSpendingPath { slot: 1 })
        );
    }
    // A spendable internal key keeps its key path.
    let t = "tr(@0,{pk(@1),and_v(v:pk(@2),after(1260000))})";
    let e = ev(t, hx(52_560), &["off off"]);
    guard::check_member_tree(e.member(0, 1).unwrap().tree().unwrap(), 1, 0).unwrap();
}

/// Spec §5a L2603: a row that produces the same script as slot 0 or another
/// row at every epoch is refused (`classic` excepted).
#[test]
fn m9_guard_duplicate_row() {
    let older = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))";
    let w = walk(older);
    // set-wait:144 writes slot 0's own older(144).
    assert_eq!(
        writer_table(&w, NONE, rows(&["keep set-wait:144"])),
        Err(Error::DuplicateRow {
            slot: 1,
            same_as: 0
        })
    );
    assert_eq!(
        writer_table(&w, NONE, rows(&["keep set-wait:200", "keep set-wait:200"])),
        Err(Error::DuplicateRow {
            slot: 2,
            same_as: 1
        })
    );
    writer_table(&w, NONE, rows(&["keep set-wait:200", "keep set-wait:300"])).unwrap();
    // Two equal shifts are the same script at every epoch.
    let h = walk(OWNER_HEIR);
    assert_eq!(
        writer_table(&h, hx(52_560), rows(&["keep shift:+1", "keep shift:+1"])),
        Err(Error::DuplicateRow {
            slot: 2,
            same_as: 1
        })
    );
    // shift:+1 and shift:+2 differ at every epoch.
    writer_table(&h, hx(52_560), rows(&["keep shift:+1", "keep shift:+2"])).unwrap();
    // Equal after the clamp (review n6): OWNER_HEIR's set ends at E =
    // ⌊(499,999,999 − 1,260,000) / 52,560⌋ = 9,488, so shift:-10000 and
    // shift:-20000 put the heir's after() below 1 at every existing epoch
    // (1,260,000 + (9,488 − 10,000) · 52,560 < 0): both clamp to the
    // minimum everywhere, the same script at every epoch.
    assert_eq!(
        writer_table(
            &h,
            hx(52_560),
            rows(&["keep shift:-10000", "keep shift:-20000"])
        ),
        Err(Error::DuplicateRow {
            slot: 2,
            same_as: 1
        })
    );
    // shift:-9000 clamps only below epoch ⌈(9,000 · 52,560 − 1,259,999) /
    // 52,560⌉ = 8,977: from there it differs from shift:-10000's.
    writer_table(
        &h,
        hx(52_560),
        rows(&["keep shift:-9000", "keep shift:-10000"]),
    )
    .unwrap();
    // `classic` on OWNER_HEIR: rows 1-14 are all keep (no older()), the same
    // as slot 0, and row 15 equals row 16; the preset is excepted.
    let classic = Preset::Classic.rows(&h.units);
    let (table, s) = writer_table(&h, hx(52_560), classic).unwrap();
    assert_eq!(
        table,
        mr_codec::header::SlotTable::Preset(Preset::Classic.id())
    );
    assert_eq!(s, 17);
}

// ---- §5c / §6: closing prints -------------------------------------------------

fn unengraved(extra: Vec<char>, replaces: bool) -> Unengraved {
    Unengraved {
        set_id: "a1b2c3d4".into(),
        digest: "0011223344556677".into(),
        extra_plate_seeds: extra,
        non_english: vec![(vec![2, 5], 3, "Español".into())],
        replaces_set: replaces,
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
    }
}

/// Spec §5c L3042: the "unrecoverable until" line always names `--keys`.
#[test]
fn m9_guard_unrecoverable_line_keys() {
    let want = "this set is unrecoverable until this card is engraved and `mr verify MR1_CARD \
                --network testnet --set-id a1b2c3d4 --seeds - --keys \
                \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each";
    for (extra, replaces) in [(vec![], false), (vec!['B', 'C'], true)] {
        let lines = guard::unengraved_lines(&unengraved(extra, replaces));
        assert_eq!(
            lines.iter().filter(|l| l.as_str() == want).count(),
            1,
            "{lines:?}"
        );
    }
}

/// Spec §6 L4795: the unengraved-set closing print.
#[test]
fn m9_guard_unengraved_text() {
    let lines = guard::unengraved_lines(&unengraved(vec!['B', 'C'], true));
    assert_eq!(
        lines,
        vec![
            "set id a1b2c3d4".to_owned(),
            "this set is unrecoverable until this card is engraved and `mr verify MR1_CARD \
             --network testnet --set-id a1b2c3d4 --seeds - --keys \
             \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each"
                .to_owned(),
            // Spec PR 31 (§6, owner 2026-10-04): co-signers and open heirs.
            "each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network testnet --seeds - --keys \
             THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag"
                .to_owned(),
            "run `mr verify MR1_CARD --network testnet --seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, EVERY_SEED_BUT_B) before \
             storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label"
                .to_owned(),
            "run `mr verify MR1_CARD --network testnet --seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, EVERY_SEED_BUT_C) before \
             storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label"
                .to_owned(),
            "rehearse on signet a spend by the path of seat @2, @5 (seed 3, Español), on the \
             signer that will hold it"
                .to_owned(),
            "`mr` cannot tell which seat a holder belongs at: a wrong plan or seat map mints a card, and a `--role` that swaps two letters mints kits, that pass every other check. So, before engraving: if this run re-mints a lost card, check it with `mr verify MR1_CARD --network testnet --digest KIT_DIGEST`, KIT_DIGEST the card digest your kit notes give, never 0011223344556677, the one this run prints, and if that check fails, engrave nothing, record nothing and correct the input that differs. On every run, read the role table this run prints against your own plan: each seat's letter, and each holder's seeds, as you planned them"
                .to_owned(),
            "record the set id a1b2c3d4 and the card digest 0011223344556677 in every kit, with \
             the horizon and own-wallet marks printed beside them, and check each kit's card \
             with `mr verify MR1_CARD --network testnet --digest 0011223344556677` before the first deposit and \
             before the old set is swept; in a re-mint, only once the card check above passed \
             with your kit's digest"
                .to_owned(),
            "`verify --keys` is part of minting for every card: it checks the plates against \
             the card"
                .to_owned(),
            "the last step before the first deposit: check the first `mr address` on a signer's \
             screen"
                .to_owned(),
        ]
    );
    // No extra plates, no replaced set.
    let lines = guard::unengraved_lines(&unengraved(vec![], false));
    assert!(!lines.iter().any(|l| l.contains("every seed but")));
    assert!(lines.iter().any(|l| {
        l.ends_with("with `mr verify MR1_CARD --network testnet --digest 0011223344556677` before the first deposit; in a re-mint, only once the card check above passed with your kit's digest")
    }));
    // Upgrade's list of what to replace (spec §6 "Upgrade and old md1
    // copies").
    // The keep line after the list of copies to replace (spec PR 43,
    // journeys r5 R5-8(c)).
    assert_eq!(
        guard::upgrade_md1_lines("0011223344556677", guard::PrintedMd1::Same),
        vec![
            "the old md1 still decodes as an ordinary wallet, and an heir holding only it \
             recovers member (0, 0) and nothing else"
                .to_owned(),
            "replace every copy of the md1 card, with heirs, executors and other locations, with \
             this mr1 card before the first deposit to any member other than (0, 0)"
                .to_owned(),
            "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked \
             '(0, 0) md1 of set 0011223344556677: a re-mint input for the mr1 card, not a backup \
             of this set on its own'"
                .to_owned(),
            "retire the md1 only after `mr verify` passes".to_owned(),
        ]
    );
}

// ---- §6: every refusal names its flag ---------------------------------------------

/// Spec §6 L4401: every refusal names its override flag and why it exists.
#[test]
fn m9_guard_refusal_names_flag() {
    let flags = [
        (Guard::Open, "--open-slot"),
        (Guard::Clamped, "--accept-clamped"),
        (Guard::Reorder, "--reorder-slot"),
        (Guard::Lockup, "--lockup-slot"),
        (Guard::LockupWindow, "--lockup-no-window"),
        (Guard::FarLock, "--far-slot"),
        (Guard::Deadline, "--accept-deadline"),
        (Guard::BeyondHorizon, "--beyond-horizon"),
        (Guard::SetEnd, "--accept-set-end"),
        (Guard::MinDelta, "--small-delta"),
        (Guard::AnchorRange, "--accept-anchor"),
        (Guard::Tip, "--accept-tip"),
    ];
    for (g, flag) in flags {
        assert_eq!(g.flag(), Some(flag));
        assert!(!g.why().is_empty(), "{g:?}");
        assert!(!g.name().is_empty(), "{g:?}");
        let v = guard::Verdict::new(g, Outcome::Refuse, vec!["the verdict".into()]);
        let text = v.refusal_text();
        assert_eq!(
            text,
            format!("the verdict\nwhy: {}\noverride: {flag}", g.why()),
            "{g:?}"
        );
        match v.apply(false) {
            Err(Error::Guardrail {
                guard,
                flag: f,
                text: t,
            }) => {
                assert_eq!((guard, f), (g.name(), flag));
                assert_eq!(t, text);
                assert_eq!(
                    Error::Guardrail {
                        guard,
                        flag: f,
                        text: t.clone()
                    }
                    .to_string(),
                    t
                );
            }
            r => panic!("{g:?}: {r:?}"),
        }
        assert_eq!(v.apply(true).unwrap(), vec!["the verdict".to_owned()]);
    }
    for g in [
        Guard::MinDeposit,
        Guard::UnlockedPath,
        Guard::TemplateShortOlder,
        Guard::EveryPathDated,
        Guard::SetEndWarning,
        Guard::UnneededConsent,
        Guard::RecoveryPolicy,
    ] {
        assert_eq!(g.flag(), None, "{g:?} is a warning");
    }
    // The why texts (spec §6's own reasons).
    assert_eq!(
        Guard::Open.why(),
        "in an open member some key can spend sooner than the template allows"
    );
    assert_eq!(
        Guard::Lockup.why(),
        "coins received there cannot move early by any path"
    );
    assert_eq!(
        Guard::LockupWindow.why(),
        "otherwise the owner has no window to migrate before the heirs can"
    );
    assert_eq!(
        Guard::AnchorRange.why(),
        "a mistyped anchor would put every swapped deadline decades out"
    );
}

// ---- §6: opening times and rates ----------------------------------------------------

/// Spec §6 L4405: a path's opening time is the latest of its locks.
#[test]
fn m9_guard_opening_time() {
    let e = ev(EXACT, hx(16_384), &[]);
    let paths = e.member_paths(0, 0).unwrap();
    assert_eq!(paths.len(), 2);
    let owner = paths.iter().find(|p| p.keys == keys(&[0])).unwrap();
    assert!(owner.is_lockless());
    let heir = paths.iter().find(|p| p.keys == keys(&[1])).unwrap();
    let mut locks: Vec<(LockKind, i64, LockOrigin)> = heir
        .locks
        .iter()
        .map(|l| (l.kind, l.value, l.origin))
        .collect();
    locks.sort_by_key(|l| l.1);
    assert_eq!(
        locks,
        vec![
            (LockKind::Blocks, 20_000, LockOrigin::Template),
            (LockKind::Height, 1_260_000, LockOrigin::Template),
        ]
    );
    let t = tip(1_242_000);
    let o = mr_codec::paths::opening(&heir.locks, Axis::Height, Rate::Nominal, t);
    assert_eq!(
        o,
        Opening {
            fixed: Some(1_260_000),
            wait: Some(20_000)
        }
    );
    // max(1,260,000, t + 20,000): the relative lock wins for a late deposit.
    assert_eq!(o.at(1_230_000), 1_260_000);
    assert_eq!(o.at(1_242_000), 1_262_000);
    assert_eq!(o.at2(2 * 1_242_000 + 1), 2 * 1_262_000 + 1);
    // A lockless path opens at the deposit.
    let o = mr_codec::paths::opening(&owner.locks, Axis::Height, Rate::Nominal, t);
    assert_eq!(o.at(1_242_000), 1_242_000);
    // A time lock and a time-based older() on the time axis: an absolute
    // lock at its value, 10 units of 512 s after the deposit.
    let e = ev(EXACT_TIME, hx(16_384), &[]);
    let heir = e
        .member_paths(0, 0)
        .unwrap()
        .into_iter()
        .find(|p| p.keys == keys(&[1]))
        .unwrap();
    assert_eq!(mr_codec::paths::axis_of(&heir.locks), Axis::Time);
    let t = tip_at(1_255_000, T0);
    // Height 1,260,000 is 5,000 blocks after the tip: at 600 s, T0 +
    // 3,000,000.
    let o = mr_codec::paths::opening(&heir.locks, Axis::Time, Rate::Nominal, t);
    assert_eq!(
        o,
        Opening {
            fixed: Some(i128::from(T0) + 3_000_000),
            wait: Some(5_120)
        }
    );
}

/// Spec §6 L5290: the open test's rates: every block conversion on both
/// sides at one common rate ρ, and a path is open when the test holds for
/// some ρ in [540, 660] s; on the time axis the threshold is 2016 · ρ (RA,
/// spec `5a12acd`), the member's "within" closed, slot 0's "not within" and
/// "earlier by more than the threshold" strict.
#[test]
fn m9_guard_rates_open() {
    assert_eq!(
        (
            Rate::Fast.seconds(),
            Rate::Nominal.seconds(),
            Rate::Slow.seconds()
        ),
        (540, 600, 660)
    );
    assert_eq!(guard::SHORT_DELAY_BLOCKS, 2_016);
    // (a) A changed relative block wait, on the time axis (the path's time
    // after(), already past, puts it there). Slot 0 waits older(3000): t +
    // 3,000ρ; the member t + vρ; the threshold 2016ρ, so a block wait
    // cancels against it at every ρ. The member is within iff v ≤ 2,016
    // (closed: a tie is within); slot 0's 3,000ρ > 2016ρ is never within.
    // Earlier iff (3,000 − v)ρ > 2016ρ: v < 984.
    //   set-wait:983: short and earlier. set-wait:984: short only.
    //   set-wait:2016: a tie, within: short.
    //   set-wait:2017, 2100, 2463: within at no ρ: not open (under the old
    //   2,016 · 660 s threshold 2,100 and 2,463 were open at ρ = 540).
    let rel = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1800000000),older(3000)))))";
    let t = tip_at(1_000_000, 1_900_000_000);
    for (v, open, earlier) in [
        (983, true, true),
        (984, true, false),
        (2_016, true, false),
        (2_017, false, false),
        (2_100, false, false),
        (2_463, false, false),
    ] {
        let e = ev(rel, tx(31_536_000), &[&format!("keep set-wait:{v}")]);
        let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
        assert_eq!(!o.is_empty(), open, "set-wait:{v}");
        if open {
            assert_eq!(o[0].keys, keys(&[1]));
            assert_eq!(o[0].axis, Axis::Time);
            assert!(o[0].short, "set-wait:{v}");
            assert_eq!(o[0].earlier, earlier, "set-wait:{v}");
        }
    }
    // Only time locks move against 2016ρ: slot 0's time deadline 1,200,000 s
    // after the tip against the member's 1,000,000 s. The member is within
    // for ρ ≥ 496.03 (every ρ), slot 0 not within for ρ < 595.24: open
    // (short). Under 2,016 · 660 s slot 0 was within: not open.
    let dl = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1901200000))))";
    let e = ev(dl, tx(200_000), &["keep shift:-1"]);
    let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].short && !o[0].earlier);
    // (b) r1's probe: EXACT_TIME, Δ = 16,384, tip (1,255,000, T0).
    // set-wait:20 (10,240 s) and scale:+2 lengthen the heir's time wait of
    // 5,120 s. At every ρ the height deadline is T0 + (D(e) − 1,255,000)ρ on
    // both sides: the member max(that, t + w') ≥ slot 0's max(that, t +
    // 5,120). Never earlier, never within the threshold (slot 0 is not
    // either): not open at epochs 0-3, and hand-out does not refuse.
    let t = tip_at(1_255_000, T0);
    for row in ["keep set-wait:20", "keep scale:+2"] {
        let e = ev(EXACT_TIME, hx(16_384), &[row]);
        for epoch in 0..=3 {
            assert_eq!(
                guard::open_at_tip(&e, epoch, 1, t).unwrap(),
                Vec::new(),
                "{row} at epoch {epoch}"
            );
            let h = guard::open_handout(&e, epoch, 1, t, OwnMark::Unmarked).unwrap();
            assert_eq!(h.outcome, Outcome::Pass, "{row} at epoch {epoch}");
        }
    }
    // (c) r2's probe A: a block wait both sides share against a changed time
    // deadline. `older(20000)` beside `after(1800000000)`, time Δ =
    // 9,830,400, `keep shift:-1`, tip time 1,787,000,000, epoch 0. The
    // member opens at max(1,790,169,600, t + 20,000ρ), slot 0 at max(1.8e9,
    // t + 20,000ρ). At ρ = 540 the member opens at 1,797,800,000, 2,200,000
    // s before slot 0's 1.8e9: more than 1,330,560. Open (earlier), and
    // hand-out refuses.
    let a = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1800000000),older(20000)))))";
    let e = ev(a, tx(9_830_400), &["keep shift:-1"]);
    let t = tip_at(1_000_000, 1_787_000_000);
    let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!((o[0].keys.clone(), o[0].axis), (keys(&[1]), Axis::Time));
    assert!(o[0].earlier && !o[0].short);
    // The date: the member's opening at 9 minutes per block.
    assert_eq!(o[0].opens, 1_797_800_000);
    let h = guard::open_handout(&e, 0, 1, t, OwnMark::Unmarked).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse, "{:?}", h.lines);
    // (d) r2's probe B: a height deadline against slot 0's time wait. The
    // heir's after(1260000) is 20,000 blocks out at tip (1,240,000, T0); slot
    // 0 also waits 25,390 units (12,999,680 s), the member `set-wait:1` (512
    // s). At ρ = 540 the member opens at T0 + 10,800,000, slot 0 at T0 +
    // 12,999,680: 2,199,680 earlier. Open, and hand-out refuses.
    let b = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(4219694)))))";
    let e = ev(b, hx(52_560), &["keep set-wait:1"]);
    let t = tip_at(1_240_000, T0);
    let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].earlier && !o[0].short);
    assert_eq!(o[0].opens, i128::from(T0) + 10_800_000);
    assert_eq!(
        guard::open_handout(&e, 0, 1, t, OwnMark::Unmarked)
            .unwrap()
            .outcome,
        Outcome::Refuse
    );
}

/// Spec §6 L4418: the reorder test decides the order at slot 0 at 600 s;
/// the member's order is decided at a common rate ρ, and the order inverts
/// when Q opens before P for some ρ in [540, 660] (errata E28).
#[test]
fn m9_guard_rates_reorder() {
    // (a) Q in blocks. P = @1 after(1800000000), Q = @2 older(10000); the
    // row halves Q to older(5000). Tip (1,000,000, 1,790,000,000), time axis.
    //   slot 0 (600): P first iff 1.8e9 < t + 6,000,000, t > 1,794,000,000.
    //   member: Q (540) = t + 2,700,000 < P = 1.8e9 iff t < 1,797,300,000
    //   (at 600 it would be 1,797,000,000).
    //   The range ends at 1.8e9 − 2,592,000 = 1,797,408,000.
    //   Gaps to the slot-0 deadline 1.8e9: 2,700,000 to 6,000,000 s.
    let a =
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1800000000)),and_v(v:pk(@2),older(10000)))))";
    let e = ev(a, tx(31_536_000), &["keep keep scale:-1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip_at(1_000_000, 1_790_000_000), L30).unwrap();
    assert_eq!(inv.len(), 1, "{inv:?}");
    assert_eq!(
        (&inv[0].first, &inv[0].second, inv[0].removal),
        (&keys(&[1]), &keys(&[2]), false)
    );
    assert_eq!(inv[0].axis, Axis::Time);
    assert_eq!(inv[0].gaps, Some((2_700_000, 6_000_000)));
    assert!(!inv[0].at_tip);
    // (b) P in blocks. P = @1 after(1010000), Q = @2 older of 20,000 units
    // (10,240,000 s), halved to 10,000 units (5,120,000 s). Tip (1,000,000,
    // T0). P's deadline is 10,000 blocks out: T0 + 6,000,000 at slot 0 (600
    // s), before Q's t + 10,240,000 for every t ≥ T0. At the member P opens
    // at T0 + 10,000ρ, Q at t + 5,120,000: Q first for some ρ iff t < T0 +
    // 6,600,000 − 5,120,000 = T0 + 1,480,000 (ρ = 660). Gaps to T0 +
    // 6,000,000: 4,520,000 to 6,000,000 s.
    let b = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1010000)),and_v(v:pk(@2),older(4214304)))))";
    let e = ev(b, hx(52_560), &["keep keep scale:-1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(1_000_000), L30).unwrap();
    assert_eq!(inv.len(), 1, "{inv:?}");
    assert_eq!((&inv[0].first, &inv[0].second), (&keys(&[1]), &keys(&[2])));
    assert_eq!(inv[0].gaps, Some((4_520_000, 6_000_000)));
    assert!(inv[0].at_tip);
    // (c) r2's probe C: Q's block wait is unchanged, P's time deadline became
    // a wait. `keep keep to-wait:11000` on P = @2 after(1800000000), Q = @1
    // older(10000); time Δ = 9,830,400; tip time 1,795,000,000.
    //   slot 0 (600): P (1.8e9) before Q (t + 6,000,000) iff t >
    //   1,794,000,000: at every deposit of the range.
    //   member: P = t + 11,000 · 512 = t + 5,632,000; Q = t + 10,000ρ: at ρ =
    //   540, t + 5,400,000, before P at every deposit. Inverted from the tip.
    //   The range ends at slot 0's 1.8e9 − 2,592,000 = 1,797,408,000; gaps to
    //   1.8e9: 2,592,000 to 5,000,000 s.
    let c =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1800000000)))))";
    let e = ev(c, tx(9_830_400), &["keep keep to-wait:11000"]);
    let inv = guard::reorder_at(&e, 0, 1, tip_at(1_000_000, 1_795_000_000), L30).unwrap();
    assert_eq!(inv.len(), 1, "{inv:?}");
    assert_eq!(
        (&inv[0].first, &inv[0].second, inv[0].removal),
        (&keys(&[2]), &keys(&[1]), false)
    );
    assert_eq!(inv[0].deposits, (1_795_000_000, 1_797_408_000));
    assert_eq!(inv[0].gaps, Some((2_592_000, 5_000_000)));
    assert!(inv[0].at_tip);
}

/// Spec §6 L4423: the lock-up window takes the earliest-opening path at 11
/// minutes and the others at 9.
#[test]
fn m9_guard_rates_lockup_window() {
    // OWNER_HEIR on times: after(1800000000), Δ = 31,536,000; add-wait:4320
    // on the owner: a lock-up. At tip time 1,794,700,000 the owner opens at
    // t + 4,320 blocks: 600 s (the choice) T0' + 2,592,000 = 1,797,292,000,
    // before the heir's 1.8e9. The window at 660 s: 1.8e9 − (1,794,700,000
    // + 2,851,200) = 2,448,800 s < 2,592,000: short (at 600 s it would be
    // 2,708,000, not short).
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(t, tx(31_536_000), &["add-wait:4320 keep"]);
    let w = guard::lockup_window(&e, 0, 1, tip_at(1_000_000, 1_794_700_000), L30).unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].earliest, keys(&[0]));
    assert_eq!(w[0].other, keys(&[1]));
    assert_eq!(w[0].window, 2_448_800);
    assert_eq!(w[0].axis, Axis::Time);
    // 3,000,000 s earlier the window is 5,448,800 s: not short.
    assert!(
        guard::lockup_window(&e, 0, 1, tip_at(1_000_000, 1_791_700_000), L30)
            .unwrap()
            .is_empty()
    );
}

/// Spec §6 L4425: the far-lock delay is the largest over a common rate ρ in
/// [540, 660] s (errata E28), and a shift's j·Δ of a height counts at 660 s.
#[test]
fn m9_guard_rates_far_lock() {
    // EXACT_TIME (heir: height after + time older, the time axis), Δ =
    // 52,560, shift:+j counts j · 52,560 blocks at 660 s:
    //   j = 5: 173,448,000 s ≥ 157,788,000: far (at 600 s: 157,680,000, not).
    //   j = 4: 138,758,400 s: not far.
    let t = tip_at(1_200_000, T0);
    for (j, delay, far) in [(5, 173_448_000, true), (4, 138_758_400, false)] {
        let e = ev(EXACT_TIME, hx(52_560), &[&format!("keep shift:+{j}")]);
        let f = guard::far_delays(&e, 0, 1, t, L30, false).unwrap();
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!((f[0].keys.clone(), f[0].axis), (keys(&[1]), Axis::Time));
        assert_eq!((f[0].delay, f[0].far), (delay, far), "shift:+{j}");
    }
    // An added wait on a time path: the member's older(65535) is t +
    // 65,535ρ, largest at ρ = 660: t + 43,253,100; slot 0's heir opens at
    // 1.8e9. Tip time 1,790,000,000: 1,833,253,100 − 1,800,000,000 =
    // 33,253,100 s (at 600 s: 29,321,000).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep add-wait:65535"]);
    let f = guard::far_delays(&e, 0, 1, tip_at(1_000_000, 1_790_000_000), L30, false).unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!((f[0].delay, f[0].far), (33_253_100, false));
}

/// Spec §6 L4430: exact integers, a future height converts through `--time`,
/// and a tie is "not before".
#[test]
fn m9_guard_exact_integer() {
    use mr_codec::paths::{PathLock, lock_opening};
    let h = PathLock {
        node: 0,
        kind: LockKind::Height,
        value: 1_260_000,
        unclamped: 1_260_000,
        clamped: false,
        origin: LockOrigin::Template,
    };
    // 5,000 blocks after the tip at 660 s: T0 + 3,300,000, exactly.
    let t = tip_at(1_255_000, T0);
    assert_eq!(
        lock_opening(&h, Axis::Time, Rate::Slow, t).fixed,
        Some(i128::from(T0) + 3_300_000)
    );
    // As a function of the common rate ρ: T0 + 5,000ρ (errata E28).
    assert_eq!(
        mr_codec::paths::lock_piece(&h, Axis::Time, t),
        mr_codec::paths::Piece {
            a: 0,
            b: 5_000,
            c: i128::from(T0)
        }
    );
    // No overflow on extreme tips (i128 throughout).
    let big = tip_at(i64::MIN, i64::MAX);
    let o = lock_opening(&h, Axis::Time, Rate::Slow, big).fixed.unwrap();
    assert_eq!(
        o,
        i128::from(i64::MAX) + (1_260_000 - i128::from(i64::MIN)) * 660
    );
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    assert!(guard::open_at_tip(&e, 0, 1, big).is_ok());
    // A tie is not before. older(4032) at slot 0; set-wait:2016 opens at
    // exactly t + 2,016, within the threshold (the member's "within" is
    // closed, spec §6 at `5a12acd`, errata E31), and exactly 2,016 before
    // slot 0 (a tie: not earlier by more than it): open, short only.
    // set-wait:2017 is not within, and 2,017 + 2,016 = 4,033 is not before
    // 4,032: not open.
    let t4032 = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(4032))))";
    let e = ev(t4032, NONE, &["keep set-wait:2016"]);
    let o = guard::open_at_tip(&e, 0, 1, tip(900_000)).unwrap();
    assert_eq!(o.len(), 1);
    assert!(o[0].short && !o[0].earlier);
    let e = ev(t4032, NONE, &["keep set-wait:2017"]);
    assert!(
        guard::open_at_tip(&e, 0, 1, tip(900_000))
            .unwrap()
            .is_empty()
    );
    let e = ev(t4032, NONE, &["keep set-wait:2015"]);
    let o = guard::open_at_tip(&e, 0, 1, tip(900_000)).unwrap();
    assert_eq!(o.len(), 1);
    assert!(o[0].short);
}

/// Spec §6 L4434: removed paths are excluded, and a row that removes every
/// path opening before P while P survives is a reorder.
#[test]
fn m9_guard_removed_paths() {
    // LONG_SLEEP at e = 0, tip 900,000: D = 1,260,000; the range ends at D −
    // 4,320 = 1,255,680. Paths: A = @0 (t), B = @1 (t + 10,000), C = @2
    // (max(t, D)).
    let t = tip(900_000);
    // `keep off keep` removes B: no member path has its leaves, and A still
    // opens first everywhere, so nothing inverts.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep off keep"]);
    let m = e.member_paths(0, 1).unwrap();
    let s0 = e.member_paths(0, 0).unwrap();
    let gone = mr_codec::paths::removed(&m, &s0);
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].keys, keys(&[1]));
    assert_eq!(mr_codec::paths::correspond(&m, &s0).unwrap().len(), 2);
    assert!(guard::reorder_at(&e, 0, 1, t, L30).unwrap().is_empty());
    // `off keep keep` removes A, which opens before both B and C:
    //   P = B: the paths before it at slot 0 are A, and C once D < t +
    //   10,000; all removed iff t ≤ D − 10,000: deposits 900,000 …
    //   1,250,000, gaps 10,000 … 360,000, at the tip.
    //   P = C: A, and B once t + 10,000 < D; all removed iff t ≥ D − 10,000
    //   (a tie is not before): 1,250,000 … 1,255,680, gaps 4,320 … 10,000.
    let e = ev(LONG_SLEEP, hx(52_560), &["off keep keep"]);
    let inv = guard::reorder_at(&e, 0, 1, t, L30).unwrap();
    assert_eq!(inv.len(), 2, "{inv:?}");
    let b = inv.iter().find(|i| i.first == keys(&[1])).unwrap();
    assert!(b.removal);
    assert_eq!(b.second, keys(&[0]));
    assert_eq!(b.gaps, Some((10_000, 360_000)));
    assert!(b.at_tip);
    let c = inv.iter().find(|i| i.first == keys(&[2])).unwrap();
    assert!(c.removal);
    assert_eq!(c.second, keys(&[0]));
    assert_eq!(c.gaps, Some((4_320, 10_000)));
    assert!(!c.at_tip);
}

/// Spec §6 L4436: thresh paths are the distinct lock sets of its satisfying
/// subsets, key-only subsets collapsed.
#[test]
fn m9_guard_thresh_path_enum() {
    // thresh(2) of three keys and a lock: key-only pairs collapse into one
    // path; the pairs with the lock collapse into another.
    let e = ev(
        "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(144)))",
        NONE,
        &[],
    );
    let mut p: Vec<(Vec<i64>, Vec<u8>)> = e
        .member_paths(0, 0)
        .unwrap()
        .iter()
        .map(|p| {
            (
                p.locks.iter().map(|l| l.value).collect(),
                p.keys.iter().copied().collect(),
            )
        })
        .collect();
    p.sort();
    assert_eq!(p, vec![(vec![], vec![0, 1, 2]), (vec![144], vec![0, 1, 2])]);
    // thresh(3) of two keys and two locks: {older}, {after}, {older, after}.
    let e = ev(
        "wsh(thresh(3,pk(@0),s:pk(@1),sln:older(144),sln:after(1260000)))",
        hx(52_560),
        &[],
    );
    let mut p: Vec<(Vec<i64>, Vec<u8>)> = e
        .member_paths(0, 0)
        .unwrap()
        .iter()
        .map(|p| {
            let mut v: Vec<i64> = p.locks.iter().map(|l| l.value).collect();
            v.sort();
            (v, p.keys.iter().copied().collect())
        })
        .collect();
    p.sort();
    assert_eq!(
        p,
        vec![
            (vec![144], vec![0, 1]),
            (vec![144, 1_260_000], vec![0, 1]),
            (vec![1_260_000], vec![0, 1]),
        ]
    );
    // The committed vector says the same.
    manifest_traces("m9_guard_vec_thresh_paths", "m9_guard_thresh_path_enum");
    let v = committed("m9_guard_vec_thresh_paths");
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0]["paths"].as_array().unwrap().len(), 2);
    assert_eq!(cases[1]["paths"].as_array().unwrap().len(), 3);
    assert_eq!(jkeys(&cases[0]["paths"][0]["keys"]), keys(&[0, 1, 2]));
    assert_eq!(cases[0]["paths"][0]["locks"], serde_json::json!([]));
    assert_eq!(
        cases[0]["paths"][1]["locks"],
        serde_json::json!([{"kind": "blocks", "value": 144}])
    );
    assert_eq!(
        cases[1]["paths"][1]["locks"],
        serde_json::json!([{"kind": "blocks", "value": 144}, {"kind": "height", "value": 1260000}])
    );
}

/// Spec §6 L4440: a `tr()` key path is a path with no lock, so a spendable
/// internal key makes no row a lock-up.
#[test]
fn m9_guard_tr_keypath_no_lock() {
    let t = "tr(@0,{pk(@1),and_v(v:pk(@2),after(1260000))})";
    let e = ev(t, hx(52_560), &["add-wait:4320 keep"]);
    let kp: Vec<_> = e
        .member_paths(0, 1)
        .unwrap()
        .into_iter()
        .filter(|p| p.key_path)
        .collect();
    assert_eq!(kp.len(), 1);
    assert!(kp[0].is_lockless());
    assert_eq!(kp[0].keys, keys(&[0]));
    assert!(!guard::is_lockup(&e, 1).unwrap());
    // NUMS: no key path, and the same row is a lock-up.
    let n = "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})";
    let e = ev(n, hx(52_560), &["add-wait:4320 keep"]);
    assert!(e.member_paths(0, 1).unwrap().iter().all(|p| !p.key_path));
    assert!(guard::is_lockup(&e, 1).unwrap());
}

// ---- §6: own-wallet rows ----------------------------------------------------

/// Spec §6 L4448: at create every test runs against slot 0; the mark
/// consents to the reorder test only.
#[test]
fn m9_guard_ownwallet_create_reference() {
    let c = ctx(tip(900_000), Verb::Create);
    // LONG_SLEEP shift:+1 reorders (m9_guard_reorder): unmarked refused,
    // marked only warns, with the same inversion lines.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let un = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    let mk = guard::reorder_verdict(&e, 1, &c, true).unwrap();
    assert_eq!(un.outcome, Outcome::Refuse);
    assert_eq!(mk.outcome, Outcome::Warn);
    assert!(!mk.lines.is_empty());
    assert!(
        mk.lines
            .iter()
            .all(|l| un.lines.contains(l) || l.contains("own wallet"))
    );
    // shift:+5 is a far lock (5 · 52,560 = 262,800 ≥ 239,073): refused
    // whether or not the row is marked (the far-lock test has no mark).
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+5"]);
    assert_eq!(
        guard::far_lock_verdict(&e, 1, &c).unwrap().outcome,
        Outcome::Refuse
    );
    // A lock-up is refused too.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:4320 keep"]);
    assert_eq!(
        guard::lockup_verdict(&e, 1, &c).unwrap().outcome,
        Outcome::Refuse
    );
    // The open test runs against slot 0 for a marked row as for any.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    assert_eq!(
        guard::open_verdict(&e, 1, &c, MARKED).unwrap().outcome,
        Outcome::Refuse
    );
}

/// Spec §6 L4453: slot 0 is the reference for the far-lock and lock-up
/// tests.
#[test]
fn m9_guard_slot0_reference() {
    // A lockless 2-of-3 with an added wait: slot 0 has a lockless path, the
    // row has none: a lock-up.
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]);
    assert!(guard::is_lockup(&e, 1).unwrap());
    // Slot 0 with no lockless path: an added wait is no lock-up.
    let e = ev(
        "wsh(and_v(v:multi(2,@0,@1,@2),after(1260000)))",
        hx(52_560),
        &["add-wait:2000"],
    );
    assert!(!guard::is_lockup(&e, 1).unwrap());
    // The far-lock delay is measured against slot 0's same path: shift:+4
    // on OWNER_HEIR is 4 · 52,560 = 210,240 blocks later than slot 0's.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+4"]);
    let f = guard::far_delays(&e, 0, 1, tip(900_000), L30, false).unwrap();
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].delay, f[0].far), (210_240, false));
}

/// Spec §6 L4457: a marked row found open is refused unless `--open-slot`,
/// naming each path, its keys, its opening date and its epochs.
#[test]
fn m9_guard_ownwallet_open_refused() {
    // TRANSPOSED, marked `open off`: the heir's after() opens at the deposit
    // while slot 0's waits for D(e) ≥ 1,260,000. Tip (1,200,000, T0): the
    // heir opens for a deposit at the tip, 2023-11-14. E_1 = 9,488
    // (1,260,000 + 52,560 · 9,488 = 499,949,280).
    let e = ev(TRANSPOSED, hx(52_560), &["open off"]);
    let v = guard::open_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create), MARKED).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--open-slot"));
    assert_eq!(
        v.lines,
        vec![
            "slot 1 (own wallet): open".to_owned(),
            "the @0 path opens within the short-delay threshold of the deposit, ≈ 2023-11-14: \
             epochs 0-9488"
                .to_owned(),
        ]
    );
    assert_eq!(
        v.on_override,
        vec!["sets row 1's open-consent bit".to_owned()]
    );
}

/// Spec §6 L4462: a marked row's open test covers every epoch from the first
/// receivable one to E_s (and epoch 0 for upgrade).
#[test]
fn m9_guard_ownwallet_whole_range() {
    // NARROW, `keep open keep keep` (m9_guard_vec_ownwallet_narrow_interval):
    // not open at epoch 0, open from epoch 1 (the @1 after() opened beside a
    // relative wait: a genuine later-epoch opening, not a rate artifact). An
    // unmarked row is tested at the first receivable epoch alone: not open.
    // A marked one is refused, naming epoch 1 first.
    let e = ev(NARROW, hx(16_384), &["keep open keep keep"]);
    let c = ctx(tip(1_242_000), Verb::Create);
    assert_eq!(e.first_receivable_epoch(c.tip, c.lead), Some(0));
    let un = guard::open_verdict(&e, 1, &c, OwnMark::Unmarked).unwrap();
    assert_eq!(un.outcome, Outcome::Pass);
    assert_eq!(un.lines, vec!["slot 1: not open".to_owned()]);
    let mk = guard::open_verdict(&e, 1, &c, MARKED).unwrap();
    assert_eq!(mk.outcome, Outcome::Refuse);
    assert!(
        mk.lines[1].starts_with(
            "the @1, @2 path opens earlier than at slot 0 by more than the \
             short-delay threshold, estimated between "
        ) && mk.lines[1].contains(" (block ")
            && mk.lines[1].contains("): epochs 1-"),
        "{:?}",
        mk.lines
    );
}

/// Spec §6 L4468: the decision over the range is exact (breakpoints and
/// midpoints), not a sample per epoch.
#[test]
fn m9_guard_ownwallet_exact_decision() {
    // EXACT, set-wait:1, Δ = 16,384, tip 1,242,000, e = 0: D = 1,260,000.
    // Member heir max(D, t + 1), slot 0 max(D, t + 20,000), threshold 2,016.
    // Earlier iff max(D, t + 1) + 2,016 < max(D, t + 20,000): for t < D iff
    // t > D − 17,984 = 1,242,016. The range ends at D − 4,320 = 1,255,680.
    // Open on (1,242,016, 1,255,680], not at the tip.
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    let t = tip(1_242_000);
    assert!(guard::open_at_tip(&e, 0, 1, t).unwrap().is_empty());
    let o = guard::open_over_range(&e, 0, 1, t, L30).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].keys, keys(&[1]));
    assert_eq!(o[0].deposits, (1_242_016, 1_255_680));
    assert!(o[0].earlier && !o[0].short);
    // The time axis: the region rule with the 2016 · ρ threshold. The heir
    // waits after(1800000000) and older(1000); `shift:-1` (Δ = 1,200,000 s)
    // moves the member's to 1,798,800,000. Tip (1,000,000, 1,790,000,000),
    // lead 1 day: the range ends at 1,798,800,000 − 86,400 = 1,798,713,600.
    //   earlier (via slot 0's 1.8e9): 1,798,800,000 + 2016ρ < 1.8e9 (ρ <
    //   595.24) and t + 3016ρ < 1.8e9: for some ρ iff t < 1.8e9 − 3016 · 540
    //   = 1,798,371,360; from the tip on.
    //   short: t + 2016ρ ≥ 1,798,800,000 and 1.8e9 > t + 2016ρ: for some ρ
    //   iff 1,797,469,440 ≤ t < 1,798,911,360.
    // Open from the tip (earlier, not short there) to the range's end. Under
    // 2,016 · 660 s it was never earlier (1,200,000 < 1,330,560): open only
    // on (1,797,469,440, 1,798,669,440].
    let tt = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1800000000),older(1000)))))";
    let e = ev(tt, tx(1_200_000), &["keep shift:-1"]);
    let at = tip_at(1_000_000, 1_790_000_000);
    let o = guard::open_over_range(&e, 0, 1, at, Lead::from_days(1)).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].axis, Axis::Time);
    assert_eq!(o[0].deposits, (1_790_000_000, 1_798_713_600));
    assert!(o[0].earlier && !o[0].short);
    // The decision points of these openings: both ends, the breakpoints
    // 1,259,999 (member), 1,240,000 (slot 0), the crossings with the
    // threshold, all doubled, with midpoints between.
    let m = Opening {
        fixed: Some(1_260_000),
        wait: Some(1),
    };
    let s = Opening {
        fixed: Some(1_260_000),
        wait: Some(20_000),
    };
    let thr = Opening {
        fixed: None,
        wait: Some(2_016),
    };
    let pts = decision_points(&[&m, &s, &thr], &[2_016], 1_242_000, Some(1_255_680));
    assert_eq!(pts.first(), Some(&(2 * 1_242_000)));
    assert_eq!(pts.last(), Some(&(2 * 1_255_680)));
    assert!(pts.contains(&(2 * 1_242_016)));
    assert!(pts.windows(2).all(|w| w[0] < w[1]));
    // Every other point is a midpoint of its neighbours.
    for i in (1..pts.len() - 1).step_by(2) {
        assert_eq!(pts[i - 1] + pts[i + 1], 2 * pts[i]);
    }
    // With no upper end one deposit past the last point stands for the rest.
    let open_end = decision_points(&[&m, &s, &thr], &[2_016], 0, None);
    let last_candidate = 1_260_000 - 1 + 2_016;
    assert!(*open_end.last().unwrap() > 2 * last_candidate);
    // The committed vector.
    manifest_traces(
        "m9_guard_vec_ownwallet_exact_decision",
        "m9_guard_ownwallet_exact_decision",
    );
    let v = committed("m9_guard_vec_ownwallet_exact_decision");
    let ep = &v["cases"][0]["epochs"][0];
    assert_eq!(ep["epoch"], 0);
    assert_eq!(ep["open_at_tip"], serde_json::json!([]));
    assert_eq!(
        ep["open_over_range"][0]["deposits"],
        serde_json::json!([1242016, 1255680])
    );
}

/// Spec §6 L4478 (V): a marked row whose opening at a later epoch holds only
/// on a deposit interval narrower than Δ.
#[test]
fn m9_guard_vec_ownwallet_narrow_interval() {
    // NARROW, marked `keep open keep keep`, Δ = 16,384, tip 1,242,000:
    // D(e) = 1,260,000 + 16,384·e. The @1 after() is opened, so the @1,@2
    // path opens at t + 30,000 (slot 0: max(D, t + 30,000)) and @1,@3 at t +
    // 40,000. Earlier iff t + 32,016 < D (resp. t + 42,016 < D). The member
    // has no absolute lock but `open`'s, so the range ends at slot 0's D −
    // 4,320.
    //   e = 0: t < 1,227,984, below the tip: not open.
    //   e = 1: D = 1,276,384: @1,@2 open for t < 1,244,368: [1,242,000,
    //   1,244,368), 2,368 wide < Δ; @1,@3 needs t < 1,234,368: not.
    //   e = 2: D = 1,292,768: @1,@2 to 1,260,752, @1,@3 to 1,250,752.
    let e = ev(NARROW, hx(16_384), &["keep open keep keep"]);
    let t = tip(1_242_000);
    assert!(guard::open_over_range(&e, 0, 1, t, L30).unwrap().is_empty());
    let o = guard::open_over_range(&e, 1, 1, t, L30).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].keys, keys(&[1, 2]));
    assert_eq!(o[0].deposits, (1_242_000, 1_244_368));
    assert!(o[0].deposits.1 - o[0].deposits.0 < 16_384);
    let o2 = guard::open_over_range(&e, 2, 1, t, L30).unwrap();
    assert_eq!(o2.len(), 2);
    // Unmarked: tested at the first receivable epoch (0) only: not open.
    let c = ctx(t, Verb::Create);
    assert_eq!(
        guard::open_verdict(&e, 1, &c, OwnMark::Unmarked)
            .unwrap()
            .outcome,
        Outcome::Pass
    );
    // Marked: refused, @1,@2 from epoch 1 and @1,@3 from epoch 2 to E_1 =
    // ⌊(499,999,999 − 1,260,000) / 16,384⌋ = 30,440.
    let v = guard::open_verdict(&e, 1, &c, MARKED).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(v.lines[1].starts_with("the @1, @2 path opens earlier than at slot 0"));
    assert!(v.lines[1].ends_with(": epochs 1-30440"), "{}", v.lines[1]);
    assert!(v.lines[2].starts_with("the @1, @3 path opens earlier than at slot 0"));
    assert!(v.lines[2].ends_with(": epochs 2-30440"), "{}", v.lines[2]);
    // The committed vector.
    manifest_traces(
        "m9_guard_vec_ownwallet_narrow_interval",
        "m9_guard_vec_ownwallet_narrow_interval",
    );
    let j = committed("m9_guard_vec_ownwallet_narrow_interval");
    let case = &j["cases"][0];
    assert_eq!(case["row"], "keep open keep keep");
    assert_eq!(case["epochs"][0]["open_over_range"], serde_json::json!([]));
    let e1 = &case["epochs"][1]["open_over_range"];
    assert_eq!(e1.as_array().unwrap().len(), 1);
    assert_eq!(jkeys(&e1[0]["keys"]), keys(&[1, 2]));
    assert_eq!(e1[0]["deposits"], serde_json::json!([1242000, 1244368]));
    assert_eq!(case["create_verdict"]["outcome"], "refuse");
    assert_eq!(case["create_verdict"]["lines"][1], v.lines[1].as_str());
}

// ---- §6: short locks ---------------------------------------------------------

/// Spec §6 L4514: open = within 2016 blocks of the deposit while slot 0's is
/// not, or earlier than slot 0's by more than 2016.
#[test]
fn m9_guard_open_definition() {
    // older(20000) at slot 0, set-wait:v at the member, no absolute lock.
    let t20 = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(20000))))";
    let t = tip(900_000);
    for (v, open, short) in [
        (2_015, true, true),    // t + 2,015 ≤ t + 2,016
        (2_016, true, true),    // a tie: within (closed); also earlier
        (2_017, true, false),   // not within; 4,033 < 20,000: earlier
        (17_983, true, false),  // 17,983 + 2,016 = 19,999 < 20,000
        (17_984, false, false), // 20,000: a tie, not earlier
    ] {
        let e = ev(t20, NONE, &[&format!("keep set-wait:{v}")]);
        let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
        assert_eq!(!o.is_empty(), open, "set-wait:{v}");
        if open {
            assert_eq!((o[0].short, o[0].earlier), (short, true), "set-wait:{v}");
            assert_eq!(o[0].axis, Axis::Height);
            assert_eq!(o[0].deposits, (900_000, 900_000));
        }
    }
    // Slot 0's path already within the threshold: not "short".
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))",
        NONE,
        &["keep set-wait:500"],
    );
    assert!(guard::open_at_tip(&e, 0, 1, t).unwrap().is_empty());
    // Slot 0 at exactly 2,016 blocks is within (a tie), so "not within" (a
    // strict ∃k s_k > t + 2016) fails: not open.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(2016))))",
        NONE,
        &["keep set-wait:500"],
    );
    assert!(guard::open_at_tip(&e, 0, 1, t).unwrap().is_empty());
    // Slot 0 at 2,017: not within; the member's 500 within: short.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(2017))))",
        NONE,
        &["keep set-wait:500"],
    );
    let o = guard::open_at_tip(&e, 0, 1, t).unwrap();
    assert_eq!(o.len(), 1);
    assert!(o[0].short && !o[0].earlier);
}

/// Spec §6 L4533: create and upgrade run the open test for every row and
/// print each verdict; only a marked row is refused there.
#[test]
fn m9_guard_open_verdict_every_row() {
    // Row 1 opens the heir; row 2 shifts it out.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open", "keep shift:+1"]);
    let c = ctx(tip_at(1_200_000, T0), Verb::Create);
    let v1 = guard::open_verdict(&e, 1, &c, OwnMark::Unmarked).unwrap();
    assert_eq!(v1.outcome, Outcome::Pass);
    assert_eq!(
        v1.lines,
        vec![
            "slot 1: open at epoch 0 for a deposit at the tip (not refused here; `member` and \
             `address` refuse it without `--open-slot`)"
                .to_owned(),
            "the @1 path opens within the short-delay threshold of the deposit, ≈ 2023-11-14: \
             epoch 0"
                .to_owned(),
        ]
    );
    let v2 = guard::open_verdict(&e, 2, &c, OwnMark::Unmarked).unwrap();
    assert_eq!(v2.outcome, Outcome::Pass);
    assert_eq!(v2.lines, vec!["slot 2: not open".to_owned()]);
    // The same row marked is refused.
    assert_eq!(
        guard::open_verdict(&e, 1, &c, MARKED).unwrap().outcome,
        Outcome::Refuse
    );
    // At hand-out an unmarked open row is refused.
    let h = guard::open_handout(&e, 0, 1, c.tip, OwnMark::Unmarked).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse);
}

/// Spec §6 L4540 (V): the transposed-unit case.
#[test]
fn m9_guard_vec_transposed_units() {
    let c = ctx(tip(1_200_000), Verb::Create);
    // `open off` and `open keep` written for the other numbering: both open
    // the heir @0 at the deposit; create refuses a marked row, naming @0.
    for row in ["open off", "open keep"] {
        let e = ev(TRANSPOSED, hx(52_560), &[row]);
        let v = guard::open_verdict(&e, 1, &c, MARKED).unwrap();
        assert_eq!(v.outcome, Outcome::Refuse, "{row}");
        assert!(
            v.lines[1].starts_with("the @0 path opens within"),
            "{row}: {:?}",
            v.lines
        );
        // With --open-slot the bit is set; hand-out then skips the test but
        // prints the heir's key.
        let h = guard::open_handout(&e, 0, 1, c.tip, CONSENTED).unwrap();
        assert_eq!(h.outcome, Outcome::Warn, "{row}");
        assert!(!h.refuses());
        assert!(
            h.lines
                .iter()
                .any(|l| l.starts_with("the @0 path opens within"))
        );
        // Without the bit a marked row is tested like any.
        assert_eq!(
            guard::open_handout(&e, 0, 1, c.tip, MARKED)
                .unwrap()
                .outcome,
            Outcome::Refuse
        );
    }
    // set-wait:1008 on the decay lock (older(52560)): 1,008 < 2,016 while
    // slot 0 waits 52,560: short, refused, naming @1.
    let e = ev(TRANSPOSED, hx(52_560), &["keep set-wait:1008"]);
    let v = guard::open_verdict(&e, 1, &c, MARKED).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(
        v.lines[1].starts_with("the @1 path opens within"),
        "{:?}",
        v.lines
    );
    // Not open at the first receivable epoch, open at a later one (the r10
    // M4 case, by a genuine mechanism, not by the rates: errata E28).
    // TRANSPOSED_WAIT, `to-wait:1 keep`, Δ = 52,560, tip 1,242,000: the heir
    // @0's after(1260000) becomes older(1), so its path opens at t + 30,000;
    // slot 0's at max(D(e), t + 30,000). Earlier iff t + 32,016 < D(e).
    //   e = 0: D = 1,260,000: t < 1,227,984, below the tip. Over the range
    //   (to D − 4,320 = 1,255,680) slot 0 is t + 30,000 too: not open.
    //   e = 1: D = 1,312,560: open for t < 1,280,544; at the tip the heir
    //   opens at 1,272,000, 40,560 blocks before slot 0's.
    let e = ev(TRANSPOSED_WAIT, hx(52_560), &["to-wait:1 keep"]);
    let c2 = ctx(tip(1_242_000), Verb::Create);
    assert_eq!(e.first_receivable_epoch(c2.tip, c2.lead), Some(0));
    assert!(
        guard::open_over_range(&e, 0, 1, c2.tip, L30)
            .unwrap()
            .is_empty()
    );
    let o = guard::open_over_range(&e, 1, 1, c2.tip, L30).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!((o[0].keys.clone(), o[0].axis), (keys(&[0]), Axis::Height));
    assert_eq!(o[0].deposits, (1_242_000, 1_280_544));
    assert_eq!(o[0].opens, 1_272_000);
    assert!(o[0].earlier && !o[0].short);
    assert_eq!(
        guard::open_verdict(&e, 1, &c2, OwnMark::Unmarked)
            .unwrap()
            .lines,
        vec!["slot 1: not open".to_owned()]
    );
    let v = guard::open_verdict(&e, 1, &c2, MARKED).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(v.lines[1].starts_with("the @0 path opens earlier than at slot 0"));
    assert!(v.lines[1].contains(": epochs 1-"), "{:?}", v.lines);
    // The committed vector.
    manifest_traces(
        "m9_guard_vec_transposed_units",
        "m9_guard_vec_transposed_units",
    );
    let j = committed("m9_guard_vec_transposed_units");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let rows_in: Vec<&str> = cases.iter().map(|c| c["row"].as_str().unwrap()).collect();
    assert_eq!(
        rows_in,
        vec![
            "open off",
            "open keep",
            "keep set-wait:1008",
            "to-wait:1 keep"
        ]
    );
    for c in &cases[..3] {
        assert_eq!(c["create_verdict"]["outcome"], "refuse");
    }
    assert_eq!(cases[0]["handout_consented"]["outcome"], "warn");
    assert_eq!(
        cases[3]["epochs"][0]["open_over_range"],
        serde_json::json!([])
    );
    assert_eq!(cases[3]["template"], TRANSPOSED_WAIT);
    assert_eq!(
        jkeys(&cases[3]["epochs"][1]["open_over_range"][0]["keys"]),
        keys(&[0])
    );
    assert_eq!(
        cases[3]["epochs"][1]["open_over_range"][0]["axis"],
        "height"
    );
    assert_eq!(
        cases[3]["epochs"][1]["open_over_range"][0]["deposits"],
        serde_json::json!([1242000, 1280544])
    );
    assert_eq!(cases[3]["create_verdict"]["outcome"], "refuse");
}

// ---- §6: the reorder test -------------------------------------------------------

/// Spec §6 L4553: a reorder is refused unless `--reorder-slot` or marked.
#[test]
fn m9_guard_reorder() {
    let c = ctx(tip(900_000), Verb::Create);
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let v = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--reorder-slot"));
    assert!(v.apply(true).is_ok());
    assert!(matches!(v.apply(false), Err(Error::Guardrail { .. })));
    assert_eq!(
        guard::reorder_verdict(&e, 1, &c, true).unwrap().outcome,
        Outcome::Warn
    );
    // No absolute lock, a longer wait: the order holds.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(20000))))",
        NONE,
        &["keep scale:1"],
    );
    let v = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(v.lines.is_empty());
    // Hand-out: an inversion only for later deposits is refused unless
    // `--reorder-slot` (spec PR 32, owner 2026-10-04 "Refuse at hand-out"):
    // "the order of paths inverts for a deposit after <date>: give
    // `--reorder-slot` to hand it out"; the flag prints "deposit before
    // <date> or the order inverts". LONG_SLEEP shift:+1 at e = 0 inverts
    // from 1,250,000 (10,000 blocks before D), 350,000 blocks after the tip
    // (900,000, T0): T0 + 189,000,000 = 1,889,000,000 = 2029-11-10 (the
    // refusal's one date, which is no site of the band); the band of block
    // 1,250,000, T0 + 350,000 · 570 and · 630 s, is 2030-03-11 … 2030-11-10
    // ("deposit before", site 5).
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let h = guard::reorder_handout(&e, 0, 1, tip(900_000), L30, false).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse);
    assert!(
        h.refusal_text().contains(
            "the order of paths inverts for a deposit after 2029-11-10: give `--reorder-slot` \
             to hand it out"
        ),
        "{}",
        h.refusal_text()
    );
    assert!(
        h.apply(true).unwrap().contains(
            &"deposit before block 1,250,000 (estimated between 2030-03-11 and 2030-11-10) \
                  or the order inverts"
                .to_owned()
        ),
        "{:?}",
        h.apply(true)
    );
    // A marked one only warns, with "deposit before".
    let m = guard::reorder_handout(&e, 0, 1, tip(900_000), L30, true).unwrap();
    assert_eq!(m.outcome, Outcome::Warn);
    assert!(
        m.lines.contains(
            &"deposit before block 1,250,000 (estimated between 2030-03-11 and 2030-11-10) \
                  or the order inverts"
                .to_owned()
        ),
        "{:?}",
        m.lines
    );
    // At a tip inside the interval an unmarked row is refused; a marked one
    // warns.
    let inside = tip(1_252_000);
    assert_eq!(
        guard::reorder_handout(&e, 0, 1, inside, L30, false)
            .unwrap()
            .outcome,
        Outcome::Refuse
    );
    assert_eq!(
        guard::reorder_handout(&e, 0, 1, inside, L30, true)
            .unwrap()
            .outcome,
        Outcome::Warn
    );
}

/// Spec §6 L4562: the deposit range runs from the tip to the earlier of the
/// two last hand-out tips, and is the tip alone when neither has an
/// absolute lock.
#[test]
fn m9_guard_reorder_range() {
    // LONG_SLEEP shift:+1 at e = 0: slot 0's last hand-out tip is D − 4,320
    // = 1,255,680, the member's D + Δ − 4,320 = 1,308,240: the earlier ends
    // the range, so the inversion's last deposit is 1,255,680 (gap 4,320).
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv[0].gaps, Some((4_320, 10_000)));
    // A lead of 10,080 blocks ends the range at D − 10,080, before the
    // inversion (which needs t > D − 10,000): none.
    let long = Lead::from_days(70);
    assert!(
        guard::reorder_at(&e, 0, 1, tip(900_000), long)
            .unwrap()
            .is_empty()
    );
    // No absolute lock on either side: the range is the tip alone.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(20000))))",
        NONE,
        &["keep set-wait:1"],
    );
    let o = guard::open_over_range(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(o.len(), 1);
    assert_eq!(o[0].deposits, (900_000, 900_000));
    // The range always includes the tip, even past both last hand-out tips
    // (m9_guard_upgrade_epoch0_checks): at tip 1,265,000 epoch 0's range is
    // the tip alone, and the inversion holds there.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(1_265_000), long).unwrap();
    assert_eq!(inv.len(), 1);
    assert!(inv[0].at_tip);
}

/// Spec §6 L4581: each pair on its own axis; `--min-lead` days to blocks
/// rounded up at 600 s.
#[test]
fn m9_guard_reorder_axis() {
    assert_eq!(Lead::from_days(30), L30);
    assert_eq!(
        Lead::from_days(1),
        Lead {
            blocks: 144,
            seconds: 86_400
        }
    );
    assert_eq!(
        Lead::from_days(0),
        Lead {
            blocks: 0,
            seconds: 0
        }
    );
    // Heights and blocks: the height axis; any time lock: the time axis.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv[0].axis, Axis::Height);
    let a =
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1800000000)),and_v(v:pk(@2),older(10000)))))";
    let e = ev(a, tx(31_536_000), &["keep keep scale:-1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip_at(1_000_000, 1_790_000_000), L30).unwrap();
    assert_eq!(inv[0].axis, Axis::Time);
}

/// Spec §6 L4592: the exact decision finds an inversion that a deposit at
/// the tip, at every epoch, misses.
#[test]
fn m9_guard_reorder_exact() {
    // LONG_SLEEP shift:+1: at every epoch the inversion holds for deposits
    // (D(e) − 10,000, D(e) − 4,320], never at the tip 900,000.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    for ep in [0u64, 1, 100, 9_487] {
        let inv = guard::reorder_at(&e, ep, 1, tip(900_000), L30).unwrap();
        assert_eq!(inv.len(), 1, "epoch {ep}");
        assert_eq!(
            (&inv[0].first, &inv[0].second, inv[0].removal),
            (&keys(&[2]), &keys(&[1]), false)
        );
        assert_eq!(inv[0].epochs, vec![ep]);
        assert_eq!(inv[0].gaps, Some((4_320, 10_000)));
        assert!(!inv[0].at_tip);
    }
}

/// Spec §6 L4607: the refusal lists each inversion by its keys, epochs and
/// gaps.
#[test]
fn m9_guard_reorder_refusal_text() {
    // The sweep stops at the cap (spec PR 32, §6 "How far `create`
    // checks"): e₂ = 16 at tip 900,000 (`pr32_guard_capped_sweep_line_and_range`).
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let v = guard::reorder_verdict(&e, 1, &ctx(tip(900_000), Verb::Create), false).unwrap();
    assert_eq!(
        v.lines,
        vec![
            "slot 1: the order of paths changes".to_owned(),
            "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-16, \
             deposit-to-deadline gaps 4,320 to 10,000 blocks (checked to epoch 16)"
                .to_owned(),
        ]
    );
    // A removal.
    let e = ev(LONG_SLEEP, hx(52_560), &["off keep keep"]);
    let v = guard::reorder_verdict(&e, 1, &ctx(tip(900_000), Verb::Create), false).unwrap();
    assert!(
        v.lines.contains(
            &"the row removes every path opening before the @2 path at slot 0 (the @0 path): \
              epochs 0-16, deposit-to-deadline gaps 4,320 to 10,000 blocks (checked to epoch 16)"
                .to_owned()
        ),
        "{:?}",
        v.lines
    );
}

// ---- §6: lock-up ---------------------------------------------------------------

/// Spec §6 L4615: a lock-up row is refused unless `--lockup-slot`; each
/// path's opening is printed.
#[test]
fn m9_guard_lockup() {
    // wsh(multi) with add-wait:4320, tip (1,200,000, T0): the one path opens
    // at 1,204,320: the band T0 + 4,320 · 570 and · 630 s = 2023-12-13 …
    // 2023-12-16 (the old one date, at 540 s, was 2023-12-11).
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]);
    let v = guard::lockup_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--lockup-slot"));
    assert_eq!(
        v.lines,
        vec![
            "slot 1 is a lock-up: no path spends without a lock, while slot 0 has one".to_owned(),
            "the 2 of @0, @1, @2 path is estimated to open between 2023-12-13 and 2023-12-16 (block \
             1,204,320) for a deposit at the tip: each UTXO's confirmation + 4,320 blocks (27 \
             to 33 days)"
                .to_owned(),
        ]
    );
    // Not a lock-up: passes, prints nothing.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::lockup_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(v.lines.is_empty());
}

/// Spec §6 L4623: a lock-up window shorter than `--min-lead` is refused
/// unless `--lockup-no-window`.
#[test]
fn m9_guard_lockup_window() {
    // OWNER_HEIR, add-wait:4320 on the owner. Tip 1,251,500: the owner
    // opens at 1,255,820, 4,180 blocks before the heir's 1,260,000: short.
    // Tip 1,200,000: 55,680 blocks: fine.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:4320 keep"]);
    let w = guard::lockup_window(&e, 0, 1, tip(1_251_500), L30).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(
        (&w[0].earliest, &w[0].other, w[0].window, w[0].axis),
        (&keys(&[0]), &keys(&[1]), 4_180, Axis::Height)
    );
    let v = guard::lockup_window_verdict(&e, 1, &ctx(tip(1_251_500), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--lockup-no-window"));
    assert!(
        v.lines.contains(
            &"slot 1, epoch 0: the @0 path opens 4,180 blocks before the @1 path, less than \
          --min-lead"
                .to_owned()
        )
    );
    let ok = guard::lockup_window_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create)).unwrap();
    assert_eq!(ok.outcome, Outcome::Pass);
    // Not a lock-up: nothing to test.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::lockup_window_verdict(&e, 1, &ctx(tip(1_251_500), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(v.lines.is_empty());
}

/// Spec §6 L4634: the smallest safe gap, "deposit at least N days before the
/// deadline".
#[test]
fn m9_guard_lockup_safe_gap_print() {
    // The owner's wait 4,320 blocks at 660 s = 2,851,200 s, plus the lead
    // 2,592,000 s = 5,443,200 s = 63 days exactly.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:4320 keep"]);
    assert_eq!(
        guard::safe_gap_days(&e, 0, 1, tip(1_200_000), L30).unwrap(),
        63
    );
    let v = guard::lockup_window_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create)).unwrap();
    assert!(
        v.lines
            .contains(&"deposit at least 63 days before the deadline".to_owned()),
        "{:?}",
        v.lines
    );
    // 1,000 blocks: 660,000 + 2,592,000 = 3,252,000 s = 37.64 days → 38.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:1000 keep"]);
    assert_eq!(
        guard::safe_gap_days(&e, 0, 1, tip(1_200_000), L30).unwrap(),
        38
    );
}

// ---- §6: far locks ----------------------------------------------------------------

/// Spec §6 L4641: a path 5 years or more later than at slot 0 is refused
/// unless `--far-slot`.
#[test]
fn m9_guard_far_lock() {
    let c = ctx(tip(900_000), Verb::Create);
    // Blocks: j · Δ against 239,073. Δ = 79,691, j = 3: exactly 239,073:
    // far; Δ = 79,690: 239,070: not.
    for (d, out) in [(79_691, Outcome::Refuse), (79_690, Outcome::Pass)] {
        let e = ev(OWNER_HEIR, hx(d), &["keep shift:+3"]);
        let v = guard::far_lock_verdict(&e, 1, &c).unwrap();
        assert_eq!(v.outcome, out, "Δ = {d}");
        assert_eq!(v.flag(), Some("--far-slot"));
    }
    // Seconds: 5 · 31,557,600 = 157,788,000: far; Δ one less: not.
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let ct = ctx(tip_at(1_000_000, 1_700_000_000), Verb::Create);
    for (d, out) in [(31_557_600, Outcome::Refuse), (31_557_599, Outcome::Pass)] {
        let e = ev(time, tx(d), &["keep shift:+5"]);
        assert_eq!(
            guard::far_lock_verdict(&e, 1, &ct).unwrap().outcome,
            out,
            "Δ = {d}"
        );
    }
    assert_eq!(guard::FAR_LOCK_BLOCKS, 239_073);
    assert_eq!(guard::FAR_LOCK_SECONDS, 157_788_000);
}

/// Spec §6 L4647: a shift by j > 0 counts j·Δ even when slot 0's path is
/// held by a relative lock.
#[test]
fn m9_guard_far_lock_shift() {
    // Heir: after(1260000) and older(60000). Tip 1,250,000: slot 0 opens at
    // max(1,260,000, 1,310,000) = 1,310,000; shift:+5 at 1,522,800: only
    // 212,800 later, but the shift counts 5 · 52,560 = 262,800: far.
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(60000)))))";
    let e = ev(t, hx(52_560), &["keep shift:+5"]);
    let f = guard::far_delays(&e, 0, 1, tip(1_250_000), L30, false).unwrap();
    assert_eq!(f.len(), 1);
    assert_eq!(
        (f[0].delay, f[0].far, f[0].axis),
        (262_800, true, Axis::Height)
    );
}

/// Spec §6 L4650: a to-deadline lock is measured at the worst tip phase t*.
#[test]
fn m9_guard_far_lock_tstar() {
    // Anchor-only: older(1000) heir, Δ = 52,560, anchor 1,000,000;
    // to-deadline:0 gives the heir after(1,000,000 + 52,560·e).
    let anchored = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(1_000_000),
        ..NONE
    };
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))";
    let e = ev(t, anchored, &["keep to-deadline:0"]);
    // e = 0, tip 900,000: D(−1) − L = 947,440 − 4,320 = 943,120 > the tip:
    // t* = 900,000; the delay is D(0) − (t* + 1,000) = 99,000.
    assert_eq!(
        guard::worst_tip(&e, 0, tip(900_000), L30, Axis::Height),
        900_000
    );
    assert_eq!(
        guard::worst_tip(&e, 0, tip(950_000), L30, Axis::Height),
        943_120
    );
    let f = guard::far_delays(&e, 0, 1, tip(900_000), L30, false).unwrap();
    assert_eq!(f[0].delay, 99_000);
    // e = 1 at tip 1,000,000 (the first receivable epoch: D(1) = 1,052,560 ≥
    // 1,004,320): t* = D(0) − L = 995,680, and the delay is D(1) − (995,680
    // + 1,000) = 55,880 = L + Δ − 1,000 (spec: "--min-lead + Δ" for the
    // gap).
    assert_eq!(
        guard::worst_tip(&e, 1, tip(1_000_000), L30, Axis::Height),
        995_680
    );
    let f = guard::far_delays(&e, 1, 1, tip(1_000_000), L30, false).unwrap();
    assert_eq!(f[0].delay, 55_880);
    // upgrade's epoch 0 uses the given tip: 1,000,000 − 1,001,000.
    let f = guard::far_delays(&e, 0, 1, tip(1_000_000), L30, true).unwrap();
    assert_eq!(f[0].delay, -1_000);
    // to-deadline:+5 at e = 1: D(6) = 1,315,360 − 996,680 = 318,680: far.
    let e = ev(t, anchored, &["keep to-deadline:5"]);
    let f = guard::far_delays(&e, 1, 1, tip(1_000_000), L30, false).unwrap();
    assert_eq!((f[0].delay, f[0].far), (318_680, true));
}

/// Spec §6 L4662: an add-deadline lock is measured at t*; a path lockless at
/// slot 0 opens immediately there.
#[test]
fn m9_guard_far_lock_add_deadline() {
    // add-deadline-height:j on the owner of OWNER_HEIR (A = 1,260,000, Δ =
    // 52,560). Tip 1,200,000, e = 0: t* = min(1,200,000, D(−1) − L =
    // 1,203,120) = 1,200,000; slot 0's owner opens at t*.
    //   j = 3: D(3) = 1,417,680 − 1,200,000 = 217,680: not far.
    //   j = 4: D(4) = 1,470,240 − 1,200,000 = 270,240: far.
    for (j, delay, far) in [(3, 217_680, false), (4, 270_240, true)] {
        let e = ev(
            OWNER_HEIR,
            hx(52_560),
            &[&format!("add-deadline-height:{j} keep")],
        );
        let f = guard::far_delays(&e, 0, 1, tip(1_200_000), L30, false).unwrap();
        let owner = f.iter().find(|p| p.keys == keys(&[0])).unwrap();
        assert_eq!((owner.delay, owner.far), (delay, far), "j = {j}");
    }
}

/// Spec §6 L4682: every row prints each path's opening date; the refusal
/// prints the delay in years and the date.
#[test]
fn m9_guard_far_lock_prints() {
    // OWNER_HEIR shift:+5, tip (900,000, T0): the owner opens at the
    // deposit (2023-11-14, a height the tip has reached keeps its date); the
    // heir at 1,522,800, the band T0 + 622,800 · 570 and · 630 s = 2035-02-13
    // … 2036-04-21 (one date at 540 s was 2034-07-12). The delay 262,800
    // blocks at 9 minutes is
    // 262,800 / 58,440 = 4.497 → 4.5 years.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+5"]);
    let v = guard::far_lock_verdict(&e, 1, &ctx(tip(900_000), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines,
        // The far path's line leads, the opening dates after it (spec PR
        // 49 (7), journeys r5 J2).
        vec![
            "the @1 path opens 4.5 years later than at slot 0, estimated between 2035-02-13 and \
             2036-04-21 (block 1,522,800), epoch 0"
                .to_owned(),
            "the @0 path opens at height 900,000 (≈ 2023-11-14)".to_owned(),
            "the @1 path is estimated to open between 2035-02-13 and 2036-04-21 (block \
             1,522,800)"
                .to_owned(),
        ]
    );
    // A row that is not far still prints its opening dates.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::far_lock_verdict(&e, 1, &ctx(tip(900_000), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert_eq!(v.lines.len(), 2);
    assert_eq!(
        guard::opening_lines(&e, 0, 1, tip(900_000)).unwrap(),
        v.lines
    );
}

// ---- §6: deadlines -----------------------------------------------------------------

/// Spec §6 L6688: a lock past or closer than `--min-lead` is refused unless
/// `--accept-deadline`; consented `open` locks are excluded. A lock at the
/// tip under a positive lead is closer than `--min-lead`, one before the tip
/// already past (r50 I-1, `90ce628`).
#[test]
fn m9_guard_deadline() {
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    // Member (0, 0): after(1260000). At tip 1,255,680 it is exactly 4,320
    // after: passes (a tie). At 1,255,681 it is closer: refused. At
    // 1,260,000 it is at the tip: under the 30-day lead, closer.
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_255_680), L30, false).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert_eq!(v.lines.len(), 1);
    assert!(
        v.lines[0] == "deadline: height 1,260,000 (estimated between 2023-12-13 and 2023-12-16)",
        "{:?}",
        v.lines
    );
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_255_681), L30, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--accept-deadline"));
    assert!(
        v.lines[0].ends_with("): closer than --min-lead to the tip"),
        "{:?}",
        v.lines
    );
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_000), L30, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines,
        ["deadline: height 1,260,000 (reached): already past"]
    );
    // One block before the tip: after(1259999) at tip 1,260,000 is past.
    let before = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1259999))))",
        hx(52_560),
        &["keep shift:+1"],
    );
    let v = guard::deadline_verdict(&before, 0, 0, tip(1_260_000), L30, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(
        v.lines[0] == "deadline: height 1,259,999 (reached): already past",
        "{:?}",
        v.lines
    );
    // `open`'s after(1) is past; excluded only when consented.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    assert_eq!(
        guard::deadline_verdict(&e, 0, 1, tip(1_000_000), L30, false)
            .unwrap()
            .outcome,
        Outcome::Refuse
    );
    let v = guard::deadline_verdict(&e, 0, 1, tip(1_000_000), L30, true).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    // Time locks use the lead in seconds.
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &[]);
    let at = |t| {
        guard::deadline_verdict(&e, 0, 0, tip_at(1_000_000, t), L30, false)
            .unwrap()
            .outcome
    };
    assert_eq!(at(1_800_000_000 - 2_592_000), Outcome::Pass);
    assert_eq!(at(1_800_000_000 - 2_591_999), Outcome::Refuse);
}

/// Spec §6 L6995 (r50 I-1, r51 N-2; build item (3)): a lock at least
/// `--min-lead` after the tip passes, so under `--min-lead 0` a lock exactly
/// at the tip passes (not yet past at the tip); one before the tip is
/// "already past"; one at the tip under a positive lead is "closer than
/// --min-lead". A height lock compares with `--height`, a time lock with
/// `--time`. The first receivable epoch `create` hands out at lead 0
/// (`A + e·Δ ≥ tip + lead`, equality admitted) passes the guardrail.
#[test]
fn m9_guard_deadline_lock_at_tip() {
    const L0: Lead = Lead {
        blocks: 0,
        seconds: 0,
    };
    let past = |lines: &[String]| lines[0].ends_with("): already past");
    let closer = |lines: &[String]| lines[0].ends_with("): closer than --min-lead to the tip");
    // The height axis: member (0, 0) of OWNER_HEIR `keep shift:+1` carries
    // after(1260000), compared with the tip's height.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_000), L0, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse, "{:?}", v.lines);
    assert_eq!(v.flag(), Some("--accept-deadline"));
    assert_eq!(
        v.lines,
        ["deadline: height 1,260,000 (reached): already past"]
    );
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_001), L0, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--accept-deadline"));
    assert!(past(&v.lines), "{:?}", v.lines);
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_000), L30, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(past(&v.lines), "{:?}", v.lines);
    // The time axis: after(1800000000), compared with the tip's time (its
    // height plays no part).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep shift:+1"]);
    let at = |t: i64, lead: Lead| {
        guard::deadline_verdict(&e, 0, 0, tip_at(1_000_000, t), lead, false).unwrap()
    };
    let v = at(1_800_000_000, L0);
    assert_eq!(v.outcome, Outcome::Pass, "{:?}", v.lines);
    assert!(
        v.lines[0].starts_with("deadline: time 1,800,000,000 (≈ ") && v.lines[0].ends_with(')'),
        "{:?}",
        v.lines
    );
    let v = at(1_800_000_001, L0);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(past(&v.lines), "{:?}", v.lines);
    let v = at(1_800_000_000, L30);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(closer(&v.lines), "{:?}", v.lines);
    // A tip whose height matches a time lock's value does not make it "at
    // the tip": a height of 1,800,000,000 with the time 1 s later is past.
    let v =
        guard::deadline_verdict(&e, 0, 0, tip_at(1_800_000_000, 1_800_000_001), L0, false).unwrap();
    assert!(past(&v.lines), "{:?}", v.lines);
    // The chain: the first receivable epoch at lead 0 puts the anchored lock
    // at the tip, and the guardrail passes it. Height: after(1260000), Δ =
    // 52,560, tip 1,312,560: e = 1, D(1) = 1,312,560, the tip itself.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    let t = tip(1_312_560);
    assert_eq!(e.try_first_receivable_epoch(t, L0).unwrap(), Some(2));
    let v = guard::deadline_verdict(&e, 1, 0, t, L0, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse, "{:?}", v.lines);
    assert_eq!(
        v.lines[0],
        "deadline: height 1,312,560 (reached): already past"
    );
    assert_eq!(
        e.try_first_receivable_epoch(tip(1_312_559), L0).unwrap(),
        Some(1)
    );
    // Time (the §5c heir-vector inputs): after(1700000000), Δ = 87,000,000
    // s, tip time 1,787,000,000: e = 1, D(1) = 1,787,000,000, the tip.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older(2400)))))",
        tx(87_000_000),
        &[],
    );
    let t = tip_at(1_000_000, 1_787_000_000);
    assert_eq!(e.try_first_receivable_epoch(t, L0).unwrap(), Some(1));
    let v = guard::deadline_verdict(&e, 1, 0, t, L0, false).unwrap();
    assert_eq!(v.outcome, Outcome::Pass, "{:?}", v.lines);
    assert!(v.lines[0].starts_with("deadline: time 1,787,000,000 (≈ "));
    // The vectors, one per case of the tie.
    for (name, outcomes, ends) in [
        (
            "m9_guard_vec_deadline_at_tip_lead0",
            ["refuse", "pass"],
            ["): already past", ")"],
        ),
        (
            "m9_guard_vec_deadline_before_tip",
            ["refuse", "refuse"],
            ["): already past", "): already past"],
        ),
        (
            "m9_guard_vec_deadline_at_tip_lead30",
            ["refuse", "refuse"],
            ["): already past", "): closer than --min-lead to the tip"],
        ),
    ] {
        manifest_traces(name, "m9_guard_deadline_lock_at_tip");
        let j = committed(name);
        let cases = j["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 2, "{name}");
        for (i, (c, axis)) in cases.iter().zip(["height", "time"]).enumerate() {
            let (outcome, end) = (outcomes[i], ends[i]);
            assert_eq!(c["axis_compared"], axis, "{name}");
            assert_eq!(c["verdict"]["outcome"], outcome, "{name}");
            let line = c["verdict"]["lines"][0].as_str().unwrap();
            assert!(line.starts_with(&format!("deadline: {axis} ")), "{line}");
            assert!(line.ends_with(end), "{name}: {line}");
        }
    }
}

// ---- §6: the heir's scan -------------------------------------------------------------

/// Spec §6 L4723: an epoch beyond e_hi at the tip less 180 days is refused
/// unless `--beyond-horizon`.
#[test]
fn m9_guard_beyond_horizon() {
    // after(952560), Δ = 26,280, tip 928,800: less 28,800 blocks is
    // 900,000, where e_hi = 22 (m9_ehi_vec_952560).
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))",
        hx(26_280),
        &[],
    );
    let t = tip(928_800);
    assert_eq!(
        guard::beyond_horizon_verdict(&e, 22, t, 10).outcome,
        Outcome::Pass
    );
    let v = guard::beyond_horizon_verdict(&e, 23, t, 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--beyond-horizon"));
    assert_eq!(
        v.lines,
        vec![
            "epoch 23 is beyond the heir's default scan: e_hi = 22 at the tip less 180 days \
             (horizon 10 years)"
                .to_owned(),
            // `export`'s range at the tip itself (errata E51 "fix-list
            // Minors and Nits").
            "`export` at this tip scans epochs 0 … 23; a member is handed out only up to e_hi \
             at the tip less 180 days, so that a tip up to 180 days ahead of the real one still \
             hands out only members an heir's later scan finds (§6)"
                .to_owned()
        ]
    );
    assert_eq!(
        v.on_override,
        vec![
            "an heir's default scan will not find this; tell them to use `--horizon` or \
             `--exhaustive`"
                .to_owned()
        ]
    );
}

/// Spec §6 L4747: an epoch-less card has e_hi = 0 and the guardrail never
/// fires.
#[test]
fn m9_guard_beyond_horizon_epochless() {
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]);
    assert_eq!(guard::e_hi(&e, tip(900_000), 10), 0);
    for ep in [0, 1, 1_000] {
        let v = guard::beyond_horizon_verdict(&e, ep, tip(900_000), 10);
        assert_eq!(v.outcome, Outcome::Pass, "epoch {ep}");
    }
    // The same epoch on a card with an axis does fire (the guardrail is
    // live): e_hi = 22 at 928,800 less 180 days (m9_guard_beyond_horizon).
    let h = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))",
        hx(26_280),
        &[],
    );
    assert_eq!(
        guard::beyond_horizon_verdict(&h, 1_000, tip(928_800), 10).outcome,
        Outcome::Refuse
    );
}

/// Spec §6 L4751: dates and durations at 9 minutes per block.
#[test]
fn m9_guard_dates_9min() {
    use mr_codec::tip::{format_date, height_date, height_time};
    let t = tip(900_000);
    assert_eq!(height_time(900_000, t), T0);
    assert_eq!(height_time(900_160, t), T0 + 86_400); // 160 · 540 = 1 day
    assert_eq!(height_time(899_840, t), T0 - 86_400);
    assert_eq!(height_date(900_000, t), "2023-11-14");
    assert_eq!(format_date(0), "1970-01-01");
    assert_eq!(format_date(-86_400), "1969-12-31");
    assert_eq!(format_date(951_782_400), "2000-02-29");
    assert_eq!(format_date(1_713_571_767), "2024-04-20");
    assert_eq!(format_date(2_147_483_647), "2038-01-19");
    // A duration: Δ is a band since W-14 stage 2 (16,000 blocks · 570 s =
    // 105.6 days, · 630 s = 116.7 days; spec §6 *Δ as a duration*).
    assert_eq!(
        guard::delta_duration(&hx(16_000)),
        "1 epoch ≈ 106 … 117 days"
    );
}

/// Spec §6 L4755: create warns on a template `older()` under the threshold.
#[test]
fn m9_guard_template_short_older() {
    let w = |t: &str| guard::template_short_older_warning(&ev(t, NONE, &[]));
    let v = w("wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))");
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec![
            "the template's older(144) is under the short-delay threshold (2,016 blocks): slot 0 \
             carries it as written"
                .to_owned()
        ]
    );
    // RB (r43 M-4): "under" is closed, at most the threshold: older(2016)
    // (the tie) and older(2015) warn, older(2017) does not.
    for (v, o) in [
        (2015, Outcome::Warn),
        (2016, Outcome::Warn),
        (2017, Outcome::Pass),
    ] {
        assert_eq!(
            w(&format!("wsh(or_d(pk(@0),and_v(v:pk(@1),older({v}))))")).outcome,
            o,
            "older({v})"
        );
    }
    // Time-based: 2,598 units · 512 = 1,330,176 s ≤ 2,016 · 660 =
    // 1,330,560: warns; 2,599 units = 1,330,688 s: passes.
    assert_eq!(
        w("wsh(or_d(pk(@0),and_v(v:pk(@1),older(4196902))))").outcome,
        Outcome::Warn
    );
    assert_eq!(
        w("wsh(or_d(pk(@0),and_v(v:pk(@1),older(4196903))))").outcome,
        Outcome::Pass
    );
}

/// Spec §6 L4757: the minimum deposit is ten times the largest input weight
/// at 100 sat/vB, a warning; `--min-deposit` replaces the figure.
#[test]
fn m9_guard_min_deposit() {
    // 451 WU = 112.75 vB; 10 · 112.75 · 100 = 112,750 sat.
    assert_eq!(mr_codec::cost::min_deposit_sat(451), 112_750);
    let v = guard::min_deposit_verdict(451, None);
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec!["minimum sensible deposit ≈ 112,750 sat".to_owned()]
    );
    let v = guard::min_deposit_verdict(451, Some(50_000));
    assert_eq!(
        v.lines,
        vec![
            "minimum sensible deposit 50,000 sat (set by `--min-deposit`; the reference is \
             112,750 sat)"
                .to_owned()
        ]
    );
    assert!(!v.refuses());
    // The spec's example: the 2-of-3 with an heir weighs 451 WU at its
    // largest path.
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))",
        hx(52_560),
        &[],
    );
    let costs = mr_codec::cost::tree_costs(e.member(0, 0).unwrap().tree().unwrap()).unwrap();
    assert_eq!(costs.iter().map(|c| c.weight_wu).max(), Some(451));
    // The committed tier vector records it too.
    manifest_traces("m9_cost_vec_tiers", "m9_guard_min_deposit");
    let j = committed("m9_cost_vec_tiers");
    assert_eq!(j["min_deposit"]["largest_wu"], 451);
    assert_eq!(j["min_deposit"]["sat"], 112_750);
}

/// Spec §6 L4770: a lockless template path some row locks: warn with its
/// keys and the rows.
#[test]
fn m9_guard_unlocked_path_warn() {
    let e = ev(
        OWNER_HEIR,
        hx(52_560),
        &[
            "add-wait:4320 keep",
            "keep shift:+1",
            "add-deadline-height:1 keep",
        ],
    );
    let v = guard::unlocked_path_warning(&e).unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec![
            "the @0 path has no lock at slot 0 and at every slot that does not lock it, so it \
             spends at any time there; locked at slots 1, 3"
                .to_owned()
        ]
    );
    assert_eq!(
        guard::unlocked_here_lines(&e).unwrap(),
        vec!["unlocked here: @0; locked at slots 1, 3".to_owned()]
    );
    // No row locks a lockless path: nothing.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    assert_eq!(
        guard::unlocked_path_warning(&e).unwrap().outcome,
        Outcome::Pass
    );
    assert!(guard::unlocked_here_lines(&e).unwrap().is_empty());
}

/// Spec §6 L4779: create, upgrade, decode and current always warn with each
/// slot's last valid epoch and its date.
#[test]
fn m9_guard_set_end_warn() {
    // OWNER_HEIR shift:+1: E_0 = 9,488 (D = 499,949,280), E_1 = 9,487 (D(9487)
    // = 499,896,720). With no reference tip a height is not dated.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::set_end_warning(&e, None);
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec![
            "slot 0 ends at epoch 9,488 (height 499,949,280)".to_owned(),
            "slot 1 ends at epoch 9,487 (height 499,896,720)".to_owned(),
        ]
    );
    // Times are dated without a tip: after(1800000000), Δ = 31,536,000:
    // E = 11 (1,800,000,000 + 11 · 31,536,000 = 2,146,896,000 =
    // 2038-01-12).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let v = guard::set_end_warning(&ev(time, tx(31_536_000), &[]), None);
    assert_eq!(
        v.lines,
        vec!["slot 0 ends at epoch 11 (time 2,146,896,000, ≈ 2038-01-12)".to_owned()]
    );
    // A height dated from a reference tip: D(0) of after(900160)'s set
    // with Δ = 499,099,840 is the only epoch (D(1) = 500,000,000 is out of range): 900,160 is 160 blocks after
    // the tip (900,000, T0), one day: 2023-11-15.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(900160))))",
        hx(499_099_840),
        &[],
    );
    let v = guard::set_end_warning(&e, Some(tip(900_000)));
    assert_eq!(
        v.lines,
        vec![
            "slot 0 ends at epoch 0 (height 900,160, estimated between 2023-11-15 and 2023-11-16)"
                .to_owned()
        ]
    );
}

/// Spec §6 L4785: the epoch-less text, S written out.
#[test]
fn m9_guard_epochless_never_ends_text() {
    assert_eq!(
        guard::epochless_never_ends(3),
        "one epoch (no delta): this set never ends, and funds sent to it are found by scanning \
         its 3 slots"
    );
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]);
    let v = guard::set_end_warning(&e, None);
    assert_eq!(v.outcome, Outcome::Warn);
    assert_eq!(
        v.lines,
        vec![
            "one epoch (no delta): this set never ends, and funds sent to it are found by \
             scanning its 2 slots"
                .to_owned()
        ]
    );
}

/// Spec §6 L4826: Δ is shown as a duration.
#[test]
fn m9_guard_delta_duration() {
    // W-14 stage 2 (spec §6 *Δ as a duration*): a height delta is a band in
    // whole days, rounded half up: 16,384 · 570 = 9,338,880 s = 108.09 days →
    // 108, 16,384 · 630 = 10,321,920 s = 119.47 days → 119. A time delta keeps
    // days to one decimal (RB, r43 M-5): 9,830,400 s = 113.777… days, 113.8
    // rounded half up.
    assert_eq!(
        guard::delta_duration(&hx(16_384)),
        "1 epoch ≈ 108 … 119 days"
    );
    assert_eq!(
        guard::delta_duration(&tx(9_830_400)),
        "1 epoch ≈ 113.8 days"
    );
    let both = EpochAxis {
        delta_height: Some(16_384),
        delta_time: Some(9_830_400),
        ..NONE
    };
    assert_eq!(
        guard::delta_duration(&both),
        "1 epoch ≈ 108 … 119 days (heights), ≈ 113.8 days (times)"
    );
    assert_eq!(guard::delta_duration(&NONE), "one epoch (no delta)");
    // 65,536 blocks: 37,355,520 s = 432.35 days → 432; 41,287,680 s = 477.86
    // days → 478. And 52,560 blocks, the default: 29,959,200 s = 346.75 days
    // → 347 (half up, never down); 33,112,800 s = 383.25 days → 383.
    assert_eq!(
        guard::delta_duration(&hx(65_536)),
        "1 epoch ≈ 432 … 478 days"
    );
    assert_eq!(
        guard::delta_duration(&hx(52_560)),
        "1 epoch ≈ 347 … 383 days"
    );
    // Half up at the second decimal: 8,644 s past 1 day is 1.1000… days
    // (1.1); 86,400 · 1.05 = 90,720 s is 1.05 days, 1.1 rounded half up.
    assert_eq!(guard::delta_duration(&tx(90_720)), "1 epoch ≈ 1.1 days");
    assert_eq!(
        guard::delta_duration(&tx(8_640_000)),
        "1 epoch ≈ 100.0 days"
    );
}

/// Spec §7 `create` L5047: an anchor before the tip or beyond the tip plus
/// the horizon is refused unless `--accept-anchor`.
#[test]
fn m9_guard_anchor_range_vs_tip() {
    let t = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))";
    let at = |a: u32| {
        let axis = EpochAxis {
            delta_height: Some(52_560),
            anchor_height: Some(a),
            ..NONE
        };
        guard::anchor_range_verdict(&ev(t, axis, &["keep to-deadline:0"]), tip(900_000), 10)
    };
    // Tip 900,000; tip + 584,400 = 1,484,400.
    assert_eq!(at(899_999).outcome, Outcome::Refuse);
    assert_eq!(at(900_000).outcome, Outcome::Pass);
    assert_eq!(at(1_484_400).outcome, Outcome::Pass);
    let v = at(1_484_401);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--accept-anchor"));
    assert!(
        v.lines[0]
            == "the height anchor 1,484,401 (estimated between 2034-06-05 and 2035-07-16) is beyond \
                the tip plus the horizon (10 years)",
        "{:?}",
        v.lines
    );
    assert!(at(899_999).lines[0].ends_with(") is before the tip"));
    // A template after() is no anchor: nothing to check.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    assert_eq!(
        guard::anchor_range_verdict(&e, tip(2_000_000), 10).outcome,
        Outcome::Pass
    );
}

/// Spec §10 L6852 (V): a positive heir shift on the long-sleep template
/// reorders paths near the deadline and needs `--reorder-slot`.
#[test]
fn m9_guard_vec_long_sleep_shift_reorder() {
    // LONG_SLEEP, Δ = 52,560, tip 900,000, shift:+1: at slot 0 the heir
    // opens first once D < t + 10,000; at the member the owner's relative
    // path does (t + 10,000 < D + 52,560): deposits (D − 10,000, D − 4,320],
    // gaps 4,320 to 10,000 blocks, every epoch 0 … E_1 = 9,487.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let c = ctx(tip(900_000), Verb::Create);
    let v = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--reorder-slot"));
    manifest_traces(
        "m9_guard_vec_long_sleep_shift_reorder",
        "m9_guard_vec_long_sleep_shift_reorder",
    );
    let j = committed("m9_guard_vec_long_sleep_shift_reorder");
    let case = &j["cases"][0];
    assert_eq!(case["row"], "keep keep shift:+1");
    // The verdicts' inputs beyond tip and lead (spec PR 34/35 build): the
    // default horizon, and `create`'s capped check (no
    // `--check-all-epochs`).
    assert_eq!(
        case["horizon_years"],
        serde_json::json!(guard::DEFAULT_HORIZON_YEARS)
    );
    assert_eq!(case["check_all_epochs"], false);
    let inv = &case["epochs"][0]["inversions"][0];
    assert_eq!(jkeys(&inv["first"]), keys(&[2]));
    assert_eq!(jkeys(&inv["second"]), keys(&[1]));
    assert_eq!(inv["gaps"], serde_json::json!([4320, 10000]));
    assert_eq!(inv["at_tip"], false);
    assert_eq!(inv["axis"], "height");
    assert_eq!(case["create_verdict"]["outcome"], "refuse");
    // `create`'s verdict stops at the cap, epoch 16 at this tip (spec PR
    // 32, §6 "How far `create` checks"); the epochs above still carry E_1.
    assert_eq!(
        case["create_verdict"]["lines"][1],
        "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-16, \
         deposit-to-deadline gaps 4,320 to 10,000 blocks (checked to epoch 16)"
    );
    assert_eq!(case["create_verdict_marked"]["outcome"], "warn");
}

// ---- §6: clamped locks ----------------------------------------------------------------

/// Spec §6 L4514 ("needs `--accept-clamped` as well"): a lock clamped by a
/// shift, to-deadline or add-deadline, not by open.
#[test]
fn m9_guard_clamped_is_named() {
    // shift:-30 on OWNER_HEIR at e = 0: 1,260,000 − 30 · 52,560 < 1:
    // clamped to after(1).
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:-30"]);
    let v = guard::clamped_verdict(&e, 0, 1).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--accept-clamped"));
    assert_eq!(
        v.on_override,
        vec!["spendable immediately by @1".to_owned()]
    );
    // `open` sets the minimum without a clamp.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    assert_eq!(
        guard::clamped_verdict(&e, 0, 1).unwrap().outcome,
        Outcome::Pass
    );
}

// ---- the whole-diff review's fold (errata E28) --------------------------------

/// Spec §6 L4480-4482 (review m1): a consented row's hand-out prints each
/// path that opens within the short-delay threshold of the deposit or
/// earlier than slot 0's, not only those the open test finds.
#[test]
fn m9_guard_consented_print_scope() {
    // older(20000) at slot 0, set-wait:19000 at the member: 1,000 blocks
    // earlier, less than the threshold of 2,016, and not within it of the
    // deposit. The open test finds nothing; the consented print names @1.
    let t20 = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(20000))))";
    let e = ev(t20, NONE, &["keep set-wait:19000"]);
    let t = tip(900_000);
    assert!(guard::open_at_tip(&e, 0, 1, t).unwrap().is_empty());
    let h = guard::open_handout(&e, 0, 1, t, CONSENTED).unwrap();
    assert_eq!(h.outcome, Outcome::Warn, "{:?}", h.lines);
    assert!(!h.refuses());
    assert_eq!(h.lines.len(), 2, "{:?}", h.lines);
    assert!(
        h.lines[1]
            == "the @1 path opens earlier than at slot 0 (by less than the short-delay \
                threshold), estimated between 2024-03-19 and 2024-04-01 (block 919,000): epoch 0",
        "{:?}",
        h.lines
    );
    // Unconsented, the same row is not open: hand-out passes silently.
    let h = guard::open_handout(&e, 0, 1, t, OwnMark::Unmarked).unwrap();
    assert_eq!((h.outcome, h.lines.len()), (Outcome::Pass, 0));
    // A consented row with nothing earlier prints nothing.
    let e = ev(t20, NONE, &["keep set-wait:20000"]);
    let h = guard::open_handout(&e, 0, 1, t, CONSENTED).unwrap();
    assert_eq!((h.outcome, h.lines.len()), (Outcome::Pass, 0));
}

/// Review m2: a tip plus the lead that overflows is a typed refusal, never a
/// panic or a wrapped epoch.
#[test]
fn m9_guard_tip_lead_overflow() {
    // A regtest tip at the largest height (no anchor there, so the tip check
    // passes it): i64::MAX + 4,320 overflows.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let c = ctx(tip_at(i64::MAX, T0), Verb::Create);
    let overflow = Error::TipLeadOverflow {
        kind: "height",
        tip: i64::MAX,
        lead: 4_320,
    };
    assert_eq!(
        e.try_first_receivable_epoch(c.tip, c.lead),
        Err(overflow.clone())
    );
    assert_eq!(e.first_receivable_epoch(c.tip, c.lead), None);
    assert_eq!(guard::first_epochs(&e, &c), Err(overflow.clone()));
    assert_eq!(guard::row_epochs(&e, 1, &c), Err(overflow.clone()));
    assert_eq!(
        guard::writer_policy(&walk(OWNER_HEIR), hx(52_560), rows(&["keep shift:+1"]), &c)
            .map(|_| ()),
        Err(overflow.clone())
    );
    assert_eq!(
        guard::far_lock_verdict(&e, 1, &c).map(|_| ()),
        Err(overflow)
    );
    // The time side too.
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep shift:+1"]);
    let c = ctx(tip_at(1_000_000, i64::MAX - 1), Verb::Create);
    assert_eq!(
        e.try_first_receivable_epoch(c.tip, c.lead),
        Err(Error::TipLeadOverflow {
            kind: "time",
            tip: i64::MAX - 1,
            lead: 2_592_000,
        })
    );
}

/// Review n3: the path-enumeration bound is a work limit of this release
/// (errata E26), and its refusal says so.
#[test]
fn m9_guard_too_many_paths_text() {
    assert_eq!(mr_codec::paths::MAX_PATHS, 4_096);
    assert_eq!(
        Error::TooManyPaths(4_096).to_string(),
        "the member has more than 4,096 spending paths; this release bounds path enumeration at \
         4,096 as a work limit, not a rule of the format (errata E26): write a k-of-n of single \
         keys as `multi(k, …)`, which is one spending path, not one per set of k keys"
    );
}

/// Review n1: the far-lock refusal dates the far path itself, found by its
/// template leaves, not the first path with the same keys.
#[test]
fn m9_guard_far_lock_date_by_path() {
    // thresh(2) of @0, @1 and a deadline: the key-only path and the deadline
    // path both need @0, @1. Shifting the deadline 5 epochs (5 · 52,560 =
    // 262,800 blocks ≥ 239,073) makes the deadline path far; its opening is
    // height 1,260,000 + 262,800 = 1,522,800, years after the tip, while
    // the key-only path opens at the tip.
    let t = "wsh(thresh(2,pk(@0),s:pk(@1),sln:after(1260000)))";
    let e = ev(t, hx(52_560), &["shift:+5"]);
    let c = ctx(tip(1_200_000), Verb::Create);
    let v = guard::far_lock_verdict(&e, 1, &c).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse, "{:?}", v.lines);
    // The band's two dates ("<early> and <late>") of a line.
    let date = |line: &str| -> String {
        let at = line.find("between ").unwrap() + "between ".len();
        let end = line[at..].find(" (block ").unwrap();
        line[at..at + end].to_owned()
    };
    let far_open = v
        .lines
        .iter()
        .find(|l| l.contains("1,522,800"))
        .unwrap_or_else(|| panic!("{:?}", v.lines));
    let far = v
        .lines
        .iter()
        .find(|l| l.contains("years later than at slot 0"))
        .unwrap();
    assert_eq!(date(far), date(far_open), "{:?}", v.lines);
    // 1,522,800 is 322,800 blocks after the tip (1,200,000, T0): the band
    // T0 + 322,800 · 570 and · 630 s.
    assert_eq!(date(far), "2029-09-13 and 2030-04-25", "{:?}", v.lines);
}

// ---- RA stage B: the region rule and the decision-function vectors ------------

use mr_codec::paths::{Piece, RATE_MAX, RATE_MIN};

/// An exact rational of the test's own, independent of `paths::Rat`.
#[derive(Debug, Clone, Copy)]
struct Qn {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Qn {
    fn new(n: i128, d: i128) -> Qn {
        assert!(d != 0);
        let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
        let g = gcd(n, d).max(1);
        Qn { n: n / g, d: d / g }
    }
    fn int(n: i128) -> Qn {
        Qn { n, d: 1 }
    }
    fn add(self, o: Qn) -> Qn {
        Qn::new(self.n * o.d + o.n * self.d, self.d * o.d)
    }
    fn scale(self, k: i128) -> Qn {
        Qn::new(self.n * k, self.d)
    }
    fn div(self, k: i128) -> Qn {
        Qn::new(self.n, self.d * k)
    }
    fn sign(self) -> i128 {
        self.n.signum()
    }
    fn eq(self, o: Qn) -> bool {
        self.n * o.d == o.n * self.d
    }
    fn lt(self, o: Qn) -> bool {
        self.n * o.d < o.n * self.d
    }
}

/// `a·t + b·ρ + c < 0` (strict) or `≤ 0`, the test's own constraint.
#[derive(Debug, Clone, Copy)]
struct Lin {
    a: i128,
    b: i128,
    c: i128,
    strict: bool,
}

impl Lin {
    fn at(&self, t: Qn, r: Qn) -> Qn {
        t.scale(self.a).add(r.scale(self.b)).add(Qn::int(self.c))
    }
    fn holds(&self, t: Qn, r: Qn) -> bool {
        let v = self.at(t, r).sign();
        if self.strict { v < 0 } else { v <= 0 }
    }
    fn closed_holds(&self, t: Qn, r: Qn) -> bool {
        self.at(t, r).sign() <= 0
    }
    /// The same constraint as a `paths::Cons` (`p + 0 < 0`).
    fn cons(&self) -> mr_codec::paths::Cons {
        let p = Piece {
            a: self.a,
            b: self.b,
            c: self.c,
        };
        let z = Piece { a: 0, b: 0, c: 0 };
        if self.strict {
            mr_codec::paths::lt(p, z, 0).unwrap()
        } else {
            mr_codec::paths::le(p, z, 0).unwrap()
        }
    }
}

/// `p + k < q` (or `≤`) as a [`Lin`].
fn lin(p: Piece, q: Piece, k: i128, strict: bool) -> Lin {
    Lin {
        a: p.a - q.a,
        b: p.b - q.b,
        c: p.c + k - q.c,
        strict,
    }
}

/// The least and greatest t of a non-empty region.
type Extent = Option<(Qn, Qn)>;

/// The spec's region rule, written independently of `paths::span`: the
/// closure's vertices (pairwise crossings of the constraint and box lines
/// that satisfy every constraint as closed) and their centroid; R is
/// non-empty iff one of those points satisfies every constraint, strict ones
/// strictly. Returns the closure's vertices and, when R is non-empty, the
/// extent of t over them.
fn region_rule(cons: &[Lin], lo: i128, hi: i128, rlo: i128, rhi: i128) -> (Vec<(Qn, Qn)>, Extent) {
    let mut all: Vec<Lin> = cons.to_vec();
    let b = |a, b, c| Lin {
        a,
        b,
        c,
        strict: false,
    };
    all.extend([b(-1, 0, lo), b(1, 0, -hi), b(0, -1, rlo), b(0, 1, -rhi)]);
    let mut verts: Vec<(Qn, Qn)> = Vec::new();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let (p, q) = (all[i], all[j]);
            let det = p.a * q.b - q.a * p.b;
            if det == 0 {
                continue;
            }
            let t = Qn::new(p.b * q.c - q.b * p.c, det);
            let r = Qn::new(q.a * p.c - p.a * q.c, det);
            if all.iter().all(|l| l.closed_holds(t, r))
                && !verts.iter().any(|v| v.0.eq(t) && v.1.eq(r))
            {
                verts.push((t, r));
            }
        }
    }
    if verts.is_empty() {
        return (verts, None);
    }
    let k = verts.len() as i128;
    let mut ct = Qn::int(0);
    let mut cr = Qn::int(0);
    for v in &verts {
        ct = ct.add(v.0);
        cr = cr.add(v.1);
    }
    let centroid = (ct.div(k), cr.div(k));
    let inside = verts
        .iter()
        .chain(std::iter::once(&centroid))
        .any(|&(t, r)| all.iter().all(|l| l.holds(t, r)));
    if !inside {
        return (verts, None);
    }
    let mut min = verts[0].0;
    let mut max = verts[0].0;
    for v in &verts {
        if v.0.lt(min) {
            min = v.0;
        }
        if max.lt(v.0) {
            max = v.0;
        }
    }
    (verts, Some((min, max)))
}

fn rat(r: mr_codec::paths::Rat) -> Qn {
    Qn::new(r.n, r.d)
}

/// `paths::span` and the test's region rule agree: emptiness and extent.
fn agree(cons: &[Lin], lo: i128, hi: i128) -> Option<(Qn, Qn)> {
    let mine = region_rule(cons, lo, hi, RATE_MIN, RATE_MAX).1;
    let theirs: Vec<mr_codec::paths::Cons> = cons.iter().map(Lin::cons).collect();
    let got = mr_codec::paths::span(&theirs, lo, hi).unwrap();
    match (mine, got) {
        (None, None) => {}
        (Some((a, b)), Some((x, y))) => {
            assert!(
                a.eq(rat(x)) && b.eq(rat(y)),
                "{cons:?} [{lo}, {hi}]: {mine:?} vs {got:?}"
            );
        }
        _ => panic!("{cons:?} [{lo}, {hi}]: region rule {mine:?}, span {got:?}"),
    }
    mine
}

/// The r36 regions of "Q before P" at the member: P = t + 1000ρ (and the
/// deposit), Q = max(T + `h`ρ, t + 600,064) (and the deposit), one region per
/// piece of P chosen as the larger (slot 0's order is P first for every t
/// and adds no constraint).
fn r36_regions(big_t: i128, h: i128) -> Vec<Vec<Lin>> {
    let pm = [
        Piece {
            a: 1,
            b: 1000,
            c: 0,
        },
        Piece::DEPOSIT,
    ];
    let qm = [
        Piece {
            a: 0,
            b: h,
            c: big_t,
        },
        Piece {
            a: 1,
            b: 0,
            c: 600_064,
        },
        Piece::DEPOSIT,
    ];
    pm.iter()
        .map(|pj| qm.iter().map(|qi| lin(*qi, *pj, 0, true)).collect())
        .collect()
}

/// Spec §6 "Region rule" (r36 I-1): a region is non-empty iff a vertex of
/// its closure or their centroid satisfies every constraint, strict ones
/// strictly; the build's `paths::span` (one strict line holding every vertex
/// means empty) is equivalent. Both deciders agree on the r36 and r37
/// regions and on random small regions full of ties.
#[test]
fn m9_guard_region_rule() {
    let big_t = i128::from(T0);
    // r36: Q before P iff ρ > 600.064 and t > T + 100ρ, over T … T + 63,000.
    // The closure's vertices (T + 63,000, 600.064), (T + 60,006.4, 600.064)
    // and (T + 63,000, 630) are each a tie; the centroid (T + 930,032/15,
    // 228,766/375) is in R.
    let regions = r36_regions(big_t, 1100);
    let (verts, got) = region_rule(&regions[0], big_t, big_t + 63_000, RATE_MIN, RATE_MAX);
    let want = [
        (Qn::int(big_t + 63_000), Qn::new(600_064, 1000)),
        (Qn::new(5 * big_t + 300_032, 5), Qn::new(600_064, 1000)),
        (Qn::int(big_t + 63_000), Qn::int(630)),
    ];
    assert_eq!(verts.len(), 3, "{verts:?}");
    for w in &want {
        assert!(verts.iter().any(|v| v.0.eq(w.0) && v.1.eq(w.1)), "{w:?}");
    }
    // Every vertex is a tie: testing the vertices alone would say empty.
    for v in &verts {
        assert!(!regions[0].iter().all(|l| l.holds(v.0, v.1)), "{v:?}");
    }
    let ct = Qn::new(15 * big_t + 930_032, 15);
    let cr = Qn::new(228_766, 375);
    assert!(regions[0].iter().all(|l| l.holds(ct, cr)));
    // Q before P at the centroid by 374,200/375 s: P − Q = t + 1000ρ −
    // max(T + 1100ρ, t + 600,064).
    let p = ct.add(cr.scale(1000));
    let q1 = Qn::int(big_t).add(cr.scale(1100));
    let q2 = ct.add(Qn::int(600_064));
    let q = if q1.lt(q2) { q2 } else { q1 };
    assert!(p.add(q.scale(-1)).eq(Qn::new(374_200, 375)));
    let (a, b) = got.expect("r36: R is non-empty");
    assert!(a.eq(Qn::new(5 * big_t + 300_032, 5)) && b.eq(Qn::int(big_t + 63_000)));
    // The other choice of P's piece (the deposit) is empty: t < t fails.
    assert!(
        region_rule(&regions[1], big_t, big_t + 63_000, RATE_MIN, RATE_MAX)
            .1
            .is_none()
    );
    for r in &regions {
        agree(r, big_t, big_t + 63_000);
    }
    // r37: t > T + 1360ρ and ρ > 600.064 over T … T + 897,600; vertices
    // (T + 816,087.04, 600.064), (T + 897,600, 600.064), (T + 897,600, 660),
    // all ties; the centroid (T + 65,282,176/75, 232,516/375) is in R.
    let regions = r36_regions(big_t, 2360);
    let (verts, got) = region_rule(&regions[0], big_t, big_t + 897_600, RATE_MIN, RATE_MAX);
    assert_eq!(verts.len(), 3, "{verts:?}");
    for v in &verts {
        assert!(!regions[0].iter().all(|l| l.holds(v.0, v.1)), "{v:?}");
    }
    assert!(
        regions[0]
            .iter()
            .all(|l| l.holds(Qn::new(75 * big_t + 65_282_176, 75), Qn::new(232_516, 375)))
    );
    let (a, _) = got.expect("r37: R is non-empty");
    assert!(a.eq(Qn::new(25 * big_t + 20_402_176, 25)));
    for r in &regions {
        agree(r, big_t, big_t + 897_600);
    }
    // Random small regions through lattice points, so that ties, segments
    // and single points are common (a fixed generator: reproducible).
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |m: i128| -> i128 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (m as u64)) as i128
    };
    let (mut nonempty, mut empty) = (0, 0);
    for _ in 0..20_000 {
        let lo = next(20);
        let hi = lo + next(3) * next(20);
        let n = 1 + next(4);
        let mut cons = Vec::new();
        for _ in 0..n {
            let (a, b) = (next(5) - 2, next(5) - 2);
            let (t0, r0) = (
                lo + next(hi - lo + 1),
                RATE_MIN + next(RATE_MAX - RATE_MIN + 1),
            );
            let c = -(a * t0 + b * r0) + [0, 0, 0, 1, -1][next(5) as usize];
            let strict = next(2) == 0;
            cons.push(Lin { a, b, c, strict });
            // Sometimes the opposite half-plane too: a segment.
            if next(4) == 0 {
                cons.push(Lin {
                    a: -a,
                    b: -b,
                    c: -c,
                    strict: next(3) == 0,
                });
            }
        }
        match agree(&cons, lo, hi) {
            Some(_) => nonempty += 1,
            None => empty += 1,
        }
    }
    assert!(nonempty > 1_000 && empty > 1_000, "{nonempty} / {empty}");
}

/// The r36 pieces as the spec gives them to the decision function (tip (h,
/// T)): slot 0's P = `older(900)` (t + 900ρ, at 600 s t + 540,000) and Q =
/// max(`after(h + 1100)`, `older(4195476)` = 1,172 units, 600,064 s); the
/// member's P `set-wait:1000`.
fn r36_pieces(big_t: i128) -> [Vec<Piece>; 4] {
    let q = vec![
        Piece {
            a: 0,
            b: 1100,
            c: big_t,
        },
        Piece {
            a: 1,
            b: 0,
            c: 600_064,
        },
        Piece::DEPOSIT,
    ];
    [
        vec![Piece { a: 1, b: 900, c: 0 }, Piece::DEPOSIT],
        q.clone(),
        vec![
            Piece {
                a: 1,
                b: 1000,
                c: 0,
            },
            Piece::DEPOSIT,
        ],
        q,
    ]
}

/// Spec §6 L5376 (V, r36 I-1): the decision function's r36 vector: every
/// closure vertex a tie, the centroid inverts; reorder refused; "deposit
/// before" the tip's time + 60,006 s.
#[test]
fn m9_guard_vec_r36_reorder_centroid() {
    let big_t = i128::from(T0);
    let [p0, q0, pm, qm] = r36_pieces(big_t);
    let (lo, hi) = (big_t, big_t + 63_000);
    let (a, b) = guard::q_before_p(&p0, &q0, &pm, &qm, lo, hi)
        .unwrap()
        .expect("the order inverts");
    // Deposits (T + 60,006.4, T + 63,000]: "deposit before" rounds down.
    assert!(rat(a).eq(Qn::new(5 * big_t + 300_032, 5)), "{a:?}");
    assert!(rat(b).eq(Qn::int(big_t + 63_000)), "{b:?}");
    assert_eq!(a.floor(), big_t + 60_006);
    // At t = T + 62,000 and ρ = 615: Q = T + 676,500 < P = T + 677,000.
    let t = big_t + 62_000;
    assert_eq!(
        mr_codec::paths::max_at(&pm, t, 615).unwrap(),
        big_t + 677_000
    );
    assert_eq!(
        mr_codec::paths::max_at(&qm, t, 615).unwrap(),
        big_t + 676_500
    );
    // Not at ρ = 540, 600 or 660: the member's pieces at each fixed rate.
    for rho in [540, 600, 660] {
        let fix =
            |v: &[Piece]| -> Vec<Piece> { v.iter().map(|p| p.at_rate(rho).unwrap()).collect() };
        assert_eq!(
            guard::q_before_p(&p0, &q0, &fix(&pm), &fix(&qm), lo, hi).unwrap(),
            None,
            "ρ = {rho}"
        );
    }
    // The committed vector.
    manifest_traces(
        "m9_guard_vec_r36_reorder_centroid",
        "m9_guard_vec_r36_reorder_centroid",
    );
    let j = committed("m9_guard_vec_r36_reorder_centroid");
    assert_eq!(
        j["deposits"],
        serde_json::json!([big_t as i64, (big_t + 63_000) as i64])
    );
    assert_eq!(j["inverts"], true);
    assert_eq!(
        j["holds"],
        serde_json::json!([
            [5 * big_t as i64 + 300_032, 5],
            [(big_t + 63_000) as i64, 1]
        ])
    );
    assert_eq!(j["deposit_before"], (big_t + 60_006) as i64);
    assert_eq!(
        j["at_rates"],
        serde_json::json!([
            {"rho": 540, "inverts": false},
            {"rho": 600, "inverts": false},
            {"rho": 660, "inverts": false}
        ])
    );
}

/// The time-axis open-test pieces of a member path and slot 0's whose
/// binding locks are the times T + `m` and T + `s` (after a deposit at T).
fn time_pair(big_t: i128, m: i128, s: i128) -> (Vec<Piece>, Vec<Piece>) {
    let at = |x| {
        vec![
            Piece {
                a: 0,
                b: 0,
                c: big_t + x,
            },
            Piece::DEPOSIT,
        ]
    };
    (at(m), at(s))
}

/// The open test's two clauses as the test's own constraints, at a deposit
/// `t` fixed: the member within (closed) and slot 0 not within (strict).
fn short_clause(m: &[Piece], s0: &Piece, t: i128) -> Vec<Lin> {
    let k = Piece {
        a: 1,
        b: 2016,
        c: 0,
    };
    let mut v: Vec<Lin> = m.iter().map(|mi| lin(*mi, k, 0, false)).collect();
    v.push(lin(k, *s0, 0, true));
    v.push(Lin {
        a: 1,
        b: 0,
        c: -t,
        strict: false,
    });
    v
}

/// Spec §6 L5418 (V, r35 N-5): a member time lock 1,150,000 s after the
/// deposit against slot 0's 1,250,000 s is open exactly for ρ in
/// [1,150,000/2016, 1,250,000/2016) ≈ [570.44, 620.04): open, though
/// neither 540 nor 660 finds it.
#[test]
fn m9_guard_vec_open_interior_rho() {
    let big_t = i128::from(T0);
    let (m, s) = time_pair(big_t, 1_150_000, 1_250_000);
    let d = guard::open_decision(&m, &s, Axis::Time, big_t, big_t).unwrap();
    assert!(d.open());
    let (a, b) = d.short.expect("short");
    assert!(rat(a).eq(Qn::int(big_t)) && rat(b).eq(Qn::int(big_t)));
    // Earlier by more than 2016ρ: 1,150,000 + 2016ρ < 1,250,000 needs ρ <
    // 49.6: never.
    assert_eq!(d.earlier, None);
    // Hand: at 540 the member is not within (1,150,000 > 1,088,640); at 660
    // slot 0 is within (1,250,000 ≤ 1,330,560).
    let thr = |rho: i128| guard::threshold_piece(Axis::Time).at(0, rho).unwrap();
    assert_eq!((thr(540), thr(660)), (1_088_640, 1_330_560));
    assert!(1_150_000 > thr(540));
    assert!(1_250_000 <= thr(660));
    // The test's own region rule over sub-ranges of ρ: none below 570, some
    // in [571, 620], none above 621.
    let c = short_clause(&m, &s[0], big_t);
    for (rlo, rhi, holds) in [(540, 570, false), (571, 620, true), (621, 660, false)] {
        assert_eq!(
            region_rule(&c, big_t, big_t, rlo, rhi).1.is_some(),
            holds,
            "ρ in [{rlo}, {rhi}]"
        );
    }
    manifest_traces(
        "m9_guard_vec_open_interior_rho",
        "m9_guard_vec_open_interior_rho",
    );
    let j = committed("m9_guard_vec_open_interior_rho");
    assert_eq!(j["axis"], "time");
    assert_eq!(j["open"], true);
    assert_eq!(
        j["short"],
        serde_json::json!([[big_t as i64, 1], [big_t as i64, 1]])
    );
    assert_eq!(j["earlier"], serde_json::Value::Null);
    assert_eq!(
        j["member"],
        serde_json::json!([[0, 0, big_t as i64 + 1_150_000], [1, 0, 0]])
    );
    assert_eq!(
        j["slot0"],
        serde_json::json!([[0, 0, big_t as i64 + 1_250_000], [1, 0, 0]])
    );
}

/// Spec §6 L5553 (V, r35 M-1): a slot-0 time deadline 1,200,000 s after the
/// tip moved to 1,250,000 s is not open: each clause holds at some ρ, never
/// both at one.
#[test]
fn m9_guard_vec_open_one_rho_not_open() {
    let big_t = i128::from(T0);
    let (m, s) = time_pair(big_t, 1_250_000, 1_200_000);
    let d = guard::open_decision(&m, &s, Axis::Time, big_t, big_t).unwrap();
    assert!(!d.open(), "{d:?}");
    // Each clause alone: the member within for ρ ≥ 620.04 (at 660), slot 0
    // not within for ρ < 595.24 (at 540).
    let c = short_clause(&m, &s[0], big_t);
    let (within, not_within) = (&c[..2], &c[2..]);
    let pin = Lin {
        a: 1,
        b: 0,
        c: -big_t,
        strict: false,
    };
    let mut w = within.to_vec();
    w.push(pin);
    assert!(
        region_rule(&w, big_t, big_t, RATE_MIN, RATE_MAX)
            .1
            .is_some()
    );
    assert!(
        region_rule(not_within, big_t, big_t, RATE_MIN, RATE_MAX)
            .1
            .is_some()
    );
    assert!(
        region_rule(&c, big_t, big_t, RATE_MIN, RATE_MAX)
            .1
            .is_none()
    );
    manifest_traces(
        "m9_guard_vec_open_one_rho_not_open",
        "m9_guard_vec_open_one_rho_not_open",
    );
    let j = committed("m9_guard_vec_open_one_rho_not_open");
    assert_eq!(j["open"], false);
    assert_eq!(j["short"], serde_json::Value::Null);
    assert_eq!(j["earlier"], serde_json::Value::Null);
    assert_eq!(
        j["slot0"],
        serde_json::json!([[0, 0, big_t as i64 + 1_200_000], [1, 0, 0]])
    );
}

/// Spec §6 L6529 (V, r36 N-1; E36, r50 I-1 at `90ce628`): the 2016 · ρ
/// block-cancel: `older(2100)` lengthened to `set-wait:2400` beside an
/// anchored `after(1700000000)`, tip time 1,787,000,000, with §5c's
/// heir-vector inputs (`--delta-seconds 87000000`, `--min-lead 0`): the
/// anchored `after()` sits at the tip at the first receivable epoch and does
/// not bind; a block wait over 2,016 blocks is within 2016 · ρ at no ρ, so
/// not open.
#[test]
fn m9_guard_vec_open_block_cancel() {
    let tpl_text = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older(2100)))))";
    let l0 = Lead {
        blocks: 0,
        seconds: 0,
    };
    // Δ = 87,000,000 s: D(0) = 1,700,000,000 is past, D(1) = 1,787,000,000
    // is the tip itself, so at lead 0 the first receivable epoch is 1.
    let e = ev(tpl_text, tx(87_000_000), &["keep set-wait:2400"]);
    let t = tip_at(1_000_000, 1_787_000_000);
    assert_eq!(e.try_first_receivable_epoch(t, l0).unwrap(), Some(1));
    assert!(guard::open_at_tip(&e, 1, 1, t).unwrap().is_empty());
    assert!(guard::open_over_range(&e, 1, 1, t, l0).unwrap().is_empty());
    // The decision function on the same pieces: the member max(1.787e9, t +
    // 2400ρ), slot 0 max(1.787e9, t + 2100ρ).
    let tt = 1_787_000_000;
    let m = [
        Piece {
            a: 0,
            b: 0,
            c: 1_787_000_000,
        },
        Piece {
            a: 1,
            b: 2400,
            c: 0,
        },
        Piece::DEPOSIT,
    ];
    let s = [
        Piece {
            a: 0,
            b: 0,
            c: 1_787_000_000,
        },
        Piece {
            a: 1,
            b: 2100,
            c: 0,
        },
        Piece::DEPOSIT,
    ];
    assert!(
        !guard::open_decision(&m, &s, Axis::Time, tt, tt)
            .unwrap()
            .open()
    );
    // A wait of 2,016 blocks is within at every ρ: set-wait:2016 is short.
    let e = ev(tpl_text, tx(87_000_000), &["keep set-wait:2016"]);
    let o = guard::open_at_tip(&e, 1, 1, t).unwrap();
    assert_eq!(o.len(), 1, "{o:?}");
    assert!(o[0].short && !o[0].earlier);
    manifest_traces(
        "m9_guard_vec_open_block_cancel",
        "m9_guard_vec_open_block_cancel",
    );
    let j = committed("m9_guard_vec_open_block_cancel");
    let case = &j["cases"][0];
    assert_eq!(case["template"], tpl_text);
    assert_eq!(case["row"], "keep set-wait:2400");
    assert_eq!(case["tip"]["time"], 1_787_000_000);
    assert_eq!(case["axis"]["delta_time"], 87_000_000);
    assert_eq!(
        case["lead"],
        serde_json::json!({ "blocks": 0, "seconds": 0 })
    );
    assert_eq!(case["epochs"][0]["epoch"], 1);
    assert_eq!(case["epochs"][0]["open_at_tip"], serde_json::json!([]));
    assert_eq!(case["epochs"][0]["open_over_range"], serde_json::json!([]));
    assert_eq!(case["create_verdict"]["outcome"], "pass");
}

// ---- RA stage B: the §6 readings (errata E26, now spec text) ---------------------

/// Spec §6 L5860 "*Paths.*": `thresh` paths per lock set with the union of
/// their keys; a `tr()` key path is lockless (none when unspendable); no path
/// opens before its deposit; an equal-lock path is never open; the reorder
/// test skips a pair only when both are unchanged; the 4,096-path work bound.
#[test]
fn m9_guard_readings_paths() {
    // thresh(2) of three keys and a lock: one key-only path and one with the
    // lock, each with the union {0, 1, 2} of its subsets' keys.
    let e = ev(
        "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(144)))",
        NONE,
        &[],
    );
    let p = e.member_paths(0, 0).unwrap();
    assert_eq!(p.len(), 2);
    assert!(p.iter().all(|x| x.keys == keys(&[0, 1, 2])));
    // A tr() key path: lockless, of the internal key; none under NUMS.
    let e = ev(
        "tr(@0,{pk(@1),and_v(v:pk(@2),after(1260000))})",
        hx(52_560),
        &[],
    );
    let kp: Vec<_> = e
        .member_paths(0, 0)
        .unwrap()
        .into_iter()
        .filter(|p| p.key_path)
        .collect();
    assert_eq!(kp.len(), 1);
    assert!(kp[0].is_lockless() && kp[0].keys == keys(&[0]));
    let e = ev(
        "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})",
        hx(52_560),
        &[],
    );
    assert!(e.member_paths(0, 0).unwrap().iter().all(|p| !p.key_path));
    // No path opens before its deposit: a lockless path's pieces are the
    // deposit alone, so it opens at t.
    let t = tip(900_000);
    let pc = mr_codec::paths::pieces(&[], Axis::Height, t);
    assert_eq!(pc, vec![Piece::DEPOSIT]);
    assert_eq!(mr_codec::paths::max_at(&pc, 900_000, 600).unwrap(), 900_000);
    // A lock of 10 blocks in the past-tip sense still opens no earlier than
    // the deposit: older(10) at t is t + 10.
    let e = ev("wsh(or_d(pk(@0),and_v(v:pk(@1),older(10))))", NONE, &[]);
    let heir = e
        .member_paths(0, 0)
        .unwrap()
        .into_iter()
        .find(|p| p.keys == keys(&[1]))
        .unwrap();
    let pc = mr_codec::paths::pieces(&heir.locks, Axis::Height, t);
    assert_eq!(mr_codec::paths::max_at(&pc, 900_000, 600).unwrap(), 900_010);
    // A member path whose locks equal slot 0's is never open: EXACT
    // `keep set-wait:1` leaves @0's path as it is, and only @1 is reported.
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    let o = guard::open_over_range(&e, 0, 1, tip(1_242_000), L30).unwrap();
    assert!(!o.is_empty() && o.iter().all(|x| x.keys == keys(&[1])));
    // The reorder test skips a pair only when both are unchanged: LONG_SLEEP
    // `keep keep shift:+1` changes only @2's path, and the pair (@2, @1) is
    // tested and inverts.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv.len(), 1);
    assert_eq!((&inv[0].first, &inv[0].second), (&keys(&[2]), &keys(&[1])));
    // The work bound, and its refusal says so.
    assert_eq!(mr_codec::paths::MAX_PATHS, 4_096);
    assert!(
        Error::TooManyPaths(4_096)
            .to_string()
            .contains("as a work limit, not a rule of the format")
    );
}

/// Spec §6 L5869 "*Ranges and bounds.*": the last hand-out tip; a time on
/// the height axis; deposit bounds as infimum and supremum, a rational bound
/// rounded down (infimum) and up (supremum); a lock at least `--min-lead`
/// after the tip passes, so under `--min-lead 0` a lock exactly at the tip
/// passes; one before the tip is "already past", one at the tip under a
/// positive lead "closer than --min-lead" (r50 I-1, r51 N-2, `90ce628`).
#[test]
fn m9_guard_readings_ranges_bounds() {
    // The last hand-out tip is the earliest absolute lock `open` did not set,
    // less the lead: LONG_SLEEP shift:+1 at e = 0 ends at slot 0's D − 4,320
    // = 1,255,680 (gap 4,320); NARROW `keep open keep keep` ignores the
    // opened after() and ends at slot 0's D − 4,320 too.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv[0].deposits.1, 1_255_680);
    // Under `--min-lead 0` a height lock's last hand-out tip is the block
    // before it, where the guardrail still passes (E90: at the lock it is
    // past): slot 0's D − 1 = 1,259,999.
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), Lead::from_days(0)).unwrap();
    assert_eq!(inv[0].deposits.1, 1_259_999);
    // A time lock keeps its tie (BIP 113): under `--min-lead 0` the last
    // hand-out tip is the lock's time itself (no second taken off, unlike a
    // height lock's block).
    let tm =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1800000000)))))";
    let e = ev(tm, tx(31_536_000), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(
        &e,
        0,
        1,
        tip_at(1_000, 1_800_000_000 - 600),
        Lead::from_days(0),
    )
    .unwrap();
    assert_eq!(inv[0].deposits.1, 1_800_000_000);
    let e = ev(NARROW, hx(16_384), &["keep open keep keep"]);
    let o = guard::open_over_range(&e, 1, 1, tip(1_242_000), L30).unwrap();
    assert_eq!(o[0].deposits, (1_242_000, 1_244_368));
    // A time on the height axis: the tip's height + ⌊(time − tip time) /
    // 600⌋: 1,000 + ⌊(T0 + 1,199) / 600 − T0 / 600⌋ = 1,001; 599 s before
    // the tip: 1,000 − 1 = 999 (floor).
    let lock = |value| mr_codec::paths::PathLock {
        node: 0,
        kind: LockKind::Time,
        value,
        unclamped: value,
        clamped: false,
        origin: LockOrigin::Template,
    };
    let t = tip_at(1_000, T0);
    assert_eq!(
        mr_codec::paths::lock_piece(&lock(T0 + 1_199), Axis::Height, t).c,
        1_001
    );
    assert_eq!(
        mr_codec::paths::lock_piece(&lock(T0 - 599), Axis::Height, t).c,
        999
    );
    // Infimum: "opens for t > 1,242,016" reports 1,242,016.
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    let o = guard::open_over_range(&e, 0, 1, tip(1_242_000), L30).unwrap();
    assert_eq!(o[0].deposits.0, 1_242_016);
    // A rational bound: r36's infimum T + 60,006.4 prints T + 60,006
    // (rounded down). A supremum: the member's P = a height at T + 1000ρ,
    // its Q = max(t + 1100ρ, t + 700,000): Q before P iff t < T − 100ρ and t
    // < T + 1000ρ − 700,000, which tops out where the lines cross, ρ =
    // 7,000/11, t = T − 700,000/11 = T − 63,636.36…: rounded up, T − 63,636.
    let big_t = i128::from(T0);
    let [p0, q0, pm, qm] = r36_pieces(big_t);
    let (a, _) = guard::q_before_p(&p0, &q0, &pm, &qm, big_t, big_t + 63_000)
        .unwrap()
        .unwrap();
    assert_eq!(a.floor(), big_t + 60_006);
    let pm = vec![
        Piece {
            a: 0,
            b: 1000,
            c: big_t,
        },
        Piece::DEPOSIT,
    ];
    let qm = vec![
        Piece {
            a: 1,
            b: 1100,
            c: 0,
        },
        Piece {
            a: 1,
            b: 0,
            c: 700_000,
        },
        Piece::DEPOSIT,
    ];
    let p0 = vec![Piece::DEPOSIT];
    let q0 = vec![Piece { a: 1, b: 0, c: 1 }];
    let (_, b) = guard::q_before_p(&p0, &q0, &pm, &qm, big_t - 100_000, big_t)
        .unwrap()
        .unwrap();
    assert!(rat(b).eq(Qn::new(11 * big_t - 700_000, 11)), "{b:?}");
    assert_eq!(b.ceil(), big_t - 63_636);
    // A lock exactly --min-lead after the tip passes; one at the tip passes
    // under --min-lead 0 and is closer than a positive lead; one before the
    // tip is already past.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let l0 = Lead {
        blocks: 0,
        seconds: 0,
    };
    assert_eq!(
        guard::deadline_verdict(&e, 0, 0, tip(1_255_680), L30, false)
            .unwrap()
            .outcome,
        Outcome::Pass
    );
    // A height lock at the tip is past under every lead (E90).
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_000), l0, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse, "{:?}", v.lines);
    assert_eq!(
        v.lines,
        ["deadline: height 1,260,000 (reached): already past"]
    );
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_000), L30, false).unwrap();
    assert!(v.lines[0].ends_with("): already past"), "{:?}", v.lines);
    let v = guard::deadline_verdict(&e, 0, 0, tip(1_260_001), l0, false).unwrap();
    assert!(v.lines[0].ends_with("): already past"), "{:?}", v.lines);
}

/// Spec §6 L5879 "*Prints.*": the open print's reason and date; reorder gaps
/// from slot 0's D_k(e); a removal names the union of the removed keys; an
/// inversion only for later deposits warns "deposit before <date>".
#[test]
fn m9_guard_readings_prints() {
    // The open print: reason and the first open deposit's date (OWNER_HEIR
    // `keep open` at tip (1,200,000, T0): at the tip, 2023-11-14).
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    let v = guard::open_verdict(
        &e,
        1,
        &ctx(tip_at(1_200_000, T0), Verb::Create),
        OwnMark::Unmarked,
    )
    .unwrap();
    assert_eq!(
        v.lines[1],
        "the @1 path opens within the short-delay threshold of the deposit, ≈ 2023-11-14: epoch 0"
    );
    // "Earlier than at slot 0" names the other reason (EXACT, set-wait:1).
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    let v = guard::open_verdict(&e, 1, &ctx(tip(1_242_000), Verb::Create), MARKED).unwrap();
    assert!(
        v.lines[1].starts_with("the @1 path opens earlier than at slot 0"),
        "{:?}",
        v.lines
    );
    // Reorder gaps from slot 0's D(e) = 1,260,000: 4,320 … 10,000.
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv[0].gaps, Some((4_320, 10_000)));
    // A card with no deadline prints none.
    let e = ev(
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(100)),and_v(v:pk(@2),older(200)))))",
        NONE,
        &["keep keep set-wait:50"],
    );
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert_eq!(inv.len(), 1, "{inv:?}");
    assert_eq!(inv[0].gaps, None);
    // A removal names the removed paths' keys (LONG_SLEEP `off keep keep`).
    let e = ev(LONG_SLEEP, hx(52_560), &["off keep keep"]);
    let inv = guard::reorder_at(&e, 0, 1, tip(900_000), L30).unwrap();
    assert!(inv.iter().all(|i| i.removal && i.second == keys(&[0])));
    // Only for later deposits: refused, "after 2029-11-10", and under
    // `--reorder-slot` "deposit before block 1,250,000 (estimated between
    // 2030-03-11 and 2030-11-10) or the order inverts" (m9_guard_reorder:
    // 1,250,000 is 350,000 blocks after the tip, T0 + 189,000,000 at 9
    // minutes; spec PR 32, the refusal at hand-out; the band, W-14 stage 2).
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let h = guard::reorder_handout(&e, 0, 1, tip(900_000), L30, false).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse);
    assert_eq!(
        h.refusal_only,
        vec![
            "the order of paths inverts for a deposit after 2029-11-10: give `--reorder-slot` \
             to hand it out"
                .to_owned()
        ]
    );
    assert_eq!(
        h.apply(true).unwrap().last().unwrap(),
        "deposit before block 1,250,000 (estimated between 2030-03-11 and 2030-11-10) or the \
         order inverts"
    );
}

/// Spec §6 L5888 "*Lock-up window.*": the earliest path at 600 s at the tip;
/// the smallest safe gap its wait at 660 s plus `--min-lead`, whole days
/// rounded up, printed on every lock-up row.
#[test]
fn m9_guard_readings_lockup_window() {
    // OWNER_HEIR add-wait:4320 on the owner: the owner opens first; 4,320 ·
    // 660 + 2,592,000 = 5,443,200 s = 63 days exactly.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:4320 keep"]);
    let w = guard::lockup_window(&e, 0, 1, tip(1_251_500), L30).unwrap();
    assert_eq!(w[0].earliest, keys(&[0]));
    assert_eq!(
        guard::safe_gap_days(&e, 0, 1, tip(1_200_000), L30).unwrap(),
        63
    );
    // 1,000 blocks: 660,000 + 2,592,000 = 3,252,000 s = 37.64 days → 38
    // (rounded up).
    let e1 = ev(OWNER_HEIR, hx(52_560), &["add-wait:1000 keep"]);
    assert_eq!(
        guard::safe_gap_days(&e1, 0, 1, tip(1_200_000), L30).unwrap(),
        38
    );
    // Printed on a lock-up row that passes too (tip 1,200,000: 55,680 blocks
    // of window).
    let v = guard::lockup_window_verdict(&e, 1, &ctx(tip(1_200_000), Verb::Create)).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    assert!(
        v.lines
            .contains(&"deposit at least 63 days before the deadline".to_owned()),
        "{:?}",
        v.lines
    );
}

/// Spec §6 L5891 "*Far lock.*": a deadline lock at t*, any other at the tip;
/// years to one decimal at 58,440 blocks, rounded half up.
#[test]
fn m9_guard_readings_far_lock() {
    // t*: to-deadline:0 on the anchored older(1000) heir at e = 1, tip
    // 1,000,000: t* = D(0) − L = 995,680, delay 55,880 (m9_guard_far_lock_tstar).
    let anchored = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(1_000_000),
        ..NONE
    };
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))",
        anchored,
        &["keep to-deadline:0"],
    );
    let f = guard::far_delays(&e, 1, 1, tip(1_000_000), L30, false).unwrap();
    assert_eq!(f[0].delay, 55_880);
    // A shift at the tip: j · Δ. Half up: 3 · 86,686 = 260,058 blocks =
    // 4.45 years exactly → 4.5; 3 · 86,685 = 260,055 → 4.4499… → 4.4.
    for (d, years) in [(86_686, "4.5"), (86_685, "4.4")] {
        let e = ev(OWNER_HEIR, hx(d), &["keep shift:+3"]);
        let v = guard::far_lock_verdict(&e, 1, &ctx(tip(900_000), Verb::Create)).unwrap();
        assert_eq!(v.outcome, Outcome::Refuse, "Δ = {d}");
        assert!(
            v.lines
                .iter()
                .any(|l| l.contains(&format!("opens {years} years later than at slot 0"))),
            "Δ = {d}: {:?}",
            v.lines
        );
    }
    assert_eq!(guard::BLOCKS_PER_YEAR, 58_440);
}

/// Spec §6 L5904 "*Set end.*": each row at slot 0's D_k(E_s), equality
/// passing; a time row only when it ends before the time function; the
/// warning covers every slot, heights dated only with a reference tip.
#[test]
fn m9_guard_readings_set_end() {
    // shift:+9483: E_1 = 5, D(5) = 1,522,800. The tip + 584,400 equal to it
    // (tip 938,400) passes; one block later is refused.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+9483"]);
    assert_eq!(
        guard::set_end_verdict(&e, tip(938_400), 10).outcome,
        Outcome::Pass
    );
    assert_eq!(
        guard::set_end_verdict(&e, tip(938_401), 10).outcome,
        Outcome::Refuse
    );
    // A time row ending before the time function: after(1800000000), Δ =
    // 31,536,000: E_0 = 11, the row `keep shift:+1` ends at 10 (D(10) =
    // 2,115,360,000). At tip time 1,799,784,000 the tip + 315,576,000 equals
    // it: passes; one second later only the row is refused (the function
    // ends at D(11) = 2,146,896,000, beyond).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep shift:+1"]);
    assert_eq!(
        guard::set_end_verdict(&e, tip_at(1_000_000, 1_799_784_000), 10).outcome,
        Outcome::Pass
    );
    let v = guard::set_end_verdict(&e, tip_at(1_000_000, 1_799_784_001), 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.lines.len(), 1, "{:?}", v.lines);
    assert!(v.lines[0].starts_with("slot 1 ends at epoch 10 (time 2,115,360,000"));
    // The warning covers slot 0 too, and dates heights only with a tip.
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let v = guard::set_end_warning(&e, None);
    assert_eq!(
        v.lines[0],
        "slot 0 ends at epoch 9,488 (height 499,949,280)"
    );
    let v = guard::set_end_warning(&e, Some(tip(900_000)));
    assert_eq!(
        v.lines[0],
        "slot 0 ends at epoch 9,488 (height 499,949,280, estimated after the year 9999)"
    );
}

/// Spec §6 *Set end*: slot 0 is checked like a row, equality passing.
#[test]
fn e176_slot0_set_end_boundary() {
    // Δ = 499,500,000: epoch 1 would put the second lock past the last
    // height, so slot 0 ends at epoch 0, D(0) = 1,000,000. The tip + 584,400
    // equal to it (tip 415,600) passes; one block later is refused.
    let t =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1000000)),and_v(v:pkh(@2),after(1100000)))))";
    let e = ev(t, hx(499_500_000), &[]);
    assert_eq!(e.last_valid_epoch(0), Some(0));
    assert_eq!(
        guard::set_end_verdict(&e, tip(415_600), 10).outcome,
        Outcome::Pass
    );
    let v = guard::set_end_verdict(&e, tip(415_601), 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(v.flag(), Some("--accept-set-end"));
    assert!(v.lines[0].starts_with("slot 0 ends at epoch 0 (height 1,000,000,"));
    assert!(v.on_override[0].ends_with(": funds at this slot then leave by a new set, §7a"));
}

/// Spec §6 L5908 "*Other checks.*": the anchor range per header kind; the
/// unlocked-path warning skips a key path; the consent-bit warning's scope;
/// the member row check's order; the duplicate-row test.
#[test]
fn m9_guard_readings_other_checks() {
    // The anchor range: a template after() is no header anchor.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    assert_eq!(
        guard::anchor_range_verdict(&e, tip(2_000_000), 10).outcome,
        Outcome::Pass
    );
    // The unlocked-path warning names the leaf a row locks, never the
    // internal key's path.
    let e = ev(
        "tr(@0,{pk(@1),and_v(v:pk(@2),after(1260000))})",
        hx(52_560),
        &["add-wait:4320 keep"],
    );
    let v = guard::unlocked_path_warning(&e).unwrap();
    assert!(
        !v.lines.iter().any(|l| l.contains("the @0 path")),
        "{:?}",
        v.lines
    );
    // The consent bit over more than 100,000 epochs: not checked, and it
    // says so (Δ = 4,000: (499,999,999 − 1,260,000) / 4,000 > 124,000).
    assert_eq!(guard::MAX_GUARD_EPOCHS, 100_000);
    let e = ev(OWNER_HEIR, hx(4_000), &["keep shift:+1"]);
    let v = guard::unneeded_consent_warning(&e, &[CONSENTED]).unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
    assert!(v.lines[0].contains(": not checked,"), "{:?}", v.lines);
    // With no tip it tests from deposit 0 with no upper end: EXACT's
    // set-wait:1 opens only near the deadline, and is found.
    let e = ev(EXACT, hx(16_384), &["keep set-wait:1"]);
    assert_eq!(
        guard::unneeded_consent_warning(&e, &[CONSENTED])
            .unwrap()
            .outcome,
        Outcome::Pass
    );
    // The row check's order: no spending path before anything else.
    let t = "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})";
    assert_eq!(
        writer_table(&walk(t), hx(52_560), rows(&["off off"])),
        Err(Error::NoSpendingPath { slot: 1 })
    );
    // A mix before the type and sanity checks.
    let mix = "wsh(and_v(v:or_d(pk(@0),pk(@1)),or_d(pk(@2),and_v(v:pk(@3),after(1800000000)))))";
    let axis = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(900_000),
        delta_time: Some(31_536_000),
        anchor_time: None,
    };
    assert_eq!(
        writer_table(
            &walk(mix),
            axis,
            rows(&["add-deadline-height:0 keep keep keep"])
        ),
        Err(Error::RowCreatesMix { slot: 1, epoch: 0 })
    );
    // Duplicates: equal scripts at every epoch.
    assert_eq!(
        writer_table(
            &walk(OWNER_HEIR),
            hx(52_560),
            rows(&["keep shift:+1", "keep shift:+1"])
        ),
        Err(Error::DuplicateRow {
            slot: 2,
            same_as: 1
        })
    );
}

// ---- RB re-anchor to spec e69c7f1 (plan §3 RB stage C) ---------------------

/// Spec §6 L6054 (r43 M-4, r44 N-5): "within" and "under" are one test, at
/// most the threshold, in every one-sided test, each converting at 660 s
/// for the path and the threshold alike.
#[test]
fn m9_guard_within_under_one_test() {
    use mr_codec::paths::within_threshold;
    // The threshold: 2,016 blocks, or 2,016 · 660 = 1,330,560 s.
    assert_eq!(guard::SHORT_DELAY_BLOCKS, 2_016);
    assert!(within_threshold(Some(1_330_560), Rate::Slow));
    assert!(!within_threshold(Some(1_330_561), Rate::Slow));
    // "Under": the template older() warning at the tie.
    let w = |t: &str| guard::template_short_older_warning(&ev(t, NONE, &[])).outcome;
    assert_eq!(
        w("wsh(or_d(pk(@0),and_v(v:pk(@1),older(2016))))"),
        Outcome::Warn
    );
    // "Within": a path opening exactly at the threshold, height axis and
    // time axis (older(2016) at 660 s is 1,330,560 s; 2,598 units of 512 s
    // are 1,330,176 s, within; 2,599 are 1,330,688 s, not).
    let t = tip(1_250_000);
    let at = |text: &str| {
        let e = ev(text, NONE, &[]);
        let p = e
            .member_paths(0, 0)
            .unwrap()
            .into_iter()
            .find(|p| p.keys == keys(&[1]))
            .unwrap();
        mr_codec::hot::opens_soon(&p, t, mr_codec::hot::Tie::Closed).is_some()
    };
    assert!(at("wsh(or_d(pk(@0),and_v(v:pk(@1),older(2016))))"));
    assert!(!at("wsh(or_d(pk(@0),and_v(v:pk(@1),older(2017))))"));
    assert!(at("wsh(or_d(pk(@0),and_v(v:pk(@1),older(4196902))))"));
    assert!(!at("wsh(or_d(pk(@0),and_v(v:pk(@1),older(4196903))))"));
    // The counting reading at 660 s gives the same answers.
    let v = |text: &str| {
        ev(text, NONE, &[])
            .member_count(0, 0, Rate::Slow, t)
            .unwrap()
            .value(&keys(&[1]))
    };
    assert!(within_threshold(
        v("wsh(or_d(pk(@0),and_v(v:pk(@1),older(2016))))"),
        Rate::Slow
    ));
    assert!(!within_threshold(
        v("wsh(or_d(pk(@0),and_v(v:pk(@1),older(2017))))"),
        Rate::Slow
    ));
}

/// Spec §6 L6070 (r43 M-4): the template `older()` warning fires at
/// `older(2016)` and `older(2015)`, not at `older(2017)`.
#[test]
fn m9_guard_vec_template_older_tie() {
    manifest_traces(
        "m9_guard_vec_template_older_tie",
        "m9_guard_vec_template_older_tie",
    );
    let j = committed("m9_guard_vec_template_older_tie");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for (c, (v, warn)) in cases
        .iter()
        .zip([(2015, true), (2016, true), (2017, false)])
    {
        assert_eq!(
            c["template"],
            format!("wsh(or_d(pk(@0),and_v(v:pk(@1),older({v}))))")
        );
        assert_eq!(c["outcome"], if warn { "warn" } else { "pass" }, "{v}");
        let lines = c["lines"].as_array().unwrap();
        assert_eq!(lines.len(), usize::from(warn), "{v}");
        if warn {
            assert_eq!(
                lines[0],
                format!(
                    "the template's older({v}) is under the short-delay threshold (2,016 \
                     blocks): slot 0 carries it as written"
                )
            );
        }
    }
}

/// Spec §6 L6797 (E33 folded) — RB confirm: the "after N days" family
/// counts a block at 540 s and rounds down; under one day "N hours", under
/// one hour "less than 1 hour"; never "0 days" or "0 hours"; "1 day" and
/// "1 hour" singular.
#[test]
fn m9_guard_readings_after_n_days_family() {
    use mr_codec::hot::{Tie, days_text, opens_soon};
    assert_eq!(days_text(172_800), "2 days");
    assert_eq!(days_text(172_799), "1 day");
    assert_eq!(days_text(86_400), "1 day");
    assert_eq!(days_text(86_399), "23 hours");
    assert_eq!(days_text(7_200), "2 hours");
    assert_eq!(days_text(3_600), "1 hour");
    assert_eq!(days_text(3_599), "less than 1 hour");
    assert_eq!(days_text(0), "less than 1 hour");
    // older(144) at 540 s: 77,760 s, 21.6 hours: "after 144 blocks (21 to 27 hours)";
    // older(2016): 1,088,640 s, 12.6 days: "after 2,016 blocks (12 to 16 days)".
    let t = tip(1_250_000);
    let when = |v: u32| {
        let e = ev(
            &format!("wsh(or_d(pk(@0),and_v(v:pk(@1),older({v}))))"),
            NONE,
            &[],
        );
        let p = e
            .member_paths(0, 0)
            .unwrap()
            .into_iter()
            .find(|p| p.keys == keys(&[1]))
            .unwrap();
        opens_soon(&p, t, Tie::Closed).unwrap().1
    };
    assert_eq!(when(144), "after 144 blocks (21 to 27 hours)");
    assert_eq!(when(2016), "after 2,016 blocks (12 to 16 days)");
    assert_eq!(when(6), "after 6 blocks (54 to 66 minutes)");
}

/// A printed text's bare runs of four or more digits, after the spec's
/// exceptions are taken out (§6 *Thousands separators*): script, descriptor
/// and template text (a fragment `name(…)`), command lines and flag values
/// (a backticked span, `--flag value`, a row operation `op:arg`), indexes
/// (word, child, address; epochs, slots, seats and the like) and labels
/// (`C#…`), dates, origin paths, and hex identifiers named as such
/// (fingerprints, ties, set-id prefixes, chunk-set ids), which may be all
/// digits.
fn bare_runs(text: &str) -> Vec<String> {
    // Script fragments, innermost first: an identifier and its parentheses.
    let mut t: Vec<char> = text.chars().collect();
    while let Some(close) = t.iter().position(|&c| c == ')') {
        let Some(open) = t[..close].iter().rposition(|&c| c == '(') else {
            t[close] = ' ';
            continue;
        };
        let mut start = open;
        while start > 0 && (t[start - 1].is_ascii_alphanumeric() || "_:".contains(t[start - 1])) {
            start -= 1;
        }
        if start == open {
            // Prose parentheses: keep their content, drop the marks.
            t[open] = ' ';
            t[close] = ' ';
        } else {
            t.splice(start..=close, [' ']);
        }
    }
    // A date past four digits is "after the year 9999", no run of digits.
    let t: Vec<char> = t
        .iter()
        .collect::<String>()
        .replace("after the year 9999", " ")
        .chars()
        .collect();
    // Backticked spans.
    let mut u = String::new();
    let mut in_tick = false;
    for c in t {
        if c == '`' {
            in_tick = !in_tick;
            u.push(' ');
        } else if !in_tick {
            u.push(c);
        }
    }
    const INDEX_WORDS: &[&str] = &[
        "index", "indexes", "child", "children", "word", "words", "address", "epoch", "epochs",
        "seat", "seats", "slot", "slots", "plate", "entry", "string", "chunk", "round", "unit",
        "units", "position",
    ];
    // A hex identifier: after one of these words, or "chunk set",
    // "set id".
    const HEX_WORDS: &[&str] = &["fingerprint", "names", "make", "with", "prefix", "declares"];
    let toks: Vec<&str> = u.split_whitespace().collect();
    let word = |i: usize| {
        toks[i]
            .trim_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_ascii_lowercase()
    };
    let mut out = Vec::new();
    let mut skip = false;
    for (i, tok) in toks.iter().enumerate() {
        if skip {
            skip = false;
            continue;
        }
        if tok.starts_with("--") {
            skip = !tok.contains('=');
            continue;
        }
        let prev = if i > 0 { word(i - 1) } else { String::new() };
        let prev2 = if i > 1 { word(i - 2) } else { String::new() };
        let hex = tok
            .trim_matches(|c: char| !c.is_ascii_alphanumeric())
            .bytes()
            .all(|x| x.is_ascii_hexdigit());
        let hex_named = HEX_WORDS.contains(&prev.as_str())
            || matches!(
                (prev2.as_str(), prev.as_str()),
                ("chunk", "set") | ("set", "id")
            )
            // The purpose number is an identifier, never a quantity (spec
            // PR 35: "purpose number <v>: this version's cards carry
            // 270028").
            || matches!(
                (prev2.as_str(), prev.as_str()),
                ("cards", "carry") | ("purpose", "number")
            );
        // The second set id of "… but the card they reassemble to has <id>",
        // known by that place: 5 hex digits after those three words.
        let set_id_by_place = i > 2
            && (word(i - 3).as_str(), prev2.as_str(), prev.as_str()) == ("reassemble", "to", "has")
            && tok.trim_matches(|c: char| !c.is_ascii_alphanumeric()).len() == 5;
        if INDEX_WORDS.contains(&prev.as_str()) || (hex && (hex_named || set_id_by_place)) {
            continue;
        }
        let b = tok.as_bytes();
        // A row operation `op:arg`, a date, a path, a label.
        if let Some(c) = tok.find(':') {
            if c > 0
                && b[..c].iter().all(|x| x.is_ascii_lowercase() || *x == b'-')
                && tok[c + 1..]
                    .trim_start_matches(['+', '-'])
                    .starts_with(|x: char| x.is_ascii_digit())
            {
                continue;
            }
        }
        // A date, its year four digits or more (a height near the range's
        // end is dated past 9999 at 9 minutes a block).
        let year = b.iter().take_while(|x| x.is_ascii_digit()).count();
        if year >= 4
            && tok.len() >= year + 6
            && b[year..year + 6].iter().enumerate().all(|(k, x)| {
                if k == 0 || k == 3 {
                    *x == b'-'
                } else {
                    x.is_ascii_digit()
                }
            })
        {
            continue;
        }
        if tok.starts_with("m/") || tok.contains('#') {
            continue;
        }
        let mut k = 0;
        while k < b.len() {
            if !b[k].is_ascii_digit() {
                k += 1;
                continue;
            }
            let start = k;
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            let before_ok = start == 0
                || !(b[start - 1].is_ascii_alphanumeric() || b",._@'/#^".contains(&b[start - 1]));
            let after_ok = k == b.len() || !(b[k].is_ascii_alphanumeric() || b",_".contains(&b[k]));
            if k - start >= 4 && before_ok && after_ok {
                out.push(tok[start..k].to_owned());
            }
        }
    }
    out
}

/// Spec §6 L6813 (r43 M-2, r44 M-6, r45 N-4): every printed message of
/// `mr-codec` groups heights, block counts, amounts and Unix times printed
/// as numbers with comma separators (`tip::fmt_int`), never
/// locale-dependent; script, descriptor and template text, command lines and
/// flag values never carry them, nor do word, child or address indexes and
/// labels. The audit renders the committed M3-M10a corpora's printed texts
/// and refuses a bare run of four or more digits outside those exceptions.
#[test]
fn m9_guard_readings_thousands_separators() {
    use mr_codec::tip::fmt_int;
    // The grouping: fixed commas, never locale-dependent.
    assert_eq!(fmt_int(1_250_000), "1,250,000");
    assert_eq!(fmt_int(999), "999");
    assert_eq!(fmt_int(1_000), "1,000");
    assert_eq!(fmt_int(-65_535), "-65,535");
    assert_eq!(fmt_int(1_787_000_000), "1,787,000,000");
    // The exceptions are exceptions.
    assert!(bare_runs("after(1260000) and `--height 1250000`").is_empty());
    assert!(bare_runs("after(<out of range: height 500042560>)").is_empty());
    assert!(bare_runs("indexes 1024–1151, child 24/0").is_empty());
    assert_eq!(bare_runs("tip 1250000"), vec!["1250000".to_owned()]);
    assert_eq!(bare_runs("opens for t > 1787000000"), vec!["1787000000"]);
    assert!(bare_runs("(height 499,949,280, ≈ 10557-06-02)").is_empty());
    assert_eq!(bare_runs("time 1800000000-"), vec!["1800000000"]);
    // A chunk set id of digits only is one by its place in the text, not by
    // its value: the same digits anywhere else are a bare number.
    assert!(
        bare_runs("the chunks carry chunk set id 34478, but the card they reassemble to has 34478: these chunks are not one card").is_empty()
    );
    assert_eq!(bare_runs("tip 34478"), vec!["34478"]);
    assert_eq!(bare_runs("the card has 34478 blocks"), vec!["34478"]);
    assert_eq!(
        bare_runs("they reassemble to has 344780 blocks"),
        vec!["344780"]
    );
    // Day and bit counts group too (RB whole-diff r2 m-1, n-2): the lock-up
    // gap line, `fmt_duration`'s day count and `PayloadDecode`'s bit and byte
    // counts.
    assert_eq!(guard::fmt_duration(86_400_000), "≈ 1,000.0 days");
    // The lock-up gap: the owner's wait 4,320 blocks at 660 s = 2,851,200 s
    // plus a 1,000-day lead (86,400,000 s) = 89,251,200 s = 1,033 days.
    let e = ev(OWNER_HEIR, hx(52_560), &["add-wait:4320 keep"]);
    let lead = Lead {
        blocks: 144_000,
        seconds: 86_400_000,
    };
    let c = guard::Ctx {
        tip: tip(1_200_000),
        lead,
        verb: Verb::Create,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    };
    let v = guard::lockup_window_verdict(&e, 1, &c).unwrap();
    assert_eq!(
        v.lines.last().unwrap(),
        "deposit at least 1,033 days before the deadline"
    );
    // The --small-delta scan time: OWNER_HEIR at Δ = 1 block has about
    // 498,740,000 epochs of one slot, ≈ 0.35 s each: over 1,000 days.
    let e = ev(OWNER_HEIR, hx(1), &[]);
    let v = guard::min_delta_verdict(&e, tip(900_000), 10);
    assert_eq!(v.on_override.len(), 1);
    assert!(v.on_override[0].ends_with(" days"), "{:?}", v.on_override);
    assert!(
        bare_runs(&v.on_override[0]).is_empty(),
        "{:?}",
        v.on_override
    );
    let scan = v.on_override.clone();
    // PayloadDecode over 999 bits.
    let err = mr_codec::card::BitRun::new(&[0u8; 125], 1_001).unwrap_err();
    assert_eq!(
        err.to_string(),
        Error::PayloadDecode("a run of 1,001 bits in 125 bytes".to_owned()).to_string()
    );
    let err = mr_codec::card::BitRun::new(&[0u8; 1_000], 8_001).unwrap_err();
    assert!(bare_runs(&err.to_string()).is_empty(), "{err}");
    // The fixtures are in the corpus, so the audit below reads them.
    manifest_traces(
        "m9_guard_vec_separator_fixtures",
        "m9_guard_readings_thousands_separators",
    );
    let j = committed("m9_guard_vec_separator_fixtures");
    assert_eq!(
        j["lockup_window"]["lines"]
            .as_array()
            .unwrap()
            .last()
            .unwrap(),
        "deposit at least 1,033 days before the deadline"
    );
    assert_eq!(j["min_delta"]["on_override"], serde_json::json!(scan));
    assert!(
        j["payload_decode"]["refusal"]
            .as_str()
            .unwrap()
            .contains("a run of 8,001 bits in 1,000 bytes")
    );
    // Printed texts: refusals, warnings, lines, notes, reports, override
    // prints and the seating outputs. Each key carries the number of strings
    // it holds in the corpus as a floor (RB review M-1): renaming a key, or
    // dropping its vectors, fails here instead of emptying the audit.
    const FLOORS: &[(&str, usize)] = &[
        ("refusal", 361),
        ("warnings", 25),
        ("warning", 2),
        ("lines", 44),
        ("line", 1),
        ("notes", 847),
        ("report", 6),
        ("prints", 181),
        ("row_check", 124),
        ("on_override", 6),
        ("confirmations", 9),
        ("set_aside", 1),
        ("not_in_member", 1),
        ("registration", 1),
        ("map", 9),
    ];
    let printed: Vec<&str> = FLOORS.iter().map(|(k, _)| *k).collect();
    let mut per_key: std::collections::BTreeMap<String, usize> = Default::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let family = |n: &str| {
        n.ends_with(".json")
            && ["m3_", "m4_", "m5_", "m6_", "m7_", "m8_", "m9_", "m10a_"]
                .iter()
                .any(|p| n.starts_with(p))
    };
    fn walk(v: &serde_json::Value, key: &str, out: &mut Vec<(String, String)>, printed: &[&str]) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, x) in m {
                    walk(x, k, out, printed);
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, key, out, printed)),
            serde_json::Value::String(s) if printed.contains(&key) => {
                out.push((key.to_owned(), s.clone()))
            }
            _ => {}
        }
    }
    let mut files = 0;
    let mut texts = 0;
    let mut bad = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !family(&name) {
            continue;
        }
        files += 1;
        let j: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(&name)).unwrap()).unwrap();
        let mut out = Vec::new();
        walk(&j, "", &mut out, &printed);
        for (key, text) in out {
            texts += 1;
            *per_key.entry(key).or_default() += 1;
            let runs = bare_runs(&text);
            if runs.is_empty() {
                continue;
            }
            bad.push(format!("{name}: {runs:?} in {text:?}"));
        }
    }
    assert!(files >= 401, "{files} files");
    for (key, floor) in FLOORS {
        let got = per_key.get(*key).copied().unwrap_or(0);
        assert!(got >= *floor, "key {key}: {got} texts, floor {floor}");
    }
    assert!(texts >= 1_618, "{texts} texts");
    assert!(
        bad.is_empty(),
        "{} bare runs:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// One instance of every [`Error`] variant, for the separator audit (RB
/// review I-1). A quantity (a height, a Unix time, a block, byte, symbol,
/// path, seat or epoch count, a weight) takes a large value, so a bare
/// print shows as a run of four or more digits; an index, a position, a
/// label or a flag value keeps a small one, being bare by the rule.
fn every_error() -> Vec<Error> {
    const Q: usize = 1_234_567;
    let s = |t: &str| t.to_owned();
    vec![
        Error::TlvHandoutNetworkNotGiven { seats: vec![0, 1] },
        Error::PurposeNumber(499),
        Error::UnknownNetwork(s("main2")),
        Error::CorpusStillProvisional(s("m1_x")),
        Error::Manifest(s("missing")),
        Error::SeedMs1Preimage(3),
        Error::SeedMs1Share(3),
        Error::SeedMs1SecretShare {
            n: 3,
            threshold: '2',
        },
        Error::SeedMs1MasterSeed(3),
        Error::SeedMs1 {
            n: 3,
            reason: s("bad"),
        },
        Error::SeedMs1Unread {
            n: 3,
            reason: s("bad"),
        },
        Error::SeedWordsInvalid(
            3,
            s("word 4 is not in the English list, the list the other words are in"),
        ),
        Error::SeedWordsCommaJoined { first: 1, last: 24 },
        Error::SeedWordsShellSplit { first: 1, last: 24 },
        Error::SeedIsKey {
            n: 2,
            what: "an mk1 plate",
            remedy: "keys go in `--keys`",
        },
        Error::SeedWordsAmbiguous {
            n: 3,
            lists: s("english and french"),
        },
        Error::SeedWordsLetterAmbiguous {
            n: 3,
            lists: s("english and french"),
            letters: s("K and L"),
        },
        Error::SeedMergeLetters {
            first: 2,
            n: 3,
            a: 'A',
            b: 'B',
        },
        Error::SeedWordsNotInLanguage {
            n: 3,
            language: "French",
            token: "french",
        },
        Error::SeedLanguageOnMnemPlate {
            n: 3,
            language: "French",
        },
        Error::SeedLanguageUnknown(s("klingon")),
        Error::SeedLanguageConsent {
            n: 3,
            language: "French",
        },
        Error::Seed12Word(3),
        Error::Seeds12Word {
            seeds: "1 and 3".into(),
            flags: "--accept-12-word 1 --accept-12-word 3".into(),
        },
        Error::LettersTypedUnconfirmed {
            seats: "@0 (letter A) and @1 (letter B)".into(),
            flags: "--accept-typed-letter @0 --accept-typed-letter @1".into(),
            word1: true,
        },
        Error::LettersTypedTwoSeats {
            what: s("seats @0 (letter A) and @1 (letter B): letters typed"),
            seeds: "the seed of one of the two",
            flags: "--accept-typed-letter @0 --accept-typed-letter @1".into(),
        },
        Error::SeedCount(Q),
        Error::SeedFlagPosition {
            flag: "--passphrase",
            n: 3,
            count: Q,
        },
        Error::PassphraseLetter {
            letter: 'A',
            count: Q,
        },
        Error::PassphraseLetterFlag {
            flag: "--passphrase-file",
            letter: 'A',
            count: Q,
        },
        Error::PassphraseTwice(3),
        Error::Word1NotInList {
            j: 3,
            nearest: s("abandon"),
        },
        Error::Word1Disagrees {
            stored: None,
            at: None,
            j: 3,
            word1: 'A',
            other: s("seed 2"),
            letter: 'B',
        },
        Error::SeedPlateNotEnglish {
            n: 3,
            token: "french",
        },
        Error::Bip85(s("bad")),
        Error::ReservedChildNoFreeLetter {
            parent: 'A',
            taken: Q,
        },
        Error::Derivation(s("bad")),
        Error::HotSeatTest { seat: 3, rule: 1 },
        Error::BundleChildSeatNotHot {
            letter: 'B',
            seat: 3,
            rule: 2,
        },
        Error::HotNeedsHotChild,
        Error::HotPlaceholderUnknown(3),
        Error::SeatNoLetter(3),
        Error::HotChildNoFreeLetter('A'),
        Error::HotChildExhaustedFloor {
            parent: 'A',
            words: 24,
            floor: 14,
        },
        Error::HotChildExhaustedAll {
            parent: 'A',
            words: 12,
        },
        Error::HotChildHistoryMissing('A'),
        Error::HotChildHistoryDisproved {
            letter: 'A',
            id: s("0123456789abcdef"),
            entry: s("A/24/1"),
            seed: 1,
            passphrase: false,
        },
        Error::HotChildHistoryDisproved {
            letter: 'A',
            id: s("0123456789abcdef"),
            entry: s("A/24/1"),
            seed: 1,
            passphrase: true,
        },
        Error::FirstHotChildContradicted {
            letter: 'A',
            by: s("set S1's child entry names A/24/15"),
        },
        Error::FirstHotChildOtherParent {
            letter: 'B',
            parent: 'A',
        },
        Error::FirstHotChildBesideDisprovedCard {
            letter: 'A',
            id: s("S1"),
            entry: s("A/24/15"),
            seed: 1,
            passphrase: false,
        },
        Error::AcceptDisprovedNeedsFirstHotChild(s("S1")),
        Error::AcceptDisprovedCardNotGiven(s("S1")),
        Error::AcceptDisprovedCardNotDisproved {
            id: s("S1"),
            letter: 'A',
        },
        Error::RetireChildNeedsHotChild(s("A/24/15")),
        Error::RetireChildSyntax(s("A/48/99")),
        Error::CompromisedNeedsHotChild(s("S1")),
        Error::CompromisedCardNotGiven(s("S1")),
        Error::HotOnCardNotGiven(s("S1")),
        Error::HotOnNoHotSeat(s("S1")),
        Error::HotOnSeatFailsTest {
            id: s("S1"),
            seat: 31,
            rule: 4,
        },
        Error::HotOnCompromised(s("S1")),
        Error::HotOnLetterNotFree {
            words: 24,
            index: 15,
            letter: 'K',
            what: s("seat @31's"),
        },
        Error::HotOnNewerChild {
            newer: s("S2"),
            newer_child: s("24/15"),
            id: s("S1"),
            child: s("12/14"),
            parent: 'A',
        },
        Error::HotOnSharesIndex {
            other: s("S2"),
            other_child: s("12/15"),
            index: 15,
            id: s("S1"),
            child: s("24/15"),
            parent: 'A',
        },
        Error::HotOnRetired {
            id: s("S1"),
            child: s("24/14"),
            retired: s("12/15"),
        },
        Error::HotOnRetiredCompromised {
            id: s("S1"),
            child: s("24/14"),
            other: s("S2"),
            retired: s("24/14"),
        },
        Error::HotOnSameChildNameToo(s("S2")),
        Error::HotOnLetterLengthMismatch {
            id: s("S1"),
            entry: s("A/12/15"),
            letter: 'A',
            words: 24,
        },
        Error::HotOnParentMismatch {
            letter: 'A',
            id: s("S1"),
        },
        Error::HotOnCannotConfirm(s("S1")),
        Error::HotOnCannotConfirmUnbound(s("S1")),
        Error::HotOnKeptUnconfirmed(s("S1")),
        Error::HotOnConflicting {
            a: s("S1"),
            a_child: s("A/24/14"),
            b: s("S2"),
            b_child: s("A/24/15"),
        },
        Error::HotChildOnSiblingSeat {
            words: 24,
            index: 15,
            parent: 'A',
            id: s("S1"),
            seat: 31,
        },
        Error::HotChildOnSiblingSeats {
            words: 24,
            index: 15,
            parent: 'A',
            id: s("S1"),
            seats: s("@0 or @1"),
        },
        Error::HotChildOnMd1Seat {
            words: 24,
            index: 15,
            parent: 'A',
            id: s("9229657a"),
            seat: 2,
        },
        Error::HotChildOnMd1Seats {
            words: 24,
            index: 15,
            parent: 'A',
            id: s("9229657a"),
            seats: s("@0, @1 or @2"),
        },
        Error::HotChildSeatUndecided {
            words: 24,
            index: 15,
            parent: 'A',
            id: s("S1"),
            seats: s("@1 or @2"),
            hot: 2,
        },
        Error::UpgradedMd1SeatsUndecided {
            flag: s("--bundle-card"),
            id: s("0aeaa2ea"),
            seats: s("@0, @1 and @2"),
            path: s("m/48'/1'/7'/2'"),
        },
        Error::UpgradedMd1BareSeatsUndecided {
            flag: s("--sibling"),
            id: s("0aeaa2ea"),
            seats: s("@0 and @1"),
            path: s("m/48'/1'/7'/2'"),
        },
        Error::FlagGivenCardDigest {
            flag: "--compromised",
            id: s("fce0d3ee"),
            set: s("0c246bd9de861b0f"),
        },
        Error::SeedSiblingHotSeatUndecided {
            letter: 'K',
            id: s("S1"),
            seats: s("@1 or @2"),
            words: 24,
            index: 15,
        },
        Error::SeedIsSiblingHotChild {
            letter: 'K',
            id: s("S1"),
            words: 24,
            index: 15,
        },
        Error::HotChildParentMissing {
            letter: 'A',
            words: 24,
        },
        Error::HotParentIsChild {
            letter: 'B',
            words: 24,
            index: 3,
            parent: 'A',
        },
        Error::HotParentSharedLetter('A'),
        Error::SameSeed {
            a: 1,
            b: 2,
            fragment: "multi",
            how: "one letter",
        },
        Error::ChildOnColdSeat {
            seat: 3,
            words: 24,
            index: 3,
            parent: 'A',
        },
        Error::HotLetterOtherSeat {
            letter: 'H',
            seat: 3,
        },
        Error::HotInternalKey(3),
        Error::HotColdSeed {
            single: 1,
            quorum: 2,
            when: s("now"),
        },
        Error::RecordDisproves {
            text: s("seat 1: seed 2 and record 1 give different keys"),
        },
        Error::KeyInput {
            position: 3,
            reason: s("bad"),
        },
        Error::KeyUnread {
            position: 3,
            text: s("bad"),
        },
        Error::PlateChecksum {
            position: 3,
            string: 2,
            of: 2,
            uncorrectable: false,
        },
        Error::PlateChecksum {
            position: 3,
            string: 1,
            of: 2,
            uncorrectable: true,
        },
        Error::RecordNotAKey {
            position: 3,
            verb: "member",
            mint: String::new(),
        },
        Error::RecordNotAKey {
            position: 3,
            verb: "member",
            mint: s(
                "`mk encode --xpub tpubD --origin-fingerprint cafebabe --origin-path \"m/270028'/1'/1'\" --untied`",
            ),
        },
        Error::SeatLineWrongLetter {
            seat: 1,
            letter: 'J',
            seed: 1,
            seed_letter: 'I',
            has: "has the line's fingerprint and derives its xpub",
        },
        Error::RecordSeedFills {
            position: 3,
            verb: "export",
            seat: 1,
            seed: 2,
        },
        Error::TieMismatch {
            card: 0,
            text: s("key plates of another wallet may be among these: the keys make abcd, and no plate names it: plate 1 names ef01."),
            advice: String::new(),
        },
        Error::TieMismatch {
            card: 0,
            text: s("key plates of another wallet may be among these: the keys make abcd, and no plate names it: plate 1 names ef01."),
            advice: s(" If you know that these keys belong together, pass --accept-tie-mismatch to mr member, and compare the first two addresses before you trust it."),
        },
        Error::DuplicatePlateKey {
            a: s("plate 1"),
            b: s("plate 2"),
        },
        Error::SeatingRule {
            gap: s("seat 3 has no key"),
        },
        Error::SeatingRuleZeroFingerprint {
            gap: s("plate 1 at seat @0's path m/270028'/1'/0' carries fingerprint 5bd0c5f2"),
        },
        Error::SeatingRulePlate {
            gap: s("plate 2 at m/48'/1'/0'/2': not the key of any seat there"),
        },
        Error::TooManySeatings {
            count: Q as u128,
            k: 8,
            bound: 40_320,
        },
        Error::BindingDiffers {
            seat: 3,
            bound: s("plate 1"),
            rule: s("plate 2"),
        },
        Error::RuleSeatsDifferently {
            seat: 3,
            bound: s("plate 1"),
            rule: s("plate 2"),
        },
        Error::BindingNotSatisfying {
            seat: 3,
            bound: s("plate 1"),
            why: s("wrong path"),
            tail: s(": give it as the signer exports it"),
        },
        Error::KeyedSeatMismatch {
            seat: 3,
            input: s("seed 1"),
        },
        Error::KeyedSeatOtherSeat {
            seat: 3,
            input: s("plate 1"),
            right: 1,
        },
        Error::BindingRefused {
            seat: 3,
            reason: s("bad"),
        },
        Error::SeatNoFingerprintSeed {
            given: false,
            seat: 3,
            letter: 'A',
            seed: 0,
            seed_fp: String::new(),
            card_fp: s("deadbeef"),
            no_passphrase: false,
            mint: String::new(),
            language: String::new(),
        },
        Error::SeatNoFingerprintSeed {
            given: false,
            seat: 3,
            letter: 'A',
            seed: 2,
            seed_fp: s("cafebabe"),
            card_fp: s("deadbeef"),
            no_passphrase: true,
            mint: s(
                "`mk encode --xpub tpubD --origin-fingerprint deadbeef --origin-path \"m/270028'/1'/3'\" --untied`",
            ),
            language: s("Spanish"),
        },
        Error::ExportSeatsUnconfirmed {
            seats: s("@1, @2"),
        },
        Error::SeatZeroFingerprint {
            seat: 3,
            letter: 'A',
        },
        Error::DeclaredFingerprintMistyped {
            seat: 3,
            who: s("seed 1"),
            seed_fp: s("cafebabe"),
            declared: s("cafebabf"),
            plate: String::new(),
        },
        Error::DeclaredFingerprintMistyped {
            seat: 3,
            who: s("seed 1"),
            seed_fp: s("cafebabe"),
            declared: s("cafebabf"),
            plate: s("plate 2"),
        },
        Error::DeclaredFingerprintMistyped {
            seat: 3,
            who: s("child 24/0 of seed 1"),
            seed_fp: s("cafebabe"),
            declared: s("cafebabf"),
            plate: s("record 2"),
        },
        Error::SeedLanguageHint {
            seed: 1,
            seat: 3,
            language: s("Spanish"),
            token: s("spanish"),
            also: vec![s(
                "seed 1 matches seat 4 when read as Portuguese: rerun with `--seed-language 1=portuguese --accept-seed-language 1`",
            )],
        },
        Error::SeatMissing {
            seat: 3,
            letter: 'A',
            record: Some(2),
            also: vec![(4, 'B'), (5, 'C')],
            notes: vec![s(
                "plate 1 is a plate of an earlier set: its path m/270028'/1'/3' is seat @3's in round 0",
            )],
            also_notes: Box::new(vec![s(
                "plate 2 is a plate of an earlier set: its path m/270028'/1'/4' is seat @4's in round 0",
            )]),
            mint: s(
                "`mk encode --xpub tpubD --origin-fingerprint deadbeef --origin-path \"m/270028'/1'/35'\" --untied`",
            ).into(),
            hot: Box::default(),
            lead: s(
                "plate 1 and plate 2 are round 0's, and this card's seats @3 and @4 are at round 1: give this set's plates of those seats; ",
            ).into(),
        },
        Error::SeatMissing {
            seat: 3,
            letter: 'A',
            record: None,
            also: Vec::new(),
            notes: Vec::new(),
            also_notes: Box::default(),
            mint: Box::default(),
            hot: s("child 24/0 of seed A").into(),
            lead: Box::default(),
        },
        Error::PlateCharacter {
            position: 1,
            string: 2,
            of: 2,
            character: 9,
        },
        Error::SeatCandidates {
            seat: 3,
            letter: 'A',
            first: s("seed 1"),
            second: s("seed 2"),
        },
        Error::SharedLetterNoFingerprints {
            a: 1,
            b: 2,
            letter: 'A',
        },
        Error::FingerprintOverLetter {
            seat: 3,
            card_letter: 'A',
            seed: 2,
            seed_letter: 'B',
        },
        Error::SeedPlateDisagree {
            given: false,
            seat: 3,
            seed: 1,
            kind: "record",
            plate: 2,
            no_passphrase: false,
            same_fp: None,
            fp_differs: None,
        },
        Error::SeedPlateDisagree {
            given: false,
            seat: 3,
            seed: 1,
            kind: "plate",
            plate: 2,
            no_passphrase: false,
            same_fp: Some((s("cafebabe"), s("m/270028'/1'/3'"))),
            fp_differs: None,
        },
        Error::SeedPlateDisagree {
            given: false,
            seat: 3,
            seed: 1,
            kind: "plate",
            plate: 2,
            no_passphrase: false,
            same_fp: None,
            fp_differs: Some(Box::new((s("cafebabe"), s("deadbeef"), s("deadbeef")))),
        },
        Error::SeedPlateDisagree {
            given: false,
            seat: 3,
            seed: 1,
            kind: "record",
            plate: 2,
            no_passphrase: true,
            same_fp: None,
            fp_differs: None,
        },
        Error::SeedNotHotParent {
            given: false,
            seed: 12,
            letter: 'A',
            fingerprint: s("deadbeef"),
            child: s("24/0"),
        },
        Error::NoSeedChecked,
        Error::SeedEmpty(2),
        Error::SeedFillsNoSeat {
            given: false,
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            sibling: true,
            seat: None,
        },
        Error::SeedKeyOtherPath {
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            seat: 3,
            path: s("m/270028'/1'/3'"),
            md1_key: false,
            derives: None,
        },
        Error::SeedKeyOtherPath {
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            seat: 3,
            path: s("m/270028'/1'/3'"),
            md1_key: true,
            derives: None,
        },
        Error::SeedKeyOtherPath {
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            seat: 3,
            path: s("m/270028'/1'/3'"),
            md1_key: true,
            derives: Some(1),
        },
        Error::SeedFillsNoSeat {
            given: false,
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            sibling: false,
            seat: None,
        },
        Error::SeedFillsNoSeat {
            given: false,
            seed: 12,
            letter: 'D',
            fingerprint: s("deadbeef"),
            sibling: false,
            seat: Some(3),
        },
        Error::SeedLetterNotSeat {
            seed: 12,
            letter: 'A',
            fingerprint: s("deadbeef"),
            seat: 13,
            card_letter: 'B',
            of: None,
        },
        Error::SeedLetterNotSeat {
            seed: 12,
            letter: 'A',
            fingerprint: s("deadbeef"),
            seat: 13,
            card_letter: 'B',
            of: Some(12),
        },
        Error::SeatsUnconfirmed { seats: s("@1, @2") },
        Error::SeatNoFingerprintKnown(3),
        Error::SeatNoFingerprintKnownLetterShared(3),
        Error::LetterTwoSeeds {
            a: s("seed 1"),
            b: s("seed 2"),
            letter: 'A',
        },
        Error::LetterNotComparedNoFingerprints {
            a: 0,
            b: 3,
            letter: 'B',
            upgrade: false,
            follows: false,
        },
        Error::LetterNotComparedNoFingerprints {
            a: 0,
            b: 3,
            letter: 'B',
            upgrade: false,
            follows: true,
        },
        Error::LetterNotComparedNoFingerprints {
            a: 1,
            b: 2,
            letter: 'C',
            upgrade: true,
            follows: false,
        },
        Error::LetterFingerprintDisagree {
            a: 1,
            b: 2,
            why: s("bad"),
        },
        Error::UpgradeSharedLetterNoFingerprints {
            seats: s("@1, @2"),
            letter: 'A',
        },
        Error::SeatMapDisagreesSeed {
            seat: 3,
            typed: 3,
            out_of_order: false,
            at: None,
            map: 'A',
            seed: s("seed 2"),
            letter: 'B',
        },
        Error::LetterTypedUnconfirmed {
            seat: 3,
            typed: 3,
            letter: 'A',
            first: "abandon",
            last: "author",
            word1: false,
        },
        Error::RoleGrammar {
            token: s("bob"),
            why: s("no role"),
        },
        Error::RoleDuplicate(s("two roles named bob")),
        // Spec PR 31 (§5c *Heir card modes*, §7 `verify --seat-lines`).
        Error::HeirCard {
            n: 2,
            why: s("names no heir role"),
        },
        Error::SeatLinesNone,
        Error::SeatLineMalformed {
            line: 12,
            why: "its xpub does not read",
        },
        Error::SeatLineMalformed { line: 13, why: "" },
        Error::SeatLineNoSeed {
            seat: 2,
            letter: 'C',
        },
        Error::SeatLineNoHotSeed {
            seat: 1,
            letter: 'M',
        },
        Error::SeatLineFingerprint {
            seat: 2,
            letter: 'C',
            fingerprint: s("0a1b2c3d"),
            given: false,
        },
        Error::SeatLineXpub {
            seat: 2,
            seeds: vec![1, 3],
            given: vec![false, false],
        },
        Error::SeatLineNetwork {
            seat: 2,
            what: "xpub",
            theirs: "mainnet",
            network: s("testnet"),
        },
        Error::RoleLettersMandatory {
            name: s("bob"),
            role: "heir",
        },
        Error::HelperLetters { name: s("carol") },
        Error::RoleChildLetter {
            name: s("bob"),
            letter: 'K',
            child: s("24/0"),
            parent: 'A',
        },
        Error::RoleChildLetterAddendum {
            name: s("bob"),
            letter: 'K',
            child: s("24/0"),
            parent: 'A',
        },
        Error::RoleSharedLetterBare {
            name: s("bob"),
            letter: 'A',
            seats: s("@1, @2"),
        },
        Error::ListedLetterUnused {
            name: s("bob"),
            seed: s("D"),
            used: s("A, B"),
        },
        Error::ListedFingerprintNoSeat {
            name: s("bob"),
            seed: s("E#deadbeef"),
            letter: 'E',
        },
        Error::SeatUnlisted(s("A")),
        Error::HotParentUnlisted('A'),
        Error::NoCreator,
        Error::HeirEverySeat(s("bob")),
        Error::HeirSpendsToday {
            name: s("bob"),
            epoch: Q as u64,
            path: s("@1"),
            seat_map: s(
                " (seat @1 has letter B, heir bob's, by `--seat-map A,B`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)",
            ),
        },
        Error::SeatCheckNoSeat { p: 2, seat: 7 },
        Error::SeatCheckFormer {
            p: 1,
            leave_out: true,
        },
        Error::SeatCheckSharedPrefix {
            p: 1,
            first: s("cce9c44d82493937"),
            second: s("cce9c44d00000001"),
        },
        Error::HeirHotPath { name: s("bob") },
        Error::HotParentHeir {
            name: s("bob"),
            parent: 'A',
            reason: s("bad"),
        },
        Error::MixedCase,
        Error::WrongPrefix,
        Error::InvalidCharacter('b'),
        Error::TooManySymbols(Q),
        Error::TooFewSymbols(Q),
        Error::TooFewSymbols(1),
        Error::TooManyDataSymbols(Q),
        Error::SymbolOutOfRange(200),
        Error::ChecksumInvalid,
        Error::Uncorrectable,
        Error::NoStrings,
        Error::InString {
            index: 3,
            error: Box::new(Error::TooManySymbols(Q)),
        },
        Error::RepeatedPlaceholder { index: 3, count: Q },
        Error::HashFragment("sha256"),
        Error::PlaceholderSyntax(s("bad")),
        Error::MarkerPosition,
        Error::MissingKey(3),
        Error::TemplateShape(s("bad")),
        Error::TooManyUnits(Q),
        Error::SlotCount(Q),
        Error::RowWidth {
            slot: 3,
            got: Q,
            want: Q + 1,
        },
        Error::RowSyntax(s("keep9")),
        Error::OpRefused {
            slot: 3,
            unit: 3,
            op: s("add-wait:5"),
            reason: s("bad"),
        },
        Error::NoSpendingPath { slot: 3 },
        Error::DeltaMissing("height"),
        Error::NoEpochAxis(Q as u64),
        Error::EpochDoesNotExist(Q as u64),
        Error::EpochPastEnd {
            epoch: Q as u64,
            last: 9,
        },
        Error::SlotOutOfRange { slot: 3, slots: Q },
        Error::OlderBits(4_294_967_295),
        Error::Typing(s("bad")),
        Error::Md(s("bad")),
        Error::Export(s("`--next 0`: k is at least 1")),
        Error::HotRecord(s("no `--hot-record` value is at `--hot-child`'s length 24")),
        Error::HotRecordWordNotInList {
            k: 1,
            nearest: s("abandon, ability"),
        },
        Error::MemberRender(s("bad")),
        Error::LianaMd1OnlyAtOrigin,
        Error::NumsNotBip388,
        Error::InvalidMember { epoch: 3, slot: 3 },
        Error::UnspendableKeyPathOnly { epoch: 3, slot: 3 },
        Error::LockOutOfRange {
            kind: "height",
            value: 500_042_560,
        },
        Error::DeltaZero("time"),
        Error::SeatedXpubMismatch {
            key: 3,
            reason: s("bad"),
        },
        Error::DuplicateKey {
            first: 1,
            second: 2,
        },
        Error::NotRegistrable {
            card_only: vec![1],
            no_origin: vec![2],
            dropped: vec![3],
            lines: vec![s("seat 1: card only")],
        },
        Error::NotRegistrableFingerprint { seats: vec![1, 2] },
        Error::UnknownVersion(3),
        Error::ReservedFlag("bit 7"),
        Error::SuccessorAndAddendum,
        Error::AddendumWithoutShapeTable,
        Error::SuccessorWithoutConvention,
        Error::AddendumWithoutConvention,
        Error::AddendumWithBundle,
        Error::SigmaBaseZero,
        Error::AddendumSlotsBeyondTotal {
            total: 18,
            first: 18,
            last: 18,
        },
        Error::AddendumNewSeats { n_new: 5, m: 4 },
        Error::AddendumParentWanted { card: 0 },
        Error::HeaderTruncated("delta"),
        Error::NonMinimalVarint("delta"),
        Error::NonZeroPad,
        Error::AnchorHeightRange(4_000_000_000),
        Error::AnchorTimeRange(4_000_000_000),
        Error::HorizonTooSmall(5),
        Error::UnitCountField(200),
        Error::UnknownPreset(200),
        Error::OwnWalletSingleSlot,
        Error::OwnWalletNoMarks,
        Error::WrittenIdentityMap,
        Error::BundleKind(200),
        Error::BundleRepeat(3),
        Error::BundleChildLetterIsParent(3),
        Error::BundleSelfReference {
            index: 3,
            prefix: 0x1234_5678,
        },
        Error::BundleTwoChildEntries,
        Error::BundleOrder(3),
        Error::RoundsWithoutConvention,
        Error::RoundsUnsorted(3),
        Error::RoundZero(3),
        Error::RoundOverflow {
            seat: 3,
            round: Q as u32,
        },
        Error::HeaderEncode(s("bad")),
        Error::RowCodecMissing,
        Error::UnusedOpcode(12),
        Error::RowArgument {
            op: s("add-wait"),
            reason: s("bad"),
        },
        Error::RowsFormSingleSlot,
        Error::RowsEqualPreset("classic"),
        Error::PresetSlotMismatch {
            preset: "classic",
            slots: 200,
            expected: Q,
        },
        Error::RowCount {
            slots: 200,
            rows: Q,
        },
        Error::AllKeepRow { slot: 3 },
        Error::ClassicNoLock,
        Error::ClassicNoLockBareSh,
        Error::BareShBody { slot: 1 },
        Error::BareShTemplate { upgrade: false },
        Error::BareShTemplate { upgrade: true },
        Error::BareShRow {
            slot: 1,
            upgrade: false,
        },
        Error::BareShRow {
            slot: 1,
            upgrade: true,
        },
        Error::CarriedPathUnderConvention,
        Error::OriginOverrideUnderConvention,
        Error::UseSiteOverrideTlv,
        Error::UnknownTlv(0x7f),
        Error::UseSiteNotStandard(s("/<0;1>/*/0")),
        Error::UnknownMd1Version(200),
        Error::MissingOrigin(3),
        Error::PayloadDecode(s("bad")),
        Error::PayloadNotCanonical,
        Error::PayloadPadding {
            bits: Q,
            max: Q - 1,
        },
        Error::TotalBitsCap {
            which: "the payload",
            bits: Q,
        },
        Error::ConventionWrittenOut,
        Error::SeatLetterFlagTooManySeats(200),
        Error::SeatCountMismatch { m: Q, n: 200 },
        Error::UnitCountMismatch {
            header: 200,
            walk: Q,
        },
        Error::RoundsSeatNotBelowN { seat: 3, n: 2 },
        Error::BundleChildTwoSeats(3),
        Error::SameLetterPaths {
            a: 1,
            b: 2,
            letter: 3,
        },
        Error::HorizonNoEpochAxis,
        Error::AnchorWithoutDelta("height"),
        Error::AnchorBesideTemplateAfter("height"),
        Error::DeltaWithoutAnchor("time"),
        Error::TimelockMixing,
        Error::Epoch0Invalid {
            slot: 3,
            cause: s(": its `after(2,175,251,200)` is a time above 2,147,483,647"),
        },
        Error::ChunkSetTooSmall,
        Error::ChunkTooShort(Q),
        Error::VersionDisagrees {
            outer: 20,
            inner: 21,
        },
        Error::ChunkFlagClear,
        Error::ChunkIndexOutOfRange {
            index: 200,
            count: 100,
        },
        Error::ChunkPadding(Q),
        Error::ChunkSetIdMismatch {
            first_index: 0,
            index: 3,
            expected: 0xabc12,
            got: 0xfed98,
            expected_count: 4,
            got_count: 4,
        },
        Error::ChunkCountMismatch {
            first_index: 0,
            index: 3,
            expected: 200,
            got: 100,
        },
        Error::ChunkDuplicate(3),
        Error::ChunkDuplicateMissing {
            index: 3,
            missing: 1,
            count: 4,
        },
        Error::ChunkMissing {
            index: 3,
            count: 200,
        },
        Error::ChunkSizes {
            got: vec![0, 1],
            want: vec![],
            total: Q,
            count: 2,
        },
        Error::ChunkSizes {
            got: vec![45, 44],
            want: vec![45, 45],
            total: Q,
            count: 2,
        },
        Error::ChunkSizes {
            got: vec![45, 44],
            want: vec![45, 45, 1],
            total: Q,
            count: 2,
        },
        Error::ChunkSetIdContent {
            field: 0xabc12,
            derived: 0xfed98,
        },
        Error::ChunkedPadding {
            bits: Q,
            want: Q - 1,
        },
        Error::ChunkCountOverMax {
            bytes: Q,
            needed: Q / 45,
        },
        Error::ChunkCountUnusable {
            bytes: Q,
            count: Q / 45,
        },
        Error::ChunkCountRange(200),
        Error::ChunkAsContent,
        Error::LoneChunk {
            index: 3,
            count: 200,
        },
        Error::SeparateCards(Q),
        Error::NotAChunk(Q),
        Error::GroupsSplit,
        Error::ChunkedFormNeedsBits,
        Error::Guardrail {
            guard: "deadline",
            flag: "--accept-deadline",
            text: s("deadline: height 1,260,000"),
        },
        Error::GuardRangeTooLarge {
            slot: 3,
            epochs: Q as u64,
        },
        Error::RowCheck {
            slot: 3,
            epoch: Q as u64,
            reason: s("bad"),
        },
        Error::RowCreatesMix {
            slot: 3,
            epoch: Q as u64,
        },
        Error::RowScriptSize {
            slot: 3,
            epoch: Q as u64,
        },
        Error::RowScriptSizeP2sh {
            slot: 3,
            epoch: Q as u64,
        },
        Error::DuplicateRow {
            slot: 3,
            same_as: 2,
        },
        Error::WrittenFormInvalid {
            epoch: Q as u64,
            slot: 3,
            reason: s("bad"),
        },
        Error::WrittenFormInvalidSlot {
            slot: 3,
            reason: s("bad"),
        },
        Error::SlotEndsBeforeReceivable {
            slot: 3,
            last: Q as u64,
            first: Q as u64 + 1,
        },
        Error::NoReceivableEpoch,
        Error::TooManyPaths(Q),
        Error::TipBelowAnchor {
            height: 839_999,
            anchor_height: 840_000,
        },
        Error::TipNotAHeight {
            height: 1_759_300_000,
        },
        Error::TipBeforeGenesis {
            time: 916_000,
            genesis: 1_598_918_400,
        },
        Error::CostSelfCheck {
            largest: Q as u64,
            max_weight: Q as u64 + 1,
        },
        Error::TipLeadOverflow {
            kind: "time",
            tip: i64::MAX - 1,
            lead: 2_592_000,
        },
        Error::TipLeadOverflow {
            kind: "height",
            tip: 1_250_000,
            lead: 4_320,
        },
        Error::GuardArithmetic,
        Error::CostPlan(s("bad")),
        Error::CostUnsignable { path: s("@1") },
        Error::MintRefused(s("bad")),
        Error::CardOverCapacity {
            content_bytes: 3_108,
            header_bytes: 1_198,
            payload_bytes: 1_911,
            fingerprints: true,
        },
        Error::Md1OriginUnspecified(1),
        Error::Md1Unreadable(s("bad")),
        Error::Md1VersionDisagrees { outer: 0, inner: 1 },
        // Spec PR 67 (10): <list> of two seats, so the separator audit
        // reads it (review r260 M-2); plain since JF8 Part F's A2 fold.
        Error::Md1FingerprintsMixed {
            seats: vec![0, 2],
            declared: vec![1],
        },
        Error::SeedDisprovesMd1Fingerprint {
            seat: 0,
            seed: 1,
            fingerprint: bitcoin::bip32::Fingerprint::from([0x47, 0x2e, 0x81, 0x5c]),
            declared: bitcoin::bip32::Fingerprint::from([0xde, 0xad, 0xbe, 0xef]),
            giving: s("472e815c for seat @0"),
            route: s("`md inspect MD1_STRINGS` prints its template"),
            tail: String::new(),
        },
        Error::Md1ConventionOtherNetwork {
            coin: 0,
            network: s("testnet"),
        },
        Error::UpgradeNoWitness(s("@0, @1")),
        Error::Upgrade00Mismatch(s("its script tree")),
        Error::UpgradeWitnessUnreadable(s("`--witness-descriptor`")),
        Error::UpgradeWitnessChecksum,
        Error::UpgradeWitnessMismatch {
            witness: s("`--witness-md1`"),
            witnessed: s("@0=record 2 @1=record 1"),
            rule: s("@0=record 1 @1=record 2"),
            fix: s("add `--change`"),
        },
        Error::UpgradeWitnessFingerprint {
            witness: s("`--witness-descriptor`"),
            seats: s("seat @0: deadbeef on the card, 472e815c in the witness"),
            fix: "rerun without the witness: this md1 card carries every key",
        },
        Error::UpgradeFingerprintOfXpub {
            seat: 0,
            fingerprint: s("deadbeef"),
            path: s("m/48'/1'/0'/2'"),
        },
        Error::UpgradeOneFingerprintTwoKeys {
            a: 0,
            b: 1,
            fingerprint: s("deadbeef"),
            path: s("m/48'/1'/0'/2'"),
        },
        Error::CallObjectTooLarge { bytes: 100_001 },
        Error::CallNotShellSafe,
        Error::ShapeIndex { k: 3, shapes: 2 },
        Error::ShapeTableNotCanonical,
        Error::SlotTotalBelowShapes {
            total: Q as u32,
            sum: Q as u32,
        },
        Error::ShapeTableWithoutConvention,
        Error::ShapeCapacity {
            shapes: Q,
            slots: Q as u32,
        },
        Error::ShapeMappingRepeat { shape: 1, seat: 2 },
        Error::ShapeSeatCount {
            shape: 1,
            written: 3,
            n: 2,
        },
        Error::SortedSeatsOrder { shape: 1 },
        Error::CardSeatUnused(2),
        Error::CardSeatOutOfRange {
            shape: 1,
            seat: 3,
            m: Q,
        },
        Error::SeatLetterFlagTooManyCardSeats(Q),
        Error::ShapeLength {
            shape: 0,
            written: Q,
            canonical: Q,
        },
        Error::HotSeatInShapes {
            seat: 1,
            a: 0,
            b: 1,
        },
        Error::HotSeatTwoShapes {
            seat: 2,
            j: 0,
            k: 1,
        },
        Error::TapBranchOrder { shape: 1 },
        Error::EqualShapes { a: 0, b: 1 },
        Error::TlvEntryShapes {
            seat: 0,
            kind: "Fingerprints",
            j: 0,
            k: 1,
        },
        Error::TlvEntryDiffers {
            seat: 0,
            kind: "Pubkeys",
            j: 0,
            k: 1,
        },
        Error::GrownWindowExhausted {
            root: 1,
            last: 274_219,
            letter: 'D',
        },
        Error::GrownCoin(2),
        Error::RootDrawsNotMixed,
        Error::RootPublished(1),
        Error::RootForm(1),
        Error::RootMs1 {
            root: 1,
            reason: s("the ms1 plate does not verify"),
        },
        Error::RootCoinsCount(Q),
        Error::RootCoinsCharacter(Q),
        Error::RootDiceCount(Q),
        Error::RootDiceCharacter(Q),
        Error::RootPillsCount(Q),
        Error::RootPillsWord(Q),
        Error::RootPassphraseRepeat(1),
    ]
}

/// The variant names of `src/error.rs`'s `Error`, read from its source: a
/// line at the enum's indent that starts with a capital.
fn error_variant_names() -> std::collections::BTreeSet<String> {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/error.rs"),
    )
    .unwrap()
    // A Windows checkout may carry CRLF line ends.
    .replace("\r\n", "\n");
    let body = src
        .split_once("pub enum Error {")
        .unwrap()
        .1
        .split_once("\n}\n")
        .unwrap()
        .0;
    body.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("    ")?;
            if !rest.starts_with(|c: char| c.is_ascii_uppercase()) {
                return None;
            }
            Some(
                rest.split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap()
                    .to_owned(),
            )
        })
        .collect()
}

/// Spec §6 L6813 (RB review I-1, M-1): the `Display` of every `Error`
/// variant, one instance each with large quantities (heights, times,
/// counts, weights), carries no bare run of four or more digits outside the
/// rule's exceptions. The fixture list is checked against the variants
/// `src/error.rs` declares, so a new variant cannot escape the audit.
#[test]
fn m9_guard_separators_error_display() {
    let errors = every_error();
    let names: std::collections::BTreeSet<String> = errors
        .iter()
        .map(|e| {
            format!("{e:?}")
                .split(|c: char| !c.is_ascii_alphanumeric())
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    let declared = error_variant_names();
    assert!(declared.len() >= 213, "{} variants read", declared.len());
    let missing: Vec<_> = declared.difference(&names).collect();
    assert!(missing.is_empty(), "no fixture for {missing:?}");
    assert!(
        errors.len() >= declared.len() + 3,
        "{} fixtures",
        errors.len()
    );
    let mut bad = Vec::new();
    for e in &errors {
        let text = e.to_string();
        let runs = bare_runs(&text);
        if !runs.is_empty() {
            bad.push(format!("{runs:?} in {text:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} bare runs:\n{}",
        bad.len(),
        bad.join("\n")
    );
    // The fixtures reach the grouped texts.
    let text = |e: Error| e.to_string();
    assert_eq!(
        text(Error::TipBelowAnchor {
            height: 839_999,
            anchor_height: 840_000
        }),
        "tip height 839,999 is below this release's anchor height 840,000, which is impossible \
         for a current tip"
    );
    assert_eq!(
        text(Error::TipLeadOverflow {
            kind: "height",
            tip: 1_250_000,
            lead: 4_320
        }),
        "the height tip 1,250,000 plus the lead 4,320 overflows; no chain reaches such a tip"
    );
    assert_eq!(
        text(Error::ChunkCountUnusable {
            bytes: 2_880,
            count: 1_000
        }),
        "a card of 2,880 bytes cannot be written in 1,000 chunks: every chunk carries 1 to 45 \
         bytes, and there are 2 to 64 chunks"
    );
    assert_eq!(
        text(Error::GuardRangeTooLarge {
            slot: 1,
            epochs: 123_456
        }),
        "slot 1: the guardrails would test 123,456 epochs, more than this release walks for one \
         row (at most 100,000); use a delta at least 1.24 times the one given (slot 0 is not \
         range-walked)"
    );
    // Flag values, script text and indexes stay bare.
    assert!(
        text(Error::LockOutOfRange {
            kind: "height",
            value: 500_042_560
        })
        .contains("after(500042560)")
    );
    assert!(
        text(Error::TooManySeatings {
            count: 50_000,
            k: 1_000,
            bound: 1
        })
        .contains("50,000 seatings exceed the bound 1000! = 1")
    );
    assert!(
        text(Error::SlotEndsBeforeReceivable {
            slot: 1,
            last: 9_487,
            first: 9_488
        })
        .contains("last valid epoch 9487 is below the first receivable epoch 9488")
    );
}

/// The printed lines of every guard over a set of height and time fixtures
/// at a tip with height ≥ 1,000 and time ≥ 1,000,000,000: lines, override
/// prints, and the texts of refusals returned as errors.
fn guard_texts() -> Vec<String> {
    use mr_codec::tip::{TipMode, check_tip_against};
    let mut out = Vec::new();
    fn add_v(v: guard::Verdict, out: &mut Vec<String>) {
        out.extend(v.lines.iter().cloned());
        out.extend(v.on_override.iter().cloned());
        out.push(v.refusal_text());
    }
    fn add_r(r: Result<guard::Verdict, Error>, out: &mut Vec<String>) {
        match r {
            Ok(v) => add_v(v, out),
            Err(e) => out.push(e.to_string()),
        }
    }
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let anchored_h = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(1_484_401),
        ..NONE
    };
    let anchored_t = EpochAxis {
        delta_time: Some(31_536_000),
        anchor_time: Some(2_100_000_000),
        ..NONE
    };
    let older_t = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))";
    let fixtures: Vec<(mr_codec::eval::Evaluator, Vec<mr_codec::eval::Tip>)> = vec![
        (
            ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]),
            vec![tip(900_000), tip(1_255_681), tip(1_260_000)],
        ),
        (
            ev(
                LONG_SLEEP,
                hx(52_560),
                &["keep keep shift:+1", "keep to-deadline:0 keep"],
            ),
            vec![tip(900_000), tip(1_259_000)],
        ),
        (
            ev(EXACT, hx(52_560), &["keep shift:+2"]),
            vec![tip(900_000)],
        ),
        (ev(NARROW, hx(52_560), &[]), vec![tip(900_000)]),
        (
            ev(time, tx(31_536_000), &["keep shift:+1"]),
            vec![
                tip_at(1_000_000, 1_799_784_001),
                tip_at(1_000_000, 1_800_000_000 - 2_591_999),
                tip_at(1_000_000, 1_800_000_000),
            ],
        ),
        (
            ev(
                "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1831907647))))",
                tx(31_557_600),
                &[],
            ),
            vec![tip_at(1_000_000, 1_831_907_648)],
        ),
        (ev(EXACT_TIME, hx(52_560), &[]), vec![tip(900_000)]),
        (
            ev(older_t, anchored_h, &["keep to-deadline:0"]),
            vec![tip(900_000)],
        ),
        (
            ev(
                "wsh(or_d(pk(@0),and_v(v:pk(@1),older(4194314))))",
                anchored_t,
                &["keep to-deadline:0"],
            ),
            vec![tip_at(1_000_000, 1_700_000_000)],
        ),
        (
            ev("wsh(multi(2,@0,@1,@2))", NONE, &["add-wait:4320"]),
            vec![tip(900_000)],
        ),
        (ev(OWNER_HEIR, hx(1_000), &[]), vec![tip(900_000)]),
        (
            ev(time, tx(1_000_000), &[]),
            vec![tip_at(1_000_000, 1_700_000_000)],
        ),
    ];
    for (e, tips) in &fixtures {
        for &t in tips {
            add_v(guard::set_end_verdict(e, t, 10), &mut out);
            add_v(guard::set_end_warning(e, None), &mut out);
            add_v(guard::set_end_warning(e, Some(t)), &mut out);
            add_v(guard::anchor_range_verdict(e, t, 10), &mut out);
            add_v(guard::min_delta_verdict(e, t, 10), &mut out);
            add_v(guard::template_short_older_warning(e), &mut out);
            add_r(guard::unlocked_path_warning(e), &mut out);
            for verb in [Verb::Create, Verb::Upgrade] {
                let c = ctx(t, verb);
                for s in 0..e.slot_count() {
                    add_r(guard::open_verdict(e, s, &c, OwnMark::Unmarked), &mut out);
                    add_r(guard::lockup_verdict(e, s, &c), &mut out);
                    add_r(guard::lockup_window_verdict(e, s, &c), &mut out);
                    add_r(guard::far_lock_verdict(e, s, &c), &mut out);
                    add_r(guard::reorder_verdict(e, s, &c, false), &mut out);
                    for ep in [0, 1] {
                        add_r(guard::deadline_verdict(e, ep, s, t, L30, false), &mut out);
                        add_r(guard::clamped_verdict(e, ep, s), &mut out);
                        add_v(
                            guard::beyond_horizon_verdict(e, ep + 9_000, t, 10),
                            &mut out,
                        );
                        match guard::opening_lines(e, ep, s, t) {
                            Ok(l) => out.extend(l),
                            Err(x) => out.push(x.to_string()),
                        }
                    }
                }
            }
        }
    }
    add_v(guard::min_deposit_verdict(123_456, Some(1_000)), &mut out);
    add_v(guard::min_deposit_verdict(123_456, None), &mut out);
    // The tip check: a mismatch and a tip below the anchor, off and on
    // mainnet.
    let anchor = mr_codec::tip::Anchor {
        height: 840_000,
        time: 1_713_571_767,
    };
    for enforce in [false, true] {
        for t in [
            tip_at(850_000, 1_739_571_767),
            tip_at(839_999, 1_713_571_167),
        ] {
            add_r(
                check_tip_against(Some(anchor), enforce, t, TipMode::Refuse),
                &mut out,
            );
            add_r(
                check_tip_against(Some(anchor), enforce, t, TipMode::WarnOnly),
                &mut out,
            );
        }
    }
    out.retain(|t| !t.is_empty());
    out
}

/// Spec §6 L6813 (RB review I-1, M-1): every guard's printed lines, over
/// height and time fixtures with large heights and Unix times, carry no bare
/// run of four or more digits outside the rule's exceptions: the tip line,
/// the tip-check refusal, the deadline, set-end, horizon and anchor lines
/// and the time-axis openings included.
#[test]
fn m9_guard_separators_guard_lines() {
    let texts = guard_texts();
    assert!(texts.len() >= 400, "{} texts", texts.len());
    // The audit reaches the time-axis texts it exists for.
    for probe in [
        "deadline: time ",
        "(time ",
        "the time anchor ",
        "tip = ",
        "tip height ",
    ] {
        assert!(
            texts.iter().any(|t| t.contains(probe)),
            "no text with {probe:?}"
        );
    }
    let mut bad: Vec<String> = texts
        .iter()
        .filter_map(|t| {
            let runs = bare_runs(t);
            (!runs.is_empty()).then(|| format!("{runs:?} in {t:?}"))
        })
        .collect();
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} bare runs:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

// ---- E88: block waits print the block count and a day range (§17) ----------

/// Spec §17 item 1: `blocks_wait_text(N)` for each N of the table.
#[test]
fn e88_blocks_wait_text_table() {
    use mr_codec::hot::blocks_wait_text;
    for (n, text) in [
        (1, "1 block (9 to 11 minutes)"),
        (6, "6 blocks (54 to 66 minutes)"),
        (7, "7 blocks (1 to 2 hours)"),
        (144, "144 blocks (21 to 27 hours)"),
        (159, "159 blocks (23 to 30 hours)"),
        (160, "160 blocks (1 to 2 days)"),
        (2016, "2,016 blocks (12 to 16 days)"),
        (52560, "52,560 blocks (328 to 402 days)"),
        (65535, "65,535 blocks (409 to 501 days)"),
        (160000, "160,000 blocks (1,000 to 1,223 days)"),
    ] {
        assert_eq!(blocks_wait_text(n), text, "N = {n}");
    }
}

/// Plan STOP-P4 (ruled): the precondition `blocks >= 1` is a
/// `debug_assert!`, so a test run panics with its message.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "blocks_wait_text: blocks >= 1")]
fn e88_blocks_wait_text_below_one_asserts() {
    let _ = mr_codec::hot::blocks_wait_text(0);
}

/// The path @1 of `text`, for a deposit at the slot-0 member of epoch 0.
fn e88_path_one(e: &mr_codec::eval::Evaluator) -> mr_codec::paths::Path {
    e.member_paths(0, 0)
        .unwrap()
        .into_iter()
        .find(|p| p.keys == keys(&[1]))
        .unwrap()
}

/// Spec §17 *Rows*: a time-axis path whose wait a block lock sets prints
/// the block count (item 2), not seconds / 540.
#[test]
fn e88_opens_soon_time_path_block_lock() {
    use mr_codec::hot::{Tie, opens_soon};
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older(2016)))))",
        tx(87_000_000),
        &[],
    );
    let t = tip_at(1_250_000, 1_800_000_000);
    assert_eq!(
        opens_soon(&e88_path_one(&e), t, Tie::Closed).unwrap().1,
        "after 2,016 blocks (12 to 16 days)"
    );
}

/// Spec §17 *Rows*: where an `after()` and an `older(2016)` set the wait
/// together, the block-based lock carries it, at `opens_soon` and at the
/// counting reading (`single_key_lines`).
#[test]
fn e88_tie_reading_block_lock() {
    use mr_codec::hot::{Tie, opens_soon};
    use mr_codec::paths::CardSeatMap;
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1801088640),older(2016)))))",
        tx(87_000_000),
        &[],
    );
    let t = tip_at(1_250_000, 1_800_000_000);
    assert_eq!(
        opens_soon(&e88_path_one(&e), t, Tie::Closed).unwrap().1,
        "after 2,016 blocks (12 to 16 days)"
    );
    let lines =
        mr_codec::handout::single_key_lines(&e, 0, 0, t, &CardSeatMap::new(vec![0, 1])).unwrap();
    assert_eq!(
        lines,
        vec![
            "key @0 alone spends now".to_owned(),
            "key @1 alone spends after 2,016 blocks (12 to 16 days)".to_owned(),
        ]
    );
}

/// Spec §17 *Rows* (item 3 row 5): the far-lock note is Form P on the
/// height axis with the block count, on the time axis too where a block
/// lock sets the opening; a time lock that sets it keeps the date.
#[test]
fn e88_far_lock_time_axis_height_sets() {
    use mr_codec::handout::path_opens_lines;
    let one = |text: &str, axis, t| {
        let e = ev(text, axis, &["keep shift:+1"]);
        path_opens_lines(&e, 0, 1, t).unwrap()
    };
    let first = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(4194305)))))";
    let lines = one(first, hx(52_560), tip_at(1_000_000, 1_700_000_000));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("@1 path is estimated to open between "),
        "{lines:?}"
    );
    assert!(
        lines[0].ends_with("(block 1,312,560, 312,560 blocks (1,953 to 2,388 days))"),
        "{lines:?}"
    );
    let lines = one(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1800000000),older(2016)))))",
        tx(87_000_000),
        tip_at(1_250_000, 1_886_500_000),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("@1 path is estimated to open between "),
        "{lines:?}"
    );
    assert!(
        lines[0].ends_with("(block 1,252,016, 2,016 blocks (12 to 16 days))"),
        "{lines:?}"
    );
    // Both locks block-based: the `older()` from the tip outranks the moved
    // `after()` at 1,312,560; H is the tip's height + v.
    let lines = one(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(65535)))))",
        hx(52_560),
        tip_at(1_250_000, 1_700_000_000),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("@1 path is estimated to open between "),
        "{lines:?}"
    );
    assert!(
        lines[0].ends_with("(block 1,315,535, 65,535 blocks (409 to 501 days))"),
        "{lines:?}"
    );
    // A time `older(4259839)` sets the opening: the date and years stay.
    let lines = one(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(4259839)))))",
        hx(52_560),
        tip_at(1_312_000, 1_700_000_000),
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("@1 path opens "), "{lines:?}");
    assert!(lines[0].ends_with(" years)"), "{lines:?}");
    assert!(!lines[0].contains("blocks ("), "{lines:?}");
}

// ---- E88 (s2 review): the readings' height-`after()` branch, the three-way tie

/// Spec §17 item 2: where a height `after(1251000)` sets the wait, the
/// block count is the height less the tip's (1,251,000 - 1,250,000 =
/// 1,000), at `opens_soon` and at the counting reading. 1,000 blocks are
/// 540,000 s to 660,000 s: 6.25 days (6) to 7.64 days (8).
#[test]
fn e88_s2_height_after_sets_block_count() {
    use mr_codec::hot::{Tie, opens_soon};
    use mr_codec::paths::CardSeatMap;
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1251000))))",
        hx(52_560),
        &[],
    );
    let t = tip_at(1_250_000, 1_700_000_000);
    assert_eq!(
        opens_soon(&e88_path_one(&e), t, Tie::Closed).unwrap().1,
        "after 1,000 blocks (6 to 8 days)"
    );
    let lines =
        mr_codec::handout::single_key_lines(&e, 0, 0, t, &CardSeatMap::new(vec![0, 1])).unwrap();
    assert_eq!(
        lines,
        vec![
            "key @0 alone spends now".to_owned(),
            "key @1 alone spends after 1,000 blocks (6 to 8 days)".to_owned(),
        ]
    );
}

/// Spec §17 item 2 (the tie): of three locks (a `thresh(4, ...)` of @1 and three lock subs) that set the
/// wait together, a time `after()` first, a block `older(2016)` second and
/// a time `after()` third, the block-based lock carries it, not the last in
/// text order.
#[test]
fn e88_s2_tie_reading_block_lock_in_the_middle() {
    use mr_codec::paths::CardSeatMap;
    let e = ev(
        "wsh(or_d(pk(@0),thresh(4,pk(@1),sln:after(1801088640),sln:older(2016),sln:after(1801088640))))",
        tx(87_000_000),
        &[],
    );
    let t = tip_at(1_250_000, 1_800_000_000);
    let lines =
        mr_codec::handout::single_key_lines(&e, 0, 0, t, &CardSeatMap::new(vec![0, 1])).unwrap();
    assert_eq!(
        lines,
        vec![
            "key @0 alone spends now".to_owned(),
            "key @1 alone spends after 2,016 blocks (12 to 16 days)".to_owned(),
        ]
    );
}

/// Spec §17 item 2: a time lock that sets the wait keeps its days, at the
/// counting reading: a time `after(1801088640)` is 1,088,640 s past the tip's
/// time 1,800,000,000, 12 days (12.6), not a block count.
#[test]
fn e88_s2_time_lock_reading_keeps_days() {
    use mr_codec::paths::CardSeatMap;
    let t = tip_at(1_250_000, 1_800_000_000);
    let template = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1801088640))))";
    let e = ev(template, tx(87_000_000), &[]);
    let lines =
        mr_codec::handout::single_key_lines(&e, 0, 0, t, &CardSeatMap::new(vec![0, 1])).unwrap();
    assert_eq!(
        lines,
        vec![
            "key @0 alone spends now".to_owned(),
            "key @1 alone spends after 12 days".to_owned(),
        ],
        "{template}"
    );
}
