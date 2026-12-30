//! Fold I, phase FI-9 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-9; spec §7 `create` *The ms1 restore note* L22138-22160 and the
//! `member --for-spend` recipe's step (4) L22178-22188): the printed
//! `ms-cli` commands, items (10) and (10a). The plate is read on stdin
//! (`ms decode -`, ended with Ctrl-D), never quoted on the command line, and
//! step (4) carries the root-plate clause. The expected texts are the
//! spec's, written with the line breaks of the spec's source joined by one
//! space.
//!
//! The renamed rows `jf6_s50_12_ms1_restore_note_reads_the_plate_on_stdin`
//! and `jf6_s50_12_recipe_step_four_reads_the_plate_on_stdin` stay in
//! `jf6_items.rs`; `pr43_ms1_restore_note_language_placeholder` and
//! `jf4_16_recipe_step_four_says_how_an_ms1_seed_reaches_a_signer` are
//! re-quoted in place.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common as c13;

use m11_common::*;
use m12_common::*;

/// Spec L22183-22188: the root-plate clause, printed in every recipe that
/// has the ms1 clause. The spec's `'root <n>, letter A …'` marks the rest of
/// the label with an ellipsis; plan item (10) quotes it `"root <n>, letter
/// A"`, and `jf2_s5_forspend_recipe_runnable_commands` forbids a literal
/// `…` in the recipe, so the printed text stops at `A`.
const ROOT_PLATE_CLAUSE: &str = "never a root plate (labelled 'may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device', or 'root <n>, letter A'): on the offline computer, `mr child`, the plate typed at its prompt, prints the words of the seeds it made";

/// Spec L22180-22183: the ms1 clause of step (4).
const MS1_CLAUSE: &str = "for a seed held as an ms1 plate, restore it from its words on a new or empty signer, and on no other unless its own seed is backed up: on the offline computer, in a shell started with history off, `ms decode -`, type the plate's string and end with Ctrl-D, never the string on the command line; ";

/// The heir's `--for-spend` run on the owner-heir card (seed of seat 1, the
/// plate of seat 0): its stderr.
fn recipe_given(seeds: bool) -> String {
    let fx = Fx::new(OH);
    let (s1, p0, p1) = (fx.ms1(1), fx.plate(0), fx.plate(1));
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    if seeds {
        rest.extend(["--seeds", &s1, "--keys", &p0]);
    } else {
        rest.extend(["--keys", &p0, &p1]);
    }
    rest.push("--for-spend");
    let o = mr(&args("member", &fx.strings(), &rest));
    code(&o, 0);
    err(&o).replace("\r\n", "\n")
}

/// The recipe's step (4) line.
fn step_four(e: &str) -> String {
    e.lines()
        .find(|l| l.starts_with("(4) "))
        .unwrap_or_else(|| panic!("no step (4) in:\n{e}"))
        .to_owned()
}

#[test]
fn fi_recipe_step_four_root_plate_clause() {
    // Spec L22183: the clause follows the ms1 clause, whole, in every
    // recipe that has the ms1 clause; a recipe given no seed has neither.
    let four = step_four(&recipe_given(true));
    assert!(
        four.contains(&format!("{MS1_CLAUSE}{ROOT_PLATE_CLAUSE}")),
        "{four}"
    );
    assert!(!four.contains('…'), "{four}");
    let none = step_four(&recipe_given(false));
    assert!(!none.contains("never a root plate"), "{none}");
    assert!(!none.contains("ms1 plate"), "{none}");
}

/// Every `ms decode` in `text` is `ms decode -` or
/// `ms decode --language LANGUAGE -`, and there is at least one.
fn assert_decodes_read_stdin(what: &str, text: &str) {
    let mut found = 0;
    for (at, _) in text.match_indices("ms decode") {
        found += 1;
        let rest = &text[at + "ms decode".len()..];
        assert!(
            rest.starts_with(" -`") || rest.starts_with(" --language LANGUAGE -`"),
            "{what}: `ms decode` not read on stdin: {:?}",
            &rest[..rest.len().min(60)]
        );
    }
    assert!(found > 0, "{what}: no `ms decode` printed");
}

#[test]
fn fi_no_printed_ms_decode_quoted_or_language_without_dash() {
    // Spec L22142, L22158: no printed `ms decode` takes the plate on its
    // command line, and `--language LANGUAGE` ends with the dash.
    assert_decodes_read_stdin("MS1_RESTORE_NOTE", mr_codec::kits::MS1_RESTORE_NOTE);
    let o = c13::Cr::new(c13::MULTI).seeds_of(&[0, 1, 2]).run();
    code(&o, 0);
    let all = format!("{}{}", out(&o), err(&o));
    assert_decodes_read_stdin("a create run", &all);
    assert_decodes_read_stdin("the recipe", &step_four(&recipe_given(true)));
    for text in [&all, &step_four(&recipe_given(true))] {
        assert!(!text.contains("MS1_PLATE"), "{text}");
        assert!(!text.contains("ms decode \""), "{text}");
        assert!(!text.contains("ms decode `"), "{text}");
    }
}
