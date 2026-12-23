//! JF8 Part F, spec PR 70's build (errata E58 "Part F: spec PR 70 build"):
//! the Build impact of §4 "Journeys round 8 build: final review A" (spec
//! PR 70, merge `413cac1d`; the build-impact note
//! `design/agent-reports/journeys-r8/spec-pr70-build-impact.md`), as built
//! under the owner's scope ruling of 2026-10-07 ("Simplify first", spec
//! fold H to come): every new or changed refusal and check is built, with a
//! plain message (the seat and the reason); the remedy texts (md routes,
//! two-branch texts, "bind it" hints) are superseded by fold H and not
//! built. Each test is one TRACE row; the function name is the row's name.
//! Rows pin each refusal's exit code and its seat and reason words, never
//! remedy wording. Every seed is a public test seed (m13b: A `472e815c`, B
//! `bb5fc9ca`, C `44d92ec1`; child 24/0 of A, G `0b99c50a`, letter C); no
//! test prints a seed word.

use crate::jf8_e_pr69;
use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use jf8_e_pr69::{card_fp, full, text};
use m11_common::*;
use m13b_common::{Recipe, Up};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;
use mr_codec::seeds::{Seed, SeedLanguage};

/// The hot device's name, answered on stdin.
pub const DEV: &str = "Alice's phone\n";

/// `00000000`.
pub const ZERO: [u8; 4] = [0; 4];

/// `deadbeef`, the wrong fingerprint of the fixtures.
pub const DEAD: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

/// The m13b seed of letter `l`.
pub fn m13b(l: u8) -> Seed {
    SeedSpec::tag(l, m13b_common::TAG).seed().expect("seed")
}

/// Seed A's master fingerprint.
pub fn fp_a() -> Fingerprint {
    m13b(0).master_fingerprint()
}

/// Seed B's.
pub fn fp_b() -> Fingerprint {
    m13b(1).master_fingerprint()
}

/// Child 24/`i` of seed A.
pub fn child(i: u32) -> Seed {
    m13b(0).bip85_child(ChildLength::Words24, i).expect("child")
}

/// `seed`'s record at `path` (`[fp/path]tpub…`).
pub fn rec(seed: &Seed, path: &DerivationPath) -> String {
    m13a_common::record_of(seed, &path.to_string(), Network::Testnet)
}

/// `seed`'s xpub at `path`.
pub fn xpub_of(seed: &Seed, path: &DerivationPath) -> Xpub {
    seed.xpub_at(path, Network::Testnet).expect("xpub")
}

/// `u`'s md1 with its Pubkeys TLV entry for seat `i` replaced by `x` (the
/// md1 keys seat `i` with another key, as a mix-up exports it) and its
/// Fingerprints TLV entries `fps` set (`None`: none for that seat).
pub fn md1_with(u: &Up, keys: &[(u8, Xpub)], fps: &[(u8, Option<Fingerprint>)]) -> Vec<String> {
    let mut d = u.descriptor();
    for (i, x) in keys {
        let mut b = [0u8; 65];
        b[..32].copy_from_slice(x.chain_code.as_bytes());
        b[32..].copy_from_slice(&x.public_key.serialize());
        let mut v = d.tlv.pubkeys.clone().unwrap_or_default();
        v.retain(|(j, _)| j != i);
        v.push((*i, b));
        v.sort_by_key(|(j, _)| *j);
        d.tlv.pubkeys = Some(v);
    }
    for (i, f) in fps {
        let mut v = d.tlv.fingerprints.clone().unwrap_or_default();
        v.retain(|(j, _)| j != i);
        if let Some(f) = f {
            v.push((*i, f.to_bytes()));
        }
        v.sort_by_key(|(j, _)| *j);
        d.tlv.fingerprints = Some(v);
    }
    m13b_common::md1_strings(&d)
}

/// The wallet descriptor (receive chain) of an md1 whose every seat's key
/// is given in `keys` (seat, xpub), its paths `u`'s: a witness of the
/// funded wallet the md1 describes.
pub fn witness_of(u: &Up, keys: &[(u8, Xpub)]) -> String {
    let mut d = u.keyed_descriptor();
    let pks: Vec<(u8, [u8; 65])> = keys
        .iter()
        .map(|(i, x)| {
            let mut b = [0u8; 65];
            b[..32].copy_from_slice(x.chain_code.as_bytes());
            b[32..].copy_from_slice(&x.public_key.serialize());
            (*i, b)
        })
        .collect();
    d.tlv.pubkeys = Some(pks);
    md_codec::to_miniscript::to_miniscript_descriptor_with_network(
        &d,
        0,
        Network::Testnet.to_bitcoin(),
    )
    .expect("descriptor")
    .to_string()
}

/// Runs `a`, answering the hot device's name.
pub fn run(a: &[String]) -> Output {
    m13a_common::run_with_stdin(a, DEV)
}

/// `--keys @i=<record>` for each pair.
pub fn keys_arg(v: &[(u8, String)]) -> Vec<String> {
    let mut a = vec!["--keys".to_owned()];
    a.extend(v.iter().map(|(i, r)| format!("@{i}={r}")));
    a
}

/// The minted card's declared fingerprints.
pub fn card_fps(o: &Output, n: u8) -> Vec<Option<Fingerprint>> {
    (0..n).map(|i| card_fp(o, i)).collect()
}

/// A record run of `u`'s hot seat @0 (child 24/`i` of seed A, letter C):
/// `--hot @0 --hot-child A:24 --hot-record A/24/<i>=<word> --hot-key` the
/// four account records and the hot path's (the `pr45_build.rs`
/// `up_record` shape), `--hot-parent-passphrase no --first-hot-child A`;
/// `records` replaces the records when given.
pub fn record_flags(u: &Up, i: u32, records: Option<Vec<String>>) -> Vec<String> {
    let c = child(i);
    let word = c
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let mut a: Vec<String> = ["--hot", "@0", "--hot-child", "A:24"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    a.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}={word}"),
        "--hot-key".to_owned(),
    ]);
    match records {
        Some(r) => a.extend(r),
        None => a.extend(hot_records(u, i)),
    }
    a.extend(
        ["--hot-parent-passphrase", "no", "--first-hot-child", "A"]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    a
}

/// Child 24/`i`'s records: the four accounts and `u`'s seat @0 path.
pub fn hot_records(u: &Up, i: u32) -> Vec<String> {
    let c = child(i);
    let mut v: Vec<String> = ["m/86'/1'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"]
        .iter()
        .map(|p| m13a_common::record_of(&c, p, Network::Testnet))
        .collect();
    v.push(rec(&c, &u.path(0)));
    v
}

/// The owner-heir md1 whose seat @0 is child 24/0 of seed A (G, letter C)
/// and seat @1 seed B, for a record run (no `--hot` flags of its own, no
/// seeds), roles alice (A) and bob (B).
pub fn oh_record() -> Up {
    let mut u = Up::new(m13b_common::OH)
        .hot(0, SeedSpec::tag(0, m13b_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    assert_eq!(u.hot.as_ref().expect("hot").index, 0);
    u.hot.as_mut().expect("hot").flags = false;
    u
}

/// G, child 24/0's master fingerprint.
pub fn fp_g() -> Fingerprint {
    child(0).master_fingerprint()
}

// ---- (1) a given seed that disproves the md1's fingerprint ------------------

/// The refusal's head (spec §5c *A seed that disproves a declared
/// fingerprint*, kept with its md route by the spec fold "Seat advice
/// simplified"; `fh_items` runs the route): seat @`i`, seed `n` deriving
/// its key with `f`, the md1's declared `c`.
pub fn seed_refusal(i: u8, c: &str, n: usize, f: &str) -> String {
    format!(
        "mr: seat @{i}: seed {n}, which derives its key, has master fingerprint {f}, but the md1 card declares {c} for it: the md1 was encoded with a wrong one, and signers match keys by master fingerprint, so a card declaring {c} would fail at every signer: re-encode it, giving {f} for seat @{i}"
    )
}

/// Asserts `o` is the seed refusal `want`, exit 2 (ruling 4, errata E105), before any card.
fn refused(o: &Output, want: &str) {
    code(o, 2);
    let t = text(o);
    assert!(t.contains(want), "{t}");
    assert!(!t.contains("card:"), "no card: {t}");
}

/// FULL with seat @0's fingerprint `deadbeef` and no binding, seed A given.
fn dead_seed() -> Up {
    let mut u = full();
    u.fp_over.insert(0, Some(DEAD));
    let a = seeds_arg(&[&u.owners[0]]);
    u.with(&["--seeds", &a])
}

#[test]
fn jf8_f_pr70_1_seed_disproving_a_keyed_seats_fingerprint_is_refused() {
    // Spec §5c *A seed that disproves a declared fingerprint*, §7 `upgrade`
    // (final review A I-1): the seed derives keyed seat @0's key and has
    // 472e815c, the md1 declares deadbeef: refused (was: issued, exit 0, a
    // card declaring deadbeef). The honest md1 with the same seed issues.
    refused(
        &dead_seed().run(),
        &seed_refusal(0, "deadbeef", 1, "472e815c"),
    );
    let u = full();
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u.with(&["--seeds", &a]).run();
    code(&o, 0);
    assert_eq!(card_fps(&o, 2), vec![Some(fp_a()), Some(fp_b())]);
}

#[test]
fn jf8_f_pr70_1_seed_with_passphrase_is_compared_with_its_passphrase() {
    // The seed derives the key only with its passphrase, so the
    // fingerprint compared is the seed's with it; never echoed.
    let pw = "jf8-f-pr70-pass";
    let mut u = full();
    u.seed_over
        .insert(0, Recipe::of(0, SeedLanguage::English, pw));
    let f = u.seed(0).master_fingerprint();
    assert_ne!(f, fp_a());
    u.fp_over.insert(0, Some(DEAD));
    let a = seeds_arg(&[&u.owners[0]]);
    let u = u.with(&["--seeds", &a, "--passphrase", "1=-"]);
    let o = u.run_in(&format!("{pw}\n{pw}\n"));
    refused(&o, &seed_refusal(0, "deadbeef", 1, &f.to_string()));
    assert!(!text(&o).contains(pw), "the passphrase is never printed");
}

/// The owner-heir md1 both of whose seats seed A fills, fully keyed, seed A
/// given.
fn one_seed_two_seats() -> Up {
    let mut u = full();
    u.seed_over
        .insert(1, Recipe::of(0, SeedLanguage::English, ""));
    u.roles = Some(vec!["alice=creator:A".into()]);
    let a = seeds_arg(&[&u.owners[0]]);
    u.with(&["--seeds", &a])
}

#[test]
fn jf8_f_pr70_1_one_seed_two_seats_both_wrong_refused_at_the_lowest() {
    // One seed in two seats, both declared deadbeef: refused at seat @0.
    let mut u = one_seed_two_seats();
    u.fp_over.insert(0, Some(DEAD));
    u.fp_over.insert(1, Some(DEAD));
    refused(&u.run(), &seed_refusal(0, "deadbeef", 1, "472e815c"));
    // Guard: both declared right, issued.
    let o = one_seed_two_seats().run();
    code(&o, 0);
    assert_eq!(card_fps(&o, 2), vec![Some(fp_a()), Some(fp_a())]);
}

#[test]
fn jf8_f_pr70_1_one_seed_two_seats_one_wrong_refused_at_the_wrong_one() {
    // Review r265 I-1: the md1 declaring the seed's fingerprint at @0 and a
    // wrong one at @1, whose key the seed also derives: refused at @1.
    let mut u = one_seed_two_seats();
    u.fp_over.insert(1, Some(DEAD));
    refused(&u.run(), &seed_refusal(1, "deadbeef", 1, "472e815c"));
}

#[test]
fn jf8_f_pr70_1_two_seeds_swapped_refused() {
    // Review r265 I-1: @0's and @1's fingerprints swapped, both seeds
    // given: refused at seat @0 (a fingerprint the md1 declares for another
    // seat is compared too).
    let mut u = full();
    u.fp_over.insert(0, Some(fp_b().to_bytes()));
    u.fp_over.insert(1, Some(fp_a().to_bytes()));
    let ab = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    refused(
        &u.with(&["--seeds", &ab]).run(),
        &seed_refusal(0, "bb5fc9ca", 1, "472e815c"),
    );
}

#[test]
fn jf8_f_pr70_1_unkeyed_seat_rewritten_record_beside_its_seed_refused() {
    // An unkeyed seat bound to its record rewritten with the md1's wrong
    // fingerprint (so its binding check passes), beside its seed: refused.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.keyed = vec![0];
    u.fp_over.insert(1, Some(DEAD));
    let r = u.record(1);
    u.record_over.insert(1, format!("[deadbeef{}", &r[9..]));
    let b = seeds_arg(&[&u.owners[1]]);
    refused(
        &u.with(&["--seeds", &b]).run(),
        &seed_refusal(1, "deadbeef", 1, "bb5fc9ca"),
    );
}

#[test]
fn jf8_f_pr70_1_zero_declared_seat_with_its_seed_issues() {
    // §9 Q38 (guard): a declared 00000000 is not compared; the card keeps it.
    let mut u = full();
    u.fp_over.insert(0, Some(ZERO));
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u.with(&["--seeds", &a]).run();
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), Some(Fingerprint::from(ZERO)));
}

#[test]
fn jf8_f_pr70_1_tlvless_md1_mistyped_record_beside_its_seed_issues_with_the_seeds() {
    // Guard: an md1 without the Fingerprints TLV, a record mistyped
    // deadbeef, its seed given: not refused (the md1 declares nothing); the
    // card carries the seed's fingerprint, with a warning.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.md1_fps = false;
    let r = u.record(1);
    u.record_over.insert(1, format!("[deadbeef{}", &r[9..]));
    let b = seeds_arg(&[&u.owners[1]]);
    let o = u.with(&["--seeds", &b]).run();
    code(&o, 0);
    has(&o, "deadbeef");
    assert_eq!(card_fp(&o, 1), Some(fp_b()));
}

// ---- (1) the letter check never compares `00000000` ----------------------------

#[test]
fn jf8_f_pr70_1_letter_check_does_not_compare_zero_in_upgrade() {
    // Review r269 I-1, §9 Q38: an md1 declaring 00000000 at two keyed
    // seats, `--seat-map A,B`: issued (was: refused, "equal master
    // fingerprints need one letter"), both kept.
    let mut u = full();
    u.fp_over.insert(0, Some(ZERO));
    u.fp_over.insert(1, Some(ZERO));
    let o = u.run();
    code(&o, 0);
    lacks(&o, "need one letter");
    assert_eq!(
        card_fps(&o, 2),
        vec![Some(Fingerprint::from(ZERO)), Some(Fingerprint::from(ZERO))]
    );
}

#[test]
fn jf8_f_pr70_1_letter_check_does_not_compare_zero_in_create() {
    // The same in `create` ("`00000000` not compared here, in `create` or
    // `upgrade`"): two `[00000000/…]` records under letters A and B, with
    // their consents: minted.
    let mut c = m13a_common::Cr::new(m13a_common::OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=cosigner:B"]);
    for i in 0..2u32 {
        let r = c.record(i);
        let at = r.find('/').expect("/");
        c.record_over.insert(i, format!("[00000000{}", &r[at..]));
    }
    let o = c
        .with(&["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"])
        .run();
    code(&o, 0);
    lacks(&o, "need one letter");
}

#[test]
fn jf8_f_pr70_1_letter_check_still_compares_real_fingerprints() {
    // Guard: equal real fingerprints under two letters are still refused.
    let mut u = full();
    u.fp_over.insert(1, Some(fp_a().to_bytes()));
    u.seat_map_off = true;
    let o = u.with(&["--seat-map", "A,B"]).run();
    code(&o, 2);
    has(&o, "seats @0 and @1");
    has(&o, "need one letter");
}

// ---- (2) the unkeyed seat's binding check ---------------------------------------

/// U1: the md1 keys seat @0 and declares `deadbeef` for unkeyed @1, whose
/// true record is bound.
fn u1() -> Up {
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.keyed = vec![0];
    u.fp_over.insert(1, Some(DEAD));
    u
}

#[test]
fn jf8_f_pr70_2_u1_unkeyed_binding_with_another_fingerprint_refused() {
    // Final review A I-2, U1 (guard: the check as built, its text
    // unchanged): refused at the binding, exit 2 (ruling 4, errata E105).
    let o = u1().run();
    code(&o, 2);
    has(&o, "`@1=record 1`: its key does not satisfy seat @1");
    has(&o, "deadbeef");
}

#[test]
fn jf8_f_pr70_2_u2_with_the_seats_seed_same() {
    // U2: the same with seat @1's seed given.
    let u = u1();
    let b = seeds_arg(&[&u.owners[1]]);
    let o = u.with(&["--seeds", &b]).run();
    code(&o, 2);
    has(&o, "`@1=record 1`: its key does not satisfy seat @1");
}
