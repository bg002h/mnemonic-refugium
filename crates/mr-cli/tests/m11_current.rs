//! M11 rows for `mr current` (spec §7 `current`; §6 own-wallet rows and
//! the heir's scan; §7 the 2038 tip; §7a I1 same-slot migration).
//!
//! Every card is built from public test seeds (see `m11_common`); `current`
//! takes no key, so no test passes a seed.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use mr_codec::{Network, tip};
use std::process::Output;

/// Owner @0 at once, heir @1 at a height deadline (1,260,000 + 52,560·e).
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// The same at a time deadline.
const OH_TIME: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
/// A height deadline for @1 and a time deadline for @2.
const MIX: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(1950000000)))))";
/// @1 after 52,560 blocks from each deposit, @2 at a deadline.
const THREE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
/// A hot seat @2 after 144 blocks.
const HOT: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),older(144)))))";
/// Δ_time = 15,778,800 s (half a year).
const TIME_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: Some(15_778_800),
    anchor_height: None,
    anchor_time: None,
};
const MIX_AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(15_778_800),
    anchor_height: None,
    anchor_time: None,
};
/// A tip past 2038-01-19 (0x7FFF_FFFF), with a height consistent with it
/// at 10 minutes a block from [`TIP`].
const TIP_2038: (i64, i64) = (1_500_000, 2_200_000_000);
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

const ENDED_2038: &str = "every time lock of this set is before the tip; the set's time members ended 2038-01-19, §5; move the funds to a new set on new origin paths";
const HEIR_SCAN: &str =
    "an heir's default scan will not find this; tell them to use `--horizon` or `--exhaustive`";

/// `mr current <card> --network <fx's> --height --time <tip> <rest>`.
fn current_at(fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let mut a = args("current", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        fx.network.to_string(),
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `current` at [`TIP`] (or [`MAIN_TIP`] on mainnet).
fn current(fx: &Fx, rest: &[&str]) -> Output {
    let t = if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    };
    current_at(fx, t, rest)
}

fn oh(rows: &[&str]) -> Fx {
    Fx::new(OH).rows(rows)
}

fn time_card() -> Fx {
    Fx::new(OH_TIME).axis(TIME_AXIS)
}

fn marked(consent: bool, fx: Fx) -> Fx {
    let mut fx = fx;
    let n = fx.rows.len();
    fx.own_wallet = Some(vec![
        OwnMark::Marked {
            open_consent: consent,
        };
        n
    ]);
    fx
}

fn answer(o: &Output, s: usize, e: u64) {
    has(o, &format!("slot {s}: epoch {e}\n"));
}

// ---- flags ------------------------------------------------------------------

#[test]
fn m11_current_flag_card() {
    let o = current(&oh(&[]), &["--lead", "1y"]);
    code(&o, 0);
    answer(&o, 0, 0);
    // A chunked card: every string, in order.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    assert!(fx.strings().len() > 1);
    let o = current(&fx, &["--lead", "1y"]);
    code(&o, 0);
    answer(&o, 0, 0);
    // Not an mr1 string: a usage error; no card at all, too.
    code(
        &mr(&[
            "current", "5", "--lead", "1y", "--height", "1", "--time", "1",
        ]),
        2,
    );
    code(
        &mr(&["current", "--lead", "1y", "--height", "1", "--time", "1"]),
        64,
    );
}

#[test]
fn m11_current_flag_height() {
    // Lead 5 years (292,200 blocks at 9 minutes): 1,312,560 at epoch 1 from
    // 1,000,000; 1,417,680 at epoch 3 from 1,100,000.
    let fx = oh(&[]);
    answer(&current(&fx, &["--lead", "5y"]), 0, 1);
    let o = current_at(&fx, (1_100_000, TIP.1), &["--lead", "5y"]);
    code(&o, 0);
    answer(&o, 0, 3);
    let mut a = args(
        "current",
        &fx.strings(),
        &["--lead", "5y", "--time", "1900000000"],
    );
    a.extend(testnet());
    code(&mr(&a), 64);
}

#[test]
fn m11_current_flag_time() {
    // A time card: 1y from 1,900,000,000 is epoch 0 (1,950,000,000); from
    // 1,950,000,000 it needs 1,981,557,600, epoch 2.
    let fx = time_card();
    answer(&current(&fx, &["--lead", "1y"]), 0, 0);
    let o = current_at(&fx, (TIP.0, 1_950_000_000), &["--lead", "1y"]);
    code(&o, 0);
    answer(&o, 0, 2);
    let mut a = args(
        "current",
        &fx.strings(),
        &["--lead", "1y", "--height", "1000000"],
    );
    a.extend(testnet());
    code(&mr(&a), 64);
}

#[test]
fn m11_current_flag_lead() {
    let fx = oh(&[]);
    answer(&current(&fx, &["--lead", "1y"]), 0, 0);
    answer(&current(&fx, &["--lead", "5y"]), 0, 1);
    // Weeks, days and hours; days also bare.
    answer(&current(&fx, &["--lead", "260w"]), 0, 1);
    answer(&current(&fx, &["--lead", "1826d"]), 0, 1);
    answer(&current(&fx, &["--lead", "1826"]), 0, 1);
    answer(&current(&fx, &["--lead", "43824h"]), 0, 1);
    // No default; a malformed duration is a usage error.
    code(&current(&fx, &[]), 64);
    for bad in ["2x", "y", "-1y", "1.y", ""] {
        code(&current(&fx, &["--lead", bad]), 64);
    }
}

#[test]
fn m11_current_flag_slot() {
    // Slot 1 is shifted one epoch later: lead 5 years is met at epoch 0.
    let fx = oh(&["keep shift:+1"]);
    let o = current(&fx, &["--lead", "5y", "--slot", "1"]);
    code(&o, 0);
    answer(&o, 1, 0);
    lacks(&o, "slot 0: epoch");
    // Slot 0 by default.
    answer(&current(&fx, &["--lead", "5y"]), 0, 1);
    code(&current(&fx, &["--lead", "5y", "--slot", "2"]), 2);
}

#[test]
fn m11_current_flag_min_lead() {
    // The time card's last epoch is 12 (2,139,345,600): 2,770 days from
    // the tip. At a minimum lead above that, the slot has ended.
    let fx = time_card();
    let o = current(&fx, &["--lead", "10y", "--min-lead", "3000d"]);
    code(&o, 8);
    has(
        &o,
        &format!(
            "this slot ends at {}; move to a new set on new origin paths, §4",
            tip::format_date(2_139_345_600)
        ),
    );
    lacks(&o, "a lead of at most");
    // At the default 30 days, the lead-only refusal instead.
    let o = current(&fx, &["--lead", "10y"]);
    code(&o, 8);
    has(&o, "a lead of at most 2,770 days still reaches epoch 12");
    code(&current(&fx, &["--lead", "10y", "--min-lead", "x"]), 64);
}

#[test]
fn m11_current_flag_beyond_horizon() {
    // Lead 12 years needs epoch 9; e_hi at the tip less 180 days is 7.
    let fx = oh(&[]);
    let o = current(&fx, &["--lead", "12y"]);
    code(&o, 0);
    answer(&o, 0, 7);
    lacks(&o, HEIR_SCAN);
    let o = current(&fx, &["--lead", "12y", "--beyond-horizon"]);
    code(&o, 0);
    answer(&o, 0, 9);
    has(&o, HEIR_SCAN);
    lacks(&o, "the most the heir's default scan covers");
}

#[test]
fn m11_current_flag_accept_tip() {
    // Mainnet: a height 50,000 blocks off its time is refused.
    let fx = oh(&[]).network(Network::Main);
    let bad = (MAIN_TIP.0 + 50_000, MAIN_TIP.1);
    let o = current_at(&fx, bad, &["--lead", "1y"]);
    code(&o, 8);
    lacks(&o, "slot 0: epoch");
    let o = current_at(&fx, bad, &["--lead", "1y", "--accept-tip"]);
    code(&o, 0);
    answer(&o, 0, 0);
}

// ---- the answer ---------------------------------------------------------------

#[test]
fn m11_current_algorithm() {
    // An `open` lock is ignored (the slot then measures D_k(e)), a lock a
    // negative shift clamps still counts: slot 1 opens @1's lock, slot 2
    // shifts it 24 epochs earlier (clamped at its minimum until epoch 24),
    // slot 3 three epochs earlier.
    let fx = oh(&["keep open", "keep shift:-24", "keep shift:-3"]);
    answer(&current(&fx, &["--lead", "5y", "--slot", "1"]), 1, 1);
    let o = current(&fx, &["--lead", "1y", "--slot", "2", "--beyond-horizon"]);
    code(&o, 0);
    answer(&o, 2, 21);
    // 1,260,000 + 52,560·(e − 3) ≥ 1,292,200 first at e = 4.
    answer(&current(&fx, &["--lead", "5y", "--slot", "3"]), 3, 4);
    answer(&current(&fx, &["--lead", "1y", "--slot", "3"]), 3, 0);
}

#[test]
fn m11_current_branch_only_print() {
    let fx = oh(&["keep open"]);
    let o = current(&fx, &["--lead", "5y", "--slot", "1"]);
    code(&o, 0);
    answer(&o, 1, 1);
    has(&o, "the epoch then changes only the branch");
    lacks(&current(&fx, &["--lead", "5y"]), "changes only the branch");
}

#[test]
fn m11_current_capped_ehi() {
    // Slot 1, three epochs earlier: lead 10 years needs epoch 10; e_hi is
    // 7, where the lock is 1,470,240, 470,240 blocks (8.0 years) away.
    let fx = oh(&["keep shift:-3"]);
    let o = current(&fx, &["--lead", "10y", "--slot", "1"]);
    code(&o, 0);
    answer(&o, 1, 7);
    has(
        &o,
        "lead 8.0 years: the most the heir's default scan covers",
    );
    answer(
        &current(&fx, &["--lead", "10y", "--slot", "1", "--beyond-horizon"]),
        1,
        10,
    );
}

#[test]
fn m11_current_ehi_cap_print() {
    // Epoch 7's lock is 1,627,920: 627,920 blocks, 10.7 years at 9 minutes.
    let o = current(&oh(&[]), &["--lead", "12y"]);
    code(&o, 0);
    has(
        &o,
        "lead 10.7 years: the most the heir's default scan covers",
    );
}

#[test]
fn m11_current_ends_within_heir_scan_refused() {
    // Slot 1 shifted 24 epochs earlier: at e_hi = 7 its lock is still
    // before the tip, below the 30-day minimum lead.
    let fx = oh(&["keep shift:-24"]);
    let o = current(&fx, &["--lead", "1y", "--slot", "1"]);
    code(&o, 8);
    has(
        &o,
        "within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is none): move to a new set",
    );
    lacks(&o, "slot 1: epoch");
}

#[test]
fn m11_current_lead_unmet_longest_lead() {
    let o = current(&time_card(), &["--lead", "10y"]);
    code(&o, 8);
    has(
        &o,
        "no epoch of slot 0 meets lead 10y; a lead of at most 2,770 days still reaches epoch 12",
    );
    lacks(&o, "this slot ends at");
    // The printed lead is met.
    for back in ["2770d", "2,770d"] {
        let o = current(&time_card(), &["--lead", back]);
        code(&o, 0);
        answer(&o, 0, 12);
    }
}

#[test]
fn m11_current_slot_ended_refused() {
    let o = current(&time_card(), &["--lead", "3000d", "--min-lead", "3000d"]);
    code(&o, 8);
    has(
        &o,
        &format!(
            "this slot ends at {}; move to a new set on new origin paths, §4",
            tip::format_date(2_139_345_600)
        ),
    );
}

#[test]
fn m11_current_epochless() {
    let fx = Fx::new("wsh(multi(2,@0,@1,@2))");
    for lead in ["1y", "50y"] {
        let o = current(&fx, &["--lead", lead]);
        code(&o, 0);
        answer(&o, 0, 0);
        has(&o, "one epoch (no delta): every slot is at epoch 0");
    }
}

#[test]
fn m11_current_no_compromised() {
    let mut fx = Fx::new(HOT);
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[2] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    code(&current(&fx, &["--lead", "1y", "--compromised"]), 64);
    let o = current(&fx, &["--lead", "1y"]);
    code(&o, 0);
    lacks(&o, "--compromised");
    lacks(&o, "hot child");
}

// ---- own-wallet rows and I1 ------------------------------------------------------

#[test]
fn m11_current_marked_rows() {
    // Without --slot: slot 0 and each marked row.
    let fx = marked(false, oh(&["keep shift:+1"]));
    let o = current(&fx, &["--lead", "5y"]);
    code(&o, 0);
    answer(&o, 0, 1);
    has(&o, "wallet at slot 1: epoch 0\n");
    // With --slot, that slot only.
    let o = current(&fx, &["--lead", "5y", "--slot", "1"]);
    answer(&o, 1, 0);
    lacks(&o, "wallet at slot");
    lacks(&o, "slot 0: epoch");
    // An unmarked row is not answered.
    lacks(
        &current(&oh(&["keep shift:+1"]), &["--lead", "5y"]),
        "wallet at slot",
    );
}

#[test]
fn m11_current_i1_same_slot() {
    // Every row migrates to the same slot of the new epoch …
    let o = current(&oh(&["keep shift:+1"]), &["--lead", "5y", "--slot", "1"]);
    code(&o, 0);
    has(
        &o,
        // Epoch 0 has nothing older (errata E51 "fix-list Minors and Nits").
        "epoch 0 is the card's first: funds at slot 1 have no older epoch to migrate from; every row keeps its slot, and only an open row's funds go to slot 0 (§7a)",
    );
    // … and only an open row's go to slot 0.
    let o = current(&oh(&["keep open"]), &["--lead", "5y", "--slot", "1"]);
    code(&o, 0);
    has(
        &o,
        "slot 1 is an open row at epoch 1: its funds migrate to slot 0 (§7a)",
    );
    lacks(&o, "migrate to slot 1");
}

#[test]
fn m11_current_i1_ownwallet_same_slot() {
    // A marked row keeps its slot, open or not: its mark consented.
    let fx = marked(true, oh(&["keep open"]));
    let o = current(&fx, &["--lead", "5y"]);
    code(&o, 0);
    has(&o, "wallet at slot 1: epoch 1\n");
    has(&o, "funds at slot 1 migrate to slot 1 of epoch 1");
    lacks(&o, "its funds migrate to slot 0");
}

// ---- relative locks ------------------------------------------------------------

#[test]
fn m11_current_print_older_paths() {
    // older(52560) at 9 minutes: 28,382,400 s, 328 days (rounded down).
    let o = current(&Fx::new(THREE), &["--lead", "300d"]);
    code(&o, 0);
    has(
        &o,
        "path @1 opens 52,560 blocks (328 to 402 days) after each deposit confirms: spend or refresh each UTXO before then (§7a)",
    );
    lacks(&o, "before your lead");
    lacks(&o, "path @2 opens about");
}

#[test]
fn m11_current_older_below_lead_warn() {
    let o = current(&Fx::new(THREE), &["--lead", "1y"]);
    code(&o, 0);
    has(
        &o,
        "if this is an heir's path: at slot 0, path @1 opens 52,560 blocks (328 to 402 days) after each deposit, before your lead of 1y: use a to-deadline row (§10) or refresh each UTXO within 52,560 blocks (328 to 402 days)",
    );
    // The exact wait, not the rounded-down days: 328 days 12 hours is above
    // a 328-day lead.
    lacks(
        &current(&Fx::new(THREE), &["--lead", "328d"]),
        "before your lead",
    );
    // Under one hour: "at once".
    let o = current(
        &Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(6))))"),
        &["--lead", "1y"],
    );
    code(&o, 0);
    has(
        &o,
        "if this is an heir's path: at slot 0, path @1 opens 6 blocks (54 to 66 minutes) after each deposit, before your lead of 1y: use a to-deadline row (§10) or refresh each UTXO at once",
    );
}

#[test]
fn m11_current_older_hours_form() {
    // older(144): 77,760 s, 21 hours; older(6): 3,240 s.
    let o = current(&Fx::new(HOT), &["--lead", "1y"]);
    code(&o, 0);
    has(
        &o,
        "path @2 opens 144 blocks (21 to 27 hours) after each deposit confirms",
    );
    let o = current(
        &Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(6))))"),
        &["--lead", "1y"],
    );
    code(&o, 0);
    has(
        &o,
        "path @1 opens 6 blocks (54 to 66 minutes) after each deposit confirms: spend or refresh each UTXO before then (§7a)",
    );
    lacks(&o, "0 days");
    lacks(&o, "about less");
}

// ---- tips past 2038 --------------------------------------------------------------

#[test]
fn m11_current_vec_tip_2038_height_card() {
    // 1,500,000 + 1y (58,440 blocks) needs 1,558,440: epoch 6 (1,575,360).
    let o = current_at(&oh(&[]), TIP_2038, &["--lead", "1y"]);
    code(&o, 0);
    has(
        &o,
        &tip::tip_line(mr_codec::eval::Tip {
            height: TIP_2038.0,
            time: TIP_2038.1,
        }),
    );
    answer(&o, 0, 6);
    lacks(&o, "2038-01-19");
}

#[test]
fn m11_current_time_members_ended_2038() {
    // Slot 0 carries @2's time lock; marked slot 1 switches it off and
    // answers on its height lock alone.
    let fx = marked(false, Fx::new(MIX).axis(MIX_AXIS).rows(&["keep keep off"]));
    let o = current_at(&fx, TIP_2038, &["--lead", "1y"]);
    code(&o, 0);
    has(&o, &format!("slot 0: {ENDED_2038}"));
    lacks(&o, "slot 0: epoch");
    has(&o, "wallet at slot 1: epoch 6\n");
}

#[test]
fn m11_current_vec_tip_2038_time_card() {
    let o = current_at(&time_card(), TIP_2038, &["--lead", "1y"]);
    code(&o, 1);
    has(&mr(&["current", "--help"]), "Exit bits: 1 mismatch,");
    has(&o, &format!("slot 0: {ENDED_2038}"));
    lacks(&o, "slot 0: epoch");
}

/// Spec §17 *Rows*, item 3 rows 1 and 2, item 2 (point 5): a block wait
/// under one hour prints its block count and range, advises "at once" at
/// N from 1 to 6, and past that "within <W>".
#[test]
fn e88_current_short_block_wait_at_once() {
    let o = current(
        &Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(6))))"),
        &["--lead", "1y"],
    );
    code(&o, 0);
    has(
        &o,
        "path @1 opens 6 blocks (54 to 66 minutes) after each deposit confirms: spend or refresh each UTXO before then (§7a)",
    );
    has(
        &o,
        "path @1 opens 6 blocks (54 to 66 minutes) after each deposit, before your lead of 1y: use a to-deadline row (§10) or refresh each UTXO at once",
    );
    // One block more: 7 x 540 s is over an hour, so the advice is a range.
    let o = current(
        &Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(7))))"),
        &["--lead", "1y"],
    );
    code(&o, 0);
    has(&o, "refresh each UTXO within 7 blocks (1 to 2 hours)");
}

/// Spec §7 `current` (E90, ruling R2): a height lock at or below `--height`
/// is past and meets no lead, `--lead 0 --min-lead 0` included, so
/// `current` never answers an epoch `address --min-lead 0` refuses as past;
/// a time lock equal to `--time` still meets lead 0 (BIP 113).
#[test]
fn m11_current_height_lock_at_tip_past() {
    let zero = ["--lead", "0", "--min-lead", "0"];
    let fx = Fx::new(OH);
    // At tip 1,260,000 = D(0), epoch 0's lock is past: epoch 1 (1,312,560).
    answer(&current_at(&fx, (1_260_000, TIP.1), &zero), 0, 1);
    // One block earlier, epoch 0's lock is one block ahead: it meets lead 0.
    answer(&current_at(&fx, (1_259_999, TIP.1), &zero), 0, 0);
    // A time lock equal to `--time` meets lead 0 (unchanged).
    answer(
        &current_at(&time_card(), (TIP.0, 1_950_000_000), &zero),
        0,
        0,
    );
}
