//! Bug hunt 2026-11-25 refugium#1 (FOLLOWUPS `xr-held-not-an-item-echo`):
//! a `lost-or-stolen` value that is no ITEM, plain or as a `--destroyed`
//! value, and an unknown `mr procedure` name are named by their position,
//! never quoted (spec §7 *What `mr` quotes*, the output allowlist, E47). A
//! holder under stress may paste an ms1 string or seed words there.
//!
//! Every secret here is public test data: BIP-93 test vector 1 and the
//! BIP-39 all-`abandon` test phrase.

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

/// BIP-93 test vector 1 (public).
const MS1: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";

/// The BIP-39 test phrase of all-zero 128-bit entropy (public).
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// The refusal's text for the value named `at`.
fn line(at: &str) -> String {
    format!(
        "{at} (not echoed) is not an item: name `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card` or `journal` (<i> a seat number, as `@2`), or the hot seat's parent by its letter as `@<L>`, `ms1@<L>` or `signer@<L>`"
    )
}

/// Asserts `o` is the usage refusal naming `at`, and that no part of `gone`
/// is on stdout or stderr.
fn named(o: &std::process::Output, at: &str, gone: &[&str]) {
    v_refused(o, 2, &line(at));
    for g in gone {
        lacks(&out(o), g);
        lacks(&err(o), g);
    }
}

/// `mr lost-or-stolen` over fixture N with `pre` after the card's strings
/// and `--held @0` last.
fn on_n(pre: &[&str]) -> std::process::Output {
    let n = n();
    let mut a = n.strings.clone();
    a.extend(pre.iter().map(|x| (*x).to_owned()));
    a.extend(s(&["--held", "@0"]));
    los(&a)
}

#[test]
fn item_position_plain_secret_not_echoed() {
    named(&on_n(&[MS1]), "`ITEM` value 1", &[MS1, "ms10tests"]);
    named(&on_n(&["ms1@2", WORDS]), "`ITEM` value 2", &["abandon"]);
}

#[test]
fn item_position_destroyed_secret_not_echoed() {
    named(
        &on_n(&["ms1@2", "--destroyed", WORDS]),
        "`--destroyed` value 1",
        &["abandon"],
    );
    named(
        &on_n(&["--destroyed", "ms1@1", "--destroyed", MS1]),
        "`--destroyed` value 2",
        &[MS1, "ms10tests"],
    );
}

#[test]
fn item_position_procedure_name_not_echoed() {
    let o = mr(&["procedure", WORDS]);
    exit(&o, 64);
    assert_eq!(
        err(&o),
        "mr: no procedure page has the name given (argument 1, not echoed): run `mr procedure` for the list\n"
    );
    assert!(out(&o).is_empty());
    lacks(&err(&o), "abandon");
    // Run what it prints: `mr procedure` lists the pages.
    let printed = err(&o);
    let cmd: Vec<&str> = printed.split('`').nth(1).unwrap().split(' ').collect();
    assert_eq!(cmd[0], "mr");
    let listed = mr(&cmd[1..]);
    exit(&listed, 0);
    assert!(out(&listed).contains("for-a-co-signer: For a co-signer"));
    let o = mr(&["procedure", MS1]);
    exit(&o, 64);
    lacks(&err(&o), "ms10tests");
}
