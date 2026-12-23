//! The M13a confirmation review r3 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r3.md`): a phrase in any
//! BIP-39 list and any Unicode normalisation is not echoed (r3-i-1), a
//! mistyped `--slots` row made of the row grammar's own words is quoted
//! (r3-m-1), a phrase with every other word mistyped, a stray letter after
//! each word or no separators is not echoed (r3-m-2), and a value made
//! wholly of two list words is masked (r3-n-1, E47's wording).
//!
//! Every phrase is public test data (`test_entropy`), fed to refusals only
//! as input; no test asserts that one is present in the output.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::test_entropy;
use mr_codec::seeds::{Seed, SeedLanguage};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The owner-heir template, typed in order.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// Both streams, with Windows line ends made plain.
fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// A public test phrase of `bytes` bytes of entropy in `l`: NFKD, as BIP-39
/// publishes the lists, joined by U+0020 (U+3000 for Japanese, the list's
/// own convention).
fn phrase(l: SeedLanguage, bytes: usize) -> String {
    let p = Seed::from_entropy(l, &test_entropy(3, "m13a-r3", bytes), "")
        .expect("seed")
        .words_text()
        .to_string();
    if l == SeedLanguage::Japanese {
        p.replace(' ', "\u{3000}")
    } else {
        p
    }
}

/// [`phrase`]'s 12 words with every other one replaced by a word of the
/// list whose NFC form differs from its NFKD one (an accent, a voiced
/// kana, a Hangul syllable), where the list has such words: the case in
/// which a matcher that compares as typed misses words between words it
/// finds (review r3-i-1). The words, not a valid phrase.
fn mixed_words(l: SeedLanguage) -> Vec<String> {
    let p = phrase(l, 16);
    let mut words: Vec<String> = p.split([' ', '\u{3000}']).map(str::to_owned).collect();
    let composed: Vec<&str> = l
        .words()
        .iter()
        .copied()
        .filter(|w| w.nfc().collect::<String>() != *w)
        .collect();
    if !composed.is_empty() {
        for (i, w) in words.iter_mut().enumerate().filter(|(i, _)| i % 2 == 1) {
            *w = composed[(i * 37) % composed.len()].to_owned();
        }
    }
    words
}

/// NFKD and lower case.
fn norm(s: &str) -> String {
    s.nfkd().flat_map(char::to_lowercase).collect()
}

/// The word tokens of `s` (letters and combining marks), NFKD lower case.
fn tokens(s: &str) -> std::collections::BTreeSet<String> {
    norm(s)
        .split(|c: char| !(c.is_alphabetic() || is_combining_mark(c)))
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The words of `words` that `shown` holds and `base` (the same refusal
/// with a plain value) does not: as a whole token for a Latin list, as a
/// substring otherwise (a CJK word run together with its neighbours).
fn shown_words(shown: &str, base: &str, words: &[String], latin: bool) -> Vec<String> {
    let (st, bt) = (tokens(shown), tokens(base));
    let (sn, bn) = (norm(shown), norm(base));
    words
        .iter()
        .map(|w| norm(w))
        .filter(|w| {
            if latin {
                st.contains(w) && !bt.contains(w)
            } else {
                sn.contains(w.as_str()) && !bn.contains(w.as_str())
            }
        })
        .collect()
}

/// Runs `oh()` with `flag` set to `value` (and to `plain` for the
/// baseline): refused, and no word of `words` shown.
#[track_caller]
fn no_word(flag: &str, value: &str, plain: &str, words: &[String], latin: bool) {
    let o = oh().with(&[flag, value]).run();
    let b = oh().with(&[flag, plain]).run();
    let (t, bt) = (text(&o), text(&b));
    assert_eq!(o.status.code(), Some(2), "{flag}: {t}");
    let hit = shown_words(&t, &bt, words, latin);
    assert!(hit.is_empty(), "{flag} showed {} words: {t}", hit.len());
    // Named by flag and position (review M13a r5, errata E47).
    assert!(t.contains(&format!("`{flag}` value ")), "{flag}: {t}");
}

/// A 12-word phrase of `l` in NFC and in NFKD, through `--role` and
/// `--round`: no word of it on either stream (r3-i-1).
#[track_caller]
fn scrub_language(l: SeedLanguage) {
    let words = mixed_words(l);
    assert_eq!(words.len(), 12);
    let sep = if l == SeedLanguage::Japanese {
        "\u{3000}"
    } else {
        " "
    };
    let p = words.join(sep);
    for form in [p.nfc().collect::<String>(), p.nfkd().collect::<String>()] {
        no_word(
            "--role",
            &format!("carol=cosigner:{form}"),
            "carol=cosigner:zzz",
            &words,
            l.is_latin(),
        );
        no_word(
            "--round",
            &format!("@0={form}"),
            "@0=zzz",
            &words,
            l.is_latin(),
        );
    }
}

// ---- r3-i-1: every list, NFC and NFKD -------------------------------------

#[test]
fn m13a_fold_r3_scrub_english() {
    scrub_language(SeedLanguage::English);
}

#[test]
fn m13a_fold_r3_scrub_japanese() {
    scrub_language(SeedLanguage::Japanese);
}

#[test]
fn m13a_fold_r3_scrub_korean() {
    scrub_language(SeedLanguage::Korean);
}

#[test]
fn m13a_fold_r3_scrub_spanish() {
    scrub_language(SeedLanguage::Spanish);
}

#[test]
fn m13a_fold_r3_scrub_chinese_simplified() {
    scrub_language(SeedLanguage::ChineseSimplified);
}

#[test]
fn m13a_fold_r3_scrub_chinese_traditional() {
    scrub_language(SeedLanguage::ChineseTraditional);
}

#[test]
fn m13a_fold_r3_scrub_french() {
    scrub_language(SeedLanguage::French);
}

#[test]
fn m13a_fold_r3_scrub_italian() {
    scrub_language(SeedLanguage::Italian);
}

#[test]
fn m13a_fold_r3_scrub_czech() {
    scrub_language(SeedLanguage::Czech);
}

#[test]
fn m13a_fold_r3_scrub_portuguese() {
    scrub_language(SeedLanguage::Portuguese);
}

#[test]
fn m13a_fold_r3_clap_scrub_every_language() {
    // clap's own refusal of a value (`--network <phrase>`, not one of
    // its values) in NFC and NFKD: the clap scrub is by the same words.
    for l in SeedLanguage::ALL {
        let p = phrase(l, 16);
        let words: Vec<String> = p.split([' ', '\u{3000}']).map(str::to_owned).collect();
        let base = text(&mr(&["units", "--network", "zzz"]));
        for form in [p.nfc().collect::<String>(), p.nfkd().collect::<String>()] {
            let o = mr(&["units", "--network", &form]);
            let t = text(&o);
            assert_eq!(o.status.code(), Some(64), "{l:?}: {t}");
            let hit = shown_words(&t, &base, &words, l.is_latin());
            assert!(hit.is_empty(), "{l:?}: {} words shown: {t}", hit.len());
        }
    }
}

// ---- r3-m-1: a `--slots` row holding a phrase -------------------------------

/// A `--slots` file holding `text`, in the test's scratch directory.
fn slots_file(name: &str, text: &str) -> String {
    scratch(name, text)
}

/// `create` with the rows file `text`.
fn slots_run(name: &str, rows: &str) -> std::process::Output {
    let p = slots_file(name, rows);
    oh().table(&["--slots", &p]).run()
}

#[test]
fn m13a_fold_r3_slots_phrase_still_masked() {
    let p = phrase(SeedLanguage::English, 16);
    let words: Vec<String> = p.split(' ').map(str::to_owned).collect();
    let base = text(&slots_run("m13a-r3-base.txt", "kepp\n"));
    for (name, rows) in [
        ("m13a-r3-phrase.txt", format!("{p}\n")),
        ("m13a-r3-keep-phrase.txt", format!("keep keep {p}\n")),
        ("m13a-r3-phrase-keep.txt", format!("{p} keep off\n")),
    ] {
        let o = slots_run(name, &rows);
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{name}: {t}");
        let hit = shown_words(&t, &base, &words, true);
        assert!(hit.is_empty(), "{name}: {} words shown: {t}", hit.len());
        // Named by line (review M13a r5, errata E47).
        assert!(t.contains("`--slots` line 1:"), "{name}: {t}");
    }
}

// ---- r3-m-2: evasions --------------------------------------------------------

/// A 24-word English phrase and its words.
fn phrase24() -> (String, Vec<String>) {
    let p = phrase(SeedLanguage::English, 32);
    let w = p.split(' ').map(str::to_owned).collect();
    (p, w)
}

/// `value` through `--role` (after `carol=cosigner:`) and `--round` (after
/// `@0=`): no word of `words`, and no word of `also`, shown.
#[track_caller]
fn no_word_en(value: &str, words: &[String]) {
    no_word(
        "--role",
        &format!("carol=cosigner:{value}"),
        "carol=cosigner:zzz",
        words,
        true,
    );
    no_word("--round", &format!("@0={value}"), "@0=zzz", words, true);
}

#[test]
fn m13a_fold_r3_scrub_every_other_word_mistyped() {
    let (_, w) = phrase24();
    let typed: Vec<String> = w
        .iter()
        .enumerate()
        .map(|(i, x)| {
            if i % 2 == 1 {
                format!("{x}q")
            } else {
                x.clone()
            }
        })
        .collect();
    let mut all_words = w.clone();
    all_words.extend(typed.iter().cloned());
    no_word_en(&typed.join(" "), &all_words);
    // A letter changed in every other word, and a letter dropped.
    let swapped: Vec<String> = w
        .iter()
        .enumerate()
        .map(|(i, x)| {
            if i % 2 == 1 {
                let mut c: Vec<char> = x.chars().collect();
                c[1] = if c[1] == 'z' { 'y' } else { 'z' };
                c.into_iter().collect()
            } else {
                x.clone()
            }
        })
        .collect();
    let mut all_words = w.clone();
    all_words.extend(swapped.iter().cloned());
    no_word_en(&swapped.join(" "), &all_words);
}

#[test]
fn m13a_fold_r3_scrub_stray_letters() {
    let (_, w) = phrase24();
    let v: Vec<String> = w.iter().map(|x| format!("{x} a")).collect();
    no_word_en(&v.join(" "), &w);
    let v: Vec<String> = w.iter().map(|x| format!("{x}x")).collect();
    let mut all_words = w.clone();
    all_words.extend(v.iter().cloned());
    no_word_en(&v.join(" "), &all_words);
}

#[test]
fn m13a_fold_r3_scrub_run_together() {
    let (p, w) = phrase24();
    let joined = p.replace(' ', "");
    no_word_en(&joined, &[joined.clone()]);
    // Twelve words of it, and twelve 4-letter prefixes (spec §5c's rule).
    let twelve: String = w[..12].concat();
    no_word_en(&twelve, &[twelve.clone()]);
    let prefixes: String = w[..12]
        .iter()
        .map(|x| x.chars().take(4).collect::<String>())
        .collect();
    no_word_en(&prefixes, &[prefixes.clone()]);
    // Upper case, and a Japanese phrase run together.
    no_word_en(&twelve.to_uppercase(), &[twelve.to_uppercase()]);
    let ja = phrase(SeedLanguage::Japanese, 16).replace('\u{3000}', "");
    let words: Vec<String> = phrase(SeedLanguage::Japanese, 16)
        .split('\u{3000}')
        .map(str::to_owned)
        .collect();
    let o = oh()
        .with(&["--role", &format!("carol=cosigner:{ja}")])
        .run();
    let b = oh().with(&["--role", "carol=cosigner:zzz"]).run();
    let hit = shown_words(&text(&o), &text(&b), &words, false);
    assert!(hit.is_empty(), "{} words shown: {}", hit.len(), text(&o));
}

// (The rows `m13a_fold_r3_scrub_keeps_plain_values`,
// `m13a_fold_r3_slots_keyword_typo_quoted` and
// `m13a_fold_r3_two_list_words_masked` are retired by the M13a review r5
// fold: under errata E47's allowlist no refused value is quoted.)
