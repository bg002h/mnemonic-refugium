//! The line rules every sitting file shares (spec §4.1), the reason texts of
//! §15's ST-FILE rows, and the block walker that applies the grammar's key
//! order.

use super::FileError;

/// A numbered line.
#[derive(Debug, Clone, Copy)]
pub struct Ln<'a> {
    /// The 1-based line number.
    pub no: usize,
    /// The line, without its LF.
    pub text: &'a str,
}

impl<'a> Ln<'a> {
    /// The key (up to the first space) and the value (the rest), if any.
    pub fn split(&self) -> (&'a str, Option<&'a str>) {
        match self.text.split_once(' ') {
            Some((k, v)) => (k, Some(v)),
            None => (self.text, None),
        }
    }
}

/// One key of a block's grammar, in grammar order.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    /// The key.
    pub key: &'static str,
    /// Whether the line may repeat.
    pub repeats: bool,
    /// Whether the block needs at least one such line.
    pub required: bool,
}

/// A `FileError` at `line`.
pub fn error(line: usize, reason: impl Into<String>) -> FileError {
    FileError {
        line,
        reason: reason.into(),
    }
}

/// ST-FILE-01's reason.
fn not_text(line: usize, what: &str) -> FileError {
    error(line, format!("not this file's text: {what}"))
}

/// ST-FILE-02's reason.
pub fn bad_magic(magic: &str) -> FileError {
    error(1, format!("it must start with {magic} 1"))
}

/// ST-FILE-03's reason (shared by `create`'s ST-RR-02, so it names no program).
pub fn newer_version(v: &str) -> FileError {
    error(
        1,
        format!(
            "version {v} is newer than this release reads (1): use a newer release of mr and mr-sitting"
        ),
    )
}

/// ST-FILE-04's reason. The line's own text is not repeated: it can be a
/// secret in the wrong place (E-SIT-95).
pub fn unknown_line(line: usize) -> FileError {
    error(line, "unknown line")
}

/// ST-FILE-05's reason.
pub fn given_twice(line: usize, key: &str) -> FileError {
    error(line, format!("{key} is given twice in this block"))
}

/// ST-FILE-06's reason.
pub fn no_key_line(line: usize, key: &str) -> FileError {
    error(line, format!("this block has no {key} line"))
}

/// ST-FILE-07's reason, without the block's text as [`unknown_line`].
pub fn unknown_block(line: usize) -> FileError {
    error(line, "unknown block")
}

/// ST-FILE-08's reason, for a hand-back.
pub fn blocks_out_of_order(line: usize) -> FileError {
    error(
        line,
        "blocks are out of order: the header, then roots, then keys, then the phone wallet",
    )
}

/// ST-FILE-08's reason, for a plan (§T15.1: the record seeds come between the
/// keys and the phone wallet).
pub fn plan_blocks_out_of_order(line: usize) -> FileError {
    error(
        line,
        "blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet",
    )
}

/// ST-FILE-09's reason: the line's key, a word of the grammar, and the value's
/// rule; never the value (E-SIT-95).
pub fn bad_value(line: &Ln<'_>, rule: &str) -> FileError {
    error(line.no, format!("{}: {rule}", line.split().0))
}

/// ST-FILE-10's reason.
pub fn must_come_before(line: usize, key: &str, later: &str) -> FileError {
    error(
        line,
        format!("{key} must come before {later} in this block"),
    )
}

/// Applies the text rules of §4.1 to `bytes` and returns the lines (each
/// without its LF). The first violation in file order is ST-FILE-01 with its
/// `<what>`. An empty file has no line end (line 1).
pub fn lines(bytes: &[u8]) -> Result<Vec<&str>, FileError> {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => {
            let before = &bytes[..e.valid_up_to()];
            let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
            return Err(not_text(line, "not UTF-8"));
        }
    };
    if text.starts_with('\u{feff}') {
        return Err(not_text(1, "a byte-order mark"));
    }
    if text.is_empty() {
        return Err(not_text(1, "no line end at the end of the file"));
    }
    let pieces: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out: Vec<&str> = Vec::with_capacity(pieces.len());
    for (i, piece) in pieces.iter().enumerate() {
        let no = i + 1;
        let body = piece.strip_suffix('\n').unwrap_or(piece);
        if body.contains('\t') {
            return Err(not_text(no, "a tab"));
        }
        if body.contains('\r') {
            return Err(not_text(no, "a carriage return"));
        }
        if body.ends_with(' ') {
            return Err(not_text(no, "a space at the end of the line"));
        }
        if body.is_empty() && out.last().is_some_and(|p| p.is_empty()) {
            return Err(not_text(no, "two empty lines in a row"));
        }
        if body.is_empty() && no == pieces.len() {
            return Err(not_text(no, "an empty line at the end"));
        }
        if !piece.ends_with('\n') {
            return Err(not_text(no, "no line end at the end of the file"));
        }
        out.push(body);
    }
    Ok(out)
}

/// Walks one block's lines against its grammar `spec` (grammar order) and
/// returns each line with its index in `spec`, in file order. An unknown key
/// is ST-FILE-04, a repeated one that does not repeat ST-FILE-05, a line the
/// grammar puts before one already given ST-FILE-10 (`<key'>` the first such
/// given line in file order), a missing required key ST-FILE-06 at
/// `first_line`.
pub fn walk_block<'a>(
    block: &[Ln<'a>],
    spec: &[KeySpec],
    first_line: usize,
) -> Result<Vec<(usize, Ln<'a>)>, FileError> {
    let mut seen: Vec<(usize, Ln<'a>)> = Vec::with_capacity(block.len());
    for ln in block {
        let (key, _) = ln.split();
        let Some(idx) = spec.iter().position(|s| s.key == key) else {
            return Err(unknown_line(ln.no));
        };
        if !spec[idx].repeats && seen.iter().any(|(j, _)| *j == idx) {
            return Err(given_twice(ln.no, key));
        }
        if let Some((j, _)) = seen.iter().find(|(j, _)| *j > idx) {
            return Err(must_come_before(ln.no, key, spec[*j].key));
        }
        seen.push((idx, *ln));
    }
    for (idx, s) in spec.iter().enumerate() {
        if s.required && !seen.iter().any(|(j, _)| *j == idx) {
            return Err(no_key_line(first_line, s.key));
        }
    }
    Ok(seen)
}

/// A decimal number with no leading zero (`0` alone is fine) and at most `max`.
pub fn decimal(s: &str, max: u64) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if s.len() > 1 && s.starts_with('0') {
        return None;
    }
    let n: u64 = s.parse().ok()?;
    (n <= max).then_some(n)
}

/// `len` lowercase hex digits.
pub fn lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
