//! M10a stage A: seeds (ms1 plates, typed words, languages, passphrases,
//! the merge), seed letters, `--word1`, and BIP-85 children (spec §1a
//! "ms1 is not BIP 93's `ms`", "Passphrases", "BIP-85 convention"; §5c
//! "Seed letter", "Other wordlists", "Which language typed words are in",
//! "Making a lettered seed", "Recovery from seeds").
//!
//! Expected seeds come from the oracles in `m10a_common` (an independent
//! PBKDF2, Trezor's and BIP-85's published vectors, and a Python BIP-85
//! implementation), never from the code under test.

use crate::m10a_common;

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Xpriv};
use m10a_common::*;
use mr_codec::Error;
use mr_codec::bip85;
use mr_codec::header::ChildLength;
use mr_codec::seeds::{
    self, MAX_SEEDS, PassphraseKey, PlateKind, SeedLanguage, SeedMode, SeedOptions, SeedSource,
    read_ms1, read_seeds,
};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

/// <the seat-key pointer> (spec §5c *If a seat's key is in doubt*).
const POINTER: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

fn fp_of_xprv(x: &str) -> bitcoin::bip32::Fingerprint {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    Xpriv::from_str(x).unwrap().fingerprint(&secp)
}

fn fp_of_seed(seed: &[u8]) -> bitcoin::bip32::Fingerprint {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    Xpriv::new_master(bitcoin::NetworkKind::Main, seed)
        .unwrap()
        .fingerprint(&secp)
}

fn opts() -> SeedOptions {
    SeedOptions::default()
}

fn with_pass(mut o: SeedOptions, n: usize, p: &str) -> SeedOptions {
    o.passphrases
        .push((PassphraseKey::Position(n), Zeroizing::new(p.to_owned())));
    o
}

fn accept(mut o: SeedOptions, n: &[usize]) -> SeedOptions {
    o.accept_seed_language.extend(n.iter().copied());
    o
}

fn lang(mut o: SeedOptions, n: usize, l: SeedLanguage) -> SeedOptions {
    o.seed_language.insert(n, l);
    o
}

fn writer(mut o: SeedOptions) -> SeedOptions {
    o.mode = SeedMode::Writer;
    o
}

fn err(inputs: &[&str], o: &SeedOptions) -> Error {
    read_seeds(inputs, o).unwrap_err()
}

/// A BIP 93 string built with the vendored codex32 encoder.
fn bip93(threshold: usize, id: &str, data: &[u8]) -> String {
    ms_codec::codex32::Codex32String::from_seed("ms", threshold, id, ms_codec::codex32::Fe::S, data)
        .unwrap()
        .to_string()
}

// ---------------------------------------------------------------- ms1 plates

/// Spec §1a L1139: a string ms-codec's `inspect` parses as a BIP 93 `ms`
/// string and `decode` rejects by length, prefix or id is refused by name;
/// any other failure is printed as ms-codec reports it.
#[test]
fn m10a_seeds_ms1_bip93_refused() {
    // BIP-93's vectors 1 and 4 (a 16- and a 32-byte master seed): refused by
    // length (48 and 74 characters are no ms1 length).
    assert_eq!(
        read_ms1(1, BIP93_VEC1).unwrap_err(),
        Error::SeedMs1MasterSeed(1)
    );
    assert_eq!(
        read_ms1(2, BIP93_VEC4).unwrap_err(),
        Error::SeedMs1MasterSeed(2)
    );
    // Vector 3's secret share (threshold 3, index `s`) at 48 characters:
    // `decode` rejects it by length before it reads the threshold, so it is
    // a master seed by the spec's rule.
    assert_eq!(
        read_ms1(1, BIP93_VEC3).unwrap_err(),
        Error::SeedMs1MasterSeed(1)
    );
    // A 16-byte seed behind prefix 0x01: a kind that is not read, by its name.
    let mut data = vec![0x01u8];
    data.extend([0xAA; 16]);
    assert_eq!(
        read_ms1(3, &bip93(0, "entr", &data))
            .unwrap_err()
            .to_string(),
        "seed 3: ms1 kind 1 is not one this release reads (it reads 0, 2, 3)"
    );
    // Id `seed` (ReservedTagNotEmittedInV01) and an unknown id (UnknownTag)
    // at an ms1 length.
    let mut d = vec![0x00u8];
    d.extend([0x55; 16]);
    assert_eq!(
        read_ms1(1, &bip93(0, "seed", &d)).unwrap_err(),
        Error::SeedMs1MasterSeed(1)
    );
    assert_eq!(
        read_ms1(1, &bip93(0, "lnhs", &d)).unwrap_err(),
        Error::SeedMs1MasterSeed(1)
    );
    // Through `--seeds` too, by position.
    assert_eq!(
        err(&[&test_words(1, "x"), BIP93_VEC4], &opts()),
        Error::SeedMs1MasterSeed(2)
    );
    // A string that is no valid BIP 93 string: printed as ms-codec reports it.
    let mut bad = plate00(&test_entropy(2, "bad", 16));
    let last = bad.pop().unwrap();
    bad.push(if last == 'q' { 'p' } else { 'q' });
    match read_ms1(4, &bad).unwrap_err() {
        Error::SeedMs1 { n, reason } => {
            assert_eq!(n, 4);
            // A checksum failure names the next step (errata E52 R2-S6);
            // ms-codec's own text is withheld.
            assert_eq!(
                reason,
                "the ms1 plate does not verify: check it character by character against its engraving; `ms repair --ms1 -` corrects substitutions (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)"
            );
        }
        e => panic!("expected SeedMs1, got {e:?}"),
    }
}

/// Spec §1a L1141: a BIP 93 seed with id `entr`, threshold 0 and a `0x00`
/// entropy-length payload is an ms1 plate, read as entropy.
#[test]
fn m10a_seeds_ms1_bip93_ambiguous_read_as_entropy() {
    let e = test_entropy(5, "amb", 16);
    let mut data = vec![0x00u8];
    data.extend(&e);
    let s = bip93(0, "entr", &data);
    assert_eq!(s, plate00(&e));
    let p = read_ms1(1, &s).unwrap();
    assert_eq!(p.kind(), PlateKind::Entropy);
    assert_eq!(p.letter(), 5);
    // With 0x02 and a language byte: a Mnem plate.
    let mut data = vec![0x02u8, 6];
    data.extend(&e);
    let p = read_ms1(1, &bip93(0, "entr", &data)).unwrap();
    assert_eq!(p.kind(), PlateKind::Mnem(SeedLanguage::French));
}

/// Spec §1a L1045: `0x00` ‖ entropy (16 … 32 bytes) and `0x02` ‖ language ‖
/// entropy (language 0 … 9), single string, id `entr`.
#[test]
fn m10a_seeds_ms1_two_kinds_accepted() {
    for bytes in [16usize, 20, 24, 28, 32] {
        let e = test_entropy(3, &format!("k{bytes}"), bytes);
        let p = read_ms1(1, &plate00(&e)).unwrap();
        assert_eq!(p.kind(), PlateKind::Entropy);
        assert_eq!(p.word_count(), bytes * 3 / 4);
        // Either case.
        let p = read_ms1(1, &plate00(&e).to_uppercase()).unwrap();
        assert_eq!(p.kind(), PlateKind::Entropy);
        for byte in 0u8..10 {
            let p = read_ms1(1, &plate02(byte, &e)).unwrap();
            assert_eq!(p.kind(), PlateKind::Mnem(SeedLanguage::ALL[byte as usize]));
            assert_eq!(p.word_count(), bytes * 3 / 4);
        }
    }
    // The language byte maps to a language by ms-codec's name (plan D8 (a)).
    for (i, name) in ms_codec::consts::MNEM_LANGUAGE_NAMES.iter().enumerate() {
        let l = SeedLanguage::from_mnem_byte(i as u8).unwrap();
        assert_eq!(l.token(), *name);
        assert_eq!(SeedLanguage::from_token(name).unwrap(), l);
    }
    assert_eq!(SeedLanguage::from_mnem_byte(10), None);
    // Both kinds through `--seeds`.
    let e = hex(JA_ENTROPY);
    let set = read_seeds(&[&plate00(&e), &plate02(1, &e)], &accept(opts(), &[2])).unwrap();
    assert_eq!(set.seeds.len(), 2);
    assert_eq!(
        set.seeds[0].sources(),
        &[SeedSource::Ms1Entropy {
            language_given: false
        }]
    );
    assert_eq!(set.seeds[1].sources(), &[SeedSource::Ms1Mnem]);
}

/// Spec §1a L1052: a `0x00` plate derives in English unless
/// `--seed-language <n>=<lang>` names its list (by input position, ms-codec's
/// ten names); `create`/`upgrade` refuse a `0x00` plate the run shows is a
/// non-English seed (r34 M-5).
#[test]
fn m10a_seeds_0x00_seed_language() {
    let e = hex(JA_ENTROPY);
    let plate = plate00(&e);
    // English by default: Trezor english[23] with TREZOR.
    let set = read_seeds(&[&plate], &with_pass(opts(), 1, TREZOR)).unwrap();
    assert_eq!(set.seeds[0].language(), SeedLanguage::English);
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(EN_SEED).as_slice()
    );
    // `--seed-language 1=japanese` (with its consent): Trezor japanese[23].
    let o = accept(
        lang(with_pass(opts(), 1, TREZOR), 1, SeedLanguage::Japanese),
        &[1],
    );
    let set = read_seeds(&[&plate], &o).unwrap();
    assert_eq!(set.seeds[0].language(), SeedLanguage::Japanese);
    assert_eq!(set.seeds[0].master_fingerprint(), fp_of_xprv(JA_XPRV));
    assert_eq!(
        set.seeds[0].sources(),
        &[SeedSource::Ms1Entropy {
            language_given: true
        }]
    );
    // `--seed-language <n>=english` is no language change and needs no consent.
    let set = read_seeds(&[&plate], &lang(opts(), 1, SeedLanguage::English)).unwrap();
    assert_eq!(set.seeds[0].language(), SeedLanguage::English);
    // The tokens.
    assert_eq!(
        SeedLanguage::from_token("chinese-traditional").unwrap(),
        SeedLanguage::ChineseTraditional
    );
    assert_eq!(
        SeedLanguage::from_token("german").unwrap_err(),
        Error::SeedLanguageUnknown("german".into())
    );
    // A flag naming no input.
    assert_eq!(
        err(&[&plate], &lang(opts(), 3, SeedLanguage::Spanish)),
        Error::SeedFlagPosition {
            flag: "--seed-language",
            n: 3,
            count: 1
        }
    );
    // A `0x02` plate names its own language: another one is refused.
    assert_eq!(
        err(
            &[&plate02(3, &e)],
            &accept(lang(opts(), 1, SeedLanguage::French), &[1])
        ),
        Error::SeedLanguageOnMnemPlate {
            n: 1,
            language: "spanish"
        }
    );
    // Writer: the plate's entropy equals that of Spanish words given in the
    // same run, so the plate read in English is not the seed.
    assert_eq!(
        err(&[ES_WORDS, &plate], &accept(writer(opts()), &[1])),
        Error::SeedPlateNotEnglish {
            n: 2,
            token: "spanish"
        }
    );
    // `--seed-language 2=english` is no override: only a language other
    // than English is (spec §1a; the M10a fold, AB M-3).
    assert_eq!(
        err(
            &[ES_WORDS, &plate],
            &accept(lang(writer(opts()), 2, SeedLanguage::English), &[1])
        ),
        Error::SeedPlateNotEnglish {
            n: 2,
            token: "spanish"
        }
    );
    // Kept with `--seed-language 2=spanish` it is the same seed as the words.
    let set = read_seeds(
        &[ES_WORDS, &plate],
        &accept(lang(writer(opts()), 2, SeedLanguage::Spanish), &[1, 2]),
    )
    .unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2]);
    // Recovery never makes that refusal.
    assert_eq!(
        read_seeds(&[ES_WORDS, &plate], &accept(opts(), &[1]))
            .unwrap()
            .seeds
            .len(),
        2
    );
}

/// Spec §1a L1077: the recovery hint for a `0x00` plate without
/// `--seed-language` whose English fingerprint no seat has.
#[test]
fn m10a_seeds_language_hint_by_fingerprint() {
    let e = hex(JA_ENTROPY);
    let set = read_seeds(&[&plate00(&e)], &with_pass(opts(), 1, TREZOR)).unwrap();
    let ja = fp_of_xprv(JA_XPRV);
    let es = fp_of_xprv(ES_XPRV);
    assert_eq!(
        seeds::language_hints(&set, &[(0, ja)]),
        vec![
            "seed 1 matches seat 0 when read as Japanese: rerun with `--seed-language 1=japanese --accept-seed-language 1`"
                .to_owned()
        ]
    );
    assert_eq!(
        seeds::language_hints(&set, &[(0, es), (2, ja)]),
        vec![
            "seed 1 matches seat 0 when read as Spanish: rerun with `--seed-language 1=spanish --accept-seed-language 1`"
                .to_owned(),
            "seed 1 matches seat 2 when read as Japanese: rerun with `--seed-language 1=japanese --accept-seed-language 1`"
                .to_owned(),
        ]
    );
    // Its English fingerprint is a seat's: no hint.
    let en = fp_of_seed(&hex(EN_SEED));
    assert!(seeds::language_hints(&set, &[(0, en), (1, ja)]).is_empty());
    // No seat fingerprint known: no hint.
    assert!(seeds::language_hints(&set, &[]).is_empty());
    // Given `--seed-language`: no hint.
    let set = read_seeds(
        &[&plate00(&e)],
        &accept(
            lang(with_pass(opts(), 1, TREZOR), 1, SeedLanguage::Spanish),
            &[1],
        ),
    )
    .unwrap();
    assert!(seeds::language_hints(&set, &[(0, ja)]).is_empty());
    // A `0x02` plate or words: no hint.
    let set = read_seeds(&[EN_WORDS], &with_pass(opts(), 1, TREZOR)).unwrap();
    assert!(seeds::language_hints(&set, &[(0, ja)]).is_empty());
}

/// Spec §1a L1079: a `0x02` plate's seed is the sentence in its language
/// (U+0020-joined, NFKD) with the NFKD passphrase; the byte maps by name.
#[test]
fn m10a_seeds_0x02_derive_in_plate_language() {
    let e = hex(JA_ENTROPY);
    for byte in 0u8..10 {
        let l = SeedLanguage::from_mnem_byte(byte).unwrap();
        let set = read_seeds(
            &[&plate02(byte, &e)],
            &accept(with_pass(opts(), 1, "pässe"), &[1]),
        )
        .unwrap();
        let s = &set.seeds[0];
        assert_eq!(s.language(), l);
        let words = oracle_words(&e, l.bip39().word_list());
        assert_eq!(*s.words_text(), words.nfkd().collect::<String>());
        assert_eq!(s.seed_bytes(), &oracle_seed(&words, "pässe"));
        assert_eq!(s.letter(), 15);
    }
    // bip39's language by name, and the lists as BIP-39 publishes them.
    let first = [
        "abandon",
        "あいこくしん",
        "가격",
        "ábaco",
        "的",
        "的",
        "abaisser",
        "abaco",
        "abdikace",
        "abacate",
    ];
    for (l, w) in SeedLanguage::ALL.iter().zip(first) {
        assert_eq!(l.words()[0], w.nfkd().collect::<String>(), "{l:?}");
        assert_eq!(l.words(), l.bip39().word_list());
    }
    assert_eq!(SeedLanguage::Spanish.bip39(), bip39::Language::Spanish);
    assert_eq!(
        SeedLanguage::ChineseSimplified.bip39(),
        bip39::Language::SimplifiedChinese
    );
    assert_eq!(SeedLanguage::Korean.bip39(), bip39::Language::Korean);
}

/// Spec §1a L1088 (V): one Japanese and one Spanish `0x02` plate against
/// BIP-39 reference seeds (Trezor `vectors.json`, passphrase TREZOR).
#[test]
fn m10a_seeds_vec_0x02_japanese_spanish() {
    let e = hex(JA_ENTROPY);
    let ja = plate02(1, &e);
    let es = plate02(3, &e);
    let o = accept(with_pass(with_pass(opts(), 1, TREZOR), 2, TREZOR), &[1, 2]);
    let set = read_seeds(&[&ja, &es], &o).unwrap();
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(JA_SEED).as_slice()
    );
    assert_eq!(
        set.seeds[1].seed_bytes().as_slice(),
        hex(ES_SEED).as_slice()
    );
    assert_eq!(set.seeds[0].master_fingerprint(), fp_of_xprv(JA_XPRV));
    assert_eq!(set.seeds[1].master_fingerprint(), fp_of_xprv(ES_XPRV));
    assert_eq!(
        *set.seeds[0].words_text(),
        JA_WORDS.nfkd().collect::<String>()
    );
    assert_eq!(
        *set.seeds[1].words_text(),
        ES_WORDS.nfkd().collect::<String>()
    );
    let j = committed("m10a_seeds_vec_0x02_japanese_spanish");
    assert_eq!(j["passphrase"], TREZOR);
    assert_eq!(j["japanese"]["plate"], ja.as_str());
    assert_eq!(j["japanese"]["seed"], JA_SEED);
    assert_eq!(
        j["japanese"]["master_fingerprint"],
        fp_of_xprv(JA_XPRV).to_string()
    );
    assert_eq!(j["spanish"]["plate"], es.as_str());
    assert_eq!(j["spanish"]["seed"], ES_SEED);
    assert_eq!(
        j["spanish"]["master_fingerprint"],
        fp_of_xprv(ES_XPRV).to_string()
    );
    manifest_traces(
        "m10a_seeds_vec_0x02_japanese_spanish",
        "m10a_seeds_vec_0x02_japanese_spanish",
    );
}

/// Spec §1a L1091: a non-English seed needs `--accept-seed-language <n>`,
/// one per seed; for a merged seed either position covers it.
#[test]
fn m10a_seeds_non_english_needs_consent() {
    let e = hex(JA_ENTROPY);
    let spanish = SeedOptions::default();
    // A 0x02 plate.
    assert_eq!(
        err(&[&plate02(3, &e)], &spanish),
        Error::SeedLanguageConsent {
            n: 1,
            language: "Spanish"
        }
    );
    // A 0x00 plate with a non-English `--seed-language`.
    assert_eq!(
        err(&[&plate00(&e)], &lang(opts(), 1, SeedLanguage::Japanese)),
        Error::SeedLanguageConsent {
            n: 1,
            language: "Japanese"
        }
    );
    // Words in another list.
    assert_eq!(
        err(&[&test_words(0, "a"), ES_TYPED], &opts()),
        Error::SeedLanguageConsent {
            n: 2,
            language: "Spanish"
        }
    );
    // One flag per seed: consent for seed 1 does not cover seed 2.
    assert_eq!(
        err(&[&plate02(3, &e), JA_WORDS], &accept(opts(), &[1])),
        Error::SeedLanguageConsent {
            n: 2,
            language: "Japanese"
        }
    );
    assert!(read_seeds(&[&plate02(3, &e), JA_WORDS], &accept(opts(), &[1, 2])).is_ok());
    // A merged seed: the flag at either position covers it.
    for n in [1usize, 2] {
        let set = read_seeds(&[&plate02(3, &e), ES_WORDS], &accept(opts(), &[n])).unwrap();
        assert_eq!(set.seeds.len(), 1);
    }
    // English plates and words need none.
    assert!(read_seeds(&[&plate02(0, &e), EN_WORDS], &opts()).is_ok());
}

/// Spec §1a L1099: the consent warning's text, printed with the consent.
#[test]
fn m10a_seeds_non_english_consent_warning() {
    let want = "seed 2 is a Spanish BIP-39 phrase: some signers take English words only \
(Trezor, Jade and SeedSigner, and the Sparrow wallet), so check that the signer for its seat \
takes Spanish words before relying on it; Electrum imports a BIP-39 phrase in any language \
(it shows 'Unknown BIP39 wordlist' and derives the seed correctly), so it can load this seed \
on an offline machine and give its account key to a signer that takes one, or to Bitcoin Core \
for §7a's sweep; Electrum does not sign a miniscript policy; never type the English words of \
the same entropy: they are another seed, with other keys";
    assert_eq!(seeds::consent_warning(2, SeedLanguage::Spanish), want);
    let e = hex(JA_ENTROPY);
    let set = read_seeds(&[EN_WORDS, &plate02(3, &e)], &accept(opts(), &[2])).unwrap();
    assert!(set.prints.contains(&want.to_owned()), "{:?}", set.prints);
    // Chinese: the display names are BIP-85's.
    assert!(
        seeds::consent_warning(1, SeedLanguage::ChineseTraditional)
            .starts_with("seed 1 is a Chinese (Traditional) BIP-39 phrase: ")
    );
}

/// Spec §1a L1128: a `0x03` hashlock-preimage plate is refused.
#[test]
fn m10a_seeds_ms1_preimage_refused() {
    let s = ms_codec::encode(
        ms_codec::Tag::HASH,
        &ms_codec::Payload::Preimage(Zeroizing::new([7u8; 32])),
    )
    .unwrap();
    assert!(
        ms_codec::decode(&s).is_ok(),
        "ms-codec decodes a preimage without error"
    );
    assert_eq!(read_ms1(2, &s).unwrap_err(), Error::SeedMs1Preimage(2));
    assert_eq!(err(&[EN_WORDS, &s], &opts()), Error::SeedMs1Preimage(2));
}

/// Spec §1a L1130: one share of a K-of-N ms1 set is refused.
#[test]
fn m10a_seeds_ms1_share_refused() {
    let e = test_entropy(4, "share", 16);
    for k in [2u8, 3, 9] {
        let shares = ms_codec::encode_shares(
            ms_codec::Tag::ENTR,
            ms_codec::Threshold::new(k).unwrap(),
            9,
            &ms_codec::Payload::Entr(e.clone()),
        )
        .unwrap();
        assert_eq!(read_ms1(1, &shares[0]).unwrap_err(), Error::SeedMs1Share(1));
        assert_eq!(err(&[&shares[1]], &opts()), Error::SeedMs1Share(1));
        // R2 (FIX mr-ms-s-index): the printed command runs.
        assert_eq!(
            read_ms1(1, &shares[0]).unwrap_err().to_string(),
            "seed 1: this is one share of a K-of-N ms1 set: combine the shares first with `ms combine --to ms1 -` (after entering the shares, one per line, press Enter, then ctrl+d, or ctrl+z then Enter on Windows) and give the result"
        );
    }
}

/// Spec §1a (FIX mr-ms-s-index, R1): an index-`s` K-of-N ms1 string
/// (threshold 2 ... 9, either case) is refused as the secret share, naming
/// its threshold digit and a command that runs, and never quoting the string.
#[test]
fn m10a_seeds_ms1_secret_share_refused() {
    let mut data = vec![0u8];
    data.extend(test_entropy(4, "share", 16));
    for k in [2u8, 3, 9] {
        let s = bip93(k as usize, "entr", &data);
        let t = char::from(b'0' + k);
        let want = format!(
            "seed 1: this is the secret share of a K-of-N ms1 set (threshold '{t}', index 's'); it is the secret itself, not a distributed share, and `ms combine` does not take it; combine {t} of the set's distributed shares with `ms combine --to ms1 -` (after entering the shares, one per line, press Enter, then ctrl+d, or ctrl+z then Enter on Windows) and give the result"
        );
        let got = read_ms1(1, &s).unwrap_err().to_string();
        assert_eq!(got, want);
        assert!(!got.contains(&s));
        let e = Error::SeedMs1SecretShare { n: 1, threshold: t };
        assert_eq!(read_ms1(1, &s).unwrap_err(), e);
        assert_eq!(read_ms1(1, &s.to_uppercase()).unwrap_err(), e);
        assert_eq!(err(&[&s], &opts()), e);
    }
}

/// Spec §1a L1149: a passphrase per seed, for ms1 plates as for words.
#[test]
fn m10a_seeds_passphrase_per_seed() {
    let e = hex(JA_ENTROPY);
    // The plate (seed 1) with TREZOR, the words (seed 2) without: two seeds.
    let set = read_seeds(&[&plate00(&e), EN_WORDS], &with_pass(opts(), 1, TREZOR)).unwrap();
    assert_eq!(set.seeds.len(), 2);
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(EN_SEED).as_slice()
    );
    assert_eq!(set.seeds[1].seed_bytes(), &oracle_seed(EN_WORDS, ""));
    // The words with TREZOR, the plate without.
    let set = read_seeds(&[&plate00(&e), EN_WORDS], &with_pass(opts(), 2, TREZOR)).unwrap();
    assert_eq!(
        set.seeds[1].seed_bytes().as_slice(),
        hex(EN_SEED).as_slice()
    );
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(EN_WORDS, ""));
    // The passphrase is NFKD-normalised (BIP-39): NFC and NFD agree.
    let a = read_seeds(&[EN_WORDS], &with_pass(opts(), 1, "caf\u{e9}")).unwrap();
    let b = read_seeds(&[EN_WORDS], &with_pass(opts(), 1, "cafe\u{301}")).unwrap();
    assert_eq!(a.seeds[0].seed_bytes(), b.seeds[0].seed_bytes());
    assert_eq!(a.seeds[0].seed_bytes(), &oracle_seed(EN_WORDS, "café"));
    // The letter survives the passphrase.
    assert_eq!(a.seeds[0].letter(), set.seeds[0].letter());
}

// ------------------------------------------------------------------- BIP-85

/// Spec §1a L1156: a BIP-85 child is derived from the parent's master key,
/// which its passphrase changes: a wrong passphrase gives another child.
#[test]
fn m10a_bip85_child_depends_on_parent_passphrase() {
    let parent = Seed0::new("");
    let child = parent.0.bip85_child(ChildLength::Words24, 0).unwrap();
    // Python oracle: child 24/0 of `A13`.
    let want = hex("a4c3106a2742584487a25af04a49771a45d4adaa0398fdba405bf42c7cf9d5b1");
    assert_eq!(
        *child.words_text(),
        oracle_words(&want, bip39::Language::English.word_list())
    );
    assert_eq!(child.letter(), 10);
    assert_eq!(child.language(), SeedLanguage::English);
    assert_eq!(child.child_of(), Some((0, ChildLength::Words24, 0)));
    assert_eq!(
        child.seed_bytes(),
        &oracle_seed(
            &oracle_words(&want, bip39::Language::English.word_list()),
            ""
        )
    );
    // With passphrase "p": another child, another letter (G).
    let other = Seed0::new("p")
        .0
        .bip85_child(ChildLength::Words24, 0)
        .unwrap();
    let want_p = hex("68fd6045269dd2b351ce0eeb1562f293070fd9ae8dae6a8c3c0ac77f49ec531c");
    assert_eq!(
        *other.words_text(),
        oracle_words(&want_p, bip39::Language::English.word_list())
    );
    assert_eq!(other.letter(), 6);
    assert!(!other.same_seed(&child));
    // 12 words: the first 16 bytes of the 12-word path's entropy.
    let c12 = parent.0.bip85_child(ChildLength::Words12, 0).unwrap();
    assert_eq!(c12.word_count(), 12);
    assert_eq!(
        *c12.words_text(),
        oracle_words(
            &hex("11863323503d4b4b89e189409469c99c"),
            bip39::Language::English.word_list()
        )
    );
}

struct Seed0(seeds::Seed);

impl Seed0 {
    fn new(pass: &str) -> Seed0 {
        Seed0(
            seeds::Seed::from_entropy(SeedLanguage::English, &test_entropy(0, A_C0K, 32), pass)
                .unwrap(),
        )
    }
}

/// Twelve words English and French share exactly, one sentence, whose
/// readings give letters K (English) and L (French): word 1 `phrase` is
/// English index 1310, French 1476 (Python oracle over the vendored lists).
const EN_FR_K_L: &str =
    "phrase minute stable question rival cycle dragon mobile palace nature voyage simple";
/// Its entropies: English, French.
const EN_FR_K_L_EN: &str = "a3d1ab4f57cbaa6d9084739f326fd864";
const EN_FR_K_L_FR: &str = "b8939b88e2cd0e7b52b4ebb0745bfbee";
/// Twelve shared words, one sentence, letter D in both lists.
const EN_FR_SAME_LETTER: &str =
    "correct valve ozone animal essence source relief wagon impact panda dragon amateur";
/// Its entropies: English, French.
const EN_FR_D_EN: &str = "309e227a0484d5a02d57b271d3ed0803";
const EN_FR_D_FR: &str = "387ecac086e5abc272d7f97f36212b05";

/// Spec §1a L1181: BIP-85 BIP-39 children at `m/83696968'/39'/0'/{12,24}'/{i}'`
/// (English), against BIP-85's own vectors; indexes 0 … 15 are the hot
/// seat's.
#[test]
fn m10a_bip85_path_convention() {
    assert_eq!(
        bip85::bip39_path(24, 3).unwrap(),
        DerivationPath::from_str("m/83696968'/39'/0'/24'/3'").unwrap()
    );
    assert_eq!(
        bip85::bip39_path(12, 0).unwrap(),
        DerivationPath::from_str("m/83696968'/39'/0'/12'/0'").unwrap()
    );
    assert!(matches!(
        bip85::bip39_path(24, 1 << 31),
        Err(Error::Bip85(_))
    ));
    assert_eq!(bip85::HOT_RESERVED, 16);
    assert_eq!(bip85::HMAC_KEY, b"bip-entropy-from-k");
    let master = Xpriv::from_str(BIP85_XPRV).unwrap();
    // BIP-85 test case 1 (m/83696968'/0'/0').
    let d = bip85::derive_entropy(
        &master,
        &DerivationPath::from_str("m/83696968'/0'/0'").unwrap(),
    )
    .unwrap();
    assert_eq!(
        to_hex(&*d),
        "efecfbccffea313214232d29e71563d941229afb4338c21f9517c41aaa0d16f00b83d2a09ef747e7a64e8e2bd5a14869e693da66ce94ac2da570ab7ee48618f7"
    );
    assert_eq!(
        &*d,
        &oracle_bip85_hmac(
            hex("cca20ccb0e9a90feb0912870c3323b24874b0ca3d8018c4b96d0b97c0e82ded0")
                .as_slice()
                .try_into()
                .unwrap()
        )
    );
    // The BIP39 application: 12, 18 and 24 English words at index 0.
    for (words, want) in [
        (12, "6250b68daf746d12a24d58b4787a714b"),
        (18, "938033ed8b12698449d4bbca3c853c66b293ea1b1ce9d9dc"),
        (
            24,
            "ae131e2312cdc61331542efe0d1077bac5ea803adf24b313a4f0e48e9c51f37f",
        ),
    ] {
        assert_eq!(
            to_hex(&bip85::bip39_entropy(&master, words, 0).unwrap()),
            want
        );
    }
    // BIP-85's 24-word vector is BIP 85's `puppy` (letter K).
    let e = bip85::bip39_entropy(&master, 24, 0).unwrap();
    assert!(
        oracle_words(&e, bip39::Language::English.word_list()).starts_with("puppy ocean match")
    );
    assert_eq!(seeds::letter_of(&e), 10);
    // A child is English with no passphrase of its own, whatever its parent's
    // language.
    let es = seeds::Seed::from_entropy(SeedLanguage::Spanish, &hex(JA_ENTROPY), TREZOR).unwrap();
    let child = es.bip85_child(ChildLength::Words24, 1).unwrap();
    assert_eq!(child.language(), SeedLanguage::English);
    let master_es = Xpriv::new_master(bitcoin::NetworkKind::Main, &hex(ES_SEED)).unwrap();
    let want = bip85::bip39_entropy(&master_es, 24, 1).unwrap();
    assert_eq!(
        *child.words_text(),
        oracle_words(&want, bip39::Language::English.word_list())
    );
}

/// Spec §1a L1192: a non-hot child takes the first index from 16 whose
/// letter is free (not the parent's letter, no seat, no lettered entry).
#[test]
fn m10a_bip85_child_ge16_letter_free() {
    // Python oracle: `A13`'s 24-word children 16 … 21 have letters
    // O, K, B, B, K, G (14, 10, 1, 1, 10, 6); its 12-word children 16, 17
    // have K, N (10, 13).
    let parent = Seed0::new("").0;
    let (i, c) = bip85::first_free_from_16(&parent, ChildLength::Words24, &letters(&[])).unwrap();
    assert_eq!((i, c.letter()), (16, 14));
    assert_eq!(c.child_of(), Some((0, ChildLength::Words24, 16)));
    let (i, c) = bip85::first_free_from_16(&parent, ChildLength::Words24, &letters(&[14])).unwrap();
    assert_eq!((i, c.letter()), (17, 10));
    let (i, c) =
        bip85::first_free_from_16(&parent, ChildLength::Words24, &letters(&[14, 10])).unwrap();
    assert_eq!((i, c.letter()), (18, 1));
    let (i, c) =
        bip85::first_free_from_16(&parent, ChildLength::Words24, &letters(&[14, 10, 1])).unwrap();
    assert_eq!((i, c.letter()), (21, 6));
    let (i, c) = bip85::first_free_from_16(&parent, ChildLength::Words12, &letters(&[10])).unwrap();
    assert_eq!((i, c.letter()), (17, 13));
    // The parent's own letter (A) is always taken: a set with every letter
    // but A free still skips a child of letter A. 12-word child 20 has A;
    // with 16 … 19 taken by letters K, N, M, F the search reaches 20 and
    // passes it (21 is N again, 22 is H).
    let (i, _) =
        bip85::first_free_from_16(&parent, ChildLength::Words12, &letters(&[10, 13, 12, 5]))
            .unwrap();
    assert_eq!(i, 22);
}

// -------------------------------------------------------------- seed letter

/// Spec §5c L2792: the letter is the top 4 bits of the entropy, word 1's
/// block of 128 in the English list, not its initial.
#[test]
fn m10a_letter_top4_bits() {
    let en = bip39::Language::English.word_list();
    for i in 0..2048u16 {
        let mut e = test_entropy(0, "top", 16);
        e[0] = (i >> 3) as u8;
        e[1] = (e[1] & 0x1f) | ((i as u8 & 7) << 5);
        assert_eq!(seeds::letter_of(&e), (i / 128) as u8);
        assert_eq!(
            oracle_words(&e, en).split(' ').next().unwrap(),
            en[i as usize]
        );
    }
    // One seed per letter: its word 1 lies in its block.
    for l in 0u8..16 {
        let s = seeds::Seed::from_entropy(SeedLanguage::English, &test_entropy(l, "t", 32), "")
            .unwrap();
        assert_eq!(s.letter(), l);
        let idx = en.iter().position(|w| *w == s.word1()).unwrap();
        assert_eq!(idx / 128, l as usize);
        assert_eq!(
            s.block_words(),
            en[l as usize * 128..l as usize * 128 + 128].to_vec()
        );
    }
    // `dog` is E though it starts with d.
    assert_eq!(seeds::word1_letter(0, "dog").unwrap(), 4);
}

const TABLE: [(&str, &str); 16] = [
    ("abandon", "avocado"),
    ("avoid", "cable"),
    ("cactus", "copper"),
    ("copy", "divide"),
    ("divorce", "exit"),
    ("exotic", "garment"),
    ("gas", "husband"),
    ("hybrid", "lend"),
    ("length", "morning"),
    ("mosquito", "paper"),
    ("parade", "quiz"),
    ("quote", "say"),
    ("scale", "soup"),
    ("source", "that"),
    ("theme", "useful"),
    ("useless", "zoo"),
];

/// Spec §5c L2803 (V): the block table's first and last words, and the
/// examples dog E, hello G, moon I, satoshi L, puppy K.
#[test]
fn m10a_letter_vec_block_table() {
    for (l, (first, last)) in TABLE.iter().enumerate() {
        assert_eq!(seeds::block_bounds(l as u8), (*first, *last));
    }
    let table = seeds::block_table();
    assert_eq!(table.len(), 16);
    assert_eq!(table[0], "A: abandon … avocado");
    assert_eq!(table[15], "P: useless … zoo");
    for (w, l) in [
        ("dog", 'E'),
        ("hello", 'G'),
        ("moon", 'I'),
        ("satoshi", 'L'),
        ("puppy", 'K'),
    ] {
        assert_eq!(seeds::word1_letter(0, w).unwrap(), l as u8 - b'A', "{w}");
    }
    let j = committed("m10a_letter_vec_block_table");
    for (l, (first, last)) in TABLE.iter().enumerate() {
        let row = &j["table"][l];
        assert_eq!(row["letter"], ((b'A' + l as u8) as char).to_string());
        assert_eq!(row["first"], *first);
        assert_eq!(row["last"], *last);
    }
    for (w, l) in [
        ("dog", "E"),
        ("hello", "G"),
        ("moon", "I"),
        ("satoshi", "L"),
        ("puppy", "K"),
    ] {
        assert_eq!(j["examples"][w], l);
    }
    manifest_traces("m10a_letter_vec_block_table", "m10a_letter_vec_block_table");
}

/// Spec §5c L2807: the letter is the entropy's top 4 bits in any language;
/// the block is word 1's index range in the seed's own list.
#[test]
fn m10a_letter_any_language_index_block() {
    let e = hex(JA_ENTROPY);
    for l in SeedLanguage::ALL {
        let s = seeds::Seed::from_entropy(l, &e, "").unwrap();
        assert_eq!(s.letter(), 15, "{l:?}");
        assert_eq!(s.block_words(), l.words()[1920..2048].to_vec());
        assert_eq!(
            s.word1(),
            l.words()[e[0] as usize * 8 + (e[1] >> 5) as usize]
        );
    }
    let es = seeds::Seed::from_entropy(SeedLanguage::Spanish, &e, "").unwrap();
    let lines = seeds::letter_lines(&es);
    assert_eq!(
        lines[0],
        format!(
            "letter P: word 1 {}, indexes 1920–2047 of the Spanish list",
            "vampiro"
        )
    );
    assert_eq!(
        lines[1],
        SeedLanguage::Spanish.words()[1920..2048].join(" ")
    );
    assert_eq!(lines.len(), 2);
    // English: word 1 and the block's first and last words.
    let moon =
        seeds::Seed::from_entropy(SeedLanguage::English, &test_entropy(8, "moon", 32), "").unwrap();
    let w1 = moon.word1();
    assert_eq!(
        seeds::letter_lines(&moon),
        vec![format!(
            "letter I: word 1 `{w1}`, block `length` … `morning`"
        )]
    );
}

// ------------------------------------------------------------- typed words

/// Spec §5c L2825: typed words are NFKD; Latin lists match accent-stripped
/// or by 4-letter prefix, CJK lists exactly; one list; canonical sentence.
#[test]
fn m10a_words_language_match() {
    let es = SeedLanguage::Spanish.words();
    let celula = es
        .iter()
        .position(|w| w.nfc().collect::<String>() == "célula")
        .unwrap() as u16;
    assert_eq!(
        seeds::match_word(SeedLanguage::Spanish, "célula"),
        Some(celula)
    );
    assert_eq!(
        seeds::match_word(SeedLanguage::Spanish, "celula"),
        Some(celula)
    );
    assert_eq!(
        seeds::match_word(SeedLanguage::Spanish, "CELULA"),
        Some(celula)
    );
    assert_eq!(
        seeds::match_word(SeedLanguage::Spanish, "celu"),
        Some(celula)
    );
    assert_eq!(seeds::match_word(SeedLanguage::Spanish, "cel"), None);
    assert_eq!(seeds::match_word(SeedLanguage::English, "aban"), Some(0));
    assert_eq!(seeds::match_word(SeedLanguage::English, "zoo"), Some(2047));
    assert_eq!(seeds::match_word(SeedLanguage::English, "abandonx"), None);
    // Japanese: exact only. NFC input matches the NFKD list word; stripping
    // the dakuten does not.
    assert_eq!(seeds::match_word(SeedLanguage::Japanese, "あいだ"), Some(2));
    assert_eq!(seeds::match_word(SeedLanguage::Japanese, "あいた"), None);
    assert_eq!(
        seeds::match_word(SeedLanguage::ChineseSimplified, "的"),
        Some(0)
    );
    // The one valid list.
    assert_eq!(seeds::valid_lists(ES_TYPED), vec![SeedLanguage::Spanish]);
    assert_eq!(seeds::valid_lists(EN_WORDS), vec![SeedLanguage::English]);
    assert_eq!(seeds::valid_lists(JA_WORDS), vec![SeedLanguage::Japanese]);
    assert_eq!(
        seeds::valid_lists(ZH_WORDS),
        vec![
            SeedLanguage::ChineseSimplified,
            SeedLanguage::ChineseTraditional
        ]
    );
    // The sentence is rebuilt from the canonical words.
    let set = read_seeds(&[ES_TYPED], &accept(with_pass(opts(), 1, TREZOR), &[1])).unwrap();
    assert_eq!(
        *set.seeds[0].words_text(),
        ES_WORDS.nfkd().collect::<String>()
    );
    assert_eq!(set.seeds[0].sources(), &[SeedSource::Words]);
    // Japanese typed with U+3000.
    let set = read_seeds(&[JA_WORDS], &accept(with_pass(opts(), 1, TREZOR), &[1])).unwrap();
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(JA_SEED).as_slice()
    );
    // `--seed-language` picks the list; words not in it are refused.
    assert_eq!(
        err(&[EN_WORDS], &lang(opts(), 1, SeedLanguage::French)),
        Error::SeedWordsNotInLanguage {
            n: 1,
            language: "French",
            token: "french"
        }
    );
}

/// Spec §5c L2839: "seed <n> read as <language>: <words>".
#[test]
fn m10a_words_print_read_as() {
    let set = read_seeds(&[&plate00(&hex(JA_ENTROPY)), EN_WORDS], &opts()).unwrap();
    assert!(
        set.prints
            .contains(&"seed 2 read as English: as given".to_owned()),
        "{:?}",
        set.prints
    );
    // A plate prints no words.
    assert!(!set.prints.iter().any(|p| p.starts_with("seed 1 read as")));
    let typed = "vamp celu dos simi bono sond venc haz rema pape cast codo nive alar rapa ofen grip saga otro taba esfu roji jine traj";
    let set = read_seeds(&[typed], &accept(opts(), &[1])).unwrap();
    assert!(set.prints.contains(&format!(
        "seed 1 read as Spanish: {}",
        ES_WORDS.nfkd().collect::<String>()
    )));
}

/// Spec §5c L2840: words no list validates are refused.
#[test]
fn m10a_words_invalid_refused() {
    let bad_checksum = ["abandon"; 12].join(" ");
    // Each refusal says why, naming no word (errata E51 "fix-list Minors
    // and Nits").
    let why = |n: usize, w: &str| Error::SeedWordsInvalid(n, w.to_owned());
    assert_eq!(
        err(&[&bad_checksum], &opts()),
        why(
            1,
            "every word is in the English list, but the checksum fails: a word is wrong (another list word) or two words are swapped"
        )
    );
    assert_eq!(
        err(&[EN_WORDS, "xyzzy plugh frotz"], &opts()),
        why(2, "3 words, and a BIP-39 phrase has 12, 15, 18, 21 or 24")
    );
    // 13 valid words: no BIP-39 length.
    let thirteen = format!("{EN12_WORDS} abandon");
    assert_eq!(
        err(&[&thirteen], &opts()),
        why(1, "13 words, and a BIP-39 phrase has 12, 15, 18, 21 or 24")
    );
    assert_eq!(err(&[""], &opts()), Error::SeedEmpty(1));
}

/// Spec §5c L2845: words valid in several lists with one canonical sentence
/// are accepted, with "valid in <lists>, one sentence: the seed is the same".
#[test]
fn m10a_words_multi_list_one_sentence() {
    // Trezor's Chinese vector, passphrase TREZOR.
    let set = read_seeds(&[ZH_WORDS], &accept(with_pass(opts(), 1, TREZOR), &[1])).unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(ZH_SEED).as_slice()
    );
    let want = "seed 1: valid in Chinese (Simplified), Chinese (Traditional), one sentence: the seed is the same";
    assert_eq!(
        seeds::one_sentence_print(
            1,
            &[
                SeedLanguage::ChineseSimplified,
                SeedLanguage::ChineseTraditional
            ]
        ),
        want
    );
    assert!(set.prints.contains(&want.to_owned()), "{:?}", set.prints);
    // English and French share these twelve words exactly: one sentence,
    // and both readings give letter D (word 1 `correct` is in block D of
    // both lists; the M10a fold, AB M-2, refuses readings whose letters
    // differ).
    let shared = EN_FR_SAME_LETTER;
    assert_eq!(
        seeds::valid_lists(shared),
        vec![SeedLanguage::English, SeedLanguage::French]
    );
    let set = read_seeds(&[shared], &opts()).unwrap();
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(shared, ""));
    assert!(set.prints.contains(
        &"seed 1: valid in English, French, one sentence: the seed is the same".to_owned()
    ));
    // The first list (ms-codec order) is the seed's language: no consent.
    assert_eq!(set.seeds[0].language(), SeedLanguage::English);
}

/// Spec §5c L2847: words valid in several lists with different sentences are
/// refused without `--seed-language`.
#[test]
fn m10a_words_multi_list_ambiguous_refused() {
    // Typed without accents: English `veteran`/`sphere`, French
    // `vétéran`/`sphère`; both checksums hold.
    let typed =
        "veteran crucial exact danger mobile junior sphere talent humble fatal spatial sentence";
    assert_eq!(
        seeds::valid_lists(typed),
        vec![SeedLanguage::English, SeedLanguage::French]
    );
    assert_eq!(
        err(&[typed], &opts()),
        Error::SeedWordsAmbiguous {
            n: 1,
            lists: "English, French".into()
        }
    );
    let set = read_seeds(&[typed], &lang(opts(), 1, SeedLanguage::English)).unwrap();
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(typed, ""));
    let fr =
        "vétéran crucial exact danger mobile junior sphère talent humble fatal spatial sentence";
    let set = read_seeds(
        &[typed],
        &accept(lang(opts(), 1, SeedLanguage::French), &[1]),
    )
    .unwrap();
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(fr, ""));
    assert_eq!(set.seeds[0].language(), SeedLanguage::French);
}

/// Spec §5c L2849 (V): the Spanish vector's words, accent-less and cut to 4
/// letters, derive the plate's seed and print the canonical words.
#[test]
fn m10a_words_vec_spanish_accentless_prefix() {
    let o = accept(with_pass(with_pass(opts(), 1, TREZOR), 2, TREZOR), &[1, 2]);
    let set = read_seeds(&[ES_TYPED, &plate02(3, &hex(JA_ENTROPY))], &o).unwrap();
    assert_eq!(set.seeds.len(), 1, "the words and the plate merge");
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(ES_SEED).as_slice()
    );
    assert!(set.prints.contains(&format!(
        "seed 1 read as Spanish: {}",
        ES_WORDS.nfkd().collect::<String>()
    )));
    let j = committed("m10a_words_vec_spanish_accentless_prefix");
    assert_eq!(j["typed"], ES_TYPED);
    assert_eq!(j["canonical"], ES_WORDS.nfkd().collect::<String>());
    assert_eq!(j["passphrase"], TREZOR);
    assert_eq!(j["seed"], ES_SEED);
    assert_eq!(j["plate"], plate02(3, &hex(JA_ENTROPY)).as_str());
    manifest_traces(
        "m10a_words_vec_spanish_accentless_prefix",
        "m10a_words_vec_spanish_accentless_prefix",
    );
}

/// Spec §5c L2879: an ms1 plate's letter is its entropy's top 4 bits,
/// `0x00` and `0x02` alike.
#[test]
fn m10a_letter_from_ms1_entropy() {
    for l in 0u8..16 {
        let e = test_entropy(l, "ms1", 32);
        assert_eq!(read_ms1(1, &plate00(&e)).unwrap().letter(), l);
        assert_eq!(read_ms1(1, &plate02(4, &e)).unwrap().letter(), l);
    }
    // The id is `entr` for every seed plate: the letter is not in it.
    let e = test_entropy(9, "id", 16);
    let r = ms_codec::inspect(&plate00(&e)).unwrap();
    assert_eq!(r.tag, ms_codec::Tag::ENTR);
    assert_eq!(
        read_seeds(&[&plate00(&e)], &opts()).unwrap().seeds[0].letter(),
        9
    );
}

// ---------------------------------------------------------- 12-word seeds

/// Spec §5c L2896: `create`/`upgrade` refuse a 12-word seed without
/// `--accept-12-word <n>` (per position; either position of a merged seed).
#[test]
fn m10a_seeds_12word_refused() {
    let w = writer(opts());
    assert_eq!(err(&[EN12_WORDS], &w), Error::Seed12Word(1));
    let e24 = test_words(1, "24");
    assert_eq!(err(&[&e24, EN12_WORDS], &w), Error::Seed12Word(2));
    let mut o = writer(opts());
    o.accept_12_word.insert(1);
    // Accepting one seed never accepts another.
    let e12b = oracle_words(
        &test_entropy(2, "12b", 16),
        bip39::Language::English.word_list(),
    );
    assert_eq!(err(&[EN12_WORDS, &e12b], &o), Error::Seed12Word(2));
    let set = read_seeds(&[EN12_WORDS], &with_pass(o.clone(), 1, TREZOR)).unwrap();
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(EN12_SEED).as_slice()
    );
    let print = "seed 1: only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead";
    assert_eq!(seeds::twelve_word_print(1), print);
    assert!(set.prints.contains(&print.to_owned()));
    // A merged seed: the flag on either position accepts it.
    let plate = plate00(&[0u8; 16]);
    let mut o = writer(opts());
    o.accept_12_word.insert(2);
    let set = read_seeds(&[EN12_WORDS, &plate], &o).unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2]);
    // 15, 18, 21 and 24 words need no flag.
    for bytes in [20usize, 24, 28, 32] {
        let w = oracle_words(
            &test_entropy(3, "len", bytes),
            bip39::Language::English.word_list(),
        );
        assert!(read_seeds(&[&w], &writer(opts())).is_ok());
    }
}

/// Spec §5c L2902: a derived 12-word hot child needs no flag.
#[test]
fn m10a_seeds_12word_hot_child_exempt() {
    let parent = Seed0::new("").0;
    let child = parent.bip85_child(ChildLength::Words12, 0).unwrap();
    assert_eq!(child.word_count(), 12);
    assert_eq!(seeds::writer_length(&child, &BTreeSet::new()), Ok(None));
    // A given 12-word seed does need it.
    let set = read_seeds(&[EN12_WORDS], &opts()).unwrap();
    assert_eq!(
        seeds::writer_length(&set.seeds[0], &BTreeSet::new()),
        Err(Error::Seed12Word(1))
    );
    assert_eq!(
        seeds::writer_length(&set.seeds[0], &[1].into_iter().collect()),
        Ok(Some(seeds::twelve_word_print(1)))
    );
}

/// Spec §5c L2903: recovery never refuses a seed for its length.
#[test]
fn m10a_seeds_recovery_any_length() {
    assert_eq!(SeedMode::default(), SeedMode::Recovery);
    let set = read_seeds(&[EN12_WORDS, &plate00(&[0x11u8; 16])], &opts()).unwrap();
    assert_eq!(set.seeds.len(), 2);
    assert!(set.prints.iter().all(|p| !p.contains("117 random bits")));
}

// ------------------------------------------------------------------ --word1

/// Spec §5c L2975: `--word1` computes the letter; disagreeing with
/// `--seat-map` is refused naming both.
#[test]
fn m10a_word1_vs_seatmap_refused() {
    assert_eq!(seeds::check_word1(1, "moon", Some(8), None), Ok(8));
    assert_eq!(seeds::check_word1(1, "moon", None, None), Ok(8));
    assert_eq!(
        seeds::check_word1(1, "moon", Some(9), None),
        Err(Error::Word1Disagrees {
            stored: None,
            at: None,
            j: 1,
            word1: 'I',
            other: "`--seat-map`".into(),
            letter: 'J'
        })
    );
    assert_eq!(
        Error::Word1Disagrees {
            stored: None,
            at: None,
            j: 1,
            word1: 'I',
            other: "`--seat-map`".into(),
            letter: 'J'
        }
        .to_string(),
        // Spec §4's tie refusal (spec fold "Seat advice simplified"): the
        // seat, both letters and the seat-key pointer.
        format!(
            "seat 1: `--word1 @1` gives letter I, but `--seat-map` gives letter J; {}",
            POINTER
        )
    );
}

/// Spec §5c L2980: a `--word1` word outside the English list is refused,
/// naming the nearest words.
#[test]
fn m10a_word1_not_in_list_refused() {
    match seeds::word1_letter(2, "mooon") {
        Err(Error::Word1NotInList { j, nearest }) => {
            assert_eq!(j, 2);
            assert!(nearest.split(", ").any(|w| w == "moon"), "{nearest}");
            assert!(nearest.split(", ").count() <= 3);
        }
        r => panic!("{r:?}"),
    }
    // Case and surrounding space are forgiven; a word of another list is not
    // English.
    assert_eq!(seeds::word1_letter(0, " Moon "), Ok(8));
    assert!(matches!(
        seeds::word1_letter(0, "vampiro"),
        Err(Error::Word1NotInList { .. })
    ));
}

/// Spec §5c L2982: a `--word1` for a seat a given seed fills is checked
/// against that seed's word 1.
#[test]
fn m10a_word1_vs_seed_refused() {
    assert_eq!(seeds::check_word1(0, "moon", None, Some((2, 8))), Ok(8));
    assert_eq!(
        seeds::check_word1(0, "moon", None, Some((2, 3))),
        Err(Error::Word1Disagrees {
            stored: None,
            at: None,
            j: 0,
            word1: 'I',
            other: "seed 2".into(),
            letter: 'D'
        })
    );
}

// ------------------------------------------------ passphrases and the merge

/// Spec §5c L3334: `--passphrase <n>=`; `<letter>=` only when exactly one
/// given seed has the letter.
#[test]
fn m10a_seat_passphrase_by_position() {
    let a1 = test_words(0, "p1");
    let a2 = test_words(0, "p2");
    let b = test_words(1, "p3");
    let mut o = opts();
    o.passphrases
        .push((PassphraseKey::Letter(1), Zeroizing::new("x".into())));
    let set = read_seeds(&[&a1, &b], &o).unwrap();
    assert_eq!(set.seeds[1].seed_bytes(), &oracle_seed(&b, "x"));
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(&a1, ""));
    let mut o = opts();
    o.passphrases
        .push((PassphraseKey::Letter(0), Zeroizing::new("x".into())));
    assert_eq!(
        err(&[&a1, &a2, &b], &o),
        Error::PassphraseLetter {
            letter: 'A',
            count: 2
        }
    );
    let mut o = opts();
    o.passphrases
        .push((PassphraseKey::Letter(5), Zeroizing::new("x".into())));
    assert_eq!(
        err(&[&a1, &b], &o),
        Error::PassphraseLetter {
            letter: 'F',
            count: 0
        }
    );
    // By position, even among seeds of one letter.
    let set = read_seeds(&[&a1, &a2], &with_pass(opts(), 2, "y")).unwrap();
    assert_eq!(set.seeds[1].seed_bytes(), &oracle_seed(&a2, "y"));
    assert_eq!(
        err(&[&a1], &with_pass(opts(), 2, "y")),
        Error::SeedFlagPosition {
            flag: "--passphrase",
            n: 2,
            count: 1
        }
    );
    let mut o = with_pass(opts(), 2, "y");
    o.passphrases
        .push((PassphraseKey::Letter(1), Zeroizing::new("z".into())));
    assert_eq!(err(&[&a1, &b], &o), Error::PassphraseTwice(2));
}

/// Spec §5c L3338: seeds whose derived 64-byte BIP-39 seeds are equal merge
/// before the letter test; not on entropy.
#[test]
fn m10a_seat_merge_identical_seeds() {
    let e = hex(JA_ENTROPY);
    let set = read_seeds(&[EN_WORDS, &plate00(&e), &plate02(0, &e)], &opts()).unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2, 3]);
    assert_eq!(
        set.seeds[0].sources(),
        &[
            SeedSource::Words,
            SeedSource::Ms1Entropy {
                language_given: false
            },
            SeedSource::Ms1Mnem
        ]
    );
    assert_eq!(set.at_position(3).unwrap().positions(), &[1, 2, 3]);
    // Same entropy, different passphrase: two seeds of one letter.
    let set = read_seeds(&[EN_WORDS, &plate00(&e)], &with_pass(opts(), 2, TREZOR)).unwrap();
    assert_eq!(set.seeds.len(), 2);
    assert_eq!(set.with_letter(15).len(), 2);
    // Same passphrase given to both: one seed.
    let set = read_seeds(
        &[EN_WORDS, &plate00(&e)],
        &with_pass(with_pass(opts(), 1, TREZOR), 2, TREZOR),
    )
    .unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert!(
        set.seeds[0]
            .same_seed(&seeds::Seed::from_entropy(SeedLanguage::English, &e, TREZOR).unwrap())
    );
}

/// Spec §5c L3344: the same entropy in two languages is two seeds of one
/// letter, unless both spell one sentence.
#[test]
fn m10a_seat_same_entropy_two_languages() {
    let e = hex(JA_ENTROPY);
    let set = read_seeds(
        &[&plate02(1, &e), &plate02(3, &e)],
        &accept(opts(), &[1, 2]),
    )
    .unwrap();
    assert_eq!(set.seeds.len(), 2);
    assert_eq!(set.with_letter(15).len(), 2);
    assert!(!set.seeds[0].same_seed(&set.seeds[1]));
    // Simplified and traditional Chinese of all-zero entropy: one sentence.
    let z = [0u8; 16];
    let set = read_seeds(
        &[&plate02(4, &z), &plate02(5, &z), ZH_WORDS],
        &accept(
            with_pass(
                with_pass(with_pass(opts(), 1, TREZOR), 2, TREZOR),
                3,
                TREZOR,
            ),
            &[1],
        ),
    )
    .unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2, 3]);
    assert_eq!(
        set.seeds[0].seed_bytes().as_slice(),
        hex(ZH_SEED).as_slice()
    );
    // The same entropy in English: another seed.
    let set = read_seeds(&[&plate02(4, &z), EN12_WORDS], &accept(opts(), &[1])).unwrap();
    assert_eq!(set.seeds.len(), 2);
}

/// Spec §5c L3514: more than 16 seeds after merging are refused.
#[test]
fn m10a_seat_gt16_seeds_refused() {
    assert_eq!(MAX_SEEDS, 16);
    let words: Vec<String> = (0..17)
        .map(|i| test_words(i % 16, &format!("n{i}")))
        .collect();
    let inputs: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(err(&inputs, &opts()), Error::SeedCount(17));
    assert!(read_seeds(&inputs[..16], &opts()).is_ok());
    // 17 inputs that merge to 16 seeds are fine.
    let mut dup = inputs[..16].to_vec();
    dup.push(inputs[0]);
    assert_eq!(read_seeds(&dup, &opts()).unwrap().seeds.len(), 16);
}

// ------------------------------------------------------------------ secrets

/// Plan M10a item 7: no `Debug` output, print or error text carries a seed
/// word, entropy hex or a passphrase.
#[test]
fn m10a_secrets_never_printed() {
    let secret_pass = "hunter2-correct-horse";
    let e = test_entropy(6, "secret", 32);
    let words = oracle_words(&e, bip39::Language::English.word_list());
    let plate = plate00(&e);
    let es = oracle_words(&e, bip39::Language::Spanish.word_list());
    let es_plate = plate02(3, &e);
    let mut outputs: Vec<String> = Vec::new();
    let o = accept(
        with_pass(with_pass(opts(), 1, secret_pass), 2, secret_pass),
        &[3],
    );
    let set = read_seeds(&[&words, &plate, &es_plate], &o).unwrap();
    outputs.push(format!("{set:?}"));
    outputs.push(format!("{o:?}"));
    for s in &set.seeds {
        outputs.push(format!("{s:?}"));
        outputs.push(format!(
            "{:?}",
            s.bip85_child(ChildLength::Words24, 0).unwrap()
        ));
    }
    outputs.push(format!("{:?}", read_ms1(1, &plate).unwrap()));
    // Every refusal these inputs can produce.
    let mut refusals = vec![
        err(&[&words, &es], &opts()),
        err(&[&es_plate], &o),
        err(
            &[&words, &plate],
            &writer(lang(opts(), 2, SeedLanguage::French)),
        ),
        err(&[&words], &with_pass(opts(), 3, secret_pass)),
        err(&[&es], &lang(opts(), 1, SeedLanguage::Czech)),
        err(&[&format!("{words} zoo")], &opts()),
    ];
    let mut o12 = writer(opts());
    o12.passphrases
        .push((PassphraseKey::Letter(6), Zeroizing::new(secret_pass.into())));
    // Two seeds of letter G (the plate and the words of one seed count once
    // since the M10a fold, AB M-4).
    refusals.push(err(&[&words, &test_words(6, "g2")], &o12));
    // The M10a fold (AB M-6): a corrupted plate (ms-codec's text), and the
    // refusal kinds that can carry input text.
    let mut bad = plate.clone().into_bytes();
    bad[20] = if bad[20] == b'q' { b'p' } else { b'q' };
    let bad = String::from_utf8(bad).unwrap();
    let corrupted = err(&[&bad], &opts());
    assert!(matches!(corrupted, Error::SeedMs1 { .. }), "{corrupted:?}");
    refusals.push(corrupted);
    refusals.push(err(&[&es_plate], &lang(opts(), 1, SeedLanguage::French)));
    refusals.push(err(&[mr_codec::corpus_m10a::EN_FR_AMBIGUOUS], &opts()));
    refusals.push(err(&[EN_FR_K_L], &opts()));
    refusals.push(seeds::check_word1(0, "qwxyz", None, None).unwrap_err());
    refusals.push(seeds::check_word1(0, "zoo", Some(0), None).unwrap_err());
    let o6 = with_pass(opts(), 1, secret_pass);
    let set6 = read_seeds(&[&words], &o6).unwrap();
    refusals.push(mr_codec::hot::hot_child_parent(&set6, 0, ChildLength::Words24).unwrap_err());
    let child_words = set6.seeds[0]
        .bip85_child(ChildLength::Words12, 3)
        .unwrap()
        .words_text();
    let pair = read_seeds(&[&words, child_words.as_str()], &o6).unwrap();
    let child_letter = pair.seeds[1].letter();
    refusals.push(
        mr_codec::hot::hot_child_parent(&pair, child_letter, ChildLength::Words24).unwrap_err(),
    );
    for r in &refusals {
        outputs.push(r.to_string());
        outputs.push(format!("{r:?}"));
    }
    let hexe = to_hex(&e);
    for out in &outputs {
        assert!(!out.contains(secret_pass), "{out}");
        assert!(!out.contains(&hexe[..16]), "{out}");
        assert!(!out.contains(&plate[4..20]), "{out}");
        for p in [&plate, &bad] {
            for i in 0..p.len() - 8 {
                assert!(!out.contains(&p[i..i + 8]), "{:?} in {out}", &p[i..i + 8]);
            }
        }
        for w in words
            .split(' ')
            .chain(es.split(' '))
            .filter(|w| w.len() >= 5)
        {
            assert!(!out.contains(w), "{w:?} in {out}");
        }
    }
    // The only prints that carry words are "read as" lines (typed words).
    for p in set.prints.iter() {
        if p.contains(&words) {
            assert!(p.starts_with("seed 1 read as English: "), "{p}");
        }
    }
    let _ = BTreeMap::<usize, SeedLanguage>::new();
}

// ------------------------------------------------------------------ vectors

/// Every M10a refusal vector of these kinds replays through the library to
/// its committed text, and the manifest traces it.
#[test]
fn m10a_seeds_refusal_vectors_replay() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut seen = 0;
    let mut kinds = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.starts_with("m10a_refuse_") || !name.ends_with(".json") {
            continue;
        }
        let stem = name.trim_end_matches(".json");
        let j = committed(stem);
        let case = &j["case"];
        let err: Error = match j["kind"].as_str().unwrap() {
            "seeds" => {
                let mut o = SeedOptions::default();
                if case["mode"] == "writer" {
                    o.mode = SeedMode::Writer;
                }
                for p in case["seed_language"].as_array().unwrap() {
                    o.seed_language.insert(
                        p[0].as_u64().unwrap() as usize,
                        SeedLanguage::from_token(p[1].as_str().unwrap()).unwrap(),
                    );
                }
                for n in case["accept_seed_language"].as_array().unwrap() {
                    o.accept_seed_language.insert(n.as_u64().unwrap() as usize);
                }
                for n in case["accept_12_word"].as_array().unwrap() {
                    o.accept_12_word.insert(n.as_u64().unwrap() as usize);
                }
                for p in case["passphrases"].as_array().unwrap() {
                    let k = p[0].as_str().unwrap();
                    let key = match k.parse::<usize>() {
                        Ok(n) => PassphraseKey::Position(n),
                        Err(_) => PassphraseKey::Letter(k.as_bytes()[0] - b'A'),
                    };
                    o.passphrases
                        .push((key, Zeroizing::new(p[1].as_str().unwrap().to_owned())));
                }
                let inputs: Vec<&str> = case["inputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                read_seeds(&inputs, &o).unwrap_err()
            }
            "seed_language_token" => {
                SeedLanguage::from_token(case["token"].as_str().unwrap()).unwrap_err()
            }
            "word1" => seeds::check_word1(
                case["j"].as_u64().unwrap() as u32,
                case["word"].as_str().unwrap(),
                case["seat_map"].as_u64().map(|v| v as u8),
                case["seed"].as_array().map(|a| {
                    (
                        a[0].as_u64().unwrap() as usize,
                        a[1].as_u64().unwrap() as u8,
                    )
                }),
            )
            .unwrap_err(),
            "bip85_path" => bip85::bip39_path(
                case["words"].as_u64().unwrap() as u32,
                case["index"].as_u64().unwrap() as u32,
            )
            .unwrap_err(),
            "bip85_free" => {
                let parent = seeds::Seed::from_entropy(
                    SeedLanguage::English,
                    &test_entropy(0, case["parent_tag"].as_str().unwrap(), 32),
                    "",
                )
                .unwrap();
                let taken: BTreeSet<u8> = case["taken"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as u8)
                    .collect();
                bip85::first_free_from_16(&parent, ChildLength::Words24, &taken)
                    .map(|_| ())
                    .unwrap_err()
            }
            _ => continue,
        };
        let got = err.to_string();
        kinds.insert(
            format!("{err:?}")
                .split(['(', ' ', '{'])
                .next()
                .unwrap()
                .to_owned(),
        );
        assert_eq!(got, j["refusal"].as_str().unwrap(), "{stem}");
        for row in j["trace_rows"].as_array().unwrap() {
            manifest_traces(stem, row.as_str().unwrap());
        }
        seen += 1;
    }
    assert!(seen >= 20, "{seen} seeds refusal vectors");
    // Every stage A refusal kind has a vector (the M10a fold, AB M-5).
    let every: BTreeSet<String> = [
        "SeedMs1Preimage",
        "SeedMs1Share",
        "SeedMs1SecretShare",
        "SeedMs1MasterSeed",
        "SeedMs1",
        "SeedWordsInvalid",
        "SeedWordsAmbiguous",
        "SeedWordsLetterAmbiguous",
        "SeedMergeLetters",
        "SeedWordsNotInLanguage",
        "SeedLanguageOnMnemPlate",
        "SeedLanguageUnknown",
        "SeedLanguageConsent",
        "Seed12Word",
        "SeedCount",
        "SeedFlagPosition",
        "PassphraseLetter",
        "PassphraseTwice",
        "Word1NotInList",
        "Word1Disagrees",
        "SeedPlateNotEnglish",
        "Bip85",
        "ReservedChildNoFreeLetter",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    assert_eq!(kinds, every, "every stage A refusal kind is vectored");
}

/// Every M10a vector file equals, byte for byte, what the corpus generator
/// writes.
#[test]
fn m10a_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (_, files) = mr_codec::corpus::generate().expect("corpus generates");
    let vectors = mr_codec::corpus_m10a::vectors().unwrap();
    for v in vectors {
        let f = files
            .iter()
            .find(|f| f.name == format!("{}.json", v.name))
            .unwrap_or_else(|| panic!("the corpus writes no {}.json", v.name));
        let committed = std::fs::read_to_string(dir.join(&f.name))
            .unwrap_or_else(|e| panic!("{}: {e}; rerun `mr vectors --out`", f.name))
            .replace("\r\n", "\n");
        assert!(
            committed == f.contents,
            "{} drifted; rerun `mr vectors --out`",
            f.name
        );
    }
}

// ---- M10a whole-diff fold (AB I-1, M-2, M-4, M-7) ------------------------------

/// AB I-1: with the parent's letter and every other letter taken, the
/// reserved-child search refuses at once instead of walking 2^31 indexes;
/// the search is capped at [`bip85::FREE_SEARCH_LIMIT`].
#[test]
fn m10a_bip85_child_ge16_all_taken_refused() {
    let parent = Seed0::new("").0;
    let all_but_a: Vec<u8> = (1..16).collect();
    let start = std::time::Instant::now();
    assert_eq!(
        bip85::first_free_from_16(&parent, ChildLength::Words24, &letters(&all_but_a)).unwrap_err(),
        Error::ReservedChildNoFreeLetter {
            parent: 'A',
            taken: 16
        }
    );
    // Letters of 16 and above (none exist) do not count.
    let mut odd = letters(&all_but_a);
    odd.insert(16);
    assert!(
        bip85::first_free_from_16(&parent, ChildLength::Words24, &odd).is_err(),
        "still every letter"
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(bip85::FREE_SEARCH_LIMIT, 16 + 4096);
    // One letter free (O, 14): found at index 16.
    let mut one_free = letters(&all_but_a);
    one_free.remove(&14);
    assert_eq!(
        bip85::first_free_from_16(&parent, ChildLength::Words24, &one_free)
            .unwrap()
            .0,
        16
    );
}

/// AB M-2 (errata E29 §1, owner to confirm): words valid in English and
/// French with one sentence whose readings give different letters are
/// refused without `--seed-language`, so a seed's letter never depends on
/// the reading.
#[test]
fn m10a_words_one_sentence_letters_differ_refused() {
    assert_eq!(
        seeds::valid_lists(EN_FR_K_L),
        vec![SeedLanguage::English, SeedLanguage::French]
    );
    let e = err(&[EN_FR_K_L], &opts());
    assert_eq!(
        e,
        Error::SeedWordsLetterAmbiguous {
            n: 1,
            lists: "English, French".into(),
            letters: "K and L".into(),
        }
    );
    // RB (spec `e69c7f1`, r43 M-11): the text.
    assert_eq!(
        e.to_string(),
        "seed 1: these words are valid in English, French: one seed, but letters K and L: add `--seed-language 1=LANGUAGE`"
    );
    let en = read_seeds(&[EN_FR_K_L], &lang(opts(), 1, SeedLanguage::English)).unwrap();
    assert_eq!(en.seeds[0].letter(), 10);
    let fr = read_seeds(
        &[EN_FR_K_L],
        &accept(lang(opts(), 1, SeedLanguage::French), &[1]),
    )
    .unwrap();
    assert_eq!(fr.seeds[0].letter(), 11);
    // One seed: the same BIP-39 seed either way.
    assert!(en.seeds[0].same_seed(&fr.seeds[0]));
    // Equal letters: accepted, as before.
    let set = read_seeds(&[EN_FR_SAME_LETTER], &opts()).unwrap();
    assert_eq!(set.seeds[0].letter(), 3);
}

/// AB M-2: inputs that are one seed but whose entropies give different
/// letters (the English and the French plate of one sentence) are refused
/// at the merge, in either order and whatever the input kinds.
#[test]
fn m10a_seeds_merge_letters_differ_refused() {
    let en = hex(EN_FR_K_L_EN);
    let fr = hex(EN_FR_K_L_FR);
    assert_eq!(
        err(&[&plate02(0, &en), &plate02(6, &fr)], &accept(opts(), &[2])),
        Error::SeedMergeLetters {
            first: 1,
            n: 2,
            a: 'K',
            b: 'L'
        }
    );
    assert_eq!(
        err(&[&plate02(6, &fr), &plate00(&en)], &accept(opts(), &[1])),
        Error::SeedMergeLetters {
            first: 1,
            n: 2,
            a: 'L',
            b: 'K'
        }
    );
    assert_eq!(
        err(
            &[EN_FR_K_L, &plate02(6, &fr)],
            &accept(lang(opts(), 1, SeedLanguage::English), &[2])
        ),
        Error::SeedMergeLetters {
            first: 1,
            n: 2,
            a: 'K',
            b: 'L'
        }
    );
    // Equal letters merge.
    let set = read_seeds(
        &[&plate02(0, &hex(EN_FR_D_EN)), &plate02(6, &hex(EN_FR_D_FR))],
        &accept(opts(), &[2]),
    )
    .unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2]);
}

/// r2-m-2: the merge refusal's text does not send a `0x02` plate to
/// `--seed-language` (its list is fixed, `SeedLanguageOnMnemPlate`): it
/// offers giving only one of the inputs, or reading typed words in the
/// other's list.
#[test]
fn m10a_seeds_merge_letters_text() {
    let e = Error::SeedMergeLetters {
        first: 1,
        n: 2,
        a: 'K',
        b: 'L',
    };
    let t = e.to_string();
    assert_eq!(
        t,
        "seeds 1 and 2 are one seed read in two lists, with letters K and L: give only one of them, or read the typed words in the other input's list with `--seed-language N=LANGUAGE` (a 0x02 plate's list is fixed)"
    );
    assert!(!t.contains("give both in one list"));
}

/// AB M-4 (errata E29 §1, owner to confirm): `--passphrase <letter>=` counts
/// seeds, not inputs: inputs of that letter that derive one seed under the
/// passphrase count once, and each gets it.
#[test]
fn m10a_passphrase_letter_same_seed_twice() {
    let e = test_entropy(1, "b", 32);
    let w = oracle_words(&e, bip39::Language::English.word_list());
    let mut o = opts();
    o.passphrases
        .push((PassphraseKey::Letter(1), Zeroizing::new("x".into())));
    let set = read_seeds(&[&plate00(&e), &w], &o).unwrap();
    assert_eq!(set.seeds.len(), 1);
    assert_eq!(set.seeds[0].positions(), &[1, 2]);
    assert_eq!(set.seeds[0].seed_bytes(), &oracle_seed(&w, "x"));
    // Two seeds of letter B: still refused.
    let b2 = test_words(1, "b2");
    assert_eq!(
        err(&[&w, &b2], &o),
        Error::PassphraseLetter {
            letter: 'B',
            count: 2
        }
    );
    // With a position passphrase for one of the group too: twice.
    let o2 = with_pass(o.clone(), 2, "y");
    assert_eq!(err(&[&plate00(&e), &w], &o2), Error::PassphraseTwice(2));
}

/// AB M-7: the prints, which carry typed words ("seed n read as …"), are
/// zeroized on drop.
#[test]
fn m10a_seed_prints_zeroized() {
    let set = read(&[&test_words(1, "b")]);
    assert!(
        std::any::type_name_of_val(&set.prints).contains("Zeroizing"),
        "{}",
        std::any::type_name_of_val(&set.prints)
    );
    assert!(
        set.prints
            .iter()
            .any(|p| p.starts_with("seed 1 read as English: "))
    );
}

#[test]
fn passphrase_position_zero_precedes_seed_parsing() {
    assert_eq!(
        err(&[""], &with_pass(opts(), 0, "")),
        Error::SeedFlagPosition {
            flag: "--passphrase",
            n: 0,
            count: 1
        }
    );
}
