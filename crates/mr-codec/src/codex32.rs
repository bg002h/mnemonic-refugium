//! `mr1` strings: wrap data symbols into a string and unwrap a string back
//! (spec §3 "String layer and checksum"; plan M2).
//!
//! A string is `mr`, `1`, the data symbols and the 13-symbol checksum, in the
//! BIP 173 data alphabet, all lower or all upper case. The rules, in the order
//! [`unwrap`] applies them:
//!
//! 1. whitespace and `-` anywhere in the input, including before and inside
//!    the `mr1` prefix, are display separators and are stripped before any
//!    check; `,` is not a separator and is refused as a character outside the
//!    alphabet (plan D10, *default*). This matches neither of md's two rules
//!    exactly: md-codec strips whitespace and `-` only after `md1`, and
//!    md-cli strips whitespace, `-` and `,` everywhere. Separators carry no
//!    symbols, so the rule cannot affect integrity;
//! 2. a mixed-case string is refused (spec §3, BIP 173);
//! 3. the prefix must be `mr1`, every later character in the alphabet;
//! 4. a data part over 93 symbols (80 data plus 13 checksum) is refused
//!    **before** the checksum is computed, and one under 13 symbols too
//!    (spec §3: no long code);
//! 5. the checksum must verify ([`crate::bch::verify`]); nothing is corrected
//!    here (correction is [`crate::repair`] alone).
//!
//! **The 93-symbol bound counts the symbols after `mr1`, as md1 does, not
//! current BIP 93's expanded length.** See [`crate::bch`]'s module doc: a
//! BIP 93 reading (HRP expansion plus data part at most 93, so at most 88
//! symbols after a two-character HRP) would refuse valid `mr1` strings of
//! 89-93 symbols and would not interoperate.

use crate::Error;
use crate::bch::{self, CHECKSUM_SYMBOLS, CODEWORD_SYMBOLS_MAX, DATA_SYMBOLS_MAX};

/// The BIP 173 data alphabet (spec §3: "`qpzry9x8gf2tvdw0s3jn54khce6mua7l`").
pub const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// What precedes the data part of every string: the HRP and the separator.
pub const PREFIX: &str = "mr1";

/// A string that passed every check up to, but not including, the checksum:
/// its symbols after `mr1` (checksum included) and its case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// Every symbol after `mr1`, separators removed, checksum included.
    pub symbols: Vec<u8>,
    /// Whether the input was upper case (the QR form).
    pub upper: bool,
}

/// The input with its display separators (whitespace and `-`) removed
/// everywhere, prefix included; `,` is kept, and [`parse`] then refuses it
/// (plan D10, *default*).
pub fn strip_separators(s: &str) -> String {
    s.chars()
        .filter(|&c| !(c.is_whitespace() || c == '-'))
        .collect()
}

/// Rules 1-4 of the module doc: everything but the checksum.
pub fn parse(s: &str) -> Result<Parsed, Error> {
    let s = strip_separators(s);
    let upper = s.chars().any(|c| c.is_ascii_uppercase());
    if upper && s.chars().any(|c| c.is_ascii_lowercase()) {
        return Err(Error::MixedCase);
    }
    if !s.to_ascii_lowercase().starts_with(PREFIX) {
        return Err(Error::WrongPrefix);
    }
    // The prefix is 3 ASCII bytes in either case, so this slices on a char
    // boundary. A refused character is reported as given, in its own case.
    let symbols = s[PREFIX.len()..]
        .chars()
        .map(|c| {
            ALPHABET
                .find(c.to_ascii_lowercase())
                .map(|i| i as u8)
                .ok_or(Error::InvalidCharacter(c))
        })
        .collect::<Result<Vec<u8>, Error>>()?;
    if symbols.len() > CODEWORD_SYMBOLS_MAX {
        return Err(Error::TooManySymbols(symbols.len()));
    }
    if symbols.len() < CHECKSUM_SYMBOLS {
        return Err(Error::TooFewSymbols(symbols.len()));
    }
    Ok(Parsed { symbols, upper })
}

/// The alphabet character of the 5-bit symbol `v`, upper case when `upper`.
///
/// # Panics
///
/// When `v` is not a 5-bit symbol (over 31).
pub fn symbol_char(v: u8, upper: bool) -> char {
    let c = ALPHABET.as_bytes()[usize::from(v)] as char;
    if upper { c.to_ascii_uppercase() } else { c }
}

/// Renders `mr1` and `symbols` in the given case, with no checksum work: the
/// caller supplies a complete word.
///
/// # Panics
///
/// When a symbol is not 5-bit (over 31). Every caller in this crate passes
/// symbols from [`parse`] or checked by [`wrap`]; nothing is masked.
pub fn render(symbols: &[u8], upper: bool) -> String {
    PREFIX
        .chars()
        .map(|c| if upper { c.to_ascii_uppercase() } else { c })
        .chain(symbols.iter().map(|&v| symbol_char(v, upper)))
        .collect()
}

/// Wraps `data` (5-bit symbols, at most 80) into a lower-case `mr1` string
/// with its checksum.
pub fn wrap(data: &[u8]) -> Result<String, Error> {
    if data.len() > DATA_SYMBOLS_MAX {
        return Err(Error::TooManyDataSymbols(data.len()));
    }
    if let Some(&v) = data.iter().find(|&&v| v > 0x1f) {
        return Err(Error::SymbolOutOfRange(v));
    }
    let mut word = data.to_vec();
    word.extend_from_slice(&bch::create_checksum(data));
    Ok(render(&word, false))
}

/// Verifies a string (every rule of the module doc) and returns its data
/// symbols, checksum removed.
pub fn unwrap(s: &str) -> Result<Vec<u8>, Error> {
    let Parsed { mut symbols, .. } = parse(s)?;
    if !bch::verify(&symbols) {
        return Err(Error::ChecksumInvalid);
    }
    symbols.truncate(symbols.len() - CHECKSUM_SYMBOLS);
    Ok(symbols)
}
