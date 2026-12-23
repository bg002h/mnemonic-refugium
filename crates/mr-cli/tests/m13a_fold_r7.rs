//! The M13a confirmation review r7 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r7.md`): a `--role` name and
//! a hot device's name are bounded by their structure, at most 5 words and
//! 40 characters, in place of the word-counting label test (r7-m-1,
//! r7-m-2, errata E47); a key-shaped name is still refused by its kind;
//! and a clap range refusal holds no value whatever sign or leading zeros
//! the value was typed with (r7-n-1).
//!
//! Every phrase and key here is public test data (`test_entropy`, or a
//! string of a key's form made from it), fed to `mr` only as input.

use crate::m11_common;
use crate::m13a_common;
use crate::m13a_guard;

use m11_common::*;
use m13a_common::*;
use m13a_guard::*;

/// The reason a label over the bound is refused with.
const BOUND: &str = "a name may hold at most 5 words and 40 characters";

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
/// words", and no token of the name.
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

// ---- r7-m-1: the reviewer's 11-word probes -------------------------------------

#[test]
fn m13a_fold_r7_label_eleven_words_refused() {
    for name in [
        "axandon-axility-axle-axout-axove-axsent-axsorb-axstract-axsurd-axuse-axcess",
        "abandon-axility-able-axout-above-axsent-absorb-axstract-absurd-axuse-access",
    ] {
        role_refused(name);
    }
}

// (The row `m13a_fold_r7_label_bound_counts_glued_words`, r7-m-1, is retired
// by the M13a review r8 fold: a token of a label holds at most 12
// characters, so 5 whole words glued in one token of 28 characters are
// refused; its refusals, and its acceptances in tokens of at most 12
// characters, are `m13a_fold_r8_label_bound_kept`.)

// ---- r7-m-1: a key-shaped name is still refused by its kind --------------------

#[test]
fn m13a_fold_r7_label_key_shaped_refused() {
    let h = hex64();
    let grouped = [&h[..8], &h[8..16], &h[16..24], &h[24..32]].join("-");
    for (name, kind) in [
        (
            h[..32].to_owned(),
            "the name looks like hex of 32 chars (not echoed)",
        ),
        (grouped, "the name looks like hex of 32 chars (not echoed)"),
        (
            ms1()[..20].to_owned(),
            "the name looks like an ms1 string (not echoed)",
        ),
    ] {
        let o = oh()
            .roles(&[&format!("{name}=creator:A"), "bob=heir:B"])
            .run();
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{name}: {t}");
        assert!(
            t.contains(&format!("`--role` value 1: {kind}")),
            "{name}: {t}"
        );
        assert!(!norm(&t).contains(&norm(&name[..8])), "{name}: {t}");
    }
}

// ---- r7-m-2: realistic names stay names ----------------------------------------

#[test]
fn m13a_fold_r7_label_realistic_names_kept() {
    for name in [
        "alice",
        "home-safe",
        "aunt-mary",
        "bank-box-7",
        "vault",
        "José",
        "Müller-Haus",
        "zia-maria",
        "李明",
        "김민준",
        "山田太郎",
        "张伟的手机",
        "trezor-1",
        "coldcard-mk4-basement",
        "heir-2-of-3",
        "office-laptop-2024",
        "old-work-phone",
    ] {
        let o = oh()
            .roles(&[&format!("{name}=creator:A"), "bob=heir:B"])
            .run();
        let t = text(&o);
        assert_eq!(o.status.code(), Some(0), "{name}: {t}");
        assert!(t.contains(&format!("kit {name}")), "{name}: {t}");
    }
    let c = hot();
    for device in [
        "ledger nano",
        "Alice's phone",
        "iPhone 12 mini",
        "Tante Erika's Pixel 7",
    ] {
        let o = c.run_in(&format!("{device}\n"));
        assert_eq!(o.status.code(), Some(0), "{device}: {}", text(&o));
        has(&o, &format!("device {device}"));
    }
}

// ---- r7-m-2: a long descriptive name is refused by its length ------------------

#[test]
fn m13a_fold_r7_label_long_name_length_reason() {
    let long = "the blue ledger nano in the fire safe at the lake house";
    let o = hot().run_in(&format!("{long}\n"));
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains(&format!(
            "the device's name is too long (not echoed): {BOUND}"
        )),
        "{t}"
    );
    assert!(!t.contains("seed words"), "{t}");
    assert!(!t.contains("ledger") && !t.contains("lake house"), "{t}");
    // A `--role` name over the bound is refused before any question on
    // stdin (the hot run asks the device's name): nothing is asked.
    let o = hot()
        .roles(&[
            "alice=creator:A",
            "bob=heir:B",
            "grandma-rosa-farm-house-north-valley=helper",
        ])
        .run_in("");
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains(&format!(
            "`--role` value 3: the name is too long (not echoed): {BOUND}"
        )),
        "{t}"
    );
    assert!(!t.contains("name of the device"), "{t}");
    assert!(!t.contains("grandma"), "{t}");
}

// ---- r7-n-1: no "(not echoed)" line holds the value, signed or zero-padded -----

#[test]
fn m13a_fold_r7_not_echoed_signed_padded() {
    let card = Fx::new(OH).strings();
    let create = |flag: &str, v: &str| -> Vec<String> {
        ["create", OH, flag, v].map(str::to_owned).to_vec()
    };
    let cases: Vec<(Vec<String>, &str)> = vec![
        (create("--time", "+4294967296"), "'--time <T>'"),
        (create("--time", "04294967296"), "'--time <T>'"),
        (create("--time", "+99999999999999"), "'--time <T>'"),
        (
            verb(
                "address",
                &card,
                &["--epoch", "0", "--slot", "0", "--index", "+4294967296"],
            ),
            "'--index <I>'",
        ),
        (
            verb(
                "address",
                &card,
                &["--epoch", "0", "--slot", "0", "--index", "0004294967296"],
            ),
            "'--index <I>'",
        ),
    ];
    for (a, flag) in cases {
        let o = mr(&a);
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(t.contains(&format!("invalid value for {flag}")), "{t}");
        // `--index` says its own range (re-check r1 M-4).
        let range = if flag == "'--index <I>'" {
            "not in 0 … 2,147,483,647"
        } else {
            "not in 0 … 4,294,967,295"
        };
        assert!(t.contains(&format!("(not echoed): {range}")), "{t}");
        for l in t.lines().filter(|l| l.contains("(not echoed)")) {
            let run = l
                .split(|c: char| !c.is_ascii_digit())
                .map(str::len)
                .max()
                .unwrap_or(0);
            assert!(run < 5, "{l}");
        }
    }
}
