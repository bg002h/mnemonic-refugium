//! W-14 stage 3's CLI rows (TRACE section "W-14 stage 3: root plates name
//! letters"; plan `design/PLAN_w14s3.md`; spec `design/SPEC_w14_stage3_root.md`
//! 8.1). Each test is named as its TRACE row. The signet sitting of spec
//! section 9 (roots from fixed sha256-derived coin flips, children, keys,
//! cards) is built here with `mr` and the codec; the section-9 rows are read
//! from the spec at run time and run against `mr`, so a gate row and its test
//! can not drift apart. The codec rows are in
//! `crates/mr-codec/tests/w14s3_root.rs`.

#![allow(unused_imports, dead_code)]

use crate::fj1_common::{exit, has_line, holds, lacks, s};
use crate::m11_common::{all, err, out};
use crate::m13a_common::run_with_stdin;
use bitcoin::hashes::{Hash, sha256};
use mr_codec::Network;
use mr_codec::seeds::{Seed, SeedLanguage};
use std::collections::BTreeMap;
use std::process::Output;

const SPEC: &str = include_str!("../../../design/SPEC_w14_stage3_root.md");

// ---- spec texts (section 3) -------------------------------------------------

const NONE_WARNING: &str = "warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1\u{2013}2 name nothing. Its first card must still grow at least one seat from it";
const NONE_WITH_LETTER: &str = "mr: `--letters none` names no letter: give it alone";
const HISTORY_OFF_START: &str = "on the offline computer, before typing a root or any words: start a shell that keeps no history";
const G14_B_AND_D: &str = "this plate names letters B and D: the letters you PLAN to grow from it; its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const G14_NONE: &str = "this plate names no letter: its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const G10A_B: &str = "warning: root 1 has letter B: a root has letter A by convention, and only a letter-A plate's words 1\u{2013}2 name letters; this plate names none";
const NOT_LETTER_A: &str = "this plate is not letter A: it names no letters";
const NO_SEAT_NONE: &str = "(its plate names no letter)";
const NOTHING_TO_WALK: &str = "mr: nothing to check: every seat of this card is letter A or the hot seat, and no root grows either: bring another card of this Refugium, or run without a card and give `--letters`";
const NO_FP_CARD: &str = "nothing to check: this card carries no fingerprints";
const AT27_NEW: &str = "is on no seat of this card: a successor of this set replaced it, or no card of this set seated it; name in `--letters` only letters this card's seats have";
const ALL_LETTERS: &str = "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P";

// ---- the sitting of section 9 ---------------------------------------------

/// Run `mr` with `args` and `stdin`.
fn mr(args: &[String], stdin: &str) -> Output {
    run_with_stdin(args, stdin)
}

/// The 237 coin flips of the sitting's root `k` (spec section 9's `flips`).
fn flips(k: u32) -> String {
    let mut bits = String::new();
    let mut j = 0u8;
    while bits.len() < 237 {
        let mut m = format!("w14s3 spec gate signet root {k}").into_bytes();
        m.push(j);
        for b in sha256::Hash::hash(&m).to_byte_array() {
            bits.push_str(&format!("{b:08b}"));
        }
        j += 1;
    }
    bits[..237]
        .chars()
        .map(|c| if c == '1' { "H" } else { "T" })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The 24-word lines among `text`'s lines.
fn words_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| {
            let w: Vec<&str> = l.split(' ').collect();
            w.len() == 24
                && w.iter()
                    .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_lowercase()))
        })
        .map(str::to_owned)
        .collect()
}

/// The sitting's seed of the 24 `words`, as a codec seed.
fn seed_of(words: &str) -> Seed {
    let e = mr_codec::root::words_entropy(words).expect("24 words");
    Seed::from_entropy(SeedLanguage::English, &e, "").expect("a seed")
}

/// `[fp/270028'/1'/seat']xpub` of `words` at `seat` on signet.
fn key_of(words: &str, seat: usize) -> String {
    crate::root_fixtures::record(&seed_of(words), seat, Network::Signet)
}

const J1: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
const J2: &str = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560))))";

/// A signet test seed, letter C (spec section 9).
fn independent_c() -> String {
    format!("{}bitter", "cactus ".repeat(23))
}

/// The fixtures of spec section 9: names to texts, and the names that could
/// not be made on this build.
struct Sitting {
    fx: BTreeMap<String, String>,
    keys: BTreeMap<String, Vec<String>>,
    missing: Vec<String>,
}

impl Sitting {
    fn new() -> Sitting {
        let mut z = Sitting {
            fx: BTreeMap::new(),
            keys: BTreeMap::new(),
            missing: Vec::new(),
        };
        for (name, k, letters) in [
            ("ROOT1", 1, "B,D"),
            ("ROOT2", 2, "B,D"),
            ("ROOT3", 3, "B,D,E"),
            ("ROOT4", 4, "E"),
        ] {
            z.root(name, k, letters);
        }
        z.children("R1", "ROOT1", "B,D");
        z.children("R2", "ROOT2", "B,D");
        z.children("R3", "ROOT3", "B,D");
        if !z.missing.iter().any(|m| m == "R1") {
            let (b, d) = (z.fx["R1B"].clone(), z.fx["R1D"].clone());
            z.keys
                .insert("KEYS1".into(), vec![key_of(&b, 0), key_of(&d, 1)]);
            let k1 = z.keys["KEYS1"].clone();
            z.card(
                "CARD1",
                J1,
                &k1,
                &["alice=creator:B,D", "bob=heir:D"],
                "B,D",
                "ROOT1",
            );
            let c = independent_c();
            z.keys.insert(
                "KEYS2".into(),
                vec![key_of(&b, 0), key_of(&c, 1), key_of(&d, 2)],
            );
            let k2 = z.keys["KEYS2"].clone();
            z.card(
                "CARD2",
                J2,
                &k2,
                &["alice=creator:B,C,D", "bob=heir:D"],
                "B,C,D",
                "ROOT1",
            );
        }
        if !z.missing.iter().any(|m| m == "R3") {
            let (b, d) = (z.fx["R3B"].clone(), z.fx["R3D"].clone());
            z.keys
                .insert("KEYS3".into(), vec![key_of(&b, 0), key_of(&d, 1)]);
        }
        if !z.missing.iter().any(|m| m == "R2") {
            let (b, d) = (z.fx["R2B"].clone(), z.fx["R2D"].clone());
            z.keys
                .insert("KEYS4".into(), vec![key_of(&b, 0), key_of(&d, 1)]);
        }
        z.root("ROOT5", 5, "none");
        // ROOT1's C child: master's `mr child` refuses C (outside the mask).
        let before = z.fx.len();
        z.children("R1", "ROOT1", "C");
        if z.fx.len() > before && !z.missing.iter().any(|m| m == "R1") {
            let (b, c, d) = (
                z.fx["R1B"].clone(),
                z.fx["R1C"].clone(),
                z.fx["R1D"].clone(),
            );
            z.keys.insert(
                "KEYS5".into(),
                vec![key_of(&b, 0), key_of(&c, 1), key_of(&d, 2)],
            );
            let k5 = z.keys["KEYS5"].clone();
            z.card(
                "CARD5",
                J2,
                &k5,
                &["alice=creator:B,D", "bob=heir:C"],
                "B,C,D",
                "ROOT1",
            );
        }
        z
    }

    /// `mr root --letters LETTERS --from coins` on flips `k`.
    fn root(&mut self, name: &str, k: u32, letters: &str) {
        let o = mr(
            &s(&[
                "root",
                "--network",
                "signet",
                "--letters",
                letters,
                "--from",
                "coins",
            ]),
            &format!("{}\n\n\n\n", flips(k)),
        );
        let w = words_lines(&err(&o));
        if o.status.code() != Some(0) || w.len() != 1 {
            self.missing.push(name.to_owned());
            return;
        }
        self.fx.insert(name.to_owned(), w[0].clone());
        self.fx.insert(format!("FLIPS{}", &name[4..]), flips(k));
    }

    /// `mr child --letters LETTERS` on `root`: its children as `<prefix><L>`.
    fn children(&mut self, prefix: &str, root: &str, letters: &str) {
        let Some(words) = self.fx.get(root).cloned() else {
            self.missing.push(prefix.to_owned());
            return;
        };
        let o = mr(
            &s(&["child", "--network", "signet", "--letters", letters]),
            &format!("{words}\n\n\n\n"),
        );
        let w = words_lines(&err(&o));
        let ls: Vec<&str> = letters.split(',').collect();
        if o.status.code() != Some(0) || w.len() != ls.len() {
            self.missing.push(prefix.to_owned());
            return;
        }
        for (l, x) in ls.iter().zip(w) {
            self.fx.insert(format!("{prefix}{l}"), x);
        }
    }

    /// A first card of `root` (spec section 9's `create`).
    fn card(
        &mut self,
        name: &str,
        template: &str,
        keys: &[String],
        roles: &[&str],
        seat_map: &str,
        root: &str,
    ) {
        let mut a = s(&[
            "create",
            template,
            "--network",
            "signet",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--root",
            "-",
            "--root-first-card",
        ]);
        for (i, k) in keys.iter().enumerate() {
            a.extend(s(&["--keys", &format!("@{i}={k}")]));
        }
        for r in roles {
            a.extend(s(&["--role", r]));
        }
        a.extend(s(&[
            "--seat-map",
            seat_map,
            "--preset",
            "none",
            "--no-other-cards-on-these-paths",
        ]));
        let o = mr(&a, &format!("{}\n\n\n\n", self.fx[root]));
        let card: Vec<String> = out(&o)
            .lines()
            .filter(|l| l.starts_with("  mr1"))
            .map(|l| l.trim().to_owned())
            .collect();
        if o.status.code() != Some(0) || card.is_empty() {
            self.missing.push(name.to_owned());
            return;
        }
        self.fx.insert(name.to_owned(), card.join(" "));
    }

    fn get(&self, name: &str) -> String {
        self.fx
            .get(name)
            .unwrap_or_else(|| panic!("fixture {name} not made (missing: {:?})", self.missing))
            .clone()
    }

    fn card_strings(&self, name: &str) -> Vec<String> {
        self.get(name).split(' ').map(str::to_owned).collect()
    }
}

/// `{root}\n\n\n\n`: the root, an empty line, the passphrase twice (empty).
fn root_stdin(words: &str) -> String {
    format!("{words}\n\n\n\n")
}

// ---- a mini matcher for section 9's `-re` checks -------------------------------

/// One element of a section-9 pattern.
#[derive(Clone, Copy)]
enum Atom {
    Lit(char),
    Any,
    Digit,
    Space,
}

/// Whether `pat` (literals, `.`, `\d`, `\s`, `\X` escapes, each atom optionally
/// followed by `*` or `+`) matches the whole of `text`.
fn fullmatch(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let mut atoms: Vec<(Atom, char)> = Vec::new();
    let mut i = 0;
    while i < p.len() {
        let a = match p[i] {
            '\\' => {
                i += 1;
                match p[i] {
                    'd' => Atom::Digit,
                    's' => Atom::Space,
                    c => Atom::Lit(c),
                }
            }
            '.' => Atom::Any,
            c => Atom::Lit(c),
        };
        i += 1;
        let q = match p.get(i) {
            Some('*') => {
                i += 1;
                '*'
            }
            Some('+') => {
                i += 1;
                '+'
            }
            _ => '1',
        };
        atoms.push((a, q));
    }
    let t: Vec<char> = text.chars().collect();
    fn eat(a: Atom, c: char) -> bool {
        match a {
            Atom::Lit(x) => x == c,
            Atom::Any => true,
            Atom::Digit => c.is_ascii_digit(),
            Atom::Space => c.is_whitespace(),
        }
    }
    fn go(atoms: &[(Atom, char)], t: &[char]) -> bool {
        let Some(&(a, q)) = atoms.first() else {
            return t.is_empty();
        };
        match q {
            '1' => !t.is_empty() && eat(a, t[0]) && go(&atoms[1..], &t[1..]),
            _ => {
                let min = usize::from(q == '+');
                let mut n = 0;
                while n < t.len() && eat(a, t[n]) {
                    n += 1;
                }
                (min..=n).rev().any(|k| go(&atoms[1..], &t[k..]))
            }
        }
    }
    go(&atoms, &t)
}

// ---- section 9's rows --------------------------------------------------------

/// One row of section 9.
struct Row {
    name: String,
    cmd: String,
    stdin: String,
    checks: Vec<(String, String)>,
}

/// Section 9's rows, read from the spec.
/// Rows whose `exit:` errata E105 changed (a root that grows no seat is
/// insufficient input, 2).
const E105_EXITS: &[(&str, &str)] = &[("w14s3_gate_create_no_seat", "2")];

fn rows() -> Vec<Row> {
    // A Windows checkout may give CRLF; the parse below is LF-only.
    let spec = SPEC.replace("\r\n", "\n");
    let start = spec.find("\n## 9. ").expect("section 9");
    let end = spec.find("\n## 10. ").expect("section 10");
    let sec = &spec[start..end];
    let mut out = Vec::new();
    let mut rest = sec;
    while let Some(a) = rest.find("```text\n") {
        let body = &rest[a + 8..];
        let b = body.find("```").expect("closing fence");
        let block = &body[..b];
        rest = &body[b + 3..];
        let mut lines = block.trim_end_matches('\n').split('\n');
        let Some(first) = lines.next().and_then(|l| l.strip_prefix("row: ")) else {
            continue;
        };
        let mut r = Row {
            name: first.trim().to_owned(),
            cmd: String::new(),
            stdin: String::new(),
            checks: Vec::new(),
        };
        for l in lines {
            let (k, v) = l.split_once(": ").unwrap_or((l, ""));
            match k {
                "today" | "note" => {}
                "cmd" => r.cmd = v.to_owned(),
                "stdin" => r.stdin = v.to_owned(),
                _ if l.trim().is_empty() => {}
                _ => r.checks.push((k.to_owned(), v.to_owned())),
            }
        }
        // Errata E105 moved these rows' exit codes; the stage spec is frozen.
        for (row, code) in E105_EXITS {
            if r.name == *row {
                for c in &mut r.checks {
                    if c.0 == "exit" {
                        c.1 = (*code).to_owned();
                    }
                }
            }
        }
        out.push(r);
    }
    out
}

/// A fixture named in `t` as `R1D` is its words.
fn sub_children(z: &Sitting, t: &str) -> String {
    let mut o = String::new();
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let word_start = i == 0 || !c[i - 1].is_alphanumeric();
        if word_start
            && i + 3 <= c.len()
            && c[i] == 'R'
            && c[i + 1].is_ascii_digit()
            && ('B'..='P').contains(&c[i + 2])
            && (i + 3 == c.len() || !c[i + 3].is_alphanumeric())
        {
            let name: String = c[i..i + 3].iter().collect();
            o.push_str(z.fx.get(&name).map_or(name.as_str(), String::as_str));
            i += 3;
        } else {
            o.push(c[i]);
            i += 1;
        }
    }
    o
}

/// Runs the section-9 row `name` against `mr` and returns its failed checks
/// (the unprefixed and `built-` checks; `today-` checks are skipped).
fn gate_row(z: &Sitting, name: &str) -> Vec<String> {
    let all_rows = rows();
    let r = all_rows
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no section-9 row {name}"));
    // Fixtures the row names.
    let mut lack = Vec::new();
    for w in r
        .cmd
        .split_whitespace()
        .chain(r.stdin.split(|c: char| !c.is_alphanumeric()))
    {
        for tok in [w, w.split('=').next_back().unwrap_or(w)] {
            let base = tok.split('.').next().unwrap_or(tok);
            let kind = ["ROOT", "FLIPS", "CARD"].iter().any(|p| {
                base.starts_with(p)
                    && base[p.len()..].chars().all(|c| c.is_ascii_digit())
                    && base.len() > p.len()
            });
            if kind && !z.fx.contains_key(base) && !base.starts_with("KEYS") {
                lack.push(base.to_owned());
            }
        }
    }
    if !lack.is_empty() {
        lack.sort();
        lack.dedup();
        return vec![format!("fixtures missing: {}", lack.join(", "))];
    }
    // The command.
    let mut argv: Vec<String> = Vec::new();
    for w in r.cmd.split_whitespace() {
        if w.starts_with("CARD") {
            argv.extend(z.card_strings(w));
        } else if w.starts_with('@') && w.contains("=KEYS") {
            let (seat, rf) = w.split_once('=').expect("seat=ref");
            let (kn, ki) = rf.split_once('.').expect("KEYSn.i");
            match z.keys.get(kn) {
                Some(k) => argv.push(format!("{seat}={}", k[ki.parse::<usize>().expect("index")])),
                None => return vec![format!("fixtures missing: {kn}")],
            }
        } else if w == "{empty}" {
            argv.push(String::new());
        } else {
            argv.push(sub_children(z, w).replace("{sp}", " "));
        }
    }
    assert_eq!(argv[0], "mr", "row {name}: cmd starts with mr");
    let mut stdin = String::new();
    let mut rest = r.stdin.as_str();
    while !rest.is_empty() {
        if let Some(t) = rest.strip_prefix("{nl}") {
            stdin.push('\n');
            rest = t;
            continue;
        }
        let mut hit = false;
        for p in ["ROOT", "FLIPS"] {
            if let Some(t) = rest.strip_prefix(p) {
                let d: String = t.chars().take_while(char::is_ascii_digit).collect();
                if !d.is_empty() {
                    stdin.push_str(&z.fx[&format!("{p}{d}")]);
                    rest = &t[d.len()..];
                    hit = true;
                    break;
                }
            }
        }
        if !hit {
            let c = rest.chars().next().expect("a char");
            stdin.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    let o = mr(&argv[1..], &stdin);
    let code = o.status.code().unwrap_or(-1);
    let (so, se) = (out(&o), err(&o));
    let mut bad = Vec::new();
    for (k, v) in &r.checks {
        let k = if let Some(x) = k.strip_prefix("built-") {
            x
        } else if k.starts_with("today-") {
            continue;
        } else {
            k.as_str()
        };
        if k == "exit" {
            if code.to_string() != v.trim() {
                bad.push(format!("exit: {v} (got {code})"));
            }
            continue;
        }
        let v = sub_children(z, v);
        let (stream, kind) = k.split_once('-').expect("stream-kind");
        let text = if stream == "stdout" { &so } else { &se };
        let ok = match kind {
            "has" => text.split('\n').any(|l| l == v),
            "lacks-part" => !text.split('\n').any(|l| l.contains(&v)),
            "re" => text.split('\n').any(|l| fullmatch(&v, l)),
            _ => panic!("unknown check {k}"),
        };
        if !ok {
            let short: String = v.chars().take(110).collect();
            bad.push(format!("{k}: {short}"));
        }
    }
    bad
}

/// Asserts the section-9 rows `names` pass.
#[track_caller]
fn gate_rows(names: &[&str]) {
    let z = Sitting::new();
    let mut all_bad = Vec::new();
    for n in names {
        for b in gate_row(&z, n) {
            all_bad.push(format!("{n}: {b}"));
        }
    }
    assert!(
        all_bad.is_empty(),
        "section-9 rows failed:\n{}",
        all_bad.join("\n")
    );
}

// ---- mr root ----------------------------------------------------------------

/// `mr root --network signet --from coins` with `extra`, flips `k`.
fn root_run(extra: &[&str], k: u32) -> Output {
    let mut a = s(&["root", "--network", "signet", "--from", "coins"]);
    a.extend(s(extra));
    mr(&a, &format!("{}\n\n\n\n", flips(k)))
}

#[test]
fn w14s3_root_none_warns_first() {
    let o = root_run(&["--letters", "none"], 5);
    let e = err(&o);
    assert_eq!(e.lines().next(), Some(NONE_WARNING), "stderr line 1:\n{e}");
    assert!(
        e.lines()
            .nth(1)
            .is_some_and(|l| l.starts_with(HISTORY_OFF_START)),
        "stderr line 2 is the history-off line:\n{e}"
    );
    has_line(&out(&o), G14_NONE);
    exit(&o, 0);
    // Words 1-2 decode to mask 0.
    let w = words_lines(&e);
    assert_eq!(w.len(), 1, "one 24-word line:\n{e}");
    let ent = mr_codec::root::words_entropy(&w[0]).expect("24 words");
    assert_eq!(mr_codec::seeds::mask_of(&ent[..]), 0, "mask 0");
}

#[test]
fn w14s3_root_none_with_letter_usage() {
    for letters in ["none,B", "B,none"] {
        let o = root_run(&["--letters", letters], 5);
        exit(&o, 64);
        assert_eq!(
            err(&o).lines().collect::<Vec<_>>(),
            vec![NONE_WITH_LETTER],
            "--letters {letters}: stderr is that one line"
        );
        assert_eq!(out(&o), "", "--letters {letters}: stdout is empty");
    }
    // `none,none` runs as `none`.
    let o = root_run(&["--letters", "none,none"], 5);
    exit(&o, 0);
    assert_eq!(err(&o).lines().next(), Some(NONE_WARNING));
    has_line(&out(&o), G14_NONE);
}

#[test]
fn w14s3_root_g14_line() {
    let o = root_run(&["--letters", "B,D"], 1);
    exit(&o, 0);
    assert_eq!(
        out(&o).lines().next(),
        Some(G14_B_AND_D),
        "stdout:\n{}",
        out(&o)
    );
    lacks(&out(&o), "this root makes letters");
}

// ---- mr child ---------------------------------------------------------------

#[test]
fn w14s3_child_letters_domain() {
    let z = Sitting::new();
    let o = mr(
        &s(&["child", "--network", "signet", "--letters", "A"]),
        &root_stdin(&z.get("ROOT1")),
    );
    exit(&o, 64);
    let e = err(&o);
    holds(
        &e,
        "[possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P]",
    );
    lacks(&e, "root fingerprint");
    lacks(&e, "passphrase");
    assert_eq!(out(&o), "", "no output before the parse error");
}

#[test]
fn w14s3_child_default_walk() {
    gate_rows(&["w14s3_gate_default_walk_independent"]);
}

#[test]
fn w14s3_child_unnamed_letter_grown() {
    gate_rows(&["w14s3_gate_child_hint_lines"]);
}

#[test]
fn w14s3_child_letter_outside_plate_with_card() {
    gate_rows(&["w14s3_gate_child_letter_on_no_seat"]);
}

#[test]
fn w14s3_child_no_card_usage() {
    gate_rows(&["w14s3_gate_none_nocard_usage"]);
}

#[test]
fn w14s3_child_no_card_every_letter() {
    // The refusal prints `--letters B,C,...,P` as a flag (spec section 10:
    // partial-command advice), so the test types `child` itself and runs it.
    gate_rows(&["w14s3_gate_none_nocard_every_letter"]);
    let z = Sitting::new();
    let o = mr(
        &s(&["child", "--network", "signet", "--letters", ALL_LETTERS]),
        &root_stdin(&z.get("ROOT5")),
    );
    exit(&o, 0);
    let words = words_lines(&err(&o));
    assert_eq!(words.len(), 15, "15 letters printed:\n{}", err(&o));
}

// ---- the procedure pages and help ----------------------------------------------

#[test]
fn w14s3_proc_pages() {
    gate_rows(&[
        "w14s3_gate_proc_restoring",
        "w14s3_gate_proc_when_create_refuses",
        "w14s3_gate_proc_recovery",
    ]);
    let pages = mr(&s(&["procedure", "the-first-sitting"]), "");
    let t = out(&pages);
    holds(
        &t,
        "LETTERS the letters you PLAN to grow from the root (step 1), or `none` for a plate that names no letter: the plate names them, and the first card and its kit notes list the letters it grows",
    );
    holds(
        &t,
        "LETTERS the letters step 1 plans for the root (yours and your heirs')",
    );
    holds(
        &t,
        "it prints \"this plate names letters \u{2026}\", which must be what the notes' line \"root N: its plate names letters \u{2026}\" says for that root",
    );
    for old in [
        "LETTERS the letters the root makes (step 1)",
        "LETTERS as at step 2",
        "this root makes letters",
    ] {
        lacks(&t, old);
    }
}

#[test]
fn w14s3_plan_help_texts() {
    let r = out(&mr(&s(&["root", "--help"]), ""));
    holds(
        &r,
        "The letters this root's plate names: the letters you plan to grow from it, B to P, comma-separated, or `none` for a plate that names no letter (its first card and kit notes list every letter it grows)",
    );
    lacks(&r, "The letters the root makes (its mask)");
    let c = out(&mr(&s(&["child", "--help"]), ""));
    holds(
        &c,
        "The letters to print or check, B to P, comma-separated (default: with a card, every letter of its seats but A and the hot seat's; without a card, the letters the plate names)",
    );
    lacks(&c, "every letter of the root's mask");
    lacks(&c, "mask");
}

// ---- helpers for the hand-written rows ---------------------------------------------

/// Whitespace collapsed to single spaces (help text wraps).
fn norm(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An independent signet seed of `letter`, its key at `seat`.
fn own_key(letter: char, seat: usize) -> String {
    let seed = crate::root_fixtures::own_seed(letter, seat, "");
    crate::root_fixtures::record(&seed, seat, Network::Signet)
}

/// The words of an independent seed of `letter` at `seat`.
fn own_words(letter: char, seat: usize) -> String {
    crate::root_fixtures::own_seed(letter, seat, "")
        .words_text()
        .to_string()
}

/// A first-card `create` on signet: `template`, one `--keys` per entry of
/// `keys`, `roles`, `seat_map`, one `--root -` per entry of `roots` (each
/// root's words typed in turn), then `extra`.
fn create_run(
    template: &str,
    seat_map: &str,
    keys: &[String],
    roles: &[&str],
    roots: &[&str],
    extra: &[&str],
) -> Output {
    let mut a = s(&[
        "create",
        template,
        "--network",
        "signet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
    ]);
    for _ in roots {
        a.extend(s(&["--root", "-"]));
    }
    if !roots.is_empty() {
        a.push("--root-first-card".to_owned());
    }
    for (i, k) in keys.iter().enumerate() {
        a.extend(s(&["--keys", &format!("@{i}={k}")]));
    }
    for r in roles {
        a.extend(s(&["--role", r]));
    }
    a.extend(s(&[
        "--seat-map",
        seat_map,
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    let stdin: String = roots.iter().map(|r| root_stdin(r)).collect();
    mr(&a, &stdin)
}

/// Whether a run minted its card.
fn minted(o: &Output) -> bool {
    o.status.code() == Some(0) && out(o).lines().any(|l| l.starts_with("  mr1"))
}

/// The card strings a run printed.
fn card_of(o: &Output) -> Vec<String> {
    out(o)
        .lines()
        .filter(|l| l.starts_with("  mr1"))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// `mr child --network NET extra… card…` with `root` typed.
fn child_on(net: &str, card: &[String], extra: &[&str], root: &str) -> Output {
    let mut a = s(&["child", "--network", net]);
    a.extend(s(extra));
    a.extend(card.iter().cloned());
    mr(&a, &root_stdin(root))
}

/// `card` with its Fingerprints TLV rewritten by `f`.
fn with_fps(card: &[String], f: impl Fn(&mut Option<Vec<(u8, [u8; 4])>>)) -> Vec<String> {
    let c = mr_codec::chunked::decode_strings(card, Network::Signet).expect("decodes");
    let mut d = c.descriptor().clone();
    f(&mut d.tlv.fingerprints);
    mr_codec::chunked::encode_card_strings(&c.header, &d, Network::Signet).expect("encodes")
}

const T11M_E: &str = "warning: root 1's plate names E, which no seat of this card takes: if a seat should hold root 1's child E, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root 1 grows";

// ---- G10a --------------------------------------------------------------------------

#[test]
fn w14s3_g10a_child_and_create() {
    let b = own_words('B', 0);
    let o = mr(
        &s(&["child", "--network", "signet", "--letters", "B"]),
        &root_stdin(&b),
    );
    exit(&o, 0);
    let e = err(&o);
    let g = e.find(G10A_B).unwrap_or_else(|| panic!("no G10a in:\n{e}"));
    let p = e.find("passphrase").expect("the passphrase prompt");
    assert!(g < p, "G10a comes before the passphrase prompt:\n{e}");
    has_line(&out(&o), NOT_LETTER_A);
    // The same plate as root 1 on the first-card command.
    let z = Sitting::new();
    let o = create_run(
        J1,
        "B,D",
        &z.keys["KEYS1"],
        &["alice=creator:B,D", "bob=heir:D"],
        &[&b],
        &[],
    );
    exit(&o, 2);
    let e = err(&o);
    holds(&e, G10A_B);
    holds(
        &e,
        "mr: no seat of this card is grown from root 1 (its plate names no letter): every root grows at least one seat on its first card.",
    );
    assert!(e.find(G10A_B) < e.find("mr: no seat of this card"), "{e}");
}

// ---- mr child: the exit rule, AT27 -----------------------------------------------------

#[test]
fn w14s3_child_exit_rule() {
    let z = Sitting::new();
    let card2 = z.card_strings("CARD2");
    let r1 = z.get("ROOT1");
    let not_grown = "letter C: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`";
    // A matched letter and an independent seed: the default walk exits 0.
    let o = child_on("signet", &card2, &[], &r1);
    exit(&o, 0);
    has_line(&out(&o), not_grown);
    // A named letter that fails every seat: exit 1.
    let o = child_on("signet", &card2, &["--letters", "B,C"], &r1);
    exit(&o, 1);
    has_line(
        &out(&o),
        "letter C (seat @1): not a child of this root as read: no words printed",
    );
    let o = child_on("signet", &card2, &["--letters", "B"], &r1);
    exit(&o, 0);
    // A letter whose seat carries no fingerprint is not matched.
    let nofp = with_fps(&card2, |f| {
        if let Some(v) = f {
            for e in v.iter_mut() {
                if e.0 == 2 {
                    e.1 = [0; 4];
                }
            }
        }
    });
    let o = child_on("signet", &nofp, &[], &r1);
    exit(&o, 0);
    has_line(
        &out(&o),
        "letter D: no fingerprint on this card: not checked, no words printed; name it in `--letters` to print its words unchecked",
    );
    for l in ["D", "B,D"] {
        let o = child_on("signet", &nofp, &["--letters", l], &r1);
        exit(&o, 1);
    }
    // A letter on two seats, one matching and one failing: not matched.
    let (b, d) = (z.get("R1B"), z.get("R1D"));
    let keys = [key_of(&b, 0), key_of(&d, 1), key_of(&d, 2)];
    let o = create_run(
        J2,
        "B,D,D",
        &keys,
        &["alice=creator:B,D", "bob=heir:D"],
        &[&r1],
        &["--same-seed"],
    );
    assert!(minted(&o), "the mixed card:\n{}", all(&o));
    let mixed = with_fps(&card_of(&o), |f| {
        if let Some(v) = f {
            for e in v.iter_mut() {
                if e.0 == 2 {
                    e.1 = [1, 2, 3, 4];
                }
            }
        }
    });
    for extra in [&[][..], &["--letters", "D"][..]] {
        let o = child_on("signet", &mixed, extra, &r1);
        exit(&o, 1);
    }
    // A card of letter A and the hot seat only.
    let a_hot = a_and_hot_card();
    let o = child_on("testnet", &a_hot, &[], &r1);
    exit(&o, 2);
    let e = err(&o);
    holds(&e, NOTHING_TO_WALK);
    lacks(&e, NO_FP_CARD);
    for t in [&e, &out(&o)] {
        assert!(
            !t.lines()
                .any(|l| l.starts_with("seat @") || l.starts_with("letter ")),
            "no per-seat or per-letter line:\n{}",
            all(&o)
        );
    }
    let fp = e
        .find("root fingerprint with this passphrase:")
        .expect("fingerprint line");
    assert!(fp < e.find(NOTHING_TO_WALK).expect("refusal"), "{e}");
    let so = out(&o);
    has_line(&so, "this plate names letters B and D");
    has_line(
        &so,
        "letters named on this plate but on no seat of this card: B and D (planned and never seated, or seated on another card of this Refugium)",
    );
}

/// A testnet card whose seats are letter A and the hot seat only.
fn a_and_hot_card() -> Vec<String> {
    use crate::root_fixtures::{own_seed, record, tip_args, write_shapes_file};
    let a0 = own_seed('A', 0, "");
    let shapes = write_shapes_file(
        "template wsh(pk(@0))\nslots none\n\ntemplate wsh(or_d(pk(@0),pk(@1)))\nslots none\n",
    );
    let mut a = s(&["create", "--shapes", &shapes, "--network", "testnet"]);
    a.extend(tip_args("testnet"));
    a.extend(s(&[
        "--keys",
        &format!("@0={}", record(&a0, 0, Network::Testnet)),
    ]));
    a.extend(s(&[
        "--role",
        "alice=creator:A",
        "--no-other-cards-on-these-paths",
        "--hot",
        "@1",
    ]));
    a.extend(s(&[
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
        "--seeds",
    ]));
    a.push(a0.words_text().to_string());
    let o = mr(&a[..], "Alice's phone\n");
    let c = card_of(&o);
    assert!(!c.is_empty(), "the A and hot card:\n{}", all(&o));
    c
}

#[test]
fn w14s3_child_at27_later_card() {
    use crate::fj2_common::{fx_stdin, ra, rn};
    let rn = rn();
    let ra = ra(&rn);
    let mut a = s(&["child", "--network", "testnet", "--letters", "E"]);
    a.extend(ra.strings.iter().cloned());
    let o = mr(&a, &fx_stdin(&crate::root_fixtures::FX1));
    exit(&o, 1);
    has_line(
        &out(&o),
        "letter E is on no seat of this card: a successor of this set replaced it, or no card of this set seated it; name in `--letters` only letters this card's seats have",
    );
    lacks(&all(&o), "replaced on this card");
}

// ---- create --root: warnings, refusals, G1, G5, G6, G10b --------------------------------

#[test]
fn w14s3_create_mask_warnings() {
    let z = Sitting::new();
    let (r1, r2, r3) = (z.get("ROOT1"), z.get("ROOT2"), z.get("ROOT3"));
    let (b1, d1, d2) = (z.get("R1B"), z.get("R1D"), z.get("R2D"));
    let j1_roles = ["alice=creator:B,D", "bob=heir:D"];
    // T11m, general.
    let o = create_run(J1, "B,D", &z.keys["KEYS3"], &j1_roles, &[&r3], &[]);
    assert!(minted(&o), "T11m:\n{}", all(&o));
    has_line(&err(&o), T11M_E);
    // Two roots naming the same letters: one line per shared letter.
    let keys = [key_of(&b1, 0), key_of(&d2, 1)];
    let o = create_run(J1, "B,D", &keys, &j1_roles, &[&r1, &r2], &[]);
    assert!(minted(&o), "two roots:\n{}", all(&o));
    for l in ["B", "D"] {
        has_line(
            &err(&o),
            &format!(
                "warning: roots 1 and 2 both name letter {l}: the key match says whose child is seated"
            ),
        );
    }
    // A co-signer's seat (an independent seed at B), an executor's, no role.
    let keys = [key_of(&d1, 0), own_key('B', 1), own_key('C', 2)];
    for (roles, want) in [
        (
            ["alice=creator:D", "dan=cosigner:B", "bob=heir:C"],
            "warning: root 1's plate names B, which is co-signer dan's seat @1",
        ),
        (
            ["alice=creator:D", "dan=executor:B", "bob=heir:C"],
            "warning: root 1's plate names B, which is executor dan's seat @1",
        ),
        (
            ["alice=creator:D", "bob=heir:C", ""],
            "warning: root 1's plate names B, which seat @1 has, and no role lists it",
        ),
    ] {
        let roles: Vec<&str> = roles.iter().copied().filter(|r| !r.is_empty()).collect();
        let o = create_run(J2, "D,B,C", &keys, &roles, &[&r1], &[]);
        if roles.iter().any(|r| r.contains(":B")) {
            assert!(minted(&o), "{want}:\n{}", all(&o));
        } else {
            // No role lists B: the warning prints, then `build_kits` refuses
            // the unlisted seat as it always did (G4 build refinement).
            exit(&o, 2);
            holds(&err(&o), "mr: no kit holds seed B");
        }
        has_line(&err(&o), want);
    }
    // A `--seeds` seed at a letter the plate names that is not its child.
    let keys = [key_of(&b1, 0), key_of(&d2, 1)];
    let o = create_run(J1, "B,D", &keys, &j1_roles, &[&r1], &["--seeds", &d2]);
    assert!(minted(&o), "--seeds:\n{}", all(&o));
    let want = " has letter D, which root 1's plate names, and is not root 1's child D: the plate's list is stale from here on; the card governs";
    assert!(
        err(&o)
            .lines()
            .any(|l| l.starts_with("warning: seed ") && l.ends_with(want)),
        "{}",
        err(&o)
    );
}

#[test]
fn w14s3_create_no_seat() {
    gate_rows(&["w14s3_gate_create_no_seat"]);
    // A plate naming no letter, no seat grown from it.
    let z = Sitting::new();
    let o = create_run(
        J1,
        "B,D",
        &z.keys["KEYS4"],
        &["alice=creator:B,D", "bob=heir:D"],
        &[&z.get("ROOT5")],
        &["--seeds", &format!("{},{}", z.get("R2B"), z.get("R2D"))],
    );
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: no seat of this card is grown from root 1 (its plate names no letter): every root grows at least one seat on its first card. nothing is minted: keep this root's paper, destroy nothing",
    );
}

#[test]
fn w14s3_create_g1_root_form() {
    gate_rows(&["w14s3_gate_create_g1"]);
}

#[test]
fn w14s3_create_unnamed_creator_letter() {
    gate_rows(&["w14s3_gate_create_unnamed_creator_letter"]);
}

#[test]
fn w14s3_index_line_first_card() {
    gate_rows(&["w14s3_gate_create_first_card", "w14s3_gate_create_g1"]);
}

/// A J2 run of the co-signer or executor seat @1 at letter B.
fn g5_run(z: &Sitting, grown: bool, role: &str, extra: &[&str]) -> Output {
    let b = if grown {
        key_of(&z.get("R1B"), 1)
    } else {
        own_key('B', 1)
    };
    let keys = [key_of(&z.get("R1D"), 0), b, own_key('C', 2)];
    create_run(
        J2,
        "D,B,C",
        &keys,
        &["alice=creator:D", role, "bob=heir:C"],
        &[&z.get("ROOT1")],
        extra,
    )
}

#[test]
fn w14s3_create_g5_g6_root_form() {
    let z = Sitting::new();
    let flag = "--accept-grown-cosigner";
    // G5: refused, with its why and override lines.
    let o = g5_run(&z, true, "dan=cosigner:B", &[]);
    // A guardrail the flag lifts: 8 (errata E105).
    exit(&o, 8);
    let e = err(&o);
    holds(
        &e,
        "mr: seat @1 (letter B) is co-signer dan's, and it is grown from root 1: whoever holds root 1's plate signs for dan too, so the quorum is weaker than it looks",
    );
    holds(&e, "why: a co-signer's seed should be their own");
    holds(&e, "override: --accept-grown-cosigner");
    // With the override: a warning, the card minted.
    let o = g5_run(&z, true, "dan=cosigner:B", &[flag]);
    assert!(minted(&o), "{}", all(&o));
    has_line(
        &err(&o),
        "warning: co-signer dan's seat @1 is grown from root 1 (--accept-grown-cosigner): whoever holds root 1's plate signs for dan too",
    );
    // G11: the override and no co-signer's seat grown.
    let o = g5_run(&z, false, "dan=cosigner:B", &[flag]);
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: `--accept-grown-cosigner`: no co-signer's seat is grown in this run",
    );
    // G6: an executor's seat grown from a root.
    let o = g5_run(&z, true, "dan=executor:B", &[]);
    assert!(minted(&o), "{}", all(&o));
    has_line(
        &err(&o),
        "warning: executor dan's seat @1 (letter B) is grown from root 1: whoever holds root 1's plate can sign as the executor too",
    );
    // `create --help` lists the flag.
    let h = norm(&out(&mr(&s(&["create", "--help"]), "")));
    holds(&h, flag);
    holds(
        &h,
        "Accept a co-signer's seat grown from a root (whoever holds that root's plate signs for the co-signer too).",
    );
    // Without `--root` the flag is a parse error before any prompt.
    let z2 = &z.keys["KEYS1"];
    let o = create_run(
        J1,
        "B,D",
        z2,
        &["alice=creator:B,D", "bob=heir:D"],
        &[],
        &[flag],
    );
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided",
    );
    holds(&err(&o), "--root");
    lacks(&err(&o), "type its 24 words");
}

#[test]
fn w14s3_create_g10b_creator_letter_a() {
    let z = Sitting::new();
    let keys = [key_of(&z.get("R1D"), 0), own_key('A', 1), own_key('C', 2)];
    let o = create_run(
        J2,
        "D,A,C",
        &keys,
        &["alice=creator:D,A", "bob=heir:C"],
        &[&z.get("ROOT1")],
        &[],
    );
    assert!(minted(&o), "{}", all(&o));
    let a_line = out(&o)
        .lines()
        .find(|l| {
            l.contains("(seat @1) has letter A, like root 1: tell the plates apart by their labels")
        })
        .unwrap_or_else(|| panic!("master's letter-A line:\n{}", out(&o)))
        .to_owned();
    let n = a_line
        .strip_prefix("seed ")
        .and_then(|t| t.split(' ').next())
        .expect("seed n");
    let g = format!(
        "warning: seed {n} (letter A) fills seat @1: letter A is the letter roots have by convention; its plate's label says \"seed A (your own seed, not a root)\""
    );
    assert_eq!(
        err(&o).lines().filter(|l| *l == g).count(),
        1,
        "{}",
        err(&o)
    );
    // A letter-A seed only an heir lists: master's line, no G10b.
    let keys = [key_of(&z.get("R1D"), 0), own_key('A', 1)];
    let o = create_run(
        J1,
        "D,A",
        &keys,
        &["alice=creator:D", "bob=heir:A"],
        &[&z.get("ROOT1")],
        &[],
    );
    assert!(minted(&o), "{}", all(&o));
    holds(
        &out(&o),
        "(seat @1) has letter A, like root 1: tell the plates apart by their labels",
    );
    lacks(&err(&o), "(letter A) fills seat @1");
}

#[test]
fn w14s3_index_line_later_card() {
    use crate::fj2_common::{ra, rn, rnr};
    let rn = rn();
    let ra = ra(&rn);
    let notes = ra.notes("alice");
    let line = "root 1: it has grown letters B (index and date in the notes of the card that grew it), D (index and date in the notes of the card that grew it) (BIP-85 BIP-39 application, English, 24 words, from the root's words and root 1's passphrase, typed from memory, none if it has none; it is written in no kit)";
    let at = notes
        .iter()
        .position(|l| l.starts_with("later cards "))
        .expect("the later-card line");
    assert_eq!(
        notes[at - 1],
        line,
        "right before the later-card line:\n{}",
        notes.join("\n")
    );
    // A `--supersedes` run with a new root prints that root's line, and none
    // for the replaced root's `--root-letters`.
    let rnr = rnr(&rn);
    let n = rnr.notes("alice");
    assert!(
        n.iter().any(|l| l.starts_with(
            "root 1: its plate names letters E and F; it has grown letters E (index "
        ) && l.contains(", named on the plate)")),
        "{}",
        n.join("\n")
    );
    assert!(
        !n.iter().any(|l| l.starts_with("root 1 made letters")),
        "{}",
        n.join("\n")
    );
    assert!(
        !n.iter()
            .any(|l| l.starts_with("root 1: it has grown letters")),
        "{}",
        n.join("\n")
    );
}

// ---- the plan's own rows ------------------------------------------------------------------

#[test]
fn w14s3_plan_tail_condition() {
    let z = Sitting::new();
    let tail = |root_n: usize| {
        format!(
            "on the offline computer, `mr child --network signet --letters D`, root {root_n} typed at its prompt, prints root {root_n}'s child D's words"
        )
    };
    let b1 = key_of(&z.get("R1B"), 0);
    let no_key = |roles: &[&str], roots: &[&str], first: &str| -> Output {
        create_run(J1, "B,D", &[first.to_owned()][..], roles, roots, &[])
    };
    // The plate names D, a role lists it: the tail.
    let o = no_key(
        &["alice=creator:B,D", "bob=heir:D"],
        &[&z.get("ROOT1")],
        &b1,
    );
    exit(&o, 2);
    holds(&err(&o), "@1 has no key: give it as `--keys @1=KEY`");
    holds(&err(&o), &tail(1));
    // Run what you print (no card), the root typed at its prompt: exit 0, D's
    // words only.
    let e = err(&o);
    let spans: Vec<&str> = e
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr child "))
        .collect();
    assert_eq!(spans.len(), 1, "{e}");
    let mut args = crate::fj1_common::shell_words(spans[0]);
    assert_eq!(args.remove(0), "mr");
    let r = mr(&args, &root_stdin(&z.get("ROOT1")));
    exit(&r, 0);
    let text = all(&r);
    holds(&text, &z.get("R1D"));
    lacks(&text, &z.get("R1B"));
    // The plate names no letter: no tail.
    let o = no_key(
        &["alice=creator:B", "bob=heir:D"],
        &[&z.get("ROOT5")],
        &own_key('B', 0),
    );
    exit(&o, 2);
    holds(&err(&o), "@1 has no key: give it as `--keys @1=KEY`");
    lacks(&err(&o), "on the offline computer, `mr child");
    // A co-signer lists the letter: no tail.
    let o = no_key(
        &["alice=creator:B", "dan=cosigner:D"],
        &[&z.get("ROOT1")],
        &b1,
    );
    exit(&o, 2);
    holds(&err(&o), "@1 has no key: give it as `--keys @1=KEY`");
    lacks(&err(&o), "on the offline computer, `mr child");
    // Two plates name the letter: the tail names the lower-numbered root.
    let o = no_key(
        &["alice=creator:B,D", "bob=heir:D"],
        &[&z.get("ROOT1"), &z.get("ROOT2")],
        &b1,
    );
    exit(&o, 2);
    holds(&err(&o), &tail(1));
    lacks(&err(&o), "root 2 typed at its prompt");
}

#[test]
fn w14s3_plan_at80_hot_parent() {
    // The new root grows the hot parent's letter although its plate does not
    // name it: the key match makes the seat root-made, and AT80's deferred
    // form does not fire.
    let (o, p_new) = at80x::run(true, true);
    lacks(
        &err(&o),
        &format!("is replaced on this card by {p_new}, so the successor takes a first hot child"),
    );
    // The hot parent has no key and the plate does not name its letter: the
    // deferred form refuses.
    let (o, p_new) = at80x::run(false, false);
    exit(&o, 2);
    holds(
        &err(&o),
        &format!("is replaced on this card by {p_new}, so the successor takes a first hot child"),
    );
}

mod at80x {
    #![allow(unused_imports)]
    use crate::fj1_common::*;
    use crate::fj2_common::*;
    use std::process::Output;

    /// Child `l` of the root of `words` on testnet, whether or not its plate
    /// names `l` (`child_of_words` asserts the mask).
    fn any_child(words: &str, l: char) -> mr_codec::seeds::Seed {
        use mr_codec::seeds::{Seed, SeedLanguage};
        let e = mr_codec::root::read_root(1, words).expect("a root");
        let x = mr_codec::root::root_master(&e, "").expect("root master");
        let link = mr_codec::bip85::grown(
            &x,
            mr_codec::root::coin(mr_codec::Network::Testnet),
            l as u8 - b'A',
        )
        .expect("walk 2b");
        let child = mr_codec::root::words_entropy(&link.words).expect("its words");
        Seed::from_entropy(SeedLanguage::English, &child, "").expect("the child")
    }

    /// `fj2_at80_new_root_lacks_hot_parent`'s run with the new root R'
    /// (`root_with_letters` of AT21's letters but the hot parent's new
    /// letter); @0's key is R''s child at that letter when `grown`, else the
    /// full root's; `keyed` false leaves @0 without a key. Returns the run
    /// and the hot parent's new letter.
    pub fn run(grown: bool, keyed: bool) -> (Output, char) {
        let rh = rh();
        let o = run_create(&rh_addendum_args(&rh), &fx_stdin(FX_1));
        exit(&o, 2);
        let line = one_line_starting(
            &stderr_lines(&o),
            "mr: a root makes seeds at its first card only",
        );
        let cmd = span_args(&line, "mr create --supersedes");
        let named = line
            .split_once("make the new root with letters ")
            .and_then(|(_, t)| t.split_once(", then run "))
            .map(|(l, _)| l.to_owned())
            .expect("AT21's letters");
        let letters: Vec<char> = named
            .split([',', ' '])
            .filter(|x| x.len() == 1)
            .map(|x| x.chars().next().expect("a letter"))
            .collect();
        let map_at = cmd
            .iter()
            .position(|x| x == "--seat-map")
            .expect("--seat-map");
        let map: Vec<String> = cmd[map_at + 1].split(',').map(str::to_owned).collect();
        let p_new = map[0].chars().next().expect("@0's new letter");
        let full: String = letters.iter().collect();
        let r_full = root_with_letters(&full);
        let rest: String = letters.iter().filter(|l| **l != p_new).collect();
        let r_lacks = root_with_letters(&rest);
        let mut keys = std::collections::BTreeMap::new();
        let mut firsts = std::collections::BTreeMap::new();
        for (i, round) in [(0u8, 1u32), (1, 1), (3, 0)] {
            let l = map[usize::from(i)].chars().next().expect("a letter");
            let root = if i == 0 && !grown { &r_full } else { &r_lacks };
            let c = any_child(root, l);
            keys.insert(i, crate::fj1_common::record_at(&c, i, round));
            firsts.insert(i, c.word1().to_owned());
        }
        let file = shapes(&[
            crate::root_fixtures::J1_TEMPLATE,
            crate::root_fixtures::J4_SHAPE_1,
            "wsh(multi(2,@0,@3))",
        ]);
        let (m0, m1, m3) = (&map[0], &map[1], &map[3]);
        let mut rest_args = crate::root_fixtures::tip_args("testnet");
        rest_args.extend(roles(&[
            &format!("alice=creator:{m0},{m1}"),
            &format!("bob=heir:{m1}"),
            &format!("gina=heir:{m3}"),
        ]));
        rest_args.push("--no-other-cards-on-these-paths".to_owned());
        let mut run = fill_composed(&cmd[1..], &keys, &firsts, &file, &rest_args);
        if !keyed {
            // Only the key goes; `--word1 @0=…` stays.
            let at = run.iter().position(|x| x.starts_with("@0=["));
            if let Some(i) = at {
                run.remove(i);
                // A `--keys` left with no value is a clap error, not the refusal.
                if i > 0 && run[i - 1] == "--keys" && run.get(i).is_none_or(|x| x.starts_with("--"))
                {
                    run.remove(i - 1);
                }
            }
        }
        (run_create(&run, &root_stdin(&r_lacks)), p_new)
    }
}

#[test]
fn w14s3_plan_unseated_child_no_refusal() {
    let mut z = Sitting::new();
    z.root("ROOT6", 6, "B,C");
    z.children("R6", "ROOT6", "B");
    let keys = [key_of(&z.get("R6B"), 0), own_key('D', 1)];
    let o = create_run(
        J1,
        "B,D",
        &keys,
        &["alice=creator:B", "bob=heir:D"],
        &[&z.get("ROOT6")],
        &[],
    );
    assert!(minted(&o), "{}", all(&o));
    has_line(
        &err(&o),
        "warning: root 1's plate names C, which no seat of this card takes: if a seat should hold root 1's child C, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root 1 grows",
    );
    lacks(&all(&o), "fills no seat of this card");
}

// ---- mutation-gate survivors of 0e7cc089 ------------------------------------------

#[test]
fn w14s3_create_hot_child_of_own_seed_has_no_root_plate_line() {
    // Spec 4.3 item 9, "the root-made seats and letters": `plate_lines` prints
    // "the hot child's plate only when the hot parent's letter is
    // root-made". Here the hot parent is the ordinary seed C (RHK, a root
    // first card whose root made B only), so the heir's hot child plate is
    // minted by the `ms encode` line and no root-made `engrave this ms1
    // string` line is printed for it.
    use crate::fj2_common::{fx_stdin, rhk_args, run_create};
    let mut a = rhk_args();
    let i = a
        .iter()
        .position(|x| x == "alice=creator:B,C")
        .expect("RHK's creator role");
    a.insert(i + 1, "--role".to_owned());
    a.insert(i + 2, "bob=heir:hot".to_owned());
    a.push("--heir-holds-hot-path".to_owned());
    let o = run_create(&a, &fx_stdin(&crate::root_fixtures::FX5));
    exit(&o, 0);
    let text = all(&o);
    holds(
        &text,
        "kit bob, ms1 plate of hot child 24/0 of seed C: to mint it, run `ms encode --phrase -`",
    );
    holds(&text, "root 1's plate: engrave this ms1 string: ms1");
    let engraved: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("kit ") && l.contains("engrave this ms1 string"))
        .collect();
    assert!(engraved.is_empty(), "{engraved:?}");
}

#[test]
fn w14s3_create_heir_own_seed_gets_no_day0_plate_check() {
    // Spec 4.3 item 9, "the root-made seats and letters": `prints_words`; the
    // closing checklist's heir plate check is for "every heir seat whose
    // words this run printed" (spec section 7 `create` *Root mode: day-0
    // checks*). Root 1 made B and D, so bob (heir of D) gets the words
    // prefix and the heir plate check; gina (heir of the independent seed C,
    // which no root made and whose words the run did not print) gets none.
    let z = Sitting::new();
    let o = create_run(
        J2,
        "B,C,D",
        &z.keys["KEYS2"],
        &["alice=creator:B,D", "bob=heir:D", "gina=heir:C"],
        &[&z.get("ROOT1")],
        &["--seeds", &independent_c()],
    );
    exit(&o, 0);
    let text = all(&o);
    holds(&text, "before sealing bob's bag: `mr verify MR1_CARD");
    lacks(&text, "before sealing gina's bag");
    lacks(&text, "if `create`'s print for kit gina is gone");
    holds(
        &text,
        "kit bob, ms1 plate of D: engrave this ms1 string: ms1",
    );
    lacks(&text, "kit gina, ms1 plate of C: engrave this ms1 string");
}

#[test]
fn w14s3_create_seat_keyed_by_other_roots_child_refused() {
    // Whole-diff s1 I-1: seat @0 (letter B) is keyed with root 4's child B.
    // Root 1 names B and D and made D (seat @1); root 4 names E and made E
    // (seat @2). Root 4 did not name B in the sense that matters here: seat
    // @0's key is another root's child, not root 1's, so seat @0 is expected
    // of root 1 (the lower-numbered root that names B) and its key is not
    // root 1's child B: T20c, with no fact line (the key is not a child of
    // root 1).
    let mut z = Sitting::new();
    z.children("R4", "ROOT4", "B,E");
    let (r1, r4) = (z.get("ROOT1"), z.get("ROOT4"));
    let keys = [
        key_of(&z.get("R4B"), 0),
        key_of(&z.get("R1D"), 1),
        key_of(&z.get("R4E"), 2),
    ];
    let o = create_run(
        J2,
        "B,D,E",
        &keys,
        &["alice=creator:B,D", "bob=heir:E"],
        &[&r1, &r4],
        &[],
    );
    exit(&o, 2);
    let net = Network::Signet;
    let path =
        mr_codec::card::path_text(&mr_codec::card::convention_path(0, 0, net).expect("path"));
    let want = mr_codec::error::t20c(
        0,
        'B',
        1,
        &path,
        1,
        'D',
        &seed_of(&r1).master_fingerprint().to_string(),
        "signet",
        mr_codec::root::base(mr_codec::root::coin(net)),
        None,
    );
    holds(&err(&o), &format!("mr: {want}"));
}
