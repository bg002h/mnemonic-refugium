//! The M13a confirmation review r8 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r8.md`): a `--role` name and
//! a hot device's name hold no token longer than 12 characters, and a
//! token's words are counted with stray characters passed over, so a glued
//! run with a stray or mistyped character counts its list words (r8-m-1,
//! errata E47); realistic names stay names.
//!
//! Every phrase here is public test data (`test_entropy`, or list words
//! from the public BIP-39 lists), fed to `mr` only as input.

use crate::m11_common;
use crate::m13a_common;
use crate::m13a_guard;

use m11_common::*;
use m13a_common::*;
use m13a_guard::*;
use mr_codec::seeds::SeedLanguage;

/// The reason a label over the bound is refused with.
const BOUND: &str =
    "a name may hold at most 5 words and 40 characters, and no word longer than 12 characters";

/// The owner-heir preset with a hot seat at `@0` (child A:24), which asks
/// the device's name on stdin.
fn hot() -> Cr {
    Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
}

/// A `--role` name's refusal: exit 1, the bound's reason, never "seed
/// words", and no token of the name of 3 or more characters.
fn role_refused(name: &str) {
    let o = oh()
        .roles(&[&format!("{name}=creator:A"), "bob=heir:B"])
        .run();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{name}: {t}");
    assert!(
        t.contains(&format!(
            "`--role` value 1: the name is too long (not echoed): {BOUND}"
        )),
        "{name}: {t}"
    );
    assert!(!t.contains("seed words"), "{name}: {t}");
    for w in tokens(name).into_iter().filter(|w| w.chars().count() >= 3) {
        assert!(!norm(&t).contains(&w), "{name}: {w} shown: {t}");
    }
}

/// A `--role` name taken and printed on the kits.
fn role_taken(name: &str) {
    let o = oh()
        .roles(&[&format!("{name}=creator:A"), "bob=heir:B"])
        .run();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{name}: {t}");
    assert!(t.contains(&format!("kit {name}")), "{name}: {t}");
}

/// The first `n` words of the English list of exactly 3 letters, glued.
fn three_letter_run(n: usize) -> String {
    SeedLanguage::English
        .words()
        .iter()
        .filter(|w| w.len() == 3)
        .take(n)
        .copied()
        .collect()
}

/// A public test phrase's first 8 words in `l`, glued and cut at 40
/// characters (NFKD, so accents are combining marks).
fn cut_run(l: SeedLanguage) -> String {
    words(l, 16, 1)[..8].concat().chars().take(40).collect()
}

// ---- r8-m-1: the reviewer's probes ----------------------------------------------

#[test]
fn m13a_fold_r8_label_reviewer_probes_refused() {
    let run12 = three_letter_run(12);
    assert_eq!(run12.chars().count(), 36);
    let es = cut_run(SeedLanguage::Spanish);
    let fr = cut_run(SeedLanguage::French);
    for name in [
        "campcalmageawaycake1crewsizehandfeelface",
        "campcalmageawaycakecrewsizehandfeelfaceh",
        run12.as_str(),
        es.as_str(),
        fr.as_str(),
    ] {
        role_refused(name);
    }
    // The same probe as a hot device's name: refused as read, unechoed.
    let o = hot().run_in("campcalmageawaycake1crewsizehandfeelface\n");
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains(&format!(
            "the device's name is too long (not echoed): {BOUND}"
        )),
        "{t}"
    );
    assert!(!t.contains("campcalm") && !t.contains("feelface"), "{t}");
}

// ---- r8-m-1: no token longer than 12 characters ---------------------------------

#[test]
fn m13a_fold_r8_label_token_over_twelve_refused() {
    // 13 characters of no list word; the r7 row's 5 glued whole words (28
    // characters in one token); 13 NFC characters with accents.
    for name in [
        "kkkkkkkkkkkkk",
        "abandonabilityableaboutabove",
        "kkkkk-kkkkkkkkkkkkk",
        "éééééééééééééé",
    ] {
        role_refused(name);
    }
    // The reason ends with its hint (review M13a r10 r10-n-1).
    let o = oh().roles(&["kkkkkkkkkkkkk=creator:A", "bob=heir:B"]).run();
    assert!(
        text(&o).contains(&format!("{BOUND} (split a longer word with a separator)")),
        "{}",
        text(&o)
    );
    // 12 characters in a token and 40 characters in tokens of at most 12
    // are within the bound; so are NFD accents counted as their letters, in
    // a device's name (a `--role` name holds no accent).
    for name in ["kkkkkkkkkkkk", "kkkkkkkkkk-mmmmmmmmmm-nnnnnnnnnn-ppppppp"] {
        role_taken(name);
    }
    let nfd = "Jose\u{301}-Mu\u{308}llerhausen";
    let o = hot().run_in(&format!("{nfd}\n"));
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
}

// ---- r8-m-1: a glued run with a stray character counts its list words -----------

#[test]
fn m13a_fold_r8_label_glued_stray_counts_words() {
    // Six words in tokens of at most 12 characters, a stray or mistyped
    // character among each token's words: whole words, 3-letter words and
    // 4-letter prefixes.
    for name in [
        "camp1calm-age2away-cake3crew",
        "campcalmxge-awaycakecrew-size",
        "actxaddxage-aimxairxall",
        "aban1abil-able2abou-abov3abse",
    ] {
        role_refused(name);
    }
    // Five, with the same stray characters, are within the bound.
    for name in [
        "camp1calm-age2away-cake",
        "actxaddxage-aimxair",
        "aban1abil-able2abou-abov",
    ] {
        role_taken(name);
    }
}

// ---- r8-m-1: realistic names stay names ------------------------------------------

#[test]
fn m13a_fold_r8_label_realistic_names_kept() {
    for name in [
        "Muller-Haus",
        "bank-box-7",
        "cold_storage_2024",
        "Nandu-2",
        "a-b-c-d-e",
        "coldcard-mk4-basement",
        "office-laptop-2024",
        "heir-2-of-3",
    ] {
        role_taken(name);
    }
    let c = hot();
    for device in [
        "Ledger Nano S Plus",
        "Papa's Trezor Model T",
        "Nguyễn Văn An",
        "Đặng Thị Hoa",
        "Tante Erika's Pixel 7",
        "Trezor Model T",
        "Zoë's Pixel 7",
        "Åsa's phone",
        "Jean-Luc's iPhone",
        "Müller Familie Tresor",
        "Sarah O'Brien 2",
        "Mama Rosa's tablet",
        "Dr. Hans-Peter M.",
        "Ledger Nano X (work) 2",
        "Samsung Galaxy S21 Ultra",
        "张伟的手机",
        "北京 办公室",
    ] {
        let o = c.run_in(&format!("{device}\n"));
        assert_eq!(o.status.code(), Some(0), "{device}: {}", text(&o));
        has(&o, &format!("device {device}"));
    }
}

// ---- r8-m-1: the r7 bound kept, in tokens of at most 12 characters --------------

#[test]
fn m13a_fold_r8_label_bound_kept() {
    // The r7 row's refusals: six whole words glued, eight 4-letter prefixes
    // glued, six Chinese list words with no space, six tokens of any
    // separator, 41 characters.
    let zh: String = words(SeedLanguage::ChineseSimplified, 16, 1)[..6].concat();
    for name in [
        "abandonabilityableaboutaboveabsent",
        "abanabilableabouabovabseabsoabst",
        zh.as_str(),
        "a1+b2+c3+d4+e5+f6",
        "kkkkkkkkkkmmmmmmmmmmnnnnnnnnnnppppppppppq",
        "ableabout-aboveabsent-zebra-zone",
    ] {
        role_refused(name);
    }
    // Five words, glued in tokens of at most 12 characters, five Chinese
    // words, and 40 characters are within the bound.
    for name in [
        "ableabout-aboveabsent-zebra",
        "kkkkkkkkkk-mmmmmmmmmm-nnnnnnnnnn-ppppppp",
    ] {
        role_taken(name);
    }
    // Five Chinese words are within the bound too: a device takes them (a
    // `--role` name holds ASCII letters and digits only).
    let zh5: String = words(SeedLanguage::ChineseSimplified, 16, 1)[..5].concat();
    let o = hot().run_in(&format!("{zh5}\n"));
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
}
