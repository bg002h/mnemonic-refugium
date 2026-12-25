//! The `repair` core (spec §3 "**Error correction**"; plan M2).
//!
//! `mr repair <strings>` is the only verb that corrects; every other verb
//! verifies only ([`crate::codex32::unwrap`]). For each string it refuses a
//! mixed-case string and a data part over 93 symbols before correcting,
//! corrects up to 4 substitutions with md-codec's `decode_regular_errors`,
//! re-verifies the corrected word, and reports every corrected position,
//! numbered **0-indexed from the first symbol after `mr1`** (separators do not
//! count). It is atomic over the set: one string that fails fails the whole
//! call, and no corrected string is returned.
//!
//! [`repair`] is the per-string core (M2): it corrects each string and knows
//! nothing of chunks. **A chunked card** (M8, spec §3: "is atomic over a
//! chunked set") is repaired by [`repair_chunks`]: every string is corrected
//! as [`repair`] does, then the corrected set must pass every framing rule of
//! [`crate::chunked::check_set`] (the chunk-set ids, the counts, more strings
//! than the count, a repeated index, the slices and the content's own
//! chunk-set id), or the whole call fails with no corrected string returned;
//! missing indexes alone do not fail it (incomplete sets, below). The
//! correction does not decode the card; [`Repair::exit_code`] and
//! [`Repair::prints`] decide on whether it does (errata E105), and a card
//! that decodes is still checked by its owner with `mr verify --digest`
//! (spec §3). [`repair_card`] is the verb's entry: one
//! string is a single-string card, two or more are one chunked card, as `md
//! repair` reads its strings (*default*, errata E25).
//!
//! **Incomplete sets** (errata E105; the exit-code spec's decision 7): two or
//! more chunks of one set with chunks missing, and a lone chunk of a
//! multi-chunk set, are corrected chunk by chunk and returned
//! ([`Repair::form`]); the rest of the set verifies them when the card is
//! read whole.
//!
//! The exit code ([`Repair::exit_code`], errata E105) is a sum of the
//! exit-code spec's bits: 16 (`REPAIRED`) when something was corrected, plus
//! 4 (`UNVERIFIED`) when the corrected string has no oracle (a string that is
//! not chunked), plus 2 (`INVALID`) when that string, read whole, is no card
//! (decision 6); [`EXIT_FAILED`] (2) when the call fails. Strings that are
//! no card and are not that one corrected string (a whole chunk set that
//! reassembles to no card, a clean string that is none) exit 2 with nothing
//! printed ([`Repair::prints`]), as `md repair` does.

use crate::Error;
use crate::bch::{self, MR_REGULAR_CONST};
use crate::codex32::{self, Parsed};
use crate::layout::VERSION;
use md_codec::bch_decode::decode_regular_errors;

/// Substitutions corrected per string at most (spec §3: "corrects up to **4
/// substitutions per string** (the code's t = 4)").
pub const MAX_CORRECTIONS: usize = 4;

/// Exit code when the call fails: `INVALID` (errata E105).
pub const EXIT_FAILED: u8 = crate::app::exit_codes::INVALID;

/// What the repaired strings are as a set (errata E105).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    /// One string that is not a chunk: a single-string card, or no card.
    Single,
    /// Chunks of one `count`-chunk card; `missing` lists the indexes not
    /// given (empty: the whole set, reassembled).
    Chunks {
        /// The set's chunk count.
        count: u8,
        /// The chunk indexes not given, ascending.
        missing: Vec<u8>,
    },
}

/// One corrected character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// The string's 0-based index in the caller's list.
    pub string_index: usize,
    /// 0-indexed from the first symbol after `mr1`.
    pub position: usize,
    /// The character as given, in the string's case.
    pub was: char,
    /// The corrected character, in the string's case (the case the corrected
    /// string is printed in).
    pub now: char,
}

/// A string-level repair of a whole set. A successful [`repair_card`] can
/// still be a set with chunks missing ([`Repair::incomplete`]) or strings
/// `mr repair` withholds: show [`Repair::strings`] only when
/// [`Repair::prints`] of [`Repair::decodes`] on the card's network is true,
/// and take the exit code from [`Repair::exit_code`], not from a decode bit
/// the caller supplies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repair {
    /// Every string, corrected where needed, in the caller's order, with its
    /// separators removed and in the case it was given in (*default*).
    pub strings: Vec<String>,
    /// Every correction, by string then position.
    pub corrections: Vec<Correction>,
    /// What the strings are as a set.
    pub form: Form,
    /// Why corrected strings are not read: a version or a field this release
    /// does not read. They are printed, unverified, and are no card.
    pub refused: Option<Error>,
}

impl Repair {
    /// Whether anything was corrected.
    pub fn corrected(&self) -> bool {
        !self.corrections.is_empty()
    }

    /// Whether the strings are part of a chunk set with chunks missing (a
    /// lone chunk included): each is checked as a chunk, and the card later.
    pub fn incomplete(&self) -> bool {
        matches!(&self.form, Form::Chunks { missing, .. } if !missing.is_empty())
    }

    /// Whether the strings, read whole on `network`, are a card (a set with
    /// chunks missing is read chunk by chunk only, so it passes).
    pub fn decodes(&self, network: crate::Network) -> bool {
        self.refused.is_none()
            && (self.incomplete() || crate::chunked::decode_strings(&self.strings, network).is_ok())
    }

    /// Whether `mr repair` prints the strings, given whether they decode
    /// (errata E105, the exit-code spec's decision 6 as ruled 2026-11-26):
    /// a card, a set with chunks missing (a lone chunk included) and one
    /// corrected string that is not chunked are printed; anything else that
    /// is no card (a whole chunk set that reassembles to no card, a clean
    /// string that is none) prints nothing and exits 2.
    pub fn prints(&self, decodes: bool) -> bool {
        decodes || self.refused.is_some() || (self.form == Form::Single && self.corrected())
    }

    /// The exit code (errata E105): 16 when something was corrected, plus 4
    /// for a string that is not chunked (no oracle), plus 2 when
    /// `decodes` is false; 2 alone when nothing is printed
    /// ([`Repair::prints`]). Prefer [`Repair::exit_code`] for a known network.
    /// A failed call exits [`EXIT_FAILED`].
    pub fn exit_code_with(&self, decodes: bool) -> u8 {
        use crate::app::exit_codes::{Bits, INVALID, REPAIRED, UNVERIFIED};
        if !self.prints(decodes) {
            return INVALID;
        }
        let mut b = Bits::EMPTY;
        if self.corrected() {
            b |= REPAIRED;
            if self.form == Form::Single || self.refused.is_some() {
                b |= UNVERIFIED;
            }
        }
        if !decodes {
            b |= INVALID;
        }
        b.to_exit_code()
    }

    /// [`Repair::exit_code_with`] with the strings read on `network`.
    pub fn exit_code(&self, network: crate::Network) -> u8 {
        self.exit_code_with(self.decodes(network))
    }

    /// The text report (*default*, mirroring `md repair`'s): when anything was
    /// corrected, a `# Repair report` line and one line per corrected string
    /// naming every position with its old and new character; then every
    /// string, one per line.
    pub fn render_text(&self) -> String {
        let mut out = String::new();
        if self.corrected() {
            out.push_str("# Repair report\n");
            for i in 0..self.strings.len() {
                let fixes: Vec<&Correction> = self
                    .corrections
                    .iter()
                    .filter(|c| c.string_index == i)
                    .collect();
                if fixes.is_empty() {
                    continue;
                }
                let n = fixes.len();
                let noun = if n == 1 { "correction" } else { "corrections" };
                let at: Vec<String> = fixes
                    .iter()
                    .map(|c| format!("position {}: '{}' -> '{}'", c.position, c.was, c.now))
                    .collect();
                out.push_str(&format!(
                    "#   mr1 string {i}: {n} {noun} at {}\n",
                    at.join(", ")
                ));
            }
        }
        for s in &self.strings {
            out.push_str(s);
            out.push('\n');
        }
        out
    }
}

/// One `(position, was, now)` symbol substitution.
type Change = (usize, u8, u8);

/// Corrects one string: the corrected string (symbols after `mr1`, and its
/// case) and the substitutions made.
fn repair_one(s: &str) -> Result<(Parsed, Vec<Change>), Error> {
    // Pre-checks before any correction: separators, case, prefix, alphabet,
    // and the 93-symbol bound (β has order 93, so a longer word could alias
    // to a wrong correction).
    let Parsed { symbols, upper } = codex32::parse(s)?;
    let residue = bch::polymod(&symbols) ^ MR_REGULAR_CONST;
    if residue == 0 {
        return Ok((Parsed { symbols, upper }, Vec::new()));
    }
    // decode_regular_errors indexes into the symbols after the prefix, which
    // is exactly the spec's numbering ("0-indexed from the first symbol after
    // `mr1`"), since separators are already gone.
    let (positions, magnitudes) =
        decode_regular_errors(residue, symbols.len()).ok_or(Error::Uncorrectable)?;
    if positions.len() > MAX_CORRECTIONS {
        return Err(Error::Uncorrectable);
    }
    let mut fixed = symbols.clone();
    let mut changes = Vec::with_capacity(positions.len());
    for (&p, &m) in positions.iter().zip(&magnitudes) {
        let was = *fixed.get(p).ok_or(Error::Uncorrectable)?;
        let now = was ^ m;
        // md-codec's magnitudes are non-zero GF(32) elements, so `now` is a
        // different 5-bit symbol.
        debug_assert!(m != 0 && now <= 0x1f, "magnitude {m} at {p}");
        fixed[p] = now;
        changes.push((p, was, now));
    }
    // Re-verify the corrected word (spec §3: "re-verifies the corrected
    // word").
    if !bch::verify(&fixed) {
        return Err(Error::Uncorrectable);
    }
    Ok((
        Parsed {
            symbols: fixed,
            upper,
        },
        changes,
    ))
}

/// Repairs a set of strings, atomically (module doc), string by string
/// only: it does not check that two or more strings are chunks of one set
/// (the [`Form`] is read from the first string's header). Use
/// [`repair_card`], which checks the set.
pub fn repair<S: AsRef<str>>(strings: &[S]) -> Result<Repair, Error> {
    if strings.is_empty() {
        return Err(Error::NoStrings);
    }
    let mut out = Vec::with_capacity(strings.len());
    let mut corrections = Vec::new();
    for (index, s) in strings.iter().enumerate() {
        let (fixed, changes) = repair_one(s.as_ref()).map_err(|error| Error::InString {
            index,
            error: Box::new(error),
        })?;
        corrections.extend(changes.into_iter().map(|(position, was, now)| Correction {
            string_index: index,
            position,
            was: codex32::symbol_char(was, fixed.upper),
            now: codex32::symbol_char(now, fixed.upper),
        }));
        out.push(codex32::render(&fixed.symbols, fixed.upper));
    }
    let form = form_of(&out);
    Ok(Repair {
        strings: out,
        corrections,
        form,
        refused: None,
    })
}

/// The set form of corrected strings: one string that reads as a chunk of a
/// set of 2 or more is a lone chunk; two or more strings are chunks of the
/// first's set (the caller checks the set).
fn form_of(strings: &[String]) -> Form {
    let chunk = |s: &String| crate::chunked::read_chunk(s).ok().map(|c| c.header);
    match strings {
        [one] => match chunk(one) {
            Some(h) if h.count >= 2 && h.index < h.count => Form::Chunks {
                count: h.count,
                missing: (0..h.count).filter(|i| *i != h.index).collect(),
            },
            _ => Form::Single,
        },
        _ => {
            let heads: Vec<_> = strings.iter().filter_map(chunk).collect();
            // Several strings none of which is a chunk: no oracle either.
            if heads.is_empty() {
                return Form::Single;
            }
            let count = heads.first().map_or(0, |h| h.count);
            Form::Chunks {
                count,
                missing: (0..count)
                    .filter(|i| !heads.iter().any(|h| h.index == *i))
                    .collect(),
            }
        }
    }
}

/// Repairs a chunked card atomically (module doc): [`repair`] on every
/// string, then [`crate::chunked::check_set`] on the corrected strings. Any
/// failure but missing chunks fails the whole call, and no string is
/// returned; chunks of one set with chunks missing are returned corrected
/// ([`Repair::form`], errata E105). Refuses fewer
/// than two strings; names split groups and a single-string card among the
/// chunks (errata E51 "fix-list Minors and Nits").
///
/// When a string was corrected and the set is not read for its version, the
/// strings are returned with [`Repair::refused`] set: a string of an unread
/// version is corrected by its own checksum, its header is not read, and the
/// set is not put together. The strings that are read are still checked
/// against each other.
pub fn repair_chunks<S: AsRef<str>>(strings: &[S]) -> Result<Repair, Error> {
    match strings.len() {
        0 => return Err(Error::NoStrings),
        1 => return Err(Error::ChunkSetTooSmall),
        _ => {}
    }
    crate::chunked::check_not_split(strings)?;
    let mut r = repair(strings)?;
    if r.corrected() {
        let unread = r.strings.iter().enumerate().find_map(|(index, s)| {
            let v = first_symbol(s).filter(|&v| v != VERSION)?;
            Some(Error::InString {
                index,
                error: Box::new(Error::UnknownVersion(u64::from(v))),
            })
        });
        if let Some(e) = unread {
            check_read(&r.strings)?;
            r.refused = Some(e);
            return Ok(r);
        }
    }
    match crate::chunked::check_set(&r.strings) {
        Ok(_) => {}
        // Chunks of one set, each once, with chunks missing (errata E105):
        // each chunk is corrected and returned.
        Err(Error::ChunkMissing { .. }) => {}
        Err(e @ Error::VersionDisagrees { .. }) if r.corrected() => r.refused = Some(e),
        Err(e) => return Err(crate::chunked::name_single_card(&r.strings, e)),
    }
    Ok(r)
}

/// A string's first data symbol: the version it says.
fn first_symbol(s: &str) -> Option<u8> {
    codex32::unwrap(s).ok()?.first().copied()
}

/// The set rules on the strings of a read version alone, as they are applied
/// when no other string is beside them. A refusal names the string by its
/// position among all of them.
fn check_read(strings: &[String]) -> Result<(), Error> {
    let (at, read): (Vec<usize>, Vec<&String>) = strings
        .iter()
        .enumerate()
        .filter(|(_, s)| first_symbol(s) == Some(VERSION))
        .unzip();
    if read.len() < 2 {
        return Ok(());
    }
    let e = match crate::chunked::check_set(&read) {
        Ok(_) | Err(Error::ChunkMissing { .. } | Error::VersionDisagrees { .. }) => return Ok(()),
        Err(e) => crate::chunked::name_single_card(&read, e),
    };
    let place = |i: usize| at.get(i).copied().unwrap_or(i);
    Err(match e {
        Error::InString { index, error } => Error::InString {
            index: place(index),
            error,
        },
        Error::NotAChunk(index) => Error::NotAChunk(place(index)),
        Error::ChunkSetIdMismatch {
            first_index,
            index,
            expected,
            got,
            expected_count,
            got_count,
        } => Error::ChunkSetIdMismatch {
            first_index: place(first_index),
            index: place(index),
            expected,
            got,
            expected_count,
            got_count,
        },
        Error::ChunkCountMismatch {
            first_index,
            index,
            expected,
            got,
        } => Error::ChunkCountMismatch {
            first_index: place(first_index),
            index: place(index),
            expected,
            got,
        },
        e => e,
    })
}

/// `mr repair <strings>` (module doc): one string is repaired as a
/// single-string card ([`repair`]), two or more as one chunked card
/// ([`repair_chunks`]). Before showing strings, check [`Repair::prints`] with
/// the result of [`Repair::decodes`] for the requested network.
pub fn repair_card<S: AsRef<str>>(strings: &[S]) -> Result<Repair, Error> {
    if strings.len() >= 2 {
        repair_chunks(strings)
    } else {
        repair(strings)
    }
}
