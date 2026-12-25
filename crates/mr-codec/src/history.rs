//! The hot-child floor and history (spec §5c "Hot seed from a BIP-85
//! child": "One floor per parent", "The history input is mandatory",
//! "`--retire-child` is the fallback", "The latest card carries the whole
//! history", "Parent confirmation for (i)", "When the 16 indexes run out";
//! `--compromised` in `create`/`upgrade`; plan M10b).
//!
//! The library half only: the verbs parse the flags, ask the own-card
//! question and print (M13a, M13b). The inputs are a [`HotHistory`]: the
//! cards given with `--sibling` or `--bundle-card` ([`HistoryCard`]), each
//! with the owner's answer to the own-card question, and the
//! `--retire-child`, `--first-hot-child` and `--compromised` values.
//!
//! - [`floors`] confirms each card's child entry against the parent
//!   ([`confirm`]) and takes the **floor** (every card not disproved, and
//!   `--retire-child`) and the **history floor** (history inputs only).
//! - [`search_above`] is the base search restricted to indexes above the
//!   floor; [`crate::hot::hot_child_search`] runs it on a history.
//! - [`plan_hot_child`] is what `create` runs for `--hot-child`: the flag
//!   rules, the mandatory history input, the `--first-hot-child`
//!   attestation, and the search with its prints, or, with `--hot-on`, the
//!   child that card's hot entry names, at the history floor.
//! - [`cross_card_guard`] is the hot/cold guardrail across the given cards,
//!   both ways.

use std::collections::BTreeSet;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};

use crate::Error;
use crate::card::Card;
use crate::header::{AccountSeed, BundleEntry, Child, ChildLength, letter_char};
use crate::hot::HotHistory;
use crate::seeds::Seed;

/// A child of a parent seed by letter: `<L>/<len>/<i>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChildRef {
    /// The parent's letter.
    pub parent: u8,
    /// The child's length.
    pub length: ChildLength,
    /// The BIP-85 index i.
    pub index: u32,
}

impl ChildRef {
    /// `<L>/<len>/<i>`.
    pub fn text(&self) -> String {
        format!("{}/{}", letter_char(self.parent), self.child_text())
    }

    /// `<len>/<i>`.
    pub fn child_text(&self) -> String {
        format!("{}/{}", self.length.words(), self.index)
    }

    /// A `--retire-child` value, `<letter>/<12|24>/<i>` with i in 0 … 15
    /// (the reserved indexes; a higher index is no hot child).
    pub fn parse(s: &str) -> Result<ChildRef, Error> {
        let bad = || Error::RetireChildSyntax(s.to_owned());
        let mut it = s.split('/');
        let (Some(l), Some(len), Some(i), None) = (it.next(), it.next(), it.next(), it.next())
        else {
            return Err(bad());
        };
        let parent = match l.as_bytes() {
            [c @ b'A'..=b'P'] => c - b'A',
            _ => return Err(bad()),
        };
        let length = match len {
            "12" => ChildLength::Words12,
            "24" => ChildLength::Words24,
            _ => return Err(bad()),
        };
        if i.is_empty() || i.len() > 2 || !i.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let index: u32 = i.parse().map_err(|_| bad())?;
        if index >= crate::bip85::HOT_RESERVED || (i.len() > 1 && i.starts_with('0')) {
            return Err(bad());
        }
        Ok(ChildRef {
            parent,
            length,
            index,
        })
    }
}

/// The hot child as the history and the cross-card guardrail read it
/// (spec §5c): derived from seed L, or taken from its public record
/// (§9 Q43), whose keys are known only at the record's paths, so a route
/// that needs the child's key elsewhere is left undecided, to the sitting.
#[derive(Clone, Copy)]
pub enum HotKeys<'a> {
    /// The child derived from seed L.
    Seed(&'a Seed),
    /// The child's public record.
    Record(&'a crate::hotrecord::HotRecord),
}

impl HotKeys<'_> {
    /// The child's letter.
    pub fn letter(&self) -> u8 {
        match self {
            HotKeys::Seed(s) => s.letter(),
            HotKeys::Record(r) => r.child_letter,
        }
    }

    /// The child's master fingerprint.
    pub fn master_fingerprint(&self) -> Fingerprint {
        match self {
            HotKeys::Seed(s) => s.master_fingerprint(),
            HotKeys::Record(r) => r.fingerprint,
        }
    }

    /// The child's key at `path`: derived, or the record's (`None` when no
    /// record is at that path).
    pub fn key_at(&self, path: &DerivationPath) -> Result<Option<Xpub>, Error> {
        match self {
            HotKeys::Seed(s) => Ok(Some(s.xpub_at(path, crate::Network::Testnet)?)),
            HotKeys::Record(r) => Ok(r.key_at(path)),
        }
    }

    /// Whether the given seed `s` is the child: the same seed, or, for a
    /// record, the same master fingerprint.
    pub fn same_seed(&self, s: &Seed) -> bool {
        match self {
            HotKeys::Seed(x) => x.same_seed(s),
            HotKeys::Record(r) => s.master_fingerprint() == r.fingerprint,
        }
    }
}

/// A card's child entry (spec §3: the one bundle entry with the child
/// flag): the parent's letter and the child.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChildEntry {
    /// The parent's letter.
    pub parent: u8,
    /// The child (length, index, child letter).
    pub child: Child,
}

impl ChildEntry {
    /// The child it names.
    pub fn child_ref(&self) -> ChildRef {
        ChildRef {
            parent: self.parent,
            length: self.child.length,
            index: u32::from(self.child.index),
        }
    }
}

/// One card given with `--sibling` or `--bundle-card`, as the hot-child
/// rules see it. Every per-seat vector is indexed by stored seat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HistoryCard {
    /// The set id (hex), as the prints name it.
    pub set_id: String,
    /// The card digest (hex), when the card is an mr1 card.
    pub digest: Option<String>,
    /// Each seat's letter (empty for an md1 card, [`HistoryCard::md1`]).
    pub seat_letters: Vec<u8>,
    /// Each seat's master fingerprint, from the card's Fingerprints TLV
    /// (`--sibling-keys` carry xpubs only: see `xpubs`).
    pub fingerprints: Vec<Option<Fingerprint>>,
    /// Each seat's identified key (review M13b r7 I-1): its `--sibling-keys`
    /// xpub, where the key is identified with that seat, else the card's
    /// own Pubkeys TLV key for it, identified with its seat by
    /// construction; `None` when neither is known.
    pub xpubs: Vec<Option<Xpub>>,
    /// Each seat's candidate keys (review M13b r6 I-1): for a seat that
    /// `--sibling-keys` given unbound filled among the undistinguished
    /// seats of its origin path, the keys that filled those seats, one of
    /// which is its key; empty for every other seat.
    pub candidates: Vec<Vec<Xpub>>,
    /// Each seat's origin path.
    pub paths: Vec<DerivationPath>,
    /// The child entry, if the card has one.
    pub child: Option<ChildEntry>,
    /// The first hot-seat rule the card's hot seat fails, from its template
    /// (`None`: it passes, or the card has no hot seat).
    pub hot_seat_rule: Option<u8>,
    /// The owner's "yes" to the own-card question (spec §5c: "Yes makes it
    /// the **owner's own**").
    pub owner_own: bool,
    /// The name of the device that holds its hot child, when the kit notes
    /// give it.
    pub device: Option<String>,
}

impl HistoryCard {
    /// A card with these seat letters and nothing else known.
    pub fn new(set_id: &str, seat_letters: &[u8]) -> HistoryCard {
        HistoryCard {
            set_id: set_id.to_owned(),
            seat_letters: seat_letters.to_vec(),
            fingerprints: vec![None; seat_letters.len()],
            xpubs: vec![None; seat_letters.len()],
            candidates: vec![Vec::new(); seat_letters.len()],
            ..HistoryCard::default()
        }
    }

    /// A given md1 card, as the hot/cold guardrail's forward order reads it
    /// (spec §5c "any card given with `--sibling` or `--bundle-card`";
    /// review M13b r8 I-1): `id` its 32-bit id prefix, each seat's origin
    /// path, master fingerprint (its Fingerprints TLV) and identified key
    /// (its `--sibling-keys` key identified with the seat, else its Pubkeys
    /// TLV key). No seat letters, no child entry, no hot seat: every seat
    /// is cold. The candidate keys are the caller's to set.
    pub fn md1(
        id: &str,
        paths: Vec<DerivationPath>,
        fingerprints: Vec<Option<Fingerprint>>,
        xpubs: Vec<Option<Xpub>>,
    ) -> HistoryCard {
        let n = paths.len();
        HistoryCard {
            set_id: id.to_owned(),
            fingerprints,
            xpubs,
            candidates: vec![Vec::new(); n],
            paths,
            ..HistoryCard::default()
        }
    }

    /// The card's hot seat: the one seat whose letter is its child entry's
    /// child letter (spec §3: that entry is the card's hot entry).
    pub fn hot_seat(&self) -> Option<u8> {
        let c = self.child?;
        let seats: Vec<usize> = (0..self.seat_letters.len())
            .filter(|&i| self.seat_letters[i] == c.child.child_letter)
            .collect();
        match seats[..] {
            [s] => Some(s as u8),
            _ => None,
        }
    }

    /// The seats filled undistinguished with seat `j` (review M13b r6 I-1):
    /// every seat at `j`'s origin path with candidate keys, when `j` has
    /// them; empty otherwise.
    pub fn undecided_group(&self, j: usize) -> Vec<usize> {
        if self.candidates.get(j).is_none_or(Vec::is_empty) {
            return Vec::new();
        }
        let Some(p) = self.paths.get(j) else {
            return Vec::new();
        };
        (0..self.paths.len())
            .filter(|&k| {
                self.paths.get(k) == Some(p)
                    && self.candidates.get(k).is_some_and(|c| !c.is_empty())
            })
            .collect()
    }

    /// Whether the hot seat's key is one of its path's candidate keys, not
    /// identified with it ([`HistoryCard::candidates`]).
    pub fn hot_seat_undecided(&self) -> bool {
        self.hot_seat()
            .is_some_and(|s| !self.undecided_group(usize::from(s)).is_empty())
    }

    /// A decoded card, with its `--sibling-keys` xpubs identified with
    /// their seats, by stored seat (empty when none are given): its set id,
    /// seat letters, Fingerprints TLV, each seat's identified key (that
    /// xpub, else the card's own Pubkeys TLV key for the seat, review M13b
    /// r7 I-1), origin paths and child entry, and its hot seat's hot-seat
    /// test. The candidate keys are the caller's to set.
    pub fn from_card(card: &Card, sibling_keys: &[Option<Xpub>]) -> Result<HistoryCard, Error> {
        // Every card seat of every shape (plan D3, O5): its declared
        // fingerprint and origin path.
        let seats = card.card_seats();
        let n = card.seat_letters.len();
        // The Pubkeys TLV key as an xpub at the seat's origin; the readers
        // compare public key and chain code only, so the network is moot.
        let tlv = crate::seating::SeatingCard::of(card, crate::Network::Testnet);
        let fingerprints = (0..n)
            .map(|i| seats.fingerprints.get(i).copied().flatten())
            .collect();
        let paths = seats
            .paths
            .iter()
            .map(crate::hot::derivation_path)
            .collect();
        let child = card.header.bundle.iter().flatten().find_map(|e| match e {
            BundleEntry::Account {
                seed:
                    AccountSeed::Letter {
                        letter,
                        child: Some(c),
                    },
                ..
            } => Some(ChildEntry {
                parent: *letter,
                child: *c,
            }),
            _ => None,
        });
        let mut out = HistoryCard {
            set_id: card.set_id().to_hex(),
            digest: Some(card.digest().to_hex()),
            seat_letters: card.seat_letters.clone(),
            fingerprints,
            xpubs: (0..n)
                .map(|i| {
                    sibling_keys
                        .get(i)
                        .copied()
                        .flatten()
                        .or_else(|| tlv.keyed_xpub(i as u8))
                })
                .collect(),
            candidates: vec![Vec::new(); n],
            paths,
            child,
            ..HistoryCard::default()
        };
        if let Some(s) = out.hot_seat() {
            // The test runs on the shape that holds the seat (spec §3
            // *Shapes*: exactly one), at the seat's own `@j` there; a card
            // with one shape tests its walk at the card seat.
            let mut held = None;
            for k in 0..card.shape_count() {
                let shape = card.shape(k)?;
                if let Some(j) = shape.seats().iter().position(|&c| c == s) {
                    held = Some((k, j as u8));
                    break;
                }
            }
            let result = match held {
                Some((k, j)) if k > 0 => crate::hot::hot_seat_test(
                    &crate::walk::unit_walk(card.shape(k)?.descriptor())?,
                    j,
                ),
                Some((_, j)) => crate::hot::hot_seat_test(card.walk(), j),
                None => crate::hot::hot_seat_test(card.walk(), s),
            };
            out.hot_seat_rule = match result {
                Ok(()) => None,
                Err(Error::HotSeatTest { rule, .. }) => Some(rule),
                Err(e) => return Err(e),
            };
        }
        Ok(out)
    }
}

/// How parent confirmation (spec §5c "Parent confirmation for (i)") reads a
/// card's child entry for a given parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The hot seat's identified key (`--sibling-keys`, or the card's
    /// Pubkeys TLV) or master fingerprint
    /// (Fingerprints TLV) matches the child the parent derives there.
    Confirmed,
    /// Nothing confirms or disproves it (a letter match alone is 1 in 16
    /// evidence).
    Unconfirmed,
    /// A mismatch proves the entry is another seed's (or this seed's with
    /// another passphrase): it sets no floor.
    Disproved,
}

/// A master fingerprint that decides something: not `00000000`, which the
/// history readers read as no fingerprint (review M13b r6 I-2; a build
/// reading for the spec thread beside E29, whose "a record whose origin
/// fingerprint is `00000000` carries that fingerprint, not none" governs
/// what a card declares).
fn real(f: Option<Fingerprint>) -> Option<Fingerprint> {
    f.filter(|f| *f != Fingerprint::default())
}

/// Seats as a refusal lists them: "@0", "@0 or @1", "@0, @1 or @2".
fn seat_list(seats: &[usize]) -> String {
    let at: Vec<String> = seats.iter().map(|j| format!("@{j}")).collect();
    match at.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

/// Whether `s`, derived at seat `j`'s origin path, is one of `j`'s
/// candidate keys; `None` when `j` has none.
fn among_candidates(card: &HistoryCard, j: usize, s: HotKeys) -> Result<Option<bool>, Error> {
    let (Some(keys), Some(path)) = (
        card.candidates.get(j).filter(|c| !c.is_empty()),
        card.paths.get(j),
    ) else {
        return Ok(None);
    };
    // A record with no key at that path decides nothing (§9 Q43).
    let Some(sx) = s.key_at(path)? else {
        return Ok(None);
    };
    Ok(Some(keys.iter().any(|x| {
        x.public_key == sx.public_key && x.chain_code == sx.chain_code
    })))
}

/// Whether `x`'s key at seat `j`'s path of `card` is unknown (a record with
/// no key there): the candidate-key routes leave such a seat undecided.
fn key_unknown(card: &HistoryCard, j: usize, x: HotKeys) -> Result<bool, Error> {
    Ok(match card.paths.get(j) {
        Some(path) => x.key_at(path)?.is_none(),
        None => true,
    })
}

/// Whether a seat of `parent`'s letter on `card`, its hot seat aside, is the
/// parent's: its identified key (`--sibling-keys`, else the card's Pubkeys
/// TLV) is the key `parent` derives at that seat's path, or its declared
/// master fingerprint, not `00000000`, is the parent's. A letter names one
/// seed on a card (§5c), so such a seat confirms the entry's parent where
/// the card has no hot seat to say so, as a hot seat does (spec §5c *Parent
/// confirmation for (i)*, journeys r8 J6 §4). It confirms nothing when the
/// card's seats of that letter carry two fingerprints (an `upgrade` card
/// whose seeds share a letter).
fn parent_seat_confirms(parent: &Seed, card: &HistoryCard) -> Result<bool, Error> {
    let letter = parent.letter();
    let hot = card.hot_seat().map(usize::from);
    let seats: Vec<usize> = (0..card.seat_letters.len())
        .filter(|&i| card.seat_letters[i] == letter && Some(i) != hot)
        .collect();
    let declared: std::collections::BTreeSet<Fingerprint> = seats
        .iter()
        .filter_map(|&i| real(card.fingerprints.get(i).copied().flatten()))
        .collect();
    if declared.len() > 1 {
        return Ok(false);
    }
    for &i in &seats {
        if let (Some(x), Some(path)) = (card.xpubs.get(i).copied().flatten(), card.paths.get(i)) {
            let px = parent.xpub_at(path, crate::Network::Testnet)?;
            if px.public_key == x.public_key && px.chain_code == x.chain_code {
                return Ok(true);
            }
        }
        if real(card.fingerprints.get(i).copied().flatten()) == Some(parent.master_fingerprint()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Parent confirmation of `card`'s child entry for `parent` (spec §5c): the
/// child `parent` derives at the entry's length and index is compared, for
/// a card with a hot seat, with the identified key at that seat
/// (`--sibling-keys`, else the card's Pubkeys TLV, review M13b r7 I-1) and
/// with that seat's master fingerprint; for any card the entry's child
/// letter can only disprove it. A hot seat filled among its path's undistinguished seats
/// is disproved when the child is none of their keys, and left unconfirmed
/// otherwise (review M13b r6 I-1); a declared `00000000` decides nothing
/// (r6 I-2). A card with no child entry, or one naming another letter, is
/// [`Standing::Disproved`] for this parent.
pub fn confirm(parent: &Seed, card: &HistoryCard) -> Result<Standing, Error> {
    let Some(entry) = card.child else {
        return Ok(Standing::Disproved);
    };
    if entry.parent != parent.letter() {
        return Ok(Standing::Disproved);
    }
    let child = parent.bip85_child(entry.child.length, u32::from(entry.child.index))?;
    if child.letter() != entry.child.child_letter {
        return Ok(Standing::Disproved);
    }
    // On any card, a seat of the parent's letter that the given parent's
    // key or fingerprint matches confirms it (journeys r8 J6 §4).
    let by_seat = parent_seat_confirms(parent, card)?;
    let Some(seat) = card.hot_seat().map(usize::from) else {
        return Ok(if by_seat {
            Standing::Confirmed
        } else {
            Standing::Unconfirmed
        });
    };
    let mut confirmed = by_seat;
    if let (Some(x), Some(path)) = (
        card.xpubs.get(seat).copied().flatten(),
        card.paths.get(seat),
    ) {
        // The public key and chain code decide; the network does not.
        let cx = child.xpub_at(path, crate::Network::Testnet)?;
        if cx.public_key != x.public_key || cx.chain_code != x.chain_code {
            return Ok(Standing::Disproved);
        }
        confirmed = true;
    } else if among_candidates(card, seat, HotKeys::Seed(&child))? == Some(false) {
        return Ok(Standing::Disproved);
    }
    if let Some(fp) = real(card.fingerprints.get(seat).copied().flatten()) {
        if fp != child.master_fingerprint() {
            return Ok(Standing::Disproved);
        }
        confirmed = true;
    }
    Ok(if confirmed {
        Standing::Confirmed
    } else {
        Standing::Unconfirmed
    })
}

/// One given card whose child entry names the parent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CardStanding {
    /// The card's set id.
    pub set_id: String,
    /// The child its entry names.
    pub child: ChildRef,
    /// The entry's child letter.
    pub child_letter: u8,
    /// Its parent confirmation.
    pub standing: Standing,
    /// Whether it is a history input: confirmed, the owner's own, or given
    /// with `--compromised`, and not disproved.
    pub history_input: bool,
    /// Whether it is given with `--compromised`.
    pub compromised: bool,
    /// Its hot seat, if its child fills one.
    pub hot_seat: Option<u8>,
}

/// Why a child is retired (spec §5c: "a child is retired when
/// `--retire-child` names it or when it is the child of a card given with
/// `--compromised`").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetiredBy {
    /// `--retire-child`.
    Flag,
    /// The child of this compromised card.
    Compromised(String),
}

/// A retired child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retired {
    /// The child.
    pub child: ChildRef,
    /// Why.
    pub by: RetiredBy,
}

/// The floors of one parent (spec §5c "One floor per parent, across both
/// lengths").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Floors {
    /// The floor: the highest index, at either length, that a given card's
    /// child entry (not disproved) or a `--retire-child` names; `None` when
    /// none does. The search takes an index above it.
    pub floor: Option<u32>,
    /// The history floor: the same over history inputs only (`--hot-on`
    /// and the at-or-above invariant use it).
    pub history_floor: Option<u32>,
    /// The given cards whose child entry names the parent, in the order
    /// given, disproved ones included.
    pub cards: Vec<CardStanding>,
    /// The retired children of the parent: every `--retire-child` of it,
    /// then the children of its compromised cards.
    pub retired: Vec<Retired>,
    /// The disproof lines ("set \<id\>'s child entry … it sets no floor").
    pub prints: Vec<String>,
}

impl Floors {
    /// Whether any history input names the parent (a card or a
    /// `--retire-child`; `--first-hot-child` aside).
    pub fn has_history_input(&self) -> bool {
        self.cards.iter().any(|c| c.history_input)
            || self.retired.iter().any(|r| r.by == RetiredBy::Flag)
    }
}

/// The disproof print (spec §5c).
pub fn disproof_text(set_id: &str, child: &ChildRef) -> String {
    format!(
        "set {set_id}'s child entry {} is not this seed's child: it sets no floor",
        child.text()
    )
}

/// The floors of `parent` over `history` (spec §5c): each given card whose
/// child entry names the parent's letter is confirmed ([`confirm`]); a
/// disproved one sets no floor and is no history input, an unconfirmed one
/// that is neither the owner's own nor given with `--compromised` raises
/// the floor only; every `--retire-child` of the parent raises both.
pub fn floors(parent: &Seed, history: &HotHistory) -> Result<Floors, Error> {
    floors_by(parent.letter(), history, |card| confirm(parent, card))
}

/// [`floors`] for parent letter `l`, each card's standing given by
/// `standing`.
fn floors_by(
    l: u8,
    history: &HotHistory,
    standing: impl Fn(&HistoryCard) -> Result<Standing, Error>,
) -> Result<Floors, Error> {
    let mut out = Floors::default();
    let raise = |f: &mut Option<u32>, i: u32| *f = Some(f.map_or(i, |g| g.max(i)));
    for card in &history.cards {
        let Some(entry) = card.child.filter(|c| c.parent == l) else {
            continue;
        };
        let child = entry.child_ref();
        let compromised = history.compromised.iter().any(|id| *id == card.set_id);
        let standing = standing(card)?;
        let history_input = match standing {
            Standing::Confirmed => true,
            Standing::Unconfirmed => card.owner_own || compromised,
            Standing::Disproved => false,
        };
        if standing == Standing::Disproved {
            out.prints.push(disproof_text(&card.set_id, &child));
        } else {
            raise(&mut out.floor, child.index);
        }
        if history_input {
            raise(&mut out.history_floor, child.index);
        }
        out.cards.push(CardStanding {
            set_id: card.set_id.clone(),
            child,
            child_letter: entry.child.child_letter,
            standing,
            history_input,
            compromised,
            hot_seat: card.hot_seat(),
        });
    }
    for r in history.retire.iter().filter(|r| r.parent == l) {
        raise(&mut out.floor, r.index);
        raise(&mut out.history_floor, r.index);
        out.retired.push(Retired {
            child: *r,
            by: RetiredBy::Flag,
        });
    }
    for c in &out.cards {
        if c.compromised && c.standing != Standing::Disproved {
            out.retired.push(Retired {
                child: c.child,
                by: RetiredBy::Compromised(c.set_id.clone()),
            });
        }
    }
    Ok(out)
}

/// The search of spec §5c restricted to the floor: the first index above
/// `floor` (from 0 when `None`) through 15 whose child of `length` has a
/// letter that is not the parent's own and not in `taken`. Never an index
/// of 16 or higher. Refuses with the plain "no free letter" text when the
/// floor is empty, else with the floor's text.
pub fn search_above(
    parent: &Seed,
    length: ChildLength,
    taken: &BTreeSet<u8>,
    floor: Option<u32>,
) -> Result<(u32, Seed), Error> {
    let own = parent.letter();
    let start = floor.map_or(0, |f| f + 1);
    for index in start..crate::bip85::HOT_RESERVED {
        let child = parent.bip85_child(length, index)?;
        let l = child.letter();
        if l != own && !taken.contains(&l) {
            return Ok((index, child));
        }
    }
    let parent = letter_char(own);
    let words = length.words();
    Err(match floor {
        None => Error::HotChildNoFreeLetter(parent),
        Some(f) if f + 1 >= crate::bip85::HOT_RESERVED => {
            Error::HotChildExhaustedAll { parent, words }
        }
        Some(floor) => Error::HotChildExhaustedFloor {
            parent,
            words,
            floor,
        },
    })
}

/// The set id of the given card whose card digest `id` is a prefix of (what
/// `export` prints as `[card <digest>]`): a user who gave a digest where a
/// set id goes is told so (errata E55 nits; journey J6 F5).
fn digest_set(history: &HotHistory, id: &str) -> Option<String> {
    let id = id.to_ascii_lowercase();
    if id.len() < 4 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    history
        .cards
        .iter()
        .find(|c| c.digest.as_deref().is_some_and(|d| d.starts_with(&id)))
        .map(|c| c.set_id.clone())
}

/// The refusals of `--compromised`, `--hot-on` and `--accept-disproved-card`
/// values that name no given card (or a given card's digest), and of
/// `--accept-disproved-card` without `--first-hot-child` (errata E113),
/// which need no seed and no passphrase:
/// `create` makes them before derivation (errata E56 "Nits batch B";
/// journey J6 F6). Only on a run with `--hot-child`, whose other rules
/// come first without one. `hot_seat` is whether the new card has a hot seat
/// (`--hot`): the facts about a `--hot-on` card that the given cards alone
/// decide (compromised, no hot seat) are refused here too. A stdin passphrase may already
/// have been collected (journeys r8 R8-16, J6 M3).
pub fn check_flag_ids(history: &HotHistory, hot_seat: bool) -> Result<(), Error> {
    if history.first_hot_child.is_none() {
        if let Some(id) = history.accept_disproved.first() {
            return Err(Error::AcceptDisprovedNeedsFirstHotChild(id.clone()));
        }
    }
    let given = |id: &String| history.cards.iter().any(|c| c.set_id == *id);
    for (flag, ids) in [
        ("--compromised", &history.compromised),
        ("--hot-on", &history.hot_on),
        ("--accept-disproved-card", &history.accept_disproved),
    ] {
        let Some(id) = ids.iter().find(|id| !given(id)) else {
            continue;
        };
        if let Some(set) = digest_set(history, id) {
            return Err(Error::FlagGivenCardDigest {
                flag,
                id: id.clone(),
                set,
            });
        }
        return Err(match flag {
            "--hot-on" => Error::HotOnCardNotGiven(id.clone()),
            "--accept-disproved-card" => Error::AcceptDisprovedCardNotGiven(id.clone()),
            _ => Error::CompromisedCardNotGiven(id.clone()),
        });
    }
    // The rules of `hot_on_plan` that read the given cards alone, in its
    // order.
    for id in &history.hot_on {
        let Some(card) = history.cards.iter().find(|c| c.set_id == *id) else {
            continue;
        };
        if history.compromised.iter().any(|c| c == id) {
            return Err(Error::HotOnCompromised(id.clone()));
        }
        if card.child.is_none() || (hot_seat && card.hot_seat().is_none()) {
            return Err(Error::HotOnNoHotSeat(id.clone()));
        }
    }
    Ok(())
}

/// The flag rules that hold with or without a search (spec §5c):
/// `--retire-child` and `--compromised` need `--hot-child` (`hot_child`,
/// the parent's letter), `--accept-disproved-card` needs
/// `--first-hot-child` (errata E113), and every `--compromised` and
/// `--accept-disproved-card` card must be given. A
/// `--retire-child` of another parent changes nothing and is printed as
/// such; the prints are returned.
pub fn check_history_flags(
    hot_child: Option<u8>,
    history: &HotHistory,
) -> Result<Vec<String>, Error> {
    let Some(l) = hot_child else {
        if let Some(r) = history.retire.first() {
            return Err(Error::RetireChildNeedsHotChild(r.text()));
        }
        if let Some(id) = history.compromised.first() {
            return Err(Error::CompromisedNeedsHotChild(id.clone()));
        }
        if history.first_hot_child.is_none() {
            if let Some(id) = history.accept_disproved.first() {
                return Err(Error::AcceptDisprovedNeedsFirstHotChild(id.clone()));
            }
        }
        return Ok(Vec::new());
    };
    for id in &history.compromised {
        if !history.cards.iter().any(|c| c.set_id == *id) {
            if let Some(set) = digest_set(history, id) {
                return Err(Error::FlagGivenCardDigest {
                    flag: "--compromised",
                    id: id.clone(),
                    set,
                });
            }
            return Err(Error::CompromisedCardNotGiven(id.clone()));
        }
    }
    if history.first_hot_child.is_none() {
        if let Some(id) = history.accept_disproved.first() {
            return Err(Error::AcceptDisprovedNeedsFirstHotChild(id.clone()));
        }
    }
    for id in &history.accept_disproved {
        if !history.cards.iter().any(|c| c.set_id == *id) {
            if let Some(set) = digest_set(history, id) {
                return Err(Error::FlagGivenCardDigest {
                    flag: "--accept-disproved-card",
                    id: id.clone(),
                    set,
                });
            }
            return Err(Error::AcceptDisprovedCardNotGiven(id.clone()));
        }
    }
    Ok(history
        .retire
        .iter()
        .filter(|r| r.parent != l)
        .map(|r| {
            format!(
                "`--retire-child {}` names a child of seed {}, not of seed {}, the hot child's parent: it changes nothing in this search",
                r.text(),
                letter_char(r.parent),
                letter_char(l)
            )
        })
        .collect())
}

/// What takes a letter on the new card (spec §5c: a seat, or a lettered
/// bundle entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakenBy {
    /// Seat @j (stored).
    Seat(u8),
    /// A lettered bundle entry.
    Entry(BundleEntry),
    /// A card given to the run names it (a successor's new hot child, spec
    /// §5d *The hot seat on a successor*: "the child search counts every
    /// letter any card given to the run names as taken"): the first such
    /// card's digest.
    Card(crate::identity::CardDigest),
}

impl TakenBy {
    /// "seat @j's", "lettered entry \<entry\>'s" or "card \<d\>'s".
    pub fn text(&self) -> String {
        match self {
            TakenBy::Seat(j) => format!("seat @{j}'s"),
            TakenBy::Entry(e) => format!("lettered entry {}'s", crate::kits::entry_text(e)),
            TakenBy::Card(d) => format!("card {}'s", d.to_hex()),
        }
    }
}

/// A `--hot-child <L>:<len>` request on a new card.
#[derive(Debug, Clone)]
pub struct HotRequest<'a> {
    /// The parent (`hot::hot_child_parent`).
    pub parent: &'a Seed,
    /// The child length.
    pub length: ChildLength,
    /// The letters not free on the new card and what takes each (its other
    /// seats and its lettered bundle entries; the parent's own letter is
    /// never free and need not be listed).
    pub taken: Vec<(u8, TakenBy)>,
    /// Whether the child fills a hot seat (`--hot @j`); without it the
    /// child is a cheap hot wallet only.
    pub hot_seat: bool,
}

impl HotRequest<'_> {
    fn taken_letters(&self) -> BTreeSet<u8> {
        self.taken.iter().map(|(l, _)| *l).collect()
    }
}

/// The hot child `create` takes, with what it prints.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct HotChildPlan {
    /// The child.
    pub child: ChildRef,
    /// The child's letter.
    pub child_letter: u8,
    /// The child's seed (its words are secret); `None` for a child taken
    /// from its public record (§9 Q43).
    pub seed: Option<Seed>,
    /// Whether the search chose it (`false`: `--hot-on` fixed it).
    pub from_search: bool,
    /// The `--hot-on` cards (set ids), in the order given.
    pub hot_on: Vec<String>,
    /// The floors.
    pub floors: Floors,
    /// The on-screen prints: flag notes, disproofs, the floor skip and the
    /// `--hot-on` hints.
    pub prints: Vec<String>,
    /// Whether a `--bundle-card`/`--sibling` card's seat uses the child's
    /// letter (never a skip, spec §5c: M13a's warning).
    pub letter_on_other_card: bool,
    /// Whether `--first-hot-child` was the history input.
    pub first_hot_child: bool,
    /// The cards given with `--compromised` (any parent), in the order
    /// given.
    pub compromised: Vec<String>,
    /// The cards given with `--compromised` that have no child entry (spec
    /// §5c, spec PR 63 (10)(a)): their kit note is "set \<id\> is
    /// compromised" alone, since `--hot-on` refuses them anyway.
    pub compromised_no_entry: Vec<String>,
    /// The children tried and not used (a record run, spec §5c *Tried
    /// children*): the device line names them.
    pub tried: Vec<ChildRef>,
    /// Whether the child was taken from its public record (§9 Q43).
    pub from_record: bool,
}

/// The `--compromised` cards with no child entry (spec §5c, spec PR 63
/// (10)(a)): a card not among the given ones counts as one.
fn compromised_no_entry(history: &HotHistory) -> Vec<String> {
    history
        .compromised
        .iter()
        .filter(|id| {
            history
                .cards
                .iter()
                .find(|c| c.set_id == **id)
                .is_none_or(|c| c.child.is_none())
        })
        .cloned()
        .collect()
}

/// The floor skip print (spec §5c: three forms, by what sets the floor).
pub fn skip_print(parent: u8, floor: u32, f: &Floors) -> String {
    let head = format!(
        "indexes ≤ {floor} of seed {}'s children, both lengths, skipped",
        letter_char(parent)
    );
    let card = f
        .cards
        .iter()
        .find(|c| c.standing != Standing::Disproved && c.child.index == floor);
    if let Some(c) = card {
        return if c.compromised {
            format!(
                "{head}: at or below the hot child {} of compromised set {} (if the lost child filled only a cold seat there, this one may be live)",
                c.child.child_text(),
                c.set_id
            )
        } else {
            format!(
                "{head}: at or below set {}'s hot child {}",
                c.set_id,
                c.child.child_text()
            )
        };
    }
    match f
        .retired
        .iter()
        .find(|r| r.by == RetiredBy::Flag && r.child.index == floor)
    {
        Some(r) => format!(
            "{head}: at or below child {} named by `--retire-child`",
            r.child.child_text()
        ),
        None => head,
    }
}

/// The `--hot-on` hint (spec §5c): for each history-input card with a hot
/// seat whose child is the one at the history floor (no other history
/// input there names a different child), not compromised, with no retired
/// child at or above its index, on a new card with a hot seat.
fn hot_on_hints(f: &Floors, hot_seat: bool) -> Vec<String> {
    let Some(hf) = f.history_floor else {
        return Vec::new();
    };
    f.cards
        .iter()
        .filter(|c| {
            c.history_input
                && !c.compromised
                // On a new card with no hot seat, the same condition
                // without the hot seats (the sharing form, §9 Q43).
                && (!hot_seat || c.hot_seat.is_some())
                && c.child.index == hf
                && !f.retired.iter().any(|r| r.child.index >= c.child.index)
                // "the one at the history floor": no other history input
                // there names a different child (review M10b m-1).
                && !f.cards.iter().any(|o| {
                    o.history_input && o.child.index == hf && o.child != c.child
                })
        })
        .map(|c| {
            if hot_seat {
                format!(
                    "to keep set {}'s live hot device on this set, pass `--hot-on {}`",
                    c.set_id, c.set_id
                )
            } else {
                format!(
                    "to name set {}'s cheap hot wallet on this card in place of a new child, pass `--hot-on {}` (the sharing form)",
                    c.set_id, c.set_id
                )
            }
        })
        .collect()
}

/// The parent the plan runs for: seed L, or the hot child's public record
/// in its place (spec §5c, §9 Q43).
#[derive(Clone, Copy)]
enum Parent<'a> {
    Seed(&'a Seed),
    Record(&'a crate::hotrecord::HotRecord),
}

impl Parent<'_> {
    fn letter(&self) -> u8 {
        match self {
            Parent::Seed(s) => s.letter(),
            Parent::Record(r) => r.child.parent,
        }
    }
}

/// The rules every plan runs after the floors (spec §5c): the
/// `--first-hot-child` attestation (refused beside any other history input
/// for L), the `--hot-on` ids, and the mandatory history input. Returns
/// whether `--first-hot-child` was the history input.
fn history_rules(parent: Parent, f: &Floors, history: &HotHistory) -> Result<bool, Error> {
    let l = parent.letter();
    let first = match history.first_hot_child {
        Some(m) if m != l => {
            return Err(Error::FirstHotChildOtherParent {
                letter: letter_char(m),
                parent: letter_char(l),
            });
        }
        Some(_) => {
            let by = f
                .cards
                .iter()
                .find(|c| c.history_input)
                .map(|c| format!("set {}'s child entry names {}", c.set_id, c.child.text()))
                .or_else(|| {
                    f.retired
                        .iter()
                        .find(|r| r.by == RetiredBy::Flag)
                        .map(|r| format!("`--retire-child {}` names one", r.child.text()))
                });
            if let Some(by) = by {
                return Err(Error::FirstHotChildContradicted {
                    letter: letter_char(l),
                    by,
                });
            }
            true
        }
        None => false,
    };
    // `--hot-on` ids are resolved before the history check: a card not
    // given gets its own refusal (errata E53 R3-5, journey J6 N4).
    if let Some(id) = history
        .hot_on
        .iter()
        .find(|id| !history.cards.iter().any(|c| c.set_id == **id))
    {
        if let Some(set) = digest_set(history, id) {
            return Err(Error::FlagGivenCardDigest {
                flag: "--hot-on",
                id: id.clone(),
                set,
            });
        }
        return Err(Error::HotOnCardNotGiven(id.clone()));
    }
    // The sharing form's named card with no hot seat that the owner did
    // not answer as their own gets its own refusal in the `--hot-on` plan
    // (spec §5c *Sharing the cheap wallet*), not the missing-history one.
    let sharing_pending = history.hot_on.iter().any(|id| {
        history
            .cards
            .iter()
            .any(|c| c.set_id == *id && c.child.is_some() && c.hot_seat().is_none() && !c.owner_own)
    });
    if !first && !f.has_history_input() && !sharing_pending {
        // A given card the parent disproves: named, with the missing or
        // wrong passphrase, and no `--first-hot-child` offered, which would
        // mint a child of another seed than that card's (errata E53 R3-5,
        // journey J6 N1). A record disproves no card (§9 Q43).
        if let Parent::Seed(p) = parent {
            if let Some(c) = f.cards.iter().find(|c| c.standing == Standing::Disproved) {
                return Err(Error::HotChildHistoryDisproved {
                    letter: letter_char(l),
                    id: c.set_id.clone(),
                    entry: c.child.text(),
                    seed: p.position(),
                    passphrase: p.has_passphrase(),
                });
            }
        }
        return Err(Error::HotChildHistoryMissing(letter_char(l)));
    }
    Ok(first)
}

/// What `create` (and `upgrade`) runs for `--hot-child <L>:<len>` (spec
/// §5c): the flag rules ([`check_history_flags`]), the floors, the
/// `--first-hot-child` attestation (refused beside any other history input
/// for L), the mandatory history input, and the search above the floor
/// with its prints (the floor skip and the `--hot-on` hints).
pub fn plan_hot_child(req: &HotRequest, history: &HotHistory) -> Result<HotChildPlan, Error> {
    let l = req.parent.letter();
    let mut prints = check_history_flags(Some(l), history)?;
    let f = floors(req.parent, history)?;
    prints.extend(f.prints.iter().cloned());
    let first = history_rules(Parent::Seed(req.parent), &f, history)?;
    if !history.hot_on.is_empty() {
        let on = OnCtx {
            parent: Parent::Seed(req.parent),
            length: req.length,
            taken: &req.taken,
            hot_seat: req.hot_seat,
        };
        return hot_on_plan(&on, history, f, prints, first);
    }
    let (index, seed) = search_above(req.parent, req.length, &req.taken_letters(), f.floor)?;
    if let Some(floor) = f.floor {
        prints.push(skip_print(l, floor, &f));
    }
    // Spec §5c (journeys r6 J6 §4): each index the search passed over for
    // a taken letter.
    for i in f.floor.map_or(0, |x| x + 1)..index {
        let x = req.parent.bip85_child(req.length, i)?.letter();
        let by = if x == l {
            "the parent's own".to_owned()
        } else if let Some((_, t)) = req.taken.iter().find(|(y, _)| *y == x) {
            t.text()
        } else {
            continue;
        };
        prints.push(format!(
            "child {}/{i} of seed {} skipped: its letter {} is {by}",
            req.length.words(),
            letter_char(l),
            letter_char(x)
        ));
    }
    prints.extend(hot_on_hints(&f, req.hot_seat));
    let letter_on_other_card = history.other_card_letters.contains(&seed.letter());
    Ok(HotChildPlan {
        child: ChildRef {
            parent: l,
            length: req.length,
            index,
        },
        child_letter: seed.letter(),
        seed: Some(seed),
        from_search: true,
        hot_on: Vec::new(),
        floors: f,
        prints,
        letter_on_other_card,
        first_hot_child: first,
        compromised: history.compromised.clone(),
        compromised_no_entry: compromised_no_entry(history),
        tried: Vec::new(),
        from_record: false,
    })
}

/// A run from the hot child's public record (spec §5c *Minting from the
/// hot child's public record*, §9 Q43): the record, the letters not free on
/// the new card, and whether the child fills a hot seat.
#[derive(Debug, Clone)]
pub struct RecordRequest<'a> {
    /// The record.
    pub record: &'a crate::hotrecord::HotRecord,
    /// The letters not free on the new card and what takes each.
    pub taken: Vec<(u8, TakenBy)>,
    /// Whether the child fills a hot seat (`--hot @j`).
    pub hot_seat: bool,
}

/// Parent confirmation of `card`'s child entry for a record (spec §5c
/// *Online floor and history*): with no seed L nothing disproves a card
/// naming L; one whose entry is the record's child and whose hot seat
/// holds it, by fingerprint or key ([`crate::hotrecord::card_holds`]), is
/// confirmed; any other is unconfirmed. A card with no child entry, or one
/// naming another letter, is [`Standing::Disproved`] for this parent.
pub fn confirm_record(rec: &crate::hotrecord::HotRecord, card: &HistoryCard) -> Standing {
    let Some(entry) = card.child.filter(|e| e.parent == rec.child.parent) else {
        return Standing::Disproved;
    };
    if entry.child_ref() == rec.child
        && entry.child.child_letter == rec.child_letter
        && matches!(crate::hotrecord::card_holds(rec, card), Some((true, _)))
    {
        Standing::Confirmed
    } else {
        Standing::Unconfirmed
    }
}

/// The floors of a record's parent (spec §5c *Online floor and history*):
/// every given card naming L counts as not disproved, so the floor is at
/// least the one seed L would give; the history floor counts only the
/// cards confirmed by the record ([`confirm_record`]), the owner's own,
/// the compromised ones, and `--retire-child`.
pub fn floors_record(
    rec: &crate::hotrecord::HotRecord,
    history: &HotHistory,
) -> Result<Floors, Error> {
    floors_by(rec.child.parent, history, |card| {
        Ok(confirm_record(rec, card))
    })
}

/// What `create` (and `upgrade`) runs for `--hot-child <L>:<len>` with the
/// hot child's public record in seed L's place (spec §5c, §9 Q43): the
/// flag rules, the floors, the history rules and, with `--hot-on`, the
/// `--hot-on` rules; there is no search, the record's checks (h) and (i)
/// having run before ([`crate::hotrecord::check_letter`],
/// [`crate::hotrecord::check_floor`]).
pub fn plan_record(req: &RecordRequest, history: &HotHistory) -> Result<HotChildPlan, Error> {
    let rec = req.record;
    let l = rec.child.parent;
    let mut prints = check_history_flags(Some(l), history)?;
    let f = floors_record(rec, history)?;
    let first = history_rules(Parent::Record(rec), &f, history)?;
    if !history.hot_on.is_empty() {
        let on = OnCtx {
            parent: Parent::Record(rec),
            length: rec.child.length,
            taken: &req.taken,
            hot_seat: req.hot_seat,
        };
        let mut plan = hot_on_plan(&on, history, f, prints, first)?;
        plan.tried = rec.tried.clone();
        return Ok(plan);
    }
    if let Some(floor) = f.floor {
        prints.push(skip_print(l, floor, &f));
    }
    prints.extend(hot_on_hints(&f, req.hot_seat));
    let letter_on_other_card = history.other_card_letters.contains(&rec.child_letter);
    Ok(HotChildPlan {
        child: rec.child,
        child_letter: rec.child_letter,
        seed: None,
        // A record run without `--hot-on` issues a new child above the
        // floor: its kit notes carry the "newest hot child" line (r175 I-1).
        from_search: true,
        hot_on: Vec::new(),
        floors: f,
        prints,
        letter_on_other_card,
        first_hot_child: first,
        compromised: history.compromised.clone(),
        compromised_no_entry: compromised_no_entry(history),
        tried: rec.tried.clone(),
        from_record: true,
    })
}

/// What the `--hot-on` rules read of the run.
struct OnCtx<'a> {
    parent: Parent<'a>,
    length: ChildLength,
    taken: &'a [(u8, TakenBy)],
    hot_seat: bool,
}

/// `--hot-on` (spec §5c "One hot device on several sets"): no search; the
/// child every named card's hot entry names, refused with no override when
/// a card is not given, is compromised, has no hot seat or one that fails
/// the hot-seat test, names another parent letter or length, cannot be
/// confirmed or is disproved, when two cards name different children, when
/// the child's letter is not free on this card, and when the child is not
/// at the history floor (a newer history input, or a retired child at or
/// above its index). In the sharing form (no hot seat on the new card,
/// §9 Q43), a named card with no hot seat is admitted by its entry's
/// equality with the run's child and made history only by the owner's own
/// answer. From a record, a named card's hot seat confirms the child by
/// fingerprint or key.
fn hot_on_plan(
    on: &OnCtx,
    history: &HotHistory,
    f: Floors,
    mut prints: Vec<String>,
    first: bool,
) -> Result<HotChildPlan, Error> {
    let l = on.parent.letter();
    let lc = letter_char(l);
    let mut chosen: Option<(&str, ChildRef)> = None;
    for id in &history.hot_on {
        // A room successor keeping its predecessor's hot child (spec §5d; J1
        // plan Q8 = A): an unconfirmed child is refused with a remedy that
        // runs.
        let kept = history.successor_keeps.as_deref() == Some(id.as_str());
        let card = history
            .cards
            .iter()
            .find(|c| c.set_id == *id)
            .ok_or_else(|| Error::HotOnCardNotGiven(id.clone()))?;
        if history.compromised.iter().any(|c| c == id) {
            return Err(Error::HotOnCompromised(id.clone()));
        }
        let Some(entry) = card.child else {
            return Err(Error::HotOnNoHotSeat(id.clone()));
        };
        let c = entry.child_ref();
        match card.hot_seat() {
            Some(seat) => {
                if let Some(rule) = card.hot_seat_rule {
                    return Err(Error::HotOnSeatFailsTest {
                        id: id.clone(),
                        seat,
                        rule,
                    });
                }
            }
            // `--hot-on` with `--hot` needs a hot seat on the named card.
            None if on.hot_seat => return Err(Error::HotOnNoHotSeat(id.clone())),
            None => {}
        }
        if entry.parent != l || entry.child.length != on.length {
            return Err(Error::HotOnLetterLengthMismatch {
                id: id.clone(),
                entry: c.text(),
                letter: letter_char(l),
                words: on.length.words(),
            });
        }
        let not_record = || {
            Error::HotRecord(format!(
                "set {id}'s hot child is not this record's child: give that card's child's record"
            ))
        };
        if card.hot_seat().is_none() {
            // The sharing form's named card with no hot seat (r174 I-1):
            // admitted by its entry alone, the letter derived with seed L
            // or the record's.
            match on.parent {
                Parent::Seed(p) => {
                    let x = p.bip85_child(c.length, c.index)?;
                    if x.letter() != entry.child.child_letter {
                        return Err(Error::HotOnParentMismatch {
                            letter: lc,
                            id: id.clone(),
                        });
                    }
                }
                Parent::Record(r) => {
                    if c != r.child || entry.child.child_letter != r.child_letter {
                        return Err(not_record());
                    }
                }
            }
            // A seat of the parent's letter that the seed's key or
            // fingerprint matches confirms the card without the owner's
            // yes (spec §5c *Parent confirmation for (i)*, journeys r8 J6
            // §4).
            let confirmed = match on.parent {
                Parent::Seed(p) => confirm(p, card)? == Standing::Confirmed,
                Parent::Record(_) => false,
            };
            if !card.owner_own && !confirmed {
                return Err(Error::HotRecord(format!(
                    "set {id} is not counted as your own card: the sharing form names only a card that is seed {lc}'s history: answer yes only if it is, or drop `--hot-on {id}`"
                )));
            }
            let mut line = if confirmed {
                format!(
                    "set {id} has no hot seat: its child {} is taken as this one by its entry, confirmed as seed {lc}'s by a seat of letter {lc} on that card whose key or declared fingerprint is seed {lc}'s",
                    c.child_text()
                )
            } else {
                format!(
                    "set {id} has no hot seat: its child {} is taken as this one by its entry alone, unconfirmed (a child letter matches 1 time in 16 by chance)",
                    c.child_text()
                )
            };
            if matches!(on.parent, Parent::Record(_)) {
                line.push_str(&format!("; the closing sitting checks it with seed {lc}"));
            }
            prints.push(line);
        } else {
            match on.parent {
                Parent::Seed(p) => match confirm(p, card)? {
                    Standing::Confirmed => {}
                    Standing::Disproved => {
                        return Err(Error::HotOnParentMismatch {
                            letter: lc,
                            id: id.clone(),
                        });
                    }
                    Standing::Unconfirmed if kept => {
                        return Err(Error::HotOnKeptUnconfirmed(
                            crate::chain_text::kept_child_unconfirmed(
                                card.hot_seat().expect("the hot-seat branch"),
                                lc,
                                &c.text(),
                                id,
                            ),
                        ));
                    }
                    Standing::Unconfirmed if card.hot_seat_undecided() => {
                        return Err(Error::HotOnCannotConfirmUnbound(id.clone()));
                    }
                    Standing::Unconfirmed => return Err(Error::HotOnCannotConfirm(id.clone())),
                },
                Parent::Record(r) => {
                    if c != r.child || entry.child.child_letter != r.child_letter {
                        return Err(not_record());
                    }
                    match crate::hotrecord::card_holds(r, card) {
                        Some((true, _)) => {}
                        Some((false, _)) => return Err(not_record()),
                        None => {
                            return Err(Error::HotRecord(format!(
                                "cannot confirm the hot child of set {id}: pass its `--sibling-keys` and the child's `--hot-key` at its hot seat's path"
                            )));
                        }
                    }
                }
            }
        }
        match chosen {
            Some((a, ac)) if ac != c => {
                return Err(Error::HotOnConflicting {
                    a: a.to_owned(),
                    a_child: ac.text(),
                    b: id.clone(),
                    b_child: c.text(),
                });
            }
            Some(_) => {}
            None => chosen = Some((id, c)),
        }
    }
    let (id, c) = chosen.expect("--hot-on names a card");
    let (seed, letter) = match on.parent {
        Parent::Seed(p) => {
            let x = p.bip85_child(c.length, c.index)?;
            let letter = x.letter();
            (Some(x), letter)
        }
        Parent::Record(r) => (None, r.child_letter),
    };
    if let Some((_, by)) = on.taken.iter().find(|(x, _)| *x == letter) {
        return Err(Error::HotOnLetterNotFree {
            words: c.length.words(),
            index: c.index,
            letter: letter_char(letter),
            what: by.text(),
        });
    }
    // A room successor keeping its predecessor's hot child (spec §5d) runs
    // the `--hot-on` checks without the newer-or-shared-index clause and
    // the history-floor clause.
    let kept = history.successor_keeps.as_deref() == Some(id);
    // The newest other history input (the first given at the highest index).
    let mut newest: Option<&CardStanding> = None;
    for k in f
        .cards
        .iter()
        .filter(|k| !kept && k.history_input && k.child != c)
    {
        if k.child.index >= c.index && newest.is_none_or(|n| k.child.index > n.child.index) {
            newest = Some(k);
        }
    }
    if let Some(k) = newest {
        return Err(if k.child.index > c.index {
            Error::HotOnNewerChild {
                newer: k.set_id.clone(),
                newer_child: k.child.child_text(),
                id: id.to_owned(),
                child: c.child_text(),
                parent: letter_char(l),
            }
        } else {
            Error::HotOnSharesIndex {
                other: k.set_id.clone(),
                other_child: k.child.child_text(),
                index: c.index,
                id: id.to_owned(),
                child: c.child_text(),
                parent: letter_char(l),
            }
        });
    }
    if let Some(r) = f.retired.iter().find(|r| r.child.index >= c.index) {
        return Err(match &r.by {
            RetiredBy::Flag => Error::HotOnRetired {
                id: id.to_owned(),
                child: c.child_text(),
                retired: r.child.child_text(),
            },
            RetiredBy::Compromised(other) => Error::HotOnRetiredCompromised {
                id: id.to_owned(),
                child: c.child_text(),
                other: other.clone(),
                retired: r.child.child_text(),
            },
        });
    }
    debug_assert!(
        kept || f.history_floor == Some(c.index),
        "--hot-on at the history floor"
    );
    let letter_on_other_card = history.other_card_letters.contains(&letter);
    Ok(HotChildPlan {
        child: c,
        child_letter: letter,
        seed,
        from_search: false,
        hot_on: history.hot_on.clone(),
        floors: f,
        prints,
        letter_on_other_card,
        first_hot_child: first,
        compromised: history.compromised.clone(),
        compromised_no_entry: compromised_no_entry(history),
        // A record run's tried children are set by `plan_record`, its only
        // record-parent caller (spec PR 63 (10)(b)).
        tried: Vec::new(),
        from_record: matches!(on.parent, Parent::Record(_)),
    })
}

/// Whether a given card's seat `j` holds the seed `s`: by its master
/// fingerprint (the card's Fingerprints TLV; `--sibling-keys` gives xpubs,
/// not fingerprints; a declared `00000000` decides nothing, review M13b r6
/// I-2), else by its identified key (a `--sibling-keys` xpub identified
/// with the seat, else the card's Pubkeys TLV key, review M13b r7 I-1), at
/// its origin path, compared with `s` derived there; `None` when neither is
/// known (the candidate keys and the run's seeds are
/// [`cross_card_guard_given`]'s further routes).
fn seat_holds(card: &HistoryCard, j: usize, s: HotKeys) -> Result<Option<bool>, Error> {
    if let Some(fp) = real(card.fingerprints.get(j).copied().flatten()) {
        return Ok(Some(fp == s.master_fingerprint()));
    }
    if let (Some(x), Some(path)) = (card.xpubs.get(j).copied().flatten(), card.paths.get(j)) {
        // A record with no key at that path decides nothing (§9 Q43).
        let Some(sx) = s.key_at(path)? else {
            return Ok(None);
        };
        return Ok(Some(
            sx.public_key == x.public_key && sx.chain_code == x.chain_code,
        ));
    }
    Ok(None)
}

/// The forward order on the seats of `card` filled undistinguished (review
/// M13b r6 I-1): for each such group of seats, the hot child `x` deriving
/// none of their keys holds none of them; deriving one, it holds the seat
/// a fingerprint says it holds, or, with `--hot-on` naming the card
/// (`named`), its hot seat unless a fingerprint says it is not there, and
/// no other seat of the group. Otherwise it
/// fills a seat of the group that no fingerprint rules out, of its letter
/// where the seat letters leave one: refused on that seat, or those
/// seats, when the card's hot seat is not among them, and refused as
/// undecidable when it is. `holds` is updated for the seats decided.
fn filled_forward(
    card: &HistoryCard,
    x: HotKeys,
    c: &ChildRef,
    named: bool,
    card_hot: Option<usize>,
    holds: &mut [Option<bool>],
) -> Result<(), Error> {
    let mut done: Vec<usize> = Vec::new();
    for j in 0..holds.len() {
        let group = card.undecided_group(j);
        if group.is_empty() || done.contains(&j) {
            continue;
        }
        done.extend(&group);
        if key_unknown(card, j, x)? {
            continue;
        }
        if among_candidates(card, j, x)? != Some(true) {
            for &k in &group {
                holds[k].get_or_insert(false);
            }
            continue;
        }
        // `--hot-on` puts the child on the hot seat only where no
        // fingerprint says it is not there (review M13b r7 n-1).
        let decided = group
            .iter()
            .copied()
            .find(|&k| holds[k] == Some(true))
            .or(card_hot.filter(|h| named && group.contains(h) && holds[*h] != Some(false)));
        if let Some(k) = decided {
            // Only the seats nothing decided yet: a seat a fingerprint
            // decides keeps that answer.
            for &o in &group {
                holds[o].get_or_insert(o == k);
            }
            continue;
        }
        let mut may: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&k| holds[k] != Some(false))
            .filter(|&k| Some(k) != card_hot || card.seat_letters.get(k) == Some(&x.letter()))
            .collect();
        let lettered: Vec<usize> = may
            .iter()
            .copied()
            .filter(|&k| card.seat_letters.get(k) == Some(&x.letter()))
            .collect();
        if !lettered.is_empty() {
            may = lettered;
        }
        if may.is_empty() {
            may = group.clone();
        }
        let (words, index, parent) = (c.length.words(), c.index, letter_char(c.parent));
        return Err(match card_hot.filter(|h| may.contains(h)) {
            Some(h) => Error::HotChildSeatUndecided {
                words,
                index,
                parent,
                id: card.set_id.clone(),
                seats: seat_list(&group),
                hot: h as u8,
            },
            None => match may[..] {
                [k] => Error::HotChildOnSiblingSeat {
                    words,
                    index,
                    parent,
                    id: card.set_id.clone(),
                    seat: k as u8,
                },
                _ => Error::HotChildOnSiblingSeats {
                    words,
                    index,
                    parent,
                    id: card.set_id.clone(),
                    seats: seat_list(&may),
                },
            },
        });
    }
    Ok(())
}

/// The reverse order on a card whose hot seat was filled undistinguished
/// with the seats `group` (review M13b r6 I-1): whether this card's seed
/// `seed` is that card's hot child. Another letter than the child's, or
/// none of the group's keys, or the key of another seat of the group by
/// its fingerprint, is "no"; with `--hot-on` naming the card, its hot seat
/// is `this` (the run's hot child), and the seeds are compared. Otherwise
/// refused as undecidable.
fn filled_reverse(
    card: &HistoryCard,
    group: &[usize],
    entry: ChildEntry,
    seed: &Seed,
    this: Option<HotKeys>,
) -> Result<Option<bool>, Error> {
    let Some(hot) = card.hot_seat().map(usize::from) else {
        return Ok(None);
    };
    if seed.letter() != entry.child.child_letter
        || among_candidates(card, hot, HotKeys::Seed(seed))? != Some(true)
        || group.iter().any(|&k| {
            k != hot
                && real(card.fingerprints.get(k).copied().flatten())
                    == Some(seed.master_fingerprint())
        })
    {
        return Ok(Some(false));
    }
    if let Some(x) = this {
        return Ok(Some(x.same_seed(seed)));
    }
    let c = entry.child_ref();
    Err(Error::SeedSiblingHotSeatUndecided {
        letter: letter_char(seed.letter()),
        id: card.set_id.clone(),
        seats: seat_list(group),
        words: c.length.words(),
        index: c.index,
    })
}

/// The forward order on a given md1 card (spec §5c, "a hot seed that is
/// the seed of a seat of any card given with `--sibling` or
/// `--bundle-card`"; review M13b r8 I-1): every seat is cold, so the hot
/// child `x` deriving a seat's key ([`seat_holds`]: its fingerprint, else
/// its identified key) is refused on that seat, and deriving one of the
/// keys that filled a path's undistinguished seats is refused on those
/// seats that no fingerprint rules out, as one group; there is no
/// `--hot-on` route and no letter-only print (an md1 has no hot seat and
/// no letters).
fn md1_forward(card: &HistoryCard, x: HotKeys, c: &ChildRef) -> Result<(), Error> {
    let n = card.paths.len();
    let mut holds = Vec::with_capacity(n);
    for j in 0..n {
        holds.push(seat_holds(card, j, x)?);
    }
    let (words, index, parent) = (c.length.words(), c.index, letter_char(c.parent));
    if let Some(j) = holds.iter().position(|h| *h == Some(true)) {
        return Err(Error::HotChildOnMd1Seat {
            words,
            index,
            parent,
            id: card.set_id.clone(),
            seat: j as u8,
        });
    }
    let mut done: Vec<usize> = Vec::new();
    for j in 0..n {
        let group = card.undecided_group(j);
        if group.is_empty() || done.contains(&j) {
            continue;
        }
        done.extend(&group);
        if key_unknown(card, j, x)? || among_candidates(card, j, x)? != Some(true) {
            continue;
        }
        let may: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&k| holds[k] != Some(false))
            .collect();
        let may = if may.is_empty() { group } else { may };
        return Err(match may[..] {
            [k] => Error::HotChildOnMd1Seat {
                words,
                index,
                parent,
                id: card.set_id.clone(),
                seat: k as u8,
            },
            _ => Error::HotChildOnMd1Seats {
                words,
                index,
                parent,
                id: card.set_id.clone(),
                seats: seat_list(&may),
            },
        });
    }
    Ok(())
}

/// The hot/cold guardrail across the cards given with `--sibling` or
/// `--bundle-card` (spec §5c, r29 M-2, r30 M-3), both ways, with no
/// override (`--hot-cold-seed` covers neither):
///
/// - the hot child (`hot`: its seed and child) fills a seat of a given
///   card, by fingerprint or identified key (a `--sibling-keys` xpub, or
///   the card's Pubkeys TLV key, review M13b r7 I-1): refused for a cold
///   seat, and for that card's hot seat unless `--hot-on` names the card
///   ("name it with `--hot-on <id′>` too"); where `--sibling-keys` filled
///   a path's undistinguished seats and the child derives one of their
///   keys, refused on those seats, or as undecidable when the card's hot
///   seat is among them, unless `--hot-on` names the card (review M13b r6
///   I-1); when neither a fingerprint nor an identified key decides and
///   only the letter matches, a print (a declared `00000000` decides
///   nothing, r6 I-2);
/// - the hot child fills a seat of a given md1 card
///   ([`HotHistory::md1_cards`], review M13b r8 I-1): every md1 seat is
///   cold, so refused on the seat its fingerprint or identified key
///   decides, or on the undistinguished seats whose keys it derives, with
///   no `--hot-on` route and no letter-only print;
/// - a cold seed of this card (`seats`, stored; `hot_seat` aside) is the
///   hot child a given card's child entry names: refused. Decided by that
///   child's fingerprint (the card's hot seat's, from its Fingerprints
///   TLV) against the seat's, else by deriving this card's seed for the
///   seat (`seeds`, by stored seat; `None` for a plate) at the card's
///   hot-seat path and comparing with that seat's identified key (its
///   `--sibling-keys` xpub, else its Pubkeys TLV key, r7 I-1),
///   or, when the hot seat was filled among its path's undistinguished
///   seats, with those seats' keys (refused as undecidable when the seed,
///   of the child's letter, derives one of them; review M13b r6 I-1).
///   When none decides and only the letter matches, a print naming the
///   device when the card's device is known.
pub fn cross_card_guard(
    seats: &[crate::hot::SeatKey],
    seeds: &[Option<&Seed>],
    hot_seat: Option<u8>,
    hot: Option<(&Seed, &ChildRef)>,
    history: &HotHistory,
) -> Result<Vec<String>, Error> {
    cross_card_guard_given(
        seats,
        seeds,
        &[],
        hot_seat,
        hot.map(|(x, c)| (HotKeys::Seed(x), c)),
        history,
    )
}

/// [`cross_card_guard`] with the forward order's third route (spec §5c:
/// "or, with `--seeds`, as the same seed"; FOLLOWUPS
/// `mr-m13a-forward-seeds-route`): `given` are the run's `--seeds` (no
/// derived child). When neither a fingerprint nor a `--sibling-keys` xpub
/// decides a given card's seat whose letter is the hot child's, a given
/// seed of that letter decides it: the hot child itself is refused as on a
/// decided seat, and another seed decides "no", which silences the
/// letter-only print (errata E47). With no given seed of that letter the
/// letter-only print stands.
pub fn cross_card_guard_given(
    seats: &[crate::hot::SeatKey],
    seeds: &[Option<&Seed>],
    given: &[&Seed],
    hot_seat: Option<u8>,
    hot: Option<(HotKeys, &ChildRef)>,
    history: &HotHistory,
) -> Result<Vec<String>, Error> {
    let mut lines = Vec::new();
    if let Some((x, c)) = hot {
        for card in &history.cards {
            let named = history.hot_on.iter().any(|id| *id == card.set_id);
            let card_hot = card.hot_seat().map(usize::from);
            let n = card.seat_letters.len();
            let mut holds = Vec::with_capacity(n);
            for j in 0..n {
                holds.push(seat_holds(card, j, x)?);
            }
            filled_forward(card, x, c, named, card_hot, &mut holds)?;
            for j in 0..n {
                let mut holds = holds[j];
                if holds.is_none() && card.seat_letters[j] == x.letter() {
                    let same: Vec<bool> = given
                        .iter()
                        .filter(|g| g.child_of().is_none() && g.letter() == x.letter())
                        .map(|g| x.same_seed(g))
                        .collect();
                    if same.contains(&true) {
                        holds = Some(true);
                    } else if !same.is_empty() {
                        holds = Some(false);
                    }
                }
                match holds {
                    Some(true) if card_hot == Some(j) => {
                        if !named {
                            return Err(Error::HotOnSameChildNameToo(card.set_id.clone()));
                        }
                    }
                    Some(true) => {
                        return Err(Error::HotChildOnSiblingSeat {
                            words: c.length.words(),
                            index: c.index,
                            parent: letter_char(c.parent),
                            id: card.set_id.clone(),
                            seat: j as u8,
                        });
                    }
                    Some(false) => {}
                    None if card.seat_letters[j] == x.letter()
                        && !(named && card_hot == Some(j)) =>
                    {
                        lines.push(format!(
                            "the hot child's letter {} fills set {}'s seat @{j}: if that seat's seed is this child's words, stop, since the hot device's loss would compromise set {} (§7a)",
                            letter_char(x.letter()),
                            card.set_id,
                            card.set_id
                        ));
                    }
                    None => {}
                }
            }
        }
    }
    if let Some((x, c)) = hot {
        for card in &history.md1_cards {
            md1_forward(card, x, c)?;
        }
    }
    for card in &history.cards {
        let Some(entry) = card.child else {
            continue;
        };
        let named = history.hot_on.iter().any(|id| *id == card.set_id);
        let card_hot = card.hot_seat().map(usize::from);
        let child_fp = card_hot.and_then(|s| real(card.fingerprints.get(s).copied().flatten()));
        // The child's xpub at the card's hot-seat path: the seat's identified
        // key (`--sibling-keys`, else the Pubkeys TLV, review M13b r7 I-1).
        let child_xpub =
            card_hot.and_then(|s| card.xpubs.get(s).copied().flatten().zip(card.paths.get(s)));
        // The seats filled undistinguished with the hot seat (review M13b
        // r6 I-1).
        let group = card_hot.map_or_else(Vec::new, |s| card.undecided_group(s));
        let c = entry.child_ref();
        for (i, seat) in seats.iter().enumerate() {
            if Some(i as u8) == hot_seat {
                continue;
            }
            let letter = seat.letter.unwrap_or(entry.child.child_letter);
            // Decided by fingerprint first, then by deriving this seat's
            // seed at the card's hot-seat path; `None` when neither can.
            // A seeded seat with no recorded fingerprint takes its seed's;
            // a recorded `00000000` is none (review M13b r6 I-2).
            let seat_fp = real(seat.fingerprint).or_else(|| {
                seeds
                    .get(i)
                    .copied()
                    .flatten()
                    .map(Seed::master_fingerprint)
            });
            let is_child = match (seat_fp, child_fp) {
                (Some(a), Some(b)) => Some(a == b),
                _ => match (seeds.get(i).copied().flatten(), child_xpub) {
                    (Some(seed), Some((x, path))) => {
                        let sx = seed.xpub_at(path, crate::Network::Testnet)?;
                        Some(sx.public_key == x.public_key && sx.chain_code == x.chain_code)
                    }
                    (Some(seed), None) if !group.is_empty() => {
                        let this = if named { hot.map(|(x, _)| x) } else { None };
                        filled_reverse(card, &group, entry, seed, this)?
                    }
                    _ => None,
                },
            };
            match is_child {
                Some(true) => {
                    return Err(Error::SeedIsSiblingHotChild {
                        letter: letter_char(letter),
                        id: card.set_id.clone(),
                        words: c.length.words(),
                        index: c.index,
                    });
                }
                Some(false) => {}
                None if seat.letter == Some(entry.child.child_letter) => {
                    let device = card
                        .device
                        .as_ref()
                        .map_or_else(|| "its hot device".to_owned(), |d| format!("device {d}"));
                    lines.push(format!(
                        "seed {} has the letter of set {}'s hot child {}: if these are that child's words, stop, since {device}'s loss would compromise this set",
                        letter_char(letter),
                        card.set_id,
                        c.child_text()
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(lines)
}

/// The creator's device line (spec §5c "One device, one child"): "device
/// \<name\>: child \<len\>/\<i\> of seed \<L\>; sets \<id\>, …", the new set first,
/// then the `--hot-on` sets that share the device.
pub fn device_line(device: &str, child: &ChildRef, sets: &[&str]) -> String {
    device_line_tried(device, child, sets, &[])
}

/// [`device_line`] with the children tried and not used (spec §5c *Tried
/// children*): "…; tried, not used: \<L\>/\<len′\>/\<j\>, …", so that §7a
/// step (3) retires them with the device.
pub fn device_line_tried(
    device: &str,
    child: &ChildRef,
    sets: &[&str],
    tried: &[ChildRef],
) -> String {
    let mut line = format!(
        "device {device}: child {} of seed {}; sets {}",
        child.child_text(),
        letter_char(child.parent),
        sets.join(", ")
    );
    if !tried.is_empty() {
        let t: Vec<String> = tried.iter().map(ChildRef::text).collect();
        line.push_str(&format!("; tried, not used: {}", t.join(", ")));
    }
    line
}

/// The on-screen merge print beside the device line (spec §5c, r29 N-4).
pub fn device_merge_print(device: &str) -> String {
    format!(
        "device {device}: if an earlier line names this device, copy its children and sets into this one"
    )
}

/// The label of a compromised card and its kit-note line (spec §7a "Hot
/// device lost or stolen", r30 N-4, N-7): the owner writes it on the card,
/// every copy, and the kit notes; `mr` keeps no state.
pub fn compromised_label(device: &str, child: &ChildRef, date: &str, set_id: &str) -> String {
    format!(
        "COMPROMISED: device {device} with hot child {} of seed {} lost {date}; take no address from it; pass `--compromised` to every `mr member` and `mr address` on it, and `--compromised {set_id}` to every `mr create` or `mr upgrade` with `--hot-child` given it (as `--sibling`); never pass `--hot-on {set_id}` for a compromised card",
        child.child_text(),
        letter_char(child.parent)
    )
}

impl HotChildPlan {
    /// The "shares child" line of a `--hot-on` create (spec §5c, r30 M-1),
    /// one per `--hot-on` card; printed on screen and into the kit notes.
    fn shares_lines(&self, set_id: &str) -> Vec<String> {
        self.hot_on
            .iter()
            .map(|other| {
                format!(
                    "set {set_id} shares child {} with set {other}; it is not a history record: for later creates keep using the card, or the `--retire-child`, of the highest-index 'newest hot child' line in your kit notes",
                    self.child.child_text()
                )
            })
            .collect()
    }

    /// The creator's kit-note lines of this hot child (spec §5c), for the
    /// new set `set_id` and the device name `create` asks for: the device
    /// line (the `--hot-on` sets included); with `--first-hot-child`, the
    /// first-child line; for a child the search chose, the "newest hot
    /// child" line, and for a `--hot-on` child the "shares child" lines
    /// instead; and "never pass `--hot-on`" for each card given with
    /// `--compromised`. They go into [`crate::kits::KitCard::history_notes`].
    pub fn creator_notes(&self, set_id: &str, device: &str) -> Vec<String> {
        let l = letter_char(self.child.parent);
        let c = self.child.child_text();
        let mut sets = vec![set_id];
        sets.extend(self.hot_on.iter().map(String::as_str));
        // With `--hot-on` the child is already on a device: the note in
        // place of a device line (spec §5c *One device, one child*, spec PR
        // 63 (10)(b)).
        let mut out = vec![if self.hot_on.is_empty() {
            device_line_tried(device, &self.child, &sets, &self.tried)
        } else {
            self.hot_on_note(set_id)
        }];
        if self.first_hot_child {
            out.push(format!(
                "seed {l}'s first hot child, {c}, went to set {set_id}: from now on give set {set_id}, or your newest card with a child of seed {l}, to every `create` with `--hot-child {l}`; never pass `--first-hot-child {l}` again, except to re-mint set {set_id} from its re-mint note"
            ));
        }
        if self.from_search {
            out.push(format!(
                "newest hot child of seed {l} known to this create: {c}, set {set_id}: give set {set_id} to every later `create` with `--hot-child {l}`, or, if that card is lost, `--retire-child {}`; seed {l}'s newest hot child is the one with the highest index among these lines, not the line written last",
                self.child.text()
            ));
        } else {
            out.extend(self.shares_lines(set_id));
        }
        for id in &self.compromised {
            out.push(if self.compromised_no_entry.contains(id) {
                format!("set {id} is compromised")
            } else {
                format!("set {id} is compromised: never pass `--hot-on {id}`")
            });
        }
        out
    }

    /// A `--hot-on` run's note, on screen and in the creator's kit notes,
    /// in place of the load line and the device line (spec §5c *One device,
    /// one child*, spec PR 63 (10)(b)): "child \<len\>/\<i\> of seed \<L\> is
    /// already on a device: load nothing; add set \<id\> to each device line
    /// in your kit notes that lists child \<len\>/\<i\> of seed \<L\>[, and
    /// add `; tried, not used: \<L\>/\<len′\>/\<j\>, …` to it]" (the bracket's
    /// wording, JF8 B advice review N-1; the spec's is "and \<L\>/\<len′\>/\<j\>,
    /// … as its tried, not used children").
    pub fn hot_on_note(&self, set_id: &str) -> String {
        let c = self.child.child_text();
        let l = letter_char(self.child.parent);
        let tried = if self.tried.is_empty() {
            String::new()
        } else {
            let t: Vec<String> = self.tried.iter().map(ChildRef::text).collect();
            // The device line's own tail ([`device_line_tried`]), quoted
            // (JF8 B advice review N-1: "and A/12/0 as its tried, not used
            // children" also read as a second filter no line matches).
            format!(", and add `; tried, not used: {}` to it", t.join(", "))
        };
        format!(
            "child {c} of seed {l} is already on a device: load nothing; add set {set_id} to each device line in your kit notes that lists child {c} of seed {l}{tried}"
        )
    }

    /// What `create` prints on screen beside those notes: the device merge
    /// print (none under `--hot-on`) and, for a `--hot-on` child, the
    /// "shares child" lines.
    pub fn screen_prints(&self, set_id: &str, device: &str) -> Vec<String> {
        // A `--hot-on` run writes no device line, so it has none to merge
        // (spec §5c, review r243 M-2).
        let mut out = Vec::new();
        if self.hot_on.is_empty() {
            out.push(device_merge_print(device));
        }
        if !self.from_search {
            out.extend(self.shares_lines(set_id));
        }
        out
    }
}
