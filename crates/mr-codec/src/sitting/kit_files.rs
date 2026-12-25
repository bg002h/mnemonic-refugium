//! The two public files of a kit sitting: the kit request
//! (`refugium-kit-request 1`, Refugium Wallet writes it, `mr-sitting kit-seed`
//! reads it) and the check file (`refugium-kit-check 1`, the other way), with
//! the check code. Spec: `design/SPEC_kits_slice1_v0_1.md` of
//! refugium-coordinator, "The two files".
//!
//! Neither file has a field that can carry a secret. Both readers take bytes
//! of any content and never panic; a file longer than [`MAX_BYTES`] is
//! refused, so a caller need read no more than `MAX_BYTES + 1` bytes.
//!
//! The writers format what they are given. What they write reads back when
//! the values have the forms the readers ask for.

use super::FileError;
use crate::Network;
use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use bitcoin::hashes::{Hash, sha256};
use std::str::FromStr;

/// The longest file either reader takes, in bytes.
pub const MAX_BYTES: usize = 65_536;

/// Why a file is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KitFileError {
    /// Line 1 names another version of this format; the value is line 1.
    Version(String),
    /// The first faulty line and its reason.
    Line(FileError),
}

/// A kit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitRequest {
    /// 32 lower-case hex digits, new for each saved file.
    pub request: String,
    /// The card's network.
    pub network: Network,
    /// The set id, 16 lower-case hex digits.
    pub set: String,
    /// The card digest, 16 lower-case hex digits.
    pub card: String,
    /// The `seed` blocks, in file order.
    pub seeds: Vec<KitSeed>,
}

/// One `seed` block of a kit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitSeed {
    /// The seed's letter, `A` to `P`.
    pub letter: char,
    /// The person's name.
    pub name: String,
    /// One key per seat this seed fills, seats rising.
    pub keys: Vec<KitKey>,
}

/// One `key` line of a kit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitKey {
    /// The seat, 0 to 31.
    pub seat: u8,
    /// The master fingerprint; all zeros when the card does not hold it.
    pub fingerprint: Fingerprint,
    /// The path from `m`.
    pub path: DerivationPath,
    /// The extended public key at that path.
    pub xpub: Xpub,
}

/// Where the typed seed of a check file came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// The seed's own plate or words.
    Plate,
    /// Grown from a root plate.
    Root,
}

/// Whether a passphrase was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passphrase {
    /// None.
    None,
    /// One was typed.
    Typed,
}

/// The kind of second copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    /// A new steel plate.
    Steel,
    /// A new paper copy.
    Paper,
    /// A second copy that existed already.
    Have,
}

/// What became of the SeedHammer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedHammer {
    /// Erased.
    Erased,
    /// The way out was used after this run's own load.
    Left,
    /// No steel was cut in this run.
    Unused,
}

/// A check file. Its `read-back` line is always `full`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckFile {
    /// The request's `request`.
    pub request: String,
    /// [`request_sha256`] of the request file's bytes.
    pub request_sha256: String,
    /// The request's `network`.
    pub network: Network,
    /// The request's `set`.
    pub set: String,
    /// The request's `card`.
    pub card: String,
    /// The seed's letter.
    pub letter: char,
    /// The seat of the seed's first `key` line.
    pub seat: u8,
    /// Where the typed seed came from.
    pub from: From,
    /// Whether a passphrase was typed.
    pub passphrase: Passphrase,
    /// The kind of second copy.
    pub copy: CopyKind,
    /// What became of the SeedHammer.
    pub seedhammer: SeedHammer,
}

const REQUEST_MAGIC: &str = "refugium-kit-request";
const CHECK_MAGIC: &str = "refugium-kit-check";
/// The prefix line of the check code.
const CODE_PREFIX: &str = "refugium-kit-check-code 1\n";

const PLAIN: &str = "not plain text";
const HEX16: &str = "16 lower-case hex digits";
const HEX32: &str = "32 lower-case hex digits";
const HEX64: &str = "64 lower-case hex digits";
const NETWORKS: &str = "main, signet, testnet or regtest";
const SEEDS: &str = "a number from 1 to 32";
const SEED: &str = "a letter A to P, one space, and a name of 1 to 64 allowed characters";
const KEY: &str = "@ and a seat from 0 to 31, 8 lower-case hex digits, the path from m, and the extended public key of this network, with one space between them";
const CHECK_SEED: &str = "a letter A to P, one space, @ and a seat from 0 to 31";

/// The highest seat of a card.
const LAST_SEAT: u8 = 31;
/// An extended public key has at most this many characters.
const XPUB_CHARS: usize = 112;
/// An extended key stores its depth in one byte.
const PATH_STEPS: usize = 255;

/// Reads a kit request.
pub fn read_request(bytes: &[u8]) -> Result<KitRequest, KitFileError> {
    let mut lines = Lines::open(bytes, REQUEST_MAGIC)?;
    let request = lines.value("request", HEX32, |v| hex(v, 32))?;
    let network = lines.value("network", NETWORKS, network)?;
    let set = lines.value("set", HEX16, |v| hex(v, 16))?;
    let card = lines.value("card", HEX16, |v| hex(v, 16))?;
    let count = lines.value("seeds", SEEDS, |v| number(v, 32).filter(|n| *n >= 1))?;

    let mut seeds: Vec<KitSeed> = Vec::new();
    let mut taken = [false; LAST_SEAT as usize + 1];
    loop {
        let (letter, name) = lines.value("seed", SEED, seed)?;
        let mut keys: Vec<KitKey> = Vec::new();
        // The block's `key` lines, then the first line that is none.
        let after = loop {
            let line = lines.next()?;
            let (word, value) = split(line.text);
            if word != "key" {
                break line;
            }
            let first = value.split(' ').next().and_then(seat);
            if let Some(n) = first.filter(|n| taken[usize::from(*n)]) {
                return Err(line.fault(format!("seat @{n} appears twice")));
            }
            let last = keys.last().map(|k| k.seat);
            let key = key(value, network)
                .filter(|k| last.is_none_or(|l| l < k.seat))
                .ok_or_else(|| line.fault(format!("key: {KEY}")))?;
            taken[usize::from(key.seat)] = true;
            keys.push(key);
        };
        if keys.is_empty() {
            return Err(after.expected("key"));
        }
        seeds.push(KitSeed { letter, name, keys });
        if seeds.len() < usize::from(count) {
            // The next block: read the line again, as its `seed` line.
            lines.back();
        } else if after.text == "end" {
            lines.finish()?;
            return Ok(KitRequest {
                request,
                network,
                set,
                card,
                seeds,
            });
        } else {
            return Err(after.expected("end"));
        }
    }
}

/// Reads a check file.
pub fn read_check(bytes: &[u8]) -> Result<CheckFile, KitFileError> {
    let mut lines = Lines::open(bytes, CHECK_MAGIC)?;
    let request = lines.value("request", HEX32, |v| hex(v, 32))?;
    let request_sha256 = lines.value("request-sha256", HEX64, |v| hex(v, 64))?;
    let network = lines.value("network", NETWORKS, network)?;
    let set = lines.value("set", HEX16, |v| hex(v, 16))?;
    let card = lines.value("card", HEX16, |v| hex(v, 16))?;
    let (letter, seat) = lines.value("seed", CHECK_SEED, |v| {
        let (letter, at) = v.split_once(' ')?;
        Some((self::letter(letter)?, self::seat(at)?))
    })?;
    let from = lines.value("from", "plate or root", |v| {
        word(v, &[From::Plate, From::Root], From::as_str)
    })?;
    let passphrase = lines.value("passphrase", "none or typed", |v| {
        word(
            v,
            &[Passphrase::None, Passphrase::Typed],
            Passphrase::as_str,
        )
    })?;
    let copy = lines.value("copy", "steel, paper or have", |v| {
        word(
            v,
            &[CopyKind::Steel, CopyKind::Paper, CopyKind::Have],
            CopyKind::as_str,
        )
    })?;
    lines.value("read-back", "full", |v| (v == "full").then_some(()))?;
    let seedhammer = lines.value("seedhammer", "erased, left or unused", |v| {
        word(
            v,
            &[SeedHammer::Erased, SeedHammer::Left, SeedHammer::Unused],
            SeedHammer::as_str,
        )
    })?;
    let line = lines.next()?;
    if line.text != "end" {
        return Err(line.expected("end"));
    }
    lines.finish()?;
    Ok(CheckFile {
        request,
        request_sha256,
        network,
        set,
        card,
        letter,
        seat,
        from,
        passphrase,
        copy,
        seedhammer,
    })
}

impl KitRequest {
    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "{REQUEST_MAGIC} 1\nrequest {}\nnetwork {}\nset {}\ncard {}\nseeds {}\n",
            self.request,
            self.network.as_str(),
            self.set,
            self.card,
            self.seeds.len()
        );
        for seed in &self.seeds {
            s.push_str(&format!("seed {} {}\n", seed.letter, seed.name));
            for k in &seed.keys {
                s.push_str(&format!(
                    "key @{} {} {} {}\n",
                    k.seat,
                    k.fingerprint,
                    path_text(&k.path),
                    k.xpub
                ));
            }
        }
        s.push_str("end\n");
        s
    }
}

impl CheckFile {
    /// The file's text.
    pub fn to_text(&self) -> String {
        format!(
            "{CHECK_MAGIC} 1\nrequest {}\nrequest-sha256 {}\nnetwork {}\nset {}\ncard {}\n\
             seed {} @{}\nfrom {}\npassphrase {}\ncopy {}\nread-back full\nseedhammer {}\nend\n",
            self.request,
            self.request_sha256,
            self.network.as_str(),
            self.set,
            self.card,
            self.letter,
            self.seat,
            self.from.as_str(),
            self.passphrase.as_str(),
            self.copy.as_str(),
            self.seedhammer.as_str()
        )
    }
}

impl From {
    fn as_str(self) -> &'static str {
        match self {
            From::Plate => "plate",
            From::Root => "root",
        }
    }
}

impl Passphrase {
    fn as_str(self) -> &'static str {
        match self {
            Passphrase::None => "none",
            Passphrase::Typed => "typed",
        }
    }
}

impl CopyKind {
    fn as_str(self) -> &'static str {
        match self {
            CopyKind::Steel => "steel",
            CopyKind::Paper => "paper",
            CopyKind::Have => "have",
        }
    }
}

impl SeedHammer {
    fn as_str(self) -> &'static str {
        match self {
            SeedHammer::Erased => "erased",
            SeedHammer::Left => "left",
            SeedHammer::Unused => "unused",
        }
    }
}

/// The `request-sha256` value: SHA-256 of the request file's bytes, in
/// lower-case hex.
pub fn request_sha256(request: &[u8]) -> String {
    sha256::Hash::hash(request).to_string()
}

/// The check code of a check file's bytes, `XXXX-XXXX`.
pub fn check_code(check: &[u8]) -> String {
    let mut data = CODE_PREFIX.as_bytes().to_vec();
    data.extend_from_slice(check);
    let h = sha256::Hash::hash(&data).to_byte_array();
    format!("{:02X}{:02X}-{:02X}{:02X}", h[0], h[1], h[2], h[3])
}

/// One line of a file.
#[derive(Clone, Copy)]
struct Line<'a> {
    no: usize,
    text: &'a str,
}

impl Line<'_> {
    fn fault(&self, reason: impl Into<String>) -> KitFileError {
        fault(self.no, reason)
    }

    fn expected(&self, key: &str) -> KitFileError {
        self.fault(format!("expected {key}"))
    }
}

fn fault(line: usize, reason: impl Into<String>) -> KitFileError {
    KitFileError::Line(FileError {
        line,
        reason: reason.into(),
    })
}

/// The lines of a file, read from the top. A line's own faults are found
/// when it is reached, so the first faulty line wins.
struct Lines<'a> {
    /// Every line with its line feed, if it has one.
    lines: Vec<&'a [u8]>,
    /// The index of the next line.
    at: usize,
}

impl<'a> Lines<'a> {
    /// The version and size tests, then line 1.
    fn open(bytes: &'a [u8], magic: &str) -> Result<Self, KitFileError> {
        if let Some(line) = other_version(bytes, magic) {
            return Err(KitFileError::Version(line));
        }
        if bytes.len() > MAX_BYTES {
            return Err(fault(1, "more than 65,536 bytes"));
        }
        let mut lines = Lines {
            lines: bytes.split_inclusive(|&b| b == b'\n').collect(),
            at: 0,
        };
        let first = lines.next()?;
        let whole = format!("{magic} 1");
        if first.text != whole {
            return Err(first.expected(&whole));
        }
        Ok(lines)
    }

    /// The next line, when it is plain text.
    fn next(&mut self) -> Result<Line<'a>, KitFileError> {
        let no = self.at + 1;
        let Some(raw) = self.lines.get(self.at) else {
            return Err(fault(no, "the file does not end with end"));
        };
        self.at = no;
        let text = raw
            .strip_suffix(b"\n")
            .and_then(|l| std::str::from_utf8(l).ok())
            .filter(|l| {
                !l.is_empty()
                    && !l.starts_with(' ')
                    && !l.ends_with(' ')
                    && !l.chars().any(char::is_control)
            })
            .ok_or_else(|| fault(no, PLAIN))?;
        Ok(Line { no, text })
    }

    /// Gives the last line back.
    fn back(&mut self) {
        self.at -= 1;
    }

    /// The value of the next line, which must be `key` with a value that
    /// `parse` takes.
    fn value<T>(
        &mut self,
        key: &str,
        form: &str,
        parse: impl FnOnce(&'a str) -> Option<T>,
    ) -> Result<T, KitFileError> {
        let line = self.next()?;
        let (word, value) = split(line.text);
        if word != key {
            return Err(line.expected(key));
        }
        parse(value).ok_or_else(|| line.fault(format!("{key}: {form}")))
    }

    /// Nothing may follow `end`.
    fn finish(&mut self) -> Result<(), KitFileError> {
        if self.at == self.lines.len() {
            return Ok(());
        }
        let line = self.next()?;
        Err(line.fault("there is a line after end"))
    }
}

/// Line 1, when it is `<magic> ` and a whole number other than 1.
fn other_version(bytes: &[u8], magic: &str) -> Option<String> {
    let line = bytes.split(|&b| b == b'\n').next()?;
    let line = std::str::from_utf8(line).ok()?;
    let n = line.strip_prefix(magic)?.strip_prefix(' ')?;
    (digits(n) && n != "1").then(|| line.to_owned())
}

/// The key (up to the first space) and the value (the rest, or nothing).
fn split(line: &str) -> (&str, &str) {
    line.split_once(' ').unwrap_or((line, ""))
}

/// A number with no leading zero and no sign.
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s.len() == 1 || !s.starts_with('0'))
}

fn number(s: &str, max: u8) -> Option<u8> {
    s.parse().ok().filter(|n| digits(s) && *n <= max)
}

fn seat(s: &str) -> Option<u8> {
    number(s.strip_prefix('@')?, LAST_SEAT)
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn hex(s: &str, len: usize) -> Option<String> {
    is_hex(s, len).then(|| s.to_owned())
}

fn network(s: &str) -> Option<Network> {
    Network::ALL.into_iter().find(|n| n.as_str() == s)
}

fn word<T: Copy>(s: &str, all: &[T], name: fn(T) -> &'static str) -> Option<T> {
    all.iter().copied().find(|v| name(*v) == s)
}

fn letter(s: &str) -> Option<char> {
    match s.as_bytes() {
        [b @ b'A'..=b'P'] => Some(char::from(*b)),
        _ => None,
    }
}

/// The value of a `seed` line of a request: the letter and the name.
fn seed(value: &str) -> Option<(char, String)> {
    let (l, name) = value.split_once(' ')?;
    let allowed = |c: char| c.is_alphanumeric() || " .,'-\u{2019}_()".contains(c);
    let fits = (1..=64).contains(&name.chars().count())
        && name.chars().all(allowed)
        && !name.starts_with(' ')
        && !name.ends_with(' ');
    fits.then_some((letter(l)?, name.to_owned()))
}

/// The value of a `key` line.
fn key(value: &str, network: Network) -> Option<KitKey> {
    let mut parts = value.split(' ');
    let seat = seat(parts.next()?)?;
    let fp = parts.next()?;
    let fingerprint = is_hex(fp, 8).then(|| Fingerprint::from_str(fp).ok())??;
    let path = path(parts.next()?)?;
    let text = parts.next()?;
    if parts.next().is_some() || text.len() > XPUB_CHARS {
        return None;
    }
    let xpub = Xpub::from_str(text).ok().filter(|x| {
        x.network == bitcoin::NetworkKind::from(network.to_bitcoin())
            && x.to_string() == text
            && (x.depth != 0
                || (x.parent_fingerprint == Fingerprint::default()
                    && u32::from(x.child_number) == 0))
    })?;
    Some(KitKey {
        seat,
        fingerprint,
        path,
        xpub,
    })
}

/// A path from `m`, hardened steps with `'`.
fn path(s: &str) -> Option<DerivationPath> {
    let mut steps = s.split('/');
    if steps.next()? != "m" {
        return None;
    }
    let mut path = Vec::new();
    for step in steps {
        let (n, hardened) = match step.strip_suffix('\'') {
            Some(n) => (n, true),
            None => (step, false),
        };
        let n: u32 = n.parse().ok().filter(|_| digits(n))?;
        let child = if hardened {
            ChildNumber::from_hardened_idx(n)
        } else {
            ChildNumber::from_normal_idx(n)
        };
        path.push(child.ok()?);
        if path.len() > PATH_STEPS {
            return None;
        }
    }
    Some(path.into())
}

fn path_text(path: &DerivationPath) -> String {
    let mut s = String::from("m");
    for step in path {
        match step {
            ChildNumber::Normal { index } => s.push_str(&format!("/{index}")),
            ChildNumber::Hardened { index } => s.push_str(&format!("/{index}'")),
        }
    }
    s
}
