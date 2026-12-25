//! FIX r7-first-hot-child-refuse (errata E113): the rows of TRACE section
//! "FIX r7-first-hot-child-refuse (errata E113)". `--first-hot-child L`
//! beside a given card whose child entry seed L does not derive is refused,
//! exit 8, nothing issued, unless `--accept-disproved-card <set-id>`
//! names that card (owner ruling 2026-11-25, overturning errata E53 R3-5's
//! warn-only reading). Every card and run here is on signet test seeds; no
//! row prints or snapshots seed words.

use crate::m11_common::*;
use crate::m13a_common as c13;
use std::process::Output;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// Seed A's passphrase on the cards minted here (a test value).
const PW: &str = "fr7-pw";

/// The owner-heir preset with `--hot @0 --hot-child A:24` (seed A fills no
/// seat), delta 52,560 blocks, every seat at round `round`, seed A given
/// with `passphrase` (none: "").
fn hot_cr(round: u32, passphrase: &str) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, round);
    }
    if !passphrase.is_empty() {
        c = c.with(&["--passphrase", "1=-"]);
    }
    c
}

/// The set id a run printed.
fn set_id(o: &Output) -> String {
    c13::line_starting(o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned()
}

/// A card minted at round `round` with seed A's passphrase `PW` and
/// `--first-hot-child A` (its hot child is child 24/i of seed A with that
/// passphrase): its strings joined by a space, and its set id.
fn disproving_card(round: u32) -> (String, String) {
    let o = hot_cr(round, PW)
        .with(&["--first-hot-child", "A"])
        .run_in(&format!("{PW}\n{PW}\n{PW}\n{DEV}"));
    code(&o, 0);
    (c13::card_strings(&o).join(" "), set_id(&o))
}

/// A card with no hot child (the owner-heir preset, round 0): its strings
/// joined by a space, and its set id.
fn plain_card() -> (String, String) {
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .run();
    code(&o, 0);
    (c13::card_strings(&o).join(" "), set_id(&o))
}

/// `c` with each of `cards` given as `--sibling` in place of the sibling
/// attestation.
fn with_siblings(mut c: c13::Cr, cards: &[&str]) -> c13::Cr {
    c.sibling = cards
        .iter()
        .flat_map(|k| ["--sibling".to_owned(), (*k).to_owned()])
        .collect();
    c
}

/// The refusal for an unaccepted disproving card `id` (seed 1 given with
/// no passphrase).
fn refusal_no_pw(id: &str) -> String {
    format!(
        "mr: `--first-hot-child A` beside set {id}, whose child entry A/24/0 is not seed 1's child: if that card is yours, seed 1 is not its parent or its passphrase is missing: give it with `--passphrase 1=-` (a BIP-85 child depends on its parent's passphrase), and this run would make a child of another seed than that card's; give the right seed and passphrase and drop `--first-hot-child A`, or, if set {id} is not a card of this seed, add `--accept-disproved-card {id}`"
    )
}

/// The warning for an accepted disproving card `id` (seed 1 given with no
/// passphrase).
fn warning_no_pw(id: &str) -> String {
    format!(
        "warning: `--first-hot-child A` with `--accept-disproved-card {id}`: set {id}'s child entry A/24/0 is not seed 1's child: if that card is yours, seed 1 is not its parent or its passphrase is missing (a BIP-85 child depends on its parent's passphrase), and this run makes a child of another seed than that card's, as accepted"
    )
}

/// Exit `want`, `line` as one whole stderr line, and nothing issued: stdout
/// ends with the tip line, the last of the lines every `create` run prints
/// at once before any check (template, privacy, tip; FIX section 2, S1),
/// and holds no set id, card or hot-child line.
fn refused_with(o: &Output, want: i32, line: &str) {
    code(o, want);
    let so = out(o);
    assert!(
        so.lines().last().is_some_and(|l| l.starts_with("tip = ")),
        "stdout goes past the tip line: {}",
        all(o)
    );
    for no in ["set id: ", "card digest: ", "hot child: ", "mr1"] {
        assert!(!so.contains(no), "stdout has {no:?}: {}", all(o));
    }
    let e = err(o);
    assert!(
        e.lines().any(|l| l == line),
        "missing line {line:?} in:\n{e}"
    );
}

#[test]
fn fr7_first_hot_child_beside_disproved_card_refused() {
    // Spec §5c *The history input is mandatory* (E113): seed A given
    // without its passphrase disproves the card; `--first-hot-child A`
    // beside it is refused, exit 8 (E105: a refusal a flag lifts),
    // nothing issued, no passphrase echoed.
    let (card, id) = disproving_card(0);
    let o = with_siblings(hot_cr(1, ""), &[&card])
        .with(&["--first-hot-child", "A"])
        .run_in(DEV);
    refused_with(&o, 8, &refusal_no_pw(&id));
    assert!(!all(&o).contains(PW), "the passphrase is echoed");
    // A wrong passphrase: the "wrong" form, the rest the same.
    let o = with_siblings(hot_cr(1, "fr7-other"), &[&card])
        .with(&["--first-hot-child", "A"])
        .run_in("fr7-other\nfr7-other\nfr7-other\n");
    refused_with(
        &o,
        8,
        &format!(
            "mr: `--first-hot-child A` beside set {id}, whose child entry A/24/0 is not seed 1's child: if that card is yours, seed 1 is not its parent or the passphrase given for it is wrong (a BIP-85 child depends on its parent's passphrase), and this run would make a child of another seed than that card's; give the right seed and passphrase and drop `--first-hot-child A`, or, if set {id} is not a card of this seed, add `--accept-disproved-card {id}`"
        ),
    );
    assert!(!all(&o).contains("fr7-other"), "the passphrase is echoed");
}

#[test]
fn fr7_accept_disproved_card_runs_with_warning() {
    // E113: `--accept-disproved-card <id>` naming the disproving card lets
    // the run go on as before, with the warning in its accepted form (no
    // "stop and check"); the 32-bit prefix, in capitals, names it too.
    let (card, id) = disproving_card(0);
    for v in [id.clone(), id[..8].to_ascii_uppercase()] {
        let o = with_siblings(hot_cr(1, ""), &[&card])
            .with(&["--first-hot-child", "A", "--accept-disproved-card", &v])
            .run_in(DEV);
        code(&o, 0);
        let e = err(&o);
        assert!(e.lines().any(|l| l == warning_no_pw(&id)), "{e}");
        lacks(&o, "stop and check seed 1 and its passphrase");
        has(&o, &format!("set {id} given on other origin paths"));
        lacks(&o, &format!("set {id} given as seed A's hot-child history"));
    }
}

#[test]
fn fr7_two_disproved_cards_each_accepted() {
    // E113: every disproving card needs its own value; the refusal names
    // the first one not named, in the order the cards were given.
    let (c0, id0) = disproving_card(0);
    let (c2, id2) = disproving_card(2);
    assert_ne!(id0, id2);
    let run = |accept: &[&str]| {
        let mut c = with_siblings(hot_cr(1, ""), &[&c0, &c2]).with(&["--first-hot-child", "A"]);
        for v in accept {
            c = c.with(&["--accept-disproved-card", v]);
        }
        c.run_in(DEV)
    };
    refused_with(&run(&[]), 8, &refusal_no_pw(&id0));
    refused_with(&run(&[&id0]), 8, &refusal_no_pw(&id2));
    refused_with(&run(&[&id2]), 8, &refusal_no_pw(&id0));
    let o = run(&[&id0, &id2]);
    code(&o, 0);
    let e = err(&o);
    let w0 = e.lines().position(|l| l == warning_no_pw(&id0));
    let w2 = e.lines().position(|l| l == warning_no_pw(&id2));
    assert!(w0.is_some() && w2.is_some() && w0 < w2, "{e}");
}

#[test]
fn fr7_accept_disproved_card_needs_first_hot_child() {
    // E113: the flag without `--first-hot-child` is refused, with or
    // without `--hot-child`, exit 2 (an invalid input), nothing issued.
    let (card, id) = disproving_card(0);
    // With the right passphrase the card is the history: no attestation.
    let o = with_siblings(hot_cr(1, PW), &[&card])
        .with(&["--accept-disproved-card", &id])
        .run_in(&format!("{PW}\n{PW}\n{PW}\n{DEV}"));
    refused_with(
        &o,
        2,
        &format!(
            "mr: `--accept-disproved-card {id}` needs `--first-hot-child`: it accepts a given card that disproves the parent `--first-hot-child` attests, and this run has none: drop `--accept-disproved-card`"
        ),
    );
    // No hot child at all.
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .with(&["--accept-disproved-card", "0123456789abcdef"])
        .run();
    refused_with(
        &o,
        2,
        "mr: `--accept-disproved-card 0123456789abcdef` needs `--first-hot-child`: it accepts a given card that disproves the parent `--first-hot-child` attests, and this run has none: drop `--accept-disproved-card`",
    );
}

#[test]
fn fr7_accept_disproved_card_not_given_refused() {
    // E113: a value naming no given card, and a malformed value, are
    // refused, exit 2 (an invalid input), nothing issued.
    let o = hot_cr(1, "")
        .with(&[
            "--first-hot-child",
            "A",
            "--accept-disproved-card",
            "0123456789abcdef",
        ])
        .run_in(DEV);
    refused_with(
        &o,
        2,
        "mr: `--accept-disproved-card 0123456789abcdef` names a card that is not given: it accepts only a card given as `--sibling` or `--bundle-card`",
    );
    let o = hot_cr(1, "")
        .with(&["--first-hot-child", "A", "--accept-disproved-card", "12345"])
        .run_in(DEV);
    refused_with(
        &o,
        2,
        "mr: `--accept-disproved-card` value 1: not a set id (16 hex digits) or its 32-bit prefix (8)",
    );
}

#[test]
fn fr7_accept_disproved_card_not_disproved_refused() {
    // E113: a value naming a given card that seed A does not disprove (here
    // a card with no hot child) is refused, alone and beside the disproving
    // card once that one is accepted (exit 2); an unaccepted disproving
    // card is named first (exit 8).
    let (card, id) = disproving_card(0);
    let (plain, pid) = plain_card();
    let not_disproved = format!(
        "mr: `--accept-disproved-card {pid}`: set {pid} is not disproved by seed A: the flag names only a given card whose child entry names a child of seed A that seed A does not derive; drop `--accept-disproved-card {pid}`"
    );
    let o = with_siblings(hot_cr(1, ""), &[&plain])
        .with(&["--first-hot-child", "A", "--accept-disproved-card", &pid])
        .run_in(DEV);
    refused_with(&o, 2, &not_disproved);
    let o = with_siblings(hot_cr(1, ""), &[&card, &plain])
        .with(&["--first-hot-child", "A", "--accept-disproved-card", &pid])
        .run_in(DEV);
    refused_with(&o, 8, &refusal_no_pw(&id));
    let o = with_siblings(hot_cr(1, ""), &[&card, &plain])
        .with(&[
            "--first-hot-child",
            "A",
            "--accept-disproved-card",
            &id,
            "--accept-disproved-card",
            &pid,
        ])
        .run_in(DEV);
    refused_with(&o, 2, &not_disproved);
}

#[test]
fn fr7_remint_note_names_accept_disproved_card() {
    // E113, spec §7 kit notes: the re-mint note's hot-child item names the
    // value as given, after the run's other history values.
    let (card, id) = disproving_card(0);
    let o = with_siblings(hot_cr(1, ""), &[&card])
        .with(&["--first-hot-child", "A", "--accept-disproved-card", &id])
        .run_in(DEV);
    code(&o, 0);
    let n = out(&o)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint note: {}", all(&o)))
        .to_owned();
    assert!(
        n.contains(&format!(
            ": re-mint with `--first-hot-child A`, `--accept-disproved-card {id}`, the cards given as `--sibling` or `--bundle-card`, never a later card"
        )),
        "{n}"
    );
}

#[test]
fn fr7_accept_disproved_card_help() {
    // E113: `create` and `upgrade` list the flag; `verify` does not take it
    // (exit 64, a parser error).
    for verb in ["create", "upgrade"] {
        let o = mr(&[verb, "--help"]);
        code(&o, 0);
        let t = out(&o);
        let at = t
            .find("--accept-disproved-card <set-id>")
            .unwrap_or_else(|| panic!("{verb}: no flag in:\n{t}"));
        let rest: String = t[at..].split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            rest.starts_with("--accept-disproved-card <set-id> Accept, beside `--first-hot-child`, a given card whose child entry the parent does not derive (its set id or 32-bit prefix)"),
            "{verb}: {rest}"
        );
    }
    let o = mr(&["verify", "--help"]);
    code(&o, 0);
    assert!(!out(&o).contains("--accept-disproved-card"));
}

#[test]
fn fr7_accept_disproved_card_r2_before_r3() {
    let o = hot_cr(1, "")
        .with(&["--accept-disproved-card", "0123456789abcdef"])
        .run_in(DEV);
    refused_with(
        &o,
        2,
        "mr: `--accept-disproved-card 0123456789abcdef` needs `--first-hot-child`: it accepts a given card that disproves the parent `--first-hot-child` attests, and this run has none: drop `--accept-disproved-card`",
    );
}

#[test]
fn record_mint_cannot_accept_a_card_not_disproved() {
    let (plain, id) = plain_card();
    let o = with_siblings(crate::pr45_build::oh_record(0), &[&plain])
        .with(&["--accept-disproved-card", &id])
        .run_in(DEV);
    code(&o, 2);
    assert!(
        all(&o).contains(&format!("set {id} is not disproved by seed A")),
        "{}",
        all(&o)
    );
}

#[test]
fn accept_disproved_conflicts_with_addendum() {
    use clap::Parser;
    let (plain, id) = plain_card();
    let result = mr_cli::Cli::try_parse_from([
        "mr",
        "create",
        "--addendum-to",
        &plain,
        "--accept-disproved-card",
        &id,
    ]);
    assert!(
        matches!(result,Err(ref e) if e.kind()==clap::error::ErrorKind::ArgumentConflict && e.to_string().contains("--accept-disproved-card"))
    );
}
