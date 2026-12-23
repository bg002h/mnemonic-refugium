//! Fold I, phase FI-2 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-2): the published-root scan (spec §5c *Root mode*, L13599–13617 at
//! `11b3cdde`). It lives in the CLI test binary, beside
//! `root_fixtures::TEST_FIXTURE_TAILS`, and reads both lists.
//!
//! "A test in this repo scans the spec, TRACE and this repo's test sources
//! (`crates/*/tests/**`, string literals in `crates/*/src/**`) for letter-A
//! 24-word phrases and `mr root` inputs, and fails on one whose tail is in
//! neither `PUBLISHED_TEST_TAILS` nor `TEST_FIXTURE_TAILS`." A fixture tail
//! found outside `crates/*/tests/**` fails it too (B6: "a
//! `TEST_FIXTURE_TAILS` tail found outside `crates/*/tests/**`, in `src`,
//! the spec or TRACE, fails it").
//!
//! What it reads as a phrase or an input (plan Appendix A7, widened to the
//! three sources): any window of 24 English list words with a valid
//! checksum and word 1 in block A; a run of exactly 237 coin flips (`H`/`T`,
//! or `1`/`0`), whitespace inside the run ignored; a run of at least 92
//! dice rolls (`1` … `6`), whitespace ignored; pill draws: a run of
//! exactly 22 English list words bounded by anything that is not a list
//! word, or a span of exactly 22 with only whitespace between them bounded
//! by any other character.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bitcoin::hashes::{Hash, sha256};
use mr_codec::bip85::PUBLISHED_TEST_TAILS;

use crate::root_fixtures;

/// Where a scanned text lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// `crates/*/tests/**`: fixtures allowed.
    Tests,
    /// String literals in `crates/*/src/**`.
    Src,
    /// The spec.
    Spec,
    /// TRACE.
    Trace,
}

/// One phrase or input found.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    kind: &'static str,
    tail: String,
}

fn index() -> &'static HashMap<&'static str, u16> {
    static I: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    I.get_or_init(|| {
        mr_codec::seeds::SeedLanguage::English
            .words()
            .iter()
            .enumerate()
            .map(|(i, w)| (*w, i as u16))
            .collect()
    })
}

/// 237 bits (`bits[0]` first) as 60 hex digits, right-aligned.
fn tail_of_bits(bits: &[bool]) -> String {
    assert_eq!(bits.len(), 237);
    let mut v = [0u8; 30];
    for (i, b) in bits.iter().enumerate() {
        if *b {
            let j = 3 + i;
            v[j / 8] |= 1 << (7 - j % 8);
        }
    }
    v.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn bits_of(bytes: &[u8]) -> Vec<bool> {
    bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1 == 1))
        .collect()
}

fn index_bits(ix: &[u16]) -> Vec<bool> {
    ix.iter()
        .flat_map(|x| (0..11).rev().map(move |i| (x >> i) & 1 == 1))
        .collect()
}

/// Every phrase and input in `text`.
fn scan_text(text: &str) -> Vec<Found> {
    let ix = index();
    let mut out = Vec::new();
    // Words: split at anything that is not a lower-case letter.
    let toks: Vec<&str> = text
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let mut run: Vec<u16> = Vec::new();
    let flush = |run: &mut Vec<u16>, out: &mut Vec<Found>| {
        if run.len() == 22 {
            out.push(Found {
                kind: "pills",
                tail: tail_of_bits(&index_bits(run)[..237]),
            });
        }
        for w in run.windows(24) {
            if w[0] >= 128 {
                continue;
            }
            let bits = index_bits(w);
            let e: Vec<u8> = bits[..256]
                .chunks(8)
                .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
                .collect();
            let check = sha256::Hash::hash(&e).to_byte_array()[0];
            let typed = bits[256..].iter().fold(0u8, |a, b| (a << 1) | u8::from(*b));
            if check == typed {
                out.push(Found {
                    kind: "phrase",
                    tail: tail_of_bits(&bits[19..256]),
                });
            }
        }
        run.clear();
    };
    for t in &toks {
        match ix.get(t) {
            Some(i) => run.push(*i),
            None => flush(&mut run, &mut out),
        }
    }
    flush(&mut run, &mut out);
    // Pills, also: a span of exactly 22 list words with only whitespace
    // between them, bounded by any other character (a quote, a backtick, a
    // colon), so a list word before the opening quote (`input: "…"`) does
    // not hide them.
    for span in text.split(|c: char| !(c.is_ascii_lowercase() || c.is_whitespace())) {
        let w: Vec<&str> = span.split_whitespace().collect();
        if w.len() != 22 {
            continue;
        }
        let Some(run): Option<Vec<u16>> = w.iter().map(|t| ix.get(t).copied()).collect() else {
            continue;
        };
        out.push(Found {
            kind: "pills",
            tail: tail_of_bits(&index_bits(&run)[..237]),
        });
    }
    // Coins and dice: runs of their characters, whitespace inside a run
    // ignored, anything else ending it.
    for (kind, set) in [("coins", "HT"), ("coins", "10"), ("dice", "123456")] {
        let mut run = String::new();
        let end = |run: &mut String, out: &mut Vec<Found>| {
            let n = run.len();
            if kind == "coins" && n == 237 {
                let bits: Vec<bool> = run.chars().map(|c| c == 'H' || c == '1').collect();
                out.push(Found {
                    kind,
                    tail: tail_of_bits(&bits),
                });
            } else if kind == "dice" && n >= 92 {
                let h = sha256::Hash::hash(run.as_bytes()).to_byte_array();
                out.push(Found {
                    kind,
                    tail: tail_of_bits(&bits_of(&h)[..237]),
                });
            }
            run.clear();
        };
        for c in text.chars() {
            if set.contains(c) {
                run.push(c);
            } else if !c.is_whitespace() {
                end(&mut run, &mut out);
            }
        }
        end(&mut run, &mut out);
    }
    // One finding per phrase or input, however many rules see it.
    let mut seen = BTreeSet::new();
    out.retain(|f| seen.insert((f.kind, f.tail.clone())));
    out
}

/// The string literals of a Rust source, one per line (escapes `\n`, `\t`
/// and a line-continuation read as spaces); comments, char literals and
/// code dropped.
fn string_literals(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            '\'' => {
                // A char literal ('x', '\n', '\u{..}') or a lifetime.
                if c.get(i + 1) == Some(&'\\') {
                    i += 2;
                    while i < c.len() && c[i] != '\'' {
                        i += 1;
                    }
                    i += 1;
                } else if c.get(i + 2) == Some(&'\'') {
                    i += 3;
                } else {
                    i += 1;
                }
            }
            'r' if (c.get(i + 1) == Some(&'"') || c.get(i + 1) == Some(&'#'))
                && (i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_')) =>
            {
                let mut j = i + 1;
                let mut hashes = 0;
                while c.get(j) == Some(&'#') {
                    hashes += 1;
                    j += 1;
                }
                if c.get(j) != Some(&'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                let close: Vec<char> = std::iter::once('"')
                    .chain(std::iter::repeat_n('#', hashes))
                    .collect();
                while j < c.len() && !c[j..].starts_with(&close) {
                    out.push(c[j]);
                    j += 1;
                }
                out.push('\n');
                i = j + close.len();
            }
            '"' => {
                let mut j = i + 1;
                while j < c.len() && c[j] != '"' {
                    if c[j] == '\\' {
                        out.push(' ');
                        j += 2;
                        continue;
                    }
                    out.push(c[j]);
                    j += 1;
                }
                out.push('\n');
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// Why a finding fails the scan, or `None`.
fn problem(place: Place, f: &Found) -> Option<String> {
    let published = PUBLISHED_TEST_TAILS.iter().any(|p| p.tail == f.tail);
    let fixture = root_fixtures::TEST_FIXTURE_TAILS.contains(&f.tail.as_str());
    if !published && !fixture {
        return Some(format!(
            "{} with tail {} is in neither list",
            f.kind, f.tail
        ));
    }
    if fixture && !published && place != Place::Tests {
        return Some(format!(
            "{} with fixture tail {} outside crates/*/tests/**",
            f.kind, f.tail
        ));
    }
    None
}

/// The problems of `text` read at `place`.
fn problems(place: Place, text: &str) -> Vec<String> {
    let text = if place == Place::Src {
        string_literals(text)
    } else {
        text.to_owned()
    };
    scan_text(&text)
        .iter()
        .filter_map(|f| problem(place, f))
        .collect()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Every scanned file and its place.
fn scanned() -> Vec<(PathBuf, Place)> {
    let r = root();
    let mut out = vec![
        (r.join("design/SPEC_refugium_mr1.md"), Place::Spec),
        (r.join("design/TRACE_mr_v0_1.md"), Place::Trace),
    ];
    for c in std::fs::read_dir(r.join("crates")).unwrap().flatten() {
        let mut t = Vec::new();
        files_under(&c.path().join("tests"), &mut t);
        out.extend(t.into_iter().map(|p| (p, Place::Tests)));
        let mut s = Vec::new();
        files_under(&c.path().join("src"), &mut s);
        out.extend(
            s.into_iter()
                .filter(|p| p.extension().is_some_and(|e| e == "rs"))
                .map(|p| (p, Place::Src)),
        );
    }
    out
}

fn read(p: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned()
}

#[test]
fn fi_root_scan_every_letter_a_phrase_is_listed() {
    // Spec §5c L13599: the scan over the spec, TRACE, `crates/*/tests/**`
    // (the corpus vectors `tests/vectors/*.json` and the snapshots
    // included) and the string literals of `crates/*/src/**`. The five
    // pre-fold m10a tails pass through `PUBLISHED_TEST_TAILS` (plan D10).
    let files = scanned();
    assert!(files.len() > 400, "{} files", files.len());
    let mut bad = Vec::new();
    let mut found = BTreeSet::new();
    for (p, place) in &files {
        let text = read(p);
        for msg in problems(*place, &text) {
            bad.push(format!("{}: {msg}", p.display()));
        }
        let text = if *place == Place::Src {
            string_literals(&text)
        } else {
            text
        };
        for f in scan_text(&text) {
            found.insert(f.tail);
        }
    }
    assert!(
        bad.is_empty(),
        "{} unlisted or misplaced:\n{}",
        bad.len(),
        bad.join("\n")
    );
    // The scan reaches every fixture (in `root_fixtures/mod.rs`) and the
    // spec's printed roots and the m10a tails.
    for t in root_fixtures::TEST_FIXTURE_TAILS {
        assert!(found.contains(t), "fixture tail {t} not found by the scan");
    }
    for p in PUBLISHED_TEST_TAILS
        .iter()
        .filter(|p| p.name.contains("m10a_"))
    {
        assert!(found.contains(p.tail), "{} not found by the scan", p.name);
    }
}

/// A letter-A phrase of `label`'s hash (built at run time, never a
/// literal).
fn phrase(label: &str) -> String {
    let mut e = sha256::Hash::hash(label.as_bytes()).to_byte_array();
    e[0] &= 0x0f;
    e[1] |= 0x80; // mask bit B: a root
    let mut bits = bits_of(&e);
    bits.extend(bits_of(&sha256::Hash::hash(&e).to_byte_array()[..1]));
    let en = mr_codec::seeds::SeedLanguage::English.words();
    bits.chunks(11)
        .map(|c| en[c.iter().fold(0usize, |a, b| (a << 1) | usize::from(*b))])
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn fi_root_scan_flags_an_unlisted_or_misplaced_tail() {
    // Spec §5c L13599, and B6's misplaced case: a letter-A phrase or a `mr
    // root` input whose tail is in neither list fails the scan; a fixture
    // tail outside `crates/*/tests/**` fails it; a listed one passes.
    let unlisted = phrase("fi2 scan unlisted");
    let in_test = format!("let w = \"{unlisted}\";\n");
    assert_eq!(
        problems(Place::Tests, &in_test).len(),
        1,
        "an unlisted phrase"
    );
    assert_eq!(
        problems(Place::Spec, &format!("words `{unlisted}`")).len(),
        1
    );
    assert_eq!(
        problems(Place::Src, &in_test).len(),
        1,
        "a src string literal"
    );
    // Outside a string literal, `src` is not scanned (a comment).
    assert!(problems(Place::Src, &format!("// {unlisted}\n")).is_empty());
    // The raw inputs of the three sources.
    let h: Vec<bool> = bits_of(&sha256::Hash::hash(b"fi2 scan coins").to_byte_array())
        .into_iter()
        .chain(bits_of(
            &sha256::Hash::hash(b"fi2 scan coins 2").to_byte_array(),
        ))
        .take(237)
        .collect();
    let coins: String = h.iter().map(|b| if *b { 'H' } else { 'T' }).collect();
    let spaced: String = coins
        .chars()
        .enumerate()
        .flat_map(|(i, c)| [c, if i % 40 == 39 { '\n' } else { ' ' }])
        .collect();
    assert_eq!(
        problems(Place::Tests, &format!("\"{spaced}\"")).len(),
        1,
        "coins"
    );
    let dice: String = sha256::Hash::hash(b"fi2 scan dice")
        .to_byte_array()
        .iter()
        .chain(
            sha256::Hash::hash(b"fi2 scan dice 2")
                .to_byte_array()
                .iter(),
        )
        .chain(
            sha256::Hash::hash(b"fi2 scan dice 3")
                .to_byte_array()
                .iter(),
        )
        .map(|b| char::from(b'1' + b % 6))
        .take(95)
        .collect();
    assert_eq!(
        problems(Place::Tests, &format!("rolls: {dice}.")).len(),
        1,
        "dice"
    );
    let pills: Vec<&str> = unlisted.split(' ').skip(2).take(22).collect();
    assert_eq!(
        problems(Place::Tests, &format!("draws: {}.", pills.join(" "))).len(),
        1,
        "pills"
    );
    // A fixture root in a test source passes; in `src`, the spec or TRACE
    // it fails.
    let fx = format!("const R: &str = \"{}\";\n", root_fixtures::FX1.words);
    assert!(problems(Place::Tests, &fx).is_empty());
    for place in [Place::Src, Place::Spec, Place::Trace] {
        let p = problems(place, &fx);
        assert_eq!(p.len(), 1, "{place:?}");
        assert!(p[0].contains("fixture tail"), "{p:?}");
    }
    for i in root_fixtures::FIXTURE_INPUTS {
        let t = format!("const D: &str = \"{}\";\n", i.input);
        assert!(problems(Place::Tests, &t).is_empty(), "{}", i.name);
        assert_eq!(problems(Place::Src, &t).len(), 1, "{}", i.name);
    }
    // The spec's dice root, listed, passes anywhere.
    let dice_root = "anxiety able proof crumble ship rug soul miss report rural muffin bicycle fury exchange evolve stable absurd also rebuild mango useless mixture carry joy";
    for place in [Place::Tests, Place::Src, Place::Spec, Place::Trace] {
        assert!(
            problems(place, &format!("\"{dice_root}\"")).is_empty(),
            "{place:?}"
        );
    }
}

#[test]
fn fi_root_no_fixture_list_or_feature_in_src() {
    // Spec §5c L13609: "No `mr` build knows them: there is **no cargo
    // feature** and no environment switch, so the binary accepts a fixture
    // root exactly as it accepts any fresh root, and every build behaves
    // alike."
    let r = root();
    // The published list is the only tail list `src` holds, and it holds
    // no fixture tail.
    assert!(
        !PUBLISHED_TEST_TAILS.is_empty(),
        "the published list is in src"
    );
    for p in PUBLISHED_TEST_TAILS {
        assert!(
            !root_fixtures::TEST_FIXTURE_TAILS.contains(&p.tail),
            "{} is a fixture tail",
            p.name
        );
    }
    // No cargo feature in any manifest.
    for m in [
        r.join("Cargo.toml"),
        r.join("crates/mr-codec/Cargo.toml"),
        r.join("crates/mr-cli/Cargo.toml"),
    ] {
        let text = read(&m);
        assert!(
            !text.lines().any(|l| l.trim() == "[features]"),
            "{}: a [features] table",
            m.display()
        );
    }
    // No `cfg(feature …)`, no environment read, no fixture name, tail,
    // root or input anywhere in `src` (comments included).
    let mut srcs = Vec::new();
    for c in ["mr-codec", "mr-cli"] {
        files_under(&r.join("crates").join(c).join("src"), &mut srcs);
    }
    assert!(srcs.len() > 40);
    let mut needles: Vec<String> = vec![
        "TEST_FIXTURE_TAILS".into(),
        "root_fixtures".into(),
        "cfg(feature".into(),
        "env::var".into(),
        "var_os(".into(),
    ];
    needles.extend(
        root_fixtures::TEST_FIXTURE_TAILS
            .iter()
            .map(|t| t.to_string()),
    );
    needles.extend(
        root_fixtures::FIXTURE_ROOTS
            .iter()
            .map(|f| f.words.to_owned()),
    );
    needles.extend(
        root_fixtures::FIXTURE_INPUTS
            .iter()
            .map(|f| f.input.to_owned()),
    );
    let mut bad = Vec::new();
    for p in srcs
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
    {
        let text = read(p);
        for n in &needles {
            if text.contains(n.as_str()) {
                bad.push(format!("{}: {}", p.display(), &n[..n.len().min(24)]));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
