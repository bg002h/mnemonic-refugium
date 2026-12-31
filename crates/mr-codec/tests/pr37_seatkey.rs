//! Spec PR 37 (the PR 31 and PR 32 build readings, reviewed r135-r142,
//! merged `6605fdbf`): the library side of `verify --seat-lines`' new
//! rules (spec §7 `verify`): a given seed that agrees with no seat-key
//! line is skipped with a note, not failed; a line that no given seed
//! agrees with fails once for the seed its fingerprint picks, or once per
//! seed of its letter, after every letter and fingerprint failure; and the
//! seat-key parser's convention is at the purpose number 270028.
//!
//! Every seed is a public test seed (`corpus_m10a::SeedSpec`); no test
//! prints their words. Spec line numbers are of the spec at `6605fdbf`.

use std::str::FromStr;

use bitcoin::bip32::DerivationPath;
use mr_codec::Error;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::seatkey::{self, SeatKeyLine};
use mr_codec::seeds::{SeedOptions, SeedSet, read_seeds};

const PATH: &str = "m/270028'/1'/2'";

fn set(specs: &[SeedSpec]) -> SeedSet {
    let words: Vec<_> = specs.iter().map(|s| s.words().unwrap()).collect();
    let refs: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    read_seeds(&refs, &SeedOptions::default()).unwrap()
}

/// The seat-key line of seat `seat`, letter `letter`, filled by `spec` at
/// `path`, with its fingerprint when `fp`.
fn line(seat: u8, letter: u8, spec: &SeedSpec, path: &str, fp: bool) -> SeatKeyLine {
    let seed = spec.seed().unwrap();
    let path = DerivationPath::from_str(path).unwrap();
    SeatKeyLine {
        line: 1,
        seat,
        letter,
        hot: false,
        xpub: seed.xpub_at(&path, Network::Testnet).unwrap(),
        path,
        fingerprint: fp.then(|| seed.master_fingerprint()),
    }
}

const SKIP: &str = "agrees with no seat-key line: not checked here; if it is one of your kit's seat seeds, a seat-key line is missing";

/// Spec §7 `verify` (L12608-L12619): a given seed that agrees with no line,
/// whatever its letter, is skipped once every line has its own agreeing
/// seed, with "seed <n> (letter <L>) agrees with no seat-key line: not
/// checked here; …" in the output; `SeatLineSeedUnused` is gone.
#[test]
fn pr37_seatkey_skips_seed_agreeing_with_no_line() {
    let c = SeedSpec::tag(2, "pr37");
    // Another letter, and another seed of the line's letter.
    let b = SeedSpec::tag(1, "pr37");
    let c2 = SeedSpec::tag(2, "pr37-other");
    for fp in [true, false] {
        let lines = [line(2, 2, &c, PATH, fp)];
        let out = seatkey::check(
            &lines,
            &set(&[c.clone(), b.clone(), c2.clone()]),
            Network::Testnet,
        )
        .unwrap_or_else(|e| panic!("fp {fp}: {e}"));
        assert_eq!(
            out,
            [
                "seed 1 → seat @2 (agrees with its seat-key line)".to_owned(),
                format!("seed 2 (letter B) {SKIP}"),
                format!("seed 3 (letter C) {SKIP}"),
            ],
            "fp {fp}"
        );
    }
}

/// A line whose xpub states another parent fingerprint, or none, is still its
/// seed's: one key is one key.
#[test]
fn pr37_seatkey_agrees_whatever_parent_the_line_states() {
    let c = SeedSpec::tag(2, "pr37");
    for (parent, fp) in [
        ([0; 4], true),
        ([0; 4], false),
        ([7; 4], true),
        ([7; 4], false),
    ] {
        let mut l = line(2, 2, &c, PATH, fp);
        assert_ne!(l.xpub.parent_fingerprint.to_bytes(), parent);
        l.xpub.parent_fingerprint = parent.into();
        let out = seatkey::check(&[l], &set(&[c.clone()]), Network::Testnet)
            .unwrap_or_else(|e| panic!("parent {parent:?}, fp {fp}: {e}"));
        assert_eq!(out, ["seed 1 → seat @2 (agrees with its seat-key line)"]);
    }
}

/// Spec §7 `verify` (L12608-L12614, r137 N-1, r138 N-3, r140 N-1): a line
/// no given seed agrees with fails "seat @<i>: seed <n> derives another
/// xpub: …" once for the seed its fingerprint picks, or, on a line without
/// one, once per seed of its letter; a seed that is the only one a line can
/// take fails that line, not skipped.
#[test]
fn pr37_seatkey_unagreed_line_fails_per_seed() {
    let c = SeedSpec::tag(2, "pr37");
    let c2 = SeedSpec::tag(2, "pr37-other");
    let c3 = SeedSpec::tag(2, "pr37-third");
    let b = SeedSpec::tag(1, "pr37");
    let text = |seed: usize| {
        format!(
            "seat @2: seed {seed} derives another xpub: a wrong seed or passphrase (check the seed words and its passphrase (no passphrase was given)), a line copied wrong, or the card's key at this seat is not seed {seed}'s (the card is wrong: deposit nothing to it)"
        )
    };
    // No fingerprint: seeds 1 and 3 have letter C, neither agrees.
    let lines = [line(2, 2, &c, PATH, false)];
    let e = seatkey::check(
        &lines,
        &set(&[c2.clone(), b.clone(), c3.clone()]),
        Network::Testnet,
    )
    .unwrap_err();
    assert!(
        matches!(&e, Error::SeatLineXpub { seat: 2, seeds, .. } if *seeds == [1, 3]),
        "{e:?}"
    );
    assert_eq!(e.to_string(), format!("{}\n{}", text(1), text(3)));
    // The fingerprint picks seed 2 (c's), whose xpub at the line's path is
    // another (the line's xpub is c2's): it fails once, for seed 2 alone.
    let mut l = line(2, 2, &c2, PATH, false);
    l.fingerprint = Some(c.seed().unwrap().master_fingerprint());
    let e = seatkey::check(&[l], &set(&[c3.clone(), c.clone()]), Network::Testnet).unwrap_err();
    assert_eq!(e.to_string(), text(2));
    // The only seed of the line's letter fails, not skipped.
    let e = seatkey::check(&lines, &set(&[c2]), Network::Testnet).unwrap_err();
    assert_eq!(e.to_string(), text(1));
}

/// Spec §7 `verify` (L12610-L12611): the line no seed agrees with fails
/// after the letter and fingerprint failures, so a later line's missing
/// letter, or its fingerprint no seed has, is named before an earlier
/// line's other xpub.
#[test]
fn pr37_seatkey_xpub_failure_after_letter_and_fingerprint() {
    let a = SeedSpec::tag(0, "pr37");
    let a2 = SeedSpec::tag(0, "pr37-other");
    let c = SeedSpec::tag(2, "pr37");
    let c2 = SeedSpec::tag(2, "pr37-other");
    // Line 1: seat 0, letter A, a's xpub; seed a2 derives another.
    let first = line(0, 0, &a, "m/270028'/1'/0'", false);
    // Line 2: seat 2, letter C, no seed of letter C given.
    let e = seatkey::check(
        &[first.clone(), line(2, 2, &c, PATH, false)],
        &set(&[a2.clone()]),
        Network::Testnet,
    )
    .unwrap_err();
    assert!(
        matches!(
            e,
            Error::SeatLineNoSeed {
                seat: 2,
                letter: 'C'
            }
        ),
        "{e:?}"
    );
    // Line 2's fingerprint is no given seed's of letter C.
    let e = seatkey::check(
        &[first, line(2, 2, &c, PATH, true)],
        &set(&[a2, c2]),
        Network::Testnet,
    )
    .unwrap_err();
    assert!(
        matches!(
            e,
            Error::SeatLineFingerprint {
                seat: 2,
                letter: 'C',
                ..
            }
        ),
        "{e:?}"
    );
}

/// Spec §7 `verify` (L12585-L12588) and the PR 35 entry's Build impact
/// (4): the convention's shape is `m/270028'/<coin>'/<x>'`; a path at the
/// provisional 499' is off the convention, its seat left to the xpub check.
#[test]
fn pr37_seatkey_convention_at_270028() {
    const XPUB: &str = "tpubDDJ4MyVvHCQtsG4w3ZrFa1i625svWBSuweq4ti2njuHExRe76au3XZjfjWrU4r6NSLhCa86oWbN6FcxvLCryaxJREKk5oKGCRt69kRxpgQK";
    let text = |seat: u8, path: &str| {
        format!("x\nseat key: seat @{seat} (letter C): origin path {path}, xpub {XPUB}")
    };
    assert!(seatkey::parse(&text(2, "m/270028'/1'/2'")).is_ok());
    assert!(matches!(
        seatkey::parse(&text(0, "m/270028'/1'/2'")),
        Err(Error::SeatLineMalformed { line: 2, .. })
    ));
    // 499' is not the convention's purpose number.
    let l = seatkey::parse(&text(0, "m/499'/1'/2'")).expect("off the convention");
    assert_eq!(l[0].seat, 0);
    assert_eq!(mr_codec::layout::PURPOSE_NUMBER, 270_028);
}

#[test]
fn seat_line_reports_passphrase_presence_per_matching_letter() {
    use mr_codec::seeds::PassphraseKey;
    let left = SeedSpec::tag(2, "pr37-other").words().unwrap();
    let right = SeedSpec::tag(2, "pr37-third").words().unwrap();
    let mut options = SeedOptions::default();
    options.passphrases.push((
        PassphraseKey::Position(2),
        zeroize::Zeroizing::new(String::from("TREZOR")),
    ));
    let seeds = read_seeds(&[left.as_str(), right.as_str()], &options).unwrap();
    let known = SeedSpec::tag(2, "pr37");
    for fingerprint in [false, true] {
        let key = line(2, 2, &known, PATH, fingerprint);
        let refusal = seatkey::check(&[key], &seeds, Network::Testnet).unwrap_err();
        if fingerprint {
            assert!(matches!(
                refusal,
                Error::SeatLineFingerprint { given: true, .. }
            ));
        } else {
            assert!(matches!(refusal, Error::SeatLineXpub { given, .. } if given == [false, true]));
        }
    }
}
