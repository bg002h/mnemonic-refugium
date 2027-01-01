//! W1 phase 0 (`design/SPEC_mr_sitting.md` §14.9, E79, E85;
//! `design/PLAN_w1_phase0.md` §3): `mr child` with a card asks a failing
//! letter's own passphrase once, re-checks it, and ends every words print
//! with ST-C-01. The rows are `design/TRACE_mr_sitting.md`'s; the cards are
//! `root_fixtures`' J1 (a `--root -` run), J1p and J1pp (a `--root-record`
//! run whose grown seed D, or B and D, carry their own passphrase).

use std::process::Output;

use mr_codec::Network;

use crate::m11_common::{all, code, err, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{self, FX1, FX7, Journey, KeyRun, child_seed, handback_of, run_record};

const NET: &str = "signet";
const OWN_B: &str = "own-pass-B";
const OWN_D: &str = "own-pass-D";
const B_INDEX: u32 = 274147;
const D_INDEX: u32 = 274131;

/// ST-C-01 (E79), in K13's place.
const ST_C_01: &str = "load these words on a new or empty signer, and on no other unless its own seed is backed up, with the passphrase this seed was given when it was made, or with none if it was given none, and export their keys with the same";
/// K13, the shipped words end.
const K13: &str =
    "these words carry no passphrase: load them with none, and export their keys with none";

fn st_c_03(l: char) -> String {
    format!("seed {l}'s own passphrase, if it was given one (empty for none; not shown):")
}

fn st_c_04(l: char, seat: usize) -> String {
    format!(
        "letter {l} (seat @{seat}): not a child of this root with the passphrase typed for seed {l} either; a mistyped passphrase gives another fingerprint: run again and type it"
    )
}

fn net() -> Network {
    Network::Signet
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The child stdin: FX1's words, an empty line, the root's passphrase (none)
/// twice; then `after`, one line per letter the run asks.
fn child_stdin(after: &str) -> String {
    format!("{}\n\n\n\n{after}", FX1.words)
}

fn child(card: &[String], flags: &[&str], stdin: &str) -> Output {
    let mut a = s(&["child"]);
    a.extend(s(flags));
    a.extend(s(&["--network", NET]));
    a.extend(card.iter().cloned());
    run_with_stdin(&a, stdin)
}

/// J1's card: a `--root -` run.
fn card_j1() -> Vec<String> {
    let mut j = root_fixtures::j1();
    j.keys_from_children(net(), "");
    let o = run_with_stdin(&j.create_args(NET, true), &j.stdin(&[""]));
    code(&o, 0);
    card_strings(&o)
}

/// J1p's card (D with `own-pass-D`) or J1pp's (B with `own-pass-B` too): a
/// `--root-record` run.
fn card_own(b: bool) -> Vec<String> {
    let mut j = root_fixtures::j1();
    let mut run = KeyRun::default();
    run.signer_passphrase.insert(1, OWN_D.to_owned());
    let mut own = vec![('D', OWN_D)];
    if b {
        run.signer_passphrase.insert(0, OWN_B.to_owned());
        own.push(('B', OWN_B));
    }
    j.keys_for(net(), "", &run);
    let hb = handback_of(&j, net(), "00000001", &own);
    let o = run_record(&j, &hb, "");
    code(&o, 0);
    card_strings(&o)
}

#[track_caller]
fn holds(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "missing {needle:?} in:\n{hay}");
}

#[track_caller]
fn lacks(hay: &str, needle: &str) {
    assert!(!hay.contains(needle), "holds {needle:?} in:\n{hay}");
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

fn seat_line(seat: usize, l: char, index: u32) -> String {
    format!("seat @{seat} letter {l}: child of this root at index {index}: matches")
}

/// The line after `line` in `text`.
fn line_after(text: &str, line: &str) -> String {
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("no line {line:?} in:\n{text}"));
    ls.get(at + 1).copied().unwrap_or("").to_owned()
}

fn no_secret(o: &Output) {
    for own in [OWN_B, OWN_D, "own-pass-X"] {
        lacks(&all(o), own);
    }
}

// ---- the literals of the C0 baseline (mr master 4e927cc7) ------------------------------
// `/scratch/cache/wt-mr-w1p0-baseline-target/debug/mr` built from the worktree
// at 4e927cc7c; J1's card, the child stdin `FX1's words`, an empty line and two
// empty lines.

const BASE_CHECK_BD_OUT: &str = r"this plate names letters B and D
seat @0 letter B: child of this root at index 274147: matches
seat @1 letter D: child of this root at index 274131: matches
letter B: matched
letter D: matched
";
const BASE_CHECK_BD_ERR: &str = r#"root fingerprint with this passphrase: 6e47ee8e; network signet, base index 274124
do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; see "The offline computer" in `mr --help` says when each other procedure ends
after this check on its own (the yearly rehearsal): now: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down
"#;
const BASE_CHECK_DEF_OUT: &str = r"this plate names letters B and D
seat @0 letter B: child of this root at index 274147: matches
seat @1 letter D: child of this root at index 274131: matches
letter B: matched
letter D: matched
";
const BASE_CHECK_DEF_ERR: &str = r#"root fingerprint with this passphrase: 6e47ee8e; network signet, base index 274124
do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; see "The offline computer" in `mr --help` says when each other procedure ends
after this check on its own (the yearly rehearsal): now: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down
"#;
const BASE_NOCARD_D_OUT: &str = r"this plate names letters B and D
";
const BASE_NOCARD_D_ERR: &str = r#"root fingerprint with this passphrase: 6e47ee8e; network signet, base index 274124
not checked against any card: at a first card's sitting, `create --root` checks the keys exported from them before any card exists; otherwise check them, on the offline computer, before any use: see "Restoring from the root plate" in `mr --help`
this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes
letter D, index 274131:
creek inmate put goddess ship aunt roast anger emotion snack foster address glimpse have bottom cable essence flight announce casino kick have capable rain
these words carry no passphrase: load them with none, and export their keys with none
do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; see "The offline computer" in `mr --help` says when each other procedure ends
"#;

// ---- the rows ---------------------------------------------------------------------------

#[test]
fn ms_child_words_end_text() {
    // E79, §14.9: without a card, each words print ends with ST-C-01.
    let o = child(&[], &["--letters", "B,D"], &child_stdin(""));
    code(&o, 0);
    assert_eq!(count(&all(&o), ST_C_01), 2, "once per letter:\n{}", all(&o));
    lacks(&all(&o), K13);
}

#[test]
fn ms_child_pass_check_matches() {
    let card = card_own(false);
    let o = child(
        &card,
        &["--check", "--letters", "B,D"],
        &child_stdin(&format!("{OWN_D}\n")),
    );
    code(&o, 0);
    let (so, se) = (out(&o), err(&o));
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    assert_eq!(count(&se, &st_c_03('D')), 0, "ST-C-03 for D:\n{se}");
    lacks(&se, &st_c_03('B'));
    for l in [
        seat_line(0, 'B', B_INDEX),
        seat_line(1, 'D', D_INDEX),
        "letter B: matched".to_owned(),
        "letter D: matched".to_owned(),
    ] {
        assert!(so.lines().any(|x| x == l), "no line {l:?} in:\n{so}");
    }
    lacks(&so, "with the passphrase typed for seed");
    no_secret(&o);
}

#[test]
fn ms_child_pass_words() {
    // J11's form: `mr child --letters D <J1p's card>`, the words of D then ST-C-01.
    let card = card_own(false);
    let o = child(
        &card,
        &["--letters", "D"],
        &child_stdin(&format!("{OWN_D}\n")),
    );
    code(&o, 0);
    let words = child_seed(&FX1, 'D', net(), "", "")
        .words_text()
        .to_string();
    let se = err(&o);
    let at = se
        .find(&words)
        .unwrap_or_else(|| panic!("D's words in:\n{se}"));
    assert!(se[at..].contains(ST_C_01), "ST-C-01 after D's words:\n{se}");
    lacks(&all(&o), K13);
    no_secret(&o);
}

/// The stdout lines of ms_child_pass_empty's and ms_child_pass_wrong's runs.
fn failed_d_lines(so: &str) {
    for l in [
        seat_line(0, 'B', B_INDEX),
        "seat @1 letter D: not a child of this root".to_owned(),
        "letter B: matched".to_owned(),
        "letter D (seat @1): not a child of this root as read: no words printed".to_owned(),
    ] {
        assert!(so.lines().any(|x| x == l), "no line {l:?} in:\n{so}");
    }
}

#[test]
fn ms_child_pass_empty() {
    let card = card_own(false);
    for after in ["\n", ""] {
        let o = child(&card, &["--check", "--letters", "B,D"], &child_stdin(after));
        code(&o, 1);
        // FIX stdio contract D1: no question text off a terminal.
        assert_eq!(
            count(&err(&o), &st_c_03('D')),
            0,
            "ST-C-03 for D:\n{}",
            err(&o)
        );
        failed_d_lines(&out(&o));
        lacks(&out(&o), "with the passphrase typed for seed");
    }
}

#[test]
fn ms_child_pass_wrong() {
    let card = card_own(false);
    let o = child(
        &card,
        &["--check", "--letters", "B,D"],
        &child_stdin("own-pass-X\n"),
    );
    code(&o, 1);
    let so = out(&o);
    failed_d_lines(&so);
    assert_eq!(
        line_after(
            &so,
            "letter D (seat @1): not a child of this root as read: no words printed"
        ),
        st_c_04('D', 1)
    );
    lacks(&err(&o), "with the passphrase typed for seed");
    // Leg 1: asked once: a further line is never read, and T22's form
    // warning is not printed after it.
    let o = child(
        &card,
        &["--check", "--letters", "B,D"],
        &child_stdin(&format!("own-pass-X\n{OWN_D}\n")),
    );
    code(&o, 1);
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    assert_eq!(count(&err(&o), &st_c_03('D')), 0);
    lacks(
        &err(&o),
        "warning: passphrases are hard to remember over years",
    );
    failed_d_lines(&out(&o));
    assert!(out(&o).lines().any(|l| l == st_c_04('D', 1)));
}

#[test]
fn ms_child_pass_default_walk() {
    // (a) a seat matched: nothing asked, K70's line for D, exit 0.
    let card = card_own(false);
    let o = child(&card, &["--check"], &child_stdin(&format!("{OWN_D}\n")));
    code(&o, 0);
    lacks(&err(&o), "own passphrase, if it was given one");
    holds(
        &out(&o),
        "letter D: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`",
    );
    // (b) no seat matched (the root's passphrase wrong): B then D asked, then
    // the shipped refusal, then the procedure-end lines.
    let j1 = card_j1();
    let o = child(
        &j1,
        &["--check"],
        &format!("{}\n\nwrong\nwrong\n\n\n", FX1.words),
    );
    code(&o, 1);
    let se = err(&o);
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    lacks(&se, &st_c_03('B'));
    lacks(&se, &st_c_03('D'));
    let refusal = se
        .find("mr: the root words or passphrase given differ from those used for")
        .unwrap_or_else(|| panic!("the shipped refusal in:\n{se}"));
    holds(&se[refusal..], "this root made no seat of this card; ");
    holds(
        &se[refusal..],
        "do not wipe the offline computer in the middle of a procedure",
    );
}

/// secmn w1-spec-r1p-m8 (Brian 2026-12-06, `memory/secmn-held-rulings-1206.md`
/// item 4; spec §14.9 item 2 (b)): no seat matched in a default walk, and the
/// asked letters are those the plate's mask names: an independent seed's
/// letter (here C and E of J2, whose plate FX7 names B and D) is not asked.
#[test]
fn ms_child_pass_independent_letters_not_asked() {
    let mut j = root_fixtures::j2('C');
    j.keys_from_children(net(), "");
    let o = run_with_stdin(&j.create_args(NET, true), &j.stdin(&[""]));
    code(&o, 0);
    let card = card_strings(&o);
    // The root's passphrase typed wrong: no seat matches, B and D (the
    // plate's letters) are asked; C and E, independent seeds, are not.
    let o = child(
        &card,
        &["--check"],
        &format!("{}\n\nwrong\nwrong\n\n\n\n\n", FX7.words),
    );
    code(&o, 1);
    let se = err(&o);
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    lacks(&se, &st_c_03('B'));
    lacks(&se, &st_c_03('D'));
    lacks(&se, &st_c_03('C'));
    lacks(&se, &st_c_03('E'));
}

#[test]
fn ms_child_pass_no_card() {
    let o = child(
        &[],
        &["--letters", "D"],
        &child_stdin(&format!("{OWN_D}\n")),
    );
    code(&o, 0);
    lacks(&err(&o), "own passphrase, if it was given one");
    let words = child_seed(&FX1, 'D', net(), "", "")
        .words_text()
        .to_string();
    holds(&err(&o), &words);
    holds(&err(&o), ST_C_01);
    // Leg 1: the baseline's literals with K13's text replaced by ST-C-01.
    let o = child(&[], &["--letters", "D"], &child_stdin(""));
    code(&o, 0);
    assert_eq!(out(&o), BASE_NOCARD_D_OUT);
    assert_eq!(err(&o), BASE_NOCARD_D_ERR.replace(K13, ST_C_01));
}

#[test]
fn ms_child_pass_unchanged() {
    // REG: a run that asks nothing prints the baseline's bytes.
    let card = card_j1();
    let o = child(&card, &["--check", "--letters", "B,D"], &child_stdin(""));
    code(&o, 0);
    lacks(&err(&o), "own passphrase, if it was given one");
    holds(&out(&o), &seat_line(0, 'B', B_INDEX));
    holds(&out(&o), &seat_line(1, 'D', D_INDEX));
    holds(&out(&o), "letter B: matched");
    holds(&out(&o), "letter D: matched");
    lacks(&out(&o), "with the passphrase typed for seed");
    // Leg 1: the whole stdout and stderr equal the baseline's literals.
    assert_eq!(out(&o), BASE_CHECK_BD_OUT);
    assert_eq!(err(&o), BASE_CHECK_BD_ERR);
    let o = child(&card, &["--check"], &child_stdin(""));
    code(&o, 0);
    assert_eq!(out(&o), BASE_CHECK_DEF_OUT);
    assert_eq!(err(&o), BASE_CHECK_DEF_ERR);
}

#[test]
fn ms_child_pass_both_letters_own() {
    let card = card_own(true);
    // (i) both typed right.
    let o = child(
        &card,
        &["--check"],
        &child_stdin(&format!("{OWN_B}\n{OWN_D}\n")),
    );
    code(&o, 0);
    let se = err(&o);
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    assert_eq!(count(&se, &st_c_03('B')), 0);
    assert_eq!(count(&se, &st_c_03('D')), 0);
    holds(&out(&o), "letter B: matched");
    holds(&out(&o), "letter D: matched");
    lacks(&out(&o), "with the passphrase typed for seed");
    // (ii) D typed wrong: exit 0 (B matched after its re-check), D's K70 line
    // then ST-C-04 for D and seat @1; no ST-C-04 for B; no T23.
    let o = child(
        &card,
        &["--check"],
        &child_stdin(&format!("{OWN_B}\nown-pass-X\n")),
    );
    code(&o, 0);
    let so = out(&o);
    holds(&so, "letter B: matched");
    assert_eq!(
        line_after(
            &so,
            "letter D: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`"
        ),
        st_c_04('D', 1)
    );
    lacks(&so, &st_c_04('B', 0));
    lacks(&all(&o), "this root made no seat of this card");
}

// ---- ms_child_pass_two_seats_one_differs ---------------------------------------------

/// A card of three seats, B at @0 and D at @1 and @2, J2's shape.
fn two_seat_journey() -> Journey {
    Journey {
        template: "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560))))".into(),
        shapes_file: None,
        roots: vec![&FX1],
        roles: s(&["alice=creator:B,D"]),
        seat_map: "B,D,D".into(),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

/// The card whose seat `own` holds D's key with `own-pass-D` and whose other
/// D seat declares another seed's fingerprint (`own` is 1 or 2). `create`
/// refuses two different seeds of one letter (`LetterTwoSeeds`), so the card
/// is made with both D seats from the own-pass-D seed (`--same-seed`) and
/// the other seat's fingerprint rewritten in the card, as `w14s3_cli.rs`'
/// mixed card is (its `with_fps`).
fn two_seat_card(own: usize) -> Vec<String> {
    let other = 3 - own;
    let mut j = two_seat_journey();
    let mut run = KeyRun::default();
    run.signer_passphrase.insert(1, OWN_D.to_owned());
    run.signer_passphrase.insert(2, OWN_D.to_owned());
    j.keys_for(net(), "", &run);
    j.extra_args = s(&["--same-seed"]);
    let hb = handback_of(&j, net(), "00000002", &[('D', OWN_D)]);
    let o = run_record(&j, &hb, "");
    assert!(
        o.status.success(),
        "the two-seat card is made:\n{}",
        all(&o)
    );
    with_fps(&card_strings(&o), |f| {
        if let Some(v) = f {
            for e in v.iter_mut() {
                if usize::from(e.0) == other {
                    e.1 = [1, 2, 3, 4];
                }
            }
        }
    })
}

#[test]
fn ms_child_pass_two_seats_one_differs() {
    let ask = |card: &[String]| {
        child(
            card,
            &["--check", "--letters", "D"],
            &child_stdin(&format!("{OWN_D}\n")),
        )
    };
    // Case 1: @1 holds D with own-pass-D, @2 another seed's key.
    let o = ask(&two_seat_card(1));
    code(&o, 1);
    let (so, se) = (out(&o), err(&o));
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    assert_eq!(count(&se, &st_c_03('D')), 0, "ST-C-03 for D:\n{se}");
    lacks(&so, "letter D: matched");
    let letter_line = "letter D (seat @1): not a child of this root as read: no words printed";
    assert_eq!(
        line_after(&so, letter_line),
        st_c_04('D', 2),
        "ST-C-04 names the second seat, directly after D's letter line"
    );
    lacks(&so, &st_c_04('D', 1));
    no_secret(&o);
    // Case 2: the seats' keys swapped: ST-C-04 names @1.
    let o = ask(&two_seat_card(2));
    code(&o, 1);
    let so = out(&o);
    // FIX stdio contract D1: run off a terminal, so the ST-C-03 question is not
    // printed (the answers were read all the same).
    assert_eq!(count(&err(&o), &st_c_03('D')), 0);
    lacks(&so, "letter D: matched");
    assert_eq!(line_after(&so, letter_line), st_c_04('D', 1));
    lacks(&so, &st_c_04('D', 2));
    // Case 3: a letter with a matching seat is never asked (§14.9 item 2(a)):
    // J2's mixed card, seat @2's fingerprint rewritten to `01020304`.
    let mut j = two_seat_journey();
    j.keys_from_children(net(), "");
    j.extra_args = s(&["--same-seed"]);
    let o = run_with_stdin(&j.create_args(NET, true), &j.stdin(&[""]));
    code(&o, 0);
    let mixed = with_fps(&card_strings(&o), |f| {
        if let Some(v) = f {
            for e in v.iter_mut() {
                if e.0 == 2 {
                    e.1 = [1, 2, 3, 4];
                }
            }
        }
    });
    let o = child(
        &mixed,
        &["--check", "--letters", "D"],
        &child_stdin(&format!("{OWN_D}\n")),
    );
    code(&o, 1);
    lacks(&err(&o), "own passphrase, if it was given one");
    holds(
        &out(&o),
        "letter D (seat @2): not a child of this root as read: no words printed",
    );
    lacks(&out(&o), "with the passphrase typed for seed");
    assert_eq!(out(&o), BASE_MIXED_OUT, "stdout equals the baseline's");
    assert_eq!(err(&o), BASE_MIXED_ERR, "stderr equals the baseline's");
}

/// `card` with its Fingerprints TLV rewritten by `f` (w14s3_cli.rs' `with_fps`).
fn with_fps(card: &[String], f: impl Fn(&mut Option<Vec<(u8, [u8; 4])>>)) -> Vec<String> {
    let c = mr_codec::chunked::decode_strings(card, Network::Signet).expect("decodes");
    let mut d = c.descriptor().clone();
    f(&mut d.tlv.fingerprints);
    mr_codec::chunked::encode_card_strings(&c.header, &d, Network::Signet).expect("encodes")
}

const BASE_MIXED_OUT: &str = r"this plate names letters B and D
seat @0 letter B: child of this root at index 274147: matches
seat @1 letter D: child of this root at index 274131: matches
seat @2 letter D: not a child of this root
letter D (seat @2): not a child of this root as read: no words printed
";
const BASE_MIXED_ERR: &str = r#"root fingerprint with this passphrase: 6e47ee8e; network signet, base index 274124
do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; see "The offline computer" in `mr --help` says when each other procedure ends
after this check on its own (the yearly rehearsal): now: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down
"#;

// ---- a letter the card grew beyond the plate's mask (mr#287 s1 M-3) --------------------

/// The plate FX7 names {B, D}; the card grew C from it as well (outside the
/// mask), every grown seat with its own passphrase, and E is an own seed. The
/// default walk (no `--letters`, no seat matching in the bare walk) asks B and
/// D only; C is not asked, and its line says how to ask it.
#[test]
fn rv_s1_grown_unmasked_letter_not_asked() {
    let mut j = root_fixtures::j2('C');
    let mut run = KeyRun::default();
    run.signer_passphrase.insert(0, "own-B".to_owned());
    run.signer_passphrase.insert(3, "own-D".to_owned());
    j.keys_for(net(), "", &run);
    // @1 is letter C: FX7's child C (walk 2b, past the plate's mask) with its
    // own passphrase.
    let e = mr_codec::root::read_root(1, FX7.words).expect("FX7");
    let x = mr_codec::root::root_master(&e, "").expect("root master");
    let g = mr_codec::bip85::grown(&x, mr_codec::root::coin(net()), b'C' - b'A').expect("walk 2b");
    let ent = mr_codec::root::words_entropy(&g.words).expect("its words");
    let seed =
        mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &ent, "own-C")
            .expect("the child");
    let rec = root_fixtures::record(&seed, 1, net());
    j.keys[1] = format!("@1={rec}");
    let mut hb = handback_of(&j, net(), "00000001", &[('B', "own-B"), ('D', "own-D")]);
    let (head, xpub) = rec.split_once(']').expect("a record");
    let (fp, path) = head
        .trim_start_matches('[')
        .split_once('/')
        .expect("a path");
    let key = hb
        .keys
        .iter_mut()
        .find(|k| k.letter == 'C')
        .expect("C's key");
    key.fingerprint = fp.to_owned();
    key.records = vec![mr_codec::sitting::handback::Record {
        seat: 1,
        fingerprint: fp.to_owned(),
        path: path.replace('\'', "h"),
        xpub: xpub.to_owned(),
    }];
    let o = run_record(&j, &hb, "");
    code(&o, 0);
    let card = card_strings(&o);
    let stdin = format!("{}\n\n\n\nown-B\nown-D\n", FX7.words);
    let o = child(&card, &["--check"], &stdin);
    code(&o, 0);
    holds(&out(&o), "seat @1 letter C: not a child of this root");
    holds(
        &out(&o),
        "letter C: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`",
    );
    lacks(&err(&o), &st_c_03('C'));

    // Follow the printed advice. The initial walk matches no seats, so the
    // plate's B and D are still asked, with the explicitly named C between.
    // A match at either neighbour must never turn a wrong C into success.
    for (pass, expected) in [("own-C", 0), ("wrong-C", 1)] {
        let input = format!("{}\n\n\n\nown-B\n{pass}\nown-D\n", FX7.words);
        let o = child(&card, &["--check", "--letters", "C"], &input);
        code(&o, expected);
        let stdout = out(&o);
        holds(&stdout, "seat @0 letter B: child of this root");
        holds(&stdout, "seat @3 letter D: child of this root");
        if expected == 0 {
            holds(&stdout, &seat_line(1, 'C', g.index));
            holds(&stdout, "letter C: matched");
            holds(
                &stdout,
                "letters on this card grown from this plate but not named on it: C",
            );
        } else {
            lacks(&stdout, "letter C: matched");
            holds(&stdout, &st_c_04('C', 1));
        }
        for hidden in [FX7.words, g.words.as_str(), "own-B", pass, "own-D"] {
            assert!(!all(&o).contains(hidden), "check printed private input");
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn child_terminal_questions_follow_the_plate() {
    let mut j = root_fixtures::j2('C');
    j.keys_from_children(net(), "");
    let o = run_with_stdin(&j.create_args(NET, true), &j.stdin(&[""]));
    code(&o, 0);
    for (card, words, pass, own, rc) in [
        (
            card_strings(&o),
            FX7.words,
            "wrong\n",
            Some(("\n", "\n")),
            1,
        ),
        (card_own(false), FX1.words, "\n", None, 0),
        (
            card_own(true),
            FX1.words,
            "\n",
            Some(("own-pass-B\n", "own-pass-D\n")),
            0,
        ),
    ] {
        let mut args = s(&["child", "--check", "--network", NET]);
        args.extend(card);
        let line = format!("{words}\n");
        let mut answers = vec![
            ("root: type or scan", line.as_str()),
            ("the root's passphrase (empty for none; not shown):", pass),
            ("the root's passphrase again:", pass),
        ];
        let (b, d) = (st_c_03('B'), st_c_03('D'));
        if let Some((pb, pd)) = own {
            answers.extend([(b.as_str(), pb), (d.as_str(), pd)]);
        }
        let text = crate::m13a_fold_r2::terminal_answers(&args, &answers, rc);
        for l in ['C', 'E'] {
            lacks(&text, &st_c_03(l));
        }
        if own.is_some() {
            assert_eq!(count(&text, &b), 1);
            assert_eq!(count(&text, &d), 1);
            assert!(text.find(&b).unwrap() < text.find(&d).unwrap());
        } else {
            lacks(&text, &b);
            lacks(&text, &d);
        }
    }
}

/// Errata E196: the question for a grown seed's own passphrase removes the
/// characters at the answer's ends, with and without `--check`, unless
/// `--passphrase-exact` is given; an answer that holds nothing else is
/// refused.
#[test]
fn edge_space_grown_seed_question_strips() {
    let card = card_own(false);
    let note = "mr: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";
    let spaced = child_stdin(&format!("{OWN_D} \n"));
    for flags in [
        &["--check", "--letters", "B,D"][..],
        &["--letters", "B,D"][..],
    ] {
        let plain = child(&card, flags, &child_stdin(&format!("{OWN_D}\n")));
        code(&plain, 0);
        lacks(&err(&plain), "began or ended with");
        let o = child(&card, flags, &spaced);
        code(&o, 0);
        assert_eq!(out(&o), out(&plain), "{flags:?}");
        assert_eq!(count(&err(&o), note), 1, "{flags:?}:\n{}", err(&o));
        no_secret(&o);
        let mut exact = flags.to_vec();
        exact.push("--passphrase-exact");
        let o = child(&card, &exact, &spaced);
        code(&o, 1);
        lacks(&err(&o), "began or ended with");
        let o = child(&card, flags, &child_stdin("  \n"));
        code(&o, 8);
        holds(
            &err(&o),
            "mr: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.",
        );
    }
}
