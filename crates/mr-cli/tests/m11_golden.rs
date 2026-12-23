//! M11 golden texts (plan M11: "Golden strings (insta) for every pinned
//! output text, including I1's: the same-slot migrate-on-spend advice of
//! `member --for-spend` and the §7a step texts").
//!
//! Two kinds: the library's pinned constants and texts one by one, and whole
//! runs of each read-side verb (exit code, stdout, stderr) over fixture
//! cards. Every card is built from public test seeds; a seed reaches `mr`
//! only on its command line, which no snapshot records, and
//! `m11_golden_no_secret_in_snapshots` checks that no snapshot holds a seed
//! string.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use mr_codec::{current, handout};
use std::process::Output;
use unicode_normalization::UnicodeNormalization;

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const THREE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
const HOT: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),older(144)))))";
const MIX: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(1950000000)))))";

/// A run as text: its exit code, stdout and stderr, line ends normalised.
fn run_text(o: &Output) -> String {
    format!(
        "exit: {}\n--- stdout\n{}--- stderr\n{}",
        o.status.code().map_or("none".into(), |c| c.to_string()),
        out(o).replace("\r\n", "\n"),
        err(o).replace("\r\n", "\n")
    )
}

fn verb(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), rest);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    mr(&a)
}

fn with_tip(v: &str, fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let (h, t) = (tip.0.to_string(), tip.1.to_string());
    let mut r = vec!["--height", h.as_str(), "--time", t.as_str()];
    r.extend_from_slice(rest);
    verb(v, fx, &r)
}

fn all_seeds(fx: &Fx) -> String {
    let specs: Vec<&SeedSpec> = fx.owners.iter().collect();
    seeds_arg(&specs)
}

/// `member`/`address` at (e, s) with every owner's seed, at [`TIP`].
fn handout_run(v: &str, fx: &Fx, e: u64, s: usize, rest: &[&str]) -> Output {
    let sd = all_seeds(fx);
    let (es, ss) = (e.to_string(), s.to_string());
    let mut r = vec![
        "--epoch",
        es.as_str(),
        "--slot",
        ss.as_str(),
        "--seeds",
        sd.as_str(),
    ];
    if v == "address" {
        r.extend(["--index", "0"]);
    }
    r.extend_from_slice(rest);
    with_tip(v, fx, TIP, &r)
}

fn hot() -> Fx {
    let mut fx = Fx::new(HOT);
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[2] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    fx
}

/// The hot card's runs use seeds A and B only (C is A's child).
fn hot_run(v: &str, fx: &Fx, s: usize, rest: &[&str]) -> Output {
    let sd = seeds_arg(&[&fx.owners[0], &fx.owners[1]]);
    let ss = s.to_string();
    let mut r = vec![
        "--epoch",
        "0",
        "--slot",
        ss.as_str(),
        "--seeds",
        sd.as_str(),
    ];
    if v == "address" {
        r.extend(["--index", "0"]);
    }
    r.extend_from_slice(rest);
    with_tip(v, fx, TIP, &r)
}

// ---- the library's pinned texts ----------------------------------------------------

#[test]
fn m11_golden_pinned_constants() {
    let texts = [
        ("SLOT0_WHOLE_TEMPLATE", handout::SLOT0_WHOLE_TEMPLATE),
        ("COMPROMISED_MEMBER", handout::COMPROMISED_MEMBER),
        ("NOT_FOR_RECEIVING", handout::NOT_FOR_RECEIVING),
        ("MIGRATE_ON_SPEND", handout::MIGRATE_ON_SPEND),
        ("CHECK_ON_SIGNER", handout::CHECK_ON_SIGNER),
        ("COMPROMISED_ADDRESS", handout::COMPROMISED_ADDRESS),
        ("RETIRED_ADDRESS", handout::RETIRED_ADDRESS),
        ("TIME_MEMBERS_ENDED", current::TIME_MEMBERS_ENDED),
        ("EPOCHLESS", current::EPOCHLESS),
        ("ENDS_WITHIN_SCAN", current::ENDS_WITHIN_SCAN),
        ("BEYOND_HORIZON", current::BEYOND_HORIZON),
    ];
    let mut s = String::new();
    for (name, text) in texts {
        s.push_str(&format!("{name}:\n{text}\n\n"));
    }
    s.push_str("destination_rule:\n");
    for l in handout::destination_rule() {
        s.push_str(&format!("{l}\n"));
    }
    s.push_str(&format!(
        "\nindex_warning(1000):\n{}\n",
        handout::index_warning(1000)
    ));
    insta::assert_snapshot!("pinned_constants", s);
}

// ---- whole runs -----------------------------------------------------------------

#[test]
fn m11_golden_decode_units() {
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    insta::assert_snapshot!("decode_oh_shift", run_text(&verb("decode", &fx, &[])));
    insta::assert_snapshot!("units_three", run_text(&mr(&["units", THREE])));
}

#[test]
fn m11_golden_verify() {
    let fx = Fx::new(OH);
    let sd = all_seeds(&fx);
    insta::assert_snapshot!(
        "verify_oh_seeds",
        run_text(&verb("verify", &fx, &["--seeds", &sd]))
    );
}

#[test]
fn m11_golden_member() {
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    insta::assert_snapshot!(
        "member_oh_descriptor",
        run_text(&handout_run("member", &fx, 0, 0, &[]))
    );
    insta::assert_snapshot!(
        "member_oh_policy",
        run_text(&handout_run("member", &fx, 0, 0, &["--as", "policy"]))
    );
    // I1: the same-slot migrate-on-spend advice and the §7a steps.
    insta::assert_snapshot!(
        "member_oh_for_spend_slot1",
        run_text(&handout_run("member", &fx, 0, 1, &["--for-spend"]))
    );
    let h = hot();
    insta::assert_snapshot!(
        "member_hot_reminder",
        run_text(&hot_run("member", &h, 0, &[]))
    );
    insta::assert_snapshot!(
        "member_hot_compromised_for_spend",
        run_text(&hot_run("member", &h, 0, &["--for-spend", "--compromised"]))
    );
}

#[test]
fn m11_golden_address() {
    let fx = Fx::new(OH);
    insta::assert_snapshot!(
        "address_oh",
        run_text(&handout_run("address", &fx, 0, 0, &[]))
    );
    // Every refusal, the open one first, with the migrating lines.
    let open = Fx::new(OH).rows(&["keep open"]);
    insta::assert_snapshot!(
        "address_open_refused",
        run_text(&handout_run("address", &open, 0, 1, &[]))
    );
    let h = hot();
    insta::assert_snapshot!(
        "address_hot_compromised",
        run_text(&hot_run("address", &h, 0, &["--compromised"]))
    );
    let off = {
        let mut f = hot();
        f.rows = vec!["keep keep off".into()];
        f
    };
    insta::assert_snapshot!(
        "address_hot_off_retired",
        run_text(&hot_run("address", &off, 1, &["--compromised"]))
    );
}

#[test]
fn m11_golden_current() {
    let oh = Fx::new(OH);
    insta::assert_snapshot!(
        "current_oh_cap",
        run_text(&with_tip("current", &oh, TIP, &["--lead", "12y"]))
    );
    insta::assert_snapshot!(
        "current_three_older",
        run_text(&with_tip(
            "current",
            &Fx::new(THREE),
            TIP,
            &["--lead", "1y"]
        ))
    );
    let time = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))").axis(EpochAxis {
        delta_height: None,
        delta_time: Some(15_778_800),
        anchor_height: None,
        anchor_time: None,
    });
    insta::assert_snapshot!(
        "current_time_lead_unmet",
        run_text(&with_tip("current", &time, TIP, &["--lead", "10y"]))
    );
    insta::assert_snapshot!(
        "current_time_ended",
        run_text(&with_tip(
            "current",
            &time,
            TIP,
            &["--lead", "3000d", "--min-lead", "3000d"]
        ))
    );
    let mut mix = Fx::new(MIX)
        .axis(EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: None,
            anchor_time: None,
        })
        .rows(&["keep keep off"]);
    mix.own_wallet = Some(vec![OwnMark::Marked {
        open_consent: false,
    }]);
    insta::assert_snapshot!(
        "current_mix_2038",
        run_text(&with_tip(
            "current",
            &mix,
            (1_500_000, 2_200_000_000),
            &["--lead", "1y"]
        ))
    );
    let open = Fx::new(OH).rows(&["keep open"]);
    insta::assert_snapshot!(
        "current_open_row",
        run_text(&with_tip(
            "current",
            &open,
            TIP,
            &["--lead", "5y", "--slot", "1"]
        ))
    );
}

/// The fixture seeds every golden run uses: the default owners (letters A
/// to D, tag [`TAG`]), the hot card's parent A13 and its BIP-85 child
/// 24/0.
fn fixture_seeds() -> Vec<SeedSpec> {
    let mut v: Vec<SeedSpec> = (0..4u8).map(|l| SeedSpec::tag(l, TAG)).collect();
    v.push(SeedSpec::tag(0, "A13"));
    v.push(SeedSpec::child(0, "A13", 24, 0));
    // M12's r21 I3 heir, H.
    v.push(SeedSpec::tag(7, TAG));
    v
}

/// The shortest run of consecutive BIP-39 English words (single spaces
/// between them) the guard refuses. The pinned texts carry runs of 3 in
/// plain prose ("check this address", "keep keep keep"); a seed is 12
/// words or more, so 4 still catches any third of one.
const WORD_RUN: usize = 4;
/// The run the punctuation-tolerant pass flags: words split on any
/// non-letter; prose strings no more than 8 together.
const PUNCT_RUN: usize = 12;

/// The entropy of English words, lowercase hex (the words' 11-bit indexes,
/// less the checksum bits).
fn entropy_hex(words: &str) -> String {
    let list = mr_codec::seeds::SeedLanguage::English.words();
    let bits: Vec<bool> = words
        .split(' ')
        .flat_map(|w| {
            let i = list.iter().position(|x| *x == w).expect("an English word");
            (0..11).rev().map(move |b| (i >> b) & 1 == 1)
        })
        .collect();
    let n = bits.len() * 32 / 33;
    let bytes: Vec<u8> = bits[..n]
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
        .collect();
    bitcoin::hex::DisplayHex::to_lower_hex_string(&bytes[..])
}

/// What in `text` looks like a secret: a fixture seed's ms1 string, words
/// or entropy hex (a BIP-85 child's included); a run of [`WORD_RUN`] or
/// more BIP-39 words of any list between any whitespace, or of
/// [`PUNCT_RUN`] or more between any punctuation; a token that is an ms1 string; a private
/// extended key. Empty when nothing does.
fn secret_hits(text: &str, seeds: &[SeedSpec]) -> Vec<String> {
    let mut hits = Vec::new();
    let lower = text.to_ascii_lowercase();
    for sd in seeds {
        let words = sd.words().expect("words");
        if text.contains(words.as_str()) {
            hits.push(format!("{}'s words", sd.0));
        }
        if lower.contains(&entropy_hex(&words)) {
            hits.push(format!("{}'s entropy", sd.0));
        }
        if !sd.0.contains('/') || sd.0.matches('/').count() == 1 {
            let ms1 = ms1_of(sd);
            if lower.contains(&ms1.to_ascii_lowercase()) {
                hits.push(format!("{}'s ms1", sd.0));
            }
        }
    }
    // Word runs in any BIP-39 list: WORD_RUN or more between whitespace of
    // any kind, or PUNCT_RUN or more between any non-letters (commas,
    // hyphens, quotes), which ordinary prose never strings together.
    // The lists are NFKD: the text is compared in NFKD too, lower case, so
    // a phrase typed in NFC (Korean syllables, a composed accent) is
    // caught (review M13a r3 r3-i-1), and a combining mark is part of a
    // word.
    let is_word = |t: &str| {
        let t: String = t.chars().flat_map(char::to_lowercase).collect();
        mr_codec::seeds::SeedLanguage::ALL
            .iter()
            .any(|l| l.words().contains(&t.as_str()))
    };
    let nfkd: String = text.nfkd().collect();
    // The whitespace pass breaks at line ends (prose words end one line and
    // start the next); the punctuation pass spans lines, so a phrase
    // wrapped over lines is still caught.
    let tokens_ws: Vec<&str> = nfkd
        .split('\n')
        .flat_map(|l| l.split(char::is_whitespace).chain(std::iter::once("\n")))
        .collect();
    let tokens_punct: Vec<&str> = nfkd
        .split(|c: char| !(c.is_alphabetic() || unicode_normalization::char::is_combining_mark(c)))
        .collect();
    for (tokens, min) in [(tokens_ws, WORD_RUN), (tokens_punct, PUNCT_RUN)] {
        let mut run: Vec<&str> = Vec::new();
        for t in tokens.into_iter().chain(std::iter::once("\u{0}")) {
            if t.is_empty() {
                continue;
            }
            if is_word(t) {
                run.push(t);
                continue;
            }
            if run.len() >= min {
                hits.push(format!(
                    "a run of {} BIP-39 words: {}",
                    run.len(),
                    run.join(" ")
                ));
            }
            run.clear();
        }
    }
    for token in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let t = token.to_ascii_lowercase();
        // The bare format name "ms1" in prose ("an ms1 card", M12's
        // nothing-found causes) is no secret; an ms1 string has a payload.
        if t.starts_with("ms1") && t.len() > 3 {
            hits.push(format!("an ms1 token: {token}"));
        }
        if t.starts_with("xprv") || t.starts_with("tprv") {
            hits.push(format!("a private key: {token}"));
        }
    }
    hits
}

#[test]
fn m11_golden_no_secret_in_snapshots() {
    // No snapshot records a seed (review M11 m-1): see `secret_hits`.
    let seeds = fixture_seeds();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("tests/snapshots") {
        let p = entry.unwrap().path();
        let name = p.to_string_lossy();
        if !(name.contains("m11_golden") || name.contains("m12_golden")) {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        let hits = secret_hits(&text, &seeds);
        assert!(hits.is_empty(), "{}: {hits:?}", p.display());
    }
    // M11's 19 and M12's 5.
    assert!(seen >= 24, "{seen} snapshots");
}

#[test]
fn m11_golden_guard_self_test() {
    // Review M11 m-1: the guard catches each kind of secret, planted in a
    // real snapshot's text.
    let seeds = fixture_seeds();
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots/cli_tests__m11_golden__address_oh.snap");
    let base = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
    assert!(secret_hits(&base, &seeds).is_empty());
    let a = &seeds[0];
    let child = &seeds[5];
    let a_words = a.words().unwrap().to_string();
    let child_words = child.words().unwrap().to_string();
    // The entropy the guard computes is the seed's.
    let want = bitcoin::hex::DisplayHex::to_lower_hex_string(
        &mr_codec::corpus_m10a::test_entropy(0, TAG, 32)[..],
    );
    assert_eq!(entropy_hex(&a_words), want);
    let four: Vec<&str> = a_words.split(' ').skip(7).take(4).collect();
    let planted: [(&str, String); 10] = [
        ("words", format!("seed 1 read as English: {a_words}")),
        ("a four-word run", format!("note: {}", four.join(" "))),
        ("entropy", format!("entropy {}", entropy_hex(&a_words))),
        (
            "upper-case entropy",
            entropy_hex(&a_words).to_ascii_uppercase(),
        ),
        ("the BIP-85 child's words", format!("child: {child_words}")),
        ("the BIP-85 child's entropy", entropy_hex(&child_words)),
        ("ms1", ms1_of(a)),
        ("an ms1 token", "ms10entrsqqqq".to_owned()),
        ("xprv", "xprv9s21ZrQH143K".to_owned()),
        ("tprv", "tprv8ZgxMBicQKsP".to_owned()),
    ];
    // r2 N-n-1: any whitespace or punctuation between the words, and any
    // BIP-39 list.
    let french = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::French,
        &mr_codec::corpus_m10a::test_entropy(0, TAG, 32),
        "",
    )
    .unwrap()
    .words_text()
    .to_string();
    // Review M13a r3 r3-i-1: a phrase typed in NFC (a Korean keyboard's
    // syllables, a French accent composed) is the lists' NFKD words.
    let composed = |l| {
        mr_codec::seeds::Seed::from_entropy(l, &mr_codec::corpus_m10a::test_entropy(0, TAG, 32), "")
            .unwrap()
            .words_text()
            .nfc()
            .collect::<String>()
    };
    let korean = composed(mr_codec::seeds::SeedLanguage::Korean);
    let french_nfc = composed(mr_codec::seeds::SeedLanguage::French);
    let planted = planted.into_iter().chain([
        ("a Korean phrase in NFC", format!("note: {korean}")),
        ("a French phrase in NFC", format!("note: {french_nfc}")),
        ("tab-separated words", a_words.replace(' ', "\t")),
        ("double-spaced words", a_words.replace(' ', "  ")),
        ("comma-joined words", a_words.replace(' ', ",")),
        (
            "a French phrase",
            format!("seed 1 read as French: {french}"),
        ),
        (
            "four French words",
            french
                .split(' ')
                .skip(3)
                .take(4)
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ]);
    for (what, text) in planted {
        let t = format!("{base}{text}\n");
        assert!(!secret_hits(&t, &seeds).is_empty(), "missed {what}");
    }
    // Three words in prose pass.
    assert!(secret_hits(&format!("{base}check this address\n"), &seeds).is_empty());
}
