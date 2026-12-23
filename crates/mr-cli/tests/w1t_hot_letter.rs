//! W1T build item 3 (spec §T19.1, plan S3): `--hot-record` takes the child's
//! letter `<C>` (A ... P) in place of its word 1. Each test is one TRACE row;
//! the function name is the row's name. Each runs the real `mr` binary.
//!
//! Every seed is a public test seed; no test prints a seed word. A hot
//! child's words are derived here only to read its word 1 and its public
//! record.

use crate::m11_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;
use mr_codec::seeds::Seed;

/// ST-MR-01 (spec §T16): `create`'s `--hot-record` usage reason.
const ST_MR_01: &str = "not `LETTER/12/I=CHILD` or `LETTER/24/I=CHILD` (letter A … P, I 0 … 15 with no leading zero, CHILD the child's letter A … P or its word 1)";

/// ST-MR-02: `verify`'s `--hot-record` usage reason.
const ST_MR_02: &str = "not `LETTER/12/I` or `LETTER/24/I`, with `=CHILD` or without (letter A … P, I 0 … 15 with no leading zero, CHILD the child's letter A … P or its word 1)";

/// Child 24/0 of seed A.
fn child() -> Seed {
    SeedSpec::tag(0, m13a_common::TAG)
        .seed()
        .expect("seed")
        .bip85_child(ChildLength::Words24, 0)
        .expect("child")
}

/// The child's word 1.
fn word1() -> String {
    child()
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned()
}

/// The child's letter, `A` ... `P`.
fn letter() -> String {
    char::from(b'A' + child().letter()).to_string()
}

/// The child's `--hot-key` records: its four accounts and the seat path.
fn hot_records(path: &str) -> Vec<String> {
    let coin = mr_codec::Network::Testnet.coin_type();
    [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([path.to_owned()])
        .map(|p| c13::record_of(&child(), &p, mr_codec::Network::Testnet))
        .collect()
}

/// `mr create` of the owner-heir hot card with `--hot-record A/24/0=<value>`.
fn create_with(value: &str) -> Output {
    let c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let mut a: Vec<String> = vec![
        "--hot-record".into(),
        format!("A/24/0={value}"),
        "--hot-key".into(),
    ];
    a.extend(hot_records(&c.path(0)));
    a.extend(["--hot-parent-passphrase".into(), "no".into()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    c.with(&refs).run_in("Alice's phone\n")
}

/// `mr verify` of `card`, parentage form, with seeds A and B and
/// `--hot-record A/24/0<tail>`.
fn verify_with(card: &[String], tail: &str) -> Output {
    let c = c13::Cr::preset("owner-heir").hot_seat(0);
    let seeds = seeds_arg(&[
        &SeedSpec::tag(0, m13a_common::TAG),
        &SeedSpec::tag(1, m13a_common::TAG),
    ]);
    let rec = format!("A/24/0{tail}");
    let mut a = args(
        "verify",
        card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &seeds,
            "--hot-record",
            &rec,
            "--hot-key",
        ],
    );
    a.extend(hot_records(&c.path(0)));
    a.extend(["--hot-parent-passphrase", "no", "--first-hot-child", "A"].map(str::to_owned));
    c13::run_with_stdin(&a, "\n")
}

#[test]
fn ms_w1t_hot_record_letter_form() {
    let by_word = create_with(&word1());
    code(&by_word, 0);
    let by_letter = create_with(&letter());
    code(&by_letter, 0);
    assert_eq!(
        c13::card_strings(&by_letter),
        c13::card_strings(&by_word),
        "the same card strings"
    );
    let k = letter();
    has(
        &by_letter,
        &format!(
            "hot child 24/0's letter {k} comes from the letter given in `--hot-record` alone, which no online check can confirm: the closing sitting's `mr verify --hot-record` with seed A checks it"
        ),
    );
    has(
        &by_word,
        &format!(
            "hot child 24/0's letter {k} comes from the word given in `--hot-record` alone, which no online check can confirm: the closing sitting's `mr verify --hot-record` with seed A checks it"
        ),
    );
}

#[test]
fn ms_w1t_hot_record_bad_child() {
    let o = create_with("Q");
    code(&o, 2);
    has(&o, ST_MR_01);
    let o = create_with("b");
    code(&o, 2);
    has(&o, "its word is not in the BIP-39 English list");
}

#[test]
fn ms_w1t_verify_hot_record_letter() {
    let (card, _) = {
        let o = create_with(&word1());
        code(&o, 0);
        (c13::card_strings(&o), o)
    };
    let o = verify_with(&card, &format!("={}", letter()));
    code(&o, 0);
    has(&o, "verify: passed for hot child 24/0's parentage");
    let o = verify_with(&card, "=Q");
    code(&o, 2);
    has(&o, ST_MR_02);
}
