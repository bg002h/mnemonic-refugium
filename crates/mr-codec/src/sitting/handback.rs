//! I2, the hand-back (spec §5): the reader and the writer.

use std::str::FromStr;

use super::FileError;
use super::text::{self, KeySpec, Ln};

/// One `child <L> <index> <fp>` line of a root block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    /// The grown key's letter, B-P.
    pub letter: char,
    /// The walk 2b index.
    pub index: u32,
    /// The child's master fingerprint with its own passphrase, 8 lowercase hex.
    pub fingerprint: String,
}

/// A `root <n>` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// `<n>`.
    pub number: u32,
    /// The letters, strictly ascending; empty for `letters none`.
    pub letters: Vec<char>,
    /// The `child` lines, in file order.
    pub children: Vec<Child>,
    /// `verified yes` is true.
    pub verified: bool,
}

/// One `record @<j>=[<fp>/<path without m/>]<xpub>` line of a key block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// `<j>`.
    pub seat: u32,
    /// The record's master fingerprint, 8 lowercase hex.
    pub fingerprint: String,
    /// The path without `m/`, `h` for hardened steps.
    pub path: String,
    /// The extended public key as written.
    pub xpub: String,
}

/// A `key <L>` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The key's letter, A-P.
    pub letter: char,
    /// `person`.
    pub person: String,
    /// `role`.
    pub role: String,
    /// `fingerprint`: the master fingerprint with the key's own passphrase.
    pub fingerprint: String,
    /// The `record` lines, in file order.
    pub records: Vec<Record>,
    /// `verified yes` is true.
    pub verified: bool,
}

/// The `hot` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hot {
    /// The parent's letter.
    pub letter: char,
    /// The length used, 12 or 24.
    pub words: u8,
    /// The index chosen.
    pub index: u32,
    /// The child's own letter, one character `A` to `P` (§T11.1; the field
    /// kept its name from the word it held before W1T).
    pub word1: String,
    /// `hot-parent-passphrase yes` is true.
    pub parent_passphrase: bool,
    /// `hot-seat @<j>`, when given.
    pub seat: Option<u32>,
    /// The `hot-key` lines (`[<fp>/<path>]<xpub>`), in file order.
    pub keys: Vec<String>,
    /// The `verified` line, when given.
    pub verified: Option<bool>,
}

/// An I2 hand-back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandBack {
    /// `network`: `main`, `signet`, `testnet` or `regtest`.
    pub network: String,
    /// `plan-id`, 8 lowercase hex.
    pub plan_id: String,
    /// `plan-sha256`, 64 lowercase hex.
    pub plan_sha256: String,
    /// `made-by`'s version.
    pub made_by_version: String,
    /// `made-by`'s commit, 8 lowercase hex.
    pub made_by_commit: String,
    /// `networked yes` is true.
    pub networked: bool,
    /// The root blocks, in file order.
    pub roots: Vec<Root>,
    /// The key blocks, in file order.
    pub keys: Vec<Key>,
    /// The hot block, when the file has one.
    pub hot: Option<Hot>,
    /// `practice yes` is present (§T11.2).
    pub practice: bool,
}

impl HandBack {
    /// Require the roots, grown children and key blocks the parsed plan
    /// asks for (spec §12.1): the same numbers of roots and keys; each
    /// planned key's block with its letter, owner, role, seats and paths; each root
    /// with exactly its planned grown children, each backed by a key block of
    /// the same fingerprint; no phone wallet the plan lacks. Call after the
    /// plan-id, plan-sha256 and network pairing and before a verifier asks
    /// for any private input. `plan` is a [`super::plan::parse`] result: its
    /// rules (ST-PLAN-11, ST-PLAN-13) give every root at least one grown key,
    /// and every key block at least one seat.
    pub fn check_plan_coverage(&self, plan: &super::plan::Plan) -> Result<(), String> {
        use super::plan::Make;
        use std::collections::BTreeSet;
        if self.roots.len() != plan.roots.len() || self.keys.len() != plan.keys.len() {
            return Err("the number of roots or keys differs".into());
        }
        let mut used_letters = BTreeSet::new();
        for key in &self.keys {
            if !used_letters.insert(key.letter) {
                return Err(format!("key {} occurs more than once", key.letter));
            }
        }
        for (position, pk) in plan.keys.iter().enumerate() {
            // Seats are unique across the plan, including keys declared with
            // a letter of '?'. Check plan order after identifying each key.
            let first = pk.seats.first().ok_or("a planned key has no seat")?;
            let key = self
                .keys
                .iter()
                .find(|k| k.records.iter().any(|r| r.seat == first.seat))
                .ok_or_else(|| format!("no key covers planned seat @{}", first.seat))?;
            if key.letter != self.keys[position].letter
                || pk.letter.is_some_and(|l| l != key.letter)
                || pk.person != key.person
                || pk.role != key.role
                || key.records.len() != pk.seats.len()
                || !pk.seats.iter().all(|s| {
                    key.records.iter().any(|r| {
                        r.seat == s.seat
                            && Some(r.path.as_str()) == s.path.strip_prefix("m/")
                            && r.fingerprint == key.fingerprint
                    })
                })
            {
                return Err(format!(
                    "key {} differs from its planned owner, seats or paths",
                    key.letter
                ));
            }
        }
        for (pr, hr) in plan.roots.iter().zip(&self.roots) {
            let expected: Vec<_> = plan
                .keys
                .iter()
                .filter(|k| k.make == Make::GrownRoot(pr.number))
                .filter_map(|k| k.letter)
                .collect();
            let actual: Vec<_> = hr.children.iter().map(|c| c.letter).collect();
            if pr.number != hr.number
                || pr.letters != hr.letters
                || actual != expected
                || !hr.children.iter().all(|c| {
                    self.keys
                        .iter()
                        .any(|k| k.letter == c.letter && k.fingerprint == c.fingerprint)
                })
            {
                return Err(format!(
                    "root {} differs from its planned children or their keys",
                    pr.number
                ));
            }
        }
        if self.hot.is_some() && plan.hot.is_none() {
            return Err("the hand-back contains an unplanned phone wallet".into());
        }
        Ok(())
    }
}

/// The line numbers of a hand-back's lines that `create` names when the
/// file does not hold together (§14.2): a root's, its `letters` and each
/// `child`, and a key's `fingerprint`; in file order, parallel to
/// [`HandBack::roots`] and [`HandBack::keys`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    /// One per root block.
    pub roots: Vec<RootLines>,
    /// One per key block.
    pub keys: Vec<KeyLines>,
}

/// A root block's line numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootLines {
    /// Its `root <n>` line.
    pub root: usize,
    /// Its `letters` line.
    pub letters: usize,
    /// Its `child` lines, parallel to [`Root::children`].
    pub children: Vec<usize>,
}

/// A key block's line numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyLines {
    /// Its `key <L>` line.
    pub key: usize,
    /// Its `fingerprint` line.
    pub fingerprint: usize,
}

const MAGIC: &str = "refugium-handback";

// The value rules, in words (ST-FILE-09's `<rule>`; one constant per key).
const RULE_NETWORK: &str = "network is main, signet, testnet or regtest";
const RULE_PLAN_ID: &str = "plan-id is 8 lowercase hex digits";
const RULE_PLAN_SHA256: &str = "plan-sha256 is 64 lowercase hex digits";
const RULE_MADE_BY: &str = "made-by is mr-sitting, a version with no space, and the commit in parentheses (8 lowercase hex digits)";
const RULE_NETWORKED: &str = "networked is yes or no";
const RULE_VERIFIED: &str = "verified is yes or no";
const RULE_PARENT_PASSPHRASE: &str = "hot-parent-passphrase is yes or no";
const RULE_ROOT: &str =
    "root is the block's place among the root blocks (1, then 2, and so on), with no leading zero";
const RULE_LETTERS: &str = "letters is the letters B to P, comma-separated, in ascending order with none repeated, or none";
const RULE_CHILD: &str = "child is a letter B to P, an index (0 to 2147483647, no leading zero) and a fingerprint (8 lowercase hex digits)";
const RULE_KEY: &str = "key is a letter A to P";
const RULE_PERSON: &str = "person is a name of 1 to 64 bytes with no space, comma, colon, # or =";
const RULE_ROLE: &str = "role is creator, cosigner, heir or executor";
const RULE_FINGERPRINT: &str = "fingerprint is 8 lowercase hex digits";
const RULE_RECORD: &str = "record is @<j>=[<fp>/<path>]<xpub>: a seat number 0 to 255, the block's fingerprint (8 lowercase hex digits), a path with h for hardened steps, and an extended public key of the network (tpub on a test network, xpub on main)";
const RULE_HOT: &str = "hot is a letter A to P, 12 or 24, an index (0 to 2147483647, no leading zero) and the child's letter A to P";
const RULE_HOT_CHILD: &str = "the hot child's letter is one capital letter A to P";
const RULE_PRACTICE: &str = "practice is yes, or the line is left out";
const RULE_HOT_SEAT: &str = "hot-seat is @ and a seat number 0 to 255, with no leading zero";
const RULE_HOT_KEY: &str = "hot-key is [<fp>/<path>]<xpub>: an 8-digit lowercase hex fingerprint, a path with h for hardened steps, and an extended public key of the network (tpub on a test network, xpub on main)";

const INDEX_MAX: u64 = (1 << 31) - 1;

const fn k(key: &'static str, repeats: bool, required: bool) -> KeySpec {
    KeySpec {
        key,
        repeats,
        required,
    }
}

const HEADER: [KeySpec; 6] = [
    k("network", false, true),
    k("plan-id", false, true),
    k("plan-sha256", false, true),
    k("made-by", false, true),
    k("networked", false, true),
    k("practice", false, false),
];
const ROOT: [KeySpec; 4] = [
    k("root", false, true),
    k("letters", false, true),
    k("child", true, false),
    k("verified", false, true),
];
const KEY: [KeySpec; 6] = [
    k("key", false, true),
    k("person", false, true),
    k("role", false, true),
    k("fingerprint", false, true),
    k("record", true, false),
    k("verified", false, true),
];
const HOT: [KeySpec; 5] = [
    k("hot", false, true),
    k("hot-parent-passphrase", false, true),
    k("hot-seat", false, false),
    k("hot-key", true, false),
    k("verified", false, false),
];

fn yes_no(v: &str) -> Option<bool> {
    match v {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn letter(s: &str, lowest: char) -> Option<char> {
    let mut it = s.chars();
    let c = it.next()?;
    (it.next().is_none() && (lowest..='P').contains(&c)).then_some(c)
}

fn index(s: &str) -> Option<u32> {
    text::decimal(s, INDEX_MAX).and_then(|n| u32::try_from(n).ok())
}

/// `[<fp>/<path>]<xpub>` -> its three parts, the xpub checked for `main` or a test network.
fn bracket_record(s: &str, main: bool) -> Option<(String, String, String)> {
    let inner = s.strip_prefix('[')?;
    let (head, xpub) = inner.split_once(']')?;
    let (fp, path) = head.split_once('/')?;
    if !text::lower_hex(fp, 8) || path.is_empty() {
        return None;
    }
    for step in path.split('/') {
        let digits = step.strip_suffix('h').unwrap_or(step);
        text::decimal(digits, INDEX_MAX)?;
    }
    let key = bitcoin::bip32::Xpub::from_str(xpub).ok()?;
    let is_main = matches!(key.network, bitcoin::NetworkKind::Main);
    (is_main == main).then(|| (fp.to_owned(), path.to_owned(), xpub.to_owned()))
}

fn person_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.contains([' ', ',', ':', '#', '='])
}

fn letters_value(s: &str) -> Option<Vec<char>> {
    if s == "none" {
        return Some(Vec::new());
    }
    let mut out: Vec<char> = Vec::new();
    for part in s.split(',') {
        let c = letter(part, 'B')?;
        if out.last().is_some_and(|p| *p >= c) {
            return None;
        }
        out.push(c);
    }
    Some(out)
}

/// The value of a line whose key has one.
fn value<'a>(ln: &Ln<'a>) -> &'a str {
    ln.split().1.unwrap_or("")
}

fn parse_header(block: &[Ln<'_>]) -> Result<HandBack, FileError> {
    let seen = text::walk_block(block, &HEADER, 1)?;
    let get = |i: usize| {
        seen.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, l)| *l)
            .expect("a required key")
    };
    let (net_ln, id_ln, sha_ln, by_ln, nw_ln) = (get(0), get(1), get(2), get(3), get(4));
    let network = value(&net_ln);
    if !matches!(network, "main" | "signet" | "testnet" | "regtest") {
        return Err(text::bad_value(&net_ln, RULE_NETWORK));
    }
    let plan_id = value(&id_ln);
    if !text::lower_hex(plan_id, 8) {
        return Err(text::bad_value(&id_ln, RULE_PLAN_ID));
    }
    let sha = value(&sha_ln);
    if !text::lower_hex(sha, 64) {
        return Err(text::bad_value(&sha_ln, RULE_PLAN_SHA256));
    }
    let by: Vec<&str> = value(&by_ln).split(' ').collect();
    let made = match by.as_slice() {
        ["mr-sitting", version, commit]
            if !version.is_empty()
                && commit.len() == 10
                && commit.starts_with('(')
                && commit.ends_with(')')
                && text::lower_hex(&commit[1..9], 8) =>
        {
            Some(((*version).to_owned(), commit[1..9].to_owned()))
        }
        _ => None,
    };
    let Some((made_by_version, made_by_commit)) = made else {
        return Err(text::bad_value(&by_ln, RULE_MADE_BY));
    };
    let Some(networked) = yes_no(value(&nw_ln)) else {
        return Err(text::bad_value(&nw_ln, RULE_NETWORKED));
    };
    let practice = match seen.iter().find(|(j, _)| *j == 5) {
        Some((_, ln)) if value(ln) == "yes" => true,
        Some((_, ln)) => return Err(text::bad_value(ln, RULE_PRACTICE)),
        None => false,
    };
    Ok(HandBack {
        network: network.to_owned(),
        plan_id: plan_id.to_owned(),
        plan_sha256: sha.to_owned(),
        made_by_version,
        made_by_commit,
        networked,
        roots: Vec::new(),
        keys: Vec::new(),
        hot: None,
        practice,
    })
}

fn parse_root(block: &[Ln<'_>], place: u64) -> Result<(Root, RootLines), FileError> {
    let seen = text::walk_block(block, &ROOT, block[0].no)?;
    let mut root = Root {
        number: 0,
        letters: Vec::new(),
        children: Vec::new(),
        verified: false,
    };
    let mut lines = RootLines {
        root: block[0].no,
        letters: 0,
        children: Vec::new(),
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => {
                root.number = text::decimal(v, INDEX_MAX)
                    .filter(|n| *n == place)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| text::bad_value(ln, RULE_ROOT))?;
            }
            1 => {
                lines.letters = ln.no;
                root.letters = letters_value(v).ok_or_else(|| text::bad_value(ln, RULE_LETTERS))?;
            }
            2 => {
                let parts: Vec<&str> = v.split(' ').collect();
                let child = match parts.as_slice() {
                    [l, idx, fp] => match (letter(l, 'B'), index(idx)) {
                        (Some(letter), Some(index)) if text::lower_hex(fp, 8) => Some(Child {
                            letter,
                            index,
                            fingerprint: (*fp).to_owned(),
                        }),
                        _ => None,
                    },
                    _ => None,
                };
                lines.children.push(ln.no);
                root.children
                    .push(child.ok_or_else(|| text::bad_value(ln, RULE_CHILD))?);
            }
            _ => {
                root.verified = yes_no(v).ok_or_else(|| text::bad_value(ln, RULE_VERIFIED))?;
            }
        }
    }
    Ok((root, lines))
}

fn parse_key(block: &[Ln<'_>], main: bool) -> Result<(Key, KeyLines), FileError> {
    let seen = text::walk_block(block, &KEY, block[0].no)?;
    let mut key = Key {
        letter: 'A',
        person: String::new(),
        role: String::new(),
        fingerprint: String::new(),
        records: Vec::new(),
        verified: false,
    };
    let mut lines = KeyLines {
        key: block[0].no,
        fingerprint: 0,
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => key.letter = letter(v, 'A').ok_or_else(|| text::bad_value(ln, RULE_KEY))?,
            1 => {
                if !person_ok(v) {
                    return Err(text::bad_value(ln, RULE_PERSON));
                }
                key.person = v.to_owned();
            }
            2 => {
                if !matches!(v, "creator" | "cosigner" | "heir" | "executor") {
                    return Err(text::bad_value(ln, RULE_ROLE));
                }
                key.role = v.to_owned();
            }
            3 => {
                if !text::lower_hex(v, 8) {
                    return Err(text::bad_value(ln, RULE_FINGERPRINT));
                }
                lines.fingerprint = ln.no;
                key.fingerprint = v.to_owned();
            }
            4 => {
                let rec = v
                    .strip_prefix('@')
                    .and_then(|r| r.split_once('='))
                    .and_then(|(j, rest)| {
                        let seat = text::decimal(j, 255)?;
                        let (fingerprint, path, xpub) = bracket_record(rest, main)?;
                        // The key's records are at its fingerprint (§5).
                        if fingerprint != key.fingerprint {
                            return None;
                        }
                        Some(Record {
                            seat: u32::try_from(seat).ok()?,
                            fingerprint,
                            path,
                            xpub,
                        })
                    });
                key.records
                    .push(rec.ok_or_else(|| text::bad_value(ln, RULE_RECORD))?);
            }
            _ => key.verified = yes_no(v).ok_or_else(|| text::bad_value(ln, RULE_VERIFIED))?,
        }
    }
    Ok((key, lines))
}

fn parse_hot(block: &[Ln<'_>], main: bool) -> Result<Hot, FileError> {
    let seen = text::walk_block(block, &HOT, block[0].no)?;
    let mut hot = Hot {
        letter: 'A',
        words: 12,
        index: 0,
        word1: String::new(),
        parent_passphrase: false,
        seat: None,
        keys: Vec::new(),
        verified: None,
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => {
                let parts: Vec<&str> = v.split(' ').collect();
                let parsed = match parts.as_slice() {
                    [l, n, idx, c] => {
                        let words = match *n {
                            "12" => Some(12u8),
                            "24" => Some(24u8),
                            _ => None,
                        };
                        match (letter(l, 'A'), words, index(idx)) {
                            (Some(letter), Some(words), Some(index)) => {
                                Some((letter, words, index, *c))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let (l, w, i2, child) = parsed.ok_or_else(|| text::bad_value(ln, RULE_HOT))?;
                let word = letter(child, 'A')
                    .ok_or_else(|| text::bad_value(ln, RULE_HOT_CHILD))?
                    .to_string();
                (hot.letter, hot.words, hot.index, hot.word1) = (l, w, i2, word);
            }
            1 => {
                hot.parent_passphrase =
                    yes_no(v).ok_or_else(|| text::bad_value(ln, RULE_PARENT_PASSPHRASE))?;
            }
            2 => {
                let seat = v
                    .strip_prefix('@')
                    .and_then(|j| text::decimal(j, 255))
                    .and_then(|n| u32::try_from(n).ok());
                hot.seat = Some(seat.ok_or_else(|| text::bad_value(ln, RULE_HOT_SEAT))?);
            }
            3 => {
                if bracket_record(v, main).is_none() {
                    return Err(text::bad_value(ln, RULE_HOT_KEY));
                }
                hot.keys.push(v.to_owned());
            }
            _ => {
                hot.verified = Some(yes_no(v).ok_or_else(|| text::bad_value(ln, RULE_VERIFIED))?);
            }
        }
    }
    Ok(hot)
}

/// Reads a hand-back: every rule of §4.1 and §5; root blocks are numbered 1,
/// 2, … in file order (§5: one per plan root, plan order).
pub fn parse(bytes: &[u8]) -> Result<HandBack, FileError> {
    parse_with_lines(bytes).map(|(h, _)| h)
}

/// [`parse`], and the line numbers `create` names (§14.2).
pub fn parse_with_lines(bytes: &[u8]) -> Result<(HandBack, Lines), FileError> {
    let all = text::lines(bytes)?;
    let first = all[0];
    if first != format!("{MAGIC} 1") {
        let newer = first
            .strip_prefix(MAGIC)
            .and_then(|r| r.strip_prefix(' '))
            .filter(|v| text::decimal(v, u64::MAX).is_some_and(|n| n > 1));
        return Err(match newer {
            Some(v) => text::newer_version(v),
            None => text::bad_magic(MAGIC),
        });
    }
    // Blocks: runs of lines between empty lines.
    let mut blocks: Vec<Vec<Ln<'_>>> = vec![Vec::new()];
    for (i, text) in all.iter().enumerate() {
        if text.is_empty() {
            blocks.push(Vec::new());
        } else {
            blocks
                .last_mut()
                .expect("a block")
                .push(Ln { no: i + 1, text });
        }
    }
    let mut it = blocks.into_iter();
    let head = it.next().expect("the header block");
    let mut out = parse_header(&head[1..])?;
    let main = out.network == "main";
    let mut stage = 0u8;
    let mut lines = Lines::default();
    for block in it {
        let (word, _) = block[0].split();
        let (want, name) = match word {
            "root" => (0u8, "root"),
            "key" => (1, "key"),
            "hot" => (2, "hot"),
            other => return Err(text::unknown_block(block[0].no, other)),
        };
        if want < stage || (want == 2 && stage == 3) {
            return Err(text::blocks_out_of_order(block[0].no));
        }
        stage = if want == 2 { 3 } else { want };
        match name {
            "root" => {
                let (r, l) = parse_root(&block, out.roots.len() as u64 + 1)?;
                out.roots.push(r);
                lines.roots.push(l);
            }
            "key" => {
                let (k, l) = parse_key(&block, main)?;
                out.keys.push(k);
                lines.keys.push(l);
            }
            _ => out.hot = Some(parse_hot(&block, main)?),
        }
    }
    Ok((out, lines))
}

fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Writes a hand-back; `write(&parse(b)?) == b` for every valid file.
pub fn write(h: &HandBack) -> Vec<u8> {
    let mut s = String::new();
    let mut line = |t: String| {
        s.push_str(&t);
        s.push('\n');
    };
    line(format!("{MAGIC} 1"));
    line(format!("network {}", h.network));
    line(format!("plan-id {}", h.plan_id));
    line(format!("plan-sha256 {}", h.plan_sha256));
    line(format!(
        "made-by mr-sitting {} ({})",
        h.made_by_version, h.made_by_commit
    ));
    line(format!("networked {}", yn(h.networked)));
    if h.practice {
        line("practice yes".to_owned());
    }
    for r in &h.roots {
        line(String::new());
        line(format!("root {}", r.number));
        let letters = if r.letters.is_empty() {
            "none".to_owned()
        } else {
            r.letters
                .iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        line(format!("letters {letters}"));
        for c in &r.children {
            line(format!("child {} {} {}", c.letter, c.index, c.fingerprint));
        }
        line(format!("verified {}", yn(r.verified)));
    }
    for key in &h.keys {
        line(String::new());
        line(format!("key {}", key.letter));
        line(format!("person {}", key.person));
        line(format!("role {}", key.role));
        line(format!("fingerprint {}", key.fingerprint));
        for r in &key.records {
            line(format!(
                "record @{}=[{}/{}]{}",
                r.seat, r.fingerprint, r.path, r.xpub
            ));
        }
        line(format!("verified {}", yn(key.verified)));
    }
    if let Some(hot) = &h.hot {
        line(String::new());
        line(format!(
            "hot {} {} {} {}",
            hot.letter, hot.words, hot.index, hot.word1
        ));
        line(format!(
            "hot-parent-passphrase {}",
            yn(hot.parent_passphrase)
        ));
        if let Some(seat) = hot.seat {
            line(format!("hot-seat @{seat}"));
        }
        for k in &hot.keys {
            line(format!("hot-key {k}"));
        }
        if let Some(v) = hot.verified {
            line(format!("verified {}", yn(v)));
        }
    }
    s.into_bytes()
}
