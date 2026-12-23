//! JF8 Part F, the final whole-diff review A2's fold (errata E58 "Part F:
//! final review A2 fold (I-1)"; `design/agent-reports/whole-diff-mr-JF8-final-A2.md`),
//! under the owner's "Simplify first" ruling (spec fold H to come): the
//! mixed-md1 refusal and the keyed seat's binding refusal are plain
//! refusals, naming the seats and the reason, with no md route and no
//! `FP_i` command line. Followed literally at a keyed seat whose key is
//! another seed's (the PR 70 check's C-2 mix-up), the mixed refusal's route
//! issued a card declaring the believed holder's fingerprint for that key,
//! exit 0 (A2 I-1, probe P1b). Each row pins the exit code and the seat and
//! reason words, and that no route is printed.

use crate::jf8_e_pr69;
use crate::jf8_f_pr70;
use crate::m11_common;
use crate::m13b_common;

use jf8_e_pr69::{args_with_md1, dead, full, text};
use jf8_f_pr70::*;
use m11_common::*;
use m13b_common::{Paths, Recipe, Up};
use mr_codec::Network;
use mr_codec::seeds::SeedLanguage;

/// What no plain refusal prints: md's route and its placeholders.
const ROUTE: [&str; 7] = [
    "md encode",
    "md inspect",
    "--fingerprint @",
    "FP_",
    "XPUB_",
    "re-encod",
    "device record",
];

/// Asserts exit 2 (an invalid input, errata E105; was 1: the md1's own
/// declarations, not a key that fails its seat), every `words` in the text,
/// no route and no card.
#[track_caller]
fn plain_invalid(o: &std::process::Output, words: &[&str]) {
    no_route_code(o, words, 2);
    assert!(out(o).trim().is_empty(), "before any line: {}", out(o));
}

/// [`plain_invalid`] at exit `c`, without "before any line": the binding refusal
/// comes after the run's preamble (the md1 card's template and the tip); upgrade's
/// key refusals are 2 (ruling 4, errata E105).
#[track_caller]
fn no_route_code(o: &std::process::Output, words: &[&str], c: i32) {
    code(o, c);
    let t = text(o);
    for w in words {
        assert!(t.contains(w), "{w}: {t}");
    }
    for r in ROUTE {
        assert!(!t.contains(r), "prints {r:?}: {t}");
    }
    assert!(!t.contains("card:"), "no card: {t}");
}

/// The mixed refusal's reason.
const MIXED: &str = "`upgrade` keeps an md1's fingerprints, so it takes an md1 that declares one for every seat or one without the TLV";

/// A2's P1 fixture: the PR 70 check's C-2 (FULL, its @1 key seed A's at
/// `m/48'/1'/1'/2'`, `--seat-map A,B`, no seeds) with `fp1` declared at @1
/// (`None`: the mixed md1, the TLV declaring `472e815c` at @0 alone).
fn c2(fp1: Option<bitcoin::bip32::Fingerprint>) -> (Up, Vec<String>) {
    let mut u = full();
    u.seed_over
        .insert(1, Recipe::of(0, SeedLanguage::English, ""));
    u.seat_map_off = true;
    let u = u.with(&["--seat-map", "A,B"]);
    let md1 = md1_with(&u, &[], &[(1, fp1)]);
    (u, md1)
}

#[test]
fn jf8_f_a2_1_p1b_mixed_md1_refused_plainly_naming_its_seats() {
    // A2 I-1, probe P1a/P1b: the mixed C-2 md1 is refused (exit 1), naming
    // seat @1 (none) and seat @0 (declared) and the reason; it prints no md
    // route and no `FP_1` to fill in from a device record, so nothing it
    // prints leads to the re-encode with Bob's `bb5fc9ca`.
    let (u, md1) = c2(None);
    let o = mr(&args_with_md1(&u, &md1));
    plain_invalid(
        &o,
        &[
            "mr: the md1's Fingerprints TLV declares no fingerprint for seat @1: ",
            MIXED,
            "(it declares one for seat @0): ",
            POINTER,
        ],
    );
    assert!(!text(&o).contains("bb5fc9ca"), "{}", text(&o));
}

/// A mixed fixture: its name, the run, its md1 when not the run's own,
/// the seats it leaves out and the ones it declares, as printed.
type Mixed = (
    &'static str,
    Up,
    Option<Vec<String>>,
    &'static str,
    &'static str,
);

/// Every mixed md1 the rows of `jf8_pr63`, `m13b_fold_r10`, `jf6_items`,
/// `jf8_b_advice`, `jf8_e_pr67`, `jf8_e_pr69` and `jf8_f_pr71` refuse, with
/// the seats it leaves out and the ones it declares, as printed.
fn every_mixed() -> Vec<Mixed> {
    let mut v = Vec::new();
    // jf8_pr63_2 and jf8_b_advice's `up_mixed` (the same md1).
    let mut u = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .fully_keyed();
    u.fp_over.insert(0, None);
    u.keys_for_keyed.push(0);
    v.push(("pr63/badv", u, None, "seat @0", "seat @1"));
    // m13b_fold_r10: a 2-of-3 at one path, @1 left out.
    let mut u = Up::new(m13b_common::MULTI);
    u.paths = Paths::Shared;
    u.fp_over = [(1u8, None)].into_iter().collect();
    v.push(("r10", u, None, "seat @1", "seats @0 and @2"));
    // jf6_r2_m1.
    let mut u = Up::new(m13b_common::MULTI).with(&["--accept-tip"]);
    u.fp_over.insert(1, None);
    v.push(("jf6", u, None, "seat @1", "seats @0 and @2"));
    // jf8_e_pr67_10: @1 alone declared.
    let mut u = Up::new(m13b_common::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"])
        .fully_keyed();
    u.fp_over.insert(0, None);
    u.fp_over.insert(2, None);
    v.push(("pr67", u, None, "seats @0 and @2", "seat @1"));
    // jf8_e_pr69_5: MIXED on testnet and mainnet, and the keyless one.
    for network in [Network::Testnet, Network::Main] {
        let mut u = full();
        u.network = network;
        u.fp_over.insert(0, None);
        if network == Network::Main {
            u.extra.push("--accept-tip".into());
        }
        v.push(("pr69 mixed", u, None, "seat @0", "seat @1"));
    }
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.fp_over.insert(0, None);
    v.push(("pr69 keyless", u, None, "seat @0", "seat @1"));
    // jf8_f_pr71_1 (review r272 I-1): the mixed 2-of-3 with C-2's key.
    let mut u = Up::new(m13b_common::MULTI).fully_keyed();
    u.seed_over
        .insert(1, Recipe::of(0, SeedLanguage::English, ""));
    u.seat_map_off = true;
    u.roles = Some(vec![
        "alice=creator:A".into(),
        "bob=cosigner:B".into(),
        "carol=cosigner:C".into(),
    ]);
    let u = u.with(&["--seat-map", "A,B,C"]);
    let md1 = md1_with(&u, &[], &[(2, None)]);
    v.push(("pr71 r272", u, Some(md1), "seat @2", "seats @0 and @1"));
    // A2's P1b.
    let (u, md1) = c2(None);
    v.push(("A2 P1b", u, Some(md1), "seat @1", "seat @0"));
    v
}

#[test]
fn jf8_f_a2_1_no_mixed_md1_refusal_prints_a_route() {
    // Sibling sweep of A2 I-1: every mixed md1 the rows refuse is refused
    // the same plain way, exit 1, naming the seats left out and declared,
    // and none prints `md encode`, `--fingerprint @` or `FP_`.
    for (name, u, md1, missing, declared) in every_mixed() {
        let o = match md1 {
            Some(md1) => mr(&args_with_md1(&u, &md1)),
            None => u.run(),
        };
        let head = format!(
            "mr: the md1's Fingerprints TLV declares no fingerprint for {missing}: {MIXED} (it declares one for {declared}): {POINTER}"
        );
        assert_eq!(o.status.code(), Some(2), "{name}: {}", text(&o));
        let t = text(&o);
        assert!(t.contains(&head), "{name}: {head}: {t}");
        plain_invalid(&o, &[]);
    }
}

#[test]
fn jf8_f_a2_1_keyed_seat_binding_refusal_prints_no_route() {
    // Sibling sweep of A2 I-1 (choice (b)): the keyed seat's binding
    // refusal, where the binding is the md1's key but carries another
    // fingerprint, is plain too, exit 2 (ruling 4, errata E105): DEAD (`deadbeef` declared at @0,
    // its true record bound) and C-2 with Bob's `bb5fc9ca` declared at @1
    // and the record of @1's key (seed A's, `472e815c`) bound `@1=`.
    let o = dead().run();
    no_route_code(
        &o,
        &[
            "mr: `@0=record 1`: its key does not satisfy seat @0 (the md1 card declares fingerprint deadbeef for it, and this key carries 472e815c)",
        ],
        2,
    );
    let (u, md1) = c2(Some(fp_b()));
    let mut a = args_with_md1(&u, &md1);
    a.extend(keys_arg(&[(1, rec(&m13b(0), &u.path(1)))]));
    let o = mr(&a);
    no_route_code(
        &o,
        &[
            "mr: `@1=record 1`: its key does not satisfy seat @1 (the md1 card declares fingerprint bb5fc9ca for it, and this key carries 472e815c)",
        ],
        2,
    );
}
