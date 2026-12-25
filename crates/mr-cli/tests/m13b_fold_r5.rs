//! The M13b whole-diff review r5 fold (`agent-reports/whole-diff-mr-M13b-r5.md`):
//!
//! - I-1 (r5): a `--sibling-keys` key goes only to a seat it is identified
//!   with. A key, bound or unbound, whose master fingerprint is not the one
//!   the card declares for its seat is refused (a `00000000` fingerprint
//!   decides nothing); an unbound key goes to the seat whose Pubkeys TLV
//!   key it is, else the seat whose declared fingerprint it carries, else
//!   the one open seat left at its path; unbound keys that leave seats at
//!   their path undecided are refused unless they fill every open seat
//!   there. The (fingerprint, path) test runs on every seat of a given
//!   card, its key known or not.
//! - m-2: a key that contradicts the card's own Pubkeys TLV key is refused
//!   with its own text; a collision names the seat the key belongs to.
//! - The `create` forms are M13a rows added by this fold.
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots its words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{Cr, ok, record_of};
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The owner-heir md1 with every seat at `m/48'/1'/0'/2'`, keyless, with or
/// without its Fingerprints TLV.
fn shared(fps: bool) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    u.md1_fps = fps;
    // The runs type both letters at that path (errata E-LTR-1).
    u.accept_letters()
}

/// Another keyless wallet on `u`'s template and paths: its @0 is `u`'s
/// seed, its @1 another seed.
fn other_sharing_0(u: &Up) -> Up {
    let mut other = u.clone();
    other.owners[1] = SeedSpec::tag(1, "m13b-r4-other");
    other
}

/// `u` with its records written `[00000000/…]` (no fingerprint).
fn zero_fp(u: &Up) -> Up {
    let mut u = u.clone();
    u.record_fingerprints = false;
    u
}

/// `flag <md1> --sibling-keys <keys…>`.
fn given(flag: &str, md1: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), md1.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// Runs `u` with `sibling` in place of its sibling answer.
fn run_with(u: &Up, sibling: Vec<String>) -> std::process::Output {
    let mut u = u.clone();
    u.sibling = sibling;
    u.run()
}

/// Refused (exit 2, errata E105), nothing issued, nothing listed, nothing set aside,
/// and the keys' text not echoed.
#[track_caller]
fn refused(o: &std::process::Output, keys: &[String]) {
    code(o, 2);
    lacks(o, "card:");
    lacks(o, "bundle list");
    lacks(o, "set aside");
    for k in keys {
        if let Some(x) = k.split(']').nth(1) {
            lacks(o, x);
        }
    }
}

/// The undecidable-partial refusal (review r5 I-1, reading C).
fn undecided_text(key: &str, path: &str, label: &str) -> String {
    format!(
        "`--sibling-keys`: {key} at {path} may be the key of seat @0 or @1 of {label}: neither a Pubkeys TLV key nor a master fingerprint it carries tells which; give every key of that path, or {POINTER}"
    )
}

/// The `create` case of review r4 S2: a `--sibling` (or `--bundle-card`)
/// md1 with both seats at the new card's seat @0 path, its @0 the new
/// seat's seed and its @1 another, with fingerprints.
fn create_case() -> (Cr, Up) {
    let c = Cr::new(m13a_common::MULTI);
    let at: bitcoin::bip32::DerivationPath = c.path(0).parse().expect("path");
    let mut sib = Up::new(OH);
    sib.paths = Paths::SharedAt(at);
    sib.network = c.network;
    sib.owners[0] = c.owners[0].clone();
    sib.owners[1] = SeedSpec::tag(1, "m13a-r4-other");
    assert_eq!(sib.record(0), c.record(0), "the new seat's key");
    (c, sib)
}

/// Runs `create` `c` with `sibling` in place of its sibling answer.
fn create_with(c: &Cr, sibling: Vec<String>) -> std::process::Output {
    let mut run = c.clone();
    run.sibling = sibling;
    run.run()
}

#[test]
fn m13b_fold_r5_partial_unbound_key_refused() {
    // Review r5 I-1, the probe table: another wallet sharing @0's seed on
    // shared paths, only its @1 key given, unbound. With its fingerprint
    // the key is @1's, and @0 still collides by (fingerprint, path); with
    // `00000000` nothing tells its seat, so the partial key is refused as
    // undecidable; the same without the md1's fingerprints. As `--sibling`
    // and as `--bundle-card`, never issued nor listed.
    for flag in ["--sibling", "--bundle-card"] {
        let label = format!("`{flag}` value 1");
        let u0 = shared(true);
        let other = other_sharing_0(&u0);
        let keys = vec![other.record(1)];
        let o = run_with(&u0, given(flag, &other.md1(), &keys));
        refused(&o, &keys);
        has(&o, "this card's seat @0 collides with md1 ");
        has(
            &o,
            "'s seat @0 (the same master fingerprint at the same origin path): one key on two cards",
        );
        let keys = vec![zero_fp(&other).record(1)];
        let o = run_with(&u0, given(flag, &other.md1(), &keys));
        refused(&o, &keys);
        has(&o, &undecided_text("record 1", "m/48'/1'/0'/2'", &label));
        let u0 = shared(false);
        let other = other_sharing_0(&u0);
        let keys = vec![other.record(1)];
        let o = run_with(&u0, given(flag, &other.md1(), &keys));
        refused(&o, &keys);
        has(&o, &undecided_text("record 1", "m/48'/1'/0'/2'", &label));
    }
}

#[test]
fn m13a_create_shared_path_partial_key_refused() {
    // Review r5 I-1, `create` (an M13a row added by the M13b r5 fold): the
    // r4 S2 sibling with only its @1 key given, unbound, with and without
    // its fingerprint: refused, as `--sibling` and as `--bundle-card`.
    let (c, sib) = create_case();
    for flag in ["--sibling", "--bundle-card"] {
        let label = format!("`{flag}` value 1");
        let keys = vec![sib.record(1)];
        let o = create_with(&c, given(flag, &sib.md1(), &keys));
        refused(&o, &keys);
        has(
            &o,
            "'s seat @0 (the same master fingerprint at the same origin path): one key on two cards",
        );
        let keys = vec![zero_fp(&sib).record(1)];
        let o = create_with(&c, given(flag, &sib.md1(), &keys));
        refused(&o, &keys);
        has(&o, &undecided_text("record 1", &c.path(0), &label));
    }
}

/// The refusal of a bound key whose fingerprint is not its seat's.
fn wrong_fp_text(label: &str) -> String {
    format!(
        "`--sibling-keys` `@0=record 1` on {label}: it carries another master fingerprint than {label} declares for seat @0"
    )
}

#[test]
fn m13b_fold_r5_wrong_fingerprint_binding_refused() {
    // Review r5 I-1 and open question (a): `@0=<other @1>`, its fingerprint
    // not the one the md1 declares for seat @0, is refused, as `--sibling`
    // and as `--bundle-card`. Written `00000000`, the fingerprint decides
    // nothing: the key takes seat @0, and seat @0 still collides by
    // (fingerprint, path).
    let u0 = shared(true);
    let other = other_sharing_0(&u0);
    for flag in ["--sibling", "--bundle-card"] {
        let label = format!("`{flag}` value 1");
        let keys = vec![format!("@0={}", other.record(1))];
        let o = run_with(&u0, given(flag, &other.md1(), &keys));
        refused(&o, &keys);
        has(&o, &wrong_fp_text(&label));
        let keys = vec![format!("@0={}", zero_fp(&other).record(1))];
        let o = run_with(&u0, given(flag, &other.md1(), &keys));
        refused(&o, &keys);
        lacks(&o, "another master fingerprint");
        has(
            &o,
            "'s seat @0 (the same master fingerprint at the same origin path): one key on two cards",
        );
    }
}

#[test]
fn m13a_create_shared_path_wrong_fingerprint_refused() {
    // Review r5 I-1, `create` (an M13a row added by the M13b r5 fold): the
    // r4 S2 sibling with `@0=<its @1>`: refused, as `--sibling` and as
    // `--bundle-card`.
    let (c, sib) = create_case();
    for flag in ["--sibling", "--bundle-card"] {
        let label = format!("`{flag}` value 1");
        let keys = vec![format!("@0={}", sib.record(1))];
        let o = create_with(&c, given(flag, &sib.md1(), &keys));
        refused(&o, &keys);
        has(&o, &wrong_fp_text(&label));
    }
}

#[test]
fn m13b_fold_r5_unbound_key_fingerprint_refused() {
    // Review r5 I-1: an unbound key whose fingerprint no open seat at its
    // path declares is refused; one that carries the fingerprint of a seat
    // already given a key is refused; neither is echoed.
    let u0 = shared(true);
    let third = record_of(
        &SeedSpec::tag(2, "m13b-r5-third").seed().unwrap(),
        &u0.path(0).to_string(),
        u0.network,
    );
    let keys = vec![third.clone()];
    let o = run_with(&u0, given("--sibling", &u0.md1(), &keys));
    refused(&o, &keys);
    has(
        &o,
        "`--sibling-keys`: record 1 at m/48'/1'/0'/2' carries a master fingerprint that `--sibling` value 1 declares for no open seat there: it is not that card's key",
    );
    let other = other_sharing_0(&u0);
    let keys = vec![format!("@0={}", zero_fp(&other).record(1)), other.record(0)];
    let o = run_with(&u0, given("--bundle-card", &other.md1(), &keys));
    refused(&o, &keys);
    has(
        &o,
        "`--sibling-keys`: record 2 carries the master fingerprint `--bundle-card` value 1 declares for seat @0, which was given record 1: give each seat's key once",
    );
}

/// The tail of a refusal of a key that contradicts a Pubkeys TLV key.
const TLV_TAIL: &str = "a `--sibling-keys` key must be the card's own key for its seat";

#[test]
fn m13b_fold_r5_key_contradicts_tlv_refused() {
    // Review r5 m-2 and open question (b): a `--sibling-keys` key that
    // contradicts the given card's own Pubkeys TLV key for the seat it
    // addresses is refused outright, with its own text, not as a
    // collision. Bound: the md1 itself, TLV-keyed at @0, given back with
    // another key bound to @0. Unbound: a key at the path of a seat the
    // md1 keys with another key, and no other seat there.
    let mut u0 = shared(true);
    u0.keyed = vec![0];
    let third = record_of(
        &SeedSpec::tag(0, "m13b-r5-third").seed().unwrap(),
        &u0.path(0).to_string(),
        u0.network,
    );
    let keys = vec![format!("@0={third}"), format!("@1={}", u0.record(1))];
    let o = run_with(&u0, given("--sibling", &u0.md1(), &keys));
    refused(&o, &keys);
    lacks(&o, "collides");
    has(
        &o,
        &format!(
            "`--sibling-keys` `@0=record 1` on `--sibling` value 1: `--sibling` value 1 keys seat @0 in its Pubkeys TLV with another key: {TLV_TAIL}"
        ),
    );
    let mut u1 = Up::new(OH);
    u1.md1_fps = false;
    u1.keyed = vec![0];
    let third = record_of(
        &SeedSpec::tag(0, "m13b-r5-third").seed().unwrap(),
        &u1.path(0).to_string(),
        u1.network,
    );
    let keys = vec![third, u1.record(1)];
    let o = run_with(&u1, given("--bundle-card", &u1.md1(), &keys));
    refused(&o, &keys);
    lacks(&o, "collides");
    has(
        &o,
        &format!(
            "`--sibling-keys`: record 1 at m/48'/1'/0'/2': `--bundle-card` value 1 keys seat @0 there in its Pubkeys TLV with another key, and no other seat there is open: {TLV_TAIL}"
        ),
    );
}

#[test]
fn m13b_fold_r5_collision_names_real_seat() {
    // Review r5 m-2: the collision names the seat the key belongs to.
    // Two `--bundle-card`s, the md1 given back (set aside) and another
    // wallet sharing @0's seed with its keys given @1 first: the key is
    // placed by its fingerprint, "seat @0". Without fingerprints the keys
    // fill the path's seats, and the text names them both.
    let u0 = shared(true);
    let other = other_sharing_0(&u0);
    let mut s = given("--bundle-card", &u0.md1(), &[u0.record(0), u0.record(1)]);
    s.extend(given(
        "--bundle-card",
        &other.md1(),
        &[other.record(1), other.record(0)],
    ));
    let o = run_with(&u0, s);
    code(&o, 2);
    has(&o, "this card's seat @0 collides with md1 ");
    has(&o, "'s seat @0 (the same xpub): one key on two cards");
    lacks(&o, "'s seat @1 (the same xpub)");
    let u0 = shared(false);
    let other = other_sharing_0(&u0);
    let o = run_with(
        &u0,
        given(
            "--sibling",
            &other.md1(),
            &[other.record(1), other.record(0)],
        ),
    );
    code(&o, 2);
    has(&o, "'s seat @0 or @1 (the same xpub): one key on two cards");
    lacks(&o, "'s seat @1 (the same xpub)");
}

#[test]
fn m13b_fold_r5_zero_fingerprint_decides_nothing() {
    // Review r5 I-1 (reading A): a key written `00000000` is not refused
    // for its fingerprint. The md1 given back on shared paths with
    // fingerprints, its keys without theirs, bound or filling the path:
    // it is the md1 card being upgraded, set aside.
    let u0 = shared(true);
    let z = zero_fp(&u0);
    for keys in [
        vec![format!("@0={}", z.record(0)), format!("@1={}", z.record(1))],
        vec![z.record(1), z.record(0)],
    ] {
        let o = run_with(&u0, given("--sibling", &u0.md1(), &keys));
        ok(&o);
        has(
            &o,
            ": it is the md1 card being upgraded, not its own sibling (§7): set aside",
        );
    }
}

#[test]
fn m13a_create_letter_reuse_reads_identified_keys() {
    // Review r5 m-1 (an M13a row added by the M13b r5 fold): an `mr1`
    // sibling on shared paths without fingerprints (seat @0 letter A,
    // seat @1 letter B), both its keys given unbound, in either order: they fill
    // the path's undistinguished seats, so neither is read as its seat's.
    // A new seat of seed B (the sibling's own @1 seed) then gets the
    // letter-only warning in either order, never "another seed" (a fill
    // may put @0's key on @1).
    let u = shared(false).with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    let o = u.run();
    ok(&o);
    let sibling = card_of(&o).join(" ");
    let mut c = Cr::new(OH);
    c.owners = u.owners.clone();
    let owners = c.owners.clone();
    let plates: Vec<&SeedSpec> = owners.iter().collect();
    let c = c.with(&["--delta-blocks", "52560", "--seeds", &seeds_arg(&plates)]);
    for keys in [[u.record(1), u.record(0)], [u.record(0), u.record(1)]] {
        let mut v = vec!["--sibling".into(), sibling.clone(), "--sibling-keys".into()];
        v.extend(keys);
        let o = create_with(&c, v);
        ok(&o);
        lacks(&o, "which is another seed");
        has(&o, "warning: seed 2 has letter B, as set ");
        has(
            &o,
            "'s seat @1: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter B",
        );
    }
}
