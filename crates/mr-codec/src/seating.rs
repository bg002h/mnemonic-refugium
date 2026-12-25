//! Seating: which seed, child or key fills each seat (spec §5c
//! "Precedence, per seat", "Two seeds with the same letter", "Nothing on the
//! card checks a seed", "Checking the letters at `create`"; §4; plan M10a).
//!
//! [`seat`] runs the precedence (a0), (a), (d), (b) or (c), (e) for one card
//! and one verb, and keeps each seat's **full** xpub and master fingerprint
//! (the seed's, or the plate's origin fingerprint) for
//! [`crate::render::Seat`] (FOLLOWUPS `mr-bip388-seated-xpubs`).
//! [`create_letters`] is `create`'s and `upgrade`'s letter check.

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;

use crate::Error;
use crate::Network;
use crate::header::{AccountSeed, BundleEntry, ChildLength, letter_char};
use crate::plates::{self, KeyInput, OriginGroup, SeatVerb, Slot};
use crate::seeds::{Seed, SeedLanguage, SeedSet};

/// The bundle list's child entry that names the hot seat's child (spec §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotEntry {
    /// The parent's letter.
    pub parent: u8,
    /// The child's length.
    pub length: ChildLength,
    /// The child's index.
    pub index: u32,
    /// The child's letter.
    pub child_letter: u8,
}

/// What a chain run adds to a card's seating (spec §5d).
#[derive(Debug, Clone, Default)]
pub struct SeatChain {
    /// An addendum's unused parent seats: the card seats no shape of it
    /// uses (spec §5d *Its unused parent seats*); empty on any other card.
    pub unused: BTreeSet<u8>,
    /// The stubs of every other card given to the run, retired ones
    /// included (spec §5d *The stub check across a chain*).
    pub other_stubs: Vec<crate::plates::CardStubSet>,
    /// AT10's condition: the card is an addendum and its parent (the base
    /// card whose set id is its `parent_set_id`) is not among the cards
    /// given.
    pub parent_missing: bool,
}

/// What seating reads from a card.
#[derive(Debug, Clone)]
pub struct SeatingCard {
    /// The md1 payload (P⁺ under the path convention): its paths and TLVs.
    pub descriptor: Descriptor,
    /// Each seat's letter.
    pub letters: Vec<u8>,
    /// The child entry whose child letter is a seat's, if any.
    pub hot: Option<HotEntry>,
    /// The letters the bundle list's account entries name other than the
    /// hot seat's entry: a letter entry's seed, and a cheap-wallet-only
    /// child entry's parent and child. A given seed of such a letter that
    /// no seat uses fills no seat by design (a Lightning seed), and is not
    /// refused as a seed that derives no seat's key (errata E50).
    pub named: BTreeSet<u8>,
    /// The network.
    pub network: Network,
    /// The card's set id, under which each seat check is hashed (spec §7
    /// `member`, journeys r7 R7-2); all zero where no mr1 card is read (an
    /// md1 sibling, the M10a seating corpus).
    pub set_id: [u8; 8],
    /// Whether the run was given `--network` (`true` from [`SeatingCard::of`]):
    /// when it was not, a mixed-network note names the rerun as a second
    /// remedy ([`plates::names_both_remedies`]; review JF6 minors r1 N-1).
    pub network_given: bool,
    /// The form of the rerun the run's notes and refusals name (`Bare` from
    /// [`SeatingCard::of`]): a verb that takes a tip names it (spec §7
    /// `--network` *The tip in a rerun*, mr-batch-3 item (7)).
    pub rerun: plates::Rerun,
    /// The card's seats, card seat 0 … m − 1 (plan D3, O5).
    pub seats: crate::card::CardSeats,
    /// Shapes k ≥ 1 of the card, for the per-shape stubs and sorted groups
    /// (plan D3, FI-5); empty on a one-shape card and on an md1.
    pub more_shapes: Vec<SeatingShape>,
    /// Shape 0's card seats, `None` for 0 … n₀ − 1 (an addendum's: its
    /// written mapping, spec §3 *Shapes*).
    pub shape0_seats: Option<Vec<u8>>,
    /// The chain run's additions ([`SeatChain`]).
    pub chain: SeatChain,
}

/// One shape k ≥ 1 of a card as seating reads it (plan D3, FI-5).
#[derive(Debug, Clone)]
pub struct SeatingShape {
    /// The shape's payload (P⁺_k: its own `@j` at their card seats' paths).
    pub descriptor: Descriptor,
    /// The card seat of each of the shape's own `@j`.
    pub seats: Vec<u8>,
}

impl SeatingCard {
    /// The seating view of a decoded card.
    pub fn of(card: &crate::card::Card, network: Network) -> SeatingCard {
        let letters = card.seat_letters.clone();
        let hot = card.header.bundle.iter().flatten().find_map(|e| match e {
            BundleEntry::Account {
                seed:
                    AccountSeed::Letter {
                        letter,
                        child: Some(c),
                    },
                ..
            } if letters.contains(&c.child_letter) => Some(HotEntry {
                parent: *letter,
                length: c.length,
                index: u32::from(c.index),
                child_letter: c.child_letter,
            }),
            _ => None,
        });
        let mut named = BTreeSet::new();
        for e in card.header.bundle.iter().flatten() {
            if let BundleEntry::Account {
                seed: AccountSeed::Letter { letter, child },
                ..
            } = e
            {
                match child {
                    None => {
                        named.insert(*letter);
                    }
                    Some(c) if !letters.contains(&c.child_letter) => {
                        named.insert(*letter);
                        named.insert(c.child_letter);
                    }
                    Some(_) => {}
                }
            }
        }
        let addendum = matches!(
            card.header.link,
            Some(crate::header::CardLink::Addendum { .. })
        );
        let used: BTreeSet<u8> = (0..card.shape_count())
            .filter_map(|k| card.shape(k).ok())
            .flat_map(|s| s.seats())
            .collect();
        let unused: BTreeSet<u8> = if addendum {
            (0..card.seat_letters.len() as u8)
                .filter(|s| !used.contains(s))
                .collect()
        } else {
            BTreeSet::new()
        };
        SeatingCard {
            descriptor: card.descriptor().clone(),
            letters,
            hot,
            named,
            network,
            set_id: *card.set_id().as_bytes(),
            network_given: true,
            rerun: plates::Rerun::Bare,
            seats: card.card_seats().clone(),
            more_shapes: (1..card.shape_count())
                .filter_map(|k| card.shape(k).ok())
                .map(|s| SeatingShape {
                    descriptor: s.descriptor().clone(),
                    seats: s.seats(),
                })
                .collect(),
            shape0_seats: card.header.shape0_mapping.clone(),
            chain: SeatChain {
                unused,
                other_stubs: Vec::new(),
                parent_missing: addendum,
            },
        }
    }

    /// The stubs of the card, every shape's ([`plates::CardStubSet`]).
    pub fn stubs(&self) -> Result<plates::CardStubSet, Error> {
        let shape0: Vec<u8> = self
            .shape0_seats
            .clone()
            .unwrap_or_else(|| (0..self.descriptor.n).collect());
        let mut shapes = vec![(&self.descriptor, shape0)];
        shapes.extend(
            self.more_shapes
                .iter()
                .map(|s| (&s.descriptor, s.seats.clone())),
        );
        plates::CardStubSet::of_shapes(&shapes)
    }

    /// The card's sorted groups over every shape, as card seats
    /// ([`plates::sorted_groups`] of each shape): a group of a shape counts
    /// when none of its seats is used in another shape outside an equal
    /// group (spec §4, "placeholders occur nowhere else").
    pub fn sorted_groups(&self) -> Result<Vec<BTreeSet<u8>>, Error> {
        let identity: Vec<u8> = self
            .shape0_seats
            .clone()
            .unwrap_or_else(|| (0..self.descriptor.n).collect());
        let mut shapes: Vec<(&Descriptor, &[u8])> = vec![(&self.descriptor, &identity)];
        shapes.extend(
            self.more_shapes
                .iter()
                .map(|s| (&s.descriptor, &s.seats[..])),
        );
        if shapes.len() == 1 {
            return plates::sorted_groups(&self.descriptor);
        }
        let mut per_shape: Vec<Vec<BTreeSet<u8>>> = Vec::new();
        for (d, seats) in &shapes {
            per_shape.push(
                plates::sorted_groups(d)?
                    .into_iter()
                    .map(|g| {
                        g.into_iter()
                            .filter_map(|j| seats.get(usize::from(j)).copied())
                            .collect()
                    })
                    .collect(),
            );
        }
        let mut out: Vec<BTreeSet<u8>> = Vec::new();
        for (k, groups) in per_shape.iter().enumerate() {
            for g in groups {
                let elsewhere = shapes.iter().enumerate().any(|(o, (_, seats))| {
                    o != k
                        && seats.iter().any(|s| g.contains(s))
                        && !per_shape[o].iter().any(|x| x == g)
                });
                if !elsewhere && !out.contains(g) {
                    out.push(g.clone());
                }
            }
        }
        Ok(out)
    }

    /// Each card seat's resolved origin path ([`SeatingCard::seats`]: every
    /// card seat of every shape, plan D3).
    pub fn paths(&self) -> Result<Vec<DerivationPath>, Error> {
        Ok(self
            .seats
            .paths
            .iter()
            .map(crate::hot::derivation_path)
            .collect())
    }

    /// Card seat `i`'s declared master fingerprint (Fingerprints TLV).
    pub fn fingerprint(&self, i: u8) -> Option<Fingerprint> {
        self.seats
            .fingerprints
            .get(usize::from(i))
            .copied()
            .flatten()
    }

    /// Whether the card carries a Fingerprints TLV.
    pub fn has_fingerprints(&self) -> bool {
        self.seats.fingerprints.iter().any(Option::is_some)
    }

    /// Card seat `i`'s Pubkeys TLV entry as an xpub at the seat's origin
    /// (depth and child number from the path, parent fingerprint 0: the card
    /// does not carry them), on this card's network.
    pub fn keyed_xpub(&self, i: u8) -> Option<Xpub> {
        let x = self.seats.xpubs.get(usize::from(i)).copied().flatten()?;
        Some(Xpub {
            network: bitcoin::NetworkKind::from(self.network.to_bitcoin()),
            ..x
        })
    }

    fn keyed(&self) -> Vec<u8> {
        (0..self.seats.xpubs.len())
            .filter(|&i| self.seats.xpubs[i].is_some())
            .map(|i| i as u8)
            .collect()
    }
}

/// `export --child <n>=<parent>/<len>/<i>`: a given seed declared to be the
/// entry's child (spec §5c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildDecl {
    /// The given seed's position.
    pub seed: usize,
}

/// What a verb gives seating.
#[derive(Debug, Clone, Copy)]
pub struct SeatingInputs<'a> {
    /// The seeds (`--seeds`), read and merged.
    pub seeds: Option<&'a SeedSet>,
    /// The keys (`--keys`), plates and records.
    pub keys: &'a [KeyInput],
    /// The verb.
    pub verb: SeatVerb,
    /// The verb whose rule decides whether a record is a key
    /// ([`plates::keys_for_card`]), when not `verb`: a chain run's
    /// other-card seating is `Export` but takes records as the run's
    /// verb does (spec §5d *`--seat-check` in a chain run*).
    pub record_verb: Option<SeatVerb>,
    /// `export --child`.
    pub child: Option<ChildDecl>,
    /// `--accept-stub-mismatch`.
    pub accept_stub_mismatch: bool,
    /// A funded witness (`--funded-address <addr> --index I`) was given and
    /// checked.
    pub witness: bool,
    /// `--accept-unconfirmed-seeds`.
    pub accept_unconfirmed: bool,
    /// The card's `--seat-check` values (`member`, `address`,
    /// `member --for-spend`): a value that matches in both halves confirms
    /// the seeds' seats before the unconfirmed-seed refusal or warning
    /// (journeys r8 R8-5).
    pub seat_checks: Option<&'a crate::seatcheck::CardChecks>,
    /// The `@i=` bindings (seat to key position), for `verify`: a bound
    /// record that is no keyed seat's at its path is left to the binding's
    /// own refusal, an unbound one is refused here.
    pub bindings: Option<&'a BTreeMap<u8, usize>>,
}

impl<'a> SeatingInputs<'a> {
    /// Inputs for `verb` with nothing given.
    pub fn new(verb: SeatVerb) -> SeatingInputs<'a> {
        SeatingInputs {
            seeds: None,
            keys: &[],
            verb,
            record_verb: None,
            child: None,
            accept_stub_mismatch: false,
            witness: false,
            accept_unconfirmed: false,
            seat_checks: None,
            bindings: None,
        }
    }
}

/// What filled a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filler {
    /// (a0): the card's Pubkeys TLV (a matching plate or seed, if given,
    /// supplies the full xpub).
    PubkeysTlv,
    /// (a): a plate or record, by its position among the keys.
    Key(usize),
    /// (b), (c) or (e): a given seed, by its position.
    Seed(usize),
    /// (d): the child of a given seed, by the parent's position.
    Child {
        /// The parent's position (or the declared child's, with `--child`).
        parent: usize,
        /// The child's length.
        length: ChildLength,
        /// Its index.
        index: u32,
    },
}

impl Filler {
    /// A stable text for vectors and reports: "the card's xpub", "key 2",
    /// "seed 1", "child 24/0 of seed 1".
    pub fn text(&self) -> String {
        match self {
            Filler::PubkeysTlv => "the card's xpub".into(),
            Filler::Key(k) => format!("key {k}"),
            Filler::Seed(n) => format!("seed {n}"),
            Filler::Child {
                parent,
                length,
                index,
            } => format!("child {}/{index} of seed {parent}", length.words()),
        }
    }
}

/// The seat other than `seat` (of `n`) whose Pubkeys TLV xpub is `xpub`:
/// a key bound to the wrong keyed seat is exactly that seat's.
fn other_keyed_seat(card: &SeatingCard, seat: usize, xpub: &Xpub, n: usize) -> Option<u8> {
    (0..n as u8)
        .find(|&j| usize::from(j) != seat && card.keyed_xpub(j).is_some_and(|x| same_key(&x, xpub)))
}

/// What confirms a seat (spec §5c "Nothing on the card checks a seed").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confirmation {
    /// The card's Fingerprints TLV.
    FingerprintsTlv,
    /// The card's Pubkeys TLV, for a keyed seat.
    PubkeysTlv,
    /// An mk1 plate for the seat, by position.
    Plate(usize),
    /// A device record for the seat, by position.
    Record(usize),
    /// A funded witness.
    Witness,
    /// A `--seat-check` value that matches in both halves, by its position
    /// among the run's values (from 1): it covers every seat's key, so it
    /// confirms each seat a given seed or that seed's hot child fills that
    /// nothing else confirms (spec §5c, §7 `--seat-check`, journeys r8
    /// R8-5).
    SeatCheck(usize),
}

/// A filled seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatFill {
    /// What filled it.
    pub filler: Filler,
    /// The full xpub (the Pubkeys TLV's, depth and child number from the
    /// path and parent fingerprint 0, only when nothing given matched it).
    pub xpub: Xpub,
    /// The master fingerprint: the seed's, or the plate's origin
    /// fingerprint; never typed.
    pub master_fingerprint: Option<Fingerprint>,
    /// What confirms it.
    pub confirmations: Vec<Confirmation>,
    /// Its label ("seat 3: child 24/0 of seed A").
    pub label: String,
    /// Whether a given seed, child, plate or record supplied the seat's key:
    /// false for a keyed seat filled from the card's Pubkeys TLV alone, a
    /// **card-only** seat (spec §7 `member`), which a policy carries as a
    /// foreign key and which counts for no signer.
    pub supplied: bool,
    /// [`SeatFill::master_fingerprint`] is a given seed's (or hot child's),
    /// which disproved the fingerprint declared for the seat in a recovery
    /// verb: the descriptors carry it and the seat stays fingerprint-disputed
    /// (errata E53 batch N1, review m2).
    pub seed_fp: bool,
}

impl SeatFill {
    /// The plate or record that gave the seat, by its position among the
    /// keys (`plate k` in spec §7 `member`'s texts): the one that filled it,
    /// or, for a seat (a0) filled from the card's Pubkeys TLV, the first
    /// that confirms it; `None` when a seed or a seed's child gave it.
    pub fn plate(&self) -> Option<usize> {
        match self.filler {
            Filler::Key(k) => Some(k),
            Filler::Seed(_) | Filler::Child { .. } => None,
            Filler::PubkeysTlv => self.confirmations.iter().find_map(|c| match c {
                Confirmation::Plate(k) | Confirmation::Record(k) => Some(*k),
                _ => None,
            }),
        }
    }

    /// Whether anything confirms it.
    pub fn confirmed(&self) -> bool {
        !self.confirmations.is_empty()
    }
}

/// One candidate for a seat the precedence left undecided (`export`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Its label ("child 24/0 of seed 1", "seed 4 (1a2b3c4d)").
    pub label: String,
    /// The key it gives the seat.
    pub xpub: Xpub,
    /// Its master fingerprint.
    pub master_fingerprint: Fingerprint,
    /// What it fills the seat with: a seed, or a seed's child.
    pub filler: Filler,
}

/// A seat a given seed filled or agreed with (spec §5c "Nothing on the card
/// checks a seed"; errata E50): `verify` prints one line each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedSeat {
    /// The seed's position (the parent's, for a child).
    pub seed: usize,
    /// The stored seat.
    pub seat: u8,
    /// What filled the seat when the seed did not ("plate 2", "record 1",
    /// "the card's xpub"): the seed agreed with it.
    pub agrees_with: Option<String>,
    /// The seed's BIP-85 child that gave the seat's key ("24/0"), if any.
    pub child: Option<String>,
}

impl SeedSeat {
    /// "seed 1 → seat @1 (agrees with plate 2)", "seed 1 → seat @0 (its
    /// child 24/0)", "seed 2 → seat @1".
    pub fn line(&self) -> String {
        let head = format!("seed {} → seat @{}", self.seed, self.seat);
        match (&self.child, &self.agrees_with) {
            (None, None) => head,
            (None, Some(w)) => format!("{head} (agrees with {w})"),
            (Some(c), None) => format!("{head} (its child {c})"),
            (Some(c), Some(w)) => format!("{head} (its child {c} agrees with {w})"),
        }
    }
}

/// One factor of `export`'s seating count (spec §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Factor {
    /// What it counts ("seat 3's candidates", "letter C", "plates at …").
    pub what: String,
    /// Its number of seatings.
    pub count: u128,
}

/// A given seed `export --try-seatings` also offers inside an undecided
/// plate group (spec §5c "A given seed in an undecided plate group",
/// *default*, E46): it fills its seats of the group, a plate of the group
/// whose key equals the one it derives there is dropped, and the group's
/// other seats take every seating of the plates left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSeed {
    /// The group's origin path.
    pub path: DerivationPath,
    /// The group's seats the seed could fill (of its letter; with a
    /// Fingerprints TLV, of its fingerprint).
    pub seats: Vec<u8>,
    /// Its label ("seed 1 (1a2b3c4d)").
    pub label: String,
    /// The seed's position among the given seeds.
    pub position: usize,
    /// The key it derives at the group's path.
    pub xpub: Xpub,
    /// Its master fingerprint.
    pub master_fingerprint: Fingerprint,
    /// Whether the card's Fingerprints TLV confirms it at those seats.
    pub confirmed: bool,
}

impl GroupSeed {
    /// What this seed adds to group `g`: its seats there and the group
    /// left to the plates (the plates whose key is the seed's dropped), or
    /// `None` when it adds no seating. It adds none when it fills none of
    /// the group's seats, or when as many of the group's plates carry its
    /// key as it fills seats: every such seating is then a plate seating
    /// already, and seatings that give the same scripts count once (§7).
    /// `keys` are the run's keys by position.
    pub fn rest(&self, g: &OriginGroup, keys: &[KeyInput]) -> Option<(Vec<u8>, OriginGroup)> {
        if self.path != g.path {
            return None;
        }
        let seats: Vec<u8> = self
            .seats
            .iter()
            .copied()
            .filter(|x| g.seats.contains(x))
            .collect();
        if seats.is_empty() {
            return None;
        }
        let (equal, left): (Vec<usize>, Vec<usize>) = g.keys.iter().partition(|&&k| {
            keys.get(k.wrapping_sub(1))
                .is_some_and(|key| same_key(&key.xpub, &self.xpub))
        });
        if equal.len() >= seats.len() {
            return None;
        }
        Some((
            seats.clone(),
            OriginGroup {
                path: g.path.clone(),
                seats: g
                    .seats
                    .iter()
                    .copied()
                    .filter(|x| !seats.contains(x))
                    .collect(),
                keys: left,
            },
        ))
    }
}

/// The factor of undecided plate group `g`: its plate seatings plus, for
/// each given seed offered there, the seatings of the plates it leaves
/// (spec §5c, §7's product, *default*, E46).
fn group_count(
    g: &OriginGroup,
    seeds: &[GroupSeed],
    keys: &[KeyInput],
    sorted: &[BTreeSet<u8>],
) -> u128 {
    seeds
        .iter()
        .filter_map(|s| s.rest(g, keys))
        .fold(g.count_sorted(sorted), |a, (_, rest)| {
            a.saturating_add(rest.count_sorted(sorted))
        })
}

/// One seating `export` emits ([`Seating::enumerate`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enumerated {
    /// Each seat's fill (`None`: missing in this seating).
    pub seats: Vec<Option<SeatFill>>,
    /// What this seating chose, `@i=<filler>`, in seat order.
    pub picks: Vec<String>,
    /// Its notes ("leaves out plate 4, plate 5").
    pub notes: Vec<String>,
    /// An addendum's unused parent seats ([`SeatChain::unused`]): never
    /// missing.
    pub unused: BTreeSet<u8>,
}

impl Enumerated {
    /// The seats nothing fills in this seating (an addendum's unused
    /// parent seats excepted).
    pub fn missing(&self) -> Vec<u8> {
        (0..self.seats.len() as u8)
            .filter(|i| self.seats[usize::from(*i)].is_none() && !self.unused.contains(i))
            .collect()
    }

    /// The template with every `@N` keyed from this seating (spec §5c);
    /// refuses a seat left empty.
    pub fn filled_descriptor(&self, d: &Descriptor, letters: &[u8]) -> Result<Descriptor, Error> {
        let all: Vec<u8> = (0..self.seats.len() as u8).collect();
        self.filled_shape_descriptor(d, letters, &all)
    }

    /// [`Enumerated::filled_descriptor`] for one shape of a card, its own
    /// `@j` at card seat `seats[j]` ([`Seating::filled_shape_descriptor`]).
    pub fn filled_shape_descriptor(
        &self,
        d: &Descriptor,
        letters: &[u8],
        seats: &[u8],
    ) -> Result<Descriptor, Error> {
        let s = Seating {
            seats: self.seats.clone(),
            candidates: BTreeMap::new(),
            set_aside: Vec::new(),
            extra_seeds: BTreeSet::new(),
            warnings: Vec::new(),
            undecided: Vec::new(),
            factors: Vec::new(),
            letters: letters.to_vec(),
            fingerprint_disputed: BTreeSet::new(),
            group_seeds: Vec::new(),
            seed_seats: Vec::new(),
            candidate_notes: Vec::new(),
            earlier_notes: Vec::new(),
            earlier_note_seats: Vec::new(),
            round_notes: Vec::new(),
            records_are_keys: false,
            hot: None,
            hot_parent_note: None,
            untied: BTreeSet::new(),
            deferred_unconfirmed: None,
            tied: BTreeSet::new(),
            fingerprint_unmatched: BTreeSet::new(),
            set_id: [0; 8],
            unused: self.unused.clone(),
        };
        s.filled_shape_descriptor(d, seats)
    }
}

/// Every injective choice between `k` slots and `n` items: with n ≥ k, each
/// slot takes a distinct item; with n < k, each item takes a distinct slot
/// and the other slots stay empty (`None`). Returned per slot.
fn injections(k: usize, n: usize) -> Vec<Vec<Option<usize>>> {
    fn go(
        slot: usize,
        k: usize,
        n: usize,
        used: &mut Vec<bool>,
        cur: &mut Vec<Option<usize>>,
        empties: usize,
        out: &mut Vec<Vec<Option<usize>>>,
    ) {
        if slot == k {
            out.push(cur.clone());
            return;
        }
        for x in 0..n {
            if !used[x] {
                used[x] = true;
                cur.push(Some(x));
                go(slot + 1, k, n, used, cur, empties, out);
                cur.pop();
                used[x] = false;
            }
        }
        // A slot may stay empty only when there are fewer items than slots,
        // and at most k − n slots do.
        if n < k && empties < k - n {
            cur.push(None);
            go(slot + 1, k, n, used, cur, empties + 1, out);
            cur.pop();
        }
    }
    let mut out = Vec::new();
    go(0, k, n, &mut vec![false; n], &mut Vec::new(), 0, &mut out);
    out
}

/// One group's choice in [`Seating::enumerate`]: each seat it sets, with
/// its fill and pick text (`u8::MAX` carries a note).
type Pick = Vec<(u8, Option<SeatFill>, String)>;

/// Every seating of undecided plate group `g` (seatings that differ only
/// inside one sorted group listed once), each after `fixed`; the group's
/// keys `all` that a seating leaves unused are named in its note. `keys`
/// are the run's keys by position.
fn plate_picks(
    g: &OriginGroup,
    all: &[usize],
    fixed: &[(u8, Option<SeatFill>, String)],
    card: &SeatingCard,
    keys: &[KeyInput],
    sorted: &[BTreeSet<u8>],
) -> Vec<Pick> {
    let bins = plates::seat_bins(&g.seats, sorted);
    let mut options: Vec<Pick> = Vec::new();
    let mut canon: BTreeSet<Vec<Option<usize>>> = BTreeSet::new();
    for assign in injections(g.seats.len(), g.keys.len()) {
        // Order inside a bin does not count.
        let mut key_of: BTreeMap<u8, Option<usize>> = BTreeMap::new();
        for (si, &s) in g.seats.iter().enumerate() {
            key_of.insert(s, assign[si].map(|x| g.keys[x]));
        }
        let mut c = Vec::new();
        for b in &bins {
            let mut v: Vec<Option<usize>> = b.iter().map(|s| key_of[s]).collect();
            v.sort();
            c.extend(v);
        }
        if !canon.insert(c) {
            continue;
        }
        let used: BTreeSet<usize> = key_of.values().flatten().copied().collect();
        let mut pick: Pick = fixed.to_vec();
        for (&s, k) in &key_of {
            match k {
                Some(pos) => {
                    let key = &keys[pos - 1];
                    pick.push((
                        s,
                        Some(SeatFill {
                            filler: Filler::Key(*pos),
                            xpub: key.xpub,
                            master_fingerprint: card.fingerprint(s).or(key.fingerprint),
                            confirmations: vec![Confirmation::Plate(*pos)],
                            label: format!("seat {s}: {}", key.label()),
                            supplied: true,
                            seed_fp: false,
                        }),
                        format!("@{s}={}", key.label()),
                    ));
                }
                None => pick.push((s, None, format!("@{s}=missing"))),
            }
        }
        let out: Vec<String> = all
            .iter()
            .filter(|k| !used.contains(k))
            .map(|&k| keys[k - 1].label())
            .collect();
        if !out.is_empty() {
            pick.push((u8::MAX, None, format!("leaves out {}", out.join(", "))));
        }
        options.push(pick);
    }
    options
}

/// The outcome of seating one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seating {
    /// Each stored seat's fill.
    pub seats: Vec<Option<SeatFill>>,
    /// The seats left to candidates (`export`), with them.
    pub candidates: BTreeMap<u8, Vec<Candidate>>,
    /// The printed set-aside lines (plates and seeds).
    pub set_aside: Vec<String>,
    /// The extra seeds, by position.
    pub extra_seeds: BTreeSet<usize>,
    /// Loud warnings and labels, in order.
    pub warnings: Vec<String>,
    /// The plate groups left undecided (recovery verbs).
    pub undecided: Vec<OriginGroup>,
    /// The factors of the seating count.
    pub factors: Vec<Factor>,
    /// Each seat's letter (the card's seat map).
    pub letters: Vec<u8>,
    /// The seats a plate fills by origin path whose fingerprint differs from
    /// the card's (recovery verbs; spec §4: a loud warning, never a block).
    /// Their policy is display-only ([`Seating::bip388_policy`]).
    pub fingerprint_disputed: BTreeSet<u8>,
    /// The given seeds `export` also offers inside an undecided plate group
    /// under `--try-seatings` (spec §5c, *default*, E46), counted in that
    /// group's factor.
    pub group_seeds: Vec<GroupSeed>,
    /// Each seat a given seed filled or agreed with, by seed, then seat
    /// (errata E50).
    pub seed_seats: Vec<SeedSeat>,
    /// One line per seat `export` leaves to given seeds whose fingerprint
    /// is not the card's (candidates, spec §5c L6358-6361): printed on
    /// stdout and in the heir file, where the `warning:` on stderr does not
    /// reach (errata E52, M2 review r1 Minor 1).
    pub candidate_notes: Vec<String>,
    /// For each seat nothing fills in a verb that does not refuse at
    /// seating (`member --for-spend`, `export`): the keys of another round
    /// of that seat, `Seater::earlier_notes`, which the later refusal
    /// ([`Seating::filled_descriptor`]) and `export`'s warning name (errata
    /// E54 R4-5; journey J7 M-1).
    pub earlier_notes: Vec<String>,
    /// The seat each of [`Seating::earlier_notes`] names, in step with it.
    pub earlier_note_seats: Vec<u8>,
    /// The notes on keys of another round at the missing seats, from which
    /// the later missing-seat refusal ([`Seating::filled_descriptor`])
    /// computes its lead for its own missing seats ([`round_lead_text`];
    /// review JF6 s55 r1 C M-3, D M-1).
    pub round_notes: Vec<RoundNote>,
    /// Whether the verb takes a record as a key, for the lead's \<kind\>.
    pub records_are_keys: bool,
    /// The hot seat and its child as the card names it ("child 24/0 of seed
    /// A"): a hot seat left empty is told to be filled by the child's
    /// words, the parent seed or the hot seat's own mk1 plate, which a kit
    /// that lists neither the parent nor `hot` holds, not by a cold seat's
    /// text (errata E54 R4-13; journey J3 M3; spec PR 69 (17)).
    pub hot: Option<(u8, String)>,
    /// A given parent whose child is not the hot seat's (its fingerprint is
    /// not the card's): the seat and the note naming the seed, the child's
    /// fingerprint and the card's, which the missing-seat refusal leads with
    /// (journeys r8 R8-10, J8 N3: the parent seed was given and the refusal
    /// said "no seed and no plate given").
    pub hot_parent_note: Option<(u8, String)>,
    /// The **untied** seats (spec §5c, journeys r6 R6-1): a plate or, in
    /// `verify`, a record fills the seat, no given seed derives its key and
    /// no witness confirms it, and the card does not key the seat, whatever
    /// fingerprint it declares there and whatever stub the plate carries
    /// (journeys r7 R7-1, errata E57). Reported "filled by", never
    /// "confirmed"; a matching `--seat-check` moves the seat to
    /// [`Seating::tied`].
    pub untied: BTreeSet<u8>,
    /// The seats a plate without an origin fingerprint fills where the card
    /// declares one (recovery verbs, seated by origin path only): with
    /// [`Seating::fingerprint_disputed`], reported "filled by …,
    /// sc:… (fingerprint-disputed: …)" when untied (journeys r7 R7-3).
    pub fingerprint_unmatched: BTreeSet<u8>,
    /// The seats a matching `--seat-check` tied for the run
    /// ([`Seating::apply_seat_checks`]).
    pub tied: BTreeSet<u8>,
    /// The card's set id ([`SeatingCard::set_id`]), for the seat checks.
    pub set_id: [u8; 8],
    /// `member` and `address`: the seats ("@1, @2") a given seed fills that
    /// nothing confirms, refused later with the untied seats' lines in one
    /// refusal, the untied lines first (spec §5c, journeys r7 J1 N-4, errata
    /// E57 "Nits", journeys r8 R8-5). Set only where the run also has an
    /// untied seat and `--accept-unconfirmed-seeds` was not given; with no
    /// untied seat the seating refuses [`Error::SeatsUnconfirmed`] itself.
    pub deferred_unconfirmed: Option<String>,
    /// An addendum's unused parent seats ([`SeatChain::unused`]): never
    /// missing, untied or unconfirmed (spec §5d *Its unused parent seats
    /// need no key*).
    pub unused: BTreeSet<u8>,
}

/// Whether some seat of the card `d` has no Pubkeys TLV entry: a plate or
/// record alone filling such a seat is untied ([`Seating::untied`]; spec
/// §5c, journeys r6 R6-1), whatever fingerprint the card declares there (a
/// fingerprint confirms a seed, never a plate's xpub: journeys r7 R7-1,
/// errata E57).
pub fn untied_possible(d: &Descriptor) -> Result<bool, Error> {
    Ok(!untied_possible_seats(d)?.is_empty())
}

/// The seats of the card `d` with no Pubkeys TLV entry
/// ([`untied_possible`]): the seats whose `--seat-check` values the kit
/// notes give (spec §5c; errata E57: every unkeyed seat, fingerprinted or
/// not).
pub fn untied_possible_seats(d: &Descriptor) -> Result<BTreeSet<u8>, Error> {
    let n = crate::card::resolved_paths(d)?.len();
    let keyed = |i: u8| {
        d.tlv
            .pubkeys
            .as_ref()
            .is_some_and(|v| v.iter().any(|(k, _)| *k == i))
    };
    Ok((0..n).map(|i| i as u8).filter(|&i| !keyed(i)).collect())
}

/// A seating refusal with the warnings seating had printed before it, which
/// a verb prints first (errata E50: "seed n … its passphrase is wrong" must
/// not be dropped by the refusal it explains).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatingFailure {
    /// The refusal.
    pub error: Error,
    /// The warnings before it, in order.
    pub warnings: Vec<String>,
    /// The plates and seeds set aside before it, in order (the verb prints
    /// them with the refusal: errata E53 batch N1, M-b).
    pub set_aside: Vec<String>,
    /// The xpub of each seat filled before the refusal (`None`: not yet), so
    /// a verb can list which plate or record filled which seat (re-check r1
    /// M-1: `verify` printed no "plate k → seat @j" line before a refusal).
    pub seats: Vec<Option<Xpub>>,
}

impl Seating {
    /// Explicit `@i=` bindings in `export` and `member --for-spend` (spec §4,
    /// §7: bindings "that may differ from" the rule), over this seating:
    /// each bound key fills its seat, which must be at the key's origin
    /// path; a plate whose fingerprint differs from the card's is seated
    /// with the card's and makes the seat fingerprint-disputed. A seat the
    /// card's Pubkeys TLV keys keeps the card's key: a bound key that agrees
    /// confirms it, and one that does not is set aside (review M11 I-1).
    /// Returns the warnings. `keys` are the run's keys by position (from 1);
    /// `bindings` maps a stored seat to a key's position.
    pub fn apply_bindings(
        &mut self,
        card: &SeatingCard,
        bindings: &BTreeMap<u8, usize>,
        keys: &[KeyInput],
    ) -> Result<Vec<String>, Error> {
        let paths = card.paths()?;
        let mut warnings = Vec::new();
        let mut used = BTreeSet::new();
        // The seats a binding put another key at than the rule's fill
        // ([`Seating::retie`]).
        let mut rebound: BTreeSet<u8> = BTreeSet::new();
        let filler_text = |f: Filler| match f {
            Filler::Key(k) => keys
                .get(k - 1)
                .map_or_else(|| format!("key {k}"), KeyInput::label),
            other => other.text(),
        };
        for (&seat, &pos) in bindings {
            let key = keys.get(pos - 1).ok_or_else(|| Error::BindingRefused {
                seat,
                reason: format!("there is no key {pos}"),
            })?;
            let Some(path) = paths.get(usize::from(seat)) else {
                return Err(Error::BindingRefused {
                    seat,
                    reason: format!("this card has {} seats", paths.len()),
                });
            };
            if !used.insert(pos) {
                return Err(Error::BindingRefused {
                    seat,
                    reason: format!("{} is already bound to another seat", key.label()),
                });
            }
            if &key.path != path {
                // Every binding at another seat's path is named, with the
                // seat it belongs to (errata E53 batch N1, M-g).
                let mut reasons = Vec::new();
                for (&s2, &p2) in bindings {
                    let (Some(k2), Some(path2)) = (keys.get(p2 - 1), paths.get(usize::from(s2)))
                    else {
                        continue;
                    };
                    if &k2.path != path2 {
                        reasons.push((s2, plates::path_reason(k2, s2, path2, &paths)));
                    }
                }
                return Err(plates::binding_path_error(&reasons, seat));
            }
            let i = usize::from(seat);
            // Spec §7 `member`: a seat the card's Pubkeys TLV keys is filled
            // from it in every mode; a binding only confirms it, or its key
            // is set aside, never seated.
            if let Some(tlv) = card.keyed_xpub(seat) {
                if same_key(&key.xpub, &tlv) {
                    if let Some(f) = self.seats[i].as_mut() {
                        let c = if key.is_plate() {
                            Confirmation::Plate(pos)
                        } else {
                            Confirmation::Record(pos)
                        };
                        if !f.confirmations.contains(&c) {
                            f.confirmations.push(c);
                        }
                    }
                } else {
                    let line = match other_keyed_seat(
                        card,
                        usize::from(seat),
                        &key.xpub,
                        paths.len(),
                    ) {
                        Some(right) => format!(
                            "seat {seat}: the card carries its xpub, and {} is not it: {} is exactly seat @{right}'s key (the card's xpub there): bind it `@{right}=`: set aside, not seated",
                            key.label(),
                            key.label()
                        ),
                        None => format!(
                            "seat {seat}: the card carries its xpub and {} derives another: set aside, not seated",
                            key.label()
                        ),
                    };
                    if !self.set_aside.contains(&line) {
                        self.set_aside.push(line);
                    }
                }
                continue;
            }
            let card_fp = card.fingerprint(seat);
            if let (Some(pf), Some(cf)) = (key.fingerprint, card_fp) {
                if pf != cf {
                    warnings.push(format!(
                        "seat {seat}: {} carries fingerprint {pf}, but the card declares {cf}: the card's fingerprint is used",
                        key.label()
                    ));
                    warnings.push(format!(
                        "seat {seat} is fingerprint-disputed: the policy is offered for display only"
                    ));
                    self.fingerprint_disputed.insert(seat);
                }
            }
            if key.fingerprint.is_none()
                && card_fp.is_some_and(|f| f != Fingerprint::from([0u8; 4]))
            {
                self.fingerprint_unmatched.insert(seat);
            } else {
                self.fingerprint_unmatched.remove(&seat);
            }
            match &self.seats[i] {
                Some(f) if !same_key(&f.xpub, &key.xpub) => {
                    warnings.push(format!(
                        "seat {seat}: `@{seat}=` binds {}, where the rule seated {}",
                        key.label(),
                        filler_text(f.filler)
                    ));
                    rebound.insert(seat);
                }
                Some(_) => {}
                None => {
                    rebound.insert(seat);
                }
            }
            self.seats[i] = Some(SeatFill {
                filler: Filler::Key(pos),
                xpub: key.xpub,
                master_fingerprint: card_fp.or(key.fingerprint),
                confirmations: vec![if key.is_plate() {
                    Confirmation::Plate(pos)
                } else {
                    Confirmation::Record(pos)
                }],
                label: format!("seat {seat}: {}", key.label()),
                supplied: true,
                seed_fp: false,
            });
            // A bound seat of a stray group ends the group's whole fills:
            // a stray no longer fills every seat of its letter.
            if let Some(list) = self.candidates.get(&seat) {
                let labels: Vec<&String> = list.iter().map(|c| &c.label).collect();
                let group: Vec<u8> = self
                    .candidates
                    .iter()
                    .filter(|(_, l)| l.iter().map(|c| &c.label).eq(labels.iter().copied()))
                    .map(|(&s, _)| s)
                    .collect();
                let what = stray_what(&group);
                if self.factors.iter().any(|f| f.what == what) {
                    for s in &group {
                        self.candidates.remove(s);
                    }
                    self.factors.retain(|f| f.what != what);
                }
            }
            self.candidates.remove(&seat);
            for g in &mut self.undecided {
                g.seats.retain(|x| *x != seat);
                g.keys.retain(|k| *k != pos);
            }
            self.factors
                .retain(|f| f.what != format!("seat {seat}'s candidates"));
        }
        self.undecided.retain(|g| !g.seats.is_empty());
        // The plate groups' factors follow their groups.
        self.factors.retain(|f| !f.what.starts_with("plates at "));
        let groups = card.sorted_groups()?;
        for g in &self.undecided {
            self.factors.push(Factor {
                what: format!("plates at {}", plates::show_path(&g.path)),
                count: group_count(g, &self.group_seeds, keys, &groups),
            });
        }
        // A bound seat is untied as a seated one is: "filled by", never
        // "confirmed" (spec §5c; review JF6 s50 r1 I-1).
        self.retie(card, &rebound);
        Ok(warnings)
    }

    /// The number of seatings with (`plates`) or without the undecided plate
    /// groups, which only `--try-seatings` enumerates; a group's factor
    /// counts its plate seatings and each given seed offered there
    /// ([`GroupSeed`]).
    pub fn count_with(&self, plates: bool) -> u128 {
        self.factors
            .iter()
            .filter(|f| plates || !f.what.starts_with("plates at "))
            .fold(1u128, |a, f| a.saturating_mul(f.count))
    }

    /// Every seating `export` emits (spec §7, §5c): the product of each
    /// candidate group's choices and, with `plates` (`--try-seatings`), of
    /// each undecided plate group's (seatings that differ only inside one
    /// sorted group listed once). A candidate group is the seats that share
    /// one candidate list: with a Fingerprints TLV, seats with equal
    /// fingerprints take one seed and seats with different ones different
    /// seeds (a class left empty when fewer seeds than classes), without it
    /// every seat of the letter takes the one seed; the seats of a stray
    /// seed's group take the rule's fill, or one stray seed's whole fill; an
    /// undecided plate group takes each seating of its plates, then each
    /// given seed offered there ([`GroupSeed`]) with each seating of the
    /// plates it leaves. Call
    /// [`Seating::check_try_seatings`] (or check [`Seating::count_with`])
    /// first: this enumerates. `keys` are the run's keys by position.
    pub fn enumerate(
        &self,
        card: &SeatingCard,
        keys: &[KeyInput],
        plates: bool,
    ) -> Result<Vec<Enumerated>, Error> {
        let mut groups: Vec<Vec<Pick>> = Vec::new();
        // Candidate groups.
        let mut seen: BTreeSet<u8> = BTreeSet::new();
        for (&seat, cands) in &self.candidates {
            if !seen.insert(seat) {
                continue;
            }
            let labels: Vec<&String> = cands.iter().map(|c| &c.label).collect();
            let mut seats = vec![seat];
            let filled = |s: u8| self.seats[usize::from(s)].is_some();
            for (&o, oc) in &self.candidates {
                if o != seat
                    && !seen.contains(&o)
                    && oc.iter().map(|c| &c.label).collect::<Vec<_>>() == labels
                {
                    seats.push(o);
                    seen.insert(o);
                }
            }
            let fill = |s: u8, ci: usize| -> (u8, Option<SeatFill>, String) {
                let c = &self.candidates[&s][ci];
                (
                    s,
                    Some(SeatFill {
                        filler: c.filler,
                        xpub: c.xpub,
                        master_fingerprint: Some(c.master_fingerprint),
                        confirmations: Vec::new(),
                        label: format!("seat {s}: {}", c.label),
                        supplied: true,
                        seed_fp: false,
                    }),
                    format!("@{s}={}", c.label),
                )
            };
            let mut options: Vec<Pick> = Vec::new();
            if seats.iter().any(|&s| filled(s)) {
                // A stray-seed group: the rule's fill (a seat it left empty
                // stays missing), or one stray seed's whole fill, never a
                // mix (the spec thread's default, E46; review M12 C-1 and
                // r2-I-1).
                let rule: Pick = seats
                    .iter()
                    .map(|&s| match &self.seats[usize::from(s)] {
                        Some(f) => {
                            let text = match f.filler {
                                Filler::Key(k) => keys
                                    .get(k - 1)
                                    .map_or_else(|| format!("key {k}"), KeyInput::label),
                                other => other.text(),
                            };
                            (s, Some(f.clone()), format!("@{s}={text}"))
                        }
                        None => (s, None, format!("@{s}=missing")),
                    })
                    .collect();
                options.push(rule);
                for ci in 0..cands.len() {
                    options.push(seats.iter().map(|&s| fill(s, ci)).collect());
                }
                groups.push(options);
                continue;
            }
            // Classes of seats by declared fingerprint.
            let mut classes: Vec<Vec<u8>> = Vec::new();
            for &s in &seats {
                let fp = card.fingerprint(s);
                let at = if card.has_fingerprints() {
                    classes.iter().position(|c| card.fingerprint(c[0]) == fp)
                } else if classes.is_empty() {
                    None
                } else {
                    Some(0)
                };
                match at {
                    Some(i) => classes[i].push(s),
                    None => classes.push(vec![s]),
                }
            }
            let n = cands.len();
            let k = classes.len();
            for assign in injections(k, n) {
                // assign[class] = Some(candidate) or None (left empty).
                let mut pick = Vec::new();
                for (ci, cl) in classes.iter().enumerate() {
                    for &s in cl {
                        match assign[ci] {
                            Some(c) => pick.push(fill(s, c)),
                            None => pick.push((s, None, format!("@{s}=missing"))),
                        }
                    }
                }
                options.push(pick);
            }
            groups.push(options);
        }
        // Plate groups.
        if plates {
            let sorted = card.sorted_groups()?;
            // Seat order, and each group's keys in input order, so the
            // canonical seating comes first.
            let mut undecided = self.undecided.clone();
            for g in &mut undecided {
                g.keys.sort_unstable();
            }
            undecided.sort_by_key(|g| g.seats.iter().min().copied());
            for g in &undecided {
                let mut options = plate_picks(g, &g.keys, &[], card, keys, &sorted);
                // Each given seed offered in the group (spec §5c, *default*,
                // E46): its seats, then every seating of the plates left.
                for gs in &self.group_seeds {
                    let Some((seats, rest)) = gs.rest(g, keys) else {
                        continue;
                    };
                    let fixed: Pick = seats
                        .iter()
                        .map(|&s| {
                            (
                                s,
                                Some(SeatFill {
                                    filler: Filler::Seed(gs.position),
                                    xpub: gs.xpub,
                                    master_fingerprint: Some(gs.master_fingerprint),
                                    confirmations: if gs.confirmed {
                                        vec![Confirmation::FingerprintsTlv]
                                    } else {
                                        Vec::new()
                                    },
                                    label: format!("seat {s}: seed {}", gs.position),
                                    supplied: true,
                                    seed_fp: false,
                                }),
                                format!("@{s}={}", gs.label),
                            )
                        })
                        .collect();
                    options.extend(plate_picks(&rest, &g.keys, &fixed, card, keys, &sorted));
                }
                groups.push(options);
            }
        }
        // The product.
        let mut all: Vec<Pick> = vec![Vec::new()];
        for options in &groups {
            let mut next = Vec::with_capacity(all.len() * options.len());
            for a in &all {
                for o in options {
                    let mut v = a.clone();
                    v.extend(o.iter().cloned());
                    next.push(v);
                }
            }
            all = next;
        }
        // Every counted seating is emitted, never fewer (review M12 C-1).
        // A refusal, never a debug assertion, so every build (and every
        // test) sees the same clean refusal (review M12 r2 m-r2-4).
        let counted = self.count_with(plates);
        if all.len() as u128 != counted {
            return Err(Error::Export(format!(
                "internal: {} seatings enumerated but {} counted; nothing is emitted rather than a partial set",
                all.len(),
                counted
            )));
        }
        Ok(all
            .into_iter()
            .map(|picks| {
                let mut seats = self.seats.clone();
                let mut notes = Vec::new();
                let mut picked = BTreeMap::new();
                let mut left_out: Vec<String> = Vec::new();
                for (s, f, text) in picks {
                    if s == u8::MAX {
                        match text.strip_prefix("leaves out ") {
                            Some(rest) => left_out.push(rest.to_owned()),
                            None => notes.push(text),
                        }
                        continue;
                    }
                    seats[usize::from(s)] = f;
                    picked.insert(s, text);
                }
                if !left_out.is_empty() {
                    notes.push(format!("leaves out {}", left_out.join(", ")));
                }
                Enumerated {
                    seats,
                    picks: picked.into_values().collect(),
                    notes,
                    unused: self.unused.clone(),
                }
            })
            .collect())
    }
    /// Seat `i` as [`crate::render::Seat`] (its full xpub, master
    /// fingerprint and whether [`Seating::fingerprint_disputed`] holds it),
    /// when filled.
    pub fn seat(&self, i: u8) -> Option<crate::render::Seat> {
        self.seats
            .get(usize::from(i))?
            .as_ref()
            .map(|f| crate::render::Seat {
                xpub: f.xpub,
                master_fingerprint: f.master_fingerprint,
                disputed: self.fingerprint_disputed.contains(&i),
                plate: f.plate(),
            })
    }

    /// Every seat as [`crate::render::Seat`], for `bip388_policy`: `None`
    /// for a seat nothing filled and for a **card-only** seat, filled from
    /// the card's Pubkeys TLV with no seed, child, plate or record supplying
    /// it ([`SeatFill::supplied`]), which the policy carries as a foreign key
    /// (spec §7 `member`, RA stage D: the seat's kind reaches the policy).
    pub fn render_seats(&self) -> Vec<Option<crate::render::Seat>> {
        (0..self.seats.len())
            .map(|i| {
                self.seats[i]
                    .as_ref()
                    .filter(|f| f.supplied)
                    .and_then(|_| self.seat(i as u8))
            })
            .collect()
    }

    /// The member as a BIP 388 policy from these seats
    /// ([`crate::render::bip388_policy`] over [`Seating::render_seats`]):
    /// display-only for any seat in [`Seating::fingerprint_disputed`] the
    /// member uses, since each [`crate::render::Seat`] carries its dispute. `template` is the filled descriptor
    /// ([`Seating::filled_descriptor`]).
    pub fn bip388_policy(
        &self,
        template: &Descriptor,
        member: &crate::eval::Member,
        network: Network,
    ) -> Result<crate::render::Bip388Policy, Error> {
        crate::render::bip388_policy_in(
            template,
            member,
            network,
            &self.render_seats(),
            Some(&self.set_id),
        )
        .map(|p| p.with_letters(&self.letters))
    }

    /// [`Seating::bip388_policy`] for one shape of a card (spec §3
    /// *Shapes*): `template` is the shape's filled payload, its own `@j` at
    /// card seat `seats[j]`; the policy's seats are the shape's own.
    pub fn bip388_policy_shape(
        &self,
        template: &Descriptor,
        member: &crate::eval::Member,
        network: Network,
        seats: &[u8],
    ) -> Result<crate::render::Bip388Policy, Error> {
        if seats.iter().copied().eq(0..self.seats.len() as u8) {
            return self.bip388_policy(template, member, network);
        }
        let all = self.render_seats();
        let local: Vec<Option<crate::render::Seat>> = seats
            .iter()
            .map(|c| all.get(usize::from(*c)).cloned().flatten())
            .collect();
        crate::render::bip388_policy_in(template, member, network, &local, Some(&self.set_id))
            .map(|p| p.into_card_seats(seats, self.seat_checks().as_deref(), &self.letters))
    }

    /// `"seat <i> (letter <L>): not in this member"` for each seat given a
    /// seed or plate whose key `policy`'s member drops (spec §7 `member`,
    /// r36 M-1): from [`crate::render::Bip388Policy::seats`] and this
    /// seating's seat map.
    pub fn not_in_member(&self, policy: &crate::render::Bip388Policy) -> Vec<String> {
        policy
            .seats()
            .iter()
            .filter(|s| s.source == crate::render::SeatSource::Dropped && s.given)
            .map(|s| match self.letters.get(usize::from(s.card)) {
                Some(&l) => format!(
                    "seat {} (letter {}): not in this member",
                    s.card,
                    letter_char(l)
                ),
                None => format!("seat {}: not in this member", s.card),
            })
            .collect()
    }

    /// The seats nothing filled and no candidate covers (an addendum's
    /// unused parent seats excepted).
    pub fn missing(&self) -> Vec<u8> {
        (0..self.seats.len() as u8)
            .filter(|i| {
                self.seats[usize::from(*i)].is_none()
                    && !self.unused.contains(i)
                    && !self.candidates.contains_key(i)
                    && !self.undecided.iter().any(|g| g.seats.contains(i))
            })
            .collect()
    }

    /// The number of labelled seatings (1 when everything is decided).
    pub fn count(&self) -> u128 {
        self.factors
            .iter()
            .fold(1u128, |a, f| a.saturating_mul(f.count))
    }

    /// `export --try-seatings [K]`'s gate: the seating count checked against
    /// K! ([`crate::plates::check_bound`]) before any seating is enumerated
    /// (the M10a fold of CD m-1). Returns the count.
    pub fn check_try_seatings(&self, k: u32) -> Result<u128, Error> {
        let count = self.count();
        crate::plates::check_bound(count, k)?;
        Ok(count)
    }

    /// The hot seat's child, when `seat` is the hot seat ("" otherwise):
    /// The earlier-round notes that name seat `seat` (errata E56 "Nits
    /// batch B"; journey J1 N-1).
    fn notes_of(&self, seat: u8) -> Vec<String> {
        self.earlier_notes
            .iter()
            .zip(&self.earlier_note_seats)
            .filter(|(_, s)| **s == seat)
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// [`Error::SeatMissing`]'s `hot`.
    fn hot_text(&self, seat: u8) -> String {
        self.hot
            .as_ref()
            .filter(|(s, _)| *s == seat)
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    }

    /// `d` with every `@N` keyed from its seat (spec §5c: "`mr` fills each
    /// unkeyed `@N` from its seated key and each keyed one from the Pubkeys
    /// TLV before deriving any member"). Refuses a seat left empty.
    pub fn filled_descriptor(&self, d: &Descriptor) -> Result<Descriptor, Error> {
        let all: Vec<u8> = (0..self.seats.len() as u8).collect();
        self.filled_shape_descriptor(d, &all)
    }

    /// [`Seating::filled_descriptor`] for one shape of a card (spec §3
    /// *Shapes*): `d` is the shape's payload, whose own `@j` sits at card
    /// seat `seats[j]` ([`crate::card::CardShape::seats`]); only those seats
    /// must be filled, and a refusal names card seats.
    pub fn filled_shape_descriptor(
        &self,
        d: &Descriptor,
        seats: &[u8],
    ) -> Result<Descriptor, Error> {
        let mut out = d.clone();
        let mut pks = Vec::with_capacity(seats.len());
        let empty = |c: u8| self.seats.get(usize::from(c)).is_none_or(Option::is_none);
        for (j, &c) in seats.iter().enumerate() {
            let i = usize::from(c);
            let Some(f) = self.seats.get(i).and_then(Option::as_ref) else {
                let missing: Vec<u8> = seats[j..].iter().copied().filter(|&x| empty(x)).collect();
                let letter = |j: usize| letter_char(self.letters.get(j).copied().unwrap_or(16));
                return Err(Error::SeatMissing {
                    seat: i as u8,
                    letter: letter(i),
                    record: None,
                    also: missing[1..]
                        .iter()
                        .map(|&j| (j, letter(usize::from(j))))
                        .collect(),
                    notes: self
                        .notes_of(i as u8)
                        .into_iter()
                        .chain(seed_plate_notes(&self.seed_seats, i as u8, letter(i)))
                        .chain(
                            self.hot_parent_note
                                .iter()
                                .filter(|(s, _)| *s == i as u8)
                                .map(|(_, n)| n.clone()),
                        )
                        .collect(),
                    also_notes: Box::new(
                        missing[1..]
                            .iter()
                            .flat_map(|&j| self.notes_of(j))
                            .collect(),
                    ),
                    mint: Box::default(),
                    hot: self.hot_text(i as u8).into(),
                    lead: round_lead_text(
                        &missing,
                        self.hot.as_ref().map(|(s, _)| *s),
                        &self.round_notes,
                        self.records_are_keys,
                    )
                    .into(),
                });
            };
            let mut b = [0u8; 65];
            b[..32].copy_from_slice(f.xpub.chain_code.as_bytes());
            b[32..].copy_from_slice(&f.xpub.public_key.serialize());
            pks.push((j as u8, b));
        }
        out.tlv.pubkeys = Some(pks);
        // A seed seated by candidacy (`export`, spec L6358) has another
        // master fingerprint than the one the card declares for the seat:
        // its key is rendered under its own, never under the card's, which
        // would claim a signer that is not its own (errata E52 R2-20).
        // The same for a seat a given seed (or hot child) disproved the
        // declared fingerprint of in a recovery verb: the seat carries the
        // seed's fingerprint, which its device signs under, and stays
        // fingerprint-disputed (errata E53 batch N1, review m2). A declared
        // `00000000` decides nothing and is left as it is.
        if let Some(fps) = out.tlv.fingerprints.as_mut() {
            let zero = [0u8; 4];
            for (j, declared) in fps.iter_mut() {
                let card_seat = seats.get(usize::from(*j)).copied().unwrap_or(*j);
                if let Some(Some(f)) = self.seats.get(usize::from(card_seat)) {
                    if let (Filler::Seed(_), Some(own)) = (&f.filler, f.master_fingerprint) {
                        *declared = own.to_bytes();
                    } else if let (true, Some(own)) = (f.seed_fp, f.master_fingerprint) {
                        if *declared != zero && own.to_bytes() != zero {
                            *declared = own.to_bytes();
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// The per-seat report: "seat @i: confirmed by …" or "seat @i:
    /// unconfirmed" (spec §5c: "It reports each seat as confirmed or
    /// unconfirmed").
    pub fn confirmation_report(&self) -> Vec<String> {
        let checks = self.seat_checks();
        let text = |c: &Confirmation| match c {
            Confirmation::FingerprintsTlv => "the Fingerprints TLV".to_string(),
            Confirmation::PubkeysTlv => "the Pubkeys TLV".to_string(),
            Confirmation::Plate(k) => format!("plate {k}"),
            Confirmation::Record(k) => format!("record {k}"),
            Confirmation::Witness => "the funded witness".to_string(),
            Confirmation::SeatCheck(p) => format!("`--seat-check` value {p}"),
        };
        self.seats
            .iter()
            .enumerate()
            .map(|(i, f)| match f {
                None if self.candidates.contains_key(&(i as u8))
                    || self.undecided.iter().any(|g| g.seats.contains(&(i as u8))) =>
                {
                    format!("seat @{i}: undecided")
                }
                // An addendum's unused parent seat needs no key: the line is
                // the report's own unless a given seed confirms it (spec §5d
                // *Its unused parent seats need no key*; a plate or record
                // alone, and a seed nothing confirms, confirm nothing).
                f if self.unused.contains(&(i as u8))
                    && !f.as_ref().is_some_and(|f| {
                        !f.confirmations.is_empty()
                            && (matches!(f.filler, Filler::Seed(_) | Filler::Child { .. })
                                || self.seed_seats.iter().any(|x| {
                                    usize::from(x.seat) == i && x.agrees_with.is_some()
                                }))
                    }) =>
                {
                    crate::chain_text::unused_parent_seat(i as u8)
                }
                None => format!("seat @{i}: missing"),
                Some(f) if f.confirmations.is_empty() => format!("seat @{i}: unconfirmed"),
                // A seat a plate fills whose fingerprint the card
                // contradicts, or that carries none where the card declares
                // one (recovery verbs; journeys r7 R7-3).
                Some(f)
                    if self.untied.contains(&(i as u8))
                        && (self.fingerprint_disputed.contains(&(i as u8))
                            || self.fingerprint_unmatched.contains(&(i as u8))) =>
                {
                    format!(
                        "seat @{i}: filled by {}{} (fingerprint-disputed: compare this seat check with the seat holder's)",
                        untied_text(f).0,
                        sc_tail(checks.as_deref(), i)
                    )
                }
                Some(f) if self.untied.contains(&(i as u8)) => format!(
                    "seat @{i}: filled by {}{} (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set {}, seat @{i}, or compare this seat check with the seat holder's before any deposit)",
                    untied_text(f).0,
                    sc_tail(checks.as_deref(), i),
                    bitcoin::hex::DisplayHex::to_lower_hex_string(&self.set_id[..])
                ),
                // A matching value ties a fingerprint-disputed seat's key,
                // while its fingerprint stays disputed (spec §5c, review
                // r233 N-3).
                Some(f)
                    if self.tied.contains(&(i as u8))
                        && (self.fingerprint_disputed.contains(&(i as u8))
                            || self.fingerprint_unmatched.contains(&(i as u8))) =>
                {
                    format!(
                        "seat @{i}: filled by {}, tied by `--seat-check` (fingerprint-disputed)",
                        untied_text(f).0
                    )
                }
                Some(f) if self.tied.contains(&(i as u8)) => format!(
                    "seat @{i}: filled by {}, tied by `--seat-check`",
                    untied_text(f).0
                ),
                // A plate or record the seat has beside a seed that agrees
                // with it: the seed confirms, and the plate agrees (journeys
                // r8 R8-21: since R7-1 a plate never confirms).
                Some(f) => format!(
                    "seat @{i}: confirmed by {}",
                    f.confirmations
                        .iter()
                        .map(|c| {
                            let what = match c {
                                Confirmation::Plate(k) => format!("plate {k}"),
                                Confirmation::Record(k) => format!("record {k}"),
                                _ => return text(c),
                            };
                            match self.seed_seats.iter().find(|x| {
                                usize::from(x.seat) == i
                                    && x.child.is_none()
                                    && x.agrees_with.as_deref() == Some(what.as_str())
                            }) {
                                Some(x) => format!("seed {} ({what} agrees)", x.seed),
                                None => text(c),
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            })
            .collect()
    }
}

impl Seating {
    /// Recomputes [`Seating::untied`] over the seats as they stand (spec
    /// §5c, journeys r6 R6-1; review JF6 s50 r1 I-1): a seat a plate or
    /// record fills (`Filler::Key`), with no funded witness confirming it
    /// and no given seed that filled or agreed with it, where the card does
    /// not key the seat, whatever fingerprint it declares there and whatever
    /// stub the plate carries (journeys r7 R7-1). A seat in `rebound`
    /// (an `@i=` binding put another key there) no longer counts a seed's
    /// line in [`Seating::seed_seats`]: that seed derived the key the
    /// binding replaced. A seat in [`Seating::tied`] stays tied.
    pub fn retie(&mut self, card: &SeatingCard, rebound: &BTreeSet<u8>) {
        let mut untied = BTreeSet::new();
        for (i, f) in self.seats.iter().enumerate() {
            let Some(f) = f else { continue };
            let seat = i as u8;
            if !matches!(f.filler, Filler::Key(_))
                || self.tied.contains(&seat)
                || self.unused.contains(&seat)
            {
                continue;
            }
            if f.confirmations.contains(&Confirmation::Witness)
                || (!rebound.contains(&seat) && self.seed_seats.iter().any(|s| s.seat == seat))
            {
                continue;
            }
            // A seat the card keys is tied by its xpub. A declared
            // fingerprint ties nothing to a plate or record: it is a free
            // 4-byte label any plate can carry, so it confirms a seed that
            // has it, never a plate's or record's xpub (journeys r7 R7-1;
            // errata E57). No stub ties any other seat: the template id is
            // every card's of the template (§9 Q40), and the policy id
            // hashes no xpub of an unkeyed seat. A record carries no stub.
            if card.keyed_xpub(seat).is_some() {
                continue;
            }
            untied.insert(seat);
        }
        self.untied = untied;
    }

    /// One line per plate of an undecided plate group at an
    /// untied-possible seat ([`untied_possible_seats`]), in key order:
    /// "plate \<k\>: undecided (nothing on this card ties this key to this
    /// wallet)" (review JF6 s50 r1 M-2; errata E56). It gives no seat
    /// check: a seat check covers every seat's key, and an undecided plate
    /// has a seat only once a seating places it (journeys r7 R7-2, review
    /// r233 I-3, spec PR 59's build impact). `keys` are the run's keys by
    /// position.
    pub fn undecided_plate_lines(
        &self,
        card: &SeatingCard,
        keys: &[KeyInput],
    ) -> Result<Vec<String>, Error> {
        let open = card.seats.untied.clone();
        let mut positions: BTreeSet<usize> = BTreeSet::new();
        for g in &self.undecided {
            if g.seats.iter().any(|s| open.contains(s)) {
                positions.extend(g.keys.iter().copied());
            }
        }
        Ok(positions
            .into_iter()
            .filter_map(|k| {
                let key = keys.get(k - 1)?;
                Some(format!(
                    "{}: undecided (nothing on this card ties this key to this wallet)",
                    key.label()
                ))
            })
            .collect())
    }

    /// Applies one card's `--seat-check` values (spec §5c, §7, journeys r6
    /// R6-1, r7 R7-2; [`crate::seatcheck::resolve`]): a value equal to an
    /// untied seat's seat check ties the seat ([`Seating::tied`]); a value
    /// for a seat nothing fills is a warning, and so is every value on a
    /// run with no key for some seat ("checks nothing: seat @\<j\> has no
    /// key in this run"); a value that differs from a filled seat's seat
    /// check refuses the run by the half that differs ([`value_check`]):
    /// every key-half refusal, else every wallet-half one, the key-half
    /// text adding "; or leave the value out: this verb runs without it"
    /// when `leave_out` (`member --for-spend`, and `export` with a single
    /// candidate). A value at a seat a seed fills does not confirm the seed
    /// (Q31 stands).
    pub fn apply_seat_checks(
        &mut self,
        checks: &crate::seatcheck::CardChecks,
        leave_out: bool,
    ) -> Result<Vec<String>, String> {
        let mut warnings = Vec::new();
        let mut held = crate::seatcheck::CardChecks::new();
        for (&i, (p, check)) in checks {
            if self.unused.contains(&i) {
                warnings.push(crate::chain_text::seat_check_unused_seat(*p, i));
                continue;
            }
            if let Some(Some(_)) = self.seats.get(usize::from(i)) {
                held.insert(i, (*p, check.clone()));
                continue;
            }
            let undecided = self.undecided.iter().any(|g| g.seats.contains(&i))
                || self.candidates.contains_key(&i);
            warnings.push(if undecided {
                format!("seat @{i}: undecided, so `--seat-check` value {p} checks nothing")
            } else {
                format!("seat @{i}: nothing fills it, so `--seat-check` value {p} checks nothing")
            });
        }
        let v = value_check(&self.seats, &self.set_id, &held, leave_out, &self.unused);
        if let Some(j) = v.keyless {
            for (p, _) in held.values() {
                warnings.push(no_key_warning(*p, j));
            }
            return Ok(warnings);
        }
        if !v.key.is_empty() {
            return Err(v.key.join("\n"));
        }
        if !v.wallet.is_empty() {
            return Err(v.wallet.join("\n"));
        }
        for i in v.tied {
            if self.untied.remove(&i) {
                self.tied.insert(i);
            }
        }
        self.confirm_seeds_by_values(&v.matched);
        Ok(warnings)
    }

    /// The positions of the `checks` values that
    /// [`Seating::apply_seat_checks`], when it does not refuse, compared
    /// with a seat's key: those it warns of ("checks nothing") are left out.
    pub fn compared_checks(&self, checks: &crate::seatcheck::CardChecks) -> BTreeSet<usize> {
        let held: crate::seatcheck::CardChecks = checks
            .iter()
            .filter(|&(i, _)| {
                !self.unused.contains(i) && matches!(self.seats.get(usize::from(*i)), Some(Some(_)))
            })
            .map(|(&i, v)| (i, v.clone()))
            .collect();
        let v = value_check(&self.seats, &self.set_id, &held, false, &self.unused);
        if v.keyless.is_some() {
            return BTreeSet::new();
        }
        held.values().map(|(p, _)| *p).collect()
    }

    /// A value that matches in both halves covers every seat's key, so it
    /// confirms each seat a given seed or that seed's hot child fills that
    /// nothing else confirms, reported "confirmed by `--seat-check` value
    /// \<p\>" (spec §5c, §7 `--seat-check`, journeys r8 R8-5; Q31 stands: a
    /// seat a plate or record fills needs its own value, and with no value
    /// a seed stays unconfirmed). `matched` is [`ValueCheck::matched`]; the
    /// first value names the confirmation.
    fn confirm_seeds_by_values(&mut self, matched: &[usize]) {
        let Some(&p) = matched.first() else { return };
        for (i, f) in self.seats.iter_mut().enumerate() {
            let Some(f) = f else { continue };
            if self.unused.contains(&(i as u8)) {
                continue;
            }
            if matches!(f.filler, Filler::Seed(_) | Filler::Child { .. })
                && f.confirmations.is_empty()
            {
                f.confirmations.push(Confirmation::SeatCheck(p));
            }
        }
    }

    /// [`Seating::apply_seat_checks`]'s confirmation alone, for a verb that
    /// refuses an unconfirmed seed before the values are applied: the
    /// values that match in both halves confirm the seeds' seats, and the
    /// refusals and ties wait for `apply_seat_checks`.
    pub fn confirm_by_values(&mut self, checks: &crate::seatcheck::CardChecks) {
        let mut held = crate::seatcheck::CardChecks::new();
        for (&i, (p, check)) in checks {
            if let Some(Some(_)) = self.seats.get(usize::from(i)) {
                held.insert(i, (*p, check.clone()));
            }
        }
        let v = value_check(&self.seats, &self.set_id, &held, false, &self.unused);
        if v.keyless.is_none() {
            self.confirm_seeds_by_values(&v.matched);
        }
    }

    /// The seat check of each seat a given seed (or a seed's child) fills,
    /// "seat @\<j\>: filled by seed \<n\>, sc:\<x\>" (spec §5c, the untied
    /// refusal; review r201 M-6), without ", sc:…" on a run with no key for
    /// some seat.
    pub fn seed_fill_lines(&self) -> Vec<String> {
        let checks = self.seat_checks();
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(j, f)| {
                let f = f.as_ref()?;
                let by = match f.filler {
                    Filler::Seed(n) => format!("seed {n}"),
                    Filler::Child { .. } => f.filler.text(),
                    _ => return None,
                };
                Some(format!(
                    "seat @{j}: filled by {by}{}",
                    sc_tail(checks.as_deref(), j)
                ))
            })
            .collect()
    }

    /// Each seat's seat check, when every seat has a key in this run (spec
    /// §7 `member`, journeys r7 R7-2: a seat check covers every seat's
    /// key).
    pub fn seat_checks(&self) -> Option<Vec<String>> {
        seat_checks_in(&self.seats, &self.set_id, &self.unused)
    }

    /// The seat check of seat `i`, when every seat has a key in this run.
    pub fn seat_check_of(&self, i: u8) -> Option<String> {
        self.seat_checks()?
            .get(usize::from(i))
            .filter(|c| !c.is_empty())
            .cloned()
    }

    /// The seats nothing fills in this run, an undecided group's, a
    /// candidate's and an addendum's unused parent seats excepted.
    pub fn keyless(&self) -> Vec<u8> {
        (0..self.seats.len() as u8)
            .filter(|i| {
                self.seats[usize::from(*i)].is_none()
                    && !self.unused.contains(i)
                    && !self.candidates.contains_key(i)
                    && !self.undecided.iter().any(|g| g.seats.contains(i))
            })
            .collect()
    }

    /// The line a run prints once, on stderr, when it prints no seat check
    /// (spec §7 `member`, journeys r7 R7-2): some seat has no key
    /// ([`crate::render::no_seat_check_line`]), or, in `export`, some seat
    /// is undecided, whose key a seating places (review r233 I-3).
    pub fn no_seat_check_line(&self) -> Option<String> {
        self.no_seat_check_line_but(&BTreeSet::new())
    }

    /// [`Seating::no_seat_check_line`] when `confirmed` seats (candidates a
    /// `--seat-check` value confirms in `export`, spec §18 item 6) count as
    /// decided.
    pub fn no_seat_check_line_but(&self, confirmed: &BTreeSet<u8>) -> Option<String> {
        let keyless = self.keyless();
        if !keyless.is_empty() {
            return Some(crate::render::no_seat_check_line(&keyless));
        }
        let undecided: Vec<String> = (0..self.seats.len() as u8)
            .filter(|i| {
                self.seats[usize::from(*i)].is_none()
                    && !self.unused.contains(i)
                    && !confirmed.contains(i)
            })
            .map(|i| format!("@{i}"))
            .collect();
        match undecided.as_slice() {
            [] => None,
            [one] => Some(format!(
                "no seat check printed: seat {one} is undecided, and a seat check covers every seat's key"
            )),
            _ => Some(format!(
                "no seat check printed: seats {} are undecided, and a seat check covers every seat's key",
                crate::seeds::and_list(&undecided)
            )),
        }
    }

    /// The untied seat `i`'s filler, "plate 2" or "record 1".
    pub fn untied_filler(&self, i: u8) -> String {
        match self.seats.get(usize::from(i)) {
            Some(Some(f)) => untied_text(f).0,
            _ => String::new(),
        }
    }
}

/// Each seat's seat check over `seats`, when every seat has a key (spec §7
/// `member`, journeys r7 R7-2).
///
/// An addendum's unused parent seats (`unused`) have no key to give and no
/// check (their entry is empty; [`crate::render::seat_checks_used`]).
pub fn seat_checks_in(
    seats: &[Option<SeatFill>],
    set_id: &[u8; 8],
    unused: &BTreeSet<u8>,
) -> Option<Vec<String>> {
    let keys: Vec<Option<Xpub>> = seats.iter().map(|f| f.as_ref().map(|f| f.xpub)).collect();
    crate::render::seat_checks_used(set_id, &keys, unused)
}

/// The warning of a run that goes on with seeds nothing on the card confirms
/// (spec §5c "Nothing on the card checks a seed"): `spend` is `member
/// --for-spend`'s and `export`'s wording of the harm. `with_passphrase` holds
/// the input positions of the seeds item 1 gave a passphrase, in ascending
/// order: the `mr verify` command carries `--passphrase-stdin <n>` for each
/// and its gloss names them (spec §18 item 7 (i)).
pub fn unconfirmed_seeds_warning(
    spend: bool,
    network: Network,
    with_passphrase: &[usize],
) -> String {
    let harm = if spend {
        "a wrong seed or passphrase gives descriptors that find nothing"
    } else {
        "a wrong passphrase gives a valid address you cannot spend from"
    };
    let mut flags = String::new();
    for n in with_passphrase {
        flags.push_str(&format!(" --passphrase-stdin {n}"));
    }
    let gloss = if with_passphrase.is_empty() {
        String::new()
    } else {
        let names: Vec<String> = with_passphrase
            .iter()
            .map(|n| format!("seed {n}"))
            .collect();
        format!(
            "; then, after the empty line that ends the seeds, the passphrase of {}, one line each, in that order",
            names.join(" and of ")
        )
    };
    format!(
        "nothing on this card checks these seeds: {harm}; check with `mr verify {} --network {network} --seeds -{flags} --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS{gloss}), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each",
        crate::guard::CARD_PLACEHOLDER
    )
}

/// ", sc:\<x\>" for seat `i`, or nothing when no seat check is computed.
fn sc_tail(checks: Option<&[String]>, i: usize) -> String {
    checks
        .and_then(|c| c.get(i))
        .filter(|c| !c.is_empty())
        .map(|c| format!(", {c}"))
        .unwrap_or_default()
}

/// Spec §7 `--seat-check` (journeys r7 R7-2): a value on a run with no key
/// for seat `j` checks nothing.
pub fn no_key_warning(p: usize, j: u8) -> String {
    format!("`--seat-check` value {p} checks nothing: seat @{j} has no key in this run")
}

/// The warnings for the `--seat-check` values no candidate seating can
/// check (spec §7 `--seat-check`, journeys r7 R7-2, review
/// whole-diff-mr-JF7-r7-1-2-r1 M-1): each value is checked at a candidate
/// holding a key for every seat ([`value_check`]); when none does, the
/// value is ignored with the warning, once, naming the first seat the first
/// candidate leaves without a key ("seat @\<i\>: nothing fills it" when
/// every candidate leaves the value's own seat empty).
pub fn candidate_warnings<'a>(
    candidates: impl IntoIterator<Item = &'a [Option<SeatFill>]>,
    checks: &crate::seatcheck::CardChecks,
) -> Vec<String> {
    let cands: Vec<&[Option<SeatFill>]> = candidates.into_iter().collect();
    if cands.iter().any(|c| c.iter().all(Option::is_some)) {
        return Vec::new();
    }
    let keyless = cands
        .first()
        .and_then(|c| c.iter().position(Option::is_none))
        .map(|j| j as u8);
    checks
        .iter()
        .filter_map(|(&i, (p, _))| {
            let held = cands
                .iter()
                .any(|c| matches!(c.get(usize::from(i)), Some(Some(_))));
            if !held {
                Some(format!(
                    "seat @{i}: nothing fills it, so `--seat-check` value {p} checks nothing"
                ))
            } else {
                keyless.map(|j| no_key_warning(*p, j))
            }
        })
        .collect()
}

/// The given values checked against one seating's seats ([`value_check`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueCheck {
    /// The first seat with no key: nothing was checked.
    pub keyless: Option<u8>,
    /// The seats whose value matched.
    pub tied: Vec<u8>,
    /// The positions of the values that matched in both halves, ascending
    /// (journeys r8 R8-5: such a value confirms the seats a seed fills).
    pub matched: Vec<usize>,
    /// The key-half refusals (spec §5c), in seat order.
    pub key: Vec<String>,
    /// The wallet-half refusals (spec §5c), in seat order.
    pub wallet: Vec<String>,
}

impl ValueCheck {
    /// Whether some value differs.
    pub fn differs(&self) -> bool {
        !self.key.is_empty() || !self.wallet.is_empty()
    }
}

/// Checks `checks` against `seats` (spec §5c, §7 `member`, journeys r7
/// R7-2): a value differs in its key half when its first 16 digits are
/// not the seat's, else in its wallet half. The key-half text names what
/// fills the seat; the wallet-half text names nothing as wrong. `leave_out`
/// adds "; or leave the value out: this verb runs without it" to the
/// key-half text. Every value's seat must be filled; a seat with no key
/// stops the check ([`ValueCheck::keyless`]).
pub fn value_check(
    seats: &[Option<SeatFill>],
    set_id: &[u8; 8],
    checks: &crate::seatcheck::CardChecks,
    leave_out: bool,
    unused: &BTreeSet<u8>,
) -> ValueCheck {
    let mut out = ValueCheck::default();
    let Some(all) = seat_checks_in(seats, set_id, unused) else {
        out.keyless = seats
            .iter()
            .enumerate()
            .position(|(j, f)| f.is_none() && !unused.contains(&(j as u8)))
            .map(|j| j as u8);
        return out;
    };
    // The seats no given value names, for the wallet-half text's bracket.
    let unnamed: Vec<(u8, String)> = seats
        .iter()
        .enumerate()
        .filter(|(j, _)| !checks.contains_key(&(*j as u8)) && !unused.contains(&(*j as u8)))
        .filter_map(|(j, f)| Some((j as u8, filler_what(f.as_ref()?).0)))
        .collect();
    for (&i, (p, check)) in checks {
        let (Some(Some(f)), Some(have)) = (seats.get(usize::from(i)), all.get(usize::from(i)))
        else {
            continue;
        };
        if have == check {
            out.tied.push(i);
            out.matched.push(*p);
            continue;
        }
        if crate::seatcheck::key_half(have) != crate::seatcheck::key_half(check) {
            // A value equal in both halves to another seat's seat check is
            // that seat's value, given under the wrong seat (journeys r8
            // R8-4, J1 N-2).
            if let Some(j) = all
                .iter()
                .enumerate()
                .find_map(|(j, a)| (j != usize::from(i) && a == check).then_some(j))
            {
                out.key.push(format!(
                    "seat @{i}: `--seat-check` value {p} is seat @{j}'s seat check, not seat @{i}'s: give it as `@{j}=`{}",
                    crate::error::leave_out_text(&leave_out)
                ));
                continue;
            }
            let (what, tail) = filler_what(f);
            out.key.push(format!(
                "seat @{i}: {what} has {have}, not `--seat-check` value {p}: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's {tail}{}",
                crate::error::leave_out_text(&leave_out)
            ));
        } else {
            let bracket = if unnamed.is_empty() {
                String::new()
            } else {
                let js: Vec<String> = unnamed.iter().map(|(j, _)| format!("@{j}")).collect();
                let whats: Vec<String> = unnamed.iter().map(|(_, w)| w.clone()).collect();
                format!(
                    "; no value given here names seat{} {} ({}): a wrong seed or passphrase there, or another key there than the one the value was made with, would also do this",
                    if unnamed.len() == 1 { "" } else { "s" },
                    crate::seeds::and_list(&js),
                    crate::seeds::and_list(&whats)
                )
            };
            out.wallet.push(format!(
                "seat @{i}: this run's keys give {have}, not `--seat-check` value {p}: the key half matches, but a key differs at another seat, or the value was made for another wallet of this template, or it was copied wrong{bracket}; compare each seat's value with its holder's, and look for the seat whose key half differs; if none does, do not deposit until each holder's full value matches"
            ));
        }
    }
    out.matched.sort_unstable();
    out
}

/// What fills a filled seat, as a key-half refusal and the wallet half's
/// bracket name it, with the tail that says what else to check (spec §5c):
/// "the card's xpub", "seed 2", "plate 1", "record 1".
fn filler_what(f: &SeatFill) -> (String, &'static str) {
    match f.filler {
        Filler::PubkeysTlv => (
            "the card's xpub".to_owned(),
            "(the card keys this seat: the value is wrong)",
        ),
        Filler::Seed(n) => (format!("seed {n}"), "(and the seed's passphrase)"),
        Filler::Child { .. } => (f.filler.text(), "(and the seed's passphrase)"),
        Filler::Key(_) => {
            let (by, kind) = untied_text(f);
            if kind == "record" {
                (by, "(and the record against its device)")
            } else {
                (by, "(and the plate against its label)")
            }
        }
    }
}

/// An untied seat's filler, "plate 2" or "record 1", and its kind (errata
/// E56 R6-1).
fn untied_text(f: &SeatFill) -> (String, &'static str) {
    match f.confirmations.first() {
        Some(Confirmation::Record(k)) => (format!("record {k}"), "record"),
        Some(Confirmation::Plate(k)) => (format!("plate {k}"), "plate"),
        _ => match f.filler {
            Filler::Key(k) => (format!("plate {k}"), "plate"),
            _ => (String::new(), "plate"),
        },
    }
}

/// Seats `card` for `inputs.verb` by the precedence (a0), (a), (d), (b) or
/// (c), (e) (spec §5c).
///
/// - **Keys.** Records fill seats only in `create`, `upgrade`, `decode` and
///   `verify`; in `member` and `address` they only confirm a seed's seat;
///   `export` and `member --for-spend` refuse them. A plate none of whose
///   stubs is any shape's is set aside when another plate at its path
///   carries one (a surplus plate); otherwise the (0, 0) stub check
///   refuses or warns ([`plates::check_stubs`]; spec §3 *Shapes*, "Plate
///   stubs": a plate passes when any stub it carries is any shape's).
/// - **Refusals by verb.** `verify`, `member` and `address` refuse an (a0)
///   mismatch, a keyed seat whose fingerprint no seed has, candidates, the
///   (e) case, a seat of a fingerprinted card no seed of its letter
///   matches, and a missing seat; `create` and `upgrade` refuse the (a0)
///   mismatch too. `member` and `address` also refuse an unconfirmed seed's
///   seat unless `--accept-unconfirmed-seeds`. `export` (and `member
///   --for-spend` for (a0) and (e)) sets aside, warns and lists candidates.
///
/// A given seed of a seat's letter, or of the hot entry's parent letter,
/// must fill a seat or agree with the plate, record or Pubkeys TLV entry
/// that fills it: `verify`, `member` and `address` refuse one that does
/// neither (a wrong seed, a wrong passphrase or a swapped seat map);
/// `export` and `member --for-spend` warn. A seed of a letter no seat uses
/// is warned of, and a run in which no given seed fills or agrees with a
/// seat is refused (errata E50 reading 2, option A).
pub fn seat(card: &SeatingCard, inputs: &SeatingInputs) -> Result<Seating, Error> {
    seat_reporting(card, inputs).map_err(|f| f.error)
}

/// [`seat`], keeping on a refusal the warnings seating had made before it,
/// for the verb to print first (errata E50).
pub fn seat_reporting(
    card: &SeatingCard,
    inputs: &SeatingInputs,
) -> Result<Seating, SeatingFailure> {
    let seater = Seater::new(card, inputs).map_err(|error| SeatingFailure {
        error,
        warnings: Vec::new(),
        set_aside: Vec::new(),
        seats: Vec::new(),
    })?;
    seater.run()
}

/// A kept hot child: its parent (or the declared child) and the child.
#[derive(Clone)]
struct Kid {
    /// The given seed it came from (the parent, or the declared child).
    source: usize,
    /// That seed's position.
    position: usize,
    /// The child.
    seed: Seed,
    /// Declared with `export --child`.
    declared: bool,
}

/// The notes on the mk1 plates given that confirm a seat a seed fills,
/// for a refusal of missing seat `seat` (letter `letter`; journeys r7 R7-14:
/// the plate of the wrong seat was not mentioned): "plate k is seat @j's,
/// which seed n fills too: seat @i's extra plate is labelled "seat @i, seed
/// L"". [`crate::error::is_seed_plate_note`] recognises them.
///
/// Only a plate that is an extra one is named (re-check r1 M-1): when every
/// seat a seed fills is covered by something given that agrees with it (a
/// plate, a record, the card's xpub, or another seed: any `agrees_with`;
/// re-check r2 M-2), the plates are the right ones, given for those seats,
/// and the missing seat's own plate is simply not among them; the note would
/// read as an accusation. Some seed-filled seat with nothing agreeing means
/// a plate was given in the place of the one the run needed.
pub fn seed_plate_notes(seed_seats: &[SeedSeat], seat: u8, letter: char) -> Vec<String> {
    let given = |s: &SeedSeat| s.agrees_with.is_some();
    if seed_seats.iter().all(given) {
        return Vec::new();
    }
    seed_seats
        .iter()
        .filter_map(|s| {
            let label = s.agrees_with.as_deref()?;
            label.starts_with("plate ").then(|| {
                format!(
                    "{label} is seat @{}'s, which seed {} fills too: seat @{seat}'s extra plate is labelled \"seat @{seat}, seed {letter}\"",
                    s.seat, s.seed
                )
            })
        })
        .collect()
}

/// One earlier-round note ([`Seater::earlier_notes_by_seat`]): the seat it
/// names, the index of the key, the sentence, and for a key at the seat's
/// own seat index in another round, (the key's round, the seat's round).
type EarlierNote = (u8, usize, String, Option<(u32, u32)>);

/// A key at a missing seat's own seat index in another round (spec §4
/// *Missing and misplaced keys*), for the lead ([`round_lead_text`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundNote {
    /// The missing seat.
    pub seat: u8,
    /// The key's index among the given keys.
    pub key: usize,
    /// The key's label ("plate 1").
    pub label: String,
    /// Whether the key is a plate (else a record).
    pub plate: bool,
    /// The key's round and the seat's.
    pub rounds: (u32, u32),
}

/// The lead of a missing-seat refusal (spec §4 *Missing and misplaced keys*,
/// journeys round 6 fix-list items, item 4): when two or more `missing`
/// seats other than the `hot` seat each have a note on a key at their own
/// seat index in another round, those keys all of one round x and those
/// seats all at one round y, "\<keys\> are round \<x\>'s, and this card's
/// seats \<seats\> are at round \<y\>: give this set's \<kind\> of those
/// seats; ". Empty otherwise: one such seat's note says the same once. A key
/// with notes at two seats (seats at one shared origin path, an upgraded
/// md1's) is named once, and one key reads "is" (review JF6 s55 r1 C M-1).
pub fn round_lead_text(
    missing: &[u8],
    hot: Option<u8>,
    notes: &[RoundNote],
    records_are_keys: bool,
) -> String {
    let seats: Vec<u8> = missing
        .iter()
        .copied()
        .filter(|s| Some(*s) != hot)
        .collect();
    if seats.len() < 2 {
        return String::new();
    }
    let mut keys: Vec<&RoundNote> = Vec::new();
    let mut rounds: BTreeSet<(u32, u32)> = BTreeSet::new();
    for &seat in &seats {
        let mine: Vec<&RoundNote> = notes.iter().filter(|n| n.seat == seat).collect();
        if mine.is_empty() {
            return String::new();
        }
        for n in mine {
            if !keys.iter().any(|k| k.key == n.key) {
                keys.push(n);
            }
            rounds.insert(n.rounds);
        }
    }
    let Some(&(x, y)) = rounds.first().filter(|_| rounds.len() == 1) else {
        return String::new();
    };
    // A record supplies no key in `member` and `address`: the plate is what
    // to give, as the notes there say.
    let kind = if !records_are_keys || keys.iter().all(|k| k.plate) {
        "plates"
    } else if keys.iter().all(|k| !k.plate) {
        "records"
    } else {
        "keys"
    };
    let labels: Vec<&str> = keys.iter().map(|k| k.label.as_str()).collect();
    let at: Vec<String> = seats.iter().map(|s| format!("@{s}")).collect();
    format!(
        "{} {} round {x}'s, and this card's seats {} are at round {y}: give this set's {kind} of those seats; ",
        crate::seeds::and_list(&labels),
        if labels.len() == 1 { "is" } else { "are" },
        crate::seeds::and_list(&at)
    )
}

struct Seater<'c, 'i> {
    card: &'c SeatingCard,
    inputs: &'c SeatingInputs<'i>,
    verb: SeatVerb,
    n: usize,
    paths: Vec<DerivationPath>,
    fps: bool,
    seat_fp: Vec<Option<Fingerprint>>,
    hot_seat: Option<usize>,
    seeds: Vec<&'i Seed>,
    keys: Vec<&'i KeyInput>,
    confirmers: Vec<&'i KeyInput>,
    /// The positions of the records step (a0) met at a keyed seat's path
    /// and left alone there: not the card's key, not the seat's
    /// fingerprint, on a path other seats share (review r1 M1).
    skipped_records: BTreeSet<usize>,
    /// The positions of the records step (a0) took up at some keyed seat.
    met_records: BTreeSet<usize>,
    consumed: BTreeSet<usize>,
    used: BTreeSet<usize>,
    aside: BTreeSet<usize>,
    in_candidates: BTreeSet<usize>,
    /// The seeds that disagree with a plate (`export`), in order: each one
    /// candidate whole fill of its letter ([`Seater::stray_fills`]).
    strays: Vec<usize>,
    /// Hot parents whose child (d) left to an undecided plate group: not
    /// extra seeds, but still free to fill their own seats (r3-I-1).
    kin: BTreeSet<usize>,
    /// Given seeds offered inside an undecided plate group
    /// ([`Seater::group_seeds`]): not extra seeds.
    offered: BTreeSet<usize>,
    /// Given seeds already warned of as disagreeing with a plate in a
    /// recovery verb (errata E50): not warned of again as extra seeds.
    disagreed: BTreeSet<usize>,
    letter_seed: BTreeMap<u8, usize>,
    decided: BTreeSet<usize>,
    kids: Option<Vec<Kid>>,
    /// The "not this card's parent" warnings [`Seater::kids`] raised: kept in
    /// a refusal only when the refusal is about the hot parent (errata E52
    /// "Minors M1: review r3 fold", N-2).
    kid_warnings: Vec<String>,
    /// Seats a given seed (or hot child) derives the key of with another
    /// master fingerprint than the one declared, in a recovery verb: the
    /// seed's fingerprint, which the seat then carries (errata E53 batch N1,
    /// review m2).
    fp_seed: BTreeMap<usize, Fingerprint>,
    /// The template's sorted groups (seatings that differ only inside one
    /// count once, spec §7).
    sorted: Vec<BTreeSet<u8>>,
    /// The card's stubs, every shape's.
    stubs: plates::CardStubSet,
    out: Seating,
}

/// The factor of a stray-seed group: the rule's fill of these seats, or
/// one stray seed's whole fill.
fn stray_what(seats: &[u8]) -> String {
    let list: Vec<String> = seats.iter().map(|s| format!("@{s}")).collect();
    format!(
        "{}: the rule's fill or a stray seed's",
        crate::guard::seats_text(&list)
    )
}

/// [`Seating::hot_parent_note`]'s text: "seed 1 (letter A) was given, but its
/// child 24/0 has fingerprint X, not the card's Y: another seed of letter A
/// in seed 1's place, a passphrase on seed 1, another child index, or a card
/// minted from another child's record" (the first cause, review JF8-D r1
/// N-3)
/// ([`crate::error::is_hot_parent_note`] reads it by its start).
pub fn hot_parent_note_text(
    seed: usize,
    letter: char,
    words: u32,
    index: u32,
    child_fp: &str,
    card_fp: &str,
) -> String {
    format!(
        "seed {seed} (letter {letter}) was given, but its child {words}/{index} has fingerprint {child_fp}, not the card's {card_fp}: another seed of letter {letter} in seed {seed}'s place, a passphrase on seed {seed}, another child index, or a card minted from another child's record"
    )
}

fn same_key(a: &Xpub, b: &Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

fn falling(n: usize, k: usize) -> u128 {
    ((n - k + 1)..=n).fold(1u128, |acc, x| acc.saturating_mul(x as u128))
}

impl<'c, 'i> Seater<'c, 'i> {
    fn new(card: &'c SeatingCard, inputs: &'c SeatingInputs<'i>) -> Result<Self, Error> {
        let verb = inputs.verb;
        let n = card.letters.len();
        let paths = card.paths()?;
        if paths.len() != n {
            return Err(Error::Md(format!(
                "{} origin paths for {n} seats",
                paths.len()
            )));
        }
        let seat_fp: Vec<Option<Fingerprint>> = (0..n).map(|i| card.fingerprint(i as u8)).collect();
        let hot_seat = card.hot.and_then(|h| {
            let v: Vec<usize> = (0..n)
                .filter(|&i| card.letters[i] == h.child_letter)
                .collect();
            match v[..] {
                [one] => Some(one),
                _ => None,
            }
        });
        let card_stubs = card.stubs().ok();
        let (seat_keys, confirmers) = match plates::keys_for_card(
            inputs.keys,
            inputs.record_verb.unwrap_or(verb),
            card_stubs.as_ref(),
            &paths,
            card.has_fingerprints(),
        ) {
            Ok(v) => v,
            // A record that is the key a given seed fills its seat with is
            // dropped, not minted into a plate (journeys r8 R8-8).
            Err(Error::RecordNotAKey {
                position,
                verb: v,
                mint,
            }) => {
                let covered = inputs
                    .keys
                    .iter()
                    .find(|k| k.position == position)
                    .zip(inputs.seeds)
                    .and_then(|(k, set)| {
                        // The seat is one at the record's path whose letter
                        // is the seed's or, on a card with fingerprints,
                        // whose fingerprint is the seed's: a seed that only
                        // derives the key there fills no seat (review JF8-D
                        // r1 M-2; a shared-path card has many seats there).
                        (0..n).filter(|&i| paths[i] == k.path).find_map(|i| {
                            let seed = set.seeds.iter().find(|s| {
                                s.xpub_at(&k.path, card.network)
                                    .is_ok_and(|x| same_key(&x, &k.xpub))
                                    && (s.letter() == card.letters[i]
                                        || seat_fp[i].is_some_and(|f| {
                                            f != Fingerprint::default()
                                                && f == s.master_fingerprint()
                                        }))
                            })?;
                            Some((i, seed.position()))
                        })
                    });
                return Err(match covered {
                    Some((seat, seed)) => Error::RecordSeedFills {
                        position,
                        verb: v,
                        seat: seat as u8,
                        seed,
                    },
                    None => Error::RecordNotAKey {
                        position,
                        verb: v,
                        mint,
                    },
                });
            }
            Err(e) => return Err(e),
        };
        let mut out = Seating {
            seats: vec![None; n],
            candidates: BTreeMap::new(),
            set_aside: Vec::new(),
            extra_seeds: BTreeSet::new(),
            warnings: Vec::new(),
            undecided: Vec::new(),
            factors: Vec::new(),
            letters: card.letters.clone(),
            fingerprint_disputed: BTreeSet::new(),
            group_seeds: Vec::new(),
            seed_seats: Vec::new(),
            candidate_notes: Vec::new(),
            earlier_notes: Vec::new(),
            earlier_note_seats: Vec::new(),
            round_notes: Vec::new(),
            records_are_keys: false,
            hot: hot_seat.zip(card.hot).map(|(hs, h)| {
                (
                    hs as u8,
                    format!(
                        "child {}/{} of seed {}",
                        h.length.words(),
                        h.index,
                        letter_char(h.parent)
                    ),
                )
            }),
            hot_parent_note: None,
            untied: BTreeSet::new(),
            deferred_unconfirmed: None,
            tied: BTreeSet::new(),
            fingerprint_unmatched: BTreeSet::new(),
            set_id: card.set_id,
            unused: card.chain.unused.clone(),
        };
        // A surplus plate whose stub is not the card's is set aside before
        // seating (spec §2; on a keyed card either form is the card's).
        let stub = card.stubs()?;
        // A plate a card of the chain given beside this one matches passes
        // (spec §5d *The stub check across a chain*).
        let across = |stubs: &[[u8; 4]]| {
            stub.matched_by(stubs) || card.chain.other_stubs.iter().any(|c| c.matched_by(stubs))
        };
        let carries = |k: &KeyInput| match &k.source {
            crate::plates::KeySource::Plate { stubs } => across(stubs),
            crate::plates::KeySource::Record => true,
        };
        let mut keys = Vec::new();
        for k in &seat_keys {
            let surplus = k.is_plate()
                && !carries(k)
                && seat_keys
                    .iter()
                    .any(|o| o.is_plate() && carries(o) && o.path == k.path);
            if surplus {
                let stubs = match &k.source {
                    crate::plates::KeySource::Plate { stubs } => stubs
                        .iter()
                        .map(plates::stub_hex)
                        .collect::<Vec<_>>()
                        .join(", "),
                    crate::plates::KeySource::Record => String::new(),
                };
                out.set_aside.push(format!(
                    "{}: its stub {stubs} is not this card's (0, 0) stub {}: set aside before seating",
                    k.label(),
                    stub.shown()
                ));
            } else {
                keys.push(*k);
            }
        }
        // A plate at no seat's path is another set's: §4 sets it aside and
        // prints it ([`plates::seat_keys`]), it never makes the rule fail,
        // so the stub check leaves it out (errata E54 R4-3; journeys J1
        // M-a, J4 M3).
        let owned: Vec<KeyInput> = keys
            .iter()
            .filter(|k| paths.contains(&k.path))
            .map(|k| (*k).clone())
            .collect();
        // AT10: an addendum read without its parent card whose plate
        // matches no stub of the cards given (spec §5d).
        let failing: Vec<&KeyInput> = owned
            .iter()
            .filter(|k| {
                matches!(&k.source, crate::plates::KeySource::Plate { stubs } if !across(stubs))
            })
            .collect();
        if card.chain.parent_missing && !failing.is_empty() {
            let seat = (0..n)
                .find(|&i| failing.iter().any(|k| k.path == paths[i]))
                .unwrap_or(0);
            return Err(Error::AddendumPlateNoStub(seat as u8));
        }
        let owned: Vec<KeyInput> = owned
            .into_iter()
            .filter(|k| match &k.source {
                crate::plates::KeySource::Plate { stubs } => {
                    stub.matched_by(stubs) || !across(stubs)
                }
                crate::plates::KeySource::Record => true,
            })
            .collect();
        let card_fps: Vec<Fingerprint> = seat_fp
            .iter()
            .flatten()
            .copied()
            .filter(|f| *f != Fingerprint::from([0u8; 4]))
            .collect();
        out.warnings.extend(plates::check_stubs_on(
            stub.clone(),
            &owned,
            verb,
            inputs.accept_stub_mismatch,
            inputs.witness,
            &card_fps,
        )?);
        Ok(Seater {
            card,
            inputs,
            verb,
            n,
            paths,
            fps: card.has_fingerprints(),
            seat_fp,
            hot_seat,
            seeds: inputs
                .seeds
                .map(|s| s.seeds.iter().collect())
                .unwrap_or_default(),
            keys,
            confirmers,
            skipped_records: BTreeSet::new(),
            met_records: BTreeSet::new(),
            consumed: BTreeSet::new(),
            used: BTreeSet::new(),
            aside: BTreeSet::new(),
            in_candidates: BTreeSet::new(),
            strays: Vec::new(),
            kin: BTreeSet::new(),
            offered: BTreeSet::new(),
            disagreed: BTreeSet::new(),
            letter_seed: BTreeMap::new(),
            decided: BTreeSet::new(),
            kids: None,
            kid_warnings: Vec::new(),
            fp_seed: BTreeMap::new(),
            sorted: card.sorted_groups()?,
            stubs: stub,
            out,
        })
    }

    fn recovery(&self) -> bool {
        self.verb.is_recovery()
    }

    fn hands_out(&self) -> bool {
        matches!(
            self.verb,
            SeatVerb::Verify | SeatVerb::Member | SeatVerb::Address
        )
    }

    fn pos(&self, si: usize) -> usize {
        self.seeds[si].position()
    }

    /// The input positions of the seeds item 1 gave a passphrase, ascending
    /// (spec §18 item 7 (i)).
    fn passphrase_positions(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .seeds
            .iter()
            .filter(|s| s.has_passphrase())
            .map(|s| s.position())
            .collect();
        v.sort_unstable();
        v
    }

    /// Whether the seed at position `n` was given a passphrase (the
    /// "a passphrase was given" clause of the read verbs' refusals, spec §18
    /// item 4).
    fn seed_given_passphrase(&self, n: usize) -> bool {
        self.seeds
            .iter()
            .any(|s| s.position() == n && s.has_passphrase())
    }

    fn fp(&self, si: usize) -> Fingerprint {
        self.seeds[si].master_fingerprint()
    }

    fn letter(&self, i: usize) -> u8 {
        self.card.letters[i]
    }

    fn xpub(&self, seed: &Seed, i: usize) -> Result<Xpub, Error> {
        seed.xpub_at(&self.paths[i], self.card.network)
    }

    fn live_seeds(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.seeds.len()).filter(|si| !self.aside.contains(si))
    }

    /// An addendum's unused parent seat with no fingerprint on a card with
    /// the Fingerprints TLV: (c) fills it by letter (spec §5d *Its unused
    /// parent seats*).
    fn bare_unused(&self, i: usize) -> bool {
        self.fps && self.seat_fp[i].is_none() && self.out.unused.contains(&(i as u8))
    }

    /// The given seeds (b) or (c) would seat at seat `i`.
    fn would_fill(&self, i: usize) -> Vec<usize> {
        let l = self.letter(i);
        if self.fps && !self.bare_unused(i) {
            self.live_seeds()
                .filter(|&si| self.seeds[si].letter() == l && Some(self.fp(si)) == self.seat_fp[i])
                .collect()
        } else if let Some(&si) = self.letter_seed.get(&l) {
            vec![si]
        } else {
            self.live_seeds()
                .filter(|&si| self.seeds[si].letter() == l)
                .collect()
        }
    }

    /// The given seeds a plate or record filling seat `i` is compared with
    /// (spec §5c (a): "a given seed of the seat's letter must agree with
    /// the plate"; errata E50): those (b) or (c) would seat there and, on a
    /// card with fingerprints when none has the seat's fingerprint, every
    /// live seed of the seat's letter whose fingerprint is no seat's (it
    /// would otherwise be an extra seed no plate checks). A seed whose
    /// fingerprint is another seat's is that seat's, never compared here.
    fn plate_checked(&self, i: usize) -> Vec<usize> {
        let mut v = self.would_fill(i);
        if self.fps && v.is_empty() {
            let l = self.letter(i);
            let seat_fps: BTreeSet<Fingerprint> = self.seat_fp.iter().flatten().copied().collect();
            v = self
                .live_seeds()
                .filter(|&si| self.seeds[si].letter() == l && !seat_fps.contains(&self.fp(si)))
                .collect();
        }
        v
    }

    /// Records that given seed `n` filled or agreed with seat `i`.
    fn seed_seat(&mut self, n: usize, i: usize, agrees_with: Option<String>, child: bool) {
        let child = child.then(|| {
            let h = self.card.hot.expect("a hot entry");
            format!("{}/{}", h.length.words(), h.index)
        });
        let s = SeedSeat {
            seed: n,
            seat: i as u8,
            agrees_with,
            child,
        };
        if !self.out.seed_seats.contains(&s) {
            self.out.seed_seats.push(s);
        }
    }

    /// What filled a seat, as a seed's line says it agrees with it ("seed
    /// 2", "seed 1's child 24/0", "plate 3", "the card's xpub").
    fn agree_text(&self, f: &Filler) -> String {
        match f {
            Filler::Child {
                parent,
                length,
                index,
            } => format!("seed {parent}'s child {}/{index}", length.words()),
            Filler::Key(k) => self
                .inputs
                .keys
                .iter()
                .find(|x| x.position == *k)
                .map_or_else(|| f.text(), KeyInput::label),
            other => other.text(),
        }
    }

    /// A `seed n → seat` line for every given seed that derives a filled
    /// seat's key but filled nothing itself (errata E52 R2-16, journey J6
    /// N4; manual: "for each seed"): a seed given twice (its later
    /// positions agree with its first), a seed of a seat's letter beside
    /// the seed, child or key that filled it (the hot child's own words
    /// beside its parent), and a hot child's parent beside a seat its
    /// child's own words filled. Reporting only: a seed that derives no
    /// filled seat's key is refused or warned of as before.
    fn every_seed_lines(&mut self) -> Result<(), Error> {
        let has_line = |v: &[SeedSeat], n: usize| v.iter().any(|x| x.seed == n);
        let live: Vec<usize> = self.live_seeds().collect();
        // A seed of a seat's letter beside what filled that seat.
        for &si in &live {
            let n = self.pos(si);
            if n == 0 || has_line(&self.out.seed_seats, n) {
                continue;
            }
            for i in 0..self.n {
                let Some(fill) = &self.out.seats[i] else {
                    continue;
                };
                if self.letter(i) != self.seeds[si].letter() {
                    continue;
                }
                let (x, filler) = (fill.xpub, fill.filler);
                if same_key(&self.xpub(self.seeds[si], i)?, &x) {
                    let w = self.agree_text(&filler);
                    self.seed_seat(n, i, Some(w), false);
                }
            }
        }
        // A hot child's parent beside the hot seat its child's own words
        // (or a plate) filled.
        if let Some(hs) = self.hot_seat {
            if let Some(fill) = &self.out.seats[hs] {
                let (x, filler) = (fill.xpub, fill.filler);
                if !matches!(filler, Filler::Child { .. }) {
                    for kid in self.kids()? {
                        if kid.position == 0
                            || kid.declared
                            || has_line(&self.out.seed_seats, kid.position)
                        {
                            continue;
                        }
                        if same_key(&self.xpub(&kid.seed, hs)?, &x) {
                            let w = self.agree_text(&filler);
                            self.seed_seat(kid.position, hs, Some(w), true);
                        }
                    }
                }
            }
        }
        // A seed given twice: its later positions repeat its first's lines.
        for &si in &live {
            let ps = self.seeds[si].positions().to_vec();
            let Some((&first, rest)) = ps.split_first() else {
                continue;
            };
            let lines: Vec<SeedSeat> = self
                .out
                .seed_seats
                .iter()
                .filter(|x| x.seed == first)
                .cloned()
                .collect();
            for &p in rest {
                if has_line(&self.out.seed_seats, p) {
                    continue;
                }
                for l in &lines {
                    let w = match &l.child {
                        Some(c) => format!("seed {first}'s child {c}"),
                        None => format!("seed {first}"),
                    };
                    self.out.seed_seats.push(SeedSeat {
                        seed: p,
                        seat: l.seat,
                        agrees_with: Some(w),
                        child: l.child.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn child_text(&self, position: usize) -> String {
        let h = self.card.hot.expect("a hot entry");
        format!("child {}/{} of seed {position}", h.length.words(), h.index)
    }

    /// The kept hot children (spec §5c (d)): the declared child, or each
    /// given parent-letter seed's child whose letter is the entry's.
    fn kids(&mut self) -> Result<Vec<Kid>, Error> {
        if let Some(k) = &self.kids {
            return Ok(k.clone());
        }
        let Some(h) = self.card.hot else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        if let Some(decl) = self.inputs.child {
            if let Some(si) =
                (0..self.seeds.len()).find(|&si| self.seeds[si].positions().contains(&decl.seed))
            {
                if self.seeds[si].letter() == h.child_letter {
                    out.push(Kid {
                        source: si,
                        position: decl.seed,
                        seed: self.seeds[si].clone(),
                        declared: true,
                    });
                } else {
                    self.out.warnings.push(format!(
                        "seed {} is declared the hot child but has letter {}, not {}",
                        decl.seed,
                        letter_char(self.seeds[si].letter()),
                        letter_char(h.child_letter)
                    ));
                }
            }
        } else {
            let parents: Vec<usize> = self
                .live_seeds()
                .filter(|&si| self.seeds[si].letter() == h.parent)
                .collect();
            for si in parents {
                let child = self.seeds[si].bip85_child(h.length, h.index)?;
                let n = self.pos(si);
                if child.letter() == h.child_letter {
                    out.push(Kid {
                        source: si,
                        position: n,
                        seed: child,
                        declared: false,
                    });
                } else {
                    let w = format!(
                        "seed {n} has letter {} but its child {}/{} has letter {}, not {}: seed {n} is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase)",
                        letter_char(h.parent),
                        h.length.words(),
                        h.index,
                        letter_char(child.letter()),
                        letter_char(h.child_letter)
                    );
                    self.kid_warnings.push(w.clone());
                    self.out.warnings.push(w);
                }
            }
        }
        self.kids = Some(out.clone());
        Ok(out)
    }

    /// An input for keyed seat `i` that derives another key: refused, or set
    /// aside in a recovery verb.
    fn mismatch(&mut self, i: usize, input: String, seed: Option<usize>) -> Result<(), Error> {
        self.mismatch_of(i, input, seed, None)
    }

    /// [`Seater::mismatch`] for a key that is exactly another keyed seat's:
    /// a recovery verb names that seat as the refusal does (errata E56 "Nits
    /// batch B"; journey J5 r5 N1).
    fn mismatch_of(
        &mut self,
        i: usize,
        input: String,
        seed: Option<usize>,
        right: Option<u8>,
    ) -> Result<(), Error> {
        if !self.recovery() {
            return Err(Error::KeyedSeatMismatch {
                seat: i as u8,
                input,
            });
        }
        self.out.set_aside.push(match right {
            Some(right) => format!(
                "seat {i}: the card carries its xpub, and {input} is not it: {input} is exactly seat @{right}'s key (the card's xpub there): bind it `@{right}=`: set aside, not seated"
            ),
            None => format!(
                "seat {i}: the card carries its xpub and {input} derives another: set aside, not seated"
            ),
        });
        if let Some(si) = seed {
            self.aside.insert(si);
        }
        Ok(())
    }

    fn run(mut self) -> Result<Seating, SeatingFailure> {
        match self.steps() {
            Ok(()) => Ok(self.out),
            Err(error) => {
                // The parent warning explains a refusal about the hot
                // parent; in a refusal about anything else it names a seed
                // that may be the card's own right seed (errata E52
                // "Minors M1: review r3 fold", N-2).
                let about_parent =
                    matches!(error, Error::SeedNotHotParent { .. } | Error::NoSeedChecked);
                let mut warnings = self.out.warnings;
                if !about_parent {
                    warnings.retain(|w| !self.kid_warnings.contains(w));
                }
                Err(SeatingFailure {
                    error,
                    warnings,
                    set_aside: self.out.set_aside,
                    seats: self
                        .out
                        .seats
                        .iter()
                        .map(|f| f.as_ref().map(|f| f.xpub))
                        .collect(),
                })
            }
        }
    }

    fn steps(&mut self) -> Result<(), Error> {
        self.a0()?;
        self.a()?;
        self.d()?;
        self.bc()?;
        self.e()?;
        self.fp_candidates()?;
        self.stray_fills()?;
        self.group_seeds()?;
        self.finish()
    }

    /// Whether `key`, at the path of keyed seat `i`, is placed there by its
    /// fingerprint (spec §4 step (1)). Several seats can declare `00000000`,
    /// so that value places no key that is exactly another keyed seat's at
    /// the same path: that seat takes it (§5c (a0); errata E137). Nor does
    /// it place one bound `@j=` to another seat, or one that a given seed of
    /// another letter derives, the letter of a seat there that the card does
    /// not key and declares `00000000` for too: (a) seats those (E151). A
    /// key with no such evidence stays here, and is refused.
    fn placed_by_fp(&self, i: usize, key: &KeyInput) -> Result<bool, Error> {
        let zero = Some(Fingerprint::from([0u8; 4]));
        if key.fingerprint.is_none() || key.fingerprint != self.seat_fp[i] {
            return Ok(false);
        }
        if key.fingerprint != zero {
            return Ok(true);
        }
        if other_keyed_seat(self.card, i, &key.xpub, self.n)
            .is_some_and(|j| self.paths[usize::from(j)] == self.paths[i])
        {
            return Ok(false);
        }
        if let Some((&j, _)) = self
            .inputs
            .bindings
            .and_then(|b| b.iter().find(|(_, p)| **p == key.position))
        {
            return Ok(usize::from(j) == i);
        }
        for si in self.live_seeds() {
            let l = self.seeds[si].letter();
            let free = (0..self.n).any(|j| {
                self.letter(j) == l
                    && self.paths[j] == self.paths[i]
                    && self.seat_fp[j] == zero
                    && self.card.keyed_xpub(j as u8).is_none()
            });
            if l != self.letter(i) && free && same_key(&self.xpub(self.seeds[si], i)?, &key.xpub) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// (a0): each seat the Pubkeys TLV keys.
    fn a0(&mut self) -> Result<(), Error> {
        for i in self.card.keyed() {
            let iu = usize::from(i);
            if iu >= self.n {
                continue;
            }
            let tlv = self.card.keyed_xpub(i).ok_or_else(|| {
                Error::Md(format!(
                    "seat {i}: the Pubkeys TLV entry is not a public key"
                ))
            })?;
            let mut fill = SeatFill {
                filler: Filler::PubkeysTlv,
                xpub: tlv,
                master_fingerprint: self.seat_fp[iu],
                confirmations: vec![Confirmation::PubkeysTlv],
                label: format!("seat {i}: the card's xpub"),
                supplied: false,
                seed_fp: false,
            };
            let mut supplied = false;
            // The plate or record that supplied the seat's full xpub.
            let mut supplier: Option<&KeyInput> = None;
            // The plates the §4 rule places there: every plate at the seat's
            // own path when no other seat shares it; on a shared path, a
            // plate with the card's key, and one whose fingerprint is the
            // seat's (step (1)), the rest being left to (a) (the M10a fold,
            // CD I-3).
            let unique = self.paths.iter().filter(|p| **p == self.paths[iu]).count() == 1;
            for k in 0..self.keys.len() {
                let key = self.keys[k];
                if self.consumed.contains(&k) || key.path != self.paths[iu] {
                    continue;
                }
                let same = same_key(&key.xpub, &tlv);
                if !(unique || same || self.placed_by_fp(iu, key)?) {
                    continue;
                }
                self.consumed.insert(k);
                if !same {
                    let right = other_keyed_seat(self.card, iu, &key.xpub, self.n);
                    if !self.recovery() {
                        if let Some(right) = right {
                            return Err(Error::KeyedSeatOtherSeat {
                                seat: iu as u8,
                                input: key.label(),
                                right,
                            });
                        }
                    }
                    self.mismatch_of(iu, key.label(), None, right)?;
                    continue;
                }
                // The same key, but an xpub that cannot be the seat's (CD
                // m-5): the card's xpub is kept.
                let master = self.seat_fp[iu].or(key.fingerprint);
                if let Some(gap) =
                    plates::xpub_gap(&key.xpub, &self.paths[iu], self.card.network, master)
                {
                    self.out.set_aside.push(format!(
                        "seat {i}: {} is the card's key, but {gap}: set aside, not seated",
                        key.label()
                    ));
                    continue;
                }
                // Another origin fingerprint than the card's never takes
                // over the seat's (the M10a fold, r3-m-2).
                self.fingerprint_differs(i, key)?;
                fill.xpub = key.xpub;
                fill.master_fingerprint = master;
                supplied = true;
                supplier = Some(key);
            }
            // A record that only confirms (`member`, `address`) at the
            // seat's path meets the card's xpub as a plate there would, and
            // as the same record bound `@i=` does: one that derives another
            // key, or carries another fingerprint, is refused (journeys r7
            // R7-4; errata E57). One that agrees adds nothing to the report.
            let confirmers = self.confirmers.clone();
            for r in confirmers {
                if r.path != self.paths[iu] {
                    continue;
                }
                let same = same_key(&r.xpub, &tlv);
                if !(unique || same || self.placed_by_fp(iu, r)?) {
                    self.skipped_records.insert(r.position);
                    continue;
                }
                self.met_records.insert(r.position);
                if !same {
                    if let Some(right) = other_keyed_seat(self.card, iu, &r.xpub, self.n) {
                        return Err(Error::KeyedSeatOtherSeat {
                            seat: i,
                            input: r.label(),
                            right,
                        });
                    }
                    return Err(Error::KeyedSeatMismatch {
                        seat: i,
                        input: r.label(),
                    });
                }
                self.fingerprint_differs(i, r)?;
            }
            // A seed (b), (c) or (e) would seat there.
            let l = self.letter(iu);
            let would: Vec<usize> = self
                .live_seeds()
                .filter(|&si| {
                    if self.fps {
                        Some(self.fp(si)) == self.seat_fp[iu]
                    } else {
                        self.seeds[si].letter() == l
                    }
                })
                .collect();
            let mut matching = Vec::new();
            for &si in &would {
                if same_key(&self.xpub(self.seeds[si], iu)?, &tlv) {
                    matching.push(si);
                }
            }
            // A seed with this seat's fingerprint under another letter that
            // derives the card's xpub: the card's seat map is wrong for this
            // seat (precedence (e) at a keyed seat; spec §7 `verify`; errata
            // E50, review JF r1 I2). Refused outside the recovery verbs, as
            // (e) and (a0)'s mismatches are: `verify`, `member` and
            // `address`, and `create`, `upgrade` and `decode` were the
            // library to seat their seeds here (no CLI path does: CLI
            // `decode` takes no seeds, and `create` and `upgrade` do not call
            // `seating::seat`); a warning in `export` and `member --for-spend`
            // (review JF r2 n4).
            if self.fps {
                for &m in &matching {
                    let sl = self.seeds[m].letter();
                    if sl == l {
                        continue;
                    }
                    let n = self.pos(m);
                    if !self.recovery() {
                        return Err(Error::FingerprintOverLetter {
                            seat: i,
                            card_letter: letter_char(l),
                            seed: n,
                            seed_letter: letter_char(sl),
                        });
                    }
                    self.out.warnings.push(format!(
                        "card letter {} for seat {i}, seed {n} has letter {} and this seat's fingerprint: the card's seat map is wrong for this seat; the seed is used",
                        letter_char(l),
                        letter_char(sl)
                    ));
                }
            }
            // A seed that derives the card's xpub there beside a declared
            // fingerprint it disproves: the card's (outside `would` on a
            // card with fingerprints), or a supplying plate's (errata E53
            // R3-2).
            for &m in &matching {
                let n = self.pos(m);
                self.declared_fp_check(
                    iu,
                    &format!("seed {n}"),
                    self.fp(m),
                    fill.master_fingerprint,
                    supplier,
                )?;
            }
            if self.fps {
                let declared = self.seat_fp[iu];
                let live: Vec<usize> = self.live_seeds().filter(|si| !would.contains(si)).collect();
                for si in live {
                    let fp = self.fp(si);
                    let zero = declared == Some(Fingerprint::from([0u8; 4]));
                    // A declared `00000000` seats no seed (§9 Q38). Once a
                    // plate or record has supplied the seat's key, a seed of
                    // the seat's letter that derives it agrees with it, as
                    // at a seat the card does not key (errata E136); one
                    // of another letter is `extra_seeds`'s.
                    if zero && !(supplier.is_some() && self.seeds[si].letter() == l) {
                        continue;
                    }
                    if declared.is_none_or(|d| d == fp) {
                        continue;
                    }
                    let x = self.xpub(self.seeds[si], iu)?;
                    if !same_key(&x, &tlv) {
                        continue;
                    }
                    let n = self.pos(si);
                    if zero {
                        self.used.insert(si);
                        self.seed_seat(n, iu, Some("the card's xpub".into()), false);
                        continue;
                    }
                    self.declared_fp_check(iu, &format!("seed {n}"), fp, declared, None)?;
                    self.used.insert(si);
                    self.seed_seat(n, iu, Some("the card's xpub".into()), false);
                    if !supplied {
                        fill.xpub = x;
                        supplied = true;
                    }
                }
            }
            for &m in &matching {
                let n = self.pos(m);
                self.seed_seat(n, iu, Some("the card's xpub".into()), false);
            }
            if let Some(&m) = matching.first() {
                fill.xpub = self.xpub(self.seeds[m], iu)?;
                // A declared fingerprint the seed disproved is kept (the
                // seat fingerprint-disputed, `declared_fp_check`).
                let zero = Fingerprint::from([0u8; 4]);
                fill.master_fingerprint = match fill.master_fingerprint {
                    Some(d) if d != zero && d != self.fp(m) => Some(d),
                    _ => Some(self.fp(m)),
                };
                if self.fps && Some(self.fp(m)) == self.seat_fp[iu] {
                    fill.confirmations.push(Confirmation::FingerprintsTlv);
                }
                supplied = true;
                self.used.extend(matching.iter().copied());
                if !self.fps {
                    self.letter_seed.insert(l, m);
                    for &o in &would {
                        if !matching.contains(&o) {
                            self.aside.insert(o);
                            self.out.set_aside.push(format!(
                                "seed {}: seed {} derives seat {i}'s xpub and is letter {}'s seed: set aside",
                                self.pos(o),
                                self.pos(m),
                                letter_char(l)
                            ));
                        }
                    }
                }
            } else {
                for &o in &would {
                    let input = format!("seed {}", self.pos(o));
                    self.mismatch(iu, input, Some(o))?;
                }
            }
            // The hot seat beside a plate or record that supplied its key:
            // the hot parent's child that derives that key is compared with
            // the fingerprint the supplier declares, as a seed is (errata
            // E53 batch N1, review m5; R3-2).
            if let (Some(sup), true) = (supplier, self.hot_seat == Some(iu)) {
                for kid in self.kids()? {
                    if same_key(&self.xpub(&kid.seed, iu)?, &tlv) {
                        let who = self.child_text(kid.position);
                        self.declared_fp_check(
                            iu,
                            &who,
                            kid.seed.master_fingerprint(),
                            fill.master_fingerprint,
                            Some(sup),
                        )?;
                    }
                }
            }
            // The hot seat: the bundle entry's child.
            if self.hot_seat == Some(iu) && !supplied {
                for kid in self.kids()? {
                    let x = self.xpub(&kid.seed, iu)?;
                    if same_key(&x, &tlv) {
                        let who = self.child_text(kid.position);
                        self.declared_fp_check(
                            iu,
                            &who,
                            kid.seed.master_fingerprint(),
                            self.seat_fp[iu],
                            None,
                        )?;
                        fill.xpub = x;
                        let kf = kid.seed.master_fingerprint();
                        fill.master_fingerprint = match self.seat_fp[iu] {
                            Some(d) if d != Fingerprint::from([0u8; 4]) && d != kf => Some(d),
                            _ => Some(kf),
                        };
                        self.used.insert(kid.source);
                        self.seed_seat(kid.position, iu, Some("the card's xpub".into()), true);
                        supplied = true;
                    } else {
                        let input = self.child_text(kid.position);
                        self.mismatch(iu, input, None)?;
                    }
                }
            }
            // A keyed seat still needs its fingerprint (spec §5c r34 M-3).
            if self.fps
                && self.hands_out()
                && !supplied
                && self.seeds.iter().any(|s| s.letter() == l)
            {
                // A seed of this seat's letter with another seat's
                // fingerprint, the card giving that seat another letter:
                // the seat map swaps the two, named with (e)'s text at that
                // seat (review JF r2 n3).
                let of_letter: Vec<usize> = self
                    .live_seeds()
                    .filter(|&si| self.seeds[si].letter() == l)
                    .collect();
                for si in of_letter {
                    let f = Some(self.fp(si));
                    if let Some(j) = (0..self.n)
                        .find(|&j| j != iu && self.seat_fp[j] == f && self.letter(j) != l)
                    {
                        return Err(Error::FingerprintOverLetter {
                            seat: j as u8,
                            card_letter: letter_char(self.letter(j)),
                            seed: self.pos(si),
                            seed_letter: letter_char(l),
                        });
                    }
                }
                return Err(self.no_fingerprint_seed(iu, l)?);
            }
            fill.supplied = supplied;
            self.out.seats[iu] = Some(fill);
        }
        Ok(())
    }

    /// (a): the §4 rule over the plates, on the seats (a0) left.
    fn a(&mut self) -> Result<(), Error> {
        // The same key given twice is refused on a keyed card as on any
        // other, where (a0) has consumed both as confirmers of the card's
        // key (journeys r8 R8-22: only `seat_keys` looked, over the keys
        // left).
        for (i, x) in self.keys.iter().enumerate() {
            for y in &self.keys[i + 1..] {
                if x.key_bytes() == y.key_bytes() {
                    return Err(Error::DuplicatePlateKey {
                        a: x.label(),
                        b: y.label(),
                    });
                }
            }
        }
        let all: Vec<Slot> = (0..self.n)
            .map(|i| Slot {
                seat: i as u8,
                path: self.paths[i].clone(),
                fingerprint: self.seat_fp[i],
            })
            .collect();
        let slots: Vec<Slot> = all
            .iter()
            .filter(|s| self.out.seats[usize::from(s.seat)].is_none())
            .cloned()
            .collect();
        let mut refs: Vec<&KeyInput> = (0..self.keys.len())
            .filter(|k| !self.consumed.contains(k))
            .map(|k| self.keys[k])
            .collect();
        // A key at the origin path of seats the card keys, and of no seat
        // left to fill, is none of their keys ((a0) took every plate with
        // the card's key): the keyless card fails it as a surplus plate, so
        // does a keyed one, naming the path's seats (errata E53 batch N1,
        // M-e; journey J5 M-1; spec §4 "every key is used once"). In
        // `verify` so does a record there that no `@i=` binds.
        let bound = |k: &KeyInput| {
            self.inputs
                .bindings
                .is_some_and(|b| b.values().any(|p| *p == k.position))
        };
        let refused = |k: &KeyInput| k.is_plate() || (self.verb == SeatVerb::Verify && !bound(k));
        let mut foreign: Vec<&KeyInput> = Vec::new();
        refs.retain(|k| {
            let keyed_here = refused(k)
                && self.paths.contains(&k.path)
                && !slots.iter().any(|s| s.path == k.path);
            if keyed_here {
                foreign.push(*k);
            }
            !keyed_here
        });
        for k in foreign {
            let seats: Vec<String> = (0..self.n)
                .filter(|&i| self.paths[i] == k.path)
                .map(|i| format!("@{i}"))
                .collect();
            let p = plates::show_path(&k.path);
            let mut gap = format!(
                "{} at {p}: not the key of any seat there (the card carries the keys of {} for this path)",
                k.label(),
                if seats.len() == 1 {
                    format!("seat {}", seats[0])
                } else {
                    format!("seats {}", crate::seeds::and_list(&seats))
                }
            );
            if let Some(f) = k.fingerprint {
                let declared: Vec<Fingerprint> = (0..self.n)
                    .filter(|&i| self.paths[i] == k.path)
                    .filter_map(|i| self.seat_fp[i])
                    .collect();
                if self.fps && !declared.contains(&f) {
                    gap.push_str(&format!(
                        "; {} carries fingerprint {f}, which no seat at {p} declares: a {} of another card, or minted with a mistyped fingerprint",
                        k.label(),
                        k.kind()
                    ));
                }
            }
            if !self.recovery() {
                return Err(Error::SeatingRulePlate { gap });
            }
            self.out
                .set_aside
                .push(format!("{gap}: set aside, not seated"));
        }
        // A record at no seat's path confirms nothing: `verify` says so, and
        // so do `member` and `address`, as they do of a plate there (errata
        // E55 R5-11; journey J4 M2).
        // Another key given at a seat's path (a plate, or a record) means the
        // run's network is right for it: a note on a key of the other
        // network keeps `--network` as it is (errata E56 R6-3).
        let at_a_slot = |k: &KeyInput| all.iter().any(|s| s.path == k.path);
        let seated = self.keys.iter().filter(|k| at_a_slot(k)).count()
            + self.confirmers.iter().filter(|k| at_a_slot(k)).count();
        let fits = seated > 0;
        for r in &self.confirmers {
            if !all.iter().any(|s| s.path == r.path) {
                // A pre-release build's key is named one (review JF5
                // minors r1 N4).
                let line = format!(
                    "{}{}",
                    plates::no_seat_line(r, &all, self.card.network, fits, self.card.rerun),
                    plates::pre_release_tail(r, &all)
                );
                if !self.out.set_aside.contains(&line) {
                    self.out.set_aside.push(line);
                }
            }
        }
        if refs.is_empty() {
            return Ok(());
        }
        let recovery = self.recovery();
        let r = plates::seat_keys_in(&slots, &refs, self.card.network, recovery, self.card.rerun)?;
        self.out.set_aside.extend(r.set_aside.iter().map(|(k, l)| {
            // `seat_keys` sees only the seats left to fill: the
            // pre-release tail is put on over every seat (review JF5
            // minors r1 N4).
            format!("{l}{}", plates::pre_release_tail(refs[*k], &all))
        }));
        let aside: Vec<&KeyInput> = r.set_aside.iter().map(|(k, _)| refs[*k]).collect();
        if let Some(note) = plates::network_note(
            &all,
            &aside,
            seated,
            self.card.network,
            self.card.network_given,
            self.card.rerun,
        ) {
            self.out.warnings.push(note);
        }
        self.out.warnings.extend(r.warnings.iter().cloned());
        if recovery {
            for &k in &r.surplus {
                self.out.set_aside.push(format!(
                    "{}: surplus plate at {}: set aside",
                    refs[k].label(),
                    plates::show_path(&refs[k].path)
                ));
            }
            for g in &r.undecided {
                self.out.factors.push(Factor {
                    what: format!("plates at {}", plates::show_path(&g.path)),
                    count: g.count_sorted(&self.sorted),
                });
                self.out.undecided.push(OriginGroup {
                    path: g.path.clone(),
                    seats: g.seats.clone(),
                    keys: g.keys.iter().map(|&k| refs[k].position).collect(),
                });
            }
        } else {
            // Seeds fill the seats no plate fills; a surplus or a conflict
            // still fails the rule.
            let strict = crate::plates::PlateSeating {
                missing: Vec::new(),
                ..r.clone()
            };
            // The seat check of a key placed at a seat beside the run's
            // other seats' keys: the card's xpub, a plate the rule seats,
            // else a given seed of the seat's fingerprint or letter (spec
            // §4's mismatch refusal; journeys r7 R7-1, R7-2).
            let seat_check = |seat: u8, x: &Xpub| -> Result<String, Vec<u8>> {
                let mut keys: Vec<Option<Xpub>> =
                    (0..self.n).map(|j| self.card.keyed_xpub(j as u8)).collect();
                for (&j, &k) in &r.filled {
                    let j = usize::from(j);
                    if keys[j].is_none() {
                        keys[j] = Some(refs[k].xpub);
                    }
                }
                // A seat no key fills takes the one given key at its path
                // where no other seat shares it, seated or not (spec fold
                // "Seat advice simplified", review r275 I-2: the value the
                // plate refusals print is the one `verify --keys` prints).
                for (j, slot) in keys.iter_mut().enumerate() {
                    if slot.is_some() || j == usize::from(seat) {
                        continue;
                    }
                    if self.paths.iter().filter(|p| **p == self.paths[j]).count() > 1 {
                        continue;
                    }
                    if let [one] = refs
                        .iter()
                        .filter(|k| k.path == self.paths[j])
                        .collect::<Vec<_>>()
                        .as_slice()
                    {
                        *slot = Some(one.xpub);
                    }
                }
                for (j, slot) in keys.iter_mut().enumerate() {
                    if slot.is_some() || j == usize::from(seat) {
                        continue;
                    }
                    let seed = self.live_seeds().find(|&si| match self.seat_fp[j] {
                        Some(f) if f != Fingerprint::from([0u8; 4]) => self.fp(si) == f,
                        _ => self.seeds[si].letter() == self.letter(j),
                    });
                    *slot = seed.and_then(|si| self.xpub(self.seeds[si], j).ok());
                }
                keys[usize::from(seat)] = Some(*x);
                let missing: Vec<u8> = (0..self.n as u8)
                    .filter(|j| keys[usize::from(*j)].is_none())
                    .collect();
                if !missing.is_empty() {
                    return Err(missing);
                }
                let all: Vec<Xpub> = keys.into_iter().flatten().collect();
                Ok(crate::render::seat_check_xpubs(
                    &self.card.set_id,
                    seat,
                    &all,
                ))
            };
            if let Err(e) = strict.check(&refs, &slots, &seat_check) {
                // A plate or record whose fingerprint a given seed has, and
                // whose key that seed derives: the card's declared
                // fingerprint was mistyped, not the plate (errata E54 R4-9
                // (b); journey J4 M2).
                if matches!(e, Error::SeatingRulePlate { .. }) {
                    if let Some(m) = self.mistyped_by_seed(&refs)? {
                        return Err(m);
                    }
                }
                return Err(e);
            }
        }
        for (&seat, &k) in &r.filled {
            let key = refs[k];
            let iu = usize::from(seat);
            // A recovery verb seats by origin path: a plate whose
            // fingerprint differs from the card's takes the card's (the M10a
            // fold, CD m-5 and r2-I-1).
            self.fingerprint_differs(seat, key)?;
            if key.fingerprint.is_none()
                && self.seat_fp[iu].is_some_and(|f| f != Fingerprint::from([0u8; 4]))
            {
                self.out.fingerprint_unmatched.insert(seat);
            }
            let master_fingerprint = self.seat_fp[iu].or(key.fingerprint);
            let mut fill = SeatFill {
                filler: Filler::Key(key.position),
                xpub: key.xpub,
                master_fingerprint,
                confirmations: vec![if key.is_plate() {
                    Confirmation::Plate(key.position)
                } else {
                    Confirmation::Record(key.position)
                }],
                label: format!("seat {seat}: {}", key.label()),
                supplied: true,
                seed_fp: false,
            };
            let would = self.would_fill(iu);
            for si in self.plate_checked(iu) {
                let x = self.xpub(self.seeds[si], iu)?;
                let n = self.pos(si);
                // A seed of the seat's letter whose fingerprint is no
                // seat's (E50): its whole fill is empty on a card with
                // fingerprints, so it is warned of, never a stray.
                let unmatched = !would.contains(&si);
                if same_key(&x, &key.xpub) {
                    self.declared_fp_check(
                        iu,
                        &format!("seed {n}"),
                        self.fp(si),
                        fill.master_fingerprint,
                        Some(key),
                    )?;
                    self.used.insert(si);
                    self.seed_seat(n, iu, Some(key.label()), false);
                    if fill.master_fingerprint.is_none() {
                        fill.master_fingerprint = Some(self.fp(si));
                    }
                } else if recovery {
                    self.out.warnings.push(format!(
                        "seat {seat}: seed {n} and {} give different keys: the plate fills the seat{}",
                        key.label(),
                        self.signs_nothing(n)
                    ));
                    if self.verb == SeatVerb::ForSpend {
                        // Only for a seed (b) or (c) would seat here: one
                        // whose fingerprint is no seat's is not this seat's
                        // (review JF r1 M3).
                        if !unmatched {
                            self.out.warnings.push(format!(
                                "seat {seat}: the seed's seating is `@{seat}=seed {n}` (`export --try-seatings` scans it as a candidate; to sign with seed {n} here, drop {})",
                                key.label()
                            ));
                        }
                    } else if !unmatched && !self.strays.contains(&si) {
                        // One whole fill of its letter, beside the rule's
                        // (the spec thread's default, E46; review M12
                        // r2-I-1): built by `stray_fills`.
                        self.strays.push(si);
                    }
                    if unmatched {
                        self.disagreed.insert(si);
                    } else {
                        self.in_candidates.insert(si);
                    }
                } else {
                    // The seed's, the key's and the card's fingerprint are
                    // one: the key was exported at another path (errata E53
                    // batch N1, M-c).
                    let same_fp = (key.fingerprint == Some(self.fp(si))
                        && self.seat_fp[iu].is_none_or(|d| d == self.fp(si)))
                    .then(|| (self.fp(si).to_string(), plates::show_path(&self.paths[iu])));
                    // The seed's fingerprint is not the card's for the seat:
                    // the run knows it (journeys r8 R8-20).
                    let fp_differs = (same_fp.is_none() && self.fps)
                        .then(|| self.seat_fp[iu])
                        .flatten()
                        .filter(|cf| *cf != Fingerprint::from([0u8; 4]) && *cf != self.fp(si))
                        .map(|cf| {
                            Box::new((
                                self.fp(si).to_string(),
                                cf.to_string(),
                                key.fingerprint.map(|f| f.to_string()).unwrap_or_default(),
                            ))
                        });
                    return Err(Error::SeedPlateDisagree {
                        seat,
                        seed: n,
                        kind: key.kind(),
                        plate: key.position,
                        no_passphrase: self.takes_no_passphrase(),
                        given: self.seed_given_passphrase(n),
                        same_fp,
                        fp_differs,
                    });
                }
            }
            // A seed with this seat's fingerprint under another letter: the
            // card's seat map is wrong for this seat (precedence (e) over a
            // plate-filled seat; spec §5c "a seat map that swaps two
            // letters"; errata E50).
            if self.fps {
                let l = self.letter(iu);
                let other: Vec<usize> = self
                    .live_seeds()
                    .filter(|&si| {
                        Some(self.fp(si)) == self.seat_fp[iu] && self.seeds[si].letter() != l
                    })
                    .collect();
                for si in other {
                    let n = self.pos(si);
                    let sl = self.seeds[si].letter();
                    if same_key(&self.xpub(self.seeds[si], iu)?, &key.xpub) {
                        if !recovery {
                            return Err(Error::FingerprintOverLetter {
                                seat,
                                card_letter: letter_char(l),
                                seed: n,
                                seed_letter: letter_char(sl),
                            });
                        }
                        self.used.insert(si);
                        self.seed_seat(n, iu, Some(key.label()), false);
                        self.out.warnings.push(format!(
                            "card letter {} for seat {seat}, seed {n} has letter {} and this seat's fingerprint: the card's seat map is wrong for this seat; {} fills it",
                            letter_char(l),
                            letter_char(sl),
                            key.label()
                        ));
                    } else if !recovery {
                        return Err(Error::SeedPlateDisagree {
                            seat,
                            seed: n,
                            kind: key.kind(),
                            plate: key.position,
                            no_passphrase: self.takes_no_passphrase(),
                            given: self.seed_given_passphrase(n),
                            same_fp: None,
                            fp_differs: None,
                        });
                    } else {
                        self.disagreed.insert(si);
                        self.out.warnings.push(format!(
                            "seat {seat}: seed {n} and {} give different keys: the plate fills the seat{}",
                            key.label(),
                            self.signs_nothing(n)
                        ));
                    }
                }
            }
            if self.hot_seat == Some(iu) {
                for kid in self.kids()? {
                    if same_key(&self.xpub(&kid.seed, iu)?, &key.xpub) {
                        let who = self.child_text(kid.position);
                        self.declared_fp_check(
                            iu,
                            &who,
                            kid.seed.master_fingerprint(),
                            fill.master_fingerprint,
                            Some(key),
                        )?;
                        self.used.insert(kid.source);
                        self.seed_seat(kid.position, iu, Some(key.label()), true);
                    } else {
                        self.out.warnings.push(format!(
                            "seat {seat}: {} gives another key than {}: the plate fills the seat; the child is not used",
                            self.child_text(kid.position),
                            key.label()
                        ));
                    }
                }
            }
            self.out.seats[iu] = Some(fill);
        }
        Ok(())
    }

    /// A seed (or hot child, `who`) that derives seat `seat`'s key, with
    /// master fingerprint `seed_fp`, beside the fingerprint `declared` for
    /// the seat (the card's Fingerprints TLV, else the plate or record
    /// `key` that filled it): a declared fingerprint other than the seed's
    /// and `00000000` was mistyped, and signers, which match keys by master
    /// fingerprint, would refuse the policy or not sign (errata E53 R3-2;
    /// journey J1 N2). Refused in `verify`, `member` and `address`; in the
    /// recovery verbs a loud warning, the declared fingerprint kept and the
    /// seat fingerprint-disputed, as for a plate's conflicting fingerprint
    /// (spec §4). A seed derives its key with its own passphrase, so its
    /// master fingerprint is the one that key's signer has.
    fn declared_fp_check(
        &mut self,
        seat: usize,
        who: &str,
        seed_fp: Fingerprint,
        declared: Option<Fingerprint>,
        key: Option<&KeyInput>,
    ) -> Result<(), Error> {
        let Some(d) = declared else {
            return Ok(());
        };
        if d == seed_fp || d == Fingerprint::from([0u8; 4]) {
            return Ok(());
        }
        let plate = if self.seat_fp[seat] == Some(d) {
            String::new()
        } else {
            key.map(KeyInput::label).unwrap_or_default()
        };
        if !self.recovery() {
            return Err(Error::DeclaredFingerprintMistyped {
                seat: seat as u8,
                who: who.to_owned(),
                seed_fp: seed_fp.to_string(),
                declared: d.to_string(),
                plate,
            });
        }
        let w = crate::error::fp_mistyped_text(
            seat as u8,
            who,
            &seed_fp.to_string(),
            &d.to_string(),
            &plate,
            true,
        );
        if !self.out.warnings.contains(&w) {
            self.out.warnings.push(w);
        }
        self.fp_seed.entry(seat).or_insert(seed_fp);
        if self.out.fingerprint_disputed.insert(seat as u8) && self.verb == SeatVerb::ForSpend {
            self.out.warnings.push(format!(
                "seat {seat} is fingerprint-disputed: the policy is offered for display only"
            ));
        }
        Ok(())
    }

    /// A plate seated at `seat` whose origin fingerprint differs from the
    /// one the card declares. Spec §4: in a recovery verb a loud warning,
    /// never a block (the card's fingerprint is used and the seat is
    /// disputed, so its policy is display-only); elsewhere the plate does
    /// not satisfy the slot and the rule fails (conflicting fingerprint).
    /// The M10a fold, CD m-5, r2-I-1 and r3-m-2.
    fn fingerprint_differs(&mut self, seat: u8, key: &KeyInput) -> Result<(), Error> {
        let iu = usize::from(seat);
        let (Some(pf), Some(cf)) = (key.fingerprint, self.seat_fp[iu]) else {
            return Ok(());
        };
        if pf == cf {
            return Ok(());
        }
        if !self.recovery() {
            let gap = format!(
                "{} at seat @{seat}'s path {}: carries fingerprint {pf}, but the card declares {cf}: conflicting fingerprint",
                key.label(),
                plates::show_path(&self.paths[iu])
            );
            // `export --try-seatings` takes plates only: it cannot help a
            // record (review r1 N5).
            return Err(if key.is_plate() {
                Error::SeatingRule { gap }
            } else {
                Error::SeatingRulePlate { gap }
            });
        }
        self.out.warnings.push(format!(
            "seat {seat}: {} carries fingerprint {pf}, but the card declares {cf}: the card's fingerprint is used",
            key.label()
        ));
        if self.verb == SeatVerb::ForSpend {
            self.out.warnings.push(format!(
                "seat {seat} is fingerprint-disputed: the policy is offered for display only"
            ));
        }
        self.out.fingerprint_disputed.insert(seat);
        Ok(())
    }

    fn fill_child(&mut self, hs: usize, kid: &Kid, confirmed: bool) -> Result<(), Error> {
        let h = self.card.hot.expect("a hot entry");
        let mut confirmations = Vec::new();
        if confirmed {
            confirmations.push(Confirmation::FingerprintsTlv);
        }
        self.out.seats[hs] = Some(SeatFill {
            filler: Filler::Child {
                parent: kid.position,
                length: h.length,
                index: h.index,
            },
            xpub: self.xpub(&kid.seed, hs)?,
            master_fingerprint: Some(kid.seed.master_fingerprint()),
            confirmations,
            label: format!(
                "seat {hs}: child {}/{} of seed {}",
                h.length.words(),
                h.index,
                letter_char(h.parent)
            ),
            supplied: true,
            seed_fp: false,
        });
        self.used.insert(kid.source);
        self.seed_seat(kid.position, hs, None, true);
        Ok(())
    }

    /// (d): the hot seat, from the bundle entry's child.
    fn d(&mut self) -> Result<(), Error> {
        let (Some(h), Some(hs)) = (self.card.hot, self.hot_seat) else {
            return Ok(());
        };
        if self.out.seats[hs].is_some() {
            return Ok(());
        }
        let kids = self.kids()?;
        if kids.is_empty() {
            return Ok(());
        }
        // A seat an undecided plate group holds is left to that group: a
        // seat left to candidates is filled by none of them (spec §5c; the
        // M10a fold, r2-m-1). The parents are its candidates' kin, not
        // extra seeds, and still fill their own seats (r3-I-1).
        if let Some(at) = self
            .out
            .undecided
            .iter()
            .find(|g| g.seats.contains(&(hs as u8)))
            .map(|g| plates::show_path(&g.path))
        {
            for kid in &kids {
                self.kin.insert(kid.source);
                let text = self.child_text(kid.position);
                self.out.warnings.push(format!(
                    "seat {hs}: left to the undecided plates at {at}: {text} is not seated"
                ));
            }
            return Ok(());
        }
        let is_kid = |s: &Seed, si: usize| {
            kids.iter()
                .any(|k| (k.declared && k.source == si) || s.same_seed(&k.seed))
        };
        let kin: Vec<usize> = self
            .live_seeds()
            .filter(|&si| self.seeds[si].letter() == h.child_letter)
            .collect();
        if self.fps {
            let Some(kid) = kids
                .iter()
                .find(|k| Some(k.seed.master_fingerprint()) == self.seat_fp[hs])
                .cloned()
            else {
                // A given parent whose child is another seed's: said in the
                // missing-seat refusal (journeys r8 R8-10).
                if let (Some(kid), Some(card_fp)) =
                    (kids.iter().find(|k| !k.declared), self.seat_fp[hs])
                {
                    self.out.hot_parent_note = Some((
                        hs as u8,
                        hot_parent_note_text(
                            kid.position,
                            letter_char(h.parent),
                            h.length.words(),
                            h.index,
                            &kid.seed.master_fingerprint().to_string(),
                            &card_fp.to_string(),
                        ),
                    ));
                }
                return Ok(());
            };
            self.fill_child(hs, &kid, true)?;
            for si in kin {
                if is_kid(self.seeds[si], si) {
                    self.used.insert(si);
                } else {
                    self.out.warnings.push(format!(
                        "seed {} has letter {}, the hot seat's, but is not {}",
                        self.pos(si),
                        letter_char(h.child_letter),
                        self.child_text(kid.position)
                    ));
                }
            }
            self.decided.insert(hs);
            return Ok(());
        }
        let mut others = Vec::new();
        for si in kin {
            if is_kid(self.seeds[si], si) {
                self.used.insert(si);
            } else {
                others.push(si);
            }
        }
        self.decided.insert(hs);
        if let ([kid], []) = (&kids[..], &others[..]) {
            self.fill_child(hs, kid, false)?;
            self.out.warnings.push(format!(
                "seat {hs}: unconfirmed: if seed {} is not the parent, or its passphrase is wrong, this seat is missing",
                kid.position
            ));
            return Ok(());
        }
        let mut cands: Vec<(String, Xpub, Fingerprint, Filler)> = Vec::new();
        for kid in &kids {
            cands.push((
                self.child_text(kid.position),
                self.xpub(&kid.seed, hs)?,
                kid.seed.master_fingerprint(),
                Filler::Child {
                    parent: kid.position,
                    length: h.length,
                    index: h.index,
                },
            ));
        }
        for &si in &others {
            cands.push((
                format!("seed {}", self.pos(si)),
                self.xpub(self.seeds[si], hs)?,
                self.fp(si),
                Filler::Seed(self.pos(si)),
            ));
        }
        if self.verb != SeatVerb::Export {
            return Err(Error::SeatCandidates {
                seat: hs as u8,
                letter: letter_char(h.child_letter),
                first: cands[0].0.clone(),
                second: cands[1].0.clone(),
            });
        }
        for kid in &kids {
            self.used.insert(kid.source);
        }
        self.in_candidates.extend(others.iter().copied());
        self.out.factors.push(Factor {
            what: format!("seat {hs}'s candidates"),
            count: cands.len() as u128,
        });
        self.out.candidates.insert(
            hs as u8,
            cands
                .into_iter()
                .map(|(label, xpub, fp, filler)| Candidate {
                    label: format!("{label} ({fp})"),
                    xpub,
                    master_fingerprint: fp,
                    filler,
                })
                .collect(),
        );
        Ok(())
    }

    fn open(&self, i: usize) -> bool {
        self.out.seats[i].is_none()
            && !self.decided.contains(&i)
            && !self.out.candidates.contains_key(&(i as u8))
            && !self
                .out
                .undecided
                .iter()
                .any(|g| g.seats.contains(&(i as u8)))
    }

    fn fill_seed(&mut self, i: usize, si: usize, confirmed: bool) -> Result<(), Error> {
        let n = self.pos(si);
        self.out.seats[i] = Some(SeatFill {
            filler: Filler::Seed(n),
            xpub: self.xpub(self.seeds[si], i)?,
            master_fingerprint: Some(self.fp(si)),
            confirmations: if confirmed {
                vec![Confirmation::FingerprintsTlv]
            } else {
                Vec::new()
            },
            label: format!("seat {i}: seed {n}"),
            supplied: true,
            seed_fp: false,
        });
        self.used.insert(si);
        self.seed_seat(n, i, None, false);
        Ok(())
    }

    /// (b) with a Fingerprints TLV, (c) without.
    fn bc(&mut self) -> Result<(), Error> {
        for i in 0..self.n {
            if !self.open(i) {
                continue;
            }
            let l = self.letter(i);
            if self.fps && !self.bare_unused(i) {
                // A stray seed fills only in its own whole fill.
                if let Some(si) = self
                    .would_fill(i)
                    .into_iter()
                    .find(|si| !self.strays.contains(si))
                {
                    self.fill_seed(i, si, true)?;
                }
                continue;
            }
            let ls: Vec<usize> = self
                .would_fill(i)
                .into_iter()
                .filter(|si| !self.in_candidates.contains(si))
                .collect();
            match ls[..] {
                [] => {}
                [si] => self.fill_seed(i, si, false)?,
                _ => {
                    if self.verb != SeatVerb::Export {
                        return Err(Error::SharedLetterNoFingerprints {
                            a: self.pos(ls[0]),
                            b: self.pos(ls[1]),
                            letter: letter_char(l),
                        });
                    }
                    let seats: Vec<usize> = (0..self.n)
                        .filter(|&j| self.letter(j) == l && self.open(j))
                        .collect();
                    for j in seats {
                        let mut list = Vec::new();
                        for &si in &ls {
                            list.push(Candidate {
                                label: format!("seed {} ({})", self.pos(si), self.fp(si)),
                                xpub: self.xpub(self.seeds[si], j)?,
                                master_fingerprint: self.fp(si),
                                filler: Filler::Seed(self.pos(si)),
                            });
                        }
                        self.out.candidates.insert(j as u8, list);
                    }
                    self.out.factors.push(Factor {
                        what: format!("letter {}", letter_char(l)),
                        count: ls.len() as u128,
                    });
                    self.in_candidates.extend(ls.iter().copied());
                }
            }
        }
        Ok(())
    }

    /// (e): fingerprint over letter, on a card with a Fingerprints TLV.
    fn e(&mut self) -> Result<(), Error> {
        if !self.fps {
            return Ok(());
        }
        for i in 0..self.n {
            if !self.open(i) {
                continue;
            }
            let l = self.letter(i);
            let Some(si) = self
                .live_seeds()
                .find(|&si| Some(self.fp(si)) == self.seat_fp[i] && self.seeds[si].letter() != l)
            else {
                continue;
            };
            let (n, sl) = (self.pos(si), self.seeds[si].letter());
            if !self.recovery() {
                return Err(Error::FingerprintOverLetter {
                    seat: i as u8,
                    card_letter: letter_char(l),
                    seed: n,
                    seed_letter: letter_char(sl),
                });
            }
            self.fill_seed(i, si, true)?;
            self.out.warnings.push(format!(
                "card letter {} for seat {i}, seed {n} has letter {} and this seat's fingerprint: the card's seat map is wrong for this seat; the seed is used",
                letter_char(l),
                letter_char(sl)
            ));
        }
        Ok(())
    }

    /// A fingerprinted card's seats no seed of their letter matches: the
    /// letter's seeds whose fingerprint is no seat's are candidates in
    /// `export`, counted by fingerprint class; refused elsewhere. A seat a
    /// given seed's fingerprint matches is never one: a seed of its letter
    /// with that fingerprint left it open only as a stray, whose whole fill
    /// takes every seat of its fingerprint (`stray_fills`; review M12
    /// r3-I-1).
    fn fp_candidates(&mut self) -> Result<(), Error> {
        if !self.fps {
            return Ok(());
        }
        let seat_fps: BTreeSet<Fingerprint> = self.seat_fp.iter().flatten().copied().collect();
        let mut open: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        for i in 0..self.n {
            let matched = self.live_seeds().any(|si| {
                self.seeds[si].letter() == self.letter(i) && Some(self.fp(si)) == self.seat_fp[i]
            });
            if self.open(i) && !matched {
                open.entry(self.letter(i)).or_default().push(i);
            }
        }
        for (l, seats) in open {
            let cands: Vec<usize> = self
                .live_seeds()
                .filter(|si| {
                    !self.used.contains(si)
                        && !self.in_candidates.contains(si)
                        && self.seeds[*si].letter() == l
                        && !seat_fps.contains(&self.fp(*si))
                })
                .collect();
            if cands.is_empty() {
                continue;
            }
            // `export` refuses as the other verbs do at the first seat of
            // the letter whose declared fingerprint is not `00000000` (spec
            // §18 item 5); only the `00000000` seats (and a seat declaring
            // none) keep their candidates.
            let declared =
                |i: usize| self.seat_fp[i].is_some_and(|f| f != Fingerprint::from([0u8; 4]));
            if self.verb != SeatVerb::Export {
                return Err(self.no_fingerprint_seed(seats[0], l)?);
            }
            if let Some(&i) = seats.iter().find(|&&i| declared(i)) {
                return Err(self.no_fingerprint_seed(i, l)?);
            }
            let classes: BTreeSet<Option<Fingerprint>> =
                seats.iter().map(|&i| self.seat_fp[i]).collect();
            let (k, n) = (classes.len(), cands.len());
            let count = if n >= k { falling(n, k) } else { falling(k, n) };
            let list: Vec<String> = cands.iter().map(|&si| self.pos(si).to_string()).collect();
            for &i in &seats {
                let mut cs = Vec::new();
                for &si in &cands {
                    cs.push(Candidate {
                        label: format!("seed {} ({})", self.pos(si), self.fp(si)),
                        xpub: self.xpub(self.seeds[si], i)?,
                        master_fingerprint: self.fp(si),
                        filler: Filler::Seed(self.pos(si)),
                    });
                }
                self.out.candidates.insert(i as u8, cs);
                let card_fp = self.seat_fp[i].map(|f| f.to_string()).unwrap_or_default();
                let zero_fp = card_fp == "00000000";
                let tail = if zero_fp {
                    // 00000000 is no seed's fingerprint but the absence of
                    // one: nothing here disproves the seed (errata E53 nit,
                    // journey J7 N-1).
                    ": the card's fingerprint for this seat is 00000000, which only says none is known, so nothing here disproves the seed (the key it gives did not match)".to_owned()
                } else {
                    String::new()
                };
                if zero_fp {
                    self.out.candidate_notes.push(format!(
                        "candidate: seat @{i}, letter {}: the card's fingerprint for this seat is 00000000 (none is known), so no given seed is disproved by it",
                        letter_char(l)
                    ));
                }
                self.out.warnings.push(format!(
                    "seat @{i}, letter {}: no given seed has its fingerprint; {} there as {}{tail}",
                    letter_char(l),
                    if list.len() == 1 {
                        format!("seed {} is tried", list[0])
                    } else {
                        format!("seeds {} are tried", list.join(", "))
                    },
                    if list.len() == 1 {
                        "a candidate"
                    } else {
                        "candidates"
                    }
                ));
            }
            self.out.factors.push(Factor {
                what: format!("letter {}", letter_char(l)),
                count,
            });
            self.in_candidates.extend(cands.iter().copied());
        }
        Ok(())
    }

    /// Each seed that disagrees with a plate (`export`) is one candidate
    /// seating: it fills every seat of its letter it could fill (without a
    /// Fingerprints TLV every seat of the letter, with one the seats of its
    /// fingerprint), a seat the Pubkeys TLV keys excepted, and is never
    /// mixed seat by seat with the plates; the rule's fill is the other
    /// option. One seed fills every seat of its letter, and seats with
    /// equal fingerprints share one seed, so a mixed fill cannot be the
    /// real wallet (the spec thread's default, E46; review M12 r2-I-1 and
    /// m-r2-5). Seats sharing one set of strays are one group, counted
    /// 1 + strays. A seat an undecided plate group holds is left to that
    /// group in every fill, the stray's too, as the hot seat is (review M12
    /// m-r3-1): `--try-seatings` tries the group's plates there, and a
    /// stray's fill never claims a seat a plate pick then overwrites.
    fn stray_fills(&mut self) -> Result<(), Error> {
        let mut groups: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        for si in self.strays.clone() {
            let l = self.seeds[si].letter();
            let fp = self.fp(si);
            let seats: Vec<usize> = (0..self.n)
                .filter(|&j| {
                    let f = self.out.seats[j].as_ref();
                    self.letter(j) == l
                        && (!self.fps || self.seat_fp[j] == Some(fp))
                        && !matches!(f.map(|f| f.filler), Some(Filler::PubkeysTlv))
                        && (f.is_some() || !self.out.candidates.contains_key(&(j as u8)))
                        && !self
                            .out
                            .undecided
                            .iter()
                            .any(|g| g.seats.contains(&(j as u8)))
                })
                .collect();
            match groups.iter_mut().find(|g| g.0 == seats) {
                Some(g) => g.1.push(si),
                None => groups.push((seats, vec![si])),
            }
        }
        for (seats, strays) in groups {
            for &j in &seats {
                let mut list = Vec::with_capacity(strays.len());
                for &si in &strays {
                    list.push(Candidate {
                        label: format!("seed {} ({})", self.pos(si), self.fp(si)),
                        xpub: self.xpub(self.seeds[si], j)?,
                        master_fingerprint: self.fp(si),
                        filler: Filler::Seed(self.pos(si)),
                    });
                }
                self.out.candidates.insert(j as u8, list);
            }
            let group: Vec<u8> = seats.iter().map(|&j| j as u8).collect();
            self.out.factors.push(Factor {
                what: stray_what(&group),
                count: 1 + strays.len() as u128,
            });
        }
        Ok(())
    }

    /// `export`: each given seed (never a derived child) that could fill a
    /// seat an undecided plate group holds (a seat of its letter; with a
    /// Fingerprints TLV, of its fingerprint) is also offered in that group,
    /// for `--try-seatings` (spec §5c "A given seed in an undecided plate
    /// group", *default*, E46): it fills its seats of the group, a plate
    /// whose key equals the one it derives there is dropped, and the
    /// group's other seats take every seating of the plates left. The
    /// group's factor becomes its plate seatings plus, for each such seed,
    /// those seatings ([`GroupSeed::rest`]); seatings that give the same
    /// scripts count once. The seeds of one group are offered one at a
    /// time, never together (E46's recorded limit). A seed set aside (it
    /// derives another key than the card's Pubkeys TLV) is not offered.
    fn group_seeds(&mut self) -> Result<(), Error> {
        if self.verb != SeatVerb::Export || self.out.undecided.is_empty() {
            return Ok(());
        }
        let live: Vec<usize> = self.live_seeds().collect();
        for g in self.out.undecided.clone() {
            let Some(&first) = g.seats.first() else {
                continue;
            };
            for &si in &live {
                let (l, fp) = (self.seeds[si].letter(), self.fp(si));
                let seats: Vec<u8> = g
                    .seats
                    .iter()
                    .copied()
                    .filter(|&j| {
                        let ju = usize::from(j);
                        self.letter(ju) == l && (!self.fps || self.seat_fp[ju] == Some(fp))
                    })
                    .collect();
                if seats.is_empty() {
                    continue;
                }
                let n = self.pos(si);
                self.offered.insert(si);
                self.out.group_seeds.push(GroupSeed {
                    path: g.path.clone(),
                    seats,
                    label: format!("seed {n} ({fp})"),
                    position: n,
                    xpub: self.xpub(self.seeds[si], usize::from(first))?,
                    master_fingerprint: fp,
                    confirmed: self.fps,
                });
            }
        }
        let keys = self.inputs.keys;
        for g in &self.out.undecided {
            let what = format!("plates at {}", plates::show_path(&g.path));
            let count = group_count(g, &self.out.group_seeds, keys, &self.sorted);
            if let Some(f) = self.out.factors.iter_mut().find(|f| f.what == what) {
                f.count = count;
            }
        }
        Ok(())
    }

    /// A key among `keys` at a seat's path, with a fingerprint the card
    /// does not declare for the seat but a given seed has, and the key that
    /// seed derives there: the card's declared fingerprint was mistyped
    /// ([`Error::DeclaredFingerprintMistyped`], as [`Self::no_fingerprint_seed`]
    /// gives it for a plate that carries the declared one).
    fn mistyped_by_seed(&mut self, keys: &[&KeyInput]) -> Result<Option<Error>, Error> {
        let zero = Fingerprint::from([0u8; 4]);
        for key in keys {
            let Some(kf) = key.fingerprint else { continue };
            for i in 0..self.n {
                let Some(declared) = self.seat_fp[i] else {
                    continue;
                };
                if self.paths[i] != key.path || declared == kf || declared == zero {
                    continue;
                }
                let live: Vec<usize> = self.live_seeds().collect();
                for si in live {
                    if self.fp(si) != kf {
                        continue;
                    }
                    let x = self.xpub(self.seeds[si], i)?;
                    if same_key(&x, &key.xpub) {
                        return Ok(Some(Error::DeclaredFingerprintMistyped {
                            seat: i as u8,
                            who: format!("seed {}", self.pos(si)),
                            seed_fp: kf.to_string(),
                            declared: declared.to_string(),
                            plate: String::new(),
                        }));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Seat `i`, of letter `l`, which no given seed of its letter has the
    /// declared fingerprint of: a declared `00000000` decides nothing, and
    /// only a plate carrying it seats the seat (spec §4 step (1), §9 Q38),
    /// which its refusal says (errata E51 "fix-list Minors and Nits";
    /// journey J7 F10).
    ///
    /// Otherwise a given seed of its letter shown to fill no seat
    /// ([`Self::seat_fillers`]) is named, with its fingerprint and the
    /// card's (errata E52 R2-6, journeys J2 N3, J4 N4): the seat's seed
    /// without its passphrase looks the same. No such seed, or no declared
    /// fingerprint for the seat, and the refusal has no tail (errata E52
    /// "Minors M1: review r2 fold", I-1 and N-1).
    fn no_fingerprint_seed(&mut self, i: usize, l: u8) -> Result<Error, Error> {
        if self.seat_fp[i] == Some(Fingerprint::from([0u8; 4])) {
            return Ok(Error::SeatZeroFingerprint {
                seat: i as u8,
                letter: letter_char(l),
            });
        }
        let given = match self.seat_fp[i] {
            None => None,
            Some(_) => {
                let fillers = self.seat_fillers()?;
                self.live_seeds()
                    .find(|si| self.seeds[*si].letter() == l && !fillers.contains(si))
            }
        };
        // A given record or plate at the seat's path carries the declared
        // fingerprint and the seed derives its key: the fingerprint was
        // mistyped, and the seed is right (errata E53 batch N1, review m1;
        // the same text `verify` gives).
        if let (Some(si), Some(declared)) = (given, self.seat_fp[i]) {
            let x = self.xpub(self.seeds[si], i)?;
            if self.inputs.keys.iter().any(|k| {
                k.path == self.paths[i] && k.fingerprint == Some(declared) && same_key(&x, &k.xpub)
            }) {
                return Ok(Error::DeclaredFingerprintMistyped {
                    seat: i as u8,
                    who: format!("seed {}", self.pos(si)),
                    seed_fp: self.fp(si).to_string(),
                    declared: declared.to_string(),
                    plate: String::new(),
                });
            }
        }
        let mint = match given {
            Some(_) => self
                .keys_of_seat(i)
                .first()
                .copied()
                .or_else(|| {
                    // A record (a confirmer) at the seat's path is a key
                    // too: the plate is minted from it.
                    self.inputs
                        .keys
                        .iter()
                        .find(|k| k.path == self.paths[i])
                        .map(|k| k.xpub)
                })
                .map(|x| self.mint_for_xpub(i, &x))
                .unwrap_or_default(),
            None => String::new(),
        };
        Ok(Error::SeatNoFingerprintSeed {
            seat: i as u8,
            letter: letter_char(l),
            seed: given.map_or(0, |si| self.pos(si)),
            seed_fp: given.map(|si| self.fp(si).to_string()).unwrap_or_default(),
            card_fp: self.seat_fp[i].map(|f| f.to_string()).unwrap_or_default(),
            no_passphrase: self.takes_no_passphrase(),
            given: given.is_some_and(|si| self.seeds[si].has_passphrase()),
            mint,
            language: given
                .map(|si| self.seeds[si].language())
                .filter(|l| *l != SeedLanguage::English)
                .map(|l| l.display().to_owned())
                .unwrap_or_default(),
        })
    }

    /// The given seeds that fill a seat, or that cannot be shown to fill
    /// none, so that a refusal never names one as a wrong seed (errata E52
    /// "Minors M1: review r2 fold", I-1):
    ///
    /// - a seed the seating already used, offered as a candidate or in an
    ///   undecided plate group, or keeps as a hot parent (`kin`);
    /// - a seed whose master fingerprint some seat declares (a cold seat by
    ///   fingerprint, spec §5c (b));
    /// - a seed whose xpub at a seat of its letter is that seat's: the
    ///   card's Pubkeys TLV entry, the key the seating gave it, or a given
    ///   plate or record at the seat's path (spec §5c (a0), (a));
    /// - the hot child's parent, or the declared child (spec §5c (d)): its
    ///   child's fingerprint or xpub is the hot seat's, or the hot seat
    ///   declares neither and no plate or fill gives its key, so nothing
    ///   shows the parent wrong.
    ///
    /// A seed that fills only a sibling card's seat is not seen here: the
    /// seating reads one card.
    fn seat_fillers(&mut self) -> Result<BTreeSet<usize>, Error> {
        let mut out: BTreeSet<usize> = self
            .used
            .iter()
            .chain(&self.in_candidates)
            .chain(&self.offered)
            .chain(&self.kin)
            .copied()
            .collect();
        let seat_fps: BTreeSet<Fingerprint> = self.seat_fp.iter().flatten().copied().collect();
        let live: Vec<usize> = self.live_seeds().collect();
        for &si in &live {
            if out.contains(&si) {
                continue;
            }
            if seat_fps.contains(&self.fp(si)) {
                out.insert(si);
                continue;
            }
            let l = self.seeds[si].letter();
            for j in 0..self.n {
                if self.letter(j) != l {
                    continue;
                }
                let x = self.xpub(self.seeds[si], j)?;
                if self.keys_of_seat(j).iter().any(|k| same_key(&x, k)) {
                    out.insert(si);
                    break;
                }
            }
        }
        if let Some(h) = self.hot_seat {
            let known = self.keys_of_seat(h);
            for kid in self.kids()? {
                if kid.declared {
                    out.insert(kid.source);
                    continue;
                }
                let fp = kid.seed.master_fingerprint();
                let fills = if self.seat_fp[h].is_none() && known.is_empty() {
                    true
                } else {
                    let x = self.xpub(&kid.seed, h)?;
                    self.seat_fp[h] == Some(fp) || known.iter().any(|k| same_key(&x, k))
                };
                if fills {
                    out.insert(kid.source);
                }
            }
        }
        Ok(out)
    }

    /// The keys known for seat `j`: the card's Pubkeys TLV entry, the key
    /// the seating gave it so far, and each given plate or record at its
    /// path.
    fn keys_of_seat(&self, j: usize) -> Vec<Xpub> {
        let mut out: Vec<Xpub> = self.card.keyed_xpub(j as u8).into_iter().collect();
        if let Some(f) = self.out.seats.get(j).and_then(Option::as_ref) {
            out.push(f.xpub);
        }
        out.extend(
            self.keys
                .iter()
                .filter(|k| k.path == self.paths[j])
                .map(|k| k.xpub),
        );
        out
    }

    /// The ready `mk encode` command that mints seat `i`'s plate from `key`
    /// (a record or plate at its path): the card's stub, the key's xpub, the
    /// seat's declared fingerprint (`--privacy-preserving` on a card that
    /// declares none) and its path (errata E53 batch N1, M-j).
    fn mint_for(&self, i: usize, key: &KeyInput) -> String {
        self.mint_for_xpub(i, &key.xpub)
    }

    /// [`Seater::mint_for`] from the seat's xpub.
    fn mint_for_xpub(&self, i: usize, xpub: &Xpub) -> String {
        let fp = if self.fps { self.seat_fp[i] } else { None };
        plates::mint_command(xpub, fp, &self.paths[i], &self.stubs.for_seat(i as u8))
    }

    /// For each seat in `missing`, the given plates and records of an earlier
    /// round of it that were set aside: at a path of the seat's own seat
    /// index in another round (the path convention gives seat `s` of round
    /// `r` the last component `32 r + s`, spec §3), or carrying the seat's
    /// declared fingerprint at a path no seat of this card has. One sentence
    /// each (errata E53 batch N1, M-b; journey J7 M-1).
    fn earlier_notes(&self, missing: &[u8]) -> Vec<String> {
        self.earlier_notes_keyed(missing)
            .into_iter()
            .map(|(_, n)| n)
            .collect()
    }

    /// [`Seater::earlier_notes`], each with the index of the key it names.
    fn earlier_notes_keyed(&self, missing: &[u8]) -> Vec<(usize, String)> {
        self.earlier_notes_by_seat(missing)
            .into_iter()
            .map(|(_, ki, n, _)| (ki, n))
            .collect()
    }

    /// [`Seater::earlier_notes_keyed`], each with the seat it names too: a
    /// refusal keeps the first missing seat's notes inside its sentence and
    /// the other seats' after their "missing too" (errata E56 "Nits batch
    /// B"; journey J1 N-1). A note on a key at the seat's own seat index in
    /// another round carries that key's round and the seat's, for the lead
    /// ([`round_lead_text`]).
    fn earlier_notes_by_seat(&self, missing: &[u8]) -> Vec<EarlierNote> {
        let mut out: Vec<EarlierNote> = Vec::new();
        for &i in missing {
            let iu = usize::from(i);
            let own = &self.paths[iu];
            for (ki, k) in self.inputs.keys.iter().enumerate() {
                if self.paths.contains(&k.path) {
                    continue;
                }
                // A record supplies no key in `member` and `address`: the
                // plate is what to give (errata E55 nits; journey J4 N1).
                let give_kind = if k.kind() == "record" && !self.verb.records_are_keys() {
                    "plate (a record only confirms a seed here)".to_owned()
                } else {
                    k.kind().to_owned()
                };
                let (a, b) = (k.path.as_ref(), own.as_ref());
                let round_of = |c: &ChildNumber| match c {
                    ChildNumber::Hardened { index } => Some(*index),
                    ChildNumber::Normal { .. } => None,
                };
                let earlier = a.len() == b.len()
                    && !a.is_empty()
                    && a[..a.len() - 1] == b[..b.len() - 1]
                    && matches!(
                        (round_of(&a[a.len() - 1]), round_of(&b[b.len() - 1])),
                        (Some(x), Some(y)) if x % 32 == y % 32 && x / 32 != y / 32
                    );
                // A key at the build's provisional purpose 499' (a
                // pre-release build's): the seat's path but for its first
                // step, or carrying the seat's declared fingerprint (errata
                // E55 R5-3; journeys r5 J4 M1, J7 M-1).
                let first = |c: &ChildNumber, want: u32| matches!(c, ChildNumber::Hardened { index } if *index == want);
                let same_fp = self.fps
                    && self.seat_fp[iu].is_some_and(|f| {
                        Some(f) == k.fingerprint && f != Fingerprint::from([0u8; 4])
                    });
                // A key at this seat's own path under the other coin type is
                // the other network's: the note `verify` gives, not an earlier
                // set's (errata E56 R6-4; journey J3 N-A). Where other keys
                // sit at the run's network, a rerun would break them (R6-3).
                if plates::other_coin_path(&k.path).as_ref() == Some(own) {
                    let seated = self
                        .inputs
                        .keys
                        .iter()
                        .filter(|o| self.paths.contains(&o.path))
                        .count();
                    let odd = self
                        .inputs
                        .keys
                        .iter()
                        .filter(|o| {
                            plates::other_coin_path(&o.path)
                                .is_some_and(|q| self.paths.contains(&q))
                        })
                        .count();
                    let remedy = if seated > 0 {
                        format!(
                            "{}, and export this seat's key again at {}{}",
                            plates::coin_odd_remedy(self.card.network),
                            plates::show_path(own),
                            if plates::names_both_remedies(self.card.network_given, odd, seated) {
                                plates::coin_rerun_alternative(self.card.network, self.card.rerun)
                            } else {
                                String::new()
                            }
                        )
                    } else {
                        plates::coin_remedy(plates::coin_of(&k.path), self.card.rerun).to_owned()
                    };
                    out.push((
                        i,
                        ki,
                        format!(
                            "{} at {} is this seat's path {remedy}",
                            k.label(),
                            plates::show_path(&k.path)
                        ),
                        None,
                    ));
                } else if a.len() == b.len()
                    && !a.is_empty()
                    && first(&a[0], crate::layout::PRE_RELEASE_PURPOSE)
                    && first(&b[0], crate::layout::PURPOSE_NUMBER)
                    && (a[1..] == b[1..] || same_fp)
                {
                    let (kind, give) = if k.kind() == "plate" {
                        (
                            "plate",
                            format!(
                                "re-mint it with the `mk encode` line `mr create` prints for this seat ({}), and give that plate",
                                plates::show_path(own)
                            ),
                        )
                    } else if self.verb.records_are_keys() {
                        (
                            "record",
                            format!(
                                "export the key again at {} and give that record",
                                plates::show_path(own)
                            ),
                        )
                    } else {
                        // A record supplies no key in `member` and `address`
                        // (errata E56 R6-13; journey J4 M1).
                        (
                            "record",
                            format!(
                                "re-mint this seat's plate with the `mk encode` line `mr create` prints for this seat ({}), and give that plate (a record only confirms a seed here)",
                                plates::show_path(own)
                            ),
                        )
                    };
                    // Only the fingerprint is the seat's when the path is not
                    // (review r1 M3 (b)).
                    let whose = if a[1..] == b[1..] {
                        format!("its path {} is seat @{i}'s", plates::show_path(&k.path))
                    } else {
                        format!(
                            "it carries seat @{i}'s fingerprint at {}",
                            plates::show_path(&k.path)
                        )
                    };
                    out.push((i, ki, format!(
                        "{} is a {kind} of a pre-release build (purpose {}'): {whose}, but this release's paths begin {}'; {give}",
                        k.label(),
                        crate::layout::PRE_RELEASE_PURPOSE,
                        crate::layout::PURPOSE_NUMBER
                    ), None));
                } else if earlier {
                    let (x, y) = (
                        round_of(&a[a.len() - 1]).unwrap_or(0),
                        round_of(&b[b.len() - 1]).unwrap_or(0),
                    );
                    // A key of a round above this seat's is a later set's.
                    let set = if x / 32 < y / 32 {
                        "an earlier"
                    } else {
                        "a later"
                    };
                    out.push((i, ki, format!(
                        "{} is a {} of {set} set: its path {} is seat @{i}'s in round {}, and this card's seat @{i} is at round {} ({}); give this set's {}",
                        k.label(),
                        k.kind(),
                        plates::show_path(&k.path),
                        x / 32,
                        y / 32,
                        plates::show_path(own),
                        give_kind
                    ), Some((x / 32, y / 32))));
                } else if self.fps
                    && self.seat_fp[iu].is_some_and(|f| {
                        Some(f) == k.fingerprint && f != Fingerprint::from([0u8; 4])
                    })
                {
                    out.push((i, ki, format!(
                        "{} carries seat @{i}'s fingerprint {}, but its path {} is none of this card's: another key of that seed, perhaps a {} of an earlier set; give this set's {}",
                        k.label(),
                        k.fingerprint.map(|f| f.to_string()).unwrap_or_default(),
                        plates::show_path(&k.path),
                        k.kind(),
                        give_kind
                    ), None));
                }
            }
        }
        out
    }

    /// The notes on keys at a missing seat's own seat index in another
    /// round, for the lead ([`round_lead_text`]).
    fn round_notes(&self, notes: &[EarlierNote]) -> Vec<RoundNote> {
        notes
            .iter()
            .filter_map(|(seat, ki, _, r)| {
                let k = &self.inputs.keys[*ki];
                r.map(|rounds| RoundNote {
                    seat: *seat,
                    key: *ki,
                    label: k.label(),
                    plate: k.kind() == "plate",
                    rounds,
                })
            })
            .collect()
    }

    /// The clause a seed that disagrees with the plate filling its seat
    /// gets where the seed would sign: `member --for-spend`, and `export`
    /// (errata E56 "Nits batch B"; journey J7 N-2; spec section 18 item 7
    /// (e): `export` takes the passphrase flags, so it has `member`'s text).
    fn signs_nothing(&self, n: usize) -> String {
        match self.verb {
            SeatVerb::ForSpend | SeatVerb::Export => {
                format!("; seed {n} signs nothing here: a wrong seed or a wrong passphrase?")
            }
            _ => String::new(),
        }
    }

    /// `verify`, `export`, `member` and `address` (and `member
    /// --for-spend`), whose refusals of a seed end in the clause that names
    /// the seed words and its passphrase (spec §18 item 4; errata E52 R2-7,
    /// E107).
    fn takes_no_passphrase(&self) -> bool {
        matches!(
            self.verb,
            SeatVerb::Verify
                | SeatVerb::Export
                | SeatVerb::Member
                | SeatVerb::Address
                | SeatVerb::ForSpend
        )
    }

    fn finish(&mut self) -> Result<(), Error> {
        // Records confirm the seats seeds fill (spec §2 r19 I2). A record
        // of such a seat's key that carries another fingerprint than the
        // card declares for it is the keyed seat's case too: it is warned of
        // as `fingerprint_differs` does (whole-diff-mr-JF7-importants-r1-
        // fold-r2 N1).
        let mut differs: Vec<(u8, &'i KeyInput)> = Vec::new();
        for r in &self.confirmers {
            for (i, f) in self.out.seats.iter_mut().enumerate() {
                if let Some(f) = f {
                    if self.paths[i] == r.path
                        && matches!(f.filler, Filler::Seed(_) | Filler::Child { .. })
                        && same_key(&f.xpub, &r.xpub)
                    {
                        f.confirmations.push(Confirmation::Record(r.position));
                        differs.push((i as u8, *r));
                    }
                }
            }
        }
        for (i, r) in differs {
            self.fingerprint_differs(i, r)?;
        }
        // A record at a seat a seed fills, with that seed's fingerprint and
        // another xpub, confirms nothing: `verify`, which reads it as a key,
        // refuses it ("have the same master fingerprint but give different
        // keys"), and `member` and `address` refuse it the same way rather
        // than pass it in silence (whole-round review r1 A N-4; the foreign
        // fingerprint's case is `fingerprint_differs` above). A record that
        // confirms some seat is that seat's.
        if !self.recovery() {
            for r in &self.confirmers {
                let pos = r.position;
                if self
                    .out
                    .seats
                    .iter()
                    .flatten()
                    .any(|f| f.confirmations.contains(&Confirmation::Record(pos)))
                {
                    continue;
                }
                for (i, f) in self.out.seats.iter().enumerate() {
                    let Some(f) = f else { continue };
                    let Filler::Seed(n) = f.filler else { continue };
                    let Some(fp) = r.fingerprint.filter(|fp| f.master_fingerprint == Some(*fp))
                    else {
                        continue;
                    };
                    if self.paths[i] == r.path && !same_key(&f.xpub, &r.xpub) {
                        return Err(Error::SeedPlateDisagree {
                            seat: i as u8,
                            seed: n,
                            kind: r.kind(),
                            plate: pos,
                            no_passphrase: self.takes_no_passphrase(),
                            given: self.seed_given_passphrase(n),
                            same_fp: Some((fp.to_string(), plates::show_path(&self.paths[i]))),
                            fp_differs: None,
                        });
                    }
                }
            }
        }
        self.records_against_fills()?;
        // A record left alone at every keyed seat's path it sits at, that
        // confirms no seed's seat either, touched nothing: `verify` says
        // "no seat of this card" of it, and so do `member` and `address`
        // (review r1 M1; errata E57). A record that is the key some seat
        // at its path is filled with is that seat's (re-check r1 M1).
        let confirmers = self.confirmers.clone();
        for r in confirmers {
            let pos = r.position;
            if !self.skipped_records.contains(&pos) || self.met_records.contains(&pos) {
                continue;
            }
            if self
                .out
                .seats
                .iter()
                .flatten()
                .any(|f| f.confirmations.contains(&Confirmation::Record(pos)))
            {
                continue;
            }
            // The key some seat at its path is filled with is that seat's:
            // another fingerprint than the card declares for it is warned
            // of as a keyed seat's record would be.
            let seat = (0..self.out.seats.len()).find(|&i| {
                self.paths[i] == r.path
                    && self.out.seats[i]
                        .as_ref()
                        .is_some_and(|f| same_key(&f.xpub, &r.xpub))
            });
            if let Some(i) = seat {
                self.fingerprint_differs(i as u8, r)?;
                continue;
            }
            let line = format!(
                "{} at {}: no seat of this card",
                r.kind(),
                plates::show_path(&r.path)
            );
            if !self.out.set_aside.contains(&line) {
                self.out.set_aside.push(line);
            }
        }
        if self.inputs.witness {
            for f in self.out.seats.iter_mut().flatten() {
                if !f.confirmations.contains(&Confirmation::Witness) {
                    f.confirmations.push(Confirmation::Witness);
                }
            }
        }
        let mut extras = Vec::new();
        for si in 0..self.seeds.len() {
            if !self.used.contains(&si)
                && !self.in_candidates.contains(&si)
                && !self.kin.contains(&si)
                && !self.offered.contains(&si)
            {
                self.out.extra_seeds.insert(self.pos(si));
                extras.push(si);
            }
        }
        self.every_seed_lines()?;
        // By seed, then seat (review JF r1 N1).
        self.out.seed_seats.sort_by_key(|s| (s.seed, s.seat));
        self.untied();
        self.extra_seeds(&extras)?;
        // The seats a plate or record fixed in the seating decided are
        // carried by the descriptor under the seed's own fingerprint (errata
        // E53 batch N1, review m2).
        for (&i, &fp) in &self.fp_seed {
            if let Some(Some(f)) = self.out.seats.get_mut(i) {
                f.master_fingerprint = Some(fp);
                f.seed_fp = true;
            }
        }
        // A seed that disproves the card's declared fingerprint of a seat a
        // plate fills carries its own, which the seat's warning says: the
        // earlier "the card's fingerprint is used" would contradict it
        // (errata E54 R4-9 (b)).
        let overridden: Vec<usize> = self.fp_seed.keys().copied().collect();
        for i in overridden {
            let head = format!("seat {i}: ");
            self.out.warnings.retain(|w| {
                !(w.starts_with(&head) && w.ends_with("the card's fingerprint is used"))
            });
        }
        let missing = self.out.missing();
        // A key an earlier-round note names is not also "no seat of this
        // card" (errata E55 nits; journey J7 N-1).
        // (`verify` keeps its set-aside lines: it prints them on a refusal,
        // errata E54 J7 M-1; but for a key at a seat's path under the other
        // coin type, which the seat's note names, below.)
        // A key at an empty seat's path under the other coin type: its
        // set-aside line is folded into that seat's note, which names it
        // (spec §7 `--network`, spec PR 63 (9)(a); journeys r7 J3 §5), in
        // every verb.
        let missing_paths: Vec<DerivationPath> = missing
            .iter()
            .map(|&i| self.paths[usize::from(i)].clone())
            .collect();
        let other_net = |k: &KeyInput| {
            plates::other_coin_path(&k.path).is_some_and(|q| missing_paths.contains(&q))
        };
        let named: Vec<usize> = self
            .earlier_notes_keyed(&missing)
            .into_iter()
            .map(|(ki, _)| ki)
            .filter(|&ki| self.verb != SeatVerb::Verify || other_net(&self.inputs.keys[ki]))
            .collect();
        for ki in named {
            let k = &self.inputs.keys[ki];
            let generic = format!(
                "{} at {}: no seat of this card",
                k.kind(),
                plates::show_path(&k.path)
            );
            // With its pre-release tail, if any (review JF5 minors r1 N4).
            let all: Vec<Slot> = (0..self.n)
                .map(|i| Slot {
                    seat: i as u8,
                    path: self.paths[i].clone(),
                    fingerprint: self.seat_fp[i],
                })
                .collect();
            let tailed = format!("{generic}{}", plates::pre_release_tail(k, &all));
            let network = format!("{generic} with `--network ");
            let folded = other_net(k);
            self.out
                .set_aside
                .retain(|l| *l != generic && *l != tailed && !(folded && l.starts_with(&network)));
        }
        let by_seat = self.earlier_notes_by_seat(&missing);
        let round_notes = self.round_notes(&by_seat);
        let lead = round_lead_text(
            &missing,
            self.out.hot.as_ref().map(|(s, _)| *s),
            &round_notes,
            self.verb.records_are_keys(),
        );
        if self.hands_out() {
            if let Some((&i, rest)) = missing.split_first() {
                // A record at the seat's path confirms and never supplies
                // (errata E51 "fix-list Minors and Nits").
                let record = self
                    .confirmers
                    .iter()
                    .find(|r| r.path == self.paths[usize::from(i)]);
                let mint = match record {
                    Some(r) => self.mint_for(usize::from(i), r),
                    None => String::new(),
                };
                return Err(Error::SeatMissing {
                    seat: i,
                    letter: letter_char(self.letter(usize::from(i))),
                    record: record.map(|r| r.position),
                    also: rest
                        .iter()
                        .map(|&j| (j, letter_char(self.letter(usize::from(j)))))
                        .collect(),
                    notes: by_seat
                        .iter()
                        .filter(|(s, _, _, _)| *s == i)
                        .map(|(_, _, n, _)| n.clone())
                        .chain(seed_plate_notes(
                            &self.out.seed_seats,
                            i,
                            letter_char(self.letter(usize::from(i))),
                        ))
                        .chain(
                            self.out
                                .hot_parent_note
                                .iter()
                                .filter(|(s, _)| *s == i)
                                .map(|(_, n)| n.clone()),
                        )
                        .collect(),
                    also_notes: Box::new(
                        by_seat
                            .iter()
                            .filter(|(s, _, _, _)| *s != i)
                            .map(|(_, _, n, _)| n.clone())
                            .collect(),
                    ),
                    mint: mint.into(),
                    hot: self.out.hot_text(i).into(),
                    lead: lead.into(),
                });
            }
        } else {
            for &i in &missing {
                self.out.warnings.push(format!(
                    "seat @{i}, letter {}: missing",
                    letter_char(self.letter(usize::from(i)))
                ));
            }
            // A key of another round of a missing seat is named wherever
            // the seat is later refused or warned of (errata E54 R4-5).
            let notes = self.earlier_notes(&missing);
            self.out.warnings.extend(notes.iter().cloned());
            self.out.earlier_notes = notes;
            self.out.earlier_note_seats = by_seat.iter().map(|(s, _, _, _)| *s).collect();
            // The later refusal computes its lead from its own missing seats
            // (review JF6 s55 r1 C M-3, D M-1: `--for-spend`'s bindings may
            // fill a seat after this).
            self.out.round_notes = round_notes;
            self.out.records_are_keys = self.verb.records_are_keys();
        }
        if matches!(
            self.verb,
            SeatVerb::Member | SeatVerb::Address | SeatVerb::ForSpend
        ) {
            if let Some(checks) = self.inputs.seat_checks {
                self.out.confirm_by_values(checks);
            }
            let unconfirmed: Vec<String> = self
                .out
                .seats
                .iter()
                .enumerate()
                .filter_map(|(i, f)| {
                    let f = f.as_ref()?;
                    (matches!(f.filler, Filler::Seed(_) | Filler::Child { .. })
                        && !f.confirmed()
                        && !self.out.unused.contains(&(i as u8)))
                    .then(|| format!("@{i}"))
                })
                .collect();
            if !unconfirmed.is_empty() {
                // `--for-spend` never refuses (spec §7 `member`): it warns as
                // `address` does, in its own words (errata E56 "Nits batch
                // B"; journey J4 N1).
                let spend = self.verb == SeatVerb::ForSpend;
                if !spend && !self.inputs.accept_unconfirmed {
                    // With an untied seat too, one refusal prints the
                    // untied lines first, then this text (the verb joins
                    // them after the `--seat-check` values are applied).
                    if !self.out.untied.is_empty() {
                        self.out.deferred_unconfirmed = Some(unconfirmed.join(", "));
                        return Ok(());
                    }
                    return Err(Error::SeatsUnconfirmed {
                        seats: unconfirmed.join(", "),
                    });
                }
                self.out.warnings.push(unconfirmed_seeds_warning(
                    spend,
                    self.card.network,
                    &self.passphrase_positions(),
                ));
            }
        }
        Ok(())
    }

    /// Each record that only confirms (`member`, `address`) against what fills
    /// the seats at its path, also where the card declares no fingerprint: one
    /// that is the key of none of them, or that gives the key another master
    /// fingerprint, disproves the seed or plate there (or the reverse).
    /// Refused, with or without the consent for unconfirmed seeds (`member
    /// --for-spend` takes no record). A path with a seat nothing fills is
    /// left to that seat's own refusal, and one whose seats the card keys to
    /// (a0).
    fn records_against_fills(&mut self) -> Result<(), Error> {
        let known = |f: &Fingerprint| *f != Fingerprint::from([0u8; 4]);
        for r in self.confirmers.clone() {
            let at: Vec<usize> = (0..self.n)
                .filter(|&i| self.paths[i] == r.path && !self.out.unused.contains(&(i as u8)))
                .collect();
            let fills: Vec<(usize, SeatFill)> = at
                .iter()
                .filter_map(|&i| self.out.seats[i].clone().map(|f| (i, f)))
                .collect();
            if fills.len() < at.len() || fills.iter().all(|(_, f)| f.filler == Filler::PubkeysTlv) {
                continue;
            }
            let k = r.label();
            let same: Vec<&(usize, SeatFill)> = fills
                .iter()
                .filter(|(_, f)| same_key(&f.xpub, &r.xpub))
                .collect();
            if same.is_empty() {
                let foreign = format!("if {k} is not of this wallet, leave it out");
                let (head, check) = match fills.as_slice() {
                    [(i, f)] => {
                        let (who, seed) = match f.filler {
                            Filler::Seed(n) => (format!("seed {n}"), Some(n)),
                            Filler::Child { parent, .. } => (self.child_text(parent), Some(parent)),
                            _ => (self.filler_label(f), None),
                        };
                        let head = format!("seat {i}: {who} and {k} give different keys: ");
                        match seed {
                            Some(n) => (
                                format!("{head}a wrong record, a wrong seed or a wrong passphrase"),
                                format!(
                                    "check the seed words and its passphrase ({}), or, {foreign}",
                                    if self.seed_given_passphrase(n) {
                                        "a passphrase was given"
                                    } else {
                                        "no passphrase was given"
                                    }
                                ),
                            ),
                            None => (format!("{head}a wrong plate or a wrong record"), foreign),
                        }
                    }
                    _ => (
                        format!(
                            "{k} is the key of none of the seats {} at its path: a wrong record, a wrong seed or a wrong passphrase",
                            at.iter()
                                .map(|i| format!("@{i}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        format!(
                            "check the words and the passphrase of each seed given for them, or, {foreign}"
                        ),
                    ),
                };
                return Err(Self::disproved(&head, &check));
            }
            // A fingerprint the card declares was compared before
            // (`fingerprint_differs`).
            let Some(fp) = r.fingerprint.filter(known) else {
                continue;
            };
            if same.iter().any(|(i, f)| {
                self.seat_fp[*i].is_some_and(|c| known(&c))
                    || f.master_fingerprint.is_none_or(|m| !known(&m) || m == fp)
            }) {
                continue;
            }
            let (i, f) = same[0].clone();
            let mine = f.master_fingerprint.expect("known above");
            match f.filler {
                Filler::Seed(n) => {
                    self.declared_fp_check(i, &format!("seed {n}"), mine, Some(fp), Some(r))?;
                }
                Filler::Child { parent, .. } => {
                    let who = self.child_text(parent);
                    self.declared_fp_check(i, &who, mine, Some(fp), Some(r))?;
                }
                _ => {
                    let who = self.filler_label(&f);
                    return Err(Self::disproved(
                        &format!(
                            "seat {i}: {who} and {k} give one key with different master fingerprints ({mine} and {fp}): one of them was mistyped, and signers match keys by master fingerprint"
                        ),
                        &format!(
                            "read the fingerprint on the signer that holds this key, then mint the plate again or give {k} with the right one"
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// What fills a seat, as "plate 1", or the card's own xpub.
    fn filler_label(&self, f: &SeatFill) -> String {
        match f.filler {
            Filler::Key(p) => self
                .inputs
                .keys
                .iter()
                .find(|k| k.position == p)
                .map_or_else(|| format!("key {p}"), KeyInput::label),
            _ => "the card".to_owned(),
        }
    }

    /// [`Error::RecordDisproves`]: `head`, what differs, and `check`, what
    /// to do.
    fn disproved(head: &str, check: &str) -> Error {
        Error::RecordDisproves {
            text: format!("{head}, so nothing is given out; {check}"),
        }
    }

    /// The seats nothing on the card ties to this wallet
    /// ([`Seating::retie`]; spec §5c, journeys r6 R6-1).
    fn untied(&mut self) {
        let card = self.card;
        self.out.retie(card, &BTreeSet::new());
    }

    /// The refusal of seed `si` when it derives a filled seat's key and the
    /// card gives that seat another letter; `others` leaves out the seats of
    /// the seed's own letter. At a seat a plate or record filled, on a path
    /// that a seat of the seed's letter shares, the plate or record may be
    /// that seat's (errata E152).
    fn letter_not_seat(&self, si: usize, others: bool) -> Result<Option<Error>, Error> {
        let l = self.seeds[si].letter();
        for i in 0..self.n {
            if others && self.letter(i) == l {
                continue;
            }
            let of = (0..self.n)
                .find(|&j| j != i && self.letter(j) == l && self.paths[j] == self.paths[i]);
            let mut known: Vec<Xpub> = self.out.seats[i].iter().map(|f| f.xpub).collect();
            // A device record at the seat's path confirms and never
            // supplies in `member` and `address`, yet a seed that
            // derives its key shows the card's seat map wrong for that
            // seat, as `verify` says it (errata E53 batch N1, M-d;
            // journey J4 M2). At a path that a seat of the seed's letter
            // shares, the record is that seat's own.
            known.extend(
                self.confirmers
                    .iter()
                    .filter(|r| r.path == self.paths[i] && !(others && of.is_some()))
                    .map(|r| r.xpub),
            );
            if known.is_empty() {
                continue;
            }
            let mine = self.xpub(self.seeds[si], i)?;
            if !known.iter().any(|x| same_key(&mine, x)) {
                continue;
            }
            let keyed = self.card.keyed_xpub(i as u8).is_some();
            return Ok(Some(Error::SeedLetterNotSeat {
                seed: self.pos(si),
                letter: letter_char(l),
                fingerprint: self.fp(si).to_string(),
                seat: i as u8,
                card_letter: letter_char(self.letter(i)),
                of: of.filter(|_| !keyed).map(|j| j as u8),
            }));
        }
        Ok(None)
    }

    /// The given seeds that fill no seat and agree with none (errata E50;
    /// spec §5c precedence (a), §7 `verify`: "It fails when a seed does not
    /// derive the plate's or record's xpub for a seat it fills"), in this
    /// order:
    ///
    /// 1. one that derives a filled seat's key: the card's seat map gone
    ///    wrong ([`Error::SeedLetterNotSeat`]);
    /// 2. one of the hot entry's parent letter: a wrong parent or a wrong
    ///    passphrase ([`Error::SeedNotHotParent`]; spec §5c "The parent's
    ///    letter must name one seed on the card", review JF r1 I1), never
    ///    exempt below;
    /// 3. one of a seat's letter: a wrong seed or a wrong passphrase
    ///    ([`Error::SeedFillsNoSeat`]);
    /// 4. one of a letter no seat uses: [`Seater::other_letter_seed`] (E50
    ///    reading 2, option A, the owner's ruling of 2026-10-01).
    ///
    /// `verify`, `member` and `address` refuse 1 to 3; `export` and `member
    /// --for-spend` warn and keep the seed (`export` derives `held` accounts
    /// and child discovery from it). Then [`Seater::no_seed_checked`]. A
    /// seed set aside (its own set-aside line, L6201) or already warned of
    /// as disagreeing with a plate is not named again. Before them, in the
    /// three verbs that refuse: any given seed, whatever it fills, against
    /// the seats of the other letters, for 1.
    fn extra_seeds(&mut self, extras: &[usize]) -> Result<(), Error> {
        if self.verb == SeatVerb::Decode
            || self.verb == SeatVerb::Create
            || self.verb == SeatVerb::Upgrade
        {
            return Ok(());
        }
        // A seed that fills or confirms the seat of its letter, or was set
        // aside, can derive the key of a seat of another letter as well
        // (errata E152).
        if self.hands_out() {
            for si in 0..self.seeds.len() {
                if let Some(e) = self.letter_not_seat(si, true)? {
                    return Err(e);
                }
            }
        }
        for &si in extras {
            if self.aside.contains(&si) || self.disagreed.contains(&si) {
                continue;
            }
            if let Some(i) = self.own_letter_seat(si)? {
                self.used.insert(si);
                if let Some(f) = self.out.seats[i].clone() {
                    let with = self.agree_text(&f.filler);
                    self.seed_seat(self.pos(si), i, Some(with), false);
                }
                continue;
            }
            let (n, l, f) = (
                self.pos(si),
                self.seeds[si].letter(),
                self.fp(si).to_string(),
            );
            if let Some(e) = self.letter_not_seat(si, false)? {
                if self.hands_out() {
                    return Err(e);
                }
                self.out.warnings.push(e.to_string());
                continue;
            }
            // A hot child declared with `export --child` is not derived from
            // a parent, so a parent-letter seed is then only an extra seed.
            if let Some(h) = self
                .card
                .hot
                .filter(|h| h.parent == l && self.inputs.child.is_none())
            {
                let e = Error::SeedNotHotParent {
                    seed: n,
                    letter: letter_char(l),
                    fingerprint: f,
                    given: self.seed_given_passphrase(n),
                    child: format!("{}/{}", h.length.words(), h.index),
                };
                if self.hands_out() {
                    return Err(e);
                }
                // `export` and `member --for-spend` keep the seed: the
                // warning names the cause only.
                // Said once per seed (errata E52 R2-48): the warning that
                // names the child's letter, given when the hot child was
                // derived, already says it.
                let said = format!(
                    "seed {n} has letter {} but its child ",
                    letter_char(h.parent)
                );
                if !self.out.warnings.iter().any(|w| w.starts_with(&said)) {
                    self.out.warnings.push(format!(
                        "seed {n} (letter {lc}, fp {f}) has the hot entry's parent letter, but its child {}/{} gives no seat's key: a wrong parent or a wrong passphrase?",
                        h.length.words(),
                        h.index,
                        lc = letter_char(l),
                        f = self.fp(si)
                    ));
                }
                continue;
            }
            if self.card.letters.contains(&l) {
                match self.verb {
                    SeatVerb::Export => self.out.warnings.push(format!(
                        "seed {n} (letter {}, fp {f}) derives no seat's key: a wrong seed or a wrong passphrase?",
                        letter_char(l)
                    )),
                    SeatVerb::ForSpend => self.out.warnings.push(format!(
                        "seed {n} (letter {}, fp {f}) derives no seat's key: it signs nothing here; a wrong seed or a wrong passphrase?",
                        letter_char(l)
                    )),
                    _ => {
                        return Err(Error::SeedFillsNoSeat {
                            seed: n,
                            letter: letter_char(l),
                            fingerprint: f,
                            sibling: true,
                            given: self.seed_given_passphrase(n),
                            seat: None,
                        });
                    }
                }
                continue;
            }
            self.other_letter_seed(n, l, &f)?;
        }
        self.no_seed_checked()
    }

    /// E50 reading 2, **option A** (the owner's ruling of 2026-10-01;
    /// option B, not built, would refuse here in `verify`, `member` and
    /// `address` and drop [`Seater::no_seed_checked`]): a given seed of a letter no seat of
    /// this card uses, not the hot entry's parent's, is never refused. One
    /// the bundle list names by letter (a Lightning seed, a cheap-wallet
    /// child entry's parent or child) fills no seat by design: printed
    /// outside `export`, which notes the letter itself. Any other (a
    /// sibling card's seed, a seed for `held`) is warned of in every verb.
    fn other_letter_seed(&mut self, n: usize, l: u8, f: &str) -> Result<(), Error> {
        let lc = letter_char(l);
        if self.card.named.contains(&l) {
            if self.verb != SeatVerb::Export {
                self.out.warnings.push(format!(
                    "seed {n} (letter {lc}, fp {f}) fills no seat: the bundle list names letter {lc}; no seat of this card checks this seed"
                ));
            }
            return Ok(());
        }
        // On a card without fingerprints a seat nothing fills, with a letter
        // other than this seed's, may be the seed's own: the card's letter
        // for it is wrong (errata E54 R4-12; journey J4 M4).
        let left: Vec<String> = if self.fps {
            Vec::new()
        } else {
            (0..self.n)
                .filter(|&i| self.out.seats[i].is_none() && self.letter(i) != l)
                .map(|i| format!("seat @{i} ({})", letter_char(self.letter(i))))
                .collect()
        };
        let tail = match left.as_slice() {
            [] => String::new(),
            [one] => format!(
                "; or the card's letter for {one} is wrong: give that seat's device record beside the seed (`--keys`), and the seat-map text follows"
            ),
            many => format!(
                "; or the card's letter for one of {} is wrong: give that seat's device record beside the seed (`--keys`), and the seat-map text follows",
                many.join(", ")
            ),
        };
        self.out.warnings.push(format!(
            "seed {n} (letter {lc}, fp {f}) fills no seat of this card: not checked here; verify it with its own card{tail}"
        ));
        Ok(())
    }

    /// E50 reading 2, option A: `verify`, `member` and `address` refuse a
    /// run whose given seeds include one the bundle list does not name, when
    /// no given seed fills a seat or agrees with what fills it
    /// ([`Error::NoSeedChecked`]): such a run checks no seed at all.
    fn no_seed_checked(&self) -> Result<(), Error> {
        if !self.hands_out() || !self.used.is_empty() {
            return Ok(());
        }
        let unnamed = self.seeds.iter().any(|s| {
            let l = s.letter();
            self.card.letters.contains(&l)
                || !self.card.named.contains(&l)
                || self.card.hot.is_some_and(|h| h.parent == l)
        });
        if unnamed {
            return Err(Error::NoSeedChecked);
        }
        Ok(())
    }

    /// The filled seat of seed `si`'s own letter whose key it derives, when
    /// it derives no filled seat's of another letter: the card's seat map is
    /// right there. A seat that the card keys and declares `00000000` for is
    /// filled by no seed, and its own seed comes to [`Seater::extra_seeds`]
    /// (errata E136).
    fn own_letter_seat(&self, si: usize) -> Result<Option<usize>, Error> {
        let mut own = None;
        for i in 0..self.n {
            let Some(fill) = &self.out.seats[i] else {
                continue;
            };
            if !same_key(&self.xpub(self.seeds[si], i)?, &fill.xpub) {
                continue;
            }
            if self.letter(i) != self.seeds[si].letter() {
                return Ok(None);
            }
            own = own.or(Some(i));
        }
        Ok(own)
    }
}

/// A key `create` or `upgrade` was given for a seat (a record or a plate,
/// bound and translated to stored numbering).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSeat {
    /// Its origin path.
    pub path: DerivationPath,
    /// Its xpub.
    pub xpub: Xpub,
    /// Its origin fingerprint, when the record or plate carries one.
    pub fingerprint: Option<Fingerprint>,
    /// The typed `@j` of the seat (for the texts).
    pub typed: u32,
}

/// `create`'s and `upgrade`'s letter inputs. Its `Debug` shows which seats
/// have a `--word1`, not the words (the M10a fold, CD n-3).
#[derive(Clone, Default)]
pub struct LetterInputs<'a> {
    /// `--seeds`.
    pub seeds: Option<&'a SeedSet>,
    /// `--seat-map <letters>`, per stored seat.
    pub seat_map: Option<Vec<u8>>,
    /// `--word1 @j=<word>`, by stored seat.
    pub word1: BTreeMap<u8, String>,
    /// `--accept-typed-letter @j`, by stored seat.
    pub accept_typed: BTreeSet<u8>,
    /// Whether the card will carry the Fingerprints TLV (not
    /// `--no-fingerprints`).
    pub fingerprints: bool,
    /// `upgrade` rather than `create`.
    pub upgrade: bool,
    /// `upgrade`: the stored seats whose fingerprint is the one the md1
    /// declares (its Fingerprints TLV), for the letter refusal's `upgrade`
    /// form (spec §5c; spec fold "Seat advice simplified").
    pub md1_declared: BTreeSet<u8>,
    /// `upgrade`: the stored seats whose xpub the md1 carries (its Pubkeys
    /// TLV), which `upgrade` keeps (errata E52, review r1 fold M-1).
    pub md1_keyed: BTreeSet<u8>,
    /// The network.
    pub network: Network,
    /// The letters whose seeds are held only by heir kits whose card is
    /// sealed or with an executor (spec §5c *Heir card modes*): an
    /// unconfirmed seat of such a letter names the seat-line check.
    pub seat_line_letters: BTreeSet<u8>,
    /// The seats whose letter a hot child's public record gives (spec §5c,
    /// §9 Q43: the record's word-1 letter in place of the derived
    /// child's), by stored seat: the hot seat of a record run.
    pub record_letters: BTreeMap<u8, u8>,
    /// A seat left out of every check: the hot seat in a record run's
    /// pre-pass over the other seats (spec §5c *The parent's fingerprint*,
    /// spec PR 47: the seat-map refusals among seats that are not a hot
    /// seat run before the parent's-fingerprint check).
    pub skip_seat: Option<u8>,
    /// A chain run's kept seats (J1 plan D-AS5; plan review r1 STOP 2): the
    /// stored seats whose letter a card given to the run fixes
    /// (`ChainRun.kept_letters`). The typed-letter rule skips them: no
    /// "typed, not checked" line, no refusal, no consent. Empty on every
    /// other run.
    pub chain_kept: BTreeSet<u8>,
}

impl std::fmt::Debug for LetterInputs<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LetterInputs")
            .field("seeds", &self.seeds)
            .field("seat_map", &self.seat_map)
            .field("word1", &self.word1.keys().collect::<Vec<_>>())
            .field("accept_typed", &self.accept_typed)
            .field("fingerprints", &self.fingerprints)
            .field("upgrade", &self.upgrade)
            .field("md1_keyed", &self.md1_keyed)
            .field("network", &self.network)
            .field("seat_line_letters", &self.seat_line_letters)
            .field("record_letters", &self.record_letters)
            .field("skip_seat", &self.skip_seat)
            .field("chain_kept", &self.chain_kept)
            .finish()
    }
}

/// The letters and fingerprints `create` or `upgrade` writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateLetters {
    /// Each seat's letter.
    pub letters: Vec<u8>,
    /// Each seat's master fingerprint, when known.
    pub fingerprints: Vec<Option<Fingerprint>>,
    /// The prints ("seat map unverified", the typed-letter lines, the
    /// shared-letter lines).
    pub prints: Vec<String>,
    /// Each seat whose key record or plate declared `00000000` and whose
    /// key a given seed derives: that seed's position and master
    /// fingerprint, which [`CreateLetters::fingerprints`] holds in place of
    /// `00000000` (spec §2, journeys r4 J7). The caller prints the
    /// replacement, never for an md1's declared `00000000` or the hot seat.
    /// A root's child (in a `--root` run it enters the seed set, spec §7
    /// `create` *Root mode: keys*) has no `--seeds` position: position 0,
    /// which the caller prints as "root \<n>'s child \<L>'s".
    pub zero_replaced: Vec<Option<(usize, Fingerprint)>>,
    /// The warnings: a declared master fingerprint the seed that derives
    /// the seat's key replaced (errata E53 R3-2, journey J1 N10).
    pub warnings: Vec<String>,
    /// The seats whose letters `--seat-map` gave, no given seed or
    /// `--word1` giving them (spec §5c, journeys r6 R6-8).
    pub by_map: BTreeSet<u8>,
    /// The stored seats whose `--accept-typed-letter` consent was needed
    /// and taken (a typed letter nothing else confirms): the caller notes
    /// one written without "@" (spec §7 `create`, PR 49 (7)).
    pub typed_taken: BTreeSet<u8>,
    /// The stored seats whose letter a given seed or `--word1` checked: on
    /// a card without fingerprints a re-mint from the kit notes, which
    /// gives no seed, takes them as typed, so the note names
    /// `--accept-typed-letter` for them (spec §7 kit notes, journeys r7 J1
    /// N-5, errata E57 "Nits").
    pub checked: BTreeSet<u8>,
    /// Each "seat map unverified" line whose check is `mr verify … --keys`
    /// (not the seat-line check): its index in
    /// [`CreateLetters::prints`], its stored seat, and the check as printed
    /// there, the form for a kit not known. The caller, which knows each
    /// holder's kit, replaces that check with [`unverified_check`]'s
    /// precise form (spec §5c; review JF8-C r1 I-1: a bare `--keys` is a
    /// usage error).
    pub unverified: Vec<(usize, u8, String)>,
    /// Each seat whose key a given seed derives (not a derived child): that
    /// seed's position and master fingerprint, which `upgrade` compares
    /// with the md1's declared one (spec §5c *A seed that disproves a
    /// declared fingerprint*; spec PR 70 (1)).
    pub by_seed: Vec<Option<(usize, Fingerprint)>>,
}

/// The "seat map unverified" line's check of a seat (spec §5c): `mr verify
/// MR1_CARD --network <net> --seeds "THEIR_SEED" --keys <keys>
/// THEIR_KIT_SEAT_CHECKS`, with no `--keys` when `keys` is `None` (a kit
/// that holds no plate and needs no device record gives `--keys` nothing,
/// and a bare `--keys` is a usage error: review JF8-C r1 I-1).
pub fn unverified_check(network: Network, keys: Option<&str>) -> String {
    let keys = keys.map(|k| format!(" --keys {k}")).unwrap_or_default();
    format!(
        "`mr verify {} --network {network} --seeds -{keys} THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED)",
        crate::guard::CARD_PLACEHOLDER
    )
}

/// The `--keys` of [`unverified_check`] at a seat the card declares
/// `00000000` for and does not key (spec §5c, spec PR 69 (2)): the kit's
/// plates and the record in the form the card declares,
/// `"[00000000/<path>]XPUB"`, `<path>` as a record writes it, with the
/// gloss the line adds after the command.
pub fn zero_record_keys(path: &DerivationPath) -> (String, String) {
    (
        format!("THEIR_KIT_PLATES \"[00000000/{path}]XPUB\""),
        format!(
            ", XPUB the xpub their signer exports at {path}, the record written with 00000000 in place of its fingerprint, as the card declares,"
        ),
    )
}

/// The `--keys` placeholders of [`unverified_check`]: the kit's plates
/// (`THEIR_KIT_MK1_PLATES` on a card without fingerprints, spec PR 41 (3)),
/// then, with `record`, the device record, double-quoted since an unquoted
/// `'` in its path opens a shell quote. The record goes only where the
/// holder's kit notes give no value (journeys r8 R8-5, review r246 M-4).
pub fn unverified_keys(fingerprints: bool, record: bool) -> &'static str {
    match (fingerprints, record) {
        (true, false) => "THEIR_KIT_PLATES",
        (true, true) => "THEIR_KIT_PLATES \"THEIR_DEVICE_RECORD\"",
        (false, false) => "THEIR_KIT_MK1_PLATES",
        (false, true) => "THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\"",
    }
}

/// Whether [`create_letters`] on these seats and inputs without the
/// Fingerprints TLV (`--no-fingerprints`) refuses the flag: by the no-TLV
/// letter refusal at a pair of one letter, or by `upgrade`'s refusal of two
/// seeds sharing a letter (spec §5c). The "no master fingerprint known"
/// refusal and §7's capacity refusal name the flag only where this is false.
pub fn letters_refuse_no_fingerprints(seats: &[CreateSeat], inputs: &LetterInputs) -> bool {
    let flag = LetterInputs {
        fingerprints: false,
        ..inputs.clone()
    };
    matches!(
        create_letters(seats, &flag),
        Err(Error::LetterNotComparedNoFingerprints { .. }
            | Error::UpgradeSharedLetterNoFingerprints { .. })
    )
}

/// `create`'s and `upgrade`'s letter check (spec §5c "Checking the letters
/// at `create`", "`upgrade` of a funded wallet whose seeds share a letter",
/// "Every seat needs a known fingerprint").
///
/// Each seat takes the letter of the given seed that derives its key at its
/// origin path; otherwise `--word1`'s letter, then `--seat-map`'s
/// ([`Error::SeatNoLetter`] when none). It refuses, in this order: a seat
/// map that disagrees with the seed; two different given seeds of one
/// letter (`create`; `upgrade` admits them only with the Fingerprints TLV);
/// equal fingerprints under two letters; different fingerprints under one
/// letter (the same admission); a seat whose master fingerprint nothing
/// gives, when the card carries fingerprints; and, without fingerprints, a
/// typed letter no seed and no `--word1` confirms unless
/// `--accept-typed-letter`. The derived hot child and a child given for its
/// bundle entry count as seeds: the caller adds them to the set. It also
/// refuses, after the seat map, a given seed whose letter a seat takes but
/// which derives none of the seats' keys (a wrong seed or a wrong
/// passphrase beside a typed letter; errata E50), or, when its derived hot
/// child fills a seat, [`Error::HotParentSharedLetter`] (review JF r1 M2):
/// a seed whose letter no seat takes (a Lightning seed, a hot child's
/// parent) is not refused here (`create` checks it against the bundle list
/// and the roles).
pub fn create_letters(seats: &[CreateSeat], inputs: &LetterInputs) -> Result<CreateLetters, Error> {
    let n = seats.len();
    let seeds: Vec<&Seed> = inputs
        .seeds
        .map(|s| s.seeds.iter().collect())
        .unwrap_or_default();
    let mut letters: Vec<Option<u8>> = vec![None; n];
    let mut fps: Vec<Option<Fingerprint>> = seats.iter().map(|s| s.fingerprint).collect();
    let mut by_seed: Vec<Option<usize>> = vec![None; n];
    let mut zero_replaced: Vec<Option<(usize, Fingerprint)>> = vec![None; n];
    let mut warnings = Vec::new();
    let skip = |i: usize| inputs.skip_seat.is_some_and(|k| usize::from(k) == i);
    let mut by_record = vec![false; n];
    for (&i, &l) in &inputs.record_letters {
        if let Some(slot) = letters.get_mut(usize::from(i)) {
            *slot = Some(l);
            by_record[usize::from(i)] = true;
        }
    }
    for (i, seat) in seats.iter().enumerate() {
        if skip(i) || by_record[i] {
            continue;
        }
        for (si, s) in seeds.iter().enumerate() {
            let x = s.xpub_at(&seat.path, inputs.network)?;
            if same_key(&x, &seat.xpub) {
                // A declared fingerprint (the key record's, or at `upgrade`
                // the md1's) the seed disproves: said, never silent (errata
                // E53 R3-2, journey J1 N10). `00000000` is "unknown".
                let fp = s.master_fingerprint();
                if let Some(f) = seat
                    .fingerprint
                    .filter(|f| *f != fp && *f != Fingerprint::from([0u8; 4]))
                {
                    let j = seat.typed;
                    let n = s.position();
                    warnings.push(if inputs.upgrade {
                        format!(
                            "typed @{j}: master fingerprint {f} is declared for its key (the md1's, or its key record's), but seed {n}, which derives that key, has {fp}: the declared fingerprint was mistyped; signers match keys by master fingerprint"
                        )
                    } else {
                        format!(
                            "typed @{j}'s key record gives master fingerprint {f}, but seed {n}, which derives its key, has {fp}: the card carries {fp}; the record's was mistyped (or is another device's), so mint the seat's mk1 plate with `--origin-fingerprint {fp}`, never from the record"
                        )
                    });
                }
                if seat.fingerprint == Some(Fingerprint::from([0u8; 4])) {
                    zero_replaced[i] = Some((s.position(), fp));
                }
                letters[i] = Some(s.letter());
                fps[i] = Some(s.master_fingerprint());
                by_seed[i] = Some(si);
                break;
            }
        }
    }
    // A given seed with a seat's fingerprint that does not derive the key
    // given for it (journey J4 N3; errata E52 R2-3): the seed is right and
    // the key is from another path, so neither "give its seed" nor "a wrong
    // seed" applies; the key is named, with the path to export it at (spec
    // §7 `create` L8805-8808).
    for (i, seat) in seats.iter().enumerate() {
        if by_seed[i].is_some() || skip(i) || by_record[i] {
            continue;
        }
        let Some(fp) = seat.fingerprint else {
            continue;
        };
        if let Some((si, s)) = seeds
            .iter()
            .enumerate()
            .find(|(_, s)| s.master_fingerprint() == fp)
        {
            // The seat whose key the seed derives instead (spec §7 `upgrade`
            // *Keys*, review r266 I-1).
            let derives = by_seed
                .iter()
                .position(|b| *b == Some(si))
                .map(|k| seats[k].typed);
            return Err(Error::SeedKeyOtherPath {
                seed: s.position(),
                letter: letter_char(s.letter()),
                fingerprint: fp.to_string(),
                seat: seat.typed,
                path: if seat.path.is_master() {
                    "m".to_owned()
                } else {
                    format!("m/{}", seat.path)
                },
                md1_key: u8::try_from(i).is_ok_and(|i| inputs.md1_keyed.contains(&i)),
                derives,
            });
        }
    }
    let map = inputs.seat_map.as_ref();
    // A template typed out of order: the tie refusals name both numberings
    // (spec §4, PR 64 item (1)).
    let out_of_order = seats
        .iter()
        .enumerate()
        .any(|(k, s)| usize::try_from(s.typed).ok() != Some(k));
    let mut by_map = BTreeSet::new();
    let mut word1 = vec![false; n];
    for (&i, w) in &inputs.word1 {
        let iu = usize::from(i);
        if iu >= n || skip(iu) {
            continue;
        }
        let seed = by_seed[iu].map(|si| (seeds[si].position(), seeds[si].letter()));
        // The typed seat another `--word1`, else the map, gives the seed's
        // letter: "the key bound here belongs at typed @x".
        let at = seed.and_then(|(_, sl)| {
            inputs
                .word1
                .iter()
                .filter(|(k, _)| usize::from(**k) < n)
                .find(|(k, w2)| {
                    crate::seeds::word1_letter(seats[usize::from(**k)].typed, w2).ok() == Some(sl)
                })
                .map(|(k, _)| seats[usize::from(*k)].typed)
                .or_else(|| {
                    map.and_then(|m| m.iter().position(|x| *x == sl))
                        .map(|k| seats[k].typed)
                })
        });
        let l = crate::seeds::check_word1(
            seats[iu].typed,
            w,
            map.and_then(|m| m.get(iu).copied()),
            seed,
        )
        .map_err(|e| match e {
            Error::Word1Disagrees {
                j,
                word1,
                other,
                letter,
                ..
            } => Error::Word1Disagrees {
                j,
                stored: out_of_order.then_some(i),
                at,
                word1,
                other,
                letter,
            },
            e => e,
        })?;
        letters[iu].get_or_insert(l);
        word1[iu] = true;
    }
    for i in 0..n {
        if skip(i) {
            // A letter no other seat has: the seat is out of every check.
            letters[i] = Some(16);
            continue;
        }
        if by_record[i] {
            if let Some(m) = map
                .and_then(|m| m.get(i).copied())
                .filter(|m| Some(*m) != letters[i])
            {
                return Err(Error::HotRecord(format!(
                    "`--seat-map` gives seat @{i} letter {}, but seat @{i} is the hot seat, whose letter {} is the hot child's (`--hot-record`): give letter {} there",
                    letter_char(m),
                    letter_char(letters[i].unwrap_or(16)),
                    letter_char(letters[i].unwrap_or(16))
                )));
            }
            continue;
        }
        match (letters[i], map.and_then(|m| m.get(i).copied())) {
            (Some(l), Some(m)) if l != m => {
                if let Some(si) = by_seed[i] {
                    // Spec PR 64 item (1): no map is offered (review r2
                    // M-1); the seat the map gives the seed's letter is.
                    let at = map
                        .and_then(|m| m.iter().position(|x| *x == l))
                        .map(|k| seats[k].typed);
                    return Err(Error::SeatMapDisagreesSeed {
                        seat: i as u8,
                        typed: seats[i].typed,
                        out_of_order,
                        at,
                        map: letter_char(m),
                        // A hot child has no input position: it is named by
                        // its parent (journey J3 N-C).
                        seed: match seeds[si].child_of() {
                            Some((parent, length, index)) => {
                                format!("child {}/{index} of seed {parent}", length.words())
                            }
                            None => format!("seed {}", seeds[si].position()),
                        },
                        letter: letter_char(l),
                    });
                }
            }
            (None, Some(m)) => {
                letters[i] = Some(m);
                by_map.insert(i as u8);
            }
            (None, None) => {
                // A given seed that derives no seat may be this seat's,
                // without its passphrase: named, and `--seat-map` (which
                // nothing would check) is not offered (errata E52 R2-6,
                // journeys J7 F8, J1 N3). A hot child's parent, whose
                // child fills a seat, is not such a seed.
                let unseated = seeds.iter().enumerate().find(|(si, s)| {
                    !by_seed.contains(&Some(*si))
                        && s.child_of().is_none()
                        && !seeds.iter().enumerate().any(|(ci, c)| {
                            by_seed.contains(&Some(ci))
                                && c.child_of()
                                    .is_some_and(|(p, _, _)| p != 0 && p == s.position())
                        })
                });
                if let Some((_, s)) = unseated {
                    return Err(Error::SeedFillsNoSeat {
                        seed: s.position(),
                        letter: letter_char(s.letter()),
                        fingerprint: s.master_fingerprint().to_string(),
                        sibling: false,
                        given: false,
                        seat: Some(seats[i].typed),
                    });
                }
                return Err(Error::SeatNoLetter(i as u8));
            }
            _ => {}
        }
    }
    let letters: Vec<u8> = letters.into_iter().map(|l| l.unwrap_or(16)).collect();
    let mut shared = BTreeSet::new();
    for a in 0..seeds.len() {
        for b in a + 1..seeds.len() {
            if seeds[a].letter() != seeds[b].letter() {
                continue;
            }
            if !inputs.upgrade {
                return Err(Error::LetterTwoSeeds {
                    a: format!("seed {}", seeds[a].position()),
                    b: format!("seed {}", seeds[b].position()),
                    letter: letter_char(seeds[a].letter()),
                });
            }
            shared.insert(seeds[a].letter());
        }
    }
    for a in 0..n {
        for b in a + 1..n {
            if skip(a) || skip(b) {
                continue;
            }
            // `create` or `upgrade` without the Fingerprints TLV: a card
            // without it reads one letter as one seed (spec §5f), so two
            // seats of one letter are minted only when a given seed or two
            // real master fingerprints show they are one seed; `00000000`
            // decides nothing (§9 Q38; architect xr-codec-refusals c3 C-A,
            // xr-nofp-one-letter s1 Q3). `follows` is set by the caller.
            let real = |f: Option<Fingerprint>| f.filter(|f| *f != Fingerprint::from([0u8; 4]));
            if !inputs.fingerprints
                && letters[a] == letters[b]
                && (real(fps[a]).is_none() || real(fps[b]).is_none())
            {
                return Err(Error::LetterNotComparedNoFingerprints {
                    a: a as u8,
                    b: b as u8,
                    letter: letter_char(letters[a]),
                    upgrade: inputs.upgrade,
                    follows: false,
                });
            }
            let (Some(x), Some(y)) = (fps[a], fps[b]) else {
                continue;
            };
            // `00000000` is not compared, in `create` or `upgrade`: it
            // decides nothing, so two seats that declare or carry it may
            // take any letters (spec §5c "Checking the letters at
            // `create`", §9 Q38; spec PR 70 (1), review r269 I-1).
            let zero = Fingerprint::from([0u8; 4]);
            if x == zero || y == zero {
                continue;
            }
            if x == y && letters[a] != letters[b] {
                // `upgrade`, where one of the two is the md1's declared
                // fingerprint at a seat no given seed fills: the md1's, and
                // the seat-key pointer (spec §5c, review r268 I-1; spec fold
                // "Seat advice simplified"). `create`'s form is kept, its
                // keys being the card's own.
                let md1 = inputs.upgrade
                    && [a, b]
                        .iter()
                        .any(|&k| by_seed[k].is_none() && inputs.md1_declared.contains(&(k as u8)));
                let why = if md1 {
                    format!(
                        "the md1 card declares master fingerprint {x} for both, so they hold one seed and need one letter, not {} and {}: {}",
                        letter_char(letters[a]),
                        letter_char(letters[b]),
                        crate::error::SEAT_KEY_POINTER
                    )
                } else {
                    format!(
                        "equal master fingerprints need one letter, not {} and {}",
                        letter_char(letters[a]),
                        letter_char(letters[b])
                    )
                };
                return Err(Error::LetterFingerprintDisagree {
                    a: a as u8,
                    b: b as u8,
                    why,
                });
            }
            if x != y && letters[a] == letters[b] {
                if !inputs.upgrade {
                    return Err(Error::LetterTwoSeeds {
                        a: format!("seat @{a}"),
                        b: format!("seat @{b}"),
                        letter: letter_char(letters[a]),
                    });
                }
                shared.insert(letters[a]);
            }
        }
    }
    // A given seed of a seat's letter that derives no seat's key (spec §5c
    // "two different seeds with the same letter": the seed and that seat's;
    // errata E50).
    for (si, s) in seeds.iter().enumerate() {
        if !by_seed.contains(&Some(si)) && letters.contains(&s.letter()) {
            // The hot parent sharing a seat's letter: its derived child
            // fills a seat, so the seed is not wrong, its letter is (spec §5c
            // L7355; review JF r1 M2).
            let parent_of_seated = seeds.iter().enumerate().any(|(ci, c)| {
                by_seed.contains(&Some(ci))
                    && c.child_of()
                        .is_some_and(|(p, _, _)| p != 0 && p == s.position())
            });
            if parent_of_seated {
                return Err(Error::HotParentSharedLetter(letter_char(s.letter())));
            }
            return Err(Error::SeedFillsNoSeat {
                seed: s.position(),
                letter: letter_char(s.letter()),
                fingerprint: s.master_fingerprint().to_string(),
                sibling: false,
                given: false,
                seat: None,
            });
        }
    }
    let mut prints = Vec::new();
    for l in shared {
        let list = (0..n)
            .filter(|&i| letters[i] == l)
            .map(|i| format!("@{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        if !inputs.fingerprints {
            return Err(Error::UpgradeSharedLetterNoFingerprints {
                seats: list,
                letter: letter_char(l),
            });
        }
        prints.push(format!(
            "seats {list} share letter {L} and are told apart only by this card's fingerprints: an heir must give every seed of letter {L}",
            L = letter_char(l)
        ));
    }
    if inputs.fingerprints {
        if let Some(i) = (0..n).find(|&i| fps[i].is_none() && !skip(i)) {
            // `--no-fingerprints` is named only where this check, run on the
            // same inputs without fingerprints, would not refuse the flag
            // (spec §5c). Not reached again: that run has no fingerprints.
            return Err(if letters_refuse_no_fingerprints(seats, inputs) {
                Error::SeatNoFingerprintKnownLetterShared(i as u8)
            } else {
                Error::SeatNoFingerprintKnown(i as u8)
            });
        }
    }
    if inputs.seeds.is_none() {
        prints.push("seat map unverified".into());
    }
    let mut unconfirmed: Vec<Error> = Vec::new();
    let mut typed_taken: BTreeSet<u8> = BTreeSet::new();
    let mut unverified: Vec<(usize, u8, String)> = Vec::new();
    // A seat a card with the Fingerprints TLV declares `00000000` for (the
    // md1's declaration at `upgrade`, else the key's) and does not key:
    // step (e) compares no `00000000` (§2), so, as on a card without
    // fingerprints, a wrong typed letter cannot be corrected at recovery
    // (spec §5c, spec PR 67 (10)'s kept changes, review r258 M-5, N-5; PR
    // 69 (1), (2)). A seat the card keys is seated by its xpub, step (a0).
    let zero = Fingerprint::from([0u8; 4]);
    let declares_zero = |i: usize| inputs.fingerprints && seats[i].fingerprint == Some(zero);
    let zero_unkeyed = |i: usize| {
        declares_zero(i) && !u8::try_from(i).is_ok_and(|i| inputs.md1_keyed.contains(&i))
    };
    // The hot seat of a record run is checked by the closing sitting's
    // parentage check (§9 Q43), not by a holder's seat check.
    let typed = |i: usize| {
        by_seed[i].is_none() && !skip(i) && !by_record[i] && !inputs.chain_kept.contains(&(i as u8))
    };
    // `upgrade` with two or more such seats: letters typed the wrong way
    // round show nowhere in the run, so each needs the consent, whatever the
    // paths and whether the md1 keys the seats (errata E139). Neither a
    // key bound to a seat nor `--word1` proves a letter: who types the
    // letters types them too.
    let typed_seats: Vec<usize> = (0..n).filter(|&i| typed(i)).collect();
    let two_or_more = inputs.upgrade && typed_seats.len() >= 2;
    let mut swappable: Vec<usize> = Vec::new();
    for i in 0..n {
        if !typed(i) {
            continue;
        }
        let (first, last) = crate::seeds::block_bounds(letters[i]);
        // On a card without fingerprints the seed alone confirms nothing
        // (only a plate or a device record does), and the kit lacks the
        // plate of its own seat: the check names the device record too
        // (errata E53 batch N1, M-i; journey J4 M3).
        // A seed held only by sealed or executor-mode heirs is checked
        // with the seat-key lines, which read no card and check the
        // seed's letter too (spec §5c *Heir card modes*, *default*).
        let seat_lines = inputs.seat_line_letters.contains(&letters[i]);
        let zero_seat = zero_unkeyed(i);
        let command = if seat_lines {
            format!(
                "`mr verify --network {} --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED)",
                inputs.network
            )
        } else if zero_seat {
            // The record in the form the card declares, whatever the kit's
            // values: no seed and no `--seat-check` value fills a seat that
            // declares `00000000` (§4 step (1), §9 Q38), and the device
            // record with its real fingerprint is refused there (spec PR 69
            // (2), prescription check of PR 67 I-2, review r262 I-1).
            let (keys, gloss) = zero_record_keys(&seats[i].path);
            format!("{}{gloss}", unverified_check(inputs.network, Some(&keys)))
        } else {
            // The form for a kit not known; the caller, which knows each
            // holder's kit, prints the precise `--keys`
            // ([`CreateLetters::unverified`], review JF8-C r1 I-1, M-1).
            unverified_check(
                inputs.network,
                Some(unverified_keys(inputs.fingerprints, !inputs.fingerprints)),
            )
        };
        let mut line = format!(
            "seat {i}: letter {} typed, not checked against a seed (block `{first}` … `{last}`): the holder of that seed must run {command} at their kit before the first deposit",
            letter_char(letters[i]),
        );
        if !inputs.fingerprints || zero_seat {
            // `--word1 @j` lifts the refusal on a card without fingerprints
            // only (as built, FOLLOWUPS `mr-word1-lifts-typed-letter-consent`);
            // at a `00000000` seat of a card with the TLV it lifts nothing,
            // and the remedy does not name it (spec PR 69 (1)); nor does it
            // at one of two or more seats in `upgrade` (errata E139).
            let by_word1 = word1[i] && !inputs.fingerprints && !two_or_more;
            if !by_word1 && !inputs.accept_typed.contains(&(i as u8)) {
                unconfirmed.push(Error::LetterTypedUnconfirmed {
                    seat: i as u8,
                    typed: seats[i].typed,
                    letter: letter_char(letters[i]),
                    first,
                    last,
                    word1: !inputs.fingerprints && !two_or_more,
                });
                continue;
            }
            if !by_word1 {
                typed_taken.insert(i as u8);
            }
            line.push_str("; on this card a wrong letter cannot be corrected at recovery");
        } else if two_or_more {
            if !inputs.accept_typed.contains(&(i as u8)) {
                swappable.push(i);
                continue;
            }
            typed_taken.insert(i as u8);
        }
        if let Some(c) = seats[i].fingerprint.filter(|c| {
            inputs.fingerprints
                && *c != zero
                && (!inputs.upgrade || inputs.md1_keyed.contains(&(i as u8)))
        }) {
            prints.push(if !inputs.upgrade {
                // The card takes the fingerprint its key gives (errata
                // E150).
                format!(
                    "seat {i}: the key given for it says fingerprint {c}, and nothing in this run checks that: its holder's check below is the only check"
                )
            } else if inputs.md1_declared.contains(&(i as u8)) {
                format!(
                    "seat {i}: the md1 declares fingerprint {c} here and nothing in this run checks its key: its holder's check below is the only check"
                )
            } else {
                // The card takes the fingerprint of the key given beside the
                // md1's own (errata E135).
                format!(
                    "seat {i}: the md1 declares no fingerprint here, the key given for it says {c}, and nothing in this run checks that: its holder's check below is the only check"
                )
            });
        }
        if !seat_lines {
            unverified.push((prints.len(), i as u8, command));
        }
        prints.push(line);
    }
    // A consent no seat needed is said, not taken in silence (journey r4 J4
    // N4), naming the reason that holds, in spec §7 `create`'s order (spec
    // PR 49 (7), journeys r5 J4 N7, PR 52 Q6): the given seed that checks
    // the seat's letter; else the card's fingerprints, by which a wrong
    // letter is corrected at recovery; else, on a card with none,
    // `--word1`'s or a device record's (review r1 M-4).
    for &i in &inputs.accept_typed {
        let u = usize::from(i);
        if u >= n || typed_taken.contains(&i) {
            continue;
        }
        let j = seats[u].typed;
        if let Some(si) = by_seed[u] {
            warnings.push(format!(
                "`--accept-typed-letter @{j}`: seat @{j}'s letter is checked by given seed {}; the flag changes nothing",
                seeds[si].position()
            ));
        } else if inputs.fingerprints && !declares_zero(u) {
            // Spec §7 `create` (review r211 N-3, PR 52 Q6): with no given
            // seed checking it, a card with fingerprints takes this text,
            // `--word1` or a device record given or not, at a seat it
            // declares a fingerprint other than `00000000` for (review r258
            // M-5: at a `00000000` seat the consent is needed).
            warnings.push(format!(
                "`--accept-typed-letter @{j}`: this card carries fingerprints, so a wrong letter of seat @{j} can be corrected at recovery; the flag changes nothing"
            ));
        } else if inputs.fingerprints && !zero_unkeyed(u) {
            // A seat the card keys and declares `00000000` for, on a card
            // with the TLV, is seated by its xpub (step (a0)): no consent
            // is needed (review r258 M-2; spec PR 67 (10)).
            warnings.push(format!(
                "`--accept-typed-letter @{j}`: the card carries seat @{j}'s xpub, which seats its seed whatever its letter; the flag changes nothing"
            ));
        } else if word1[u] && !inputs.fingerprints {
            // A card with no fingerprints, the seat confirmed by `--word1`
            // alone (spec §7 `create`, build readings of PRs 48 and 49, item
            // 6).
            warnings.push(format!(
                "`--accept-typed-letter @{j}`: seat @{j}'s letter is given by `--word1 @{j}`; the flag changes nothing"
            ));
        } else if by_record[u] {
            // A device record gives the hot seat's letter on a card with no
            // fingerprints and no `--word1` for it (spec §7 `create`'s fourth
            // text: spec PR 54, build readings of PRs 51 and 52, item 3).
            warnings.push(format!(
                "`--accept-typed-letter @{j}`: seat @{j}'s letter is given by `--hot-record`; the flag changes nothing"
            ));
        }
    }
    // Every typed letter nothing confirms is named in one refusal (errata
    // E51 "fix-list Minors and Nits", journey J4 F9).
    if !swappable.is_empty() {
        let zeros: Vec<usize> = unconfirmed
            .iter()
            .filter_map(|e| match e {
                Error::LetterTypedUnconfirmed { seat, .. } => Some(usize::from(*seat)),
                _ => None,
            })
            .collect();
        return Err(typed_letters_refusal(
            seats,
            &letters,
            &typed_seats,
            &swappable,
            &zeros,
        ));
    }
    if unconfirmed.len() == 1 {
        return Err(unconfirmed.remove(0));
    }
    if !unconfirmed.is_empty() {
        let mut seats_text = Vec::new();
        let mut flags = Vec::new();
        // On a card without fingerprints every such seat takes `--word1`;
        // on one with the TLV none does (each is a `00000000` seat), and in
        // `upgrade` none at two or more seats (errata E139).
        let word1 = !inputs.fingerprints && !two_or_more;
        for u in &unconfirmed {
            if let Error::LetterTypedUnconfirmed {
                seat,
                typed,
                letter,
                ..
            } = u
            {
                seats_text.push(format!("@{seat} (letter {letter})"));
                flags.push(format!("--accept-typed-letter @{typed}"));
            }
        }
        return Err(Error::LettersTypedUnconfirmed {
            seats: crate::seeds::and_list(&seats_text),
            flags: flags.join(" "),
            word1,
        });
    }
    Ok(CreateLetters {
        letters,
        fingerprints: fps,
        prints,
        zero_replaced,
        warnings,
        by_map,
        typed_taken,
        unverified,
        checked: (0..n)
            .filter(|&i| !skip(i) && !by_record[i] && (by_seed[i].is_some() || word1[i]))
            .map(|i| i as u8)
            .collect(),
        by_seed: by_seed
            .iter()
            .map(|b| {
                b.map(|si| seeds[si])
                    .filter(|s| s.child_of().is_none())
                    .map(|s| (s.position(), s.master_fingerprint()))
            })
            .collect(),
    })
}

/// `upgrade`'s refusal of two or more typed letters that no given seed checks
/// (spec §5c, errata E139). `typed`: those seats; `asked`: the ones among
/// them that lack the consent; `zeros`: the ones that lack the consent a seat
/// declared `00000000` needs, named in a clause of their own where no other
/// typed seat has their path. Seats that share an origin path are said to; of
/// other seats the text says nothing about paths. The seeds it asks for lift
/// the whole refusal: all but one, since the seat left stands alone and
/// recovery corrects its letter by its fingerprint; every one where a
/// `00000000` seat is asked for, which only its own seed checks.
fn typed_letters_refusal(
    seats: &[CreateSeat],
    letters: &[u8],
    typed: &[usize],
    asked: &[usize],
    zeros: &[usize],
) -> Error {
    let named = |v: &[usize]| {
        crate::seeds::and_list(
            &v.iter()
                .map(|&i| format!("@{i} (letter {})", letter_char(letters[i])))
                .collect::<Vec<_>>(),
        )
    };
    let at_path = |i: usize| -> Vec<usize> {
        let same = |k: &usize| seats[*k].path == seats[i].path;
        typed.iter().copied().filter(same).collect()
    };
    let apart: Vec<usize> = zeros
        .iter()
        .copied()
        .filter(|&i| at_path(i).len() < 2)
        .collect();
    // The seats of the first clause: a swap takes two.
    let mut all: Vec<usize> = typed
        .iter()
        .copied()
        .filter(|i| !apart.contains(i))
        .collect();
    if all.len() < 2 {
        all = typed.to_vec();
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &i in &all {
        let g = at_path(i);
        if g.len() > 1 && !groups.contains(&g) {
            groups.push(g);
        }
    }
    let share = match &groups[..] {
        [] => String::new(),
        [one] if *one == all => format!(
            ", and these seats share the origin path m/{}",
            seats[one[0]].path
        ),
        more => {
            let each: Vec<String> = more
                .iter()
                .map(|g| {
                    let at: Vec<String> = g.iter().map(|i| format!("@{i}")).collect();
                    format!(
                        "seats {} share the origin path m/{}",
                        crate::seeds::and_list(&at),
                        seats[g[0]].path
                    )
                })
                .collect();
            format!(", and {}", each.join(", "))
        }
    };
    let mut what = format!(
        "seats {}: letters typed, not checked against a seed{share}, so nothing in this run shows which seed each key is from: if a letter is wrong or two are swapped, at recovery a seat asks for the wrong person's seed",
        named(&all)
    );
    if !apart.is_empty() {
        let (seat, letter) = if apart.len() == 1 {
            ("seat", "letter")
        } else {
            ("seats", "letters")
        };
        what.push_str(&format!(
            "; {seat} {}: {letter} typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery",
            named(&apart)
        ));
    }
    let seeds = if !zeros.is_empty() {
        "their seeds"
    } else if typed.len() == 2 {
        "the seed of one of the two"
    } else {
        "the seeds of all but one of them"
    };
    let flags: BTreeSet<usize> = asked.iter().chain(zeros).copied().collect();
    Error::LettersTypedTwoSeats {
        what,
        seeds,
        flags: flags
            .iter()
            .map(|&i| format!("--accept-typed-letter @{}", seats[i].typed))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// [`Error::SeatMapDisagreesSeed`]'s text (spec §4, the tie refusals; spec
/// fold "Seat advice simplified", ruled "Simplify first"): the seat and both
/// letters, " (typed @j)" on a template typed out of order, and the seat-key
/// pointer; neither cause (the map counted in the other order, the key bound
/// at another seat) is named, since either may be the one (review r249 I-1,
/// M-3). `at`, the typed seat the map gives the seed's letter, names
/// nothing now.
pub fn map_refusal(
    seat: u8,
    typed: u32,
    out_of_order: bool,
    _at: Option<u32>,
    map: char,
    seed: &str,
    letter: char,
) -> String {
    let typed = if out_of_order {
        format!(" (typed @{typed})")
    } else {
        String::new()
    };
    format!(
        "seat {seat}{typed}: `--seat-map` says letter {map}, but {seed}, which derives its key, has letter {letter}; {}",
        crate::error::SEAT_KEY_POINTER
    )
}

/// [`Error::Word1Disagrees`]'s text (spec §4, the tie refusals; spec fold
/// "Seat advice simplified"): the seat and both letters, " (typed @j)" on a
/// template typed out of order (`stored` given), and the seat-key pointer;
/// against a seed "seat i: `--word1 @j` gives letter M, but seed n, which
/// derives its key, has letter L", against `--seat-map` "… but `--seat-map`
/// gives letter L". `at` names nothing now.
pub fn word1_refusal(
    j: u32,
    stored: Option<u8>,
    _at: Option<u32>,
    word1: char,
    other: &str,
    letter: char,
) -> String {
    let seat = match stored {
        Some(i) => format!("seat {i} (typed @{j})"),
        None => format!("seat {j}"),
    };
    let but = if other.starts_with("`--seat-map`") {
        format!("{other} gives letter {letter}")
    } else {
        format!("{other}, which derives its key, has letter {letter}")
    };
    format!(
        "{seat}: `--word1 @{j}` gives letter {word1}, but {but}; {}",
        crate::error::SEAT_KEY_POINTER
    )
}
