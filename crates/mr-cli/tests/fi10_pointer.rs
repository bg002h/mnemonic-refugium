//! Fold I, phase FI-10 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-10; spec §5c *The procedure pointer* and *Root mode's texts*, the
//! thirteen procedure sections and fold H's *If a seat's key is in doubt*,
//! §7 `create` *Root mode: kits* and *day-0 checks*): items (12), (11), (8)
//! and the gates plan D2 adds.
//!
//! The expected texts are the spec's, written here with the line breaks of
//! the spec's source joined by one space; a text that ends with, or holds,
//! <the procedure pointer> is built whole with `ptr(…)` and asserted through
//! `assert_text` (the rows of plan D2's `POINTER_ROWS` list). The procedure
//! texts are read from the spec file itself, as `fh_1` reads fold H's.

use std::path::{Path, PathBuf};
use std::process::Output;

use mr_codec::Network;
use mr_codec::error::{DESTROY_LINE_BODY, SEAT_KEY_POINTER, WIPE_LINE};
use mr_codec::root::{coin, read_root, root_master};

use crate::m11_common::{self, code, err, mr, out};
use crate::m13a_common::{self as c13, card_strings, run_with_stdin};
use crate::m13b_common::*;
use crate::root_fixtures::{self, FX1, FX5, J1x, Journey, POINTER_ROWS, assert_text, ptr};

// ---- the spec's section names and text -----------------------------------------

/// The thirteen section names (spec §5c, the procedure pointer's closed
/// list, numbered 1 to 13).
const NAMES: [&str; 13] = [
    "The offline computer",
    "Choosing a root passphrase",
    "The first sitting",
    "When create refuses a root",
    "When a day-0 check fails",
    "Where each item is stored",
    "Restoring from the root plate",
    "Re-minting a lost card",
    "Recovery without mr",
    "Rehearsing the root",
    "Rehearsing a seed's passphrase",
    "A forgotten passphrase",
    "An heir spending",
];

fn root_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Fold H's procedure and the thirteen sections, as the spec carries them
/// (its two-space indent removed), from the procedure's heading to the line
/// before "The texts that end with <the seat-key pointer>"; trailing blank
/// lines dropped.
fn spec_block() -> Vec<String> {
    let spec =
        std::fs::read_to_string(root_dir().join("design/SPEC_refugium_mr1.md")).expect("spec");
    let lines: Vec<&str> = spec.lines().collect();
    let s = lines
        .iter()
        .position(|l| *l == "  If a seat's key is in doubt")
        .expect("the procedure's heading");
    let e = (s..lines.len())
        .find(|&k| lines[k].starts_with("  The texts that end with <the seat-key pointer>"))
        .expect("the procedure's end");
    let mut block: Vec<String> = lines[s..e]
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l).to_owned())
        .collect();
    while block.last().is_some_and(|l| l.trim().is_empty()) {
        block.pop();
    }
    block
}

/// The line index of each section name in `block`, in order.
fn name_lines(block: &[String]) -> Vec<usize> {
    let mut at = Vec::new();
    let mut from = 0;
    for n in NAMES {
        let k = (from..block.len())
            .find(|&k| block[k] == n)
            .unwrap_or_else(|| panic!("no heading line {n:?} in the spec's procedures"));
        at.push(k);
        from = k + 1;
    }
    at
}

/// Section `i` (0-based) as the spec carries it: its name line, a blank
/// line, its body; trailing blank lines dropped.
fn section(i: usize) -> Vec<String> {
    let block = spec_block();
    let at = name_lines(&block);
    let end = at.get(i + 1).copied().unwrap_or(block.len());
    let mut v: Vec<String> = block[at[i]..end].to_vec();
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    v
}

/// `mr --help`'s stdout.
fn help() -> String {
    let o = mr(&["--help"]);
    code(&o, 0);
    out(&o).replace("\r\n", "\n")
}

// ---- runs ------------------------------------------------------------------------

/// `create` of `j` on mainnet (keys as set), the roots typed with `passes`.
fn run_keys(j: &Journey, passes: &[&str], after: &str) -> Output {
    let stdin = format!("{}{after}", j.stdin(passes));
    run_with_stdin(&j.create_args("main", true), &stdin)
}

/// `j` with its keys made from the roots' children (passphrase `pass`), run
/// on mainnet to exit 0.
fn run_main(mut j: Journey, pass: &str) -> Output {
    j.keys_from_children(Network::Main, pass);
    let o = run_keys(&j, &vec![pass; j.roots.len()], "");
    code(&o, 0);
    o
}

/// The lines of kit `name`'s block of stdout.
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

/// The closing checklist lines of a run (without their "  - ").
fn checklist(o: &Output) -> Vec<String> {
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == "closing checklist:")
        .unwrap_or_else(|| panic!("no closing checklist in:\n{text}"));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .map(|l| l.trim_start_matches("  - ").to_owned())
        .collect()
}

fn set_id_of(o: &Output) -> String {
    out(o)
        .lines()
        .find_map(|l| l.trim().strip_prefix("set id "))
        .expect("a set id line")
        .to_owned()
}

fn variant(
    roots: &[&'static root_fixtures::FixtureRoot],
    roles: &[&str],
    seat_map: &str,
) -> Journey {
    Journey {
        roots: roots.to_vec(),
        roles: roles.iter().map(|s| (*s).to_owned()).collect(),
        seat_map: seat_map.to_owned(),
        ..root_fixtures::j1()
    }
}

/// J8 as a run can take it: J1's roles and root plus Carol, heir of her own
/// seed K (in no mask) at seat @2, given in `--seeds` so that her kit holds
/// its ms1 plate.
fn j8_with_plate() -> Journey {
    let mut j = Journey {
        template:
            "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),older(52560)))))"
                .into(),
        roles: vec![
            "alice=creator:B,D".into(),
            "bob=heir:D".into(),
            "carol=heir:K".into(),
        ],
        seat_map: "B,D,K".into(),
        ..root_fixtures::j1()
    };
    j.extra_args = vec![
        "--seeds".into(),
        root_fixtures::own_seed('K', 2, "").words_text().to_string(),
    ];
    j
}

/// Every refusal that ends with the root-refusal tail, as `(label, run)`:
/// the no-seat refusal, T20c and T20r (W-14 stage 3 made T6, T11m general,
/// the disjoint-mask and `--seeds`-in-mask refusals warnings).
fn tail_refusals() -> Vec<(&'static str, Output)> {
    let mut v = Vec::new();
    let mut go = |label: &'static str, mut j: Journey, passes: &[&str]| {
        if j.keys.is_empty() {
            j.keys_from_children(Network::Main, "");
        }
        let o = run_keys(&j, passes, "");
        code(&o, 2);
        v.push((label, o));
    };
    // W-14 stage 3 (spec 3.3): T6, T11m general, the disjoint-masks and
    // seed-not-child refusals are warnings now, and a run that still refuses
    // for another cause ends without the tail; "t11m no seat" becomes the
    // no-seat refusal (FX5 names B and no seat is grown from it).
    go(
        "no seat",
        variant(&[&FX5], &["alice=creator:C,D", "bob=heir:D"], "C,D"),
        &[""],
    );
    go(
        "t20c",
        root_fixtures::j1x(J1x::SignerPassphraseAtCreate),
        &[""],
    );
    go(
        "t20r",
        root_fixtures::j1x(J1x::TwoPassphrases),
        &[root_fixtures::J1X_CREATE_PASSPHRASE],
    );
    v
}

/// The outputs of the plan's journeys that print root-mode texts (stdout and
/// stderr of each), the refusals included.
fn journey_outputs() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut add = |label: &str, o: &Output| {
        v.push((label.to_owned(), format!("{}\n{}", out(o), err(o))));
    };
    add("j1", &run_main(root_fixtures::j1(), ""));
    add("j1c", &run_main(root_fixtures::j1c(), ""));
    add("j2", &run_main(root_fixtures::j2('C'), ""));
    add("j3", &run_main(root_fixtures::j3(), ""));
    add("j3b", &run_main(root_fixtures::j3b(), ""));
    add("j8", &run_main(j8_with_plate(), ""));
    for (label, o) in tail_refusals() {
        add(label, &o);
    }
    v
}

/// Every `see "NAME" in `mr --help`` in `text`, by NAME.
fn pointers_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let tail = "\" in `mr --help`";
    for (at, _) in text.match_indices(tail) {
        let head = &text[..at];
        let from = head
            .rfind("see \"")
            .unwrap_or_else(|| panic!("no `see \"` before a pointer's end in {head:?}"));
        found.push(head[from + 5..].to_owned());
    }
    found
}

/// Every `.rs` file under `dir`, recursively.
fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a source dir") {
        let p = e.expect("an entry").path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Every source file of `crates/*/src`.
fn src_files() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for c in std::fs::read_dir(root_dir().join("crates")).expect("crates") {
        let src = c.expect("a crate").path().join("src");
        if src.is_dir() {
            rs_files(&src, &mut v);
        }
    }
    v
}

// ---- (12) `mr --help` -------------------------------------------------------------

#[test]
fn fi_help_prints_the_thirteen_procedures_word_for_word() {
    // Spec §5c: `mr --help` prints the thirteen sections after its list of
    // verbs and after *If a seat's key is in doubt*, word for word as the
    // spec carries them: fold H's block, then the first section's heading,
    // and the thirteenth section ends the help.
    // ST-C-09 ... ST-C-19 (`SPEC_mr_sitting.md` §14.10, B49): the sections
    // their spans touch in their phase-0 form.
    let block = crate::w1p0_stop7_texts::c8_block(&spec_block());
    let first = name_lines(&block)[0];
    assert_eq!(
        block[first - 1],
        "",
        "a blank line before the first heading"
    );
    assert!(
        block[first - 2].ends_with("own plan in its role table."),
        "fold H's block ends at step 5: {:?}",
        block[first - 2]
    );
    let fold_h = block[..first - 1].join("\n");
    let thirteen = block[first..].join("\n");
    let help = help();
    assert!(
        help.contains(&format!("{fold_h}\n\n{thirteen}")),
        "fold H's procedure, a blank line, then the thirteen sections word for word:\n{help}"
    );
    // Fold J, slice J1 (spec §5d *Kit notes and pages*): the three fold J
    // pages follow the thirteenth section and end the help.
    let fold_j: Vec<String> = mr_codec::error::FOLD_J_PAGES
        .iter()
        .map(|(t, b)| format!("{t}\n\n{b}"))
        .collect();
    // Errata E105 (R11): the exit-status legend ends the help, after the pages.
    let help = help
        .trim_end()
        .strip_suffix(mr_cli::exit_codes::LEGEND)
        .expect("the legend ends `mr --help` (errata E105)")
        .to_owned();
    assert!(
        help.trim_end().ends_with(&format!(
            "{}\n\n{}",
            thirteen.trim_end(),
            fold_j.join("\n\n")
        )),
        "the thirteenth section, then the fold J pages, end the help:\n{help}"
    );
    // Fold J, slice J2 (spec §5e *`mr procedure`: J2's pages*): J2's three
    // pages, word for word as §5e gives them (read from the spec; "Replacing
    // a seat" with the parenthesis §5f *What J3 changes*, item 2, rewords),
    // follow "The journal"; fold J, slice J3 (spec §5f *`mr procedure`: J3's
    // pages*): J3's seven pages, word for word as §5f gives them, the heir
    // page's `mr member` command included (review r3 I-3), follow them and
    // end the help.
    let j2: Vec<String> = [
        "Adding a person (addendum)",
        "Replacing a seat",
        "A new set when letters run out",
    ]
    .iter()
    .map(|t| {
        let paras = if *t == "Replacing a seat" {
            crate::fj3_common::p_replacing_a_seat_paras()
        } else {
            crate::fj2_common::spec_page_of("5e", t)
        };
        format!("{t}\n\n{}", paras.join("\n\n"))
    })
    .collect();
    let j3: Vec<String> = [
        "Something is lost or stolen: first steps",
        "A seed plate or signer is stolen",
        "The root plate is stolen",
        "A card copy or an mk1 plate copy is lost or stolen",
        "A lost item, kept as lost",
        "An heir finds a chain in the kit",
        "The journal: first pages",
    ]
    .iter()
    .map(|t| {
        format!(
            "{t}\n\n{}",
            crate::fj2_common::spec_page_of("5f", t).join("\n\n")
        )
    })
    .collect();
    assert!(
        help.trim_end().ends_with(&format!(
            "{}\n\n{}\n\n{}",
            crate::fj2_common::spec_page_of("5d", "The journal").join("\n\n"),
            j2.join("\n\n"),
            j3.join("\n\n")
        )),
        "\"The journal\", then J2's three pages, then J3's seven, end the help:\n{help}"
    );
    // The held constant is the same text, section by section.
    for (i, (name, body)) in mr_codec::error::ROOT_PROCEDURES.iter().enumerate() {
        let sec = section(i);
        assert_eq!(*name, NAMES[i]);
        assert_eq!(sec[0], *name);
        assert_eq!(sec[1], "");
        // ST-C-09 ... ST-C-19 (spec `SPEC_mr_sitting.md` §14.10, B49): the
        // sections they belong to compare whitespace-normalised, with the
        // spans applied to the spec's text; the others compare exactly.
        let spans: Vec<_> = crate::w1p0_stop7_texts::SPANS
            .iter()
            .filter(|s| s.1 == *name)
            .collect();
        if spans.is_empty() {
            assert_eq!(sec[2..].join("\n"), *body, "section {}", i + 1);
        } else {
            let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut want = norm(&sec[2..].join("\n"));
            for (_, _, old, new) in spans {
                want = want.replacen(&norm(old), &norm(new), 1);
            }
            assert_eq!(norm(body), want, "section {}", i + 1);
        }
    }
}

#[test]
fn fi_help_prints_each_section_name_as_a_heading() {
    // Spec §5c: "a TRACE row checks that `mr --help` prints each as a
    // heading": its own line, after fold H's procedure, in the spec's order,
    // a blank line before it.
    let help = help();
    let ls: Vec<&str> = help.lines().collect();
    let verbs = ls
        .iter()
        .position(|l| l.starts_with("Commands:"))
        .expect("the verbs");
    let fold_h = ls
        .iter()
        .position(|l| *l == "If a seat's key is in doubt")
        .expect("fold H's heading");
    assert!(verbs < fold_h);
    let mut from = fold_h;
    for n in NAMES {
        let k = (from + 1..ls.len())
            .find(|&k| ls[k] == n)
            .unwrap_or_else(|| panic!("no heading line {n:?} after {from} in:\n{help}"));
        assert_eq!(ls[k - 1], "", "a blank line before the heading {n:?}");
        from = k;
    }
}

#[test]
fn fi_every_printed_pointer_names_a_section() {
    // Spec §5c: "every pointer any text prints names one of them" (a scan
    // over the build's text constants and the J1, J1c, J2, J3, J3b, J8 and
    // refusal outputs), and `procedure_pointer` is the only builder (item
    // (12): "used by every text root mode lists as ending with it and by
    // nothing else").
    let mut names = std::collections::BTreeSet::new();
    for (label, text) in journey_outputs() {
        for n in pointers_in(&text) {
            assert!(
                NAMES.contains(&n.as_str()) || n == "If a seat's key is in doubt",
                "{label}: a pointer names no section: {n:?}"
            );
            names.insert(n);
        }
    }
    for want in [
        "The first sitting",
        "Restoring from the root plate",
        "When a day-0 check fails",
        "When create refuses a root",
        "Where each item is stored",
        "Rehearsing the root",
        "Choosing a root passphrase",
        "Re-minting a lost card",
    ] {
        assert!(
            names.contains(want),
            "no output prints a pointer to {want:?}: {names:?}"
        );
    }
    // No source builds a pointer but `procedure_pointer` and the seat-key
    // constant.
    let mut builders = 0;
    for f in src_files() {
        let t = std::fs::read_to_string(&f).expect("a source");
        builders += t
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .map(|l| l.matches("in `mr --help`").count())
            .sum::<usize>();
    }
    assert_eq!(
        builders, 2,
        "`procedure_pointer` and `SEAT_KEY_POINTER` only"
    );
}

// ---- plan D2's gates ---------------------------------------------------------------

#[test]
fn fi_no_text_holds_the_pointer_placeholder() {
    // Plan D2: no source holds `POINTER_PENDING` / `pointer_pending`, and no
    // journey output holds `POINTER_PENDING`.
    for f in src_files() {
        let t = std::fs::read_to_string(&f).expect("a source");
        for bad in ["POINTER_PENDING", "pointer_pending"] {
            assert!(!t.contains(bad), "{} holds {bad}", f.display());
        }
    }
    let outputs = journey_outputs();
    assert!(outputs.len() >= 9, "the journeys ran");
    for (label, text) in outputs {
        assert!(!text.contains("POINTER_PENDING"), "{label}: {text}");
        assert!(
            text.contains("in `mr --help`") || label == "j3" || label == "j2",
            "{label} prints no pointer"
        );
    }
}

/// The body of `fn name` in `files`: from the signature to the next line
/// that is a lone `}` (the test files are rustfmt-formatted).
fn fn_body(files: &[(PathBuf, String)], name: &str) -> Option<String> {
    let sig = format!("fn {name}(");
    for (_, t) in files {
        if let Some(at) = t.find(&sig) {
            let rest = t[at..].replace("\r\n", "\n");
            let end = rest.find("\n}\n").unwrap_or(rest.len());
            return Some(rest[..end].to_owned());
        }
    }
    None
}

/// Plan Appendix A6: the [ptr] rows of FI-3, FI-6, FI-7, FI-8 and FI-10.
const FI10_PTR_ROWS: [&str; 5] = [
    "fi_root_refusal_tail_byte_for_byte_and_no_remedy_words",
    "fi_seed_rehearsal_line_by_kit_mode",
    "fi_seed_rehearsal_line_identical_with_and_without_passphrase",
    "fi_t22_seed_form_in_create_and_upgrade",
    "fi_root_plate_note_pointers",
];

#[test]
fn fi_pointer_rows_all_assert_the_full_pointer() {
    // Plan D2: every `POINTER_ROWS` fn exists, its body calls both `ptr(`
    // and `assert_text(`, and the list holds every [ptr] row of the plan
    // (35: FI-3 3, FI-6 9, FI-7 11, FI-8 7, FI-10 5).
    let mut files = Vec::new();
    rs_files(&root_dir().join("crates/mr-cli/tests"), &mut files);
    let files: Vec<(PathBuf, String)> = files
        .into_iter()
        .map(|p| {
            let t = std::fs::read_to_string(&p).expect("a test source");
            (p, t)
        })
        .collect();
    assert_eq!(POINTER_ROWS.len(), 35, "the plan's [ptr] count (A6)");
    for r in FI10_PTR_ROWS {
        assert!(POINTER_ROWS.contains(&r), "{r} is not in POINTER_ROWS");
    }
    let mut seen = std::collections::BTreeSet::new();
    for r in POINTER_ROWS {
        assert!(seen.insert(*r), "{r} is listed twice");
        let body = fn_body(&files, r).unwrap_or_else(|| panic!("no fn {r}"));
        assert!(
            body.contains("ptr("),
            "{r} does not build its pointer with `ptr(`"
        );
        assert!(
            body.contains("assert_text("),
            "{r} does not assert through `assert_text(`"
        );
    }
    // `procedure_pointer` prints, for each of the thirteen names in the
    // spec's order, the literal pointer the helper writes (item (12): a
    // closed enum of 13, "by nothing else").
    use mr_codec::error::{Procedure as P, procedure_pointer};
    let all = [
        P::TheOfflineComputer,
        P::ChoosingARootPassphrase,
        P::TheFirstSitting,
        P::WhenCreateRefusesARoot,
        P::WhenADay0CheckFails,
        P::WhereEachItemIsStored,
        P::RestoringFromTheRootPlate,
        P::ReMintingALostCard,
        P::RecoveryWithoutMr,
        P::RehearsingTheRoot,
        P::RehearsingASeedsPassphrase,
        P::AForgottenPassphrase,
        P::AnHeirSpending,
    ];
    for (i, v) in all.into_iter().enumerate() {
        assert_eq!(v.name(), NAMES[i]);
        assert_eq!(procedure_pointer(v), ptr(NAMES[i]));
    }
    // The helper writes the literal pointer itself and reads none from `src`.
    assert_eq!(
        ptr("NAME"),
        "see \"NAME\" in `mr --help`",
        "`ptr` is the literal pointer form"
    );
}

// ---- the root-refusal tail, the shortened texts, the safety one-liners ----------------

/// Spec §5c: the root-refusal tail, ended by the pointer.
fn tail() -> String {
    format!(
        "nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; {}",
        ptr("When create refuses a root")
    )
}

#[test]
fn fi_root_refusal_tail_byte_for_byte_and_no_remedy_words() {
    // Spec §5c *Root mode* (the root-refusal tail): the no-seat refusal, T20c
    // and T20r each end with it, byte for byte, and none contains a remedy.
    let want = format!(
        "nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; {}",
        ptr("When create refuses a root")
    );
    assert_eq!(want, tail());
    let runs = tail_refusals();
    assert_eq!(runs.len(), 3);
    for (label, o) in &runs {
        let e = err(o);
        assert_text(&e, &want);
        assert!(
            e.trim_end().ends_with(&want),
            "{label}: the refusal ends with the tail:\n{e}"
        );
        for bad in [
            "make a new root",
            "wipe each",
            "wipe it",
            "run `create` without",
            "re-engrave",
            "mr root --letters",
        ] {
            assert!(!e.contains(bad), "{label}: holds {bad:?}:\n{e}");
        }
        assert!(
            e.contains("never wipe a signer that holds someone else's seed"),
            "{label}"
        );
    }
}

#[test]
fn fi_shortened_texts_hold_no_branch_words() {
    // Spec §5c (Texts that end with <the procedure pointer>): none of them
    // contains "Otherwise", "First:", "Next:" or "(c)". Each line that ends
    // with a pointer, in the kit notes, the checklist and the refusals, is
    // one of them.
    let mut lines = 0;
    for (label, text) in journey_outputs() {
        for l in text.lines() {
            let pointed = l.trim_end().ends_with("in `mr --help`")
                || l.contains("in `mr --help`; ")
                || l.contains("in `mr --help`)");
            if !pointed || l.contains("seat's key is in doubt") {
                continue;
            }
            lines += 1;
            for bad in ["Otherwise", "First:", "Next:", "(c)"] {
                assert!(!l.contains(bad), "{label}: {bad:?} in {l}");
            }
        }
    }
    assert!(lines >= 20, "only {lines} pointed lines found");
}

#[test]
fn fi_safety_one_liners() {
    // Spec §5c (the safety one-liners), on J1 and J1c: the root-plate note
    // says "never decode it into a signer" and "codex32 import"; T20, T8 and
    // the heir plate check's re-run branch say "deposit nothing" or "destroy
    // nothing"; T20 and the refusals' tail say "never wipe a signer that
    // holds someone else's seed"; the destroy line says "grind or cut through
    // every character" and "any copy of an ms1 string"; the J11 line says
    // "never an heir's"; the seed rehearsal line says "never power off or
    // update"; the root rehearsal line says "keep every signer, wipe none of
    // them".
    let o = run_main(root_fixtures::j1c(), "");
    let n = notes(&o, "alice");
    let c = checklist(&o);
    let ends_pointed = |l: &str| l.trim_end().ends_with("in `mr --help`");
    let find = |hay: &[String], head: &str| -> String {
        hay.iter()
            .find(|l| l.starts_with(head))
            .unwrap_or_else(|| panic!("no line starts with {head:?}:\n{}", hay.join("\n")))
            .clone()
    };
    let note = find(&n, "root 1's plate is an ms1 string");
    assert!(note.contains("never decode it into a signer"), "{note}");
    assert!(note.contains("codex32 import"), "{note}");
    assert!(
        note.contains(&ptr("Restoring from the root plate")),
        "{note}"
    );
    let t20 = find(&c, "after `create`, export each seat's key again");
    assert!(ends_pointed(&t20), "{t20}");
    assert!(t20.contains("Deposit nothing"), "{t20}");
    assert!(
        t20.contains("never wipe a signer that holds someone else's seed"),
        "{t20}"
    );
    let t8 = find(
        &c,
        "on the offline computer, with root 1 read from its plate",
    );
    assert!(ends_pointed(&t8), "{t8}");
    assert!(t8.contains("deposit nothing, destroy nothing"), "{t8}");
    let rerun = find(&c, "if `create`'s print for kit bob is gone");
    assert!(ends_pointed(&rerun), "{rerun}");
    assert!(rerun.contains("destroy nothing"), "{rerun}");
    let destroy = c.last().expect("the destroy line").clone();
    assert!(ends_pointed(&destroy), "{destroy}");
    assert!(
        destroy.contains("grind or cut through every character"),
        "{destroy}"
    );
    assert!(destroy.contains("any copy of an ms1 string"), "{destroy}");
    let j11 = find(&n, "if every signer of yours is lost or broken");
    assert!(ends_pointed(&j11), "{j11}");
    assert!(j11.contains("never an heir's"), "{j11}");
    let reh = find(&n, "rehearse yearly, on the offline computer");
    assert!(
        reh.contains("keep every signer, wipe none of them"),
        "{reh}"
    );
    assert!(
        reh.contains(&format!("{}. Then wipe", ptr("Rehearsing the root"))),
        "{reh}"
    );
    let seed = find(&n, "if a seed in this kit");
    assert!(ends_pointed(&seed), "{seed}");
    assert!(seed.contains("never power off or update"), "{seed}");
    assert!(WIPE_LINE.contains("wiped by shutting it down"));
    assert!(DESTROY_LINE_BODY.contains("grind or cut through every character"));
}

#[test]
fn fi_t23_kept_verbatim_and_after_the_mr_child_clause() {
    // Spec §5c (T23 kept): T20, T20r and the re-mint mismatch line contain
    // T23 verbatim (T20c its ruled-out form), T23 after "`mr child`, on the
    // offline computer, and its prompt are where the root's passphrase is
    // typed" in T20's line and the mismatch line; each is a pointed text.
    const T23: &str = "if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys";
    const CLAUSE: &str = "`mr child`, on the offline computer, and its prompt are where the root's passphrase is typed";
    let o = run_main(root_fixtures::j1(), "");
    let c = checklist(&o);
    let t20 = c
        .iter()
        .find(|l| l.starts_with("after `create`, export each seat's key again"))
        .expect("T20");
    assert!(
        t20.trim_end().ends_with(&ptr("When a day-0 check fails")),
        "{t20}"
    );
    assert!(t20.contains(T23), "{t20}");
    assert!(
        t20.find(CLAUSE).expect("the clause") < t20.find(T23).unwrap(),
        "{t20}"
    );
    let mismatch = notes(&o, "alice")
        .into_iter()
        .find(|l| l.starts_with("if the digest differs or `create` refuses a child's words"))
        .expect("the mismatch line");
    assert!(
        mismatch
            .trim_end()
            .ends_with(&ptr("Re-minting a lost card")),
        "{mismatch}"
    );
    assert!(mismatch.contains(T23), "{mismatch}");
    assert!(
        mismatch.find(CLAUSE).expect("the clause") < mismatch.find(T23).unwrap(),
        "{mismatch}"
    );
    for (label, o) in tail_refusals() {
        let e = err(&o);
        match label {
            "t20r" => assert!(e.contains(&(T23[..1].to_uppercase() + &T23[1..])), "{e}"),
            "t20c" => assert!(
                e.contains(
                    "a mistyped passphrase gives these same letters with other keys on every seat"
                ),
                "{e}"
            ),
            _ => {}
        }
        assert!(e.trim_end().ends_with(&tail()), "{label}: {e}");
    }
}

// ---- (11) the `same_fp` record sentence -------------------------------------------

/// The sentence the `same_fp` text gains for a record only (spec §7 `create`
/// *Root mode: day-0 checks*, errata E53 M-c amended).
fn same_fp_sentence() -> String {
    format!(
        "If you wrote this record's fingerprint in by hand, its signer holds other words or another passphrase than this seed's: {SEAT_KEY_POINTER}"
    )
}

#[test]
fn fi_same_fp_record_sentence_ends_with_seat_key_pointer() {
    // Spec §7 L20913: the `same_fp` text gains one closing sentence, for a
    // record only, ending with fold H's seat-key pointer; it reaches every
    // card, root or not (here the owner-heir card, a record of the seed's
    // key at another path).
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = card_strings(&o);
    let seed = c.owners[0].seed().expect("seed");
    let own = c.path(0);
    let origin = own.trim_start_matches("m/");
    let rest: Vec<&str> = origin.split('/').skip(1).collect();
    let wrong = format!("m/84'/{}", rest.join("/"));
    let dp: bitcoin::bip32::DerivationPath = wrong.parse().expect("path");
    let xpub = seed.xpub_at(&dp, Network::Testnet).expect("xpub");
    let rec = format!("[{}/{origin}]{xpub}", seed.master_fingerprint());
    let s = m11_common::seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let r1 = c.record(1);
    let v = m11_common::args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &rec, &r1],
    );
    let o = mr(&v);
    code(&o, 1);
    let e = err(&o);
    assert!(e.contains("have the same master fingerprint"), "{e}");
    assert!(
        e.trim_end().ends_with(&same_fp_sentence()),
        "the record's text ends with the sentence and the pointer:\n{e}"
    );
    assert!(
        e.contains(". If you wrote this record's fingerprint in by hand"),
        "{e}"
    );
}

#[test]
fn fi_t20_wrong_signer_written_fingerprint_takes_same_fp() {
    // Spec §7 L20905-20915 (J1x): a record whose fingerprint was written in
    // by hand (`create`'s printed one) over a reloaded signer's xpub passes
    // the strict rule and takes the `same_fp` branch of T20's seed-vs-record
    // comparison: exit 1 with the `same_fp` text and its closing sentence.
    let j = root_fixtures::j1x(J1x::HandWrittenFingerprint);
    let o = run_keys(&j, &[""], "");
    code(&o, 0);
    let c = checklist(&o);
    let line = c
        .iter()
        .find(|l| l.starts_with("after `create`, export each seat's key again"))
        .expect("T20");
    assert!(line.contains(&ptr("When a day-0 check fails")), "{line}");
    let child = |l: char| root_fixtures::child_seed(&FX1, l, Network::Main, "", "");
    let reloaded = root_fixtures::signer_reload_record();
    // The record as the user writes it by hand: the printed fingerprint over
    // the reloaded signer's xpub.
    let tail = reloaded.split_once('/').expect("a record").1;
    let by_hand = format!("[{}/{tail}", child('B').master_fingerprint());
    let d_rec = root_fixtures::record(&child('D'), 1, Network::Main);
    let (b_words, d_words) = (child('B').words_text(), child('D').words_text());
    let args: Vec<String> = ["verify"]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(card_strings(&o))
        .chain(
            [
                "--network",
                "main",
                "--set-id",
                &set_id_of(&o),
                "--seeds",
                b_words.as_str(),
                d_words.as_str(),
                "--keys",
                &by_hand,
                &d_rec,
            ]
            .iter()
            .map(|s| (*s).to_owned()),
        )
        .collect();
    let bad = mr(&args);
    code(&bad, 1);
    let e = err(&bad);
    assert!(e.contains("have the same master fingerprint"), "{e}");
    assert!(
        e.trim_end().ends_with(&same_fp_sentence()),
        "T20's record text ends with the sentence and the pointer:\n{e}"
    );
    assert!(!e.contains("make a new root"), "{e}");
}

// ---- (8) the seed rehearsal line ----------------------------------------------------

const LOOSE_FP: &str = "the master fingerprint `mr decode MR1_CARD` lists for its seat (a hot child's parent that fills no seat: the one these notes give for it)";
/// [`LOOSE_FP`] in a testnet kit: the command names the network (errata
/// E119).
fn loose_fp_testnet() -> String {
    LOOSE_FP.replace("MR1_CARD`", "MR1_CARD --network testnet`")
}
const CLOSED_FP: &str = "the master fingerprint this kit's seat-key line for its seat gives, never the card in the bag (or with the executor)";
const CLOSED_NOFP: &str = "the xpub the signer shows at each of this kit's seat-key lines' origin path, matched against that line";

/// Spec §7 `create` *Root mode: kits*: the device-record reference (a kit
/// that holds its card loose, on a card without fingerprints), on `net`.
fn loose_nofp(net: &str) -> String {
    format!(
        "the record the signer exports at the seat's origin path (this kit's 'seat @<i> (letter <L>): origin path' line) with the passphrase entered, given to `mr verify MR1_CARD --network {net}` with `--keys`, beside this kit's mk1 plates and the `--seat-check` values these notes give: it passes when it prints a line beginning `record <k> → seat @<i>`"
    )
}

/// Spec §7 `create` *Root mode: kits*: the seed rehearsal line, `root_run`
/// when the run has `--root` (the "never a root plate" clause), `reference`
/// by kit mode.
fn rehearsal(root_run: bool, reference: &str, p: &str) -> String {
    format!(
        "if a seed in this kit{} has a passphrase of its own, rehearse it every year on the signer that holds the seed, never wiping or re-importing the seed for this check; check it against {reference}. If you cannot recall it: deposit nothing more to this card's shapes, and never power off or update a signer that still has it; {p}",
        if root_run {
            " (never a root plate: the root's check is `mr child --check`)"
        } else {
            ""
        }
    )
}

/// The one seed rehearsal line of `notes`, if any.
fn rehearsal_in(n: &[String]) -> Option<String> {
    let lines: Vec<&String> = n
        .iter()
        .filter(|l| l.starts_with("if a seed in this kit"))
        .collect();
    assert!(lines.len() <= 1, "two seed rehearsal lines: {lines:?}");
    lines.first().map(|l| (*l).clone())
}

#[test]
fn fi_seed_rehearsal_line_by_kit_mode() {
    // Spec §7 `create` *Root mode: kits* (L20833-20857): in every kit that
    // holds an ms1 plate of a seed other than a root plate, on every card,
    // its reference chosen by the kit's card mode: loose with fingerprints,
    // sealed (J8 Carol) or executor-mode with them, and the two modes of a
    // card without fingerprints. The "(never a root plate …)" clause prints
    // in a `--root` run only.
    let p = ptr("Rehearsing a seed's passphrase");
    // A `--root` run, J8: Carol's sealed kit and Bob's (a root child's plate).
    let o = run_main(j8_with_plate(), "");
    for who in ["carol", "bob"] {
        let n = notes(&o, who);
        let want = rehearsal(true, CLOSED_FP, &p);
        assert_text(&n.join("\n"), &want);
        assert_eq!(rehearsal_in(&n), Some(want), "{who}");
        assert!(!n.join("\n").contains("mr decode MR1_CARD"), "{who}");
    }
    // A card without `--root`: loose, sealed, executor-mode.
    let plain = |extra: &[&str], roles: &[&str]| {
        let o = c13::Cr::new(c13::MULTI)
            .roles(roles)
            .seeds_of(&[0, 1, 2])
            .with(extra)
            .run();
        code(&o, 0);
        o
    };
    let roles = ["alice=creator:A,B", "bob=heir:C", "carol=helper"];
    let o = plain(&[], &roles);
    let want = rehearsal(false, &loose_fp_testnet(), &p);
    assert_text(&notes(&o, "alice").join("\n"), &want);
    assert_eq!(rehearsal_in(&notes(&o, "alice")), Some(want));
    let want = rehearsal(false, CLOSED_FP, &p);
    assert_text(&notes(&o, "bob").join("\n"), &want);
    let o = plain(&["--heir-card", "bob=executor:carol"], &roles);
    assert_text(&notes(&o, "bob").join("\n"), &want);
    // A card without fingerprints.
    let o = plain(&["--no-fingerprints"], &roles);
    assert_text(
        &notes(&o, "alice").join("\n"),
        &rehearsal(false, &loose_nofp("testnet"), &p),
    );
    assert_text(
        &notes(&o, "bob").join("\n"),
        &rehearsal(false, CLOSED_NOFP, &p),
    );
}

#[test]
fn fi_seed_rehearsal_line_absent_with_only_a_root_plate() {
    // Spec §7 L20833 (RF11-I2, SF11-I3): J1's creator kit, whose only ms1
    // plate is the root plate, has no seed rehearsal line; a creator who
    // also lists a seed no root made (J1c) has it with the "never a root
    // plate" clause; Bob's kit (a root child's plate) has it.
    let o = run_main(root_fixtures::j1(), "");
    assert_eq!(rehearsal_in(&notes(&o, "alice")), None);
    let bob = rehearsal_in(&notes(&o, "bob")).expect("Bob's kit holds an ms1 plate");
    assert!(
        bob.contains("(never a root plate: the root's check is `mr child --check`)"),
        "{bob}"
    );
    let o = run_main(root_fixtures::j1c(), "");
    let alice = rehearsal_in(&notes(&o, "alice")).expect("J1c's creator holds seed C's plate");
    assert!(
        alice.contains("(never a root plate: the root's check is `mr child --check`)"),
        "{alice}"
    );
    assert!(
        alice.contains(&ptr("Rehearsing a seed's passphrase")),
        "{alice}"
    );
}

#[test]
fn fi_seed_rehearsal_line_identical_with_and_without_passphrase() {
    // Spec §7 L20836: printed unconditionally with respect to passphrases,
    // so it reveals nothing: the same line byte for byte with and without a
    // root passphrase (J1c), and with and without a seed's own passphrase.
    let p = ptr("Rehearsing a seed's passphrase");
    let line = |o: &Output, who: &str| rehearsal_in(&notes(o, who)).expect("the line");
    let a = line(&run_main(root_fixtures::j1c(), ""), "alice");
    let b = line(
        &run_main(root_fixtures::j1c(), "a root passphrase"),
        "alice",
    );
    assert_eq!(a, b);
    assert_text(&a, &rehearsal(true, LOOSE_FP, &p));
    // A seed's own passphrase on a card without `--root`.
    let c0 = c13::Cr::preset("owner-heir");
    let o0 = c0.clone().seeds_of(&[0, 1]).run();
    code(&o0, 0);
    let mut c1 = c0.clone();
    c1.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "m13a", "fi10-pass");
    let s = m11_common::seeds_arg(&[&c1.owners[0], &c1.owners[1]]);
    let o1 = c1
        .clone()
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("fi10-pass\nfi10-pass\n");
    code(&o1, 0);
    let (x, y) = (line(&o0, "alice"), line(&o1, "alice"));
    assert_eq!(x, y);
    assert_text(&x, &rehearsal(false, &loose_fp_testnet(), &p));
}

/// TRACE `fi_seed_rehearsal_decode_runs_on_the_kits_network` (errata E119):
/// the `mr decode` line of a testnet kit, run as printed on the run's card,
/// shows the card on testnet; without the network it was shown as a mainnet
/// card. A mainnet kit's line names no network (the row above, J1c).
#[test]
fn fi_seed_rehearsal_decode_runs_on_the_kits_network() {
    let o = c13::Cr::preset("owner-heir").seeds_of(&[0, 1]).run();
    code(&o, 0);
    let line = rehearsal_in(&notes(&o, "alice")).expect("the line");
    let command = line
        .split('`')
        .find(|t| t.starts_with("mr decode "))
        .expect("the decode command");
    let card = c13::card_strings(&o);
    let args: Vec<String> = command
        .split_whitespace()
        .skip(1)
        .flat_map(|t| {
            if t == "MR1_CARD" {
                card.clone()
            } else {
                vec![t.to_owned()]
            }
        })
        .collect();
    let d = m11_common::mr(&args);
    code(&d, 0);
    let text = out(&d);
    assert!(text.contains("network: testnet, coin type 1"), "{text}");
    assert!(text.contains("/270028'/1'/"), "{text}");
    assert!(!text.contains("/270028'/0'/"), "{text}");
}

// ---- T22's seed form ------------------------------------------------------------------

/// Spec §5c *Root mode* (the passphrase warning): T22, seed form, seed `n`.
fn t22_seed(n: usize, p: &str) -> String {
    format!(
        "warning: passphrases are hard to remember over years. Forget this one and seed {n}'s plate restores nothing (another wallet), and on most signers, which ask for it at each start, this seat can no longer sign: its coins then spend only through the card's other paths, while they can; nothing can recover it, not `mr`, not a plate, not a kit. `mr` writes it nowhere: keep it apart from every plate and every kit, and rehearse it every year on the signer that holds the seed, never wiping or re-importing the seed for this check: your kit's yearly line gives the reference to check it against; {p}"
    )
}

#[test]
fn fi_t22_seed_form_in_create_and_upgrade() {
    // Spec §5c L14014-14024: whenever `create` or `upgrade` is given a
    // seed's own non-empty passphrase (`--passphrase N=…`), it prints T22's
    // seed form on stderr; a seed with none prints none.
    let p = ptr("Rehearsing a seed's passphrase");
    let want = t22_seed(1, &p);
    let pw = "fi10-seed-pass";
    // create
    let mut c = c13::Cr::preset("owner-heir");
    c.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "m13a", pw);
    let s = m11_common::seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let o = c
        .clone()
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    code(&o, 0);
    assert_text(&err(&o), &want);
    assert!(!err(&o).contains(pw) && !out(&o).contains(pw));
    let plain = c13::Cr::preset("owner-heir").seeds_of(&[0, 1]).run();
    code(&plain, 0);
    assert!(
        !err(&plain).contains("passphrases are hard to remember"),
        "{}",
        err(&plain)
    );
    // upgrade
    let mut u = Up::new(c13::OH);
    u.seed_over
        .insert(0, Recipe::of(0, mr_codec::seeds::SeedLanguage::English, pw));
    let given = m11_common::seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u
        .clone()
        .with(&["--seeds", &given, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    code(&o, 0);
    assert_text(&err(&o), &want);
    assert!(!err(&o).contains(pw) && !out(&o).contains(pw));
    let none = Up::new(c13::OH);
    let given = m11_common::seeds_arg(&[&none.owners[0], &none.owners[1]]);
    let o = none.with(&["--seeds", &given]).run();
    code(&o, 0);
    assert!(
        !err(&o).contains("passphrases are hard to remember"),
        "{}",
        err(&o)
    );
}

// ---- the no-`mr` sheet --------------------------------------------------------------

/// Index of the sheet's heading in `n`.
fn sheet_at(n: &[String]) -> Option<usize> {
    n.iter().position(|l| l == "Recovery without mr")
}

#[test]
fn fi_no_mr_sheet_word_for_word_in_the_creator_kit_only() {
    // Spec §5c (the no-`mr` sheet, L13716-13734): J1's creator kit notes
    // carry the section "Recovery without mr" word for word after the
    // root-plate note, byte-identical with `mr --help`'s section and with and
    // without a root passphrase; no kit of a run without `--root`, nor Bob's,
    // carries it.
    // ST-C-16 (`SPEC_mr_sitting.md` §14.10, B49): step 5 in its phase-0 form.
    let s = section(8);
    let mut want = s[..2].to_vec();
    want.extend(
        crate::w1p0_stop7_texts::c8_body(&s[0], &s[2..].join("\n"))
            .split('\n')
            .map(str::to_owned),
    );
    let o = run_main(root_fixtures::j1(), "");
    let n = notes(&o, "alice");
    let at = sheet_at(&n).expect("the sheet in the creator's notes");
    assert_eq!(n[at..at + want.len()], want[..]);
    let rp = n
        .iter()
        .position(|l| l.starts_with("root 1's plate is an ms1 string"))
        .expect("the root-plate note");
    assert!(rp < at, "the sheet follows the root-plate note");
    let layout = n
        .iter()
        .position(|l| l.starts_with("if root 1 has a passphrase: never write it"))
        .expect("the layout note");
    assert!(
        at + want.len() <= layout,
        "the sheet precedes the layout note"
    );
    assert!(
        help().contains(&want.join("\n")),
        "the same text as `mr --help`'s section"
    );
    // With a root passphrase: the same sheet.
    let o2 = run_main(root_fixtures::j1(), "a passphrase");
    let n2 = notes(&o2, "alice");
    let at2 = sheet_at(&n2).expect("the sheet");
    assert_eq!(n2[at2..at2 + want.len()], want[..]);
    // Bob's kit and a run without `--root` carry none.
    assert_eq!(sheet_at(&notes(&o, "bob")), None);
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let plain = run_with_stdin(&j.create_args("main", false), "");
    code(&plain, 0);
    assert_eq!(sheet_at(&notes(&plain, "alice")), None);
    assert!(
        !out(&plain).contains("Recovery without mr"),
        "{}",
        out(&plain)
    );
}

#[test]
fn fi_no_mr_sheet_holds_no_ids_or_card_values() {
    // Spec §5c L13722 (SB1-I2, JB1-1): the sheet holds no "§", no T-number,
    // no review id and no value of the card (no index, fingerprint, set id
    // or digest), and is a route to be read alone.
    let want = section(8).join("\n");
    for bad in ["§", "review", "fold ", "B1"] {
        assert!(!want.contains(bad), "the sheet holds {bad:?}");
    }
    let words: Vec<&str> = want.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    for w in &words {
        let t = w.len() > 1 && w.starts_with('T') && w[1..].chars().all(|c| c.is_ascii_digit());
        assert!(!t, "a T-number in the sheet: {w}");
        let hex = (w.len() == 8 || w.len() == 16)
            && w.chars().all(|c| c.is_ascii_hexdigit())
            && w.chars().any(|c| c.is_ascii_digit());
        assert!(!hex, "a fingerprint-like value in the sheet: {w}");
    }
    let o = run_main(root_fixtures::j1(), "");
    let (id, digest) = (set_id_of(&o), {
        let t = out(&o);
        t.lines()
            .find_map(|l| l.trim().strip_prefix("card digest "))
            .and_then(|l| l.split(':').next())
            .expect("a digest")
            .to_owned()
    });
    assert!(!want.contains(&id) && !want.contains(&digest));
    // The index line's numbers are the run's values.
    let n = notes(&o, "alice");
    let index_line = n
        .iter()
        .find(|l| l.starts_with("root 1:"))
        .expect("the index line");
    let e = read_root(1, FX1.words).expect("a fixture root");
    let x = root_master(&e, "").expect("master");
    for link in (1..=15u8)
        .filter(|l| FX1.mask & (1 << (15 - l)) != 0)
        .map(|l| mr_codec::bip85::grown(&x, coin(Network::Main), l).expect("walk 2b"))
    {
        assert!(index_line.contains(&link.index.to_string()));
        assert!(
            !want.contains(&link.index.to_string()),
            "an index in the sheet"
        );
    }
    let at = sheet_at(&n).expect("the sheet");
    let sheet = n[at..at + section(8).len()].join("\n");
    assert!(!sheet.contains(&id) && !sheet.contains(&digest));
}

// ---- the root-plate note's pointers ----------------------------------------------------

#[test]
fn fi_root_plate_note_pointers() {
    // Spec §5c L13707-13710: the root-plate note has two pointers, each in
    // its own form: <the procedure pointer "Restoring from the root plate">
    // and `see "Recovery without mr", the sheet printed in these notes (also
    // in the toolkit manual's `mr` chapter)`, never `mr --help` alone.
    let first = ptr("Restoring from the root plate");
    let second = "see \"Recovery without mr\", the sheet printed in these notes (also in the toolkit manual's `mr` chapter)";
    for (j, roots) in [(root_fixtures::j1(), 1), (root_fixtures::j3b(), 2)] {
        let o = run_main(j, "");
        let n = notes(&o, "alice");
        for r in 1..=roots {
            let note = n
                .iter()
                .find(|l| l.starts_with(&format!("root {r}'s plate is an ms1 string")))
                .unwrap_or_else(|| panic!("no root-plate note for root {r}"));
            assert_text(
                note,
                &format!(
                    "which are what you load: {first}; without `mr`: {second}. A wallet that reads"
                ),
            );
            assert!(
                !note.contains("\"Recovery without mr\" in `mr --help`"),
                "{note}"
            );
        }
    }
}

// ---- the report's seats lines (build readings of fold I, item (8)) ----------------------

/// Spec §5c *Root mode*: root 1's "on no signer" line, the line after the
/// seats lines' block.
const ROOT_1_ON_NO_SIGNER: &str = "root 1 is on no signer: if you made it on one, first make sure that every other seed on that signer is written down elsewhere; only then wipe it there, before you deposit";

/// Spec §7 `create` *Root mode: report*: stdout holds `want`, in order, as
/// one block whose next line is root 1's "on no signer" line, and no other
/// stdout line holds " makes seat".
#[track_caller]
fn assert_seats_lines(o: &Output, want: &[&str]) {
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == want[0])
        .unwrap_or_else(|| panic!("no line {:?} in:\n{text}", want[0]));
    assert_eq!(
        ls.get(at..at + want.len()),
        Some(want),
        "the seats lines, in order, as one block:\n{text}"
    );
    assert_eq!(
        ls.get(at + want.len()).copied(),
        Some(ROOT_1_ON_NO_SIGNER),
        "the block's next line:\n{text}"
    );
    let makes: Vec<&str> = ls
        .iter()
        .copied()
        .filter(|l| l.contains(" makes seat"))
        .collect();
    assert_eq!(makes, want, "no other line holds \" makes seat\":\n{text}");
}

#[test]
fn fi_root_report_seats_lines_j1() {
    // (a) J1 (root FX1 {B, D}, `--seat-map B,D`).
    let o = run_main(root_fixtures::j1(), "");
    assert_seats_lines(&o, &["root 1 makes seats @0 and @1"]);
}

#[test]
fn fi_root_report_seats_lines_mask_b() {
    // (b) J1 with root FX5 {B} and the roles `alice=creator:B`,
    // `bob=heir:D` (Bob's D his own seed).
    let j = variant(&[&FX5], &["alice=creator:B", "bob=heir:D"], "B,D");
    let o = run_main(j, "");
    assert_seats_lines(&o, &["root 1 makes seat @0"]);
}

#[test]
fn fi_root_report_seats_lines_k1_two_roots() {
    // (c) J3b's roots (FX3 {B, C, D, G, H}, FX4 {E, F}) and roles on one
    // template (K = 1), `--seat-map B,C,E,F,H,D,G`.
    let j = Journey {
        template: "wsh(or_d(multi(3,@0,@1,@2,@3,@4),or_i(and_v(v:pkh(@5),older(52560)),and_v(v:pkh(@6),older(52560)))))".into(),
        shapes_file: None,
        seat_map: "B,C,E,F,H,D,G".into(),
        ..root_fixtures::j3b()
    };
    let o = run_main(j, "");
    assert_seats_lines(
        &o,
        &[
            "root 1 makes seats @0, @1, @4, @5 and @6",
            "root 2 makes seats @2 and @3",
        ],
    );
}

#[test]
fn fi_root_report_seats_lines_j3b() {
    // (d) J3b (K = 3).
    let o = run_main(root_fixtures::j3b(), "");
    assert_seats_lines(
        &o,
        &[
            "shape 0: root 1 makes seats @0, @1 and @3",
            "shape 1: root 1 makes seats @0, @1, @5 and @6",
            "shape 2: root 1 makes seats @3 and @5",
            "shape 0: root 2 makes seat @2",
            "shape 1: root 2 makes seats @2 and @4",
            "shape 2: root 2 makes seat @4",
        ],
    );
}

#[test]
fn fi_root_report_seats_lines_j3b_no_seat_shape() {
    // (e) J3b with `--seat-map B,C,H,D,E,F,G`: root 2 makes no seat of
    // shape 0, which gets no line.
    let j = Journey {
        seat_map: "B,C,H,D,E,F,G".into(),
        ..root_fixtures::j3b()
    };
    let o = run_main(j, "");
    assert_seats_lines(
        &o,
        &[
            "shape 0: root 1 makes seats @0, @1, @2 and @3",
            "shape 1: root 1 makes seats @0, @1, @2 and @6",
            "shape 2: root 1 makes seat @3",
            "shape 1: root 2 makes seats @4 and @5",
            "shape 2: root 2 makes seats @4 and @5",
        ],
    );
}

#[test]
fn pointer_body_stops_at_crlf_brace() {
    let files = [(
        PathBuf::new(),
        "fn first() {\r\n}\r\nfn second() {\r\n}\r\n".to_owned(),
    )];
    assert_eq!(fn_body(&files, "first").as_deref(), Some("fn first() {"));
}
