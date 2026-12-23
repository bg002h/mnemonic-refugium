//! Spec PR 58 build (phase JF7, errata E57 "Spec PR 58 build"): the CLI
//! rows of §3 *Card length*, build readings of PR 55, item 5 (a): the
//! refusals of a string over 93 symbols after `mr1` and under 13 gain the
//! count of characters, `mr1` included, and the kit-line pointer, in every
//! verb that reads a card and in `repair`. Each test is one TRACE row; the
//! function name is the row's name.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use m11_common::*;
use m12_common::export_tip;
use m13a_common as c13;

/// The kit-line pointer, after "and with " (spec §3 *Card length*).
const POINTER: &str = "the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)";

const OH6: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// A chunked card with a string of 96 characters, `mr1` included (a full
/// chunk: 93 symbols after it), and that string's place: the owner-heir
/// card with 30 slots (`--far-slot`, and since the late-unlock rule
/// `--accept-late-unlock`). (Fold I: `create`'s room of 16
/// slots writes the shape table, so the A+B fold's 31-slot card no longer
/// fills two chunks exactly; one row fewer does.)
fn full_chunk() -> (Vec<String>, String) {
    let text: String = (1..=29).fold(String::new(), |mut t, k| {
        t.push_str(&format!("keep shift:{k}\n"));
        t
    });
    let f = scratch(&format!("jf7-s58-rows-{}.rows", std::process::id()), &text);
    let o = c13::Cr::new(OH6)
        .with(&["--delta-blocks", "52560"])
        .table(&["--slots", &f])
        .with(&["--far-slot", "--accept-late-unlock"])
        .run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = card
        .iter()
        .find(|s| s.chars().count() == 96)
        .unwrap_or_else(|| {
            panic!(
                "no 96-character string: {:?}",
                card.iter().map(|s| s.len()).collect::<Vec<_>>()
            )
        })
        .clone();
    (card, s)
}

/// `card` with its string `old` typed as `new`.
fn swap(card: &[String], old: &str, new: &str) -> Vec<String> {
    card.iter()
        .map(|x| if x == old { new.to_owned() } else { x.clone() })
        .collect()
}

/// A single-string card.
fn one_string() -> String {
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert_eq!(card.len(), 1);
    card[0].clone()
}

/// `s` in groups of 4 after its `mr1`, joined by `sep`, as engraved.
fn grouped(s: &str, sep: &str) -> String {
    let (head, data) = s.split_at(3);
    let groups: Vec<String> = data
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap().to_owned())
        .collect();
    format!("{head}{}", groups.join(sep))
}

/// The over-93 refusal's tail, "<N>" being the string's characters.
fn added_tail(n: usize) -> String {
    format!(
        "; the string has {n} characters, `mr1` included: a character added makes a string too long, and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with {POINTER}"
    )
}

/// The under-13 refusal's tail.
fn short_tail(n: usize) -> String {
    format!(
        "; the string has {n} characters, `mr1` included, fewer than any card string has: check that the whole string was given, in one argument or quoted whole, and compare it with {POINTER}"
    )
}

#[test]
fn jf7_s58_a_over_93_names_the_count_in_every_reader() {
    // A full chunk (96 characters) with a character added meets the
    // string layer's refusal before its checksum is read: it names the
    // data part's count ("94 symbols after mr1") and now the string's
    // (97, `mr1` included) and the kit-line pointer, in `decode`,
    // `verify`, `units`.
    let (card, s) = full_chunk();
    let typed = swap(&card, &s, &format!("{s}q"));
    for verb in ["decode", "verify", "units"] {
        let r = mr(&args(verb, &typed, &["--network", "testnet"]));
        code(&r, 2);
        has(&r, "the string has 94 symbols after mr1");
        has(&r, &added_tail(97));
    }
}

#[test]
fn jf7_s58_a_over_93_in_repair_keeps_its_own_verb() {
    // In `repair` the tail reads the same, "`mr repair` cannot correct it"
    // included (it names the verb that refuses), exit 2.
    let (card, s) = full_chunk();
    let typed = swap(&card, &s, &format!("{s}q"));
    let r = mr(&args("repair", &typed, &["--network", "testnet"]));
    code(&r, 2);
    has(&r, "the string has 94 symbols after mr1");
    has(&r, &added_tail(97));
}

#[test]
fn jf7_s58_a_over_93_typed_in_groups_counts_its_characters_only() {
    // The same string typed in groups of 4 with spaces or hyphens: 97
    // again, the separators not counted.
    let (card, s) = full_chunk();
    let long = format!("{s}q");
    for sep in [" ", "-"] {
        let typed = swap(&card, &s, &grouped(&long, sep));
        for verb in ["decode", "repair"] {
            let r = mr(&args(verb, &typed, &["--network", "testnet"]));
            code(&r, 2);
            has(&r, &added_tail(97));
        }
    }
}

#[test]
fn jf7_s58_a_over_93_export_card_value_the_same_way() {
    // One count for every reader: an `export --card` value.
    let (_, s) = full_chunk();
    let fx = Fx::new(OH6);
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), format!("{s}q")]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 2);
    has(&o, &added_tail(97));
}

#[test]
fn jf7_s58_a_under_13_names_the_count_in_decode_and_repair() {
    // A one-string card cut to 12 symbols after `mr1` (15 characters).
    let cut = one_string()[..15].to_owned();
    for verb in ["decode", "repair"] {
        let r = mr(&[verb, &cut, "--network", "testnet"]);
        code(&r, 2);
        has(&r, "the string has 12 symbols after mr1");
        has(&r, &short_tail(15));
    }
}

#[test]
fn jf7_s58_a_mr1_and_a_separator_takes_the_under_13_tail() {
    // `mr1-` is no lone `mr1` (the check trims whitespace only): "0
    // symbols after mr1" with the tail, <N> 3, in `decode` and as an
    // `export --card` value.
    let r = mr(&["decode", "mr1-", "--network", "testnet"]);
    code(&r, 2);
    has(&r, "the string has 0 symbols after mr1");
    has(&r, &short_tail(3));
    let fx = Fx::new(OH6);
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), "mr1-".into()]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 2);
    has(&o, "the string has 0 symbols after mr1");
    has(&o, &short_tail(3));
}

#[test]
fn jf7_s58_a_a_lone_mr1_keeps_its_own_refusal() {
    // A lone `mr1` is refused as itself, with no count tail, in `decode`
    // and in `repair` (re-check r1 M1: `repair` gave the under-13 tail).
    for verb in ["decode", "repair"] {
        let r = mr(&[verb, "mr1", "--network", "testnet"]);
        code(&r, 2);
        has(&r, "is `mr1` alone");
        lacks(&r, "characters, `mr1` included");
    }
}

#[test]
fn jf7_s58_a_over_93_create_sibling_value_the_same_way() {
    // Re-check r1 M2: `create --sibling` reads its card as every reader
    // does, with the count and the pointer (a guard: built at GREEN).
    let (_, s) = full_chunk();
    let mut c = c13::Cr::new(OH6);
    c.sibling = vec!["--sibling".into(), format!("{s}q")];
    let o = c.run();
    code(&o, 2);
    has(&o, "`--sibling` value 1");
    has(&o, &added_tail(97));
}
