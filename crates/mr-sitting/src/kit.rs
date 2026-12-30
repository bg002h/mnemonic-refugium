//! The three device subcommands (spec S3 K9): `kit-write`, `kit-wipe` and
//! `erase-sealed`. None reads a secret: no lock, hardening, network test or
//! mode; one file in `$XDG_RUNTIME_DIR` for picotool, unlinked before the exit.

use mr_cli::exit_codes as X;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mr_codec::sitting::sealed;

use crate::picotool::{self, Erase, Runner};

/// The characters of an `mr1`, `mk1` or `md1` record after its HRP.
const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
/// The most bytes a kit payload's records hold, joined by one LF.
const RECORDS_MAX: usize = 32_734;

/// Check the public payloads before the sitting displays a digest or offers a write.
pub(crate) fn inventory_plans_match(plans: &[String], records: &[&str]) -> bool {
    if plans.is_empty() {
        return true;
    } // oversized kits can still be checked by hand
    let mut values = Vec::new();
    for (index, bytes) in plans.iter().enumerate() {
        let Ok(p) = parse_plan(bytes.as_bytes()) else {
            return false;
        };
        let refs = p.records.iter().map(String::as_str).collect::<Vec<_>>();
        if p.x as usize != index + 1
            || p.y as usize != plans.len()
            || p.digest != sealed::format_hash(&sealed::public_data_hash(&refs, false))
        {
            return false;
        }
        values.extend(p.records);
    }
    values
        .iter()
        .map(String::as_str)
        .eq(records.iter().copied())
}

/// A plan the grammar accepted.
#[derive(Debug)]
struct Plan {
    x: u32,
    y: u32,
    digest: String,
    records: Vec<String>,
    cards: Vec<std::ops::Range<usize>>,
}

/// Set by the kit commands' signal handler (K9): the signal that arrived (0: none).
static SIGNALLED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

extern "C" fn on_signal(sig: libc::c_int) {
    SIGNALLED.store(sig, std::sync::atomic::Ordering::SeqCst);
}

/// K9: SIGINT, SIGTERM and SIGHUP only note the signal, so the device file is still overwritten
/// and unlinked before the exit. A handler (not `SIG_IGN`) is reset by `exec`: picotool keeps
/// each signal's default action, so a terminal's Ctrl-C still ends it.
fn catch_signals() {
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: a zeroed `sigaction` with a handler set is valid; the handler only stores an
        // atomic, which is async-signal-safe.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

/// ST-KIT-14 when a signal arrived before the first device step (K9), then
/// the run ends by that signal (errata E105, R10: the shell sees 128+N);
/// 128+N is the fallback should the raise return.
fn stopped(done: &str) -> Option<u8> {
    let sig = SIGNALLED.load(std::sync::atomic::Ordering::SeqCst);
    if sig == 0 {
        return None;
    }
    let _ = writeln!(
        std::io::stderr(),
        "mr-sitting: stopped by a signal before changing the device: the SeedHammer was not {done}. Check the connected device and repeat the intended command."
    );
    crate::wipe::raise_default(sig);
    Some(128u8.saturating_add(u8::try_from(sig).unwrap_or(0)))
}

/// Prints `msg` and returns `code` (errata E105's class of the failure).
fn err(code: u8, msg: String) -> u8 {
    let _ = crate::net::say_to(&mut std::io::stderr().lock(), &msg);
    code
}

/// `<n>`: a decimal with no leading zero (`0` is not one here: every bound is 1 or more).
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn hex_digits(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// S4 E6-5's grammar, read strictly (K9.1): the plan, or `(line, reason)` of the first failure.
fn parse_plan(bytes: &[u8]) -> Result<Plan, (usize, String)> {
    const R1: &str = "the plan is ASCII text, each line ended by one line feed, with no empty line";
    // r1: the first offending line among a bad byte, an empty line and a missing final LF.
    let mut line = 1usize;
    let mut r1_at: Option<usize> = None;
    let mut prev_lf = true; // a line start
    for &b in bytes {
        if b == b'\n' {
            if prev_lf {
                r1_at = Some(line);
                break;
            }
            line += 1;
            prev_lf = true;
        } else if (0x20..=0x7e).contains(&b) {
            prev_lf = false;
        } else {
            r1_at = Some(line);
            break;
        }
    }
    if r1_at.is_none() && (bytes.is_empty() || *bytes.last().expect("non-empty") != b'\n') {
        r1_at = Some(line);
    }
    if let Some(n) = r1_at {
        return Err((n, R1.to_owned()));
    }
    let text = std::str::from_utf8(bytes).expect("ASCII");
    let lines: Vec<&str> = text.split_terminator('\n').collect();
    let at = |i: usize| lines.get(i).copied().unwrap_or("");
    // The line number of line index i, the missing line of a short plan included.
    let n = |i: usize| i + 1;
    if at(0) != PLAN_LINE_1 {
        let reason = match plan_version(at(0)) {
            Some(v) => format!(
                "refugium-kit-payload version {} is not one this release reads (it reads 1)",
                crate::net::shown(v)
            ),
            None => "line 1 must be refugium-kit-payload 1".into(),
        };
        return Err((n(0), reason));
    }
    if !at(1)
        .strip_prefix("set ")
        .is_some_and(|v| hex_digits(v, 16))
    {
        return Err((n(1), "expected set and 16 lower-case hex digits".into()));
    }
    let xy = at(2)
        .strip_prefix("payload ")
        .and_then(|r| r.split_once(" of "))
        .and_then(|(x, y)| Some((number(x)?, number(y)?)))
        .filter(|(x, y)| x <= y);
    let Some((x, y)) = xy else {
        return Err((n(2), "expected payload <x> of <y>, with 1 <= x <= y".into()));
    };
    let digest = at(3).strip_prefix("digest ").filter(|d| {
        let g: Vec<&str> = d.split(' ').collect();
        g.len() == 8 && g.iter().all(|g| hex_digits(g, 4))
    });
    let Some(digest) = digest else {
        return Err((
            n(3),
            "expected digest and 8 groups of 4 lower-case hex digits".into(),
        ));
    };
    let declared = at(4)
        .strip_prefix("records ")
        .and_then(number)
        .filter(|r| (1..=255).contains(r));
    let Some(declared) = declared else {
        return Err((n(4), "expected records and a number from 1 to 255".into()));
    };
    // Cards from line 6.
    let mut i = 5usize;
    let mut records: Vec<String> = Vec::new();
    let mut cards = Vec::new();
    let mut k = 0u32;
    loop {
        // A card line is due.
        k += 1;
        let kind = at(i)
            .strip_prefix("card ")
            .and_then(|r| r.split_once(' '))
            .filter(|(kk, kind)| number(kk) == Some(k) && ["mr1", "mk1", "md1"].contains(kind))
            .map(|(_, kind)| kind);
        let Some(kind) = kind else {
            return Err((
                n(i),
                format!("expected card {k} mr1, card {k} mk1 or card {k} md1"),
            ));
        };
        let card_line = i;
        i += 1;
        let mut held = 0;
        while let Some(rec) = lines.get(i).and_then(|l| l.strip_prefix("record ")) {
            let ok = rec
                .strip_prefix(kind)
                .is_some_and(|t| !t.is_empty() && t.chars().all(|c| ALPHABET.contains(c)));
            if !ok {
                return Err((
                    n(i),
                    format!(
                        "a record of an {kind} card starts {kind} and then holds only the characters {ALPHABET}"
                    ),
                ));
            }
            records.push(rec.to_owned());
            held += 1;
            i += 1;
        }
        cards.push(records.len() - held..records.len());
        let next_is_card = lines.get(i).is_some_and(|l| l.starts_with("card "));
        let next_is_end = lines.get(i) == Some(&"end");
        if held == 0 && (next_is_card || next_is_end) {
            return Err((n(card_line), format!("card {k} holds no record")));
        }
        if next_is_card {
            continue;
        }
        if next_is_end {
            i += 1;
            break;
        }
        // Neither a record, a card nor end: that line, or the last line when end is missing.
        return Err((
            n(i.min(lines.len() - 1)),
            "expected a record line, the next card or end".into(),
        ));
    }
    if i < lines.len() {
        return Err((n(i), "nothing may follow end".into()));
    }
    if records.len() != declared as usize {
        return Err((
            5,
            format!(
                "records says {declared} but the plan holds {} record lines",
                records.len()
            ),
        ));
    }
    let joined = records.iter().map(String::len).sum::<usize>() + records.len() - 1;
    if joined > RECORDS_MAX {
        return Err((
            5,
            format!(
                "the records joined by line feeds are {joined} bytes; a kit payload holds at most {RECORDS_MAX}"
            ),
        ));
    }
    Ok(Plan {
        x,
        y,
        digest: digest.to_owned(),
        records,
        cards,
    })
}

/// The one file picotool reads or writes: `$XDG_RUNTIME_DIR/refugium-device-<pid>.bin`
/// (0600, `O_EXCL`), overwritten with zeros and unlinked when dropped.
struct DeviceFile {
    path: PathBuf,
}

impl DeviceFile {
    /// Creates it holding `bytes`; `Err(ST-KIT-13)` on any failure.
    fn create(runtime: &Path, bytes: &[u8]) -> Result<DeviceFile, String> {
        use std::os::unix::fs::OpenOptionsExt;
        let path = runtime.join(format!("refugium-device-{}.bin", std::process::id()));
        let bad = |e: std::io::Error| {
            format!(
                "mr-sitting: the file {} cannot be written: {e}",
                path.display()
            )
        };
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(bad)?;
        let me = DeviceFile { path: path.clone() };
        f.write_all(bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| {
                format!(
                    "mr-sitting: the file {} cannot be written: {e}",
                    path.display()
                )
            })?;
        Ok(me)
    }

    fn arg(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for DeviceFile {
    fn drop(&mut self) {
        let _ = crate::wipe::zero(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

/// ST-KIT-05's check, then K5.1 (ST-KIT-09): the RAM folder and the runner.
fn ready() -> Result<(PathBuf, Runner), u8> {
    // K9: base §3.5's tmpfs or ramfs test only (these commands never use `refugium-sitting`,
    // so E-SIT-45's check of it is not theirs); an empty value is not set.
    let var = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty());
    let Some(rt) = var
        .clone()
        .and_then(|v| crate::wipe::ram_dir(PathBuf::from(v)))
    else {
        let why = if var.is_none() {
            "is not set"
        } else {
            "is not on tmpfs or ramfs"
        };
        return Err(err(
            X::IO,
            format!(
                "mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR {why}): this command needs one for the file picotool reads"
            ),
        ));
    };
    let runner = Runner::current();
    if let Err(why) = runner.usable() {
        return Err(err(
            X::IO,
            format!(
                "mr-sitting: picotool, the program that writes the SeedHammer, cannot be used: {why}"
            ),
        ));
    }
    Ok((rt, runner))
}

/// ST-KIT-07 and exit 32 (errata E105) for a failed `load` or erase step.
fn failed(done: &str, why: &str) -> u8 {
    let _ = writeln!(
        std::io::stderr(),
        "mr-sitting: the SeedHammer was not {done} ({why}): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again"
    );
    X::IO
}

/// Line 1 of a public kit mr-gui exports (refugium-wallet `PublicKit::text`).
const PUBLIC_KIT_V1: &str = "# Refugium public kit v1";
/// Line 1 of a kit payload plan.
const PLAN_LINE_1: &str = "refugium-kit-payload 1";

/// The number on a kit payload plan's line 1, when it has one.
fn plan_version(line: &str) -> Option<&str> {
    line.strip_prefix("refugium-kit-payload ")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Line 1 of `bytes` (the bytes up to the first LF, one trailing CR dropped), as text when it is.
fn first_line(bytes: &[u8]) -> Option<&str> {
    let end = bytes
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(bytes.len());
    let line = &bytes[..end];
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    std::str::from_utf8(line).ok()
}

/// A kit payload plan's checks after its kind is settled: the grammar (ST-KIT-02, ST-KIT-03)
/// and the digest line (ST-KIT-04).
fn plan_from_bytes(p: &std::path::Display<'_>, bytes: &[u8]) -> Result<Plan, u8> {
    let plan = parse_plan(bytes).map_err(|(line, reason)| {
        err(
            X::INVALID,
            format!("mr-sitting: kit payload plan {p} line {line}: {reason}"),
        )
    })?;
    let refs: Vec<_> = plan.records.iter().map(String::as_str).collect();
    let computed = sealed::format_hash(&sealed::public_data_hash(&refs, false));
    if computed != plan.digest {
        return Err(err(
            X::INVALID,
            format!(
                "mr-sitting: kit payload plan {p}: its digest line says {}, but its records give {computed}: the plan changed after mr-gui wrote it; save it again from mr-gui",
                plan.digest
            ),
        ));
    }
    Ok(plan)
}

const KIT_LIMIT: u64 = 262_144;

fn read_kit(path: &Path, kind: &str) -> Result<Vec<u8>, u8> {
    use std::os::unix::fs::OpenOptionsExt;
    let io = |e| {
        err(
            X::IO,
            format!(
                "mr-sitting: the {kind} {} cannot be read: {e}",
                path.display()
            ),
        )
    };
    let refused = || {
        err(X::REFUSED, "mr-sitting: --kit needs a regular file of at most 262144 bytes. Export the kit again from Refugium Wallet.".into())
    };
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .map_err(io)?;
    let meta = file.metadata().map_err(io)?;
    if !meta.is_file() || meta.len() > KIT_LIMIT {
        return Err(refused());
    }
    let mut bytes = Vec::new();
    file.take(KIT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > KIT_LIMIT {
        return Err(refused());
    }
    Ok(bytes)
}

/// `mr-sitting kit-write --kit <FILE>` (K9.1).
fn load_plan(kit: &Path) -> Result<Plan, u8> {
    let p = kit.display();
    let bytes = read_kit(kit, "kit payload plan")?;
    if first_line(&bytes) == Some(PUBLIC_KIT_V1) {
        // ST-KIT-16
        return Err(err(
            X::INVALID,
            format!(
                "mr-sitting: {p} is a Refugium public kit, not a kit payload plan: kit-write writes only a kit payload plan, which Refugium Wallet no longer saves. To read a public kit, run `mr-sitting kit-view --kit FILE`"
            ),
        ));
    }
    plan_from_bytes(&p, &bytes)
}

/// One line of a public kit that is an entry (comments and empty lines are no entry).
#[derive(Debug)]
enum Entry {
    /// An `mr1`, `mk1` or `md1` record; `seat` is the `@<s>=` an `mk1` record carried.
    Record {
        kind: &'static str,
        seat: Option<u32>,
        text: String,
    },
    /// A `card digest:`, `seat key:` or `--seat-check ` line, as its exact text.
    Line { kind: LineKind, text: String },
}

#[derive(Debug, Clone, Copy)]
enum LineKind {
    CardDigest,
    SeatKey,
    SeatCheck,
}

/// ST-QV-09's reasons.
const R_UNKNOWN: &str = "not a public record (an mr1, mk1 or md1 record, a card digest, a seat key or a seat check line)";

/// `@<s>=` of a seat's key: `<s>` a decimal from 0 to 255, with no leading zero but `0` itself.
fn seat_number(s: &str) -> Option<u32> {
    if s.is_empty() || (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.parse().ok().filter(|n| *n <= 255)
}

/// A public kit's entries, or the first failing `(line, reason)` (ST-QV-09), line 1 having been
/// judged by the caller. An empty result is ST-QV-10.
fn parse_public(bytes: &[u8]) -> Result<Vec<Entry>, (usize, String)> {
    let mut entries = Vec::new();
    for (i, raw) in bytes.split(|&b| b == b'\n').enumerate() {
        let n = i + 1;
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Ok(text) = std::str::from_utf8(raw) else {
            return Err((n, R_UNKNOWN.into()));
        };
        let line = text.trim_matches(' ');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (seat, record) = match line.strip_prefix('@') {
            Some(rest) => match rest.split_once('=') {
                Some((s, rec)) if seat_number(s).is_some() && rec.starts_with("mk1") => {
                    (seat_number(s), rec)
                }
                _ => return Err((n, R_UNKNOWN.into())),
            },
            None => (None, line),
        };
        if let Some(kind) = ["mr1", "mk1", "md1"]
            .into_iter()
            .find(|k| record.starts_with(k))
        {
            let tail = &record[3..];
            if tail.is_empty() || !tail.chars().all(|c| ALPHABET.contains(c)) {
                return Err((
                    n,
                    format!(
                        "a record of an {kind} card starts {kind} and then holds only the characters {ALPHABET}"
                    ),
                ));
            }
            entries.push(Entry::Record {
                kind,
                seat,
                text: record.to_owned(),
            });
            continue;
        }
        let kind = [
            ("card digest:", LineKind::CardDigest),
            ("seat key:", LineKind::SeatKey),
            ("--seat-check ", LineKind::SeatCheck),
        ]
        .into_iter()
        .find(|(prefix, _)| line.starts_with(prefix))
        .map(|(_, k)| k);
        match kind {
            Some(kind) => entries.push(Entry::Line {
                kind,
                text: line.to_owned(),
            }),
            None => return Err((n, R_UNKNOWN.into())),
        }
    }
    Ok(entries)
}

/// What the viewer shows for one entry: its title, its exact text (the QR and `T`) and the
/// decoded text under `D`.
struct Shown {
    title: String,
    text: String,
    about: About,
}

enum About {
    /// A card's records, decoded as `describe_card` does.
    Card(Arc<[String]>),
    /// A kit line's fixed sentence.
    Fixed(&'static str),
}

/// ST-QV-04: the plan's entries, one per record.
fn shown_plan(plan: &Plan) -> Vec<Shown> {
    let mut out = Vec::new();
    for (card, range) in plan.cards.iter().enumerate() {
        let records: Arc<[String]> = plan.records[range.clone()].into();
        for index in range.clone() {
            out.push(Shown {
                title: format!(
                    "Kit {}/{}  Card {}  Part {}/{}",
                    plan.x,
                    plan.y,
                    card + 1,
                    index - range.start + 1,
                    range.len()
                ),
                text: plan.records[index].clone(),
                about: About::Card(records.clone()),
            });
        }
    }
    out
}

/// ST-QV-04, public-kit forms: consecutive records of one kind and one seat form a card (an
/// `mk1` run also ends where the chunk-set id changes), a kit line ends the card before it.
fn shown_public(entries: &[Entry]) -> Vec<Shown> {
    // Card index of each entry: `None` for a kit line.
    let mut cards: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for (i, e) in entries.iter().enumerate() {
        let Entry::Record { kind, seat, text } = e else {
            open = false;
            continue;
        };
        if open {
            let Some(Entry::Record {
                kind: k0,
                seat: s0,
                text: t0,
            }) = cards.last().and_then(|c| c.last()).map(|&j| &entries[j])
            else {
                unreachable!("an open card holds a record");
            };
            let same_set = *kind != "mk1"
                || mr_codec::plates::chunk_set_id(t0) == mr_codec::plates::chunk_set_id(text);
            if k0 == kind && s0 == seat && same_set {
                cards.last_mut().expect("open card").push(i);
                continue;
            }
        }
        cards.push(vec![i]);
        open = true;
    }
    let mut locations = vec![None; entries.len()];
    let records: Vec<Arc<[String]>> = cards
        .iter()
        .enumerate()
        .map(|(card, members)| {
            members
                .iter()
                .enumerate()
                .map(|(part, &i)| {
                    locations[i] = Some((card, part + 1));
                    match &entries[i] {
                        Entry::Record { text, .. } => text.clone(),
                        Entry::Line { .. } => unreachable!("a card holds records"),
                    }
                })
                .collect()
        })
        .collect();
    let mut out = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        match e {
            Entry::Record { seat, text, .. } => {
                let (card, part) = locations[i].expect("every record is on a card");
                let members = &records[card];
                let mut title = format!(
                    "Public kit  Card {}  Part {part}/{}",
                    card + 1,
                    members.len()
                );
                if let Some(s) = seat {
                    title.push_str(&format!("  Seat @{s}"));
                }
                out.push(Shown {
                    title,
                    text: text.clone(),
                    about: About::Card(members.clone()),
                });
            }
            Entry::Line { kind, text } => {
                let (title, about) = match kind {
                    LineKind::CardDigest => (
                        "Public kit  Card digest",
                        "Card digest line. T shows its exact text.",
                    ),
                    LineKind::SeatKey => (
                        "Public kit  Seat key",
                        "Public seat key line. T shows its exact text.",
                    ),
                    LineKind::SeatCheck => (
                        "Public kit  Seat check",
                        "Mint-issued seat check line. T shows its exact text.",
                    ),
                };
                out.push(Shown {
                    title: title.into(),
                    text: text.clone(),
                    about: About::Fixed(about),
                });
            }
        }
    }
    out
}

/// The title and text (its QR and `T`) of each entry the viewer would show, for a unit test.
#[cfg(test)]
pub(crate) fn public_shown(bytes: &[u8]) -> Vec<(String, String)> {
    let entries = parse_public(bytes).expect("a public kit");
    shown_public(&entries)
        .into_iter()
        .map(|s| (s.title, s.text))
        .collect()
}

/// kit-view's file: line 1 says which kind it is (ST-QV-07, ST-QV-08, ST-QV-09, ST-QV-10).
fn load_view(kit: &Path) -> Result<Vec<Shown>, u8> {
    let p = kit.display();
    let bytes = read_kit(kit, "kit file")?;
    match first_line(&bytes) {
        Some(l) if plan_version(l).is_some() => Ok(shown_plan(&plan_from_bytes(&p, &bytes)?)),
        Some(PUBLIC_KIT_V1) => {
            let entries = parse_public(&bytes).map_err(|(line, reason)| {
                err(
                    X::INVALID,
                    format!(
                        "mr-sitting: public kit {p} line {line}: {reason}: export the kit file again from Refugium Wallet"
                    ),
                )
            })?;
            if entries.is_empty() {
                return Err(err(
                    X::INVALID,
                    format!(
                        "mr-sitting: public kit {p} holds no record: export the kit file again from Refugium Wallet"
                    ),
                ));
            }
            Ok(shown_public(&entries))
        }
        Some(l) if l.starts_with("# Refugium public kit v") => Err(err(
            X::INVALID,
            format!(
                "mr-sitting: {p} is a Refugium public kit in a version other than v1, the only one this mr-sitting reads: install the mr-sitting released with your mr-gui, then open the file again"
            ),
        )),
        _ => Err(err(
            X::INVALID,
            format!(
                "mr-sitting: {p} is neither a public kit nor a kit payload plan (line 1 is not \"# Refugium public kit v1\" or \"refugium-kit-payload 1\"): open a public kit file. Refugium Wallet saves one: on Restore, open the saved wallet, press Get public records from this wallet, then View records, then Export kit file. `mr-sitting restore-sheet --public-out FILE` writes one too"
            ),
        )),
    }
}

pub(crate) fn describe_card(records: &[String], network: mr_codec::Network) -> String {
    if records[0].starts_with("mk1") {
        let refs: Vec<_> = records.iter().map(String::as_str).collect();
        return match mr_codec::plates::read_key(1, &refs) {
            Ok(key) => {
                let fp = key
                    .fingerprint
                    .map(|f| f.to_string())
                    .unwrap_or_else(|| "unspecified".into());
                let mut text = format!(
                    "Public key\nFingerprint: {fp}\nPath: {}\n{}",
                    key.path, key.xpub
                );
                if let mr_codec::plates::KeySource::Plate { ties } = key.source {
                    if ties.is_empty() {
                        text.push_str("\nNames no wallet");
                    }
                    for tie in ties {
                        text.push_str(&format!(
                            "\nNames wallet: {}",
                            mr_codec::ties::tie_hex(&tie)
                        ));
                    }
                }
                text
            }
            Err(e) => format!(
                "Cannot decode key. Any command options below apply to mr, outside kit-view.\n{e}"
            ),
        };
    }
    if records[0].starts_with("md1") {
        if let Some(Some(sentence)) = card_fault(records) {
            return sentence;
        }
    }
    if !records[0].starts_with("mr1") {
        return "Descriptor card. T shows the exact backup record.".into();
    }
    let mut report = mr_cli::common::Report::default();
    match mr_cli::decode::run(records, &[], network, &mut report) {
        Ok(_) => format!(
            "Wallet card ({network})\n{}",
            report
                .out
                .into_iter()
                .chain(report.warnings)
                .chain(report.notes)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        Err(e) => format!(
            "Cannot decode wallet for {network}. Any command options below apply to mr, outside kit-view.\n{}",
            e.message
        ),
    }
}

/// The network to decode the kit's wallet card for: `given`, or the one the kit's key plates name
/// (a mainnet key names mainnet; a test key only a test network). `Err`: the exit code and why it
/// is not known, or `given` is not the plates'. `None`: no wallet card, so none is needed.
fn view_network(
    kit: &Path,
    items: &[Shown],
    given: Option<mr_codec::Network>,
) -> Result<Option<mr_codec::Network>, (u8, String)> {
    use mr_codec::Network;
    let kit = kit.display();
    let cards = || {
        items.iter().filter_map(|i| match &i.about {
            About::Card(records) => Some(records),
            About::Fixed(_) => None,
        })
    };
    let keys: Vec<bool> = cards()
        .filter(|r| r[0].starts_with("mk1"))
        .filter_map(|r| {
            let refs: Vec<&str> = r.iter().map(String::as_str).collect();
            mr_codec::plates::read_key(1, &refs).ok()
        })
        .map(|key| key.xpub.network.is_mainnet())
        .collect();
    let (main, test) = (keys.contains(&true), keys.contains(&false));
    if main && test {
        return Err((
            X::INVALID,
            format!(
                "{kit} holds key plates of mainnet and of a test network, so they are not of one wallet: export the kit file again from Refugium Wallet"
            ),
        ));
    }
    match given {
        Some(n) if main && n != Network::Main => Err((
            X::REFUSED,
            format!(
                "--network {n} does not fit the key plates in {kit}, which are for mainnet: give --network main, or leave --network out"
            ),
        )),
        Some(Network::Main) if test => Err((
            X::REFUSED,
            format!(
                "--network main does not fit the key plates in {kit}, which are for a test network: give signet, testnet or regtest, the network this wallet was made for"
            ),
        )),
        Some(n) => Ok(Some(n)),
        None if !cards().any(|r| r[0].starts_with("mr1")) => Ok(None),
        None if main => Ok(Some(Network::Main)),
        None if test => Err((
            X::INVALID,
            format!(
                "the key plates in {kit} are for a test network, but do not say which one: add --network signet, --network testnet or --network regtest, the network this wallet was made for"
            ),
        )),
        None => Err((
            X::INVALID,
            format!(
                "no key plate in {kit} says which network its wallet card is for: add --network main, --network signet, --network testnet or --network regtest, the network this wallet was made for"
            ),
        )),
    }
}

/// Read-only paper backup viewer for a public kit exported by the wallet, or a kit payload plan.
pub fn kit_view(kit: &Path, network: Option<mr_codec::Network>) -> u8 {
    use crate::tui::backup::Exit;
    use std::io::IsTerminal;
    let items = match load_view(kit) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let network = match on_codec_stack(|| view_network(kit, &items, network)) {
        // A kit with no wallet card shows nothing that depends on it.
        Some(Ok(n)) => n.unwrap_or(mr_codec::Network::Main),
        Some(Err((code, why))) => return err(code, format!("mr-sitting: kit-view: {why}")),
        None => {
            return err(
                X::IO,
                "mr-sitting: kit-view: there is no memory to read the key plates".into(),
            );
        }
    };
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return err(
            X::IO,
            "mr-sitting: kit-view needs an interactive terminal".into(),
        );
    }
    crate::wipe::install_signals();
    let mut tui = crate::tui::Tui::start(false);
    let mut index = 0;
    loop {
        let item = &items[index];
        let description = match &item.about {
            About::Fixed(s) => (*s).to_owned(),
            About::Card(records) => std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .stack_size(mr_codec::par::STACK_BYTES)
                    .spawn_scoped(scope, || describe_card(records, network))
                    .ok()
                    .and_then(|worker| worker.join().ok())
            })
            .unwrap_or_else(|| "Could not decode card.".into()),
        };
        match tui.public_backup(&item.title, &item.text, &description) {
            Exit::Previous => index = index.saturating_sub(1),
            Exit::Next => index = (index + 1).min(items.len() - 1),
            Exit::Close | Exit::Stop | Exit::Eof => return kit_stop_status(),
        }
    }
}

/// The version rule's sentence (`SPEC_versioning_v0_1.md` T1 to T5) for a plan's card that this
/// release does not read, or `None`. Any other fault of a card is not judged here.
/// The strings are put together from any choice of the ones given (R49).
pub(crate) fn unread_card(card: &[String]) -> Option<String> {
    let card: Vec<&str> = card.iter().map(String::as_str).collect();
    on_codec_stack(|| refusal(crate::sheet::unread_cards(&card)))
        .unwrap_or_else(|| Some("there is no memory to read it".to_owned()))
}

// Even a choice made entirely of otherwise usable strings can require a newer reader.
pub(crate) fn refusal((_, refused): (Vec<Option<String>>, Option<String>)) -> Option<String> {
    refused
}

/// Runs `read` on a thread with the stack mr's calls need; `None` if it could not run.
pub(crate) fn on_codec_stack<T: Send>(read: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(mr_codec::par::STACK_BYTES)
            .spawn_scoped(scope, read)
            .ok()?
            .join()
            .ok()
    })
}

/// `None` for a card that reads; for one that does not, the version rule's sentence, or `None`
/// inside for any other fault. Call it on the codec's stack ([`on_codec_stack`]).
pub(crate) fn card_fault(card: &[String]) -> Option<Option<String>> {
    let card: Vec<&str> = card.iter().map(String::as_str).collect();
    let refused = if card[0].starts_with("mk1") {
        mr_codec::plates::read_key(1, &card).err()
    } else if card[0].starts_with("md1") {
        mr_codec::upgrade::read_md1(&card).err()
    } else {
        // A version fault of an mr1 card shows on every network.
        mr_codec::chunked::decode_strings(&card, mr_codec::Network::Main).err()
    };
    let refused = match refused? {
        mr_codec::Error::InString { error, .. } => *error,
        e => e,
    };
    // The sentence alone: the words before it are other commands' own.
    Some(mr_codec::error::version_text(&refused).map(|text| {
        let sentence = [
            "not an md1 card `upgrade` can read: ",
            "key 1: not a valid mk1 plate: ",
            "key 1: ",
        ]
        .iter()
        .find_map(|own| text.strip_prefix(own));
        sentence.unwrap_or(&text).to_owned()
    }))
}

pub fn kit_write(kit: &Path) -> u8 {
    catch_signals();
    let plan = match load_plan(kit) {
        Ok(p) => p,
        Err(code) => return code,
    };
    // SPEC_versioning R37, R49: a card this release does not read is not written.
    for (k, range) in plan.cards.iter().enumerate() {
        if let Some(sentence) = unread_card(&plan.records[range.clone()]) {
            return err(
                X::INVALID,
                format!(
                    "mr-sitting: kit payload plan {}: nothing was written: card {}: {sentence}",
                    kit.display(),
                    k + 1
                ),
            );
        }
    }
    let refs: Vec<&str> = plan.records.iter().map(String::as_str).collect();
    let packed = match sealed::pack_public(&refs) {
        Ok(b) => b,
        Err(e) => return pack_failed(&format!("the packer refused them: {e:?}")),
    };
    match sealed::open_public(&packed) {
        Err(e) => return pack_failed(&format!("the packer refused them: {e:?}")),
        Ok(back) => {
            if back.len() != plan.records.len() {
                return pack_failed(&format!(
                    "{} records, not {}",
                    back.len(),
                    plan.records.len()
                ));
            }
            if let Some(i) = back.iter().zip(&plan.records).position(|(a, b)| a != b) {
                return pack_failed(&format!("record {i} differs"));
            }
            let backs: Vec<&str> = back.iter().map(String::as_str).collect();
            if sealed::format_hash(&sealed::public_data_hash(&backs, false)) != plan.digest {
                return pack_failed("the digest of the records read back differs");
            }
        }
    }
    let (rt, runner) = match ready() {
        Ok(v) => v,
        Err(code) => return code,
    };
    if let Some(code) = stopped("written") {
        return code;
    }
    let mut image = packed;
    image.resize(picotool::REGION_LEN, 0xff);
    let file = match DeviceFile::create(&rt, &image) {
        Ok(f) => f,
        Err(m) => return err(X::IO, m),
    };
    match runner.load(&file.arg(), picotool::KIT) {
        Ok(o) if o.ok() => {
            let _ = writeln!(
                std::io::stderr(),
                "kit payload {} of {} ({} records, Payload Digest {}) is written to the SeedHammer and read back the same. Unplug it, connect it to its power supply, and compare the Payload Digest it shows with this one, all 8 groups, before you engrave",
                plan.x,
                plan.y,
                plan.records.len(),
                plan.digest
            );
            0
        }
        Ok(o) => failed("written", &o.exit_and_last()),
        Err(e) => failed("written", &e.to_string()),
    }
}

/// The packer's own self-check failed: a bug (errata E105, 101).
fn pack_failed(why: &str) -> u8 {
    err(
        X::INTERNAL,
        format!(
            "mr-sitting: the packed kit payload did not read back as the plan's records ({why}): nothing was written"
        ),
    )
}

/// `mr-sitting kit-wipe` (K9.2).
pub fn kit_wipe() -> u8 {
    catch_signals();
    let (rt, runner) = match ready() {
        Ok(v) => v,
        Err(code) => return code,
    };
    if let Some(code) = stopped("written") {
        return code;
    }
    let mut image = vec![0u8; picotool::REGION_LEN];
    if getrandom::fill(&mut image).is_err() {
        return err(
            X::IO,
            "mr-sitting: the random bytes for the wipe could not be drawn".to_owned(),
        );
    }
    let file = match DeviceFile::create(&rt, &image) {
        Ok(f) => f,
        Err(m) => return err(X::IO, m),
    };
    match runner.load(&file.arg(), picotool::KIT) {
        Ok(o) if o.ok() => {
            let _ = writeln!(
                std::io::stderr(),
                "the SeedHammer's kit payload region is overwritten with random bytes and read back the same: the kit payload is gone from it. This does not touch the sealed payload region: if a sitting stopped or ended with its payload on this SeedHammer, run mr-sitting erase-sealed too"
            );
            0
        }
        Ok(o) => failed("written", &o.exit_and_last()),
        Err(e) => failed("written", &e.to_string()),
    }
}

/// `mr-sitting erase-sealed` (K9.3).
pub fn erase_sealed() -> u8 {
    catch_signals();
    let (rt, runner) = match ready() {
        Ok(v) => v,
        Err(code) => return code,
    };
    if let Some(code) = stopped("erased") {
        return code;
    }
    let file = match DeviceFile::create(&rt, &[]) {
        Ok(f) => f,
        Err(m) => return err(X::IO, m),
    };
    match picotool::erase_and_check(&runner, Path::new(&file.arg())) {
        Erase::Picotool(why) => failed("erased", &why),
        Erase::Read(detail) => {
            let _ = writeln!(
                std::io::stderr(),
                "mr-sitting: the SeedHammer's sealed payload region could not be read back: {detail}"
            );
            X::IO
        }
        Erase::NotBlank(b) => {
            let _ = writeln!(
                std::io::stderr(),
                "mr-sitting: the SeedHammer's sealed payload region did not read back blank ({b} of 65536 bytes are not erased): run this command again"
            );
            X::IO
        }
        Erase::Blank => {
            let _ = writeln!(
                std::io::stderr(),
                "the SeedHammer's sealed payload region is erased and reads back blank"
            );
            0
        }
    }
}

/// kit-view's status: 128 + signal number after a signal stop (ST-QV-05),
/// else 0 (Esc, Ctrl-C, Ctrl-Q and the end of input).
fn kit_stop_status() -> u8 {
    if crate::wipe::stop_requested() {
        crate::wipe::stop_code()
    } else {
        0
    }
}

#[test]
fn kit_view_signal_status() {
    for sig in [libc::SIGTERM, libc::SIGQUIT, libc::SIGUSR1] {
        crate::wipe::signal_for_test(sig);
        let code = kit_stop_status();
        crate::wipe::clear_stop_for_test();
        assert_eq!(i32::from(code), 128 + sig);
    }
}

#[cfg(test)]
mod public_kit_tests {
    use super::*;

    const MK_A: &str = "mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql";
    const MK_B: &str = "mk1ppftf6pqpjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7sunj7vf7rlrrece3ewtw3r0";

    fn titles(kit: &str) -> Vec<String> {
        public_shown(kit.as_bytes())
            .into_iter()
            .map(|(t, _)| t)
            .collect()
    }

    /// CRLF, surrounding spaces, `@0=`, comments with any UTF-8, and the split of an `mk1` run
    /// where the chunk-set id changes.
    #[test]
    fn kit_view_reports_unread_descriptor_versions() {
        let mut count = 0;
        for row in include_str!("../../../testdata/version-rule.tsv").lines() {
            let fields: Vec<_> = row.split('\t').collect();
            if let [_, "md1", "version", strings, sentence, ..] = fields[..] {
                let records = strings.split(',').map(str::to_owned).collect::<Vec<_>>();
                let text =
                    on_codec_stack(|| describe_card(&records, mr_codec::Network::Signet)).unwrap();
                assert!(text.contains(sentence), "{text}");
                count += 1;
            }
        }
        assert!(count > 0);
    }

    /// A key plate shows each wallet it names, or that it names none.
    #[test]
    fn kit_view_shows_what_a_key_plate_names() {
        let (m, _) = crate::creator_verify::tests::fixture();
        let shown = |ties: Vec<[u8; 4]>| {
            let plate =
                crate::native_restore::tests::plates_naming(&m, |_, _| ties.clone()).remove(0);
            let (_, strings) = plate.split_once('=').unwrap();
            let records: Vec<String> = strings.split(' ').map(str::to_owned).collect();
            on_codec_stack(|| describe_card(&records, mr_codec::Network::Signet)).unwrap()
        };
        let one = shown(vec![[0x7c, 0xb2, 0x7e, 0xbf]]);
        assert!(one.contains("\nNames wallet: 7cb27ebf"), "{one}");
        assert!(!one.contains("Names no wallet"), "{one}");
        let two = shown(vec![[1, 2, 3, 4], [5, 6, 7, 8]]);
        assert!(
            two.contains("\nNames wallet: 01020304\nNames wallet: 05060708"),
            "{two}"
        );
        let none = shown(Vec::new());
        assert!(none.contains("\nNames no wallet"), "{none}");
        assert!(!none.contains("Names wallet"), "{none}");
        for t in [&one, &two, &none] {
            assert!(!t.contains("Policy ID prefix"), "{t}");
        }
    }

    #[test]
    fn ms_kit_view_public_kit_reader_edges() {
        let kit = format!(
            "# Refugium public kit v1\r\n# Zo\u{eb} \u{b7} kit\r\n  card digest: 84dba54d7cff73f6  \r\n\r\n@0={MK_A}\r\n@0={MK_B}\r\n{MK_B}\n"
        );
        assert_eq!(
            titles(&kit),
            [
                "Public kit  Card digest",
                "Public kit  Card 1  Part 1/1  Seat @0",
                "Public kit  Card 2  Part 1/1  Seat @0",
                "Public kit  Card 3  Part 1/1",
            ]
        );
        // The same chunk set, one seat: one card.
        assert_eq!(
            titles(&format!("# Refugium public kit v1\n{MK_A}\n{MK_A}\n")),
            [
                "Public kit  Card 1  Part 1/2",
                "Public kit  Card 1  Part 2/2"
            ]
        );
        // A kit line ends the card before it.
        assert_eq!(
            titles(&format!(
                "# Refugium public kit v1\n{MK_A}\nseat key: x\n{MK_A}\n"
            )),
            [
                "Public kit  Card 1  Part 1/1",
                "Public kit  Seat key",
                "Public kit  Card 2  Part 1/1"
            ]
        );
    }

    /// The seat number's grammar and the line numbers of a refusal (non-UTF-8 included).
    #[test]
    fn ms_kit_view_public_kit_reader_refusals() {
        let bad = |kit: &[u8]| parse_public(kit).expect_err("refused");
        assert_eq!(bad(format!("# x\n@01={MK_A}\n").as_bytes()).0, 2);
        assert_eq!(bad(format!("# x\n@256={MK_A}\n").as_bytes()).0, 2);
        assert_eq!(bad(b"# x\n@1=mr1qpzry\n").0, 2);
        assert_eq!(bad(b"# x\n# \xff\n").0, 2);
        assert_eq!(bad(b"# x\n\n\nmr1\n").0, 4);
        assert!(
            bad(b"# x\nmk1qpzr!\n")
                .1
                .starts_with("a record of an mk1 card starts mk1")
        );
        assert_eq!(parse_public(b"").expect("empty").len(), 0);
    }
}

#[test]
fn kit_record_storage_is_shared_per_card() {
    fn check(items: Vec<Shown>) {
        assert_eq!(items.len(), 2);
        let (About::Card(a), About::Card(b)) = (&items[0].about, &items[1].about) else {
            panic!()
        };
        assert_eq!(a.len(), 2);
        assert!(std::ptr::eq(a.as_ptr(), b.as_ptr()));
    }
    let entries = parse_public(b"mr1a\nmr1p\n").unwrap();
    check(shown_public(&entries));
    check(shown_plan(&Plan {
        x: 1,
        y: 1,
        digest: String::new(),
        records: vec!["mr1a".into(), "mr1p".into()],
        cards: std::iter::once(0..2).collect(),
    }));
}

#[test]
fn kit_read_limit_applies_before_parsing() {
    let dir = std::env::temp_dir().join(format!("kit-limit-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("kit");
    let data = vec![b' '; 262145];
    std::fs::write(&path, &data).unwrap();
    let view = load_view(&path).err();
    let plan = load_plan(&path).err();
    std::fs::write(&path, &data[..262144]).unwrap();
    assert_eq!(read_kit(&path, "kit").unwrap().len(), 262144);
    assert_eq!(read_kit(&dir, "kit").err(), Some(X::REFUSED));
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    assert_eq!(view, Some(X::REFUSED));
    assert_eq!(plan, Some(X::REFUSED));
}
