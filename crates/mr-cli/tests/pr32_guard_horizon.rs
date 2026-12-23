//! Spec PR 32 (the owner's rulings "Two horizons" and "Refuse at hand-out",
//! 2026-10-04) at the CLI: `create` and `upgrade` stop the reorder and
//! lock-up window sweeps at min(E_s, max(e_f, e₂)) and say so;
//! `--check-all-epochs`; `member` and `address` refuse a reorder that
//! inverts only for a later deposit without `--reorder-slot`; the kit notes'
//! consent lines.
//!
//! At the tests' tip (height 1,000,000) on a height axis anchored at
//! 1,260,000 with Δ = 52,560, e₂ is ⌊(1,000,000 + 2 · 10 · 58,440 + 28,800 −
//! 1,260,000) / 52,560⌋ + 1 = ⌊937,600 / 52,560⌋ + 1 = 18, and e_f = 0, so
//! every row is checked to epoch 18.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common as c13;
use mr_codec::corpus_m10a::SeedSpec;
use std::process::Output;

/// The long-sleep template (spec §10): the owner's recovery key after a
/// relative wait, the heir after a deadline. With `shift:+1` on the heir it
/// inverts for deposits near each epoch's deadline, at every epoch (0 …
/// 9,487).
const LONG_SLEEP: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";

/// The long-sleep template with the owner's recovery on a time `older()`
/// just under the 30-day lead (5,062 · 512 s): with `shift:+3` on the heir,
/// the order inverts only at late epochs, past the cap (the library row
/// `pr32_guard_handout_refuses_past_cap`).
const LATE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4199366)),and_v(v:pkh(@2),after(1260000)))))";

/// The line `create` prints at this file's tip.
const CHECKED_18: &str = "the reorder and lock-up window tests checked each row to epoch 18 (slot 0's earliest deadline there at block ";

const CHECKED_TAIL: &str = "); a later epoch is checked when `member` or `address` hands it out; `--check-all-epochs` checks every epoch to each row's last";

fn rows_file(name: &str, text: &str) -> String {
    scratch(&format!("pr32-{name}-{}.rows", std::process::id()), text)
}

/// `create <template>` on a Δ = 52,560 height axis with one row.
fn cr(template: &str, row: &str, name: &str) -> c13::Cr {
    let f = rows_file(name, &format!("{row}\n"));
    c13::Cr::new(template).table(&["--slots", &f]).with(&[
        "--delta-blocks",
        "52560",
        "--accept-set-end",
    ])
}

fn text(o: &Output) -> String {
    format!("{}\n{}", out(o), err(o)).replace("\r\n", "\n")
}

/// Spec §6 "How far `create` checks": a capped run refuses the reorder over
/// epochs e_f … c only, and with the flag prints "the reorder and lock-up
/// window tests checked each row to epoch <c> (slot 0's earliest deadline
/// there at block <H>, estimated between <e> and <l>); …" (W-14 stage 2:
/// the date band). D(18) = 2,206,080 is 1,206,080 blocks past the tip (the
/// tip's time 1,900,000,000): the band is that time plus 1,206,080 blocks at
/// 570 s and at 630 s, 2051-12-29 … 2054-04-15 (the one date at 540 s was
/// 2050-11-05).
#[test]
fn pr32_create_capped_line_and_range() {
    let c = cr(LONG_SLEEP, "keep keep shift:+1", "capped");
    let o = c.run();
    code(&o, 8);
    has(
        &o,
        "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-18, deposit-to-deadline gaps 4,320 to 10,000 blocks",
    );
    lacks(&o, "0-9487");
    lacks(&o, "checked each row to epoch");
    let o = c.with(&["--reorder-slot"]).run();
    code(&o, 0);
    let line =
        format!("{CHECKED_18}2,206,080, estimated between 2051-12-29 and 2054-04-15{CHECKED_TAIL}");
    assert!(out(&o).lines().any(|l| l.trim() == line), "{}", out(&o));
    lacks(&o, "changes nothing here");
}

/// Spec §6: `--check-all-epochs` restores the sweep to every row's E_s
/// (9,487 here) and prints no checked-to line.
#[test]
fn pr32_create_check_all_epochs_reaches_es() {
    let c = cr(LONG_SLEEP, "keep keep shift:+1", "all").with(&["--check-all-epochs"]);
    let o = c.run();
    code(&o, 8);
    has(
        &o,
        "the @1 path opens before the @2 path, which opens first at slot 0: epochs 0-9487, deposit-to-deadline gaps 4,320 to 10,000 blocks",
    );
    let o = c.with(&["--reorder-slot"]).run();
    code(&o, 0);
    lacks(&o, "checked each row to epoch");
    lacks(&o, "changes nothing here");
}

/// Spec §6: "when the cap stops no row, the flag warns
/// "`--check-all-epochs` changes nothing here"": a card with no row, and an
/// epoch-less card; neither prints the checked-to line.
#[test]
fn pr32_create_check_all_epochs_noop_warning() {
    let oh = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    let o = oh.clone().with(&["--check-all-epochs"]).run();
    code(&o, 0);
    has(&o, "`--check-all-epochs` changes nothing here");
    assert!(
        err(&o).contains("`--check-all-epochs` changes nothing here"),
        "a warning: {}",
        err(&o)
    );
    lacks(&o, "checked each row to epoch");
    let f = rows_file("epochless", "keep scale:1\n");
    let o = c13::Cr::new(c13::OLDER)
        .table(&["--slots", &f])
        .with(&["--check-all-epochs"])
        .run();
    code(&o, 0);
    has(&o, "`--check-all-epochs` changes nothing here");
    // Without the flag, no warning.
    let o = oh.run();
    code(&o, 0);
    lacks(&o, "changes nothing here");
}

/// TRACE flag row: `create --check-all-epochs` (spec §7 `create`).
#[test]
fn m13a_create_flag_check_all_epochs() {
    let c = cr(LONG_SLEEP, "keep keep shift:+1", "flag-create").with(&["--reorder-slot"]);
    let o = c.run();
    code(&o, 0);
    has(&o, CHECKED_18);
    let o = c.with(&["--check-all-epochs"]).run();
    code(&o, 0);
    lacks(&o, "checked each row to epoch");
}

/// Spec §6 "How far `create` checks": a row that inverts only past the cap
/// passes `create` without `--reorder-slot`; `member` and `address` at an
/// epoch past it refuse ("the order of paths inverts for a deposit after
/// <date>: give `--reorder-slot` to hand it out"), and with the flag print
/// "deposit before <date> or the order inverts".
#[test]
fn pr32_handout_refuses_past_cap() {
    let o = cr(LATE, "keep keep shift:+3", "late").run();
    code(&o, 0);
    has(&o, CHECKED_18);
    lacks(&o, "the order of paths changes");
    // The kit note: no consent today, checked to epoch 18.
    let notes = out(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert_eq!(
        l,
        "slot 1: a hand-out needs no consent, checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`"
    );
    let fx = Fx::new(LATE).rows(&["keep keep shift:+3"]);
    let all: Vec<&SeedSpec> = fx.owners.iter().collect();
    let sd = seeds_arg(&all);
    for verb in ["member", "address"] {
        let run = |extra: &[&str]| {
            let mut a = args(verb, &fx.strings(), &[]);
            a.extend(
                [
                    "--network",
                    "testnet",
                    "--height",
                    &TIP.0.to_string(),
                    "--time",
                    &TIP.1.to_string(),
                    "--epoch",
                    "30",
                    "--slot",
                    "1",
                    "--seeds",
                    &sd,
                    "--beyond-horizon",
                ]
                .iter()
                .map(|s| (*s).to_owned()),
            );
            if verb == "address" {
                a.extend(["--index".to_owned(), "0".to_owned()]);
            }
            a.extend(extra.iter().map(|s| (*s).to_owned()));
            mr(&a)
        };
        let o = run(&[]);
        code(&o, 8);
        has(&o, "slot 1, epoch 30: the order of paths changes");
        has(&o, "the order of paths inverts for a deposit after ");
        has(&o, ": give `--reorder-slot` to hand it out");
        has(&o, "override: --reorder-slot");
        let o = run(&["--reorder-slot"]);
        code(&o, 0);
        has(&o, "or the order inverts");
        has(&o, "deposit before ");
        lacks(&o, "give `--reorder-slot` to hand it out");
        lacks(&o, "already inverted");
        // At an epoch the cap covered, nothing to refuse.
        let mut a = args(verb, &fx.strings(), &[]);
        a.extend(
            [
                "--network",
                "testnet",
                "--height",
                "1000000",
                "--time",
                "1900000000",
                "--epoch",
                "1",
                "--slot",
                "1",
                "--seeds",
                &sd,
            ]
            .iter()
            .map(|s| (*s).to_owned()),
        );
        if verb == "address" {
            a.extend(["--index".to_owned(), "0".to_owned()]);
        }
        let o = mr(&a);
        code(&o, 0);
        lacks(&o, "the order of paths");
    }
}

/// Spec §6 (owner 22:41 "Refuse at hand-out"; *default* text r116 I-3): a
/// row whose order holds at the tip and inverts for a later deposit is
/// refused at hand-out without `--reorder-slot`; with the flag, an
/// inversion already at the tip prints first "the order of paths is already
/// inverted for a deposit now: …".
#[test]
fn pr32_handout_at_tip_line_under_reorder_slot() {
    let fx = Fx::new(LONG_SLEEP).rows(&["keep keep shift:+1"]);
    let all: Vec<&SeedSpec> = fx.owners.iter().collect();
    let sd = seeds_arg(&all);
    let run = |height: &str, extra: &[&str]| {
        let mut a = args("member", &fx.strings(), &[]);
        a.extend(
            [
                "--network",
                "testnet",
                "--height",
                height,
                "--time",
                "1900000000",
                "--epoch",
                "0",
                "--slot",
                "1",
                "--seeds",
                &sd,
            ]
            .iter()
            .map(|s| (*s).to_owned()),
        );
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        mr(&a)
    };
    // Tip 1,000,000: the order holds now and inverts later.
    let o = run("1000000", &[]);
    code(&o, 8);
    has(&o, "the order of paths inverts for a deposit after ");
    let o = run("1000000", &["--reorder-slot"]);
    code(&o, 0);
    lacks(&o, "already inverted");
    // Tip 1,252,000: inside epoch 0's inverted deposits (1,250,000,
    // 1,255,680]: the at-tip line first.
    let o = run("1252000", &["--reorder-slot"]);
    code(&o, 0);
    let t = err(&o).replace("\r\n", "\n");
    let at = t
        .find("the order of paths is already inverted for a deposit now: the @1 path opens before the @2 path")
        .unwrap_or_else(|| panic!("{t}"));
    let changes = t
        .find("slot 1, epoch 0: the order of paths changes")
        .unwrap_or_else(|| panic!("{t}"));
    assert!(at < changes, "{t}");
    let o = run("1252000", &[]);
    code(&o, 8);
    lacks(&o, "already inverted");
}

/// Spec §7 `create` (kit notes): a row whose order changes at the first
/// receivable epoch for a later deposit needs `--reorder-slot` at hand-out;
/// a capped row's line ends ", checked to epoch <c>; a later epoch is
/// checked at hand-out, which may then need `--reorder-slot`".
#[test]
fn pr32_create_kit_note_checked_to_epoch() {
    let o = cr(LONG_SLEEP, "keep keep shift:+1", "kit")
        .with(&["--reorder-slot"])
        .run();
    code(&o, 0);
    let notes = out(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert_eq!(
        l,
        "slot 1: a hand-out needs `--reorder-slot`, which the card does not record, checked to epoch 18; a later epoch is checked at hand-out"
    );
    // Slot 0 runs no sweep: no suffix.
    let l0 = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 0: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert!(!l0.contains("checked to epoch"), "{l0}");
    // With `--check-all-epochs`, no suffix.
    let o = cr(LONG_SLEEP, "keep keep shift:+1", "kit-all")
        .with(&["--reorder-slot", "--check-all-epochs"])
        .run();
    code(&o, 0);
    lacks(&o, "checked to epoch");
}

/// Spec §7 `create` (kit notes): on a lock-up row created without
/// `--lockup-no-window`, the suffix adds ", or refuse for a short lock-up
/// window; the `mr1` specification's §7a step (2) says what to do".
#[test]
fn pr32_create_kit_note_lockup_suffix() {
    let o = cr(c13::OH, "add-wait:1000 keep", "lockup")
        .with(&["--lockup-slot"])
        .run();
    code(&o, 0);
    let notes = text(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert!(
        l.ends_with(
            ", checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`, or refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
        ),
        "{l}"
    );
}

/// Spec §7 `create` (kit notes, spec PR 37, r135 M-4): the suffix is for
/// "a lock-up row whose window `create` passed, `--lockup-no-window` given
/// or not", so a run that gives the flag with no need adds it too (this
/// retires `pr32_create_kit_note_lockup_suffix_not_with_no_window_flag`,
/// the literal reading of the old words).
#[test]
fn pr37_create_kit_note_lockup_suffix_with_no_window_flag() {
    let o = cr(c13::OH, "add-wait:1000 keep", "lockup-nw")
        .with(&["--lockup-slot", "--lockup-no-window"])
        .run();
    code(&o, 0);
    let notes = text(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert!(
        l.ends_with(
            ", checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`, or refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
        ),
        "{l}"
    );
}

/// TRACE flag row: `upgrade --check-all-epochs` (spec §7 `upgrade`: it
/// takes `create`'s flags): the refusal's range reaches E_s, and the
/// checked-to line is printed only without it.
#[test]
fn m13b_upgrade_flag_check_all_epochs() {
    let f = rows_file("upgrade", "keep keep shift:+1\n");
    let mut u = m13b_common::Up::new(LONG_SLEEP);
    u.axis = vec![
        "--delta-blocks".into(),
        "52560".into(),
        "--accept-set-end".into(),
    ];
    let u = u.table(&["--slots", &f]);
    let o = u.run();
    code(&o, 8);
    has(&o, "which opens first at slot 0: epochs 0-18, ");
    let o = u.clone().with(&["--check-all-epochs"]).run();
    code(&o, 8);
    has(&o, "which opens first at slot 0: epochs 0-9487, ");
    let o = u.clone().with(&["--reorder-slot"]).run();
    code(&o, 0);
    has(&o, CHECKED_18);
    let o = u.with(&["--reorder-slot", "--check-all-epochs"]).run();
    code(&o, 0);
    lacks(&o, "checked each row to epoch");
}

/// Spec §7 `create` (kit notes, r116 M-5): a row whose order of paths
/// changes only at later epochs adds "at epochs <ranges> the order of paths
/// changes, and a hand-out there needs `--reorder-slot`", the epochs merged
/// as the refusal merges them, reading "needs no consent at present" when it
/// needs nothing else. [`LATE`] with `shift:+1` inverts from epoch 5 (the
/// heir's deadline more than about 9Δ past the tip), within the cap.
#[test]
fn pr32_create_kit_note_later_epochs() {
    let o = cr(LATE, "keep keep shift:+1", "later")
        .with(&["--reorder-slot"])
        .run();
    code(&o, 0);
    has(&o, "which opens first at slot 0: epochs 5-18, ");
    let notes = out(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert_eq!(
        l,
        "slot 1: a hand-out needs no consent at present; at epochs 5-18 the order of paths changes, and a hand-out there needs `--reorder-slot`, checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`"
    );
}

/// Spec §7 `create` (kit notes, spec PR 37, r135 M-4): "a row whose window
/// `create` refused needs `--lockup-no-window` already and has no lock-up
/// suffix". The row's owner waits 9,900 blocks against the heir's 10,000, so
/// its window is under the lead at every epoch; the run gives the flag, and
/// the row's note keeps "checked to epoch" but not the window's remedy
/// (review PR 37/38 M-2 (b)).
#[test]
fn pr37_create_kit_note_lockup_no_suffix_when_window_refused() {
    let o = cr(LONG_SLEEP, "add-wait:9900 keep keep", "lockup-refused")
        .with(&["--lockup-slot", "--lockup-no-window", "--reorder-slot"])
        .run();
    code(&o, 0);
    let notes = text(&o);
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert!(l.contains("`--lockup-no-window`"), "{l}");
    assert!(l.contains(", checked to epoch "), "{l}");
    assert!(!l.contains("or refuse for a short lock-up window"), "{l}");
}
