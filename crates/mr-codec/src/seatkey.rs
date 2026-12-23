//! Seat-key lines (spec §5c *Heir card modes*; §7 `verify --seat-lines`).
//!
//! A sealed or executor-mode heir's kit notes print, outside the bag, one
//! line per seat the kit's seeds fill: `seat key: seat @<i> (letter <L>):
//! origin path m/…, xpub <xpub>`, the hot seat's `seat key: seat @<h> (hot
//! child <len>/<i> of seed <P>, letter <C>): …`, each with `, fingerprint
//! <fp>` when `create` knows the seed's fingerprint and the card carries
//! fingerprints ([`line_text`]). The heir checks their own seeds against
//! them with `mr verify --network <net> --seeds "THEIR_OWN_SEED" --seat-lines
//! "THEIR_KIT_SEAT_LINES"`, which reads no card ([`parse`], [`check`]); the
//! placeholders are quoted, since a seat-key line holds spaces, `(` and a
//! `'` (spec §7 "Input and output", journeys r5 R5-4(a)).

use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};

use crate::Error;
use crate::Network;
use crate::header::letter_char;
use crate::seeds::{LanguageMatch, SeedLanguage, SeedSet, SeedSource};

/// What every seat-key line begins with (spec §7 `verify`: "`verify` reads
/// only the lines that begin "seat key:"").
pub const PREFIX: &str = "seat key:";

/// One seat-key line, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatKeyLine {
    /// The line's number in the text given (from 1).
    pub line: usize,
    /// The stored seat.
    pub seat: u8,
    /// The letter of the seed that fills it (the hot child's own letter
    /// for the hot seat).
    pub letter: u8,
    /// Whether it is the hot seat's line (filled by the hot child's own
    /// words, which have no passphrase of their own).
    pub hot: bool,
    /// The origin path.
    pub path: DerivationPath,
    /// The seat's xpub.
    pub xpub: Xpub,
    /// The seed's master fingerprint, when the line gives one.
    pub fingerprint: Option<Fingerprint>,
}

/// The line as the kit notes print it (spec §5c *Heir card modes*): `who`
/// is `letter <L>` or `hot child <len>/<i> of seed <P>, letter <C>`.
pub fn line_text(
    seat: u8,
    who: &str,
    path: &str,
    xpub: &Xpub,
    fingerprint: Option<Fingerprint>,
) -> String {
    let fp = fingerprint.map_or(String::new(), |f| format!(", fingerprint {f}"));
    format!("{PREFIX} seat @{seat} ({who}): origin path {path}, xpub {xpub}{fp}")
}

/// Reads the seat-key lines of `text` (spec §7 `verify`): only the lines
/// that begin "seat key:" (after any indent, so the whole kit notes may be
/// given, as `create` prints them), every other line ignored. Fails "no
/// seat-key line given" when it finds none, and names a line that begins
/// so but does not read as one by its number. A seat printed with its
/// typed number, "seat @0 (typed @1, letter B)", reads as stored seat 0.
pub fn parse(text: &str) -> Result<Vec<SeatKeyLine>, Error> {
    let mut out = Vec::new();
    for (k, raw) in text.split('\n').enumerate() {
        let l = raw.trim();
        if !l.starts_with(PREFIX) {
            continue;
        }
        out.push(parse_one(k + 1, l).map_err(|why| Error::SeatLineMalformed { line: k + 1, why })?);
    }
    if out.is_empty() {
        return Err(Error::SeatLinesNone);
    }
    Ok(out)
}

/// What a run's card gives a seat-key line cut before its fingerprint
/// (journeys r7 R7-8, re-check r1 I-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutFp {
    /// The fingerprint the card itself prints for the seat, taken as it is:
    /// `00000000` on a card made with `--no-fingerprints`, whose own seat-key
    /// lines and records carry it (and which confirms nothing by itself).
    Printed(Fingerprint),
    /// The card's declared fingerprint for a seat its Pubkeys TLV keys,
    /// with that xpub's chain code and key (BIP 32's 65 bytes): taken only
    /// when the line's xpub is that key, so the record offered back is
    /// confirmed by the xpub and never by the fingerprint alone.
    Keyed(Fingerprint, [u8; 65]),
}

/// A seat-key line given as a key (spec §7 `--keys`, journeys r6 R6-6):
/// the record its line spells, `@<j>=[<fp>/<path>]<xpub>`, `<fp>` the line's
/// fingerprint; where it gives none (a line cut short, or a card made with
/// `--no-fingerprints`), the run's card's for that seat from `card_fps`
/// ([`CutFp`]: `00000000` on a card with none, the card's own at a keyed seat
/// whose xpub the line's is), else the line is refused as cut
/// ([`FAULT_CUT`]): no fingerprint is ever invented, and none is offered
/// that no xpub backs (journeys r7 R7-8, re-check r1 I-1), `<j>` the binding
/// given,
/// else, when `typed` (`create`), the line's typed number (its "(typed
/// @\<j\>, …)", or its seat when it gives none), else the line's seat. A line
/// that does not read gives its fault instead.
pub fn as_record(
    l: &str,
    binding: Option<u8>,
    typed: bool,
    card_fps: Option<&[Option<CutFp>]>,
) -> Result<String, &'static str> {
    let l = l.trim();
    // A line copied from "seat @" on, without its label, is the same line
    // (journeys r7 R7-7).
    let owned;
    let l = if l.starts_with(PREFIX) {
        l
    } else {
        owned = format!("{PREFIX} {l}");
        owned.as_str()
    };
    let parsed = parse_one(1, l).map_err(|f| {
        if f.is_empty() {
            "the line does not read: compare it with the kit notes"
        } else {
            f
        }
    })?;
    let path = l
        .split_once("origin path ")
        .and_then(|(_, r)| r.split_once(", xpub "))
        .map(|(p, _)| p.trim())
        .unwrap_or_default();
    let path = path.strip_prefix("m/").unwrap_or(path);
    let line_key = || {
        let mut k = [0u8; 65];
        k[..32].copy_from_slice(parsed.xpub.chain_code.as_ref());
        k[32..].copy_from_slice(&parsed.xpub.public_key.serialize());
        k
    };
    let fp = match parsed.fingerprint {
        Some(f) => f,
        None => match card_fps
            .and_then(|f| f.get(usize::from(parsed.seat)))
            .copied()
            .flatten()
        {
            Some(CutFp::Printed(f)) => f,
            Some(CutFp::Keyed(f, key)) if key == line_key() => f,
            _ => return Err(FAULT_CUT),
        },
    }
    .to_string();
    let typed_j = || {
        l.split_once("(typed @")
            .and_then(|(_, r)| {
                let d: String = r.chars().take_while(char::is_ascii_digit).collect();
                d.parse::<u8>().ok()
            })
            .unwrap_or(parsed.seat)
    };
    let j = match binding {
        Some(j) => j,
        None if typed => typed_j(),
        None => parsed.seat,
    };
    Ok(format!("@{j}=[{fp}/{path}]{}", parsed.xpub))
}

/// What a seat-key line's fault names, each with a next step and never the
/// line's own text (errata E55 R5-4 (b); journeys r5 J1 N-2, J2 N3, J4 M3,
/// J7 M-6). The empty string is a line whose shape does not read.
const FAULT_LETTER: &str =
    "its letter does not read (`letter A` … `letter P`): compare it with the kit notes";
const FAULT_HOT: &str = "its hot-child words do not read (`hot child <len>/<i> of seed <P>, letter <C>`): compare them with the kit notes";
const FAULT_PATH: &str = "its origin path does not read: compare it with the kit notes";
const FAULT_SEAT: &str = "its seat number does not match its origin path (the path's last step, mod 32, is the seat): compare both with the kit notes";
/// A seat-key line with no fingerprint where the run's card gives none to
/// take (no card in the run, a seat the card does not key, or a line whose
/// xpub is not the card's key for its seat; journeys r7 R7-8, re-check r1
/// I-1). A `--no-fingerprints` card's lines are whole without one, so the
/// text names that case and its two routes (whole-round review r1 B M5).
pub const FAULT_CUT: &str = "this line has no fingerprint: copy the whole line, which ends `, fingerprint` and 8 hex digits, unless its card was made with `--no-fingerprints`: a card made with `--no-fingerprints` prints its seat-key lines without one, so give such a line in a run on that card, or to `create` or `upgrade` with `--no-fingerprints` (`mr` takes no fingerprint for a line that it cannot check against a key on the card)";

/// Whether `l` reads as a seat-key line without its "seat key:" label (a
/// copy from "seat @" on; journeys r7 R7-7).
pub fn unlabelled_line(l: &str) -> bool {
    let l = l.trim();
    l.starts_with("seat @") && l.contains("origin path ") && l.contains(", xpub ")
}

const FAULT_FINGERPRINT: &str =
    "its fingerprint is not 8 hex digits: compare it with the kit notes";
const FAULT_XPUB: &str = "its xpub does not read (a character copied wrong; its checksum fails): compare it with the kit notes, character by character";

fn parse_one(line: usize, l: &str) -> Result<SeatKeyLine, &'static str> {
    fn shape<T>(o: Option<T>) -> Result<T, &'static str> {
        o.ok_or("")
    }
    let rest = shape(l.strip_prefix(PREFIX))?.trim_start();
    let rest = shape(rest.strip_prefix("seat @"))?;
    let digits = shape(rest.find(|c: char| !c.is_ascii_digit()))?;
    let seat: u8 = shape(rest[..digits].parse().ok())?;
    let rest = shape(rest[digits..].strip_prefix(" ("))?;
    let (inner, rest) = shape(rest.split_once("): origin path "))?;
    let (path, rest) = shape(rest.split_once(", xpub "))?;
    let (xpub, fp) = match rest.split_once(", fingerprint ") {
        Some((x, f)) => (x, Some(f.trim())),
        None => (rest, None),
    };
    // "typed @j, " is the typed-numbering note (spec §4, errata E47).
    let inner = match inner.strip_prefix("typed @") {
        Some(t) => shape(t.split_once(", "))?.1,
        None => inner,
    };
    let hot = inner.starts_with("hot child ");
    let letter_text = shape(inner.rsplit_once("letter ").map(|(_, l)| l))?;
    let mut cs = letter_text.chars();
    let letter = match (cs.next(), cs.next()) {
        (Some(c @ 'A'..='P'), None) => c as u8 - b'A',
        _ => return Err(FAULT_LETTER),
    };
    if !hot && inner != format!("letter {}", letter_char(letter)) {
        return Err(FAULT_LETTER);
    }
    // The hot seat's words are exactly what `create` prints (whole-diff
    // review N-1): `hot child <len>/<i> of seed <P>, letter <C>`.
    if hot && !hot_text_ok(inner) {
        return Err(FAULT_HOT);
    }
    let path_parsed = DerivationPath::from_str(path.trim()).map_err(|_| FAULT_PATH)?;
    // A line whose origin path is the convention's `m/PR'/coin'/(32r + i)'`
    // names seat `i` = last mod 32, so an edited seat number is refused
    // (a path off the convention, e.g. an `upgrade` of explicit paths,
    // is left to the xpub check).
    if let Some(last) = convention_last(&path_parsed) {
        if last % 32 != u32::from(seat) {
            return Err(FAULT_SEAT);
        }
    }
    let fingerprint = match fp {
        None => None,
        Some(f) if f.len() == 8 && f.chars().all(|c| c.is_ascii_hexdigit()) => {
            Some(Fingerprint::from_str(&f.to_ascii_lowercase()).map_err(|_| FAULT_FINGERPRINT)?)
        }
        Some(_) => return Err(FAULT_FINGERPRINT),
    };
    Ok(SeatKeyLine {
        line,
        seat,
        letter,
        hot,
        path: path_parsed,
        xpub: Xpub::from_str(xpub.trim()).map_err(|_| FAULT_XPUB)?,
        fingerprint,
    })
}

/// `hot child <len>/<i> of seed <P>, letter <C>`.
fn hot_text_ok(inner: &str) -> bool {
    let Some(r) = inner.strip_prefix("hot child ") else {
        return false;
    };
    let Some((len, r)) = r.split_once('/') else {
        return false;
    };
    let Some((idx, r)) = r.split_once(" of seed ") else {
        return false;
    };
    let Some((p, c)) = r.split_once(", letter ") else {
        return false;
    };
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    let letter = |t: &str| matches!(t.as_bytes(), [b'A'..=b'P']);
    digits(len) && digits(idx) && letter(p) && letter(c)
}

/// The last index of an origin path of the convention's shape
/// `m/270028'/coin'/last'` (all hardened), else `None`.
fn convention_last(path: &DerivationPath) -> Option<u32> {
    use bitcoin::bip32::ChildNumber::Hardened;
    match path.as_ref() {
        [
            Hardened { index: pr },
            Hardened { .. },
            Hardened { index: last },
        ] if *pr == crate::layout::PURPOSE_NUMBER => Some(*last),
        _ => None,
    }
}

fn same_key(a: &Xpub, b: &Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// Spec §1a's recovery search over seat-key lines (r113 M-2, r114 M-2): a
/// `0x00` plate given without `--seed-language` whose English reading has
/// none of the lines' fingerprints and derives none of the xpubs of the
/// lines without one is read in the nine other lists; a reading that has a
/// line's fingerprint, or, on a line without one, derives its xpub at its
/// origin path, is a match. Typed words, `0x02` plates and plates given
/// `--seed-language` are never searched; only a list's name is reported.
pub fn language_matches(
    set: &SeedSet,
    lines: &[SeatKeyLine],
    network: Network,
) -> Vec<LanguageMatch> {
    let mut out = Vec::new();
    let zero = Fingerprint::from([0u8; 4]);
    let agrees =
        |s: &crate::seeds::Seed, l: &SeatKeyLine| match l.fingerprint.filter(|f| *f != zero) {
            Some(fp) => s.master_fingerprint() == fp,
            None => s
                .xpub_at(&l.path, network)
                .is_ok_and(|x| same_key(&x, &l.xpub)),
        };
    for s in &set.seeds {
        let Some(k) = s.sources().iter().position(|src| {
            *src == SeedSource::Ms1Entropy {
                language_given: false,
            }
        }) else {
            continue;
        };
        if s.language() != SeedLanguage::English || lines.iter().any(|l| agrees(s, l)) {
            continue;
        }
        let n = s.positions()[k];
        for lang in &SeedLanguage::ALL[1..] {
            let Ok(other) = s.in_language(*lang) else {
                continue;
            };
            for l in lines {
                let m = LanguageMatch {
                    seed: n,
                    seat: l.seat,
                    language: *lang,
                };
                if agrees(&other, l) && !out.contains(&m) {
                    out.push(m);
                }
            }
        }
    }
    out
}

/// The seat-key check (spec §7 `verify --seat-lines`): for each line, the
/// given seeds of its letter (by word 1; for the hot seat the hot child's
/// own words, of the child's letter); when the line gives a fingerprint,
/// the seed with it; the xpub each derives at the line's origin path. One
/// print per seed that agrees, `seed <n> → seat @<i> (agrees with its
/// seat-key line)`. Refused, first over every line in this order per line:
/// an xpub or an origin-path coin type of another network than `network`,
/// no given seed of the letter, a fingerprint no seed of the letter has;
/// then, after every such failure (spec PR 37, *default*, r137 N-1 to r140
/// N-1), the first line no given seed agrees with, naming the seed its
/// fingerprint picks or, without one, each seed of its letter. A given seed
/// that agrees with no line, whatever its letter, is skipped, not failed:
/// it gets "seed \<n\> (letter \<L\>) agrees with no seat-key line: not checked
/// here; …", after the agreeing prints, in input order (the PR 31 build's
/// review M-3, review r135 M-1).
pub fn check(lines: &[SeatKeyLine], set: &SeedSet, network: Network) -> Result<Vec<String>, Error> {
    let kind = bitcoin::NetworkKind::from(network.to_bitcoin());
    let zero = Fingerprint::from([0u8; 4]);
    let mut picks: Vec<Vec<usize>> = Vec::with_capacity(lines.len());
    for l in lines {
        if l.xpub.network != kind {
            return Err(Error::SeatLineNetwork {
                seat: l.seat,
                what: "xpub",
                theirs: if l.xpub.network == bitcoin::NetworkKind::Main {
                    "mainnet"
                } else {
                    "signet, testnet and regtest"
                },
                network: network.to_string(),
            });
        }
        if let Some(c) = crate::plates::coin_of(&l.path).filter(|c| *c != network.coin_type()) {
            return Err(Error::SeatLineNetwork {
                seat: l.seat,
                what: "origin path's coin type",
                theirs: crate::network::coin_networks(c),
                network: network.to_string(),
            });
        }
        let mut cands: Vec<usize> = (0..set.seeds.len())
            .filter(|&k| set.seeds[k].letter() == l.letter)
            .collect();
        if cands.is_empty() {
            let letter = letter_char(l.letter);
            // A given seed that is the line's own, whatever its letter: the
            // card gives the seat the wrong one (journeys r8 R8-9).
            if !l.hot {
                let fp = l.fingerprint.filter(|f| *f != zero);
                let own = set.seeds.iter().find(|s| {
                    fp.is_none_or(|f| s.master_fingerprint() == f)
                        && s.xpub_at(&l.path, network)
                            .is_ok_and(|x| same_key(&x, &l.xpub))
                });
                if let Some(s) = own {
                    return Err(Error::SeatLineWrongLetter {
                        seat: l.seat,
                        letter,
                        seed: s.position(),
                        seed_letter: letter_char(s.letter()),
                        has: if fp.is_some() {
                            "has the line's fingerprint and derives its xpub"
                        } else {
                            "derives the line's xpub"
                        },
                    });
                }
            }
            return Err(if l.hot {
                Error::SeatLineNoHotSeed {
                    seat: l.seat,
                    letter,
                }
            } else {
                Error::SeatLineNoSeed {
                    seat: l.seat,
                    letter,
                }
            });
        }
        if let Some(fp) = l.fingerprint.filter(|f| *f != zero) {
            // Item 7 (f): "a passphrase was given" when item 1 gave one to a
            // given seed of the line's letter.
            let given = cands.iter().any(|&k| set.seeds[k].has_passphrase());
            cands.retain(|&k| set.seeds[k].master_fingerprint() == fp);
            if cands.is_empty() {
                return Err(Error::SeatLineFingerprint {
                    seat: l.seat,
                    letter: letter_char(l.letter),
                    fingerprint: fp.to_string(),
                    given,
                });
            }
        }
        picks.push(cands);
    }
    let mut out = Vec::new();
    let mut used = vec![false; set.seeds.len()];
    for (l, cands) in lines.iter().zip(&picks) {
        let mut agreed = false;
        for &k in cands {
            let s = &set.seeds[k];
            if s.xpub_at(&l.path, network)
                .is_ok_and(|x| same_key(&x, &l.xpub))
            {
                agreed = true;
                used[k] = true;
                out.push(format!(
                    "seed {} → seat @{} (agrees with its seat-key line)",
                    s.position(),
                    l.seat
                ));
            }
        }
        if !agreed {
            return Err(Error::SeatLineXpub {
                seat: l.seat,
                seeds: cands.iter().map(|&k| set.seeds[k].position()).collect(),
                given: cands
                    .iter()
                    .map(|&k| set.seeds[k].has_passphrase())
                    .collect(),
            });
        }
    }
    for (s, _) in set.seeds.iter().zip(&used).filter(|(_, u)| !**u) {
        out.push(format!(
            "seed {} (letter {}) agrees with no seat-key line: not checked here; if it is one of your kit's seat seeds, a seat-key line is missing",
            s.position(),
            letter_char(s.letter())
        ));
    }
    Ok(out)
}
