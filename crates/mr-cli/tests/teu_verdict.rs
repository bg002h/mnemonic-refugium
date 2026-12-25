//! FIX thief-ever-urgent (errata E103): the rows of TRACE section "FIX
//! thief-ever-urgent (errata E103)". Any opening of the thief's keys `T_c`,
//! at any height or time, makes `mr lost-or-stolen`'s verdict urgent (owner
//! ruling 2026-11-24: "If a thief could ever at any time spend the coins,
//! moving those coins is urgent"). Every card and run here is on signet.

use crate::fj1_common::*;
use crate::fj3_common::*;
use std::process::Output;

/// Fixture OT's block (`sec_tl_mtp.rs`): C's path opens at time
/// 1,900,000,000 (= T).
const OT_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1900000000))))\nslots none\ndelta-seconds 31536000";

/// Fixture FF's block: C's path opens at height 1,500,000 (H + 500,000
/// blocks, about 9.5 years).
const FF_BLOCK: &str =
    "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1500000))))\nslots none\ndelta-blocks 52560";

/// Fixture MM's block: B and C sign together, no path either signs alone
/// (the thief's keys have no opening at any height or time).
const MM_BLOCK: &str = "template wsh(multi(2,@0,@1))\nslots none";

/// A two-seat card over `blocks` on signet (`--seat-map B,C`, records
/// B0r0 and C1r0, roles alice creator B and bob heir C), `extra` appended.
fn card(blocks: &[&str], extra: &[&str]) -> Made {
    let mut a = s(&["--shapes", &shapes(blocks), "--seat-map", "B,C", "--keys"]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    a.extend(s(extra));
    a.extend(s(&["--network", "signet"]));
    create(&a)
}

/// `mr lost-or-stolen` over `c` with `items`, on signet, at tip
/// (`height`, `time`).
fn run(c: &Made, items: &str, height: i64, time: i64) -> Output {
    let mut a = los_args(&[c], items);
    a.extend(s(&["--network", "signet", "--height"]));
    a.push(height.to_string());
    a.push("--time".to_owned());
    a.push(time.to_string());
    los_raw(&a)
}

const WHAT: &str = "the signer holding C";

/// The journal line (errata E103, owner ruling 2026-11-24) that follows
/// every EMERGENCY verdict line.
const JOURNAL: &str = "If you do not sweep today, write in your journal why, and when you will.";

/// The checks every urgent row shares: exit 0, the verdict line `first`
/// once, the journal line right after it once, the line after that
/// `next`, no "Not an emergency" line.
fn urgent(o: &Output, first: &str, next: &str) {
    exit(o, 0);
    h_at(o, first);
    assert_eq!(o_after(o, first), JOURNAL, "{}", out(o));
    assert_eq!(h_count(o, JOURNAL), 1, "{}", out(o));
    assert_eq!(o_after(o, JOURNAL), next, "{}", out(o));
    assert_eq!(h_count(o, "Not an emergency"), 0, "{}", out(o));
}

#[test]
fn teu_verdict_time_lock_one_second_ahead() {
    let c = card(&[OT_BLOCK], &["--accept-set-end"]);
    let o = run(&c, "signer@1 --held @0", H, T - 1);
    urgent(
        &o,
        &format!(
            "EMERGENCY. Whoever holds {WHAT} can spend shape 0 at time 1,900,000,000 (≈ 2030-03-17) without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
        ),
        "sweep order: shape 0",
    );
}

#[test]
fn teu_verdict_height_lock_tip_plus_one() {
    let c = card(&[NA_BLOCKS[0]], &[]);
    let o = run(&c, "signer@1 --held @0", 1_000_999, T);
    urgent(
        &o,
        &format!(
            "EMERGENCY. Whoever holds {WHAT} can spend shape 0 at height 1,001,000 without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
        ),
        "sweep order: shape 0",
    );
}

#[test]
fn teu_verdict_far_future_height_lock() {
    let c = card(&[FF_BLOCK], &[]);
    let o = run(&c, "signer@1 --held @0", H, T);
    urgent(
        &o,
        &format!(
            "EMERGENCY. Whoever holds {WHAT} can spend shape 0 at height 1,500,000 without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
        ),
        "sweep order: shape 0",
    );
}

#[test]
fn teu_verdict_both_locks_opening() {
    let c = card(&[O_BOTH_BLOCK], &[]);
    let o = run(&c, "signer@1 --held @0", H, T);
    urgent(
        &o,
        &format!(
            "EMERGENCY. Whoever holds {WHAT} can spend shape 0 at height 1,001,000, and 52,560 blocks (328 to 402 days) after each deposit without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
        ),
        "sweep order: shape 0",
    );
}

#[test]
fn teu_verdict_further_shapes_open_later() {
    let c = card(&[FF_BLOCK, NA_BLOCKS[0]], &[]);
    let o = run(&c, "signer@1 --held @0", H, T);
    urgent(
        &o,
        &format!(
            "EMERGENCY. Whoever holds {WHAT} can spend shape 1 at height 1,001,000 without anyone else: C alone meets its threshold. Sweep shape 1 now, before it opens to them."
        ),
        "Shape 0 opens to them at height 1,500,000.",
    );
    assert_eq!(
        o_after(&o, "Shape 0 opens to them at height 1,500,000."),
        "sweep order: shape 1 and shape 0",
        "{}",
        out(&o)
    );
    assert_eq!(h_count(&o, "Shape 1 opens to them"), 0, "{}", out(&o));
}

#[test]
fn teu_verdict_no_thief_path_stays_calm() {
    let c = card(&[MM_BLOCK], &[]);
    let o = run(&c, "signer@1 --held @0", H, T);
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("Not an emergency today. Whoever holds {WHAT} cannot spend any shape alone."),
    );
    assert_eq!(h_count(&o, "EMERGENCY"), 0, "{}", out(&o));
    assert_eq!(h_count(&o, JOURNAL), 0, "{}", out(&o));
    assert_eq!(h_count(&o, "Shape 0 opens to them"), 0, "{}", out(&o));
}

#[test]
fn delayed_holder_gets_an_actionable_urgent_verdict() {
    let block = "template wsh(or_i(and_v(v:pk(@0),after(1600000)),and_v(v:pk(@1),after(1500000))))\nslots none\ndelta-blocks 52560";
    let c = card(&[block], &[]);
    let open = card(&[FF_BLOCK], &[]);
    // Their path first, the holder's own path first, and no seed held while the
    // creator's path is open today: the line is true and urgent in each.
    for (c, items) in [
        (&c, "signer@1 --held @0"),
        (&c, "signer@0 --held @1"),
        (&open, "signer@1 --held none"),
    ] {
        let o = run(c, items, H, T);
        exit(&o, 0);
        let text = out(&o);
        assert!(text.contains("you cannot sweep shape 0 now"), "{text}");
        assert!(
            text.contains(
                "alone meets its threshold. You cannot sweep all of shape 0 now with the seeds you hold: follow the sweep instructions for shape 0 below and move it as soon as they allow, before it opens to them if possible."
            ),
            "{text}"
        );
        assert!(!text.contains("may open first"), "{text}");
        assert!(text.contains(JOURNAL), "{text}");
    }
}
