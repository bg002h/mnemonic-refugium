//! M13a stage 3: `mr create`'s seeds (spec §1a, §5c): `--seeds` in writer
//! mode with `--passphrase`, `--accept-12-word` and the language flags; the
//! `0x00` plate refusal of a non-English seed; the letter and block prints;
//! the fingerprint, passphrase and seed-change prints; the same-seed
//! guardrail and the BIP-85 children print.
//!
//! Every seed is a public test seed (see `m13a_common`); no test prints or
//! snapshots its words. Secret lines (a seed's words or word 1) go to
//! stderr's seed-print channel only, which the tests check stdout never
//! carries.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::{SeedSpec, test_entropy};
use mr_codec::seeds::SeedLanguage;

/// The OH card with Δ = 52,560 blocks.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// OH without fingerprints, each typed letter accepted.
fn nofp() -> Cr {
    oh().with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ])
}

/// The owners' ms1 plates of a run, comma-joined.
fn plates(c: &Cr) -> String {
    let specs: Vec<&SeedSpec> = c.owners.iter().collect();
    seeds_arg(&specs)
}

/// Asserts stdout carries none of `secrets`.
#[track_caller]
fn stdout_lacks(o: &std::process::Output, secrets: &[&str]) {
    let s = out(o);
    for x in secrets {
        assert!(!s.contains(x), "stdout carries a secret");
    }
}

/// OH with typed @0's seed replaced by `seed` (its record at @0's path).
fn oh_with_seed0(seed: &mr_codec::seeds::Seed) -> Cr {
    let mut c = oh();
    let path = c.path(0);
    c.record_over.insert(0, record_of(seed, &path, c.network));
    c.letter_over.insert(0, (b'A' + seed.letter()) as char);
    c
}

#[test]
fn m13a_create_flag_seeds() {
    let c = oh();
    let p = plates(&c);
    let o = c.clone().with(&["--seeds", &p]).run();
    ok(&o);
    // Each seat's letter is confirmed by its seed: no "typed" line and no
    // "seat map unverified".
    lacks(&o, "seat map unverified");
    lacks(&o, "typed, not checked against a seed");
    stdout_lacks(&o, &[&p]);
    // The same run without seeds prints the unverified map.
    let o = c.run();
    ok(&o);
    has(&o, "seat map unverified");
}

#[test]
fn m13a_create_flag_passphrase() {
    let pw = "correct-horse-m13a";
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, pw);
    let c = oh_with_seed0(&seed);
    let p = plates(&c);
    // With the passphrase, seed 1 derives @0's key: confirmed.
    let o = c
        .clone()
        .with(&["--seeds", &p, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
    assert!(!all(&o).contains(pw), "the passphrase is never printed");
    // By letter: one given seed has letter A.
    let o = c
        .clone()
        .with(&["--seeds", &p, "--passphrase", "A=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
    // Without it, seed 1 derives another key while seat @0 takes its
    // letter: refused (errata E50, journey J7 F8; was passed with @0's
    // letter only typed).
    let o = c.clone().with(&["--seeds", &p]).run();
    code(&o, 1);
    has(
        &o,
        ") derives no seat's key: a wrong seed or a wrong passphrase? drop it or fix it",
    );
    assert!(!all(&o).contains(pw), "the passphrase is never printed");
    // A malformed value is never echoed.
    let o = c
        .clone()
        .with(&["--seeds", &p, "--passphrase", "no-equals-sign-secret"])
        .run();
    code(&o, 8);
    has(&o, PP_R1);
    assert!(!all(&o).contains("no-equals-sign-secret"));
    // A passphrase without --seeds is refused, not echoed.
    let o = c.with(&["--passphrase", "1=-"]).run();
    code(&o, 64);
    has(&o, "`--passphrase`: no --seeds given");
    assert!(!all(&o).contains(pw));
}

#[test]
fn m13a_create_flag_accept_12_word() {
    let seed = seed_in(0, m13a_common::TAG, 16, SeedLanguage::English, "");
    assert_eq!(seed.word_count(), 12);
    let c = oh_with_seed0(&seed);
    let words = seed.words_text();
    let p1 = words.to_string();
    let p2 = ms1_of(&c.owners[1]);
    let o = c.clone().with(&["--seeds", &p1, "--seeds", &p2]).run();
    code(&o, 8);
    has(
        &o,
        "seed 1 has 12 words: a chosen word 1 leaves 117 random bits: make a 24-word seed instead, or pass `--accept-12-word 1` only if its word 1 came at random",
    );
    let o = c
        .clone()
        .with(&["--seeds", &p1, "--seeds", &p2, "--accept-12-word", "1"])
        .run();
    ok(&o);
    stdout_lacks(&o, &[&p1]);
    // One flag per seed: accepting seed 2 does not accept seed 1.
    let o = c
        .clone()
        .with(&["--seeds", &p1, "--seeds", &p2, "--accept-12-word", "2"])
        .run();
    code(&o, 8);
    has(&o, "seed 1 has 12 words");
    // Without seeds the flag names none.
    let o = c.with(&["--accept-12-word", "1"]).run();
    code(&o, 64);
    has(&o, "`--accept-12-word 1`: no --seeds given");
}

#[test]
fn m13a_create_print_accept_12word() {
    let seed = seed_in(0, m13a_common::TAG, 16, SeedLanguage::English, "");
    let c = oh_with_seed0(&seed);
    let p1 = seed.words_text().to_string();
    let o = c
        .clone()
        .with(&["--seeds", &p1, "--accept-12-word", "1"])
        .run();
    ok(&o);
    assert!(err(&o).contains(
        "seed 1: only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead"
    ));
    // Without seeds `create` prints the rule.
    let o = oh().run();
    ok(&o);
    assert!(out(&o).contains(
        "a 12-word seed needs `--accept-12-word N`: only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead"
    ));
}

/// OH with typed @0 a Spanish seed (the test entropy of letter A read in
/// the Spanish list).
fn spanish() -> (Cr, mr_codec::seeds::Seed) {
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::Spanish, "");
    (oh_with_seed0(&seed), seed)
}

#[test]
fn m13a_create_flag_seed_language() {
    let (c, _) = spanish();
    let plate = ms1_of(&c.owners[0]);
    let p2 = ms1_of(&c.owners[1]);
    // The `0x00` plate read in Spanish, with consent: @0 confirmed.
    let o = c
        .clone()
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
    stdout_lacks(&o, &[&plate]);
}

#[test]
fn m13a_create_flag_accept_seed_language() {
    let (c, seed) = spanish();
    let words = seed.words_text().to_string();
    let p2 = ms1_of(&c.owners[1]);
    let o = c.clone().with(&["--seeds", &words, "--seeds", &p2]).run();
    code(&o, 8);
    has(
        &o,
        "seed 1 is a Spanish BIP-39 phrase: some signers take English words only; pass `--accept-seed-language 1` to use it",
    );
    let o = c
        .with(&[
            "--seeds",
            &words,
            "--seeds",
            &p2,
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    has(
        &o,
        "seed 1 is a Spanish BIP-39 phrase: some signers take English words only (Trezor",
    );
    stdout_lacks(&o, &[&words]);
}

#[test]
fn m13a_create_seed_0x00_non_english_refused() {
    let (c, seed) = spanish();
    let plate = ms1_of(&c.owners[0]);
    let p2 = ms1_of(&c.owners[1]);
    // (1) Its English reading derives no seat, its Spanish reading does.
    let o = c.clone().with(&["--seeds", &plate, "--seeds", &p2]).run();
    code(&o, 2);
    has(
        &o,
        "seed 1: re-back up seed 1 as a `0x02` plate with ms-cli from ms-codec 0.3.0 on, so the plate names its language; or keep this plate with `--seed-language 1=spanish`",
    );
    assert!(!all(&o).contains(&plate), "the plate is never echoed");
    // (2) Its entropy equals a Spanish seed given as words in the run.
    let words = seed.words_text().to_string();
    let o = c
        .clone()
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &words,
            "--accept-seed-language",
            "2",
        ])
        .run();
    code(&o, 2);
    has(&o, "re-back up seed 1 as a `0x02` plate");
    // `--seed-language` overrides.
    let o = c
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
}

#[test]
fn m13a_create_seed_0x00_same_key_other_chain_code_is_no_language_match() {
    // As `m13a_create_seed_0x00_non_english_refused`, but seat 0 holds the
    // Spanish reading's public key under another chain code (and another
    // fingerprint): it is not that reading's key, so the plate is no
    // non-English seed (`seedrun::same_key` compares chain code and key).
    let (c, seed) = spanish();
    let plate = ms1_of(&c.owners[0]);
    let p2 = ms1_of(&c.owners[1]);
    let mut c = c;
    let r = record_of(&seed, &c.path(0), c.network);
    let at = r.find(']').expect("record") + 1;
    let mut x: bitcoin::bip32::Xpub = r[at..].parse().expect("xpub");
    x.chain_code = bitcoin::bip32::ChainCode::from([0x42u8; 32]);
    let end = r.find('/').expect("record");
    c.record_over
        .insert(0, format!("[00000000{}{x}", &r[end..at]));
    let o = c.with(&["--seeds", &plate, "--seeds", &p2]).run();
    lacks(&o, "re-back up seed 1 as a `0x02` plate");
}

#[test]
fn m13a_create_seed_0x00_non_english_refused_whatever_parent_the_record_states() {
    // As `m13a_create_seed_0x00_non_english_refused` (1), with a record that
    // gives no master fingerprint and an xpub of another parent: the Spanish
    // reading's key is still seat 0's.
    for parent in [[0; 4], [0x0b, 0xad, 0xca, 0xfe]] {
        let (mut c, seed) = spanish();
        let plate = ms1_of(&c.owners[0]);
        let p2 = ms1_of(&c.owners[1]);
        let r = record_of(&seed, &c.path(0), c.network);
        let at = r.find(']').expect("record") + 1;
        let mut x: bitcoin::bip32::Xpub = r[at..].parse().expect("xpub");
        assert_ne!(x.parent_fingerprint.to_bytes(), parent);
        x.parent_fingerprint = parent.into();
        let end = r.find('/').expect("record");
        c.record_over
            .insert(0, format!("[00000000{}{x}", &r[end..at]));
        let o = c.with(&["--seeds", &plate, "--seeds", &p2]).run();
        code(&o, 2);
        has(&o, "re-back up seed 1 as a `0x02` plate");
    }
}

#[test]
fn m13a_create_print_block_table() {
    let c = oh();
    let p = plates(&c);
    let o = c.with(&["--seeds", &p]).run();
    ok(&o);
    let ls = lines(&o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("seed letters ("))
        .expect("the table's heading");
    assert_eq!(ls[at + 1], "  A: abandon … avocado");
    assert_eq!(ls[at + 16], "  P: useless … zoo");
    // Beside each letter a seed has: its block and word 1, on the secret
    // channel only.
    let e = err_lines(&o);
    assert!(
        e.iter()
            .any(|l| l.starts_with("letter A: word 1 `")
                && l.ends_with(", block `abandon` … `avocado`")),
        "{e:?}"
    );
    assert!(!out(&o).contains("letter A: word 1"));
}

#[test]
fn m13a_create_print_letter_non_english_block() {
    let (c, seed) = spanish();
    let words = seed.words_text().to_string();
    let p2 = ms1_of(&c.owners[1]);
    let o = c
        .with(&[
            "--seeds",
            &words,
            "--seeds",
            &p2,
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    let e = err_lines(&o);
    let at = e
        .iter()
        .position(|l| {
            l.starts_with("letter A: word 1 ") && l.ends_with("indexes 0–127 of the Spanish list")
        })
        .unwrap_or_else(|| panic!("no Spanish letter line"));
    // Then the block's 128 words in that list.
    assert_eq!(e[at + 1].split(' ').count(), 128);
    assert!(!out(&o).contains("of the Spanish list"));
}

#[test]
fn m13a_create_print_non_english_plate_check() {
    let (c, seed) = spanish();
    let words = seed.words_text().to_string();
    let p2 = ms1_of(&c.owners[1]);
    let o = c
        .clone()
        .with(&[
            "--seeds",
            &words,
            "--seeds",
            &p2,
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    assert!(out(&o).contains(
        "seed 1: this seed's ms1 plate must be a `0x02` plate (ms-cli from ms-codec 0.3.0 on), or a `0x00` plate kept with `--seed-language` and recorded so in the kit notes: check it with `mr verify MR1_CARD --network testnet --seeds -` (at its seeds prompt, MS1_PLATE), not the words"
    ));
    // Not for the plate itself.
    let plate = ms1_of(&c.owners[0]);
    let o = c
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    lacks(&o, "this seed's ms1 plate must be");
}

const FP_COST: &str = "fingerprints show which seeds this card uses and give an offline test of each seed's passphrase to whoever holds the card and that seed's plate (§1a: the kit exception); every mk1 plate must then carry its origin fingerprint (§4)";

#[test]
fn m13a_create_print_fp_cost() {
    let o = oh().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == FP_COST));
    let o = nofp().run();
    ok(&o);
    lacks(&o, FP_COST);
}

#[test]
fn m13a_create_print_nofp_consequences() {
    let mut c = nofp();
    c.roles = Some(vec!["alice=creator:A".into(), "bob=heir:B".into()]);
    // bob's card is sealed by default (spec PR 31, §5c L6790), so the
    // print ends with the heir clause (§5c L7685-L7688); the plates clause
    // in its spec PR 50 form and place (§5c, journeys r6 R6-1).
    let o = c.run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == "nothing on the card confirms seat @0: keep the device record of every seat with the creator's kit, and bring it to every `mr address` and `mr verify`, or pass `--accept-unconfirmed-seeds`; nothing on it ties an mk1 plate to this wallet either: another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports a seat a plate fills as filled, never confirmed, and `mr member` and `mr address` refuse it without its `--seat-check`, which the kit notes give: compare each plate's seat check with its holder's; an heir's or co-signer's own seat is then confirmed only by their device record; the hot seat is found only through the bundle entry from its parent, or by letter from the child's own plate, and confirmed only by a plate, record or witness; and `upgrade` cannot seat two seeds that share a letter; beside the creator's seeds, those device records let a thief of the creator's kit test passphrase guesses offline: use a strong passphrase and never store it with the kit (spec §1a); heir bob's seat-key lines still carry their seats' xpubs, an offline test of each passphrase to whoever holds that kit (spec §1a)"));
}

#[test]
fn m13a_create_print_mint_with_fingerprint() {
    let line = "this card declares fingerprints: mint every mk1 plate with its origin fingerprint (not privacy-preserving); `mr verify --keys` fails on a plate that lacks one";
    let o = oh().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == line));
    let o = nofp().run();
    ok(&o);
    lacks(&o, line);
}

#[test]
fn m13a_create_print_passphrase_price() {
    let o = oh().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == "the heir needs the passphrase of every seed that has one, and nothing on the card checks a passphrase except its fingerprints"));
}

#[test]
fn m13a_create_print_seed_change_new_rounds() {
    let line = "a seed change needs new rounds: new seeds at these paths give a card with this set id, byte-identical when the new seeds have the same letters";
    // A card with no Fingerprints (and no Pubkeys) TLV.
    let o = nofp().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == line));
    let o = oh().run();
    ok(&o);
    lacks(&o, line);
}

/// A 2-of-3 whose typed @0 and @1 are one seed.
fn same_seed() -> Cr {
    let mut c = Cr::new(MULTI);
    c.owners[1] = c.owners[0].clone();
    c.roles = Some(vec!["alice=creator:A,C".into()]);
    c
}

#[test]
fn m13a_create_flag_same_seed() {
    let o = same_seed().run();
    code(&o, 8);
    has(
        &o,
        "seats @0 and @1 hold one seed (equal master fingerprints) inside one multi fragment: one seed then supplies several of the signatures the path requires, so the quorum is weaker than it looks; pass `--same-seed` to accept",
    );
    let o = same_seed().with(&["--same-seed"]).run();
    ok(&o);
}

#[test]
fn m13a_create_print_same_seed() {
    let o = same_seed().with(&["--same-seed"]).run();
    ok(&o);
    has(
        &o,
        "warning: seats @0 and @1 hold one seed (equal master fingerprints) inside one multi fragment: one seed then supplies several of the signatures the path requires, so the quorum is weaker than it looks",
    );
}

const UNDETECTABLE: &str =
    "BIP-85 children cannot be detected: never put a BIP-85 child of a set's seed on a cold seat";

#[test]
fn m13a_create_print_children_undetectable() {
    // Without the seeds it prints that children cannot be detected.
    let o = oh().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == UNDETECTABLE));
    // With them it checks instead.
    let c = oh();
    let p = plates(&c);
    let o = c.with(&["--seeds", &p]).run();
    ok(&o);
    lacks(&o, UNDETECTABLE);
}

#[test]
fn m13a_create_print_children_undetectable_text() {
    let o = Cr::new(MULTI).run();
    ok(&o);
    assert!(out(&o).contains(UNDETECTABLE));
    // A given seed's child on a cold seat is refused with no override.
    let parent = SeedSpec::tag(0, m13a_common::TAG);
    let child = SeedSpec::child(0, m13a_common::TAG, 24, 3)
        .seed()
        .expect("child");
    let mut c = oh();
    let path = c.path(1);
    c.record_over
        .insert(1, record_of(&child, &path, Network::Testnet));
    c.letter_over.insert(1, (b'A' + child.letter()) as char);
    c.roles = Some(vec![format!(
        "alice=creator:A,{}",
        (b'A' + child.letter()) as char
    )]);
    let o = c.with(&["--seeds", &ms1_of(&parent)]).run();
    code(&o, 2);
    has(
        &o,
        "is child 24/3 of seed A: a BIP-85 child may fill only the hot seat",
    );
    let _ = test_entropy;
}

// Fix passphrase-argv (secret-criticals w1p0-passphrase-on-argv).
const PP_R1: &str = "`--passphrase` value 1: type the passphrase at its prompt, never on the command line: give `--passphrase N=-` (N the seed's position in `--seeds`, from 1) or `--passphrase L=-` (L its letter)";

#[test]
fn fix_pp_create_argv_value_refused() {
    let pw = "correct-horse-m13a";
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, pw);
    let c = oh_with_seed0(&seed);
    let p = plates(&c);
    for v in [
        format!("1={pw}"),
        format!("A={pw}"),
        "no-equals-sign-secret".to_owned(),
        "Z=-".to_owned(),
    ] {
        let o = c
            .clone()
            .with(&["--seeds", &p, "--passphrase", &v])
            .run_in(&format!("{pw}\n{pw}\n"));
        code(&o, 8);
        has(&o, PP_R1);
        assert!(!all(&o).contains(pw) && !all(&o).contains("no-equals-sign-secret"));
        assert!(
            !err(&o).contains("passphrase (not shown):"),
            "refused before any prompt"
        );
    }
}

/// Errata E120.
#[test]
fn edge_space_create_and_upgrade_refuse() {
    let edge = "the passphrase from the prompt begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact, here and every time this passphrase is read.";
    let note = "note: seed 1's passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every mr command that reads it needs --passphrase-exact; without that flag mr removes those characters, and another wallet opens.";
    let only = "the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, leave out --passphrase 1=-.";
    let pw = "correct-horse-m13a ";
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, pw);
    let c = oh_with_seed0(&seed);
    let p = plates(&c);
    let create = |extra: &[&str], typed: &str| {
        c.clone()
            .with(&["--seeds", &p, "--passphrase", "1=-"])
            .with(extra)
            .run_in(&format!("{typed}\n{typed}\n"))
    };
    for (typed, line) in [
        (pw, edge),
        // Outside a new card's limit, which the flag does not lift.
        ("\u{feff}x", "holds a character at place 1 that"),
        ("x\u{feff}", "holds a character at place 2 that"),
        (" \t", "holds a character at place 2 that"),
        ("  ", only),
    ] {
        let o = create(&[], typed);
        code(&o, 8);
        has(&o, line);
        assert!(!all(&o).contains("correct-horse"));
        assert!(!out(&o).contains("mr1"), "no card minted");
    }
    let o = create(&["--passphrase-exact"], pw);
    ok(&o);
    // Errata E196: every reader needs the flag too, which the run says.
    assert_eq!(all(&o).matches(note).count(), 1, "{}", all(&o));
    // `upgrade` asks before it reads its card.
    let upgrade = |extra: &[&str]| {
        let mut a: Vec<String> = ["upgrade", "--network", "signet", "--seeds", &p]
            .map(str::to_owned)
            .to_vec();
        a.extend(["--passphrase", "1=-"].map(str::to_owned));
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        a.push("md1qqqq".to_owned());
        m13a_common::run_with_stdin(&a, &format!("{pw}\n{pw}\n"))
    };
    let o = upgrade(&[]);
    code(&o, 8);
    has(&o, edge);
    let o = upgrade(&["--passphrase-exact"]);
    lacks(&o, edge);
    assert_eq!(all(&o).matches(note).count(), 1, "{}", all(&o));
}

/// A new card takes a passphrase of 1 to 100 printable ASCII characters
/// (ruling of 2026-11-23; no flag lifts it). A verb that reads a card takes any.
#[test]
fn passphrase_limit_create_and_upgrade_refuse() {
    let long = "x".repeat(101);
    let odd = |n: usize| format!("holds a character at place {n} that is not printable ASCII");
    for (typed, line) in [
        ("TRE\tZOR", odd(4)),
        ("\tTREZOR", odd(1)),
        ("TREZOR\u{1b}[D", odd(7)),
        ("caf\u{e9}", odd(4)),
        ("a\u{200b}b", odd(2)),
        (long.as_str(), "is longer than 100 characters".to_owned()),
    ] {
        // The record on the seat is this seed's with this passphrase: only its
        // characters can be the reason of a refusal.
        let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, typed);
        let c = oh_with_seed0(&seed);
        let p = plates(&c);
        for extra in [&[][..], &["--passphrase-exact"][..]] {
            let o = c
                .clone()
                .with(&["--seeds", &p, "--passphrase", "1=-"])
                .with(extra)
                .run_in(&format!("{typed}\n{typed}\n"));
            code(&o, 8);
            has(&o, &line);
            assert!(!out(&o).contains("mr1"), "no card minted");
            let mut a: Vec<String> = ["upgrade", "--network", "signet", "--seeds", &p]
                .map(str::to_owned)
                .to_vec();
            a.extend(["--passphrase", "1=-"].map(str::to_owned));
            a.extend(extra.iter().map(|s| (*s).to_owned()));
            a.push("md1qqqq".to_owned());
            let o = m13a_common::run_with_stdin(&a, &format!("{typed}\n{typed}\n"));
            code(&o, 8);
            has(&o, &line);
        }
    }
    // The longest one and the first and last character a card takes.
    for typed in ["x".repeat(100), "a ~!".to_owned()] {
        let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, &typed);
        let c = oh_with_seed0(&seed);
        let p = plates(&c);
        ok(&c
            .with(&["--seeds", &p, "--passphrase", "1=-"])
            .run_in(&format!("{typed}\n{typed}\n")));
    }
}

#[test]
fn fix_pp_create_prompt_twice() {
    let pw = "correct-horse-m13a";
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::English, pw);
    let c = oh_with_seed0(&seed);
    let p = plates(&c);
    for (v, k) in [("1=-", "1"), ("A=-", "A"), ("a=-", "A")] {
        let o = c
            .clone()
            .with(&["--seeds", &p, "--passphrase", v])
            .run_in(&format!("{pw}\n{pw}\n"));
        ok(&o);
        lacks(&o, "seat 0: letter A typed");
        // FIX stdio contract D1: run off a terminal, so no question text.
        lacks(&o, &format!("seed {k}'s passphrase (not shown):"));
        lacks(&o, &format!("seed {k}'s passphrase, typed a second time:"));
        assert!(!all(&o).contains(pw));
    }
    // Differs: exit 1, nothing minted.
    let o = c
        .clone()
        .with(&["--seeds", &p, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\nother\n"));
    code(&o, 1);
    has(
        &o,
        "seed 1's passphrase, typed a second time, differs from the first: give it again",
    );
    // End of input: exit 1.
    let o = c
        .clone()
        .with(&["--seeds", &p, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n"));
    code(&o, 2);
    has(
        &o,
        "seed 1's passphrase was asked for on stdin, and none was given",
    );
    // No --seeds: no prompt, the existing refusal.
    let o = c
        .with(&["--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    code(&o, 64);
    has(&o, "`--passphrase`: no --seeds given");
    assert!(!err(&o).contains("passphrase (not shown):"));
}

/// The tail both K-of-N ms1 refusals share: the stdin instruction.
const MS_COMBINE_STDIN: &str = "(after entering the shares, one per line, press Enter, then ctrl+d, or ctrl+z then Enter on Windows)";

/// A 2-of-3 set of ms1 shares of the test entropy (random id), the plate
/// `ms combine` must give back, and the index-`s` string of the set (a real
/// recovery: BIP 93's interpolation at `s`).
fn kofn_set() -> (Vec<String>, String, String) {
    let e = test_entropy(4, "share", 16);
    let shares = ms_codec::encode_shares(
        ms_codec::Tag::ENTR,
        ms_codec::Threshold::new(2).unwrap(),
        3,
        &ms_codec::Payload::Entr(e.clone()),
    )
    .unwrap();
    let plate = ms_codec::encode(ms_codec::Tag::ENTR, &ms_codec::Payload::Entr(e)).unwrap();
    let parsed: Vec<ms_codec::codex32::Codex32String> = shares[..2]
        .iter()
        .map(|x| ms_codec::codex32::Codex32String::from_string(x.clone()).unwrap())
        .collect();
    let s = ms_codec::codex32::Codex32String::interpolate_at(&parsed, ms_codec::codex32::Fe::S)
        .unwrap()
        .to_string();
    (shares, plate, s)
}

/// Spec §1a (FIX mr-ms-s-index, R1): `create --seeds <index-s string>`
/// refuses it as the secret share; the printed `ms combine --to ms1 -`, run
/// as printed, refuses that string and turns two distributed shares into a
/// plate `--seeds` reads.
#[test]
fn m13a_create_ms1_secret_share_refused() {
    let (shares, plate, s) = kofn_set();
    let o = oh().with(&["--seeds", &s]).run();
    code(&o, 2);
    let got = err(&o);
    assert_eq!(
        got,
        format!(
            "mr: seed 1: this is the secret share of a K-of-N ms1 set (threshold '2', index 's'); it is the secret itself, not a distributed share, and `ms combine` does not take it; combine 2 of the set's distributed shares with `ms combine --to ms1 -` {MS_COMBINE_STDIN} and give the result\n"
        )
    );
    assert!(!got.contains(&s));
    let cmd = crate::fj2_common::backticked_command(&got, "ms combine --to ms1");
    assert_eq!(cmd, "ms combine --to ms1 -");
    if let Some(bin) =
        crate::jf8_pr64::tool_bin("MR_TEST_MS_BIN", "/scratch/cache/ci-tools/bin/ms", "ms-cli")
    {
        let (rc, _, e) = crate::jf8_pr64::run_tool(&bin, &format!("printf '%s\\n' {s} | {cmd}"));
        assert_ne!(rc, 0, "{e}");
        assert!(e.contains("secret share"), "{e}");
        let (rc, so, e) = crate::jf8_pr64::run_tool(
            &bin,
            &format!("printf '%s\\n%s\\n' {} {} | {cmd}", shares[0], shares[1]),
        );
        assert_eq!(rc, 0, "{e}");
        assert_eq!(so.trim(), plate);
        assert!(mr_codec::seeds::read_ms1(1, so.trim()).is_ok());
    }
}

/// Spec §1a (FIX mr-ms-s-index, R2): `create --seeds <index-a share>`
/// refuses it with a command that runs: `ms combine --to ms1 -` turns two
/// shares into the plate.
#[test]
fn m13a_create_ms1_share_combine_runs() {
    let (shares, plate, _) = kofn_set();
    let o = oh().with(&["--seeds", &shares[0]]).run();
    code(&o, 2);
    let got = err(&o);
    assert_eq!(
        got,
        format!(
            "mr: seed 1: this is one share of a K-of-N ms1 set: combine the shares first with `ms combine --to ms1 -` {MS_COMBINE_STDIN} and give the result\n"
        )
    );
    let cmd = crate::fj2_common::backticked_command(&got, "ms combine");
    assert_eq!(cmd, "ms combine --to ms1 -");
    if let Some(bin) =
        crate::jf8_pr64::tool_bin("MR_TEST_MS_BIN", "/scratch/cache/ci-tools/bin/ms", "ms-cli")
    {
        let (rc, so, e) = crate::jf8_pr64::run_tool(
            &bin,
            &format!("printf '%s\\n%s\\n' {} {} | {cmd}", shares[0], shares[1]),
        );
        assert_eq!(rc, 0, "{e}");
        assert_eq!(so.trim(), plate);
    }
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R6;
/// mr-at4-device-record-kept-beside-ms1): the advice to keep every seat's
/// device record with the creator's kit says what that costs (spec §1a,
/// the kit exception's note).
#[test]
fn secmn_nofp_consequences_name_the_record_test() {
    let mut c = nofp();
    c.roles = Some(vec!["alice=creator:A".into(), "bob=heir:B".into()]);
    let o = c.run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == "nothing on the card confirms seat @0: keep the device record of every seat with the creator's kit, and bring it to every `mr address` and `mr verify`, or pass `--accept-unconfirmed-seeds`; nothing on it ties an mk1 plate to this wallet either: another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports a seat a plate fills as filled, never confirmed, and `mr member` and `mr address` refuse it without its `--seat-check`, which the kit notes give: compare each plate's seat check with its holder's; an heir's or co-signer's own seat is then confirmed only by their device record; the hot seat is found only through the bundle entry from its parent, or by letter from the child's own plate, and confirmed only by a plate, record or witness; and `upgrade` cannot seat two seeds that share a letter; beside the creator's seeds, those device records let a thief of the creator's kit test passphrase guesses offline: use a strong passphrase and never store it with the kit (spec §1a); heir bob's seat-key lines still carry their seats' xpubs, an offline test of each passphrase to whoever holds that kit (spec §1a)"), "{}", lines(&o).join("\n"));
}
