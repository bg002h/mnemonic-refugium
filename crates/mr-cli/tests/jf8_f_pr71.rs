//! JF8 Part F, spec PR 71's build (errata E58 "Part F: spec PR 71 build"):
//! the Build impact of §4 "Spec PR 70 prescription check" (spec PR 71,
//! merge `cac9fa0b`; the build-impact note
//! `design/agent-reports/journeys-r8/spec-pr71-build-impact.md`), under the
//! owner's scope ruling of 2026-10-07 ("Simplify first", spec fold H to
//! come): PR 71's items are remedy texts (the `@j=` binding sentences, the
//! readings, the mixed-md1 sentence), superseded by fold H and not built.
//! What PR 71 relies on is a refusal: the keyed seat's xpub check. These
//! rows pin that the prescription checks' wrong-card inputs are REFUSED,
//! exit code and seat and reason words, never remedy wording:
//! C-1 (the BIP-85 temporary-seed mix-up on cold @1) and C-2 (Bob's key
//! exported from Alice's device), each as given and as re-encoded with the
//! believed holder's fingerprint and that holder's record bound `@1=`.

use crate::jf8_e_pr69;
use crate::jf8_f_pr70;
use crate::m11_common;
use crate::m13b_common;

use jf8_e_pr69::{args_with_md1, full, text};
use jf8_f_pr70::*;
use m11_common::*;
use m13b_common::{Recipe, Up, W};
use mr_codec::seeds::SeedLanguage;

/// The xpub check's refusal at seat @`i` of the binding `key`.
fn another_key(i: u8, key: &str) -> String {
    format!("mr: `@{i}`: the md1 card carries this seat's xpub, and {key} is another key")
}

/// Asserts exit 2 (upgrade's key against its md1, ruling 4, errata E105),
/// every `words` in the text, and no card.
#[track_caller]
fn refused_invalid(o: &std::process::Output, words: &[&str]) {
    refused_code(o, words, 2);
}

#[track_caller]
fn refused_code(o: &std::process::Output, words: &[&str], c: i32) {
    code(o, c);
    let t = text(o);
    for w in words {
        assert!(t.contains(w), "{w}: {t}");
    }
    assert!(!t.contains("card:"), "no card: {t}");
}

// ---- C-1: the hot child's key on cold @1 -------------------------------------------

/// C-1's md1: hot seat @0 holds child 24/0 of seed A; cold @1 keyed with the
/// child's key at `m/48'/1'/1'/2'`, the child loaded when Bob's key was
/// exported; G declared at @0 and `fp1` at @1 (G as exported, or Bob's
/// `bb5fc9ca` as re-encoded from his signer's word); keyed at the hot seat
/// too when `keyed_hot`, else with the witness of that wallet.
fn c1(keyed_hot: bool, fp1: bitcoin::bip32::Fingerprint) -> (Up, Vec<String>) {
    let mut u = oh_record();
    u.keyed = if keyed_hot { vec![0, 1] } else { vec![1] };
    let p0 = u.path(0);
    let p1 = u.path(1);
    let child_at_1 = xpub_of(&child(0), &p1);
    let md1 = md1_with(&u, &[(1, child_at_1)], &[(0, Some(fp_g())), (1, Some(fp1))]);
    if !keyed_hot {
        u.witness = W::Raw(vec![
            "--witness-descriptor".into(),
            witness_of(&u, &[(0, xpub_of(&child(0), &p0)), (1, child_at_1)]),
        ]);
    }
    (u, md1)
}

/// C-1 as given (refused by check (f): the records' fingerprint is seat
/// @1's) and re-encoded with Bob's fingerprint, Bob's record bound `@1=`
/// (refused by the xpub check).
fn c1_refused(keyed_hot: bool) {
    let (u, md1) = c1(keyed_hot, fp_g());
    let mut a = args_with_md1(&u, &md1);
    a.extend(record_flags(&u, 0, None));
    refused_invalid(&run(&a), &["0b99c50a", "seat @1"]);
    let (u, md1) = c1(keyed_hot, fp_b());
    let bob = rec(&m13b(1), &u.path(1));
    let mut a = args_with_md1(&u, &md1);
    a.extend(keys_arg(&[(1, bob)]));
    a.extend(record_flags(&u, 0, None));
    refused_invalid(&run(&a), &[&another_key(1, "record 1")]);
}

#[test]
fn jf8_f_pr71_1_c1_keyed_hot_child_on_cold_refused_as_given_and_bound() {
    // The PR 70 check's C-1, keyed hot seat.
    c1_refused(true);
}

#[test]
fn jf8_f_pr71_1_c1_unkeyed_hot_child_on_cold_refused_as_given_and_bound() {
    // The same with the hot seat unkeyed (the witness of that wallet).
    c1_refused(false);
}

#[test]
fn jf8_f_pr71_1_cold_seat_bound_with_its_holders_record_issues() {
    // Guard (r268 I-2's honest end): where the md1's key at @1 is Bob's,
    // his record bound issues: the binding is the md1's key and carries the
    // declared fingerprint.
    let u = oh_record().fully_keyed();
    let bob = rec(&m13b(1), &u.path(1));
    let mut a = u.args();
    a.extend(keys_arg(&[(1, bob)]));
    a.extend(record_flags(&u, 0, None));
    let o = run(&a);
    code(&o, 0);
    assert_eq!(card_fps(&o, 2), vec![Some(fp_g()), Some(fp_b())]);
}

// ---- C-2: Bob's key exported from Alice's device ----------------------------------

/// C-2's md1: fully keyed, its @1 key seed A's at `m/48'/1'/1'/2'`, `fp1`
/// declared at @1 (A's as exported, or Bob's as re-encoded); `--seat-map
/// A,B`, no seeds.
fn c2(fp1: bitcoin::bip32::Fingerprint) -> (Up, Vec<String>) {
    let mut u = full();
    u.seed_over
        .insert(1, Recipe::of(0, SeedLanguage::English, ""));
    u.seat_map_off = true;
    let u = u.with(&["--seat-map", "A,B"]);
    let md1 = md1_with(&u, &[], &[(1, Some(fp1))]);
    (u, md1)
}

#[test]
fn jf8_f_pr71_1_c2_refused_as_given_and_bound() {
    // The PR 70 check's C-2: as given, refused by the letter check (equal
    // fingerprints under A and B); re-encoded with Bob's fingerprint, both
    // records bound, refused at @1 by the xpub check.
    let (u, md1) = c2(fp_a());
    refused_invalid(
        &mr(&args_with_md1(&u, &md1)),
        &["seats @0 and @1", "need one letter"],
    );
    let (u, md1) = c2(fp_b());
    let mut a = args_with_md1(&u, &md1);
    a.extend(keys_arg(&[
        (0, rec(&m13b(0), &u.path(0))),
        (1, rec(&m13b(1), &u.path(1))),
    ]));
    refused_invalid(&mr(&a), &[&another_key(1, "record 2")]);
}

#[test]
fn jf8_f_pr71_1_both_records_bound_to_a_right_md1_issue() {
    // Guard (r268 I-1's honest end): a right md1 with both records bound:
    // issued.
    let u = full();
    let mut a = u.args();
    a.extend(keys_arg(&[
        (0, rec(&m13b(0), &u.path(0))),
        (1, rec(&m13b(1), &u.path(1))),
    ]));
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(card_fps(&o, 2), vec![Some(fp_a()), Some(fp_b())]);
}

#[test]
fn jf8_f_pr71_1_md1_key_at_an_undeclared_path_refused_with_seed_and_bound() {
    // The PR 70 check's M-4 shape: the md1's @1 key seed A's at an
    // undeclared path, 472e815c declared at both, seed A given: refused
    // ("has seat @1's fingerprint"); re-encoded with Bob's fingerprint and
    // his record bound: refused by the xpub check.
    let u = full();
    let other = mr_codec::hot::derivation_path(&md_codec::OriginPath {
        components: [48u32, 1, 5, 2]
            .iter()
            .map(|v| md_codec::PathComponent {
                hardened: true,
                value: *v,
            })
            .collect(),
    });
    let a_key = xpub_of(&m13b(0), &other);
    let seeds = seeds_arg(&[&u.owners[0]]);
    let md1 = md1_with(&u, &[(1, a_key)], &[(1, Some(fp_a()))]);
    let mut a = args_with_md1(&u, &md1);
    a.extend(["--seeds".to_owned(), seeds.clone()]);
    refused_invalid(&mr(&a), &["has seat @1's fingerprint", "472e815c"]);
    let md1 = md1_with(&u, &[(1, a_key)], &[(1, Some(fp_b()))]);
    let mut a = args_with_md1(&u, &md1);
    a.extend(["--seeds".to_owned(), seeds]);
    a.extend(keys_arg(&[(1, rec(&m13b(1), &u.path(1)))]));
    refused_invalid(&mr(&a), &[&another_key(1, "record 1")]);
}

#[test]
fn jf8_f_pr71_1_c2_on_a_mixed_md1_refused_as_given_and_bound() {
    // Review r272 I-1's case: a mixed 2-of-3 (@1 seed A's key, 472e815c at
    // @0 and @1, nothing at @2) is refused at its admission naming seat @2;
    // re-encoded with Bob's fingerprint typed over @1's and his record bound,
    // with seat @2's: refused at @1 by the xpub check.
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
    let mixed = md1_with(&u, &[], &[(2, None)]);
    refused_invalid(
        &mr(&args_with_md1(&u, &mixed)),
        &["declares no fingerprint for seat @2"],
    );
    let over = md1_with(&u, &[], &[(1, Some(fp_b()))]);
    let mut a = args_with_md1(&u, &over);
    a.extend(keys_arg(&[
        (1, rec(&m13b(1), &u.path(1))),
        (2, rec(&m13b(2), &u.path(2))),
    ]));
    refused_invalid(&mr(&a), &[&another_key(1, "record 1")]);
}
