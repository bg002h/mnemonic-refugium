use crate::app::common::{Failure, Report, template_failure};
use crate::app::io::{Io, MintedCard};
use crate::app::keys::Keys;
use crate::app::request::CreateRequest;
use bitcoin::bip32::Fingerprint;
use md_codec::Descriptor;
use mr_codec::card::{self, Card};
use mr_codec::eval::{EpochAxis, Evaluator, Row, Tip};
use mr_codec::guard::{self, Ctx, Verb};
use mr_codec::header::{Header, SeatMap, SeatRound, letter_char};
use mr_codec::hot::{self, SeatKey};
use mr_codec::hotrecord::KnownSeat;
use mr_codec::kits::KitCard;
use mr_codec::paths::{LockKind, Quorum};
use mr_codec::plates::{self, KeyInput, SeatVerb};
use mr_codec::rows::Preset;
use mr_codec::seating::{self, CreateSeat, LetterInputs};
use mr_codec::template::{self, Keys as TemplateKeys, Template};
use mr_codec::tip::{self, TipMode, fmt_int};
use mr_codec::tree::{AbsKind, MAX_ABSOLUTE_LOCKTIME};
use mr_codec::walk::{Walk, unit_walk};
use mr_codec::{Network, chunked, describe, header};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(crate) mod chainrun;

pub(crate) mod hotrun;

mod kitrun;

mod platelead;

pub(crate) mod policy;

mod rootrun;

pub(crate) mod seedrun;

pub(crate) mod shapes;

pub(crate) mod sibling;

pub mod uprun;

impl CreateRequest {
    fn consents(&self) -> policy::Consents {
        policy::Consents {
            accept_deadline: self.accept_deadline,
            small_delta: self.small_delta,
            lockup_slot: self.lockup_slot,
            lockup_no_window: self.lockup_no_window,
            reorder_slot: self.reorder_slot,
            far_slot: self.far_slot,
            open_slot: self.open_slot,
            accept_set_end: self.accept_set_end,
            accept_anchor: self.accept_anchor,
            accept_late_unlock: self.accept_late_unlock,
        }
    }
}

/// The shape and field flags a carry-over successor refuses (spec §5d *The
/// shapes a room successor takes*), each as its refusal prints it (`None`
/// for a positional template), in command-line order.
pub const CARRY_OVER_FLAGS: [(&str, Option<&str>); 12] = [
    ("shapes", Some("--shapes")),
    ("template", None),
    ("template_preset", Some("--scheme")),
    ("slots", Some("--slots")),
    ("preset", Some("--preset")),
    ("epochs", Some("--epochs")),
    ("delta_blocks", Some("--delta-blocks")),
    ("delta_seconds", Some("--delta-seconds")),
    ("anchor_height", Some("--anchor-height")),
    ("anchor_time", Some("--anchor-time")),
    ("own_wallet", Some("--own-wallet")),
    ("horizon", Some("--horizon")),
];

/// The six template presets (spec §7 `create`, "Template presets"): name,
/// template, description.
pub const TEMPLATE_PRESETS: [(&str, &str, &str); 6] = [
    (
        "owner-heir",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "the owner spends any time, the heir after the epoch deadline",
    ),
    (
        "owner-heir-tr",
        "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
        "the owner spends any time, the heir after the epoch deadline",
    ),
    (
        "2of3-heir",
        "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))",
        "2-of-3, or the heir after the deadline",
    ),
    (
        "2of3-heir-tr",
        "tr(UNSPENDABLE(liana),{thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pk(@3),after(1260000))})",
        "2-of-3, or the heir after the deadline",
    ),
    (
        "3of5-2heirs",
        "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after(1260000)))))",
        "3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline",
    ),
    (
        "3of5-2heirs-tr",
        "tr(UNSPENDABLE(liana),{thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),{and_v(v:pk(@5),older(65535)),and_v(v:pk(@6),after(1260000))}})",
        "3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline",
    ),
];

/// The typed ↔ stored numbering of a run (spec §4).
#[derive(Debug, Clone)]
pub struct Numbering {
    /// Typed `@j` → stored `@i`.
    pub typed_to_stored: BTreeMap<u32, u8>,
    /// Stored `@i` → typed `@j`.
    pub stored_to_typed: BTreeMap<u8, u32>,
}

impl Numbering {
    fn new(typed_to_stored: BTreeMap<u32, u8>) -> Numbering {
        let stored_to_typed = typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
        Numbering {
            typed_to_stored,
            stored_to_typed,
        }
    }

    /// Whether every seat keeps its typed number.
    pub fn is_identity(&self) -> bool {
        self.typed_to_stored
            .iter()
            .all(|(j, i)| *j == u32::from(*i))
    }

    /// Stored seat `i` as the prints name it: `@i`, with `(typed @j)` beside
    /// it when its typed number differs (spec §4, r52 M-4; errata E47).
    pub fn seat(&self, i: u8) -> String {
        match self.stored_to_typed.get(&i) {
            Some(j) if *j != u32::from(i) => format!("@{i} (typed @{j})"),
            _ => format!("@{i}"),
        }
    }

    /// A line of library text with the typed `@j` beside every stored seat
    /// it names, `@i` or `seat i` (the library's texts carry the stored
    /// numbering only): "@0 (typed @1)", "seat 0 (typed @1)". Left as they
    /// are (errata E47; review M13a I-1):
    /// - a seat already followed by "(typed";
    /// - a seat after "typed " or "stored ", which names its numbering;
    /// - anything between backticks: a flag value or command the user
    ///   types, in the typed numbering (`--accept-typed-letter @1`);
    /// - a binding `@j=`, a value the user types (journeys r6 R6-6);
    /// - another card's seat, in that card's numbering: "set X's seat @j"
    ///   ("this card's seat @i" is this card's and is mapped) and §5c's
    ///   "which set X uses for seat @j".
    ///
    /// A mapped seat already followed by its own parenthesis takes the
    /// typed number into it: "@0 (typed @1, letter B)", never "@0 (typed
    /// @1) (letter B)" (review r1-N-2). So a line mapped twice is the line
    /// mapped once.
    pub fn line(&self, text: &str) -> String {
        if self.is_identity() {
            return text.to_owned();
        }
        let b = text.as_bytes();
        let mut out = String::with_capacity(text.len() + 16);
        let mut code = false;
        let mut k = 0;
        while k < b.len() {
            if b[k] == b'`' {
                code = !code;
                out.push('`');
                k += 1;
                continue;
            }
            let (start, other) = if code {
                (None, false)
            } else if b[k] == b'@' {
                let before = &text[..k];
                (
                    Some(k + 1),
                    (before.ends_with("'s seat ") && !before.ends_with("this card's seat "))
                        || before.ends_with(" uses for seat "),
                )
            } else if text[k..].starts_with("seat ")
                && (k == 0 || !b[k - 1].is_ascii_alphanumeric())
            {
                let before = &text[..k];
                (
                    Some(k + 5),
                    before.ends_with("'s ") && !before.ends_with("this card's "),
                )
            } else {
                (None, false)
            };
            if let Some(d0) = start {
                let mut e = d0;
                while e < b.len() && b[e].is_ascii_digit() {
                    e += 1;
                }
                if e > d0 {
                    let before = &text[..k];
                    let named = before.ends_with("typed ") || before.ends_with("stored ");
                    // A binding `@j=` is a value the user types, in the
                    // typed numbering (a seat-key line's record, spec §7,
                    // journeys r6 R6-6).
                    let keep = other
                        || named
                        || text[e..].starts_with(" (typed")
                        || (b[k] == b'@' && text[e..].starts_with('='));
                    out.push_str(&text[k..e]);
                    k = e;
                    if !keep {
                        if let Some(j) = text[d0..e].parse::<u8>().ok().and_then(|i| {
                            self.stored_to_typed.get(&i).filter(|j| **j != u32::from(i))
                        }) {
                            // A seat already followed by a parenthesis
                            // shares it: "@0 (typed @1, letter B)", never
                            // "@0 (typed @1) (letter B)" (review r1-N-2).
                            if text[e..].starts_with(" (") {
                                out.push_str(&format!(" (typed @{j}, "));
                                k = e + 2;
                            } else {
                                out.push_str(&format!(" (typed @{j})"));
                            }
                        }
                    }
                    continue;
                }
            }
            let c = text[k..].chars().next().unwrap_or(' ');
            out.push(c);
            k += c.len_utf8();
        }
        out
    }

    /// The typed `@j` a flag names (`@j` or `j`), as its stored seat; a
    /// refusal names the value by `what` (its flag and position), never
    /// its text (errata E47).
    fn stored(&self, flag: &str, what: &str, text: &str) -> Result<u8, Failure> {
        let j = typed_j(text)
            .ok_or_else(|| Failure::invalid(format!("{what}: expected @j, a placeholder")))?;
        self.typed_to_stored.get(&j).copied().ok_or_else(|| {
            Failure::invalid(format!(
                "`{flag} @{j}`: the template has no placeholder `@{j}`"
            ))
        })
    }
}

/// What is wrong with a `--role` value the library refused, said without
/// its text (errata E47): the name, checked by `label_secret` before, is
/// the one part quoted.
pub fn role_why(s: &str) -> String {
    let Some((name, rest)) = s.split_once('=') else {
        return "no `=` after the name".into();
    };
    if name.is_empty() {
        return "the name is empty".into();
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_whitespace() || matches!(c, ',' | ':' | '#' | '='))
    {
        return if c.is_whitespace() {
            "the name holds a space".into()
        } else {
            format!("the name holds `{c}`")
        };
    }
    if let Some(why) = crate::kits::unprintable_name(name) {
        return why.into();
    }
    let (role, letters) = match rest.split_once(':') {
        Some((r, l)) => (r, Some(l)),
        None => (rest, None),
    };
    if !matches!(
        role,
        "creator" | "heir" | "cosigner" | "co-signer" | "executor" | "helper"
    ) {
        return "unknown role (creator, heir, cosigner, executor or helper)".into();
    }
    if role == "helper" && letters == Some("") {
        return format!(
            "a trailing `:` with no letters (a helper lists none: write `{name}=helper`)"
        );
    }
    if role == "executor" && letters == Some("") {
        return format!(
            "a trailing `:` with no letters (an executor without letters lists none: write `{name}=executor`)"
        );
    }
    let mut seen: Vec<String> = Vec::new();
    for (k, item) in letters.unwrap_or("").split(',').enumerate() {
        let k = k + 1;
        let key = if item == "hot" {
            item.to_owned()
        } else {
            let (l, fp) = match item.split_once('#') {
                Some((l, f)) => (l, Some(f)),
                None => (item, None),
            };
            let mut cs = l.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {}
                _ => {
                    return format!(
                        "item {k} of the letters is not a letter A … P, `LETTER#FINGERPRINT` or `hot`"
                    );
                }
            }
            if let Some(f) = fp {
                if f.len() != 8 || !f.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return format!("item {k} of the letters: the fingerprint is not 8 hex digits");
                }
            }
            format!(
                "{}#{}",
                l.to_ascii_uppercase(),
                fp.unwrap_or("").to_ascii_lowercase()
            )
        };
        if seen.contains(&key) {
            return format!("item {k} of the letters is listed twice");
        }
        seen.push(key);
    }
    "not a role".into()
}

/// A typed placeholder `@j` or `j`: its number.
fn typed_j(text: &str) -> Option<u32> {
    let t = text.trim();
    t.strip_prefix('@').unwrap_or(t).parse().ok()
}

/// `--round <r>` or `--round @j=<r>` (repeatable), by stored seat.
fn rounds(a: &CreateRequest, nb: &Numbering) -> Result<BTreeMap<u8, u32>, Failure> {
    let mut all: Option<u32> = None;
    let mut per: BTreeMap<u8, u32> = BTreeMap::new();
    for (k, v) in a.round.iter().enumerate() {
        let what = crate::app::common::nth("--round", k + 1);
        let bad = || Failure::invalid(format!("{what}: expected R or @j=R"));
        let t = v.trim();
        if let Some(rest) = t.strip_prefix('@') {
            let (j, r) = rest.split_once('=').ok_or_else(bad)?;
            let i = nb.stored("--round", &what, j)?;
            let r: u32 = r.trim().parse().map_err(|_| bad())?;
            if per.insert(i, r).is_some() {
                return Err(Failure::usage(format!(
                    "`--round @{}=` is given twice: give each seat's round once",
                    nb.stored_to_typed[&i]
                )));
            }
        } else {
            let r: u32 = t.parse().map_err(|_| bad())?;
            if all.replace(r).is_some() {
                return Err(Failure::usage(
                    "`--round R` is given twice: give every seat's round once, or each seat's with `--round @j=R`",
                ));
            }
        }
    }
    if all.is_some() && !per.is_empty() {
        return Err(Failure::usage(
            "`--round R` sets every seat's round: give it alone, or each seat's with `--round @j=R`",
        ));
    }
    let n = nb.stored_to_typed.len() as u8;
    Ok((0..n)
        .map(|i| (i, per.get(&i).copied().or(all).unwrap_or(0)))
        .collect())
}

/// The placeholder letter of the hot seat's `hot` item in a parsed
/// `--seat-map`: the letter the hot search takes replaces it.
const HOT_LETTER: u8 = 16;

/// `--seat-map A,C,F`: one letter per stored seat; `hot` (in any case) only
/// at the hot seat's position, with or without `--root` (spec §5c *Root
/// mode*, "The hot-seat token is `hot`"), read as [`HOT_LETTER`].
fn seat_map(text: &str, n: usize, hot_seat: Option<u8>) -> Result<Vec<u8>, Failure> {
    let letters: Vec<&str> = text
        .split(',')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut out = Vec::with_capacity(letters.len());
    for (k, l) in letters.iter().enumerate() {
        if l.eq_ignore_ascii_case("hot") {
            if hot_seat.map(usize::from) != Some(k) {
                return Err(Failure::invalid(format!(
                    "`--seat-map`: item {} is `hot`, but that seat is not this run's hot seat",
                    k + 1
                )));
            }
            out.push(HOT_LETTER);
            continue;
        }
        let mut cs = l.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
                out.push(c.to_ascii_uppercase() as u8 - b'A');
            }
            _ => {
                return Err(Failure::invalid(format!(
                    "`--seat-map`: item {} is not a letter A … P",
                    k + 1
                )));
            }
        }
    }
    if out.len() != n {
        let map: Vec<String> = out
            .iter()
            .map(|l| {
                if *l == HOT_LETTER {
                    "hot".to_owned()
                } else {
                    letter_char(*l).to_string()
                }
            })
            .collect();
        return Err(Failure::invalid(format!(
            "`--seat-map {}`: {} letters for {n} seats; give one letter per stored seat",
            map.join(","),
            out.len()
        )));
    }
    Ok(out)
}

/// A seat as typed and as stored: `typed @1 (stored @0)`, or `@1` alone when
/// the two are the same (errata E53 nit; journey J2 N8).
fn typed_stored(typed: u32, stored: u8) -> String {
    if typed == u32::from(stored) {
        format!("@{typed}")
    } else {
        format!("typed @{typed} (stored @{stored})")
    }
}

/// `text` with each line that begins `slot S` naming the `--slots` file line
/// of slot S before it: `` `--slots` line 3 (slot 1) …``. `lines` holds the
/// file line of slots 1, 2, …; a text of a preset table has none.
fn slots_lines(text: &str, lines: &[usize]) -> String {
    let one = |l: &str| -> Option<String> {
        let rest = l.strip_prefix("slot ")?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let slot: usize = digits.parse().ok()?;
        let file_line = lines.get(slot.checked_sub(1)?)?;
        Some(format!(
            "`--slots` line {file_line} (slot {slot}){}",
            &rest[digits.len()..]
        ))
    };
    text.split('\n')
        .map(|l| one(l).unwrap_or_else(|| l.to_owned()))
        .collect::<Vec<String>>()
        .join("\n")
}

/// A `--shapes` block's slot table ([`table_rows`]), its rows as the card
/// stores them: a rows file is written in the units of the text as typed, so
/// its rows are turned with the block's leaves (`turn`).
fn slots_of(
    slots: &shapes::Slots,
    walk: &Walk,
    turn: Option<&shapes::Turn>,
    verb: &str,
) -> Result<(Vec<Row>, String, Vec<usize>), Failure> {
    match slots {
        shapes::Slots::File(f) => {
            let text = f
                .read()
                .map_err(|e| Failure::io(format!("`--slots`: cannot read the file: {e}")))?;
            let (rows, source, lines) = rows_of_text(text, walk, false)?;
            let rows = match turn {
                Some(t) => t.stored_rows(rows)?,
                None => rows,
            };
            Ok((rows, source, lines))
        }
        shapes::Slots::Preset(n) => table_rows_of(None, Some(n), walk, verb),
        // A carried shape's rows (a carry-over successor): no file and no
        // flag names them (plan review r1 STOP 1).
        shapes::Slots::Rows(r) => {
            Ok((r.clone(), "the carried shape's rows".to_owned(), Vec::new()))
        }
    }
}

/// The rows of the slot table: a rows file, or a preset's.
fn table_rows(
    a: &CreateRequest,
    walk: &Walk,
    verb: &str,
) -> Result<(Vec<Row>, String, Vec<usize>), Failure> {
    table_rows_of(a.slots.as_ref(), a.preset.as_ref(), walk, verb)
}

/// Located syntax/width failure shared by file-backed create and public snapshots.
pub(crate) struct RowsTextError {
    pub(crate) line: usize,
    pub(crate) message: String,
}

/// Parse resolved public rows using the actual create grammar and source lines.
pub(crate) fn parse_rows_text(
    text: &str,
    units: Option<usize>,
) -> Result<(Vec<Row>, Vec<usize>), RowsTextError> {
    let rows = text
        .replace("\r\n", "\n")
        .split('\n')
        .enumerate()
        .map(|(n, l)| (n + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| {
            l.parse::<Row>().map(|r| (n, r)).map_err(|_| {
                let k = l
                    .split_whitespace()
                    .position(|op| op.parse::<mr_codec::eval::Op>().is_err())
                    .map_or(1, |k| k + 1);
                RowsTextError { line: n, message: format!(
                    "`--slots` line {n}: operation {k} is not a row operation (keep, off, open, scale:N, set-wait:N, add-wait:N, shift:N, to-wait:N, to-deadline:N, add-deadline-height:N, add-deadline-time:N)"
                ) }
            })
        })
        .collect::<Result<Vec<(usize, Row)>, RowsTextError>>()?;
    // A row of the wrong width is named by its line, with its slot
    // (errata E52 R2-10; a line number is no value, E47).
    for (k, (line, row)) in rows.iter().enumerate() {
        if let Some(units) = units.filter(|units| row.0.len() != *units) {
            let (got, plural) = (row.0.len(), |n: usize| if n == 1 { "" } else { "s" });
            return Err(RowsTextError {
                line: *line,
                message: format!(
                    "`--slots` line {line} (slot {}): the row has {got} operation{} for {units} unit{} (`mr units` lists them)",
                    k + 1,
                    plural(got),
                    plural(units)
                ),
            });
        }
    }
    let lines: Vec<usize> = rows.iter().map(|(n, _)| *n).collect();
    let rows = rows.into_iter().map(|(_, r)| r).collect();
    Ok((rows, lines))
}

/// [`table_rows`] from a rows file or a preset name.
fn table_rows_of(
    slots: Option<&PathBuf>,
    preset: Option<&String>,
    walk: &Walk,
    verb: &str,
) -> Result<(Vec<Row>, String, Vec<usize>), Failure> {
    match (slots, preset) {
        (Some(p), None) => {
            // The file is named by its flag, a line by its number and an
            // operation by its place: a path or a line is no public value
            // (errata E47; review M13a r5).
            let cannot = |e: &dyn std::fmt::Display| {
                Failure::io(format!("`--slots`: cannot read the file: {e}"))
            };
            // `-` is stdin for the flag's value; a `--shapes` block's
            // `slots -`, read by `shapes::RowsFile`, stays a file named `-`
            // (FIX in-dash-stdin D1).
            let text = if p.as_os_str() == "-" {
                let bytes = crate::app::common::stdin_bytes(None).map_err(|e| cannot(&e))?;
                // Stdin is read to its end (FIX stdio contract D5).
                crate::app::common::note_stdin_whole_text("`--slots`");
                String::from_utf8(bytes)
                    .map_err(|_| cannot(&"stream did not contain valid UTF-8"))?
            } else {
                std::fs::read_to_string(p).map_err(|e| cannot(&e))?
            };
            rows_of_text(&text, walk, true)
        }
        (None, Some(name)) => {
            let p = Preset::ALL
                .into_iter()
                .find(|p| p.name() == name.trim())
                .ok_or_else(|| {
                    Failure::invalid("`--preset`: the slot-table presets are none and classic")
                })?;
            Ok((
                p.rows(&walk.units),
                format!("preset {}", p.name()),
                Vec::new(),
            ))
        }
        _ => Err(Failure::usage(format!(
            "{verb} needs a slot table: --slots FILE (one row per line, one operation per unit in `mr units` order) or --preset none|classic; there is no default (§5b)"
        ))),
    }
}

/// The rows of a rows file's `text`; `from_flag`: `--slots`' own.
fn rows_of_text(
    text: &str,
    walk: &Walk,
    from_flag: bool,
) -> Result<(Vec<Row>, String, Vec<usize>), Failure> {
    // One leading byte-order mark is skipped (FIX stdio contract D6, §6j J4).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (rows, lines) =
        parse_rows_text(text, Some(walk.units.len())).map_err(|e| Failure::invalid(e.message))?;
    // An empty `--slots` (no row after blank lines and `#` comments) is
    // refused, a file or stdin alike (D10); a block's `slots FILE` with no
    // row stays slot 0 alone.
    if from_flag && rows.is_empty() {
        return Err(Failure::invalid(
            "`--slots`: no rows given: give one row per line, or `--preset none` for slot 0 alone",
        ));
    }
    Ok((rows, "the `--slots` rows file".to_owned(), lines))
}

/// Whether some slot of the table produces an `after()` of kind `k`: the
/// evaluator refuses the table without that kind's delta.
pub(crate) fn kind_used(walk: &Walk, axis: EpochAxis, rows: &[Row], k: AbsKind) -> bool {
    let mut without = axis;
    match k {
        AbsKind::Height => {
            without.delta_height = None;
            without.anchor_height = None;
        }
        AbsKind::Time => {
            without.delta_time = None;
            without.anchor_time = None;
        }
    }
    // Without the kind's delta and anchor, a table that uses them fails
    // (a missing delta, or a deadline function with nothing to compute from);
    // a real refusal of the table surfaces from the full check that follows.
    Evaluator::from_walk(walk.clone(), without, rows.to_vec()).is_err()
}

/// Whether the template as written has an `after()` of kind `k`.
fn template_after(walk: &Walk, k: AbsKind) -> bool {
    walk.units.iter().any(|u| u.after_kinds.contains(&k))
}

/// The spec §7 `create` anchor and delta presence rules, before the table
/// is checked: an anchor is required iff its kind's delta is given and the
/// template has no `after()` of that kind, and refused otherwise.
pub(crate) fn axis_presence(walk: &Walk, axis: &EpochAxis) -> Result<(), Failure> {
    for (k, delta, anchor, dflag, aflag) in [
        (
            AbsKind::Height,
            axis.delta_height,
            axis.anchor_height,
            "--delta-blocks",
            "--anchor-height",
        ),
        (
            AbsKind::Time,
            axis.delta_time,
            axis.anchor_time,
            "--delta-seconds",
            "--anchor-time",
        ),
    ] {
        let has_after = template_after(walk, k);
        match (delta.is_some(), anchor.is_some(), has_after) {
            (_, true, true) => {
                return Err(Failure::invalid(format!(
                    "`{aflag}`: the template has a {} after(), which is the anchor; an anchor is given only for a delta whose kind the template has no after() of (§4)",
                    k.as_str()
                )));
            }
            (false, true, false) => {
                return Err(Failure::usage(format!(
                    "`{aflag}` without `{dflag}`: an anchor anchors its kind's delta"
                )));
            }
            (true, false, false) => {
                return Err(Failure::invalid(format!(
                    "`{dflag}` needs `{aflag}`: the template has no {} after() to anchor its deadlines (anchor-only epochs, §4)",
                    k.as_str()
                )));
            }
            _ => {}
        }
    }
    // Each anchor within its kind's range (spec §4 D L4339-4343), named by
    // its flag rather than as a slot with no valid epoch (errata E51
    // "fix-list Minors and Nits"; journey J5 F8).
    if let Some(a) = axis.anchor_height {
        if !(1..500_000_000).contains(&a) {
            return Err(Failure::invalid(format!(
                "`--anchor-height {a}`: an anchor height is 1 … 499,999,999 (§4)"
            )));
        }
    }
    if let Some(a) = axis.anchor_time {
        if !(500_000_000..=MAX_ABSOLUTE_LOCKTIME).contains(&i64::from(a)) {
            return Err(Failure::invalid(format!(
                "`--anchor-time {a}`: an anchor time is 500,000,000 … 2,147,483,647 (0x7FFF_FFFF, 2038-01-19), the most a time lock can be (§4)"
            )));
        }
    }
    Ok(())
}

/// A lock as the role table writes it: `after(1260000)`, `older(52560)`.
fn lock_text(kind: LockKind, value: i64) -> String {
    match kind {
        LockKind::Height | LockKind::Time | LockKind::Blocks => {
            let f = if kind == LockKind::Blocks {
                "older"
            } else {
                "after"
            };
            format!("`{f}({value})`")
        }
        LockKind::Seconds => format!(
            "`older({})`",
            i64::from(mr_codec::tree::OLDER_TIME_FLAG) | value
        ),
    }
}

/// The role table (spec §4): per stored seat, its typed `@j`, letter,
/// fingerprint, pubkey prefix, path and the spending paths it appears in at
/// (0, 0); then the stored `--keys` line. On a card of several shapes
/// (`more`: shape k's number, evaluator and card seat of each own `@j`) a
/// seat's entries run over every shape, each named `shape <k>: ` (plan D9
/// (b); fold I final review, WA-I1), so a seat only a later shape uses is on
/// a path. `shape0` is the card seat of each of shape 0's own `@j` (its
/// `@0 … @(n₀−1)`, or, on an addendum, its written mapping: J3 Build impact
/// (14)). `no_key`: the seats of an addendum that no shape of it uses; the
/// run has no key for them, so their rows and the `--keys` line have none.
#[allow(clippy::too_many_arguments)]
fn role_table(
    nb: &Numbering,
    ev: &Evaluator,
    shape0: &[u8],
    more: &[(usize, &Evaluator, &[u8])],
    seats: &[CreateSeat],
    letters: &[u8],
    fingerprints: &[Option<Fingerprint>],
    typed: bool,
    no_key: &BTreeSet<u8>,
) -> Result<Vec<String>, Failure> {
    // Per shape: its number, the card seat of each own `@j` (shape 0's are
    // the card's) and the paths of its member (0, 0).
    let mut shapes_paths = Vec::with_capacity(1 + more.len());
    shapes_paths.push((0usize, Some(shape0), ev.member_key_sets(0, 0)?));
    for (k, mev, map) in more {
        shapes_paths.push((*k, Some(*map), mev.member_key_sets(0, 0)?));
    }
    let named = !more.is_empty();
    let mut out = vec![if typed {
        "role table (stored @i, typed @j, letter, fingerprint, pubkey, path, spending paths at (0, 0)):"
    } else {
        "role table (@i, letter, fingerprint, pubkey, path, spending paths at (0, 0)):"
    }
    .to_owned()];
    for (i, s) in seats.iter().enumerate() {
        let i8 = i as u8;
        let pk = s.xpub.public_key.serialize();
        let pubkey = if no_key.contains(&i8) {
            "key left out".to_owned()
        } else {
            format!("pubkey {}…", crate::app::common::hex(&pk[..6]))
        };
        let fp = fingerprints[i].map_or_else(|| "none".to_owned(), |f| f.to_string());
        let mut uses = Vec::new();
        for (k, map, paths) in &shapes_paths {
            // The shape's own `@j` as card seats.
            let card =
                |j: u8| map.map_or(j, |m: &[u8]| m.get(usize::from(j)).copied().unwrap_or(j));
            for (p, sets) in paths
                .iter()
                .filter(|(p, _)| p.keys.iter().any(|j| card(*j) == i8))
            {
                let others: Vec<String> = p
                    .keys
                    .iter()
                    .filter(|j| card(**j) != i8)
                    .map(|j| nb.seat(card(*j)))
                    .collect();
                // Spec §4 L4451-4453: a quorum names its threshold (errata E51
                // item 13).
                let quorum = sets.text(&p.keys, &|j| nb.seat(card(j)));
                let mut t = if let Some(q) = quorum {
                    q
                } else if others.is_empty() {
                    "alone".to_owned()
                } else {
                    format!("with {}", others.join(" + "))
                };
                let locks: Vec<String> =
                    p.locks.iter().map(|l| lock_text(l.kind, l.value)).collect();
                if !locks.is_empty() {
                    t.push_str(&format!(" after {}", locks.join(" and ")));
                }
                uses.push(if named { format!("shape {k}: {t}") } else { t });
            }
        }
        if uses.is_empty() {
            uses.push("on no spending path".into());
        }
        let typed_j = if typed {
            format!(
                " (typed @{})",
                nb.stored_to_typed
                    .get(&i8)
                    .copied()
                    .unwrap_or(u32::from(i8))
            )
        } else {
            String::new()
        };
        out.push(format!(
            "  @{i}{typed_j}: letter {}, fingerprint {fp}, {pubkey}, path {}: {}",
            letter_char(letters[i]),
            plates::show_path(&s.path),
            uses.join("; ")
        ));
    }
    let keys: Vec<String> = seats
        .iter()
        .enumerate()
        .filter(|(i, _)| !no_key.contains(&(*i as u8)))
        .map(|(i, s)| {
            let origin = plates::show_path(&s.path);
            let origin = origin.trim_start_matches("m/");
            let fp = fingerprints[i].map_or_else(|| "00000000".to_owned(), |f| f.to_string());
            // Double-quoted (errata E52 R2-2): unquoted, each `'` of the
            // path opens a shell quote in bash, zsh, sh and fish, merging the
            // records; inside double quotes no character of a record is
            // special in any of them (no `$`, `` ` ``, `\`, `"` or `!`).
            format!("\"@{i}=[{fp}/{origin}]{}\"", s.xpub)
        })
        .collect();
    out.push(format!(
        "from now on, in the stored numbering, for `mr verify` and `mr upgrade` (`member`, `address` and `export` take each seat's key from its mk1 plate or seed; `member` and `address` take a record only to confirm a seed): --keys {}",
        keys.join(" ")
    ));
    Ok(out)
}

/// Spec §5c L6531-6533 (errata E51 item 13): under `--same-seed`, each
/// group of seats one seed fills that alone meets a path's quorum of two or
/// more signatures, at (0, 0). Slot 0 is the template as written (§5
/// L4845) and a row only removes a branch or changes its locks, so no slot
/// has a quorum slot 0 lacks (review r1-N-3). A group is flagged at a path
/// when the **fewest** signatures it needs to sign there alone are two or
/// more: a seed that already signs alone (one key of a "one of @3 or @4 +
/// @5") is not flagged, listed sets or not (review r2-N-2). Past the listed
/// signing sets the tree answers the same question
/// ([`Evaluator::min_signers_within`], review r1-M-1).
fn same_seed_quorum(ev: &Evaluator, seats: &[SeatKey]) -> Result<Vec<String>, Failure> {
    let groups = hot::same_seed_groups(seats);
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let paths = ev.member_key_sets(0, 0)?;
    let name = |k: u8| format!("@{k}");
    let mut out = Vec::new();
    for g in &groups {
        let members: BTreeSet<u8> = g.iter().copied().collect();
        let how = if g
            .iter()
            .all(|i| seats[usize::from(*i)].fingerprint.is_some())
        {
            "equal master fingerprints"
        } else {
            "the same letter"
        };
        let names: Vec<String> = g.iter().map(|i| name(*i)).collect();
        let who = match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.join(""),
        };
        for (p, q) in &paths {
            let hit = match q {
                Quorum::Sets(sets) => sets
                    .iter()
                    .filter(|x| x.is_subset(&members))
                    .map(BTreeSet::len)
                    .min()
                    .is_some_and(|m| m >= 2),
                _ => ev
                    .min_signers_within(0, p, &members)?
                    .is_some_and(|m| m >= 2),
            };
            if !hit {
                continue;
            }
            let list = |sep: &str| {
                p.keys
                    .iter()
                    .map(|k| name(*k))
                    .collect::<Vec<_>>()
                    .join(sep)
            };
            let need = match q {
                Quorum::Over => format!("over {}", list(", ")),
                _ => q.text(&p.keys, &name).unwrap_or_else(|| list(" + ")),
            };
            let locks: Vec<String> = p.locks.iter().map(|l| lock_text(l.kind, l.value)).collect();
            let after = if locks.is_empty() {
                String::new()
            } else {
                format!(" after {}", locks.join(" and "))
            };
            out.push(format!(
                "seats {who} hold one seed ({how}), which alone meets the quorum {need}{after}: whoever holds that seed spends there with no other signer"
            ));
        }
    }
    Ok(out)
}

/// The keys by stored seat, the hot seat's key, and a plate refusal that
/// waits for the seeds ([`seat_keys`]).
type SeatedKeys = (
    Vec<Option<KeyInput>>,
    Option<KeyInput>,
    Option<platelead::PlateLead>,
);

/// What [`seat_keys`] leaves for a `--root` run's later refusal (spec §7
/// `create` *Root mode: order of the run*: the "has no key" refusal comes
/// after the chain).
#[derive(Default)]
struct Deferred {
    /// "create needs a key for every seat …", when `--keys` is empty.
    no_keys: Option<String>,
    /// Each seat with no key: its typed number, stored seat and path.
    seats: Vec<(u32, u8, String)>,
}

/// "\<seat> has no key: …" with `tail` after its last clause (errata E51
/// item 14; a `--root` run's tail, spec §7 `create` *Root mode: keys*).
fn no_key_text(who: &str, j: u32, path: &str, tail: &str) -> String {
    format!(
        "{who} has no key: give it as `--keys @{j}=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {path}; {tail}"
    )
}

/// The keys by stored seat: every key bound `@j=` (typed), every typed
/// placeholder keyed once, each at its seat's path under the convention.
/// The hot seat (`hot`, stored) takes the hot child's key, which `create`
/// derives: its `--keys` is optional, and returned apart for the
/// comparison (errata E47). Where every off-path key is at its typed
/// number's path, the refusal is returned, said once the seeds are read
/// ([`platelead`], errata E58 Part A: R8-1).
#[allow(clippy::too_many_arguments)]
fn seat_keys(
    keys: &Keys,
    nb: &Numbering,
    rounds: &BTreeMap<u8, u32>,
    network: Network,
    hot: Option<u8>,
    seeds_given: bool,
    deferred: Option<&mut Deferred>,
    chain: Option<&chainrun::ChainRun>,
) -> Result<SeatedKeys, Failure> {
    let mut deferred = deferred;
    // Spec §7 `create` L8780, L8806-8808: `--keys` is mandatory, `--seeds`
    // included (§5c L5507-5508: a seed only checks its seat's letter), and
    // the refusal names each seat's path (errata E51 item 14); it names
    // `--seeds` only when given (review r1-N-1).
    let seat_path = |i: u8| -> Result<String, Failure> {
        let p = card::convention_path(i, rounds[&i], network)?;
        Ok(plates::show_path(&mr_codec::hot::derivation_path(&p)))
    };
    if let Some(ch) = chain {
        // Spec §5d *Keys on a chain run*: a key for every seat the new card's
        // shapes use that no given card's Pubkeys TLV keys; an unused parent
        // seat takes none (J1 plan Q5: and one given there is refused).
        let need: Vec<u8> = (0..nb.stored_to_typed.len() as u8)
            .filter(|i| ch.used.contains(i) && !ch.keyed.contains_key(i) && Some(*i) != hot)
            .collect();
        let kept_hot = ch
            .hot
            .as_ref()
            .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::Kept));
        if keys.is_empty() && !need.is_empty() {
            let entries: Vec<String> = need
                .iter()
                .map(|&i| {
                    Ok(mr_codec::chain_text::no_key_entry(
                        i,
                        &seat_path(i)?,
                        kept_hot.is_some_and(|h| h.h == i),
                    ))
                })
                .collect::<Result<_, Failure>>()?;
            return Err(Failure::invalid(mr_codec::chain_text::no_keys_chain(
                &entries,
                seeds_given,
            )));
        }
        for &j in keys.bindings.keys() {
            if j < ch.m && ch.kept_letters[usize::from(j)].is_some() && !ch.used.contains(&j) {
                return Err(Failure::invalid(mr_codec::chain_text::addendum_key_unused(
                    j,
                )));
            }
        }
    }
    if chain.is_none() && keys.is_empty() && (hot.is_none() || nb.stored_to_typed.len() > 1) {
        let mut by_typed: Vec<(u32, u8)> = nb
            .stored_to_typed
            .iter()
            .filter(|(i, _)| Some(**i) != hot)
            .map(|(i, j)| (*j, *i))
            .collect();
        by_typed.sort();
        let paths: Vec<String> = by_typed
            .iter()
            .map(|(j, i)| Ok(format!("typed @{j} at {}", seat_path(*i)?)))
            .collect::<Result<_, Failure>>()?;
        let seeds = if seeds_given {
            "; `--seeds` checks the keys' letters but supplies no key (§5c)"
        } else {
            ""
        };
        let text = format!(
            "create needs a key for every seat: --keys @j=KEY … (KEY: an mk1 plate or a [fingerprint/path]xpub record), in the numbering the template was typed in, each the xpub its seat's signer exports at the seat's path: {}{seeds}; `mr` never generates a seed",
            paths.join(", ")
        );
        // A `--root` run refuses it after the chain (spec §7 `create` *Root
        // mode: order of the run*), so a dry run prints every seat's path.
        match deferred.as_deref_mut() {
            Some(d) => d.no_keys = Some(text),
            None => return Err(Failure::invalid(text)),
        }
    }
    let bound: BTreeSet<usize> = keys.bindings.values().copied().collect();
    if let Some(k) = keys.inputs.iter().find(|k| !bound.contains(&k.position)) {
        // The form, one `@j=KEY` per typed placeholder but the hot seat's
        // (errata E52 R2-8, journey J1 N4).
        let mut typed: Vec<u32> = nb
            .stored_to_typed
            .iter()
            .filter(|(i, _)| Some(**i) != hot)
            .map(|(_, j)| *j)
            .collect();
        typed.sort_unstable();
        let form: Vec<String> = typed.iter().map(|j| format!("@{j}=KEY")).collect();
        return Err(Failure::invalid(format!(
            "{}: create takes every key as `@j=KEY`, in the numbering the template was typed in: `--keys {}`",
            k.label(),
            form.join(" ")
        )));
    }
    let mut by_seat: BTreeMap<u8, KeyInput> = BTreeMap::new();
    for (&j, &pos) in &keys.bindings {
        let i = nb.stored("--keys", "`--keys`", &format!("@{j}"))?;
        by_seat.insert(i, keys.inputs[pos - 1].clone());
    }
    let n = nb.stored_to_typed.len() as u8;
    // Every seat's key as bound, for the hint that one key fills one seat
    // (journey r4 J2 F4).
    let bound_xpubs: BTreeMap<u8, _> = by_seat.iter().map(|(i, k)| (*i, k.xpub)).collect();
    let mut out = Vec::with_capacity(usize::from(n));
    let mut hot_key = None;
    // Every seat's path under the convention, to say whose a key at the
    // wrong path is (errata E53 batch N1, M-g; journey J1 N6).
    let wants: Vec<_> = (0..n)
        .map(|i| {
            card::convention_path(i, rounds[&i], network)
                .map(|p| mr_codec::hot::derivation_path(&p))
        })
        .collect::<Result<_, _>>()?;
    // Spec §4 (spec fold "Seat advice simplified"): each line names the key
    // and the two paths, "typed @j (stored @i): …" on a template typed out
    // of order, "seat @i: …" on one typed in order.
    let out_of_order = (0..n).any(|i| nb.stored_to_typed[&i] != u32::from(i));
    let mut off_path: Vec<String> = Vec::new();
    let (mut coin_only, mut coin_remedy) = (0usize, "");
    // The coin type of the keys `coin_remedy` names: `create`'s coin lead
    // (spec §4 *Admission*, mr-batch-2 item (8)).
    let mut coin_lead = None;
    // The off-path keys' coin-type hints, by their index in `off_path`
    // (errata E56 R6-3).
    let mut coin_hints: BTreeMap<usize, String> = BTreeMap::new();
    // The off-path keys at the convention path of their own typed number
    // (exported in the typed numbering, not the stored one): the line's
    // head, its hint and its key, said once the seeds are read when every
    // off-path key is one (errata E58 Part A: R8-1).
    let mut typed_keys: Vec<platelead::PlateOff> = Vec::new();
    for i in 0..n {
        let j = nb.stored_to_typed[&i];
        let who = typed_stored(j, i);
        let k = by_seat.remove(&i);
        if Some(i) == hot {
            out.push(None);
            hot_key = k;
            continue;
        }
        if let Some(ch) = chain {
            // An unused parent seat takes no key.
            if !ch.used.contains(&i) {
                out.push(None);
                continue;
            }
            // A successor's kept seat or privacy replacement, on cards given
            // that declare fingerprints: the key's master fingerprint is the
            // seat's there (AT89, AT15; spec §5d *A kept seat's key*), before
            // the Pubkeys test (D-AS7).
            if ch.kind != chainrun::Kind::Addendum
                && ch.cards[0]
                    .card
                    .card_seats()
                    .fingerprints
                    .iter()
                    .any(Option::is_some)
            {
                let fp_seat = ch.cards.iter().find_map(|x| {
                    x.card
                        .card_seats()
                        .fingerprints
                        .get(usize::from(i))
                        .copied()
                        .flatten()
                });
                if let (Some(k), Some(fp_seat)) = (&k, fp_seat) {
                    if let Some(fp) = k.fingerprint.filter(|fp| *fp != fp_seat) {
                        if let Some(l) = ch.kept_letters[usize::from(i)] {
                            return Err(Failure::invalid(
                                mr_codec::chain_text::at89_kept_fingerprint(
                                    i,
                                    &fp.to_string(),
                                    l,
                                    &fp_seat.to_string(),
                                ),
                            ));
                        }
                        if let Some(text) = ch.privacy.get(&i) {
                            return Err(Failure::invalid(text.clone()));
                        }
                    }
                }
            }
            // A replaced or added seat's new seed: no card given declares its
            // key's fingerprint for a seed of another letter.
            if let (Some(k), Some(&l)) = (&k, ch.key_letters.get(&i)) {
                let known = k.fingerprint.filter(|fp| fp.to_bytes() != [0; 4]);
                let old = known.and_then(|fp| {
                    ch.cards.iter().find_map(|x| {
                        let fps = &x.card.card_seats().fingerprints;
                        let j = fps.iter().position(|f| *f == Some(fp))?;
                        let o = *x.card.seat_letters.get(j)?;
                        let j = u8::try_from(j).ok()?;
                        (o != l).then(|| (fp, o, j, x.card.digest().to_hex()))
                    })
                });
                if let Some((fp, o, j, d)) = old {
                    let want = mr_codec::hot::derivation_path(&card::convention_path(
                        i, rounds[&i], network,
                    )?);
                    return Err(Failure::invalid(
                        mr_codec::chain_text::replaced_seat_old_seed(
                            i,
                            l,
                            &fp.to_string(),
                            o,
                            &d,
                            j,
                            &plates::show_path(&want),
                        ),
                    ));
                }
            }
            // A seat a given card's Pubkeys TLV keys: the entry is its key,
            // and a key given for it must be the entry (Build impact (23),
            // (31); spec §5d *Pubkeys on later cards*).
            if let Some((entry, d)) = ch.keyed.get(&i) {
                let want =
                    mr_codec::hot::derivation_path(&card::convention_path(i, rounds[&i], network)?);
                match k {
                    Some(mut k) => {
                        if k.xpub.public_key != entry.public_key
                            || k.xpub.chain_code != entry.chain_code
                        {
                            return Err(Failure::no(mr_codec::chain_text::pubkeys_mismatch(
                                i,
                                d,
                                ch.kept_letters[usize::from(i)].unwrap_or(0),
                                &plates::show_path(&want),
                            )));
                        }
                        // A known parent goes before `00000000` (E157).
                        k.xpub = plates::known_parent(k.xpub, entry);
                        // Falls to the path check below.
                        by_seat.insert(i, k);
                        let k = by_seat.remove(&i).expect("just inserted");
                        if k.path != want {
                            off_path.push(format!(
                                "seat @{i}: {} is at {}, not at this seat's path {}",
                                k.label(),
                                plates::show_path(&k.path),
                                plates::show_path(&want)
                            ));
                            continue;
                        }
                        out.push(Some(k));
                    }
                    None => out.push(Some(KeyInput {
                        position: 0,
                        source: plates::KeySource::Record,
                        fingerprint: ch.cards.iter().find_map(|c| {
                            c.card
                                .card_seats()
                                .fingerprints
                                .get(usize::from(i))
                                .copied()
                                .flatten()
                        }),
                        path: want,
                        xpub: *entry,
                    })),
                }
                continue;
            }
        }
        let Some(k) = k else {
            match deferred.as_deref_mut() {
                Some(d) => {
                    d.seats.push((j, i, seat_path(i)?));
                    out.push(None);
                    continue;
                }
                None if chain.is_some() => {
                    let kept = chain
                        .and_then(|c| c.hot.as_ref())
                        .filter(|h| h.h == i && matches!(h.outcome, hotrun::SuccessorHot::Kept));
                    return Err(Failure::invalid(match kept {
                        Some(h) => mr_codec::chain_text::no_key_hot_chain(
                            i,
                            &seat_path(i)?,
                            h.entry.parent,
                            h.entry.length.words() as u8,
                            h.entry.index,
                        ),
                        None => mr_codec::chain_text::no_key_seat_chain(i, &seat_path(i)?),
                    }));
                }
                None => {
                    return Err(Failure::invalid(no_key_text(
                        &who,
                        j,
                        &seat_path(i)?,
                        "`mr` never generates a seed",
                    )));
                }
            }
        };
        let want = card::convention_path(i, rounds[&i], network)?;
        let want = mr_codec::hot::derivation_path(&want);
        if k.path != want {
            let mut hint = String::new();
            // The same key as another seat's: its hint stands (spec §4,
            // kept), and the key is no typed-numbering key (review r1 N2).
            let mut same = false;
            // A key at this seat's path under the other coin type is a
            // forgotten or surplus `--network` (create defaults to mainnet):
            // the read verbs' coin-type hint (errata E55 R5-5; journey J1
            // M-1).
            if plates::other_coin_path(&want).as_ref() == Some(&k.path) {
                coin_only += 1;
                coin_remedy = plates::coin_remedy(plates::coin_of(&k.path), plates::Rerun::Tip);
                coin_lead = plates::coin_of(&k.path);
                hint = format!("; it is this seat's path {coin_remedy}");
                coin_hints.insert(off_path.len(), hint.clone());
            } else if let Some(i2) = (0..n).find(|&i2| i2 != i && wants[usize::from(i2)] == k.path)
            {
                let j2 = nb.stored_to_typed[&i2];
                // One key is one key, whatever parent its xpub states.
                same = bound_xpubs.get(&i2).is_some_and(|x| {
                    (x.chain_code, x.public_key) == (k.xpub.chain_code, k.xpub.public_key)
                });
                if same {
                    hint = format!(
                        "; it is the same key as typed @{j2}'s: one key fills one seat; give each seat its own key"
                    );
                }
            } else if let Some(r0) = (0..rounds[&i]).find(|&r| {
                card::convention_path(i, r, network)
                    .is_ok_and(|p| mr_codec::hot::derivation_path(&p) == k.path)
            }) {
                hint = format!(
                    "; a round-{r0} key: {} is at round {}, whose path is {}",
                    if u32::from(i) == j {
                        format!("typed @{j}")
                    } else {
                        who.clone()
                    },
                    rounds[&i],
                    plates::show_path(&want)
                );
            }
            let head = format!(
                "{}: {} is at {}, not at this seat's path {}",
                if out_of_order {
                    format!("typed @{j} (stored @{i})")
                } else {
                    format!("seat @{i}")
                },
                k.label(),
                plates::show_path(&k.path),
                plates::show_path(&want)
            );
            if u32::from(i) != j
                && !same
                && j < u32::from(n)
                && card::convention_path(j as u8, rounds[&i], network)
                    .is_ok_and(|p| mr_codec::hot::derivation_path(&p) == k.path)
            {
                typed_keys.push(platelead::PlateOff {
                    head: head.clone(),
                    hint: hint.clone(),
                    key: k.clone(),
                });
            }
            off_path.push(format!("{head}{hint}"));
            continue;
        }
        out.push(Some(k));
    }
    if !off_path.is_empty() {
        // A key of the run's network at its seat's path: a rerun with
        // another `--network` would break it, so the keys of the other coin
        // type are the odd ones and no lead says "every key" (errata E56
        // R6-3; journeys r6 J1 M-1, J6 F4).
        let fits = out.iter().any(Option::is_some);
        if fits {
            // The odd keys outnumbering the seated ones, or no `--network`
            // given, name the rerun too (review JF6 minors r1 N-1).
            let seated = out.iter().filter(|k| k.is_some()).count();
            let odd = format!(
                "; it is this seat's path {}{}",
                plates::coin_odd_remedy(network),
                if plates::names_both_remedies(
                    crate::app::common::network_given(),
                    coin_hints.len(),
                    seated,
                ) {
                    plates::coin_rerun_alternative(network, plates::Rerun::Tip)
                } else {
                    String::new()
                }
            );
            for (at, hint) in &coin_hints {
                if let Some(t) = off_path[*at].strip_suffix(hint.as_str()) {
                    off_path[*at] = format!("{t}{odd}");
                }
            }
            coin_only = 0;
        }
        // Every key off by the coin type alone: lead with that.
        let lead = if coin_only > 0 && coin_only == off_path.len() {
            // The lead says the remedy once: the keys do not repeat it
            // (review r1 N6).
            let again = format!("; it is this seat's path {coin_remedy}");
            for s in &mut off_path {
                if let Some(t) = s.strip_suffix(&again) {
                    *s = t.to_owned();
                }
            }
            plates::create_coin_lead(coin_lead).to_owned()
        } else if typed_keys.len() == off_path.len() {
            // Every off-path key is at its own typed number's path: said
            // once the seeds are read, each line naming the given seed that
            // derives its key (spec §4; errata E58 Part A: R8-1).
            return Ok((
                out,
                hot_key,
                Some(platelead::PlateLead {
                    plates: typed_keys,
                    out_of_order,
                    network,
                }),
            ));
        } else {
            String::new()
        };
        return Err(Failure::invalid(format!(
            "{lead}{}{}",
            off_path.join("; "),
            platelead::tail(out_of_order)
        )));
    }
    // Spec §7 `create` (errata E87, xr item U): a key whose xpub is of the
    // other network's kind is refused, after the off-path refusal above.
    let wrong = other_network_seats(&out, hot, hot_key.as_ref(), network, |i| {
        if out_of_order {
            format!("typed @{} (stored @{i})", nb.stored_to_typed[&i])
        } else {
            format!("seat @{i}")
        }
    });
    refuse_other_network(&wrong, network, || {
        format!(
            "export each key named again with its signer set to {}, then rerun",
            signer_place(network)
        )
    })?;
    Ok((out, hot_key, None))
}

/// Refuses the keys `wrong` names, if any: ``"<they>, but `--network` is
/// <network>: <remedy>"`` (exit 8), for `create` and `upgrade` alike.
fn refuse_other_network(
    wrong: &[String],
    network: Network,
    remedy: impl FnOnce() -> String,
) -> Result<(), Failure> {
    if wrong.is_empty() {
        return Ok(());
    }
    Err(Failure::refused(format!(
        "{}, but `--network` is {network}: {}",
        wrong.join("; "),
        remedy()
    )))
}

/// Where the signer of a key for `network` is set, and the key it exports.
fn signer_place(network: Network) -> &'static str {
    if network == Network::Main {
        "mainnet (an xpub, at the same path)"
    } else {
        "a test network (a tpub, at the same path)"
    }
}

/// `upgrade`'s refusal of every given key of the other network's kind (spec
/// §7 `upgrade`, errata E116): the seats' (`seats`), then the `--hot-key`
/// records, then the keys of the `--witness-descriptor`, whose check compares
/// keys without their version, so that a test wallet's descriptor would vouch
/// for a mainnet card. `upgrade` works on a wallet that exists and defaults
/// to mainnet, so its remedy first names the `--network` to rerun with. A
/// `--hot-key` record that cannot be read is left to its own refusal; no
/// text of a key or a descriptor is quoted.
fn upgrade_other_network(
    seats: Vec<String>,
    hot_records: &[String],
    witness: Option<&str>,
    network: Network,
) -> Result<(), Failure> {
    let kind = bitcoin::NetworkKind::from(network.to_bitcoin());
    let mut wrong = seats;
    for (n, v) in hot_records.iter().enumerate() {
        if let Ok(k) = mr_codec::plates::parse_record(n + 1, v.trim()) {
            if k.xpub.network != kind {
                wrong.push(format!(
                    "`--hot-key` record {}'s xpub is for {}",
                    n + 1,
                    key_kind_name(k.xpub.network)
                ));
            }
        }
    }
    let kinds = witness.map_or_else(Vec::new, mr_codec::upgrade::descriptor_key_kinds);
    let before = wrong.len();
    for (n, k) in kinds.into_iter().enumerate() {
        if k != kind {
            wrong.push(format!(
                "the --witness-descriptor's key {}'s xpub is for {}",
                n + 1,
                key_kind_name(k)
            ));
        }
    }
    let witnessed = wrong.len() > before;
    refuse_other_network(&wrong, network, || {
        let (elsewhere, here) = if network == Network::Main {
            (
                "on signet, testnet or regtest, first check that every key and descriptor is for that network. If any is for another network, export it again on the correct network at the same paths. Then rerun with `--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`",
                "mainnet".to_owned(),
            )
        } else {
            (
                "on mainnet, first check that every key and descriptor is for that network. If any is for another network, export it again on the correct network at the same paths. Then rerun with `--network main` and a mainnet tip in `--height` and `--time`",
                network.to_string(),
            )
        };
        format!(
            "if this wallet is {elsewhere}. Only if the wallet is on {here}: export each key named again with its signer set to {}{}, then rerun",
            signer_place(network),
            if witnessed {
                format!(", and give this wallet's descriptor for {network}")
            } else {
                String::new()
            }
        )
    })
}

/// Names the given keys whose xpub is of the other network's kind, in stored
/// seat order, the hot seat's (`hot_key`, apart from `keys`) in its place
/// (spec §7 `create`, errata E87; `upgrade` too, errata E116). `who` names a
/// stored seat. A key read from a card's Pubkeys TLV has no version of its own
/// and carries the run's network, so it is never named.
fn other_network_seats(
    keys: &[Option<KeyInput>],
    hot: Option<u8>,
    hot_key: Option<&KeyInput>,
    network: Network,
    who: impl Fn(u8) -> String,
) -> Vec<String> {
    let kind = bitcoin::NetworkKind::from(network.to_bitcoin());
    (0u8..)
        .zip(keys)
        .filter_map(|(i, k)| {
            let k = if Some(i) == hot { hot_key } else { k.as_ref() };
            let k = k.filter(|k| k.xpub.network != kind)?;
            Some(format!(
                "{}: {}'s xpub is for {}",
                who(i),
                k.label(),
                key_kind_name(k.xpub.network)
            ))
        })
        .collect()
}

/// The networks a key's version names (`seatkey::check`'s two strings).
fn key_kind_name(kind: bitcoin::NetworkKind) -> &'static str {
    if kind == bitcoin::NetworkKind::Main {
        "mainnet"
    } else {
        "signet, testnet and regtest"
    }
}

/// Spec §7 presets, "Privacy": printed beside the preset menu (and with
/// every preset run), one text whatever the run's Δ; for the `3of5-2heirs`
/// presets, heir 1's per-UTXO duty.
const PRESET_PRIVACY: &str = "privacy: every preset's lock is `after(1260000)` plus a multiple of Δ (52,560 blocks unless `--delta-blocks` is given), and heir 1's lock `older(65535)`, so a spend that reveals the script marks the wallet as a Refugium preset and gives its epoch; for no shared mark, write the same template with another deadline in place of the preset";

fn preset_notes(name: &str) -> Vec<String> {
    let mut out = vec![PRESET_PRIVACY.to_owned()];
    if name.starts_with("3of5-2heirs") {
        out.push(
            "heir 1's `older(65535)` does not move with the epoch: the quorum must spend or refresh each UTXO within about 410 days, or heir 1 can spend it (§7a, per-UTXO deadlines)"
                .to_owned(),
        );
    }
    out
}

/// The preset menu (spec §7 presets): each name and what it does.
fn preset_menu() -> String {
    let v: Vec<String> = TEMPLATE_PRESETS
        .iter()
        .map(|(n, _, d)| format!("{n} ({d})"))
        .collect();
    format!("{}; {PRESET_PRIVACY}", v.join("; "))
}

/// The preset `name` (`--scheme`): its name and template text
/// (errata E52 R2-29: `units` takes it too, so a creator writing `--slots`
/// for a preset does not retype the template from the spec).
pub fn preset_named(name: &str) -> Result<(&'static str, &'static str), Failure> {
    let (n, t, _) = TEMPLATE_PRESETS
        .iter()
        .find(|(n, _, _)| *n == name.trim())
        .ok_or_else(|| {
            Failure::invalid(format!(
                "`--scheme`: the presets are {}: {}",
                TEMPLATE_PRESETS
                    .iter()
                    .map(|(n, _, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", "),
                preset_menu()
            ))
        })?;
    Ok((n, t))
}

/// The template text and whether it came from a preset.
fn template_text(a: &CreateRequest) -> Result<(String, Option<&'static str>), Failure> {
    match (&a.template, &a.template_preset) {
        (Some(t), None) => Ok((t.clone(), None)),
        (None, Some(name)) => {
            let (n, t) = preset_named(name)?;
            Ok((t.to_owned(), Some(n)))
        }
        _ => Err(Failure::usage("create needs a template, or --scheme NAME")),
    }
}

/// `create` and `upgrade`: a given seed (not a derived child) that fills
/// no seat, whose letter no seat takes, and that no bundle entry (a letter
/// entry, a child entry's parent or child, the hot entry's parent) and no
/// role names by letter is refused (errata E50, review JF r1 M1; spec §5c
/// L7352: a parent that fills no seat is one a role lists and the hot
/// entry names, "a parent that no role lists is refused"). Such a seed
/// checks nothing on the card: a wrong seed, a wrong passphrase, or another
/// card's seed. A seed whose letter a seat takes is `create_letters`'s.
/// [`unnamed_seeds_early`] refuses the same seeds before any question.
fn unnamed_seeds(
    set: Option<&mr_codec::seeds::SeedSet>,
    seats: &[CreateSeat],
    letters: &[u8],
    bundle: &[header::BundleEntry],
    roles: &[mr_codec::kits::RoleDecl],
    network: Network,
) -> Result<(), Failure> {
    let Some(set) = set else {
        return Ok(());
    };
    let keys: Vec<(&bitcoin::bip32::DerivationPath, &bitcoin::bip32::Xpub)> =
        seats.iter().map(|s| (&s.path, &s.xpub)).collect();
    unnamed_seed_check(
        set,
        |x| fills_a_key(x, &keys, network),
        |l| letters.contains(&l) || names_letter(bundle, roles, l),
    )
}

/// Review JF r2 n1: [`unnamed_seeds`] before any question on stdin (the
/// hot child's: a no-seat parent's passphrase, the own-card question, the
/// device's name), from what is known then: the cold seats' keys and
/// letters, `--seat-map`, the hot seat's given key, `upgrade`'s md1
/// fingerprints, the hot child's parent letter, the bundle list and the
/// roles. It refuses only a seed the later check refuses too: a seed whose
/// master fingerprint is any known seat's, or that is a conventional
/// BIP-85 child of another given seed (the hot child itself, whose letter
/// is not known before the plan), is left to the later check.
#[allow(clippy::too_many_arguments)]
fn unnamed_seeds_early(
    set: Option<&mr_codec::seeds::SeedSet>,
    cold: &[Option<KeyInput>],
    hot_key: Option<&KeyInput>,
    known_fps: &[Fingerprint],
    letters: &[u8],
    parent: Option<u8>,
    bundle: &[header::BundleEntry],
    roles: &[mr_codec::kits::RoleDecl],
    network: Network,
) -> Result<(), Failure> {
    let Some(set) = set else {
        return Ok(());
    };
    let given: Vec<&KeyInput> = cold.iter().flatten().chain(hot_key).collect();
    let keys: Vec<(&bitcoin::bip32::DerivationPath, &bitcoin::bip32::Xpub)> =
        given.iter().map(|k| (&k.path, &k.xpub)).collect();
    let fps: BTreeSet<Fingerprint> = given
        .iter()
        .filter_map(|k| k.fingerprint)
        .chain(known_fps.iter().copied())
        .collect();
    let mut children = Vec::new();
    for s in set.seeds.iter().filter(|s| s.child_of().is_none()) {
        children.extend(hot::conventional_children(s)?);
    }
    unnamed_seed_check(
        set,
        |x| {
            fps.contains(&x.master_fingerprint())
                || children.iter().any(|c| c.same_seed(x))
                || fills_a_key(x, &keys, network)
        },
        |l| letters.contains(&l) || parent == Some(l) || names_letter(bundle, roles, l),
    )
}

/// Whether `x` derives one of `keys` at its path.
fn fills_a_key(
    x: &mr_codec::seeds::Seed,
    keys: &[(&bitcoin::bip32::DerivationPath, &bitcoin::bip32::Xpub)],
    network: Network,
) -> bool {
    keys.iter().any(|(path, xpub)| {
        x.xpub_at(path, network)
            .is_ok_and(|k| k.public_key == xpub.public_key && k.chain_code == xpub.chain_code)
    })
}

/// Whether a bundle entry (a letter entry, a child entry's parent or child)
/// or a role names letter `l`.
fn names_letter(bundle: &[header::BundleEntry], roles: &[mr_codec::kits::RoleDecl], l: u8) -> bool {
    use mr_codec::header::{AccountSeed, BundleEntry};
    use mr_codec::kits::Listed;
    bundle.iter().any(|e| match e {
        BundleEntry::Account {
            seed: AccountSeed::Letter { letter, child },
            ..
        } => *letter == l || child.is_some_and(|c| c.child_letter == l),
        _ => false,
    }) || roles.iter().any(|r| {
        r.listed
            .iter()
            .any(|x| matches!(x, Listed::Seed(s) if s.letter == l))
    })
}

/// The refusal of [`unnamed_seeds`]: the first given seed (not a derived
/// child) that `explained` does not explain by its letter and `fills` does
/// not by its keys.
fn unnamed_seed_check(
    set: &mr_codec::seeds::SeedSet,
    fills: impl Fn(&mr_codec::seeds::Seed) -> bool,
    explained: impl Fn(u8) -> bool,
) -> Result<(), Failure> {
    for x in set.seeds.iter().filter(|x| x.child_of().is_none()) {
        let l = x.letter();
        if explained(l) || fills(x) {
            continue;
        }
        let lc = letter_char(l);
        return Err(Failure::no(format!(
            "seed {} (letter {lc}, fp {}) fills no seat of this card, and no bundle entry or role names letter {lc}: a wrong seed, a wrong passphrase, or another card's seed? drop it, or name it with `--bundle-account`",
            x.position(),
            x.master_fingerprint()
        )));
    }
    Ok(())
}

/// The stored seats whose letter the creator's role lists (spec §5c: the
/// seats the creator's kit fills).
fn creator_seats(roles: &[mr_codec::kits::RoleDecl], letters: &[u8]) -> Vec<u8> {
    use mr_codec::kits::{Listed, Role};
    let Some(c) = roles.iter().find(|r| r.role == Role::Creator) else {
        return Vec::new();
    };
    (0..letters.len() as u8)
        .filter(|&i| {
            c.listed
                .iter()
                .any(|l| matches!(l, Listed::Seed(s) if s.letter == letters[usize::from(i)]))
        })
        .collect()
}

/// Runs `create`. Every refusal and warning is mapped here, once: the
/// typed `@j` beside each stored seat it names (spec §4, r52 M-4; the
/// library's texts carry the stored numbering only; review M13a I-1). A
/// value that looks like a secret is replaced by its kind on the way out,
/// as in every verb's output (`crate::out`; review M13a I-3, r4).
pub fn run(
    a: &CreateRequest,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    // Spec §5d *What `create` checks, in order*, steps 2 to 9: a chain run
    // (`--addendum-to` or `--supersedes`) checks the chain before today's
    // checks run on the new card (step 10).
    // Step 1's root checks (spec §5e *What `create` checks: the J2 steps*):
    // after the parser, before any card is read or any prompt.
    let (root_letters, record) = rootrun::step1(a, network, r)?;
    let chain = chainrun::prelude(a, network, r, root_letters, io)?;
    run_mapped(a, None, chain, network, r, io, record.as_ref())
}

/// Runs `upgrade` (spec §7 `upgrade`): `create` over the md1 card's
/// descriptor, in its stored numbering ([`uprun`]; errata E48).
pub fn run_upgrade(
    a: &CreateRequest,
    raw: &uprun::UpgradeRaw,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    run_mapped(a, Some(raw), None, network, r, io, None)
}

fn run_mapped(
    a: &CreateRequest,
    raw: Option<&uprun::UpgradeRaw>,
    chain: Option<chainrun::ChainRun>,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
    record: Option<&rootrun::RecordFile>,
) -> Result<u8, Failure> {
    let mut nbx: Option<Numbering> = None;
    let res = run_numbered(a, raw, chain, network, r, &mut nbx, io, record);
    let out = |t: &str| match &nbx {
        Some(nb) => nb.line(t),
        None => t.to_owned(),
    };
    r.map_warnings(out);
    res.map_err(|f| {
        // A missing delta names the flag that gives it (errata E51 "fix-list
        // Minors and Nits"; journeys J2 F8, J5 F7).
        let mut message = out(&f.message);
        for (kind, flag) in [
            ("height", "--delta-blocks N"),
            ("time", "--delta-seconds S"),
        ] {
            if message == mr_codec::Error::DeltaMissing(kind).to_string() {
                message.push_str(&format!(": give `{flag}`"));
            }
        }
        // The seat the refusal names, in the numbering the run uses (typed
        // for `create`, the md1's for `upgrade`), is the seat its
        // `--word1 @i=WORD` remedy names (errata E51 "fix-list Minors and
        // Nits", journey J5 F18; E52 R2-55; E53 nit, journey J2 N9).
        // `--word1` takes the TYPED number, so the "(typed @j)" the mapper
        // put beside the stored seat is the one to name (E53 Minors review r1).
        if let Some(seat) = message.strip_prefix("seat @").map(|r| {
            let stored = r
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>();
            match r[stored.len()..].strip_prefix(" (typed @") {
                Some(t) => t.chars().take_while(char::is_ascii_digit).collect(),
                None => stored,
            }
        }) {
            if !seat.is_empty() {
                if let Some(at) = message.find("`--word1 @") {
                    let from = at + "`--word1 @".len();
                    let digits = message[from..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .count();
                    message.replace_range(from..from + digits, &seat);
                }
            }
        }
        Failure { message, ..f }
    })
}

/// Block `k` of the `--shapes` file as the card stores it, when that is not
/// how it was typed (`typed`, its template in card seats).
fn stored_block(
    typed: &str,
    k: usize,
    specs: &[shapes::ShapeSpec],
    turn: Option<&shapes::Turn>,
) -> Option<shapes::StoredBlock> {
    Some(shapes::StoredBlock {
        template: shapes::stored_otherwise(typed)?,
        rows_file: match (&specs[k].slots, turn) {
            (shapes::Slots::File(f), Some(_)) => Some(shapes::stored_rows_name(&f.path, k, specs)),
            _ => None,
        },
    })
}

/// A shape k ≥ 1 of a `--shapes` run (spec §3 *Shapes*).
struct MoreShape {
    k: usize,
    spec: shapes::ShapeSpec,
    /// How the card turned the block's leaves, when it did.
    turn: Option<shapes::Turn>,
    template: Template,
    walk: Walk,
    /// The card seat of each own `@j`.
    mapping: Vec<u8>,
}

/// A shape k ≥ 1's table and evaluator, as shape 0's are built.
struct MoreBuilt {
    axis: EpochAxis,
    /// The table's rows, as the card stores them.
    rows: Vec<Row>,
    table: header::SlotTable,
    s_count: u8,
    expanded: Vec<Row>,
    source: String,
}

/// `key`'s parent fingerprint as `upgrade` prints it at a seat the md1 keys:
/// the md1's (`x`), which the card holds as it is, or its own where the md1
/// states none. Two known ones that differ: a warning (errata E157, *Two
/// sources*). `from` names the source of `key`.
fn md1_parent(
    r: &mut Report,
    seat: u8,
    x: &bitcoin::bip32::Xpub,
    from: &str,
    key: &mut bitcoin::bip32::Xpub,
) {
    if plates::parents_differ(x, key) {
        r.warn(format!(
            "{}; if the signer shows the other one, make the md1 card again with the signer's own xpub before you engrave",
            plates::two_parents_text(seat, "the md1 card", x, from, key)
        ));
    }
    key.parent_fingerprint = plates::known_parent(*x, key).parent_fingerprint;
}

/// [`mr_codec::Error::LetterNotComparedNoFingerprints`] with its remedy for
/// a card whose TLV follows the card it is given (`follows`).
fn letter_follows(e: mr_codec::Error, follows: bool) -> mr_codec::Error {
    match e {
        mr_codec::Error::LetterNotComparedNoFingerprints {
            a,
            b,
            letter,
            upgrade,
            ..
        } => mr_codec::Error::LetterNotComparedNoFingerprints {
            a,
            b,
            letter,
            upgrade,
            follows,
        },
        e => e,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_numbered(
    a: &CreateRequest,
    raw: Option<&uprun::UpgradeRaw>,
    chain: Option<chainrun::ChainRun>,
    network: Network,
    r: &mut Report,
    nbx: &mut Option<Numbering>,
    io: &mut dyn Io,
    record: Option<&rootrun::RecordFile>,
) -> Result<u8, Failure> {
    let mut chain = chain;
    let verb = if raw.is_some() { "upgrade" } else { "create" };
    // Whether the card this run writes carries the Fingerprints TLV: a first
    // card's and `upgrade`'s `--no-fingerprints`, a later card's chain run
    // (spec §5d: an addendum or a carry-over of a card without the TLV writes
    // none whatever the flag; AT30 refuses the flag after a card with it).
    let fps_on = chain
        .as_ref()
        .map_or(!a.no_fingerprints, |ch| ch.fingerprints);
    // An addendum or a carry-over: the card follows the one it is given,
    // so `--no-fingerprints` does not decide its TLV, and the letter refusal
    // of a card without it names the seeds or a room successor instead
    // (spec §5c; architect xr-nofp-one-letter s1 Q1).
    let tlv_follows = chain.is_some() && !(a.supersedes.is_some() && a.room.is_some());

    // `upgrade`: the md1 card and its witness, read and admitted before
    // anything is printed (spec §7 `upgrade`).
    let up: Option<uprun::UpgradeIn> = raw.map(|x| uprun::read(x, network)).transpose()?;
    let up = up.as_ref();
    if let Some(u) = up {
        // Spec §3 *Shapes* (canonical rule 2: shapes need the path
        // convention): `--room` on an md1 without it is refused before
        // anything is encoded. The text is FOLLOWUPS `mr-upgrade-room-text`'s
        // (owed; plain wording).
        if a.room.is_some() && u.md1.convention.is_none() {
            return Err(Failure::invalid(
                "`--room` needs the path convention: this md1 card's origin paths are not the Refugium path convention, so `upgrade` cannot reserve room for later shapes on it",
            ));
        }
        // Spec §7 `upgrade`: a later addendum cannot use a seat that a partly
        // keyed md1 has no key for.
        if a.room.is_some_and(|x| x > 0) && !u.md1.keyed.is_empty() && !u.md1.fully_keyed() {
            let (keyed, unkeyed): (Vec<u8>, Vec<u8>) =
                (0..u.md1.n()).partition(|i| u.md1.keyed.iter().any(|(j, _)| j == i));
            r.warn(mr_codec::chain_text::room_partly_keyed(&keyed, &unkeyed));
        }
        // An md1 whose explicit paths carry the other network's coin type
        // is upgraded on `--network` all the same, with a warning (review
        // r1-I-2; plan D7, spec §3: explicit paths are kept as written).
        if let Some(coin) = mr_codec::network::paths_coin(&u.md1.paths)
            .filter(|c| u.md1.convention.is_none() && *c != network.coin_type())
        {
            r.warn(format!(
                "the md1 card's origin paths carry coin type {coin}' ({}), but --network is {network}: the new card keeps the md1's paths as written and gives {network} keys and addresses; every verb that reads it warns the same way",
                mr_codec::network::coin_networks(coin)
            ));
        } else if u.md1.convention.is_none() {
            // Paths at both coin types (errata E118).
            for w in mr_codec::network::mixed_coin_seats(&u.md1.paths, network) {
                r.warn(w.to_string());
            }
        }
        if u.md1.fingerprints.is_some() && a.no_fingerprints {
            return Err(Failure::invalid(
                "`--no-fingerprints`: the md1 card carries a Fingerprints TLV, and without it member (0, 0) would have another policy id than the md1's wallet; `upgrade` keeps the md1's fingerprints (§7)",
            ));
        }
    }

    // `--shapes` (spec §7 `create` *Shapes and root mode*): block 0 is the
    // template and its table; blocks 1 … K − 1 the later shapes.
    // The file's text is kept with its specs: the re-mint sheet prints the
    // text this one read returned.
    let (specs, mut shapes_text): (Vec<shapes::ShapeSpec>, Option<String>) =
        match (&chain, &a.shapes, up) {
            // A chain run's shapes, in card seats, were read by `chainrun`.
            (Some(ch), _, _) => (ch.shapes.clone(), ch.shapes_text.clone()),
            (None, Some(p), None) => {
                let (specs, text) = shapes::read(p, io)?;
                (specs, Some(text))
            }
            _ => (Vec::new(), None),
        };
    // `--root` (spec §7 `create` *Root mode: order of the run*): its usage
    // checks, T2 and the report's first line ran at step 1
    // (`rootrun::step1`, called by `run`).
    let root_mode = !a.root.is_empty() || record.is_some();
    // The "no master fingerprint known" refusal names `--no-fingerprints`
    // only where the run takes that flag: never in a `--root` run (T2) or
    // on a later card after one with the Fingerprints TLV (AT30), as the
    // capacity refusal's lever (spec §3 *Shapes*).
    let no_fp_lever = up.is_some()
        || (!root_mode
            && chain.as_ref().is_none_or(|ch| {
                ch.kind == chainrun::Kind::Room
                    && !ch.cards[0]
                        .card
                        .card_seats()
                        .fingerprints
                        .iter()
                        .any(Option::is_some)
            }));
    // `rule`: in `upgrade`, whether §4's rule would refuse the flag
    // ([`uprun::rule_refuses_no_fingerprints`]), asked only on this refusal.
    let no_fp_unlever = |e: mr_codec::Error, rule: &dyn Fn() -> bool| -> Failure {
        match e {
            mr_codec::Error::SeatNoFingerprintKnown(i) if !no_fp_lever || rule() => {
                Failure::invalid(format!(
                    "seat {i}: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint"
                ))
            }
            e => e.into(),
        }
    };
    let spec0 = specs.first();
    // The run's shape for the printed `mr current` lines (plan D9 (a)).
    let printed = |k: usize| (specs.len() > 1).then_some(k);
    // The template, typed; the numbering. `upgrade`'s is the md1's
    // descriptor, in its stored numbering.
    // The blocks the card stores otherwise than typed (spec §3 *Shapes*, rules
    // 4 and 9), by shape: every template printed from here on is the stored
    // one, the re-mint sheet's shapes file included.
    let mut stored_otherwise: BTreeMap<usize, shapes::StoredBlock> = BTreeMap::new();
    let mut turn0: Option<shapes::Turn> = None;
    let (t, preset): (Template, Option<&'static str>) = match up {
        Some(u) => (
            Template {
                descriptor: u.md1.descriptor.clone(),
                typed_to_stored: (0..u.md1.n()).map(|i| (u32::from(i), i)).collect(),
                network,
            },
            None,
        ),
        None => {
            let (text, preset) = match spec0 {
                // Shape 0 of a chain run is built as a later shape is: its
                // own `@j` numbered by first occurrence, `mapping[j]` its
                // card seat (spec §5d; A-4 item 1).
                Some(s0) if chain.is_some() => {
                    let typed = shapes::renumber(&s0.template, |j| j);
                    turn0 = shapes::Turn::of(&typed, network)?;
                    stored_otherwise
                        .extend(stored_block(&typed, 0, &specs, turn0.as_ref()).map(|b| (0, b)));
                    (shapes::canonical_order(&typed), s0.preset)
                }
                Some(s0) => (s0.template.clone(), s0.preset),
                None => template_text(a)?,
            };
            let t = template::parse_template(&text, TemplateKeys::Synthetic, network)
                .map_err(template_failure(
                    &text,
                    "not a template",
                    "a template is a descriptor such as wsh(multi(2,@0,@1,@2)), or give --scheme NAME",
                ))?;
            (t, preset)
        }
    };
    // Spec §3 *Shapes*: shape 0 uses exactly `@0 … @(n₀−1)`, in md1's order
    // of first occurrence; only an addendum writes shape 0's mapping
    // (`header.rs`), so a successor's block 0 typed in card seats in any
    // other order is refused, never minted with its seats permuted.
    if chain.as_ref().is_some_and(|c| c.shape0_mapping.is_none())
        && t.typed_to_stored.iter().any(|(j, i)| *j != u32::from(*i))
    {
        let mut order: Vec<(u8, u32)> = t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
        order.sort_unstable();
        return Err(Failure::invalid(format!(
            "`--shapes` block 0 is the new card's shape 0, which must use exactly @0 … @{} in order of first occurrence (§3 *Shapes*); this block reads {}: put first a block whose seats occur in that order, in card seats (a first card's shape 0 as `create` printed it \"in the stored numbering\"), or, when no shape you keep does, start a new seed set (a successor never renumbers seats)",
            t.descriptor.n - 1,
            order
                .iter()
                .map(|(_, j)| format!("@{j}"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    // On a chain run every `@<i>` of `--keys`, `--word1`, `--replace` and
    // `--accept-typed-letter` is a card seat (spec §5d L20597-20599): the
    // identity numbering over the new card's seats.
    let mut nb = match &chain {
        Some(ch) => Numbering::new((0..ch.m).map(|c| (u32::from(c), c)).collect()),
        None => Numbering::new(t.typed_to_stored.clone()),
    };
    // Spec §3 *Shapes*: on a first card a later block's `@j` is read by
    // block 0's numbering, so a `--shapes` file of two or more blocks whose
    // block 0 is not `@0 … @(n₀−1)` in order of first occurrence is
    // refused; a one-block file is renumbered by first occurrence.
    if chain.is_none()
        && specs.len() > 1
        && t.typed_to_stored.iter().any(|(j, i)| *j != u32::from(*i))
    {
        let mut order: Vec<(u8, u32)> = t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
        order.sort_unstable();
        return Err(Failure::invalid(format!(
            "`--shapes` block 0 is the card's shape 0, which must use exactly @0 … @{n} in order of first occurrence when later blocks follow (§3 *Shapes*); this block reads {}: number the seats again so that block 0 reads @0 … @{n} in that order, and give every later block and every `@j` of the command (`--keys`, `--round`, `--word1`, `--hot`, `--accept-typed-letter`) the same number for the same seat; if you gave `--seat-map`, put its letters in the new order, seat @0's first",
            order
                .iter()
                .map(|(_, j)| format!("@{j}"))
                .collect::<Vec<_>>()
                .join(", "),
            n = t.descriptor.n - 1,
        )));
    }
    // The later shapes (spec §3 *Shapes*): each template in card seats,
    // written in rules 4 and 9's order, its own `@j` numbered by first
    // occurrence; `mapping[j]` its card seat. The numbering covers every
    // card seat: shape 0's own, then the later shapes' as typed.
    let mut more: Vec<MoreShape> = Vec::new();
    for (k, spec) in specs.iter().enumerate().skip(1) {
        let typed = shapes::later_typed_text(&spec.template, &nb.typed_to_stored);
        let text = shapes::canonical_order(&typed);
        let turn = shapes::Turn::of(&typed, network)?;
        stored_otherwise.extend(stored_block(&typed, k, &specs, turn.as_ref()).map(|b| (k, b)));
        let tk = template::parse_template(&text, TemplateKeys::Synthetic, network).map_err(
            template_failure(
                &text,
                "not a template",
                "a template is a descriptor such as wsh(multi(2,@0,@1,@2))",
            ),
        )?;
        let mut mapping = vec![0u8; tk.typed_to_stored.len()];
        for (card_seat, local) in &tk.typed_to_stored {
            mapping[usize::from(*local)] = *card_seat as u8;
        }
        more.push(MoreShape {
            k,
            turn,
            spec: spec.clone(),
            walk: unit_walk(&tk.descriptor)?,
            template: tk,
            mapping,
        });
    }
    if !more.is_empty() {
        let used: Vec<u8> = more
            .iter()
            .flat_map(|x| x.mapping.iter().copied())
            .collect();
        nb = Numbering::new(shapes::extend_first_numbering(&nb.typed_to_stored, &used));
    }
    let nb = nb;
    *nbx = Some(nb.clone());
    let walk = unit_walk(&t.descriptor)?;
    // Spec §5a *A bare `sh()` holds only what Core parses there*: a template
    // whose bare `sh()` body is not a plain `pk`, `pkh`, `multi` or
    // `sortedmulti`, refused with no override (build readings of PRs 48 and
    // 49, item 10).
    if mr_codec::eval::bare_sh_refused(&t.descriptor.tree) {
        return Err(mr_codec::Error::BareShTemplate {
            upgrade: up.is_some(),
        }
        .into());
    }
    let stored_text = describe::template_text(&walk);
    if up.is_some() {
        r.line(format!("md1 card, in the stored numbering: {stored_text}"));
    } else if let Some(name) = preset {
        // Spec §7 `create`: before anything else.
        r.line(format!(
            "template preset {name}, in the stored numbering: {stored_text}"
        ));
        r.lines(preset_notes(name));
    } else {
        r.line(format!("template, in the stored numbering: {stored_text}"));
        if !nb.is_identity() {
            let v: Vec<String> = nb
                .stored_to_typed
                .iter()
                .map(|(i, j)| format!("stored @{i} = typed @{j}"))
                .collect();
            r.line(format!("numbering: {}", v.join(", ")));
        }
    }
    for (k, stored) in &stored_otherwise {
        let turn = match k {
            0 => turn0.as_ref(),
            k => more
                .iter()
                .find(|x| x.k == *k)
                .and_then(|x| x.turn.as_ref()),
        };
        r.line(shapes::stored_line(*k, stored, turn));
    }
    if !stored_otherwise.is_empty() {
        shapes_text = shapes_text.map(|t| shapes::stored_file(&t, &stored_otherwise));
    }
    // Spec §5a "No bare `0` or `1`" (§9 Q46; spec PR 40 (1)): a template
    // constant that stays bare in the printed text, which Coldcard's parser
    // refuses, once per constant in pre-order; never on `t:`, `l:`, `u:` or
    // `and_n`.
    for w in describe::bare_constant_warnings(&walk) {
        r.warn_each(w);
    }

    // The mandatory arguments.
    // A missing tip is a missing input (exit 2), as the parser makes it in
    // `member`, `current` and `address`, where the flags are required
    // (errata E51 "fix-list Minors and Nits": added to spec L8596's closed
    // list); checked here, after the mainnet and template refusals.
    let (Some(height), Some(time)) = (a.height, a.time) else {
        return Err(Failure::invalid(format!(
            "{verb} needs the tip: --height H --time T (the tool never reads the machine's clock; they are `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`)"
        )));
    };
    let tip = Tip {
        height: i64::from(height),
        time: i64::from(time),
    };
    if a.sibling.is_empty() && a.bundle_card.is_empty() && !a.no_other_cards_on_these_paths {
        return Err(Failure::usage(
            "the sibling question is mandatory: pass every existing mr1 or md1 card of yours on these origin paths with --sibling CARD, or attest there is none with --no-other-cards-on-these-paths",
        ));
    }
    if a.role.is_empty() {
        return Err(Failure::usage(format!(
            "{verb} needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper"
        )));
    }
    // A name is a free label printed on stdout: one that is key-shaped, or
    // over 5 words or 40 characters, or with a word over 12 characters, is
    // refused, unechoed, before any question on stdin (review M13a r4
    // r4-m-1, r7 r7-m-1, r8 r8-m-1); one it takes is
    // public from here on, and a refusal may quote it. The rest of the
    // value is named by position when it does not parse (errata E47).
    let mut roles = Vec::with_capacity(a.role.len());
    for (k, s) in a.role.iter().enumerate() {
        let what = crate::app::common::nth("--role", k + 1);
        let name = s.split_once('=').map_or(s.as_str(), |(n, _)| n);
        if let Some(why) = crate::app::common::label_secret(name) {
            return Err(Failure::invalid(format!(
                "{what}: the name {why}; a name is a free label, printed on the kits: give another"
            )));
        }
        roles.push(mr_codec::kits::parse_role(s).map_err(|e| match &e {
            mr_codec::Error::RoleGrammar { .. } => Failure::invalid(format!(
                "{what}: {}; write `--role NAME=ROLE[:LETTERS]`",
                role_why(s)
            )),
            _ => Failure::from(e),
        })?);
    }
    // Each heir role's card mode (spec §5c *Heir card modes*), checked with
    // `--role`'s values, before any question on stdin (§7 "Order of the
    // run"): every heir no value names is sealed.
    let heir_modes = mr_codec::kits::heir_card_modes(&a.heir_card, &roles)?;
    let closed_heirs = roles.iter().any(|r| {
        r.role.is_heir_kind()
            && heir_modes
                .get(&r.name)
                .is_none_or(mr_codec::kits::CardMode::closed)
    });
    let sealed_heir = roles.iter().any(|r| {
        r.role.is_heir_kind()
            && heir_modes
                .get(&r.name)
                .is_none_or(|m| *m == mr_codec::kits::CardMode::Sealed)
    });
    let executor_heir = roles.iter().any(|r| {
        r.role.is_heir_kind()
            && heir_modes
                .get(&r.name)
                .is_some_and(|m| m.executor().is_some())
    });

    // The given cards (`--sibling`, `--bundle-card`, each with its
    // `--sibling-keys`). `upgrade` sets aside the md1 it upgrades once every
    // seat's key is known (below).
    // A chain run read them in `chainrun` (spec §5d step 2).
    let mut given = match chain.as_mut() {
        Some(ch) => std::mem::take(&mut ch.given),
        None => sibling::read_all(a, network, r)?,
    };

    // The bundle list, merged and counted before anything is derived
    // (spec §7 `create`, r38 M-4).
    let mut given_entries = Vec::new();
    for g in given.iter().filter(|g| g.flag == "--bundle-card") {
        given_entries.push((format!("`--bundle-card` {}", g.name), g.entry));
    }
    for (k, t) in a.bundle_account.iter().enumerate() {
        let e = kitrun::parse_account(k + 1, t)?;
        given_entries.push((
            format!("`--bundle-account {}`", kitrun::account_text(&e)),
            e,
        ));
    }
    // `upgrade`: an md1 given as `--bundle-card` that may be the md1 being
    // upgraded is counted once the set-aside has decided (review M13b r2
    // m-1).
    let uncounted: Vec<header::BundleEntry> = match up {
        Some(u) => given
            .iter()
            .filter(|g| {
                g.flag == "--bundle-card"
                    && sibling::may_be_upgraded_md1(g, &u.md1.descriptor, &u.md1.paths)
            })
            .map(|g| g.entry)
            .collect(),
        None => Vec::new(),
    };
    let (bundle, merge_notes) = kitrun::merge(given_entries, a.hot_child.is_some(), &uncounted)?;
    // A successor takes its predecessor's bundle list (spec §5d *A room
    // successor's card-wide fields*; a carry-over changes no other field);
    // `--bundle-card` and `--bundle-account` are refused with `--supersedes`.
    let bundle: Vec<header::BundleEntry> = match &chain {
        Some(ch) if ch.kind != chainrun::Kind::Addendum => {
            let mut list = ch.cards[0].card.header.bundle.clone().unwrap_or_default();
            // Every outcome but `Kept` leaves the predecessor's hot entry out:
            // the new child's (or the same child's) is pushed back by the hot
            // run, and a dropped hot seat has none (plan H5).
            if let Some(hc) = ch
                .hot
                .as_ref()
                .filter(|hc| !matches!(hc.outcome, hotrun::SuccessorHot::Kept))
            {
                list.retain(|e| {
                    !matches!(e, header::BundleEntry::Account {
                        seed: header::AccountSeed::Letter { letter, child: Some(c) },
                        ..
                    } if *letter == hc.entry.parent
                        && c.length == hc.entry.length
                        && u32::from(c.index) == hc.entry.index)
                });
            }
            list
        }
        _ => bundle,
    };

    // The tip (spec §7: its line before any deadline verdict).
    let v = tip::check_tip(network, tip, TipMode::Refuse)?;
    let mut tip_lines = tip::accept_tip_given(v.apply(a.accept_tip)?, a.accept_tip).into_iter();
    if let Some(first) = tip_lines.next() {
        r.line(first);
    }
    for l in tip_lines {
        r.warn(l);
    }

    // The hot child's request and seat (spec §7 `create`): parsed first;
    // the parent, role and hot-seat checks follow once the seeds are read.
    // A successor's hot seat and request come from step 9's outcome (plan
    // H5): `Kept` plans no child, `Dropped` is today's cheap wallet only.
    let chain_hot: Option<chainrun::ChainHot> = chain.as_ref().and_then(|c| c.hot.clone());
    let hot_req = match chain_hot.as_ref().map(|h| h.outcome) {
        Some(hotrun::SuccessorHot::Kept) => None,
        _ => a
            .hot_child
            .as_deref()
            .map(hotrun::parse_hot_child)
            .transpose()?,
    };
    let hot_seat = match (&chain_hot, &a.hot) {
        (Some(h), _) => (!matches!(h.outcome, hotrun::SuccessorHot::Dropped)).then_some(h.h),
        (None, Some(j)) => Some(nb.stored("--hot", "`--hot`", j)?),
        (None, None) => None,
    };
    // The shapes that use each card seat (shape 0: its own `@0 … @(n₀−1)`,
    // on an addendum its written mapping).
    let n0 = t.descriptor.n;
    let shape0_seats: Vec<u8> = match chain.as_ref().and_then(|c| c.shape0_mapping.clone()) {
        Some(m) => m,
        None => (0..n0).collect(),
    };
    let uses = |c: u8| -> Vec<usize> {
        std::iter::once(0)
            .filter(|_| shape0_seats.contains(&c))
            .chain(more.iter().filter(|x| x.mapping.contains(&c)).map(|x| x.k))
            .collect()
    };
    // T13 (spec §7 `create`, among the shape checks): the hot seat is in
    // exactly one shape.
    if let Some(h) = hot_seat {
        if let [j, k, ..] = uses(h)[..] {
            return Err(mr_codec::Error::HotSeatTwoShapes { seat: h, j, k }.into());
        }
    }
    // The shape that holds the hot seat, and its own `@j` there.
    let hot_shape: Option<(usize, u8)> = hot_seat.and_then(|h| {
        more.iter().find_map(|x| {
            x.mapping
                .iter()
                .position(|c| *c == h)
                .map(|j| (x.k, j as u8))
        })
    });

    // The keys, rounds and paths (a seat-key line given as a key names its
    // typed number on a `create` run, its stored one on `upgrade`'s).
    // A run with `--no-fingerprints` mints a card whose seat-key lines
    // carry none: such a line given as a key takes 00000000; on any other
    // run a line without its fingerprint is refused as cut (journeys r7
    // R7-8).
    // A chain run reads its keys once, in `chainrun` (spec §5d step 8).
    let keys = match chain.as_mut().and_then(|c| c.keys.take()) {
        Some(k) => k,
        None if !fps_on => a.keys.read_no_fingerprints(up.is_none(), r)?,
        None if up.is_none() => a.keys.read_typed(r)?,
        None => a.keys.read(r)?,
    };
    let mut deferred = Deferred::default();
    let (rounds, (cold_inputs, hot_key, plate_lead)) = match up {
        Some(u) => {
            let (mut k, h) = uprun::seat_keys(
                &keys,
                u,
                network,
                hot_seat,
                !a.no_fingerprints,
                !a.seeds.seeds.is_empty(),
            )?;
            // The hot seat's follows once its child is known, below.
            for (i, k) in (0u8..).zip(&mut k) {
                let (Some(k), Some(x)) = (k, u.md1.keyed_xpub(i)) else {
                    continue;
                };
                let from = k.label();
                md1_parent(r, i, &x, &from, &mut k.xpub);
            }
            upgrade_other_network(
                other_network_seats(&k, hot_seat, h.as_ref(), network, |i| format!("seat @{i}")),
                &a.hot_key,
                raw.and_then(|x| x.witness_descriptor.as_deref()),
                network,
            )?;
            (u.rounds(), (k, h, None))
        }
        None => {
            // A chain run's rounds are computed by `chainrun` (spec §5d).
            let rounds = match &chain {
                Some(ch) => ch.rounds.clone(),
                None => rounds(a, &nb)?,
            };
            // A carry-over's kept hot seat takes a key as a cold seat does
            // (plan H5, `Kept`): the hot device's record at its path.
            let kept_hot = matches!(
                chain_hot.as_ref().map(|h| h.outcome),
                Some(hotrun::SuccessorHot::Kept)
            );
            let k = seat_keys(
                &keys,
                &nb,
                &rounds,
                network,
                hot_seat.filter(|_| !kept_hot),
                !a.seeds.seeds.is_empty() || chain.as_ref().is_some_and(|c| c.seed_set.is_some()),
                root_mode.then_some(&mut deferred),
                chain.as_ref(),
            )?;
            for (i, (entry, d)) in chain.iter().flat_map(|c| &c.keyed) {
                if let Some(Some(k)) = k.0.get(usize::from(*i)) {
                    if plates::parents_differ(&k.xpub, entry) {
                        r.warn(plates::two_parents_text(
                            *i,
                            &k.label(),
                            &k.xpub,
                            &format!("card {d}"),
                            entry,
                        ));
                    }
                }
            }
            (rounds, k)
        }
    };

    // `--compromised` and `--hot-on` values that name no given card, or a
    // card's digest, are refused before derivation. Standard input passphrases may already be collected
    // (errata E56 "Nits batch B"; journey J6 F6).
    if a.hot_child.is_some()
        && !(a.compromised.is_empty() && a.hot_on.is_empty() && a.accept_disproved_card.is_empty())
    {
        let h = hotrun::history(a, &given, &chainrun::chain_givens(&chain))?;
        mr_codec::history::check_flag_ids(&h, hot_seat.is_some()).map_err(Failure::from)?;
    }

    // The seeds (spec §1a, §5c): writer mode.
    // A chain run read them once, in `chainrun` (spec §5d step 8).
    let mut seed_set = match chain.as_mut().map(|c| c.seed_set.take()) {
        Some(set) => set,
        None => seedrun::read(a, r)?,
    };

    // The letters' inputs (spec §5c), read with the seeds and before the
    // refusal of keys at their typed numbers' paths, whose lines show each
    // seed-named key's tie and let none decide a seat (spec PR 64 item (1),
    // §7 `create`'s order of the run; errata E58 Part A review r1 and r2
    // folds).
    let n = cold_inputs.len();
    // A chain run's kept seats (J1 plan D-AS5): the typed-letter rule skips
    // them.
    let mut chain_kept: BTreeSet<u8> = chain.as_ref().map_or_else(BTreeSet::new, |ch| {
        ch.kept_letters
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.map(|_| i as u8))
            .collect()
    });
    // With the plate refusal pending, `cold_inputs` is partial: the map
    // has one letter per seat of the template.
    let seats_n = if plate_lead.is_some() {
        nb.stored_to_typed.len()
    } else {
        n
    };
    let mut map = match &chain {
        // A chain run's kept seats' letters (a card given fixes them); a new
        // seat's comes from its `--word1` or its seed (spec §5d step 8).
        // A successor's replaced seats take the run's letter where it gives
        // one, so a kept seat after a replaced one keeps its place.
        Some(ch) => {
            let kept: Vec<u8> = ch
                .kept_letters
                .iter()
                .enumerate()
                .map_while(|(i, l)| l.or_else(|| ch.new_letters.get(&(i as u8)).copied()))
                .collect();
            (!kept.is_empty()).then_some(kept)
        }
        None => a
            .seat_map
            .as_deref()
            .map(|m| seat_map(m, seats_n, hot_seat))
            .transpose()?,
    };
    let mut word1 = BTreeMap::new();
    for (k, w) in a.word1.iter().enumerate() {
        let what = crate::app::common::nth("--word1", k + 1);
        let (j, word) = w
            .trim()
            .split_once('=')
            .ok_or_else(|| Failure::invalid(format!("{what}: expected @j=WORD")))?;
        let i = nb.stored("--word1", &what, j)?;
        if word1.insert(i, word.trim().to_owned()).is_some() {
            return Err(Failure::usage(format!(
                "`--word1 @{}=` is given twice: give each seat's word once",
                nb.stored_to_typed[&i]
            )));
        }
    }

    // Keys at their typed numbers' paths: refused now, once the seeds and
    // the letters' inputs are read (a `--word1` word refused first, as
    // before), so that a seed-named key's line names its seed (spec §4;
    // errata E58 Part A: R8-1; spec fold "Seat advice simplified").
    if let Some(pl) = plate_lead {
        for (i, w) in &word1 {
            mr_codec::seeds::word1_letter(nb.stored_to_typed[i], w)?;
        }
        return Err(pl.refusal(seed_set.as_ref()));
    }

    // Root mode (spec §7 `create` *Root mode: order of the run*): per root its
    // lines, the root-only refusals and its passphrase; T5; the mask checks;
    // the chain; the "has no key" refusal; T20r per root, else T20c; the
    // root children as seeds.
    let mut roots: Vec<rootrun::RootRun> = Vec::new();
    let mut seat_child: BTreeMap<u8, (usize, char)> = BTreeMap::new();
    if root_mode {
        let seat_letters = map.as_deref().unwrap_or_default();
        roots = match record {
            // `--root-record`: no prompt, no root, no root passphrase (§14.4).
            Some(file) => rootrun::record_roots(file, a, io)?,
            None => rootrun::read_roots(a, network, io)?,
        };
        let key_list: Vec<(u8, &KeyInput)> = cold_inputs
            .iter()
            .enumerate()
            .filter_map(|(i, k)| k.as_ref().map(|k| (i as u8, k)))
            .chain(hot_seat.zip(hot_key.as_ref()))
            .collect();
        // T5 over every card given, the chain cards included (spec §5e *It
        // is that root's first card*).
        rootrun::t5(
            &roots,
            &key_list,
            &chainrun::chain_givens(&chain),
            &given,
            network,
        )?;
        rootrun::mask_checks(
            &mut roots,
            seat_letters,
            hot_seat,
            &roles,
            seed_set.as_ref(),
            network,
            io,
        )?;
        let seed_letters = rootrun::seed_letters(seed_set.as_ref());
        // The seat to root map (W-14 stage 3, spec 4.3 item 4), right after
        // the children.
        rootrun::assign_seats(
            &mut roots,
            seat_letters,
            hot_seat,
            &cold_inputs,
            seed_set.as_ref(),
            network,
        );
        // AT80's deferred form, after the map (spec §5e *The new-root form*;
        // W-14 stage 3, 4.3 item 9): a new root's hot parent `@<p>` that is
        // not root-made, unless `@<p>` has no key and a plate names `<P'>`
        // (the has-no-key refusal, with its root tail, then refuses).
        if let Some(h) = chain_hot.as_ref() {
            if let (Some(text), Some(q), Some(p)) = (&h.at80_deferred, h.p_new, h.p_seat) {
                let made = roots.iter().any(|r| r.made_seats().contains(&p));
                let keyless_named = cold_inputs.get(usize::from(p)).is_some_and(Option::is_none)
                    && roots.iter().any(|r| r.lists(q));
                if !made && !keyless_named {
                    return Err(Failure::invalid(text.clone()));
                }
            }
        }
        // T10, right after the chain (spec §5e *T10*; §7 `create` *Root
        // mode: order of the run*), before the "has no key" refusal.
        rootrun::t10(&roots, &chainrun::chain_givens(&chain), &given)?;
        if let Some(text) = deferred.no_keys.take() {
            return Err(Failure::invalid(text));
        }
        if let Some((j, i, path)) = deferred.seats.first() {
            let l = seat_letters[usize::from(*i)];
            // The expected-seat test without "keyed" (W-14 stage 3, 3.3): the
            // lowest-numbered root whose plate names the letter, unless a
            // role, or a `--seeds` seed, excludes it.
            let record_tail = record.map(|f| {
                let letter = letter_char(l);
                let holds = f.has_record(letter, *j);
                mr_codec::error::rr_has_no_key_tail(&f.path, u32::from(*i), letter, holds)
            });
            let tail = match roots.iter().find(|r| {
                rootrun::expected_seats(
                    &roots,
                    r.n,
                    seat_letters,
                    hot_seat,
                    &|s| s == *i,
                    &roles,
                    &seed_letters,
                )
                .contains(i)
            }) {
                Some(_) if record_tail.is_some() => record_tail.unwrap_or_default(),
                Some(r) => mr_codec::error::has_no_key_root_tail(
                    &network.to_string(),
                    r.n,
                    letter_char(l),
                    path,
                ),
                None => "`mr` never generates a seed".to_owned(),
            };
            return Err(Failure::invalid(no_key_text(
                &typed_stored(*j, *i),
                *j,
                path,
                &tail,
            )));
        }
        match record {
            // The record check, in place of T20r / T20c (§14.5), then the
            // hot search refusal ST-RR-19 (§14.4).
            Some(file) => {
                rootrun::record_check(
                    file,
                    &roots,
                    seat_letters,
                    hot_seat,
                    &cold_inputs,
                    &|i| nb.stored_to_typed.get(&i).copied().unwrap_or(u32::from(i)),
                    &roles,
                    &seed_letters,
                )?;
                rootrun::hot_search_check(file, a)?;
            }
            None => rootrun::signer_check(
                &roots,
                seat_letters,
                hot_seat,
                &cold_inputs,
                &roles,
                &seed_letters,
                network,
            )?,
        }
        // G5, G6 and G11 (4.3 item 6), then the no-seat refusal.
        rootrun::grown_guards(&roots, seat_letters, &roles, a.accept_grown_cosigner, io)?;
        // The no-seat refusal, after all key matching (4.3 item 7).
        rootrun::no_seat_refusal(&roots)?;
        seat_child = rootrun::seat_children(&roots, seat_letters);
        if record.is_none() {
            seed_set = Some(rootrun::join_seed_set(&roots, seed_set.take()));
        } else {
            // A record run holds no child seed (§14.4: K36 is not done), but
            // the hand-back checked every root child's letter: its seats are
            // not "typed, not checked against a seed", and the run has seeds
            // as a `--root -` run does (no "seat map unverified" line).
            chain_kept.extend(roots.iter().flat_map(|r| r.made_seats().iter().copied()));
            seed_set.get_or_insert_with(|| mr_codec::seeds::SeedSet {
                seeds: Vec::new(),
                prints: zeroize::Zeroizing::new(Vec::new()),
            });
        }
    }
    let root_made = rootrun::root_made(&roots);
    // AT4's <chain cards> (empty on a first card): a new-root successor's
    // `mr verify` lines end with them (spec §5e *It is that root's first
    // card*), T20's and the heir plate checks.
    let chain_strings = chainrun::chain_strings(&chain);

    // The template's own refusals (the epoch axis, horizon and table, the
    // guardrails and the spending cost) depend on no answer on stdin, so
    // they come before the hot child's questions (review M13a r2 r2-n-3).
    // The epoch axis (a `--shapes` run: each block's).
    let block_axis = |preset: Option<&str>, db: Option<u32>, ds, ah, at| EpochAxis {
        delta_height: db.or(preset.map(|_| guard::SUGGESTED_DELTA_BLOCKS)),
        delta_time: ds,
        anchor_height: ah,
        anchor_time: at,
    };
    let axis = match spec0 {
        Some(x) => block_axis(
            x.preset,
            x.delta_blocks,
            x.delta_seconds,
            x.anchor_height,
            x.anchor_time,
        ),
        None => block_axis(
            preset,
            a.delta_blocks,
            a.delta_seconds,
            a.anchor_height,
            a.anchor_time,
        ),
    };
    let more_axes: Vec<EpochAxis> = more
        .iter()
        .map(|x| {
            block_axis(
                x.spec.preset,
                x.spec.delta_blocks,
                x.spec.delta_seconds,
                x.spec.anchor_height,
                x.spec.anchor_time,
            )
        })
        .collect();
    for (w, ax) in
        std::iter::once((&walk, &axis)).chain(more.iter().map(|x| &x.walk).zip(&more_axes))
    {
        axis_presence(w, ax)?;
        if ax.delta_time.is_some() && tip.time > MAX_ABSOLUTE_LOCKTIME {
            return Err(Failure::invalid(format!(
                "a time delta at tip time {}, past 0x7FFF_FFFF (2038-01-19): every time lock of this set would be before the tip, since time locks end 2038-01-19 (§5); use a height delta",
                fmt_int(i128::from(tip.time))
            )));
        }
    }
    let any_axis = axis.has_axis() || more_axes.iter().any(EpochAxis::has_axis);
    let horizon = match &chain {
        // An addendum's horizon is its set's, a copy of its parent's, whether
        // or not its shapes have an epoch axis (spec §3 *Horizon*, §5d; owner
        // ruling 2026-10-15, J1 plan Q3).
        Some(ch) if ch.kind == chainrun::Kind::Addendum => ch.cards[0].card.header.horizon,
        // A successor without `--horizon` takes its predecessor's horizon
        // (spec §5d: a carry-over changes no other field; a room successor
        // takes the predecessor's horizon), whatever its own shapes' epoch
        // axis, and its guardrails and printed lines read it (spec §3
        // *Horizon*, §6: "the card's horizon field when present"; J1 plan
        // Q16 = A1 and B3).
        Some(ch) if a.horizon.is_none() => ch.cards[0].card.header.horizon,
        _ => match a.horizon {
            None => None,
            Some(y) if y < u32::from(header::HORIZON_MIN) => {
                return Err(Failure::invalid(format!(
                    "`--horizon {y}`: the horizon is at least 11 years; 10 is the default and is written by omitting the field, and no card sets a horizon below it (§3)"
                )));
            }
            Some(y) if y > 63 => {
                return Err(Failure::invalid(format!(
                    "`--horizon {y}`: the horizon field holds 11 … 63 years (§3)"
                )));
            }
            // A first card's refusal only: a room successor's `--horizon` is
            // taken whatever its shapes' epoch axis (spec §3 *Horizon*; J1
            // plan Q16 = B3).
            Some(_) if !any_axis && chain.is_none() => {
                return Err(Failure::invalid(
                    "`--horizon`: this card has no epoch axis, so no e_hi to move (§3)",
                ));
            }
            Some(y) => Some(y as u8),
        },
    };
    let horizon_years = horizon.map_or(guard::DEFAULT_HORIZON_YEARS, u32::from);

    // The slot table (spec §5b, §6: P refusals, no override).
    let (rows, source, row_lines) = match spec0 {
        Some(x) => slots_of(&x.slots, &walk, turn0.as_ref(), verb)?,
        None => table_rows(a, &walk, verb)?,
    };
    // A table of 100 operations or more can take a while to check: say so
    // at once, before the silence (errata E53 M-z; J2 N7).
    if rows.len() * walk.units.len() >= 100 {
        io.stderr_line(&format!(
            "checking the slot table: {} rows of {} operations ({} in all); a large table can take a while",
            rows.len(),
            walk.units.len(),
            rows.len() * walk.units.len()
        ));
    }
    // A refusal of a row names its `--slots` file line beside the slot
    // (errata E53 nit; J1 N13, J2 N6).
    let at_line = |f: Failure| Failure {
        message: slots_lines(&f.message, &row_lines),
        ..f
    };
    let ctx = Ctx {
        tip,
        lead: mr_codec::eval::Lead::from_days(a.min_lead),
        verb: if up.is_some() {
            Verb::Upgrade
        } else {
            Verb::Create
        },
        horizon_years,
        check_all_epochs: a.check_all_epochs,
    };
    let (table, s_count) = guard::writer_policy(&walk, axis, rows.clone(), &ctx)
        .map_err(|e| at_line(Failure::from(e)))?;
    let expanded = mr_codec::rows::resolve(&table, s_count, &walk.units)
        .map_err(|e| at_line(Failure::from(e)))?;
    for (k, dflag) in [
        (AbsKind::Height, "--delta-blocks"),
        (AbsKind::Time, "--delta-seconds"),
    ] {
        let given = match k {
            AbsKind::Height => axis.delta_height.is_some(),
            AbsKind::Time => axis.delta_time.is_some(),
        };
        let epochs = spec0.map_or(a.epochs, |x| x.epochs);
        if given && !epochs && !kind_used(&walk, axis, &expanded, k) {
            return Err(Failure::invalid(format!(
                "`{dflag}`: no slot of this table has a {} after(), so the delta is used by no slot, a likely mistake; `--epochs` admits it (anchor-only epochs, §4)",
                k.as_str()
            )));
        }
    }
    // Spec §3 *Shapes* (plan D8): `create` reserves room for later shapes,
    // spec §5d, 16 slots by default; `upgrade` none. Members at e ≥ 1 sit at
    // c = 2·(S_total·e + s), S_total = S + room.
    let room = a.room.unwrap_or(if up.is_none() {
        mr_codec::layout::CREATE_ROOM
    } else {
        0
    });
    // The later shapes' tables, as shape 0's (spec §6 *Per shape*).
    let mut built: Vec<MoreBuilt> = Vec::with_capacity(more.len());
    for (x, ax) in more.iter().zip(&more_axes) {
        let (rows, source, _) = slots_of(&x.spec.slots, &x.walk, x.turn.as_ref(), verb)?;
        let (table, s_count) = guard::writer_policy(&x.walk, *ax, rows.clone(), &ctx)?;
        let expanded = mr_codec::rows::resolve(&table, s_count, &x.walk.units)?;
        for (k, dflag) in [
            (AbsKind::Height, "--delta-blocks"),
            (AbsKind::Time, "--delta-seconds"),
        ] {
            let given = match k {
                AbsKind::Height => ax.delta_height.is_some(),
                AbsKind::Time => ax.delta_time.is_some(),
            };
            if given && !x.spec.epochs && !kind_used(&x.walk, *ax, &expanded, k) {
                return Err(Failure::invalid(format!(
                    "`{dflag}`: no slot of this table has a {} after(), so the delta is used by no slot, a likely mistake; `--epochs` admits it (anchor-only epochs, §4)",
                    k.as_str()
                )));
            }
        }
        built.push(MoreBuilt {
            axis: *ax,
            rows,
            table,
            s_count,
            expanded,
            source,
        });
    }
    // S_total = Σ S_k + room; shape k's chain base Σ_{j<k} S_j. An addendum's
    // S_total is its parent's (room = S_total − Σ S_k) and its chain bases
    // start at σ_base (spec §5d: σ = σ_base + Σ_{j<k} S_j + s).
    let sum_s = u16::from(s_count) + built.iter().map(|b| u16::from(b.s_count)).sum::<u16>();
    let (room, s_total, base0) = match &chain {
        // A later card keeps its chain's layout (spec §3 *Shapes*, §5d): a
        // carry-over successor its predecessor's S_total from 0, an addendum
        // its parent's with its shapes from σ_base on; a room successor
        // lays out a new set of its own.
        Some(ch) if ch.kind != chainrun::Kind::Room => {
            let sigma = match ch.link {
                header::CardLink::Addendum { sigma_base, .. } => u16::from(sigma_base),
                _ => 0,
            };
            (ch.s_total.saturating_sub(sum_s), ch.s_total, sigma)
        }
        _ => (room, sum_s + room, 0),
    };
    let ev = Evaluator::from_walk(walk.clone(), axis, expanded)
        .map_err(|e| at_line(Failure::from(e)))?
        .with_chain(s_total, base0);
    let mut more_evs: Vec<Evaluator> = Vec::with_capacity(more.len());
    let mut base = base0 + u16::from(s_count);
    for (x, b) in more.iter().zip(&built) {
        more_evs.push(
            Evaluator::from_walk(x.walk.clone(), b.axis, b.expanded.clone())?
                .with_chain(s_total, base),
        );
        base += u16::from(b.s_count);
    }
    // One set-wide e_hi on a set with addenda (spec §7 *Recovery*; owner
    // ruling 2026-10-15, J1 plan Q15): every shape of the parent's set among
    // the chain cards given, and this card's other shapes.
    let (ev, more_evs) = match &chain {
        Some(ch) if ch.kind == chainrun::Kind::Addendum => {
            let given: Vec<Card> = ch.cards.iter().map(|x| x.card.clone()).collect();
            let key = mr_codec::chain::set_key(&given[0]);
            let set = mr_codec::chain::set_shapes(&given, &key)?;
            let own: Vec<Evaluator> = std::iter::once(ev.clone())
                .chain(more_evs.iter().cloned())
                .collect();
            let peers = |k: usize| -> Vec<Evaluator> {
                set.iter()
                    .cloned()
                    .chain(
                        own.iter()
                            .enumerate()
                            .filter(|(j, _)| *j != k)
                            .map(|(_, e)| e.clone()),
                    )
                    .collect()
            };
            let more: Vec<Evaluator> = more_evs
                .iter()
                .enumerate()
                .map(|(j, e)| e.clone().with_set_peers(peers(j + 1)))
                .collect();
            (ev.with_set_peers(peers(0)), more)
        }
        _ => (ev, more_evs),
    };
    let first = ev
        .try_first_receivable_epoch(tip, ctx.lead)?
        .ok_or(mr_codec::Error::NoReceivableEpoch)?;
    // An addendum's receiving-epoch line ends with `--card` for each other
    // card of its set given (spec §5d *`export` on a chain*): the
    // `--addendum-to` card and its own set peers among the chain cards.
    let chain_peers: Vec<Vec<String>> = match &chain {
        Some(ch) if ch.kind == chainrun::Kind::Addendum => {
            let given: Vec<&Card> = ch.cards.iter().map(|x| &x.card).collect();
            std::iter::once(0)
                .chain(mr_codec::chain::set_peers(&given, 0))
                .map(|j| crate::app::common::canonical_card_strings(&ch.cards[j].strings))
                .collect()
        }
        _ => Vec::new(),
    };

    // The guardrails (spec §4, §5, §6), before anything is minted.
    let marks = policy::own_wallet(spec0.map_or(&a.own_wallet, |x| &x.own_wallet), s_count)?;
    // On a card of several shapes the refusals that a flag overrides are kept
    // until every shape is checked, and are one refusal (spec §6 *Per
    // shape*); another refusal after them ends the run with theirs.
    let mut held: Vec<policy::Held> = Vec::new();
    let held_refusal = |held: &[policy::Held]| {
        Failure::refused(policy::held_text(held, &|k, l| match k.checked_sub(1) {
            None => mr_codec::card::in_card_seats(&slots_lines(l, &row_lines), &shape0_seats),
            Some(j) => mr_codec::card::in_card_seats(l, &more[j].mapping),
        }))
    };
    // Shape 0's lines name card seats too: its own `@j` are the card seats,
    // but on an addendum, whose shape 0 writes its mapping (J3 Build impact
    // (14)).
    let mut pol = policy::guards(
        &ev,
        &ctx,
        horizon_years,
        a.consents(),
        marks,
        &nb,
        network,
        printed(0),
        &chain_peers,
        io,
        &mut held,
    )
    .map_err(at_line)
    .map_err(|f| Failure {
        message: mr_codec::card::in_card_seats(&f.message, &shape0_seats),
        ..f
    })
    .map_err(|f| {
        if held.is_empty() {
            f
        } else {
            held_refusal(&held)
        }
    })?;
    for l in pol.lines.iter_mut().chain(pol.warnings.iter_mut()) {
        *l = mr_codec::card::in_card_seats(l, &shape0_seats);
    }
    // Every guardrail per shape, against that shape's own slot 0 (spec §6
    // *Per shape*); a later shape's lines name card seats.
    let mut more_pols: Vec<policy::Policy> = Vec::with_capacity(more.len());
    for ((x, b), mev) in more.iter().zip(&built).zip(&more_evs) {
        let marks = policy::own_wallet(&x.spec.own_wallet, b.s_count).map_err(|f| {
            if held.is_empty() {
                f
            } else {
                held_refusal(&held)
            }
        })?;
        let mut p = policy::guards(
            mev,
            &ctx,
            horizon_years,
            a.consents(),
            marks,
            &nb,
            network,
            printed(x.k),
            &chain_peers,
            io,
            &mut held,
        )
        .map_err(|f| Failure {
            message: mr_codec::card::in_card_seats(&f.message, &x.mapping),
            ..f
        })
        .map_err(|f| {
            if held.is_empty() {
                f
            } else {
                held_refusal(&held)
            }
        })?;
        for l in p.lines.iter_mut().chain(p.warnings.iter_mut()) {
            *l = mr_codec::card::in_card_seats(l, &x.mapping);
        }
        more_pols.push(p);
    }
    if !held.is_empty() {
        return Err(held_refusal(&held));
    }
    // The row consents that no shape needs (on a card of one shape the
    // warning is among shape 0's own).
    let unneeded: Vec<&str> = pol
        .unneeded
        .iter()
        .copied()
        .filter(|f| more_pols.iter().all(|p| p.unneeded.contains(f)))
        .collect();
    // Spending cost (spec §7 `create`, "Spending cost"): a path with no
    // non-malleable satisfaction is refused here.
    // `upgrade` prints no minimum deposit (§6, r21 N2).
    let cost: Vec<String> = policy::cost_lines(&ev, first, a.min_deposit, &nb, up.is_none())?
        .into_iter()
        .map(|l| mr_codec::card::in_card_seats(&l, &shape0_seats))
        .collect();
    let mut more_cost: Vec<Vec<String>> = Vec::with_capacity(more.len());
    let mut more_first: Vec<u64> = Vec::with_capacity(more.len());
    for (x, mev) in more.iter().zip(&more_evs) {
        let first = mev
            .try_first_receivable_epoch(tip, ctx.lead)?
            .ok_or(mr_codec::Error::NoReceivableEpoch)?;
        more_first.push(first);
        more_cost.push(
            policy::cost_lines(mev, first, a.min_deposit, &nb, up.is_none())?
                .into_iter()
                .map(|l| {
                    format!(
                        "shape {}: {}",
                        x.k,
                        mr_codec::card::in_card_seats(&l, &x.mapping)
                    )
                })
                .collect(),
        );
    }

    // A seed nothing names is refused before any question (review JF r2
    // n1); the full check follows once the letters are settled.
    {
        let mut early_letters: Vec<u8> = hotrun::ColdLetters {
            keys: &cold_inputs,
            seeds: seed_set.as_ref(),
            map: map.as_deref(),
            word1: &word1,
            nb: &nb,
            network,
        }
        .letters()
        .into_iter()
        .map(|(_, l)| l)
        .collect();
        early_letters.extend(map.iter().flatten().copied());
        let known_fps: Vec<Fingerprint> = match up {
            Some(u) => (0..n).filter_map(|i| u.md1.fingerprint(i as u8)).collect(),
            None => Vec::new(),
        };
        unnamed_seeds_early(
            seed_set.as_ref(),
            &cold_inputs,
            hot_key.as_ref(),
            &known_fps,
            &early_letters,
            hot_req.map(|(l, _)| l),
            &bundle,
            &roles,
            network,
        )?;
    }

    // The hot child and its history (spec §5c): the parent and role checks,
    // the hot-seat test, the own-card questions, the plan, the device name.
    let mut history = hotrun::history(a, &given, &chainrun::chain_givens(&chain))?;
    // A successor's hot history (plan H5): a new child retires the
    // predecessor's as a `--compromised` card's is; a kept one is `--hot-on`
    // without the floor clauses.
    if let Some(hc) = chain.as_ref().and_then(|c| c.hot.as_ref()) {
        let pred = chain.as_ref().expect("a chain run").cards[0]
            .card
            .set_id()
            .to_hex();
        match hc.outcome {
            hotrun::SuccessorHot::NewChild { .. } => {
                if !history.compromised.contains(&pred) {
                    history.compromised.push(pred);
                }
            }
            hotrun::SuccessorHot::SameChild => {
                history.hot_on = vec![pred.clone()];
                history.successor_keeps = Some(pred);
            }
            _ => {}
        }
    }
    // The letter inputs the record run's pre-pass and the letters below
    // share (spec §5c *The parent's fingerprint*: the pre-pass makes the
    // run's seat-map refusals, not stricter ones; review r1 fold I-1).
    let accept_typed = a
        .accept_typed_letter
        .iter()
        .enumerate()
        .map(|(k, j)| {
            nb.stored(
                "--accept-typed-letter",
                &crate::app::common::nth("--accept-typed-letter", k + 1),
                j,
            )
        })
        .collect::<Result<BTreeSet<u8>, _>>()?;
    // The seats whose fingerprint the md1 declares (the letter refusal's
    // `upgrade` form, spec §5c; spec fold "Seat advice simplified").
    let md1_declared: BTreeSet<u8> = up
        .map(|u| {
            (0..n)
                .filter_map(|i| u8::try_from(i).ok())
                .filter(|&i| u.md1.fingerprint(i).is_some())
                .collect()
        })
        .unwrap_or_default();
    // `upgrade` keeps the md1's keys (errata E52, review r1 fold M-1).
    let md1_keyed: BTreeSet<u8> = up
        .map(|u| {
            (0..n)
                .filter_map(|i| u8::try_from(i).ok())
                .filter(|&i| u.md1.keyed_xpub(i).is_some())
                .collect()
        })
        .unwrap_or_default();
    // Spec §5c: an unconfirmed seat whose seed only sealed or executor-mode
    // heirs hold names the seat-line check.
    let seat_line_letters: BTreeSet<u8> = (0..16u8)
        .filter(|&l| {
            mr_codec::kits::held_only_by_closed_heirs(
                &roles,
                &heir_modes,
                mr_codec::kits::SeedRef::letter(l),
                false,
            )
        })
        .collect();
    let hot_run = match hot_req {
        None => {
            hotrun::no_hot_child(&history)?;
            None
        }
        Some(req) => {
            let cold = hotrun::ColdLetters {
                keys: &cold_inputs,
                seeds: seed_set.as_ref(),
                map: map.as_deref(),
                word1: &word1,
                nb: &nb,
                network,
            };
            let hot_path = match (hot_seat, up) {
                (None, _) => None,
                (Some(i), Some(u)) => Some(u.md1.paths[usize::from(i)].clone()),
                (Some(i), None) => Some(mr_codec::hot::derivation_path(&card::convention_path(
                    i, rounds[&i], network,
                )?)),
            };
            let parent_fp = a
                .hot_parent_fp
                .as_deref()
                .map(mr_codec::hotrecord::parse_parent_fp)
                .transpose()
                .map_err(Failure::invalid)?;
            let record = (!a.hot_record.is_empty()).then(|| hotrun::RecordIn {
                values: &a.hot_record,
                keys: &a.hot_key,
                parent_passphrase: a.hot_parent_passphrase.as_deref() == Some("yes"),
                parent_fp,
            });
            // The record run's pre-pass (spec §5c *The parent's
            // fingerprint*): the seat-map refusals among this card's seats
            // but the hot seat, then each such seat's letter and known
            // fingerprint.
            let prepass = |hot: Option<&KeyInput>| -> Result<Vec<KnownSeat>, Failure> {
                let filler = hot.or_else(|| cold_inputs.iter().flatten().next());
                let mut seats: Vec<CreateSeat> = Vec::with_capacity(n);
                for (i, k) in cold_inputs.iter().enumerate() {
                    let Some(k) = k.as_ref().or(filler) else {
                        return Ok(Vec::new());
                    };
                    seats.push(CreateSeat {
                        path: k.path.clone(),
                        xpub: k.xpub,
                        fingerprint: up
                            .and_then(|u| u.md1.fingerprint(i as u8))
                            .or(k.fingerprint),
                        typed: nb.stored_to_typed[&(i as u8)],
                    });
                }
                let li = LetterInputs {
                    seeds: seed_set.as_ref(),
                    seat_map: map.clone(),
                    word1: word1.clone(),
                    accept_typed: accept_typed.clone(),
                    fingerprints: fps_on,
                    upgrade: up.is_some(),
                    md1_declared: md1_declared.clone(),
                    md1_keyed: md1_keyed.clone(),
                    network,
                    seat_line_letters: seat_line_letters.clone(),
                    record_letters: BTreeMap::new(),
                    skip_seat: hot_seat,
                    chain_kept: chain_kept.clone(),
                };
                // The flag run's rule, with the record's key at the hot
                // seat when the record gives one.
                let rule = || {
                    up.is_some_and(|u| {
                        let all: Option<Vec<KeyInput>> = (0..n)
                            .map(|i| {
                                if Some(i as u8) == hot_seat {
                                    hot.cloned()
                                } else {
                                    cold_inputs[i].clone()
                                }
                            })
                            .collect();
                        uprun::rule_refuses_no_fingerprints(
                            u,
                            &keys,
                            all.as_deref(),
                            hot_seat,
                            network,
                        )
                    })
                };
                let letters = seating::create_letters(&seats, &li)
                    .map_err(|e| no_fp_unlever(letter_follows(e, tlv_follows), &rule))?;
                Ok((0..n)
                    .filter(|&i| Some(i as u8) != hot_seat)
                    .map(|i| KnownSeat {
                        card: None,
                        seat: i as u8,
                        // §7's E47 form in `create`; `upgrade` unchanged
                        // (build readings of PRs 45 and 47, item 18).
                        typed: up.is_none().then(|| nb.stored_to_typed[&(i as u8)]),
                        letter: Some(letters.letters[i]),
                        fingerprint: letters.fingerprints[i]
                            .filter(|f| *f != Fingerprint::default()),
                        md1: up.map(|u| mr_codec::hotrecord::Md1Seat {
                            path: u.md1.paths[i].clone(),
                            key: u.md1.keyed_xpub(i as u8),
                            declared: u.md1.fingerprint(i as u8),
                        }),
                    })
                    .collect())
            };
            let inp = hotrun::HotInput {
                request: req,
                seat: hot_seat,
                hot_path,
                md1_hot_key: up.zip(hot_seat).and_then(|(u, j)| u.md1.keyed_xpub(j)),
                seeds: seed_set.as_ref(),
                keys: &cold_inputs,
                cold_letters: cold.letters(),
                bundle: &bundle,
                chain_taken: chain_hot
                    .as_ref()
                    .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::NewChild { .. }))
                    .map_or_else(Vec::new, |h| h.chain_taken.clone()),
                roles: &roles,
                network,
                upgrade: up.is_some(),
                given: &given,
                record,
                prepass: Some(&prepass),
                seat_walk: hot_shape.map(|(k, j)| (more[k - 1].walk.clone(), j)),
            };
            Some(hotrun::plan(&inp, &mut history, &t, io)?)
        }
    };
    let mut bundle = bundle;
    if let Some(h) = &hot_run {
        bundle.push(hot::hot_entry_parts(
            h.plan.child.parent,
            h.plan.child.length,
            h.plan.child.index,
            h.child_letter(),
        )?);
        // A derived child joins the seed set; a record's has no seed (§9
        // Q43: the hot seat's letter is the record's).
        if let (Some(set), Some(x)) = (seed_set.as_mut(), h.seed()) {
            set.seeds.push(x.clone());
        }
    }

    // Every seat's key: the hot seat's derived from the child.
    let mut inputs: Vec<KeyInput> = Vec::with_capacity(n);
    let mut no_key: BTreeSet<u8> = BTreeSet::new();
    for (i, k) in cold_inputs.iter().enumerate() {
        if let Some(k) = k {
            inputs.push(k.clone());
            continue;
        }
        let i8 = i as u8;
        // An unused parent seat of an addendum has no key; a placeholder
        // stands in, never printed (A-4 item 2).
        if let Some(ch) = chain.as_ref().filter(|c| !c.used.contains(&i8)) {
            no_key.insert(i8);
            inputs.push(chainrun::placeholder_key(
                ch,
                i8,
                rounds[&i8],
                seed_set.as_ref(),
                network,
            )?);
            continue;
        }
        let h = hot_run.as_ref().expect("a hot seat has a hot child");
        let path = match up {
            Some(u) => u.md1.paths[i].clone(),
            None => {
                mr_codec::hot::derivation_path(&card::convention_path(i8, rounds[&i8], network)?)
            }
        };
        let mut xpub = h.key_at(&path, network)?;
        if let Some(u) = up {
            uprun::hot_seat_check(
                u,
                i8,
                h.child_fp(),
                &xpub,
                &h.plan.child,
                h.record.is_some(),
                network,
            )?;
        }
        if let Some(given_key) = &hot_key {
            if given_key.xpub.public_key != xpub.public_key
                || given_key.xpub.chain_code != xpub.chain_code
            {
                // From a record (§9 Q43, r174 M-5): "… in its public record".
                let (at, how) = if h.record.is_some() {
                    ("in its public record", "takes from that record")
                } else {
                    ("at this seat's path", "derives")
                };
                return Err(Failure::invalid(format!(
                    "{}, the hot seat: {} is not the key of hot child {} of seed {} {at}: the hot seat's key is the child's, which `{verb}` {how}; drop its `--keys`",
                    typed_stored(nb.stored_to_typed[&i8], i8),
                    given_key.label(),
                    h.plan.child.child_text(),
                    letter_char(h.plan.child.parent)
                )));
            }
        }
        if let Some(x) = up.and_then(|u| u.md1.keyed_xpub(i8)) {
            md1_parent(r, i8, &x, "the hot child's key", &mut xpub);
        }
        inputs.push(KeyInput {
            position: 0,
            source: mr_codec::plates::KeySource::Record,
            fingerprint: Some(h.child_fp()),
            path,
            xpub,
        });
    }
    let seats: Vec<CreateSeat> = inputs
        .iter()
        .enumerate()
        .map(|(i, k)| CreateSeat {
            path: k.path.clone(),
            xpub: k.xpub,
            // `upgrade`: the md1's declared fingerprint first (§5c (a0)).
            fingerprint: up
                .and_then(|u| u.md1.fingerprint(i as u8))
                .or(k.fingerprint),
            typed: nb.stored_to_typed[&(i as u8)],
        })
        .collect();

    // The `0x00` plate language check against the seats.
    if let Some(set) = &seed_set {
        seedrun::plate_language_check(set, &seats, network)?;
    }

    // The hot seat's `hot` item is the letter the search took (spec §5c
    // *Root mode*, "The hot-seat token is `hot`").
    if let (Some(m), Some(h), Some(hs)) = (map.as_mut(), hot_run.as_ref(), hot_seat) {
        if let Some(slot) = m.get_mut(usize::from(hs)).filter(|l| **l == HOT_LETTER) {
            *slot = h.child_letter();
        }
    }
    // The letters (spec §5c).
    let li = LetterInputs {
        seeds: seed_set.as_ref(),
        seat_map: map,
        word1,
        accept_typed,
        fingerprints: fps_on,
        upgrade: up.is_some(),
        md1_declared,
        md1_keyed,
        network,
        seat_line_letters,
        // A record's hot seat takes the record's letter (§9 Q43).
        record_letters: match (&hot_run, hot_seat) {
            (Some(h), Some(j)) if h.record.is_some() => BTreeMap::from([(j, h.child_letter())]),
            // A carry-over's kept hot child: the predecessor's child letter
            // (plan H5, `Kept`).
            (None, Some(j)) => chain_hot
                .as_ref()
                .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::Kept))
                .map_or_else(BTreeMap::new, |h| BTreeMap::from([(j, h.child_letter)])),
            _ => BTreeMap::new(),
        },
        skip_seat: None,
        chain_kept: chain_kept.clone(),
    };
    // Failures and warnings are mapped once, in `run`.
    let rule = || {
        up.is_some_and(|u| {
            uprun::rule_refuses_no_fingerprints(u, &keys, Some(&inputs), hot_seat, network)
        })
    };
    let letters = seating::create_letters(&seats, &li)
        .map_err(|e| no_fp_unlever(letter_follows(e, tlv_follows), &rule))?;
    // `upgrade`: a given seed that derives a seat's key and disproves the
    // fingerprint the md1 declares there is refused once the letters are
    // known, before any line of the card (spec §5c *A seed that disproves a
    // declared fingerprint*, §7 `upgrade`; spec PR 70 (1)).
    if let Some(u) = up {
        uprun::seed_check(u, &letters.by_seed, hot_seat, &keys, network)?;
    }
    // A needed `--accept-typed-letter` written without "@" is read as the
    // seat, and said so (spec §7 `create`, PR 49 (7), journeys r5 J4 N7):
    // a wrong seat shows. `upgrade` runs here too.
    let mut bare: BTreeSet<u32> = BTreeSet::new();
    for v in &a.accept_typed_letter {
        if v.trim().starts_with('@') {
            continue;
        }
        let Some(j) = typed_j(v) else { continue };
        if nb
            .typed_to_stored
            .get(&j)
            .is_some_and(|i| letters.typed_taken.contains(i))
            && bare.insert(j)
        {
            r.note(format!(
                "note: `--accept-typed-letter {j}` read as @{j}: seat @{j}, not seed {j}"
            ));
        }
    }
    unnamed_seeds(
        seed_set.as_ref(),
        &seats,
        &letters.letters,
        &bundle,
        &roles,
        network,
    )?;
    let mut letter_prints: Vec<String> = letters.prints.iter().map(|p| nb.line(p)).collect();
    // Spec §2 (journeys r4 J7): a record's or plate's `00000000` whose seat
    // a given seed fills is declared with the seed's fingerprint, said in
    // place of the `00000000` warning below; never an md1's declared
    // `00000000` (which `upgrade` keeps) nor the hot seat (r121 M2).
    let md1_declares = up.is_some_and(|u| u.md1.fingerprints.is_some());
    if fps_on && !md1_declares {
        for (i, z) in letters.zero_replaced.iter().enumerate() {
            let Some((n, fp)) = z else { continue };
            if hot_seat == Some(i as u8) {
                continue;
            }
            // A root's child (it has no `--seeds` position): the root form.
            if let (0, Some((root, letter))) = (*n, seat_child.get(&(i as u8))) {
                letter_prints.push(mr_codec::error::zero_replaced_root_child(
                    &nb.seat(i as u8),
                    *root,
                    *letter,
                    &fp.to_string(),
                ));
                continue;
            }
            letter_prints.push(format!(
                "seat {}: the key's fingerprint 00000000 is replaced by seed {n}'s {fp}; mint any mk1 plate of this seat with `mk encode --origin-fingerprint {fp}`, as the `mk encode` lines printed here do, never from the record",
                nb.seat(i as u8)
            ));
        }
    }
    for w in &letters.warnings {
        r.warn(w.clone());
    }
    // `upgrade`: §4's rule on the minted card, over every unkeyed seat, the
    // hot seat's child key included (review M13b I-1), with the
    // fingerprints the card declares (review M13b r2 I-1). `create`'s seats
    // each have their own convention path, so the rule seats every key by
    // path there.
    let card_fps: Vec<Option<Fingerprint>> = (0..seats.len())
        .map(|i| match up {
            Some(u) if u.md1.fingerprints.is_some() => u.md1.fingerprint(i as u8),
            _ if !fps_on => None,
            _ => letters.fingerprints[i],
        })
        .collect();
    if let Some(u) = up {
        uprun::rule_on_card(u, &inputs, &card_fps, hot_seat, a.no_fingerprints, network)?;
    }
    // A fingerprint the seats' own keys and paths disprove (errata E135;
    // `create` E150). A seat a chain run keeps takes the one the card
    // given declares, and an unused one has a placeholder key: not tested.
    let own: Vec<_> = seats
        .iter()
        .zip(&card_fps)
        .enumerate()
        .map(|(i, (s, f))| {
            let f = f.filter(|_| !chain_kept.contains(&(i as u8)));
            (s.path.clone(), s.xpub, f)
        })
        .collect();
    mr_codec::upgrade::check_card_fingerprints(&own)?;
    // The fingerprint each seat's printed lines carry (the role table, its
    // `--keys` records and the `mk encode` lines): the one the card declares,
    // so a plate minted as printed satisfies §4's seating rule on it; an
    // md1's declared fingerprint is kept by `upgrade`, `00000000` included
    // (spec §2 J7, review PR 34/35 r1 I-1). A seat the card declares none
    // for prints its seed's or record's.
    let printed_fps: Vec<Option<Fingerprint>> = (0..seats.len())
        .map(|i| card_fps[i].or(letters.fingerprints[i]))
        .collect();
    // A record's `00000000` counts as a fingerprint (errata E29) and goes
    // into the Fingerprints TLV: said, since no seed matches it later
    // (review M13a m-1).
    if fps_on {
        for (i, f) in letters.fingerprints.iter().enumerate() {
            // Not at a seat an `upgrade`'s md1 declares `00000000` for:
            // the card keeps that value there and a key must carry it (spec
            // §2, §7 `upgrade`; spec PR 69 (3): the warning sent the user to
            // the record the binding check refuses).
            let md1_zero =
                up.is_some_and(|u| u.md1.fingerprint(i as u8) == Some(Fingerprint::from([0u8; 4])));
            if *f == Some(Fingerprint::from([0u8; 4])) && !md1_zero {
                r.warn(format!(
                    "seat @{i}'s key record gives master fingerprint 00000000, the usual mark of an unknown fingerprint: the card will carry it, so `mr verify --seeds` and `mr export --seeds` cannot match the seat's seed by it; give the seed, or a record with the seed's real fingerprint"
                ));
            }
        }
    }
    let seat_keys: Vec<SeatKey> = seats
        .iter()
        .enumerate()
        .map(|(i, s)| SeatKey {
            letter: Some(letters.letters[i]),
            fingerprint: letters.fingerprints[i],
            xpub: Some(s.xpub),
        })
        .collect();
    // Spec §7 `upgrade`: the md1 being upgraded is not its own sibling,
    // given back as itself, as a keyed copy or as a bundle card (review
    // M13b m-2): set aside, and out of the bundle list; refused where its
    // unbound keys leave it indistinguishable from another wallet's card
    // (review M13b r10 I-1).
    if let Some(u) = up {
        let (kept, notes, entries) =
            sibling::set_aside_upgraded(std::mem::take(&mut given), &u.md1.descriptor, &seats)?;
        given = kept;
        r.lines(notes);
        bundle.retain(|e| {
            !entries.contains(e)
                || given
                    .iter()
                    .any(|g| g.flag == "--bundle-card" && g.entry == *e)
        });
        if !uncounted.is_empty() {
            let hot = usize::from(hot_run.is_some());
            kitrun::check_count(bundle.len() - hot, hot_run.is_some())?;
        }
    }
    // A later card of a chain whose card carries a Pubkeys TLV writes, in each
    // shape, the Pubkeys entry of every seat that shape uses (Build impact
    // (23); spec §5d): the seat's key as the run holds it (a kept seat's is
    // the chain's entry), chain code then compressed key.
    let pubkeys_of = |mapping: &[u8]| -> Option<Vec<(u8, md_codec::AccountKey)>> {
        if !chain.as_ref().is_some_and(|c| c.pubkeys) {
            return None;
        }
        Some(
            mapping
                .iter()
                .enumerate()
                .map(|(j, c)| {
                    let x = &seats[usize::from(*c)].xpub;
                    (j as u8, md_codec::AccountKey::from_xpub(x))
                })
                .collect(),
        )
    };
    // The payload and header (built here for the collision test of
    // `upgrade`'s re-mint, which compares the minted card with a given one:
    // errata E52 R2-25, and again below for the card itself).
    let build_card = || -> Result<(Header, Descriptor, bool), Failure> {
        let round_entries: Vec<SeatRound> = rounds
            .iter()
            .filter(|(_, r)| **r > 0)
            .map(|(i, r)| SeatRound {
                seat: *i,
                round: *r,
            })
            .collect();
        let rounds_field = (!round_entries.is_empty()).then_some(round_entries);
        let fps: Option<Vec<Fingerprint>> = if !fps_on {
            None
        } else {
            Some(
                shape0_seats
                    .iter()
                    // Shape 0's own seats (spec §3 *Shapes*: `@0 … @(n₀−1)`,
                    // on an addendum its written mapping).
                    .map(|&c| {
                        letters.fingerprints[usize::from(c)]
                            .ok_or_else(|| Failure::invalid("a seat has no fingerprint"))
                    })
                    .collect::<Result<_, _>>()?,
            )
        };
        // `upgrade` embeds P, the md1's payload re-serialised, with the
        // convention's flag and rounds for its paths when they are the
        // convention written out, and the Fingerprints TLV added when the md1
        // lacked one (spec §7 `upgrade`).
        let fps_added = up.is_some_and(|u| u.md1.fingerprints.is_none()) && !a.no_fingerprints;
        let d: Descriptor = match up {
            Some(u) => mr_codec::upgrade::payload(
                &u.md1,
                if fps_added { fps.as_deref() } else { None },
                network,
            )?,
            None if chain.as_ref().is_some_and(|c| c.shape0_mapping.is_some()) => {
                // An addendum's shape 0 is built as a later shape is: its
                // seats at their card seats' convention paths, the
                // Fingerprints and Pubkeys entries by mapping.
                let mut d = card::with_convention_seat_paths(
                    &t.descriptor,
                    &shape0_seats,
                    rounds_field.as_deref(),
                    network,
                )?;
                d.tlv = md_codec::TlvSection::new_empty();
                if let Some(fps) = &fps {
                    d.tlv.fingerprints = Some(
                        fps.iter()
                            .enumerate()
                            .map(|(j, f)| (j as u8, f.to_bytes()))
                            .collect(),
                    );
                }
                d.tlv.pubkeys = pubkeys_of(&shape0_seats);
                d
            }
            None => {
                let mut d = card::create_payload(
                    &t.descriptor,
                    rounds_field.as_deref(),
                    fps.as_deref(),
                    network,
                )?;
                d.tlv.pubkeys = pubkeys_of(&shape0_seats);
                d
            }
        };
        let h = Header {
            axis,
            horizon,
            units: walk.units.len() as u8,
            slots: s_count,
            table: table.clone(),
            own_wallet: pol.marks.clone(),
            seat_map: SeatMap::from_letters(letters.letters.clone()),
            bundle: (!bundle.is_empty()).then(|| bundle.clone()),
            path_convention: up.is_none_or(|u| u.md1.convention.is_some()),
            rounds: match up {
                Some(u) => u.md1.rounds_field(),
                None => rounds_field,
            },
            more_shapes: more
                .iter()
                .zip(&built)
                .zip(&more_pols)
                .map(|((x, b), p)| header::ShapeHeader {
                    axis: b.axis,
                    units: x.walk.units.len() as u8,
                    slots: b.s_count,
                    table: b.table.clone(),
                    own_wallet: p.marks.clone(),
                    n: x.template.descriptor.n,
                    mapping: x.mapping.clone(),
                })
                .collect(),
            room,
            link: chain.as_ref().map(|c| c.link),
            shape0_mapping: chain.as_ref().and_then(|c| c.shape0_mapping.clone()),
        };
        Ok((h, d, fps_added))
    };
    // The later shapes' payloads (spec §3 *Shapes*): each template at its
    // card seats' convention paths, with its seats' fingerprints.
    let more_payloads = || -> Result<Vec<Descriptor>, Failure> {
        let round_entries: Vec<SeatRound> = rounds
            .iter()
            .filter(|(_, r)| **r > 0)
            .map(|(i, r)| SeatRound {
                seat: *i,
                round: *r,
            })
            .collect();
        let rounds_field = (!round_entries.is_empty()).then_some(round_entries);
        let mut v = Vec::with_capacity(more.len());
        for x in &more {
            let mut d = card::with_convention_seat_paths(
                &x.template.descriptor,
                &x.mapping,
                rounds_field.as_deref(),
                network,
            )?;
            d.tlv = md_codec::TlvSection::new_empty();
            if fps_on {
                d.tlv.fingerprints = Some(
                    x.mapping
                        .iter()
                        .enumerate()
                        .map(|(j, c)| {
                            letters.fingerprints[usize::from(*c)]
                                .map(|f| (j as u8, f.to_bytes()))
                                .ok_or_else(|| Failure::invalid("a seat has no fingerprint"))
                        })
                        .collect::<Result<_, _>>()?,
                );
            }
            d.tlv.pubkeys = pubkeys_of(&x.mapping);
            v.push(d);
        }
        Ok(v)
    };
    // The card's strings: one shape's, or every shape's (spec §3 *Shapes*).
    let encode = |h: &Header, d: &Descriptor| -> Result<Vec<String>, Failure> {
        if more.is_empty() && h.shape0_mapping.is_none() {
            return Ok(chunked::encode_card_strings(h, d, network)?);
        }
        let mut all = vec![d.clone()];
        all.extend(more_payloads()?);
        Ok(chunked::encode_card_shapes(h, &all, network)?)
    };
    // `upgrade`'s re-mint (errata E52 R2-25; J5 M-2): a card given as
    // `--sibling` whose set id and digest are those of the card this run
    // mints is that card, not another wallet on its keys: set aside.
    if up.is_some()
        && given
            .iter()
            .any(|g| g.flag == "--sibling" && g.card.is_some())
    {
        if let Ok((h, d, _)) = build_card() {
            if let Ok(c) = chunked::encode_card_strings(&h, &d, network)
                .and_then(|x| chunked::decode_strings(&x, network))
            {
                let (set_id, digest) = (c.set_id().to_hex(), c.digest().to_hex());
                given = sibling::set_aside_remint(given, &set_id, &digest, r);
            }
        }
    }
    // Spec §5d *The sibling check*: a `--sibling` equal to a chain card is
    // that card (an addendum or a successor on its parent chain's keys), not
    // another wallet on them.
    if let Some(ch) = &chain {
        given.retain(|g| {
            g.card
                .as_ref()
                .is_none_or(|c| !ch.cards.iter().any(|x| x.card.digest() == c.digest()))
        });
    }
    // Spec §7 `create`: the collision test against every given card.
    let new_seats: Vec<sibling::NewSeat> = seats
        .iter()
        .enumerate()
        // An unused parent seat of an addendum has no key of this run's.
        .filter(|(i, _)| chain.as_ref().is_none_or(|c| c.used.contains(&(*i as u8))))
        .map(|(i, s)| sibling::NewSeat {
            seat: s,
            card_seat: i as u8,
            letter: letters.letters[i],
            fingerprint: if !fps_on {
                None
            } else {
                letters.fingerprints[i]
            },
        })
        .collect();
    sibling::collision_check(
        &new_seats,
        &given,
        hot_seat,
        up.map(|u| &u.md1.descriptor),
        chain.as_ref().map(|c| match c.kind {
            chainrun::Kind::Addendum => sibling::RunKind::Addendum { new: &c.changed },
            _ => sibling::RunKind::Successor,
        }),
    )?;
    let chain_cards: Vec<&Card> = chain
        .iter()
        .flat_map(|ch| ch.cards.iter().map(|x| &x.card))
        .collect();
    for l in sibling::unseen_cards(&given, &chain_cards, verb) {
        r.warn(l);
    }
    let reuse_lines = sibling::letter_reuse(
        &new_seats,
        hot_seat,
        hot_run
            .as_ref()
            .map(|h| (h.plan.child.parent, h.plan.child.child_text())),
        seed_set.as_ref(),
        &given,
        network,
    )?;
    // Spec §5c: the same-seed guardrail, then the BIP-85 children rule.
    // Shape 0's seat keys, in its own `@j` order (an addendum's shape 0 is
    // mapped to card seats like a later shape).
    let shape0_keys: Vec<SeatKey> = shape0_seats
        .iter()
        .map(|&c| seat_keys[usize::from(c)].clone())
        .collect();
    let mut same_seed_lines = hot::same_seed_guard(&walk, &shape0_keys, a.same_seed)?;
    same_seed_lines.extend(same_seed_quorum(&ev, &shape0_keys)?);
    // Every guardrail per shape, against that shape's own slot 0 (spec §6
    // *Per shape*): a later shape's seats in card seats, its lines named.
    for (x, mev) in more.iter().zip(&more_evs) {
        let local: Vec<SeatKey> = x
            .mapping
            .iter()
            .map(|&c| seat_keys[usize::from(c)].clone())
            .collect();
        let named = |m: &str| {
            format!(
                "shape {}: {}",
                x.k,
                mr_codec::card::in_card_seats(m, &x.mapping)
            )
        };
        let guard_lines = hot::same_seed_guard(&x.walk, &local, a.same_seed).map_err(|e| {
            let f = Failure::from(e);
            Failure {
                message: named(&f.message),
                ..f
            }
        })?;
        same_seed_lines.extend(
            guard_lines
                .iter()
                // Shape 0's line already says the check was not possible.
                .filter(|l| !l.starts_with("the same-seed check was not possible"))
                .map(|l| named(l)),
        );
        same_seed_lines.extend(same_seed_quorum(mev, &local)?.iter().map(|l| named(l)));
    }
    let seat_paths: Vec<_> = seats.iter().map(|s| s.path.clone()).collect();
    // An addendum has no hot seat of its own: the chain's is its live base
    // card's, which no shape of the addendum uses.
    let children_hot = hot_seat.or_else(|| {
        chain
            .as_ref()
            .filter(|c| c.kind == chainrun::Kind::Addendum)
            .and_then(|c| chainrun::hot_seat_of(&c.cards[0].card))
    });
    let children_lines = hot::child_on_cold_seat(
        seed_set.as_ref(),
        &seat_keys,
        &seat_paths,
        children_hot,
        network,
    )?;
    // Spec §5c: the hot/cold guardrail across the given cards, both ways,
    // with no override; the run's seeds by stored seat for the reverse
    // order, and by letter for the forward order's `--seeds` route.
    let cold_seeds: Vec<&mr_codec::seeds::Seed> = seed_set
        .iter()
        .flat_map(|set| set.seeds.iter())
        .filter(|x| x.child_of().is_none())
        .collect();
    let seeds_by_seat: Vec<Option<&mr_codec::seeds::Seed>> = seats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if Some(i as u8) == hot_seat {
                return None;
            }
            cold_seeds.iter().copied().find(|x| {
                x.xpub_at(&s.path, network).is_ok_and(|k| {
                    k.public_key == s.xpub.public_key && k.chain_code == s.xpub.chain_code
                })
            })
        })
        .collect();
    // Review M13b r8 I-1: the given md1 cards, every seat cold, read after
    // `upgrade` has set its own md1 aside.
    history.md1_cards = hotrun::md1_history(&given);
    let cross_lines = mr_codec::history::cross_card_guard_given(
        &seat_keys,
        &seeds_by_seat,
        &cold_seeds,
        hot_seat,
        hot_run.as_ref().map(|h| (h.keys(), &h.plan.child)),
        &history,
    )
    .map_err(|e| hotrun::guard_failure(e, up.is_some(), history.first_hot_child))?;

    // Spec §5c: the hot/cold guardrail on this template (the hot letter on
    // another seat, the hot internal key, and `--hot-cold-seed`'s test), and
    // the per-slot hot-path warnings.
    // `--hot-cold-seed` runs over the card's shapes (spec §6 *Per shape*),
    // and an addendum's with those of its live chain (owner ruling
    // 2026-11-24).
    // Owner ruling 2026-10-01: a declared `00000000` decides nothing in the
    // hot/cold guardrail; it is read as no fingerprint.
    let hc_keys: Vec<SeatKey> = seat_keys
        .iter()
        .map(|k| SeatKey {
            fingerprint: k.fingerprint.filter(|f| *f != Fingerprint::from([0u8; 4])),
            ..k.clone()
        })
        .collect();
    let mut card_shapes: Vec<(&Evaluator, Vec<u8>)> = vec![(&ev, shape0_seats.clone())];
    card_shapes.extend(
        more.iter()
            .zip(&more_evs)
            .map(|(x, e)| (e, x.mapping.clone())),
    );
    let mut hot_cold_lines = if more.is_empty() && shape0_seats.len() == seat_keys.len() {
        hot::hot_cold_guard(&ev, &hc_keys, hot_seat, a.hot_cold_seed, &ctx)?
    } else {
        guard::hot_cold_guard_card(&card_shapes, &hc_keys, hot_seat, a.hot_cold_seed, &ctx)?
    };
    if let Some(ch) = chain
        .as_ref()
        .filter(|c| c.kind == chainrun::Kind::Addendum)
    {
        let live: Vec<&Card> = (0..ch.cards.len())
            .filter(|&i| !ch.chain.is_retired(i) && ch.chain.dup_of(i).is_none())
            .map(|i| &ch.cards[i].card)
            .collect();
        let mut given_shapes: Vec<(&Evaluator, Vec<u8>)> = Vec::new();
        // The chain's seats: this card's, then those only another card has.
        let mut chain_keys = hc_keys.clone();
        for c in live {
            for k in 0..c.shape_count() {
                let shape = c.shape(k)?;
                given_shapes.push((shape.evaluator(), shape.seats()));
            }
            for i in chain_keys.len()..c.seat_letters.len() {
                chain_keys.push(SeatKey {
                    letter: Some(c.seat_letters[i]),
                    fingerprint: c
                        .card_seats()
                        .fingerprints
                        .get(i)
                        .copied()
                        .flatten()
                        .filter(|f| *f != Fingerprint::from([0u8; 4])),
                    xpub: None,
                });
            }
        }
        let lines = guard::hot_cold_guard_chain(
            &given_shapes,
            &card_shapes,
            &chain_keys,
            a.hot_cold_seed,
            &ctx,
        )
        .map_err(|e| {
            let f = Failure::from(e);
            Failure {
                message: format!(
                    "this card and the live cards of its set together: {}",
                    f.message
                ),
                ..f
            }
        })?;
        for l in lines {
            if !hot_cold_lines.contains(&l) {
                hot_cold_lines.push(l);
            }
        }
    }
    // A consent the template did not need is said, not taken in silence
    // (journey r4 J4 N4).
    if a.hot_cold_seed && hot_cold_lines.is_empty() {
        r.warn(
            "`--hot-cold-seed`: no seed sits both at a seat that alone spends within the short-delay threshold and in a multi-key quorum; the flag changes nothing"
                .to_owned(),
        );
    }
    let hot_slot_lines = match (hot_seat, hot_shape) {
        (Some(h), _) if h < n0 => hot::hot_open_slot_warnings(&ev, h, &ctx)?,
        (Some(_), Some((k, j))) => hot::hot_open_slot_warnings(&more_evs[k - 1], j, &ctx)?
            .into_iter()
            .map(|l| mr_codec::card::in_card_seats(&l, &more[k - 1].mapping))
            .collect(),
        _ => Vec::new(),
    };

    let (h, d, fps_added) = build_card()?;
    let funded =
        up.is_some_and(|u| matches!(u.witness, Some(mr_codec::upgrade::Witness::Funded { .. })));
    // The key plates given, against every shape of the card made and of the
    // chain cards given.
    let later_ds = more_payloads()?;
    let mut new_shapes = vec![(&d, shape0_seats.clone())];
    new_shapes.extend(
        later_ds
            .iter()
            .zip(&more)
            .map(|(d, x)| (d, x.mapping.clone())),
    );
    let tie_lines = judge_plates(
        new_shapes,
        &inputs,
        hot_key.as_ref(),
        chain.as_ref(),
        seed_set.as_ref().map(|s| &s.seeds[..]),
        if up.is_some() {
            SeatVerb::Upgrade
        } else {
            SeatVerb::Create
        },
        a.accept_tie_mismatch,
        funded,
        network,
        r,
    )?;
    card::check_header_flags(&h)?;

    // Spec §7 `create`: the capacity refusal comes before any plate or kit
    // is planned. Its lever: `--no-fingerprints` where the card is to carry
    // the Fingerprints TLV (in `upgrade`, where it adds it), the run takes
    // the flag (`no_fp_lever`), and the same inputs with the flag would get
    // past the letters (`create_letters` without fingerprints) and, in
    // `upgrade`, §4's rule (§5c, r47 I-1, r48 m1).
    let by_fp: Vec<u8> = (0..seats.len())
        .filter(|&i| {
            (0..seats.len()).any(|j| {
                j != i
                    && letters.letters[i] == letters.letters[j]
                    && letters.fingerprints[i] != letters.fingerprints[j]
            })
        })
        .map(|i| i as u8)
        .collect();
    let shared_letter = !by_fp.is_empty();
    // Asked only on this refusal.
    let lever = || {
        (if up.is_some() { fps_added } else { fps_on })
            && no_fp_lever
            && !seating::letters_refuse_no_fingerprints(&seats, &li)
            && !rule()
    };
    let more_ds = more_payloads()?;
    {
        let mut all = vec![d.clone()];
        all.extend(more_ds.iter().cloned());
        chunked::check_capacity_shapes(&h, &all, network, false).map_err(|e| match e {
            mr_codec::Error::CardOverCapacity {
                content_bytes,
                header_bytes,
                payload_bytes,
                ..
            } => mr_codec::Error::CardOverCapacity {
                content_bytes,
                header_bytes,
                payload_bytes,
                fingerprints: lever(),
            },
            e => e,
        })?;
    }
    if up.is_none() {
        // `upgrade` embeds P, never the admitting encoder's bytes (spec §3);
        // every shape's.
        card::mint_check(&d)?;
        for x in &more_ds {
            card::mint_check(x)?;
        }
    }
    if !given.is_empty() {
        // Spec §4, §7 `create`: the set id leaves the bundle list out, so a
        // card that equals a given one is refused here, before the decode
        // rule that a card cannot list itself.
        let mut h0 = h.clone();
        h0.bundle = None;
        let c0 = chunked::decode_strings(&encode(&h0, &d)?, network)?;
        sibling::set_id_check(&c0.set_id().to_hex(), &given)?;
    }
    let strings = encode(&h, &d)?;
    let card_length = mr_codec::kits::card_length_words(&strings);
    let c: Card = chunked::decode_strings(&strings, network)?;
    // The in-run evaluators' chain layout is the card's (plan review r1 O1):
    // S_total and each shape's chain base. Checked in every build: the
    // addresses the run printed belong to this layout.
    assert_eq!(ev.chain_layout(), c.evaluator().chain_layout());
    for (k, e) in more_evs.iter().enumerate() {
        assert_eq!(
            Some(e.chain_layout()),
            c.shape(k + 1).ok().map(|s| s.evaluator().chain_layout())
        );
    }
    // Spec §5d step 10's last check: the same chain checks over the chain
    // with the new card in it (its text names the new card by its digest).
    if let Some(ch) = &chain {
        let mut cards: Vec<Card> = ch.cards.iter().map(|x| x.card.clone()).collect();
        cards.push(c.clone());
        let whole = mr_codec::chain::Chain::read_all(&cards);
        // The chain-wide checks only: the contiguity findings and AT7 were
        // taken (or warned, on a room successor) at steps 5 and 6.
        let chain_wide = whole.warnings().iter().find(|e| {
            !matches!(
                e,
                mr_codec::chain::ChainError::SlotGap { .. }
                    | mr_codec::chain::ChainError::SlotOverlap { .. }
                    | mr_codec::chain::ChainError::TwoSuccessors { .. }
            )
        });
        if let Some(e) = chain_wide {
            return Err(Failure::invalid(if ch.kind == chainrun::Kind::Room {
                e.room_successor_text()
            } else {
                e.to_string()
            }));
        }
    }

    // `upgrade`'s (0, 0) proof, before anything of the card is printed.
    let proof_lines = match up {
        Some(u) => {
            let xpubs: Vec<bitcoin::bip32::Xpub> = seats.iter().map(|s| s.xpub).collect();
            let labels: Vec<String> = inputs
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    if k.position > 0 {
                        k.label()
                    } else if Some(i as u8) == hot_seat {
                        "the hot child's key".to_owned()
                    } else {
                        "the md1 card's xpub".to_owned()
                    }
                })
                .collect();
            // A hot child from a public record is as typed: not proven.
            let proven: Vec<bool> = (0..seats.len())
                .map(|i| {
                    letters.by_seed[i].is_some()
                        || (Some(i as u8) == hot_seat && a.hot_record.is_empty())
                })
                .collect();
            let (lines, warnings) =
                uprun::proof(u, &c, &xpubs, &labels, &proven, fps_added, network)?;
            for w in warnings {
                r.warn(w);
            }
            lines
        }
        None => Vec::new(),
    };
    // A witness at index 1000 or more draws the same warning `address`
    // gives for it, and says what the heir then needs (errata E52 R2-26).
    if let Some(mr_codec::upgrade::Witness::Funded { index, .. }) =
        up.and_then(|u| u.witness.as_ref())
    {
        if *index >= 1000 {
            r.warn(format!(
                "the funded address's `--index` is {index}: {}; the heir needs `--history` or `--next` to reach it",
                mr_codec::handout::index_warning(*index)
            ));
        }
    }
    let set_id = c.set_id().to_hex();
    io.record_minted(&MintedCard {
        strings: strings.clone(),
        set_id: set_id.clone(),
        digest: c.digest().to_hex(),
    });
    // Spec §5c (journeys r6 R6-1): the seats nothing on the card would tie
    // a plate's key to, whose `--seat-check` values the kit notes give.
    let untied_seats = if more.is_empty() && chain.is_none() {
        mr_codec::seating::untied_possible_seats(&d)?
    } else {
        // A chain run's seats, an addendum's unused parent seats left out
        // (spec §5d *Its unused parent seats*: no key, no check there).
        c.card_seats()
            .untied
            .iter()
            .copied()
            .filter(|i| chain.as_ref().is_none_or(|ch| ch.used.contains(i)))
            .collect()
    };
    let untied_possible = !untied_seats.is_empty();
    let deadline_lines = match up {
        Some(u) => {
            // Spec §6 (journeys r6 R6-1): the seats the run's own seeds fill
            // (the hot seat through its parent or child) take `--seeds
            // SEEDS`, the others their `--seat-check` values.
            let run_fills = |i: u8| {
                if hot_seat == Some(i) {
                    hot_run.is_some()
                } else {
                    seeds_by_seat[usize::from(i)].is_some()
                }
            };
            // Each value is the seat's seat check over every seat's key
            // (spec §7 `member`, journeys r7 R7-2).
            let all: Vec<bitcoin::bip32::Xpub> = seats.iter().map(|x| x.xpub).collect();
            let checks: Vec<String> = untied_seats
                .iter()
                .filter(|&&i| !run_fills(i))
                .map(|&i| {
                    format!(
                        "--seat-check {set_id}:@{i}={}",
                        mr_codec::render::seat_check_xpubs(c.set_id().as_bytes(), i, &all)
                    )
                })
                .collect();
            let zero = Fingerprint::from([0u8; 4]);
            let records = (0..seats.len() as u8)
                .filter(|&i| {
                    run_fills(i)
                        && !u.keyed(i)
                        && card_fps[usize::from(i)].is_none_or(|f| f == zero)
                })
                .count();
            uprun::deadline_lines(
                &ev,
                tip,
                a.min_lead,
                &uprun::SweepCard {
                    strings: &strings,
                    network,
                    unkeyed: !u.md1.fully_keyed(),
                    checks,
                    seeds: seed_set.is_some(),
                    records,
                },
            )?
        }
        None => Vec::new(),
    };

    // The seeds the kits and the seed prints read: a root's children are
    // not printed (spec §5c *Root mode*, "Where secrets print").
    let given_only = if root_mode {
        seed_set.as_ref().and_then(rootrun::without_children)
    } else {
        None
    };
    let kit_seeds: Option<&mr_codec::seeds::SeedSet> = if root_mode {
        given_only.as_ref()
    } else {
        seed_set.as_ref()
    };
    // The kits (spec §5c), before anything of the card is printed: a role
    // refusal prints no card.
    let mut kc = KitCard::new(&ev, ctx, &letters.letters, network);
    kc.root_made = root_made.clone();
    kc.roots = roots.iter().map(|x| x.kit_root(tip.time)).collect();
    kc.root_label_set_id = a.root_label_set_id;
    kc.root_record = record.map(|f| f.hb.roots.iter().map(|x| x.verified).collect());
    kc.untied_possible = untied_seats.clone();
    kc.sibling_notes = reuse_lines.clone();
    for (i, ks) in kc.seats.iter_mut().enumerate() {
        // The seed's fingerprint (seat-key lines, seed references); the
        // card's own, which an `upgrade` keeps as its md1 declares it
        // (`00000000` included), decides whether the card counts in the
        // passphrase notes (spec §1a; review PR 34/35 r2 M-5).
        ks.fingerprint = letters.fingerprints[i];
        ks.card_fingerprint = card_fps[i];
        ks.round = rounds[&(i as u8)];
        ks.keyed = up.is_some_and(|u| u.keyed(i as u8))
            || chain
                .as_ref()
                .is_some_and(|ch| ch.keyed.contains_key(&(i as u8)));
        // An unused parent seat has no key in this run (a placeholder stands
        // in): no seat-key line is printed for it.
        ks.xpub = chain
            .as_ref()
            .is_none_or(|ch| ch.used.contains(&(i as u8)))
            .then_some(seats[i].xpub);
    }
    // No seat of the printed (0, 0) md1 is keyed with no fingerprint on a
    // card that carries them: `upgrade` refuses a mixed md1 (spec PR 67
    // (8), (10)), so JF8 B advice review M-3's re-mint clause is gone.
    kc.heir_modes = Some(heir_modes.clone());
    // Spec PR 38 (§9 Q45): the ms1 restore note in every kit with an ms1
    // plate, for `create` and `upgrade` alike.
    kc.ms1_restore_note = true;
    // Each seat's origin path in the kit notes: the card's own when it
    // writes its paths out (an `upgrade` of an md1 whose paths are not the
    // convention; review M13b I-2), else the convention's.
    if !c.header.path_convention {
        kc.explicit_paths = Some(seats.iter().map(|s| s.path.clone()).collect());
    }
    // The seeds of the cards given that a successor does not use any more
    // (spec §5d *The order of a successor*): `gone` of the set it replaces,
    // `kc.gone_letters` of every older card.
    let mut gone: BTreeSet<u8> = BTreeSet::new();
    if let Some(ch) = chain
        .as_ref()
        .filter(|x| x.kind != chainrun::Kind::Addendum)
    {
        let all: Vec<&Card> = ch.cards.iter().map(|x| &x.card).collect();
        let set = mr_codec::chain::set_key(all[0]);
        let of_set: Vec<&Card> = all
            .iter()
            .copied()
            .filter(|x| mr_codec::chain::set_key(x) == set)
            .collect();
        let now = chainrun::seed_letters(&[&c]);
        gone = &chainrun::seed_letters(&of_set) - &now;
        kc.gone_letters = &chainrun::seed_letters(&all) - &now;
    }
    kc.bundle = c.header.bundle.clone().unwrap_or_default();
    kc.set_id = set_id.clone();
    kc.digest = c.digest().to_hex();
    kc.shape_ids = (0..c.shape_count())
        .map(|k| c.shape(k).map(|s| s.display_hex()))
        .collect::<Result<_, _>>()?;
    kc.fingerprints = fps_on;
    kc.seeds = kit_seeds;
    kc.seed_language_kept = seed_set
        .iter()
        .flat_map(|set| set.seeds.iter())
        .filter(|s| s.language() != mr_codec::seeds::SeedLanguage::English)
        .flat_map(|s| {
            s.positions()
                .iter()
                .zip(s.sources())
                .filter(|(_, src)| {
                    **src
                        == mr_codec::seeds::SeedSource::Ms1Entropy {
                            language_given: true,
                        }
                })
                .map(|(n, _)| *n)
                .collect::<Vec<_>>()
        })
        .collect();
    kc.heir_holds_hot_path = a.heir_holds_hot_path;
    // Refuge names (spec §7 `create` *Refuge names*): block k of the
    // `--shapes` file names shape k; a carry-over successor takes no
    // `--shapes`, so its specs carry none.
    kc.refuge_names = specs.iter().map(|x| x.name.clone()).collect();
    // Spec §5c (journeys r6 R6-8): the seats whose letters `--seat-map`
    // gave, for the heir-spends-today refusal's clause.
    kc.seat_map_letters = a
        .seat_map
        .as_deref()
        .filter(|_| !letters.by_map.is_empty())
        .map(|m| (m.trim().to_owned(), letters.by_map.clone()));
    if let (Some(run), Some((_, seats))) = (&chain, &mut kc.seat_map_letters) {
        seats.retain(|&i| !matches!(run.kept_letters.get(usize::from(i)), Some(Some(_))));
    }
    kc.creator_lines = true;
    // Spec §5d *The room signal*, *Kit notes and pages* (fold J, slice J1,
    // Build impact (13)): AT1 or AT2, AT53 and AT54 in every kit of a card
    // with room above 0 and of every later card; AT5 in co-signers' kits.
    let kit_chain: Vec<Card> = std::iter::once(c.clone())
        .chain(crate::app::create::chainrun::chain_cards(&chain))
        .collect();
    let kit_ch = mr_codec::chain::Chain::read(&kit_chain)
        .expect("the chain was read and checked at step 3 of the chain run");
    kc.room_line = mr_codec::chain::room_line(&kit_ch, &kit_chain);
    kc.newer_card_notes = c.header.room > 0 || c.header.link.is_some();
    kc.addendum = matches!(
        c.header.link,
        Some(mr_codec::header::CardLink::Addendum { .. })
    );
    kc.at5_lines = chain
        .as_ref()
        .map(|x| crate::app::create::chainrun::at5_lines(x, &c, &strings, network))
        .unwrap_or_default();
    // An addendum's role checks read the live base card's hot entry (fold J,
    // slice J1; plan review r2 s4-6 I-3), and its extra plates go to its new
    // seats only (owner ruling 2026-10-15).
    if let Some(run) = chain
        .as_ref()
        .filter(|x| x.kind == chainrun::Kind::Addendum)
    {
        kc.addendum_seats = Some(run.changed.clone());
        kc.shape0_map = run.shape0_mapping.clone();
        kc.unused = (0..run.m).filter(|i| !run.used.contains(i)).collect();
        let base = mr_codec::history::HistoryCard::from_card(&run.cards[0].card, &[])
            .map_err(Failure::from)?;
        if let Some(e) = base.child {
            kc.chain_hot = Some(mr_codec::kits::KitHot {
                seat: base.hot_seat(),
                parent: e.parent,
                length: e.child.length,
                index: u32::from(e.child.index),
                child_letter: e.child.child_letter,
                parent_fingerprint: None,
                parent_passphrase: false,
            });
        }
    }
    if let Some(run) = chain.as_ref() {
        // The heir tests also read every shape of each card given, on every chain
        // run: the live cards, then the retired ones, each in the order given
        // (spec §5c, errata E96, E100); a second copy is left out.
        let n = run.cards.len();
        let order = (0..n)
            .filter(|&i| !run.chain.is_retired(i))
            .chain((0..n).filter(|&i| run.chain.is_retired(i)));
        for idx in order {
            let cc = &run.cards[idx];
            if run.chain.dup_of(idx).is_some() {
                continue;
            }
            let hc =
                mr_codec::history::HistoryCard::from_card(&cc.card, &[]).map_err(Failure::from)?;
            let hot = match (hc.hot_seat(), hc.child.as_ref()) {
                (Some(h), Some(e)) => Some((h, e.parent)),
                _ => None,
            };
            for k in 0..cc.card.shape_count() {
                let sh = cc.card.shape(k).map_err(Failure::from)?;
                kc.chain_shapes.push(mr_codec::kits::ChainShape {
                    digest: cc.card.digest().to_hex(),
                    shape: mr_codec::kits::KitShape {
                        k,
                        ev: sh.evaluator(),
                        mapping: sh.seats(),
                        own_wallet: sh.own_wallet().cloned(),
                    },
                    letters: cc.card.seat_letters.clone(),
                    hot,
                });
            }
        }
    }
    if let Some(ch) = &chain {
        // The new card's hot child (a role listing `hot` holds the chain keys
        // of that child only; plan H7).
        let new_hot_child = hot_run
            .as_ref()
            .map(|h| (h.plan.child.parent, h.plan.child.length, h.plan.child.index))
            .or_else(|| {
                chain_hot
                    .as_ref()
                    .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::Kept))
                    .map(|h| (h.entry.parent, h.entry.length, h.entry.index))
            });
        kc.later = Some(chainrun::later_kits(
            ch,
            &c,
            &inputs,
            &letters.letters,
            new_hot_child,
        )?);
    }
    // Spec §5e *The successor's root rehearsal line* (fold J slice J2): the
    // creator kits' last note line on a `--supersedes` run without `--root -`.
    if let Some(ch) = &chain {
        kc.successor_rehearsal = chainrun::rehearsal_letters(a, ch, &c, root_mode);
        // Spec §5e *The later-card line on every card* (W-14 stage 1): a
        // later card given `--root-letters` without `--root -`.
        if !root_mode {
            if let Some(v) = ch.root_letters.as_ref() {
                kc.later_card_roots = v
                    .roots()
                    .into_iter()
                    .map(|(n, l)| (n, l.into_iter().collect()))
                    .collect();
            }
        }
    }
    kc.own_wallet = c.header.own_wallet.clone();
    // The later shapes, each with its evaluator, card seats and marks: the
    // kit tests run over every shape (spec §6 *Per shape*).
    kc.more_shapes = more
        .iter()
        .zip(&more_evs)
        .zip(&c.header.more_shapes)
        .map(|((x, mev), sh)| mr_codec::kits::KitShape {
            k: x.k,
            ev: mev,
            mapping: x.mapping.clone(),
            own_wallet: sh.own_wallet.clone(),
        })
        .collect();
    kc.run_lines = true;
    kc.remint = remint_inputs(
        a,
        up.is_some(),
        &letters.letters,
        roles.iter().any(|r| r.role.is_heir_kind()),
        (tip.height, tip.time),
        hot_run.is_some(),
        shapes_text,
    );
    kc.remint.stored_shapes = !stored_otherwise.is_empty();
    // The rows of the turned blocks, as the card stores them.
    kc.remint.turned_rows = stored_otherwise
        .iter()
        .filter_map(|(k, b)| {
            let rows = match k {
                0 => &rows,
                k => &built[more.iter().position(|x| x.k == *k)?].rows,
            };
            Some(mr_codec::kits::TurnedRows {
                block: *k,
                file: b.rows_file.clone()?,
                rows: rows.iter().map(ToString::to_string).collect(),
            })
        })
        .collect();
    // The rows files as given that a printed `slots` line still names.
    kc.remint.rows_files = shapes::rows_texts(&specs, &stored_otherwise);
    if let Some(ch) = &chain {
        kc.remint.chain = Some(chainrun::remint_chain(ch, a, hot_seat));
    }
    // On a card without fingerprints, each seat whose letter a seed or
    // `--word1` confirmed that no `--accept-typed-letter` names: the note
    // names the consent a re-mint without that seed needs, by the number
    // the run binds (typed for `create`, stored for `upgrade`; spec §7 kit
    // notes, journeys r7 J1 N-5). So does, on a card with the TLV, a seat it
    // declares `00000000` for and does not key, whose typed letter needs
    // the consent there too (spec PR 67 (10)'s kept changes; a re-mint
    // without the seed would be refused, JF8 Part E sibling sweep).
    let zero = Fingerprint::from([0u8; 4]);
    let needs_consent = |i: u8| {
        !fps_on || (card_fps[usize::from(i)] == Some(zero) && !up.is_some_and(|u| u.keyed(i)))
    };
    kc.remint.seed_letters = letters
        .by_seed
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_some())
        .map(|(i, _)| i as u8)
        .collect();
    if letters.checked.iter().any(|&i| needs_consent(i)) {
        let named = kc.remint.named_letters.clone();
        kc.remint.checked_letters = letters
            .checked
            .iter()
            .filter(|&&i| needs_consent(i))
            .map(|&i| {
                if up.is_some() {
                    u32::from(i)
                } else {
                    nb.stored_to_typed[&i]
                }
            })
            .filter(|j| !named.contains(j))
            .collect();
        kc.remint.checked_letters.sort_unstable();
    }
    // On a template typed out of order the note says how its plates are
    // bound (journeys r7 R7-18).
    kc.remint.typed_numbering =
        up.is_none() && nb.stored_to_typed.iter().any(|(i, j)| u32::from(*i) != *j);
    // The sheet's records bind by the typed number on `create` (spec §7 kit
    // notes, spec PR 63 (3)).
    if up.is_none() {
        kc.remint.typed_numbers = nb.stored_to_typed.clone();
    }
    if let Some(h) = &hot_run {
        let mut kh = h.kit_hot();
        // Spec §5c, the creator's kit note (spec PR 69 (6), whole-round
        // review JF8 r1 A I-1): when the run warned that a given card's
        // seat of the parent's letter disproves the parent as given
        // (`sibling::hot_parent_lead`, R8-15(a)), the parent's fingerprint
        // line is left out; the rerun the warning names prints it. The card
        // is unchanged: only the kit note reads this.
        if reuse_lines.iter().any(|l| sibling::is_hot_parent_lead(l)) {
            kh.parent_fingerprint = None;
        }
        kc.hot = Some(kh);
        kc.history_notes = h.plan.creator_notes(&set_id, &h.device);
    } else if let Some(hc) = chain_hot
        .as_ref()
        .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::Kept))
    {
        // A carry-over's kept hot child (plan H5, `Kept`): nothing planned,
        // the child is on its device already. The parent's passphrase is
        // the given seed's, else the base text's "with its passphrase".
        kc.hot = Some(mr_codec::kits::KitHot {
            seat: Some(hc.h),
            parent: hc.entry.parent,
            length: hc.entry.length,
            index: hc.entry.index,
            child_letter: hc.child_letter,
            parent_fingerprint: None,
            parent_passphrase: seed_set
                .as_ref()
                .and_then(|set| {
                    set.seeds
                        .iter()
                        .find(|x| x.child_of().is_none() && x.letter() == hc.entry.parent)
                })
                .is_none_or(|x| x.has_passphrase()),
        });
    } else if chain
        .as_ref()
        .is_some_and(|x| x.kind != chainrun::Kind::Addendum)
    {
        // A successor whose own card lists a hot child that fills no seat keeps
        // that entry, seatless, for the heir-lists-parent refusal (errata E97).
        let own = mr_codec::history::HistoryCard::from_card(&c, &[]).map_err(Failure::from)?;
        if let (Some(e), None) = (own.child, own.hot_seat()) {
            kc.chain_hot = Some(mr_codec::kits::KitHot {
                seat: None,
                parent: e.parent,
                length: e.child.length,
                index: u32::from(e.child.index),
                child_letter: e.child.child_letter,
                parent_fingerprint: None,
                parent_passphrase: false,
            });
        }
    }
    kc.hot_words_printed = match &hot_run {
        Some(h) => !h.words()?.is_empty(),
        None => false,
    };
    // The tie of every shape, with the run's keys: a seat's `mk encode` line
    // carries those of the shapes that use it.
    let card_ties = mr_codec::ties::CardTies::of_card_with(&c, &|i| {
        inputs.get(usize::from(i)).map(|k| k.xpub)
    })?;
    kc.seat_ties = (0..seats.len() as u8)
        .map(|i| card_ties.for_seat(i))
        .collect();
    let plate_keys: Vec<kitrun::PlateKey> = seats
        .iter()
        .enumerate()
        .map(|(i, s)| kitrun::PlateKey {
            xpub: &s.xpub,
            path: &s.path,
            fingerprint: if !fps_on { None } else { printed_fps[i] },
        })
        .collect();
    // Spec §5c (journeys r6 J7 §4): the creator's line on a seat whose
    // only plate an executor's kit holds names its `mk encode` command.
    kc.mk_encode = plate_keys
        .iter()
        .enumerate()
        .map(|(i, pk)| kitrun::mk_encode_cmd(pk, &card_ties.for_seat(i as u8)))
        .collect();
    kc.card_length = Some(card_length.clone());
    let mut kits = mr_codec::kits::build_kits(&kc, &roles).map_err(Failure::from)?;
    // Errata E156: an addendum whose printed checks are refused. The note
    // stands beside the kit's check line; where a kit's notes have none (the
    // closing list gives it), it comes first.
    let refused = match (&chain, &kc.later) {
        (Some(ch), Some(later)) => chainrun::refused_kits(ch, &c, later, &kits, &roles, network)?,
        _ => None,
    };
    for (label, shapes) in refused.iter().flat_map(|x| &x.kits) {
        for kit in kits.kits.iter_mut().filter(|k| k.label == *label) {
            let line = kit
                .notes
                .iter()
                .position(|l| l.starts_with("your check: `mr verify "));
            let note = mr_codec::chain_text::no_new_seat_note(shapes);
            kit.notes.insert(line.map_or(0, |at| at + 1), note);
        }
    }
    // Spec §16 items 2 and 3: the unlock-order warnings and note, per refuge,
    // as `Io` lines on stderr, so before the report and the card text.
    for l in mr_codec::kits::order_lines(&kc, &roles)? {
        io.stderr_line(&l);
    }
    // Spec §5c "seat map unverified": each seat's check, its `--keys` from
    // the kits that hold the seat's seed (review JF8-C r1 I-1, M-1).
    for (at, i, printed) in &letters.unverified {
        let (keys, clause) = mr_codec::kits::unverified_keys(&kc, &roles, &kits.kits, *i)?;
        let mut check = seating::unverified_check(network, keys.as_deref());
        check.push_str(&clause);
        let mut line = letters.prints[*at].replacen(printed.as_str(), &check, 1);
        // Spec §5c (mr-batch-2 item (2)): a seed an open holder's kit and a
        // closed heir's kit both hold: the line ends naming the heirs, who
        // check the seat with their kit's seat-key lines.
        match mr_codec::kits::closed_heirs_holding(&kc, &roles, &kits.kits, *i).as_slice() {
            [] => {}
            [one] => line.push_str(&format!(
                "; heir {one}, whose card is sealed or with an executor, checks this seat instead with the seat-key lines their kit notes give"
            )),
            more => line.push_str(&format!(
                "; heirs {}, whose cards are sealed or with an executor, check this seat instead with the seat-key lines their kit notes give",
                mr_codec::seeds::and_list(more)
            )),
        }
        letter_prints[*at] = nb.line(&line);
    }

    // Everything fallible in the report, before its first line: a refusal
    // prints no card, no kit, no extra-plate command and no hot child's
    // words (review M13a I-2; errata E47's order of the run).
    let more_views: Vec<(usize, &Evaluator, &[u8])> = more
        .iter()
        .zip(&more_evs)
        .map(|(x, mev)| (x.k, mev, x.mapping.as_slice()))
        .collect();
    let role_lines = role_table(
        &nb,
        &ev,
        &shape0_seats,
        &more_views,
        &seats,
        &letters.letters,
        &printed_fps,
        up.is_none(),
        &no_key,
    )?;
    // Spec §5c *The refuges in the kit notes*: every refuge's @i table,
    // alone-spend table and "needs" lines, right after the role table's last
    // row (before its stored `--keys` line).
    let role_lines = {
        let mut v = role_lines;
        let keys_line = v.pop();
        v.extend(
            mr_codec::kits::refuge_tables(&kc, &roles)?
                .iter()
                .map(|l| nb.line(l)),
        );
        v.extend(keys_line);
        v
    };
    let (md1_lines, md1_warning) = c.md1_00_lines()?;
    let hot_report = match &hot_run {
        Some(h) => Some((
            h.beside_words(&set_id)?,
            h.words()?,
            h.cheap_wallet(network)?,
        )),
        None => None,
    };
    let parentage = match &hot_run {
        // `--against MD1_CARD` from an `upgrade` with `--hot` only (spec §7
        // `create`'s closing checklist, r176 I-1, r177 M-3, N-4).
        Some(h) => h.parentage_step(
            a,
            network,
            up.is_some() && h.seat.is_some(),
            !a.sibling.is_empty() || !a.bundle_card.is_empty(),
        )?,
        None => None,
    };
    let compromised: Vec<String> = a
        .compromised
        .iter()
        .enumerate()
        .map(|(k, t)| sibling::resolve_id("--compromised", k + 1, t, &given))
        .collect::<Result<_, _>>()?;

    let refuge_views = mr_codec::kits::refuge_views(&kc, &roles)?;
    let public_plates = kitrun::plate_lines(&kits, &plate_keys, &card_ties, &nb, kc.later.as_ref());
    let typed_kits = kitrun::kit_views(
        &kits,
        &roles,
        &kitrun::KitText {
            nb: &nb,
            seeds: kit_seeds,
            md1: up.is_some().then_some(fps_added),
            later: kc.later.as_ref(),
        },
        &refuge_views,
        &public_plates,
    );
    // API §3.7: complete views at this exact boundary. Keep later root
    // fallible calls and every output channel at their existing sites.
    io.record_kits(&typed_kits);
    // API M0R §6.1: each row's hand-out needs, only for an `Io` that asks
    // (`api::create_typed`'s): the call runs the row sweeps once more, so
    // `mr create` and `api::create` do not make it.
    if io.wants_row_needs() {
        io.record_row_needs(&mr_codec::kits::row_needs(&kc)?);
    }

    // The report: the epoch axis. On a card with two or more shapes each
    // shape's block opens with its name (spec §3 *Shapes*: "shape k (id …)"
    // beside every block).
    if !more.is_empty() {
        r.line(c.shape(0)?.label());
    }
    r.line(describe::delta_line(&axis));
    if axis.has_axis() {
        r.line(guard::delta_duration(&axis));
    } else {
        r.line(
            "no epoch axis: this card has one epoch, e = 0, and never ends; its members are (0, s) for each slot s (§5)",
        );
        if s_count == 1 {
            // Spec §5 "No epoch axis": the S = 1 suggestion.
            // An addendum whose first wallet no md1 card holds has no md1
            // card below (errata E164).
            r.line(if c.first_member().is_err() {
                "with one slot and no delta this card describes one wallet, member (0, 0): the mr1 card is that wallet, plus a header"
            } else {
                "with one slot and no delta this card describes one wallet, member (0, 0): the mr1 card is that wallet, the (0, 0) md1 card below, plus a header; the md1 card alone loses the seat map, and with it the seating by letter that kits by role rely on (§5c)"
            });
        }
    }
    // The preset's Δ line: only when the preset wrote the run's Δ, never beside
    // a `--shapes` block's own `delta-blocks` line, like `--delta-blocks`
    // (spec §7 *Template presets*; Build impact (15)).
    if preset.is_some()
        && a.delta_blocks.is_none()
        && spec0.is_none_or(|s| s.delta_blocks.is_none())
    {
        r.line(format!(
            "Δ = {} blocks ≈ {} at 9.5 to 10.5 minutes per block, from the preset",
            fmt_int(i128::from(guard::SUGGESTED_DELTA_BLOCKS)),
            guard::delta_duration(&EpochAxis {
                delta_height: Some(guard::SUGGESTED_DELTA_BLOCKS),
                ..EpochAxis::none()
            })
            .trim_start_matches("1 epoch ≈ ")
        ));
    }
    let off_suggestion = axis
        .delta_height
        .is_some_and(|d| d != guard::SUGGESTED_DELTA_BLOCKS)
        || axis
            .delta_time
            .is_some_and(|d| d != guard::SUGGESTED_DELTA_SECONDS);
    if off_suggestion {
        r.line(policy::suggested_delta());
    }
    if axis.delta_time.is_some() {
        // Spec §5: "prints for a time delta that its set ends by 2038 in
        // this release".
        r.line(
            "a time delta: this set's time locks end by 2038-01-19 in this release (§5); `create` suggests heights",
        );
    }
    r.lines(describe::anchor_lines(&ev));
    if let Some(y) = horizon {
        let hi = guard::e_hi(&ev, tip, u32::from(y));
        let cost = guard::scan_cost(hi + 1, ev.slot_count() as u64);
        r.line(format!(
            "horizon: {y} years: the heir's default scan covers epochs 0 … {} ({} descriptors, {})",
            fmt_int(i128::from(hi)),
            fmt_int(i128::from(cost.descriptors)),
            policy::scan_time(cost.descriptors)
        ));
    }

    // The table, its rows against the units, the guardrails' verdicts.
    // Shape 0's slot table and row echo in card seats too (J3 Build impact
    // (14)): identity on a base card, an addendum's mapping otherwise.
    r.lines(
        policy::table_lines(&ev, pol.marks.as_deref(), &source)
            .into_iter()
            .map(|l| mr_codec::card::in_card_seats(&l, &shape0_seats)),
    );
    r.lines(
        policy::echo_rows(&ev)
            .into_iter()
            .map(|l| mr_codec::card::in_card_seats(&l, &shape0_seats)),
    );
    r.lines(pol.lines.iter().cloned());
    for flag in &unneeded {
        r.warn(policy::unneeded_text(flag, verb));
    }
    // A warning that reads the same for every shape prints once, as on a card
    // of one shape.
    let of_every_shape =
        |w: &String| pol.warnings.contains(w) && more_pols.iter().all(|p| p.warnings.contains(w));
    for w in &pol.warnings {
        r.warn(if of_every_shape(w) {
            w.clone()
        } else {
            format!("shape 0: {w}")
        });
    }
    if describe::internal_key_spendable(&t.descriptor) && policy::row_tunes_lock(&ev) {
        // Batch 1, item (2): on a card with two or more shapes the notice names
        // its shape, so each shape's prints once.
        if more.is_empty() {
            r.warn(describe::TR_KEY_PATH_NOTICE);
        } else {
            r.warn(format!("shape 0: {}", describe::TR_KEY_PATH_NOTICE));
        }
    }
    if a.preset.as_deref().is_some_and(|p| p.trim() == "classic") {
        if let Some(w) =
            policy::classic_repeat_warning(&rows, walk.units.len(), &ev, tip, horizon_years)
        {
            r.warn(w);
        }
    }
    // Spec §5b: a `--shapes` block's `slots classic` warns as `--preset
    // classic` does, naming its shape on a card of two or more.
    let classic =
        |s: &shapes::Slots| matches!(s, shapes::Slots::Preset(p) if p.trim() == "classic");
    if a.shapes.is_some() && spec0.is_some_and(|s| classic(&s.slots)) {
        if let Some(w) =
            policy::classic_repeat_warning_block(&rows, walk.units.len(), &ev, tip, horizon_years)
        {
            r.warn(if more.is_empty() {
                w
            } else {
                format!("shape 0: {w}")
            });
        }
    }
    r.lines(policy::scan_lines(&ev, tip, horizon_years));
    // The later shapes' blocks, as shape 0's (spec §6 *Per shape*).
    for (((x, b), mev), p) in more.iter().zip(&built).zip(&more_evs).zip(&more_pols) {
        let to_card = |l: String| mr_codec::card::in_card_seats(&l, &x.mapping);
        r.line(c.shape(x.k)?.label());
        r.line(describe::delta_line(&b.axis));
        if b.axis.has_axis() {
            r.line(guard::delta_duration(&b.axis));
        }
        r.lines(describe::anchor_lines(mev));
        // Batch 1, item (2): the horizon line of each later shape with an epoch
        // axis, in its block, as shape 0's.
        if let Some(y) = horizon.filter(|_| b.axis.has_axis()) {
            let hi = guard::e_hi(mev, tip, u32::from(y));
            let cost = guard::scan_cost(hi + 1, mev.slot_count() as u64);
            r.line(format!(
                "horizon: {y} years: the heir's default scan covers epochs 0 … {} ({} descriptors, {})",
                fmt_int(i128::from(hi)),
                fmt_int(i128::from(cost.descriptors)),
                policy::scan_time(cost.descriptors)
            ));
        }
        r.lines(
            policy::table_lines(mev, p.marks.as_deref(), &b.source)
                .into_iter()
                .map(to_card),
        );
        r.lines(policy::echo_rows(mev).into_iter().map(to_card));
        r.lines(p.lines.iter().cloned());
        for w in p.warnings.iter().filter(|w| !of_every_shape(w)) {
            r.warn(format!("shape {}: {w}", x.k));
        }
        // Batch 1, item (2): the taproot key-path notice of a later shape.
        if describe::internal_key_spendable(&x.template.descriptor) && policy::row_tunes_lock(mev) {
            r.warn(format!("shape {}: {}", x.k, describe::TR_KEY_PATH_NOTICE));
        }
        if a.shapes.is_some() && classic(&x.spec.slots) {
            let (rows, _, _) = slots_of(&x.spec.slots, &x.walk, x.turn.as_ref(), verb)?;
            if let Some(w) = policy::classic_repeat_warning_block(
                &rows,
                x.walk.units.len(),
                mev,
                tip,
                horizon_years,
            ) {
                r.warn(format!("shape {}: {w}", x.k));
            }
        }
        r.lines(policy::scan_lines(mev, tip, horizon_years));
    }
    // Spec §3 *Card length* (journeys round 6 fix-list items, item 3): the
    // kits' digest lines carry the same words.
    r.line(format!("card length: {card_length}"));

    // The card.
    r.line(format!("set id: {set_id}"));
    r.line(format!("card digest: {}", c.digest().to_hex()));
    // A successor (spec §5d *Reports*; D-AS6): AT8 and AT9 as a reader of the
    // new card sees them, then AT77 and AT89's dropped lines by seat.
    if let Some(ch) = chain
        .as_ref()
        .filter(|x| matches!(x.kind, chainrun::Kind::CarryOver | chainrun::Kind::Room))
    {
        let mut cards: Vec<Card> = ch.cards.iter().map(|x| x.card.clone()).collect();
        cards.push(c.clone());
        if let Some(rep) = mr_codec::chain::report(&cards, cards.len() - 1) {
            r.lines(rep.lines);
            // A carried shape that the cards given let the owner use at
            // later epochs than this card's own default scan reaches.
            for x in &rep.carried {
                let mut old = 0;
                for (i, g) in cards[..cards.len() - 1].iter().enumerate() {
                    let years = g
                        .header
                        .horizon
                        .map_or(guard::DEFAULT_HORIZON_YEARS, u32::from);
                    for k in 0..g.shape_count() {
                        if g.shape(k)?.display_hex() == x.id {
                            let gev = mr_codec::chain::set_evaluator(&cards, i, k)?;
                            old = old.max(guard::e_hi(&gev, tip, years));
                        }
                    }
                }
                let mine = match x.k.checked_sub(1) {
                    None => &ev,
                    Some(j) => &more_evs[j],
                };
                let new = guard::e_hi(mine, tip, horizon_years);
                if old > new {
                    r.warn(mr_codec::chain_text::carried_epochs(x.k, &x.id, old, new));
                }
            }
        }
        // AT77's hot line sits at the hot seat's place (plan H6).
        let mut seat_lines = ch.seat_lines.clone();
        if let (Some(hc), Some(hr)) = (&ch.hot, &hot_run) {
            if let Some(l) =
                hotrun::at77_hot_line(hc, &hr.plan.child, hr.child_letter(), rounds[&hc.h])
            {
                seat_lines.push((hc.h, l));
            }
        }
        seat_lines.sort_by_key(|(i, _)| *i);
        r.lines(seat_lines.into_iter().map(|(_, l)| l));
    }
    r.lines(role_lines);
    r.lines(letter_prints);
    r.secret_lines(seedrun::letter_lines(kit_seeds, &letters.letters));
    r.lines(seedrun::block_table());
    r.lines(seedrun::prints(kit_seeds, network));
    for l in &same_seed_lines {
        r.warn(l.clone());
    }
    r.lines(children_lines);
    if !fps_on {
        let creator_seats: Vec<String> = creator_seats(&roles, &letters.letters)
            .into_iter()
            .map(|i| nb.seat(i))
            .collect();
        let closed: Vec<&str> = roles
            .iter()
            .filter(|x| kc.card_mode(x).is_some_and(|m| m.closed()))
            .map(|x| x.name.as_str())
            .collect();
        let keyed = match (up, &chain) {
            (Some(u), _) if u.md1.fully_keyed() => seedrun::Keyed::All,
            (Some(u), _) if (0..letters.letters.len() as u8).any(|i| u.keyed(i)) => {
                seedrun::Keyed::Some
            }
            (None, Some(ch)) if ch.pubkeys && (0..ch.m).all(|i| ch.used.contains(&i)) => {
                seedrun::Keyed::All
            }
            (None, Some(ch)) if ch.pubkeys => seedrun::Keyed::Some,
            _ => seedrun::Keyed::None,
        };
        r.line(seedrun::nofp_consequences(&creator_seats, &closed, keyed));
        r.line(seedrun::SEED_CHANGE_NEW_ROUNDS);
    } else {
        r.line(seedrun::FP_COST);
        // Given mk1 plates that all carry their origin fingerprint already
        // verify: nothing to re-mint (errata E53 nit; journey J5 N-3). A
        // record always carries a fingerprint, but says nothing of the
        // plates engraved from it (errata E53 Minors review r1, M7; spec
        // L10786-10788: the line is printed whenever `upgrade` adds them).
        // The hot seat (`None`: its key is a seed's child) proves no plate
        // either: an earlier plate of it, if any, still fails `verify
        // --keys` (errata E53 Minors review fold r2, M-1).
        let keys_carry_fps = !cold_inputs.is_empty()
            && cold_inputs.iter().all(|k| {
                k.as_ref()
                    .is_some_and(|k| k.is_plate() && k.fingerprint.is_some())
            });
        r.line(if fps_added && keys_carry_fps {
            uprun::REMINT_KEYED
        } else if fps_added {
            uprun::REMINT
        } else {
            seedrun::MINT_WITH_FINGERPRINT
        });
    }
    // A card without fingerprints checks no passphrase (errata E51
    // "fix-list Minors and Nits", journey J2 F15).
    r.line(if !fps_on {
        seedrun::PASSPHRASE_PRICE_NO_FP
    } else {
        seedrun::PASSPHRASE_PRICE
    });
    r.line(if strings.len() == 1 {
        "card:".to_owned()
    } else {
        format!("card ({} chunks):", strings.len())
    });
    for s in &strings {
        r.line(format!("  {s}"));
    }
    r.line(
        card_ties.line(
            public_plates
                .iter()
                .any(|l| mr_codec::ties::mints_untied(l)),
        ),
    );
    r.lines(tie_lines);
    r.lines(md1_lines);
    if let Some(w) = md1_warning {
        r.warn(w);
    }
    // `upgrade`: the (0, 0) proof, and what to replace (spec §6, §7).
    if up.is_some() {
        r.lines(proof_lines);
        // Spec §7 `upgrade` (r20 M6, r21 N5): two seeds that share a letter.
        if shared_letter {
            r.line(format!(
                "on this card, {} seated by fingerprint: it must carry its Fingerprints TLV",
                crate::app::seat::seats_are(&by_fp)
            ));
        }
        // Spec §4: two seats at one origin path only warn in `upgrade`.
        for w in &c.warnings {
            r.warn(w.to_string());
        }
        r.lines(deadline_lines);
        // Spec §6 "Upgrade and old md1 copies" (journeys r5 R5-8(c)): the
        // keep line, by the P-differs check: the printed md1 adds
        // fingerprints, or differs only in its bits (its causes but the
        // added Fingerprints TLV), or not at all.
        // The keep line's causes (spec §6, build readings of PR 50, item
        // 2): the paths only where P⁺ writes them in another form than the
        // given md1, its bits, then the chunking; none takes the general
        // line alone.
        // The given strings, each group typed after a string's start
        // joined to it.
        let mut given_strings: Vec<String> = Vec::new();
        for p in raw
            .iter()
            .flat_map(|x| x.md1.iter())
            .flat_map(|s| s.split_whitespace())
        {
            match given_strings.last_mut() {
                Some(cur) if !p.get(..3).is_some_and(|h| h.eq_ignore_ascii_case("md1")) => {
                    cur.push_str(p);
                }
                _ => given_strings.push(p.to_owned()),
            }
        }
        let causes = match up {
            Some(u) => {
                let given: Vec<&str> = given_strings.iter().map(String::as_str).collect();
                let md1 = c.md1_00()?;
                mr_codec::upgrade::keep_causes(&given, &u.input, &u.md1, &md1.strings, network)?
                    .join("; ")
            }
            None => String::new(),
        };
        r.lines(guard::upgrade_md1_lines(
            &set_id,
            printed_md1(&causes, fps_added),
        ));
        // Spec §6 "Upgrade and old md1 copies" (r109 I-2, r110 M-3): an
        // heir whose card is sealed or with an executor gives up the md1
        // copy and any loose mk1 plate at once; the printed md1 goes beside
        // that kit's re-mint lines (journeys r5 R5-8(c), reviews r164 M-1,
        // M-2, r165 M-2, r166 N-1).
        for heir in roles.iter().filter(|x| x.role.is_heir_kind()) {
            let (who, kit) = (heir.role.holder_word(), heir.label(&roles));
            match kc.card_mode(heir) {
                Some(mr_codec::kits::CardMode::Sealed) => r.line(format!(
                    "{who} {kit}'s card is sealed: take the md1 copy and any mk1 plate loose in that {who}'s kit into your keeping at once; when that copy lacks the fingerprints the printed one declares, retire it and put the (0, 0) md1 card printed above into the bag beside the re-mint sheet as its re-mint input, else put that copy there as that input; put the mk1 plates into the bag, since they show member (0, 0), where every pre-upgrade deposit sits"
                )),
                Some(mr_codec::kits::CardMode::Executor(h)) => r.line(format!(
                    "{who} {kit}'s card is with executor {h}: take the md1 copy and any mk1 plate loose in that {who}'s kit into your keeping at once; the (0, 0) md1 card printed above, kept once in executor {h}'s kit beside its re-mint lines, is the re-mint input: retire that copy when it lacks the fingerprints the printed one declares or when executor {h}'s kit already keeps an md1, else put it into that kit as its one md1; put the mk1 plates into executor {h}'s kit, since they show member (0, 0), where every pre-upgrade deposit sits"
                )),
                _ => {}
            }
        }
    }

    // The bundle list and the kits (spec §3, §5c); an entry given twice is
    // said here (review M13a r2 r2-n-2).
    r.lines(merge_notes);
    // §5c L7002-7003: "`--bundle-card` also lists it on the new card (§3)";
    // §7a step (3) (L11136-11139) gives a compromised card as `--sibling`
    // instead, so the listing is warned of (errata E51 item 6, review
    // r1-I-1).
    let mut listed: Vec<&String> = Vec::new();
    for g in given.iter().filter(|g| g.flag == "--bundle-card") {
        if let Some(id) = g.set_id.as_ref() {
            if compromised.contains(id) && !listed.contains(&id) {
                listed.push(id);
                r.warn(format!(
                    "set {id} is compromised and is listed on this card's bundle for good (§3); §7a step (3) gives a compromised card as `--sibling`, not `--bundle-card`"
                ));
            }
        }
    }
    r.lines(kitrun::bundle_lines(
        c.header.bundle.as_deref().unwrap_or_default(),
        &letters.letters,
        hot_run.as_ref().map(|h| h.plan.child.parent).or_else(|| {
            chain_hot
                .as_ref()
                .filter(|h| matches!(h.outcome, hotrun::SuccessorHot::Kept))
                .map(|h| h.entry.parent)
        }),
    ));
    // The hot child (spec §5c, §7 `create`): its history prints, the prints
    // before and beside its words (the words on stderr), the cheap hot
    // wallet, and its warnings.
    let mut checklist: Vec<String> = Vec::new();
    if let (Some(h), Some((beside, words, (wallet, check)))) = (&hot_run, hot_report) {
        r.lines(h.prints.iter().cloned());
        for w in &h.warnings {
            r.warn(w.clone());
        }
        r.lines(beside);
        r.secret_lines(words);
        r.lines(wallet);
        checklist.push(check);
        // A run from a public record (§9 Q43): the parentage check, a
        // required step after the hot device check.
        if let Some(step) = parentage {
            checklist.push(step);
        }
        for w in h.sibling_letter_warnings(&given) {
            r.warn(w);
        }
        // A record's child and parent count as a derived run's would (§5c
        // "Seed count"): the child by its fingerprint, the parent by its
        // letter when no seat holds it.
        let mut count = seed_count(
            &letters.letters,
            &letters.fingerprints,
            seed_set.as_ref(),
            &bundle,
        );
        if h.record.is_some() {
            let child_counted = letters.fingerprints.contains(&Some(h.child_fp()));
            count += usize::from(!child_counted);
            let l = h.plan.child.parent;
            let lettered = bundle.iter().any(|e| {
                matches!(
                    e,
                    header::BundleEntry::Account {
                        seed: header::AccountSeed::Letter { letter, child: None },
                        ..
                    } if *letter == l
                )
            });
            count += usize::from(!letters.letters.contains(&l) && !lettered);
        }
        r.lines(hotrun::seed_count_lines(count));
    }
    for l in &cross_lines {
        r.warn(l.clone());
    }
    r.lines(crosscard_impossible(&given, a.hot_child.is_some()));
    for l in &hot_cold_lines {
        r.warn(l.clone());
    }
    for l in &hot_slot_lines {
        r.warn(l.clone());
    }
    // Spec §7 kits (journeys r5 R5-8(c)): on an `upgrade` run each kit
    // with re-mint lines names the printed md1, "(engrave it from this
    // print)" when it adds fingerprints.
    if root_mode {
        let mut views = vec![rootrun::ShapeView {
            ev: &ev,
            mapping: (0..n0).collect(),
        }];
        views.extend(more.iter().zip(&more_evs).map(|(x, e)| rootrun::ShapeView {
            ev: e,
            mapping: x.mapping.clone(),
        }));
        r.lines(rootrun::report_lines(
            &roots,
            &letters.letters,
            hot_seat,
            hot_run.as_ref().map(|h| h.plan.child.parent),
            &roles,
            &views,
            &rootrun::seed_letters(seed_set.as_ref()),
            network,
        )?);
        for l in rootrun::g10b_lines(&letters.letters, hot_seat, &roles) {
            r.warn(l);
        }
    }
    kitrun::print_kits(
        &kits,
        &nb,
        kit_seeds,
        up.is_some().then_some(fps_added),
        kc.later.as_ref(),
        r,
    );
    // A record run prints no ms1 string of a root-made seed (§14.6: the
    // session showed and engraved every plate).
    if root_mode && record.is_none() {
        // An heir's child's plate and the hot child's, as ms1 strings
        // (spec §5c *Root mode*): in place of the `ms encode` mint lines.
        r.secret_lines(rootrun::plate_lines(
            &roots,
            &kits,
            hot_run.as_ref().and_then(|h| h.seed()),
        )?);
    }
    let mk_lines = kitrun::mk_encode_lines(&kits, &plate_keys, &card_ties, &nb, kc.later.as_ref());
    let shorter = kitrun::shorter_plate_line(&mk_lines);
    r.lines(mk_lines);
    r.lines(shorter);
    r.line(kitrun::keep_old_extra_plates(!kits.extras.is_empty()));
    io.record_other_plate_lines(&kitrun::other_plate_lines(&kits, &public_plates));
    if let (Some(ch), Some(x)) = (chain.as_ref(), &refused) {
        r.warn(chainrun::no_new_seat_warning(a, ch, &c, network, x)?);
    }
    // A later card (spec §5d *`create` prints no address*, *The order of an
    // addition*; D-AS6 places them): the order of an addition's three lines,
    // AT4 once per shape, AT5 per shape and seat.
    if let Some(ch) = chain.as_ref() {
        let d = c.digest().to_hex();
        // AT28, right before the order (spec §5e *The move check T21 on a
        // later card*; fold J slice J2).
        let kept_root = chainrun::t21_letters(a, ch, &c);
        if !kept_root.is_empty() {
            let given: Vec<Vec<String>> = ch.cards.iter().map(|x| x.strings.clone()).collect();
            let one_root = ch
                .root_letters
                .as_ref()
                .is_some_and(|v| v.roots().len() == 1);
            r.line(mr_codec::chain_text::at28(
                &kept_root, one_root, network, &strings, &given,
            ));
        }
        if ch.kind == chainrun::Kind::Addendum {
            r.lines(mr_codec::chain_text::order_of_an_addition(
                &set_id,
                &d,
                &network.to_string(),
            ));
        } else {
            // The order of a successor, then AT14 (spec §5d *The order of a
            // successor*).
            let base = &ch.cards[0].card;
            let all: Vec<&Card> = ch.cards.iter().map(|x| &x.card).collect();
            for l in removed_wallets(&all, &gone, &c) {
                r.warn(l);
            }
            let old_set_id = base.set_id().to_hex();
            r.lines(mr_codec::chain_text::order_of_a_successor(
                &set_id,
                &d,
                &old_set_id,
                &network.to_string(),
            ));
            r.line(mr_codec::chain_text::at14(&old_set_id, &d));
        }
        // The heir plate checks, right after the order (after AT14 on a
        // successor; spec §5e *New seats and replaced seats*; fold J slice
        // J2). A new-root successor's heir seats whose words it printed get
        // their day-0 line instead (plan step N).
        let words_printed: BTreeSet<u8> = roots
            .iter()
            .flat_map(|x| x.kit_root(tip.time).letters.into_iter().map(|(l, _)| l))
            .collect();
        r.lines(chainrun::heir_check_lines(
            a,
            ch,
            &c,
            &roles,
            network,
            &words_printed,
        ));
        // A successor's AT4 names the hot seat's path on the new card for a
        // shape that uses the hot seat (plan S-6); an addendum's has none.
        let hot_path: Option<String> = if ch.kind == chainrun::Kind::Addendum {
            None
        } else {
            chainrun::hot_seat_of(&c)
                .and_then(|h| c.card_seats().paths.get(usize::from(h)))
                .map(|p| mr_codec::plates::show_path(&mr_codec::hot::derivation_path(p)))
        };
        r.lines(chainrun::at4_lines(
            ch,
            &c,
            &strings,
            network,
            hot_path.as_deref(),
        ));
        r.lines(
            chainrun::at5_lines(ch, &c, &strings, network)
                .into_iter()
                .map(|(_, l)| l),
        );
    }
    if root_mode {
        r.lines(rootrun::passphrase_lines(&roots));
    }
    for w in &reuse_lines {
        r.warn(w.clone());
    }
    // §5c's compromised line names the run's hot child's parent, network
    // and tip (journeys r5 R5-6(b)).
    let cx = sibling::Compromised {
        parent: hot_run.as_ref().map(|h| h.plan.child.parent),
        network,
        tip,
    };
    // Spec §4, §7 `create`: the order of a move for a sibling on these
    // origin paths; the history print for one on other paths.
    // The cheap hot wallets named so far: one per run (errata E55 R5-6 (c));
    // the scan's text is spec PR 43's (the merge of the fix-list thread).
    let mut cheap = sibling::CheapCtx::default();
    for g in given.iter().filter(|g| g.flag == "--sibling") {
        if g.shares_paths(&seats) {
            r.lines(sibling::order_of_move(g, &kc.digest, network));
            // Spec §5c *Moves, re-mints and labels*: the every-kit clause
            // in every move run (r141 M-1), then the heir clause (r109 I-1).
            r.line(format!("  {}", sibling::every_kit_move(g)));
            if closed_heirs {
                r.line(format!("  {}", sibling::CLOSED_HEIR_MOVE));
            }
        } else {
            let hit = g.set_id.as_ref().is_some_and(|id| compromised.contains(id));
            r.line(sibling::history_print(
                g,
                hit.then_some(cx),
                hot_run.as_ref().map(|h| &h.plan.floors),
                &mut cheap,
            ));
            // The history print describes a move in the same words (§5c);
            // a compromised card's line takes neither clause.
            if !hit {
                r.line(sibling::every_kit_move(g));
                if closed_heirs {
                    r.line(sibling::CLOSED_HEIR_MOVE);
                }
            }
        }
    }
    // §5c L7001-7002: the sweep line for every compromised card, one given
    // only as `--bundle-card` included (errata E51 item 6: additive, the
    // spec ties it to `--sibling`).
    let mut swept: Vec<&String> = given
        .iter()
        .filter(|g| g.flag == "--sibling")
        .filter_map(|g| g.set_id.as_ref())
        .collect();
    for g in given.iter().filter(|g| g.flag == "--bundle-card") {
        let Some(id) = g.set_id.as_ref() else {
            continue;
        };
        if compromised.contains(id) && !swept.contains(&id) {
            swept.push(id);
            r.line(sibling::history_print(g, Some(cx), None, &mut cheap));
        }
    }

    // Spending cost and signers (spec §7 `create`, presets).
    r.lines(cost);
    for l in more_cost {
        r.lines(l);
    }
    let (lines, warnings) =
        policy::signer_prints(&t.descriptor, &ev, tip, first, horizon_years, network);
    r.lines(lines);
    // The later shapes' signer lines and warnings, each named and in card
    // seats (spec §6 *Per shape*).
    let mut more_warnings: Vec<String> = Vec::new();
    for ((x, mev), &first) in more.iter().zip(&more_evs).zip(&more_first) {
        let (l, w) = policy::signer_prints(
            &x.template.descriptor,
            mev,
            tip,
            first,
            horizon_years,
            network,
        );
        let named = |m: &String| {
            format!(
                "shape {}: {}",
                x.k,
                mr_codec::card::in_card_seats(m, &x.mapping)
            )
        };
        r.lines(l.iter().map(named));
        more_warnings.extend(w.iter().map(named));
    }
    // A set no Jade registers or signs gets no Jade line in the checklist
    // (errata E51 "fix-list Minors and Nits", journey J2 F14).
    let jade = !warnings.iter().any(|w| {
        w.starts_with("Jade cannot register this set")
            || w.starts_with("Jade cannot sign this set's tap leaves")
            || w == "Jade cannot register any member of this set"
    });
    for w in warnings.into_iter().chain(more_warnings) {
        r.warn(w);
    }

    // The closing checklist (spec §6 "Unengraved sets", §7 `create`): the
    // library's lines, the signer, Jade and migrate-on-spend lines, each
    // non-English seed's consent line and the hot device check, and last
    // the signer screen (errata E47 order).
    let mut extra_seeds: Vec<char> = Vec::new();
    for x in &kits.extras {
        let l = letter_char(x.seed.letter);
        if !extra_seeds.contains(&l) {
            extra_seeds.push(l);
        }
    }
    let mut non_english = Vec::new();
    let mut consent = Vec::new();
    for x in &cold_seeds {
        if x.language() == mr_codec::seeds::SeedLanguage::English {
            continue;
        }
        let on: Vec<u8> = (0..seats.len() as u8)
            .filter(|&i| seeds_by_seat[usize::from(i)].is_some_and(|y| y.same_seed(x)))
            .collect();
        non_english.push((on, x.position(), x.language().display().to_owned()));
        consent.push(mr_codec::seeds::consent_warning(x.position(), x.language()));
    }
    // A seed with a passphrase: `mr verify`'s card form takes none yet, so
    // its step is records only (errata E52 R2-7; FOLLOWUP
    // `mr-m11-passphrase-prompt`), after every `mr verify --seeds` line
    // (review r1 N-4).
    let holder_kinds = |x: &mr_codec::seeds::Seed| {
        mr_codec::kits::seed_holder_kinds(
            &roles,
            &heir_modes,
            mr_codec::kits::SeedRef {
                letter: x.letter(),
                fingerprint: Some(x.master_fingerprint()),
            },
        )
    };
    let mut passphrase_seeds: Vec<guard::PassphraseSeed> = cold_seeds
        .iter()
        .filter(|x| x.has_passphrase())
        .map(|x| guard::PassphraseSeed {
            seed: x.position(),
            letter: letter_char(x.letter()),
            seats: (0..seats.len() as u8)
                .filter(|&i| seeds_by_seat[usize::from(i)].is_some_and(|y| y.same_seed(x)))
                .collect(),
            closed_holder: holder_kinds(x).0,
            loose_holder: holder_kinds(x).1,
            zero_seats: Vec::new(),
            hot_seat: hot_seat.filter(|_| {
                seed_set.iter().flat_map(|set| set.seeds.iter()).any(|c| {
                    c.child_of()
                        .is_some_and(|(p, _, _)| p != 0 && p == x.position())
                })
            }),
        })
        .filter(|p| !p.seats.is_empty() || p.hot_seat.is_some())
        .collect();
    // A seat the card declares `00000000` for: the step names its record in
    // the form the card declares (spec §6, spec PR 69 (2)).
    for p in &mut passphrase_seeds {
        p.zero_seats = mr_codec::kits::zero_seats_of(&kc, &p.seats)?;
    }
    let mut close = guard::Unengraved {
        set_id: set_id.clone(),
        digest: kc.digest.clone(),
        extra_plate_seeds: extra_seeds,
        non_english,
        replaces_set: given
            .iter()
            .any(|g| g.flag == "--sibling" && g.shares_paths(&seats)),
        network,
        passphrase_seeds,
        closed_heirs,
        sealed_heir,
        executor_heir,
        untied_possible,
        device_record: mr_codec::kits::closing_record_needed(&kc, &roles),
        keys_may_be_empty: mr_codec::kits::closing_keys_may_be_empty(&kc, &roles, &kits.kits),
        zero_seats: mr_codec::kits::closing_zero_seats(&kc, &roles)?,
        root: root_mode,
        new_roles: roles
            .iter()
            .any(|r| r.role == mr_codec::kits::Role::Executor && !r.listed.is_empty()),
        seedless_creator: roles.iter().any(|r| r.is_seedless_creator()),
        one_seed_card: kc.only_seed().is_some(),
    }
    .lines_on_chain(&chain_strings);
    // Spec §6 (journeys r6 R6-1, review r200 M-5): the signer-screen line is
    // printed once and last, so the library's own last line goes.
    close.pop();
    // The library's first line repeats the set id printed above.
    close.retain(|l| *l != format!("set id {set_id}"));
    // Errata E156: after the line that each holder runs.
    if let Some(x) = &refused {
        let at = close.iter().position(|l| l.starts_with("each co-signer"));
        close.insert(
            at.map_or(close.len(), |at| at + 1),
            mr_codec::chain_text::no_new_seat_item(x),
        );
    }
    // API M0R §6.3: each line's source, kept beside `close`, one entry per
    // line. `sourced` gives every line added since the last call its source.
    // The sources are kept by position: every append to `close` below is
    // followed by `sourced` with its source (or pushes its own entry). An
    // append without one would take the next block's source, and the lengths
    // would still agree.
    use mr_codec::api::typed::ChecklistSource;
    let mut sources: Vec<(ChecklistSource, Option<usize>)> = Vec::new();
    let sourced = |sources: &mut Vec<(ChecklistSource, Option<usize>)>,
                   close: &[String],
                   source: ChecklistSource| {
        sources.resize(close.len(), (source, None));
    };
    sourced(&mut sources, &close, ChecklistSource::UnengravedSet);
    if record.is_some() {
        // ST-RR-08 in K42's place (§14.6): the first card's T20 `verify` line.
        let k42 = mr_codec::error::t20_line(&network.to_string(), &set_id);
        let st_rr_08 = mr_codec::error::rr_t20_line(&network.to_string(), &set_id);
        for l in close.iter_mut().filter(|l| **l == k42) {
            l.clone_from(&st_rr_08);
        }
    }
    if root_mode {
        // Spec §7 `create` *Root mode: day-0 checks*: the heir plate checks
        // (each after the words prefix) and T8 per root.
        close.extend(rootrun::checklist_lines(
            &roots,
            &kits,
            network,
            &set_id,
            &chain_strings,
            record,
        ));
        sourced(&mut sources, &close, ChecklistSource::RootCheck);
    }
    close.extend(consent);
    sourced(&mut sources, &close, ChecklistSource::SeedLanguageConsent);
    if jade {
        close.push(JADE_16.to_owned());
        sourced(&mut sources, &close, ChecklistSource::Jade16);
    }
    close.push(mr_codec::handout::COLDCARD_FIRST_MATCH.to_owned());
    sourced(&mut sources, &close, ChecklistSource::ColdcardFirstMatch);
    // An epoch-less card has no older epoch to spend from (errata E53 nit).
    // (A card of several shapes: any shape's axis.)
    if ev.axis().has_axis() || more_evs.iter().any(|e| e.axis().has_axis()) {
        close.push(mr_codec::handout::MIGRATE_ON_SPEND.to_owned());
        sourced(&mut sources, &close, ChecklistSource::MigrateOnSpend);
    }
    close.extend(checklist);
    sourced(&mut sources, &close, ChecklistSource::HotCheck);
    // Spec §5c (journeys r6 R6-1): on a card with an untied seat possible,
    // the seat-check step and a line per sealed or executor-mode heir, just
    // before the signer-screen line.
    if untied_possible {
        close.push(seat_check_step(
            network,
            chain.as_ref(),
            roles.iter().any(|r| r.is_seedless_creator()),
        ));
        sourced(&mut sources, &close, ChecklistSource::SeatCheckStep);
        for role in roles.iter().filter(|x| {
            x.role.is_heir_kind()
                && heir_modes
                    .get(&x.name)
                    .is_none_or(mr_codec::kits::CardMode::closed)
        }) {
            let who = format!("{} {}", role.role.holder_word(), role.label(&roles));
            close.push(format!(
                "{who}'s cardless `--seat-lines` run prints no seat check: its pass ties their seed to the key this run was given, which their seat-key line holds, and your kit notes' `--seat-check` value ties the plate to that key: give that value to your `mr verify --keys` run, and hear that {who}'s run passed before the first deposit"
            ));
        }
        sourced(&mut sources, &close, ChecklistSource::HeirSeatLine);
    }
    // Spec §7 `create` *Root mode: day-0 checks* ("Signer-screen line per
    // shape"): once per shape, after every `verify` line; on a `--root` run
    // the destroy line (§7 `mr root`) follows them as the very last line.
    for k in 0..c.shape_count() {
        close.push(mr_codec::error::signer_screen_line(k, &c.shape(k)?.label()));
        sources.push((ChecklistSource::SignerScreen, Some(k)));
    }
    if root_mode {
        close.push(if record.is_some() {
            mr_codec::error::rr_destroy_line()
        } else {
            mr_codec::error::destroy_line()
        });
        sourced(&mut sources, &close, ChecklistSource::DestroyRoot);
    }
    r.line("closing checklist:");
    let checklist: Vec<String> = close
        .iter()
        .map(|l| format!("  - {}", nb.line(l)))
        .collect();
    r.lines(checklist.clone());
    io.record_closing_checklist(&checklist);
    debug_assert_eq!(sources.len(), close.len());
    let items: Vec<mr_codec::api::typed::ChecklistItem> = close
        .iter()
        .zip(&sources)
        .map(|(l, (source, shape))| mr_codec::api::typed::ChecklistItem {
            source: *source,
            shape: *shape,
            text: nb.line(l),
        })
        .collect();
    io.record_closing_items(&items);
    if root_mode && record.is_none() {
        // Once every check of the run has passed (spec §5c *Root mode*, "The
        // root plate's form"): each root's ms1 string to engrave.
        r.secret_lines(rootrun::root_plate_lines(&roots)?);
    }
    // AT32, `create --addendum-to`'s last line on stdout (spec §5e *New
    // seats and replaced seats*; fold J slice J2).
    if chain
        .as_ref()
        .is_some_and(|ch| ch.kind == chainrun::Kind::Addendum)
    {
        r.line(mr_codec::chain_text::AT32);
    }
    Ok(crate::app::exit_codes::SUCCESS)
}

/// Spec §5c (journeys r6 R6-1, review r200 M-5; journeys r7 R7-2, review
/// r233 M-3: a seat check covers every seat's key, so the run is given
/// seeds and plates for every seat): the closing checklist's seat-check
/// step on a card with an untied seat possible.
fn seat_check_step(
    network: Network,
    chain: Option<&chainrun::ChainRun>,
    seedless_creator: bool,
) -> String {
    // Spec §5d: on an addendum or a successor run the command ends with
    // `<chain cards>` (as AT4 prints them), without which a parent seat's
    // plate meets AT10 (whole-diff r1 O1).
    let chain_cards = chain.map_or_else(String::new, |ch| {
        let given: Vec<Vec<String>> = ch.cards.iter().map(|c| c.strings.clone()).collect();
        format!(" {}", mr_codec::chain_text::chain_cards(&given))
    });
    format!(
        "before the first deposit, compare the seat check of every seat a plate fills with that seat's holder's (`mr verify {} --network {network}{} --keys \"KEY_1\" \"KEY_2\"{chain_cards}`{}, given a key for every seat, prints each plate's; a holder reads their own on their seed's line of the `mr verify` run with their own seed that their kit names, or, for a seed with a passphrase left out of that run, on their device record's line (\"record K → seat @I, sc:X\"); never keep your own seat's value beside your seed: with the seed it tests the passphrase){}",
        guard::CARD_PLACEHOLDER,
        // A creator who holds no seed (W-14 stage 2): the command takes no
        // `--seeds`.
        if seedless_creator { "" } else { " --seeds -" },
        if seedless_creator {
            String::new()
        } else {
            format!(
                " (at its seeds prompt, SEEDS; {})",
                mr_codec::kits::PASSPHRASE_CLAUSE
            )
        },
        chain.map_or_else(String::new, |_| {
            format!(". {}", mr_codec::chain_text::NEW_SEAT_PLATES)
        }),
    )
}

/// Spec §7 `create` (§7a, §9 Q4, Q5): the closing checklist's Jade line.
const JADE_16: &str = "a Jade holds at most 16 registrations: delete old members' registrations before registering new ones";

/// Spec §5c "Seed count" (r19 M6): the seeds an heir gives `export`
/// together: each seat's seed (by fingerprint, else letter), each given
/// seed (the hot child included), and each lettered bundle entry's seed
/// that neither names (errata E47).
fn seed_count(
    letters: &[u8],
    fps: &[Option<Fingerprint>],
    seeds: Option<&mr_codec::seeds::SeedSet>,
    bundle: &[header::BundleEntry],
) -> usize {
    let mut by_fp: BTreeSet<Fingerprint> = BTreeSet::new();
    let mut by_letter: BTreeSet<u8> = BTreeSet::new();
    for s in seeds.iter().flat_map(|set| set.seeds.iter()) {
        by_fp.insert(s.master_fingerprint());
    }
    let seed_letters: BTreeSet<u8> = seeds
        .iter()
        .flat_map(|set| set.seeds.iter())
        .map(mr_codec::seeds::Seed::letter)
        .collect();
    for (i, l) in letters.iter().enumerate() {
        match fps.get(i).copied().flatten() {
            Some(f) => {
                by_fp.insert(f);
            }
            None if !seed_letters.contains(l) => {
                by_letter.insert(*l);
            }
            None => {}
        }
    }
    for e in bundle {
        if let header::BundleEntry::Account {
            seed:
                header::AccountSeed::Letter {
                    letter,
                    child: None,
                },
            ..
        } = e
        {
            if !letters.contains(letter) && !seed_letters.contains(letter) {
                by_letter.insert(*letter);
            }
        }
    }
    by_fp.len() + by_letter.len()
}

/// Spec §5c, §9 Q39 (*default*, errata E47 amendment, Build impact (4)):
/// on a run given `--hot-child` (in `create` or `upgrade`, with or without
/// `--hot`), one line per given md1 card with a seat that no fingerprint,
/// identified key or candidate key decides, naming those seats: "the
/// cross-card hot/cold check was not possible for md1
/// `<policy id prefix>`'s seats `@i, …`: no fingerprints and no
/// `--sibling-keys` tie them to the hot child (§5c)", the seats joined as
/// the refusals join them ([`sibling::seat_list`] with "and").
///
/// A declared `00000000` is no fingerprint ([`sibling::real`], review M13b
/// r6 I-2). A seat's identified key is its `--sibling-keys` key identified
/// with it, else its Pubkeys TLV key (review M13b r7 I-1), so a seat the
/// Pubkeys TLV keys is decided. Its candidate keys are the unbound keys
/// that filled its path's undistinguished seats (review M13b r6 I-1).
/// `mr1` cards are not listed (their letters reach the letter-only print),
/// nor is the md1 `upgrade` sets aside, which is out of `given` by then.
/// One md1 given twice is one card, one line: a seat any of its
/// occurrences decides is not listed (review Q39 r1 M1).
/// A run without `--hot-child` has no hot child and no such print. The
/// line quotes only bounded public values: the md1's 8-hex id prefix (its
/// name) and seat indices.
fn crosscard_impossible(given: &[sibling::Given], hot_child: bool) -> Vec<String> {
    if !hot_child {
        return Vec::new();
    }
    // One md1 given twice (`--sibling` and `--bundle-card`, or a flag
    // repeated) is one card: its occurrences group by bundle entry, the
    // identity the bundle list merges by ([`kitrun::merge`]), in first
    // appearance order, and a seat any occurrence decides is decided for
    // the card (review Q39 r1 M1).
    let mut cards: Vec<(&mr_codec::header::BundleEntry, Vec<&sibling::Given>)> = Vec::new();
    for g in given.iter().filter(|g| g.md1.is_some()) {
        match cards.iter_mut().find(|(e, _)| **e == g.entry) {
            Some((_, gs)) => gs.push(g),
            None => cards.push((&g.entry, vec![g])),
        }
    }
    // Whether occurrence g decides seat j: a real fingerprint, an
    // identified key, or candidate keys (beyond g's seats it decides none).
    let decided = |g: &sibling::Given, candidates: &[Vec<bitcoin::bip32::Xpub>], j: usize| {
        j < g.paths.len()
            && (sibling::real(g.fps[j]).is_some()
                || g.identified_keys[j].is_some()
                || !candidates[j].is_empty())
    };
    cards
        .into_iter()
        .filter_map(|(_, gs)| {
            let read: Vec<_> = gs.iter().map(|g| (*g, g.candidates())).collect();
            let seats = gs.iter().map(|g| g.paths.len()).max().unwrap_or(0);
            let open: Vec<usize> = (0..seats)
                .filter(|&j| !read.iter().any(|(g, c)| decided(g, c, j)))
                .collect();
            (!open.is_empty()).then(|| {
                format!(
                    "the cross-card hot/cold check was not possible for {}'s seats {}: no fingerprints and no `--sibling-keys` tie them to the hot child (§5c)",
                    gs[0].name,
                    sibling::seat_list(&open, "and")
                )
            })
        })
        .collect()
}

/// The verdict on the key plates given ([`mr_codec::ties`]) against every
/// shape of the card made, `shapes`, whose seats' keys are `inputs`, and of
/// the chain cards given. Returns the report's lines; a run without a key
/// plate has none.
#[allow(clippy::too_many_arguments)]
fn judge_plates(
    shapes: Vec<(&md_codec::Descriptor, Vec<u8>)>,
    inputs: &[KeyInput],
    hot_key: Option<&KeyInput>,
    chain: Option<&chainrun::ChainRun>,
    seeds: Option<&[mr_codec::seeds::Seed]>,
    verb: SeatVerb,
    accept: bool,
    funded: bool,
    network: Network,
    r: &mut Report,
) -> Result<Vec<String>, Failure> {
    use crate::app::ties::{Given, Held, declared, keys_of};
    use mr_codec::ties::{CardKeys, Judged};
    // The keys as given: a derived key and a placeholder have no position.
    let given: Vec<KeyInput> = inputs
        .iter()
        .chain(hot_key)
        .filter(|k| k.position > 0)
        .cloned()
        .collect();
    if !given.iter().any(KeyInput::is_plate) {
        return Ok(Vec::new());
    }
    let used: BTreeSet<u8> = shapes.iter().flat_map(|(_, s)| s.iter().copied()).collect();
    // Each shape's seats, and each seat's fingerprint as the card made
    // declares it.
    let mapped: Vec<Vec<u8>> = shapes.iter().map(|(_, s)| s.clone()).collect();
    let made: BTreeMap<u8, Fingerprint> = shapes
        .iter()
        .flat_map(|(d, s)| {
            d.tlv
                .fingerprints
                .iter()
                .flatten()
                .filter_map(|(j, f)| Some((*s.get(usize::from(*j))?, Fingerprint::from(*f))))
        })
        .collect();
    let at = |i: usize| used.contains(&(i as u8));
    let first: Vec<Held> = inputs
        .iter()
        .enumerate()
        .filter(|(i, _)| at(*i))
        .map(|(i, k)| Held {
            seat: i as u8,
            path: k.path.clone(),
            xpub: k.xpub,
        })
        .collect();
    let cards: Vec<Card> = chain.map_or_else(Vec::new, |ch| {
        ch.cards
            .iter()
            .enumerate()
            .filter(|(i, _)| ch.chain.dup_of(*i).is_none())
            .map(|(_, c)| c.card.clone())
            .collect()
    });
    let scs: Vec<_> = (0..cards.len())
        .map(|c| crate::app::common::chain_seating_card(&cards, c, network))
        .collect();
    let mut fps = declared(&scs);
    fps.extend(
        shapes
            .iter()
            .flat_map(|(d, _)| d.tlv.fingerprints.iter().flatten())
            .map(|(_, f)| Fingerprint::from(*f))
            .filter(|f| f.to_bytes() != [0u8; 4]),
    );
    let mut judged = Judged::new(&given, &fps);
    judged.add_card(
        &CardKeys {
            card: 0,
            digest: None,
            shapes,
            paths: inputs.iter().map(|k| k.path.clone()).collect(),
            keys: inputs
                .iter()
                .enumerate()
                .map(|(i, k)| at(i).then_some(k.xpub))
                .collect(),
        },
        &given,
    )?;
    // Spec §2 *ties*: the wallets that this run makes, whether every seat of
    // the card made has a declared fingerprint, and the plates of the seats
    // that stay, each with whether a card given declares its fingerprint for
    // its seat and path.
    if let Some(ch) = chain {
        for (n, seats) in mapped.iter().enumerate() {
            if ch.kind == chainrun::Kind::Addendum || seats.iter().any(|i| ch.changed.contains(i)) {
                judged.renewed.insert(n);
            }
        }
        judged.declared = !chainrun::undeclared(ch, &cards.iter().collect::<Vec<_>>(), &|i| {
            Some((inputs.get(usize::from(i))?.path.clone(), *made.get(&i)?))
        });
        for (i, k) in inputs.iter().enumerate() {
            if k.position == 0 || !k.is_plate() || !at(i) || ch.changed.contains(&(i as u8)) {
                continue;
            }
            let says = k
                .fingerprint
                .is_some_and(|f| cards.iter().any(|c| chainrun::declares(c, i, &k.path, f)));
            judged.kept.insert(k.position, says);
        }
    }
    let all = Given {
        keys: &given,
        seeds,
        verb,
    };
    for (c, sc) in scs.iter().enumerate() {
        judged.add_card(
            &CardKeys {
                card: c + 1,
                digest: Some(cards[c].digest().to_hex()),
                shapes: sc.shapes(),
                paths: sc.paths()?,
                keys: keys_of(&cards, c, network, &first, all)?,
            },
            &given,
        )?;
    }
    let said = judged.report(verb, &|_| true, accept, funded);
    for n in said.notes {
        r.note(n);
    }
    if let Some(e) = said.refusal {
        return Err(e.into());
    }
    for w in said.warnings {
        r.warn(w);
    }
    Ok(said.lines)
}

/// The warnings before the order of a successor (spec §5d *The order of a
/// successor*): the wallets of the replaced card's bundle list that a seed of
/// `gone` spends alone, one warning per seed; then the hot child of that list
/// that the new card `c` does not list any more, which its device spends, and
/// its parent seed; and each hot child that only an older card lists, when
/// its parent is in `gone`: until this run its parent was in use, and the run
/// that replaced the child said that its plate may stay. A wallet stands in
/// one warning only. `cards`: the cards given, the replaced one first.
fn removed_wallets(cards: &[&Card], gone: &BTreeSet<u8>, c: &Card) -> Vec<String> {
    use mr_codec::lost::{ListedWallet, listed_wallets};
    use mr_codec::lost_text::{listed_wallet, removed_child, removed_seed};
    let entries = |x: &Card| x.header.bundle.clone().unwrap_or_default();
    let kept = mr_codec::handout::child_entries(&entries(c));
    let mut old = Vec::new();
    for (n, x) in cards.iter().enumerate() {
        for h in mr_codec::handout::child_entries(&entries(x)) {
            if !kept.contains(&h) && !old.contains(&h) && (n == 0 || gone.contains(&h.parent)) {
                old.push(h);
            }
        }
    }
    let mut out = Vec::new();
    for &l in gone {
        let v: Vec<String> = listed_wallets(&entries(cards[0]), &BTreeSet::from([l]), None)
            .iter()
            .filter(|w| !matches!(w, ListedWallet::Child(h) if old.contains(h)))
            .map(listed_wallet)
            .collect();
        if !v.is_empty() {
            out.push(removed_seed(
                letter_char(l),
                &mr_codec::seeds::and_list(&v),
                v.len() > 1,
            ));
        }
    }
    for h in &old {
        out.push(removed_child(
            h,
            &listed_wallet(&ListedWallet::Child(*h)),
            gone.contains(&h.parent),
        ));
    }
    out
}

/// The run's inputs the kits' re-mint note names (spec §7 kit notes,
/// journeys r4 R4-2): the slot preset's name, every `--role`, the seat map
/// (as typed, else the letters the run seated, one per stored seat)
/// and (`create` only) the rounds, each as given, the consent flags the run
/// was given in the spec's order, each with its values, and
/// `--check-all-epochs`. Public values only: no passphrase, word or seed.
fn remint_inputs(
    a: &CreateRequest,
    upgrade: bool,
    seat_letters: &[u8],
    heirs: bool,
    tip: (i64, i64),
    hot: bool,
    shapes_text: Option<String>,
) -> mr_codec::kits::RemintInputs {
    // The history input that fixed the hot child's index (spec §7 kit
    // notes, journeys r6 R6-5(b)): the run's own values, and the cards it
    // was given.
    let mut hot_history: Vec<String> = Vec::new();
    if hot {
        for (flag, values) in [
            ("--first-hot-child", &a.first_hot_child),
            ("--retire-child", &a.retire_child),
            ("--hot-on", &a.hot_on),
            ("--compromised", &a.compromised),
            ("--accept-disproved-card", &a.accept_disproved_card),
        ] {
            hot_history.extend(values.iter().map(|v| format!("`{flag} {}`", v.trim())));
        }
        if !a.sibling.is_empty() || !a.bundle_card.is_empty() {
            hot_history.push(
                "the cards given as `--sibling` or `--bundle-card`, never a later card".to_owned(),
            );
        }
    }
    let mut consents: Vec<String> = Vec::new();
    for flag in mr_codec::kits::REMINT_CONSENT_FLAGS {
        let given = match flag {
            "--open-slot" => a.open_slot,
            "--accept-deadline" => a.accept_deadline,
            "--small-delta" => a.small_delta,
            "--accept-tip" => a.accept_tip,
            "--same-seed" => a.same_seed,
            "--lockup-slot" => a.lockup_slot,
            "--lockup-no-window" => a.lockup_no_window,
            "--reorder-slot" => a.reorder_slot,
            "--far-slot" => a.far_slot,
            "--accept-set-end" => a.accept_set_end,
            "--accept-anchor" => a.accept_anchor,
            "--accept-late-unlock" => a.accept_late_unlock,
            "--accept-typed-letter" => {
                consents.extend(
                    a.accept_typed_letter
                        .iter()
                        .map(|j| format!("{flag} {}", j.trim())),
                );
                false
            }
            // Tied to a seed's position in `--seeds`, which a keys-only
            // re-mint (what the note invites: a seed never supplies a cold
            // seat's key) does not give; they shape no byte of the card, so
            // the note leaves them out (errata E55 R5-8 (b); journey J7
            // M-3).
            "--accept-12-word" | "--accept-seed-language" => false,
            "--accept-tie-mismatch" => a.accept_tie_mismatch,
            "--hot-cold-seed" => a.hot_cold_seed,
            "--heir-holds-hot-path" => a.heir_holds_hot_path,
            _ => false,
        };
        if given {
            consents.push(flag.to_owned());
        }
    }
    mr_codec::kits::RemintInputs {
        typed_numbering: false,
        typed_numbers: std::collections::BTreeMap::new(),
        rows_files: Vec::new(),
        epochs: a.epochs,
        slot_preset: a
            .preset
            .as_deref()
            .map(str::trim)
            .filter(|p| *p != "none")
            .map(str::to_owned),
        roles: a.role.iter().map(|r| r.trim().to_owned()).collect(),
        // As `--seat-map` takes it: the typed text, else the letters the run
        // seated (from its seeds, `--word1` or the record), one per stored
        // seat: the kit knows the seat map whether or not it was typed, and
        // a re-mint from the note alone is refused without it (spec §7 kit
        // notes, R4-2).
        seat_map: Some(match a.seat_map.as_deref() {
            Some(m) => m.trim().to_owned(),
            None => seat_letters
                .iter()
                .map(|l| letter_char(*l).to_string())
                .collect::<Vec<_>>()
                .join(","),
        }),
        rounds: if upgrade {
            Vec::new()
        } else {
            a.round.iter().map(|r| r.trim().to_owned()).collect()
        },
        consents,
        checked_letters: Vec::new(),
        seed_letters: BTreeSet::new(),
        named_letters: a
            .accept_typed_letter
            .iter()
            .filter_map(|v| typed_j(v))
            .collect(),
        check_all_epochs: a.check_all_epochs,
        // On a `create` run, the template or its preset as the run took it
        // (journeys r5 R5-8(a)); `upgrade` re-mints from its md1.
        template_preset: if upgrade {
            None
        } else {
            a.template_preset.as_deref().map(|n| {
                preset_named(n).map_or_else(|_| n.trim().to_owned(), |(n, _)| n.to_owned())
            })
        },
        template: if upgrade { None } else { a.template.clone() },
        heir_cards: a.heir_card.iter().map(|v| v.trim().to_owned()).collect(),
        heirs,
        horizon: a.horizon,
        hot_history,
        tip: Some(tip),
        release: crate::app::common::release(),
        // The `--shapes` file as given, every block verbatim (spec §7
        // re-mint lines), and `--room` when it is not the default.
        // The text the run's one read returned (no second open of the file).
        shapes_file: if upgrade { None } else { shapes_text },
        room: a.room.filter(|&r| {
            r != if upgrade {
                0
            } else {
                mr_codec::layout::CREATE_ROOM
            }
        }),
        // The run sets these (`run_numbered`).
        stored_shapes: false,
        turned_rows: Vec::new(),
        // A later card's run sets it (`run_numbered`; J1 plan Q4).
        chain: None,
    }
}

/// How the printed (0, 0) md1 differs from the given one (spec §6
/// "Upgrade and old md1 copies", journeys r5 R5-8(c)): `causes` are the
/// P-differs check's causes other than the added Fingerprints TLV.
fn printed_md1(causes: &str, fps_added: bool) -> guard::PrintedMd1<'_> {
    if fps_added {
        guard::PrintedMd1::AddsFingerprints
    } else if causes.is_empty() {
        guard::PrintedMd1::Same
    } else {
        guard::PrintedMd1::BitsOnly(causes)
    }
}

/// FIX stdio contract D5, review I-1: `--slots -` notes that stdin was read to
/// its end. One test per nextest process (the flag is a first-wins
/// `OnceLock`); a terminal stdin notes nothing, so the test skips there.
#[cfg(test)]
mod slots_stdin_whole_text {
    use super::*;

    #[test]
    fn d5_slots_dash_notes_whole_text() {
        use std::io::IsTerminal;
        crate::app::common::clear_noted_here();
        if std::io::stdin().is_terminal() {
            // Terminal stdin: nothing to assert (nextest and CI give a null stdin, so the assert always runs there).
            return;
        }
        let t = template::parse_template("wsh(pk(@0))", TemplateKeys::Synthetic, Network::Testnet)
            .expect("template");
        let walk = unit_walk(&t.descriptor).expect("walk");
        let dash = PathBuf::from("-");
        let _ = table_rows_of(Some(&dash), None, &walk, "create");
        assert_eq!(
            crate::app::common::noted_here().as_deref(),
            Some("`--slots`")
        );
    }
}
