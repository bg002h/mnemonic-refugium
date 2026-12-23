//! Spec PR 32 (the owner's rulings "Two horizons" and "Refuse at hand-out",
//! 2026-10-04): how far `create` checks (spec §6 "How far `create` checks")
//! and the hand-out reorder refusal for a later deposit (spec §6 "Rows keep
//! the order of paths unless told otherwise"), at the library.
//!
//! The cap: the reorder and lock-up window sweeps run from the first
//! receivable epoch e_f to min(E_s, max(e_f, e₂)), e₂ being §7's e_hi at the
//! run's tip with twice the horizon (20 years by default). At tip 900,000 on
//! a height axis anchored at 1,260,000 with Δ = 52,560, the target is
//! 900,000 + 2 · 10 · 58,440 + 28,800 = 2,097,600, so e₂ = ⌊(2,097,600 −
//! 1,260,000) / 52,560⌋ + 1 = 15 + 1 = 16.

use crate::m9_common;

use m9_common::{LONG_SLEEP, NONE, OWNER_HEIR, TRANSPOSED, ctx, ev, hx, keys, tip, tip_at, tx};
use mr_codec::Error;
use mr_codec::eval::Lead;
use mr_codec::guard::{self, Ctx, Outcome, Verb};
use mr_codec::header::OwnMark;

/// The long-sleep template with its owner's recovery path on a **time**
/// `older()` of 5,062 · 512 = 2,591,744 s, just under the 30-day lead: with
/// `shift:+3` on the heir, the heir's deadline converted at 540 s a block
/// comes before slot 0's at 600 s only once it lies more than about 3Δ · 9
/// blocks past the tip, so the order inverts only at late epochs (26 … E_1
/// from tip 1,200,000), past the cap (22).
const LATE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4199366)),and_v(v:pkh(@2),after(1260000)))))";

fn all(c: Ctx) -> Ctx {
    Ctx {
        check_all_epochs: true,
        ..c
    }
}

/// Spec §6 "How far `create` checks": the reorder sweep stops at the cap,
/// the row's full range is still E_s, and `create` prints where it stopped,
/// with slot 0's earliest deadline at that epoch dated at 9 minutes a block
/// (D(16) = 2,100,960, 1,200,960 blocks past the tip: the band T0 + 1,200,960
/// blocks at 570 s and at 630 s, 2045-07-24 … 2047-11-05, W-14 stage 2).
#[test]
fn pr32_guard_capped_sweep_line_and_range() {
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let c = ctx(tip(900_000), Verb::Create);
    assert_eq!(guard::sweep_cap(&e, &c).unwrap(), Some(16));
    assert_eq!(guard::last_checked_epoch(&e, 1, &c).unwrap(), Some(16));
    assert_eq!(guard::capped_row(&e, 1, &c).unwrap(), Some(16));
    assert_eq!(
        guard::swept_epochs(&e, 1, &c).unwrap(),
        (0..=16).collect::<Vec<u64>>()
    );
    assert_eq!(guard::row_epochs(&e, 1, &c).unwrap().last(), Some(&9_487));
    let v = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines[1],
        "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-16, \
         deposit-to-deadline gaps 4,320 to 10,000 blocks (checked to epoch 16)"
    );
    assert_eq!(
        guard::reorder_epochs(&e, 1, &c).unwrap(),
        (0..=16).collect::<Vec<u64>>()
    );
    assert_eq!(
        guard::checked_line(&e, &c).unwrap().as_deref(),
        Some(
            "the reorder and lock-up window tests checked each row to epoch 16 (slot 0's \
             earliest deadline there at block 2,100,960, estimated between 2045-07-24 and \
             2047-11-05); a later epoch is checked when `member` \
             or `address` hands it out; `--check-all-epochs` checks every epoch to each row's \
             last"
        )
    );
    // Slot 0 runs no sweep: never "stopped".
    assert_eq!(guard::capped_row(&e, 0, &c).unwrap(), None);
    // `upgrade` keeps slot 0's epoch-0 run and the same cap.
    let u = ctx(tip(1_280_000), Verb::Upgrade);
    let first = e.first_receivable_epoch(u.tip, u.lead).unwrap();
    assert!(first > 0);
    let cap = guard::sweep_cap(&e, &u).unwrap().unwrap();
    assert_eq!(
        guard::swept_epochs(&e, 1, &u).unwrap(),
        (first..=cap).collect::<Vec<u64>>()
    );
}

/// Spec §6: `--check-all-epochs` restores the sweep to every row's E_s, and
/// no line is printed.
#[test]
fn pr32_guard_check_all_epochs_reaches_es() {
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let c = all(ctx(tip(900_000), Verb::Create));
    assert_eq!(guard::sweep_cap(&e, &c).unwrap(), None);
    assert_eq!(guard::last_checked_epoch(&e, 1, &c).unwrap(), Some(9_487));
    assert_eq!(guard::capped_row(&e, 1, &c).unwrap(), None);
    assert_eq!(guard::swept_epochs(&e, 1, &c).unwrap().len(), 9_488);
    let v = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(
        v.lines[1],
        "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-9487, \
         deposit-to-deadline gaps 4,320 to 10,000 blocks"
    );
    assert_eq!(guard::checked_line(&e, &c).unwrap(), None);
    // The flag is no no-op here: the cap would have stopped the row.
    assert_eq!(guard::check_all_noop_warning(&e, &c).unwrap(), None);
}

/// Spec §6: the cap is max(e_f, e₂): a lead longer than two horizons puts
/// e_f past e₂, and the sweep still covers e_f.
#[test]
fn pr32_guard_cap_is_at_least_the_first_receivable_epoch() {
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    let c = Ctx {
        lead: Lead::from_days(30 * 365),
        ..ctx(tip(900_000), Verb::Create)
    };
    let first = e.first_receivable_epoch(c.tip, c.lead).unwrap();
    assert!(first > 16, "{first}");
    assert_eq!(guard::sweep_cap(&e, &c).unwrap(), Some(first));
    assert_eq!(guard::swept_epochs(&e, 1, &c).unwrap(), vec![first]);
}

/// Spec §6: the open test of a marked row keeps its whole receivable range
/// (its consent bit covers it, and hand-out skips a consented row's open
/// test), the cap notwithstanding.
#[test]
fn pr32_guard_marked_open_full_range() {
    let e = ev(TRANSPOSED, hx(52_560), &["open off"]);
    let c = ctx(tip(1_200_000), Verb::Create);
    assert!(guard::sweep_cap(&e, &c).unwrap().unwrap() < 9_488);
    let marked = OwnMark::Marked {
        open_consent: false,
    };
    let v = guard::open_verdict(&e, 1, &c, marked).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines[1],
        "the @0 path opens within the short-delay threshold of the deposit, ≈ 2023-11-14: \
         epochs 0-9488"
    );
}

/// Spec §6: the writer's refusal of a range of more than 100,000 epochs
/// looks at E_s, not the cap (Δ = 4,000: about 124,700 epochs, cap 300).
#[test]
fn pr32_guard_range_refusal_looks_at_es() {
    let e = ev(LONG_SLEEP, hx(4_000), &["keep keep shift:+1"]);
    let c = ctx(tip(900_000), Verb::Create);
    assert!(guard::sweep_cap(&e, &c).unwrap().unwrap() < 1_000);
    for r in [
        guard::reorder_verdict(&e, 1, &c, false).map(|_| ()),
        guard::swept_epochs(&e, 1, &c).map(|_| ()),
    ] {
        assert!(
            matches!(r, Err(Error::GuardRangeTooLarge { slot: 1, epochs }) if epochs > 100_000),
            "{r:?}"
        );
    }
    let w = ev(OWNER_HEIR, hx(4_000), &["add-wait:4320 keep"]);
    assert!(guard::is_lockup(&w, 1).unwrap());
    assert!(matches!(
        guard::lockup_window_verdict(&w, 1, &c),
        Err(Error::GuardRangeTooLarge { slot: 1, .. })
    ));
}

/// Spec §6: an epoch past the cap meets the reorder test at hand-out, which
/// now refuses an inversion only for a later deposit unless
/// `--reorder-slot`: "the order of paths inverts for a deposit after
/// \<date\>: give `--reorder-slot` to hand it out"; the flag prints "deposit
/// before \<date\> or the order inverts". A marked row still only warns.
#[test]
fn pr32_guard_handout_refuses_past_cap() {
    let e = ev(LATE, hx(52_560), &["keep keep shift:+3"]);
    let c = ctx(tip(1_200_000), Verb::Create);
    assert_eq!(guard::sweep_cap(&e, &c).unwrap(), Some(22));
    // `create` passes: no epoch up to the cap inverts.
    assert_eq!(
        guard::reorder_verdict(&e, 1, &c, false).unwrap().outcome,
        Outcome::Pass
    );
    // Every epoch would: the order changes from epoch 26 on.
    let v = guard::reorder_verdict(&e, 1, &all(c), false).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(v.lines[1].contains("epochs 26-9485"), "{:?}", v.lines);
    // Hand-out at epoch 32, past the cap, for a deposit at the tip.
    let h = guard::reorder_handout(&e, 32, 1, c.tip, c.lead, false).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse);
    assert_eq!(h.flag(), Some("--reorder-slot"));
    let text = match h.apply(false) {
        Err(Error::Guardrail { text, .. }) => text,
        r => panic!("{r:?}"),
    };
    assert!(
        text.starts_with("slot 1, epoch 32: the order of paths changes\n"),
        "{text}"
    );
    assert!(
        text.contains(
            "\nthe order of paths inverts for a deposit after 2056-04-17: give `--reorder-slot` \
             to hand it out\n"
        ),
        "{text}"
    );
    assert!(text.ends_with("override: --reorder-slot"), "{text}");
    let given = h.apply(true).unwrap();
    assert_eq!(
        given.last().unwrap(),
        "deposit before 2056-04-17 or the order inverts"
    );
    assert!(
        !given.iter().any(|l| l.contains("give `--reorder-slot`")),
        "{given:?}"
    );
    assert!(
        !given.iter().any(|l| l.contains("already inverted")),
        "{given:?}"
    );
    // At or below the cap, nothing to refuse.
    for ep in [0, 22] {
        assert_eq!(
            guard::reorder_handout(&e, ep, 1, c.tip, c.lead, false)
                .unwrap()
                .outcome,
            Outcome::Pass
        );
    }
    // A marked row warns, as before.
    let m = guard::reorder_handout(&e, 32, 1, c.tip, c.lead, true).unwrap();
    assert_eq!(m.outcome, Outcome::Warn);
    assert_eq!(
        m.lines.last().unwrap(),
        "deposit before 2056-04-17 or the order inverts"
    );
}

/// Spec §6 (*default*, r116 I-3): with `--reorder-slot`, an inversion that
/// already holds at the given tip prints first "the order of paths is
/// already inverted for a deposit now: the \<keys\> path opens before the
/// \<keys\> path"; without the flag the refusal does not carry it.
#[test]
fn pr32_guard_handout_at_tip_line() {
    let e = ev(LONG_SLEEP, hx(52_560), &["keep keep shift:+1"]);
    // Tip 1,252,000: inside epoch 0's inverted deposits (1,250,000,
    // 1,255,680].
    let inside = tip(1_252_000);
    let h = guard::reorder_handout(&e, 0, 1, inside, m9_common::L30, false).unwrap();
    assert_eq!(h.outcome, Outcome::Refuse);
    let given = h.apply(true).unwrap();
    assert_eq!(
        given[0],
        "the order of paths is already inverted for a deposit now: the @1 path opens before \
         the @2 path"
    );
    assert_eq!(given[1], "slot 1, epoch 0: the order of paths changes");
    assert!(
        !given.iter().any(|l| l.starts_with("deposit before")),
        "{given:?}"
    );
    let Err(Error::Guardrail { text, .. }) = h.apply(false) else {
        panic!("refused")
    };
    assert!(!text.contains("already inverted"), "{text}");
    assert!(!text.contains("inverts for a deposit after"), "{text}");
    // A marked row warns without it.
    let m = guard::reorder_handout(&e, 0, 1, inside, m9_common::L30, true).unwrap();
    assert_eq!(m.outcome, Outcome::Warn);
    assert!(
        !m.lines.iter().any(|l| l.contains("already inverted")),
        "{:?}",
        m.lines
    );
    // A removal names the surviving path first, the removed one second
    // (LONG_SLEEP `off keep keep` at tip 900,000: the @1 path survives the
    // removal of the @0 path, which opened before it at slot 0).
    let r = ev(LONG_SLEEP, hx(52_560), &["off keep keep"]);
    let at = tip_at(900_000, m9_common::T0);
    let inv = guard::reorder_at(&r, 0, 1, at, m9_common::L30).unwrap();
    assert!(inv.iter().all(|i| i.removal && i.second == keys(&[0])));
    let h = guard::reorder_handout(&r, 0, 1, at, m9_common::L30, false).unwrap();
    assert_eq!(
        h.apply(true).unwrap()[0],
        "the order of paths is already inverted for a deposit now: the @1 path opens before \
         the @0 path"
    );
}

/// Spec §6: "when the cap stops no row, the flag warns
/// "`--check-all-epochs` changes nothing here"" — an epoch-less card (E_s
/// = 0) and a card with no row; without the flag, nothing.
#[test]
fn pr32_guard_check_all_epochs_noop_warning() {
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(20000))))",
        NONE,
        &["keep scale:1"],
    );
    let c = ctx(tip(900_000), Verb::Create);
    assert_eq!(guard::checked_line(&e, &c).unwrap(), None);
    assert_eq!(guard::check_all_noop_warning(&e, &c).unwrap(), None);
    assert_eq!(
        guard::check_all_noop_warning(&e, &all(c))
            .unwrap()
            .as_deref(),
        Some("`--check-all-epochs` changes nothing here")
    );
    let one = ev(OWNER_HEIR, hx(52_560), &[]);
    assert_eq!(
        guard::check_all_noop_warning(&one, &all(c))
            .unwrap()
            .as_deref(),
        Some(guard::CHECK_ALL_NOOP)
    );
}

/// Spec §6 "How far `create` checks": "The cap never binds ... on a card
/// whose only kind is time: the tip plus two horizons and 180 days lies past
/// 2038, where every time row ends, so e₂ reaches E_s" (spec PR 31/32
/// minors, PR 32 review N-2): no checked-to line, no capped row, and
/// `--check-all-epochs` warns that it changes nothing.
#[test]
fn pr32_guard_check_all_epochs_noop_time_only_card() {
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep keep"]);
    let c = ctx(tip_at(1_000_000, 1_900_000_000), Verb::Create);
    assert!(e.last_valid_epoch(1).is_some());
    assert_eq!(guard::capped_row(&e, 1, &c).unwrap(), None);
    assert_eq!(guard::checked_line(&e, &c).unwrap(), None);
    assert_eq!(guard::check_all_noop_warning(&e, &c).unwrap(), None);
    assert_eq!(
        guard::check_all_noop_warning(&e, &all(c))
            .unwrap()
            .as_deref(),
        Some(guard::CHECK_ALL_NOOP)
    );
}
