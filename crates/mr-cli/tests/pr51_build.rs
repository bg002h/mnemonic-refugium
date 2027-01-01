//! Spec PR 51 ("Build readings of PRs 45 and 47, Q1 to Q19", §4 status
//! entry and its Build impact) at the CLI: the parentage form takes seed
//! L's passphrase (item 1), by the terminal prompt, twice, or by
//! `--passphrase`; the mint's `--hot-parent-passphrase yes` refusal is
//! retired; and the rows pinning the adopted texts (items 6, 10, 17, 18
//! and 19). Each test is one TRACE row (its name is the row's).
//!
//! Every seed is a public test seed (`m13a_common`); the passphrase below
//! is a test value. No assertion prints stdin: a failing row shows `mr`'s
//! output only, which never carries the passphrase.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;
use mr_codec::seeds::Seed;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// Seed A's test passphrase.
const PW: &str = "pr51-pass";

/// The prompt's first question, its second, and a no-seat parent's
/// second asking after `--passphrase` (stderr).
const Q1: &str = "seed A's passphrase, the hot child's parent's:";
const Q2: &str = "seed A's passphrase, typed a second time:";
const Q_AGAIN: &str = "seed A, the hot child's parent, fills no seat, so nothing on the card checks its passphrase: type it again:";

const DIFFERS: &str =
    "seed A's passphrase, typed a second time, differs from the first: give it again";
const NONE_GIVEN: &str = "seed A's passphrase was asked for on stdin, and none was given";
const MISMATCH: &str = "`--hot-parent-passphrase yes` does not match seed A as given here (without a passphrase): give seed A as the child was made from it";

/// Seed A with [`PW`].
fn seed_a_pw() -> Seed {
    SeedSpec::with_passphrase(0, m13a_common::TAG, PW)
        .seed()
        .expect("seed")
}

/// Child 24/`i` of `parent`.
fn child_of(parent: &Seed, i: u32) -> Seed {
    parent.bip85_child(ChildLength::Words24, i).expect("child")
}

/// A child's word 1.
fn word1(child: &Seed) -> String {
    child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned()
}

/// The first index whose child of seed A with [`PW`] has a letter other
/// than A and B (the card's seats).
fn index() -> u32 {
    (0..16)
        .find(|&i| ![0, 1].contains(&child_of(&seed_a_pw(), i).letter()))
        .expect("a free index")
}

/// The owner-heir preset with `--hot @0 --hot-child A:24`, seed A filling
/// no seat, seed B the heir's (typed @1).
fn oh_hot() -> Cr {
    Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[1])
        .with(&["--hot", "@0", "--hot-child", "A:24"])
}

/// The four account paths and the hot seat's.
fn record_paths(c: &Cr) -> Vec<String> {
    let coin = c.network.coin_type();
    let mut p: Vec<String> = [86, 84, 49, 44]
        .iter()
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .collect();
    p.push(c.path(0));
    p
}

/// `--first-hot-child A`, unless `extra` retires a child (which the
/// attestation contradicts).
fn first_hot_child(extra: &[&str]) -> Vec<String> {
    if extra.contains(&"--retire-child") {
        Vec::new()
    } else {
        vec!["--first-hot-child".to_owned(), "A".to_owned()]
    }
}

/// A record mint of child A/24/`i` of seed A with [`PW`],
/// `--hot-parent-passphrase yes`, `--first-hot-child A` (see
/// [`first_hot_child`]), and `extra`.
fn mint_yes(i: u32, extra: &[&str]) -> Output {
    mint_of(&seed_a_pw(), i, extra)
}

/// [`mint_yes`] for seed A as `parent`.
fn mint_of(parent: &Seed, i: u32, extra: &[&str]) -> Output {
    let c = oh_hot();
    let child = child_of(parent, i);
    let mut a = first_hot_child(extra);
    a.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ]);
    for p in record_paths(&c) {
        a.push(record_of(&child, &p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "yes".to_owned()]);
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in(DEV);
    ok(&o);
    o
}

/// `--seeds` of the m13a test seeds of these letters (no passphrase).
fn seeds_of_letters(letters: &[u8]) -> String {
    let specs: Vec<SeedSpec> = letters
        .iter()
        .map(|l| SeedSpec::tag(*l, m13a_common::TAG))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    seeds_arg(&refs)
}

/// The sitting's arguments for a card from [`mint_yes`] (child index
/// `i`), seeds `seeds`, `--hot-parent-passphrase yes` and `extra`.
fn sitting(card: &[String], i: u32, seeds: &str, extra: &[&str]) -> Vec<String> {
    let c = oh_hot();
    let child = child_of(&seed_a_pw(), i);
    let mut a = vec!["verify".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(["--network".to_owned(), "testnet".to_owned()]);
    if !seeds.is_empty() {
        a.extend(["--seeds".to_owned(), seeds.to_owned()]);
    }
    a.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    for p in record_paths(&c) {
        a.push(record_of(&child, &p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "yes".to_owned()]);
    a.extend(first_hot_child(extra));
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    a
}

/// A minted card from [`mint_yes`] and its child index.
fn card() -> (Vec<String>, u32) {
    let i = index();
    (card_strings(&mint_yes(i, &[])), i)
}

/// How many times stderr asks `q`.
fn asked(o: &Output, q: &str) -> usize {
    err(o).matches(q).count()
}

/// Asserts a check that said no (exit 1, errata E105) whose stderr holds
/// `text`.
#[track_caller]
fn no(o: &Output, text: &str) {
    code(o, 1);
    has(o, text);
}

/// Asserts a refusal (exit 2, errata E105) whose stderr holds `text`.
#[track_caller]
fn refused(o: &Output, text: &str) {
    code(o, 2);
    has(o, text);
}

/// [`refused`] for a verdict: the seed does not match what the record says
/// (errata E105: a comparison, 1).
#[track_caller]
fn refused_no(o: &Output, text: &str) {
    code(o, 1);
    has(o, text);
}

/// Asserts the run passed the parentage check.
#[track_caller]
fn passed(o: &Output, i: u32) {
    ok(o);
    has(
        o,
        &format!("verify: passed for hot child 24/{i}'s parentage"),
    );
    has(
        o,
        &format!(
            "seed A, with its passphrase, has master fingerprint {}: add this line to the creator's kit notes",
            seed_a_pw().master_fingerprint()
        ),
    );
}

// ---------------------------------------------------------------------
// Item 1: the mint with `--hot-parent-passphrase yes`.
// ---------------------------------------------------------------------

#[test]
fn pr51_record_mint_passphrase_yes_mints() {
    // Spec §5c *Passphrased parents*, §7 `create` (item 1): the refusal is
    // retired; the closing checklist's parentage step carries `yes`, the
    // seeds clause and the prompt-first gloss.
    let i = index();
    let o = mint_yes(i, &[]);
    let step = line_starting(
        &o,
        &format!(
            "  - before the first deposit, check hot child 24/{i}'s parentage with seed A at a sitting"
        ),
    );
    assert!(
        step.contains(" --hot-parent-passphrase yes --first-hot-child A` ("),
        "{step}"
    );
    assert!(
        step.ends_with(" (MR1_CARD this card; SEEDS_YOU_HOLD, typed at its seeds prompt, seed A and every other seed your role lists that has no passphrase of its own, one seed per line, a seed with its own passphrase given by its seat's plate or record in `--keys`; KEY_1, KEY_2 and so on the plate or record of each seat your kit holds one for, the hot seat's mk1 plate included, one quoted value each; give seed A's passphrase when `mr` asks for it, twice; if it begins or ends with a space, add `--passphrase-exact`)"),
        "{step}"
    );
    assert!(!all(&o).contains(PW), "the passphrase is never printed");
}

#[test]
fn pr51_checklist_gloss_no_has_no_passphrase_clause() {
    // Item 1: with `no`, the seeds clause and no passphrase gloss.
    let c = oh_hot();
    let child = child_of(&seed_a_pw(), index());
    let i = index();
    let mut a = vec![
        "--first-hot-child".to_owned(),
        "A".to_owned(),
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ];
    for p in record_paths(&c) {
        a.push(record_of(&child, &p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in(DEV);
    ok(&o);
    let step = line_starting(&o, "  - before the first deposit, check hot child");
    assert!(
        step.ends_with("SEEDS_YOU_HOLD, typed at its seeds prompt, seed A and every other seed your role lists that has no passphrase of its own, one seed per line, a seed with its own passphrase given by its seat's plate or record in `--keys`; KEY_1, KEY_2 and so on the plate or record of each seat your kit holds one for, the hot seat's mk1 plate included, one quoted value each)"),
        "{step}"
    );
    assert!(!step.contains("`--passphrase"), "{step}");
}

/// A record mint of a hot child of seed A with parent passphrase `pw`, and
/// its closing checklist's parentage step as printed with only the
/// placeholders filled: the command's arguments, the child index, seed A's
/// fingerprint with `pw` and the step's line.
fn printed_parentage(pw: &str) -> (Vec<String>, u32, String, String) {
    let parent = SeedSpec::with_passphrase(0, m13a_common::TAG, pw)
        .seed()
        .expect("seed");
    // A child whose letter is neither seat's (A, B).
    let i = (0..16)
        .find(|&i| ![0, 1].contains(&child_of(&parent, i).letter()))
        .expect("a free index");
    let fp = parent.master_fingerprint().to_string();
    let minted = mint_of(&parent, i, &["--hot-parent-fp", &fp]);
    let card = card_strings(&minted);
    let step = line_starting(&minted, "  - before the first deposit, check hot child");
    let cmd = step.split('`').nth(1).expect("the command");
    let mut v: Vec<String> = Vec::new();
    for w in &crate::jf8_pr64::sh_words(cmd).expect("words")[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            // At the seeds prompt: seed A, the one the creator holds.
            "-" if v.last().map(String::as_str) == Some("--seeds") => {
                v.push(seeds_of_letters(&[0]));
            }
            "KEY_1" => v.push(oh_hot().record(1)),
            "KEY_2" => {}
            _ => v.push(w.clone()),
        }
    }
    (v, i, fp, step)
}

/// The flag `text` says to add for a passphrase with a space at an end.
fn named_flag(text: &str) -> String {
    text.split_once("if it begins or ends with a space, add `")
        .and_then(|(_, t)| t.split('`').next())
        .unwrap_or_else(|| panic!("the text names no flag:\n{text}"))
        .to_owned()
}

#[test]
fn edge_space_checklist_parentage_step_runs() {
    // Errata E196: the closing checklist's parentage step types no seed
    // itself, so its gloss says when to add the flag. Run what is printed:
    // the step with only its placeholders filled, then, for a passphrase
    // with a space at an end, with the flag the gloss names.
    for (pw, edge) in [("pr51-pass ", true), (" pr51-pass", true), (PW, false)] {
        let (mut v, i, fp, step) = printed_parentage(pw);
        let typed = format!("{pw}\n{pw}\n");
        let pass = format!("verify: passed for hot child 24/{i}'s parentage");
        let mut o = run_with_stdin(&v, &typed);
        if edge {
            no(
                &o,
                "If they are part of the passphrase, give --passphrase-exact",
            );
            no(&o, &format!("not `--hot-parent-fp {fp}`"));
            v.push(named_flag(&step));
            o = run_with_stdin(&v, &typed);
        }
        ok(&o);
        has(&o, &pass);
    }
}

// ---------------------------------------------------------------------
// Item 1: the sitting's prompt and `--passphrase`.
// ---------------------------------------------------------------------

#[test]
fn pr51_sitting_prompt_two_answers_passes() {
    // The prompt asks seed A's passphrase twice, the echo off (a pipe here,
    // read as it is), and the sitting passes. A no-seat parent given by the
    // prompt is asked exactly twice: a third line is never read.
    let (card, i) = card();
    let v = run_with_stdin(
        &sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]),
        &format!("{PW}\n{PW}\n{PW}\n"),
    );
    passed(&v, i);
    // FIX stdio contract D1: run off a terminal, so no question text is
    // printed (the two answers were read all the same: the sitting passed).
    assert_eq!(asked(&v, Q1), 0, "{}", err(&v));
    assert_eq!(asked(&v, Q2), 0, "{}", err(&v));
    assert_eq!(asked(&v, Q_AGAIN), 0, "{}", err(&v));
    assert!(!all(&v).contains(PW));
}

#[test]
fn pr51_sitting_passphrase_by_position_passes() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 2) first.
    // `--passphrase 1=…` (seed A is the first seed given).
    let (card, i) = card();
    let pass = format!("1={PW}");
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[0, 1]),
            &["--passphrase", &pass],
        ),
        &format!("{PW}\n{PW}\n"),
    );
    pp_refused(&v, PW);
}

#[test]
fn pr51_sitting_passphrase_by_letter_passes() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // `--passphrase A=…`, seed A by its letter.
    let (card, i) = card();
    let pass = format!("A={PW}");
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[1, 0]),
            &["--passphrase", &pass],
        ),
        &format!("{PW}\n"),
    );
    pp_refused(&v, PW);
}

#[test]
fn pr51_sitting_no_seat_parent_once_more_refusals() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // The no-seat parent's one more answer came only after `--passphrase`:
    // with the flag refused, end of input and a differing answer change
    // nothing.
    let (card, i) = card();
    let pass = format!("1={PW}");
    let a = sitting(
        &card,
        i,
        &seeds_of_letters(&[0, 1]),
        &["--passphrase", &pass],
    );
    pp_refused(&run_with_stdin(&a, ""), PW);
    pp_refused(&run_with_stdin(&a, "pr51-other\n"), "pr51-other");
}

#[test]
fn pr51_sitting_prompt_answers_differ_refused() {
    let (card, i) = card();
    let a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    no(&run_with_stdin(&a, &format!("{PW}\npr51-other\n")), DIFFERS);
}

#[test]
fn pr51_sitting_prompt_one_empty_answer_refused() {
    // Review r209 M-2: one empty answer and one not differ.
    let (card, i) = card();
    let a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    no(&run_with_stdin(&a, &format!("{PW}\n\n")), DIFFERS);
    no(&run_with_stdin(&a, &format!("\n{PW}\n")), DIFFERS);
}

#[test]
fn pr51_sitting_prompt_two_empty_answers_refused() {
    // Two empty answers are seed A without a passphrase: step (1)'s
    // mismatch text.
    let (card, i) = card();
    let a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    no(&run_with_stdin(&a, "\n\n"), MISMATCH);
}

#[test]
fn pr51_sitting_prompt_end_of_input_refused() {
    // End of input at the first answer and after it.
    let (card, i) = card();
    let a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    refused(&run_with_stdin(&a, ""), NONE_GIVEN);
    refused(&run_with_stdin(&a, &format!("{PW}\n")), NONE_GIVEN);
}

#[test]
fn pr51_sitting_wrong_passphrase_refused() {
    // A wrong passphrase, the same twice: step (2)'s text (seed A fills no
    // seat, so no fingerprint of step (1) checks it).
    let (card, i) = card();
    let a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    let v = run_with_stdin(&a, "pr51-other\npr51-other\n");
    no(
        &v,
        &format!("hot child 24/{i} of seed A does not match this card and its record: its "),
    );
    has(&v, "first check seed A and its passphrase as typed here");
    // The wrong passphrase, which the sitting was told, is never printed.
    lacks(&v, "pr51-other");
}

#[test]
fn pr51_sitting_passphrase_other_seed_refused_before_prompt() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 2) first.
    // A `--passphrase` for another seed, by position or letter, is refused
    // before any prompt, as every `--passphrase` is.
    let (card, i) = card();
    for value in ["2=pr51-leak-x", "B=pr51-leak-x"] {
        let v = run_with_stdin(
            &sitting(
                &card,
                i,
                &seeds_of_letters(&[0, 1]),
                &["--passphrase", value],
            ),
            &format!("{PW}\n{PW}\n"),
        );
        pp_refused(&v, "pr51-leak-x");
    }
}

#[test]
fn pr51_sitting_passphrase_other_seed_position_refused_before_step_1() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // Review whole-diff-mr-pr51 r1 M-1: the `--passphrase` refusal comes
    // before step (1)'s refusal of a `--hot-key` at a path the record does
    // not use, and no prompt is asked. The value is not echoed.
    let (card, i) = card();
    let extra = record_of(
        &child_of(&seed_a_pw(), i),
        "m/48'/1'/0'/1'",
        Network::Testnet,
    );
    let mut a = sitting(
        &card,
        i,
        &seeds_of_letters(&[0, 1]),
        &["--passphrase", "2=pr51-leak-m1"],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag");
    a.insert(at, extra);
    let v = run_with_stdin(&a, &format!("{PW}\n{PW}\n"));
    pp_refused(&v, "pr51-leak-m1");
    lacks(&v, "a path the record does not use");
}

/// The owner-heir card whose seat @0 is seed A with [`PW`] (so seed A
/// fills a cold seat), a record mint of child A/24/`i` with
/// `--hot-parent-passphrase yes` and seed A's fingerprint as the field.
fn seated_card() -> (Vec<String>, u32) {
    let i = index();
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[1]);
    c.owners[0] = SeedSpec::with_passphrase(0, m13a_common::TAG, PW);
    let child = child_of(&seed_a_pw(), i);
    let mut a = vec![
        "--hot-child".to_owned(),
        "A:24".to_owned(),
        "--first-hot-child".to_owned(),
        "A".to_owned(),
        "--hot-parent-fp".to_owned(),
        seed_a_pw().master_fingerprint().to_string(),
        "--hot-record".to_owned(),
        format!("A/24/{i}={}", word1(&child)),
        "--hot-key".to_owned(),
    ];
    for p in &record_paths(&c)[..4] {
        a.push(record_of(&child, p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "yes".to_owned()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in(DEV);
    ok(&o);
    (card_strings(&o), i)
}

/// The sitting's arguments for a [`seated_card`] with `extra` after them,
/// the card's seed A given without its passphrase and seed B.
fn seated_sitting(card: &[String], i: u32, extra: &[&str]) -> Vec<String> {
    let mut a = sitting(card, i, &seeds_of_letters(&[0, 1]), extra);
    // No hot seat: the record's keys are the four accounts' only, and
    // `sitting` gives five.
    let last = a.iter().rposition(|x| x.starts_with('[')).expect("record");
    a.remove(last);
    a
}

#[test]
fn pr51_sitting_seated_seed_l_by_passphrase_not_asked_again() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 2) first.
    // A seed A that fills a cold seat, given `--passphrase A=…`: refused
    // like every `--passphrase`.
    let (card, i) = seated_card();
    let pass = format!("A={PW}");
    let v = run_with_stdin(&seated_sitting(&card, i, &["--passphrase", &pass]), "");
    pp_refused(&v, PW);
}

#[test]
fn pr51_sitting_two_passphrases_for_seed_l_refused() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // Seed A given a passphrase twice, by letter and by position: refused
    // at the first; neither value is printed.
    let (card, i) = card();
    let by_letter = format!("A={PW}");
    let by_position = "1=pr51-leak-twice";
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[0, 1]),
            &["--passphrase", &by_letter, "--passphrase", by_position],
        ),
        &format!("{PW}\n{PW}\n"),
    );
    pp_refused(&v, "pr51-leak-twice");
    pp_refused(&v, PW);
}

#[test]
fn pr51_sitting_passphrase_with_hot_parent_passphrase_no_mismatch() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // `--passphrase` with `--hot-parent-passphrase no` is refused by the
    // `--passphrase` refusal, not step (1)'s mismatch.
    let (card, i) = card();
    let pass = format!("A={PW}");
    let mut a = sitting(
        &card,
        i,
        &seeds_of_letters(&[0, 1]),
        &["--passphrase", &pass],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "no".to_owned();
    let v = run_with_stdin(&a, "");
    pp_refused(&v, PW);
    lacks(&v, "does not match seed A as given here");
}

// ---------------------------------------------------------------------
// Spec PR 54 ("Build readings of PRs 51 and 52"), item 1: the texts
// ratified, and the rows its Build impact (1) adds.
// ---------------------------------------------------------------------

/// Runs `mr` with `args`, stdin a file holding `stdin`, and returns the
/// output and how many bytes of the file `mr` read (the file's offset after
/// the run: the child shares its open file description).
fn run_with_file_stdin(name: &str, args: &[String], stdin: &str) -> (Output, u64) {
    use std::io::Seek;
    use std::process::{Command, Stdio};
    let (args, stdin) = crate::seeds_stdin::seeds_to_stdin(args, stdin);
    let path = scratch(name, &stdin);
    let f = std::fs::File::open(&path).expect("stdin file");
    let mut mine = f.try_clone().expect("clone");
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(&args)
        .stdin(Stdio::from(f))
        .output()
        .expect("run mr");
    let read = mine.stream_position().expect("offset");
    (o, read)
}

/// The sitting of [`card`] with `--passphrase <value>` and
/// `--hot-parent-passphrase <answer>`.
fn sitting_pass(card: &[String], i: u32, value: &str, answer: &str) -> Vec<String> {
    let mut a = sitting(
        card,
        i,
        &seeds_of_letters(&[0, 1]),
        &["--passphrase", value],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = answer.to_owned();
    a
}

#[test]
fn pr54_sitting_passphrase_with_no_reads_nothing_from_stdin() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 2) first.
    // With `--hot-parent-passphrase no` the `--passphrase` refusal still
    // comes first and nothing is read from stdin (the file's offset stays
    // 0).
    let (card, i) = card();
    let a = sitting_pass(&card, i, &format!("A={PW}"), "no");
    let (v, read) = run_with_file_stdin("pr54_no_unread.txt", &a, "pr54-unread-line\n");
    pp_refused(&v, PW);
    assert_eq!(read, 0, "stdin was read: {}", err(&v));
    lacks(&v, "pr54-unread-line");
}

#[test]
fn pr54_sitting_once_more_question_on_stderr() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // With `yes` and a value, the refusal comes first: no once-more
    // question, nothing read from stdin.
    let (card, i) = card();
    let a = sitting_pass(&card, i, &format!("A={PW}"), "yes");
    let (v, read) = run_with_file_stdin("pr54_once_more.txt", &a, &format!("{PW}\n"));
    pp_refused(&v, PW);
    assert_eq!(read, 0, "stdin was read: {}", err(&v));
}

#[test]
fn pr54_sitting_empty_passphrase_value_is_no_passphrase() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 8) first.
    // An empty `--passphrase` value is refused too (no `=-`), with `yes`
    // and with `no`; nothing is read from stdin.
    let (card, i) = card();
    for answer in ["yes", "no"] {
        let a = sitting_pass(&card, i, "A=", answer);
        let (v, read) = run_with_file_stdin("pr54_empty_value.txt", &a, &format!("{PW}\n"));
        pp_refused(&v, PW);
        lacks(&v, MISMATCH);
        assert_eq!(read, 0, "stdin was read: {}", err(&v));
    }
}

#[test]
fn pr51_sitting_refused_before_prompt_never_prompts() {
    // Review r208 M-2, r209 M-1: a run a check needing no answer refuses
    // is never asked for a secret.
    let (card, i) = card();
    let stdin = format!("{PW}\n{PW}\n");
    // Errata E105: a check that says no is 1, an invalid input 2.
    let quiet = |v: &Output, c: i32| {
        code(v, c);
        assert_eq!(asked(v, Q1), 0, "{}", err(v));
    };
    // `--against`'s (0, 0) check: an md1 this card's member is not.
    let md1 = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .md1()
        .join(" ");
    let v = run_with_stdin(
        &sitting(&card, i, &seeds_of_letters(&[0, 1]), &["--against", &md1]),
        &stdin,
    );
    quiet(&v, 1);
    has(&v, "member (0, 0) does not match the md1 card");
    // A `--hot-key` at a path the record does not use.
    let extra = record_of(
        &child_of(&seed_a_pw(), i),
        "m/48'/1'/0'/1'",
        Network::Testnet,
    );
    let mut a = sitting(&card, i, &seeds_of_letters(&[0, 1]), &[]);
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag");
    a.insert(at, extra);
    let v = run_with_stdin(&a, &stdin);
    quiet(&v, 2);
    has(&v, "a path the record does not use");
    // Seed A given none or twice.
    let want = "seed A, the hot child's parent, must be given once in `--seeds`: the child's own words prove no parentage";
    let v = run_with_stdin(&sitting(&card, i, &seeds_of_letters(&[1]), &[]), &stdin);
    quiet(&v, 2);
    has(&v, want);
    let twice = seeds_arg(&[
        &SeedSpec::tag(0, m13a_common::TAG),
        &SeedSpec::tag(0, "pr51-other"),
        &SeedSpec::tag(1, m13a_common::TAG),
    ]);
    let v = run_with_stdin(&sitting(&card, i, &twice, &[]), &stdin);
    quiet(&v, 2);
    has(&v, want);
    // A card with no child entry.
    let cold = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .run();
    ok(&cold);
    let v = run_with_stdin(
        &sitting(&card_strings(&cold), i, &seeds_of_letters(&[0, 1]), &[]),
        &stdin,
    );
    quiet(&v, 2);
    has(
        &v,
        "this card has no child entry: the parentage form checks the hot child a card names",
    );
}

#[test]
fn pr51_verify_passphrase_without_hot_record_usage() {
    // Review r206 M-1: `--passphrase` without `--hot-record` is a usage
    // error (exit 2) until the card form takes it; the value is not
    // echoed.
    let (card, _) = card();
    let mut a = vec!["verify".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(testnet());
    a.extend(["--passphrase".to_owned(), "1=pr51-secret".to_owned()]);
    let o = mr(&a);
    code(&o, 64);
    has(&o, "required arguments were not provided");
    has(&o, "--hot-record");
    lacks(&o, "pr51-secret");
}

#[test]
fn pr51_per_seed_checklist_line_card_form() {
    // §7 `create`'s per-seed checklist line (review r207 N-2, r208 M-1):
    // only `mr verify`'s card form takes no passphrase.
    let mut c = Cr::new(MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, m13a_common::TAG, PW);
    let plain = SeedSpec::tag(0, m13a_common::TAG);
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in(&format!("{PW}\n{PW}\n"));
    ok(&o);
    has(
        &o,
        "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds",
    );
    lacks(&o, "which `mr verify` cannot take yet");
}

// ---------------------------------------------------------------------
// Items 6, 10, 18 and 19.
// ---------------------------------------------------------------------

#[test]
fn pr51_sitting_prints_no_skip_hint_or_floor() {
    // Item 6: the mint prints the floor's skip; the sitting, given the same
    // history, prints no skip, hint or floor print.
    // The first index above the retired child 24/0 whose letter is free.
    let i = (1..16)
        .find(|&i| ![0, 1].contains(&child_of(&seed_a_pw(), i).letter()))
        .expect("a free index");
    let o = mint_yes(i, &["--retire-child", "A/24/0"]);
    has(
        &o,
        "indexes ≤ 0 of seed A's children, both lengths, skipped",
    );
    let v = run_with_stdin(
        &sitting(
            &card_strings(&o),
            i,
            &seeds_of_letters(&[0, 1]),
            &["--retire-child", "A/24/0"],
        ),
        &format!("{PW}\n{PW}\n"),
    );
    passed(&v, i);
    lacks(&v, "skipped");
    lacks(&v, "`--hot-on`");
}

#[test]
fn pr51_sitting_no_child_entry_refused() {
    // Item 10: the build's text, before step (1).
    let cold = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .run();
    ok(&cold);
    let mut a = sitting(&card_strings(&cold), 0, &seeds_of_letters(&[0, 1]), &[]);
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "no".to_owned();
    refused(
        &run_with_stdin(&a, ""),
        "this card has no child entry: the parentage form checks the hot child a card names",
    );
}

/// A record run on a template typed out of first-appearance order (typed
/// @1, the hot seat, is stored @0; typed @0, seed A's seat, stored @1;
/// typed @2, seed B's, stored @2),
/// child A/24/0's value, `keys`' records, seed A's seat's record with or
/// without its fingerprint, and `extra`.
fn typed_run(keys: &Seed, fingerprints: bool, extra: &[&str]) -> Output {
    let mut c = Cr::new("wsh(or_d(pk(@1),and_v(v:multi(1,@0,@2),after(1260000))))")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,hot", "bob=heir:B"])
        .hot_seat(1);
    c.owners[2] = SeedSpec::tag(1, m13a_common::TAG);
    if !fingerprints {
        // Seed A's seat's record with fingerprint 00000000: no fingerprint
        // known there.
        let r = c.record(0);
        let at = r.find('/').expect("record");
        c.record_over.insert(0, format!("[00000000{}", &r[at..]));
        // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69
        // (1)): at a seat the card declares `00000000` for and does not key,
        // `--word1` lifts nothing: the typed letter needs the consent.
        c.extra
            .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    }
    let hot_path = c.path(1);
    let a_seed = SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed");
    let child = child_of(&a_seed, 0);
    let coin = c.network.coin_type();
    let b_seed = SeedSpec::tag(1, m13a_common::TAG).seed().expect("seed");
    let mut a = vec![
        "--word1".to_owned(),
        format!("@0={}", a_seed.word1()),
        "--word1".to_owned(),
        format!("@2={}", b_seed.word1()),
        "--hot".to_owned(),
        "@1".to_owned(),
        "--hot-child".to_owned(),
        "A:24".to_owned(),
        "--first-hot-child".to_owned(),
        "A".to_owned(),
        "--hot-record".to_owned(),
        format!("A/24/0={}", word1(&child)),
        "--hot-key".to_owned(),
    ];
    for p in [86, 84, 49, 44] {
        a.push(record_of(keys, &format!("m/{p}'/{coin}'/0'"), c.network));
    }
    a.push(record_of(keys, &hot_path, c.network));
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    c.with(&refs).run_in(DEV)
}

#[test]
fn pr51_record_texts_typed_seat_numbers() {
    // Item 18: in `create`, the record run's texts name this card's seat of
    // letter A "seat @1 (typed @0)": spec PR 47's refusal and warning, and
    // check (f)'s refusal.
    let a_seed = SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed");
    let fa = a_seed.master_fingerprint().to_string();
    let child = child_of(&a_seed, 0);
    refused(
        &typed_run(&child, true, &[]),
        "this card has seat @1 (typed @0) of letter A, the hot child's parent's letter: give `--hot-parent-fp <fp>`",
    );
    let o = typed_run(&child, false, &["--hot-parent-fp", &fa]);
    has(
        &o,
        "warning: seat @1 (typed @0) has letter A, the hot child's parent's, but no fingerprint known here",
    );
    refused(
        &typed_run(&a_seed, true, &["--hot-parent-fp", &fa]),
        &format!(
            "the record's fingerprint {fa} is seat @1 (typed @0)'s (seed A): these keys are seed A's, not child 24/0 of seed A"
        ),
    );
}

#[test]
fn pr51_verify_sibling_keys_without_hot_record_usage() {
    // Item 19: `--sibling-keys` without `--hot-record` is a usage error
    // (exit 2) with clap's missing-argument text, beside a positive
    // control that parses.
    let (card, i) = card();
    let key = record_of(
        &child_of(&seed_a_pw(), i),
        &oh_hot().path(0),
        Network::Testnet,
    );
    let mut a = vec!["verify".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(testnet());
    a.extend(["--sibling-keys".to_owned(), key.clone()]);
    let o = mr(&a);
    code(&o, 64);
    has(&o, "the following required arguments were not provided");
    has(&o, "--hot-record");
    // The control: the card form alone parses (exit 0 or 1, never 2).
    let mut b = vec!["verify".to_owned()];
    b.extend(card.iter().cloned());
    b.extend(testnet());
    let o = mr(&b);
    assert_ne!(o.status.code(), Some(2), "{}", err(&o));
}

#[test]
fn m11_verify_flag_passphrase() {
    // Errata E91: `verify` takes no `--passphrase`; the run is refused (exit 2) first.
    let (card, i) = card();
    let pass = format!("A={PW}");
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[0, 1]),
            &["--passphrase", &pass],
        ),
        &format!("{PW}\n"),
    );
    pp_refused(&v, PW);
}

const PP_V1: &str = "`verify` takes no `--passphrase`: give seed A's passphrase with `--passphrase-stdin A` or `--passphrase-file A=PATH`, or type it at the prompt `--hot-parent-passphrase yes` asks with when neither is given; if it begins or ends with a space, add `--passphrase-exact`; a passphrase is never typed on the command line";

/// `verify` given a `--passphrase` value: the refusal (exit 8, errata E105), no
/// question asked, the value never printed.
#[track_caller]
fn pp_refused(o: &Output, secret: &str) {
    code(o, 8);
    has(o, PP_V1);
    for q in [Q1, Q2, Q_AGAIN] {
        assert_eq!(asked(o, q), 0, "{}", err(o));
    }
    assert!(!all(o).contains(secret), "{}", err(o));
}

#[test]
fn fix_pp_verify_passphrase_refused() {
    let (card, i) = card();
    for v in [format!("1={PW}"), "1=-".to_owned()] {
        let o = run_with_stdin(
            &sitting(&card, i, &seeds_of_letters(&[0, 1]), &["--passphrase", &v]),
            &format!("{PW}\n{PW}\n{PW}\n"),
        );
        code(&o, 8);
        has(&o, PP_V1);
        assert_eq!(asked(&o, Q1), 0);
        assert!(!all(&o).contains(PW));
    }
}

#[test]
fn edge_space_verify_passphrase_refusal_runs() {
    // Errata E196: `verify`'s refusal of `--passphrase` says where to give
    // the passphrase, so it says when to add the flag. Run what it says:
    // `--passphrase-stdin A`, then, for a passphrase with a space at an end,
    // with the flag it names.
    for (pw, edge) in [("pr51-pass ", true), (" pr51-pass", true), (PW, false)] {
        let (v, i, fp, _) = printed_parentage(pw);
        let mut refused = v.clone();
        refused.extend(["--passphrase".to_owned(), format!("A={pw}")]);
        let r = run_with_stdin(&refused, "");
        code(&r, 8);
        has(&r, "give seed A's passphrase with `--passphrase-stdin A`");

        let mut v = v;
        v.extend(["--passphrase-stdin".to_owned(), "A".to_owned()]);
        let typed = format!("{pw}\n");
        let pass = format!("verify: passed for hot child 24/{i}'s parentage");
        let mut o = run_with_stdin(&v, &typed);
        if edge {
            no(
                &o,
                "If they are part of the passphrase, give --passphrase-exact",
            );
            no(&o, &format!("not `--hot-parent-fp {fp}`"));
            v.push(named_flag(&err(&r)));
            o = run_with_stdin(&v, &typed);
        }
        ok(&o);
        has(&o, &pass);
    }
}

// ---------------------------------------------------------------------
// P6 (spec section 18 item 11): the parentage form takes seed L's
// passphrase by `--passphrase-stdin` and `--passphrase-file`.
// ---------------------------------------------------------------------

/// A file holding `value` and a LF, for `--passphrase-file`.
fn pass_file(name: &str, value: &str) -> String {
    scratch(name, &format!("{value}\n"))
}

/// Item 11's pass line.
#[track_caller]
fn passes_line(o: &Output, i: u32) {
    ok(o);
    has(
        o,
        &format!("verify: passed for hot child 24/{i}'s parentage"),
    );
}

#[test]
fn pp_rv_parentage_stdin_for_l() {
    // A card whose seed L fills a seat; the parentage line plus
    // `--passphrase-stdin A`, stdin the seeds, the empty line and the
    // passphrase: no question is asked.
    let (card, i) = seated_card();
    let v = run_with_stdin(
        &seated_sitting(&card, i, &["--passphrase-stdin", "A"]),
        &format!("{PW}\n"),
    );
    passes_line(&v, i);
    lacks(&v, "typed a second time");
    lacks(&v, "the hot child's parent's:");
}

#[test]
fn pp_rv_parentage_file_no_seat_parent_once() {
    // A card whose seed L fills no seat; `--passphrase-file A=<file>`, stdin
    // the seeds and the empty line only: the pass line, and no "type it
    // again:".
    let (card, i) = card();
    let f = pass_file("pp_rv_parentage_file_no_seat_parent_once", PW);
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[0, 1]),
            &["--passphrase-file", &format!("A={f}")],
        ),
        "",
    );
    passes_line(&v, i);
    lacks(&v, "type it again:");
}

#[test]
fn pp_rv_parentage_other_seed_refused() {
    // The flag names seed 2 (letter B), not seed A: item 11 (a)'s text
    // names `--passphrase-stdin`.
    let (card, i) = card();
    let v = run_with_stdin(
        &sitting(
            &card,
            i,
            &seeds_of_letters(&[0, 1]),
            &["--passphrase-stdin", "2"],
        ),
        &format!("{PW}\n"),
    );
    refused(
        &v,
        "`--passphrase-stdin` names seed 2, not seed A: the parentage form takes seed A's passphrase only; give a seed that has a passphrase by its seat's plate or record in `--keys`, not in `--seeds`",
    );
}

#[test]
fn pp_rv_parentage_no_with_flag_refused() {
    // `no` in place of `yes` plus a flag for seed L: step (1)'s mismatch
    // text.
    let (card, i) = card();
    let f = pass_file("pp_rv_parentage_no_with_flag_refused", PW);
    let mut a = sitting(
        &card,
        i,
        &seeds_of_letters(&[0, 1]),
        &["--passphrase-file", &format!("A={f}")],
    );
    let at = a
        .iter()
        .position(|x| x == "--hot-parent-passphrase")
        .expect("flag")
        + 1;
    a[at] = "no".to_owned();
    let v = run_with_stdin(&a, "");
    refused_no(
        &v,
        "`--hot-parent-passphrase no` does not match seed A as given here (with a passphrase): give seed A as the child was made from it",
    );
}

#[test]
fn pp_rv_parentage_warn_once() {
    // On `seated_card` (seed L fills a seat) a 101-character value draws
    // item 12's warning for seed L's position exactly once, then step (1)'s
    // fingerprint refusal.
    let (card, i) = seated_card();
    let f = pass_file("pp_rv_parentage_warn_once", &"x".repeat(101));
    let v = run_with_stdin(
        &seated_sitting(&card, i, &["--passphrase-file", &format!("A={f}")]),
        "",
    );
    code(&v, 1);
    let w = "warning: seed 1's passphrase is longer than 100 characters, so it cannot go on a plate or into a new kit (those take 1 to 100 printable ASCII characters); this run uses it all the same";
    assert_eq!(err(&v).matches(w).count(), 1, "{}", err(&v));
    let r = "seed A as given here has master fingerprint";
    has(&v, r);
    let e = err(&v);
    assert!(e.find(w) < e.find(r), "{e}");
}

/// The in-process request of row `pp_rv_parentage_file_no_seat_parent_once`'s
/// card, seeds, record and keys, with `passphrase` the one entry `entry`
/// and no `passphrase_flag`.
fn parentage_request(card: &[String], i: u32, entry: &str) -> mr_codec::api::VerifyRequest {
    let c = oh_hot();
    let child = child_of(&seed_a_pw(), i);
    let mut a = mr_codec::api::VerifyRequest::default();
    a.card = card.to_vec();
    a.seeds.seeds = vec![seeds_of_letters(&[0, 1])];
    a.hot_record = Some(format!("A/24/{i}"));
    a.hot_key = record_paths(&c)
        .iter()
        .map(|p| record_of(&child, p, c.network))
        .collect();
    a.hot_parent_passphrase = Some("yes".to_owned());
    a.first_hot_child = vec!["A".to_owned()];
    a.passphrase = vec![zeroize::Zeroizing::new(entry.to_owned())];
    a
}

/// Runs `api::verify` on a thread of the codec's stack with no input; the
/// outcome and what the run said on stderr by its own `Io`.
fn run_verify(req: mr_codec::api::VerifyRequest) -> (mr_codec::api::Outcome<()>, String) {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let mut io = mr_codec::api::ScriptedIo::new("");
            let o = mr_codec::api::verify(req, Network::Testnet, &mut io);
            (o, io.stderr().to_owned())
        })
        .expect("thread")
        .join()
        .expect("join")
}

#[test]
fn pp_rv_lib_parentage_value_read_once() {
    // Item 11 (c), in process: a request value for seed L is the one
    // asking; no question is asked, and the pass line is printed.
    let (card, i) = card();
    let (o, said) = run_verify(parentage_request(&card, i, &format!("A={PW}")));
    assert_eq!(o.code(), 0, "{said}{}", o.stderr().as_str());
    assert!(
        o.stdout()
            .contains(&format!("verify: passed for hot child 24/{i}'s parentage")),
        "{}",
        o.stdout()
    );
    let all = format!("{said}{}", o.stderr().as_str());
    assert!(!all.contains("type it again:"), "{all}");
    assert!(!all.contains("typed a second time"), "{all}");
}

#[test]
fn pp_rv_lib_parentage_other_seed_no_flag() {
    // Items 8 and 11 (a), in process: a request value for the seed at
    // position 2 (letter B), `passphrase_flag` empty: the text keeps
    // `--passphrase`.
    let (card, i) = card();
    let (o, said) = run_verify(parentage_request(&card, i, &format!("2={PW}")));
    assert_eq!(o.code(), 2, "{said}{}", o.stderr().as_str());
    let all = format!("{said}{}", o.stderr().as_str());
    assert!(
        all.contains(
            "`--passphrase` names seed 2, not seed A: the parentage form takes seed A's passphrase only; give a seed that has a passphrase by its seat's plate or record in `--keys`, not in `--seeds`"
        ),
        "{all}"
    );
}
