//! The M13b whole-diff review r4 fold (`agent-reports/whole-diff-mr-M13b-r4.md`):
//!
//! - I-1 (r4): `--sibling-keys` addresses the seats of a given card that
//!   share an origin path. `@i=<key>` binds seat i (its path must be the
//!   seat's); an unbound key fills the next seat at its path that has no
//!   key yet, in the order given; more keys at a path than the card has
//!   seats there, or a key given twice for one card, is refused. The
//!   collision test compares every known key of a given card against every
//!   new seat, and the upgraded md1 is recognised by the keys at each path
//!   in any order.
//! - The `create` form of S2 (a false negative of the collision test) is an
//!   M13a row added by this fold.
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots its words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{lines, ok, record_of};
use m13b_common::*;
use mr_codec::Network;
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
/// seed, its @1 another seed. Without fingerprints its md1's payload is
/// `u`'s byte for byte.
fn other_sharing_0(u: &Up) -> Up {
    let mut other = u.clone();
    other.owners[1] = SeedSpec::tag(1, "m13b-r4-other");
    other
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

/// The refusal of one key on two cards in `upgrade`, by xpub.
fn refused_same_xpub(o: &std::process::Output) {
    code(o, 2);
    lacks(o, "set aside");
    lacks(o, "cannot tell");
    has(o, "this card's seat @0 collides with md1 ");
    has(
        o,
        "(the same xpub): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)",
    );
}

#[test]
fn m13b_fold_r4_shared_same_payload_keys_collide() {
    // Review r4 S1: shared paths, no fingerprints; another wallet with the
    // md1's payload, sharing @0's seed, its @1 another; its keys given
    // @1 first: not set aside, refused as one key on two cards, as
    // `--sibling` and as `--bundle-card`.
    let u0 = shared(false);
    let other = other_sharing_0(&u0);
    assert_eq!(other.md1(), u0.md1(), "the payloads are identical");
    for flag in ["--sibling", "--bundle-card"] {
        let o = run_with(
            &u0,
            given(flag, &u0.md1(), &[other.record(1), other.record(0)]),
        );
        refused_same_xpub(&o);
    }
}

#[test]
fn m13b_fold_r4_shared_same_payload_keys_collide_in_order() {
    // Review r4 S1b: the same, the keys given @0 first: refused as a
    // collision, not as undecidable (the keys were given).
    let u0 = shared(false);
    let other = other_sharing_0(&u0);
    for flag in ["--sibling", "--bundle-card"] {
        let o = run_with(
            &u0,
            given(flag, &u0.md1(), &[other.record(0), other.record(1)]),
        );
        refused_same_xpub(&o);
    }
}

#[test]
fn m13b_fold_r4_shared_fps_sibling_keys_collide() {
    // Review r4 S2: shared paths with fingerprints; another wallet sharing
    // @0's seed (so its payload differs), its keys given in either order:
    // refused as one key on two cards, as `--sibling` and as
    // `--bundle-card` (never listed), as without the keys.
    let u0 = shared(true);
    let other = other_sharing_0(&u0);
    assert_ne!(other.md1(), u0.md1(), "the fingerprints differ");
    for flag in ["--sibling", "--bundle-card"] {
        for keys in [
            [other.record(0), other.record(1)],
            [other.record(1), other.record(0)],
        ] {
            let o = run_with(&u0, given(flag, &other.md1(), &keys));
            refused_same_xpub(&o);
            lacks(&o, "bundle list");
        }
        let o = run_with(&u0, given(flag, &other.md1(), &[]));
        code(&o, 2);
        has(&o, "(the same master fingerprint at the same origin path)");
    }
}

#[test]
fn m13a_create_shared_path_sibling_keys_collide() {
    // Review r4 S2, `create` (an M13a row added by the M13b r4 fold): a
    // `--sibling` md1 with both seats at the new card's seat @0 path, its
    // @0 the new seat's seed and its @1 another, with fingerprints; its
    // keys given in either order: refused as one key on two cards, as
    // without the keys.
    let c = m13a_common::Cr::new(m13a_common::MULTI);
    let at: bitcoin::bip32::DerivationPath = c.path(0).parse().expect("path");
    let mut sib = Up::new(OH);
    sib.paths = Paths::SharedAt(at);
    sib.network = c.network;
    sib.owners[0] = c.owners[0].clone();
    sib.owners[1] = SeedSpec::tag(1, "m13a-r4-other");
    assert_eq!(sib.record(0), c.record(0), "the new seat's key");
    for keys in [
        vec![sib.record(0), sib.record(1)],
        vec![sib.record(1), sib.record(0)],
        vec![],
    ] {
        let mut run = c.clone();
        run.sibling = given("--sibling", &sib.md1(), &keys);
        let o = run.run();
        code(&o, 2);
        lacks(&o, "card:");
        has(&o, "collides with md1 ");
        has(
            &o,
            if keys.is_empty() {
                "(the same master fingerprint at the same origin path): one key on two cards"
            } else {
                "(the same xpub): one key on two cards"
            },
        );
    }
}

/// Every order of `u`'s two keys: unbound, bound `@i=`, and mixed.
fn key_orders(u: &Up) -> Vec<Vec<String>> {
    let (k0, k1) = (u.record(0), u.record(1));
    vec![
        vec![k0.clone(), k1.clone()],
        vec![k1.clone(), k0.clone()],
        vec![format!("@1={k1}"), format!("@0={k0}")],
        vec![k1.clone(), format!("@0={k0}")],
    ]
}

#[test]
fn m13b_fold_r4_shared_genuine_copy_set_aside() {
    // Review r4: the md1 itself given back with its own keys on shared
    // paths, with and without fingerprints, in any order (unbound, `@i=`,
    // mixed): every key known and the seats' own, so it is the md1 being
    // upgraded, set aside; as `--bundle-card` it is not listed. Review r10
    // I-1: without fingerprints, the orders whose keys are all unbound
    // fill seats its payload does not tell apart, so they are refused
    // (`m13b_fold_r10_keyless_md1_unbound_refused`), not set aside.
    for fps in [false, true] {
        let u0 = shared(fps);
        for (k, keys) in key_orders(&u0).into_iter().enumerate() {
            if !fps && k < 2 {
                for flag in ["--sibling", "--bundle-card"] {
                    let o = run_with(&u0, given(flag, &u0.md1(), &keys));
                    code(&o, 2);
                    lacks(&o, "set aside");
                    has(&o, "nothing tells it from another wallet");
                }
                continue;
            }
            for (flag, tail) in [
                ("--sibling", "not its own sibling (§7): set aside"),
                (
                    "--bundle-card",
                    "not its own sibling nor a bundle entry (§7): set aside",
                ),
            ] {
                let o = run_with(&u0, given(flag, &u0.md1(), &keys));
                ok(&o);
                lacks(&o, "collides");
                lacks(&o, "cannot tell whether these share keys");
                assert!(
                    lines(&o)
                        .iter()
                        .any(|l| l.starts_with(&format!("`{flag}` md1 "))
                            && l.ends_with(&format!(
                                ": it is the md1 card being upgraded, {tail}"
                            ))),
                    "{}",
                    all(&o)
                );
                if flag == "--bundle-card" {
                    let c = minted_card(&o, Network::Testnet);
                    assert!(c.header.bundle.is_none(), "no bundle list");
                }
            }
        }
    }
}

#[test]
fn m13b_fold_r4_sibling_keys_binding_honoured() {
    // Review r4: `--sibling-keys @i=<key>` binds seat i. A bound key whose
    // path is not seat i's is refused (it is not moved to the seat at its
    // path), naming seat, key and paths; a seat the card lacks is refused.
    let u0 = Up::new(OH);
    let wrong = record_of(&u0.seed(1), &u0.path(1).to_string(), u0.network);
    let o = run_with(&u0, given("--sibling", &u0.md1(), &[format!("@0={wrong}")]));
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys` `@0=record 1` on `--sibling` value 1: its path is m/48'/1'/1'/2', seat @0's m/48'/1'/0'/2'",
    );
    let o = run_with(
        &u0,
        given(
            "--bundle-card",
            &u0.md1(),
            &[format!("@2={}", u0.record(0))],
        ),
    );
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys` `@2=record 1`: `--bundle-card` value 1 has no seat @2 (its seats are @0 to @1)",
    );
    // The binding decides the seat: a key at a shared path bound to the
    // seat the unbound order would not give it.
    let u0 = shared(false);
    let other = other_sharing_0(&u0);
    let o = run_with(
        &u0,
        given(
            "--sibling",
            &u0.md1(),
            &[other.record(1), format!("@0={}", other.record(0))],
        ),
    );
    refused_same_xpub(&o);
    has(&o, "collides with md1 ");
    has(&o, "'s seat @0 (the same xpub)");
}

#[test]
fn m13b_fold_r4_sibling_keys_too_many_at_path() {
    // Review r4: more `--sibling-keys` at a path than the card has seats
    // there is refused, on shared paths and on a path of one seat.
    let u0 = shared(false);
    let third = record_of(
        &SeedSpec::tag(2, "m13b-r4-third").seed().unwrap(),
        &u0.path(0).to_string(),
        u0.network,
    );
    let o = run_with(
        &u0,
        given(
            "--sibling",
            &u0.md1(),
            &[u0.record(0), u0.record(1), third.clone()],
        ),
    );
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys`: record 3 is at m/48'/1'/0'/2', where `--sibling` value 1 has 2 seats, each given a key already: give at most one key per seat",
    );
    let u1 = Up::new(OH);
    let other0 = record_of(
        &SeedSpec::tag(0, "m13b-r4-third").seed().unwrap(),
        &u1.path(0).to_string(),
        u1.network,
    );
    let o = run_with(
        &u1,
        given("--bundle-card", &u1.md1(), &[u1.record(0), other0]),
    );
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys`: record 2 is at m/48'/1'/0'/2', where `--bundle-card` value 1 has 1 seat, each given a key already: give at most one key per seat",
    );
    // A bound seat counts: `@0=` then an unbound key at seat @0's path,
    // the card's only seat there.
    let o = run_with(
        &u1,
        given(
            "--sibling",
            &u1.md1(),
            &[third, format!("@0={}", u1.record(0))],
        ),
    );
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys`: record 1 is at m/48'/1'/0'/2', where `--sibling` value 1 has 1 seat, each given a key already: give at most one key per seat",
    );
}

#[test]
fn m13b_fold_r4_sibling_keys_repeated() {
    // Review r4: a key given twice for one card is refused, by the keys'
    // positions, unbound or bound, on shared paths and per-seat paths.
    for u0 in [shared(false), Up::new(OH)] {
        for keys in [
            vec![u0.record(0), u0.record(0)],
            vec![format!("@1={}", u0.record(1)), u0.record(1)],
        ] {
            let o = run_with(&u0, given("--sibling", &u0.md1(), &keys));
            code(&o, 2);
            has(
                &o,
                "`--sibling-keys`: record 2 is record 1 again on `--sibling` value 1: give each seat's key once",
            );
            lacks(&o, &u0.record(0));
            lacks(&o, &u0.record(1));
        }
    }
}

#[test]
fn m13b_fold_r4_tlv_key_still_compared() {
    // Review r4 I-1 (belt and braces): a given md1 keys @0 in its Pubkeys
    // TLV with this card's @0 key. Given with `--sibling-keys` for its
    // other seat only, the TLV key is compared against every new seat, so
    // the collision is refused. Changed by the r5 fold (reading D): a
    // `--sibling-keys` key bound to that seat that contradicts its TLV key
    // is refused outright, not as a collision.
    let u0 = shared(true);
    let mut other = other_sharing_0(&u0);
    other.keyed = vec![0];
    let o = run_with(
        &u0,
        given(
            "--sibling",
            &other.md1(),
            &[format!("@1={}", other.record(1))],
        ),
    );
    refused_same_xpub(&o);
    has(&o, "'s seat @0 (the same xpub)");
    let third = record_of(
        &SeedSpec::tag(0, "m13b-r4-third").seed().unwrap(),
        &u0.path(0).to_string(),
        u0.network,
    );
    let o = run_with(
        &u0,
        given(
            "--sibling",
            &other.md1(),
            &[format!("@0={third}"), format!("@1={}", other.record(1))],
        ),
    );
    code(&o, 2);
    lacks(&o, "collides");
    has(
        &o,
        "`--sibling-keys` `@0=record 1` on `--sibling` value 1: `--sibling` value 1 keys seat @0 in its Pubkeys TLV with another key: a `--sibling-keys` key must be the card's own key for its seat",
    );
}
