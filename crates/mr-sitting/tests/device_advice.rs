//! No text of `mr-sitting`, `mr` or their printed pages tells a holder to
//! wipe (reset, erase) a signing device before it says what must be true
//! first: the device may hold the only copy of a seed.
//!
//! The test reads every string literal of the three crates' sources (test
//! files apart). Each use of the words below must be a refusal ("do not",
//! "never", "none of them"), or come after the condition in the same block of
//! text, or be named in [`NOT_A_SIGNING_DEVICE`].

use std::path::{Path, PathBuf};

/// The verbs that destroy what a device holds.
const DESTROY: &[&str] = &[
    "wipe",
    "wipes",
    "wiped",
    "wiping",
    "erase",
    "erases",
    "erased",
    "erasing",
    "reset",
    "resets",
    "resetting",
    "factory",
    "clear the signer",
    "clear the device",
    "clear that signer",
    "clear that device",
    "delete the seed",
    "delete its seed",
    "overwrite the seed",
    "overwrite its seed",
];

/// The condition, in the words the texts use.
const CONDITION: &[&str] = &["unless its own seed is backed up", "written down elsewhere"];

/// The words before a use that make it a refusal.
const REFUSED: &[&str] = &["do not ", "never ", "nothing to "];

/// The words after a use that make it a refusal.
const REFUSED_AFTER: &[&str] = &["wipe none", "wipes none", "wipe nothing"];

/// Uses that are not about a signing device: the offline computer, this
/// program's memory and files, the SeedHammer and its emulator. A phrase
/// covers the uses inside it.
const NOT_A_SIGNING_DEVICE: &[&str] = &[
    // The offline computer. "Step 5" of "Words printed without a card" wipes
    // that computer.
    "wipe the offline computer",
    "wiping the offline computer",
    "wipes the offline computer",
    "the offline computer wiped",
    "wipe line",
    "the seeds are wiped before the wallet is delivered",
    "the pixels were called wiped",
    "before it could wipe that photo",
    "{wipe_line}",
    "{sitting_wipe_clause}",
    "**wiping**, as",
    "is wiped by shutting it down",
    "is wiped once, at its end",
    "when to wipe: once, at the end",
    "a wipe in the middle deletes",
    "which the wipe at the end of step 9",
    "the wipe deletes",
    "and the wipe.",
    "wipe as step 5",
    // This program's memory and files.
    "wiped when the sitting ends",
    "bytes for the wipe",
    "wipes the seeds",
    "passphrases are wiped",
    "wipe your secrets",
    "wipes your secrets",
    "which it wipes when it ends",
    "this program wipes its memory",
    "now wiped (overwritten, then deleted)",
    "wipes every seed it made or read from its memory",
    "say what was wiped",
    "could not be wiped",
    "could wipe the seeds in its memory",
    "the plates file is wiped",
    "failed wipe adds 32",
    "wipe removed a read-only file",
    "try to wipe it when practice ends",
    "wipes the file when this practice ends",
    // The SeedHammer and its emulator.
    "wipe or readback failed",
    "erase-sealed",
    "erased, left or unused",
    "step erases it",
    "until it is erased (the steel",
    "erases the sealed payload",
    "erased and reads back blank",
    "bytes are not erased",
    "are not erased): erase it again",
    "seedhammer was not erased",
    "cannot be erased",
    "without erasing",
    "erase the sealed payload",
    "seedhammer is erased",
    "type erase, or type gone",
    "must be erased before this run",
    "cannot erase it now",
    "already erased with mr-sitting",
    "not erased at this step",
    "emulator file {path} was not erased",
    "erases the payload from the seedhammer",
    "erases the emulator file",
    "erases the seedhammer",
    "erase the practice payload",
    "erase sealed region",
    "erases this sitting's sealed payload",
    "keep the seedhammer and erase it later",
    "erase it and go back?",
];

/// A text that is no more than this: the title of the SeedHammer's question.
const TITLE: &str = "erase first";

/// Words that tell which signer a seed may be loaded on, besides the
/// [`CONDITION`]: it holds nothing.
const EMPTY: &[&str] = &[
    "new or empty",
    "test signer",
    "whose own seed is backed up",
    "never in place of a seed that is not backed up",
    "only once that seed is backed up",
];

/// Uses of "load" that put no seed on a signer, or name one that is already
/// there.
const NOT_A_LOAD: &[&str] = &[
    // A refusal that `REFUSED` does not see.
    "never load a replacement seed",
    "who cannot load the seat's seed",
    "load nothing",
    "load them into no wallet",
    // The holder's own seed.
    "holder loads their own seed",
    // The signer is named new.
    "load each letter's words into its own new signer",
    "load each of your own letters' words (never an heir's) on its own new signer",
    // The pointer of the root plate's note: the page it names has the signer.
    "which are what you load",
    // A value put in: the text itself is read where it stands.
    "{load}",
    // The same screen says the condition (`DEVICE_CONDITION`).
    "its words are shown to load on {person}'s signer",
    "l: load seed {letter} later",
    "l: load later",
    "load later",
    "{who} can load seed {letter} later",
    "{who} loads seed {l} later from the backup page",
    "{who} loads seed {l} later from this page. {}",
    "then load seed {l} on {who}'s signing device. {}",
    "one more to load seed {l} later",
    // What a device or a program does.
    "word 24 would load the root as its seed",
    "so it can load this seed on an offline machine",
    "then load the psbt",
    "load each signing device and register it",
    // The SeedHammer and its emulator.
    "w to load the seedhammer again",
    "an earlier load may still be on it",
    "load that file with load sealed region",
    "asked to load a systemwide payload",
];

/// The workspace's crates that print to a holder.
const CRATES: &[&str] = &["mr-sitting", "mr-cli", "mr-codec"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a source folder") {
        let p = e.expect("an entry").path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if p.is_dir() {
            if !name.ends_with("tests") {
                sources(&p, out);
            }
        } else if (name.ends_with(".rs") || name.ends_with(".in")) && !name.ends_with("tests.rs") {
            out.push(p);
        }
    }
}

/// The string literals of Rust source, unescaped as far as the words need.
fn literals(src: &str) -> Vec<String> {
    let c: Vec<char> = src.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if at(i + 1) == '/' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if at(i + 1) == '*' => {
                let mut depth = 1;
                i += 2;
                while i < c.len() && depth > 0 {
                    if c[i] == '*' && at(i + 1) == '/' {
                        depth -= 1;
                        i += 2;
                    } else if c[i] == '/' && at(i + 1) == '*' {
                        depth += 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            '\'' if at(i + 1) == '\\' => {
                i += 3;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if at(i + 2) == '\'' => i += 3,
            'r' if (i == 0 || !ident(c[i - 1]) || c[i - 1] == 'b')
                && (at(i + 1) == '"' || at(i + 1) == '#') =>
            {
                let mut j = i + 1;
                while at(j) == '#' {
                    j += 1;
                }
                let hashes = j - i - 1;
                if at(j) != '"' {
                    i += 1;
                    continue;
                }
                j += 1;
                let mut s = String::new();
                while j < c.len() && !(c[j] == '"' && (1..=hashes).all(|k| at(j + k) == '#')) {
                    s.push(c[j]);
                    j += 1;
                }
                out.push(s);
                i = j + 1 + hashes;
            }
            '"' => {
                let mut j = i + 1;
                let mut s = String::new();
                while j < c.len() && c[j] != '"' {
                    if c[j] == '\\' {
                        match at(j + 1) {
                            '\n' => {
                                j += 2;
                                while at(j).is_whitespace() {
                                    j += 1;
                                }
                                continue;
                            }
                            'n' => s.push('\n'),
                            other => s.push(other),
                        }
                        j += 2;
                    } else {
                        s.push(c[j]);
                        j += 1;
                    }
                }
                out.push(s);
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// A text's blocks: its paragraphs and list items, each on one line, lower
/// case. A condition in one block does not cover another.
fn blocks(text: &str) -> Vec<String> {
    let item = |line: &str| {
        let l = line.trim_start();
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        l.starts_with("- ") || (digits > 0 && l[digits..].starts_with(". "))
    };
    let mut out = vec![String::new()];
    for line in text.lines() {
        if line.trim().is_empty() || item(line) {
            out.push(String::new());
        }
        let last = out.last_mut().expect("a block");
        for w in line.split_whitespace() {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(&w.to_lowercase());
        }
    }
    // One word is a value in the code (a state, a command's name), not advice.
    out.retain(|b| b.contains(' '));
    out
}

/// The uses of a destroying word in `block` that no condition and no refusal
/// covers, as the text from a little before each use.
fn bare_uses(block: &str) -> Vec<String> {
    if block == TITLE {
        return Vec::new();
    }
    let covered = |p: usize| {
        NOT_A_SIGNING_DEVICE.iter().any(|phrase| {
            block
                .match_indices(phrase)
                .any(|(q, _)| q <= p && p < q + phrase.len())
        })
    };
    let letter = |ch: Option<char>| ch.is_some_and(char::is_alphabetic);
    let mut out = Vec::new();
    for word in DESTROY {
        for (p, _) in block.match_indices(word) {
            let (before, after) = block.split_at(p);
            if letter(before.chars().next_back()) || letter(after[word.len()..].chars().next()) {
                continue;
            }
            if covered(p)
                || REFUSED.iter().any(|r| before.ends_with(r))
                || REFUSED_AFTER.iter().any(|r| after.starts_with(r))
                || CONDITION.iter().any(|c| before.contains(c))
            {
                continue;
            }
            let mut from = p.saturating_sub(60);
            while !block.is_char_boundary(from) {
                from -= 1;
            }
            let mut to = (p + 60).min(block.len());
            while !block.is_char_boundary(to) {
                to += 1;
            }
            out.push(block[from..to].to_owned());
        }
    }
    out
}

/// The uses of "load" (or of "seed on a signer") in `block` that say nothing
/// of what the signer may hold: neither the condition nor an empty signer
/// anywhere in the block, and no refusal.
fn bare_loads(block: &str) -> Vec<String> {
    if CONDITION.iter().chain(EMPTY).any(|c| block.contains(c)) {
        return Vec::new();
    }
    let letter = |ch: Option<char>| ch.is_some_and(|c| c.is_alphabetic() || c == '-' || c == '_');
    let mut out = Vec::new();
    for word in [
        "load",
        "loads",
        "seed on a signer",
        "restore it on",
        "own generator",
    ] {
        for (p, _) in block.match_indices(word) {
            let (before, after) = block.split_at(p);
            let covered = NOT_A_LOAD.iter().any(|phrase| {
                block
                    .match_indices(phrase)
                    .any(|(q, _)| q <= p && p < q + phrase.len())
            });
            if letter(before.chars().next_back())
                || letter(after[word.len()..].chars().next())
                || covered
                || REFUSED.iter().any(|r| before.ends_with(r))
            {
                continue;
            }
            let from = (0..=p.saturating_sub(60))
                .rev()
                .find(|&i| block.is_char_boundary(i));
            let to = ((p + 60).min(block.len())..=block.len()).find(|&i| block.is_char_boundary(i));
            out.push(block[from.unwrap_or(0)..to.unwrap_or(block.len())].to_owned());
        }
    }
    out
}

#[test]
fn device_load_advice_says_which_signer() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/");
    let mut files = Vec::new();
    for name in CRATES {
        sources(&crates.join(name).join("src"), &mut files);
    }
    files.sort();
    let mut bare = Vec::new();
    let mut unused: Vec<&str> = NOT_A_LOAD.to_vec();
    for f in &files {
        let src = std::fs::read_to_string(f).expect("a source file");
        for block in literals(&src).iter().flat_map(|text| blocks(text)) {
            unused.retain(|phrase| !block.contains(phrase));
            for u in bare_loads(&block) {
                bare.push(format!(
                    "{}: ...{u}...",
                    f.strip_prefix(crates).expect("under crates/").display()
                ));
            }
        }
    }
    assert!(bare.is_empty(), "{}", bare.join("\n"));
    assert!(unused.is_empty(), "no text holds: {unused:?}");
}

#[test]
fn device_wipe_advice_has_its_condition_first() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/");
    let mut files = Vec::new();
    for name in CRATES {
        sources(&crates.join(name).join("src"), &mut files);
    }
    files.sort();
    let mut texts = 0;
    let mut bare = Vec::new();
    let mut unused: Vec<&str> = NOT_A_SIGNING_DEVICE.to_vec();
    for f in &files {
        let src = std::fs::read_to_string(f).expect("a source file");
        for text in literals(&src) {
            texts += 1;
            for block in blocks(&text) {
                unused.retain(|phrase| !block.contains(phrase));
                for u in bare_uses(&block) {
                    bare.push(format!(
                        "{}: ...{u}...",
                        f.strip_prefix(crates).expect("under crates/").display()
                    ));
                }
            }
        }
    }
    // The reader finds the texts at all: the sources hold thousands.
    assert!(texts > 2000, "only {texts} texts read");
    assert!(bare.is_empty(), "{}", bare.join("\n"));
    // A phrase that no text holds any more would let a new text through.
    assert!(unused.is_empty(), "no text holds: {unused:?}");
}

/// The check itself: the texts as they were are caught, the mended ones pass.
#[test]
fn device_wipe_check_catches_the_old_texts() {
    for old in [
        "The device holds another seed or passphrase. Wipe it, scan this QR again, then press Enter.",
        "The device holds another seed or passphrase. Type seed B's passphrase on it, or wipe it and scan again.",
        "A seed already scanned into a device is not part of any wallet: wipe that device.",
        "Wipe it. Do not do that unless its own seed is backed up.",
        "Reset the device first.",
        "- First make sure that every other seed on that device is written down elsewhere.\n- Then wipe it.",
    ] {
        let n: usize = blocks(old).iter().map(|b| bare_uses(b).len()).sum();
        assert_eq!(n, 1, "{old:?}");
    }
    for good in [
        "The device holds another seed or passphrase. Do not wipe it unless its own seed is backed up. Press l and load seed B later on a new or empty device.",
        "A seed already scanned into a device is not part of any wallet. First make sure that every other seed on that device is written down elsewhere. Only then wipe it.",
        "Keep every signer and wipe none of them.",
        "Never wipe that signer.",
    ] {
        let n: usize = blocks(good).iter().map(|b| bare_uses(b).len()).sum();
        assert_eq!(n, 0, "{good:?}");
    }
}

#[test]
fn device_wipe_check_reads_source_literals() {
    let src = "// wipe it\nlet c = '\"'; fn f<'a>() {}\nlet a = \"one \\\n     two\"; let b = r#\"three \"four\"\"#; /* wipe */";
    assert_eq!(literals(src), ["one two", "three \"four\""]);
}
