//! W-14 stage 1's CLI rows (TRACE section "W-14, stage 1: derivation and
//! record grammar (spec)"; plan `design/PLAN_build_w14-stage1.md`). Each
//! test is named as its TRACE row; fixtures are `w14s1_common`'s,
//! `fj2_common`'s, `fj1_common`'s and `root_fixtures`'.

#![allow(unused_imports)]

use crate::w14s1_common;

// ---- section A ----

/// Words of every line of `t` that is a 24-word phrase, each with the line
/// after it (the words block `mr child` prints for one letter: the words,
/// then their passphrase line).
fn a_word_blocks(t: &str) -> Vec<String> {
    let ls: Vec<&str> = t.lines().collect();
    ls.iter()
        .enumerate()
        .filter(|(_, l)| {
            let w: Vec<&str> = l.split(' ').collect();
            w.len() == 24 && w.iter().all(|x| x.chars().all(|c| c.is_ascii_lowercase()))
        })
        .map(|(i, l)| format!("{l}\n{}", ls.get(i + 1).copied().unwrap_or("")))
        .collect()
}

/// The first index from `BASE(1)` (testnet) whose BIP-85 24-word child of
/// the root `words` (no passphrase) has `letter`, by a scan of BIP-85 L117
/// (`bip85::bip39_entropy`), not through `grown`.
pub(crate) fn a_testnet_index(words: &str, letter: char) -> u32 {
    let e = mr_codec::root::read_root(1, words).expect("a fixture root");
    let x = mr_codec::root::root_master(&e, "").expect("root master");
    let l = letter as u8 - b'A';
    (mr_codec::root::base(1)..)
        .find(|&i| {
            mr_codec::seeds::letter_of(&mr_codec::bip85::bip39_entropy(&x, 24, i).unwrap()) == l
        })
        .unwrap()
}

/// The words of the BIP-85 24-word child at `index` of the root `words`.
fn a_child_words(words: &str, index: u32) -> String {
    let e = mr_codec::root::read_root(1, words).expect("a fixture root");
    let x = mr_codec::root::root_master(&e, "").expect("root master");
    let ent = mr_codec::bip85::bip39_entropy(&x, 24, index).unwrap();
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &ent, "")
        .unwrap()
        .words_text()
        .to_string()
}

/// Whitespace runs made one space.
fn a_squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn w14s1_child_walk2b_indexes() {
    // TRACE: R3 with FX3, `mr child --check --network testnet --letters
    // B,C,D,G,H MR1_CARD`: exit 0, each seat's line names its walk 2b
    // index; RN with FX1, `--letters B,D`: D at 274131.
    use crate::fj1_common::{exit, has_line, out, s};
    use crate::fj2_common::{FX_1, FX_3, fx_stdin, mr_with, rn};
    let r3 = w14s1_common::r3();
    let mut a = s(&[
        "child",
        "--check",
        "--network",
        "testnet",
        "--letters",
        "B,C,D,G,H",
    ]);
    a.extend(r3.strings.iter().cloned());
    let o = mr_with(&a, &fx_stdin(FX_3));
    exit(&o, 0);
    for (seat, l, i) in [
        (0, 'B', 274144),
        (1, 'C', 274195),
        (3, 'D', 274127),
        (5, 'H', 274125),
        (6, 'G', 274138),
    ] {
        // Each index the first from BASE(1) with its letter.
        assert_eq!(a_testnet_index(FX_3.words, l), i, "FX3 {l}");
        has_line(
            &out(&o),
            &format!("seat @{seat} letter {l}: child of this root at index {i}: matches"),
        );
    }
    let rn = rn();
    let mut a = s(&[
        "child",
        "--check",
        "--network",
        "testnet",
        "--letters",
        "B,D",
    ]);
    a.extend(rn.strings.iter().cloned());
    let o = mr_with(&a, &fx_stdin(FX_1));
    exit(&o, 0);
    assert_eq!(a_testnet_index(FX_1.words, 'D'), 274131);
    has_line(
        &out(&o),
        "seat @1 letter D: child of this root at index 274131: matches",
    );
}

#[test]
fn w14s1_child_letters_d_alone_same_d() {
    // TRACE: FX1, no card: `mr child --network testnet --letters D` prints
    // exactly the words block that `--letters B,D` prints second, and
    // `--letters B` the one it prints first (spec §5c *Walk 2b*: "so mr
    // child --letters D gives the same D as a run over every mask letter").
    use crate::fj1_common::{err, exit, s};
    use crate::fj2_common::{FX_1, fx_stdin, mr_with};
    let blocks = |letters: &str| {
        let o = mr_with(
            &s(&["child", "--network", "testnet", "--letters", letters]),
            &fx_stdin(FX_1),
        );
        exit(&o, 0);
        a_word_blocks(&err(&o))
    };
    let bd = blocks("B,D");
    assert_eq!(bd.len(), 2, "{bd:?}");
    assert_ne!(bd[0], bd[1]);
    assert_eq!(blocks("D"), vec![bd[1].clone()]);
    assert_eq!(blocks("B"), vec![bd[0].clone()]);
    // D's words are FX1's BIP-85 child at D's first index from BASE(1)
    // (274131), computed here without `grown`.
    let d = a_testnet_index(FX_1.words, 'D');
    assert_eq!(d, 274131);
    assert!(
        bd[1].starts_with(&format!("{}\n", a_child_words(FX_1.words, d))),
        "{}",
        bd[1]
    );
}

#[test]
fn w14s1_create_horizon_range() {
    // TRACE: spec §7 `create` *Horizon*: "the horizon field holds 11 … 63
    // years (§3)".
    use crate::fj1_common::{all, create_output, err, exit, n_args, out};
    use crate::m13a_common::{Cr, OH, minted};
    use crate::m13b_common::{Up, minted_card};
    use mr_codec::Network;
    let oh = || Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let set31 = minted(&oh().with(&["--horizon", "31"]).run(), Network::Testnet).set_id();
    for y in ["32", "63"] {
        let o = oh().with(&["--horizon", y]).run();
        exit(&o, 0);
        assert!(
            out(&o).contains(&format!(
                "horizon: {y} years: the heir's default scan covers"
            )),
            "{}",
            all(&o)
        );
        let c = minted(&o, Network::Testnet);
        assert_eq!(c.header.horizon, Some(y.parse().unwrap()));
        assert_eq!(c.set_id(), set31, "{y}: the set id of `--horizon 31`");
    }
    let range = "mr: `--horizon 64`: the horizon field holds 11 … 63 years (§3)";
    let o = oh().with(&["--horizon", "64"]).run();
    exit(&o, 2);
    assert!(err(&o).contains(range), "{}", err(&o));
    // 10: today's text (`m13a_create_horizon_lt11_refused`'s).
    let o = oh().with(&["--horizon", "10"]).run();
    exit(&o, 2);
    assert!(
        err(&o).contains(
            "the horizon is at least 11 years; 10 is the default and is written by omitting the field"
        ),
        "{}",
        err(&o)
    );
    // N (no epoch axis) with `--horizon 32`.
    let o = create_output(&n_args(&["--horizon", "32"]));
    exit(&o, 2);
    assert!(
        err(&o).contains("mr: `--horizon`: this card has no epoch axis, so no e_hi to move (§3)"),
        "{}",
        err(&o)
    );
    // `upgrade` (`m13b_upgrade_flag_horizon`'s run) with `--horizon 64`.
    let mut u = Up::new(crate::m13b_common::OH);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    let ok = u.clone().with(&["--horizon", "12"]).run();
    exit(&ok, 0);
    assert_eq!(minted_card(&ok, Network::Testnet).header.horizon, Some(12));
    let o = u.with(&["--horizon", "64"]).run();
    exit(&o, 2);
    assert!(err(&o).contains(range), "{}", err(&o));
}

#[test]
fn w14s1_flag_horizon_help() {
    // TRACE (flag row): `create --help` and `upgrade --help`, both forms,
    // print §7's help for `--horizon <years>`.
    use crate::fj1_common::{exit, out, run, s};
    let want = "--horizon <years> The heir's default scan horizon in years (11 … 63; 10 is the default, written by omitting the field)";
    for verb in ["create", "upgrade"] {
        for flag in ["--help", "-h"] {
            let o = run(&s(&[verb, flag]));
            exit(&o, 0);
            assert_eq!(
                a_squeeze(&out(&o)).matches(want).count(),
                1,
                "{verb} {flag}:\n{}",
                out(&o)
            );
        }
    }
}

// ---- section C ----
// Every printed `mr child --check` names `--letters`: §7 `create` *Root
// mode: day-0 checks* (T8) and *Root mode: kits* (the rehearsal line), *Root
// mode: keys* (the "has no key" tail), and the four §5c procedures. Expected
// texts are the spec's, its line breaks joined by one space; card strings,
// plates and words are computed by the fixtures.

use crate::fj1_common as c_fj1;
use crate::fj2_common as c_fj2;
use crate::m11_common as c_m11;
use crate::m13a_common as c_m13a;
use crate::root_fixtures as c_rf;
use crate::w14s1_common as c_w14;
use std::process::Output as COutput;

/// Spec §7 `create` *Root mode: day-0 checks*: T8 of root `n` on testnet,
/// `letters` its `--letters` value (the kit notes' T8 line prints the same
/// text).
fn c_t8(n: usize, letters: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network testnet --letters {letters} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {}",
        c_rf::ptr("When a day-0 check fails")
    )
}

/// Spec §7 `create` *Root mode: kits*: the root rehearsal line of root `n`
/// on testnet, `letters` as T8's, ended by the wipe line (spec §5c, `mr
/// root`).
fn c_rehearsal(n: usize, letters: &str) -> String {
    format!(
        "rehearse yearly, on the offline computer: `mr child --check --network testnet --letters {letters} MR1_CARD`, typing root {n}'s plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), must exit 0 (it prints no words); it tests root {n}'s passphrase too, if it has one. If it fails, or you cannot recall the passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down",
        c_rf::ptr("Rehearsing the root")
    )
}

/// Every backticked text of `t` that begins `start`, its whitespace
/// squeezed (a command a page wraps over lines read as one), each once.
fn c_spans(t: &str, start: &str) -> Vec<String> {
    let mut v: Vec<String> = t
        .split('`')
        .skip(1)
        .step_by(2)
        .map(c_fj2::squeezed)
        .filter(|x| x.starts_with(start))
        .collect();
    v.dedup();
    v
}

/// The one printed command of `t` that begins `start` (asserted one),
/// split as a shell splits it, its leading `mr` left out: run what you
/// print.
fn c_cmd(t: &str, start: &str) -> Vec<String> {
    let v = c_spans(t, start);
    assert_eq!(v.len(), 1, "one `{start}…` in:\n{t}");
    let mut w = c_fj1::shell_words(&v[0]);
    assert_eq!(w.remove(0), "mr", "{t}");
    w
}

/// The value after `flag` in `w`.
fn c_value_of(w: &[String], flag: &str) -> String {
    let at = w
        .iter()
        .position(|x| x == flag)
        .unwrap_or_else(|| panic!("no {flag} in {w:?}"));
    w[at + 1].clone()
}

/// Root `n`'s plate (its ms1 string), as `create` printed it on stderr
/// ("root <n>'s plate: engrave this ms1 string: …").
fn c_plate(m: &c_w14::Made, n: usize) -> String {
    let head = format!("root {n}'s plate: engrave this ms1 string:");
    m.stderr
        .lines()
        .find_map(|l| l.split_once(&head).map(|(_, x)| x.trim().to_owned()))
        .unwrap_or_else(|| panic!("no {head:?} in:\n{}", m.stderr))
}

/// The one line of `ls` that begins `prefix` and holds `part`.
fn c_line(ls: &[String], prefix: &str, part: &str) -> String {
    let v: Vec<&String> = ls
        .iter()
        .filter(|l| l.starts_with(prefix) && l.contains(part))
        .collect();
    assert_eq!(
        v.len(),
        1,
        "one line {prefix:?} … {part:?} in:\n{}",
        ls.join("\n")
    );
    v[0].clone()
}

/// The T8 line of root `n` in `ls` (a checklist or kit notes).
fn c_t8_of(ls: &[String], n: usize) -> String {
    c_line(
        ls,
        &format!("on the offline computer, with root {n} read from its plate"),
        "",
    )
}

/// The rehearsal line of root `n` in `ls` (kit notes).
fn c_rehearsal_of(ls: &[String], n: usize) -> String {
    c_line(
        ls,
        "rehearse yearly, on the offline computer:",
        &format!("typing root {n}'s plate"),
    )
}

/// Runs `mr <args>` with a root typed at its prompt (`root`: its words or
/// its ms1 string; no passphrase).
fn c_run(args: &[String], root: &str) -> COutput {
    c_m13a::run_with_stdin(args, &c_fj2::root_stdin(root))
}

/// The child `l`'s words of root `r` on testnet.
fn c_words(r: &c_rf::FixtureRoot, l: char) -> String {
    c_fj2::fxwords(r, l)
}

/// `mr procedure <name>`'s page.
fn c_page(name: &str) -> String {
    c_fj2::procedure_page(name)
}

/// Asserts the run `o` exits `code`.
#[track_caller]
fn c_exit(o: &COutput, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}", c_m11::all(o));
}

/// Asserts the run `o` checked each of `letters` ("letter <L>: matched")
/// and printed no words of `root`'s children `letters`.
#[track_caller]
fn c_matched(o: &COutput, root: &c_rf::FixtureRoot, letters: &str) {
    let all = c_m11::all(o);
    for l in letters.split(',') {
        let l = l.chars().next().expect("a letter");
        assert!(all.contains(&format!("letter {l}: matched")), "{l}:\n{all}");
        assert!(!all.contains(&c_words(root, l)), "words of {l}:\n{all}");
    }
}

#[test]
fn w14s1_t8_line_names_letters() {
    // RN: stdout's T8 line (the closing checklist) and the creator kit
    // notes' T8 line.
    let rn = c_fj2::rn();
    let c = c_fj2::checklist_of(&rn.stdout);
    let n = rn.notes("alice");
    for ls in [&c, &n] {
        assert_eq!(c_t8_of(ls, 1), c_t8(1, "B,D"));
    }
    // R3: one T8 line per root, root 1's letters ascending (its seats are
    // @0 B, @1 C, @3 D, @5 H, @6 G), root 2's E,F.
    let r3 = c_w14::r3();
    let c3 = c_fj2::checklist_of(&r3.stdout);
    let n3 = r3.notes("alice");
    for ls in [&c3, &n3] {
        assert_eq!(c_t8_of(ls, 1), c_t8(1, "B,C,D,G,H"));
        assert_eq!(c_t8_of(ls, 2), c_t8(2, "E,F"));
    }
    // Run what you print: each T8 command, MR1_CARD the card's strings, its
    // root's plate typed at its prompt.
    let cases: [(&c_w14::Made, usize, &c_rf::FixtureRoot, &str); 3] = [
        (&rn, 1, &c_rf::FX1, "B,D"),
        (&r3, 1, &c_rf::FX3, "B,C,D,G,H"),
        (&r3, 2, &c_rf::FX4, "E,F"),
    ];
    for (m, k, root, letters) in cases {
        let line = c_t8_of(&c_fj2::checklist_of(&m.stdout), k);
        let w = c_cmd(&line, "mr child --check");
        let args = c_fj1::fill(&w, &[("MR1_CARD", m.strings.clone())]);
        let o = c_run(&args, &c_plate(m, k));
        c_exit(&o, 0);
        c_matched(&o, root, letters);
    }
    // Root 1's command with root 2's (FX4's) plate: exit 1 (W-14 stage 3:
    // a letter of another root reads "not a child of this root as read").
    let line = c_t8_of(&c3, 1);
    let args = c_fj1::fill(
        &c_cmd(&line, "mr child --check"),
        &[("MR1_CARD", r3.strings.clone())],
    );
    let o = c_run(&args, &c_plate(&r3, 2));
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o)
            .contains("letter B (seat @0): not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
}

#[test]
fn w14s1_t8_letters_rule() {
    // J4 (FX1 {B, D}; the hot seat @2 on a shape of its own): T8's
    // `--letters` is B,D: every letter of a card seat other than the hot
    // seat that root 1 makes, each once, in capitals, ascending. (No input
    // makes "other than the hot seat" fail: the hot child's letter is fresh
    // of every seat, and a mask letter is a seat's; review r4 S1 M3.)
    let j4 = c_fj2::create_in(
        &c_fj2::journey_args(c_rf::j4()),
        &c_fj2::fx_stdin(&c_rf::FX1),
    );
    let line = c_t8_of(&c_fj2::checklist_of(&j4.stdout), 1);
    assert_eq!(line, c_t8(1, "B,D"));
    let w = c_cmd(&line, "mr child --check");
    let letters = c_value_of(&w, "--letters");
    let ls: Vec<char> = letters
        .split(',')
        .map(|x| x.parse().expect("one letter"))
        .collect();
    let mut sorted = ls.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(ls, sorted, "ascending, each once: {letters}");
    assert!(ls.iter().all(|l| l.is_ascii_uppercase()), "{letters}");
    // Run what you print: J4's T8 command, its root's plate on stdin.
    let args = c_fj1::fill(&w, &[("MR1_CARD", j4.strings.clone())]);
    let o = c_run(&args, &c_plate(&j4, 1));
    c_exit(&o, 0);
    c_matched(&o, &c_rf::FX1, "B,D");
}

#[test]
fn w14s1_root_rehearsal_line_names_letters() {
    // RN's creator kit notes: the rehearsal line names `--letters B,D`;
    // R3's: one line per root with its letters.
    let rn = c_fj2::rn();
    let r3 = c_w14::r3();
    assert_eq!(c_rehearsal_of(&rn.notes("alice"), 1), c_rehearsal(1, "B,D"));
    let n3 = r3.notes("alice");
    assert_eq!(c_rehearsal_of(&n3, 1), c_rehearsal(1, "B,C,D,G,H"));
    assert_eq!(c_rehearsal_of(&n3, 2), c_rehearsal(2, "E,F"));
    // Run what you print: MR1_CARD the card's strings, the root's plate at
    // its prompt: exit 0, no words.
    let cases: [(&c_w14::Made, usize, &c_rf::FixtureRoot, &str); 3] = [
        (&rn, 1, &c_rf::FX1, "B,D"),
        (&r3, 1, &c_rf::FX3, "B,C,D,G,H"),
        (&r3, 2, &c_rf::FX4, "E,F"),
    ];
    for (m, k, root, letters) in cases {
        let line = c_rehearsal_of(&m.notes("alice"), k);
        let args = c_fj1::fill(
            &c_cmd(&line, "mr child --check"),
            &[("MR1_CARD", m.strings.clone())],
        );
        let o = c_run(&args, &c_plate(m, k));
        c_exit(&o, 0);
        c_matched(&o, root, letters);
    }
}

#[test]
fn w14s1_has_no_key_root_tail_letters() {
    // RN's command without @1's key: exit 1, the "has no key" refusal with
    // its root tail (spec §7 `create` *Root mode: keys*), <path> @1's
    // testnet path at round 0.
    let args: Vec<String> = c_fj2::rn_args()
        .into_iter()
        .filter(|x| !x.starts_with("@1="))
        .collect();
    let o = c_fj2::run_create(&args, &c_fj2::fx_stdin(&c_rf::FX1));
    c_exit(&o, 2);
    let p1 = c_fj1::path(1, 0);
    let tail = format!(
        "`mr` never generates a seed: on the offline computer, `mr child --network testnet --letters D`, root 1 typed at its prompt, prints root 1's child D's words; load them on a new or empty signer for this seat, and on no other unless its own seed is backed up, with no passphrase and export the key at {p1}; do not wipe the offline computer yet: at this sitting it is wiped once, at its end, after the closing checklist (the wipe line, its last step)"
    );
    let e = c_m11::err(&o);
    assert!(e.contains(&tail), "{e}");
    // Run what you print (no card), FX1 typed at its prompt: exit 0, D's
    // words only.
    let r = c_run(&c_cmd(&e, "mr child --network"), c_rf::FX1.words);
    c_exit(&r, 0);
    let all = c_m11::all(&r);
    assert!(all.contains(&c_words(&c_rf::FX1, 'D')), "{all}");
    assert!(!all.contains(&c_words(&c_rf::FX1, 'B')), "{all}");
}

#[test]
fn w14s1_proc_first_sitting_step_3() {
    // `mr procedure the-first-sitting` prints step 3 with `--letters`.
    let page = c_page("the-first-sitting");
    assert!(
        c_fj2::squeezed(&page).contains("`mr child --network NET --letters LETTERS`, LETTERS the letters step 1 plans for the root (yours and your heirs'), the root's words typed at its prompt, then the same passphrase."),
        "{page}"
    );
    // Run what you print: NET testnet, LETTERS B,D (step 2's for FX1, whose
    // mask is {B, D}), FX1 on stdin: exit 0, B's and D's words.
    let w = c_fj1::fill(
        &c_cmd(&page, "mr child --network NET"),
        &[
            ("NET", c_fj1::s(&["testnet"])),
            ("LETTERS", c_fj1::s(&["B,D"])),
        ],
    );
    let o = c_run(&w, c_rf::FX1.words);
    c_exit(&o, 0);
    let all = c_m11::all(&o);
    for l in ['B', 'D'] {
        assert!(all.contains(&c_words(&c_rf::FX1, l)), "{l}:\n{all}");
    }
}

#[test]
fn w14s1_proc_first_sitting_step_7() {
    // The page prints step 7 and its two-root paragraph so.
    let page = c_page("the-first-sitting");
    let sq = c_fj2::squeezed(&page);
    for want in [
        "`mr child --check --network NET --letters LETTERS MR1_CARD`, MR1_CARD the card's strings from `report.txt` and LETTERS the `--letters` of that root's check line there,",
        "with that root's LETTERS (its own check line);",
    ] {
        assert!(sq.contains(want), "{want}\n{page}");
    }
    let w = c_cmd(&page, "mr child --check --network NET");
    // Run what you print: RN's card, LETTERS from RN's T8 line; R3's two
    // roots, each with its own T8 line's LETTERS and plate: exit 0.
    let rn = c_fj2::rn();
    let r3 = c_w14::r3();
    let cases: [(&c_w14::Made, usize, &c_rf::FixtureRoot); 3] = [
        (&rn, 1, &c_rf::FX1),
        (&r3, 1, &c_rf::FX3),
        (&r3, 2, &c_rf::FX4),
    ];
    for (m, k, root) in cases {
        let t8 = c_t8_of(&c_fj2::checklist_of(&m.stdout), k);
        let letters = c_value_of(&c_cmd(&t8, "mr child --check"), "--letters");
        let args = c_fj1::fill(
            &w,
            &[
                ("NET", c_fj1::s(&["testnet"])),
                ("LETTERS", vec![letters.clone()]),
                ("MR1_CARD", m.strings.clone()),
            ],
        );
        let o = c_run(&args, &c_plate(m, k));
        c_exit(&o, 0);
        c_matched(&o, root, &letters);
    }
}

#[test]
fn w14s1_proc_refuses_root_step_2_2() {
    // `mr procedure when-create-refuses-a-root` prints step 2.2 so.
    let page = c_page("when-create-refuses-a-root");
    assert!(
        c_fj2::squeezed(&page).contains("run `mr child --network NET --letters LETTERS` (LETTERS as in \"The first sitting\" step 3). First make sure that every other seed on the signers is written down elsewhere; only then load its words. Export again, and run `create` again."),
        "{page}"
    );
    // Run what you print as step 3's: NET testnet, LETTERS B,D, FX1: exit 0,
    // B's and D's words.
    let w = c_fj1::fill(
        &c_cmd(&page, "mr child --network NET"),
        &[
            ("NET", c_fj1::s(&["testnet"])),
            ("LETTERS", c_fj1::s(&["B,D"])),
        ],
    );
    let o = c_run(&w, c_rf::FX1.words);
    c_exit(&o, 0);
    let all = c_m11::all(&o);
    for l in ['B', 'D'] {
        assert!(all.contains(&c_words(&c_rf::FX1, l)), "{l}:\n{all}");
    }
}

#[test]
fn w14s1_proc_restoring_two_root_plates() {
    // `mr procedure restoring-from-the-root-plate` prints it.
    let page = c_page("restoring-from-the-root-plate");
    assert!(
        c_fj2::squeezed(&page).contains("To tell the plates apart, run `mr child --check --network NET --letters LETTERS MR1_CARD` with each, LETTERS the letters your notes' line \"root N: … it has grown letters …\" gives for the root you want:"),
        "{page}"
    );
    let w = c_cmd(&page, "mr child --check --network NET");
    // Run what you print on R3: each root's LETTERS from its rehearsal line,
    // with each plate.
    let r3 = c_w14::r3();
    let n3 = r3.notes("alice");
    let run = |k: usize, plate: usize| {
        let letters = c_value_of(
            &c_cmd(&c_rehearsal_of(&n3, k), "mr child --check"),
            "--letters",
        );
        let args = c_fj1::fill(
            &w,
            &[
                ("NET", c_fj1::s(&["testnet"])),
                ("LETTERS", vec![letters]),
                ("MR1_CARD", r3.strings.clone()),
            ],
        );
        c_run(&args, &c_plate(&r3, plate))
    };
    // Root 1's LETTERS (B,C,D,G,H) with FX3: exit 0, no words.
    let o = run(1, 1);
    c_exit(&o, 0);
    assert!(
        c_m11::all(&o).contains("this plate names letters B, C, D, G and H"),
        "{}",
        c_m11::all(&o)
    );
    c_matched(&o, &c_rf::FX3, "B,C,D,G,H");
    // With FX4: exit 1 (W-14 stage 3).
    let o = run(1, 2);
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o).contains("letter B (seat @")
            && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
    // Root 2's (E,F) with FX4: exit 0; with FX3: exit 1.
    let o = run(2, 2);
    c_exit(&o, 0);
    c_matched(&o, &c_rf::FX4, "E,F");
    let o = run(2, 1);
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o).contains("letter E (seat @")
            && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
}

#[test]
fn w14s1_proc_restoring_own_letters_only() {
    // The page prints step 2 so.
    let page = c_page("restoring-from-the-root-plate");
    assert!(
        c_fj2::squeezed(&page).contains("YOUR_LETTERS are your own root-made letters only, less every heir's, so no heir's words are printed (`mr child` prints the words of `--letters` alone)."),
        "{page}"
    );
    // RN's J11 line's command, `mr child --network testnet --letters B
    // MR1_CARD`, with FX1's plate: exit 0, B's words, none of D's.
    let rn = c_fj2::rn();
    let j11 = c_line(
        &rn.notes("alice"),
        "if every signer of yours is lost or broken: your restore line is",
        "",
    );
    let w = c_cmd(&j11, "mr child --network");
    assert_eq!(
        w,
        c_fj1::s(&[
            "child",
            "--network",
            "testnet",
            "--letters",
            "B",
            "MR1_CARD"
        ])
    );
    let args = c_fj1::fill(&w, &[("MR1_CARD", rn.strings.clone())]);
    let o = c_run(&args, &c_plate(&rn, 1));
    c_exit(&o, 0);
    let all = c_m11::all(&o);
    assert!(all.contains(&c_words(&c_rf::FX1, 'B')), "{all}");
    assert!(!all.contains(&c_words(&c_rf::FX1, 'D')), "{all}");
}

#[test]
fn w14s1_proc_restoring_later_cards() {
    // The page's "Later cards" paragraph prints so.
    let page = c_page("restoring-from-the-root-plate");
    assert!(
        c_fj2::squeezed(&page).contains("give `create` on each the flags of the line \"later cards …\" in the kit notes of this set's newest card, as printed (`--root-letters …` and `--grown none`)."),
        "{page}"
    );
    // Run what you print: RA's command with its `--root-letters B,D`
    // replaced by the flags of RN's later-card line (RN's creator kit
    // notes): exit 0, RA's card strings.
    let rn = c_fj2::rn();
    let later = c_line(
        &rn.notes("alice"),
        "later cards are addenda or successors",
        "",
    );
    let flags = c_fj1::shell_words(&c_spans(&later, "--root-letters")[0]);
    assert_eq!(
        flags,
        c_fj1::s(&["--root-letters", "B,D", "--grown", "none"])
    );
    let mut args = c_w14::without_root_letters(&c_fj2::ra_args(&rn, &[]));
    args.extend(flags);
    let o = c_fj2::run_create(&args, "");
    c_exit(&o, 0);
    assert_eq!(
        c_fj1::card_strings_of(&o),
        c_fj2::ra(&rn).strings,
        "RA's card"
    );
}

#[test]
fn w14s1_proc_rehearsing_root_step_1() {
    // `mr procedure rehearsing-the-root` prints step 1 so.
    let page = c_page("rehearsing-the-root");
    assert!(
        c_fj2::squeezed(&page).contains("`mr child --check --network NET --letters LETTERS MR1_CARD`, LETTERS the `--letters` your kit notes' rehearsal line gives for root N, typing root N's plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none)."),
        "{page}"
    );
    // Run what you print: RN's rehearsal line's letters, FX1's plate: exit 0.
    let rn = c_fj2::rn();
    let letters = c_value_of(
        &c_cmd(&c_rehearsal_of(&rn.notes("alice"), 1), "mr child --check"),
        "--letters",
    );
    let args = c_fj1::fill(
        &c_cmd(&page, "mr child --check --network NET"),
        &[
            ("NET", c_fj1::s(&["testnet"])),
            ("LETTERS", vec![letters]),
            ("MR1_CARD", rn.strings.clone()),
        ],
    );
    let o = c_run(&args, &c_plate(&rn, 1));
    c_exit(&o, 0);
    c_matched(&o, &c_rf::FX1, "B,D");
}

// ---- section P ----
// Spec §5e *Root-made seats: `--root-letters`* and *`--grown none`* (W-14
// stage 1): the parser, the refusals read together, their order, the union
// and the texts. Every expected text is the spec's, `\"` read as `"`.

/// The parser's text for a `--root-letters` value at argv position `p`
/// (spec §5e: "invalid value for '--root-letters <[N:]L,…>' at position
/// <p> (not echoed): <reason>").
fn p_root_letters_parse(p: usize, reason: &str) -> String {
    format!("invalid value for '--root-letters <[N:]L,…>' at position {p} (not echoed): {reason}")
}

/// The spec's <reason> for any value but `none`.
const P_VALUE_REASON: &str = "give root letters B to P, comma-separated; with two or more roots, one `--root-letters <n>:<letters>` per root, <n> from 1";

/// The spec's <reason> for a value whose letters part is `none`.
const P_NONE_REASON: &str = "a root that made no seat is not taken: every root makes at least one seat on its first card, and its value lists its letters, as the line \"later cards …\" in the kit notes of this set's newest card prints them";

/// Refusal 1 (spec §5e *Root-made seats*), without "mr: ".
const P_RULE1: &str = "`--root-letters`: give one bare list (a set with one root) or one `<n>:<letters>` per root, not both";

/// Refusal 2, without "mr: ".
fn p_rule2(n: usize) -> String {
    format!("`--root-letters`: root {n} is given twice: give one value per root")
}

/// Refusal 3, without "mr: ".
fn p_rule3(l: char, n: usize, m: usize) -> String {
    format!(
        "`--root-letters`: letter {l} is in the lists of roots {n} and {m}: one letter is one seed"
    )
}

/// Refusal 4, without "mr: ".
fn p_rule4(n: usize, top: usize) -> String {
    format!("`--root-letters`: root {n} has no value: give one value per root, 1 … {top}")
}

/// `--grown` given twice (spec §5e *`--grown none`*), without "mr: ".
const P_GROWN_TWICE: &str = "`--grown none` names no seed: give it alone";

/// T25 (AT23) for one root on testnet (spec §5e *`--root-first-card`*),
/// without "mr: ", <n> 1 and <network> "testnet".
const P_AT23: &str = "`--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from root 1 on testnet (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed root 1 made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)";

/// AT87c (spec §5e *Root-made seats*), with "mr: ".
fn p_at87c(l: char, list: &str) -> String {
    format!(
        "mr: `--root-letters`: letter {l} fills no seat of the cards given (their letters: {list}). Copy the values again: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root). If {l} is not in that line, give its values exactly; if it is, a successor replaced its seat, so give the retired card that has it with `--card`, or leave {l} out"
    )
}

/// The required-`--root-letters` refusal (spec §5e, "Required with
/// `--supersedes` and `--root -`"), without "mr: ".
const P_NEEDED: &str = "`--root` on `--supersedes` needs `--root-letters`, the letters your old roots made (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root)): a new root must replace every seat they fill";

/// `--root-letters`' help, both forms (spec §5e), after its value name.
const P_ROOT_LETTERS_HELP: &str = "--root-letters <[N:]L,…> The letters your set's roots made, on a later card of a set made with `--root`: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root): `create` then prints each root's move check, and a new root (`--root -`) must replace every seat they fill";

/// `--grown`'s help, both forms (spec §5e *`--grown none`*), after its
/// value name.
const P_GROWN_HELP: &str = "--grown <none> The seeds of this set grown from another seat's seed, as the line \"later cards …\" in the kit notes of this set's newest card prints them: `none`";

/// The parser's text for a `--grown` value at argv position `p` (spec §5e
/// *`--grown none`*).
fn p_grown_parse(p: usize) -> String {
    format!(
        "invalid value for '--grown <none>' at position {p} (not echoed): give `none`, as the line \"later cards …\" in the kit notes of this set's newest card prints it"
    )
}

/// The argv position `mr` names for `args[i]` when `args` runs through
/// `fj2_common::run_create` (argv `mr create <args> …`; `mr` counts the
/// program as 0, so `args[i]` is at `i + 2`: §7 *Input and output*).
fn p_pos(i: usize) -> usize {
    i + 2
}

/// The index in `args` of the value after the `k`-th (0-based) `flag`.
fn p_value_at(args: &[String], flag: &str, k: usize) -> usize {
    args.iter()
        .enumerate()
        .filter(|(_, x)| *x == flag)
        .nth(k)
        .unwrap_or_else(|| panic!("no {flag} #{k} in {args:?}"))
        .0
        + 1
}

/// The `--root-letters` values of `m`'s later-card line (spec §5e *The
/// later-card line on every card*), as printed in its creator kit notes:
/// the backticked flags after "as printed: ", each value after a
/// `--root-letters`.
fn p_later_card_values(m: &crate::fj1_common::Made) -> Vec<String> {
    let line = m
        .notes("alice")
        .into_iter()
        .find(|l| l.starts_with("later cards are addenda or successors"))
        .unwrap_or_else(|| panic!("no later-card line in:\n{}", m.stdout));
    let at = line.find("as printed: `").expect("the flags span") + "as printed: `".len();
    let end = line[at..].find('`').expect("a closed span") + at;
    let words: Vec<&str> = line[at..end].split_whitespace().collect();
    let vals: Vec<String> = words
        .windows(2)
        .filter(|w| w[0] == "--root-letters")
        .map(|w| w[1].to_owned())
        .collect();
    assert!(!vals.is_empty(), "no --root-letters value in {line:?}");
    vals
}

/// A `--root-letters` value as the parser reads it, for a hand-built
/// `CreateRequest` (a test-side reading of the value: B … P are 1 … 15).
fn p_rl(n: Option<usize>, letters: &str) -> (Option<usize>, std::collections::BTreeSet<u8>) {
    (n, letters.bytes().map(|b| b - b'A').collect())
}

/// R3A's `CreateRequest`, built by hand: each field as R3A's flags give it
/// (`w14s1_common::r3a_args`), the tip `root_fixtures::tip_args("testnet")`.
fn p_r3a_request(r3: &crate::fj1_common::Made) -> mr_codec::api::CreateRequest {
    use crate::fj1_common::key;
    use crate::fj2_common::fxkey;
    use crate::root_fixtures::FX3;
    let mut a = mr_codec::api::CreateRequest::default();
    a.addendum_to = Some(r3.value());
    a.no_other_addenda = true;
    a.shapes = Some(w14s1_common::r3a_shapes().into());
    a.word1 = vec![format!("@7={}", crate::fj1_common::word1('I', 7))];
    a.keys.keys = vec![fxkey(&FX3, 'B', 0, 0), key('I', 7, 0)];
    a.role = [
        "alice=creator:B,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G",
        "ivy=cosigner:I",
    ]
    .map(str::to_owned)
    .to_vec();
    a.root_letters = vec![p_rl(Some(1), "BCDGH"), p_rl(Some(2), "EF")];
    a.grown = vec![mr_codec::chain_text::GrownValue::None];
    a.no_other_cards_on_these_paths = true;
    p_tip(&mut a);
    a
}

/// RNR's `CreateRequest`, built by hand: each field as RNR's flags give it
/// (`fj2_common::rnr_args`), `--root-first-card` left out.
fn p_rnr_request(rn: &crate::fj1_common::Made) -> mr_codec::api::CreateRequest {
    use crate::fj2_common::{fxkey, fxword1};
    use crate::root_fixtures::FX4;
    let mut a = mr_codec::api::CreateRequest::default();
    a.supersedes = Some(rn.value());
    a.no_other_addenda = true;
    a.root = vec!["-".to_owned()];
    a.root_first_card = false;
    a.root_letters = vec![p_rl(None, "BD")];
    a.seat_map = Some("E,F".to_owned());
    a.replace = vec!["@0".to_owned(), "@1".to_owned()];
    a.word1 = vec![
        format!("@0={}", fxword1(&FX4, 'E')),
        format!("@1={}", fxword1(&FX4, 'F')),
    ];
    a.keys.keys = vec![fxkey(&FX4, 'E', 0, 1), fxkey(&FX4, 'F', 1, 1)];
    a.role = vec!["alice=creator:E,F".to_owned(), "bob=heir:F".to_owned()];
    a.no_other_cards_on_these_paths = true;
    p_tip(&mut a);
    a
}

/// The testnet tip of `root_fixtures::tip_args("testnet")` on `a`.
fn p_tip(a: &mut mr_codec::api::CreateRequest) {
    let t = crate::root_fixtures::tip_args("testnet");
    a.height = Some(t[1].parse().expect("a height"));
    a.time = Some(t[3].parse().expect("a time"));
}

/// Runs `mr_codec::api::create` on `req` (testnet, `ScriptedIo::new("")`),
/// on a thread of `mr_codec::par::STACK_BYTES` as `api_parity.rs` runs the
/// library: its exit code and, for a failure, its message.
fn p_library(req: mr_codec::api::CreateRequest) -> (u8, Option<String>) {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let mut io = mr_codec::api::ScriptedIo::new("");
            let o = mr_codec::api::create(req, mr_codec::api::Network::Testnet, &mut io);
            let msg = o.result.as_ref().err().map(|f| f.message.clone());
            (o.code(), msg)
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Asserts `o` is a step-1 refusal of an input value: exit 2 (errata
/// E105; usage before), stderr exactly "mr: " and `text`, nothing on stdout.
#[track_caller]
fn p_usage(o: &std::process::Output, text: &str) {
    p_exit(o, 2, text);
}

/// Asserts `o` is a step-1 refusal with exit `code`, stderr exactly "mr: "
/// and `text`, nothing on stdout.
#[track_caller]
fn p_exit(o: &std::process::Output, code: i32, text: &str) {
    use crate::fj1_common::{exit, out, stderr_is};
    exit(o, code);
    stderr_is(o, &[format!("mr: {text}")]);
    assert_eq!(out(o), "", "nothing on stdout");
}

/// Asserts `o` is the parser's refusal: exit 2, stderr holds `text` (after
/// clap's "error: "), nothing on stdout.
fn p_parser(o: &std::process::Output, text: &str) {
    use crate::fj1_common::{err, exit, out};
    exit(o, 2);
    assert_eq!(
        err(o).lines().next(),
        Some(format!("error: {text}").as_str()),
        "stderr:\n{}",
        err(o)
    );
    assert_eq!(out(o), "", "nothing on stdout");
}

#[test]
fn w14s1_flag_root_letters_values() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `B,D`, `1:B,D`, `b,d`, ` B , D ` and `B,B,D`:
    // exit 0, one card (RA's: the values change no seat of it); R3A's
    // command: exit 0; RN's command with `--root-letters B,D`: exit 2,
    // clap's text naming `--addendum-to` and `--supersedes`.
    let rn = rn();
    let ra = ra(&rn);
    for v in ["B,D", "1:B,D", "b,d", " B , D ", "B,B,D"] {
        let m = create_in(&with_root_letters(&ra_args(&rn, &[]), &[v]), "");
        assert_eq!(m.strings, ra.strings, "{v:?} makes RA's card");
    }
    let r3 = r3();
    let o = create_out(&r3a_args(&r3, &[]), "");
    exit(&o, 0);
    let mut a = rn_args();
    a.extend(s(&["--root-letters", "B,D"]));
    let o = run_create(&a, &fx_stdin(FX_1));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided:\n  <--addendum-to <mr1>|--supersedes <mr1>>",
    );
    no_root_prompt(&o);
}

#[test]
fn w14s1_root_letters_value_refused() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with each of these values: exit 2, the parser's
    // text with <p> the value's position; nothing on stdout.
    let rn = rn();
    for bad in [
        "A", "B,Q", "0:B", "01:B", "16:B", "1:", ":B", "1 :B", "x:B", "1:B:D",
    ] {
        let a = with_root_letters(&ra_args(&rn, &[]), &[bad]);
        let p = p_pos(p_value_at(&a, "--root-letters", 0));
        let o = create_out(&a, "");
        p_parser(&o, &p_root_letters_parse(p, P_VALUE_REASON));
    }
}

#[test]
fn w14s1_root_letters_none_refused() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `none`, `NONE` and ` none `; R3A's with
    // `1:none` in place of its `1:` value and `2:None` in place of its `2:`
    // value: exit 2, the parser's text with the cut's reason in full.
    let rn = rn();
    for bad in ["none", "NONE", " none "] {
        let a = with_root_letters(&ra_args(&rn, &[]), &[bad]);
        let p = p_pos(p_value_at(&a, "--root-letters", 0));
        p_parser(&create_out(&a, ""), &p_root_letters_parse(p, P_NONE_REASON));
    }
    let r3 = r3();
    for (vals, k) in [(["1:none", "2:E,F"], 0), (["1:B,C,D,G,H", "2:None"], 1)] {
        let a = with_root_letters(&r3a_args(&r3, &[]), &vals);
        let p = p_pos(p_value_at(&a, "--root-letters", k));
        p_parser(&create_out(&a, ""), &p_root_letters_parse(p, P_NONE_REASON));
    }
}

#[test]
fn w14s1_root_letters_bare_and_per_root_refused() {
    use w14s1_common::*;
    // TRACE: R3A's command with `B,C --root-letters B,C`, and with
    // `B,C,D,G,H --root-letters 2:E,F`: exit 2, rule 1's text.
    let r3 = r3();
    for vals in [["B,C", "B,C"], ["B,C,D,G,H", "2:E,F"]] {
        let o = create_out(&with_root_letters(&r3a_args(&r3, &[]), &vals), "");
        p_usage(&o, P_RULE1);
    }
}

#[test]
fn w14s1_root_letters_root_twice_refused() {
    use w14s1_common::*;
    // TRACE: R3A's command with `1:B --root-letters 1:C` and with `1:B
    // --root-letters 1:B`: exit 2, rule 2's text for root 1.
    let r3 = r3();
    for vals in [["1:B", "1:C"], ["1:B", "1:B"]] {
        let o = create_out(&with_root_letters(&r3a_args(&r3, &[]), &vals), "");
        p_usage(&o, &p_rule2(1));
    }
}

#[test]
fn w14s1_root_letters_letter_in_two_roots_refused() {
    use w14s1_common::*;
    // TRACE: R3A's command with `1:B,C,D,G,H --root-letters 2:E,F,G`: rule
    // 3's text, letter G, roots 1 and 2; with `1:B,E --root-letters 2:E
    // --root-letters 3:C,E`: letter E, roots 1 and 2.
    let r3 = r3();
    let o = create_out(
        &with_root_letters(&r3a_args(&r3, &[]), &["1:B,C,D,G,H", "2:E,F,G"]),
        "",
    );
    p_usage(&o, &p_rule3('G', 1, 2));
    let o = create_out(
        &with_root_letters(&r3a_args(&r3, &[]), &["1:B,E", "2:E", "3:C,E"]),
        "",
    );
    p_usage(&o, &p_rule3('E', 1, 2));
}

#[test]
fn w14s1_root_letters_skipped_root_refused() {
    use w14s1_common::*;
    // TRACE: R3A's command with `1:B,C,D,G,H --root-letters 3:E,F`: rule 4,
    // root 2, 1 … 3; with `2:E,F` alone: root 1, 1 … 2.
    let r3 = r3();
    let o = create_out(
        &with_root_letters(&r3a_args(&r3, &[]), &["1:B,C,D,G,H", "3:E,F"]),
        "",
    );
    p_usage(&o, &p_rule4(2, 3));
    let o = create_out(&with_root_letters(&r3a_args(&r3, &[]), &["2:E,F"]), "");
    p_usage(&o, &p_rule4(1, 2));
}

#[test]
fn w14s1_root_letters_n_fifteen_taken() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // Added (section P, common rule 7: <n>'s range 1 … 15, its top): RA's
    // command with `15:B,D` alone: the parser takes it, and rule 4 refuses
    // it, "root 1 has no value: give one value per root, 1 … 15".
    let rn = rn();
    let o = create_out(&with_root_letters(&ra_args(&rn, &[]), &["15:B,D"]), "");
    p_usage(&o, &p_rule4(1, 15));
}

#[test]
fn w14s1_root_letters_refusal_order() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: the values are checked together, in rule order, the first that
    // applies refusing; T25 comes before them (§5e step 1); and the same
    // through the library (`rootrun::step1`).
    let r3 = r3();
    for (vals, want) in [
        (&["B", "1:C", "1:D"][..], P_RULE1.to_owned()),
        (&["1:B", "1:C", "3:B"][..], p_rule2(1)),
        (&["1:B,C", "2:C", "4:E"][..], p_rule3('C', 1, 2)),
    ] {
        let o = create_out(&with_root_letters(&r3a_args(&r3, &[]), vals), "");
        p_usage(&o, &want);
    }
    let rn = rn();
    let a = crate::fj1_common::drop_flag(rnr_args(&rn, &[]), "--root-first-card", 0);
    let o = create_out(&with_root_letters(&a, &["B", "1:C"]), &fx_stdin(FX_4));
    p_exit(&o, 8, P_AT23);
    // The library: R3A's request with two bare values; RNR's without
    // `root_first_card`, with the same two.
    let mut req = p_r3a_request(&r3);
    req.root_letters = vec![p_rl(None, "BCDGH"), p_rl(None, "EF")];
    assert_eq!(p_library(req), (2, Some(P_RULE1.to_owned())));
    let mut req = p_rnr_request(&rn);
    req.root_letters = vec![p_rl(None, "BCDGH"), p_rl(None, "EF")];
    assert_eq!(p_library(req), (8, Some(P_AT23.to_owned())));
}

#[test]
fn w14s1_root_letters_union() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: R3A's command with its two values and with the bare union
    // `B,C,D,E,F,G,H`: the same card strings, and each prints AT28 (G31's
    // and AT28's texts aside); R3A's command with its `2:` value replaced by
    // `2:E,F,J`, its `1:` value kept: exit 1, AT87c for J (the union holds
    // J, which no seat of R3 has).
    let r3 = r3();
    let two = r3a(&r3);
    let union = create_in(
        &with_root_letters(&r3a_args(&r3, &[]), &["B,C,D,E,F,G,H"]),
        "",
    );
    assert_eq!(union.strings, two.strings, "the union makes R3A's card");
    for m in [&two, &union] {
        assert_eq!(
            m.lines()
                .iter()
                .filter(|l| l.starts_with(AT28_HEAD))
                .count(),
            1,
            "AT28 once in:\n{}",
            m.stdout
        );
    }
    let o = create_out(
        &with_root_letters(&r3a_args(&r3, &[]), &["1:B,C,D,G,H", "2:E,F,J"]),
        "",
    );
    exit(&o, 2);
    stderr_is(&o, &[p_at87c('J', "B, C, D, E, F, G and H")]);
}

#[test]
fn w14s1_at87c_text() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `--root-letters B,D,J`: exit 1, AT87c for J
    // exactly. Its advice followed (FOLLOWUPS `w14s1-runs-owed` (12)): RA's
    // command with the `--root-letters` values of RN's later-card line, as
    // printed, in place of `B,D,J`: exit 0.
    let rn = rn();
    let o = create_out(&with_root_letters(&ra_args(&rn, &[]), &["B,D,J"]), "");
    exit(&o, 2);
    stderr_is(&o, &[p_at87c('J', "B and D")]);
    lacks(&out(&o), "card digest:");
    let vals = p_later_card_values(&rn);
    let refs: Vec<&str> = vals.iter().map(String::as_str).collect();
    let o = create_out(&with_root_letters(&ra_args(&rn, &[]), &refs), "");
    exit(&o, 0);
}

#[test]
fn w14s1_flag_root_letters_help() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    // TRACE: `create --help` and `-h`: `--root-letters <[N:]L,…>` with
    // §5e's help in full, once.
    for flag in ["--help", "-h"] {
        let o = run(&s(&["create", flag]));
        exit(&o, 0);
        assert_eq!(
            squeeze(&out(&o)).matches(P_ROOT_LETTERS_HELP).count(),
            1,
            "create {flag}:\n{}",
            out(&o)
        );
    }
}

#[test]
fn w14s1_root_letters_needed_text() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RNR's command without `--root-letters`: exit 2, the text
    // exactly, nothing read from stdin. Its advice followed (FOLLOWUPS
    // `w14s1-runs-owed` (13)): RNR's command with the `--root-letters`
    // values of RN's later-card line, as printed, added: exit 0.
    let rn = rn();
    let bare = without_root_letters(&rnr_args(&rn, &[]));
    let o = create_out(&bare, &fx_stdin(FX_4));
    p_exit(&o, 64, P_NEEDED);
    no_root_prompt(&o);
    let mut a = bare.clone();
    for v in p_later_card_values(&rn) {
        a.extend(["--root-letters".to_owned(), v]);
    }
    let o = create_out(&a, &fx_stdin(FX_4));
    exit(&o, 0);
}

#[test]
fn w14s1_flag_grown_none_create() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `--grown none`, `--grown NONE` and `--grown
    // " none "`: exit 0, stdout equal to RA's without it; RN's command with
    // `--grown none`: exit 2, clap's text naming `--addendum-to` and
    // `--supersedes`; `create --help`, both forms: `--grown <none>` with
    // §5e's help.
    let rn = rn();
    let ra = ra(&rn);
    for v in ["none", "NONE", " none "] {
        let m = create_in(&ra_args(&rn, &["--grown", v]), "");
        assert_eq!(m.stdout, ra.stdout, "--grown {v:?} changes nothing");
    }
    let mut a = rn_args();
    a.extend(s(&["--grown", "none"]));
    let o = run_create(&a, &fx_stdin(FX_1));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided:\n  <--addendum-to <mr1>|--supersedes <mr1>>",
    );
    no_root_prompt(&o);
    for flag in ["--help", "-h"] {
        let o = run(&s(&["create", flag]));
        exit(&o, 0);
        assert_eq!(
            squeeze(&out(&o)).matches(P_GROWN_HELP).count(),
            1,
            "create {flag}:\n{}",
            out(&o)
        );
    }
}

#[test]
fn w14s1_grown_value_refused() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `--grown K=D`, `--grown x` and `--grown ""`:
    // exit 2, the parser's text with <p> the value's position.
    let rn = rn();
    for bad in ["K=D", "x", ""] {
        let a = ra_args(&rn, &["--grown", bad]);
        let p = p_pos(p_value_at(&a, "--grown", 0));
        p_parser(&create_out(&a, ""), &p_grown_parse(p));
    }
}

#[test]
fn w14s1_grown_twice_refused() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // TRACE: RA's command with `--grown none --grown none`: exit 2, the
    // repeat's text; with `--root-letters 1:B --root-letters 1:B` as well:
    // rule 2's (the `--root-letters` refusals come first); the library: R3A's
    // request with two `GrownValue::None`: the repeat's text; with two bare
    // values as well: rule 1's; RNR's, `root_first_card` false, with two
    // `GrownValue::None`: T25 (AT23).
    let rn = rn();
    let twice = ra_args(&rn, &["--grown", "none", "--grown", "none"]);
    p_exit(&create_out(&twice, ""), 64, P_GROWN_TWICE);
    let o = create_out(&with_root_letters(&twice, &["1:B", "1:B"]), "");
    p_usage(&o, &p_rule2(1));
    let none2 = || {
        vec![
            mr_codec::chain_text::GrownValue::None,
            mr_codec::chain_text::GrownValue::None,
        ]
    };
    let r3 = r3();
    let mut req = p_r3a_request(&r3);
    req.grown = none2();
    assert_eq!(p_library(req), (64, Some(P_GROWN_TWICE.to_owned())));
    let mut req = p_r3a_request(&r3);
    req.grown = none2();
    req.root_letters = vec![p_rl(None, "BCDGH"), p_rl(None, "EF")];
    assert_eq!(p_library(req), (2, Some(P_RULE1.to_owned())));
    let mut req = p_rnr_request(&rn);
    req.grown = none2();
    assert_eq!(p_library(req), (8, Some(P_AT23.to_owned())));
}

#[test]
fn w14s1_grown_twice_after_root_letters_needed() {
    use crate::fj2_common::*;
    use w14s1_common::*;
    // Added (section P, common rule 7: a stated order): RNR's command
    // without `--root-letters` and with `--grown none --grown none`: exit 2,
    // the required-`--root-letters` text, not the repeat's ("after the
    // `--root-letters` refusals above", spec §5e *`--grown none`*).
    let rn = rn();
    let a = without_root_letters(&rnr_args(&rn, &["--grown", "none", "--grown", "none"]));
    p_exit(&create_out(&a, &fx_stdin(FX_4)), 64, P_NEEDED);
}

// ---- section K ----

/// Section K: the later-card line (spec §5e *The later-card line on every
/// card*) with `roots` roots and \<root values\> `values`, the procedure
/// pointer printed as §5c prints it. Literal of the spec.
pub(crate) fn k_later_card_line(roots: usize, values: &str) -> String {
    let word = if roots == 1 { "root" } else { "roots" };
    format!(
        "later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: see \"Restoring from the root plate\" in `mr --help`) or their keys; this set has {roots} {word}: give `create` on every later card of this set these flags, as printed: `{values} --grown none`, and `mr lost-or-stolen` on this set the same flags"
    )
}

/// Section K: the head every later-card line opens with.
pub(crate) const K_LATER_CARD_HEAD: &str = "later cards are addenda or successors";

/// Section K: G31 given `--root-letters` (spec §5e *Printed back on every
/// later card*), \<flags\> `flags`, \<N\> `roots`. Literal of the spec.
pub(crate) fn k_g31(flags: &str, roots: usize) -> String {
    let word = if roots == 1 { "root" } else { "roots" };
    format!(
        "root values given: `{flags}`; this set has {roots} {word}. If the line \"later cards …\" in the kit notes of this set's newest card gives a root value that is not here, or other letters, stop and run `create` again with its values as printed: a value left out is lost from this card's notes and from every later kit's"
    )
}

/// Section K: G31 without `--root-letters` (spec §5e *Printed back on
/// every later card*). Literal of the spec.
pub(crate) const K_G31_NONE: &str = "root values given: none: this run reads this set as made without a root. If the kit notes of this set's newest card have a line \"later cards …\", stop and run `create` again with its flags as printed: a value left out is lost from this card's notes and from every later kit's";

/// Section K: AT26b (spec §5e *Printed back*), \<values\> `values` (with
/// its `--root-letters`), \<seats\> `seats`. Literal of the spec.
pub(crate) fn k_at26b(values: &str, seats: &str) -> String {
    format!(
        "`{values}`: root-made seats {seats}; every other seat is an ordinary seed to this run. If the line \"later cards …\" in the kit notes of this set's newest card names a letter that is not in its root's value here, or a root that has no value here, stop and run `create` again with its `--root-letters` values as printed: a letter left out keeps that seat's old-root seed on this card"
    )
}

/// Section K: one root command of AT28 or of the successor's rehearsal line
/// (spec §5e), root `n`, \<root n's letters\> `letters`, then `tail` (AT28:
/// the new card's strings and \<chain cards\>; the rehearsal line:
/// `MR1_CARD`), on testnet.
pub(crate) fn k_root_command(n: usize, letters: &str, tail: &str) -> String {
    format!(
        "with root {n}'s plate, `mr child --check --network testnet --letters {letters} {tail}`"
    )
}

/// Section K: AT28's tail: `new`'s strings bare, then `--card <value>` for
/// each of `chain` as §5d prints a flag's value.
pub(crate) fn k_at28_tail(
    new: &crate::fj1_common::Made,
    chain: &[&crate::fj1_common::Made],
) -> String {
    let mut t = new.strings.join(" ");
    for c in chain {
        t.push_str(" --card ");
        t.push_str(&crate::fj2_common::printed_value(c));
    }
    t
}

/// Section K: AT28 (spec §5e *The move check T21 on a later card*), its
/// \<root commands\> `cmds` ([`k_root_command`]s). Literal of the spec.
pub(crate) fn k_at28(cmds: &[String]) -> String {
    format!(
        "before you engrave this card or deposit anything: take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): {}; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back",
        cmds.join("; ")
    )
}

/// Section K: AT28 of a run whose `--root-letters` gives one root (the bare
/// list, or a lone `1:` value): [`k_at28`] with the one-root clause right
/// after "deposit anything: " (spec §5e *The move check T21 on a later
/// card*; W-14 stage 1, errata E59 item 7). Literal of the spec.
pub(crate) fn k_at28_one_root(cmds: &[String]) -> String {
    k_at28(cmds).replacen(
        "deposit anything: ",
        "deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise ",
        1,
    )
}

/// Section K: the successor's root rehearsal line (spec §5e), its \<root
/// commands\> `cmds`, the pointer and the wipe line as §5c prints them.
/// Literal of the spec.
pub(crate) fn k_rehearsal(cmds: &[String]) -> String {
    format!(
        "rehearse yearly, on the offline computer, each root plate named here in turn, its ms1 string at the prompt and that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): {}; each run must exit 0 (it prints no words). If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; see \"Rehearsing the root\" in `mr --help`. Then wipe the offline computer: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down",
        cmds.join("; ")
    )
}

/// Section K: the head every successor rehearsal line opens with.
pub(crate) const K_REHEARSAL_HEAD: &str =
    "rehearse yearly, on the offline computer, each root plate named here in turn";

/// Section K: the one note of kit `kit` of `m` that begins `head`.
pub(crate) fn k_note(m: &crate::fj1_common::Made, kit: &str, head: &str) -> String {
    let n: Vec<String> = m
        .notes(kit)
        .into_iter()
        .filter(|l| l.starts_with(head))
        .collect();
    assert_eq!(
        n.len(),
        1,
        "kit {kit}: one note beginning {head:?}:\n{}",
        m.stdout
    );
    n[0].clone()
}

/// Section K: kit `kit` of `m` has no note beginning `head`.
pub(crate) fn k_no_note(m: &crate::fj1_common::Made, kit: &str, head: &str) {
    assert!(
        !m.notes(kit).iter().any(|l| l.starts_with(head)),
        "kit {kit}: no note beginning {head:?}:\n{}",
        m.stdout
    );
}

/// Section K (run what you print): the flags a later-card line prints, the
/// backticked span that begins `--root-letters`, split into arguments.
pub(crate) fn k_flags(line: &str) -> Vec<String> {
    let spans: Vec<&str> = line
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("--root-letters"))
        .collect();
    assert_eq!(spans.len(), 1, "one flags span in:\n{line}");
    crate::fj1_common::shell_words(spans[0])
}

/// Section K (run what you print): each `mr child …` command of a printed
/// line (AT28 or a rehearsal line), in order, split, `mr` left out.
pub(crate) fn k_child_commands(line: &str) -> Vec<Vec<String>> {
    line.split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr child "))
        .map(|x| {
            let mut w = crate::fj1_common::shell_words(x);
            assert_eq!(w.remove(0), "mr", "{line}");
            w
        })
        .collect()
}

/// Section K (run what you print): the later-card line's `mr lost-or-stolen`
/// on `card` (its strings bare), `items`, then the line's flags, the
/// network and the tip, split, `mr` left out.
pub(crate) fn k_line_los_command(
    line: &str,
    card: &crate::fj1_common::Made,
    items: &[&str],
) -> Vec<String> {
    let spans: Vec<&str> = line
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr lost-or-stolen"))
        .collect();
    assert_eq!(spans.len(), 1, "one `mr lost-or-stolen` in:\n{line}");
    let mut w = crate::fj1_common::shell_words(spans[0]);
    assert_eq!(w.remove(0), "mr", "{line}");
    w.extend(card.strings.iter().cloned());
    w.extend(items.iter().map(|x| (*x).to_owned()));
    w.extend(k_flags(line));
    w.extend(["--network".to_owned(), "testnet".to_owned()]);
    w.extend(crate::root_fixtures::tip_args("testnet"));
    w
}

/// Section K: `args` without `--grown` and its value (a fixture that gives
/// `--grown none`, before the later-card line's flags are added).
pub(crate) fn k_without_grown(args: &[String]) -> Vec<String> {
    match args.iter().position(|x| x == "--grown") {
        Some(_) => crate::fj1_common::drop_flag(args.to_vec(), "--grown", 1),
        None => args.to_vec(),
    }
}

/// Section K: `args` with its `--root-letters` (and `--grown`) values
/// replaced by `flags`, the flags of a later-card line.
pub(crate) fn k_with_flags(args: &[String], flags: &[String]) -> Vec<String> {
    let mut a = w14s1_common::without_root_letters(&k_without_grown(args));
    a.extend(flags.iter().cloned());
    a
}

/// Section K: an addendum of RN given RA with `--card` (a second addendum
/// of RN's chain), adding co-signer Jo at @3 with the ordinary seed J,
/// `flags` its root flags (row `w14s1_later_card_line_later_card`).
pub(crate) fn k_ra_addendum_args(
    rn: &crate::fj1_common::Made,
    ra: &crate::fj1_common::Made,
    flags: &[String],
) -> Vec<String> {
    use crate::fj1_common::{key, roles, s, shapes, word1};
    use crate::fj2_common::fxkey;
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rn.value(),
        "--card",
        &ra.value(),
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('J', 3)),
        "--keys",
    ]);
    a.extend([fxkey(&crate::root_fixtures::FX1, 'B', 0, 0), key('J', 3, 0)]);
    a.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:D",
        "gina=cosigner:G",
        "jo=cosigner:J",
    ]));
    a.extend(flags.iter().cloned());
    a.push("--no-other-cards-on-these-paths".to_owned());
    a
}

/// Section K: an addendum of R3 given R3A with `--card`, adding co-signer
/// Jo at @8 with the ordinary seed J, `flags` its root flags (row
/// `w14s1_later_card_line_later_card`).
pub(crate) fn k_r3a_addendum_args(
    r3: &crate::fj1_common::Made,
    r3a: &crate::fj1_common::Made,
    flags: &[String],
) -> Vec<String> {
    use crate::fj1_common::{key, roles, s, shapes, word1};
    use crate::fj2_common::fxkey;
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &r3.value(),
        "--card",
        &r3a.value(),
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@8))"]),
        "--word1",
        &format!("@8={}", word1('J', 8)),
        "--keys",
    ]);
    a.extend([fxkey(&crate::root_fixtures::FX3, 'B', 0, 0), key('J', 8, 0)]);
    a.extend(roles(&[
        "alice=creator:B,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G",
        "ivy=cosigner:I",
        "jo=cosigner:J",
    ]));
    a.extend(flags.iter().cloned());
    a.push("--no-other-cards-on-these-paths".to_owned());
    a
}

#[test]
fn w14s1_at26b_values() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use mr_codec::chain_text::{RootLetters, at26b};
    use std::collections::{BTreeMap, BTreeSet};
    let rn = rn();
    // RNR (bare `B,D`): AT26b, its two root-made seats.
    let rnr = rnr(&rn);
    has_line(&rnr.stdout, &k_at26b("--root-letters B,D", "@0 and @1"));
    // An addendum (RA) and a successor without `--root -` (RS): no AT26b.
    for (name, m) in [("RA", ra(&rn)), ("RS", rs(&rn))] {
        assert!(
            !m.lines().iter().any(|l| l.contains("`: root-made seats ")),
            "{name}: no AT26b:\n{}",
            m.stdout
        );
    }
    // RNR with `1:B,D`: the same, printed with its `1:`.
    let a = w14s1_common::with_root_letters(&rnr_args(&rn, &[]), &["1:B,D"]);
    let m = create_in(&a, &fx_stdin(FX_4));
    has_line(&m.stdout, &k_at26b("--root-letters 1:B,D", "@0 and @1"));
    // The codec, two values (letters 1 … 15 are B … P): joined by
    // " --root-letters "; <seats> "none" when empty.
    let v = RootLetters::PerRoot(BTreeMap::from([
        (1, BTreeSet::from([1u8, 3])),
        (2, BTreeSet::from([4u8])),
    ]));
    assert_eq!(
        at26b(&v, &[0, 2]),
        k_at26b("--root-letters 1:B,D --root-letters 2:E", "@0 and @2")
    );
    assert_eq!(
        at26b(&v, &[]),
        k_at26b("--root-letters 1:B,D --root-letters 2:E", "none")
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (14)): RNR's command
    // with its value from RN's later-card line, taken from the line: exit 0,
    // AT26b with that value, RNR's card.
    let flags = k_flags(&k_note(&rn, "alice", K_LATER_CARD_HEAD));
    assert_eq!(flags, s(&["--root-letters", "B,D", "--grown", "none"]));
    let a = k_with_flags(&rnr_args(&rn, &[]), &flags);
    let o = run_create(&a, &fx_stdin(FX_4));
    exit(&o, 0);
    let m = made_from(&a, &o);
    has_line(&m.stdout, &k_at26b("--root-letters B,D", "@0 and @1"));
    assert_eq!(m.strings, rnr.strings, "RNR's card");
}

#[test]
fn w14s1_g31_printed_back() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    let rn = rn();
    // RA (an addendum, bare list): one root.
    let ra = ra(&rn);
    has_line(&ra.stdout, &k_g31("--root-letters B,D", 1));
    // RS (a successor without `--root -`): the same.
    has_line(&rs(&rn).stdout, &k_g31("--root-letters B,D", 1));
    // R3A: two values, two roots.
    let r3 = w14s1_common::r3();
    let r3a = w14s1_common::r3a(&r3);
    has_line(
        &r3a.stdout,
        &k_g31("--root-letters 1:B,C,D,G,H --root-letters 2:E,F", 2),
    );
    // R3A with the bare union: one root (the catch for a dropped root).
    let bare =
        w14s1_common::with_root_letters(&w14s1_common::r3a_args(&r3, &[]), &["B,C,D,E,F,G,H"]);
    let m = create_in(&bare, "");
    has_line(&m.stdout, &k_g31("--root-letters B,C,D,E,F,G,H", 1));
    // A (an addendum, no root) and J1's S (a successor, no root): the
    // "none" form.
    let n = n();
    has_line(&a(&n).stdout, K_G31_NONE);
    has_line(&s_(&n).stdout, K_G31_NONE);
    // RNR: right after AT26b.
    let rnr = rnr(&rn);
    assert_eq!(
        line_after(&rnr.stdout, &k_at26b("--root-letters B,D", "@0 and @1")),
        k_g31("--root-letters B,D", 1)
    );
    // A first card prints no G31.
    assert!(
        !rn.lines()
            .iter()
            .any(|l| l.starts_with("root values given: ")),
        "RN: no G31:\n{}",
        rn.stdout
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (15)): RA's and R3A's
    // commands with the flags of RN's and R3's later-card lines: exit 0,
    // their cards, G31 echoing those values.
    for (first, args, card, g31) in [
        (&rn, ra_args(&rn, &[]), &ra, k_g31("--root-letters B,D", 1)),
        (
            &r3,
            w14s1_common::r3a_args(&r3, &[]),
            &r3a,
            k_g31("--root-letters 1:B,C,D,G,H --root-letters 2:E,F", 2),
        ),
    ] {
        let flags = k_flags(&k_note(first, "alice", K_LATER_CARD_HEAD));
        let a = k_with_flags(&args, &flags);
        let o = run_create(&a, "");
        exit(&o, 0);
        let m = made_from(&a, &o);
        has_line(&m.stdout, &g31);
        assert_eq!(m.strings, card.strings);
    }
}

#[test]
fn w14s1_later_card_line_root_run() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    // RN, R3 and RNR: the creator's kit notes, the line then AT31.
    let rn = rn();
    let r3 = w14s1_common::r3();
    let rnr = rnr(&rn);
    for (name, m, line) in [
        ("RN", &rn, k_later_card_line(1, "--root-letters B,D")),
        (
            "R3",
            &r3,
            k_later_card_line(2, "--root-letters 1:B,C,D,G,H --root-letters 2:E,F"),
        ),
        ("RNR", &rnr, k_later_card_line(1, "--root-letters E,F")),
    ] {
        assert_eq!(k_note(m, "alice", K_LATER_CARD_HEAD), line, "{name}");
        assert_eq!(
            line_after(&m.notes("alice").join("\n"), &line),
            AT31_TEXT,
            "{name}: AT31 right after it"
        );
    }
    // Only the creator's kit.
    k_no_note(&rn, "bob", K_LATER_CARD_HEAD);
    k_no_note(&r3, "bob", K_LATER_CARD_HEAD);
    k_no_note(&r3, "carol", K_LATER_CARD_HEAD);
    // Run what you print: R3's flags as R3A's `--root-letters` and
    // `--grown` flags: exit 0, R3A's card.
    let flags = k_flags(&k_note(&r3, "alice", K_LATER_CARD_HEAD));
    let a = k_with_flags(&w14s1_common::r3a_args(&r3, &[]), &flags);
    let o = run_create(&a, "");
    exit(&o, 0);
    assert_eq!(
        made_from(&a, &o).strings,
        w14s1_common::r3a(&r3).strings,
        "R3A's card"
    );
    // RN's flags added to `fj3_refuse_at34`'s run (`mr lost-or-stolen <RN>
    // root --held @0` and the tip), the line's own `mr lost-or-stolen`:
    // exit 0.
    let printed = k_note(&rn, "alice", K_LATER_CARD_HEAD);
    let cmd = k_line_los_command(&printed, &rn, &["root", "--held", "@0"]);
    exit(&crate::fj1_common::run(&cmd), 0);
}

#[test]
fn w14s1_later_card_line_later_card() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    const AT72_HEAD: &str = "Yearly: run `mr export` with every card of this set";
    let rn = rn();
    // RA: the line in the creator's kit notes, right after the block table
    // (its last row, letter P) and the root index line (3.4), before AT72 and AT73.
    let ra = ra(&rn);
    let line = k_later_card_line(1, "--root-letters B,D");
    let notes = ra.notes("alice");
    let at = notes
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("RA: the later-card line:\n{}", ra.stdout));
    assert!(
        notes[at - 3].starts_with("P: ")
            && notes[at - 2].starts_with("without `mr`, shape 0, slot 0: ")
            && notes[at - 1].starts_with("root 1: it has grown letters "),
        "RA: after the block table, the line without `mr` and the root index line: {:?}",
        &notes[at.saturating_sub(4)..=at]
    );
    let at72 = notes
        .iter()
        .position(|l| l.starts_with(AT72_HEAD))
        .expect("AT72");
    let at73 = notes
        .iter()
        .position(|l| l.starts_with("alice's journal is kept"))
        .expect("AT73");
    assert!(at < at72 && at72 < at73, "RA: before AT72 and AT73");
    assert_eq!(k_note(&ra, "alice", K_LATER_CARD_HEAD), line);
    // RS: right before the successor's root rehearsal line.
    let rs = rs(&rn);
    let notes = rs.notes("alice");
    assert_eq!(k_note(&rs, "alice", K_LATER_CARD_HEAD), line);
    let at = notes.iter().position(|l| *l == line).expect("RS's line");
    assert!(
        notes[at + 1].starts_with(K_REHEARSAL_HEAD),
        "RS: the rehearsal line next:\n{}",
        rs.stdout
    );
    // R3A: two roots.
    let r3 = w14s1_common::r3();
    let r3a = w14s1_common::r3a(&r3);
    assert_eq!(
        k_note(&r3a, "alice", K_LATER_CARD_HEAD),
        k_later_card_line(2, "--root-letters 1:B,C,D,G,H --root-letters 2:E,F")
    );
    // A (no `--root-letters`): no line in any kit; the co-signers' and the
    // heirs' kits: none.
    let n = n();
    let a1 = a(&n);
    for kit in ["alice", "bob", "carol", "dan"] {
        k_no_note(&a1, kit, K_LATER_CARD_HEAD);
    }
    k_no_note(&ra, "gina", K_LATER_CARD_HEAD);
    k_no_note(&ra, "bob", K_LATER_CARD_HEAD);
    k_no_note(&r3a, "ivy", K_LATER_CARD_HEAD);
    k_no_note(&r3a, "bob", K_LATER_CARD_HEAD);
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (17)): RS's line on
    // an addendum of RS with `--card <RN>` (RSA's command with those
    // flags); RA's and R3A's lines on an addendum of each: exit 0, G31
    // echoing the line's values.
    let flags = k_flags(&k_note(&rs, "alice", K_LATER_CARD_HEAD));
    let a = k_with_flags(&rsa_args(&rs, &rn, &[]), &flags);
    let o = run_create(&a, "");
    exit(&o, 0);
    has_line(&out(&o), &k_g31("--root-letters B,D", 1));
    assert_eq!(
        made_from(&a, &o).strings,
        rsa(&rs, &rn).strings,
        "RSA's card"
    );
    let flags = k_flags(&k_note(&ra, "alice", K_LATER_CARD_HEAD));
    let o = run_create(&k_ra_addendum_args(&rn, &ra, &flags), "");
    exit(&o, 0);
    has_line(&out(&o), &k_g31("--root-letters B,D", 1));
    let flags = k_flags(&k_note(&r3a, "alice", K_LATER_CARD_HEAD));
    let o = run_create(&k_r3a_addendum_args(&r3, &r3a, &flags), "");
    exit(&o, 0);
    has_line(
        &out(&o),
        &k_g31("--root-letters 1:B,C,D,G,H --root-letters 2:E,F", 2),
    );
}

#[test]
fn w14s1_at28_per_root() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    // R3A: one command per root, right before "1. Engrave this addendum".
    let r3 = w14s1_common::r3();
    let r3a = w14s1_common::r3a(&r3);
    let tail = k_at28_tail(&r3a, &[&r3]);
    let at28 = line_before(&r3a, ENGRAVE_ADDENDUM);
    assert_eq!(
        at28,
        k_at28(&[
            k_root_command(1, "B,C,D,G,H", &tail),
            k_root_command(2, "E,F", &tail),
        ])
    );
    // Run what you print: each command with its plate: exit 0.
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 2);
    for (cmd, root) in cmds.iter().zip([FX_3, FX_4]) {
        let o = mr_with(cmd, &fx_stdin(root));
        exit(&o, 0);
    }
    // RA: the one-root clause, then root 1 alone, `--letters B,D` (RN's
    // later-card line says "this set has 1 root", so the clause's
    // "otherwise" applies).
    let rn = rn();
    let ra = ra(&rn);
    let at28 = line_before(&ra, ENGRAVE_ADDENDUM);
    assert_eq!(
        at28,
        k_at28_one_root(&[k_root_command(1, "B,D", &k_at28_tail(&ra, &[&rn]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    exit(&mr_with(&cmds[0], &fx_stdin(FX_1)), 0);
}

#[test]
fn w14s1_at28_root_off_card_not_named() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    let r3 = w14s1_common::r3();
    // R3S (root 2's E and F replaced): root 1 alone, no one-root clause.
    let r3s = w14s1_common::r3s(&r3);
    let at28 = line_before(&r3s, ENGRAVE_SUCCESSOR);
    assert_eq!(
        at28,
        k_at28(&[k_root_command(1, "B,C,D,G,H", &k_at28_tail(&r3s, &[&r3]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    exit(&mr_with(&cmds[0], &fx_stdin(FX_3)), 0);
    // R3A with the bare union, and with the lone `1:B,C,D,E,F,G,H`: AT28
    // opens with the one-root clause, then one command, root 1, every
    // letter, which with FX3 exits 2.
    let bare =
        w14s1_common::with_root_letters(&w14s1_common::r3a_args(&r3, &[]), &["B,C,D,E,F,G,H"]);
    let lone =
        w14s1_common::with_root_letters(&w14s1_common::r3a_args(&r3, &[]), &["1:B,C,D,E,F,G,H"]);
    let m = create_in(&bare, "");
    let ml = create_in(&lone, "");
    for (name, m) in [("bare union", &m), ("lone 1:", &ml)] {
        let at28 = line_before(m, ENGRAVE_ADDENDUM);
        assert_eq!(
            at28,
            k_at28_one_root(&[k_root_command(1, "B,C,D,E,F,G,H", &k_at28_tail(m, &[&r3]))]),
            "{name}"
        );
        let cmds = k_child_commands(&at28);
        assert_eq!(cmds.len(), 1, "{name}");
        let o = mr_with(&cmds[0], &fx_stdin(FX_3));
        exit(&o, 1);
        holds(&out(&o), "letter E (seat @");
    }
    // Run what you print, the clause: R3's later-card line says "this set
    // has 2 roots", so the run stops there; R3A's command with that line's
    // values in place of the one value: exit 0, the same card strings as
    // the bare-union run, AT28 with no one-root clause and one command per
    // root, each exit 0 with its plate (FX3, FX4).
    let line = k_note(&r3, "alice", K_LATER_CARD_HEAD);
    holds(&line, "this set has 2 roots:");
    let flags = k_flags(&line);
    let values: Vec<&str> = flags
        .windows(2)
        .filter(|w| w[0] == "--root-letters")
        .map(|w| w[1].as_str())
        .collect();
    assert_eq!(values, ["1:B,C,D,G,H", "2:E,F"], "R3's later-card values");
    let fixed = create_in(&w14s1_common::with_root_letters(&bare, &values), "");
    assert_eq!(
        fixed.strings, m.strings,
        "the bare-union run's card strings"
    );
    let tail = k_at28_tail(&fixed, &[&r3]);
    let at28 = line_before(&fixed, ENGRAVE_ADDENDUM);
    assert_eq!(
        at28,
        k_at28(&[
            k_root_command(1, "B,C,D,G,H", &tail),
            k_root_command(2, "E,F", &tail),
        ])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 2);
    for (cmd, root) in cmds.iter().zip([FX_3, FX_4]) {
        exit(&mr_with(cmd, &fx_stdin(root)), 0);
    }
}

#[test]
fn w14s1_successor_rehearsal_line_per_root() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    // R3S: root 1 alone; no "replaced on this card" clause; the creator's
    // notes end with it, then AT72 and AT73.
    let r3 = w14s1_common::r3();
    let r3s = w14s1_common::r3s(&r3);
    let rn = rn();
    let rs = rs(&rn);
    for (name, m, letters, root) in [("R3S", &r3s, "B,C,D,G,H", FX_3), ("RS", &rs, "B", FX_1)] {
        let notes = crate::fj1_common::without_refuges(&m.notes("alice"));
        let line = notes[notes.len() - 4].clone();
        assert_eq!(
            line,
            k_rehearsal(&[k_root_command(1, letters, "MR1_CARD")]),
            "{name}"
        );
        assert!(!line.contains("replaced on this card"), "{name}");
        assert!(notes[notes.len() - 3].starts_with("Yearly: run `mr export`"));
        assert!(notes[notes.len() - 2].starts_with("Yearly: move your coins "));
        // Run what you print, MR1_CARD the successor's strings: exit 0.
        let cmds = k_child_commands(&line);
        assert_eq!(cmds.len(), 1, "{name}");
        let cmd = fill(&cmds[0], &[("MR1_CARD", m.strings.clone())]);
        exit(&mr_with(&cmd, &fx_stdin(root)), 0);
    }
    // Only the creator's kit.
    k_no_note(&r3s, "bob", K_REHEARSAL_HEAD);
    k_no_note(&rs, "bob", K_REHEARSAL_HEAD);
}

#[test]
fn w14s1_at21_per_value() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    // R3A's command with `--root -`: AT21, exit 1; option (1)'s command
    // carries one `--root-letters` per value.
    let r3 = w14s1_common::r3();
    let o = run_create(&w14s1_common::r3a_args(&r3, &["--root", "-"]), "");
    exit(&o, 2);
    assert!(
        err(&o).contains("root 1: @0, @1, @3, @5 and @6; root 2: @2 and @4"),
        "{}",
        err(&o)
    );
    let words = printed_create(&o, "addendum-to");
    let mut want = s(&["create", "--addendum-to"]);
    want.push(r3.value());
    want.extend(s(&[
        "--no-other-addenda",
        "--network",
        "testnet",
        "--root-letters",
        "1:B,C,D,G,H",
        "--root-letters",
        "2:E,F",
        "…",
    ]));
    assert_eq!(words, want, "option (1)'s command");
    // Run what you print: option (1)'s command, its "…" filled as
    // `fj2_at21_option1_runs` fills it (R3A's `--shapes`, `--keys`,
    // `--word1`, roles and `--grown none`, the tip,
    // `--no-other-cards-on-these-paths`): exit 0, R3A's card.
    let mut rest = s(&["--shapes", &w14s1_common::r3a_shapes(), "--keys"]);
    rest.extend([fxkey(FX_3, 'B', 0, 0), key('I', 7, 0)]);
    rest.extend(s(&["--word1", &format!("@7={}", word1('I', 7))]));
    rest.extend(s(&["--grown", "none"]));
    rest.extend(dots(&[
        "alice=creator:B,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G",
        "ivy=cosigner:I",
    ]));
    let run = fill_printed(&words, &[], &rest);
    let o = run_words(&run, "");
    exit(&o, 0);
    assert_eq!(made_from(&run, &o).strings, w14s1_common::r3a(&r3).strings);
    // RA's command with `--root -` and without `--root-letters`: option (2)
    // points at the later-card line's values, and nothing follows it.
    let rn = rn();
    let a = drop_flag(ra_args(&rn, &["--root", "-"]), "--root-letters", 1);
    let o = run_create(&a, "");
    exit(&o, 2);
    let e = err(&o);
    let line = e
        .lines()
        .find(|l| l.starts_with("mr: a root makes seeds"))
        .expect("AT21");
    assert!(
        line.ends_with("(2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made with a new root's children, gives every other seat a new round, and sweeps every shape: run this command again with the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, and it prints that successor's command"),
        "{line}"
    );
}

#[test]
fn w14s1_page_adding_a_person_step_3() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    let page = procedure_page("adding-a-person-addendum");
    holds(
        &squeezed(&page),
        "3. Run `mr create --addendum-to` with every other card of this set as `--card`, and `--no-other-addenda` when none of them is an addendum of the live card, `--no-other-retired-cards` when the live card replaced an earlier card, the new person in a role and, if a root made any seed of this set, the flags of the line \"later cards …\" in the kit notes of this set's newest card, as printed (`--root-letters …` and `--grown none`): `create` then prints each root's move check, which runs before the card is engraved.",
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (28)): the page's stem
    // `mr create --addendum-to` with RA's other flags and the flags of RN's
    // later-card line: exit 0, RA's card, AT28 printed.
    let mut run = shell_words(&backticked_command(&page, "mr create --addendum-to"));
    assert_eq!(run.remove(0), "mr");
    let rn = rn();
    let flags = k_flags(&k_note(&rn, "alice", K_LATER_CARD_HEAD));
    let rest = drop_flag(
        w14s1_common::without_root_letters(&ra_args(&rn, &[])),
        "--addendum-to",
        1,
    );
    run.push(rn.value());
    run.extend(rest);
    run.extend(flags);
    run.extend(crate::root_fixtures::tip_args("testnet"));
    let o = run_words(&run, "");
    exit(&o, 0);
    let m = made_from(&run, &o);
    assert_eq!(m.strings, ra(&rn).strings, "RA's card");
    assert!(
        m.lines().iter().any(|l| l.starts_with(AT28_HEAD)),
        "the move check:\n{}",
        m.stdout
    );
}

#[test]
fn w14s1_page_replacing_a_seat_flags() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    let page = procedure_page("replacing-a-seat");
    holds(
        &squeezed(&page),
        "If a root made any seed of this set, give the flags of the line \"later cards …\" in the kit notes of this set's newest card, as printed (`--root-letters …` and `--grown none`): `create` then prints each root's move check, which runs before the card is engraved.",
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (29)): RS's command
    // with the flags of RN's later-card line, after the page's stem `mr
    // create --supersedes`: exit 0, RS's card, AT28 printed.
    let mut run = shell_words(&backticked_command(&page, "mr create --supersedes"));
    assert_eq!(run.remove(0), "mr");
    let rn = rn();
    let flags = k_flags(&k_note(&rn, "alice", K_LATER_CARD_HEAD));
    let rest = drop_flag(
        w14s1_common::without_root_letters(&rs_args(&rn, &[])),
        "--supersedes",
        1,
    );
    run.push(rn.value());
    run.extend(rest);
    run.extend(flags);
    run.extend(crate::root_fixtures::tip_args("testnet"));
    let o = run_words(&run, "");
    exit(&o, 0);
    let m = made_from(&run, &o);
    assert_eq!(m.strings, rs(&rn).strings, "RS's card");
    assert!(
        m.lines().iter().any(|l| l.starts_with(AT28_HEAD)),
        "the move check:\n{}",
        m.stdout
    );
}

// ---- section S ----

/// AT47's line 10, literal (spec §5f *AT47*, line 10; W-14 stage 1, errata
/// E59 item 4), the spec's line breaks joined by one space.
pub const S_AT47_LINE10: &str = "if a root made any seed of this set, add the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, after `--no-other-addenda` or the last `--card`: `create` then prints each root's move check, which runs before the card is engraved";

/// AT28 (spec §5e *The move check T21 on a later card*, W-14 stage 1: one
/// command per root plate) of a run whose `--root-letters` gives one root,
/// so with its one-root clause ([`k_at28_one_root`]; errata E59 item 7):
/// `roots` each named root's <n> and <root n's letters>, ascending <n>;
/// `new` the new card; `chain` <chain cards>.
pub fn s_at28(roots: &[(u8, &str)], new: &crate::fj1_common::Made, chain: &str) -> String {
    let cmds: Vec<String> = roots
        .iter()
        .map(|(n, ls)| {
            format!(
                "with root {n}'s plate, `mr child --check --network testnet --letters {ls} {} {chain}`",
                new.strings.join(" ")
            )
        })
        .collect();
    k_at28_one_root(&cmds)
}

/// The `--root-letters` values of the later-card line in kit `alice`'s
/// notes of `m` (the set's newest card), in the order printed: the words
/// after each `--root-letters` in the line's first backtick pair.
fn s_later_card_root_letters(m: &crate::fj1_common::Made) -> Vec<String> {
    let line = crate::fj1_common::kit_notes(&m.stdout, "alice")
        .into_iter()
        .find(|l| l.starts_with("later cards are addenda or successors"))
        .expect("the later-card line");
    let flags = line
        .split('`')
        .find(|p| p.starts_with("--root-letters "))
        .expect("its flags' backtick pair")
        .to_owned();
    let w: Vec<&str> = flags.split(' ').collect();
    let mut v = Vec::new();
    for k in 0..w.len() {
        if w[k] == "--root-letters" {
            v.push("--root-letters".to_owned());
            v.push(w[k + 1].to_owned());
        }
    }
    v
}

/// The stdout line right after AT47's command line ("then run this…").
fn s_after_command(o: &std::process::Output) -> String {
    let ls = crate::fj3_common::out_lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("then run this"))
        .expect("AT47's command line");
    ls.get(at + 1).cloned().unwrap_or_default()
}

/// Each seat of AT47's line 3 ("seat @<i>: fresh letter <L>: …"), as
/// (i, L), in the order printed.
fn s_fresh_letters(o: &std::process::Output) -> Vec<(u8, char)> {
    crate::fj3_common::out_lines(o)
        .iter()
        .filter_map(|l| {
            let rest = l.strip_prefix("seat @")?;
            let (i, tail) = rest.split_once(": fresh letter ")?;
            Some((i.parse().ok()?, tail.chars().next()?))
        })
        .collect()
}

#[test]
fn w14s1_part1b_per_value() {
    use crate::fj1_common::{DEVICE, exit, rec, word1};
    use crate::fj2_common::{FX_1, fxkey, rn};
    use crate::fj3_common::{
        arec, aword1, los_on, s_command, s_command_line, s_fill, s_rest, s_run,
    };
    // R3, two roots: part 1b prints one `--root-letters` per value, `<n>:`
    // ascending, after `--network testnet`.
    let r3 = w14s1_common::r3();
    let o = los_on(
        &[&r3],
        "root --held @0 --root-letters 1:B,C,D,G,H --root-letters 2:E,F",
    );
    exit(&o, 0);
    let line = s_command_line(&o);
    assert!(
        line.contains(" --network testnet --root-letters 1:B,C,D,G,H --root-letters 2:E,F "),
        "part 1b per value:\n{line}"
    );
    // Run what you print, filled as `fj3_at47_part1b_without_root` fills
    // its own: KEY each replaced seat's new seed's record at its AT76 path
    // (round 1; its letter <L> as AT47 prints it, `fj1_common::rec(<L>, i,
    // 1)`), WORD1 that seed's first word, "…" the roles (R3's, its letters
    // renamed: alice creator of every new letter, bob heir of @3's, carol
    // heir of @6's), `--no-other-cards-on-these-paths` and the tip.
    let fresh = s_fresh_letters(&o);
    assert_eq!(
        fresh.len(),
        7,
        "every seat of R3 replaced:\n{}",
        crate::m11_common::out(&o)
    );
    let l_of = |i: u8| fresh.iter().find(|(s, _)| *s == i).expect("seat").1;
    let all: Vec<String> = fresh.iter().map(|(_, l)| l.to_string()).collect();
    let rs = [
        format!("alice=creator:{}", all.join(",")),
        format!("bob=heir:{}", l_of(3)),
        format!("carol=heir:{}", l_of(6)),
    ];
    let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
    let keys: Vec<(u8, String)> = fresh.iter().map(|&(i, l)| (i, rec(l, i, 1))).collect();
    let w1s: Vec<(u8, String)> = fresh
        .iter()
        .map(|&(i, l)| (i, word1(l, usize::from(i))))
        .collect();
    let made = s_run(
        &s_fill(&s_command(&o), &keys, &w1s, "", &s_rest(&[], &rs, &[])),
        DEVICE,
    );
    exit(&made, 0);
    // One root, a lone `1:` value keeps its `1:`.
    let rn = rn();
    let o = los_on(&[&rn], "@0 --root-letters 1:B,D --held @0");
    exit(&o, 0);
    let line = s_command_line(&o);
    assert!(
        line.contains(" --network testnet --root-letters 1:B,D --replace "),
        "part 1b, a lone 1: value:\n{line}"
    );
    let pre = vec!["--keys".to_owned(), fxkey(FX_1, 'D', 1, 0)];
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(0, arec(0, 1))],
            &[(0, aword1(0))],
            "",
            &s_rest(&pre, &["alice=creator:A", "bob=heir:D"], &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
}

#[test]
fn w14s1_at47_line10_root_letters() {
    use crate::fj1_common::{DEVICE, exit, has_line, made_from, n};
    use crate::fj2_common::{FX_1, fxkey, printed_value, rn};
    use crate::fj3_common::{arec, aword1, los_on, s_command, s_fill, s_rest, s_run};
    // N (no root), `ms1@2 --held @0`: line 10 right after the command line.
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(s_after_command(&o), S_AT47_LINE10);
    // RN, `@0 --held @0` (no `--root-letters`): line 10 the same.
    let rn = rn();
    let o = los_on(&[&rn], "@0 --held @0");
    exit(&o, 0);
    assert_eq!(s_after_command(&o), S_AT47_LINE10);
    // Run what you print: the command with the `--root-letters` values of
    // RN's later-card line (RN is the set's newest card; `--root-letters
    // B,D`) added right after `--no-other-addenda`, filled as
    // `fj3_at47_part1b_without_root` fills its own.
    let values = s_later_card_root_letters(&rn);
    assert_eq!(values, ["--root-letters", "B,D"], "RN's later-card values");
    let mut w = s_command(&o);
    let at = w
        .iter()
        .position(|x| x == "--no-other-addenda")
        .expect("--no-other-addenda");
    w.splice(at + 1..at + 1, values);
    let pre = vec!["--keys".to_owned(), fxkey(FX_1, 'D', 1, 0)];
    let filled = s_fill(
        &w,
        &[(0, arec(0, 1))],
        &[(0, aword1(0))],
        "",
        &s_rest(&pre, &["alice=creator:A", "bob=heir:D"], &[]),
    );
    let ran = s_run(&filled, DEVICE);
    exit(&ran, 0);
    let made = made_from(&filled, &ran);
    has_line(
        &made.stdout,
        &s_at28(
            &[(1, "D")],
            &made,
            &format!("--card {}", printed_value(&rn)),
        ),
    );
}

#[test]
fn w14s1_at47_root_line_last_value() {
    use crate::fj1_common::exit;
    use crate::fj2_common::{backticked, rn, root_stdin, root_with_letters, wrec, wword1};
    use crate::fj3_common::{los_on, out_lines, s_command, s_fill, s_rest, s_run};
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    let line = out_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("Or, to give seats "))
        .expect("the root line");
    assert_eq!(
        line,
        "Or, to give seats @0 and @1 a new root's children instead of ordinary seeds (one new root plate; see `mr procedure the-root-plate-is-stolen`): make the new root with letters C and E, and run the same command with `--root - --root-first-card --seat-map C,E` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), KEY and WORD1 of seats @0 and @1 then from the new root's children"
    );
    // Run what you print: the root line's flags added after the command's
    // last `--root-letters` value, filled as `fj3_at47_root_line_runs`
    // fills its root form: KEY and WORD1 of @0 and @1 from
    // `root_with_letters("CE")`'s children C and E at round 1, "…" =
    // `--role alice=creator:C,E --role bob=heir:E`,
    // `--no-other-cards-on-these-paths` and the tip, stdin that root.
    let flags = crate::fj1_common::shell_words(&backticked(&line, "--root - "));
    let mut w = s_command(&o);
    let last = w
        .iter()
        .rposition(|x| x == "--root-letters")
        .expect("--root-letters");
    w.splice(last + 2..last + 2, flags);
    let rw = root_with_letters("CE");
    let made = s_run(
        &s_fill(
            &w,
            &[(0, wrec(&rw, 'C', 0, 1)), (1, wrec(&rw, 'E', 1, 1))],
            &[(0, wword1(&rw, 'C')), (1, wword1(&rw, 'E'))],
            "",
            &s_rest(&[], &["alice=creator:C,E", "bob=heir:E"], &[]),
        ),
        &root_stdin(&rw),
    );
    exit(&made, 0);
    // R3, two values: the flags go after the last one (`2:E,F`); the run
    // with every seat from `root_with_letters` of AT47's letters, KEY and
    // WORD1 from its children at round 1, roles as R3's renamed.
    let r3 = w14s1_common::r3();
    let o = los_on(
        &[&r3],
        "root --held @0 --root-letters 1:B,C,D,G,H --root-letters 2:E,F",
    );
    exit(&o, 0);
    let line = out_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("Or, to give seats "))
        .expect("R3's root line");
    assert!(
        line.contains("` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), "),
        "R3's root line:\n{line}"
    );
    let flags = crate::fj1_common::shell_words(&backticked(&line, "--root - "));
    let mut w = s_command(&o);
    let last = w
        .iter()
        .rposition(|x| x == "--root-letters")
        .expect("--root-letters");
    assert_eq!(w[last + 1], "2:E,F", "the last value");
    w.splice(last + 2..last + 2, flags);
    let fresh = s_fresh_letters(&o);
    let ls: String = fresh.iter().map(|(_, l)| *l).collect();
    let rw = root_with_letters(&ls);
    let l_of = |i: u8| fresh.iter().find(|(s, _)| *s == i).expect("seat").1;
    let all: Vec<String> = fresh.iter().map(|(_, l)| l.to_string()).collect();
    let rs = [
        format!("alice=creator:{}", all.join(",")),
        format!("bob=heir:{}", l_of(3)),
        format!("carol=heir:{}", l_of(6)),
    ];
    let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
    let keys: Vec<(u8, String)> = fresh
        .iter()
        .map(|&(i, l)| (i, wrec(&rw, l, i, 1)))
        .collect();
    let w1s: Vec<(u8, String)> = fresh.iter().map(|&(i, l)| (i, wword1(&rw, l))).collect();
    let made = s_run(
        &s_fill(&w, &keys, &w1s, "", &s_rest(&[], &rs, &[])),
        &root_stdin(&rw),
    );
    exit(&made, 0);
}

#[test]
fn w14s1_part1b_value_order() {
    use crate::fj1_common::{DEVICE, exit, rec, word1};
    use crate::fj3_common::{los_on, s_command, s_command_line, s_fill, s_rest, s_run};
    let r3 = w14s1_common::r3();
    let o = los_on(
        &[&r3],
        "root --held @0 --root-letters 2:f,e --root-letters 1:h,G,d,C,b,B",
    );
    exit(&o, 0);
    let line = s_command_line(&o);
    assert!(
        line.contains(
            " --network testnet --root-letters 1:B,C,D,G,H --root-letters 2:E,F --replace "
        ),
        "part 1b: ascending <n>, capitals, each once, ascending:\n{line}"
    );
    // Run what you print, filled as `w14s1_part1b_per_value` fills R3's
    // command: KEY each replaced seat's new seed's record (round 1), WORD1
    // its first word, the roles renamed, the tip.
    let fresh = s_fresh_letters(&o);
    let l_of = |i: u8| fresh.iter().find(|(s, _)| *s == i).expect("seat").1;
    let all: Vec<String> = fresh.iter().map(|(_, l)| l.to_string()).collect();
    let rs = [
        format!("alice=creator:{}", all.join(",")),
        format!("bob=heir:{}", l_of(3)),
        format!("carol=heir:{}", l_of(6)),
    ];
    let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
    let keys: Vec<(u8, String)> = fresh.iter().map(|&(i, l)| (i, rec(l, i, 1))).collect();
    let w1s: Vec<(u8, String)> = fresh
        .iter()
        .map(|&(i, l)| (i, word1(l, usize::from(i))))
        .collect();
    let made = s_run(
        &s_fill(&s_command(&o), &keys, &w1s, "", &s_rest(&[], &rs, &[])),
        DEVICE,
    );
    exit(&made, 0);
}

// ---- section V ----

/// Section V: the line "later cards …" in the kit notes of `made`'s
/// creator kit (`alice`, every V fixture's creator), the one line that
/// starts "later cards " and holds a backticked `--root-letters` flag (so
/// not AT31, "later cards of this set keep fingerprints …").
pub fn v_later_card_line(made: &crate::fj1_common::Made) -> String {
    let ls: Vec<String> = made
        .notes("alice")
        .into_iter()
        .filter(|l| l.starts_with("later cards ") && l.contains("`--root-letters "))
        .collect();
    assert_eq!(ls.len(), 1, "one later-card line in:\n{}", made.stdout);
    ls[0].clone()
}

/// Section V: the flags the later-card line gives, as printed: the words
/// of its backtick pair that starts `--root-letters ` (the `--root-letters`
/// values, then `--grown none`).
pub fn v_later_card_flags(made: &crate::fj1_common::Made) -> Vec<String> {
    let line = v_later_card_line(made);
    crate::fj1_common::shell_words(&crate::fj2_common::backticked_command(
        &line,
        "--root-letters ",
    ))
}

/// Section V: the later-card line's `--root-letters` values, as printed:
/// [`v_later_card_flags`] without `--grown` and its value.
pub fn v_later_root_letters(made: &crate::fj1_common::Made) -> Vec<String> {
    let f = v_later_card_flags(made);
    let at = f
        .iter()
        .position(|w| w == "--grown")
        .unwrap_or_else(|| panic!("no --grown in {f:?}"));
    let mut v = f.clone();
    v.drain(at..at + 2);
    assert!(
        v.chunks(2)
            .all(|p| p.len() == 2 && p[0] == "--root-letters"),
        "{f:?}"
    );
    v
}

/// Section V: the values alone of [`v_later_root_letters`] (each word after
/// a `--root-letters`).
pub fn v_values(flags: &[String]) -> Vec<String> {
    flags.iter().skip(1).step_by(2).cloned().collect()
}

/// Section V: the argument parser's refusal line for `flag` (its value
/// name included, as `--grown <none>`) at position `p` with `reason`
/// (spec §5e).
pub fn v_parser_line(flag: &str, p: usize, reason: &str) -> String {
    format!("error: invalid value for '{flag}' at position {p} (not echoed): {reason}")
}

/// Section V: the position `mr` gives a value at index `i` of the
/// arguments `fj3_common::los` is given ("lost-or-stolen" is position 1,
/// `mr` itself 0; measured on the final code: RN's `--root-letters B,Q`
/// value after `ms1@2 --held @0` on N's two strings is position 8).
pub fn v_pos(i: usize) -> usize {
    i + 2
}

/// AT34 (spec §5f step 5), as the spec prints it.
pub const V_AT34: &str = "`root` needs `--root-letters`: give the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, as `--root-letters B,C,D` for one root), or copy them from the journal's setup page; without them `mr` cannot tell which seats the root made";

#[test]
fn w14s1_lost_root_letters_values() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let r3 = w14s1_common::r3();
    // One value per root: every seat of both roots is among the thief's
    // keys (AT47's journal line names the compromised seats).
    let per_root = los_on(
        &[&r3],
        "root --held @0 --root-letters 1:B,C,D,G,H --root-letters 2:E,F",
    );
    exit(&per_root, 0);
    lacks(&err(&per_root), "mr: ");
    holds(
        &out(&per_root),
        "seats @0, @1, @2, @3, @4, @5 and @6 compromised;",
    );
    // The disagreeing leg: root 1's value alone (a lone `1:` value) leaves
    // root 2's seats @2 (E) and @4 (F) out.
    let one = los_on(&[&r3], "root --held @0 --root-letters 1:B,C,D,G,H");
    exit(&one, 0);
    holds(&out(&one), "seats @0, @1, @3, @5 and @6 compromised;");
    // The bare union: the same stdout but for AT47's part 1b.
    let bare = los_on(&[&r3], "root --held @0 --root-letters B,C,D,E,F,G,H");
    exit(&bare, 0);
    let (a, b) = (out_lines(&per_root), out_lines(&bare));
    assert_eq!(a.len(), b.len(), "{}\n----\n{}", out(&per_root), out(&bare));
    let differ: Vec<usize> = (0..a.len()).filter(|&k| a[k] != b[k]).collect();
    assert_eq!(differ.len(), 1, "one line differs: {differ:?}");
    let k = differ[0];
    holds(
        &a[k],
        " --root-letters 1:B,C,D,G,H --root-letters 2:E,F --replace ",
    );
    assert_eq!(
        a[k].replace(
            " --root-letters 1:B,C,D,G,H --root-letters 2:E,F ",
            " --root-letters B,C,D,E,F,G,H "
        ),
        b[k]
    );
    // `none`: the argument parser's refusal (§5e), <p> the value's place.
    let v = los_args(&[&r3], "root --held @0 --root-letters none");
    let o = los(&v);
    exit(&o, 2);
    has_line(
        &err(&o),
        &v_parser_line(
            "--root-letters <[N:]L,…>",
            v_pos(v.len() - 1),
            "a root that made no seat is not taken: every root makes at least one seat on its first card, and its value lists its letters, as the line \"later cards …\" in the kit notes of this set's newest card prints them",
        ),
    );
    assert!(out(&o).is_empty(), "{}", all(&o));
    // §5e's four refusals of the values read together.
    for (vals, text) in [
        (
            "--root-letters B,C,D,G,H --root-letters 2:E,F",
            "`--root-letters`: give one bare list (a set with one root) or one `<n>:<letters>` per root, not both",
        ),
        (
            "--root-letters 1:B,C,D,G,H --root-letters 1:E,F",
            "`--root-letters`: root 1 is given twice: give one value per root",
        ),
        (
            "--root-letters 1:B,C,D,G,H --root-letters 2:B,E,F",
            "`--root-letters`: letter B is in the lists of roots 1 and 2: one letter is one seed",
        ),
        (
            "--root-letters 1:B,C,D,G,H --root-letters 3:E,F",
            "`--root-letters`: root 2 has no value: give one value per root, 1 … 3",
        ),
    ] {
        v_refused(&los_on(&[&r3], &format!("root --held @0 {vals}")), 2, text);
    }
    // The help, both forms.
    for flag in ["--help", "-h"] {
        let o = run(&s(&["lost-or-stolen", flag]));
        exit(&o, 0);
        let t = squeezed(&out(&o));
        assert_eq!(
            t.matches("--root-letters <[N:]L,…> The letters this set's roots made: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root; letters B to P, comma-separated); needed when `root` is named").count(),
            1,
            "lost-or-stolen {flag}:\n{}",
            out(&o)
        );
    }
}

#[test]
fn w14s1_lost_root_letters_refusal_order() {
    use crate::fj1_common::*;
    use crate::fj3_common::*;
    let r3 = w14s1_common::r3();
    let both = "`--grown none` names no seed: give it alone";
    // Step 1's value refusals before the repeated `--grown` and before
    // step 2's `--held` refusal.
    let o = los_on(
        &[&r3],
        "root --held x --root-letters B,C,D,G,H --root-letters 2:E,F --grown none --grown none",
    );
    v_refused(
        &o,
        2,
        "`--root-letters`: give one bare list (a set with one root) or one `<n>:<letters>` per root, not both",
    );
    lacks(&err(&o), both);
    lacks(&err(&o), "`--held x`");
    // The repeated `--grown` before step 2 (`--held x`) and step 4 (AT33).
    let o = los_on(
        &[&r3],
        "root --held x --root-letters 1:B,C,D,G,H --root-letters 2:E,F --grown none --grown none",
    );
    v_refused(&o, 64, both);
    lacks(&err(&o), "`--held x`");
    let o = los_on(
        &[&r3],
        "root --root-letters 1:B,C,D,G,H --root-letters 2:E,F --grown none --grown none",
    );
    v_refused(&o, 64, both);
    lacks(&err(&o), "say which seats' seeds you hold now");
}

#[test]
fn w14s1_at34_text() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let rn = rn();
    let args = los_args(&[&rn], "root --held @0");
    v_refused(&los(&args), 64, V_AT34);
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (23)): the run with
    // the `--root-letters` values of RN's later-card line, as printed.
    let mut again = args.clone();
    again.extend(v_later_root_letters(&rn));
    assert_eq!(v_values(&again[args.len()..]), s(&["B,D"]));
    let o = los(&again);
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn w14s1_at87_text() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let rn = rn();
    let args = los_args(&[&rn], "root --root-letters B,K --held @0");
    v_refused(
        &los(&args),
        2,
        "`--root-letters`: letter K fills no seat of the cards given (their letters: B and D); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if K is in them, give every card of this set with `--card`, retired cards included",
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (24)): the values of
    // RN's later-card line in place of the run's own.
    let vals = v_values(&v_later_root_letters(&rn));
    let refs: Vec<&str> = vals.iter().map(String::as_str).collect();
    let o = los(&w14s1_common::with_root_letters(&args, &refs));
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn w14s1_gone_seat_why_root_letters() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let rn = rn();
    let args = los_args(&[&rn], "--destroyed ms1@1 --destroyed signer@1 --held none");
    let o = los(&args);
    g_in_order(
        &o,
        &[
            "seat @1 (letter D): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made D, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds D, on a signer or its own ms1 plate, runs this again with `--held @1` in place of `--held none`, and D is not gone",
        ],
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (25)): that run with
    // RN's later-card values added.
    let mut again = args.clone();
    again.extend(v_later_root_letters(&rn));
    let o = los(&again);
    exit(&o, 0);
    lacks(&out(&o), "counted as gone");
}

#[test]
fn w14s1_flag_grown_none_lost() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let rn = rn();
    let base = los_args(&[&rn], "root --held @0 --root-letters B,D");
    let without = los(&base);
    exit(&without, 0);
    let mut g = base.clone();
    g.extend(s(&["--grown", "none"]));
    let with = los(&g);
    exit(&with, 0);
    assert_eq!(out(&with), out(&without), "`--grown none` changes nothing");
    // Any other value: the argument parser's refusal.
    let mut x = base.clone();
    x.extend(s(&["--grown", "x"]));
    let o = los(&x);
    exit(&o, 2);
    has_line(
        &err(&o),
        &v_parser_line(
            "--grown <none>",
            v_pos(x.len() - 1),
            "give `none`, as the line \"later cards …\" in the kit notes of this set's newest card prints it",
        ),
    );
    assert!(out(&o).is_empty(), "{}", all(&o));
    // A repeat: usage.
    let mut r = g.clone();
    r.extend(s(&["--grown", "none"]));
    v_refused(&los(&r), 64, "`--grown none` names no seed: give it alone");
    // The help, both forms.
    for flag in ["--help", "-h"] {
        let o = run(&s(&["lost-or-stolen", flag]));
        exit(&o, 0);
        let t = squeezed(&out(&o));
        assert_eq!(
            t.matches("--grown <none> The seeds of this set grown from another seat's seed, as the line \"later cards …\" in the kit notes of this set's newest card prints them: `none`").count(),
            1,
            "lost-or-stolen {flag}:\n{}",
            out(&o)
        );
    }
}

#[test]
fn w14s1_page_first_steps_root_letters() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let p = procedure_page("something-is-lost-or-stolen-first-steps");
    holds(
        &squeezed(&p),
        "On a set made with a root (its kit notes have a line \"root …: … it has grown letters …\" or \"root … made letters …\"), always add the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, or copy them from the journal's setup page.",
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (30)): the page's
    // command filled for RN (ITEM `@0`, never `root`: review r4 S2 M1; no
    // `--card`; SEATS `@1`), with RN's later-card values added.
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD ITEM");
    let rn = rn();
    let mut fill = vec![
        ("MR1_CARD", rn.strings.clone()),
        ("ITEM", s(&["@0"])),
        ("SEATS", s(&["@1"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let mut a = p_fill(&cmd, &fill, &["--card"]);
    a.extend(v_later_root_letters(&rn));
    let o = run(&a);
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn w14s1_page_root_plate_stolen_step_1() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let p = procedure_page("the-root-plate-is-stolen");
    holds(
        &squeezed(&p),
        "1. Run `mr lost-or-stolen MR1_CARD root --root-letters LETTERS --card OTHER_CARD --held SEATS --network NET --height H --time T`, `--root-letters LETTERS` being the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one `--root-letters` per root), the rest as",
    );
    // Run what you print: R3's strings, no `--card`, SEATS `@0`, NET
    // testnet, the tip, `--root-letters LETTERS` R3's later-card values
    // (one `--root-letters` per root).
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD root");
    let r3 = w14s1_common::r3();
    let rl = v_later_root_letters(&r3);
    assert_eq!(v_values(&rl), s(&["1:B,C,D,G,H", "2:E,F"]));
    let mut fill = vec![
        ("MR1_CARD", r3.strings.clone()),
        ("LETTERS", rl[1..].to_vec()),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn w14s1_page_kept_as_lost_root_letters() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use crate::fj3_common::*;
    let p = procedure_page("a-lost-item-kept-as-lost");
    holds(
        &squeezed(&p),
        "The root plate: keep it as lost only if you saw it destroyed. Then run `mr lost-or-stolen MR1_CARD --destroyed root --root-letters LETTERS --card OTHER_CARD --held SEATS --network NET --height H --time T` (`--root-letters LETTERS` being the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), and act now",
    );
    // Run what you print (FOLLOWUPS `w14s1-runs-owed` (32)): the
    // paragraph's command on R3 with R3's later-card values.
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD --destroyed root");
    let r3 = w14s1_common::r3();
    let rl = v_later_root_letters(&r3);
    let mut fill = vec![
        ("MR1_CARD", r3.strings.clone()),
        ("LETTERS", rl[1..].to_vec()),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn w14s1_page_journal_setup_flags() {
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    let p = procedure_page("the-journal-first-pages");
    holds(
        &squeezed(&p),
        "and, for a set made with a root: \"later-card flags FLAGS\", FLAGS the flags of the line \"later cards …\" in the kit notes of this set's newest card, copied as printed (`--root-letters …` and `--grown none`); write it again after a successor made with `--root -`.",
    );
    // The page's "(`--root-letters …` and `--grown none`)" is what the
    // line gives: RN's and R3's flags.
    assert_eq!(
        v_later_card_flags(&rn()),
        s(&["--root-letters", "B,D", "--grown", "none"])
    );
    assert_eq!(
        v_later_card_flags(&w14s1_common::r3()),
        s(&[
            "--root-letters",
            "1:B,C,D,G,H",
            "--root-letters",
            "2:E,F",
            "--grown",
            "none"
        ])
    );
}

// ---- the J11 line per root plate (spec §7 `create` *Root mode: kits*;
// errata E59 item 8) ----

/// Spec §7 `create` *Root mode: kits*: the J11 line on a card of two or
/// more roots, `commands` its \<root commands\> (errata E59 item 8).
fn q2_j11_roots(commands: &str) -> String {
    format!(
        "if every signer of yours is lost or broken: your restore line has one command per root plate named here, each run on the offline computer with that plate typed at its prompt: {commands}; each prints your own letters' words only, never an heir's; {}",
        c_rf::ptr("Restoring from the root plate")
    )
}

/// The J11 line of kit notes `ls` (asserted once).
fn q2_j11_of(ls: &[String]) -> String {
    c_line(ls, "if every signer of yours is lost or broken:", "")
}

/// Asserts the run `o` printed the words of `root`'s children `letters`
/// and none of `not`'s.
#[track_caller]
fn q2_words(o: &COutput, root: &c_rf::FixtureRoot, letters: &str, not: &str) {
    let all = c_m11::all(o);
    for l in letters.chars() {
        assert!(all.contains(&c_words(root, l)), "words of {l}:\n{all}");
    }
    for l in not.chars() {
        assert!(!all.contains(&c_words(root, l)), "no words of {l}:\n{all}");
    }
}

#[test]
fn w14s1_j11_line_per_root() {
    // R3 (root 1 FX3 {B, C, D, G, H}, root 2 FX4 {E, F}; Alice lists B … H,
    // Bob heir:D, Carol heir:G): one command per root plate, each with the
    // creator's own letters of that root.
    let r3 = c_w14::r3();
    let j11 = q2_j11_of(&r3.notes("alice"));
    assert_eq!(
        j11,
        q2_j11_roots(
            "with root 1's plate, `mr child --network testnet --letters B,C,H MR1_CARD`; with root 2's plate, `mr child --network testnet --letters E,F MR1_CARD`"
        )
    );
    for heir in ["bob", "carol"] {
        assert!(
            !r3.notes(heir)
                .iter()
                .any(|l| l.starts_with("if every signer of yours is lost or broken")),
            "no J11 line in {heir}'s kit"
        );
    }
    // Run what you print: each command, MR1_CARD R3's strings, with the
    // plate it names (exit 0, its letters' words only) and with the other
    // root's plate (exit 1, W-14 stage 3).
    let cmds = c_spans(&j11, "mr child --network");
    assert_eq!(cmds.len(), 2, "{j11}");
    let run = |k: usize, plate: usize| {
        let mut w = c_fj1::shell_words(&cmds[k - 1]);
        assert_eq!(w.remove(0), "mr");
        let args = c_fj1::fill(&w, &[("MR1_CARD", r3.strings.clone())]);
        c_run(&args, &c_plate(&r3, plate))
    };
    let o = run(1, 1);
    c_exit(&o, 0);
    q2_words(&o, &c_rf::FX3, "BCH", "DG");
    let o = run(1, 2);
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o).contains("letter B (seat @")
            && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
    let o = run(2, 2);
    c_exit(&o, 0);
    q2_words(&o, &c_rf::FX4, "EF", "");
    let o = run(2, 1);
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o).contains("letter E (seat @")
            && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
}

#[test]
fn w14s1_j11_line_root_without_own_letters() {
    // R3's card with Carol heir:G,E,F: root 2 makes none of Alice's own
    // letters, so the line names root 1 alone, in the form of two or more
    // roots.
    let mut j = c_rf::j3b();
    j.roles = c_fj1::s(&[
        "alice=creator:B,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G,E,F",
    ]);
    let m = c_fj2::create_in(&c_fj2::journey_args(j), &c_w14::r3_stdin());
    let j11 = q2_j11_of(&m.notes("alice"));
    assert_eq!(
        j11,
        q2_j11_roots("with root 1's plate, `mr child --network testnet --letters B,C,H MR1_CARD`")
    );
    // Run what you print: with root 1's plate, exit 0; with root 2's, 1.
    let w = c_cmd(&j11, "mr child --network");
    let args = c_fj1::fill(&w, &[("MR1_CARD", m.strings.clone())]);
    let o = c_run(&args, &c_plate(&m, 1));
    c_exit(&o, 0);
    q2_words(&o, &c_rf::FX3, "BCH", "DG");
    let o = c_run(&args, &c_plate(&m, 2));
    c_exit(&o, 1);
    assert!(
        c_m11::all(&o).contains("letter B (seat @")
            && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
        "{}",
        c_m11::all(&o)
    );
}

#[test]
fn w14s1_proc_restoring_one_command_per_plate() {
    // The page prints step 2's two-root sentence so, and no exit-2 branch (W-14 stage 3).
    let page = c_page("restoring-from-the-root-plate");
    let sq = c_fj2::squeezed(&page);
    assert!(
        sq.contains("**With more than one root plate** (the plates read the same): your restore line names one command per root plate, YOUR_LETTERS only that root's letters; run each, trying each plate in turn."),
        "{page}"
    );
    assert!(!sq.contains("If it exits 2"), "{page}");
    assert!(!sq.contains("names letters of two roots"), "{page}");
    // Run what you print on R3: step 2's command, NET testnet, MR1_CARD
    // R3's strings, YOUR_LETTERS each command's `--letters` in Alice's J11
    // line; the other root's plate first (exit 1), then the other root plate
    // (exit 0), as the page says to try each plate in turn.
    let w = c_cmd(&page, "mr child --network NET --letters YOUR_LETTERS");
    let r3 = c_w14::r3();
    let j11 = q2_j11_of(&r3.notes("alice"));
    let cmds = c_spans(&j11, "mr child --network");
    assert_eq!(cmds.len(), 2, "{j11}");
    for (k, cmd) in cmds.iter().enumerate() {
        let letters = c_value_of(&c_fj1::shell_words(cmd), "--letters");
        let args = c_fj1::fill(
            &w,
            &[
                ("NET", c_fj1::s(&["testnet"])),
                ("YOUR_LETTERS", vec![letters]),
                ("MR1_CARD", r3.strings.clone()),
            ],
        );
        let o = c_run(&args, &c_plate(&r3, 2 - k));
        c_exit(&o, 1);
        assert!(
            c_m11::all(&o).contains("(seat @")
                && c_m11::all(&o).contains("not a child of this root as read: no words printed"),
            "{}",
            c_m11::all(&o)
        );
        let o = c_run(&args, &c_plate(&r3, k + 1));
        c_exit(&o, 0);
    }
}
