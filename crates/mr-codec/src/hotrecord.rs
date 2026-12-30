//! The hot child's public record (spec §5c *Minting from the hot child's
//! public record*, §7 `create`, `upgrade` and `verify`'s parentage form,
//! §9 Q43): `--hot-record <L>/<len>/<i>=<word>` (repeatable: the value at
//! the highest index at `--hot-child`'s length is the hot child, every
//! other a child tried and not used), `--hot-key` records,
//! `--hot-parent-passphrase yes|no` and `--hot-parent-fp <fp>`, which take
//! seed L's place in a mint, and the online checks (a) to (i) that need
//! no seed.
//!
//! The record is public: the parent letter, length and index, the child's
//! letter (computed from its word 1, which is dropped once read), its
//! master fingerprint and its account xpubs. Every refusal here is built
//! from those values and from set ids, seat numbers and paths only.

use std::collections::BTreeSet;

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};

use crate::Network;
use crate::error::Error;
use crate::header::{ChildLength, letter_char};
use crate::history::{ChildRef, HistoryCard};
use crate::hot::HotHistory;
use crate::plates::{KeyInput, show_path};

/// The remedy that replaces a record refusal's in `upgrade` with `--hot`
/// (spec §5c, §7 `upgrade`, r176 M-3, r177 M-2): `upgrade` keeps the md1's
/// hot child, so no new child can be made.
pub const UPGRADE_RECORD_TAIL: &str = "`upgrade` keeps the md1's hot child, so this md1 cannot be upgraded from this record: move its funds with `create`";

/// The remedy of the hot/cold guardrail's forward refusals in `upgrade`
/// (§7 `upgrade`; review M13b r9 n-1), which check (f)'s guardrail branch
/// takes for a given card's seat in `upgrade` (r176 M-3).
pub const UPGRADE_GUARD_REMEDY: &str = "`upgrade` keeps the md1's hot child, so this md1 cannot be upgraded with that card beside it: move that card's funds and give it up, or move this md1's funds with `create`, whose search takes another child";

/// Check (g)'s compromised refusal's ending in `upgrade` (r177 M-2).
pub const UPGRADE_THIEF_TAIL: &str = "`upgrade` keeps the md1's hot child, which is the thief's key: move this md1's funds with `create` now";

/// A hot child's public record, read and checked (its word 1 dropped once
/// its letter is computed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotRecord {
    /// The hot child: parent letter, length and index.
    pub child: ChildRef,
    /// The child's letter (from its word 1, or, at the sitting, from the
    /// card's entry when no word is given).
    pub child_letter: u8,
    /// The child's master fingerprint (one across every `--hot-key` record).
    pub fingerprint: Fingerprint,
    /// The child's keys, one per distinct path.
    pub keys: Vec<(DerivationPath, Xpub)>,
    /// The children tried and not used, in the order given.
    pub tried: Vec<ChildRef>,
    /// `--hot-parent-passphrase yes|no`.
    pub parent_passphrase: bool,
    /// `--hot-parent-fp`, seed L's master fingerprint.
    pub parent_fp: Option<Fingerprint>,
}

impl HotRecord {
    /// The child's key at `path`, when a record gives it.
    pub fn key_at(&self, path: &DerivationPath) -> Option<Xpub> {
        self.keys.iter().find(|(p, _)| p == path).map(|(_, x)| *x)
    }
}

/// The child part of a `--hot-record` value (spec §5c, W1T §T19.1): the
/// child's own letter, or its word 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotChild<'a> {
    /// One capital letter `A` ... `P`, as its index 0 ... 15.
    Letter(u8),
    /// The child's word 1 (its letter is computed from it).
    Word(&'a str),
}

/// The syntax of a `--hot-record` value (spec §5c (a)), `<L>/<12|24>/<i>`
/// as `--retire-child` takes it, then `=<C>` or `=<word>`: the child and
/// its letter or word (`None` when absent). One capital letter `A` ... `P`
/// is the child's letter; any other single capital letter is a usage
/// error; any other value is a word. The reason names no part of the
/// value.
pub fn split_value(
    s: &str,
    word_required: bool,
) -> Result<(ChildRef, Option<HotChild<'_>>), String> {
    let bad = || {
        if word_required {
            "not `LETTER/12/I=CHILD` or `LETTER/24/I=CHILD` (letter A … P, I 0 … 15 with no leading zero, CHILD the child's letter A … P or its word 1)".to_owned()
        } else {
            "not `LETTER/12/I` or `LETTER/24/I`, with `=CHILD` or without (letter A … P, I 0 … 15 with no leading zero, CHILD the child's letter A … P or its word 1)".to_owned()
        }
    };
    let (child, word) = match s.split_once('=') {
        Some((c, w)) => (c, Some(w)),
        None => (s, None),
    };
    let child = ChildRef::parse(child).map_err(|_| bad())?;
    match word {
        Some(w) if w.is_empty() || w.contains(char::is_whitespace) => Err(bad()),
        Some(w) => match w.as_bytes() {
            [c @ b'A'..=b'P'] => Ok((child, Some(HotChild::Letter(c - b'A')))),
            [b'A'..=b'Z'] => Err(bad()),
            _ => Ok((child, Some(HotChild::Word(w)))),
        },
        None if word_required => Err(bad()),
        None => Ok((child, None)),
    }
}

/// The syntax of a `--hot-parent-fp` value (spec §5c, PR 47): eight hex
/// digits, either case.
pub fn parse_parent_fp(s: &str) -> Result<Fingerprint, String> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("not a master fingerprint: eight hex digits".to_owned());
    }
    let mut b = [0u8; 4];
    for (k, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[2 * k..2 * k + 2], 16)
            .map_err(|_| "not a master fingerprint: eight hex digits".to_owned())?;
    }
    Ok(Fingerprint::from(b))
}

/// The letter of a `--hot-record` value's word 1 (the `k`-th value), as
/// `--word1` reads it (spec §5c, §3: "the child letter may come from the
/// record's word 1").
pub fn word_letter(k: usize, word: &str) -> Result<u8, Error> {
    crate::seeds::word1_letter(0, word).map_err(|e| match e {
        Error::Word1NotInList { nearest, .. } => Error::HotRecordWordNotInList { k, nearest },
        e => e,
    })
}

/// Check (b) (spec §5c): the value at the highest index at `--hot-child`'s
/// length (the first given among equals) is the hot child, and it names
/// `--hot-child`'s letter. Returns its position in `values`.
pub fn pick_hot(values: &[ChildRef], letter: u8, length: ChildLength) -> Result<usize, Error> {
    let mut best: Option<usize> = None;
    for (k, v) in values.iter().enumerate() {
        if v.length == length && best.is_none_or(|b| v.index > values[b].index) {
            best = Some(k);
        }
    }
    let Some(k) = best else {
        return Err(Error::HotRecord(format!(
            "no `--hot-record` value is at `--hot-child`'s length {}",
            length.words()
        )));
    };
    let v = values[k];
    if v.parent != letter {
        return Err(Error::HotRecord(format!(
            "`--hot-record {}` does not match `--hot-child {}:{}`: the record must be of the child `--hot-child` names",
            v.text(),
            letter_char(letter),
            length.words()
        )));
    }
    Ok(k)
}

/// Check (c) (spec §5c *Tried children*): a tried child of another parent,
/// one equal to the hot child, one above the hot child's index, and one at
/// the hot child's length above the online floor `floor` whose letter is
/// free on this card (not the parent's, not in `taken`) are refused.
/// `tried` carries each tried child's letter.
pub fn check_tried(
    hot: &ChildRef,
    tried: &[(ChildRef, u8)],
    floor: Option<u32>,
    taken: &BTreeSet<u8>,
    upgrade: bool,
) -> Result<(), Error> {
    let l = letter_char(hot.parent);
    for (t, letter) in tried {
        if t.parent != hot.parent {
            return Err(Error::HotRecord(format!(
                "tried child {} is not seed {l}'s: a tried child is one of seed {l}, the hot child's parent; give only seed {l}'s children as tried",
                t.text()
            )));
        }
        if t == hot {
            return Err(Error::HotRecord(format!(
                "tried child {} of seed {l} is the hot child {}: give each child once",
                t.child_text(),
                hot.child_text()
            )));
        }
        if t.index > hot.index {
            let remedy = if upgrade {
                UPGRADE_RECORD_TAIL.to_owned()
            } else {
                format!("make the hot child at an index above {}", t.index)
            };
            return Err(Error::HotRecord(format!(
                "tried child {} of seed {l} is above hot child {}: its words were where the record was made, and no floor covers it: {remedy}",
                t.child_text(),
                hot.child_text()
            )));
        }
        let above_floor = floor.is_none_or(|f| t.index > f);
        if t.length == hot.length && above_floor && *letter != hot.parent && !taken.contains(letter)
        {
            return Err(Error::HotRecord(format!(
                "tried child {} of seed {l} has letter {}, free on this card, so its letter did not pass it over: check its word 1 as the signer shows it",
                t.child_text(),
                letter_char(*letter)
            )));
        }
    }
    Ok(())
}

/// The account paths every record carries (spec §5c: `m/86'/coin'/0'`,
/// `m/84'/coin'/0'`, `m/49'/coin'/0'` and `m/44'/coin'/0'`), in that order.
pub fn account_paths(network: Network) -> Vec<DerivationPath> {
    let coin = network.coin_type();
    [86u32, 84, 49, 44]
        .iter()
        .map(|p| {
            DerivationPath::from(vec![
                ChildNumber::Hardened { index: *p },
                ChildNumber::Hardened { index: coin },
                ChildNumber::Hardened { index: 0 },
            ])
        })
        .collect()
}

/// A path the record must carry, and why: an account (`None`), this card's
/// hot seat, or a `--hot-on` card's hot seat (its set id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathNeed {
    /// One of the four accounts.
    Account,
    /// This card's hot seat.
    HotSeat,
    /// A `--hot-on` card's hot seat, which carries no fingerprint there.
    HotOn(String),
}

/// Check (d) (spec §5c): the paths. `records` are the parsed `--hot-key`
/// values (a record not at the path it names is refused by its parse,
/// first); each must be at a distinct required path, and every required
/// path must have one. Returns the keys by path. `create`: the run is
/// `create`'s, whose text for a record at the other coin type takes
/// [`crate::plates::hot_key_coin_remedy`] (mr-batch-2 item (8), must-decide
/// B2-MD1); `verify`'s parentage check passes `false` and takes
/// [`crate::plates::verify_hot_key_coin_remedy`] (mr-batch-3 item (6)).
pub fn check_paths(
    records: &[KeyInput],
    required: &[(DerivationPath, PathNeed)],
    create: bool,
) -> Result<Vec<(DerivationPath, Xpub)>, Error> {
    let list = || {
        let mut v: Vec<String> = Vec::new();
        for (p, _) in required {
            let t = show_path(p);
            if !v.contains(&t) {
                v.push(t);
            }
        }
        v.join(", ")
    };
    for (b, r) in records.iter().enumerate() {
        if let Some(a) = records[..b].iter().position(|a| a.path == r.path) {
            return Err(Error::HotRecord(format!(
                "`--hot-key` records {} and {} are both at {}: give one record per path",
                a + 1,
                b + 1,
                show_path(&r.path)
            )));
        }
        if !required.iter().any(|(p, _)| *p == r.path) {
            // A record at a required path with the other coin type is named
            // so, with the rerun, as §7 `--network` names a plate's (spec
            // §5c (d), journeys r7 J6 N3).
            let other = crate::plates::other_coin_path(&r.path)
                .filter(|q| required.iter().any(|(p, _)| p == q))
                .map(|_| {
                    let coin = crate::plates::coin_of(&r.path);
                    format!(
                        ": {} is this record's path {}",
                        show_path(&r.path),
                        if create {
                            crate::plates::hot_key_coin_remedy(coin)
                        } else {
                            crate::plates::verify_hot_key_coin_remedy(coin)
                        }
                    )
                })
                .unwrap_or_default();
            return Err(Error::HotRecord(format!(
                "`--hot-key` record {} is at {}, a path the record does not use: give the hot child's records at {} only{other}",
                b + 1,
                show_path(&r.path),
                list()
            )));
        }
    }
    for (p, need) in required {
        if records.iter().any(|r| r.path == *p) {
            continue;
        }
        return Err(Error::HotRecord(match need {
            PathNeed::HotOn(id) => format!(
                "`--hot-key` has no record at {}, set {id}'s hot seat path: that card carries no fingerprint there, so its hot child is confirmed by its key: give the hot child's record at {}",
                show_path(p),
                show_path(p)
            ),
            _ => format!(
                "`--hot-key` has no record at {}: give the hot child's record at each of {}",
                show_path(p),
                list()
            ),
        }));
    }
    Ok(records.iter().map(|r| (r.path.clone(), r.xpub)).collect())
}

/// Check (e)'s first step (spec §5c): one master fingerprint across every
/// `--hot-key` record, not `00000000`.
pub fn one_fingerprint(records: &[KeyInput]) -> Result<Fingerprint, Error> {
    let zero = Fingerprint::default();
    let Some(first) = records.first() else {
        return Err(Error::HotRecord(
            "`--hot-key` gives no record: give the hot child's records".to_owned(),
        ));
    };
    let f = first.fingerprint.unwrap_or(zero);
    for (b, r) in records.iter().enumerate().skip(1) {
        let g = r.fingerprint.unwrap_or(zero);
        if g != f {
            return Err(Error::HotRecord(format!(
                "`--hot-key` records 1 and {} carry master fingerprints {f} and {g}: the records are one child's, with one fingerprint: export them again from the child on its signer",
                b + 1
            )));
        }
    }
    if f == zero {
        return Err(Error::HotRecord(
            "`--hot-key` records carry master fingerprint 00000000, which decides nothing: give the records as the child's signer exports them, with its master fingerprint".to_owned(),
        ));
    }
    Ok(f)
}

/// A non-hot seat as the parent's-fingerprint check and check (f) read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownSeat {
    /// The given card's name (`set <id>` or `md1 <prefix>`); `None` for
    /// this card's seat.
    pub card: Option<String>,
    /// The seat (stored).
    pub seat: u8,
    /// This card's seat's typed number in `create` (build readings of PRs
    /// 45 and 47, item 18: §7's E47 form, " (typed @j)" after a stored
    /// seat when j ≠ i); `None` for a given card's seat and in `upgrade`.
    pub typed: Option<u32>,
    /// Its letter, when known (an md1 has none).
    pub letter: Option<u8>,
    /// Its master fingerprint, when known (`00000000` is none).
    pub fingerprint: Option<Fingerprint>,
    /// `upgrade`: the md1's seat (this card's seat in `upgrade` only).
    pub md1: Option<Md1Seat>,
}

/// An md1 seat as `upgrade` reads it, for check (f) (spec §7 `create`,
/// reviews r268 I-2, r269 I-2, r270 I-1; spec fold "Seat advice
/// simplified").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md1Seat {
    /// The seat's origin path.
    pub path: DerivationPath,
    /// The md1's xpub there, when it keys the seat.
    pub key: Option<Xpub>,
    /// The fingerprint the md1 declares there, if any.
    pub declared: Option<Fingerprint>,
}

impl KnownSeat {
    /// "seat @i", "seat @i (typed @j)" or "set \<id\>'s seat @j".
    fn name(&self) -> String {
        match &self.card {
            None => format!("seat {}", self.at()),
            Some(c) => format!("{c}'s seat @{}", self.seat),
        }
    }

    /// "@i", or "@i (typed @j)" for this card's seat whose typed number
    /// differs (item 18).
    fn at(&self) -> String {
        match self.typed {
            Some(j) if self.card.is_none() && j != u32::from(self.seat) => {
                format!("@{} (typed @{j})", self.seat)
            }
            _ => format!("@{}", self.seat),
        }
    }
}

/// The parent's fingerprint (spec §5c *The parent's fingerprint*, at check
/// (e); spec PR 47): `field` is `--hot-parent-fp`, `this` this card's
/// non-hot seats, `given` the given cards' non-hot seats. In order: (1) a
/// `00000000` field refused; (2) with a seat of letter L on this card, the
/// field required, and every such seat's known fingerprint equal to it
/// (one not known: a warning, returned); (4) when given, it differs from
/// every seat of another letter, this card's or a given card's.
pub fn parent_fp_check(
    l: u8,
    field: Option<Fingerprint>,
    this: &[KnownSeat],
    given: &[KnownSeat],
    upgrade: bool,
) -> Result<Vec<String>, Error> {
    let lc = letter_char(l);
    let zero = Fingerprint::default();
    if field == Some(zero) {
        return Err(Error::HotRecord(format!(
            "`--hot-parent-fp 00000000` decides nothing: give seed {lc}'s master fingerprint as its signer shows it"
        )));
    }
    let mut warnings = Vec::new();
    let of_l: Vec<&KnownSeat> = this.iter().filter(|s| s.letter == Some(l)).collect();
    if let Some(first) = of_l.first() {
        let Some(fp) = field else {
            return Err(Error::HotRecord(format!(
                "this card has seat {} of letter {lc}, the hot child's parent's letter: give `--hot-parent-fp <fp>`, seed {lc}'s master fingerprint with the passphrase the child was made with, read from seed {lc}'s own signer or plate, so that `mr` can check that seat's seed is seed {lc}",
                first.at()
            )));
        };
        for s in &of_l {
            match s.fingerprint.filter(|f| *f != zero) {
                Some(f) if f != fp => {
                    let mut t = format!(
                        "seat {} has letter {lc} but fingerprint {f}, not seed {lc}'s {fp} (`--hot-parent-fp`): another seed of letter {lc}, or seed {lc} with another passphrase, fills it, and the hot entry names its parent by letter: choose a parent whose letter no other seed has, or read `--hot-parent-fp` again from seed {lc}'s own signer or plate (never from this seat), and check the passphrase",
                        s.at()
                    );
                    if upgrade {
                        t.push_str("; ");
                        t.push_str(UPGRADE_RECORD_TAIL);
                    }
                    return Err(Error::HotRecord(t));
                }
                Some(_) => {}
                None => warnings.push(format!(
                    "seat {} has letter {lc}, the hot child's parent's, but no fingerprint known here: its seed cannot be told from seed {lc} online; the closing sitting checks it with seed {lc}; to check it now, {} with seed {lc} in `--seeds` in place of `--hot-record`",
                    s.at(),
                    if upgrade { "upgrade" } else { "mint" }
                )),
            }
        }
    }
    if let Some(fp) = field {
        for s in this.iter().chain(given) {
            // A seat of letter L is not compared here: this card's are
            // step (2)'s, and a given card's may be another seed of that
            // letter (a co-signer's card).
            // An md1's seats carry no letter: seed L there names no other
            // letter.
            let Some(k) = s.letter.filter(|k| *k != l) else {
                continue;
            };
            if s.fingerprint == Some(fp) {
                let k = letter_char(k);
                return Err(Error::HotRecord(format!(
                    "{} has letter {k} but seed {lc}'s fingerprint {fp} (`--hot-parent-fp`): one seed has one letter: check seat {}'s letter (`--seat-map` or `--word1`) and `--hot-parent-fp`",
                    s.name(),
                    s.at()
                )));
            }
        }
    }
    Ok(warnings)
}

/// Check (f) (spec §5c (f), §7 `create`): the record's fingerprint is no
/// fingerprint the run knows but a hot seat's: this card's seats `this`,
/// the given cards' seats `given`, the given seeds `seeds` (position,
/// fingerprint) and `--hot-parent-fp`. A seat of the child's letter is
/// the child on a cold seat (the hot/cold guardrail's text); any other
/// match is another seed's keys. In `upgrade`, a match with an md1 seat
/// @\<j\>'s declared fingerprint, where the records' key at @\<j\>'s path,
/// if they give one, is not the md1's key there: where the md1 keys the hot
/// seat with the records' key (`hot_keyed`), refused naming the md1 seat
/// and ending with the seat-key pointer; where it does not, the texts above
/// with the pointer after their advice (spec §7 `create`; reviews r268 I-2,
/// r269 I-2, r270 I-1; spec fold "Seat advice simplified"). Where the
/// records' key at @\<j\>'s path is the md1's, the guardrail's text stands.
pub fn check_not_other_keys(
    rec: &HotRecord,
    this: &[KnownSeat],
    given: &[KnownSeat],
    seeds: &[(usize, Fingerprint)],
    upgrade: bool,
    hot_keyed: bool,
) -> Result<(), Error> {
    let fp = rec.fingerprint;
    let c = rec.child;
    let lc = letter_char(c.parent);
    let ct = c.child_text();
    // The signer at hand holds the parent seed or another one.
    let load = "load the child on the signer before exporting its keys, and never in place of a seed that is not backed up";
    for s in this.iter().chain(given) {
        if s.fingerprint != Some(fp) {
            continue;
        }
        // `upgrade`: an md1 seat that declares the records' fingerprint,
        // whose key the records do not show to be the md1's there.
        let md1_other = upgrade
            && s.card.is_none()
            && s.md1.as_ref().is_some_and(|m| {
                m.declared == Some(fp)
                    && !rec.key_at(&m.path).zip(m.key).is_some_and(|(a, b)| {
                        a.public_key == b.public_key && a.chain_code == b.chain_code
                    })
            });
        let pointer = crate::error::SEAT_KEY_POINTER;
        if md1_other && hot_keyed {
            return Err(Error::HotRecord(format!(
                "seat @{}: the md1 card declares master fingerprint {fp} for it, which the records of hot child {ct} of seed {lc} carry, and their key is the md1's at the hot seat: {pointer}",
                s.seat
            )));
        }
        let more = if md1_other {
            format!(
                "; if these records were exported with the child loaded and they still carry {fp}, {pointer}"
            )
        } else {
            String::new()
        };
        if s.letter == Some(rec.child_letter) {
            let remedy = match (&s.card, upgrade) {
                (_, false) => format!("make a new child above the floor on seed {lc}'s signer"),
                (Some(_), true) => UPGRADE_GUARD_REMEDY.to_owned(),
                (None, true) => "move this md1's funds with `create`".to_owned(),
            };
            return Err(Error::HotRecord(format!(
                "hot child {ct} of seed {lc} fills {}: a BIP-85 child may fill only the hot seat; {remedy}{more}",
                s.name()
            )));
        }
        let who = match s.letter {
            Some(k) => format!(" (seed {})", letter_char(k)),
            None => String::new(),
        };
        let whose = match s.letter {
            Some(k) => format!("seed {}'s", letter_char(k)),
            None => "that seat's seed's".to_owned(),
        };
        return Err(Error::HotRecord(format!(
            "the record's fingerprint {fp} is {}'s{who}: these keys are {whose}, not child {ct} of seed {lc}: {load}{more}",
            s.name()
        )));
    }
    for (n, f) in seeds {
        if *f == fp {
            return Err(Error::HotRecord(format!(
                "the record's fingerprint {fp} is seed {n}'s: these keys are seed {n}'s, not child {ct} of seed {lc}: {load}"
            )));
        }
    }
    if rec.parent_fp == Some(fp) {
        return Err(Error::HotRecord(format!(
            "the record's fingerprint {fp} is seed {lc}'s own (`--hot-parent-fp`): these keys are seed {lc}'s, not child {ct} of seed {lc}: {load}"
        )));
    }
    Ok(())
}

/// Whether a given card's hot seat holds the record's child: by its
/// Fingerprints TLV entry there, else by its identified key there against
/// the record's key at that path. `None` when neither decides; the second
/// field says "by key".
pub fn card_holds(rec: &HotRecord, card: &HistoryCard) -> Option<(bool, bool)> {
    let seat = usize::from(card.hot_seat()?);
    let zero = Fingerprint::default();
    if let Some(f) = card
        .fingerprints
        .get(seat)
        .copied()
        .flatten()
        .filter(|f| *f != zero)
    {
        return Some((f == rec.fingerprint, false));
    }
    let x = card.xpubs.get(seat).copied().flatten()?;
    let path = card.paths.get(seat)?;
    let k = rec.key_at(path)?;
    Some((
        k.public_key == x.public_key && k.chain_code == x.chain_code,
        true,
    ))
}

/// Check (g) (spec §5c, the fingerprint cross-check, r174 I-3): the record
/// against the hot seat of every given card, `--compromised` ones
/// included. A match with a compromised card is refused whatever its
/// entry; a match with a card whose child entry is not the record's
/// child is refused.
pub fn cross_check(rec: &HotRecord, history: &HotHistory, upgrade: bool) -> Result<(), Error> {
    let c = rec.child;
    let ct = c.child_text();
    for card in &history.cards {
        let Some((true, by_key)) = card_holds(rec, card) else {
            continue;
        };
        if history.compromised.iter().any(|id| *id == card.set_id) {
            let tail = if upgrade {
                UPGRADE_THIEF_TAIL
            } else {
                "make a new child above the floor"
            };
            return Err(Error::HotRecord(format!(
                "the record of hot child {ct} is the hot child of compromised set {}: this is the thief's key: {tail}",
                card.set_id
            )));
        }
        let Some(entry) = card.child else { continue };
        if entry.child_ref() != c {
            return Err(Error::HotRecord(format!(
                "the record of hot child {ct} is set {}'s hot child {} by {}: these are that child's words, not child {ct}: give the words of child {ct}",
                card.set_id,
                entry.child_ref().child_text(),
                if by_key { "key" } else { "fingerprint" }
            )));
        }
    }
    Ok(())
}

/// Check (h) (spec §5c): the record's child letter, not the parent's and
/// free on this card (`taken`: the letter and what takes it, as
/// [`crate::history::TakenBy::text`] says it).
pub fn check_letter(rec: &HotRecord, taken: &[(u8, String)], upgrade: bool) -> Result<(), Error> {
    let c = rec.child;
    let k = rec.child_letter;
    let lc = letter_char(c.parent);
    let what = if k == c.parent {
        Some(format!("seed {lc}'s own"))
    } else {
        taken.iter().find(|(l, _)| *l == k).map(|(_, w)| w.clone())
    };
    let Some(what) = what else {
        return Ok(());
    };
    let remedy = if upgrade {
        UPGRADE_RECORD_TAIL.to_owned()
    } else if c.index + 1 >= crate::bip85::HOT_RESERVED {
        "no reserved index is left above 15: give another cold seed as parent".to_owned()
    } else {
        format!(
            "make child {}/{} on seed {lc}'s signer, and give child {} too, as tried",
            c.length.words(),
            c.index + 1,
            c.child_text()
        )
    };
    Err(Error::HotRecord(format!(
        "hot child {}'s letter {} is {what} on this card: {remedy}",
        c.child_text(),
        letter_char(k)
    )))
}

/// Check (i) (spec §5c), without `--hot-on`: the record's index above the
/// online floor, its cause the skip print's tail ("at or below set
/// \<id\>'s hot child \<len′\>/\<i′\>").
pub fn check_floor(
    rec: &HotRecord,
    f: &crate::history::Floors,
    upgrade: bool,
) -> Result<(), Error> {
    let c = rec.child;
    let Some(floor) = f.floor.filter(|fl| c.index <= *fl) else {
        return Ok(());
    };
    let lc = letter_char(c.parent);
    let skip = crate::history::skip_print(c.parent, floor, f);
    let cause = match skip.split_once(" skipped: ") {
        Some((_, tail)) => format!(" ({tail})"),
        None => String::new(),
    };
    let remedy = if upgrade {
        UPGRADE_RECORD_TAIL.to_owned()
    } else if floor + 1 >= crate::bip85::HOT_RESERVED {
        "indexes 0 … 15 are used: give another cold seed as parent".to_owned()
    } else {
        format!("make the child at an index above {floor} on seed {lc}'s signer")
    };
    Err(Error::HotRecord(format!(
        "hot child {} of seed {lc} is at or below the floor {floor} of seed {lc}'s children, both lengths{cause}: {remedy}",
        c.child_text()
    )))
}
