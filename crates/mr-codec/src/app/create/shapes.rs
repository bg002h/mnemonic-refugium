//! `create --shapes <file>` (spec §7 `create` *Shapes and root mode*, §3
//! *Shapes*): one block per shape, the file's grammar FI-4's (plan §3 FI-4).
//!
//! The grammar: blocks are separated by one or more empty lines; a line
//! starting `#` is a comment; every other line is `key value`, the key one
//! of
//!
//! - `template <template>` (in card seats) or `preset <name>` (a template
//!   preset: owner-heir, 2of3-heir, 3of5-2heirs, or any of them with
//!   `-tr`), exactly one;
//! - `slots none|classic|<rows file>` (required: there is no default slot
//!   table, §5b);
//! - `epochs` (no value), `delta-blocks N`, `delta-seconds S`,
//!   `anchor-height A`, `anchor-time A`, `own-wallet s,…`: as `create`'s
//!   flags of the same names, for this shape;
//! - `name <text>` (W-14 stage 2, spec §7 `create` *Refuge names*): the
//!   refuge's name. It does not reach the card.
//!
//! Block k is shape k (at most 8). Shape 0's template uses card seats `@0`
//! … `@(n₀−1)`; a later shape's any card seats.

use std::path::PathBuf;

use crate::api::typed::FailureKind;
use crate::app::common::{Failure, template_failure};
use crate::app::io::Io;
use mr_codec::Network;
use mr_codec::eval::Row;
use mr_codec::template::{self, Keys as TemplateKeys};
use mr_codec::walk::{UnitKind, Walk, leaf_units, unit_walk};

/// The most shapes a card holds (spec §3 *Shapes*: K = 1 … 8).
pub const MAX_SHAPES: usize = 8;

/// A shape's slot table source.
#[derive(Debug, Clone)]
pub enum Slots {
    /// A slot-table preset, `none` or `classic`.
    Preset(String),
    /// A rows file.
    File(RowsFile),
    /// A carried shape's rows 1 … S − 1 (a carry-over successor, step S of
    /// the J1 plan: `chainrun::carried_spec`); never read from a file.
    Rows(Vec<mr_codec::eval::Row>),
}

/// A block's rows file, read once: every use of its rows, and the re-mint
/// sheet, take the text that one read returned.
#[derive(Debug, Clone)]
pub struct RowsFile {
    /// The path as the `slots` line gives it.
    pub path: PathBuf,
    text: std::sync::Arc<std::sync::OnceLock<String>>,
}

impl RowsFile {
    fn new(path: &str) -> RowsFile {
        RowsFile {
            path: PathBuf::from(path),
            text: std::sync::Arc::default(),
        }
    }

    /// The file's text.
    pub fn read(&self) -> std::io::Result<&str> {
        if self.text.get().is_none() {
            let t = std::fs::read_to_string(&self.path)?;
            let _ = self.text.set(t);
        }
        Ok(self.text.get().map_or("", String::as_str))
    }
}

/// The rows files that `specs` name, each once, for the re-mint sheet: those a
/// `slots` line of [`stored_file`] still names as given. A turned block
/// (`stored`) names one of its own there.
pub(crate) fn rows_texts(
    specs: &[ShapeSpec],
    stored: &std::collections::BTreeMap<usize, StoredBlock>,
) -> Vec<mr_codec::kits::RowsText> {
    let mut out: Vec<mr_codec::kits::RowsText> = Vec::new();
    for (k, s) in specs.iter().enumerate() {
        let Slots::File(f) = &s.slots else { continue };
        if stored.get(&k).is_some_and(|b| b.rows_file.is_some()) {
            continue;
        }
        let name = f.path.display().to_string();
        if out.iter().any(|x| x.name == name) {
            continue;
        }
        // A file that no one read yet was refused before any kit is made.
        let text = f.read().unwrap_or("");
        out.push(mr_codec::kits::RowsText {
            name,
            rows: text
                .trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_owned)
                .collect(),
        });
    }
    out
}

/// One block of a `--shapes` file.
#[derive(Debug, Clone)]
pub struct ShapeSpec {
    /// The template text (a preset's expanded).
    pub template: String,
    /// The template preset's name, when the block gives `preset`.
    pub preset: Option<&'static str>,
    /// The slot table.
    pub slots: Slots,
    /// `epochs`.
    pub epochs: bool,
    /// `delta-blocks`.
    pub delta_blocks: Option<u32>,
    /// `delta-seconds`.
    pub delta_seconds: Option<u32>,
    /// `anchor-height`.
    pub anchor_height: Option<u32>,
    /// `anchor-time`.
    pub anchor_time: Option<u32>,
    /// `own-wallet`.
    pub own_wallet: Vec<usize>,
    /// `name`: the refuge's name (1 … 40 characters). Printed in the kit
    /// notes and `create`'s refuge texts only; on no card, in no hash.
    pub name: Option<String>,
}

const KEYS: &str = "template, preset, slots, epochs, delta-blocks, delta-seconds, anchor-height, anchor-time, own-wallet, name";

/// The longest refuge name, in characters (Unicode scalar values).
const NAME_MAX: usize = 40;

/// Why `text` is no refuge name (spec §7 `create` *Refuge names*),
/// the first of: empty or longer than [`NAME_MAX`]; a control character; a
/// leading or trailing space; a name an `earlier` block gave.
fn name_refusal(text: &str, earlier: &[Option<String>]) -> Option<String> {
    let count = text.chars().count();
    if count == 0 || count > NAME_MAX {
        // The name is never quoted: the line and block name it, and a
        // pasted secret is not printed (b017, b5-02).
        return Some(format!(
            "refuge name has {count} characters: a name has 1 … {NAME_MAX}"
        ));
    }
    if text.chars().any(char::is_control) {
        return Some(
            "refuge name holds a control character: use letters, digits, spaces and punctuation"
                .to_owned(),
        );
    }
    if text.starts_with(' ') || text.ends_with(' ') {
        return Some("refuge name begins or ends with a space".to_owned());
    }
    earlier
        .iter()
        .position(|n| n.as_deref() == Some(text))
        .map(|j| format!("refuge name is also block {j}'s"))
}

/// Reads and parses a `--shapes` file: the specs and the text as read (the
/// run's one read of the file; the re-mint sheet prints that text).
pub fn read(path: &std::path::Path, io: &mut dyn Io) -> Result<(Vec<ShapeSpec>, String), Failure> {
    let cannot =
        |e: &dyn std::fmt::Display| Failure::io(format!("`--shapes`: cannot read the file: {e}"));
    let text = if path.as_os_str() == "-" {
        let bytes = crate::app::common::stdin_bytes(None).map_err(|e| cannot(&e))?;
        // Stdin is read to its end (FIX stdio contract D5).
        crate::app::common::note_stdin_whole_text("`--shapes`");
        String::from_utf8(bytes).map_err(|_| cannot(&"stream did not contain valid UTF-8"))?
    } else {
        std::fs::read_to_string(path).map_err(|e| cannot(&e))?
    };
    // One leading byte-order mark is skipped (FIX stdio contract D6, §6j J4).
    let text = match text.strip_prefix('\u{feff}') {
        Some(t) => t.to_owned(),
        None => text,
    };
    let specs = parse(&text, io)?;
    Ok((specs, text))
}

/// Parses a `--shapes` file's text.
pub fn parse(text: &str, io: &mut dyn Io) -> Result<Vec<ShapeSpec>, Failure> {
    let text = text.replace("\r\n", "\n");
    let mut blocks: Vec<Vec<(usize, &str)>> = Vec::new();
    let mut cur: Vec<(usize, &str)> = Vec::new();
    for (n, raw) in text.split('\n').enumerate() {
        let l = raw.trim();
        if l.starts_with('#') {
            continue;
        }
        if l.is_empty() {
            if !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
            continue;
        }
        // The line's leading whitespace is dropped and its trailing kept: a
        // `name` keeps it (spec §7 *Refuge names*); every other
        // key trims its value.
        cur.push((n + 1, raw.trim_start()));
    }
    if !cur.is_empty() {
        blocks.push(cur);
    }
    if blocks.is_empty() {
        return Err(Failure::invalid("`--shapes`: the file holds no block"));
    }
    if blocks.len() > MAX_SHAPES {
        return Err(Failure::invalid(format!(
            "`--shapes`: a card has at most {MAX_SHAPES} shapes; the file holds {}",
            blocks.len()
        )));
    }
    let mut specs: Vec<ShapeSpec> = Vec::new();
    for (k, b) in blocks.iter().enumerate() {
        let earlier: Vec<Option<String>> = specs.iter().map(|x| x.name.clone()).collect();
        specs.push(block(k, b, &earlier, io)?);
    }
    Ok(specs)
}

fn block(
    k: usize,
    lines: &[(usize, &str)],
    earlier: &[Option<String>],
    io: &mut dyn Io,
) -> Result<ShapeSpec, Failure> {
    let mut seen: Vec<&str> = Vec::new();
    let mut template: Option<String> = None;
    let mut preset: Option<&'static str> = None;
    let mut slots: Option<Slots> = None;
    let mut spec_epochs = false;
    let (mut db, mut ds, mut ah, mut at) = (None, None, None, None);
    let mut own_wallet = Vec::new();
    let mut name: Option<String> = None;
    for &(n, l) in lines {
        let (key, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let value = rest.trim();
        let at_line =
            |why: String| Failure::invalid(format!("`--shapes` line {n} (block {k}): {why}"));
        if !KEYS.split(", ").any(|x| x == key) {
            // Even a short lowercase key can be the first word of a pasted seed.
            return Err(at_line(format!(
                "the line does not begin with a block key: {KEYS}"
            )));
        }
        if seen.contains(&key) {
            if key == "name" {
                io.record_failure(&FailureKind::ShapesLine { line: n, block: k });
            }
            return Err(at_line(format!("`{key}` is given twice in the block")));
        }
        seen.push(key);
        let number = |v: &str| -> Result<u32, Failure> {
            // Commas only between groups of three digits: `52,560`.
            let groups: Vec<&str> = v.split(',').collect();
            let digits = groups
                .iter()
                .all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()));
            let grouped = groups.len() == 1
                || (groups[0].len() <= 3
                    && !groups[0].starts_with('0')
                    && groups[1..].iter().all(|g| g.len() == 3));
            (digits && grouped)
                .then(|| groups.concat().parse::<u32>().ok())
                .flatten()
                .ok_or_else(|| {
                    at_line(format!(
                        "`{key}` takes a whole number, with commas only between groups of three digits (`52560` or `52,560`)"
                    ))
                })
        };
        match key {
            "template" => template = Some(value.to_owned()),
            "preset" => {
                let (name, t) = super::preset_named(value)?;
                preset = Some(name);
                template = Some(t.to_owned());
            }
            "slots" => {
                slots = Some(match value {
                    "none" | "classic" => Slots::Preset(value.to_owned()),
                    _ => Slots::File(RowsFile::new(value)),
                })
            }
            "epochs" => spec_epochs = true,
            "delta-blocks" => db = Some(number(value)?),
            "delta-seconds" => ds = Some(number(value)?),
            "anchor-height" => ah = Some(number(value)?),
            "anchor-time" => at = Some(number(value)?),
            "own-wallet" => {
                for v in value.split(',') {
                    own_wallet.push(v.trim().parse::<usize>().map_err(|_| {
                        at_line("`own-wallet` takes slot numbers, comma-separated".to_owned())
                    })?);
                }
            }
            "name" => {
                // What follows `name` and its first whitespace character,
                // trailing whitespace kept.
                if let Some(why) = name_refusal(rest, earlier) {
                    io.record_failure(&FailureKind::ShapesLine { line: n, block: k });
                    return Err(at_line(why));
                }
                name = Some(rest.to_owned());
            }
            _ => unreachable!("a block key"),
        }
    }
    let given = |x: &str| seen.contains(&x);
    if given("template") == given("preset") {
        return Err(Failure::invalid(format!(
            "`--shapes` block {k}: give one `template` or `preset` line"
        )));
    }
    let Some(slots) = slots else {
        return Err(Failure::invalid(format!(
            "`--shapes` block {k}: give its slot table: `slots none`, `slots classic` or `slots FILE` (a rows file); there is no default (§5b)"
        )));
    };
    Ok(ShapeSpec {
        template: template.expect("a template"),
        preset,
        slots,
        epochs: spec_epochs,
        delta_blocks: db,
        delta_seconds: ds,
        anchor_height: ah,
        anchor_time: at,
        own_wallet,
        name,
    })
}

/// The card seats a template text names (its `@j`, in text order).
pub fn seats_named(text: &str) -> Vec<u32> {
    let mut v = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        rest = &rest[at + 1..];
        let d: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(j) = d.parse() {
            v.push(j);
        }
        rest = &rest[d.len()..];
    }
    v
}

/// `text` with each `@j` written `@<f(j)>`.
pub fn renumber(text: &str, f: impl Fn(u32) -> u32) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        let d: String = rest.chars().take_while(char::is_ascii_digit).collect();
        match d.parse::<u32>() {
            Ok(j) => out.push_str(&f(j).to_string()),
            Err(_) => out.push_str(&d),
        }
        rest = &rest[d.len()..];
    }
    out.push_str(rest);
    out
}

/// The actual first-card numbering rule for later shapes: known typed seats
/// translate through shape0; new numbers remain literal card seats. A later block's text in card seats, in the typed order: the order a rows
/// file is written for ([`Turn`]).
pub(crate) fn later_typed_text(text: &str, first: &std::collections::BTreeMap<u32, u8>) -> String {
    renumber(text, |j| first.get(&j).map_or(j, |i| u32::from(*i)))
}

/// The block's template as the card stores it, when that is not how it was
/// typed (spaces aside): `typed` is its text in card seats.
pub(crate) fn stored_otherwise(typed: &str) -> Option<String> {
    let bare = |t: &str| t.replace(char::is_whitespace, "");
    let stored = canonical_order(typed);
    (bare(&stored) != bare(typed)).then_some(stored)
}

/// What a block of the `--shapes` file reads where the card stores it
/// otherwise than typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StoredBlock {
    /// Its template.
    pub template: String,
    /// The name of a rows file with its rows in the card's order, when its
    /// table is a rows file and its leaves were turned.
    pub rows_file: Option<String>,
}

/// The name of the rows file that holds block `k`'s rows as the card stores
/// them: never a name that a block of `specs` gives, whose rows are in the
/// typed order or another block's. No two blocks get one name: it ends in `k`.
pub(crate) fn stored_rows_name(given: &std::path::Path, k: usize, specs: &[ShapeSpec]) -> String {
    let mut name = given.display().to_string();
    loop {
        name = format!("{name}.stored{k}");
        let taken = |s: &ShapeSpec| matches!(&s.slots, Slots::File(f) if f.path.display().to_string() == name);
        if !specs.iter().any(taken) {
            return name;
        }
    }
}

/// The `--shapes` file's text with the `template` line of each block in
/// `stored`, and its `slots` line where the block has a rows file of its own
/// there, as the card stores them; every other line as given.
pub(crate) fn stored_file(
    text: &str,
    stored: &std::collections::BTreeMap<usize, StoredBlock>,
) -> String {
    let mut out = Vec::new();
    // The blocks as [`parse`] counts them: a comment line is in none.
    let (mut k, mut inside) = (0, false);
    for raw in text.lines() {
        let l = raw.trim();
        if l.starts_with('#') {
            out.push(raw.to_owned());
            continue;
        }
        if l.is_empty() {
            k += usize::from(inside);
            inside = false;
            out.push(raw.to_owned());
            continue;
        }
        inside = true;
        let key = l.split_once(char::is_whitespace).map_or(l, |(key, _)| key);
        out.push(match (key, stored.get(&k)) {
            ("template", Some(b)) => format!("template {}", b.template),
            (
                "slots",
                Some(StoredBlock {
                    rows_file: Some(f), ..
                }),
            ) => format!("slots {f}"),
            _ => raw.to_owned(),
        });
    }
    let mut out = out.join("\n");
    out.push('\n');
    out
}

/// The report's line for a block the card stores otherwise than typed. Up to
/// 0.1.0-alpha.6 `create` applied a rows file to the turned leaves unmoved, so
/// that version's re-mint sheet, typed in here, gives another digest: with a
/// rows file of its own (`rows_file`) the line says how to make that card.
pub(crate) fn stored_line(k: usize, block: &StoredBlock, turn: Option<&Turn>) -> String {
    let stored = &block.template;
    let old = if block.rows_file.is_some() {
        "; to make again a card that `mr` 0.1.0-alpha.6 or earlier made of this block, put this template in the shapes file and leave the rows file as it was, for that version did not move the rows (they did what that card's slot table says)"
    } else {
        ""
    };
    match turn {
        Some(t) => format!(
            "shape {k}: the card stores this template as {stored} (the leaf with the lowest seat first): {}. Each row's operations moved with their units, so a row does what it says of the template as typed; every template, unit and row of this shape printed from here on is the stored one{old}",
            t.units()
        ),
        None => format!(
            "shape {k}: the card stores this template as {stored}; every template of this shape printed from here on is the stored one"
        ),
    }
}

/// Complete create's first-card numbering after all later shapes are parsed.
/// Public planning separately rejects gaps or aliases rather than repairing them.
pub(crate) fn extend_first_numbering(
    first: &std::collections::BTreeMap<u32, u8>,
    used: &[u8],
) -> std::collections::BTreeMap<u32, u8> {
    let m = used
        .iter()
        .copied()
        .chain(first.values().copied())
        .max()
        .map_or(0, |x| x + 1);
    let mut all = first.clone();
    for c in 0..m {
        if !first.values().any(|v| *v == c) {
            all.insert(u32::from(c), c);
        }
    }
    all
}

/// Spec §3 *Shapes* canonical rules 4 and 9, as `create` writes a shape k ≥
/// 1 (L10111–10113): each `sortedmulti` / `sortedmulti_a` node's keys in
/// ascending card seats, and each tap branch with the subtree holding the
/// lower card seat first (a keyless subtree after one with a key). The
/// leaves keep their text, so the units follow the tap-leaf order.
pub fn canonical_order(text: &str) -> String {
    canonical_leaves(text).0
}

/// [`canonical_order`], with the leaves' order: entry i is the place, in the
/// text as typed, of the leaf the card stores at place i. Empty without a tap
/// tree.
fn canonical_leaves(text: &str) -> (String, Vec<usize>) {
    let t = sort_sortedmulti(text);
    match t.find("tr(") {
        Some(at) if at == 0 || !t.as_bytes()[at - 1].is_ascii_alphanumeric() => {
            let open = at + 3;
            let Some(close) = matching(&t, open - 1) else {
                return (t, Vec::new());
            };
            let inner = &t[open..close];
            match top_split(inner) {
                Some((key, tree)) => {
                    let (tree, leaves) = order_tree(tree, &mut 0);
                    (format!("{}{key},{tree}{}", &t[..open], &t[close..]), leaves)
                }
                None => (t, Vec::new()),
            }
        }
        _ => (t, Vec::new()),
    }
}

/// How the card turned a block's tap leaves ([`canonical_order`]): the walk of
/// the template as typed, and the typed unit each stored unit was. A rows
/// file is written in the typed units (`mr units` on the text as typed), so
/// each row is turned with the leaves.
#[derive(Debug, Clone)]
pub(crate) struct Turn {
    /// The walk of the template as typed.
    pub typed: Walk,
    /// Entry u: the typed unit that is stored unit u.
    from: Vec<usize>,
}

impl Turn {
    /// The turn of a block whose template, as typed and in card seats, is
    /// `text`; `None` when every unit keeps its number.
    pub fn of(text: &str, network: Network) -> Result<Option<Turn>, Failure> {
        let (_, leaves) = canonical_leaves(text);
        if leaves.iter().enumerate().all(|(i, t)| i == *t) {
            return Ok(None);
        }
        let t = template::parse_template(text, TemplateKeys::Synthetic, network).map_err(
            template_failure(
                text,
                "not a template",
                "a template is a descriptor such as wsh(multi(2,@0,@1,@2))",
            ),
        )?;
        let typed = unit_walk(&t.descriptor)?;
        let counts = leaf_units(&typed);
        let mut starts = Vec::with_capacity(counts.len());
        let mut at = 0;
        for c in &counts {
            starts.push(at);
            at += c;
        }
        // The leaves of the text and of the parsed tree are the same ones. The
        // root unit, the locks outside every branch, is no leaf's: it is last
        // and stays last.
        let root = matches!(typed.units.last(), Some(u) if u.kind == UnitKind::RootLocks);
        if counts.len() != leaves.len() || at + usize::from(root) != typed.units.len() {
            return Err(Failure::from(mr_codec::Error::Md(
                "the units of a turned tap tree do not match its leaves (a bug in `mr`; no card is made)"
                    .to_owned(),
            )));
        }
        let from = leaves
            .iter()
            .flat_map(|&l| starts[l]..starts[l] + counts[l])
            .chain(root.then_some(at))
            .collect();
        Ok(Some(Turn { typed, from }))
    }

    /// A row in typed units as the card stores it.
    pub fn stored(&self, row: &Row) -> Row {
        Row(self.from.iter().map(|&t| row.0[t]).collect())
    }

    /// The rows of the file, turned; a row the template refuses is refused
    /// first, by its typed unit.
    pub fn stored_rows(&self, rows: Vec<Row>) -> Result<Vec<Row>, mr_codec::Error> {
        for (i, row) in rows.iter().enumerate() {
            mr_codec::rows::check_row(&self.typed.units, i + 1, row)?;
        }
        Ok(rows.iter().map(|r| self.stored(r)).collect())
    }

    /// Each typed unit with its number on the card, in typed order.
    pub fn units(&self) -> String {
        let mut to: Vec<(usize, usize)> = self
            .from
            .iter()
            .enumerate()
            .map(|(stored, typed)| (*typed, stored))
            .collect();
        to.sort_unstable();
        to.iter()
            .map(|(typed, stored)| format!("typed unit {typed} is unit {stored}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The index of the bracket closing the one at `open`.
fn matching(t: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in t.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `t` split at its first top-level comma.
fn top_split(t: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    for (i, c) in t.char_indices() {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth -= 1,
            ',' if depth == 0 => return Some((&t[..i], &t[i + 1..])),
            _ => {}
        }
    }
    None
}

/// `tree` in rule 9's order, with the place each of its leaves had in the
/// text (`next` numbers them, left to right).
fn order_tree(tree: &str, next: &mut usize) -> (String, Vec<usize>) {
    let tree = tree.trim();
    let split = tree
        .strip_prefix('{')
        .and_then(|x| x.strip_suffix('}'))
        .and_then(top_split);
    let Some((a, b)) = split else {
        *next += 1;
        return (tree.to_owned(), vec![*next - 1]);
    };
    let (a, mut a_leaves) = order_tree(a, next);
    let (b, mut b_leaves) = order_tree(b, next);
    let low = |x: &str| seats_named(x).into_iter().min();
    let swap = match (low(&a), low(&b)) {
        (Some(x), Some(y)) => y < x,
        (None, Some(_)) => true,
        _ => false,
    };
    if swap {
        b_leaves.append(&mut a_leaves);
        (format!("{{{b},{a}}}"), b_leaves)
    } else {
        a_leaves.append(&mut b_leaves);
        (format!("{{{a},{b}}}"), a_leaves)
    }
}

fn sort_sortedmulti(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("sortedmulti") {
        let after = &rest[at + "sortedmulti".len()..];
        let name_len = if after.starts_with("_a(") {
            "sortedmulti_a(".len()
        } else if after.starts_with('(') {
            "sortedmulti(".len()
        } else {
            out.push_str(&rest[..at + "sortedmulti".len()]);
            rest = after;
            continue;
        };
        let open = at + name_len - 1;
        let Some(close) = matching(rest, open) else {
            break;
        };
        let args: Vec<&str> = split_all(&rest[open + 1..close]);
        let (k, keys) = args.split_first().unwrap_or((&"", &[]));
        let mut keys: Vec<&str> = keys.to_vec();
        keys.sort_by_key(|x| seats_named(x).first().copied().unwrap_or(u32::MAX));
        out.push_str(&rest[..=open]);
        out.push_str(k);
        for x in keys {
            out.push(',');
            out.push_str(x);
        }
        out.push(')');
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// `t` split at every top-level comma.
fn split_all(t: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut rest = t;
    while let Some((a, b)) = top_split(rest) {
        v.push(a);
        rest = b;
    }
    v.push(rest);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_canonical_order() {
        assert_eq!(
            canonical_order("wsh(or_d(sortedmulti(1,@2,@0),and_v(v:pkh(@1),older(1))))"),
            "wsh(or_d(sortedmulti(1,@0,@2),and_v(v:pkh(@1),older(1))))"
        );
        assert_eq!(
            canonical_order("tr(@1,{pk(@2),and_v(v:pk(@0),older(5))})"),
            "tr(@1,{and_v(v:pk(@0),older(5)),pk(@2)})"
        );
    }

    #[test]
    fn hmr_stored_file_changes_template_lines_only() {
        let text = "# mine\ntemplate wsh(pk(@0))\nslots none\n\n\n# two\n\n  template  tr(@0,{pk(@2),pk(@1)})\nname template x\nslots rows\n";
        let stored = [(
            1,
            StoredBlock {
                template: "tr(@0,{pk(@1),pk(@2)})".to_owned(),
                rows_file: Some(stored_rows_name(std::path::Path::new("rows"), 1, &[])),
            },
        )]
        .into();
        assert_eq!(
            stored_file(text, &stored),
            text.replace(
                "  template  tr(@0,{pk(@2),pk(@1)})",
                "template tr(@0,{pk(@1),pk(@2)})"
            )
            .replace("slots rows", "slots rows.stored1")
        );
        assert_eq!(stored_otherwise("tr(@0,{ pk(@1), pk(@2) })"), None);
        assert_eq!(
            stored_otherwise("wsh(sortedmulti(1,@2,@1))").as_deref(),
            Some("wsh(sortedmulti(1,@1,@2))")
        );
    }

    #[test]
    fn hmr_turn_moves_every_unit_with_its_leaf() {
        // Leaves of two units, one unit and one unit; the whole tree turns.
        let text =
            "tr(@0,{{or_d(pk(@4),and_v(v:pk(@5),older(5))),pk(@3)},and_v(v:pk(@1),after(9))})";
        let turn = Turn::of(text, Network::Testnet).unwrap().unwrap();
        // Stored: the @1 leaf, then @3's, then the two units of @4's.
        assert_eq!(turn.from, [3, 2, 0, 1]);
        let row: Row = "off keep add-wait:7 open".parse().unwrap();
        assert_eq!(turn.stored(&row).to_string(), "open add-wait:7 off keep");
        let stored = template::parse_template(
            &canonical_order(text),
            TemplateKeys::Synthetic,
            Network::Testnet,
        )
        .unwrap();
        let stored = unit_walk(&stored.descriptor).unwrap();
        for (u, t) in turn.from.iter().enumerate() {
            assert_eq!(
                stored.units[u].older_kinds,
                turn.typed.units[*t].older_kinds
            );
            assert_eq!(
                stored.units[u].after_kinds,
                turn.typed.units[*t].after_kinds
            );
        }
        assert!(
            Turn::of(&canonical_order(text), Network::Testnet)
                .unwrap()
                .is_none()
        );
    }
}

/// FIX stdio contract D5, review I-1: `--shapes -` notes that stdin was read
/// to its end. One test per nextest process (first-wins `OnceLock`); a
/// terminal stdin notes nothing, so the test skips there.
#[cfg(test)]
mod stdin_whole_text {
    #[test]
    fn d5_shapes_dash_notes_whole_text() {
        use std::io::IsTerminal;
        crate::app::common::clear_noted_here();
        if std::io::stdin().is_terminal() {
            // Terminal stdin: nothing to assert (nextest and CI give a null stdin, so the assert always runs there).
            return;
        }
        let mut io = crate::app::io::ScriptedIo::new("");
        let _ = super::read(std::path::Path::new("-"), &mut io);
        assert_eq!(
            crate::app::common::noted_here().as_deref(),
            Some("`--shapes`")
        );
    }
}
