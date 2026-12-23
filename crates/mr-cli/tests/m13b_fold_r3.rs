//! The M13b whole-diff review r3 fold (`agent-reports/whole-diff-mr-M13b-r3.md`):
//!
//! - I-1: a given md1 whose payload is the md1's is set aside only when no
//!   key the run knows for it (`--sibling-keys`, or its Pubkeys TLV)
//!   differs from its seat's; otherwise the collision test decides it.
//! - n-2: such an md1 with no key telling it apart is named as having the
//!   md1's payload, not as the md1 itself.
//! - m-1: a binding at the wrong origin path is refused as not satisfying
//!   its seat even when a card fingerprint is still unknown.
//! - n-1: `address` prints its signer-screen trailer on every run.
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

/// The owner-heir md1 without fingerprints, keyless.
fn oh_nofp() -> Up {
    let mut u = Up::new(OH);
    u.md1_fps = false;
    u
}

/// Another keyless wallet on `u`'s template and paths, without
/// fingerprints: its md1's payload is `u`'s byte for byte. Its @0 is `u`'s
/// seed when `share_0`, another seed otherwise; its @1 is another seed.
fn same_payload_other(u: &Up, share_0: bool) -> Up {
    let mut other = u.clone();
    if !share_0 {
        other.owners[0] = SeedSpec::tag(0, "m13b-r3-other");
    }
    other.owners[1] = SeedSpec::tag(1, "m13b-r3-other");
    other
}

/// `flag <md1> --sibling-keys <other's @0> <other's @1>`.
fn given_with_keys(flag: &str, u0: &Up, other: &Up) -> Vec<String> {
    vec![
        flag.into(),
        u0.md1().join(" "),
        "--sibling-keys".into(),
        other.record(0),
        other.record(1),
    ]
}

#[test]
fn m13b_fold_r3_same_payload_sibling_keys_collide() {
    // Review r3 P1: a keyless md1 whose payload is the upgraded md1's, with
    // `--sibling-keys` showing it is another wallet (@0 shared, @1
    // differs): not set aside; the collision test refuses one key on two
    // cards, as `--sibling` and as `--bundle-card`.
    let u0 = oh_nofp();
    let other = same_payload_other(&u0, true);
    assert_eq!(other.md1(), u0.md1(), "the payloads are identical");
    for flag in ["--sibling", "--bundle-card"] {
        let mut u = u0.clone();
        u.sibling = given_with_keys(flag, &u0, &other);
        let o = u.run();
        code(&o, 2);
        lacks(&o, "being upgraded");
        lacks(&o, "set aside");
        has(&o, "this card's seat @0 collides with md1 ");
        has(
            &o,
            "'s seat @0 (the same xpub): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)",
        );
    }
}

#[test]
fn m13b_fold_r3_same_payload_other_keys_listed() {
    // Review r3 P2: the same payload, every key given by `--sibling-keys`
    // differs: another wallet's md1, kept in the bundle list, with no
    // set-aside note.
    let u0 = oh_nofp();
    let other = same_payload_other(&u0, false);
    assert_eq!(other.md1(), u0.md1(), "the payloads are identical");
    let mut u = u0.clone();
    u.sibling = given_with_keys("--bundle-card", &u0, &other);
    let o = u.run();
    ok(&o);
    lacks(&o, "being upgraded");
    lacks(&o, "set aside");
    has(&o, "bundle list: 1 entry");
    let c = minted_card(&o, Network::Testnet);
    assert_eq!(c.header.bundle.as_ref().map(Vec::len), Some(1));
}

/// The first stdout line that contains `needle`, or panic.
fn line_with(o: &std::process::Output, needle: &str) -> String {
    lines(o)
        .into_iter()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?}:\n{}", all(o)))
}

#[test]
fn m13b_fold_r3_same_payload_note() {
    // Review r3 n-2: a payload-identical md1 with no key telling it apart
    // (none given, or only @0's, which agrees) is set aside with a note
    // that says it has the md1's payload, not that it is the md1; as
    // `--sibling` and as `--bundle-card` (then not listed).
    let u0 = oh_nofp();
    for keys in [vec![], vec!["--sibling-keys".to_owned(), u0.record(0)]] {
        for (flag, tail) in [
            ("--sibling", "not its own sibling (§7): set aside"),
            (
                "--bundle-card",
                "not its own sibling nor a bundle entry (§7): set aside",
            ),
        ] {
            let mut u = u0.clone();
            u.sibling = vec![flag.to_owned(), u0.md1().join(" ")];
            u.sibling.extend(keys.iter().cloned());
            let o = u.run();
            ok(&o);
            lacks(&o, "it is the md1 card being upgraded");
            lacks(&o, "collides");
            let l = line_with(&o, "the same payload as the md1 being upgraded");
            assert!(
                l.starts_with(&format!("`{flag}` md1 "))
                    && l.ends_with(&format!(
                        ": it has the same payload as the md1 being upgraded and no key known for it differs, so it is {tail}"
                    )),
                "{l}"
            );
            if flag == "--bundle-card" {
                let c = minted_card(&o, Network::Testnet);
                assert!(c.header.bundle.is_none(), "no bundle list");
            }
        }
    }
    // A fully keyed md1 given back: every key known and equal, so it is
    // the md1 itself.
    let keyed = Up::new(OH).fully_keyed();
    let mut u = keyed.clone();
    u.sibling = vec!["--sibling".into(), keyed.md1().join(" ")];
    let o = u.run();
    ok(&o);
    lacks(&o, "the same payload as");
    has(
        &o,
        ": it is the md1 card being upgraded, not its own sibling (§7): set aside",
    );
}

#[test]
fn m13b_fold_r3_wrong_path_unknown_fingerprint() {
    // Review r3 m-1 (P6): a keyless md1 without fingerprints, records
    // declaring `00000000` (a card fingerprint still unknown before the
    // letters), `@0=` bound to a key at seat @1's path: refused as not
    // satisfying seat @0, by its path.
    let mut u = oh_nofp();
    u.record_fingerprints = false;
    let r = record_of(&u.seed(0), &u.path(1).to_string(), u.network);
    let end = r.find('/').unwrap();
    u.record_over.insert(0, format!("[00000000{}", &r[end..]));
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "`@0=record 1`: its key does not satisfy seat @0 (its path is m/48'/1'/1'/2', the seat's m/48'/1'/0'/2')",
    );
    lacks(&o, "equal master fingerprints");
}

/// `fx`'s strings with every data character after `mr1` replaced, so
/// that no correction recovers them.
fn garbled(fx: &Fx) -> Vec<String> {
    fx.strings()
        .iter()
        .map(|s| {
            let (hrp, data) = s.split_at(3);
            let g: String = data
                .chars()
                .map(|c| if c == 'q' { 'p' } else { 'q' })
                .collect();
            format!("{hrp}{g}")
        })
        .collect()
}

#[test]
fn m11_fold_address_trailer_every_run() {
    // Review r3 n-1 had `address` print "check this address on a signer's
    // screen" on every run; spec PR 50 item (9) (journeys r6 J7 N-3) prints
    // it only on a run that prints an address: none for a card that does
    // not decode, given no keys (exit 1) or keys, nor for a card with an
    // unkeyed seat given no keys (the usage error, exit 2).
    let trailer = mr_codec::handout::CHECK_ON_SIGNER;
    let fx = Fx::new(OH);
    let rest = ["--epoch", "0", "--slot", "0", "--index", "0"];
    let mut bad = args("address", &garbled(&fx), &rest);
    bad.extend(testnet());
    bad.extend(tip_args());
    let o = mr(&bad);
    code(&o, 2);
    assert!(!all(&o).contains(trailer), "{}", all(&o));
    let plate = fx.plate(0);
    let mut keyed = bad.clone();
    keyed.extend(["--keys".to_owned(), plate]);
    let o = mr(&keyed);
    code(&o, 2);
    assert!(!all(&o).contains(trailer), "{}", all(&o));
    let mut unkeyed = args("address", &fx.strings(), &rest);
    unkeyed.extend(testnet());
    unkeyed.extend(tip_args());
    let o = mr(&unkeyed);
    code(&o, 2);
    has(&o, "address needs the keys: --keys MK1_PLATES or --seeds -");
    assert!(!all(&o).contains(trailer), "{}", all(&o));
}
