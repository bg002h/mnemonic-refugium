//! The read verbs' passphrase flags (spec §18 items 1 to 3): `--passphrase-stdin
//! <n>` and `--passphrase-file <n>=<path>` on `export`, `verify`, `member` and
//! `address`. A value is read once and never compared with a second typing; no
//! text quotes a passphrase or a path.
//!
//! The reader takes item 2's steps in order: the flags' syntax (exit 2), the
//! refusal of a flag with no `--seeds`, the seeds (the caller), each
//! `--passphrase-stdin` line, each `--passphrase-file`, then the byte rule over
//! the values in that order. The seed-naming refusals (item 3 (h) to (j)) are the
//! library's, on the entries this module hands it.

use crate::common::Failure;
use crate::out::Sink;
use std::sync::Mutex;
use zeroize::Zeroizing;

/// The flag that came first on the command line, for item 3 (c).
static FIRST: Mutex<&'static str> = Mutex::new(STDIN);

const STDIN: &str = "--passphrase-stdin";
const FILE: &str = "--passphrase-file";

/// Notes which of the two flags came first on the command line, from the verb's
/// matches (its two flags' value indices); called by `parse_cli`.
pub fn note_order(m: &clap::ArgMatches) {
    let first = |id: &str| -> Option<usize> {
        if !m.ids().any(|i| i.as_str() == id) {
            return None;
        }
        m.indices_of(id).and_then(|i| i.min())
    };
    let flag = match (first("passphrase_stdin"), first("passphrase_file")) {
        (Some(s), Some(f)) if f < s => FILE,
        (None, Some(_)) => FILE,
        _ => STDIN,
    };
    *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = flag;
}

/// What the flags' syntax check found: the keys (and paths) in command-line
/// order within each flag.
#[derive(Default)]
pub struct Plan {
    stdin: Vec<String>,
    file: Vec<(String, String)>,
}

/// A seed's key as typed: a position (digits) or a letter A to P, upper-cased.
fn key_of(v: &str) -> Option<String> {
    let v = v.trim();
    if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<usize>().is_ok() {
        return Some(v.to_owned());
    }
    let mut cs = v.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
            Some(c.to_ascii_uppercase().to_string())
        }
        _ => None,
    }
}

impl Plan {
    /// Item 2 step 1 (item 3 (a), (b): exit 2, errata E105 class `invalid`) and step 2 (item 3 (c): exit 1).
    pub fn check(stdin: &[String], file: &[String], seeds_given: bool) -> Result<Plan, Failure> {
        let mut plan = Plan::default();
        for (k, v) in stdin.iter().enumerate() {
            match key_of(v) {
                Some(key) => plan.stdin.push(key),
                None => {
                    return Err(Failure::invalid(format!(
                        "`{STDIN}` value {}: give the seed's position in `--seeds` (from 1) or its letter (A to P), never the passphrase itself",
                        k + 1
                    )));
                }
            }
        }
        for (k, v) in file.iter().enumerate() {
            let parsed = v
                .split_once('=')
                .filter(|(_, path)| !path.is_empty())
                .and_then(|(key, path)| key_of(key).map(|key| (key, path.to_owned())));
            match parsed {
                Some(p) => plan.file.push(p),
                None => {
                    return Err(Failure::invalid(format!(
                        "`{FILE}` value {}: give KEY=PATH, KEY the seed's position in `--seeds` (from 1) or its letter (A to P) and PATH the file that holds its passphrase, never the passphrase itself",
                        k + 1
                    )));
                }
            }
        }
        let any = !plan.stdin.is_empty() || !plan.file.is_empty();
        if !seeds_given && any {
            let flag = if plan.stdin.is_empty() {
                FILE
            } else if plan.file.is_empty() {
                STDIN
            } else {
                *FIRST.lock().unwrap_or_else(|e| e.into_inner())
            };
            return Err(Failure::usage(format!(
                "`{flag}`: no --seeds given; a passphrase belongs to a seed given with --seeds"
            )));
        }
        Ok(plan)
    }

    /// Item 2 steps 4 to 6: the stdin lines, the files, then the byte rule over
    /// the values in that order. Pushes `<key>=<passphrase>` entries onto
    /// `entries` and the flag that gave each onto `flags`.
    pub fn read(
        self,
        entries: &mut Vec<Zeroizing<String>>,
        flags: &mut Vec<&'static str>,
    ) -> Result<(), Failure> {
        let mut raw: Vec<(String, &'static str, Zeroizing<Vec<u8>>)> = Vec::new();
        for key in &self.stdin {
            let line = read_line(key)?;
            raw.push((key.clone(), STDIN, line));
        }
        for (key, path) in &self.file {
            // `<n>=-` is `--passphrase-stdin <n>`'s one line, here at the
            // file step's place (FIX in-dash-stdin D8).
            if path == "-" {
                let line = read_line(key)?;
                raw.push((key.clone(), FILE, line));
                continue;
            }
            let bytes = std::fs::read(path)
                .map_err(|e| Failure::io(format!("`{FILE} {key}`: cannot read the file: {e}")))?;
            raw.push((key.clone(), FILE, Zeroizing::new(bytes)));
        }
        for (key, flag, bytes) in raw {
            let pass = byte_rule(&bytes, flag, &key)?;
            let mut entry = Zeroizing::new(String::with_capacity(key.len() + 1 + pass.len()));
            entry.push_str(&key);
            entry.push('=');
            entry.push_str(&pass);
            entries.push(entry);
            flags.push(flag);
        }
        Ok(())
    }
}

/// Item 2 step 6: UTF-8, one trailing line end dropped, no control character or
/// byte order mark, not empty.
fn byte_rule(bytes: &[u8], flag: &'static str, key: &str) -> Result<Zeroizing<String>, Failure> {
    let name = format!("`{flag} {key}`");
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Failure::invalid(format!("{name}: the passphrase is not UTF-8 text")))?;
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    for (i, c) in text.chars().enumerate() {
        let what = if c == '\u{feff}' {
            "a byte order mark (U+FEFF)"
        } else if c <= '\u{1f}' || c == '\u{7f}' {
            "a control character"
        } else {
            continue;
        };
        let tail = if flag == FILE {
            " (the file holds the passphrase and at most one line end after it)"
        } else {
            ""
        };
        return Err(Failure::invalid(format!(
            "{name}: the passphrase has {what} at character {}: a passphrase holds none{tail}",
            i + 1
        )));
    }
    if text.is_empty() {
        return Err(Failure::invalid(format!(
            "{name}: the passphrase is empty: to use no passphrase, leave out `{STDIN}`/`{FILE}`"
        )));
    }
    Ok(Zeroizing::new(text.to_owned()))
}

/// One line of stdin, up to and including the first LF or to the end of input.
/// On a terminal: the label, with the echo off while it is typed (E91's way);
/// on a pipe or a file nothing is printed.
fn read_line(key: &str) -> Result<Zeroizing<Vec<u8>>, Failure> {
    use std::io::{BufRead, IsTerminal};
    let tty = std::io::stdin().is_terminal();
    let quiet = crate::noecho::Echo::stdin();
    if let crate::noecho::Echo::Held = quiet {
        return Err(Failure::with_code(
            crate::exit_codes::INTERNAL,
            "another prompt holds the terminal's echo: nothing was asked",
        ));
    }
    if tty {
        if let Some(w) = quiet.warning() {
            // A closed stderr loses only the warning.
            Sink::stderr().line(format_args!("{w}"));
        }
        crate::out::prompt(&format!("seed {key}'s passphrase (not shown):"));
    }
    let mut buf = Zeroizing::new(Vec::new());
    let read = std::io::stdin().lock().read_until(b'\n', &mut buf);
    if let crate::noecho::Echo::Off(e) = quiet {
        drop(e);
        // The typed newline was not echoed: end the label's line.
        Sink::stderr().line(format_args!(""));
    }
    read.map_err(|e| Failure::io(format!("reading stdin: {e}")))?;
    Ok(buf)
}
