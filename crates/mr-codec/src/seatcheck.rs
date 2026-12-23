//! `--seat-check [<set-id>:]@<i>=sc:<32 hex>` (spec §7, journeys r6 R6-1,
//! r7 R7-2):
//! a seat's seat check as its holder compared it, for `member`, `address`,
//! `verify` and `export`. This module parses a value and resolves the
//! run's values against the cards it was given; [`crate::seating::Seating::apply_seat_checks`]
//! applies one card's values to its seating.

use std::collections::{BTreeMap, BTreeSet};

use crate::Error;

/// The parser's reason for a value not of the form (spec §7 L13327).
pub const FORM: &str = "it takes the card's set id and a colon (optional on a run of one card), then @<i>=sc: and the seat check's 32 hex digits, as your kit notes give them";

/// The reason for a second value for one seat of one card (spec §7).
pub const REPEAT: &str = "a second value for one seat";

/// The reason for a value without a set id on a run of several cards
/// (spec §7, review r200 I-1).
pub const NEEDS_ID: &str = "give each value its card's set id, since this run has several cards";

/// One parsed value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatCheckArg {
    /// The set id or its 8-hex-digit prefix, lower case; `None` when the
    /// value has none.
    pub set_id: Option<String>,
    /// The seat, in the card's stored numbering, as typed.
    pub seat: u32,
    /// The seat check as `mr` prints it (`sc:` and eight groups of four
    /// lower-case hex digits; five groups for a [`SeatCheckArg::former`]
    /// value).
    pub check: String,
    /// A value of 20 hex digits, the form of kit notes printed before
    /// journeys r7 R7-2 (the one-key value, or review r233's 40-bit
    /// halves): never compared, refused when it names a given card and
    /// warned of otherwise ([`resolve`]; spec §5c, review r234 M-4).
    pub former: bool,
}

/// A seat check's key half, its first 16 hex digits as printed (spec §7
/// `member`: `sc:` and the first four groups).
pub fn key_half(check: &str) -> &str {
    check.get(3..22).unwrap_or(check)
}

/// The former-form warning for a value naming no card given (spec §5c,
/// review r235 M-3, r236 M-4): it quotes only the value's position.
pub fn former_warning(p: usize) -> String {
    format!(
        "`--seat-check` value {p} is a seat check in a former form and names no card given here: re-print that card's kit notes from its kit's re-mint note"
    )
}

/// Parses one value (spec §7): `[<set-id>:]@<i>=sc:<32 hex>`, the set id
/// full (16 hex digits) or an 8-hex-digit prefix in any case, `<i>` a
/// number of at most 32 bits, the hex in eight groups of four with `-` or
/// with none, either case; a value of exactly 20 hex digits (five groups of
/// four, or none) is a [`SeatCheckArg::former`] value, not a usage error
/// (journeys r7 R7-2). Any other value is [`FORM`]'s error, quoting
/// nothing.
pub fn parse(s: &str) -> Result<SeatCheckArg, &'static str> {
    let (id, rest) = match s.find('@') {
        Some(0) => (None, s),
        Some(k) => {
            let (id, rest) = s.split_at(k);
            let id = id.strip_suffix(':').ok_or(FORM)?;
            if !matches!(id.len(), 8 | 16) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(FORM);
            }
            (Some(id.to_ascii_lowercase()), rest)
        }
        None => return Err(FORM),
    };
    let rest = &rest[1..];
    let (seat, check) = rest.split_once('=').ok_or(FORM)?;
    // `@<i>` takes no leading zero (`@01=`; review JF6 s50 r1 N-1).
    if seat.is_empty()
        || !seat.bytes().all(|b| b.is_ascii_digit())
        || (seat.len() > 1 && seat.starts_with('0'))
    {
        return Err(FORM);
    }
    let seat: u32 = seat.parse().map_err(|_| FORM)?;
    let hex = match check.get(..3) {
        Some(p) if p.eq_ignore_ascii_case("sc:") => &check[3..],
        _ => return Err(FORM),
    };
    let digits: String = if hex.contains('-') {
        let groups: Vec<&str> = hex.split('-').collect();
        if !matches!(groups.len(), 5 | 8) || groups.iter().any(|g| g.len() != 4) {
            return Err(FORM);
        }
        groups.concat()
    } else {
        hex.to_owned()
    };
    if !matches!(digits.len(), 20 | 32) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(FORM);
    }
    let d = digits.to_ascii_lowercase();
    let groups: Vec<&str> = (0..d.len() / 4).map(|g| &d[4 * g..4 * g + 4]).collect();
    Ok(SeatCheckArg {
        set_id: id,
        seat,
        check: format!("sc:{}", groups.join("-")),
        former: d.len() == 20,
    })
}

/// One card's values after [`resolve`]: each seat's value, with the
/// value's position among the run's `--seat-check` values (from 1).
pub type CardChecks = BTreeMap<u8, (usize, String)>;

/// Why [`resolve`] refused the run's values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The parser form's usage error (exit 2) for the value at position
    /// `p` among the `--seat-check` values (from 1), with its reason
    /// ([`REPEAT`] or [`NEEDS_ID`]).
    Usage {
        /// The value's position among the `--seat-check` values.
        p: usize,
        /// The reason.
        reason: &'static str,
    },
    /// A refusal once the cards are read (exit 1).
    Error(Error),
}

/// Resolves the run's values against its cards (spec §7): `cards` gives
/// each card's set id (16 lower-case hex digits) and seat count, in the
/// run's order. Returns each card's values and the warnings for values
/// that name no given card, refusing, in this order: a value without a
/// set id on a run of several cards ([`NEEDS_ID`]); a second value for one
/// seat of one card, by its text (the same set id, an id and its own
/// prefix, or none twice) or once the card is read (a value without a set
/// id beside one with the card's) ([`REPEAT`]); a value of a former form
/// that names a given card, at any seat ([`Error::SeatCheckFormer`], with
/// "or leave the value out" when `leave_out`: `export`, `member
/// --for-spend`; spec §5c, review r237 N-5, r238 M-2: before the shared
/// prefix's refusal, since it names the remedy); a set id prefix two given
/// cards share ([`Error::SeatCheckSharedPrefix`]); a seat past the card's
/// last ([`Error::SeatCheckNoSeat`]). A former-form value naming no given
/// card is warned of ([`former_warning`]) and ignored. With `positional`
/// (a chain run, spec §5d *`--seat-check` in a chain run*), a value without
/// a set id names card 0 only, so it is never [`NEEDS_ID`].
pub fn resolve(
    values: &[SeatCheckArg],
    cards: &[(String, usize)],
    leave_out: bool,
    positional: bool,
) -> Result<(Vec<CardChecks>, Vec<String>), Refusal> {
    let mut out: Vec<CardChecks> = vec![BTreeMap::new(); cards.len()];
    let mut warnings = Vec::new();
    if cards.len() > 1 && !positional {
        if let Some(k) = values.iter().position(|v| v.set_id.is_none()) {
            return Err(Refusal::Usage {
                p: k + 1,
                reason: NEEDS_ID,
            });
        }
    }
    // The repeats found by their text.
    let same_text = |a: &Option<String>, b: &Option<String>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.starts_with(b.as_str()) || b.starts_with(a.as_str()),
        _ => false,
    };
    for (k, v) in values.iter().enumerate() {
        if values[..k]
            .iter()
            .any(|w| w.seat == v.seat && same_text(&w.set_id, &v.set_id))
        {
            return Err(Refusal::Usage {
                p: k + 1,
                reason: REPEAT,
            });
        }
    }
    // Each value's cards.
    let mut named: Vec<Vec<usize>> = Vec::with_capacity(values.len());
    for v in values {
        named.push(match &v.set_id {
            None if positional => vec![0],
            None => (0..cards.len()).collect(),
            Some(id) => cards
                .iter()
                .enumerate()
                .filter(|(_, (c, _))| c.starts_with(id.as_str()))
                .map(|(i, _)| i)
                .collect(),
        });
    }
    // A repeat found once the cards are read.
    let mut seen: BTreeSet<(usize, u32)> = BTreeSet::new();
    for (k, v) in values.iter().enumerate() {
        let shared = v.set_id.as_ref().is_some_and(|id| id.len() < 16) && {
            let ids: BTreeSet<&str> = named[k].iter().map(|&c| cards[c].0.as_str()).collect();
            ids.len() > 1
        };
        if shared {
            continue;
        }
        for &c in &named[k] {
            if !seen.insert((c, v.seat)) {
                return Err(Refusal::Usage {
                    p: k + 1,
                    reason: REPEAT,
                });
            }
        }
    }
    // A former-form value naming a given card, at any seat (spec §5c).
    if let Some(k) = (0..values.len()).find(|&k| values[k].former && !named[k].is_empty()) {
        return Err(Refusal::Error(Error::SeatCheckFormer {
            p: k + 1,
            leave_out,
        }));
    }
    for (k, v) in values.iter().enumerate() {
        let p = k + 1;
        if v.former {
            warnings.push(former_warning(p));
            continue;
        }
        if named[k].is_empty() {
            warnings.push(format!(
                "`--seat-check` value {p} names no card given here, so it checks nothing"
            ));
            continue;
        }
        let ids: Vec<&str> = named[k].iter().map(|&c| cards[c].0.as_str()).collect();
        let distinct: BTreeSet<&str> = ids.iter().copied().collect();
        if v.set_id.as_ref().is_some_and(|id| id.len() < 16) && distinct.len() > 1 {
            let mut d = distinct.into_iter();
            return Err(Refusal::Error(Error::SeatCheckSharedPrefix {
                p,
                first: d.next().unwrap_or_default().to_owned(),
                second: d.next().unwrap_or_default().to_owned(),
            }));
        }
        for &c in &named[k] {
            let n = cards[c].1;
            match u8::try_from(v.seat) {
                Ok(seat) if usize::from(seat) < n => {
                    out[c].insert(seat, (p, v.check.clone()));
                }
                _ => {
                    return Err(Refusal::Error(Error::SeatCheckNoSeat { p, seat: v.seat }));
                }
            }
        }
    }
    Ok((out, warnings))
}
