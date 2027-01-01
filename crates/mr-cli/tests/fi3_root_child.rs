//! Fold I, phase FI-3 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-3): `mr root` and `mr child` (spec §7 `mr root`, `mr child`, L22963–
//! 23086 at `11b3cdde`; §5c *Root mode*: the history-off line, the wipe
//! line, the procedure-end wipe clause, where secrets print, T22's root
//! form, T23).
//!
//! Every row that needs an accepted root uses a fixture root or input of
//! `root_fixtures` (never a spec vector, which is refused as published).
//! Inputs that are not fixtures (a count off by one, all-equal draws, the
//! spec's published draws) are built at run time, so this source holds no
//! phrase or draw run the published-root scan would read. The expected
//! texts are the spec's, written here; the values (words, fingerprints,
//! indexes) come from `mr_codec`'s FI-2 functions.

use std::process::Output;
use std::sync::OnceLock;

use bitcoin::secp256k1::Secp256k1;
use mr_codec::Network;
use mr_codec::bip85::{ChainLink, grown};
use mr_codec::root::{Source, base, coin, draws_entropy, read_root, root_master};
use mr_codec::seeds::{Seed, SeedLanguage};

use crate::m11_common::{code, err, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{self, FC237, FD92, FP22, FX1, FX2, FixtureRoot, assert_text, ptr};

// ---- the spec's texts -------------------------------------------------------

/// Spec §5c: the history-off line.
const HISTORY_OFF: &str = "on the offline computer, before typing a root or any words: start a shell that keeps no history (bash or zsh: `unset HISTFILE` as its first command; fish: start it as `fish --private`; dash keeps none), or use a live system with no persistent storage";

/// Spec §5c: the wipe line.
const WIPE: &str = "wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down";

/// Spec §7 `mr root`: the prompts.
const PROMPT_COINS: &str =
    "type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:";
const PROMPT_DICE: &str = "type your dice rolls (1 to 6; at least 92, 99 recommended), on as many lines as you like, then an empty line to end:";
const PROMPT_PILLS: &str = "type the 22 words that landed face up, one draw at a time, on as many lines as you like, then an empty line to end:";
const ROOT_PASS_1: &str = "this root's passphrase (empty for none; not shown):";
const ROOT_PASS_2: &str = "this root's passphrase again:";

/// Spec §7 `mr root`: the pills draw rule.
const TOSS_RULE: &str = "ONE DRAW = ONE PILL TOSSED: shake the bag, take one pill, toss it in your hand, type only the word facing up (never the other side), put the pill back; 22 draws";

/// Spec §7 `mr root`: the engrave line.
const ENGRAVE: &str = "engrave this root only after `create` accepts it, as the ms1 string `create` then prints for it; until then the words live on paper at this sitting";

/// Spec §7 `mr child`: the prompts.
const CHILD_ROOT_PROMPT: &str =
    "root: type its 24 words or its ms1 string, on one line or several, then an empty line to end:";
/// E-SIT-84: the prompt on a terminal, which ends by itself at a complete root.
const CHILD_ROOT_PROMPT_TTY: &str = "root: type or scan its 24 words or its ms1 string; it ends by itself when the root is complete. An empty line ends an incomplete entry:";
const CHILD_PASS_1: &str = "the root's passphrase (empty for none; not shown):";
const CHILD_PASS_2: &str = "the root's passphrase again:";

/// Spec §5c: T22's root form.
const T22_ROOT: &str = "warning: passphrases are hard to remember over years. Forget this one and the root plate restores nothing: the seeds it made then live only on your signers (and heirs' plates), and are lost when those signers are; nothing can recover it, not `mr`, not a plate, not a kit. `mr` writes it nowhere: keep it apart from every plate and every kit, and rehearse typing it every year (your kit's yearly `mr child --check` line tests it)";

/// Spec §7 `mr child`: the exit-1 text when no seat matched, ending with
/// T23 (spec §5c).
const NO_SEAT_MATCHED: &str = "the root words or passphrase given differ from those used for `mr child` at the sitting, or the network: this root made no seat of this card; if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys";

/// Spec §7 `mr child`: every seat unchecked.
const NOTHING_TO_CHECK: &str = "nothing to check: this card carries no fingerprints";

/// Spec §7 `mr child`: a words print's end.
const WORDS_END: &str = "load these words on a new or empty signer, and on no other unless its own seed is backed up, with the passphrase this seed was given when it was made, or with none if it was given none, and export their keys with the same";

/// Spec §5c: the passphrase given as an argument.
const PASSPHRASE_ARG: &str =
    "a root's passphrase is typed at the prompt, never on the command line";

/// Spec §5c: the published-tail refusal (`mr root` and `mr child` are root
/// 1).
const PUBLISHED: &str = "root 1 is made from a published test vector's draws: its words are guessable from the spec; make a new root from new draws";

/// Spec §5c: the root-form refusal.
const ROOT_FORM: &str = "root 1 is not a 24-word English root (words, or its ms1 string): `mr` takes English roots only";

/// Spec §7 `mr root`: the destroy line, ending with `pointer` (the
/// procedure pointer "The first sitting").
fn destroy_line(pointer: &str) -> String {
    format!(
        "destroy nothing until the root check (`mr child --check`) has passed on each root's kept plate and the closing checklist's `verify` lines pass; then destroy this paper root, every paper copy of its children's words, the record of your flips, rolls or draws, for each root every plate of it but the one that passed the root check, every heir plate that failed its check (grind or cut through every character), and any copy of an ms1 string `create` printed that is written on paper, photographed or saved in a file (never a plate this line keeps: each root's plate that passed the root check, each heir's plate that passed its check, and the hot child's plate where a role lists `hot`): each is this root or a seed it made; {pointer}"
    )
}

/// Spec §5c: the procedure-end wipe clause, `pointer` the procedure
/// pointer "The offline computer".
fn procedure_end_clause(pointer: &str) -> String {
    format!(
        "do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; {pointer} says when each other procedure ends"
    )
}

/// Spec §5c: what a `--check` run adds to the clause.
fn check_now() -> String {
    format!("after this check on its own (the yearly rehearsal): now: {WIPE}")
}

/// Spec §7 `mr child`: the no-card heading, `pointer` the procedure
/// pointer "Restoring from the root plate".
fn no_card_heading(pointer: &str) -> String {
    format!(
        "not checked against any card: at a first card's sitting, `create --root` checks the keys exported from them before any card exists; otherwise check them, on the offline computer, before any use: {pointer}"
    )
}

/// Spec §7 `mr child`: the not-checked heading on `net`.
fn not_checked_heading(net: &str) -> String {
    format!(
        "not checked against this card (no fingerprint): check with `mr verify MR1_CARD --network {net} --seeds - --keys <that seat's extra plate or exported key>` (at its seeds prompt, these words), or on a card of this set that carries fingerprints"
    )
}

// ---- runs and values ----------------------------------------------------------

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// `mr root --letters <letters> --from <from>` with `stdin`.
fn root_run(letters: &str, from: &str, stdin: &str) -> Output {
    run_with_stdin(
        &args(&["root", "--letters", letters, "--from", from]),
        stdin,
    )
}

/// `mr child <extra…>` with `stdin`.
fn child_run(extra: &[&str], stdin: &str) -> Output {
    let mut a = vec!["child".to_owned()];
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    run_with_stdin(&a, stdin)
}

/// A root typed at `mr child`'s prompt: the root, an empty line, the
/// passphrase twice.
fn root_stdin(root: &str, pass: &str) -> String {
    format!("{root}\n\n{pass}\n{pass}\n")
}

/// The 24 words of `entropy`.
fn words_of(entropy: &[u8]) -> String {
    Seed::from_entropy(SeedLanguage::English, entropy, "")
        .expect("words")
        .words_text()
        .to_string()
}

/// A root's master fingerprint with `pass`.
fn root_fp(entropy: &[u8; 32], pass: &str) -> String {
    root_master(entropy, pass)
        .expect("master")
        .fingerprint(&Secp256k1::new())
        .to_string()
}

/// A fixture root's children on `network` with `pass`: walk 2b, one per
/// mask letter (spec §5c *Walk 2b*).
fn links(r: &FixtureRoot, network: Network, pass: &str) -> Vec<ChainLink> {
    let e = read_root(1, r.words).expect("fixture root");
    let x = root_master(&e, pass).expect("master");
    (1..=15u8)
        .filter(|l| r.mask & (1 << (15 - l)) != 0)
        .map(|l| grown(&x, coin(network), l).expect("walk 2b"))
        .collect()
}

/// The link of `letter`.
fn link(ls: &[ChainLink], letter: char) -> &ChainLink {
    ls.iter()
        .find(|l| l.letter == letter as u8 - b'A')
        .expect("a mask letter")
}

/// The spec's dice vector's 99 rolls (`123456` ×16 then `123`), built here.
fn spec_dice_rolls() -> String {
    "123456".repeat(16) + "123"
}

/// The first three words of `words`: a stdout that holds them holds the
/// words.
fn head3(words: &str) -> String {
    words
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `text` holds an `ms1` string.
fn holds_ms1(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| t.len() > 20 && t.to_ascii_lowercase().starts_with("ms1"))
}

/// J1's card on mainnet (FX1's children at seats @0 B and @1 D), made by
/// plain `create --seat-map … --keys …` (plan §3 FI-3).
fn j1_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| card_from(root_fixtures::j1()))
}

/// J1's template and roles keyed by `root`'s children (a card whose seats
/// `root` made).
fn j1_card_of(root: &'static FixtureRoot) -> Vec<String> {
    let mut j = root_fixtures::j1();
    j.roots = vec![root];
    card_from(j)
}

fn card_from(mut j: root_fixtures::Journey) -> Vec<String> {
    j.keys_from_children(Network::Main, "");
    let o = crate::m11_common::mr(&j.create_args("main", false));
    code(&o, 0);
    card_strings(&o)
}

/// J1's card with its Fingerprints TLV rewritten by `f` (seat, fp).
fn j1_card_with(f: impl Fn(&mut Option<Vec<(u8, [u8; 4])>>)) -> Vec<String> {
    let card = mr_codec::chunked::decode_strings(j1_card(), Network::Main).expect("J1 decodes");
    let mut d = card.descriptor().clone();
    f(&mut d.tlv.fingerprints);
    mr_codec::chunked::encode_card_strings(&card.header, &d, Network::Main).expect("encodes")
}

/// `mr child` on mainnet with `card` and `extra`, FX1 typed with `pass`.
fn child_on(card: &[String], extra: &[&str], pass: &str) -> Output {
    let mut a: Vec<&str> = extra.to_vec();
    a.extend(card.iter().map(String::as_str));
    child_run(&a, &root_stdin(FX1.words, pass))
}

/// The index of `needle` in `hay`, failing when absent.
#[track_caller]
fn at(hay: &str, needle: &str) -> usize {
    hay.find(needle)
        .unwrap_or_else(|| panic!("missing {needle:?} in:\n{hay}"))
}

/// The last non-empty line of `text`.
fn last_line(text: &str) -> &str {
    text.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
}

// ---- `mr root` ----------------------------------------------------------------

#[test]
fn fi_mr_root_history_off_line_first() {
    for (from, input) in [
        ("coins", FC237.input),
        ("dice", FD92.input),
        ("pills", FP22.input),
    ] {
        let o = root_run("B,D", from, &format!("{input}\n\n\n\n"));
        code(&o, 0);
        let e = err(&o);
        assert!(
            e.starts_with(&format!("{HISTORY_OFF}\n")),
            "the history-off line is not first:\n{e}"
        );
        assert_eq!(e.matches(HISTORY_OFF).count(), 1, "{e}");
    }
    // A refused run prints it first too.
    let o = root_run("B,D", "dice", "\n");
    let e = err(&o);
    assert!(e.starts_with(&format!("{HISTORY_OFF}\n")), "{e}");
}

#[test]
fn fi_mr_root_prompts_on_stderr() {
    for (from, input, prompt) in [
        ("coins", FC237.input, PROMPT_COINS),
        ("dice", FD92.input, PROMPT_DICE),
        ("pills", FP22.input, PROMPT_PILLS),
    ] {
        let o = root_run("B,D", from, &format!("{input}\n\n\n\n"));
        code(&o, 0);
        let e = err(&o);
        // FIX stdio contract D1: run off a terminal, so no question text
        // is printed (the answers above were read all the same).
        for t in [prompt, ROOT_PASS_1, ROOT_PASS_2] {
            assert!(!e.contains(t), "{t:?} on stderr off a terminal:\n{e}");
            assert!(!out(&o).contains(t), "{t:?} on stdout");
        }
        let o = root_run("B,D", from, "\n");
        let e = err(&o);
        assert!(!e.contains(prompt), "{e}");
        assert!(!e.contains(ROOT_PASS_1) && !e.contains(ROOT_PASS_2), "{e}");
    }
}

#[test]
fn fi_mr_root_coins_236_237_238() {
    let o = root_run("B,D", "coins", &format!("{}\n\n\n\n", &FC237.input[..236]));
    code(&o, 2);
    assert!(
        err(&o).contains("coins: give exactly 237 flips (H/T), you gave 236"),
        "{}",
        err(&o)
    );
    let o = root_run("B,D", "coins", &format!("{}H\n\n\n\n", FC237.input));
    code(&o, 2);
    assert!(
        err(&o).contains("coins: give exactly 237 flips (H/T), you gave 238"),
        "{}",
        err(&o)
    );
    let o = root_run("B,D", "coins", &format!("{}\n\n\n\n", FC237.input));
    code(&o, 0);
    let e = draws_entropy(Source::Coins, FC237.input, 0x5000).expect("FC237");
    assert!(err(&o).contains(&words_of(&e[..])), "{}", err(&o));
}

#[test]
fn fi_mr_root_dice_91_92() {
    let o = root_run("B,D", "dice", &format!("{}\n\n\n\n", &FD92.input[..91]));
    code(&o, 2);
    assert!(
        err(&o).contains("dice: at least 92 rolls, you gave 91"),
        "{}",
        err(&o)
    );
    let o = root_run("B,D", "dice", &format!("{}\n\n\n\n", FD92.input));
    code(&o, 0);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    assert!(err(&o).contains(&words_of(&e[..])), "{}", err(&o));
    // Another character is refused.
    let o = root_run("B,D", "dice", &format!("{}7\n\n\n\n", FD92.input));
    code(&o, 2);
    assert!(
        err(&o).contains("dice: roll 93 is not a digit 1 to 6"),
        "{}",
        err(&o)
    );
}

#[test]
fn fi_mr_root_pills_21_22_23() {
    let draws: Vec<&str> = FP22.input.split_whitespace().collect();
    let o = root_run(
        "B,D",
        "pills",
        &format!("{}\n\n\n\n", draws[..21].join(" ")),
    );
    code(&o, 2);
    assert!(
        err(&o).contains("pills: give exactly 22 draws, you gave 21"),
        "{}",
        err(&o)
    );
    let o = root_run(
        "B,D",
        "pills",
        &format!("{} {}\n\n\n\n", FP22.input, draws[0]),
    );
    code(&o, 2);
    assert!(
        err(&o).contains("pills: give exactly 22 draws, you gave 23"),
        "{}",
        err(&o)
    );
    let o = root_run("B,D", "pills", &format!("{}\n\n\n\n", FP22.input));
    code(&o, 0);
    let e = draws_entropy(Source::Pills, FP22.input, 0x5000).expect("FP22");
    assert!(err(&o).contains(&words_of(&e[..])), "{}", err(&o));
}

#[test]
fn fi_mr_root_pills_non_list_word_by_position_not_echoed() {
    let mut draws: Vec<&str> = FP22.input.split_whitespace().collect();
    draws[6] = "zzyzxq";
    let o = root_run("B,D", "pills", &format!("{}\n\n\n\n", draws.join(" ")));
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("pills: draw 7 is not a word of the BIP-39 English list"),
        "{e}"
    );
    assert!(
        !e.contains("zzyzxq") && !out(&o).contains("zzyzxq"),
        "the typed word is echoed:\n{e}"
    );
    assert!(!e.contains(ROOT_PASS_1), "{e}");
}

#[test]
fn fi_mr_root_empty_stdin_refused() {
    for (from, text, c) in [
        (
            "coins",
            "coins: give exactly 237 flips (H/T), you gave 0",
            2,
        ),
        ("dice", "dice: at least 92 rolls, you gave 0", 2),
        ("pills", "pills: give exactly 22 draws, you gave 0", 2),
    ] {
        for stdin in ["", "\n", "   \n\n"] {
            let o = root_run("B,D", from, stdin);
            code(&o, c);
            assert!(err(&o).contains(text), "{from} {stdin:?}:\n{}", err(&o));
            assert!(!err(&o).contains(ROOT_PASS_1), "{}", err(&o));
        }
    }
}

#[test]
fn fi_mr_root_all_equal_inputs_refused() {
    let mixed = "every source gives mixed bits: this input is a test pattern or a mistake";
    for (from, input) in [
        ("coins", "H".repeat(237)),
        ("coins", "T".repeat(237)),
        ("dice", "4".repeat(99)),
        ("pills", "zoo ".repeat(22)),
    ] {
        let o = root_run("B,D", from, &format!("{input}\n\n\n\n"));
        code(&o, 2);
        assert!(err(&o).contains(mixed), "{from}:\n{}", err(&o));
        assert!(!err(&o).contains(ROOT_PASS_1), "{}", err(&o));
    }
}

#[test]
fn fi_mr_root_pills_toss_rule_first() {
    let o = root_run("B,D", "pills", &format!("{}\n\n\n\n", FP22.input));
    code(&o, 0);
    let e = err(&o);
    // The draw rule comes before any other print of the run but the
    // history-off line, which `mr root` prints first.
    assert!(
        e.starts_with(&format!("{HISTORY_OFF}\n{TOSS_RULE}\n")),
        "the draw rule is not first:\n{e}"
    );
    assert!(!e.contains(PROMPT_PILLS), "{e}");
    for from in ["coins", "dice"] {
        let o = root_run("B,D", from, "\n");
        assert!(!err(&o).contains(TOSS_RULE), "{}", err(&o));
    }
}

#[test]
fn fi_mr_root_published_input_refused_mainnet_signet() {
    // The spec's dice vector's rolls, under its own mask and another.
    for net in ["main", "signet"] {
        for letters in ["B,D", "B,C"] {
            let o = run_with_stdin(
                &args(&[
                    "root",
                    "--network",
                    net,
                    "--letters",
                    letters,
                    "--from",
                    "dice",
                ]),
                &format!("{}\n\n\n\n", spec_dice_rolls()),
            );
            code(&o, 2);
            assert!(err(&o).contains(PUBLISHED), "{net} {letters}:\n{}", err(&o));
            assert!(!err(&o).contains(ROOT_PASS_1), "{}", err(&o));
        }
    }
    // The spec's coins vector (flip i = i mod 2: T H T H …) and pills
    // vector (the list's first 22 words).
    let coins: String = (0..237)
        .map(|i| if i % 2 == 0 { 'T' } else { 'H' })
        .collect();
    let pills = SeedLanguage::English.words()[..22].join(" ");
    for (from, input) in [("coins", coins), ("pills", pills)] {
        let o = root_run("C", from, &format!("{input}\n\n\n\n"));
        code(&o, 2);
        assert!(err(&o).contains(PUBLISHED), "{from}:\n{}", err(&o));
    }
}

#[test]
fn fi_mr_root_draws_over_three_lines_then_empty_line() {
    let r = FD92.input;
    let stdin = format!(
        "{}\n{} {}\n{}\n\nsecret\nsecret\n",
        &r[..30],
        &r[30..60],
        &r[60..80],
        &r[80..]
    );
    let o = root_run("B,D", "dice", &stdin);
    code(&o, 0);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    let errs = err(&o);
    assert!(errs.contains(&words_of(&e[..])), "{errs}");
    // The lines after the empty line are the passphrase and its repeat.
    assert!(errs.contains(&root_fp(&e, "secret")), "{errs}");
    assert!(errs.contains(T22_ROOT), "{errs}");
    // End of input ends the draws too; the passphrase prompt that follows then
    // meets the end of input and is refused (secmn pp-s1-3), not read as empty.
    let o = root_run("B,D", "dice", &format!("{}\n{}", &r[..50], &r[50..]));
    code(&o, 2);
    assert!(
        err(&o).contains("root 1's passphrase was asked for on stdin, and none was given"),
        "{}",
        err(&o)
    );
}

#[test]
fn fi_mr_root_refused_count_asks_no_passphrase() {
    // The refusal ends the run before any passphrase prompt; the lines
    // after the empty line are never read.
    let o = root_run(
        "B,D",
        "dice",
        &format!("{}\n\nsecret\nsecret\n", &FD92.input[..91]),
    );
    code(&o, 2);
    let e = err(&o);
    assert!(!e.contains(ROOT_PASS_1) && !e.contains(ROOT_PASS_2), "{e}");
    assert!(!e.contains(T22_ROOT), "{e}");
    let o = root_run(
        "B,D",
        "coins",
        &format!("{}\n\nsecret\nsecret\n", &FC237.input[..200]),
    );
    code(&o, 2);
    assert!(!err(&o).contains(ROOT_PASS_1), "{}", err(&o));
}

#[test]
fn fi_mr_root_passphrase_never_from_a_draws_line() {
    // Draws over two lines, then the empty line: the second draws line is
    // a draws line, never the passphrase.
    let r = FD92.input;
    let o = root_run(
        "B,D",
        "dice",
        &format!("{}\n{}\n\n\n\n", &r[..46], &r[46..]),
    );
    code(&o, 0);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    assert!(err(&o).contains(&root_fp(&e, "")), "{}", err(&o));
    assert!(!err(&o).contains(T22_ROOT), "{}", err(&o));
    // A draws line that would be a passphrase if read as one.
    let fp_if_read = root_fp(&e, &r[46..]);
    assert!(!err(&o).contains(&fp_if_read), "{}", err(&o));
}

/// Errata E120's two sentences, the first with E196's end.
const EDGE: &str = "the passphrase from the prompt begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact, here and every time this passphrase is read.";
const EDGE_ONLY: &str = "the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.";

#[test]
fn edge_space_root_and_child_refuse() {
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    let words = words_of(&e[..]);
    let draws = |p: &str| format!("{}\n\n{p}\n{p}\n", FD92.input);
    // A new root's limit comes first (the flag does not lift it); `child` has none.
    let odd = |n: usize| format!("root 1's passphrase holds a character at place {n} that");
    for (p, line, root_line) in [
        ("TREZOR ", EDGE, EDGE.to_owned()),
        (" TREZOR", EDGE, EDGE.to_owned()),
        ("TREZOR\t", EDGE, odd(7)),
        ("TREZOR\u{a0}", EDGE, odd(7)),
        ("\u{feff}TREZOR", EDGE, odd(1)),
        ("TREZOR\u{feff}", EDGE, odd(7)),
        ("TREZOR \u{feff}", EDGE, odd(8)),
        ("\u{feff}\u{feff}", EDGE_ONLY, odd(1)),
        ("  ", EDGE_ONLY, EDGE_ONLY.to_owned()),
    ] {
        for (o, line) in [
            (root_run("B,D", "dice", &draws(p)), root_line.as_str()),
            (
                child_run(&["--letters", "B"], &root_stdin(FX1.words, p)),
                line,
            ),
        ] {
            code(&o, 8);
            assert!(err(&o).contains(line), "{p:?}: {}", err(&o));
            assert!(!err(&o).contains("TREZOR"), "{p:?} echoed: {}", err(&o));
            assert!(
                !err(&o).contains(&words) && !err(&o).contains("root fingerprint"),
                "{p:?}: something was made"
            );
        }
    }
    // Inner spaces, and a leading U+00B4 whose NFKD begins with a space.
    code(&root_run("B,D", "dice", &draws("a b")), 0);
    for p in ["a b", "\u{b4}TREZOR"] {
        code(
            &child_run(&["--letters", "B"], &root_stdin(FX1.words, p)),
            0,
        );
    }
    let o = run_with_stdin(
        &args(&[
            "root",
            "--letters",
            "B,D",
            "--from",
            "dice",
            "--passphrase-exact",
        ]),
        &draws("TREZOR "),
    );
    code(&o, 0);
    assert!(err(&o).contains(&root_fp(&e, "TREZOR ")), "{}", err(&o));
    // Errata E196: each says once that every reader needs the flag too.
    let note = "note: root 1's passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every mr command that reads it needs --passphrase-exact; without that flag mr removes those characters, and another wallet opens.";
    assert_eq!(err(&o).matches(note).count(), 1, "{}", err(&o));
    let o = child_run(
        &["--letters", "B", "--passphrase-exact"],
        &root_stdin(FX1.words, "TREZOR "),
    );
    code(&o, 0);
    let x = read_root(1, FX1.words).expect("FX1");
    assert!(err(&o).contains(&root_fp(&x, "TREZOR ")), "{}", err(&o));
    assert_eq!(err(&o).matches(note).count(), 1, "{}", err(&o));
}

/// `mr root` makes a new root, so it refuses a passphrase outside 1 to 100
/// printable ASCII characters, and no flag lifts that. `mr child` may grow an
/// older root's children again: it warns, once, and goes on; `--check` makes
/// nothing and says nothing.
#[test]
fn passphrase_limit_root_refuses_child_warns() {
    let long = "x".repeat(101);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    let words = words_of(&e[..]);
    let x = read_root(1, FX1.words).expect("FX1");
    for (p, fault, why) in [
        (
            "TRE\tZOR",
            "holds a character at place 4 that is not printable ASCII",
            "holds a character at place 4 that is not printable ASCII (a tab)",
        ),
        (
            "caf\u{e9}",
            "holds a character at place 4 that is not printable ASCII",
            "holds a character at place 4 that is not printable ASCII",
        ),
        (
            long.as_str(),
            "is longer than 100 characters",
            "is longer than 100 characters",
        ),
    ] {
        for exact in [&[][..], &["--passphrase-exact"][..]] {
            let mut a = args(&["root", "--letters", "B,D", "--from", "dice"]);
            a.extend(args(exact));
            let o = run_with_stdin(&a, &format!("{}\n\n{p}\n{p}\n", FD92.input));
            code(&o, 8);
            let line = format!(
                "mr: root 1's passphrase {fault}, so it was not used. A new root takes a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. Nothing was made: run the command again with the same draws and such a passphrase."
            );
            assert!(err(&o).contains(&line), "{p:?}: {}", err(&o));
            assert!(!err(&o).contains(p) && !err(&o).contains(&words));
            let mut a = vec!["--letters", "B"];
            a.extend(exact);
            let o = child_run(&a, &root_stdin(FX1.words, p));
            code(&o, 0);
            let line = format!(
                "warning: the root's passphrase {why}, so it cannot go on a plate or into a new kit (those take 1 to 100 printable ASCII characters); this run uses it all the same"
            );
            assert_eq!(err(&o).matches(&line).count(), 1, "{p:?}: {}", err(&o));
            assert!(err(&o).contains(&root_fp(&x, p)), "{}", err(&o));
        }
    }
    let longest = "~".repeat(100);
    let o = root_run(
        "B,D",
        "dice",
        &format!("{}\n\n{longest}\n{longest}\n", FD92.input),
    );
    code(&o, 0);
    let o = child_run(&["--letters", "B"], &root_stdin(FX1.words, &longest));
    code(&o, 0);
    assert!(!err(&o).contains("cannot go on a plate"), "{}", err(&o));
}

#[test]
fn fi_mr_root_words_and_fingerprint_on_stderr_only() {
    let e = draws_entropy(Source::Pills, FP22.input, 0x5000).expect("FP22");
    let words = words_of(&e[..]);
    let o = root_run(
        "B,D",
        "pills",
        &format!("{}\n\nsecret\nsecret\n", FP22.input),
    );
    code(&o, 0);
    let fp = root_fp(&e, "secret");
    let errs = err(&o);
    assert!(errs.contains(&words), "{errs}");
    assert!(
        errs.contains(&format!(
            "root fingerprint with this passphrase: {fp} (screen only: compare it with what `mr child` and `create` print; never write it down)"
        )),
        "{errs}"
    );
    let so = out(&o);
    assert!(!so.contains(&head3(&words)), "words on stdout:\n{so}");
    assert!(!so.contains(&fp), "the root fingerprint on stdout:\n{so}");
    assert!(
        so.contains("this plate names letters B and D"),
        "{so}{errs}"
    );
}

#[test]
fn fi_mr_root_prints_no_ms1_string() {
    for (from, input) in [
        ("coins", FC237.input),
        ("dice", FD92.input),
        ("pills", FP22.input),
    ] {
        let o = root_run("B,D", from, &format!("{input}\n\n\n\n"));
        code(&o, 0);
        assert!(
            !holds_ms1(&out(&o)) && !holds_ms1(&err(&o)),
            "an ms1 string:\n{}{}",
            out(&o),
            err(&o)
        );
        assert!(out(&o).contains(ENGRAVE), "{}", out(&o));
    }
}

#[test]
fn fi_mr_root_t22_root_form_after_nonempty_passphrase_only() {
    let o = root_run(
        "B,D",
        "dice",
        &format!("{}\n\nsecret\nsecret\n", FD92.input),
    );
    code(&o, 0);
    let e = err(&o);
    assert_eq!(e.matches(T22_ROOT).count(), 1, "{e}");
    assert!(!e.contains(ROOT_PASS_2), "{e}");
    assert!(!out(&o).contains(T22_ROOT), "{}", out(&o));
    let o = root_run("B,D", "dice", &format!("{}\n\n\n\n", FD92.input));
    code(&o, 0);
    assert!(!err(&o).contains(T22_ROOT), "{}", err(&o));
    // A mismatch (T7) prints no T22.
    let o = root_run(
        "B,D",
        "dice",
        &format!("{}\n\nsecret\nsecreT\n", FD92.input),
    );
    code(&o, 2);
    assert!(!err(&o).contains(T22_ROOT), "{}", err(&o));
}

#[test]
fn fi_mr_root_destroy_line() {
    let o = root_run("B,D", "dice", &format!("{}\n\n\n\n", FD92.input));
    code(&o, 0);
    let so = out(&o);
    let want = destroy_line(&ptr("The first sitting"));
    assert_text(&so, &want);
    assert_eq!(last_line(&so), want, "the destroy line is not last:\n{so}");
}

#[test]
fn fi_mr_root_exit_codes() {
    // 0 printed.
    let o = root_run("B,D", "coins", &format!("{}\n\n\n\n", FC237.input));
    code(&o, 0);
    // 2 usage: a flip count, a letter outside B … P, no `--from`, no
    // `--letters`.
    code(&root_run("B,D", "coins", "HT\n\n"), 2);
    code(
        &root_run("A,B", "dice", &format!("{}\n\n\n\n", FD92.input)),
        64,
    );
    code(
        &run_with_stdin(&args(&["root", "--letters", "B"]), "\n"),
        64,
    );
    code(
        &run_with_stdin(&args(&["root", "--from", "dice"]), "\n"),
        64,
    );
    // 1 refused: a roll count, all-equal draws, published draws, a
    // passphrase whose repeat differs (T7).
    code(&root_run("B,D", "dice", "123\n\n"), 2);
    code(
        &root_run("B,D", "dice", &format!("{}\n\n", "2".repeat(95))),
        2,
    );
    code(
        &root_run("B,D", "dice", &format!("{}\n\n", spec_dice_rolls())),
        2,
    );
    let o = root_run("B,D", "dice", &format!("{}\n\nsecret\nother\n", FD92.input));
    code(&o, 2);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    assert!(
        !err(&o).contains(&words_of(&e[..])),
        "a refused run printed words"
    );
}

// ---- `mr child` -----------------------------------------------------------------

#[test]
fn fi_mr_child_prompts_on_stderr_after_root_checks() {
    let o = child_run(&[], &root_stdin(FX1.words, ""));
    code(&o, 0);
    let e = err(&o);
    // FIX stdio contract D1: run off a terminal, so no question text is
    // printed.
    for t in [CHILD_ROOT_PROMPT, CHILD_PASS_1, CHILD_PASS_2] {
        assert!(!e.contains(t), "{t:?} on stderr off a terminal:\n{e}");
        assert!(!out(&o).contains(t), "{t:?} on stdout");
    }
    // A refused root prints no passphrase prompt.
    let o = child_run(&[], &root_stdin("not a root", ""));
    code(&o, 2);
    assert!(!err(&o).contains(CHILD_ROOT_PROMPT), "{}", err(&o));
    assert!(!err(&o).contains(CHILD_PASS_1), "{}", err(&o));
}

#[test]
fn fi_mr_child_root_over_two_lines_then_empty_line() {
    let w: Vec<&str> = FX1.words.split_whitespace().collect();
    let stdin = format!(
        "{}\n{}\n\nsecret\nsecret\n",
        w[..10].join(" "),
        w[10..].join("  ")
    );
    let o = child_run(&[], &stdin);
    code(&o, 0);
    let e = read_root(1, FX1.words).expect("FX1");
    let errs = err(&o);
    assert!(errs.contains(&root_fp(&e, "secret")), "{errs}");
    let ls = links(&FX1, Network::Main, "secret");
    assert!(errs.contains(link(&ls, 'B').words.as_str()), "{errs}");
}

#[test]
fn fi_mr_child_root_or_passphrase_as_argument_refused() {
    // The root as an argument: a usage error that echoes nothing and reads
    // no stdin.
    let mut a = vec!["child".to_owned()];
    a.extend(FX1.words.split_whitespace().map(str::to_owned));
    let o = run_with_stdin(&a, &root_stdin(FX1.words, ""));
    code(&o, 8);
    assert!(!err(&o).contains(CHILD_ROOT_PROMPT), "{}", err(&o));
    for w in FX1.words.split_whitespace().filter(|w| w.len() >= 6) {
        assert!(
            !err(&o).contains(w) && !out(&o).contains(w),
            "{w} echoed:\n{}",
            err(&o)
        );
    }
    // As one ms1 string.
    let ms1 =
        mr_codec::root::root_plate_string(&read_root(1, FX1.words).expect("FX1")).expect("ms1");
    let o = run_with_stdin(&args(&["child", &ms1]), "\n");
    code(&o, 8);
    assert!(!err(&o).contains(&ms1[4..20]), "echoed:\n{}", err(&o));
    // A passphrase given on the command line.
    for p in [
        vec!["--passphrase", "root=secret"],
        vec!["--passphrase=secret"],
        vec!["--passphrase", "1=secret"],
    ] {
        let mut a = vec!["child"];
        a.extend(p);
        let o = run_with_stdin(&args(&a), &root_stdin(FX1.words, ""));
        code(&o, 8);
        assert!(err(&o).contains(PASSPHRASE_ARG), "{}", err(&o));
        assert!(!err(&o).contains("secret"), "{}", err(&o));
        assert!(!err(&o).contains(CHILD_ROOT_PROMPT), "{}", err(&o));
    }
}

#[test]
fn fi_mr_child_root_form_words_and_ms1_accepted() {
    let e = read_root(1, FX1.words).expect("FX1");
    let ms1 = mr_codec::root::root_plate_string(&e).expect("ms1");
    let want = links(&FX1, Network::Main, "");
    for root in [FX1.words.to_owned(), ms1.clone(), ms1.to_uppercase()] {
        let o = child_run(&[], &root_stdin(&root, ""));
        code(&o, 0);
        for l in &want {
            assert!(err(&o).contains(l.words.as_str()), "{}", err(&o));
        }
        // T8 from the plate: `--check` against J1's card.
        let mut a = vec!["--check"];
        a.extend(j1_card().iter().map(String::as_str));
        let o = child_run(&a, &root_stdin(&root, ""));
        code(&o, 0);
    }
    // The root-form refusal: 12 words, and a mistyped ms1 string refused by
    // its checksum.
    let twelve = words_of(&[0x0au8; 16]);
    let o = child_run(&[], &root_stdin(&twelve, ""));
    code(&o, 2);
    assert!(err(&o).contains(ROOT_FORM), "{}", err(&o));
    let mut bad: Vec<char> = ms1.chars().collect();
    let k = bad.len() - 3;
    bad[k] = if bad[k] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let o = child_run(&[], &root_stdin(&bad, ""));
    code(&o, 2);
    assert!(err(&o).contains("root 1: "), "{}", err(&o));
    assert!(!err(&o).contains(CHILD_PASS_1), "{}", err(&o));
}

#[test]
fn fi_mr_child_refused_root_asks_no_passphrase() {
    // The root-form refusal, T4 (a letter-B root) and the published tail.
    let letter_b = words_of(&{
        let mut e = *read_root(1, FX1.words).expect("FX1");
        e[0] = 0x1a;
        e
    });
    let published =
        words_of(&draws_entropy(Source::Dice, &spec_dice_rolls(), 0x5000).expect("dice")[..]);
    for (root, text) in [
        ("zoo zoo zoo", ROOT_FORM.to_owned()),
        (published.as_str(), PUBLISHED.to_owned()),
    ] {
        let o = child_run(&[], &root_stdin(root, "secret"));
        code(&o, 2);
        let e = err(&o);
        assert!(e.contains(&text), "{e}");
        assert!(
            !e.contains(CHILD_PASS_1) && !e.contains(CHILD_PASS_2),
            "{e}"
        );
        assert!(!e.contains(T22_ROOT), "{e}");
    }
    // G10a (W-14 stage 3): a letter-B root is read, not refused. The
    // warning comes before the passphrase prompt, and the run asks it.
    let o = child_run(&["--letters", "B"], &root_stdin(letter_b.as_str(), ""));
    code(&o, 0);
    let e = err(&o);
    let w = "warning: root 1 has letter B: a root has letter A by convention, and only a letter-A plate's words 1–2 name letters; this plate names none";
    assert!(e.contains(w), "{e}");
    assert!(!e.contains(CHILD_PASS_1), "{e}");
}

#[test]
fn fi_mr_child_published_tail_refused_mainnet_signet() {
    for mask in [0x5000u16, 0x6000, 0x0001] {
        let e = draws_entropy(Source::Dice, &spec_dice_rolls(), mask).expect("dice");
        let ms1 = mr_codec::root::root_plate_string(&e).expect("ms1");
        for net in ["main", "signet"] {
            for root in [words_of(&e[..]), ms1.clone()] {
                let o = child_run(&["--network", net], &root_stdin(&root, ""));
                code(&o, 2);
                assert!(err(&o).contains(PUBLISHED), "{net}:\n{}", err(&o));
            }
        }
    }
}

#[test]
fn fi_mr_child_fingerprint_network_base_index_on_stderr() {
    let e = read_root(1, FX1.words).expect("FX1");
    for (net, n, b) in [
        ("main", Network::Main, 270_028u32),
        ("signet", Network::Signet, 274_124),
    ] {
        assert_eq!(base(coin(n)), b);
        let o = child_run(&["--network", net], &root_stdin(FX1.words, "secret"));
        code(&o, 0);
        let fp = root_fp(&e, "secret");
        let line =
            format!("root fingerprint with this passphrase: {fp}; network {net}, base index {b}");
        assert!(err(&o).lines().any(|l| l == line), "{}", err(&o));
        assert!(
            !out(&o).contains(&fp),
            "the root fingerprint on stdout:\n{}",
            out(&o)
        );
    }
}

#[test]
fn fi_mr_child_letters_default_every_mask_letter() {
    let o = child_run(&[], &root_stdin(FX2.words, ""));
    code(&o, 0);
    let ls = links(&FX2, Network::Main, "");
    assert_eq!(ls.len(), 7);
    let e = err(&o);
    let mut last = 0;
    for l in &ls {
        let i = at(&e, l.words.as_str());
        assert!(i > last, "the letters are not in mask order:\n{e}");
        last = i;
    }
    assert!(
        out(&o).contains("this plate names letters B, C, D, E, F, G and H"),
        "{}",
        out(&o)
    );
}

#[test]
fn fi_mr_child_letter_outside_mask_usage() {
    // W-14 stage 3 (spec 4.2): AT20 is deleted. A letter the plate does
    // not name is walked like any other; on a card, a letter on no seat
    // reads T17 and the run exits 1, with no usage refusal and no words
    // for it. An A in `--letters` is a parse error (exit 2).
    let card = j1_card_of(&FX1);
    for l in ["C", "P"] {
        let letters = format!("B,{l}");
        let mut a: Vec<&str> = vec!["--letters", &letters];
        a.extend(card.iter().map(String::as_str));
        let o = child_run(&a, &root_stdin(FX1.words, ""));
        code(&o, 1);
        let e = err(&o);
        assert!(!e.contains("mask does not list"), "{e}");
        assert!(
            out(&o)
                .lines()
                .any(|x| x == format!("letter {l} is on no seat of this card")),
            "{}",
            out(&o)
        );
        assert!(
            !e.contains(link(&links(&FX1, Network::Main, ""), 'D').words.as_str()),
            "{e}"
        );
    }
    let o = child_run(&["--letters", "B,A"], &root_stdin(FX1.words, ""));
    code(&o, 64);
    assert!(!err(&o).contains(CHILD_PASS_1), "{}", err(&o));
}

#[test]
fn fi_mr_child_per_seat_lines() {
    let ls = links(&FX1, Network::Main, "");
    let (b, d) = (link(&ls, 'B'), link(&ls, 'D'));
    // Both seats match.
    let o = child_on(j1_card(), &[], "");
    code(&o, 0);
    let so = out(&o);
    assert!(
        so.contains(&format!(
            "seat @0 letter B: child of this root at index {}: matches",
            b.index
        )),
        "{so}"
    );
    assert!(
        so.contains(&format!(
            "seat @1 letter D: child of this root at index {}: matches",
            d.index
        )),
        "{so}"
    );
    // Swapped fingerprints: each seat's is the other link's.
    let swapped = j1_card_with(|f| {
        let v = f.as_mut().expect("fingerprints");
        let (x, y) = (v[0].1, v[1].1);
        v[0].1 = y;
        v[1].1 = x;
    });
    let o = child_on(&swapped, &[], "");
    code(&o, 1);
    let so = out(&o);
    assert!(
        so.contains(
            "seat @0 letter B: not a child of this root: its fingerprint is this root's child D"
        ),
        "{so}"
    );
    assert!(
        so.contains(
            "seat @1 letter D: not a child of this root: its fingerprint is this root's child B"
        ),
        "{so}"
    );
    // Another root's card: no fact.
    let other = j1_card_of(&FX2);
    let o = child_on(&other, &[], "");
    code(&o, 1);
    let so = out(&o);
    assert!(
        so.lines()
            .any(|l| l == "seat @0 letter B: not a child of this root"),
        "{so}"
    );
    // No fingerprint, and `00000000`.
    for card in [
        j1_card_with(|f| f.as_mut().expect("fps").retain(|(i, _)| *i != 1)),
        j1_card_with(|f| f.as_mut().expect("fps")[1].1 = [0; 4]),
    ] {
        let o = child_on(&card, &[], "");
        code(&o, 0);
        assert!(
            out(&o)
                .lines()
                .any(|l| l == "seat @1: no fingerprint on the card (or `00000000`): not checked"),
            "{}",
            out(&o)
        );
    }
}

#[test]
fn fi_mr_child_check_prints_no_words_and_needs_a_card() {
    let ls = links(&FX1, Network::Main, "");
    let o = child_on(j1_card(), &["--check"], "");
    code(&o, 0);
    let so = out(&o);
    assert!(so.lines().any(|l| l == "letter B: matched"), "{so}");
    assert!(so.lines().any(|l| l == "letter D: matched"), "{so}");
    for l in &ls {
        assert!(
            !err(&o).contains(&head3(&l.words)) && !so.contains(&head3(&l.words)),
            "words printed"
        );
    }
    // `--check` without a card: usage, before any prompt.
    let o = child_run(&["--check"], &root_stdin(FX1.words, ""));
    code(&o, 64);
    assert!(!err(&o).contains(CHILD_ROOT_PROMPT), "{}", err(&o));
}

#[test]
fn fi_mr_child_t17_letter_on_no_seat() {
    // J1's card keyed by FX2's children: FX2 makes C, which no seat takes.
    let card = j1_card_of(&FX2);
    let mut a: Vec<&str> = vec!["--letters", "B,C"];
    a.extend(card.iter().map(String::as_str));
    let o = child_run(&a, &root_stdin(FX2.words, ""));
    code(&o, 1);
    let so = out(&o);
    assert!(
        so.lines()
            .any(|l| l == "letter C is on no seat of this card"),
        "{so}"
    );
    let ls = links(&FX2, Network::Main, "");
    assert!(
        err(&o).contains(link(&ls, 'B').words.as_str()),
        "{}",
        err(&o)
    );
    assert!(
        !err(&o).contains(link(&ls, 'C').words.as_str()),
        "{}",
        err(&o)
    );
    assert!(!err(&o).contains(NO_SEAT_MATCHED), "{}", err(&o));
}

#[test]
fn fi_mr_child_no_seat_matched_exit_1_t23() {
    // The root typed with another passphrase: the same letters, other keys.
    let o = child_on(j1_card(), &[], "secret");
    code(&o, 1);
    let e = err(&o);
    assert!(e.contains(NO_SEAT_MATCHED), "{e}");
    assert!(
        out(&o)
            .lines()
            .any(|l| l == "seat @0 letter B: not a child of this root"),
        "{}",
        out(&o)
    );
    assert!(
        out(&o).lines().any(|l| l
            == "letter B: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`"),
        "{}",
        out(&o)
    );
    let ls = links(&FX1, Network::Main, "secret");
    for l in &ls {
        assert!(
            !e.contains(l.words.as_str()),
            "words printed for a failed letter"
        );
    }
    // `--check` (T8, the yearly rehearsal) carries it too.
    let o = child_on(j1_card(), &["--check"], "secret");
    code(&o, 1);
    assert!(err(&o).contains(NO_SEAT_MATCHED), "{}", err(&o));
}

#[test]
fn fi_mr_child_nothing_to_check_without_fingerprints() {
    let card = j1_card_with(|f| *f = None);
    let o = child_on(&card, &[], "");
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains(NOTHING_TO_CHECK), "{e}");
    assert!(!e.contains(NO_SEAT_MATCHED), "{e}");
    let so = out(&o);
    assert!(
        so.lines()
            .any(|l| l == "seat @0: no fingerprint on the card (or `00000000`): not checked"),
        "{so}"
    );
    // W-14 stage 3 (spec 3.2): the default walk prints no words for a
    // letter with no fingerprint on the card; it says so on stdout.
    let ls = links(&FX1, Network::Main, "");
    assert!(!e.contains(link(&ls, 'B').words.as_str()), "{e}");
    assert!(
        so.lines().any(|l| l == "letter B: no fingerprint on this card: not checked, no words printed; name it in `--letters` to print its words unchecked"),
        "{so}"
    );
    // Named in `--letters`, its words print under the not-checked heading.
    let o = child_on(&card, &["--letters", "B"], "");
    let e = err(&o);
    let head = not_checked_heading("main");
    assert!(at(&e, &head) < at(&e, link(&ls, 'B').words.as_str()), "{e}");
}

#[test]
fn fi_mr_child_no_card_print_two_cases() {
    let o = child_run(&[], &root_stdin(FX1.words, ""));
    code(&o, 0);
    let e = err(&o);
    let head = no_card_heading(&ptr("Restoring from the root plate"));
    assert_text(&e, &head);
    let ls = links(&FX1, Network::Main, "");
    let h = at(&e, &head);
    for l in &ls {
        assert!(h < at(&e, l.words.as_str()), "{e}");
    }
    assert!(!out(&o).contains(&head3(&ls[0].words)), "{}", out(&o));
}

#[test]
fn fi_mr_child_words_carry_no_passphrase() {
    let ls = links(&FX1, Network::Main, "");
    let o = child_run(&[], &root_stdin(FX1.words, ""));
    code(&o, 0);
    let e = err(&o);
    // Each words print ends with the note.
    let lines: Vec<&str> = e.lines().collect();
    for l in &ls {
        let i = lines
            .iter()
            .position(|x| x.contains(l.words.as_str()))
            .unwrap_or_else(|| panic!("no words in:\n{e}"));
        assert!(
            lines.get(i + 1).is_some_and(|n| n.starts_with(WORDS_END)),
            "the words print does not end with the note:\n{e}"
        );
    }
    assert_eq!(e.matches(WORDS_END).count(), ls.len(), "{e}");
}

#[test]
fn fi_mr_child_procedure_end_wipe_clause() {
    let clause = procedure_end_clause(&ptr("The offline computer"));
    // Without `--check`: the run ends with the clause, never the wipe line.
    for o in [
        child_run(&[], &root_stdin(FX1.words, "")),
        child_on(j1_card(), &[], ""),
        child_on(j1_card(), &[], "secret"),
    ] {
        let e = err(&o);
        assert_text(&e, &clause);
        assert_eq!(last_line(&e), clause, "the clause is not last:\n{e}");
        assert!(
            !e.contains(WIPE) && !out(&o).contains(WIPE),
            "an unconditional wipe:\n{e}"
        );
    }
    // A `--check` run adds the "now" branch after the pointer.
    let o = child_on(j1_card(), &["--check"], "");
    code(&o, 0);
    let e = err(&o);
    assert_text(&e, &format!("{clause}\n{}", check_now()));
    assert_eq!(last_line(&e), check_now(), "{e}");
}

#[test]
fn fi_mr_child_stdout_holds_no_words() {
    let ls = links(&FX1, Network::Main, "");
    for o in [
        child_run(&[], &root_stdin(FX1.words, "")),
        child_on(j1_card(), &[], ""),
        child_on(&j1_card_with(|f| *f = None), &["--letters", "B,D"], ""),
    ] {
        let so = out(&o);
        for l in &ls {
            assert!(!so.contains(&head3(&l.words)), "words on stdout:\n{so}");
            assert!(err(&o).contains(l.words.as_str()), "{}", err(&o));
        }
        assert!(!so.contains(&head3(FX1.words)), "the root on stdout:\n{so}");
        assert!(!holds_ms1(&so), "{so}");
    }
}

#[test]
fn fi_mr_child_t22_root_form() {
    let o = child_run(&[], &root_stdin(FX1.words, "secret"));
    code(&o, 0);
    let e = err(&o);
    assert_eq!(e.matches(T22_ROOT).count(), 1, "{e}");
    assert!(!e.contains(CHILD_PASS_2), "{e}");
    assert!(!out(&o).contains(T22_ROOT), "{}", out(&o));
    let o = child_run(&[], &root_stdin(FX1.words, ""));
    assert!(!err(&o).contains(T22_ROOT), "{}", err(&o));
    // A repeat that differs (T7): no T22, no words.
    let o = child_run(&[], &format!("{}\n\nsecret\nsecreT\n", FX1.words));
    code(&o, 2);
    assert!(!err(&o).contains(T22_ROOT), "{}", err(&o));
    assert!(
        !err(&o).contains(
            link(&links(&FX1, Network::Main, "secret"), 'B')
                .words
                .as_str()
        )
    );
}

#[test]
fn fi_root_fixture_accepted_like_any_fresh_root() {
    // The ordinary binary takes every fixture root and input: no feature,
    // no switch.
    for r in root_fixtures::FIXTURE_ROOTS {
        let o = child_run(&[], &root_stdin(r.words, ""));
        code(&o, 0);
        for l in links(r, Network::Main, "") {
            assert!(
                err(&o).contains(l.words.as_str()),
                "{}: {}",
                r.name,
                err(&o)
            );
        }
    }
    for i in root_fixtures::FIXTURE_INPUTS {
        let from = match i.source {
            Source::Coins => "coins",
            Source::Dice => "dice",
            Source::Pills => "pills",
        };
        let o = root_run("B,D", from, &format!("{}\n\n\n\n", i.input));
        code(&o, 0);
    }
}

#[test]
fn fi_wipe_line_text() {
    assert_eq!(mr_codec::error::WIPE_LINE, WIPE);
    assert_eq!(mr_codec::error::HISTORY_OFF_LINE, HISTORY_OFF);
    // `mr child --check` prints it whole, on a line of its own after the
    // "now" branch's head.
    let o = child_on(j1_card(), &["--check"], "");
    code(&o, 0);
    assert!(err(&o).lines().any(|l| l == check_now()), "{}", err(&o));
}

// ---- the end of input at the root's passphrase prompt (secmn pp-s1-3) --------------

/// secmn pp-s1-3 (Brian 2026-12-06, `memory/secmn-held-rulings-1206.md` item 4;
/// spec §5c *Passphrases; children carry none*): the end of input where the
/// root's passphrase is asked is refused, exit 2, never read as "none".
const ROOT_PASS_NONE_GIVEN: &str = "root 1's passphrase was asked for on stdin, and none was given";

#[test]
fn mr_root_passphrase_end_of_input_refused() {
    // The draws and their empty line, then the end of input at the first
    // prompt; then at the repeat.
    let o = root_run("B,D", "coins", &format!("{}\n\n", FC237.input));
    code(&o, 2);
    assert!(err(&o).contains(ROOT_PASS_NONE_GIVEN), "{}", err(&o));
    assert!(!err(&o).contains("root fingerprint"), "{}", err(&o));
    // An empty line is still "none": the run passes.
    let o = root_run("B,D", "coins", &format!("{}\n\n\n\n", FC237.input));
    code(&o, 0);
    // The first prompt answered, the repeat at the end of input.
    let o = root_run("B,D", "coins", &format!("{}\n\nsecret\n", FC237.input));
    code(&o, 2);
    assert!(err(&o).contains(ROOT_PASS_NONE_GIVEN), "{}", err(&o));
}

#[test]
fn mr_child_passphrase_end_of_input_refused() {
    let o = child_run(&[], &format!("{}\n\n", FX1.words));
    code(&o, 2);
    assert!(err(&o).contains(ROOT_PASS_NONE_GIVEN), "{}", err(&o));
    assert!(!err(&o).contains("root fingerprint"), "{}", err(&o));
    assert!(out(&o).is_empty(), "{}", out(&o));
    // An empty line is still "none".
    code(&child_run(&[], &root_stdin(FX1.words, "")), 0);
}

// ---- E-SIT-84: the root prompt ends by itself at a complete root, on a terminal only ----

/// `mr child` run with a pseudo-terminal as stdin: `lines` are typed one by one, each only
/// once the child is waiting (its stderr shows the prompt count so far), and the stderr read
/// until `until` shows or the time is up; the child is then killed. Returns what stderr held
/// and whether `until` showed.
#[cfg(target_os = "linux")]
fn child_on_a_terminal(lines: &[&str], until: &str) -> (String, bool) {
    use std::io::{Read, Write};
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    // SAFETY: plain libc calls on descriptors this function owns.
    let (mut master, slave) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0, "posix_openpt");
        assert_eq!(libc::grantpt(m), 0, "grantpt");
        assert_eq!(libc::unlockpt(m), 0, "unlockpt");
        let mut name = [0 as libc::c_char; 128];
        assert_eq!(libc::ptsname_r(m, name.as_mut_ptr(), name.len()), 0);
        let s = libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
        assert!(s >= 0, "open the slave");
        (std::fs::File::from_raw_fd(m), OwnedFd::from_raw_fd(s))
    };
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mr"));
    cmd.args(["child"])
        .stdin(Stdio::from(slave.try_clone().expect("slave")))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("run mr");
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let mut errp = child.stderr.take().expect("stderr");
    let sink = std::sync::Arc::clone(&buf);
    std::thread::spawn(move || {
        let mut b = [0u8; 512];
        while let Ok(n) = errp.read(&mut b) {
            if n == 0 {
                break;
            }
            sink.lock().expect("lock").extend_from_slice(&b[..n]);
        }
    });
    let seen = || String::from_utf8_lossy(&buf.lock().expect("lock")).into_owned();
    let wait = |text: &str, secs: u64| {
        let end = Instant::now() + Duration::from_secs(secs);
        let mut found = false;
        while !found && Instant::now() < end {
            found = seen().contains(text);
            if !found {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        found
    };
    let mut ok = wait("root: type", 10);
    if ok {
        for l in lines {
            master.write_all(l.as_bytes()).expect("type");
            master.flush().expect("flush");
            std::thread::sleep(Duration::from_millis(150));
        }
        ok = wait(until, 10);
    }
    let text = seen();
    let _ = child.kill();
    let _ = child.wait();
    drop(slave);
    (text, ok)
}

/// M-36 (E-SIT-84): on a terminal the prompt reads `root: type or scan its 24 words or its ms1
/// string; it ends by itself when the root is complete. An empty line ends an incomplete entry:` and the read stops at a complete root:
/// 24 words on one line or over lines, or one whole ms1 string, with no empty line typed; 12
/// words are not a complete root.
#[test]
#[cfg(target_os = "linux")]
fn child_root_prompt_ends_at_complete_root() {
    let w: Vec<&str> = FX1.words.split_whitespace().collect();
    let ms1 =
        mr_codec::root::root_plate_string(&read_root(1, FX1.words).expect("FX1")).expect("ms1");
    let one_line = format!("{}\n", w.join(" "));
    let (head, tail) = (
        format!("{}\n", w[..12].join(" ")),
        format!("{}\n", w[12..].join(" ")),
    );
    let ms1_line = format!("{ms1}\n");
    for (what, typed) in [
        ("24 words on one line", vec![one_line.as_str()]),
        (
            "24 words over two lines",
            vec![head.as_str(), tail.as_str()],
        ),
        ("one whole ms1 string", vec![ms1_line.as_str()]),
    ] {
        let (shown, ok) = child_on_a_terminal(&typed, CHILD_PASS_1);
        assert!(shown.contains(CHILD_ROOT_PROMPT_TTY), "{what}: {shown}");
        assert!(
            !shown.contains(CHILD_ROOT_PROMPT),
            "{what}: today's text: {shown}"
        );
        assert!(
            ok,
            "{what}: no passphrase prompt without an empty line: {shown}"
        );
    }
    // 12 words are no complete root: the read goes on, the passphrase prompt does not show.
    let (shown, ok) = child_on_a_terminal(&[head.as_str()], CHILD_PASS_1);
    assert!(shown.contains(CHILD_ROOT_PROMPT_TTY), "{shown}");
    assert!(!ok, "12 words ended the read: {shown}");
}

/// Review mr#323 s2 (E-SIT-84): a published root typed on a terminal is complete too: it is
/// refused at once, with no empty line typed.
#[test]
#[cfg(target_os = "linux")]
fn child_root_prompt_terminal_refuses_published_root_at_once() {
    let published =
        words_of(&draws_entropy(Source::Dice, &spec_dice_rolls(), 0x5000).expect("dice")[..]);
    let (shown, ok) = child_on_a_terminal(&[&format!("{published}\n")], PUBLISHED);
    assert!(ok, "no refusal without an empty line: {shown}");
}

/// M-37 (E-SIT-84), a GUARD row: piped input keeps today's read to an empty line (the
/// `fi3`, `fi6`, `fj` goldens): a complete root on one line is followed by its empty line, and
/// the passphrase lines after it are still the passphrase, both for words and for an ms1
/// string split over two lines.
#[test]
fn child_root_prompt_pipe_keeps_empty_line_end() {
    let e = read_root(1, FX1.words).expect("FX1");
    let ls = links(&FX1, Network::Main, "secret");
    let ms1 = mr_codec::root::root_plate_string(&e).expect("ms1");
    let (a, b) = ms1.split_at(ms1.len() / 2);
    for (what, root) in [
        ("words on one line", FX1.words.to_owned()),
        ("ms1 over two lines", format!("{a}\n{b}")),
    ] {
        let o = child_run(&[], &root_stdin(&root, "secret"));
        code(&o, 0);
        let errs = err(&o);
        assert!(errs.contains(&root_fp(&e, "secret")), "{what}: {errs}");
        assert!(
            errs.contains(link(&ls, 'B').words.as_str()),
            "{what}: {errs}"
        );
        assert!(!errs.contains(CHILD_ROOT_PROMPT_TTY), "{what}: {errs}");
    }
}
