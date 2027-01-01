//! Spec PR 45 ("Minting from the hot child's public record", §9 Q43, §3,
//! §5c, §7, §7a) and spec PR 47 ("Record runs check the parent's
//! fingerprint", §9 Q43) at the CLI: `create` and `upgrade` with
//! `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and
//! `--hot-parent-fp` in seed L's place, the sharing form of `--hot-on`,
//! and `verify`'s parentage form, the closing sitting's check. Each test is
//! one TRACE row (its name is the row's).
//!
//! Every seed is a public test seed (`m13a_common`); the hot child's words
//! are derived here only to read its word 1 and its public record.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13a_common::*;
use m13b_common::Up;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, ChildLength};
use mr_codec::seeds::Seed;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// Seed A (the default owner of typed @0).
fn seed_a() -> Seed {
    SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed")
}

/// The owner-heir preset with `--hot @0 --hot-child A:24`, seed A filling
/// no seat, seed B the heir's (typed @1).
fn oh_hot_seeds(seeds: &[u32]) -> Cr {
    Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(seeds)
        .with(&["--hot", "@0", "--hot-child", "A:24"])
}

/// The child entry of a minted card.
fn child_entry(o: &Output) -> mr_codec::header::Child {
    let c = minted(o, Network::Testnet);
    c.header
        .bundle
        .iter()
        .flatten()
        .find_map(|e| match e {
            BundleEntry::Account {
                seed: AccountSeed::Letter { child: Some(c), .. },
                ..
            } => Some(*c),
            _ => None,
        })
        .expect("a child entry")
}

/// Child `len`/`i` of `parent`.
fn child_of(parent: &Seed, len: ChildLength, i: u32) -> Seed {
    parent.bip85_child(len, i).expect("child")
}

/// A child's word 1.
fn word1(child: &Seed) -> String {
    child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned()
}

/// Seed A's master fingerprint (m13a tag).
const FP_A: &str = "f422b5bc";
/// Seed B's (m13a tag).
const FP_B: &str = "4b79d969";
/// Seed D's (m13a tag).
const FP_D: &str = "994b64df";
/// Child A/24/0's (letter C).
const FP_A24_0: &str = "10f7771b";

/// The S template of spec §5c's `--hot-on` record vector: a hot seat at
/// typed `@3`.
const S_T: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";

/// The owner-heir preset, seeds A (typed @0, creator) and B (@1, heir),
/// no hot seat: a card with a seat of letter A.
fn oh_cold() -> Cr {
    Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// `c` plus a record run for `value` with `child`'s records at the four
/// accounts and at typed `@hot`'s path, and `--hot-parent-passphrase no`.
fn rec(c: Cr, value: &str, child: &Seed, hot: Option<u32>) -> Cr {
    let coin = c.network.coin_type();
    let mut paths: Vec<String> = [86, 84, 49, 44]
        .iter()
        .map(|p| format!("m/{p}'/{coin}'/0'"))
        .collect();
    if let Some(j) = hot {
        paths.push(c.path(j));
    }
    let mut a = vec![
        "--hot-record".to_owned(),
        value.to_owned(),
        "--hot-key".to_owned(),
    ];
    for p in &paths {
        a.push(record_of(child, p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    c.with(&refs)
}

/// The record value `A/<len>/<i>=<word 1>` of child `len`/`i` of seed A.
fn value_a(len: ChildLength, i: u32) -> String {
    format!(
        "A/{}/{i}={}",
        len.words(),
        word1(&child_of(&seed_a(), len, i))
    )
}

/// Child 24/`i` of seed A.
fn a24(i: u32) -> Seed {
    child_of(&seed_a(), ChildLength::Words24, i)
}

/// A record run on the owner-heir preset, hot `@0` (seed A fills no
/// seat), child A/24/`i`, `--first-hot-child A`.
pub(super) fn oh_record(i: u32) -> Cr {
    rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, i),
        &a24(i),
        Some(0),
    )
}

/// The parentage form's arguments: the card, `--network`, `--seeds`, the
/// record (`--hot-record <value> --hot-key … --hot-parent-passphrase no`)
/// and `extra`.
fn sitting_args(
    card: &[String],
    network: Network,
    seeds: &str,
    value: &str,
    child: &Seed,
    hot_path: Option<String>,
    extra: &[&str],
) -> Vec<String> {
    let mut a = vec!["verify".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(["--network".to_owned(), network.to_string()]);
    if !seeds.is_empty() {
        a.extend(["--seeds".to_owned(), seeds.to_owned()]);
    }
    let coin = network.coin_type();
    let mut paths: Vec<String> = [86, 84, 49, 44]
        .iter()
        .map(|p| format!("m/{p}'/{coin}'/0'"))
        .collect();
    paths.extend(hot_path);
    a.extend([
        "--hot-record".to_owned(),
        value.to_owned(),
        "--hot-key".to_owned(),
    ]);
    for p in &paths {
        a.push(record_of(child, p, network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    a
}

/// `--seeds` of the m13a test seeds of these letters.
fn seeds_of_letters(letters: &[u8]) -> String {
    let specs: Vec<SeedSpec> = letters
        .iter()
        .map(|l| SeedSpec::tag(*l, m13a_common::TAG))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    seeds_arg(&refs)
}

/// The minted card's set id.
fn set_id(o: &Output) -> String {
    minted(o, Network::Testnet).set_id().to_hex()
}

/// The sibling arguments for a minted card.
fn sibling_of(o: &Output) -> String {
    card_strings(o).join(" ")
}

/// Asserts a check that said no (exit 1, errata E105) whose stderr holds
/// `text`.
#[track_caller]
fn no(o: &Output, text: &str) {
    code(o, 1);
    has(o, text);
}

/// Asserts a refusal (exit 2, errata E105) whose stderr holds `text`.
#[track_caller]
fn refused(o: &Output, text: &str) {
    code(o, 2);
    has(o, text);
}

/// Asserts a usage error of the command line alone (exit 64, errata E105)
/// whose stderr holds `text`.
#[track_caller]
fn usage(o: &Output, text: &str) {
    code(o, 64);
    has(o, text);
}

/// Seed `word` of the M15 signet rehearsal's partition: its 24 words are
/// the word 24 times (its index 24 times, cut to 256 bits).
fn m15_words(word: &str) -> String {
    vec![word; 24].join(" ")
}

/// The M15 partition seed of `word` (English-list index `index`).
fn m15_seed(index: u16) -> Seed {
    let mut bits: Vec<bool> = Vec::with_capacity(264);
    for _ in 0..24 {
        bits.extend((0..11).rev().map(|b| (index >> b) & 1 == 1));
    }
    let entropy: Vec<u8> = bits[..256]
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
        .collect();
    Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &entropy, "").expect("seed")
}

// ---------------------------------------------------------------------
// Spec PR 45: `create` and `upgrade` from the hot child's public record.
// ---------------------------------------------------------------------

#[test]
fn pr45_record_mint_byte_identical_m15() {
    // Spec PR 45 build impact (6), r174 N-4: on the M15 rehearsal's seeds
    // (bacon, letter B, the creator; zebra, letter P, the heir), a record
    // mint is byte-identical to the parent-seed mint whose search takes the
    // same index.
    let bacon = m15_seed(138);
    let zebra = m15_seed(2044);
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "bob=heir:P"])
        .hot_seat(0);
    c.network = Network::Signet;
    let p1 = c.path(1);
    c.record_over
        .insert(1, record_of(&zebra, &p1, Network::Signet));
    c.letter_over.insert(1, 'P');
    c = c.with(&[
        "--hot",
        "@0",
        "--hot-child",
        "B:24",
        "--first-hot-child",
        "B",
    ]);
    let seed_run = c
        .clone()
        .with(&[
            "--seeds",
            &format!("{},{}", m15_words("bacon"), m15_words("zebra")),
        ])
        .run_in(DEV);
    ok(&seed_run);
    let e = child_entry_on(&seed_run, Network::Signet);
    let child = child_of(&bacon, e.length, u32::from(e.index));
    let value = format!("B/24/{}={}", e.index, word1(&child));
    let record_run = rec(
        c.with(&["--seeds", &m15_words("zebra")]),
        &value,
        &child,
        Some(0),
    )
    .run_in(DEV);
    ok(&record_run);
    assert_eq!(card_strings(&seed_run), card_strings(&record_run));
    has(
        &record_run,
        &format!(
            "hot child 24/{} of seed B taken from its public record, not checked against seed B: run the closing checklist's parentage check before the first deposit",
            e.index
        ),
    );
}

/// The child entry of a card minted on `network`.
fn child_entry_on(o: &Output, network: Network) -> mr_codec::header::Child {
    minted(o, network)
        .header
        .bundle
        .iter()
        .flatten()
        .find_map(|e| match e {
            BundleEntry::Account {
                seed: AccountSeed::Letter { child: Some(c), .. },
                ..
            } => Some(*c),
            _ => None,
        })
        .expect("a child entry")
}

/// The S template's run: seats A, B, D at typed `@0` … `@2`, the hot seat
/// at `@3`, its letter in `--seat-map` the child's (C, A/24/0's).
fn s_cr() -> Cr {
    let mut c = Cr::new(S_T)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,B,D"])
        .hot_seat(3);
    c.owners[2] = SeedSpec::tag(3, m13a_common::TAG);
    c.seat_map_off = false;
    c.letter_over.insert(3, 'C');
    c
}

/// Spec §5c's S: a record mint with `--hot @3 --first-hot-child A` that
/// takes A/24/0 (seat letters A, B, D: child 24/0's letter C is free).
fn card_s() -> Output {
    let c = s_cr();
    let c = rec(
        c.with(&[
            "--hot",
            "@3",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--hot-parent-fp",
            FP_A,
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(3),
    );
    let o = c.run_in(DEV);
    ok(&o);
    o
}

#[test]
fn pr45_hot_on_record_vector_s_then_v() {
    // Spec §5c's `--hot-on` record vector (r174 C-1): S takes A/24/0 with
    // its fingerprint in its TLV; V, from the same record value with
    // `--hot-on S --sibling S`, has S confirmed by fingerprint, history
    // floor 0 = i, and passes; at V's sitting seed A confirms S and
    // `--hot-on S` passes.
    let s = card_s();
    let sc = minted(&s, Network::Testnet);
    let e = child_entry(&s);
    assert_eq!((e.index, e.child_letter), (0, 2));
    let fps = sc.descriptor().tlv.fingerprints.clone().expect("TLV");
    assert!(
        fps.iter().any(|(i, f)| *i == 3 && hex4(f) == FP_A24_0),
        "{fps:?}"
    );
    let sid = set_id(&s);
    // V on the owner-heir preset with `--hot @1` (the heir's seat), seat
    // @0 seed B's, at round 1 (off S's paths, the collision test); seed A
    // fills no seat.
    let mut vc = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,B"])
        .hot_seat(1)
        .with(&["--hot", "@1", "--hot-child", "A:24"]);
    vc.owners[0] = SeedSpec::tag(1, m13a_common::TAG);
    vc.rounds.insert(0, 1);
    vc.rounds.insert(1, 1);
    let vc = vc.seeds_of(&[0]);
    let vpath = vc.path(1);
    let v = rec(
        vc.with(&["--hot-on", &sid, "--sibling", &sibling_of(&s)]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(1),
    )
    .run_in(DEV);
    ok(&v);
    assert_eq!(child_entry(&v).index, 0);
    let vcard = card_strings(&v);
    let o = run_with_stdin(
        &sitting_args(
            &vcard,
            Network::Testnet,
            &seeds_of_letters(&[0, 1]),
            "A/24/0",
            &a24(0),
            Some(vpath),
            &["--hot-on", &sid, "--sibling", &sibling_of(&s)],
        ),
        "",
    );
    ok(&o);
    has(&o, "verify: passed for hot child 24/0's parentage");
}

/// Four bytes as hex.
fn hex4(b: &[u8; 4]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        s.push_str(&format!("{x:02x}"));
        s
    })
}

/// A seed-run card on the owner-heir preset, hot `@0`, child of seed A at
/// the first free index (`--first-hot-child A`), seeds `parent` and B.
fn oh_seed_card(parent: &SeedSpec) -> Output {
    oh_seed_card_pw(parent, None)
}

/// [`oh_seed_card`] with seed A given with passphrase `pw` (asked again on
/// stdin, seed A filling no seat).
fn oh_seed_card_pw(parent: &SeedSpec, pw: Option<&str>) -> Output {
    let specs = [parent.clone(), SeedSpec::tag(1, m13a_common::TAG)];
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    let pass: Vec<String> = pw
        .map(|_| vec!["--passphrase".to_owned(), "1=-".to_owned()])
        .unwrap_or_default();
    let pass: Vec<&str> = pass.iter().map(String::as_str).collect();
    let o = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&[
            "--seeds",
            &seeds_arg(&refs),
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .with(&pass)
        .run_in(&match pw {
            Some(p) => format!("{p}\n{p}\n{p}\n{DEV}"),
            None => DEV.to_owned(),
        });
    ok(&o);
    o
}

#[test]
fn pr45_record_cross_check_refused() {
    // Spec §5c check (g): a record whose fingerprint is a given card's hot
    // child under another entry is refused, by fingerprint.
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    assert_eq!(child_entry(&x).index, 0);
    let xid = set_id(&x);
    let c = rec(
        oh_hot_seeds(&[1]).with(&["--sibling", &sibling_of(&x)]),
        &format!("A/24/1={}", word1(&a24(0))),
        &a24(0),
        Some(0),
    );
    let o = c.run_in(&format!("yes\n{DEV}"));
    refused(
        &o,
        &format!(
            "the record of hot child 24/1 is set {xid}'s hot child 24/0 by fingerprint: these are that child's words, not child 24/1: give the words of child 24/1"
        ),
    );
    // The compromised form comes first, whatever the entry.
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--sibling", &sibling_of(&x), "--compromised", &xid]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        &format!(
            "the record of hot child 24/0 is the hot child of compromised set {xid}: this is the thief's key: make a new child above the floor"
        ),
    );
}

#[test]
fn pr45_record_tried_child_above_refused() {
    // Spec §5c *Tried children*: one above the hot child's index (of the
    // other length) is refused.
    let c = rec(
        oh_hot_seeds(&[1]).with(&[
            "--first-hot-child",
            "A",
            "--hot-record",
            &value_a(ChildLength::Words12, 1),
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    );
    let o = c.run_in(DEV);
    refused(
        &o,
        "tried child 12/1 of seed A is above hot child 24/0: its words were where the record was made, and no floor covers it: make the hot child at an index above 1",
    );
}

#[test]
fn pr45_record_tried_child_device_line() {
    // Spec §5c: the tried children go onto the device line.
    let o = rec(
        oh_hot_seeds(&[1]).with(&[
            "--first-hot-child",
            "A",
            "--hot-record",
            &value_a(ChildLength::Words12, 0),
        ]),
        &value_a(ChildLength::Words24, 1),
        &a24(1),
        Some(0),
    )
    .run_in(DEV);
    ok(&o);
    let sid = set_id(&o);
    has(
        &o,
        &format!("device Alice's phone: child 24/1 of seed A; sets {sid}; tried, not used: A/12/0"),
    );
}

#[test]
fn pr45_record_hot_value_refusals() {
    // Spec §5c check (b).
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words12, 0),
        &child_of(&seed_a(), ChildLength::Words12, 0),
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        "no `--hot-record` value is at `--hot-child`'s length 24",
    );
    let b0 = child_of(
        &SeedSpec::tag(1, m13a_common::TAG).seed().expect("seed"),
        ChildLength::Words24,
        0,
    );
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &format!("B/24/0={}", word1(&b0)),
        &b0,
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        "`--hot-record B/24/0` does not match `--hot-child A:24`: the record must be of the child `--hot-child` names",
    );
}

#[test]
fn pr45_record_floor_refused() {
    // Spec §5c check (i): every given card naming A counts, so its index
    // is a floor.
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--sibling", &sibling_of(&x)]),
        &format!("A/24/0={}", word1(&a24(0))),
        &a24(0),
        Some(0),
    );
    // A/24/0 is X's own child: check (g) passes (same entry), (i) refuses.
    let o = o.run_in(DEV);
    refused(
        &o,
        &format!(
            "hot child 24/0 of seed A is at or below the floor 0 of seed A's children, both lengths (at or below set {xid}'s hot child 24/0): make the child at an index above 0 on seed A's signer"
        ),
    );
}

#[test]
fn pr45_record_letter_taken_refused() {
    // Spec §5c check (h): child 24/0's letter C on a card whose heir seat
    // is seed C's.
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:C"])
        .hot_seat(0);
    c.owners[1] = SeedSpec::tag(2, m13a_common::TAG);
    let c = c
        .seeds_of(&[1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    let o = rec(
        c.with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        "hot child 24/0's letter C is seat @1's on this card: make child 24/1 on seed A's signer, and give child 24/0 too, as tried",
    );
}

#[test]
fn pr45_record_and_seed_refused() {
    // Spec §5c: the record takes seed L's place; both are refused.
    let o = rec(
        oh_hot_seeds(&[0]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        "`--hot-record` takes the place of seed A: give seed A in `--seeds` or its hot child's public record, not both",
    );
}

#[test]
fn pr45_record_paths_checked() {
    // Spec §5c check (d): a missing path, then one at an unused path.
    let child = a24(0);
    let c = oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]);
    let mut a = vec![
        "--hot-record".to_owned(),
        value_a(ChildLength::Words24, 0),
        "--hot-key".to_owned(),
    ];
    for p in ["m/86'/1'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"] {
        a.push(record_of(&child, p, Network::Testnet));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.clone().with(&refs).run_in(DEV);
    refused(
        &o,
        "`--hot-key` has no record at m/270028'/1'/0': give the hot child's record at each of m/86'/1'/0', m/84'/1'/0', m/49'/1'/0', m/44'/1'/0', m/270028'/1'/0'",
    );
    let o = rec(c, &value_a(ChildLength::Words24, 0), &child, Some(0))
        .with(&[
            "--hot-key",
            &record_of(&child, "m/48'/1'/0'/2'", Network::Testnet),
        ])
        .run_in(DEV);
    refused(
        &o,
        "`--hot-key` record 6 is at m/48'/1'/0'/2', a path the record does not use",
    );
}

#[test]
fn pr45_record_one_fingerprint() {
    // Spec §5c check (e): the records carry one fingerprint.
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    );
    let mut a = o.args();
    // Record 2 from another child.
    let at = a.iter().position(|x| x == "--hot-key").expect("--hot-key") + 2;
    a[at] = record_of(&a24(1), "m/84'/1'/0'", Network::Testnet);
    let o = run_with_stdin(&a, DEV);
    refused(
        &o,
        &format!(
            "`--hot-key` records 1 and 2 carry master fingerprints {FP_A24_0} and 75285ee0: the records are one child's, with one fingerprint: export them again from the child on its signer"
        ),
    );
}

#[test]
fn pr45_record_passphrase_yes_refused() {
    // Spec §5c *Passphrased parents*: this build's `verify` took no
    // passphrase, and the mint refused `yes` (retired by spec PR 51).
    let mut a = oh_record(0).args();
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "yes".to_owned();
    // Spec PR 51 (re-pinned): the refusal is retired, since the parentage
    // form takes seed A's passphrase; the run mints, and its checklist
    // carries `yes` and the passphrase gloss.
    let o = run_with_stdin(&a, DEV);
    ok(&o);
    has(
        &o,
        "this child was made from seed A with its passphrase: the same seed with another passphrase gives another child",
    );
    has(&o, " --hot-parent-passphrase yes ");
    has(
        &o,
        "; give seed A's passphrase when `mr` asks for it, twice; if it begins or ends with a space, add `--passphrase-exact`)",
    );
}

#[test]
fn pr45_record_prints_and_checklist() {
    // Spec §5c, §7 `create`: the "not checked" line, the passphrase line,
    // and the closing checklist's parentage step with the record filled in.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    has(
        &o,
        "hot child 24/0 of seed A taken from its public record, not checked against seed A: run the closing checklist's parentage check before the first deposit",
    );
    let step = line_starting(
        &o,
        "  - before the first deposit, check hot child 24/0's parentage with seed A at a sitting",
    );
    let child = a24(0);
    let want = format!(
        "(child fingerprint {FP_A24_0}, BIP 86 first address {}): `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\" --hot-record A/24/0 --hot-key \"{}\"",
        mr_codec::export::account(
            &child,
            mr_codec::header::Purpose::Bip86,
            0,
            Network::Testnet
        )
        .expect("account")
        .first_address,
        record_of(&child, "m/86'/1'/0'", Network::Testnet)
    );
    assert!(step.contains(&want), "{step}\nwant {want}");
    assert!(
        step.contains(" --hot-parent-passphrase no --first-hot-child A` (MR1_CARD this card; SEEDS_YOU_HOLD, typed at its seeds prompt, seed A and every other seed your role lists that has no passphrase of its own, one seed per line, a seed with its own passphrase given by its seat's plate or record in `--keys`; KEY_1, KEY_2 and so on the plate or record of each seat your kit holds one for, the hot seat's mk1 plate included, one quoted value each)"),
        "{step}"
    );
    assert!(
        !step.contains("=") || !step.contains(&word1(&child)),
        "no word 1: {step}"
    );
}

#[test]
fn pr45_record_kit_notes_newest_hot_child() {
    // Spec §5c *Its kit notes* (r175 I-1): a record run without `--hot-on`
    // writes the "newest hot child" line.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let sid = set_id(&o);
    has(
        &o,
        &format!(
            "newest hot child of seed A known to this create: 24/0, set {sid}: give set {sid} to every later `create` with `--hot-child A`"
        ),
    );
}

#[test]
fn pr45_record_parent_keys_refused() {
    // Spec §5c check (f): records of seed A's own keys, seed A filling a
    // cold seat, are another seed's keys.
    let a = seed_a();
    let c = s_cr();
    let c = c.with(&[
        "--hot",
        "@3",
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
        "--hot-parent-fp",
        FP_A,
    ]);
    let o = rec(c, &value_a(ChildLength::Words24, 0), &a, Some(3)).run_in(DEV);
    refused(
        &o,
        &format!(
            "the record's fingerprint {FP_A} is seat @0's (seed A): these keys are seed A's, not child 24/0 of seed A: load the child on the signer before exporting its keys, and never in place of a seed that is not backed up"
        ),
    );
}

/// A new card with no hot seat on the owner-heir preset at round 1 (off
/// the round-0 cards' paths): seats D (typed @0, creator) and B (@1,
/// heir), seed A listed by the creator but seated nowhere.
fn sharing_cr() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,D", "bob=heir:B"]);
    c.owners[0] = SeedSpec::tag(3, m13a_common::TAG);
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    c
}

/// A cheap-wallet-only card (no hot seat) of child A/24/0, minted with
/// seed A seated at typed @0 (`--first-hot-child A`).
fn cheap_card() -> Output {
    let o = oh_cold()
        .seeds_of(&[0])
        .with(&["--hot-child", "A:24", "--first-hot-child", "A"])
        .run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, 0);
    o
}

#[test]
fn pr45_sharing_form_from_record() {
    // Spec §5c *Sharing the cheap wallet*: `--hot-on` without `--hot`,
    // from a record; the named card's hot seat confirms the child by
    // fingerprint.
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let o = rec(
        sharing_cr().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &xid,
            "--sibling",
            &sibling_of(&x),
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        None,
    )
    .run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    assert_eq!((e.index, e.child_letter), (0, 2));
    has(
        &o,
        &format!("shares child 24/0 with set {xid}; it is not a history record"),
    );
}

#[test]
fn pr45_sharing_form_from_seed() {
    // The sharing form with seed A given (the parser admits `--hot-on`
    // without `--hot` in `create`).
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let o = sharing_cr()
        .with(&[
            "--seeds",
            &seeds_of_letters(&[0]),
            "--hot-child",
            "A:24",
            "--hot-on",
            &xid,
            "--sibling",
            &sibling_of(&x),
        ])
        .run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, 0);
}

#[test]
fn pr45_sharing_form_no_hot_seat_card() {
    // A named card with no hot seat is admitted by entry equality and the
    // owner's own answer; a no is refused.
    let x = cheap_card();
    let xid = set_id(&x);
    let c = rec(
        sharing_cr().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &xid,
            "--sibling",
            &sibling_of(&x),
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        None,
    );
    let o = c.run_in(&format!("no\n{DEV}"));
    refused(
        &o,
        &format!(
            "set {xid} is not counted as your own card: the sharing form names only a card that is seed A's history: answer yes only if it is, or drop `--hot-on {xid}`"
        ),
    );
    let o = c.run_in(&format!("yes\n{DEV}"));
    ok(&o);
    has(
        &o,
        &format!(
            "set {xid} has no hot seat: its child 24/0 is taken as this one by its entry alone, unconfirmed (a child letter matches 1 time in 16 by chance); the closing sitting checks it with seed A"
        ),
    );
}

#[test]
fn pr45_sharing_form_hint() {
    // `hot_on_hints` on a new card with no hot seat.
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let o = sharing_cr()
        .with(&[
            "--seeds",
            &seeds_of_letters(&[0]),
            "--hot-child",
            "A:24",
            "--sibling",
            &sibling_of(&x),
        ])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "to name set {xid}'s cheap hot wallet on this card in place of a new child, pass `--hot-on {xid}` (the sharing form)"
        ),
    );
}

#[test]
fn pr45_upgrade_hot_on_without_hot_usage() {
    // `upgrade` takes no sharing form: `--hot-on` without `--hot` is a
    // usage error.
    let up =
        Up::new(m13b_common::OH).with(&["--hot-child", "A:24", "--hot-on", "0011223344556677"]);
    let o = up.run();
    code(&o, 64);
    has(&o, "required arguments were not provided");
    has(&o, "--hot");
}

// ---------------------------------------------------------------------
// The closing sitting: `verify`'s parentage form.
// ---------------------------------------------------------------------

/// The sitting of `card` (an `oh_record`-like card, hot seat typed @0 at
/// round 0) with `seeds`, the record of `child` as `value`, and `extra`.
fn oh_sitting(card: &[String], seeds: &str, value: &str, child: &Seed, extra: &[&str]) -> Output {
    run_with_stdin(
        &sitting_args(
            card,
            Network::Testnet,
            seeds,
            value,
            child,
            Some(oh_hot_seeds(&[1]).path(0)),
            extra,
        ),
        "",
    )
}

#[test]
fn pr45_sitting_passes() {
    // Spec §7 `verify`, parentage form: the pass lines.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let child = a24(0);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &child,
        &["--first-hot-child", "A"],
    );
    ok(&v);
    let addr = mr_codec::export::account(
        &child,
        mr_codec::header::Purpose::Bip86,
        0,
        Network::Testnet,
    )
    .expect("account")
    .first_address;
    has(
        &v,
        &format!(
            "hot child 24/0 is seed A's child: its letter, master fingerprint {FP_A24_0}, hot seat key and four accounts match; BIP 86 first address {addr}"
        ),
    );
    has(
        &v,
        &format!(
            "seed A (no passphrase) has master fingerprint {FP_A}: add this line to the creator's kit notes"
        ),
    );
    // Re-pinned for journeys r8 R8-14 (errata E58 Part C): seed A is given
    // here with no passphrase, so the line names that, not a passphrase it
    // was not given.
    lacks(&v, "with its passphrase, has master fingerprint");
    has(&v, "verify: passed for hot child 24/0's parentage");
    // The word 1 is optional, and checked when given.
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        &value_a(ChildLength::Words24, 0),
        &child,
        &["--first-hot-child", "A"],
    );
    ok(&v);
}

#[test]
fn pr45_sitting_wrong_index_refused() {
    // A mislabelled index: child 24/2's words and keys given as A/24/1
    // pass online; the sitting refuses them.
    let c2 = a24(2);
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &format!("A/24/1={}", word1(&c2)),
        &c2,
        Some(0),
    )
    .run_in(DEV);
    ok(&o);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/1",
        &c2,
        &["--first-hot-child", "A"],
    );
    no(
        &v,
        "hot child 24/1 of seed A does not match this card and its record: its letter differs: first check seed A and its passphrase as typed here; if they are right, the child was made from another seed, at another index or with another passphrase: before any deposit, make child 24/1 again on seed A's signer, mint again and engrave again",
    );
}

#[test]
fn pr45_sitting_other_passphrase_refused() {
    // A child made from seed A with a passphrase, minted as made without:
    // the sitting with seed A (no passphrase) refuses it.
    let pa = SeedSpec::with_passphrase(0, m13a_common::TAG, "pr45-other")
        .seed()
        .expect("seed");
    let i = (0..16)
        .find(|&i| ![0, 1].contains(&child_of(&pa, ChildLength::Words24, i).letter()))
        .expect("a free index");
    let child = child_of(&pa, ChildLength::Words24, i);
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &format!("A/24/{i}={}", word1(&child)),
        &child,
        Some(0),
    )
    .run_in(DEV);
    ok(&o);
    // The first part that differs, in the spec's order: the letter of the
    // child seed A (no passphrase) makes at `i`, else its master
    // fingerprint.
    let part = if child_of(&seed_a(), ChildLength::Words24, i).letter() == child.letter() {
        "master fingerprint"
    } else {
        "letter"
    };
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        &format!("A/24/{i}"),
        &child,
        &["--first-hot-child", "A"],
    );
    no(
        &v,
        &format!(
            "hot child 24/{i} of seed A does not match this card and its record: its {part} differs: first check seed A and its passphrase as typed here; if they are right, the child was made from another seed, at another index or with another passphrase: before any deposit, make child 24/{i} again on seed A's signer, mint again and engrave again"
        ),
    );
}

#[test]
fn pr45_sitting_parent_keys_text() {
    // Seed A's own keys as the record (seed A seated nowhere, no field)
    // pass online; the sitting names them.
    let a = seed_a();
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &a,
        Some(0),
    )
    .run_in(DEV);
    ok(&o);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a,
        &["--first-hot-child", "A"],
    );
    no(
        &v,
        "the record's keys are seed A's own, not its child's: load child 24/0 on the signer before exporting its keys, and never in place of a seed that is not backed up, then mint again and engrave again",
    );
}

#[test]
fn pr45_sitting_seed_l_missing_refused() {
    // Step (1): seed A must be given once; the child's own words prove no
    // parentage.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let card = card_strings(&o);
    let child = a24(0);
    let want = "seed A, the hot child's parent, must be given once in `--seeds`: the child's own words prove no parentage";
    let v = oh_sitting(
        &card,
        &seeds_of_letters(&[1]),
        "A/24/0",
        &child,
        &["--first-hot-child", "A"],
    );
    refused(&v, want);
    let words = format!("{},{}", child.words_text().as_str(), seeds_of_letters(&[1]));
    let v = oh_sitting(&card, &words, "A/24/0", &child, &["--first-hot-child", "A"]);
    refused(&v, want);
}

#[test]
fn pr45_sitting_record_not_entry_refused() {
    // Step (2): the record must be this card's child entry.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/1",
        &a24(0),
        &["--first-hot-child", "A"],
    );
    no(
        &v,
        "the record names child A/24/1, but this card's child entry is A/24/0: give the record this card was minted from",
    );
}

#[test]
fn pr45_sitting_passphrase_answer_refused() {
    // Step (1): `--hot-parent-passphrase` against seed A as given.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let mut a = sitting_args(
        &card_strings(&o),
        Network::Testnet,
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        Some(oh_hot_seeds(&[1]).path(0)),
        &["--first-hot-child", "A"],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "yes".to_owned();
    // Spec PR 51 (re-pinned): `yes` now asks for seed A's passphrase on
    // stdin; two empty answers are seed A without one.
    let v = run_with_stdin(&a, "\n\n");
    no(
        &v,
        "`--hot-parent-passphrase yes` does not match seed A as given here (without a passphrase): give seed A as the child was made from it",
    );
}

#[test]
fn pr45_sitting_floor_refused() {
    // Step (4): given history the mint lacked, the index at or below the
    // plan's floor is refused.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        &["--retire-child", "A/24/0"],
    );
    no(
        &v,
        "hot child 24/0 of seed A is at or below seed A's floor 0 (at or below child 24/0 named by `--retire-child`): it may be a child issued or retired before; before any deposit, mint again with a child above index 0",
    );
}

/// The first index of seed `parent`'s 24-word children above `above` (or
/// from 0) whose letter is not in `taken`.
fn free_index(parent: &Seed, above: Option<u32>, taken: &[u8]) -> u32 {
    (above.map_or(0, |a| a + 1)..16)
        .find(|&i| !taken.contains(&child_of(parent, ChildLength::Words24, i).letter()))
        .expect("a free index")
}

#[test]
fn pr45_sitting_search_lower_index_print() {
    // Step (4): a card the mint counted (another seed of letter A's) is
    // disproved at the sitting, so the search would have taken a lower
    // index: printed, and the sitting passes.
    let x = oh_seed_card_pw(&SeedSpec::tag(0, m13a_common::TAG), Some("pr45-other"));
    let k = u32::from(child_entry(&x).index);
    let a = seed_a();
    let j = free_index(&a, None, &[0, 1]);
    let i = free_index(&a, Some(j.max(k)), &[0, 1]);
    let mut c = oh_hot_seeds(&[1]);
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    let hot_path = c.path(0);
    let child = a24(i);
    let o = rec(
        c.with(&["--first-hot-child", "A", "--sibling", &sibling_of(&x)]),
        &value_a(ChildLength::Words24, i),
        &child,
        Some(0),
    )
    .run_in(&format!("no\n{DEV}"));
    ok(&o);
    let v = run_with_stdin(
        &sitting_args(
            &card_strings(&o),
            Network::Testnet,
            &seeds_of_letters(&[0, 1]),
            &format!("A/24/{i}"),
            &child,
            Some(hot_path),
            &["--first-hot-child", "A", "--sibling", &sibling_of(&x)],
        ),
        "",
    );
    ok(&v);
    has(
        &v,
        &format!(
            "with seed A, the search would have taken child 24/{j}, not 24/{i}: indexes {j} to {} of seed A, both lengths, are used up, as indexes passed over always are (§5c); nothing to do",
            i - 1
        ),
    );
}

#[test]
fn pr45_sitting_seat_lines_beside_refused() {
    // `--seat-lines` beside `--hot-record` is refused (exit 1).
    let v = run_with_stdin(
        &[
            "verify".to_owned(),
            "--network".to_owned(),
            "testnet".to_owned(),
            "--seat-lines".to_owned(),
            "seat key: x".to_owned(),
            "--seeds".to_owned(),
            seeds_of_letters(&[0]),
            "--hot-record".to_owned(),
            "A/24/0".to_owned(),
            "--hot-key".to_owned(),
            record_of(&a24(0), "m/86'/1'/0'", Network::Testnet),
            "--hot-parent-passphrase".to_owned(),
            "no".to_owned(),
        ],
        "",
    );
    usage(
        &v,
        "`--seat-lines` reads no card: give it with `--seeds` alone",
    );
}

#[test]
fn pr45_verify_usage_errors() {
    // The parentage form's flag errors are usage errors (exit 2).
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let card = card_strings(&o);
    let base = sitting_args(
        &card,
        Network::Testnet,
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        Some(oh_hot_seeds(&[1]).path(0)),
        &[],
    );
    // The line itself parses and passes (the positive control).
    let mut control = base.clone();
    control.extend(["--first-hot-child".to_owned(), "A".to_owned()]);
    ok(&run_with_stdin(&control, ""));
    // A flag of the form without `--hot-record`, each well formed, so only
    // the `requires` rule can refuse it.
    let hot_key = record_of(&a24(0), &oh_hot_seeds(&[1]).path(0), Network::Testnet);
    let sib = sibling_of(&o);
    for extra in [
        vec!["--hot-key", hot_key.as_str()],
        vec!["--hot-parent-passphrase", "no"],
        vec!["--hot-parent-fp", FP_A],
        vec!["--sibling", sib.as_str()],
        vec!["--bundle-card", sib.as_str()],
        vec!["--sibling-keys", hot_key.as_str()],
        vec!["--retire-child", "A/24/0"],
        vec!["--compromised", "0011223344556677"],
        vec!["--first-hot-child", "A"],
        vec!["--hot-on", "0011223344556677"],
    ] {
        let mut a = vec!["verify".to_owned()];
        a.extend(card.iter().cloned());
        a.extend(testnet());
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        let o = mr(&a);
        code(&o, 64);
        has(&o, "required arguments were not provided");
        has(&o, "--hot-record");
    }
    // A second `--hot-record`; one beside `--digest` or `--set-id`; a
    // malformed one.
    let mut a = base.clone();
    a.extend(["--hot-record".to_owned(), "A/24/1".to_owned()]);
    code(&mr(&a), 64);
    let mut a = base.clone();
    a.extend(["--digest".to_owned(), "0011223344556677".to_owned()]);
    code(&mr(&a), 64);
    let mut a = base.clone();
    a.extend(["--set-id".to_owned(), "0011223344556677".to_owned()]);
    code(&mr(&a), 64);
    let mut a = base.clone();
    let at = a.iter().position(|x| x == "--hot-record").expect("flag") + 1;
    a[at] = "A/24/16".to_owned();
    code(&mr(&a), 2);
}

#[test]
fn pr45_create_usage_errors() {
    // Spec §5c (a): the record flags' syntax and dependencies are the
    // parser's (exit 2), in `create` and `upgrade`.
    let base = oh_record(0).args();
    // The line itself parses and mints.
    ok(&run_with_stdin(&base, DEV));
    let mut a = base.clone();
    let at = a.iter().position(|x| x == "--hot-record").expect("flag") + 1;
    a[at] = "A/24/0".to_owned();
    code(&run_with_stdin(&a, DEV), 2);
    let mut a = base.clone();
    let at = a.iter().position(|x| x == "--hot-record").expect("flag");
    a.drain(at..at + 2);
    code(&run_with_stdin(&a, DEV), 64);
    let mut a = base.clone();
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag");
    a.drain(at..at + 2);
    code(&run_with_stdin(&a, DEV), 64);
    let mut a = base.clone();
    let at = a.iter().position(|x| x == "--hot-key").expect("flag") + 1;
    a[at] = "not-a-record".to_owned();
    code(&run_with_stdin(&a, DEV), 2);
    // `upgrade`: `--hot-key` without `--hot-record`.
    let up = Up::new(m13b_common::OH).with(&[
        "--hot-key",
        &record_of(&a24(0), "m/86'/1'/0'", Network::Testnet),
    ]);
    code(&up.run(), 64);
}

// ---------------------------------------------------------------------
// `upgrade` from a record, and its sittings with `--against`.
// ---------------------------------------------------------------------

/// The m13b test seed of letter `l`.
fn m13b(l: u8) -> Seed {
    SeedSpec::tag(l, m13b_common::TAG).seed().expect("seed")
}

/// An `upgrade` of the owner-heir md1 whose stored seat 0 holds child
/// 24/`i` of the m13b seed A (seat 1 the m13b seed B), from that child's
/// record: `--hot @0 --hot-child A:24`, `extra`.
fn up_record(i: u32, md1: impl Fn(&mut Up), extra: &[&str]) -> (Up, Vec<String>) {
    let mut up = Up::new(m13b_common::OH)
        .hot(0, SeedSpec::tag(0, m13b_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    up.hot.as_mut().expect("hot").index = i;
    up.hot.as_mut().expect("hot").flags = false;
    md1(&mut up);
    let child = child_of(&m13b(0), ChildLength::Words24, i);
    let mut a = up.args();
    a.extend(
        ["--hot", "@0", "--hot-child", "A:24"]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    a.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ]);
    for p in ["m/86'/1'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"] {
        a.push(record_of(&child, p, Network::Testnet));
    }
    a.push(record_of(&child, &up.path(0).to_string(), Network::Testnet));
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    (up, a)
}

/// The sitting of an `upgrade` card from [`up_record`] with `--against`
/// its md1.
fn up_sitting(up: &Up, card: &[String], i: u32, against: &[String], extra: &[&str]) -> Output {
    let child = child_of(&m13b(0), ChildLength::Words24, i);
    let mut e = vec!["--against".to_owned(), against.join(" ")];
    e.extend(extra.iter().map(|s| (*s).to_owned()));
    let refs: Vec<&str> = e.iter().map(String::as_str).collect();
    let seeds = seeds_arg(&[
        &SeedSpec::tag(0, m13b_common::TAG),
        &SeedSpec::tag(1, m13b_common::TAG),
    ]);
    run_with_stdin(
        &sitting_args(
            card,
            Network::Testnet,
            &seeds,
            &format!("A/24/{i}"),
            &child,
            Some(up.path(0).to_string()),
            &refs,
        ),
        "",
    )
}

#[test]
fn pr45_upgrade_record_passes_hot_seat_excluded() {
    // `upgrade` from a record: the md1's hot seat, whose fingerprint is the
    // record's, is left out of check (f); its sitting with `--against`
    // passes.
    let i = free_index(&m13b(0), None, &[0, 1]);
    let (up, a) = up_record(i, |_| {}, &["--first-hot-child", "A"]);
    let o = run_with_stdin(&a, DEV);
    ok(&o);
    let v = up_sitting(
        &up,
        &card_strings(&o),
        i,
        &up.md1(),
        &["--first-hot-child", "A"],
    );
    ok(&v);
    has(
        &v,
        &format!("verify: passed for hot child 24/{i}'s parentage"),
    );
}

#[test]
fn pr45_upgrade_thief_tail() {
    // Check (g)'s compromised refusal in `upgrade` (r177 M-2).
    let i = free_index(&m13b(0), None, &[0, 1]);
    let mut xc = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0);
    xc.owners = vec![
        SeedSpec::tag(0, m13b_common::TAG),
        SeedSpec::tag(1, m13b_common::TAG),
    ];
    let x = xc
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .run_in(DEV);
    ok(&x);
    assert_eq!(u32::from(child_entry(&x).index), i);
    let xid = set_id(&x);
    let (_, a) = up_record(
        i,
        |u| u.sibling = Vec::new(),
        &["--sibling", &sibling_of(&x), "--compromised", &xid],
    );
    let o = run_with_stdin(&a, DEV);
    refused(
        &o,
        &format!(
            "the record of hot child 24/{i} is the hot child of compromised set {xid}: this is the thief's key: `upgrade` keeps the md1's hot child, which is the thief's key: move this md1's funds with `create` now"
        ),
    );
}

/// An mr1 card whose child entry names A/24/k of another seed of letter A
/// (the m13b seed A with a passphrase), on the m13b seeds' card.
fn other_a_card() -> Output {
    let mut xc = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0);
    xc.owners = vec![
        SeedSpec::tag(0, m13b_common::TAG),
        SeedSpec::tag(1, m13b_common::TAG),
    ];
    // Rounds 1: off the md1's and the other cards' paths.
    xc.rounds.insert(0, 1);
    xc.rounds.insert(1, 1);
    let x = xc
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--passphrase",
            "1=-",
        ])
        .run_in(&format!("pr45-other\npr45-other\npr45-other\n{DEV}"));
    ok(&x);
    x
}

/// The search-lower case in `upgrade`: the md1's hot child at an index
/// above both the other card's and the first free one.
fn up_lower(md1: impl Fn(&mut Up)) -> (Up, Output, u32, u32, Output) {
    let x = other_a_card();
    let k = u32::from(child_entry(&x).index);
    let a = m13b(0);
    let j = free_index(&a, None, &[0, 1]);
    let i = free_index(&a, Some(j.max(k)), &[0, 1]);
    let (up, args) = up_record(
        i,
        |u| {
            u.sibling = Vec::new();
            md1(u);
        },
        &["--first-hot-child", "A", "--sibling", &sibling_of(&x)],
    );
    let o = run_with_stdin(&args, &format!("no\n{DEV}"));
    ok(&o);
    (up, o, j, i, x)
}

#[test]
fn pr45_sitting_upgrade_lower_index_refused() {
    // Step (4) with `--against` and a hot seat: j < i is refused, as an
    // `upgrade` from seed A would refuse.
    let (up, o, j, i, x) = up_lower(|_| {});
    let v = up_sitting(
        &up,
        &card_strings(&o),
        i,
        &up.md1(),
        &["--first-hot-child", "A", "--sibling", &sibling_of(&x)],
    );
    no(
        &v,
        &format!(
            "with seed A, `upgrade` would take child 24/{j}, not the md1's hot child 24/{i}: an `upgrade` from seed A refuses this md1 too: move its funds with `create`"
        ),
    );
}

#[test]
fn pr45_sitting_upgrade_witness_only_refused() {
    // The same with a witness-only hot seat (no fingerprint, no key).
    // Re-pinned by JF8 Part E (spec PR 67 (10)): an md1 that declares no
    // fingerprint for that seat alone is refused, so the md1 carries no
    // Fingerprints TLV at all.
    let (up, o, j, i, x) = up_lower(|u| {
        u.md1_fps = false;
    });
    let v = up_sitting(
        &up,
        &card_strings(&o),
        i,
        &up.md1(),
        &["--first-hot-child", "A", "--sibling", &sibling_of(&x)],
    );
    no(
        &v,
        &format!("with seed A, `upgrade` would take child 24/{j}, not the md1's hot child 24/{i}"),
    );
}

#[test]
fn pr45_sitting_wrong_md1_refused_first() {
    // `--against`'s (0, 0) check runs before step (1).
    let (up, o, _, i, x) = up_lower(|_| {});
    let mut other = up.clone();
    other.owners[1] = SeedSpec::tag(1, "pr45-other-md1");
    let v = up_sitting(
        &up,
        &card_strings(&o),
        i,
        &other.md1(),
        &["--first-hot-child", "A", "--sibling", &sibling_of(&x)],
    );
    no(&v, "member (0, 0) does not match the md1 card");
    assert!(
        !err(&v).contains("`upgrade` would take child"),
        "{}",
        err(&v)
    );
}

#[test]
fn pr45_sitting_upgrade_cheap_child_passes() {
    // An `upgrade` with no hot seat (a new cheap-wallet child) is checked
    // as a `create`'s, `--against` given.
    let up = Up::new(m13b_common::OH);
    let a = m13b(0);
    let i = free_index(&a, None, &[0, 1]);
    let child = child_of(&a, ChildLength::Words24, i);
    let mut args = up.args();
    args.extend(
        [
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--hot-parent-fp",
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    args.push(a.master_fingerprint().to_string());
    args.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ]);
    for p in ["m/86'/1'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"] {
        args.push(record_of(&child, p, Network::Testnet));
    }
    args.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    let o = run_with_stdin(&args, DEV);
    ok(&o);
    // The checklist step carries no `--against` without `--hot`.
    let step = line_starting(&o, "  - before the first deposit, check hot child");
    assert!(!step.contains("--against"), "{step}");
    let seeds = seeds_arg(&[
        &SeedSpec::tag(0, m13b_common::TAG),
        &SeedSpec::tag(1, m13b_common::TAG),
    ]);
    let v = run_with_stdin(
        &sitting_args(
            &card_strings(&o),
            Network::Testnet,
            &seeds,
            &format!("A/24/{i}"),
            &child,
            None,
            &["--against", &up.md1().join(" "), "--first-hot-child", "A"],
        ),
        "",
    );
    ok(&v);
    has(
        &v,
        &format!(
            "hot child 24/{i} is seed A's child: its letter, master fingerprint {} and four accounts match",
            child.master_fingerprint()
        ),
    );
}

// ---------------------------------------------------------------------
// Spec PR 47: record runs check the parent's fingerprint.
// ---------------------------------------------------------------------

/// Seed A with another passphrase: another seed of letter A.
fn a_other() -> Seed {
    seed_in(
        0,
        m13a_common::TAG,
        32,
        mr_codec::seeds::SeedLanguage::English,
        "pr47-other",
    )
}

/// A cheap-wallet-only record run (no hot seat) on `c`, child A/24/0
/// (`--first-hot-child A`), its records at the four accounts.
fn cheap_rec(c: Cr) -> Cr {
    rec(
        c.with(&["--hot-child", "A:24", "--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        None,
    )
}

#[test]
fn pr47_seat_of_l_no_field_refused() {
    // (2): a seat of letter A requires the field.
    let o = cheap_rec(oh_cold()).run_in(DEV);
    refused(
        &o,
        "this card has seat @0 of letter A, the hot child's parent's letter: give `--hot-parent-fp <fp>`, seed A's master fingerprint with the passphrase the child was made with, read from seed A's own signer or plate, so that `mr` can check that seat's seed is seed A",
    );
}

/// `oh_cold` with typed @0's record from another seed of letter A.
fn oh_cold_other() -> Cr {
    let mut c = oh_cold();
    let p = c.path(0);
    c.record_over
        .insert(0, record_of(&a_other(), &p, Network::Testnet));
    c
}

#[test]
fn pr47_seat_other_fp_refused() {
    // (2): a seat of letter A with another seed's fingerprint.
    let fx = a_other().master_fingerprint();
    let o = cheap_rec(oh_cold_other().with(&["--hot-parent-fp", FP_A])).run_in(DEV);
    refused(
        &o,
        &format!(
            "seat @0 has letter A but fingerprint {fx}, not seed A's {FP_A} (`--hot-parent-fp`): another seed of letter A, or seed A with another passphrase, fills it, and the hot entry names its parent by letter: choose a parent whose letter no other seed has, or read `--hot-parent-fp` again from seed A's own signer or plate (never from this seat), and check the passphrase"
        ),
    );
}

/// An `upgrade` of the owner-heir md1 (m13b seeds A at seat 0, B at seat
/// 1, `md1` adjusting it) with a cheap-wallet child A/24/i from its
/// record (`--first-hot-child A`), `extra`.
fn up_cheap(md1: impl Fn(&mut Up), extra: &[&str]) -> (Up, Vec<String>, u32, Seed) {
    let mut up = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=heir:B"]);
    md1(&mut up);
    let a = m13b(0);
    let i = free_index(&a, None, &[0, 1]);
    let child = child_of(&a, ChildLength::Words24, i);
    let mut args = up.args();
    args.extend(
        ["--hot-child", "A:24", "--first-hot-child", "A"]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    args.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ]);
    for p in ["m/86'/1'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"] {
        args.push(record_of(&child, p, Network::Testnet));
    }
    args.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    args.extend(extra.iter().map(|s| (*s).to_owned()));
    (up, args, i, child)
}

/// The m13b seed A with another passphrase.
fn m13b_other() -> m13b_common::Recipe {
    m13b_common::Recipe::of(0, mr_codec::seeds::SeedLanguage::English, "pr47-other")
}

#[test]
fn pr47_upgrade_seat_other_fp_tail() {
    // (2) in `upgrade`: the md1's seat of letter A with another seed's
    // fingerprint, `upgrade`'s tail.
    let fa = m13b(0).master_fingerprint().to_string();
    let fx = m13b_other().seed().master_fingerprint();
    let (_, args, _, _) = up_cheap(
        |u| {
            u.seed_over.insert(0, m13b_other());
        },
        &["--hot-parent-fp", &fa],
    );
    let o = run_with_stdin(&args, DEV);
    refused(
        &o,
        &format!(
            "seat @0 has letter A but fingerprint {fx}, not seed A's {fa} (`--hot-parent-fp`): another seed of letter A, or seed A with another passphrase, fills it, and the hot entry names its parent by letter: choose a parent whose letter no other seed has, or read `--hot-parent-fp` again from seed A's own signer or plate (never from this seat), and check the passphrase; `upgrade` keeps the md1's hot child, so this md1 cannot be upgraded from this record: move its funds with `create`"
        ),
    );
}

/// The warning of a seat of letter A with no known fingerprint.
const NO_FP_WARNING: &str = "warning: seat @0 has letter A, the hot child's parent's, but no fingerprint known here: its seed cannot be told from seed A online; the closing sitting checks it with seed A; to check it now, mint with seed A in `--seeds` in place of `--hot-record`";

/// A cheap-wallet record mint whose seat of letter A (typed @0) carries
/// `00000000`, its key `seat0`'s; the field seed A's.
fn zero_fp_card(seat0: &Seed) -> (Cr, Output) {
    let mut c = oh_cold();
    let p = c.path(0);
    let r = record_of(seat0, &p, Network::Testnet);
    let end = r.find('/').expect("record");
    c.record_over.insert(0, format!("[00000000{}", &r[end..]));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    let o = cheap_rec(
        c.clone()
            .with(&["--hot-parent-fp", FP_A, "--accept-typed-letter", "@0"]),
    )
    .run_in(DEV);
    ok(&o);
    (c, o)
}

#[test]
fn pr47_zero_fp_seat_warned_minted() {
    // (2): a seat of letter A whose fingerprint is not known is warned
    // about, not refused.
    let (_, o) = zero_fp_card(&seed_a());
    assert!(
        err_lines(&o).iter().any(|l| l == NO_FP_WARNING),
        "{}",
        err(&o)
    );
}

/// The sitting of a cheap-wallet card of child A/24/0 with seeds A and B
/// and `extra`.
fn cheap_sitting(card: &[String], extra: &[&str]) -> Output {
    run_with_stdin(
        &sitting_args(
            card,
            Network::Testnet,
            &seeds_of_letters(&[0, 1]),
            "A/24/0",
            &a24(0),
            None,
            extra,
        ),
        "",
    )
}

#[test]
fn pr47_sitting_zero_fp_seat_other_seed_refused() {
    // Step (1): the seat of unknown fingerprint is checked by seed A's key.
    let (c, o) = zero_fp_card(&a_other());
    let key = format!("@0={}", c.record(0));
    let v = cheap_sitting(
        &card_strings(&o),
        &["--first-hot-child", "A", "--keys", &key],
    );
    no(
        &v,
        "seat @0 has letter A, but seed A's key at m/270028'/1'/0' is not its key: another seed of letter A, or seed A with another passphrase, fills it, and the hot entry names its parent by letter: before any deposit, choose a parent whose letter no other seed has, mint again and engrave again",
    );
}

#[test]
fn pr47_sitting_zero_fp_seat_seed_l_passes() {
    let (c, o) = zero_fp_card(&seed_a());
    let key = format!("@0={}", c.record(0));
    let v = cheap_sitting(
        &card_strings(&o),
        &["--first-hot-child", "A", "--keys", &key],
    );
    ok(&v);
    has(&v, "verify: passed for hot child 24/0's parentage");
}

#[test]
fn pr47_sitting_zero_fp_seat_seed_l_passes_whatever_parent_the_record_states() {
    let (c, o) = zero_fp_card(&seed_a());
    let record = c.record(0);
    let (origin, text) = record.split_once(']').expect("a record");
    for parent in [[0; 4], [0x0b, 0xad, 0xca, 0xfe]] {
        let mut x: bitcoin::bip32::Xpub = text.parse().expect("an xpub");
        assert_ne!(x.parent_fingerprint.to_bytes(), parent);
        x.parent_fingerprint = parent.into();
        let key = format!("@0={origin}]{x}");
        let v = cheap_sitting(
            &card_strings(&o),
            &["--first-hot-child", "A", "--keys", &key],
        );
        ok(&v);
        has(&v, "verify: passed for hot child 24/0's parentage");
    }
}

#[test]
fn pr47_sitting_no_fingerprint_give_plate() {
    // Step (1): such a seat whose key nothing here gives.
    let (_, o) = zero_fp_card(&seed_a());
    let v = cheap_sitting(&card_strings(&o), &["--first-hot-child", "A"]);
    refused(
        &v,
        "seat @0 has letter A and no fingerprint: give its plate or record in `--keys`, so that seed A can be checked against it",
    );
}

#[test]
fn pr47_seat_seed_l_passes() {
    // Seed A on its seat, the field its fingerprint.
    let o = cheap_rec(oh_cold().with(&["--hot-parent-fp", FP_A])).run_in(DEV);
    ok(&o);
    // The field goes into the sitting's command.
    let step = line_starting(
        &o,
        "  - before the first deposit, check hot child 24/0's parentage",
    );
    assert!(
        step.contains(&format!(
            " --hot-parent-passphrase no --hot-parent-fp {FP_A} --first-hot-child A`"
        )),
        "{step}"
    );
}

#[test]
fn pr47_upgrade_md1_tlv_equal_passes() {
    // `upgrade`: the md1's TLV entry for its seat of letter A equals the
    // field.
    let fa = m13b(0).master_fingerprint().to_string();
    let (_, args, _, _) = up_cheap(|_| {}, &["--hot-parent-fp", &fa]);
    ok(&run_with_stdin(&args, DEV));
}

#[test]
fn pr47_no_seat_of_l_no_field_passes() {
    // (3): with no seat of letter A but a hot seat, the field is optional.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    assert!(!err(&o).contains("of letter A"), "{}", err(&o));
}

#[test]
fn pr47_field_other_letter_seat_refused() {
    // (4): the field equal to a seat of another letter, on this card.
    let o = oh_record(0).with(&["--hot-parent-fp", FP_B]).run_in(DEV);
    refused(
        &o,
        &format!(
            "seat @1 has letter B but seed A's fingerprint {FP_B} (`--hot-parent-fp`): one seed has one letter: check seat @1's letter (`--seat-map` or `--word1`) and `--hot-parent-fp`"
        ),
    );
}

#[test]
fn pr47_field_given_card_seat_refused() {
    // (4) on a given card's seat: "set <id>'s seat @<j> …".
    let mut x = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["dave=creator:D", "bob=heir:B"]);
    x.owners[0] = SeedSpec::tag(3, m13a_common::TAG);
    x.rounds.insert(0, 1);
    x.rounds.insert(1, 1);
    let x = x.run();
    ok(&x);
    let xid = set_id(&x);
    let mut c = oh_record(0);
    c.sibling = vec!["--sibling".to_owned(), sibling_of(&x)];
    let o = c.with(&["--hot-parent-fp", FP_D]).run_in(DEV);
    refused(
        &o,
        &format!(
            "set {xid}'s seat @0 has letter D but seed A's fingerprint {FP_D} (`--hot-parent-fp`): one seed has one letter: check seat @0's letter (`--seat-map` or `--word1`) and `--hot-parent-fp`"
        ),
    );
}

#[test]
fn pr47_record_letter_l_refused_by_h() {
    // A record child of letter A (child 12/3), the card having no cold seat
    // of letter A: check (h), with the field and without.
    let child = child_of(&seed_a(), ChildLength::Words12, 3);
    assert_eq!(child.letter(), 0);
    let want = "hot child 12/3's letter A is seed A's own on this card: make child 12/4 on seed A's signer, and give child 12/3 too, as tried";
    for field in [None, Some(FP_A)] {
        let mut c = Cr::preset("owner-heir")
            .with(&["--delta-blocks", "52560"])
            .roles(&["alice=creator:A", "bob=heir:B"])
            .hot_seat(0)
            .seeds_of(&[1])
            .with(&[
                "--hot",
                "@0",
                "--hot-child",
                "A:12",
                "--first-hot-child",
                "A",
            ]);
        if let Some(f) = field {
            c = c.with(&["--hot-parent-fp", f]);
        }
        let o = rec(c, &value_a(ChildLength::Words12, 3), &child, Some(0)).run_in(DEV);
        refused(&o, want);
    }
}

#[test]
fn pr47_child_letter_cold_seat_refused_by_h() {
    // A record whose child letter (C, child 24/0) is a cold seat's: check
    // (h), not the seat-map refusal of two seats of letter C.
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:C"])
        .hot_seat(0);
    c.owners[1] = SeedSpec::tag(2, m13a_common::TAG);
    c.seat_map_off = false;
    c.letter_over.insert(0, 'C');
    let c = c.with(&[
        "--hot",
        "@0",
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
    ]);
    let o = rec(c, &value_a(ChildLength::Words24, 0), &a24(0), Some(0)).run_in(DEV);
    refused(
        &o,
        "hot child 24/0's letter C is seat @1's on this card: make child 24/1 on seed A's signer, and give child 24/0 too, as tried",
    );
}

#[test]
fn pr47_seed_l_keys_field_text() {
    // Seed A's own keys under `--hot`, no seat of letter A: check (f)'s
    // field text.
    let o = rec(
        oh_hot_seeds(&[1]).with(&["--first-hot-child", "A", "--hot-parent-fp", FP_A]),
        &value_a(ChildLength::Words24, 0),
        &seed_a(),
        Some(0),
    )
    .run_in(DEV);
    refused(
        &o,
        &format!(
            "the record's fingerprint {FP_A} is seed A's own (`--hot-parent-fp`): these keys are seed A's, not child 24/0 of seed A: load the child on the signer before exporting its keys, and never in place of a seed that is not backed up"
        ),
    );
}

#[test]
fn pr47_seed_l_keys_seated_text() {
    // With seed A seated: (f)'s "… is seat @<j>'s (seed <L>) …" text.
    let o = rec(
        oh_cold().with(&[
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--hot-parent-fp",
            FP_A,
        ]),
        &value_a(ChildLength::Words24, 0),
        &seed_a(),
        None,
    )
    .run_in(DEV);
    refused(
        &o,
        &format!(
            "the record's fingerprint {FP_A} is seat @0's (seed A): these keys are seed A's, not child 24/0 of seed A: load the child on the signer before exporting its keys, and never in place of a seed that is not backed up"
        ),
    );
}

#[test]
fn pr47_field_record_fp_sharing_form_refused() {
    // The field equal to the record's fingerprint, in the sharing form:
    // check (f).
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let o = rec(
        sharing_cr().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &xid,
            "--sibling",
            &sibling_of(&x),
            "--hot-parent-fp",
            FP_A24_0,
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        None,
    )
    .run_in(DEV);
    refused(
        &o,
        &format!(
            "the record's fingerprint {FP_A24_0} is seed A's own (`--hot-parent-fp`): these keys are seed A's, not child 24/0 of seed A: load the child on the signer before exporting its keys, and never in place of a seed that is not backed up"
        ),
    );
}

#[test]
fn pr47_sharing_form_seat_of_l_passes() {
    // The sharing form on a card with a seat of letter A, the field seed
    // A's.
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let mut c = oh_cold();
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    let o = rec(
        c.with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &xid,
            "--sibling",
            &sibling_of(&x),
            "--hot-parent-fp",
            FP_A,
        ]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        None,
    )
    .run_in(DEV);
    ok(&o);
}

#[test]
fn pr47_zero_field_refused() {
    // (1): `--hot-parent-fp 00000000`.
    let o = oh_record(0)
        .with(&["--hot-parent-fp", "00000000"])
        .run_in(DEV);
    refused(
        &o,
        "`--hot-parent-fp 00000000` decides nothing: give seed A's master fingerprint as its signer shows it",
    );
}

#[test]
fn pr47_create_usage_errors() {
    // Malformed, repeated, without `--hot-record`: usage errors.
    // Errata E105: a malformed value is 2, the flag repeated 64.
    for (extra, want) in [
        (vec!["--hot-parent-fp", "f422b5b"], 2),
        (vec!["--hot-parent-fp", "f422b5bz"], 2),
        (vec!["--hot-parent-fp", FP_A, "--hot-parent-fp", FP_A], 64),
    ] {
        code(&oh_record(0).with(&extra).run_in(DEV), want);
    }
    // Either case is taken (printed in lower case).
    let o = cheap_rec(oh_cold().with(&["--hot-parent-fp", "F422B5BC"])).run_in(DEV);
    ok(&o);
    has(&o, &format!("--hot-parent-fp {FP_A}"));
    code(
        &oh_hot_seeds(&[0, 1])
            .with(&["--hot-parent-fp", FP_A])
            .run_in(DEV),
        64,
    );
}

#[test]
fn pr47_upgrade_usage_errors() {
    let fa = m13b(0).master_fingerprint().to_string();
    // The field well formed: the run parses and upgrades.
    let (_, args, _, _) = up_cheap(|_| {}, &["--hot-parent-fp", &fa]);
    ok(&run_with_stdin(&args, DEV));
    let (_, args, _, _) = up_cheap(|_| {}, &["--hot-parent-fp", "zz"]);
    code(&run_with_stdin(&args, DEV), 2);
    let (_, args, _, _) = up_cheap(|_| {}, &["--hot-parent-fp", &fa, "--hot-parent-fp", &fa]);
    code(&run_with_stdin(&args, DEV), 64);
    code(
        &Up::new(m13b_common::OH)
            .with(&["--hot-parent-fp", &fa])
            .run(),
        64,
    );
}

#[test]
fn pr47_verify_usage_errors() {
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let card = card_strings(&o);
    let base = sitting_args(
        &card,
        Network::Testnet,
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        Some(oh_hot_seeds(&[1]).path(0)),
        &["--first-hot-child", "A"],
    );
    for (extra, want) in [
        (vec!["--hot-parent-fp", "f422b5b"], 2),
        (vec!["--hot-parent-fp", FP_A, "--hot-parent-fp", FP_A], 64),
    ] {
        let mut a = base.clone();
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        code(&mr(&a), want);
    }
    let mut a = vec!["verify".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(testnet());
    a.extend(["--hot-parent-fp".to_owned(), FP_A.to_owned()]);
    code(&mr(&a), 64);
}

#[test]
fn pr47_sitting_field_mistyped_seat_carries() {
    // Step (1): the field differs from seed A, and a seat of letter A
    // carries seed A's fingerprint.
    let o = cheap_rec(oh_cold().with(&["--hot-parent-fp", FP_A])).run_in(DEV);
    ok(&o);
    let v = cheap_sitting(
        &card_strings(&o),
        &["--first-hot-child", "A", "--hot-parent-fp", FP_D],
    );
    no(
        &v,
        &format!(
            "`--hot-parent-fp {FP_D}` was mistyped here: seed A as given has master fingerprint {FP_A}, which seat @0 carries: rerun this check with `--hot-parent-fp {FP_A}` or without it"
        ),
    );
}

#[test]
fn pr47_sitting_field_mismatch_no_seat() {
    // Step (1): the field differs, no seat carries seed A's fingerprint.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let v = oh_sitting(
        &card_strings(&o),
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        &["--first-hot-child", "A", "--hot-parent-fp", FP_D],
    );
    no(
        &v,
        &format!(
            "seed A as given here has master fingerprint {FP_A}, not `--hot-parent-fp {FP_D}`: first check seed A and its passphrase as typed here; if they are right, the field was mistyped here or at the mint, and the card does not carry it: rerun this check with `--hot-parent-fp {FP_A}` or without it"
        ),
    );
}

#[test]
fn pr47_sitting_fp_check_without_field() {
    // Step (1), no field: another seed of letter A on the seat (the mint
    // given that seed's fingerprint as the field) is refused.
    let fx = a_other().master_fingerprint().to_string();
    let o = cheap_rec(oh_cold_other().with(&["--hot-parent-fp", &fx])).run_in(DEV);
    ok(&o);
    let v = cheap_sitting(&card_strings(&o), &["--first-hot-child", "A"]);
    no(
        &v,
        &format!(
            "seed A as given here has master fingerprint {FP_A}, not {fx}, which seat @0 carries: first check seed A and its passphrase as typed here; if they are right, another seed of letter A fills seat @0, and the hot entry names its parent by letter: before any deposit, choose a parent whose letter no other seed has, mint again and engrave again"
        ),
    );
}

#[test]
fn pr47_sitting_upgrade_tail_against() {
    // The same for a card given with `--against`: `upgrade`'s tail.
    let fx = m13b_other().seed().master_fingerprint().to_string();
    let (up, args, i, child) = up_cheap(
        |u| {
            u.seed_over.insert(0, m13b_other());
        },
        &["--hot-parent-fp", &fx],
    );
    let o = run_with_stdin(&args, DEV);
    ok(&o);
    let seeds = seeds_arg(&[
        &SeedSpec::tag(0, m13b_common::TAG),
        &SeedSpec::tag(1, m13b_common::TAG),
    ]);
    let fa = m13b(0).master_fingerprint();
    let v = run_with_stdin(
        &sitting_args(
            &card_strings(&o),
            Network::Testnet,
            &seeds,
            &format!("A/24/{i}"),
            &child,
            None,
            &["--against", &up.md1().join(" "), "--first-hot-child", "A"],
        ),
        "",
    );
    no(
        &v,
        &format!(
            "seed A as given here has master fingerprint {fa}, not {fx}, which seat @0 carries: first check seed A and its passphrase as typed here; if they are right, another seed of letter A fills seat @0, and the hot entry names its parent by letter: before any deposit, move this md1's funds with `create`: `upgrade` keeps the md1's hot child, whose parent letter another seed's seat shares"
        ),
    );
}

#[test]
fn pr47_upgrade_warning_md1_no_fp() {
    // `upgrade`: the md1 declares no fingerprint for its seat of letter A:
    // the online warning, in `upgrade`'s words. Re-pinned by JF8 Part E
    // (spec PR 67 (10)): an md1 that leaves that seat out of its TLV is
    // refused, so it declares `00000000` there, which decides nothing (§2),
    // and the typed letter there needs the consent.
    let fa = m13b(0).master_fingerprint().to_string();
    let (_, args, _, _) = up_cheap(
        |u| {
            u.fp_over.insert(0, Some([0; 4]));
            let r = u.record(0);
            let end = r.find('/').expect("record");
            u.record_over.insert(0, format!("[00000000{}", &r[end..]));
        },
        &["--hot-parent-fp", &fa, "--accept-typed-letter", "@0"],
    );
    let o = run_with_stdin(&args, DEV);
    ok(&o);
    has(
        &o,
        "warning: seat @0 has letter A, the hot child's parent's, but no fingerprint known here: its seed cannot be told from seed A online; the closing sitting checks it with seed A; to check it now, upgrade with seed A in `--seeds` in place of `--hot-record`",
    );
}

// ---------------------------------------------------------------------
// Flag rows (Kind F): the record flags of `create`, `upgrade` and
// `verify`'s parentage form.
// ---------------------------------------------------------------------

#[test]
fn m13a_create_flag_hot_record() {
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    assert_eq!((e.index, e.child_letter), (0, 2));
    has(&o, "hot child 24/0 of seed A taken from its public record");
}

#[test]
fn m13a_create_flag_hot_key() {
    // The hot seat's key and fingerprint are the record's.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let fps = minted(&o, Network::Testnet)
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("TLV");
    assert!(
        fps.iter().any(|(i, f)| *i == 0 && hex4(f) == FP_A24_0),
        "{fps:?}"
    );
}

#[test]
fn m13a_create_flag_hot_parent_passphrase() {
    ok(&oh_record(0).run_in(DEV));
    let mut a = oh_record(0).args();
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    // Spec PR 51 (re-pinned): `yes` mints, its checklist carrying it.
    a[at] = "yes".to_owned();
    let o = run_with_stdin(&a, DEV);
    ok(&o);
    has(&o, " --hot-parent-passphrase yes ");
    a[at] = "maybe".to_owned();
    code(&run_with_stdin(&a, DEV), 2);
}

#[test]
fn m13a_create_flag_hot_parent_fp() {
    let o = cheap_rec(oh_cold().with(&["--hot-parent-fp", FP_A])).run_in(DEV);
    ok(&o);
    has(&o, &format!("--hot-parent-fp {FP_A}"));
    code(&cheap_rec(oh_cold()).run_in(DEV), 2);
}

#[test]
fn m13b_upgrade_flag_hot_record() {
    let i = free_index(&m13b(0), None, &[0, 1]);
    let (_, a) = up_record(i, |_| {}, &["--first-hot-child", "A"]);
    let o = run_with_stdin(&a, DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "hot child 24/{i} of seed A taken from its public record, not checked against seed A"
        ),
    );
    // `--against MD1_CARD` in the sitting's command, `--hot` given.
    let step = line_starting(
        &o,
        &format!("  - before the first deposit, check hot child 24/{i}'s parentage"),
    );
    assert!(
        step.contains("`mr verify MR1_CARD --network testnet --against MD1_CARD --seeds"),
        "{step}"
    );
    assert!(
        step.contains(
            "(MR1_CARD this card; MD1_CARD the md1 card this card upgraded; SEEDS_YOU_HOLD"
        ),
        "{step}"
    );
}

#[test]
fn m13b_upgrade_flag_hot_key() {
    // A record not at the md1's hot seat path is refused (check (d)).
    let i = free_index(&m13b(0), None, &[0, 1]);
    let (up, mut a) = up_record(i, |_| {}, &["--first-hot-child", "A"]);
    let hot = mr_codec::plates::show_path(&up.path(0));
    assert_eq!(hot, "m/48'/1'/0'/2'");
    let at = a
        .iter()
        .position(|x| x.starts_with('[') && x.contains("/48'/1'/0'/2']"))
        .expect("hot record");
    a.remove(at);
    let o = run_with_stdin(&a, DEV);
    code(&o, 2);
    has(&o, &format!("`--hot-key` has no record at {hot}"));
}

#[test]
fn m13b_upgrade_flag_hot_parent_passphrase() {
    let i = free_index(&m13b(0), None, &[0, 1]);
    let (_, mut a) = up_record(i, |_| {}, &["--first-hot-child", "A"]);
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "yes".to_owned();
    // Spec PR 51 (re-pinned): the refusal is retired, since the parentage
    // form takes seed A's passphrase; the run mints, and its checklist
    // carries `yes` and the passphrase gloss.
    let o = run_with_stdin(&a, DEV);
    ok(&o);
    has(
        &o,
        "this child was made from seed A with its passphrase: the same seed with another passphrase gives another child",
    );
    has(&o, " --hot-parent-passphrase yes ");
    has(
        &o,
        "; give seed A's passphrase when `mr` asks for it, twice; if it begins or ends with a space, add `--passphrase-exact`)",
    );
}

#[test]
fn m13b_upgrade_flag_hot_parent_fp() {
    let fa = m13b(0).master_fingerprint().to_string();
    let (_, args, _, _) = up_cheap(|_| {}, &["--hot-parent-fp", &fa]);
    ok(&run_with_stdin(&args, DEV));
    let (_, args, _, _) = up_cheap(|_| {}, &[]);
    refused(
        &run_with_stdin(&args, DEV),
        "this card has seat @0 of letter A, the hot child's parent's letter: give `--hot-parent-fp <fp>`",
    );
}

/// The `oh_record(0)` card and its passing sitting's arguments, plus
/// `extra`.
fn oh_card_sitting(extra: &[&str]) -> (Vec<String>, Output) {
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    let card = card_strings(&o);
    let v = oh_sitting(&card, &seeds_of_letters(&[0, 1]), "A/24/0", &a24(0), extra);
    (card, v)
}

#[test]
fn m11_verify_flag_hot_record() {
    let (_, v) = oh_card_sitting(&["--first-hot-child", "A"]);
    ok(&v);
    has(&v, "verify: passed for hot child 24/0's parentage");
}

#[test]
fn m11_verify_flag_hot_key() {
    // A record at a path the record does not use is refused.
    let (_, v) = oh_card_sitting(&[
        "--first-hot-child",
        "A",
        "--hot-key",
        &record_of(&a24(0), "m/48'/1'/0'/2'", Network::Testnet),
    ]);
    refused(
        &v,
        "`--hot-key` record 6 is at m/48'/1'/0'/2', a path the record does not use",
    );
}

#[test]
fn m11_verify_flag_hot_parent_passphrase() {
    let (card, _) = oh_card_sitting(&["--first-hot-child", "A"]);
    let mut a = sitting_args(
        &card,
        Network::Testnet,
        &seeds_of_letters(&[0, 1]),
        "A/24/0",
        &a24(0),
        Some(oh_hot_seeds(&[1]).path(0)),
        &["--first-hot-child", "A"],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "yes".to_owned();
    code(&mr(&a), 2);
    a[at] = "maybe".to_owned();
    code(&mr(&a), 2);
}

#[test]
fn m11_verify_flag_hot_parent_fp() {
    let (_, v) = oh_card_sitting(&["--first-hot-child", "A", "--hot-parent-fp", FP_A]);
    ok(&v);
    let (_, v) = oh_card_sitting(&["--first-hot-child", "A", "--hot-parent-fp", FP_D]);
    code(&v, 1);
}

/// X: a seed-run card of child A/24/0; a record mint of A/24/1 given X
/// with `flag` (answering yes to its own-card question); the sitting's
/// card.
fn with_x(flag: &str, extra: &[&str]) -> (Output, Vec<String>) {
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let mut c = oh_hot_seeds(&[1]);
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    let mut c = c.with(&[flag, &sibling_of(&x)]);
    c = c.with(extra);
    let o =
        rec(c, &value_a(ChildLength::Words24, 1), &a24(1), Some(0)).run_in(&format!("yes\n{DEV}"));
    ok(&o);
    (x, card_strings(&o))
}

/// The sitting of a [`with_x`] card.
fn x_sitting(card: &[String], extra: &[&str]) -> Output {
    let mut c = oh_hot_seeds(&[1]);
    c.rounds.insert(0, 1);
    run_with_stdin(
        &sitting_args(
            card,
            Network::Testnet,
            &seeds_of_letters(&[0, 1]),
            "A/24/1",
            &a24(1),
            Some(c.path(0)),
            extra,
        ),
        "",
    )
}

#[test]
fn m11_verify_flag_sibling() {
    let (x, card) = with_x("--sibling", &[]);
    let v = x_sitting(&card, &["--sibling", &sibling_of(&x)]);
    ok(&v);
    // Without X, the plan has no history input.
    let v = x_sitting(&card, &[]);
    refused(
        &v,
        "with seed A, this mint is refused: seed A's hot-child history is missing",
    );
}

#[test]
fn m11_verify_flag_sibling_keys() {
    let (x, card) = with_x("--sibling", &[]);
    let b = SeedSpec::tag(1, m13a_common::TAG).seed().expect("seed");
    let key = format!(
        "@1={}",
        record_of(&b, &oh_hot_seeds(&[1]).path(1), Network::Testnet)
    );
    let v = x_sitting(
        &card,
        &["--sibling", &sibling_of(&x), "--sibling-keys", &key],
    );
    ok(&v);
    // Bound to the card flag before it.
    let v = x_sitting(
        &card,
        &["--sibling-keys", &key, "--sibling", &sibling_of(&x)],
    );
    usage(
        &v,
        "`--sibling-keys` binds to the `--sibling` or `--bundle-card` before it: give the card first",
    );
}

#[test]
fn m11_verify_flag_bundle_card() {
    let (x, card) = with_x("--bundle-card", &[]);
    let v = x_sitting(&card, &["--bundle-card", &sibling_of(&x)]);
    ok(&v);
}

#[test]
fn m11_verify_flag_retire_child() {
    let (_, v) = oh_card_sitting(&["--retire-child", "A/24/0"]);
    no(
        &v,
        "hot child 24/0 of seed A is at or below seed A's floor 0",
    );
}

#[test]
fn m11_verify_flag_compromised() {
    let x = oh_seed_card(&SeedSpec::tag(0, m13a_common::TAG));
    let xid = set_id(&x);
    let mut c = oh_hot_seeds(&[1]);
    c.rounds.insert(0, 1);
    c.rounds.insert(1, 1);
    let o = rec(
        c.with(&["--sibling", &sibling_of(&x), "--compromised", &xid]),
        &value_a(ChildLength::Words24, 1),
        &a24(1),
        Some(0),
    )
    .run_in(DEV);
    ok(&o);
    let card = card_strings(&o);
    let v = x_sitting(
        &card,
        &["--sibling", &sibling_of(&x), "--compromised", &xid],
    );
    ok(&v);
}

#[test]
fn m11_verify_flag_first_hot_child() {
    let (_, v) = oh_card_sitting(&["--first-hot-child", "A"]);
    ok(&v);
    let (_, v) = oh_card_sitting(&[]);
    refused(
        &v,
        "with seed A, this mint is refused: seed A's hot-child history is missing",
    );
}

#[test]
fn m11_verify_flag_hot_on() {
    // V of spec §5c's vector at its sitting: without `--hot-on`, child
    // 24/0 is at S's floor.
    let s = card_s();
    let sid = set_id(&s);
    let mut vc = oh_hot_seeds(&[1]);
    vc.rounds.insert(0, 1);
    vc.rounds.insert(1, 1);
    let vpath = vc.path(0);
    let v = rec(
        vc.with(&["--hot-on", &sid, "--sibling", &sibling_of(&s)]),
        &value_a(ChildLength::Words24, 0),
        &a24(0),
        Some(0),
    )
    .run_in(DEV);
    ok(&v);
    let sitting = |extra: &[&str]| {
        run_with_stdin(
            &sitting_args(
                &card_strings(&v),
                Network::Testnet,
                &seeds_of_letters(&[0, 1]),
                "A/24/0",
                &a24(0),
                Some(vpath.clone()),
                extra,
            ),
            "",
        )
    };
    ok(&sitting(&["--hot-on", &sid, "--sibling", &sibling_of(&s)]));
    no(
        &sitting(&["--sibling", &sibling_of(&s)]),
        &format!(
            "hot child 24/0 of seed A is at or below seed A's floor 0 (at or below set {sid}'s hot child 24/0)"
        ),
    );
}

// ---------------------------------------------------------------------
// Review r1 fold I-1: the record run's pre-pass takes the main pass's
// letter inputs (`--accept-typed-letter`, the md1's keys, the seat-line
// letters).
// ---------------------------------------------------------------------

/// The consent to every typed letter of the owner-heir card without
/// fingerprints.
const NO_FPS_TYPED: [&str; 5] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
];

#[test]
fn pr45_record_accept_typed_unknown_seat_before_question() {
    // A record run refuses an `--accept-typed-letter` naming no placeholder
    // before it asks the own-card question on stdin (§7: input refusals
    // that depend on no answer come before any question).
    let ask = "name of the device that will hold child 24/0 of seed A";
    // The control: without the bad flag, the run asks.
    let c = oh_record(0).run_in(DEV);
    ok(&c);
    // FIX stdio contract D1: run off a terminal, so the question is not
    // printed.
    lacks(&c, ask);
    let o = oh_record(0)
        .with(&["--accept-typed-letter", "@9"])
        .run_in(DEV);
    refused(
        &o,
        "`--accept-typed-letter @9`: the template has no placeholder `@9`",
    );
    lacks(&o, ask);
}

/// §7 `create` (review r1 M-4): a record run's `--accept-typed-letter @0`
/// for the hot seat, whose letter the device record gives, is unneeded and
/// warned of, never taken in silence: in the form of the `--word1` text,
/// naming `--hot-record` (a build reading, now spec text: spec PR 54, build
/// readings of PRs 51 and 52, item 3); exit 0, the flag changes nothing.
#[test]
fn pr45_record_unneeded_accept_typed_letter_warned() {
    // Re-pinned by spec PR 52 Q6 (§7 `create`'s order): on a card with
    // fingerprints the fingerprint text comes before `--word1`'s and a
    // device record's; on a card without them, the record's text (build
    // reading 15 of the PR 48/49 Minors fold).
    let o = oh_record(0)
        .with(&["--accept-typed-letter", "@0"])
        .run_in(DEV);
    ok(&o);
    assert!(
        err(&o).contains(
            "warning: `--accept-typed-letter @0`: this card carries fingerprints, so a wrong letter of seat @0 can be corrected at recovery; the flag changes nothing"
        ),
        "{}",
        err(&o)
    );
    let o = oh_record(0)
        .with(&["--accept-typed-letter", "@0", "--no-fingerprints"])
        .run_in(DEV);
    ok(&o);
    assert!(
        err(&o).contains(
            "warning: `--accept-typed-letter @0`: seat @0's letter is given by `--hot-record`; the flag changes nothing"
        ),
        "{}",
        err(&o)
    );
    // Without the flag there is no such warning.
    let o = oh_record(0).run_in(DEV);
    ok(&o);
    assert!(!err(&o).contains("`--accept-typed-letter"), "{}", err(&o));
}

/// §7 `create` (spec PR 54, build readings of PRs 51 and 52, item 3,
/// review r220 N-2): the third unneeded `--accept-typed-letter` text's
/// `--word1 @j` confirms the seat "a record's hot seat included", so a
/// record run's hot seat on a card with no fingerprints, with `--word1 @0`
/// given, takes the `--word1` text, not the fourth (`--hot-record`) one:
/// the first of the four that holds, in the order written.
#[test]
fn pr54_record_hot_seat_word1_takes_third_text() {
    let w = format!("@0={}", word1(&a24(0)));
    let o = oh_record(0)
        .with(&[
            "--accept-typed-letter",
            "@0",
            "--no-fingerprints",
            "--word1",
            &w,
        ])
        .run_in(DEV);
    ok(&o);
    assert!(
        err(&o).contains(
            "warning: `--accept-typed-letter @0`: seat @0's letter is given by `--word1 @0`; the flag changes nothing"
        ),
        "{}",
        err(&o)
    );
    assert!(
        !err(&o).contains("is given by `--hot-record`"),
        "{}",
        err(&o)
    );
}

/// §5c (a) (review r1 of PR 45 N-4, minors re-check Nit 1): a `--hot-record`
/// word with a space, and a `--hot-parent-fp` padded with spaces, are
/// malformed, exit 2, as "eight hex digits" and the `<L>/<len>/<i>=<word>`
/// form say; the same values unpadded pass.
#[test]
fn pr45_record_whitespace_refused() {
    let base = oh_record(0).args();
    let at = base.iter().position(|x| x == "--hot-record").expect("flag") + 1;
    for bad in [
        format!("{} ", base[at]),
        format!("{}x y", base[at]),
        base[at].replace('=', "= "),
    ] {
        let mut a = base.clone();
        a[at] = bad.clone();
        let o = run_with_stdin(&a, DEV);
        code(&o, 2);
        assert!(
            !err(&o).contains("name of the device"),
            "{bad:?}: {}",
            err(&o)
        );
    }
    // `--hot-parent-fp`: the control passes, the padded one is a usage error.
    let mut good = base.clone();
    good.extend(["--hot-parent-fp".to_owned(), FP_A.to_owned()]);
    ok(&run_with_stdin(&good, DEV));
    for padded in [format!(" {FP_A}"), format!("{FP_A} "), format!(" {FP_A} ")] {
        let mut a = base.clone();
        a.extend(["--hot-parent-fp".to_owned(), padded]);
        code(&run_with_stdin(&a, DEV), 2);
    }
}

#[test]
fn pr45_record_run_accepts_typed_letter_create() {
    // A record mint of a `--no-fingerprints` card whose typed letters the
    // user accepts: the pre-pass takes the consent, as the seed route does.
    let mut extra = NO_FPS_TYPED.to_vec();
    extra.extend(["--hot-parent-fp", FP_A]);
    let o = cheap_rec(oh_cold().with(&extra)).run_in(DEV);
    ok(&o);
    assert!(
        !err(&o).contains("letters typed, not checked"),
        "{}",
        err(&o)
    );
}

#[test]
fn pr45_record_run_accepts_typed_letter_upgrade() {
    // The same in `upgrade`, of an md1 without fingerprints.
    let fa = m13b(0).master_fingerprint().to_string();
    let mut extra = NO_FPS_TYPED.to_vec();
    extra.extend(["--hot-parent-fp", &fa]);
    let (_, args, _, _) = up_cheap(|u| u.md1_fps = false, &extra);
    let o = run_with_stdin(&args, DEV);
    ok(&o);
    assert!(
        !err(&o).contains("letters typed, not checked"),
        "{}",
        err(&o)
    );
}

#[test]
fn pr45_record_run_upgrade_md1_key_other_path_text() {
    // In `upgrade` the pre-pass knows the seats the md1 keys: a given seed
    // with such a seat's fingerprint whose key there is not the md1's is
    // refused in `upgrade`'s form (the md1's key), not `create`'s
    // (`--keys @1=`).
    let (up, mut args, _, _) = up_cheap(|u| u.keyed = vec![0, 1], &[]);
    let seed = up.seed(1);
    let other: bitcoin::bip32::DerivationPath = "m/84'/1'/0'".parse().unwrap();
    assert_ne!(other, up.path(1));
    let x = seed.xpub_at(&other, Network::Testnet).unwrap();
    let mut d = up.descriptor();
    let pks = d.tlv.pubkeys.as_mut().expect("pubkeys");
    let e = pks.iter_mut().find(|(i, _)| *i == 1).expect("seat 1");
    e.1 = md_codec::AccountKey::from_xpub(&x);
    let bad = m13b_common::md1_strings(&d);
    let good = up.md1();
    let at = args.iter().position(|s| *s == good[0]).expect("md1");
    args.splice(at..at + good.len(), bad);
    args.extend([
        "--seeds".to_owned(),
        seeds_arg(&[&up.owners[1]]),
        "--hot-parent-fp".to_owned(),
        m13b(0).master_fingerprint().to_string(),
    ]);
    let o = run_with_stdin(&args, DEV);
    refused(
        &o,
        "is not the md1's key for that seat: the md1 was made from a key at another path, or with another passphrase than the seed was given; `upgrade` keeps the md1's keys, so check the seed and its passphrase, and that this md1 is the wallet the seed belongs to",
    );
    assert!(!err(&o).contains("--keys @1="), "{}", err(&o));
}

/// `record` with its xpub's chain code replaced (0x42 x 32): the same public
/// key, another chain code.
fn record_other_chain_code(record: &str) -> String {
    let at = record.find(']').expect("record") + 1;
    let mut x: bitcoin::bip32::Xpub = record[at..].parse().expect("xpub");
    x.chain_code = bitcoin::bip32::ChainCode::from([0x42u8; 32]);
    format!("{}{x}", &record[..at])
}

#[test]
fn pr47_sitting_zero_fp_seat_same_key_other_chain_code_refused() {
    // Step (1), as `pr47_sitting_zero_fp_seat_other_seed_refused`, with seed
    // A's own public key at the seat under another chain code: it derives
    // other addresses, so it is not seed A's key (parentage `same_key`
    // compares chain code and key).
    let (c, o) = zero_fp_card(&seed_a());
    let key = format!("@0={}", record_other_chain_code(&c.record(0)));
    let v = cheap_sitting(
        &card_strings(&o),
        &["--first-hot-child", "A", "--keys", &key],
    );
    no(
        &v,
        "seat @0 has letter A, but seed A's key at m/270028'/1'/0' is not its key: another seed of letter A, or seed A with another passphrase, fills it, and the hot entry names its parent by letter: before any deposit, choose a parent whose letter no other seed has, mint again and engrave again",
    );
}

// ---- xr-2026-11-11 slice 16 RED rows (appended to pr45_build.rs) ----

/// A record at `path` carrying `fp_of`'s master fingerprint and `key_of`'s
/// xpub there: a forged record whose fingerprint is the child's.
fn pr45_forged(fp_of: &Seed, key_of: &Seed, path: &str) -> String {
    let dp: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = key_of.xpub_at(&dp, Network::Testnet).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        fp_of.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

/// The record arguments for child A/24/0 with the record at `forged_path`
/// replaced by seed D's key under the child's fingerprint.
fn pr45_record_args(forged_path: &str, hot_path: &str) -> Vec<String> {
    let child = a24(0);
    let other = SeedSpec::tag(3, m13a_common::TAG).seed().expect("seed D");
    let coin = Network::Testnet.coin_type();
    let mut paths: Vec<String> = [86, 84, 49, 44]
        .iter()
        .map(|p| format!("m/{p}'/{coin}'/0'"))
        .collect();
    paths.push(hot_path.to_owned());
    let mut a = vec![
        "--hot-record".to_owned(),
        value_a(ChildLength::Words24, 0),
        "--hot-key".to_owned(),
    ];
    for p in &paths {
        a.push(if p == forged_path {
            pr45_forged(&child, &other, p)
        } else {
            record_of(&child, p, Network::Testnet)
        });
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    a
}

/// Mints the owner-heir hot card from the record `args` hold, then runs the
/// parentage form with the same record; returns the sitting's output.
fn pr45_mint_and_sit(forged_path: &str) -> Output {
    let hot_path = oh_hot_seeds(&[1]).path(0);
    let args = pr45_record_args(forged_path, &hot_path);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = oh_hot_seeds(&[1])
        .with(&["--first-hot-child", "A"])
        .with(&refs)
        .run_in(DEV);
    ok(&o);
    let mut v = vec!["verify".to_owned()];
    v.extend(card_strings(&o));
    v.extend(["--network".to_owned(), "testnet".to_owned()]);
    v.extend(["--seeds".to_owned(), seeds_of_letters(&[0, 1])]);
    v.extend(args);
    v.extend(["--first-hot-child".to_owned(), "A".to_owned()]);
    run_with_stdin(&v, "")
}

#[test]
fn pr45_parentage_forged_hot_seat_key_refused() {
    // A record whose hot-seat key is not the child's, under the child's
    // fingerprint: the card minted from it keys the hot seat with that
    // key, and the parentage form must refuse it (spec §7 `verify`,
    // parentage form, step (2): "the derived child matches the card and
    // the record").
    let hot_path = oh_hot_seeds(&[1]).path(0);
    let v = pr45_mint_and_sit(&hot_path);
    no(
        &v,
        "hot child 24/0 of seed A does not match this card and its record: its key at the hot seat's path differs",
    );
    lacks(&v, "verify: passed for hot child 24/0's parentage");
}

#[test]
fn pr45_parentage_forged_account_key_refused() {
    // A record whose BIP 86, 84, 49 or 44 account key is not the child's,
    // under the child's fingerprint: the parentage form must refuse each.
    let coin = Network::Testnet.coin_type();
    for purpose in [86u32, 84, 49, 44] {
        let v = pr45_mint_and_sit(&format!("m/{purpose}'/{coin}'/0'"));
        no(
            &v,
            &format!(
                "hot child 24/0 of seed A does not match this card and its record: its BIP {purpose} account differs"
            ),
        );
        lacks(&v, "verify: passed for hot child 24/0's parentage");
    }
}

/// `upgrade` from a record (`--hot-record`) of an md1 without the
/// Fingerprints TLV, both seats at `m/48'/1'/0'/2'`, seat @1 seed `zzq2` as
/// an mk1 plate without origin fingerprint: the record run's pre-pass
/// refuses seat 1, and with `--no-fingerprints` §4's rule on the minted
/// card seats the plate at @0, so the remedy is withheld (FIX_xr_create_shapes
/// item 5; architect xr-create-shapes-lever-class Q3).
#[test]
fn pr45_upgrade_record_no_fp_known_lever_withheld_where_rule_refusal_follows() {
    let i = free_index(&m13b(0), None, &[0, 1]);
    let md1 = |u: &mut Up| {
        u.paths = m13b_common::Paths::Shared;
        u.md1_fps = false;
        u.owners[1] = SeedSpec::tag(1, "zzq2");
        let p = u.plate(1, false);
        u.record_over.insert(1, p);
    };
    let (_, f) = up_record(
        i,
        md1,
        &[
            "--first-hot-child",
            "A",
            "--no-fingerprints",
            "--accept-typed-letter",
            "@1",
        ],
    );
    let f = run_with_stdin(&f, DEV);
    // The rule's refusal is 2 (ruling 4, errata E105).
    assert_eq!(f.status.code(), Some(2));
    has(
        &f,
        "mr: the heir's seating rule seats plate 1 at @0, not the hot child's key",
    );
    let (_, a) = up_record(i, md1, &["--first-hot-child", "A"]);
    let o = run_with_stdin(&a, DEV);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&o.stderr).lines().any(|l| l
            == "mr: seat 1: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

// ---- item U (xr): `create` refuses a key of the other network's kind ------------

/// `record` (`[fp/path]xpub`) re-encoded at main's version: the same key.
fn at_main(record: &str) -> String {
    let (origin, key) = record.split_once(']').expect("record");
    let mut x: bitcoin::bip32::Xpub = key.parse().expect("xpub");
    x.network = bitcoin::NetworkKind::Main;
    format!("{origin}]{x}")
}

/// The record run `oh_record(0)` on signet.
fn hot_signet() -> Cr {
    let mut c = oh_hot_seeds(&[1]).with(&["--first-hot-child", "A"]);
    c.network = Network::Signet;
    rec(c, &value_a(ChildLength::Words24, 0), &a24(0), Some(0))
}

/// `a` with its `--hot-key` values `ns` (from 1) at main's version.
fn hot_at_main(mut a: Vec<String>, ns: &[usize]) -> Vec<String> {
    let at = a.iter().position(|s| s == "--hot-key").expect("--hot-key");
    for n in ns {
        a[at + n] = at_main(&a[at + n]);
    }
    a
}

/// The last line of stderr.
fn last_err(o: &Output) -> String {
    err(o).trim_end().lines().last().unwrap_or("").to_owned()
}

const HOT_TAIL: &str = ", but `--network` is signet: export the hot child's records again with its signer set to a test network (tpubs, at the same paths), then rerun";

#[test]
fn xrkk_hot_key_other_kind_refused() {
    let c = hot_signet();
    ok(&c.run_in(DEV)); // control
    let o = run_with_stdin(&hot_at_main(c.args(), &[5]), DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        format!("mr: `--hot-key` record 5's xpub is for mainnet{HOT_TAIL}")
    );
    assert!(!out(&o).contains("mk encode"), "{}", out(&o));
    // an account record
    let o = run_with_stdin(&hot_at_main(c.args(), &[2]), DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        format!("mr: `--hot-key` record 2's xpub is for mainnet{HOT_TAIL}")
    );
    // both
    let o = run_with_stdin(&hot_at_main(c.args(), &[2, 5]), DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        format!(
            "mr: `--hot-key` record 2's xpub is for mainnet; `--hot-key` record 5's xpub is for mainnet{HOT_TAIL}"
        )
    );
}

#[test]
fn xrkk_hot_key_upgrade_refused() {
    let (up, a) = up_record(
        0,
        |u| u.witness = m13b_common::W::Multipath,
        &["--first-hot-child", "A"],
    );
    let c = run_with_stdin(&a, DEV);
    ok(&c);
    let remedy = |witness: &str| {
        format!(
            ", but `--network` is testnet: if this wallet is on mainnet, first check that every key and descriptor is for that network. If any is for another network, export it again on the correct network at the same paths. Then rerun with `--network main` and a mainnet tip in `--height` and `--time`. Only if the wallet is on testnet: export each key named again with its signer set to a test network (a tpub, at the same path){witness}, then rerun"
        )
    };
    let o = run_with_stdin(&hot_at_main(a.clone(), &[5]), DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        format!(
            "mr: `--hot-key` record 5's xpub is for mainnet{}",
            remedy("")
        )
    );
    crate::upgrade_key_kind::echo_only(&o);
    // seat @1's key, in `--keys` and in the witness, too: seats first, then
    // the `--hot-key` records, then the witness, in one refusal
    let x = up.xpub(1).to_string();
    let mut m = up.xpub(1);
    m.network = bitcoin::NetworkKind::Main;
    let mut all: Vec<String> = hot_at_main(a, &[2, 5])
        .iter()
        .map(|s| s.replace(&x, &m.to_string()))
        .collect();
    let at = all
        .iter()
        .position(|s| s == "--witness-descriptor")
        .expect("--witness-descriptor");
    all[at + 1] = crate::upgrade_key_kind::witness_turned(&up.wallet_multipath(), 2);
    let o = run_with_stdin(&all, DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        format!(
            "mr: seat @1: record 1's xpub is for mainnet; `--hot-key` record 2's xpub is for mainnet; `--hot-key` record 5's xpub is for mainnet; the --witness-descriptor's key 2's xpub is for mainnet{}",
            remedy(", and give this wallet's descriptor for testnet")
        )
    );
    crate::upgrade_key_kind::echo_only(&o);
}

#[test]
fn xrkk_hot_seat_key_upgrade_refused() {
    let (_, a) = up_record(0, |_| {}, &["--first-hot-child", "A"]);
    let at = a.iter().position(|s| s == "--hot-key").expect("--hot-key");
    let record = a[at + 5].clone();
    let keys = a.iter().position(|s| s == "--keys").expect("--keys");
    let with = |r: &str| {
        let mut v = a.clone();
        v.insert(keys + 1, format!("@0={r}"));
        run_with_stdin(&v, DEV)
    };
    ok(&with(&record));
    let o = with(&at_main(&record));
    code(&o, 8);
    let line = last_err(&o);
    assert!(
        line.starts_with(
            "mr: seat @0: record 1's xpub is for mainnet, but `--network` is testnet: "
        ),
        "{line}"
    );
    crate::upgrade_key_kind::echo_only(&o);
}

#[test]
fn xrkk_hot_seat_key_other_kind() {
    let c = hot_signet();
    let hot = c.args();
    let at = hot
        .iter()
        .position(|s| s == "--hot-key")
        .expect("--hot-key");
    let rec5 = hot[at + 5].clone();
    let with_key = |k: &str| {
        let mut a = hot.clone();
        let kp = a.iter().position(|s| s == "--keys").expect("--keys");
        a.insert(kp + 1, format!("@0={k}"));
        a
    };
    ok(&run_with_stdin(&with_key(&rec5), DEV)); // control
    let o = run_with_stdin(&with_key(&at_main(&rec5)), DEV);
    code(&o, 8);
    assert_eq!(
        last_err(&o),
        "mr: seat @0: record 1's xpub is for mainnet, but `--network` is signet: export each key named again with its signer set to a test network (a tpub, at the same path), then rerun"
    );
}

/// An owner-heir card whose hot seat @0 holds a child of seed A and both
/// seats' keys, with the hot seat's plate.
struct HotPlate {
    u: Up,
    made: Output,
    xpub: String,
    plate: String,
}

impl HotPlate {
    fn new() -> HotPlate {
        let mut u = Up::new(m13b_common::OH)
            .hot(0, SeedSpec::tag(0, m13b_common::TAG))
            .roles(&["alice=creator:A", "bob=heir:B"]);
        u.keyed = vec![0, 1];
        let made = run_with_stdin(&u.args(), DEV);
        ok(&made);
        let xpub = u.xpub(0).to_string();
        let plate = crate::fj1_common::plate_of(&format!(
            "mk encode --xpub {xpub} --origin-fingerprint {} --origin-path \"{}\" --untied",
            u.seed(0).master_fingerprint(),
            mr_codec::plates::show_path(&u.path(0))
        ));
        HotPlate {
            u,
            made,
            xpub,
            plate,
        }
    }

    /// `verb` on the card with the plate and `--seeds seeds`: `member` and
    /// `address` on member (0, 0).
    fn run(&self, verb: &str, seeds: &str) -> Output {
        let (height, time) = (self.u.tip.0.to_string(), self.u.tip.1.to_string());
        let tip = ["--height", &height, "--time", &time];
        let member = ["--epoch", "0", "--slot", "0"];
        let extra = match verb {
            "verify" => vec![],
            "export" => tip.to_vec(),
            "member" => [&tip[..], &member, &["--as", "descriptor"]].concat(),
            _ => [&tip[..], &member, &["--index", "0"]].concat(),
        };
        let mut v = vec![verb.to_owned()];
        v.extend(card_strings(&self.made));
        v.extend(["--network", "testnet", "--keys", &self.plate].map(str::to_owned));
        v.extend(["--seeds", seeds].map(str::to_owned));
        v.extend(extra.into_iter().map(str::to_owned));
        run_with_stdin(&v, "")
    }
}

/// Spec §5c (a0): at a hot seat whose key the card holds, the seat's plate and
/// the seed of the hot child's parent are read together: the child derives the
/// key, so the seed is used and never called a wrong parent.
#[test]
fn hot_seat_plate_beside_its_parent_seed_is_read() {
    let h = HotPlate::new();
    let parent = seeds_arg(&[&SeedSpec::tag(0, m13b_common::TAG)]);
    for verb in ["verify", "export", "member", "address"] {
        let o = h.run(verb, &parent);
        ok(&o);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr),
        );
        assert!(!stderr.contains("a wrong parent"), "{verb}: {stderr}");
        if matches!(verb, "export" | "member") {
            assert!(stdout.contains(&h.xpub), "{verb}: {stdout}");
        }
    }
}

/// Spec §5c "The parent's letter must name one seed on the card": beside the
/// hot seat's right plate a wrong parent's seed is still refused by `verify`,
/// `member` and `address`, whether or not its child has the hot child's
/// letter; the right parent's seed passes.
#[test]
fn hot_seat_plate_beside_a_wrong_parent_seed_is_refused() {
    let h = HotPlate::new();
    let child = child_entry(&h.made);
    let index = child.index;
    let child_of = |spec: &SeedSpec| {
        spec.seed()
            .expect("seed")
            .bip85_child(ChildLength::Words24, index.into())
            .expect("child")
            .letter()
    };
    let right = SeedSpec::tag(0, m13b_common::TAG);
    for same_letter in [true, false] {
        // Another seed of the parent's letter A.
        let wrong = (0..)
            .map(|n| SeedSpec::tag(0, &format!("wrong-parent-{n}")))
            .find(|w| (child_of(w) == child_of(&right)) == same_letter)
            .expect("a wrong parent");
        let fp = wrong.seed().expect("seed").master_fingerprint();
        let refusal = format!(
            "mr: seed 1 (letter A, fp {fp}) has the hot entry's parent letter, but its child 24/{index} gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; "
        );
        for verb in ["verify", "member", "address"] {
            let o = h.run(verb, &seeds_arg(&[&wrong]));
            code(&o, 1);
            let stderr = String::from_utf8_lossy(&o.stderr);
            assert!(
                stderr.lines().any(|l| l.starts_with(&refusal)),
                "{verb} {same_letter}: {stderr}"
            );
            // No address and no descriptor is handed out.
            let stdout = String::from_utf8_lossy(&o.stdout);
            assert!(
                !stdout.contains(&h.xpub) && !stdout.contains("address ("),
                "{verb} {same_letter}: {stdout}"
            );
        }
    }
    for verb in ["verify", "member", "address"] {
        let o = h.run(verb, &seeds_arg(&[&right]));
        ok(&o);
        let stdout = String::from_utf8_lossy(&o.stdout);
        match verb {
            "member" => assert!(stdout.contains(&h.xpub), "{stdout}"),
            "address" => assert!(stdout.contains("address ("), "{stdout}"),
            _ => {}
        }
    }
}
