//! `export`'s recovery ranges per shape (spec §3 *Shapes*, §7 *Recovery*):
//! a card whose shape 0 has no epoch axis and whose shape 1 has one, and a
//! card whose shape 1 ends after shape 0. Signet, FX1's children B and D.
//!
//! The shape ids (`ee808bcf`, `7aeaaca2`, `b48671c2`) and card ids
//! (`69551ad5`, `c8440e9d`) derive from FX1's D, so walk 2b (W-14 stage 1)
//! moved them; the spec prints none of them: each was measured on the stage
//! 1 code from these tests' own `export` output.

use std::process::Output;
use std::sync::OnceLock;

use mr_codec::Network;

use crate::m11_common::{code, err, mr, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{self, FX1, Journey};

const NET: &str = "signet";
const OLDER: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))\nslots none\n";
const AFTER_1Y: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\ndelta-blocks 52560\nslots none\n";
const AFTER_6M: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\ndelta-blocks 26280\nslots none\n";

/// `create` on signet with `blocks` as the shapes file: the card's strings.
fn mint(blocks: &[&str]) -> Vec<String> {
    let mut j = Journey {
        shapes_file: Some(blocks.join("\n")),
        ..root_fixtures::j1()
    };
    j.keys_from_children(Network::Signet, "");
    let o = run_with_stdin(&j.create_args(NET, false), "");
    code(&o, 0);
    card_strings(&o)
}

/// Shape 0 with no epoch axis, shape 1 with Δ = 52,560 blocks.
fn mixed() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&[OLDER, AFTER_1Y]))
}

/// Shape 0 with Δ = 52,560 blocks, shape 1 with no epoch axis.
fn swapped() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&[AFTER_1Y, OLDER]))
}

/// Shape 0 with Δ = 52,560 blocks (last valid epoch 9,488), shape 1 with
/// Δ = 26,280 (last valid epoch 18,977).
fn two_axes() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&[AFTER_1Y, AFTER_6M]))
}

/// `mr <verb> <card> --network signet --seeds "<B>,<D>" <extra>`.
fn run(verb: &str, card: &[String], extra: &[&str]) -> Output {
    let seeds = format!(
        "{},{}",
        &*root_fixtures::child_seed(&FX1, 'B', Network::Signet, "", "").words_text(),
        &*root_fixtures::child_seed(&FX1, 'D', Network::Signet, "", "").words_text()
    );
    let mut a: Vec<String> = vec![verb.to_owned()];
    a.extend(card.iter().cloned());
    a.extend([
        "--network".to_owned(),
        NET.to_owned(),
        "--seeds".to_owned(),
        seeds,
    ]);
    a.extend(extra.iter().map(|x| (*x).to_owned()));
    mr(&a)
}

const TIP: [&str; 4] = ["--height", "1000000", "--time", "1900000000"];

fn holds_line(text: &str, want: &str) {
    assert!(
        text.lines().any(|l| l == want),
        "no line {want:?} in:\n{text}"
    );
}

#[test]
fn fx_export_mixed_card_default_scan_reaches_later_shape_epochs() {
    // `mr address` hands out shape 1's member (3, 0) on chain 110 ...
    let o = run(
        "address",
        mixed(),
        &[
            &[
                "--shape", "1", "--epoch", "3", "--slot", "0", "--index", "0",
            ][..],
            &TIP[..],
        ]
        .concat(),
    );
    code(&o, 0);
    holds_line(
        &out(&o),
        "member (3, 0): chain 110, receive chain; shape 1 (id ee808bcf)",
    );
    // ... and the heir's default scan covers shape 1's epochs 0 … 7.
    let o = run("export", mixed(), &TIP);
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 0 … 7 (the default scan: e_hi at this tip and horizon)",
        "shape 0 (id 7aeaaca2): epoch 0 only (this shape has no epoch axis)",
        "shape 1 (id ee808bcf): epochs 0 … 7; deadlines from height 1,260,000 (estimated between 2034-11-27 and 2035-05-26) to height 1,627,920 (estimated between 2041-07-20 and 2042-09-29)",
        "member (0, 0) [card 69551ad5]: chain 0, change chain 1; @0 any time; @1 each UTXO's confirmation + 52,560 blocks (328 to 402 days); shape 0 (id 7aeaaca2)",
        "member (3, 0) [card 69551ad5]: chain 110, change chain 111; @0 any time; @1 from height 1,417,680 (estimated between 2037-10-02 and 2038-07-19); shape 1 (id ee808bcf)",
        "member (7, 0) [card 69551ad5]: chain 254, change chain 255; @0 any time; @1 from height 1,627,920 (estimated between 2041-07-20 and 2042-09-29); shape 1 (id ee808bcf)",
        "a scan that finds nothing is not proof of absence: the exhaustive range is epochs 0 … 9488 (`--exhaustive`); known causes:",
    ] {
        holds_line(&t, l);
    }
    assert!(t.contains("/110/*"), "{t}");
    assert!(!t.lines().any(|l| l.starts_with("member (8, 0)")), "{t}");
    assert!(
        !t.contains("epochs 0 … 0 (this card has no epoch axis)"),
        "{t}"
    );
    // An epoch past e_hi is refused at hand-out, so the scan covers every
    // member `address` hands out without an override.
    let o = run(
        "address",
        mixed(),
        &[
            &[
                "--shape", "1", "--epoch", "8", "--slot", "0", "--index", "0",
            ][..],
            &TIP[..],
        ]
        .concat(),
    );
    code(&o, 8);
    holds_line(
        &err(&o),
        "mr: epoch 8 is beyond the heir's default scan: e_hi = 7 at the tip less 180 days (horizon 10 years)",
    );
}

#[test]
fn fx_export_mixed_card_needs_tip() {
    let o = run("export", mixed(), &[]);
    code(&o, 2);
    holds_line(
        &err(&o),
        "mr: this card has an epoch axis: give the tip (--height H --time T: `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`), --epochs a..b or --exhaustive",
    );
}

#[test]
fn fx_export_mixed_card_epochs_and_exhaustive_per_shape() {
    let o = run("export", mixed(), &["--epochs", "3..3"]);
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 3 … 3 (--epochs)",
        "shape 0 (id 7aeaaca2): not scanned: this shape has no epoch axis, so its only epoch is 0",
        "shape 1 (id ee808bcf): epochs 3 … 3; deadlines from height 1,417,680 to height 1,417,680",
        "member (3, 0) [card 69551ad5]: chain 110, change chain 111; @0 any time; @1 from height 1,417,680; shape 1 (id ee808bcf)",
    ] {
        holds_line(&t, l);
    }
    assert!(!t.lines().any(|l| l.starts_with("skipped: ")), "{t}");
    let o = run("export", mixed(), &["--epochs", "0..5"]);
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 0 … 5 (--epochs)",
        "shape 0 (id 7aeaaca2): epoch 0 only (this shape has no epoch axis)",
        "shape 1 (id ee808bcf): epochs 0 … 5; deadlines from height 1,260,000 to height 1,522,800",
    ] {
        holds_line(&t, l);
    }
    let o = run("export", mixed(), &["--epochs", "9500..9500"]);
    code(&o, 2);
    holds_line(
        &err(&o),
        "mr: epoch 9500 does not exist on this card: its last valid epoch is 9488",
    );
    let o = run("export", mixed(), &["--exhaustive"]);
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 0 … 9488 (--exhaustive: every valid epoch)",
        "shape 0 (id 7aeaaca2): epoch 0 only (this shape has no epoch axis)",
        "shape 1 (id ee808bcf): epochs 0 … 9488; deadlines from height 1,260,000 to height 499,949,280",
    ] {
        holds_line(&t, l);
    }
}

#[test]
fn fx_export_history_advice_names_a_shape_without_axis() {
    let want = "run `--history` as well for: every member of a shape with no epoch axis; slot 0 and every marked row (this card marks none); member (0, 0) of a set upgraded from an md1 wallet, whose history may be long; every bundle-list account, the cheap hot wallet included";
    for card in [mixed(), swapped()] {
        let o = run("export", card, &TIP);
        code(&o, 0);
        holds_line(&out(&o), want);
        assert!(!out(&o).contains("this epoch-less card"), "{}", out(&o));
    }
    let o = run("export", swapped(), &TIP);
    let t = out(&o);
    for l in [
        "epochs 0 … 7 (the default scan: e_hi at this tip and horizon)",
        "shape 0 (id ee808bcf): epochs 0 … 7; deadlines from height 1,260,000 (estimated between 2034-11-27 and 2035-05-26) to height 1,627,920 (estimated between 2041-07-20 and 2042-09-29)",
        "shape 1 (id 7aeaaca2): epoch 0 only (this shape has no epoch axis)",
    ] {
        holds_line(&t, l);
    }
}

#[test]
fn fx_export_later_shape_past_shape_0_last_epoch() {
    let o = run(
        "export",
        two_axes(),
        &["--epochs", "9489..9489", "--no-child-discovery"],
    );
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 9489 … 9489 (--epochs)",
        "shape 0 (id ee808bcf): not scanned: its last valid epoch is 9488",
        "shape 1 (id b48671c2): epochs 9489 … 9489; deadlines from height 250,630,920 to height 250,630,920",
        "member (9489, 0) [card c8440e9d]: chain 341606, change chain 341607; @0 any time; @1 from height 250,630,920; shape 1 (id b48671c2)",
        "a scan that finds nothing is not proof of absence: the exhaustive range is epochs 0 … 18977 (`--exhaustive`); known causes:",
    ] {
        holds_line(&t, l);
    }
}

#[test]
fn fx_export_shape_capped_at_own_last_epoch() {
    let o = run(
        "export",
        two_axes(),
        &["--epochs", "9486..9492", "--no-child-discovery"],
    );
    code(&o, 0);
    let t = out(&o);
    for l in [
        "epochs 9486 … 9492 (--epochs)",
        "shape 0 (id ee808bcf): epochs 9486 … 9488; deadlines from height 499,844,160 to height 499,949,280",
        "shape 1 (id b48671c2): epochs 9486 … 9492; deadlines from height 250,552,080 to height 250,709,760",
    ] {
        holds_line(&t, l);
    }
    assert!(!t.lines().any(|l| l.starts_with("skipped: ")), "{t}");
    let o = run(
        "export",
        swapped(),
        &["--epochs", "3..3", "--no-child-discovery"],
    );
    code(&o, 0);
    let t = out(&o);
    holds_line(
        &t,
        "shape 1 (id 7aeaaca2): not scanned: this shape has no epoch axis, so its only epoch is 0",
    );
    assert!(!t.lines().any(|l| l.starts_with("skipped: ")), "{t}");
}
