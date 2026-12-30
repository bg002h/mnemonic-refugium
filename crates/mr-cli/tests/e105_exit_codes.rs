//! Errata E105: `mr`'s exit codes under the constellation exit-code spec
//! (SPEC_constellation_exit_codes.md rev 6): the help legend (R11), usage
//! 64 against an input value 2 (decision 2), a secret on the command line 8,
//! `repair`'s sums (decisions 6, 7) and the write error's 32 (R8).

use crate::m11_common;
use m11_common::*;
use std::process::{Command, Stdio};

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// R11: the root `--help` ends with the legend, word for word.
#[test]
fn e105_help_ends_with_legend() {
    let o = mr(&["--help"]);
    code(&o, 0);
    assert!(
        out(&o).trim_end().ends_with(mr_cli::exit_codes::LEGEND),
        "{}",
        out(&o)
    );
}

/// Decision 2: a bad command line is 64 (an unknown flag, a bad setting),
/// with the usage trailer; a malformed input value is 2, though clap
/// refuses it.
#[test]
fn e105_usage_64_input_value_2() {
    let fx = Fx::new(OH);
    let card = fx.strings();
    // An unknown flag.
    let o = mr(&args("decode", &card, &["--network", "testnet", "--bogus"]));
    code(&o, 64);
    // A setting's value.
    let o = mr(&args("decode", &card, &["--network", "mainland"]));
    code(&o, 64);
    // An input's value (`--time`).
    let mut a = args(
        "current",
        &card,
        &["--network", "testnet", "--time", "soon"],
    );
    a.extend(["--height".to_owned(), "800000".to_owned()]);
    let o = mr(&a);
    code(&o, 2);
    // A card that is no mr1 string.
    let o = mr(&["decode", "mr1notacard", "--network", "testnet"]);
    code(&o, 2);
}

/// §3 test 5: a secret given on the command line is refused, 8, and not
/// echoed.
#[test]
fn e105_secret_on_argv_8() {
    let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let o = mr(&["decode", phrase, "--network", "testnet"]);
    code(&o, 8);
    assert!(!all(&o).contains("abandon abandon"), "{}", all(&o));
}

/// Final review M1: 8 is for the card parser's own refusal; when clap
/// reports another error (a trailing unknown flag) the run is a usage
/// error, 64, whatever order the arguments come in.
#[test]
fn e105_secret_flag_only_for_the_parsers_error() {
    for a in [
        ["decode", "garbage", "--bogus"],
        ["decode", "--bogus", "garbage"],
        ["repair", "garbage", "--bogus"],
    ] {
        let o = mr(&a);
        code(&o, 64);
        assert!(!all(&o).contains("garbage"), "{}", all(&o));
    }
    // The parser's own refusal alone stays 8.
    code(&mr(&["decode", "garbage"]), 8);
}

/// One character of `s` at `i` changed (`q` and `p` swap).
pub(crate) fn flip(s: &str, i: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    c[i] = if c[i] == 'q' { 'p' } else { 'q' };
    c.into_iter().collect()
}

/// Decisions 6 and 7: a clean card 0; a corrected chunked card 16, a
/// corrected one-string card 20; the §3 vector, one string corrected to no
/// card, 16 + 4 + 2 = 22; a lone chunk corrected 16 (the rest of the set
/// checks it). The chunked card is the corpus's, so no form is skipped
/// (review M6).
#[test]
fn e105_repair_sums() {
    let card = vector_chunks("m8_chunk_vec_chunked_card");
    assert_eq!(card.len(), 4, "{card:?}");
    let o = mr(&args("repair", &card, &["--network", "testnet"]));
    code(&o, 0);
    let mut bad = card.clone();
    bad[0] = flip(&bad[0], 12);
    let o = mr(&args("repair", &bad, &["--network", "testnet"]));
    code(&o, 16);
    has(&o, "the repaired card decodes");
    let o = mr(&["repair", &bad[0], "--network", "testnet"]);
    code(&o, 16);
    has(&o, "not a card on its own");
    let one = Fx::new(OH).strings();
    assert_eq!(one.len(), 1, "{one:?}");
    let o = mr(&args(
        "repair",
        &[flip(&one[0], 9)],
        &["--network", "testnet"],
    ));
    code(&o, 20);
    let o = mr(&["repair", "mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth"]);
    code(&o, 22);
    has(&o, "not a card");
}

/// A corpus vector's chunks.
pub(crate) fn vector_chunks(name: &str) -> Vec<String> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mr-codec/tests/vectors")
        .join(format!("{name}.json"));
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    v["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

/// Decision 7 (review M6): two or more chunks of a set with chunks missing
/// are corrected chunk by chunk, printed, and named as not the whole card:
/// 0 clean, 16 corrected.
#[test]
fn e105_repair_incomplete_set() {
    let chunks = vector_chunks("m8_chunk_vec_index_gap_refused");
    assert_eq!(chunks.len(), 3);
    let warning = "warning: these strings are chunks 0, 2-3 of a 4-chunk card (chunks are numbered from 0), not the whole card: chunk 1 is missing; give all 4 chunks to one `mr repair` call to check the card";
    let mut a = vec!["repair".to_owned()];
    a.extend(chunks.iter().cloned());
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(out(&o), format!("{}\n", chunks.join("\n")));
    has(&o, warning);
    let mut bad = chunks.clone();
    bad[0] = flip(&bad[0], 12);
    let mut a = vec!["repair".to_owned()];
    a.extend(bad.iter().cloned());
    let o = mr(&a);
    code(&o, 16);
    assert!(
        out(&o).ends_with(&format!("{}\n", chunks.join("\n"))),
        "{}",
        out(&o)
    );
    has(&o, warning);
}

/// Decision 6 as ruled 2026-11-26: a whole chunk set that reassembles to no
/// card is 2 with nothing printed on stdout; so is a clean string that is
/// no card.
#[test]
fn e105_repair_whole_set_no_card_prints_nothing() {
    // A content fault, and a content of another version than its strings,
    // which the version rule refuses in its own words.
    for (name, said) in [
        ("m8_chunk_vec_pad_extra_byte_refused", "are not a card"),
        (
            "m8_chunk_vec_reassembled_version7_unknown",
            "mr: mr1: the strings say version 1 and their content says version 7\n",
        ),
    ] {
        let mut a = vec!["repair".to_owned()];
        a.extend(vector_chunks(name));
        let o = mr(&a);
        code(&o, 2);
        assert_eq!(out(&o), "", "{name}");
        has(&o, said);
    }
    let o = mr(&["repair", "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth"]);
    code(&o, 2);
    assert_eq!(out(&o), "");
    has(&o, "is not a card");
}

/// R8: a stdout write error adds 32; a verb that succeeded exits 32.
#[test]
fn e105_write_error_adds_32() {
    let full = std::path::Path::new("/dev/full");
    if !full.exists() {
        eprintln!("skipped: no /dev/full here");
        return;
    }
    let fx = Fx::new(OH);
    let sink = std::fs::OpenOptions::new()
        .write(true)
        .open(full)
        .expect("/dev/full");
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["decode", &fx.strings()[0], "--network", "testnet"])
        .stdout(sink)
        .stderr(Stdio::piped())
        .output()
        .expect("run mr");
    let e = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(32), "{e}");
    assert!(e.contains("mr: cannot write the output"), "{e}");
    // R8 (review M6): 32 is added to a code that is not 0: the §3 vector's
    // 22 becomes 54, a corrected chunked card's 16 becomes 48.
    let mut bad = vector_chunks("m8_chunk_vec_chunked_card");
    bad[0] = flip(&bad[0], 12);
    for (a, want) in [
        (
            vec![
                "repair".to_owned(),
                "mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth".to_owned(),
            ],
            54,
        ),
        (
            std::iter::once("repair".to_owned())
                .chain(bad)
                .chain(["--network".to_owned(), "testnet".to_owned()])
                .collect(),
            48,
        ),
    ] {
        let sink = std::fs::OpenOptions::new()
            .write(true)
            .open(full)
            .expect("/dev/full");
        let o = Command::new(env!("CARGO_BIN_EXE_mr"))
            .args(&a)
            .stdout(sink)
            .stderr(Stdio::piped())
            .output()
            .expect("run mr");
        let e = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(want), "{a:?}: {e}");
        assert!(e.contains("mr: cannot write the output"), "{e}");
    }
}

#[test]
fn e105_verb_help_bits() {
    use clap::CommandFactory;
    for command in mr_cli::Cli::command().get_subcommands() {
        let o = mr(&[command.get_name(), "--help"]);
        code(&o, 0);
        assert!(
            out(&o)
                .trim_end()
                .lines()
                .last()
                .unwrap()
                .starts_with("Exit bits:"),
            "{}",
            command.get_name()
        );
    }
}

/// `current` exits 1 when no epoch is left, so its help says so.
#[test]
fn e105_current_help_names_bit_1() {
    let o = mr(&["current", "--help"]);
    code(&o, 0);
    let text = out(&o);
    let last = text.trim_end().lines().last().unwrap();
    assert!(last.contains("1 mismatch"), "{last}");
}

#[test]
fn e105_invalid_template_before_missing_role() {
    code(&mr(&["create", "garbage("]), 2);
}
