//! Fold I, phase FI-7 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-7; spec §5c *Root mode* L13650-14090, §7 `create` *Root mode: kits*
//! L20755-20870 and *Re-mint lines on a shapes or root-mode card*
//! L22030-22068): the kits of a `--root` run, items (7), (7a), (7b), and the
//! FI-5 / FI-6 items carried into this phase.
//!
//! The cards are the plan's §6 journeys (`root_fixtures`). The expected
//! texts are the spec's, written here with the line breaks of the spec's
//! source joined by one space; a text that ends with, or holds,
//! <the procedure pointer> is built whole with `ptr(…)` and asserted through
//! `assert_text` (the rows of plan D2's list). The values (fingerprints, set
//! ids, indexes) come from the run's own output or from `mr_codec`'s FI-2
//! functions.

use std::process::Output;

use mr_codec::Network;
use mr_codec::error::{DESTROY_LINE_BODY, HISTORY_OFF_LINE, WIPE_LINE};
use mr_codec::root::{base, coin, read_root, root_master};

use crate::m11_common::{code, err, out};
use crate::m13a_common::run_with_stdin;
use crate::root_fixtures::{self, FX1, FX2, FixtureRoot, Journey, assert_text, ptr};

// ---- the spec's texts --------------------------------------------------------

/// Spec §5c *Root mode*: the root-plate note, root `n`.
fn root_plate_note(n: usize, p: &str) -> String {
    format!(
        "root {n}'s plate is an ms1 string but is no signer's seed: never decode it into a signer, never type its words into one, and never use a signer's codex32 import (a Coldcard's Import Codex32 or any other) on this plate (the ms1 restore note in these notes, if any, is for your other ms1 plates, never this one). On the offline computer, `mr child`, the plate typed at its prompt, prints the words of the seeds it made, which are what you load: {}; without `mr`: see \"Recovery without mr\", the sheet printed in these notes (also in the toolkit manual's `mr` chapter). A wallet that reads root {n}'s plate at standard paths shows nothing: never judge it worthless from that. Never give it to `create` after this first card's sitting (a re-run at that sitting, after a failed check or to print a plate's string again, is the same first card)",
        p
    )
}

/// The first words of the ms1 restore note (`MS1_RESTORE_NOTE`).
const RESTORE_NOTE_HEAD: &str = "to put a seed on a signer, enter its words, never its ms1 string:";

/// Spec §5c *Root mode*: the default label.
const DEFAULT_LABEL: &str = "may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device";

/// Spec §5c *Root mode*: the plain label (`--root-label-set-id`), root `n`.
fn plain_label(n: usize, set_id: &str) -> String {
    format!(
        "root {n}, letter A, of seed set {set_id}: a seed-set root; it holds no coins itself and rebuilds the set's seeds, by `mr child` on the offline computer; keep it while any card uses them; it is no card's plate and is never retired with one; never load it on a signer or hot device, and never decode it into one: use `mr child`; this plate restores keys, not the wallet: a card copy (any kit's) or this kit's re-mint sheet is also needed; first card only (a re-run at the first card's sitting, after a failed check or to print a plate's string again, is the same first card): never give this to `create` again"
    )
}

/// Spec §7 `create` *Root mode: kits*: the offline-guessing note, root `n`.
fn offline_guessing(n: usize, label_set_id: bool, p: &str) -> String {
    let labelled = if label_set_id {
        format!(
            "this run put the set id on root {n}'s label: the labelled plate is not deniable either; "
        )
    } else {
        String::new()
    };
    format!(
        "any copy of this card (every kit holds one), these notes (each child's index, the set id and the digest move with the passphrase), a saved `create` report or `mr child` output, the extra plates' seat checks and any other plate of a seed root {n} made (an heir's or the hot child's ms1 plate, the mk1 plate of a root seat) let a holder of root {n}'s plate learn whether it has a passphrase and test any guess offline: only the bare root plate is deniable. Keep these notes with a card copy and every one of these apart from root {n}'s plate; if root {n} has a passphrase, keep it apart from every plate and every kit; {labelled}{}",
        p
    )
}

/// Spec §5c *Root mode*: the layout note, root `n`.
fn layout_note(n: usize, p: &str) -> String {
    format!(
        "if root {n} has a passphrase: never write it, any part of it or a note of how its characters are typed (its keyboard layout) in a kit; keep any such note with the passphrase itself, never in a kit; {}",
        p
    )
}

/// Spec §7 `create` *Root mode: kits*: the root rehearsal line, `letters`
/// as T8's for root `n` (W-14 stage 1).
fn root_rehearsal(n: usize, net: &str, letters: &str, p: &str) -> String {
    format!(
        "rehearse yearly, on the offline computer: `mr child --check --network {net} --letters {letters} MR1_CARD`, typing root {n}'s plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), must exit 0 (it prints no words); it tests root {n}'s passphrase too, if it has one. If it fails, or you cannot recall the passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {WIPE_LINE}",
        p
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: T8, root `n`, `letters`
/// root `n`'s letters as `mr child --letters` takes them (W-14 stage 1).
fn t8_line(n: usize, net: &str, letters: &str, p: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network {net} --letters {letters} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {}",
        p
    )
}

/// Spec §7 `create` *Root mode: kits*: the J11 line.
fn j11_line(net: &str, letters: &str, p: &str) -> String {
    format!(
        "if every signer of yours is lost or broken: your restore line is `mr child --network {net} --letters {letters} MR1_CARD`, on the offline computer, the root plate typed at its prompt; it prints your own letters' words only, never an heir's; {}",
        p
    )
}

/// Spec §7 `create` *Root mode: kits*: the later-card line, as W-14 stage
/// 1 gives it (§5e *The later-card line on every card*): `roots` its "<N>
/// <root|roots>", `values` its <root values>.
fn later_card_line(p: &str, roots: &str, values: &str) -> String {
    format!(
        "later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: {p}) or their keys; this set has {roots}: give `create` on every later card of this set these flags, as printed: `{values} --grown none`, and `mr lost-or-stolen` on this set the same flags"
    )
}

/// The one `mr child …` command of a printed line `line` (the text inside
/// its backtick pair that begins "mr child "), split, `mr` left out, and
/// MR1_CARD filled with `card`: run what you print.
fn printed_child(line: &str, card: &[String]) -> Vec<String> {
    let spans: Vec<&str> = line
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr child "))
        .collect();
    assert_eq!(spans.len(), 1, "one `mr child …` in:\n{line}");
    let mut w = crate::fj1_common::shell_words(spans[0]);
    assert_eq!(w.remove(0), "mr", "{line}");
    crate::fj1_common::fill(&w, &[("MR1_CARD", card.to_vec())])
}

/// Root `n`'s plate (its ms1 string) as the run printed it on stderr.
fn root_plate_of(o: &Output, n: usize) -> String {
    let head = format!("root {n}'s plate: engrave this ms1 string:");
    err(o)
        .lines()
        .find_map(|l| l.split_once(&head).map(|(_, x)| x.trim().to_owned()))
        .unwrap_or_else(|| panic!("no {head:?} in:\n{}", err(o)))
}

/// The one note of `notes` that begins `head` and holds `part`, as the run
/// printed it.
#[track_caller]
fn printed_note(notes: &[String], head: &str, part: &str) -> String {
    let v: Vec<&String> = notes
        .iter()
        .filter(|l| l.starts_with(head) && l.contains(part))
        .collect();
    assert_eq!(
        v.len(),
        1,
        "one note {head:?} … {part:?}:\n{}",
        notes.join("\n")
    );
    v[0].clone()
}

/// The T8 note of root `n`, as printed.
fn t8_note(notes: &[String], n: usize) -> String {
    printed_note(
        notes,
        &format!("on the offline computer, with root {n} read from its plate"),
        "",
    )
}

/// The rehearsal note of root `n`, as printed.
fn rehearsal_note(notes: &[String], n: usize) -> String {
    printed_note(
        notes,
        "rehearse yearly, on the offline computer:",
        &format!("typing root {n}'s plate"),
    )
}

/// Runs the printed `mr child --check` of `line` on the run `o`'s card,
/// root `n`'s plate typed at its prompt with passphrase `pass`: exit 0.
#[track_caller]
fn run_check(o: &Output, line: &str, n: usize, pass: &str) {
    let args = printed_child(line, &crate::m13a_common::card_strings(o));
    let r = run_with_stdin(
        &args,
        &format!("{}\n\n{pass}\n{pass}\n", root_plate_of(o, n)),
    );
    code(&r, 0);
}

/// Spec §7 `create` *Root mode: kits*: the key-source gloss for letter `l`.
fn key_source_gloss(l: char, p: &str) -> String {
    format!(
        "the ms1 plate of {l}, or the plate of the root that made it (its words: `mr child` on the offline computer, the plate typed at its prompt; {})",
        p
    )
}

/// Spec §7 `create` *Root mode: kits*: the second card copy's kit line.
const SECOND_COPY: &str = "a second copy of this card: at the extras' place, apart from the card kept with these notes and from every root plate";

/// Spec §7 `create` *Root mode: kits*.
const EXPORT_NO_PASSPHRASE: &str = "export each root child's key with no passphrase";

/// Spec §7 `create` *Root mode: kits*: the one-root report line, root `n`.
fn one_root_line(n: usize) -> String {
    format!(
        "every seed of yours on this card comes from root {n}: whoever holds its plate and passphrase spends every shape, every hot wallet of these seeds included; keep it as you would keep all your seeds together, in your kit at a place apart from the card and from the first card's notes, which stay with a card copy"
    )
}

/// Spec §5c *Root mode*: the passphrase line, root `n`.
fn passphrase_line(n: usize) -> String {
    format!(
        "if root {n} has a passphrase, it is your secret alone; no heir needs it (an heir needs only the passphrase their own seed was given, if any); with the root plate it spends every shape at once; keep it apart from every plate and every kit"
    )
}

/// Spec §7 re-mint lines: the first line of a `--root` creator's sheet.
const REMINT_FIRST_ROOT: &str = "a re-mint replaces only the card: check its digest, then keep your kit exactly as the first card's notes list it; engrave nothing else this run names: no ms1 plate of a root child (the root plate stands in for them) and no new extra plate (the first card's extras stay at the extras' place)";

/// Spec §7 re-mint lines: the first line of every other sheet.
const REMINT_FIRST_OTHER: &str =
    "a re-mint replaces only the card: check its digest; engrave nothing else this run names";

/// Spec §7 re-mint lines: a root child's seat source, root `n`, letter `l`,
/// on `net`, exported at `path`.
fn child_source(n: usize, net: &str, l: char, path: &str, p: &str) -> String {
    format!(
        "child of root {n}: words from `mr child --network {net} --letters {l}` on the offline computer, the root plate typed at its prompt, given in `--seeds`; key: the seat's extra plate, or a signer loaded with those words (no passphrase), exported at {path}; {}",
        p
    )
}

/// Spec §7 re-mint lines: the mismatch line.
fn mismatch_line(net: &str, base: u32, p: &str) -> String {
    format!(
        "if the digest differs or `create` refuses a child's words: never drop the seed, and wipe nothing before the digest matches; for the words `mr child` printed (`mr child`, on the offline computer, and its prompt are where the root's passphrase is typed, never `create`: these words carry none): if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys; this re-mint's network is {net}, base index {base}; {}",
        p
    )
}

// ---- runs and readers --------------------------------------------------------

/// `create` of `j` on `network` (keys from the roots' children made with
/// `pass`), `--root -` per root, the roots typed with `pass`, then `after`.
fn run_after(j: &Journey, network: &str, pass: &str, after: &str) -> Output {
    let stdin = format!("{}{after}", j.stdin(&vec![pass; j.roots.len()]));
    run_with_stdin(&j.create_args(network, true), &stdin)
}

/// `j` with its keys made from the roots' children (passphrase `pass`), run
/// on mainnet.
fn run_main(mut j: Journey, pass: &str) -> Output {
    j.keys_from_children(Network::Main, pass);
    let o = run_after(&j, "main", pass, "");
    code(&o, 0);
    o
}

/// The lines of kit `name`'s block of stdout: from `kit <name> (` to the
/// next line that does not start with a space.
fn block(o: &Output, name: &str) -> Vec<String> {
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name} in:\n{text}"));
    ls[at..]
        .iter()
        .enumerate()
        .take_while(|(i, l)| *i == 0 || l.starts_with(' '))
        .map(|(_, l)| (*l).to_owned())
        .collect()
}

/// Kit `name`'s notes (the block's four-space lines after `  notes:`).
fn notes(o: &Output, name: &str) -> Vec<String> {
    let b = block(o, name);
    let at = b
        .iter()
        .position(|l| l == "  notes:")
        .unwrap_or_else(|| panic!("no notes in {b:?}"));
    b[at + 1..]
        .iter()
        .map(|l| l.strip_prefix("    ").unwrap_or(l).to_owned())
        .collect()
}

/// Kit `name`'s bag sheet lines.
fn sheet(o: &Output, name: &str) -> Vec<String> {
    block(o, name)
        .iter()
        .filter_map(|l| l.strip_prefix("  sheet in the bag: "))
        .map(str::to_owned)
        .collect()
}

#[track_caller]
fn has_note(notes: &[String], want: &str) {
    assert!(
        notes.iter().any(|n| n == want),
        "no note equals:\n{want}\n--- notes:\n{}",
        notes.join("\n")
    );
}

#[track_caller]
fn lacks_note(notes: &[String], needle: &str) {
    assert!(
        !notes.iter().any(|n| n.contains(needle)),
        "a note holds {needle:?}:\n{}",
        notes.join("\n")
    );
}

/// The `set id` of the run's kit lines.
fn set_id_of(o: &Output) -> String {
    out(o)
        .lines()
        .find_map(|l| l.trim().strip_prefix("set id "))
        .expect("a set id line")
        .to_owned()
}

fn entropy_of(r: &FixtureRoot) -> zeroize::Zeroizing<[u8; 32]> {
    read_root(1, r.words).expect("a fixture root")
}

/// The BIP-85 index root `r` (read with `pass`) gives letter `l` on `net`.
fn index_of(r: &FixtureRoot, pass: &str, net: Network, l: char) -> u32 {
    let x = root_master(&entropy_of(r), pass).expect("master");
    let n = l as u8 - b'A';
    assert!(r.mask & (1 << (15 - n)) != 0, "a mask letter");
    mr_codec::bip85::grown(&x, coin(net), n)
        .expect("walk 2b")
        .index
}

/// Spec 3.4 (W-14 stage 3): the first-card index line of root `n`, every
/// letter of the plate grown and named on it.
fn index_line(n: usize, r: &FixtureRoot, pass: &str, net: Network) -> String {
    let parts: Vec<String> = r
        .letters
        .chars()
        .map(|l| {
            format!(
                "{l} (index {}, named on the plate)",
                index_of(r, pass, net, l)
            )
        })
        .collect();
    let names: Vec<String> = r.letters.chars().map(String::from).collect();
    let (last, head) = names.split_last().expect("a letter");
    let named = if head.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", head.join(", "))
    };
    format!(
        "root {n}: its plate names letters {named}; it has grown letters {} (BIP-85 BIP-39 application, English, 24 words, from the root's words and root {n}'s passphrase, typed from memory, none if it has none; it is written in no kit)",
        parts.join(", ")
    )
}

/// A creator-only `--root` run (SF12-I1): seven seats, every one the
/// creator's, root FX2 {B … H}.
fn creator_only() -> Journey {
    Journey {
        template: "wsh(multi(4,@0,@1,@2,@3,@4,@5,@6))".into(),
        shapes_file: None,
        roots: vec![&FX2],
        roles: vec!["alice=creator:B,C,D,E,F,G,H".into()],
        seat_map: "B,C,D,E,F,G,H".into(),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

// ---- the root plate note (7b) and the restore note ------------------------------

#[test]
fn fi_kits_creator_root_plate_note_no_restore_note() {
    let restore = ptr("Restoring from the root plate");
    // Spec §5c: "the creator's kit carries the restore note only when it
    // holds another ms1 plate … and always carries the root-plate note in
    // its place or beside it". J1: Alice's seeds are B and D, both made by
    // root 1, so her only ms1 string is the root plate.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &root_plate_note(1, &restore));
    has_note(&n, &root_plate_note(1, &restore));
    for l in &n {
        assert!(
            !l.starts_with(RESTORE_NOTE_HEAD),
            "the creator's notes hold the ms1 restore note: {l}"
        );
    }
}

#[test]
fn fi_kits_creator_with_a_non_root_seed_carries_both_notes() {
    let restore = ptr("Restoring from the root plate");
    // J1c (SB4-I1): Alice also lists C, a seed no root made, so her kit
    // holds an ms1 plate of C and carries the restore note beside the
    // root-plate note.
    let o = run_main(root_fixtures::j1c(), "");
    let n = notes(&o, "alice");
    has_note(&n, &root_plate_note(1, &restore));
    assert!(
        n.iter().any(|l| l.starts_with(RESTORE_NOTE_HEAD)),
        "no ms1 restore note in the creator's notes:\n{}",
        n.join("\n")
    );
    // Her ms1 plates are the seed C alone.
    assert!(
        block(&o, "alice")
            .iter()
            .any(|l| l == "  ms1 plates: seed C"),
        "{}",
        out(&o)
    );
}

#[test]
fn fi_kits_heir_keeps_the_restore_note() {
    // Spec §5c: "Bob's and every other kit are unchanged (an heir who holds
    // his own ms1 plate keeps the restore note)": and he carries no
    // root-plate note.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "bob");
    assert!(
        n.iter().any(|l| l.starts_with(RESTORE_NOTE_HEAD)),
        "{}",
        n.join("\n")
    );
    lacks_note(&n, "is an ms1 string but is no signer's seed");
}

#[test]
fn fi_kits_root_plate_note_two_moved_sentences() {
    let restore = ptr("Restoring from the root plate");
    // Spec §5c (ruled, owner, 2026-10-07 21:43 UTC): the label's last two
    // sentences moved to the root-plate note: "A wallet that reads root <n>'s
    // plate at standard paths shows nothing: never judge it worthless from
    // that. Never give it to `create` after this first card's sitting (…)".
    // The whole note is the same with and without a passphrase and with and
    // without `--root-label-set-id`.
    let want = root_plate_note(1, &restore);
    for pass in ["", "pw"] {
        for flag in [false, true] {
            let mut j = root_fixtures::j1();
            if flag {
                j.extra_args = vec!["--root-label-set-id".into()];
            }
            let o = run_main(j, pass);
            let n = notes(&o, "alice");
            assert_text(&n.join("\n"), &want);
            has_note(&n, &want);
        }
    }
    assert!(want.contains("Never give it to `create` after this first card's sitting"));
    // The sentences left the default label.
    assert!(!DEFAULT_LABEL.contains("Never give it"));
    // Two roots (J3b): one note each, by number.
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    has_note(&n, &root_plate_note(1, &restore));
    has_note(&n, &root_plate_note(2, &restore));
}

// ---- the plates' prints and the mint lines -------------------------------------

#[test]
fn fi_kits_root_made_plate_line_and_mint_lines_end_with_ctrl_d() {
    // Spec §5c: a root-made seed's plate is printed by `create` as an ms1
    // string (no mint line); "an ms1 plate of a seed no root made … keeps its
    // mint line, which gains its end of input".
    let o = run_main(root_fixtures::j1c(), "");
    let all = format!("{}{}", out(&o), err(&o));
    // Bob's D: the ms1 string, no mint line.
    assert!(
        err(&o).contains("kit bob, ms1 plate of D: engrave this ms1 string: ms1"),
        "{}",
        err(&o)
    );
    assert!(
        !all.contains("kit bob, ms1 plate of seed D: to mint it"),
        "{all}"
    );
    // Alice's C (no root made it): the mint line with its end of input.
    let want = "kit alice, ms1 plate of seed C: to mint it, run `ms encode --phrase -`, type seed C's words on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; they are not printed here)";
    assert!(out(&o).lines().any(|l| l == want), "{}", out(&o));
}

#[test]
fn fi_kits_root_plate_default_label_byte_exact() {
    // Spec §5c: "the default label is exactly "may hold funds at nonstandard
    // derivation paths; keep it; never load it on a signer or online
    // device". It never says the plate is a root or a seed-set backup, names
    // no `mr` verb, carries no root number, letter or set id, and reads the
    // same with or without a passphrase; so two roots' plates carry the same
    // label".
    let mut labels = Vec::new();
    for (j, pass) in [
        (root_fixtures::j1(), ""),
        (root_fixtures::j1(), "pw"),
        (root_fixtures::j3b(), ""),
    ] {
        let o = run_main(j, pass);
        let ls: Vec<String> = out(&o)
            .lines()
            .filter(|l| l.starts_with("kit alice: label root "))
            .map(str::to_owned)
            .collect();
        assert!(!ls.is_empty(), "{}", out(&o));
        for (i, l) in ls.iter().enumerate() {
            assert_eq!(
                l,
                &format!(
                    "kit alice: label root {}'s plate \"{DEFAULT_LABEL}\"",
                    i + 1
                )
            );
        }
        let sid = set_id_of(&o);
        assert!(!DEFAULT_LABEL.contains(&sid));
        labels.push(ls.len());
    }
    // Two roots, two label lines.
    assert_eq!(labels, vec![1, 1, 2]);
    for w in ["root", "seed set", "mr ", "letter"] {
        assert!(!DEFAULT_LABEL.contains(w), "{w}");
    }
}

#[test]
fn fi_kits_root_plate_plain_label_with_set_id() {
    let stored = ptr("Where each item is stored");
    // Spec §5c: with `--root-label-set-id` the plain label replaces the
    // default, set id and all; the offline-guessing note gains its
    // labelled-plate sentence (RF11-I1).
    let mut j = root_fixtures::j1();
    j.extra_args = vec!["--root-label-set-id".into()];
    let o = run_main(j, "");
    let sid = set_id_of(&o);
    let want = format!(
        "kit alice: label root 1's plate \"{}\"",
        plain_label(1, &sid)
    );
    assert!(out(&o).lines().any(|l| l == want), "{}", out(&o));
    assert!(
        !out(&o).contains(&format!("label root 1's plate \"{DEFAULT_LABEL}\"")),
        "{}",
        out(&o)
    );
    let n = notes(&o, "alice");
    has_note(&n, &offline_guessing(1, true, &stored));
}

// ---- the notes' own lines ---------------------------------------------------------

#[test]
fn fi_kits_offline_guessing_note() {
    let stored = ptr("Where each item is stored");
    // Spec §7 `create` *Root mode: kits*: the offline-guessing note counts a
    // root as filling every seat its children fill, one per root.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &offline_guessing(1, false, &stored));
    has_note(&n, &offline_guessing(1, false, &stored));
    lacks_note(&n, "this run put the set id on root");
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    has_note(&n, &offline_guessing(1, false, &stored));
    has_note(&n, &offline_guessing(2, false, &stored));
}

#[test]
fn fi_kits_layout_note() {
    let passphrase_sec = ptr("Choosing a root passphrase");
    // Spec §5c: the kit note (the layout note) says "if root <n> has a
    // passphrase: never write it, … keep any such note with the passphrase
    // itself, never in a kit; <the procedure pointer "Choosing a root
    // passphrase">".
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &layout_note(1, &passphrase_sec));
    has_note(&n, &layout_note(1, &passphrase_sec));
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    has_note(&n, &layout_note(1, &passphrase_sec));
    has_note(&n, &layout_note(2, &passphrase_sec));
}

#[test]
fn fi_kits_passphrase_line() {
    // Spec §5c: "`create` prints a line about it on its own (the passphrase
    // line) … (worded conditionally and printed in every `--root` run)";
    // "a text that needs it (the index line, the yearly rehearsal line, and
    // the procedures) says to type it from memory". The line is in the
    // report, outside every kit, once per root; the kit lines that name the
    // passphrase say "from memory".
    for (j, roots) in [(root_fixtures::j1(), 1), (root_fixtures::j3b(), 2)] {
        let o = run_main(j, "");
        let text = out(&o);
        for n in 1..=roots {
            assert_eq!(
                text.lines().filter(|l| *l == passphrase_line(n)).count(),
                1,
                "{text}"
            );
            assert!(!notes(&o, "alice").iter().any(|l| *l == passphrase_line(n)));
            assert!(
                notes(&o, "alice")
                    .iter()
                    .any(|l| l.starts_with(&format!("root {n}: "))
                        && l.contains(&format!(
                            "root {n}'s passphrase, typed from memory, none if it has none"
                        ))),
                "{text}"
            );
        }
    }
}

#[test]
fn fi_kits_index_line() {
    // Spec §7 `create` *Root mode: kits*: "root <n> made letters <L> (BIP-85
    // BIP-39 application, English, 24 words, index <i>, from the root's words
    // and root <n>'s passphrase, typed from memory, none if it has none; it
    // is written in no kit), …": the index moves with the passphrase.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    has_note(&n, &index_line(1, &FX1, "", Network::Main));
    let o = run_main(root_fixtures::j1(), "pw");
    let n = notes(&o, "alice");
    has_note(&n, &index_line(1, &FX1, "pw", Network::Main));
    assert_ne!(
        index_line(1, &FX1, "", Network::Main),
        index_line(1, &FX1, "pw", Network::Main)
    );
    // Two roots: a line each, by root number and its own letters.
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    has_note(&n, &index_line(1, &root_fixtures::FX3, "", Network::Main));
    has_note(&n, &index_line(2, &root_fixtures::FX4, "", Network::Main));
}

#[test]
fn fi_kits_root_rehearsal_line() {
    let rehearsing = ptr("Rehearsing the root");
    // Spec §7 `create` *Root mode: kits*: the root rehearsal line, its
    // `--letters` T8's for that root (W-14 stage 1), ending with the wipe
    // line after its pointer.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let one = root_rehearsal(1, "main", "B,D", &rehearsing);
    assert_text(&n.join("\n"), &one);
    has_note(&n, &one);
    for w in [
        "keep every signer, wipe none of them",
        "deposit nothing more",
    ] {
        assert!(one.contains(w));
    }
    // Run what you print: MR1_CARD the card's strings, root 1's plate at its
    // prompt: exit 0.
    run_check(&o, &rehearsal_note(&n, 1), 1, "");
    // J3b: root 1 FX3 {B, C, D, G, H}, root 2 FX4 {E, F}.
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    for (k, letters) in [(1, "B,C,D,G,H"), (2, "E,F")] {
        has_note(&n, &root_rehearsal(k, "main", letters, &rehearsing));
        run_check(&o, &rehearsal_note(&n, k), k, "");
    }
}

#[test]
fn fi_kits_creator_notes_t8_destroy_history_off_wipe_lines() {
    let day0 = ptr("When a day-0 check fails");
    // Spec §7 `create` *Root mode: kits*: the first card's kit notes carry
    // the one-root print, the T8 line, "export each root child's key with no
    // passphrase", the history-off line, the wipe line and the destroy line,
    // each from its one constant; the history-off line stands "in the notes
    // before the first `mr child` line" (§5c).
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let destroy = format!("{DESTROY_LINE_BODY}{}", ptr("The first sitting"));
    for want in [
        one_root_line(1),
        t8_line(1, "main", "B,D", &day0),
        EXPORT_NO_PASSPHRASE.to_owned(),
        HISTORY_OFF_LINE.to_owned(),
        WIPE_LINE.to_owned(),
        destroy,
    ] {
        has_note(&n, &want);
    }
    let at = |want: &str| {
        n.iter()
            .position(|l| l == want)
            .unwrap_or_else(|| panic!("missing {want}"))
    };
    let first_child = n
        .iter()
        .position(|l| l.contains("`mr child"))
        .expect("an `mr child` line");
    assert!(at(HISTORY_OFF_LINE) < first_child, "{}", n.join("\n"));
    // Run what you print: the notes' T8 command, root 1's plate: exit 0.
    run_check(&o, &t8_note(&n, 1), 1, "");
    // Two roots: one T8 line each, each with its root's letters.
    let o = run_main(root_fixtures::j3b(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &t8_line(2, "main", "E,F", &day0));
    for (k, letters) in [(1, "B,C,D,G,H"), (2, "E,F")] {
        has_note(&n, &t8_line(k, "main", letters, &day0));
        run_check(&o, &t8_note(&n, k), k, "");
    }
    // The heir's kit holds none of the creator's root lines.
    // (Bob's kit holds an ms1 plate, so it carries the seed rehearsal line,
    // whose "(never a root plate: the root's check is `mr child --check`)"
    // clause prints in every kit of a `--root` run: spec §7 `create` *Root
    // mode: kits*, FI-10.)
    let b: Vec<String> = notes(&o, "bob")
        .into_iter()
        .filter(|l| !l.starts_with("if a seed in this kit"))
        .collect();
    lacks_note(&b, "mr child");
    lacks_note(&b, "destroy nothing until T8");
}

#[test]
fn fi_kits_j11_line_own_letters_only() {
    let restore = ptr("Restoring from the root plate");
    // Spec §7 `create` *Root mode: kits*: the J11 line, "with `--letters`
    // filled with the creator's own letters only (her role's root-made
    // letters less every heir's, so heirs' words are never printed)".
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &j11_line("main", "B", &restore));
    has_note(&n, &j11_line("main", "B", &restore));
    // J3: Alice lists B … H, Bob has D and Carol G.
    let o = run_main(root_fixtures::j3(), "");
    let n = notes(&o, "alice");
    assert_text(&n.join("\n"), &j11_line("main", "B,C,E,F,H", &restore));
    has_note(&n, &j11_line("main", "B,C,E,F,H", &restore));
    // Never in an heir's kit.
    lacks_note(&notes(&o, "bob"), "your restore line");
}

#[test]
fn fi_kits_later_card_line() {
    let restore = ptr("Restoring from the root plate");
    // Spec §7 `create` *Root mode: kits* (W-14 stage 1, §5e *The
    // later-card line on every card*): the one later-card line, one root
    // with its mask letters (J1's FX1 {B, D}: `--root-letters B,D --grown
    // none`), then AT31 (spec §5e *T12*) on the next line.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let want = later_card_line(&restore, "1 root", "--root-letters B,D");
    assert_text(&n.join("\n"), &want);
    let at: Vec<usize> = n
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == want)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 1, "{}", n.join("\n"));
    assert_eq!(
        n.get(at[0] + 1).map(String::as_str),
        Some(
            "later cards of this set keep fingerprints: `mr child` checks nothing without them, and the move check (T21) cannot pass"
        ),
        "{}",
        n.join("\n")
    );
    lacks_note(&notes(&o, "bob"), "later cards are addenda or successors");
    lacks_note(
        &notes(&o, "bob"),
        "later cards of this set keep fingerprints",
    );
}

#[test]
fn fi_kits_key_source_gloss() {
    let restore = ptr("Restoring from the root plate");
    // Spec §7 `create` *Root mode: kits*: "Wherever a print in the creator's
    // kit names a creator's seed as a key source it says (the key-source
    // gloss) "the ms1 plate of <L>, or the plate of the root that made it
    // (its words: `mr child` on the offline computer, the plate typed at its
    // prompt; <the procedure pointer "Restoring from the root plate">)"".
    // The creator's bag-step line names her seeds as the source of the mk1
    // plates she mints again for Bob's bag.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let bag = n
        .iter()
        .find(|l| l.starts_with("heir bob's bag: "))
        .expect("the bag-step line");
    assert_text(bag, &key_source_gloss('B', &restore));
    assert_text(bag, &key_source_gloss('D', &restore));
    // A non-root seed of hers keeps the plain plate (J1c's C).
    let o = run_main(root_fixtures::j1c(), "");
    let n = notes(&o, "alice");
    let bag = n
        .iter()
        .find(|l| l.starts_with("heir bob's bag: "))
        .expect("the bag-step line");
    assert_text(bag, &key_source_gloss('B', &restore));
    assert!(!bag.contains(&key_source_gloss('C', &restore)), "{bag}");
    // A run without `--root` is unchanged.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    let n = notes(&o, "alice");
    let bag = n
        .iter()
        .find(|l| l.starts_with("heir bob's bag: "))
        .expect("the bag-step line");
    assert!(!bag.contains("the plate of the root that made it"), "{bag}");
}

// ---- the extras' place, the second card copy, the heir's plate line -------------------

#[test]
fn fi_kits_second_card_copy_line() {
    // Spec §5c / §7: "A second card copy goes to the extras' place (a run
    // that mints no extras has a seat whose seed is a co-signer's or an
    // heir's, whose kit holds a card copy too)". A creator-only run (SF12-I1)
    // and J1 (Alice lists every seat) mint extras and carry the line; J2
    // (co-signers' seats) mints none and does not.
    for j in [creator_only(), root_fixtures::j1()] {
        let o = run_main(j, "");
        has_note(&notes(&o, "alice"), SECOND_COPY);
    }
    let o = run_main(root_fixtures::j2('C'), "");
    lacks_note(&notes(&o, "alice"), "a second copy of this card");
    // Never in a run without `--root`.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    lacks_note(&notes(&o, "alice"), "a second copy of this card");
}

#[test]
fn fi_kits_extras_place_storage_and_labels() {
    // Spec §7 `create` *Root mode: kits*: "in a `--root` run every extra
    // plate goes to the extras' place … the storage line reads "store it at
    // the extras' place, apart from every root plate and every ms1 plate of
    // yours", the label "extra plate, set <id>, seat @j, seed <L> (root <n>'s
    // child), sc:<x>: keep away from root <n>'s plate" (or ", seed <L>" for a
    // seed of hers), and the per-seed "if an ms1 plate is lost" lines name
    // "the extras' place"".
    let o = run_main(root_fixtures::j1c(), "");
    let text = out(&o);
    let sid = set_id_of(&o);
    let label_of = |seat: usize, seed: char, tail: &str, away: &str| -> String {
        let head = format!("extra plate, set {sid}, seat @{seat}, seed {seed}{tail}, sc:");
        let line = text
            .lines()
            .find(|l| l.starts_with(&head))
            .unwrap_or_else(|| panic!("no label {head} in:\n{text}"));
        let rest = &line[head.len()..];
        let (sc, tail) = rest.split_once(": ").expect("a label tail");
        assert_eq!(tail, away, "{line}");
        assert_eq!(sc.len(), 39, "{sc}");
        line.to_owned()
    };
    label_of(0, 'B', " (root 1's child)", "keep away from root 1's plate");
    label_of(1, 'D', " (root 1's child)", "keep away from root 1's plate");
    // Her own C (no root made it): ", seed C" alone.
    label_of(2, 'C', "", "keep away from seed C");
    for (seat, seed) in [(0, 'B'), (1, 'D'), (2, 'C')] {
        let want = format!(
            "extra mk1 plate for seat @{seat} (seed {seed}): store it at the extras' place, apart from every root plate and every ms1 plate of yours"
        );
        assert!(text.lines().any(|l| l == want), "{want}\n{text}");
    }
    assert!(
        !text.contains("store it with the creator's copy of seed"),
        "{text}"
    );
    // The per-seed lines.
    let n = notes(&o, "alice");
    for (seed, seat) in [('B', 0), ('D', 1), ('C', 2)] {
        has_note(&n, &format!("seed {seed}: @{seat}'s at the extras' place"));
    }
    assert!(
        !n.iter()
            .any(|l| l.starts_with("seed ") && l.contains("'s with ")),
        "{}",
        n.join("\n")
    );
}

#[test]
fn fi_kits_heir_plate_line_no_passphrase() {
    // Spec §7 `create` *Root mode: kits*: an heir's kit holds the heir's
    // child's own ms1 plate, "its line "for <name>'s kit: letter <L>, no
    // passphrase"; the plate carries no passphrase mark": the same with and
    // without a root passphrase, for each heir.
    for pass in ["", "pw"] {
        let o = run_main(root_fixtures::j1(), pass);
        assert!(
            out(&o)
                .lines()
                .any(|l| l == "for bob's kit: letter D, no passphrase"),
            "{}",
            out(&o)
        );
        assert!(!out(&o).contains("for alice's kit"), "{}", out(&o));
    }
    let o = run_main(root_fixtures::j3(), "");
    for want in [
        "for bob's kit: letter D, no passphrase",
        "for carol's kit: letter G, no passphrase",
    ] {
        assert!(out(&o).lines().any(|l| l == want), "{}", out(&o));
    }
}

// ---- the passphrase, in no kit ---------------------------------------------------

#[test]
fn fi_kits_named_lines_identical_with_and_without_passphrase() {
    let restore = ptr("Restoring from the root plate");
    let stored = ptr("Where each item is stored");
    let passphrase_sec = ptr("Choosing a root passphrase");
    let rehearsing = ptr("Rehearsing the root");
    // Spec §5c *No text mentions whether a passphrase exists*: "the
    // passphrase line, the layout note, the offline-guessing note, the index
    // line and the root rehearsal line" print in every `--root` run; the
    // values differ, the wording does not. The same fixture root with and
    // without a passphrase: the passphrase line, layout note, offline-guessing
    // note, root-plate note, root rehearsal line and the root-plate label are
    // byte-identical, and the index line differs.
    let bare = run_main(root_fixtures::j1(), "");
    let with = run_main(root_fixtures::j1(), "pw");
    let (nb, nw) = (notes(&bare, "alice"), notes(&with, "alice"));
    for want in [
        layout_note(1, &passphrase_sec),
        offline_guessing(1, false, &stored),
        root_plate_note(1, &restore),
        root_rehearsal(1, "main", "B,D", &rehearsing),
    ] {
        has_note(&nb, &want);
        has_note(&nw, &want);
    }
    // Run what you print: the rehearsal line's command on each run's card,
    // root 1's plate with the run's passphrase: exit 0 on both.
    run_check(&bare, &rehearsal_note(&nb, 1), 1, "");
    run_check(&with, &rehearsal_note(&nw, 1), 1, "pw");
    for o in [&bare, &with] {
        assert!(
            out(o).lines().any(|l| l == passphrase_line(1)),
            "{}",
            out(o)
        );
        assert!(
            out(o)
                .lines()
                .any(|l| l == format!("kit alice: label root 1's plate \"{DEFAULT_LABEL}\"")),
            "{}",
            out(o)
        );
    }
    has_note(&nb, &index_line(1, &FX1, "", Network::Main));
    has_note(&nw, &index_line(1, &FX1, "pw", Network::Main));
    assert_ne!(
        nb.iter().find(|l| l.starts_with("root 1: ")),
        nw.iter().find(|l| l.starts_with("root 1: "))
    );
}

#[test]
fn fi_kits_no_passphrase_in_any_kit_output() {
    let stored = ptr("Where each item is stored");
    let passphrase_sec = ptr("Choosing a root passphrase");
    // Spec §5c *A passphrase lives apart*: "no passphrase `mr` takes … is
    // ever printed into, written on or recorded in any kit, kit note, label,
    // bag sheet or report".
    let secret = "correct horse battery staple";
    let mut j = root_fixtures::j1();
    j.extra_args = vec!["--root-label-set-id".into()];
    let o = run_main(j, secret);
    let all = format!("{}{}", out(&o), err(&o));
    assert!(!all.contains(secret), "{all}");
    for part in ["correct horse", "battery staple"] {
        assert!(!all.contains(part), "{part}");
    }
    // The notes that name the passphrase are there (so the check can fail).
    let n = notes(&o, "alice");
    has_note(&n, &layout_note(1, &passphrase_sec));
    has_note(&n, &offline_guessing(1, true, &stored));
    assert!(n.iter().any(|l| l.starts_with("root 1: ")));
    for l in sheet(&o, "bob") {
        assert!(!l.contains(secret), "{l}");
    }
}

// ---- the re-mint sheet (spec §7, fold I) ------------------------------------------------

/// J4 made without `--root`: the hot child's parent B given in `--seeds`
/// (its words from the root's chain), the keys the signers'.
fn run_j4_without_root() -> Output {
    let mut j = root_fixtures::j4();
    j.keys_from_children(Network::Main, "");
    let b = root_fixtures::child_seed(&FX1, 'B', Network::Main, "", "");
    j.extra_args.push("--seeds".into());
    j.extra_args.push(b.words_text().to_string());
    run_with_stdin(&j.create_args("main", false), "Alice's phone\n")
}

/// The shapes-file lines of a sheet: after the header, the entries that are
/// empty or start with two spaces, the two spaces removed.
fn shapes_file_of(lines: &[String]) -> String {
    let head =
        "the shapes file, in full, every block verbatim (give it to `create` as `--shapes FILE`):";
    let at = lines
        .iter()
        .position(|l| l == head)
        .unwrap_or_else(|| panic!("no shapes file in:\n{}", lines.join("\n")));
    let mut out = String::new();
    for l in &lines[at + 1..] {
        let t = l.trim_end();
        if t.is_empty() {
            out.push('\n');
        } else if let Some(r) = l.strip_prefix("  ") {
            out.push_str(r);
            out.push('\n');
        } else {
            break;
        }
    }
    out
}

#[test]
fn fi_kits_remint_sheet_shapes_file_room_and_seat_map_hot() {
    // Spec §7 re-mint lines: "the re-mint sheet carries every input of the
    // run: the template or the shapes file printed in full (every block
    // verbatim) and `--room` when not the default, the roles as given, the
    // seat map as given (`--seat-map B,D,hot` where a seat is the hot seat),
    // and per seat its letter and its key's source". J4.
    let mut j = root_fixtures::j4();
    j.keys_from_children(Network::Main, "");
    let o = run_after(&j, "main", "", "Alice's phone\n");
    code(&o, 0);
    let file = j.shapes_file.clone().expect("J4's shapes file");
    for who in ["alice", "bob"] {
        // Alice's notes hold the sheet; Bob's is in his sealed bag.
        let lines = if who == "alice" {
            notes(&o, who)
        } else {
            sheet(&o, who)
        };
        assert_eq!(shapes_file_of(&lines), file, "{who}:\n{}", lines.join("\n"));
        let all = lines.join("\n");
        // Bob does not hold the hot child's parent seed: his sheet gives the
        // hot seat its letter (errata E-PRT-1).
        let map = "`--seat-map B,D,hot`";
        assert_eq!(all.contains(map), who == "alice", "{who}:\n{all}");
        assert!(all.contains("`--seat-map B,D,"), "{who}:\n{all}");
        assert!(!all.contains("`--room"), "{who}:\n{all}");
        // The parent B fills @0, so alice keeps it, and lists the former hot
        // seat's letter in Bob's lines.
        let creator = if who == "alice" {
            "`--role alice=creator:B,D`"
        } else {
            "`--role alice=creator:B,D,"
        };
        assert!(
            all.contains(creator) && all.contains("`--role bob=heir:D`"),
            "{who}:\n{all}"
        );
        // The template is the file, not a second input.
        assert!(!all.contains("the template ("), "{who}:\n{all}");
    }
    let alice = notes(&o, "alice").join("\n");
    assert!(alice.contains("`--hot-child B:24`"), "{alice}");
    assert!(alice.contains("`--first-hot-child B`"), "{alice}");
    // `--room` is printed when it is not the default.
    let mut j = root_fixtures::j1();
    j.extra_args = vec!["--room".into(), "20".into()];
    let o = run_main(j, "");
    assert!(notes(&o, "alice").join("\n").contains("`--room 20`"));
    // A card made with `--shapes` and no `--root` carries the file as well.
    let o = run_j4_without_root();
    code(&o, 0);
    assert_eq!(shapes_file_of(&notes(&o, "alice")), file);
}

#[test]
fn fi_kits_remint_first_line_root_and_non_root() {
    // Spec §7 re-mint lines: the creator's sheet of a `--root` card starts
    // "a re-mint replaces only the card: check its digest, then keep your kit
    // exactly as the first card's notes list it; …"; "every other sheet's
    // first line is "a re-mint replaces only the card: check its digest;
    // engrave nothing else this run names"" (Bob's bag sheet, an open heir's
    // or a co-signer's kit, a shapes card without `--root`). J12.
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let at = n
        .iter()
        .position(|l| l == REMINT_FIRST_ROOT)
        .unwrap_or_else(|| panic!("no root first line:\n{}", n.join("\n")));
    assert!(
        n[at + 1].starts_with("to re-mint this card if it is lost"),
        "{}",
        n[at + 1]
    );
    assert!(!REMINT_FIRST_OTHER.contains("the root plate"));
    let s = sheet(&o, "bob");
    assert_eq!(
        s.first().map(String::as_str),
        Some(REMINT_FIRST_OTHER),
        "{s:?}"
    );
    assert!(
        !s.iter().any(|l| l.contains("root plate")),
        "{}",
        s.join("\n")
    );
    // A co-signer's kit (J2): the other form in its notes.
    let o = run_main(root_fixtures::j2('C'), "");
    let n = notes(&o, "dan");
    has_note(&n, REMINT_FIRST_OTHER);
    lacks_note(&n, "the root plate stands in for them");
    // A shapes card made without `--root`: the other form, in Alice's notes.
    let o = run_j4_without_root();
    code(&o, 0);
    let n = notes(&o, "alice");
    has_note(&n, REMINT_FIRST_OTHER);
    lacks_note(&n, "the root plate stands in for them");
    // A one-template card without `--root` keeps today's sheet.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    let n = notes(&o, "alice");
    lacks_note(&n, "a re-mint replaces only the card");
}

#[test]
fn fi_kits_remint_child_source_and_other_kits_mk1() {
    let remint = ptr("Re-minting a lost card");
    // Spec §7 re-mint lines: "A root child's seat's source, in the creator's
    // kit notes only: "child of root <n>: words from `mr child --network
    // <net> --letters <L>` on the offline computer, …; <the procedure pointer
    // "Re-minting a lost card">", else "ms1 plate <L>" or "mk1 plate". Every
    // other kit's sheet, a sealed heir's bag included, names a root-child
    // seat's mk1 plate in that kit ("mk1 plate of seat @j, in this bag"), and
    // never `mr child` or the root."
    let o = run_main(root_fixtures::j1c(), "");
    let n = notes(&o, "alice");
    let path = |i: u8| {
        mr_codec::card::path_text(
            &mr_codec::card::convention_path(i, 0, Network::Main).expect("a path"),
        )
    };
    assert_text(
        &n.join("\n"),
        &format!(
            "seat @0 (letter B): {}",
            child_source(1, "main", 'B', &path(0), &remint)
        ),
    );
    has_note(
        &n,
        &format!(
            "seat @0 (letter B): {}",
            child_source(1, "main", 'B', &path(0), &remint)
        ),
    );
    has_note(
        &n,
        &format!(
            "seat @1 (letter D): {}",
            child_source(1, "main", 'D', &path(1), &remint)
        ),
    );
    has_note(&n, "seat @2 (letter C): ms1 plate C");
    // Bob's bag sheet: his own seat by his plate, the creator's by the mk1
    // plate in the bag; no root, no `mr child`.
    let s = sheet(&o, "bob");
    let all = s.join("\n");
    assert!(
        s.iter()
            .any(|l| l == "seat @0 (letter B): mk1 plate of seat @0, in this bag"),
        "{all}"
    );
    assert!(
        s.iter().any(|l| l == "seat @1 (letter D): ms1 plate D"),
        "{all}"
    );
    assert!(
        s.iter().any(|l| l == "seat @2 (letter C): mk1 plate"),
        "{all}"
    );
    assert!(
        !all.contains("mr child") && !all.contains("child of root"),
        "{all}"
    );
    // A co-signer's kit (J2): the same rule in its notes.
    let o = run_main(root_fixtures::j2('C'), "");
    let n = notes(&o, "dan");
    has_note(&n, "seat @0 (letter B): mk1 plate of seat @0, in this kit");
    has_note(&n, "seat @1 (letter C): ms1 plate C");
    lacks_note(&n, "child of root");
}

#[test]
fn fi_kits_remint_mismatch_line() {
    let remint = ptr("Re-minting a lost card");
    // Spec §7 re-mint lines: "on a mismatch, or when `create` refuses a
    // child's words, the sheet says (the mismatch line) "if the digest
    // differs or `create` refuses a child's words: …; this re-mint's network
    // is <net>, base index <b>; <the procedure pointer "Re-minting a lost
    // card">". `--root` is never given to a re-mint (its notes say so)."
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let b = base(coin(Network::Main));
    assert_eq!(b, 270_028);
    assert_text(&n.join("\n"), &mismatch_line("main", b, &remint));
    has_note(&n, &mismatch_line("main", b, &remint));
    assert!(mismatch_line("main", b, &remint).contains("if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys"));
    has_note(&n, "`--root` is never given to a re-mint");
    // Signet: the signet base index.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, "");
    let o = run_after(&j, "signet", "", "");
    code(&o, 0);
    let b = base(coin(Network::Signet));
    has_note(&notes(&o, "alice"), &mismatch_line("signet", b, &remint));
    // Bob's sheet names neither.
    let o = run_main(root_fixtures::j1(), "");
    let s = sheet(&o, "bob").join("\n");
    assert!(!s.contains("if the digest differs"), "{s}");
    assert!(!s.contains("never given to a re-mint"), "{s}");
    // A card without `--root` has no mismatch line.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    lacks_note(&notes(&o, "alice"), "if the digest differs");
}

// ---- the re-mint, followed from the printed sheet (A) ----------------------------------

/// The text between `open` and the next backtick in `text`.
fn quoted_after<'a>(text: &'a str, open: &str) -> &'a str {
    let at = text
        .find(open)
        .unwrap_or_else(|| panic!("no {open:?} in:\n{text}"));
    let rest = &text[at + open.len()..];
    &rest[..rest.find('`').expect("a closing backtick")]
}

/// Every `--role X` of the sheet.
fn roles_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("`--role ") {
        rest = &rest[at + "`--role ".len()..];
        out.push(rest[..rest.find('`').unwrap()].to_owned());
    }
    out.dedup();
    out
}

/// Re-makes the card of creator `kit_notes` from its printed sheet alone:
/// no `--root`, the shapes file as printed, the roles, seat map, tip and hot
/// inputs as the sheet lists them, each seat's key and the children's words
/// from the signers and `mr child` (`j`'s roots), and returns that run.
fn remint_from_sheet(j: &Journey, kit_notes: &[String], pass: &str, after: &str) -> Output {
    let text = kit_notes.join("\n");
    let mut a = vec!["create".to_owned()];
    // The shapes file, as printed.
    a.push("--shapes".into());
    a.push(root_fixtures::write_shapes_file(&shapes_file_of(kit_notes)));
    a.extend(["--network".into(), "main".into()]);
    let tip = quoted_after(&text, "`--height ");
    let mut t = tip.split_whitespace();
    a.extend(["--height".into(), t.next().unwrap().to_owned()]);
    assert_eq!(t.next(), Some("--time"));
    a.extend(["--time".into(), t.next().unwrap().to_owned()]);
    for r in roles_of(&text) {
        a.extend(["--role".into(), r]);
    }
    a.extend([
        "--seat-map".into(),
        quoted_after(&text, "`--seat-map ").to_owned(),
    ]);
    if text.contains("`--hot-child ") {
        a.extend([
            "--hot-child".into(),
            quoted_after(&text, "`--hot-child ").to_owned(),
            "--hot".into(),
            quoted_after(&text, "`--hot ").to_owned(),
            "--first-hot-child".into(),
            quoted_after(&text, "`--first-hot-child ").to_owned(),
        ]);
    }
    // Each seat's key, as its signer exports it; the children's words, from
    // `mr child` on the root plate.
    a.push("--keys".into());
    a.extend(j.keys.iter().cloned());
    let words: Vec<String> = j
        .seat_map
        .split(',')
        .filter(|l| *l != "hot")
        .map(|l| {
            let c = l.chars().next().unwrap();
            let r = j
                .roots
                .iter()
                .find(|r| r.letters.contains(c))
                .expect("a root child");
            root_fixtures::child_seed(r, c, Network::Main, pass, "")
                .words_text()
                .to_string()
        })
        .collect();
    a.extend(["--seeds".into(), words.join(",")]);
    a.push("--no-other-cards-on-these-paths".into());
    run_with_stdin(&a, after)
}

/// The set id and digest lines of a run.
fn ids_of(o: &Output) -> (String, String) {
    let sid = set_id_of(o);
    let digest = out(o)
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("card digest ")
                .map(|r| r.split(':').next().unwrap().to_owned())
        })
        .expect("a digest line");
    (sid, digest)
}

#[test]
fn fi_kits_j4_remint_without_root_same_digest() {
    // Spec §7 re-mint lines: "`--root` is never given to a re-mint" and
    // "the re-mint is checked by the kit's digest": J4's creator re-makes
    // the card from the printed sheet alone, with the children's words in
    // `--seeds` and the hot child's search unchanged, and gets the same set
    // id and digest.
    let mut j = root_fixtures::j4();
    j.keys_from_children(Network::Main, "");
    let first = run_after(&j, "main", "", "Alice's phone\n");
    code(&first, 0);
    let again = remint_from_sheet(&j, &notes(&first, "alice"), "", "Alice's phone\n");
    code(&again, 0);
    assert_eq!(ids_of(&again), ids_of(&first));
    // The sheet in Bob's bag lists the same shapes file.
    assert_eq!(
        shapes_file_of(&sheet(&first, "bob")),
        shapes_file_of(&notes(&first, "alice"))
    );
}

#[test]
fn fi_kits_j3_remint_from_sheet_same_digest() {
    // The same for J3 (three shapes, seven seats, two heirs): re-made from
    // the printed sheet, the same set id and digest.
    let mut j = root_fixtures::j3();
    j.keys_from_children(Network::Main, "");
    let first = run_after(&j, "main", "", "");
    code(&first, 0);
    let again = remint_from_sheet(&j, &notes(&first, "alice"), "", "");
    code(&again, 0);
    assert_eq!(ids_of(&again), ids_of(&first));
}

// ---- carried into FI-7 -------------------------------------------------------------

/// The `--policy-id-stub` values of `text`, in order.
fn stubs_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut words = text.split_whitespace();
    while let Some(w) = words.next() {
        if w == "--policy-id-stub" {
            let v = words.next().expect("a stub follows the flag");
            out.push(v.trim_end_matches(['`', ')', ',', ';', '.']).to_owned());
        }
    }
    out
}

/// J3's per-shape stubs and seats, from the printed card.
fn j3_shapes(o: &Output) -> Vec<(String, Vec<u8>)> {
    let card =
        mr_codec::chunked::decode_strings(&crate::m13a_common::card_strings(o), Network::Main)
            .expect("the card decodes");
    (0..card.shape_count())
        .map(|k| {
            let s = card.shape(k).expect("a shape");
            (
                mr_codec::plates::stub_hex(
                    &mr_codec::plates::card_stub(s.descriptor()).expect("a stub"),
                ),
                s.seats(),
            )
        })
        .collect()
}

#[test]
fn fi_kits_mk_encode_commands_carry_every_shape_stub() {
    // FOLLOWUPS `mr-mk-encode-stub-list` (FI-5's remainder): the kit notes'
    // own `mk encode` commands (the bag step) carry the stub of every shape
    // that uses the seat they mint, as `create`'s own plate lines do. J3's
    // seat @0 is in shapes 0 and 1.
    let o = run_main(root_fixtures::j3(), "");
    let shapes = j3_shapes(&o);
    let want = |seat: u8| -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for (stub, seats) in &shapes {
            if seats.contains(&seat) && !v.contains(stub) {
                v.push(stub.clone());
            }
        }
        v
    };
    assert!(want(0).len() > 1, "{shapes:?}");
    let n = notes(&o, "alice");
    let bag: Vec<&String> = n
        .iter()
        .filter(|l| l.starts_with("heir ") && l.contains("'s bag: "))
        .collect();
    assert!(!bag.is_empty(), "{}", n.join("\n"));
    for l in bag {
        // The route's commands, one per seat the creator's seeds fill ("`mk
        // encode …` for seat @i"): each seat's own stubs, in shape order.
        let marker = "` for seat @";
        let mut found = 0;
        let mut rest = l.as_str();
        while let Some(at) = rest.find(marker) {
            let head = &rest[..at];
            let cmd = &head[head.rfind("`mk encode").expect("a command")..];
            let seat: u8 = rest[at + marker.len()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .expect("a seat number");
            assert_eq!(stubs_in(cmd), want(seat), "seat {seat}: {l}");
            found += 1;
            rest = &rest[at + 1..];
        }
        assert_eq!(found, 7, "{l}");
    }
}

#[test]
fn fi_kits_stub_lines_of_decode_and_create_carry_every_stub() {
    // FOLLOWUPS `mr-mk-encode-stub-list`: "the (0, 0) stub lines of `decode`
    // and `create`" printed shape 0's stub alone. On a K = 3 card the line
    // carries every shape's; on a K = 1 card it is unchanged.
    let o = run_main(root_fixtures::j3(), "");
    let shapes = j3_shapes(&o);
    let line = out(&o)
        .lines()
        .find(|l| l.starts_with("(0, 0) stub: "))
        .expect("a stub line")
        .to_owned();
    for (stub, _) in &shapes {
        assert!(line.contains(stub.as_str()), "{stub} not in {line}");
    }
    let card = crate::m13a_common::card_strings(&o);
    let d = run_with_stdin(
        &crate::m11_common::args("decode", &card, &["--network", "main"]),
        "",
    );
    code(&d, 0);
    let dline = out(&d)
        .lines()
        .find(|l| l.starts_with("(0, 0) stub: "))
        .expect("decode's stub line")
        .to_owned();
    for (stub, _) in &shapes {
        assert!(dline.contains(stub.as_str()), "{stub} not in {dline}");
    }
    // One shape: today's line.
    let o = run_main(root_fixtures::j1(), "");
    let line = out(&o)
        .lines()
        .find(|l| l.starts_with("(0, 0) stub: "))
        .expect("a stub line")
        .to_owned();
    let s = line.split_whitespace().nth(3).unwrap().to_owned();
    assert_eq!(
        line,
        format!("(0, 0) stub: {s} (the `--policy-id-stub {s}` of every `mk encode` line)")
    );
}

#[test]
fn fi_kits_creator_summary_and_notes_list_no_root_made_ms1_plate() {
    // Carried from FI-6: the creator's kit summary line and notes listed her
    // root-made letters as ms1 plates ("ms1 plates: seed B, seed D"). The
    // root plate stands in for them: the summary lists none, names the root
    // plates, and the notes' key-source lines are the gloss.
    let o = run_main(root_fixtures::j1(), "");
    let b = block(&o, "alice");
    assert!(b.iter().any(|l| l == "  ms1 plates: none"), "{b:?}");
    assert!(
        b.iter()
            .any(|l| l == "  root plates: root 1 (kept apart from the card and from these notes)"),
        "{b:?}"
    );
    assert!(!b.iter().any(|l| l.contains("ms1 plates: seed")), "{b:?}");
    // Bob's own plate stays on his line.
    assert!(block(&o, "bob").iter().any(|l| l == "  ms1 plates: seed D"));
    // Two roots.
    let o = run_main(root_fixtures::j3b(), "");
    assert!(
        block(&o, "alice").iter().any(|l| l
            == "  root plates: root 1, root 2 (kept apart from the card and from these notes)")
    );
    // A run without `--root` lists her seeds as before and has no root line.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    let b = block(&o, "alice");
    assert!(
        b.iter().any(|l| l == "  ms1 plates: seed B, seed D"),
        "{b:?}"
    );
    assert!(!b.iter().any(|l| l.contains("root plates")), "{b:?}");
}

#[test]
fn fi_root_hot_parent_root_plate_note() {
    // Spec §7 `create` kit notes (build readings of fold I, item (9);
    // review WA-M3): in a kit whose role lists the hot parent <L> and that
    // holds no ms1 plate of <L> because root <n> made <L>, the hot-path
    // note reads "root <n>'s plate (seed <L> is its child) alone spends the
    // hot path (child <len>/<i>): …". J4: root FX1 makes B, the hot child's
    // parent (`--hot-child B:24`, its first child, 24/0).
    let tail = "store it at least as safely as the hot device, and treat every member whose hot path is open, at once or once its lock expires, as open to a thief of that plate";
    let mut j = root_fixtures::j4();
    j.keys_from_children(Network::Main, "");
    let o = run_after(&j, "main", "", "Alice's phone\n");
    code(&o, 0);
    let n = notes(&o, "alice");
    has_note(
        &n,
        &format!(
            "root 1's plate (seed B is its child) alone spends the hot path (child 24/0): {tail}"
        ),
    );
    lacks_note(&n, "seed B's plate alone spends the hot path");
    // Bob's kit lists no B: no hot-path note.
    lacks_note(&notes(&o, "bob"), "alone spends the hot path");
    // Without `--root`, Alice's kit holds the ms1 plate of B: the seed form.
    let o = run_j4_without_root();
    code(&o, 0);
    let n = notes(&o, "alice");
    has_note(
        &n,
        &format!("seed B's plate alone spends the hot path (child 24/0): {tail}"),
    );
    lacks_note(&n, "root 1's plate (seed B is its child)");
}
