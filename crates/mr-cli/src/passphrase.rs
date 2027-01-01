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
//!
//! [`as_read`] is errata E196's step 6 (e): a reading verb takes a passphrase
//! without the spaces at its ends, unless `--passphrase-exact` is given.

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
    /// `--passphrase-exact`: every value is taken as given (errata E196).
    exact: bool,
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
    pub fn check(
        stdin: &[String],
        file: &[String],
        seeds_given: bool,
        exact: bool,
    ) -> Result<Plan, Failure> {
        let mut plan = Plan {
            exact,
            ..Plan::default()
        };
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

    /// Item 2 steps 4 to 6: the stdin lines, the files, then the byte rule and
    /// [`as_read`] over the values in that order. Pushes `<key>=<passphrase>` entries onto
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
            let bytes = crate::common::WipedFile::open(path)
                .and_then(|mut f| crate::common::read_wiped(&mut f, None))
                .map_err(|e| Failure::io(format!("`{FILE} {key}`: cannot read the file: {e}")))?;
            raw.push((key.clone(), FILE, bytes));
        }
        for (key, flag, bytes) in raw {
            let mut pass = byte_rule(&bytes, flag, &key)?;
            if !self.exact {
                let name = format!("`{flag} {key}`");
                pass = as_read(&name, &format!("leave out {name}"), pass, &mut false)?;
            }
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

/// Item 2 step 6 (a) to (d): UTF-8, one trailing line end dropped, not empty.
/// Any other passphrase is taken: an existing card may have been made on it.
/// Step 6 (e) is [`as_read`].
fn byte_rule(bytes: &[u8], flag: &'static str, key: &str) -> Result<Zeroizing<String>, Failure> {
    let name = format!("`{flag} {key}`");
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Failure::invalid(format!("{name}: the passphrase is not UTF-8 text")))?;
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    if text.is_empty() {
        return Err(Failure::invalid(format!(
            "{name}: the passphrase is empty: to use no passphrase, leave out `{STDIN}`/`{FILE}`"
        )));
    }
    Ok(Zeroizing::new(text.to_owned()))
}

/// Errata E196: `pass` as a reading verb takes it, without the spaces, tabs
/// and byte-order marks at its ends; the line ends left at its end are put
/// back. The note goes out once (`said`), and a passphrase that holds nothing
/// else is refused (exit 8). `source` names where it came from, `remedy` how
/// to give none. Neither text shows anything of the passphrase.
pub fn as_read(
    source: &str,
    remedy: &str,
    pass: Zeroizing<String>,
    said: &mut bool,
) -> Result<Zeroizing<String>, Failure> {
    let (pass, note) = read_with_note(source, remedy, pass, said)?;
    if let Some(note) = note {
        Sink::stderr().line(format_args!("{note}"));
    }
    Ok(pass)
}

/// [`as_read`] for a caller that says the note itself (`mr-sitting`, whose
/// screen is not stderr): the passphrase, and the note when this entry earned
/// it.
pub fn read_with_note(
    source: &str,
    remedy: &str,
    pass: Zeroizing<String>,
    said: &mut bool,
) -> Result<(Zeroizing<String>, Option<String>), Failure> {
    let (line, kept) = mr_codec::seeds::passphrase_ends(&pass);
    if kept.len() == line.len() {
        return Ok((pass, None));
    }
    if kept.is_empty() {
        return Err(Failure::refused(mr_codec::app::root::passphrase_only_line(
            source,
            Some(remedy),
        )));
    }
    let note = (!*said).then(|| {
        *said = true;
        format!(
            "{}: the passphrase from {source} began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.",
            crate::out::program()
        )
    });
    let ends = &pass[line.len()..];
    let mut out = Zeroizing::new(String::with_capacity(kept.len() + ends.len()));
    out.push_str(kept);
    out.push_str(ends);
    Ok((out, note))
}

/// One line of stdin, up to and including the first LF or to the end of input.
/// On a terminal: the label, with the echo off while it is typed (E91's way);
/// on a pipe or a file nothing is printed.
fn read_line(key: &str) -> Result<Zeroizing<Vec<u8>>, Failure> {
    use std::io::IsTerminal;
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
    let read = crate::common::read_wiped(&mut std::io::stdin().lock(), Some(b'\n'));
    if let crate::noecho::Echo::Off(e) = quiet {
        drop(e);
        // The typed newline was not echoed: end the label's line.
        Sink::stderr().line(format_args!(""));
    }
    read.map_err(|e| Failure::io(format!("reading stdin: {e}")))
}
