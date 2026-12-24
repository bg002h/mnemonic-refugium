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
use crate::app::common::Failure;
use crate::app::io::Io;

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

/// The rows files that `specs` name, each once, for the re-mint sheet.
pub fn rows_texts(specs: &[ShapeSpec]) -> Vec<mr_codec::kits::RowsText> {
    let mut out: Vec<mr_codec::kits::RowsText> = Vec::new();
    for s in specs {
        let Slots::File(f) = &s.slots else { continue };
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
            // A word is quoted only when it is short and plain (`a-z`, `-`):
            // a longer or odder word could be a pasted secret (FIX in-dash-stdin D1).
            let plain = key.len() <= 16 && key.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            return Err(at_line(if plain {
                format!("`{key}` is not a block key: {KEYS}")
            } else {
                format!("the line does not begin with a block key: {KEYS}")
            }));
        }
        if seen.contains(&key) {
            if key == "name" {
                io.record_failure(&FailureKind::ShapesLine { line: n, block: k });
            }
            return Err(at_line(format!("`{key}` is given twice in the block")));
        }
        seen.push(key);
        let number = |v: &str| -> Result<u32, Failure> {
            v.replace(',', "")
                .parse::<u32>()
                .map_err(|_| at_line(format!("`{key}` takes a whole number")))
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
/// translate through shape0; new numbers remain literal card seats.
pub(crate) fn later_template_text(
    text: &str,
    first: &std::collections::BTreeMap<u32, u8>,
) -> String {
    canonical_order(&renumber(text, |j| {
        first.get(&j).map_or(j, |i| u32::from(*i))
    }))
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
    let t = sort_sortedmulti(text);
    match t.find("tr(") {
        Some(at) if at == 0 || !t.as_bytes()[at - 1].is_ascii_alphanumeric() => {
            let open = at + 3;
            let Some(close) = matching(&t, open - 1) else {
                return t;
            };
            let inner = &t[open..close];
            match top_split(inner) {
                Some((key, tree)) => {
                    format!("{}{key},{}{}", &t[..open], order_tree(tree), &t[close..])
                }
                None => t,
            }
        }
        _ => t,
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

fn order_tree(tree: &str) -> String {
    let tree = tree.trim();
    let Some(inner) = tree.strip_prefix('{').and_then(|x| x.strip_suffix('}')) else {
        return tree.to_owned();
    };
    let Some((a, b)) = top_split(inner) else {
        return tree.to_owned();
    };
    let (a, b) = (order_tree(a), order_tree(b));
    let low = |x: &str| seats_named(x).into_iter().min();
    let swap = match (low(&a), low(&b)) {
        (Some(x), Some(y)) => y < x,
        (None, Some(_)) => true,
        _ => false,
    };
    if swap {
        format!("{{{b},{a}}}")
    } else {
        format!("{{{a},{b}}}")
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
