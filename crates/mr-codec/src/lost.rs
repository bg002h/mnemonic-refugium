//! Fold J slice J3: what `mr lost-or-stolen` reads and computes (spec §5f
//! *ITEMs*, *What it computes*). The input types and [`Item::parse`] are
//! the J3 plan's lead skeleton (step 1, edit D4); [`Analysis`] and
//! [`analyse`] are step L's.

use std::collections::BTreeSet;

use crate::card::Card;
use crate::chain::Chain;
use crate::eval::Tip;

/// A seat ITEM's target: card seat `@<i>` of the positional card, or a
/// letter `@<L>` (0 = A … 15 = P). After the verb's step 7 a letter names
/// only the positional card's hot entry's parent, when that parent fills
/// no seat (spec §5f *ITEMs*, the letter forms).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeatRef {
    /// `@<i>`: card seat i.
    Seat(u8),
    /// `@<L>`: letter L (0 = A … 15 = P).
    Letter(u8),
}

impl SeatRef {
    /// `@<i>`, or `@<L>` with the letter a capital.
    pub fn text(&self) -> String {
        match self {
            SeatRef::Seat(i) => format!("@{i}"),
            SeatRef::Letter(l) => format!("@{}", (b'A' + l) as char),
        }
    }
}

/// One ITEM (spec §5f *ITEMs*, its table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// `@<i>` or `@<L>`: some carrier of that seed.
    Seed(SeatRef),
    /// `ms1@<i>` or `ms1@<L>`: its ms1 plate.
    Ms1(SeatRef),
    /// `signer@<i>` or `signer@<L>`: a signer holding it.
    Signer(SeatRef),
    /// `hot`: the hot device, any device or backup synced with it, or the
    /// hot child's own ms1 plate.
    Hot,
    /// `root`: the root plate.
    Root,
    /// `mk1@<i>`: an mk1 plate of seat i.
    Mk1(u8),
    /// `card`: a card copy.
    Card,
    /// `journal`: the journal.
    Journal,
}

/// `<i>` as the verb reads it (J3 plan decision D7): one to three ASCII
/// digits, no leading zero but "0" itself, at most 255.
fn seat_number(s: &str) -> Option<u8> {
    if s.is_empty() || s.len() > 3 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if s.len() > 1 && s.starts_with('0') {
        return None;
    }
    s.parse::<u8>().ok()
}

/// `<i>` or `<L>` after an `@`: a seat number, or one letter A … P in
/// either case.
fn seat_ref(s: &str) -> Option<SeatRef> {
    if let Some(i) = seat_number(s) {
        return Some(SeatRef::Seat(i));
    }
    let mut cs = s.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) if ('A'..='P').contains(&c.to_ascii_uppercase()) => {
            Some(SeatRef::Letter(c.to_ascii_uppercase() as u8 - b'A'))
        }
        _ => None,
    }
}

impl Item {
    /// Reads one ITEM (spec §5f *ITEMs*): the words `root`, `hot`, `card`
    /// and `journal` and the prefixes `ms1@`, `signer@` and `mk1@` in lower
    /// case, `<i>` a card seat number in decimal (plan decision D7), `<L>`
    /// one letter A … P in either case; `mk1@` takes `<i>` only. `None`:
    /// not an item.
    pub fn parse(s: &str) -> Option<Item> {
        match s {
            "root" => return Some(Item::Root),
            "hot" => return Some(Item::Hot),
            "card" => return Some(Item::Card),
            "journal" => return Some(Item::Journal),
            _ => {}
        }
        if let Some(rest) = s.strip_prefix("ms1@") {
            return seat_ref(rest).map(Item::Ms1);
        }
        if let Some(rest) = s.strip_prefix("signer@") {
            return seat_ref(rest).map(Item::Signer);
        }
        if let Some(rest) = s.strip_prefix("mk1@") {
            return seat_number(rest).map(Item::Mk1);
        }
        if let Some(rest) = s.strip_prefix('@') {
            return seat_ref(rest).map(Item::Seed);
        }
        None
    }

    /// The item as `mr` prints it in a refusal or warning: "root", "hot",
    /// "card", "journal", "@2", "ms1@2", "signer@B", "mk1@1" (a letter a
    /// capital).
    pub fn text(&self) -> String {
        match self {
            Item::Seed(r) => r.text(),
            Item::Ms1(r) => format!("ms1{}", r.text()),
            Item::Signer(r) => format!("signer{}", r.text()),
            Item::Hot => "hot".to_owned(),
            Item::Root => "root".to_owned(),
            Item::Mk1(i) => format!("mk1@{i}"),
            Item::Card => "card".to_owned(),
            Item::Journal => "journal".to_owned(),
        }
    }

    /// Whether it is a privacy item (`mk1@<i>`, `card`, `journal`): it
    /// names no seat and compromises nothing.
    pub fn is_privacy(&self) -> bool {
        matches!(self, Item::Mk1(_) | Item::Card | Item::Journal)
    }

    /// The seat or letter a seat ITEM (`@`, `ms1@`, `signer@`) names.
    pub fn seat_ref(&self) -> Option<SeatRef> {
        match self {
            Item::Seed(r) | Item::Ms1(r) | Item::Signer(r) => Some(*r),
            _ => None,
        }
    }
}

/// `--held` (spec §5f *`--held`*): `none`, or seats of the positional card
/// (the hot seat `@<h>` may be among them), each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// `--held none`.
    None,
    /// `--held @<i>,@<j>…`, merged over every value and flag.
    Seats(BTreeSet<u8>),
}

/// What `mr lost-or-stolen` computes from, once its steps 1 to 7 pass.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// Every card given: the positional card first, then each `--card`, in
    /// the order given.
    pub cards: &'a [Card],
    /// Their chain (read at step 6; the not-linked refusal has refused).
    pub chain: &'a Chain,
    /// The plain items, in the order given, each once.
    pub plain: &'a [Item],
    /// The `--destroyed` items, in the order given, each once.
    pub destroyed: &'a [Item],
    /// `--held`.
    pub held: &'a Held,
    /// `--root-letters`' values, read together (W-14 stage 1; `None` when
    /// not given): every rule here reads their union.
    pub root_letters: Option<&'a crate::chain_text::RootLetters>,
    /// The tip (`--height`, `--time`).
    pub tip: Tip,
}

use bitcoin::bip32::Fingerprint;

use crate::paths::{LockKind, PathLock};
use crate::seating::HotEntry;
use crate::tree::AbsKind;

/// What the verb computes (spec §5f *What it computes*), over every card
/// given, in the order given (`cards[c]` is `Input::cards[c]`). Every seat
/// in it is a card seat (spec §5f *Paths*: each set `member_key_sets`
/// gives is mapped to its card seat by the shape's mapping before any
/// comparison; review r4 I-1). Built by [`analyse`]; the openings over
/// any other seat set or member come from [`openings`],
/// [`Analysis::opening`] and [`Analysis::shortfall`].
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    /// Each card given, by index.
    pub cards: Vec<CardAnalysis>,
    /// The seeds the items can name (spec §5f *Seats and seeds of an
    /// ITEM*): the seed of each card seat of the positional card but its
    /// hot seat, in seat order (a seed that fills two seats once, at the
    /// first), then the positional card's hot entry's parent when it fills
    /// no seat of the positional card.
    pub seeds: Vec<SeedAnalysis>,
    /// The positional card's seats that are **named** (spec §5f *Seats and
    /// seeds of an ITEM*, last sentence): by a plain or `--destroyed` item
    /// other than `mk1@<i>`, `card` and `journal` that names their seed
    /// (the seats it fills, the hot seat when it is the hot parent's) or a
    /// carrier of it; `root` every root-made seat; `hot` the hot seat.
    pub named: BTreeSet<u8>,
    /// The sweep order (spec §5f *What it computes*): every compromised
    /// shape of every card given, as (card, shape), by `T_c`'s opening on
    /// it at members (0, s), least wait first (ties: an opening that is
    /// now before one that is now to old deposits, then the card's order,
    /// then the shape number), the shapes `T_c` has no opening on last
    /// (in card, then shape, order).
    pub sweep_order: Vec<(usize, usize)>,
    /// The live chain's base card (spec §5f *The chain*: the positional
    /// card's live base card, the first in the order given); `None` when
    /// the positional card is an addendum whose base card is not given.
    pub live_base: Option<usize>,
    /// The live chain's cards: the live base card, then each live addendum
    /// given whose live base card it is, in the order given; the
    /// positional card alone when `live_base` is `None`.
    pub live_cards: Vec<usize>,
    /// The live chain's hot seat and hot entry: the live base card's.
    pub live_hot: Option<Hot>,
    /// The live chain's **compromised seats** (spec §5f *The live chain's
    /// seats*): its card seats in `T_c` of a live card `c` that has them;
    /// for an addendum given without its base card, its new seats in its
    /// `T_c`. AT41's and AT46's \<list\>.
    pub live_compromised: BTreeSet<u8>,
    /// The live chain's **gone seats**, likewise (for an addendum given
    /// alone, its new seats that are gone; J3-OPEN-R1 Q2, option A).
    pub live_gone: BTreeSet<u8>,
    /// AT43's \<list\> for "then make a successor replacing seats \<list\>":
    /// `live_gone`, with `@<h>` (the live hot seat) when its parent seed has
    /// no carrier left.
    pub at43_seats: BTreeSet<u8>,
    /// AT47's \<R\>, the replaced seats: `live_compromised` and
    /// `at43_seats`, each once (spec §5f *AT47*, \<R\>).
    pub replaced: BTreeSet<u8>,
    /// The positional card's hot child: its hot entry, or, on a card with
    /// no hot seat, the child entry of its bundle list (an addendum's: its
    /// own base card's, else its live base card's); `None` without one.
    pub child: Option<HotEntry>,
    /// The listed wallets of the compromised seeds (spec §5f *Listed
    /// wallets*, errata E160), each once: of every card given, in the order
    /// given, each bundle entry in its order, with the card's index.
    pub listed: Vec<(usize, ListedWallet)>,
}

/// What step L computes for one card `c` given (spec §5f *What it
/// computes*, "each card `c`").
#[derive(Debug, Clone, Default)]
pub struct CardAnalysis {
    /// A card given again (its digest an earlier card's): read once, at its
    /// first copy (J1 plan review r2 s1-3 I-1, owner ruling 2026-10-15 R6,
    /// as `Chain::dup_of`), so every set of it below is empty.
    pub copy: bool,
    /// Its number of card seats, m (`Card::seat_letters`).
    pub seat_count: u8,
    /// `T_c`, the thief's keys (spec §5f *What it computes*).
    pub thief: BTreeSet<u8>,
    /// The card seats each shape uses (the placeholders of its template,
    /// mapped), by shape: [`shape_seats`].
    pub shape_seats: Vec<BTreeSet<u8>>,
    /// The compromised shapes, ascending: each that uses a seat of `T_c`.
    pub compromised: Vec<usize>,
    /// `T_c`'s opening on each shape at members (0, s) (`At::Zero`), by
    /// shape: `None` for a shape that is not compromised, or on which
    /// `T_c` signs no path.
    pub thief_openings: Vec<Option<Opening>>,
    /// `T_c`'s other openings on each shape at members (0, s), by shape:
    /// those of [`openings_list_at_most`] after the first (errata E158).
    pub thief_later: Vec<Vec<Opening>>,
    /// The root-made seats (spec §5f *`--root-letters`*): each cold seat
    /// whose letter is in `--root-letters`, and the hot seat when its
    /// parent's letter is; empty without `--root-letters`.
    pub root_made: BTreeSet<u8>,
    /// The runner's seats on `c` (spec §5f *`--held`*, review r3 I-2):
    /// the seats a held seat's seed fills on `c` (the hot seat when that
    /// seed is `c`'s hot parent), and `c`'s hot seat when `@<h>` is in
    /// `--held` and `c`'s hot entry names the positional card's hot child.
    /// \<U\> on `c` (AT48).
    pub runner: BTreeSet<u8>,
    /// The gone seats (spec §5f *Carriers*): each seat but the hot seat
    /// that a seed with no carrier left fills, and the hot seat when its
    /// parent seed has no carrier left, `hot` is given with `--destroyed`,
    /// its hot entry names the positional card's hot child and it is not
    /// among the runner's seats on `c`.
    pub gone: BTreeSet<u8>,
    /// The missing seats (spec §5f *Carriers*, errata E161): each seat but
    /// the hot seat that a seed whose every named carrier is lost, stolen
    /// or destroyed fills ([`SeedAnalysis::missing`]), and the hot seat
    /// when its parent seed is missing or has no carrier left, `hot` is
    /// named, its hot entry names the positional card's hot child, and it
    /// is neither gone nor among the runner's seats on `c`.
    pub missing: BTreeSet<u8>,
    /// Its hot seat and hot entry (spec §3 *Bundle list*); an addendum's
    /// are its live base card's, when that card is given.
    pub hot: Option<Hot>,
    /// Whether the hot seat's parent seed is compromised: a plain seat or
    /// letter item names a seed of the parent's letter, or `root` is named
    /// plain and the parent is root-made (AT40's "because its parent seed
    /// is compromised").
    pub hot_parent_compromised: bool,
    /// Whether the hot seat's parent seed has no carrier left (a seed of
    /// [`Analysis::seeds`] with the parent's letter).
    pub hot_parent_no_carrier: bool,
}

/// A card's hot seat and hot entry (spec §5f; §3 *Bundle list*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hot {
    /// The hot seat `@<h>`.
    pub seat: u8,
    /// Its hot entry: parent letter, child length, index, child letter.
    pub entry: HotEntry,
    /// Whether the entry names the positional card's hot child: the same
    /// parent, length and index (spec §5f *What it computes*, plain `hot`).
    pub same_child: bool,
}

/// A seed as *Seats and seeds of an ITEM* binds it (spec §5f): the letter
/// of the positional card's seat it fills, and that seat's Fingerprints
/// entry, where the card carries one; a letter item's seed has no
/// fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedKey {
    /// Its letter (0 = A … 15 = P).
    pub letter: u8,
    /// Its master fingerprint, where the positional card gives one.
    pub fp: Option<Fingerprint>,
    /// The positional card's seat it was read from, where that seat's
    /// record declares `00000000`: such a seed is told apart from every
    /// other seat's, so two seats declaring `00000000` are two seeds (a
    /// `00000000` decides nothing, owner ruling 2026-10-01).
    pub zero_seat: Option<u8>,
}

impl SeedKey {
    /// The seats of `card` this seed **fills** (spec §5f *Seats and seeds
    /// of an ITEM*): every card seat with its letter, and, where both the
    /// card and this key give a fingerprint, the same one; and `card`'s hot
    /// seat when `hot`, its hot seat and entry, names this letter as the
    /// parent.
    pub fn fills(&self, card: &Card, hot: Option<&Hot>) -> BTreeSet<u8> {
        self.fills_when(card, hot, false)
    }

    /// The seats `--held` counts as held through this seed (spec §5f
    /// *Seats and seeds of an ITEM*): a declared `00000000` never makes a
    /// seat held. A seed read from a seat whose record declares it
    /// ([`Self::zero_seat`]) holds that seat on the positional card
    /// (`positional`) and no other seat, but for the hot seat whose entry
    /// names its letter as the parent; any other seed holds the seats of
    /// [`Self::fills`] whose record does not declare `00000000`, the
    /// fingerprints compared as written.
    fn holds(&self, card: &Card, hot: Option<&Hot>, positional: bool) -> BTreeSet<u8> {
        if let Some(i) = self.zero_seat {
            // A seed read from a `00000000` seat holds that seat only, on
            // the positional card (and the hot seat through its parent).
            let mut out = BTreeSet::new();
            if positional && card.seat_letters.get(usize::from(i)) == Some(&self.letter) {
                out.insert(i);
            }
            if let Some(h) = hot {
                if h.entry.parent == self.letter {
                    out.insert(h.seat);
                }
            }
            return out;
        }
        self.fills_when(card, hot, true)
    }

    fn fills_when(&self, card: &Card, hot: Option<&Hot>, strict: bool) -> BTreeSet<u8> {
        let fps = &card.card_seats().fingerprints;
        // A declared `00000000` decides nothing (owner ruling 2026-10-01).
        let known = |f: Option<Fingerprint>| {
            if strict {
                f
            } else {
                f.filter(|f| *f != Fingerprint::default())
            }
        };
        let mut out: BTreeSet<u8> = BTreeSet::new();
        for (j, l) in card.seat_letters.iter().enumerate() {
            let seat_fp = fps.get(j).copied().flatten();
            let fp_ok = if strict && seat_fp == Some(Fingerprint::default()) {
                false
            } else {
                match (known(self.fp), known(seat_fp)) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                }
            };
            if *l == self.letter && fp_ok {
                if let Ok(j) = u8::try_from(j) {
                    out.insert(j);
                }
            }
        }
        if let Some(h) = hot {
            if h.entry.parent == self.letter {
                out.insert(h.seat);
            }
        }
        out
    }
}

/// What step L computes for one seed (spec §5f *Compromised seeds*,
/// *Carriers*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedAnalysis {
    /// The seed.
    pub key: SeedKey,
    /// The seats it fills on each card given, by card ([`SeedKey::fills`];
    /// empty on a copy).
    pub fills: Vec<BTreeSet<u8>>,
    /// Whether it is root-made: its letter is in `--root-letters`.
    pub root_made: bool,
    /// Whether it is compromised: a plain seat or letter item names it, or
    /// `root` is named plain and it is root-made.
    pub compromised: bool,
    /// Whether an `ms1@` item names it, plain or with `--destroyed`.
    pub ms1_named: bool,
    /// Whether the root plate is a plate of it (it is root-made).
    pub root_plate: bool,
    /// Whether its own ms1 plate is a plate of it: it is not root-made, or
    /// an `ms1@` item names it (J3-OPEN Q4, option D).
    pub ms1_plate: bool,
    /// **No plate left**: every plate of it is named with `--destroyed`
    /// (`root` for the root plate, `ms1@` for its ms1 plate).
    pub no_plate_left: bool,
    /// A `signer@` item naming it is given with `--destroyed`.
    pub signer_destroyed: bool,
    /// A seat it fills, other than the hot seat, is among the runner's
    /// seats on some card given (spec §5f *`--held`*).
    pub held: bool,
    /// **No carrier left**: no plate left, a `signer@` item naming it
    /// given with `--destroyed`, and not `held`.
    pub no_carrier_left: bool,
    /// **Missing** (spec §5f *Carriers*, errata E161): every plate of it
    /// and a signer holding it are named, at least one of them plain, and
    /// it is not `held`: a copy may still turn up, but none is at hand. A
    /// plain `@` item names no one carrier, so it stands for the plates
    /// and the signer not named by their own items only when one of them
    /// is given with `--destroyed`.
    pub missing: bool,
}

/// A single-sig wallet a card's bundle list names, of a seed a plain item
/// names (spec §5f *Listed wallets*, errata E160): whoever holds that seed
/// spends it with no other key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListedWallet {
    /// A standard account of the seed with this letter: an entry naming the
    /// letter, or a `held` entry read for it.
    Account {
        /// The purpose.
        purpose: crate::header::Purpose,
        /// The account number.
        account: u32,
        /// The seed's letter.
        letter: u8,
    },
    /// The hot child of a child entry.
    Child(HotEntry),
}

/// Computes [`Analysis`] from `input` (spec §5f *What it computes*), once
/// the verb's steps 1 to 7 have passed: every seat, letter and item of
/// `input` is then one the positional card has.
pub fn analyse(input: &Input<'_>) -> Analysis {
    let cards = input.cards;
    let Some(pos) = cards.first() else {
        return Analysis::default();
    };
    let n = cards.len();
    let union: Option<BTreeSet<u8>> = input.root_letters.map(|r| r.union());
    let in_rl = |l: u8| union.as_ref().is_some_and(|r| r.contains(&l));
    let copy: Vec<bool> = (0..n).map(|c| input.chain.dup_of(c).is_some()).collect();
    let entries: Vec<Option<(u8, HotEntry)>> =
        (0..n).map(|c| hot_of(cards, input.chain, c)).collect();
    // The positional addendum may end before the hot seat. Its base still
    // identifies the child named by the positional `hot` item.
    let pos_entry = positional_child(cards, input.chain);
    let hot: Vec<Option<Hot>> = entries
        .iter()
        .map(|h| {
            h.map(|(seat, entry)| Hot {
                seat,
                entry,
                same_child: pos_entry.is_some_and(|p| {
                    p.parent == entry.parent && p.length == entry.length && p.index == entry.index
                }),
            })
        })
        .collect();
    let pos_hot_seat = hot[0].map(|h| h.seat);
    let all_items = || input.plain.iter().chain(input.destroyed.iter());
    let names = |it: &Item, key: &SeedKey| {
        it.seat_ref().and_then(|r| seed_key(pos, r)).as_ref() == Some(key)
    };
    let held: BTreeSet<u8> = match input.held {
        Held::None => BTreeSet::new(),
        Held::Seats(s) => s.clone(),
    };

    // Per card: the root-made seats and the runner's seats.
    let root_made: Vec<BTreeSet<u8>> = (0..n)
        .map(|c| {
            if copy[c] {
                return BTreeSet::new();
            }
            let hs = hot[c].map(|h| h.seat);
            let mut out: BTreeSet<u8> = (0..cards[c].seat_letters.len())
                .filter_map(|j| u8::try_from(j).ok())
                .filter(|&j| Some(j) != hs && in_rl(cards[c].seat_letters[usize::from(j)]))
                .collect();
            if let Some(h) = hot[c] {
                if in_rl(h.entry.parent) {
                    out.insert(h.seat);
                }
            }
            out
        })
        .collect();
    let runner: Vec<BTreeSet<u8>> = (0..n)
        .map(|c| {
            let mut out = BTreeSet::new();
            if copy[c] {
                return out;
            }
            for &i in &held {
                if Some(i) == pos_hot_seat {
                    if let Some(h) = hot[c] {
                        if h.same_child {
                            out.insert(h.seat);
                        }
                    }
                } else if let Some(k) = seed_key(pos, SeatRef::Seat(i)) {
                    out.extend(k.holds(&cards[c], hot[c].as_ref(), c == 0));
                }
            }
            out
        })
        .collect();

    // The seeds.
    let mut keys: Vec<SeedKey> = Vec::new();
    for i in 0..pos.seat_letters.len() {
        let Ok(i) = u8::try_from(i) else { continue };
        if Some(i) == pos_hot_seat {
            continue;
        }
        if let Some(k) = seed_key(pos, SeatRef::Seat(i)) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    // A letter item names the hot parent that fills no seat also on an
    // addendum that ends before the hot seat: read it from its base card.
    if let Some(h) = hot_card(cards, input.chain, 0).and_then(|c| hot[c]) {
        if !pos.seat_letters.contains(&h.entry.parent) {
            keys.push(SeedKey {
                letter: h.entry.parent,
                fp: None,
                zero_seat: None,
            });
        }
    }
    let seeds: Vec<SeedAnalysis> = keys
        .into_iter()
        .map(|key| {
            let fills: Vec<BTreeSet<u8>> = (0..n)
                .map(|c| {
                    if copy[c] {
                        BTreeSet::new()
                    } else {
                        key.fills(&cards[c], hot[c].as_ref())
                    }
                })
                .collect();
            let root_made = in_rl(key.letter);
            let compromised = input.plain.iter().any(|it| names(it, &key))
                || (root_made && input.plain.contains(&Item::Root));
            let ms1_named = all_items().any(|it| matches!(it, Item::Ms1(_)) && names(it, &key));
            let root_plate = root_made;
            let ms1_plate = !root_made || ms1_named;
            let no_plate_left = (!root_plate || input.destroyed.contains(&Item::Root))
                && (!ms1_plate
                    || input
                        .destroyed
                        .iter()
                        .any(|it| matches!(it, Item::Ms1(_)) && names(it, &key)));
            let signer_destroyed = input
                .destroyed
                .iter()
                .any(|it| matches!(it, Item::Signer(_)) && names(it, &key));
            let held = (0..n).any(|c| {
                let hs = hot[c].map(|h| h.seat);
                !copy[c]
                    && key
                        .holds(&cards[c], hot[c].as_ref(), c == 0)
                        .iter()
                        .any(|j| Some(*j) != hs && runner[c].contains(j))
            });
            let no_carrier_left = no_plate_left && signer_destroyed && !held;
            let named_as = |f: &dyn Fn(&Item) -> bool| all_items().any(f);
            let by_seed = input
                .plain
                .iter()
                .any(|it| matches!(it, Item::Seed(_)) && names(it, &key))
                && (signer_destroyed
                    || (root_plate && input.destroyed.contains(&Item::Root))
                    || input
                        .destroyed
                        .iter()
                        .any(|it| matches!(it, Item::Ms1(_)) && names(it, &key)));
            let plates_named = by_seed
                || ((!root_plate || named_as(&|it| *it == Item::Root))
                    && (!ms1_plate || ms1_named));
            let signer_named =
                by_seed || named_as(&|it| matches!(it, Item::Signer(_)) && names(it, &key));
            SeedAnalysis {
                key,
                fills,
                root_made,
                compromised,
                ms1_named,
                root_plate,
                ms1_plate,
                no_plate_left,
                signer_destroyed,
                held,
                no_carrier_left,
                missing: plates_named && signer_named && !held && !no_carrier_left,
            }
        })
        .collect();

    // Per card: T_c, the shapes, the gone seats.
    let mut out_cards: Vec<CardAnalysis> = Vec::with_capacity(n);
    for c in 0..n {
        let card = &cards[c];
        let seat_count = u8::try_from(card.seat_letters.len()).unwrap_or(u8::MAX);
        let h = hot[c];
        if copy[c] {
            out_cards.push(CardAnalysis {
                copy: true,
                seat_count,
                hot: h,
                ..CardAnalysis::default()
            });
            continue;
        }
        let mut thief = BTreeSet::new();
        for it in input.plain {
            match it {
                Item::Seed(r) | Item::Ms1(r) | Item::Signer(r) => {
                    if let Some(k) = seed_key(pos, *r) {
                        thief.extend(k.fills(card, h.as_ref()));
                    }
                }
                Item::Root => thief.extend(root_made[c].iter().copied()),
                Item::Hot => {
                    if let Some(h) = h {
                        if h.same_child {
                            thief.insert(h.seat);
                        }
                    }
                }
                Item::Mk1(_) | Item::Card | Item::Journal => {}
            }
        }
        let hot_parent_compromised = h.is_some_and(|h| {
            input.plain.iter().any(|it| {
                it.seat_ref()
                    .and_then(|r| seed_key(pos, r))
                    .is_some_and(|k| k.letter == h.entry.parent)
            }) || (input.plain.contains(&Item::Root) && in_rl(h.entry.parent))
        });
        let hot_parent_no_carrier = h.is_some_and(|h| {
            seeds
                .iter()
                .any(|s| s.no_carrier_left && s.key.letter == h.entry.parent)
        });
        let mut gone = BTreeSet::new();
        for s in seeds.iter().filter(|s| s.no_carrier_left) {
            gone.extend(
                s.fills[c]
                    .iter()
                    .copied()
                    .filter(|j| Some(*j) != h.map(|h| h.seat) && !runner[c].contains(j)),
            );
        }
        if let Some(h) = h {
            if h.same_child
                && input.destroyed.contains(&Item::Hot)
                && !runner[c].contains(&h.seat)
                && hot_parent_no_carrier
            {
                gone.insert(h.seat);
            }
        }
        let mut missing = BTreeSet::new();
        for s in seeds.iter().filter(|s| s.missing) {
            missing.extend(s.fills[c].iter().copied().filter(|j| {
                Some(*j) != h.map(|h| h.seat) && !runner[c].contains(j) && !gone.contains(j)
            }));
        }
        if let Some(h) = h {
            if h.same_child
                && all_items().any(|it| *it == Item::Hot)
                && !runner[c].contains(&h.seat)
                && !gone.contains(&h.seat)
                && seeds
                    .iter()
                    .any(|s| (s.missing || s.no_carrier_left) && s.key.letter == h.entry.parent)
            {
                missing.insert(h.seat);
            }
        }
        let shape_seats: Vec<BTreeSet<u8>> = (0..card.shape_count())
            .map(|k| shape_seats(card, k))
            .collect();
        let compromised: Vec<usize> = (0..shape_seats.len())
            .filter(|&k| !shape_seats[k].is_disjoint(&thief))
            .collect();
        let mut thief_openings: Vec<Option<Opening>> = Vec::new();
        let mut thief_later: Vec<Vec<Opening>> = Vec::new();
        for k in 0..shape_seats.len() {
            let mut list = if compromised.contains(&k) {
                openings_list_at_most(card, k, &thief, At::Zero, input.tip)
            } else {
                Vec::new()
            }
            .into_iter();
            thief_openings.push(list.next());
            thief_later.push(list.collect());
        }
        out_cards.push(CardAnalysis {
            copy: false,
            seat_count,
            thief,
            shape_seats,
            compromised,
            thief_openings,
            thief_later,
            root_made: root_made[c].clone(),
            runner: runner[c].clone(),
            gone,
            missing,
            hot: h,
            hot_parent_compromised,
            hot_parent_no_carrier,
        });
    }

    // The named seats of the positional card.
    let mut named = BTreeSet::new();
    for it in all_items() {
        match it {
            Item::Seed(r) | Item::Ms1(r) | Item::Signer(r) => {
                if let Some(k) = seed_key(pos, *r) {
                    named.extend(k.fills(pos, hot[0].as_ref()));
                }
            }
            Item::Root => named.extend(root_made[0].iter().copied()),
            Item::Hot => named.extend(pos_hot_seat),
            Item::Mk1(_) | Item::Card | Item::Journal => {}
        }
    }

    // The sweep order.
    let mut sweep_order: Vec<(usize, usize)> = Vec::new();
    for (c, ca) in out_cards.iter().enumerate() {
        sweep_order.extend(ca.compromised.iter().map(|&k| (c, k)));
    }
    sweep_order.sort_by_key(|&(c, k)| match &out_cards[c].thief_openings[k] {
        Some(o) => (false, o.wait, o.relative_seconds(), c, k),
        None => (true, 0, 0, c, k),
    });

    // The listed wallets of the compromised seeds.
    let child = positional_child(cards, input.chain);
    let mut stolen: BTreeSet<u8> = input
        .plain
        .iter()
        .filter_map(|it| seed_key(pos, it.seat_ref()?).map(|k| k.letter))
        .collect();
    if input.plain.contains(&Item::Root) {
        stolen.extend(union.iter().flatten().copied());
    }
    let mut listed: Vec<(usize, ListedWallet)> = Vec::new();
    for (c, card) in cards.iter().enumerate() {
        if copy[c] {
            continue;
        }
        let entries = card.header.bundle.as_deref().unwrap_or(&[]);
        let device = child.filter(|_| input.plain.contains(&Item::Hot));
        for w in listed_wallets(entries, &stolen, device) {
            if !listed.iter().any(|(_, x)| *x == w) {
                listed.push((c, w));
            }
        }
    }

    // The live chain.
    let live_base = input.chain.live_base_of(0);
    let live_cards: Vec<usize> = match live_base {
        Some(b) => {
            let mut v = vec![b];
            v.extend((0..n).filter(|&i| {
                cards[i].header.is_addendum()
                    && !copy[i]
                    && !input.chain.is_retired(i)
                    && input.chain.live_base_of(i) == Some(b)
            }));
            v
        }
        None => vec![0],
    };
    let alone = live_base.is_none() && pos.header.is_addendum();
    let new_seats = new_seats_of(pos);
    let mut live_compromised = BTreeSet::new();
    let mut live_gone = BTreeSet::new();
    for &c in &live_cards {
        live_compromised.extend(out_cards[c].thief.iter().copied());
        live_gone.extend(out_cards[c].gone.iter().copied());
    }
    if alone {
        live_compromised.retain(|j| new_seats.contains(j));
        live_gone.retain(|j| new_seats.contains(j));
    }
    let live_hot = live_base.and_then(|b| hot[b]);
    let mut at43_seats = live_gone.clone();
    if let (Some(b), Some(h)) = (live_base, live_hot) {
        if out_cards[b].hot_parent_no_carrier {
            at43_seats.insert(h.seat);
        }
    }
    let replaced: BTreeSet<u8> = live_compromised.union(&at43_seats).copied().collect();
    Analysis {
        cards: out_cards,
        seeds,
        named,
        sweep_order,
        live_base,
        live_cards,
        live_hot,
        live_compromised,
        live_gone,
        at43_seats,
        replaced,
        child,
        listed,
    }
}

/// The wallets the bundle entries `entries` name that whoever holds a seed
/// of a letter in `stolen`, or the hot device holding the child `device`,
/// spends with no other key (spec §5f *Listed wallets*), in the list's
/// order.
pub fn listed_wallets(
    entries: &[crate::header::BundleEntry],
    stolen: &BTreeSet<u8>,
    device: Option<HotEntry>,
) -> Vec<ListedWallet> {
    use crate::header::{AccountSeed, BundleEntry};
    let same = |a: &HotEntry, b: &HotEntry| {
        a.parent == b.parent && a.length == b.length && a.index == b.index
    };
    let mut out = Vec::new();
    for e in entries {
        let BundleEntry::Account {
            seed,
            purpose,
            account,
        } = e
        else {
            continue;
        };
        let of = |letter: u8| ListedWallet::Account {
            purpose: *purpose,
            account: *account,
            letter,
        };
        match seed {
            AccountSeed::Held => out.extend(stolen.iter().map(|l| of(*l))),
            AccountSeed::Letter {
                letter,
                child: None,
            } => out.extend(stolen.contains(letter).then(|| of(*letter))),
            AccountSeed::Letter { child: Some(_), .. } => {
                for h in crate::handout::child_entries(std::slice::from_ref(e)) {
                    if stolen.contains(&h.parent) || device.is_some_and(|d| same(&d, &h)) {
                        out.push(ListedWallet::Child(h));
                    }
                }
            }
        }
    }
    out
}

/// The wallets the cards given list by name of the seed of letter `l`: each
/// account entry with that letter and each child entry with it as the
/// parent, each once (AT86 on a letter no seat has, errata E160). A `held`
/// entry names no letter and is left out.
pub fn listed_of(cards: &[Card], chain: &Chain, l: u8) -> Vec<ListedWallet> {
    use crate::header::{AccountSeed, BundleEntry};
    let mut out: Vec<ListedWallet> = Vec::new();
    for (c, card) in cards.iter().enumerate() {
        if chain.dup_of(c).is_some() {
            continue;
        }
        let named: Vec<BundleEntry> = card
            .header
            .bundle
            .iter()
            .flatten()
            .filter(|e| {
                matches!(
                    e,
                    BundleEntry::Account {
                        seed: AccountSeed::Letter { .. },
                        ..
                    }
                )
            })
            .copied()
            .collect();
        for w in listed_wallets(&named, &BTreeSet::from([l]), None) {
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// What a letter is on a card ([`elsewhere`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The letter of cold seat `@<i>`.
    Cold(u8),
    /// The letter of hot seat `@<h>`'s child.
    Hot(u8),
    /// The letter of hot seat `@<h>`'s parent, which fills no cold seat.
    HotParent(u8),
}

/// The first card given with `--card`, in the order given, on which seed
/// letter `l` fills a seat (or is the hot seat's parent), and what it is
/// there (spec §5f step 7, AT86, errata E160); a second copy of a card is
/// passed over.
pub fn elsewhere(cards: &[Card], chain: &Chain, l: u8) -> Option<(usize, Place)> {
    (1..cards.len())
        .filter(|&c| chain.dup_of(c).is_none())
        .find_map(|c| {
            let hot = hot_card(cards, chain, c).and_then(|j| {
                let h = crate::chain::hot_seat(&cards[j])?;
                let list = cards[j].header.bundle.as_deref().unwrap_or(&[]);
                Some((h, crate::handout::child_entries(list).first()?.parent))
            });
            let h = hot.map(|(h, _)| h);
            let letters = &cards[c].seat_letters;
            let seat = |cold: bool| {
                (0..=u8::MAX)
                    .zip(letters)
                    .find(|&(i, &x)| x == l && (Some(i) != h) == cold)
                    .map(|(i, _)| i)
            };
            let place = match (seat(true), seat(false), hot) {
                (Some(i), _, _) => Place::Cold(i),
                (_, Some(i), _) => Place::Hot(i),
                (_, _, Some((h, parent))) if parent == l => Place::HotParent(h),
                _ => return None,
            };
            Some((c, place))
        })
}

/// The first card given that replaced a card not given, and that card's
/// digest (spec §5f step 7, AT86, errata E160).
pub fn replaced_not_given(cards: &[Card], chain: &Chain) -> Option<(usize, [u8; 8])> {
    all_replaced_not_given(cards, chain).into_iter().next()
}

/// Every card given that replaced a card not given, with that card's digest
/// (`export`'s warning, errata E165); a card given twice counts once.
pub fn all_replaced_not_given(cards: &[Card], chain: &Chain) -> Vec<(usize, [u8; 8])> {
    use crate::header::CardLink;
    (0..cards.len())
        .filter(|&c| chain.dup_of(c).is_none())
        .filter_map(|c| match cards[c].header.link {
            Some(CardLink::Successor { pred_digest, .. }) if chain.link_of(c).is_none() => {
                Some((c, pred_digest))
            }
            _ => None,
        })
        .collect()
}

/// The positional card's hot child: the child entry of its bundle list (at
/// most one, spec §3 *Bundle list*), whether or not the card has a hot
/// seat; an addendum's is its own base card's, else its live base card's,
/// when that card is given.
pub fn positional_child(cards: &[Card], chain: &Chain) -> Option<HotEntry> {
    let card = cards.get(hot_card(cards, chain, 0)?)?;
    crate::handout::child_entries(card.header.bundle.as_deref().unwrap_or(&[]))
        .into_iter()
        .next()
}

/// The card whose bundle list names card `c`'s hot child: `c`, or, for an
/// addendum (which carries no bundle list, spec §5d), its own base card
/// ([`own_base_of`]), else its live base card, when that card is given.
pub fn hot_card(cards: &[Card], chain: &Chain, c: usize) -> Option<usize> {
    if cards.get(c)?.header.is_addendum() {
        own_base_of(cards, c).or_else(|| chain.live_base_of(c))
    } else {
        Some(c)
    }
}

impl Analysis {
    /// The seed `r` names (a seat of the positional card, or a letter),
    /// among [`Analysis::seeds`].
    pub fn seed_of(&self, input: &Input<'_>, r: SeatRef) -> Option<&SeedAnalysis> {
        let key = seed_key(input.cards.first()?, r)?;
        self.seeds.iter().find(|s| s.key == key)
    }

    /// [`openings`] on shape `k` of card `c`.
    pub fn opening(
        &self,
        input: &Input<'_>,
        c: usize,
        k: usize,
        seats: &BTreeSet<u8>,
        at: At,
    ) -> Option<Opening> {
        openings(input.cards.get(c)?, k, seats, at, input.tip)
    }

    /// [`slot_epochs`] of slot `s` of shape `k` of card `c`.
    pub fn slot_epochs(
        &self,
        input: &Input<'_>,
        c: usize,
        k: usize,
        s: usize,
    ) -> Option<SlotEpochs> {
        slot_epochs(input.cards.get(c)?, k, s, input.tip)
    }

    /// The surviving seats of card `c` (AT43): its card seats that are
    /// neither gone nor missing.
    pub fn survivors(&self, c: usize) -> BTreeSet<u8> {
        let Some(ca) = self.cards.get(c) else {
            return BTreeSet::new();
        };
        (0..ca.seat_count)
            .filter(|j| !ca.gone.contains(j) && !ca.missing.contains(j))
            .collect()
    }

    /// The seats AT48's "With \<letters\>" clause may draw on, on card `c`:
    /// its card seats not in \<U\> (the runner's seats on `c`), not in `T_c`
    /// and not gone (spec §5f *AT48*).
    pub fn at48_draw(&self, c: usize) -> BTreeSet<u8> {
        let Some(ca) = self.cards.get(c) else {
            return BTreeSet::new();
        };
        (0..ca.seat_count)
            .filter(|j| !ca.runner.contains(j) && !ca.thief.contains(j) && !ca.gone.contains(j))
            .collect()
    }

    /// AT48's shortfall on shape `k` of card `c`: [`shortfall`] with \<U\>
    /// the runner's seats on `c` and the seats [`Analysis::at48_draw`]
    /// gives.
    pub fn shortfall(&self, input: &Input<'_>, c: usize, k: usize) -> Option<Shortfall> {
        let ca = self.cards.get(c)?;
        shortfall(
            input.cards.get(c)?,
            k,
            &ca.runner,
            &self.at48_draw(c),
            input.tip,
        )
    }

    /// The letter of live chain seat `i` (spec §5f *The live chain's
    /// seats*): the letter the first live card that has the seat gives it
    /// (the hot seat's: its child letter).
    pub fn live_letter(&self, input: &Input<'_>, i: u8) -> Option<u8> {
        self.live_cards.iter().find_map(|&c| {
            input
                .cards
                .get(c)?
                .seat_letters
                .get(usize::from(i))
                .copied()
        })
    }
}

// ---- step L: what `mr lost-or-stolen` computes (spec §5f *What it computes*) ----

use crate::paths::{Path, Quorum};

/// Which members a seat set's opening on a shape is read at (spec §5f
/// *Paths*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Members (0, s), s each slot of the shape: the thief's keys `T_c`
    /// (the verdict, the sweep order), "the least over the members (0, s)".
    Zero,
    /// Members (e_s, s), s each slot of the shape, e_s each slot's lowest
    /// epoch whose absolute locks are all unreached at the tip, else its
    /// last valid epoch E_s: the surviving seats (AT43) and \<U\> (AT48).
    Es,
    /// One member (e, s) alone (the older-epoch line's "a valid member (e,
    /// s), e ≠ e_s, could change a line").
    Member {
        /// The epoch e.
        e: u64,
        /// The slot s.
        s: usize,
    },
}

/// An opening's absolute part (spec §5f *Paths*): its path's latest
/// absolute lock, unreached at the tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abs {
    /// "at height \<h\>": the lock's height.
    Height(i64),
    /// "at time \<t\> (≈ \<date\>)": the lock's unix time.
    Time(i64),
}

/// An opening's relative part (spec §5f *Paths*): its path's longest
/// relative lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rel {
    /// "\<n\> blocks after each deposit": n.
    Blocks(i64),
    /// "\<d\> days after each deposit": its value field (units of 512 s)
    /// and d, `v · 512 s` rounded down to days.
    Time {
        /// The lock's value field v (units of 512 s).
        units: i64,
        /// d = ⌊v · 512 / 86,400⌋.
        days: i64,
    },
}

/// A path's opening (spec §5f *Paths*: "A path's **opening** is …").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// **now**: every absolute lock reached, no relative lock.
    Now,
    /// Every absolute lock reached and a relative lock: "\<n\> blocks after
    /// each deposit", which a verdict reads as **now to old deposits**
    /// (wait 0; J3-OPEN Q3, option D).
    Relative(Rel),
    /// **at height \<h\>** (or at time \<t\>): the latest absolute lock
    /// unreached, no relative lock.
    Absolute(Abs),
    /// **at height \<h\>, and \<n\> blocks after each deposit**: both, the
    /// absolute one unreached.
    Both(Abs, Rel),
}

/// A seat set's opening on a shape (spec §5f *Paths*): the path it signs
/// with the least wait, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    /// The path's opening.
    pub form: Form,
    /// Its wait, in blocks from the tip: its absolute part's (height − tip
    /// height, or (time − tip time) / 600 rounded up and at least 1 for a
    /// time lock equal to the tip's time, except in [`openings_at_most`],
    /// the thief's reading, where it is 0), 0 when every absolute lock is
    /// reached; a relative part adds nothing.
    pub wait: i64,
    /// The member's epoch e.
    pub epoch: u64,
    /// The member's slot s.
    pub slot: usize,
    /// The path's place in `member_key_sets(e, s)`, from 0.
    pub path_index: usize,
    /// The path, its keys in card seats (`CardSeatMap::path_to_card`).
    pub path: Path,
    /// What signs it, in card seats (`CardSeatMap::quorum_to_card`).
    pub quorum: Quorum,
    /// The smallest minimal signing set of the path within the seat set,
    /// card seats (ties: the lowest seat numbers, as `member_key_sets`
    /// orders its sets: by size, then by seats).
    pub signers: BTreeSet<u8>,
}

/// The opening on shape `k` of `card` of the card seats `seats`, read at
/// the members `at` (spec §5f *Paths*): the opening of the path the set
/// signs with the least wait (ties: the path with the shortest relative
/// lock, none first, then the lower slot, then the path's order in
/// `member_key_sets`; [`Opening::order`]);
/// `None` when it signs no path of the shape (or `k` is past the card's
/// shapes). Each path's keys and signing sets are read from
/// `Evaluator::member_key_sets` and mapped to card seats by the shape's
/// [`crate::paths::CardSeatMap`] before they are compared with `seats`
/// (review r4 I-1); a member that is not valid, or that
/// `member_key_sets` refuses, holds no path.
pub fn openings(card: &Card, k: usize, seats: &BTreeSet<u8>, at: At, tip: Tip) -> Option<Opening> {
    openings_list(card, k, seats, at, tip).into_iter().next()
}

/// [`openings`] for the thief's keys `T_c` (spec §5f *Paths*; E102, Brian's
/// ruling of 2026-11-23): a time lock equal to the tip's time counts as
/// reached, so urgency errs early.
pub fn openings_at_most(
    card: &Card,
    k: usize,
    seats: &BTreeSet<u8>,
    at: At,
    tip: Tip,
) -> Option<Opening> {
    openings_list_at_most(card, k, seats, at, tip)
        .into_iter()
        .next()
}

/// Every opening on shape `k` of `card` of the card seats `seats`, read at
/// the members `at`, that is not later than another one for every deposit
/// (spec §5f *Paths*, errata E158): of two paths with the same opening the
/// first in [`Opening::order`], and no path that another one precedes for
/// every deposit ([`Opening::precedes`]). In [`Opening::order`]; the first
/// is what [`openings`] gives; empty when the set signs no path.
pub fn openings_list(
    card: &Card,
    k: usize,
    seats: &BTreeSet<u8>,
    at: At,
    tip: Tip,
) -> Vec<Opening> {
    openings_with(card, k, seats, at, tip, false)
}

/// [`openings_list`] for the thief's keys `T_c`, a time lock equal to the
/// tip's time counted as reached ([`openings_at_most`]).
pub fn openings_list_at_most(
    card: &Card,
    k: usize,
    seats: &BTreeSet<u8>,
    at: At,
    tip: Tip,
) -> Vec<Opening> {
    openings_with(card, k, seats, at, tip, true)
}

fn openings_with(
    card: &Card,
    k: usize,
    seats: &BTreeSet<u8>,
    at: At,
    tip: Tip,
    at_most: bool,
) -> Vec<Opening> {
    let Ok(shape) = card.shape(k) else {
        return Vec::new();
    };
    let ev = shape.evaluator();
    let map = shape.card_seat_map();
    let members: Vec<(u64, usize)> = match at {
        At::Zero => (0..ev.slot_count()).map(|s| (0, s)).collect(),
        At::Es => (0..ev.slot_count())
            .filter_map(|s| slot_epochs(card, k, s, tip).map(|x| (x.e_s, s)))
            .collect(),
        At::Member { e, s } => vec![(e, s)],
    };
    // One opening per form, the first in `Opening::order`.
    let mut firsts: Vec<Opening> = Vec::new();
    for (e, s) in members {
        if !ev.member_valid(e, s) {
            continue;
        }
        let Ok(sets) = ev.member_key_sets(e, s) else {
            continue;
        };
        for (path_index, (path, quorum)) in map.key_sets_to_card(&sets).into_iter().enumerate() {
            let Some(signers) = smallest_within(ev, &map, s, &path, &quorum, seats) else {
                continue;
            };
            let (form, wait) = form_of(&path.locks, tip, at_most);
            let o = Opening {
                form,
                wait,
                epoch: e,
                slot: s,
                path_index,
                path,
                quorum,
                signers,
            };
            match firsts.iter_mut().find(|f| f.form == o.form) {
                Some(f) if o.order() < f.order() => *f = o,
                Some(_) => {}
                None => firsts.push(o),
            }
        }
    }
    firsts.sort_by_key(Opening::order);
    let kept: Vec<bool> = firsts
        .iter()
        .map(|o| !firsts.iter().any(|p| p.form != o.form && p.precedes(o)))
        .collect();
    let mut kept = kept.into_iter();
    firsts.retain(|_| kept.next() == Some(true));
    firsts
}

impl Opening {
    /// Whether its wait is 0: it is now, or now to old deposits.
    pub fn wait_zero(&self) -> bool {
        self.wait == 0
    }

    /// Its relative part, `None` when it has none.
    pub fn relative(&self) -> Option<Rel> {
        match self.form {
            Form::Relative(r) | Form::Both(_, r) => Some(r),
            Form::Now | Form::Absolute(_) => None,
        }
    }

    /// Its absolute part, `None` when it has none.
    pub fn absolute(&self) -> Option<Abs> {
        match self.form {
            Form::Absolute(a) | Form::Both(a, _) => Some(a),
            Form::Now | Form::Relative(_) => None,
        }
    }

    /// The order of *Paths*' ties (errata E158): the least wait, then the
    /// shortest relative lock (none first; 600 s a block, 512 s a time
    /// unit), then the lower slot, then the path's order.
    pub fn order(&self) -> (i64, i64, usize, usize) {
        (
            self.wait,
            self.relative_seconds(),
            self.slot,
            self.path_index,
        )
    }

    /// Its relative lock in seconds, 0 when it has none: 600 s a block,
    /// 512 s a time unit.
    pub fn relative_seconds(&self) -> i64 {
        match self.relative() {
            None => 0,
            Some(Rel::Blocks(n)) => n * 600,
            Some(Rel::Time { units, .. }) => units * 512,
        }
    }

    /// Whether this opening is at least as early as `other` for every
    /// deposit (errata E158): its absolute part is none, or on `other`'s
    /// axis and not later; and its relative part is none, or of `other`'s
    /// kind and not longer. Parts on two axes, or of two kinds, are not
    /// compared.
    pub fn precedes(&self, other: &Opening) -> bool {
        let abs = match (self.absolute(), other.absolute()) {
            (None, _) => true,
            (Some(Abs::Height(a)), Some(Abs::Height(b)))
            | (Some(Abs::Time(a)), Some(Abs::Time(b))) => a <= b,
            _ => false,
        };
        let rel = match (self.relative(), other.relative()) {
            (None, _) => true,
            (Some(Rel::Blocks(a)), Some(Rel::Blocks(b))) => a <= b,
            (Some(Rel::Time { units: a, .. }), Some(Rel::Time { units: b, .. })) => a <= b,
            _ => false,
        };
        abs && rel
    }
}

/// Slot s's e_s and E_s (spec §5f *Paths*; review r1 I-5, r2 I-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotEpochs {
    /// e_s: the lowest epoch e at which every absolute lock of member (e,
    /// s) that moves with the epoch is unreached at the tip, e over the
    /// slot's valid members; E_s when none has them all unreached.
    pub e_s: u64,
    /// E_s, the slot's last valid epoch: its valid members are (0, s) …
    /// (E_s, s) (spec §5 *Member (e, s) is valid*).
    pub last: u64,
}

/// Slot `s` of shape `k` of `card`'s [`SlotEpochs`] at `tip`; `None` when
/// the slot has no valid member. A lock is reached as spec §6 *Ranges and
/// bounds* defines it: a height lock at most `--height`, a time lock below
/// `--time` (BIP 113), as `member --for-spend` reads it (J3-OPEN-R1 Q3,
/// option D; E102). A lock the slot's row sets by `open` stays at its
/// kind's minimum at every epoch and is not asked for (errata E159). Every
/// lock value is non-decreasing in e (spec §5), so the epochs with every
/// other lock unreached are the ones from e_s on, found by bisection.
pub fn slot_epochs(card: &Card, k: usize, s: usize, tip: Tip) -> Option<SlotEpochs> {
    let ev = card.shape(k).ok()?.evaluator();
    let last = ev.last_valid_epoch(s)?;
    let unreached = |e: u64| {
        ev.member(e, s).is_ok_and(|m| {
            m.locks.iter().filter(|l| !l.open).all(|l| match l.kind {
                AbsKind::Height => l.value > tip.height,
                AbsKind::Time => l.value >= tip.time,
            })
        })
    };
    if !unreached(last) {
        return Some(SlotEpochs { e_s: last, last });
    }
    let (mut lo, mut hi) = (0u64, last);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if unreached(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Some(SlotEpochs { e_s: lo, last })
}

/// The card seats shape `k` of `card` uses: the placeholders of its
/// template (`Walk::root`'s keys), each mapped to its card seat (spec §5f
/// *Compromised seeds, seats and shapes*: "a shape that uses a
/// compromised seat"); empty past the card's shapes.
pub fn shape_seats(card: &Card, k: usize) -> BTreeSet<u8> {
    let Ok(shape) = card.shape(k) else {
        return BTreeSet::new();
    };
    let mut keys = Vec::new();
    shape.evaluator().walk().root.key_order(&mut keys);
    shape
        .card_seat_map()
        .set_to_card(&keys.into_iter().collect())
}

/// AT48's shortfall (spec §5f *AT48*): the fewest seats of a set it may
/// draw on that, with \<U\>, sign a path whose opening is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortfall {
    /// Every alternative of that size, card seats, each once, in order
    /// (by seats), at most [`crate::paths::MAX_KEY_SETS`] of them (the
    /// first, in that order); `[{}]` when \<U\> alone signs such a path.
    pub alternatives: Vec<BTreeSet<u8>>,
    /// The member's epoch e_s of the path.
    pub epoch: u64,
    /// The member's slot.
    pub slot: usize,
    /// The path's place in `member_key_sets(e_s, s)`.
    pub path_index: usize,
    /// The path, in card seats.
    pub path: Path,
    /// What signs it, in card seats.
    pub quorum: Quorum,
}

/// The [`Shortfall`] of \<U\> `u` on shape `k` of `card`, drawing on the
/// card seats `draw` (AT48: seats not in \<U\>, not in `T_c`, not gone),
/// over the paths whose opening is now at the members (e_s, s), s each
/// slot (spec §5f *Paths*: \<U\>'s "With \<letters\>" clause reads them
/// there): the path needing the fewest seats of `draw` (ties: the lower
/// slot, then the path's order in `member_key_sets`), with the
/// alternatives of that size on that path, at most
/// [`crate::paths::MAX_KEY_SETS`] of them (the first, in order); `None`
/// when no such path can be signed with `draw`.
pub fn shortfall(
    card: &Card,
    k: usize,
    u: &BTreeSet<u8>,
    draw: &BTreeSet<u8>,
    tip: Tip,
) -> Option<Shortfall> {
    let shape = card.shape(k).ok()?;
    let ev = shape.evaluator();
    let map = shape.card_seat_map();
    let mut best: Option<Shortfall> = None;
    for s in 0..ev.slot_count() {
        let Some(se) = slot_epochs(card, k, s, tip) else {
            continue;
        };
        if !ev.member_valid(se.e_s, s) {
            continue;
        }
        let Ok(sets) = ev.member_key_sets(se.e_s, s) else {
            continue;
        };
        for (path_index, (path, quorum)) in map.key_sets_to_card(&sets).into_iter().enumerate() {
            if form_of(&path.locks, tip, false).0 != Form::Now {
                continue;
            }
            let Some(alternatives) = fewest_with(ev, &map, s, &path, &quorum, u, draw) else {
                continue;
            };
            let d = alternatives.first().map_or(0, BTreeSet::len);
            if best
                .as_ref()
                .is_none_or(|b| d < b.alternatives.first().map_or(0, BTreeSet::len))
            {
                best = Some(Shortfall {
                    alternatives,
                    epoch: se.e_s,
                    slot: s,
                    path_index,
                    path,
                    quorum,
                });
            }
        }
    }
    best
}

/// The seed a seat of `card` (the positional card) or a letter names
/// (spec §5f *Seats and seeds of an ITEM*): the seat's letter and its
/// Fingerprints entry, or the letter alone; `None` for a seat the card
/// does not have.
pub fn seed_key(card: &Card, r: SeatRef) -> Option<SeedKey> {
    match r {
        SeatRef::Seat(i) => Some(SeedKey {
            letter: *card.seat_letters.get(usize::from(i))?,
            fp: card
                .card_seats()
                .fingerprints
                .get(usize::from(i))
                .copied()
                .flatten(),
            zero_seat: card
                .card_seats()
                .fingerprints
                .get(usize::from(i))
                .copied()
                .flatten()
                .filter(|f| *f == Fingerprint::default())
                .map(|_| i),
        }),
        SeatRef::Letter(l) => Some(SeedKey {
            letter: l,
            fp: None,
            zero_seat: None,
        }),
    }
}

/// Addendum `c`'s own base card among `cards`: the base card whose set id
/// is its `parent_set_id`, retired or not (spec §5f *Seats and seeds of an
/// ITEM*; J3 plan review r1 L I-1); `None` for a base card or when that
/// card is not given.
pub fn own_base_of(cards: &[Card], c: usize) -> Option<usize> {
    match cards.get(c)?.header.link {
        Some(crate::header::CardLink::Addendum { parent_set_id, .. }) => {
            (0..cards.len()).find(|&j| {
                !cards[j].header.is_addendum() && *cards[j].set_id().as_bytes() == parent_set_id
            })
        }
        _ => None,
    }
}

/// Card `c`'s hot seat and hot entry: the seat whose letter is the child
/// letter of its bundle list's child entry (`chain::hot_seat`), and that
/// entry; an addendum's (which carries no bundle list, spec §5d) are its
/// own base card's ([`own_base_of`]), else its live base card's, when that
/// card is given and the seat is one the addendum has.
fn hot_of(cards: &[Card], chain: &Chain, c: usize) -> Option<(u8, HotEntry)> {
    let card = cards.get(hot_card(cards, chain, c)?)?;
    let seat = crate::chain::hot_seat(card)?;
    let letter = *card.seat_letters.get(usize::from(seat))?;
    let entry = crate::handout::child_entries(card.header.bundle.as_deref().unwrap_or(&[]))
        .into_iter()
        .find(|h| h.child_letter == letter)?;
    (usize::from(seat) < cards[c].seat_letters.len()).then_some((seat, entry))
}

/// An addendum's new seats, m_a − n_new … m_a − 1 (spec §5d *The
/// addendum*); none on a base card.
fn new_seats_of(card: &Card) -> BTreeSet<u8> {
    match card.header.link {
        Some(crate::header::CardLink::Addendum { n_new, .. }) => {
            let m = u8::try_from(card.seat_letters.len()).unwrap_or(u8::MAX);
            (m.saturating_sub(n_new)..m).collect()
        }
        _ => BTreeSet::new(),
    }
}

/// A path's opening and wait from its locks (spec §5f *Paths*): the
/// latest absolute lock (the one with the most wait; on a tie a height
/// lock) when one is unreached, the longest relative lock (at 600 s a
/// block against 512 s a unit; on a tie a block lock).
fn form_of(locks: &[PathLock], tip: Tip, at_most: bool) -> (Form, i64) {
    let mut abs: Option<(i64, Abs)> = None;
    for l in locks.iter().filter(|l| l.kind.is_absolute()) {
        let (w, a) = match l.kind {
            LockKind::Height => ((l.value - tip.height).max(0), Abs::Height(l.value)),
            _ => (
                if at_most {
                    ((l.value - tip.time).max(0) + 599) / 600
                } else if l.value < tip.time {
                    0
                } else {
                    ((l.value - tip.time + 599) / 600).max(1)
                },
                Abs::Time(l.value),
            ),
        };
        let better = abs.as_ref().is_none_or(|(bw, ba)| {
            w > *bw || (w == *bw && matches!(a, Abs::Height(_)) && matches!(ba, Abs::Time(_)))
        });
        if better {
            abs = Some((w, a));
        }
    }
    let wait = abs.as_ref().map_or(0, |(w, _)| *w);
    let abs = abs.filter(|(w, _)| *w > 0).map(|(_, a)| a);
    let mut rel: Option<(i64, Rel)> = None;
    for l in locks.iter().filter(|l| !l.kind.is_absolute()) {
        let (sec, r) = match l.kind {
            LockKind::Blocks => (l.value * 600, Rel::Blocks(l.value)),
            _ => (
                l.value * 512,
                Rel::Time {
                    units: l.value,
                    days: l.value * 512 / 86_400,
                },
            ),
        };
        let better = rel.as_ref().is_none_or(|(bs, br)| {
            sec > *bs
                || (sec == *bs && matches!(r, Rel::Blocks(_)) && matches!(br, Rel::Time { .. }))
        });
        if better {
            rel = Some((sec, r));
        }
    }
    let form = match (abs, rel.map(|(_, r)| r)) {
        (None, None) => Form::Now,
        (None, Some(r)) => Form::Relative(r),
        (Some(a), None) => Form::Absolute(a),
        (Some(a), Some(r)) => Form::Both(a, r),
    };
    (form, wait)
}

/// Whether the card seats `set` sign `path` of slot `s` by the tree
/// (`Evaluator::min_signers_within`, called in the shape's local seats;
/// it reads the path's leaves and locks, never its keys).
fn signs_by_tree(
    ev: &crate::eval::Evaluator,
    map: &crate::paths::CardSeatMap,
    s: usize,
    path: &Path,
    set: &BTreeSet<u8>,
) -> bool {
    ev.min_signers_within(s, path, &map.set_to_local(set))
        .ok()
        .flatten()
        .is_some()
}

/// The smallest minimal signing set of `path` within the card seats
/// `seats` (ties: the lowest seat numbers): the first of its
/// [`Quorum::Sets`] within `seats` (they are ordered by size, then by
/// seats); past `MAX_KEY_SETS` ([`Quorum::Groups`], [`Quorum::Over`]),
/// the first subset of `seats` among the path's keys, by seats, of the
/// fewest seats that sign it by the tree, among the first `MAX_KEY_SETS`
/// subsets of that size; past those, the set left by dropping seats from
/// the highest while the rest still sign with that many (spec §5f
/// *AT38*). `None` when `seats` do not sign it.
fn smallest_within(
    ev: &crate::eval::Evaluator,
    map: &crate::paths::CardSeatMap,
    s: usize,
    path: &Path,
    quorum: &Quorum,
    seats: &BTreeSet<u8>,
) -> Option<BTreeSet<u8>> {
    if let Quorum::Sets(v) = quorum {
        return v.iter().find(|x| x.is_subset(seats)).cloned();
    }
    let cand: Vec<u8> = path.keys.intersection(seats).copied().collect();
    let all: BTreeSet<u8> = cand.iter().copied().collect();
    // The fewest seats of `cand` that sign, read from the tree in one pass,
    // so no smaller size is tried and no subset list is built.
    let m = ev
        .min_signers_within(s, path, &map.set_to_local(&all))
        .ok()
        .flatten()?;
    // The m-subsets one at a time, in lexicographic order, at most
    // MAX_KEY_SETS of them; past that, the greedy smallest set.
    let mut idx: Vec<usize> = (0..m).collect();
    for _ in 0..crate::paths::MAX_KEY_SETS {
        let x: BTreeSet<u8> = idx.iter().map(|&i| cand[i]).collect();
        if signs_by_tree(ev, map, s, path, &x) {
            return Some(x);
        }
        if !next_combination(&mut idx, cand.len()) {
            return None;
        }
    }
    let mut x = all;
    for i in x.clone().into_iter().rev() {
        x.remove(&i);
        let still = ev
            .min_signers_within(s, path, &map.set_to_local(&x))
            .ok()
            .flatten()
            == Some(m);
        if !still {
            x.insert(i);
        }
    }
    (x.len() == m).then_some(x)
}

/// The next `idx.len()`-combination of `0..n` in lexicographic order, in
/// place; `false` after the last.
fn next_combination(idx: &mut [usize], n: usize) -> bool {
    let d = idx.len();
    let mut i = d;
    while i > 0 {
        i -= 1;
        if idx[i] < n - d + i {
            idx[i] += 1;
            for j in i + 1..d {
                idx[j] = idx[j - 1] + 1;
            }
            return true;
        }
    }
    false
}

/// The fewest seats of `draw` that with `u` sign `path`, every
/// alternative of that size (in order), at most [`MAX_KEY_SETS`] of them
/// (the first, in that order; spec §5f *AT48*'s \<letters\>); `None` when
/// `u` and `draw` together do not sign it.
///
/// [`MAX_KEY_SETS`]: crate::paths::MAX_KEY_SETS
fn fewest_with(
    ev: &crate::eval::Evaluator,
    map: &crate::paths::CardSeatMap,
    s: usize,
    path: &Path,
    quorum: &Quorum,
    u: &BTreeSet<u8>,
    draw: &BTreeSet<u8>,
) -> Option<Vec<BTreeSet<u8>>> {
    if let Quorum::Sets(v) = quorum {
        let needs: BTreeSet<BTreeSet<u8>> = v
            .iter()
            .map(|m| m.difference(u).copied().collect::<BTreeSet<u8>>())
            .filter(|need| need.is_subset(draw))
            .collect();
        let d = needs.iter().map(BTreeSet::len).min()?;
        return Some(needs.into_iter().filter(|x| x.len() == d).collect());
    }
    let cand: Vec<u8> = path
        .keys
        .intersection(draw)
        .filter(|x| !u.contains(x))
        .copied()
        .collect();
    let all: BTreeSet<u8> = cand.iter().chain(u.iter()).copied().collect();
    // The fewest seats of `cand` that with `u` sign, read from the tree in
    // one pass (the seats of `u` not counted), so no smaller size is tried.
    let d = ev.min_extra_signers_within(s, path, &map.set_to_local(&all), &map.set_to_local(u))?;
    // The d-subsets that sign, in lexicographic order, at most MAX_KEY_SETS
    // of them: a prefix is kept only while some d-subset that holds it
    // signs (read from the tree, the prefix and `u` free, over it and the
    // seats after it), so every prefix tried leads to a set kept.
    let mut alts: Vec<BTreeSet<u8>> = Vec::new();
    fewest_walk(
        ev,
        map,
        s,
        path,
        &cand,
        u,
        d,
        &mut BTreeSet::new(),
        0,
        &mut alts,
        crate::paths::MAX_KEY_SETS,
    );
    (!alts.is_empty()).then_some(alts)
}

/// [`fewest_with`]'s walk: every d-subset of `cand` that holds `pre`, takes
/// its other seats from `cand[from..]` and signs with `u`, in
/// lexicographic order, pushed to `alts` until it holds `cap`.
#[allow(clippy::too_many_arguments)]
fn fewest_walk(
    ev: &crate::eval::Evaluator,
    map: &crate::paths::CardSeatMap,
    s: usize,
    path: &Path,
    cand: &[u8],
    u: &BTreeSet<u8>,
    d: usize,
    pre: &mut BTreeSet<u8>,
    from: usize,
    alts: &mut Vec<BTreeSet<u8>>,
    cap: usize,
) {
    if pre.len() == d {
        alts.push(pre.clone());
        return;
    }
    for i in from..cand.len() {
        if cand.len() - i < d - pre.len() || alts.len() == cap {
            return;
        }
        pre.insert(cand[i]);
        let free: BTreeSet<u8> = pre.union(u).copied().collect();
        let g: BTreeSet<u8> = free.iter().chain(&cand[i + 1..]).copied().collect();
        let need =
            ev.min_extra_signers_within(s, path, &map.set_to_local(&g), &map.set_to_local(&free));
        if need.is_some_and(|x| x <= d - pre.len()) {
            fewest_walk(ev, map, s, path, cand, u, d, pre, i + 1, alts, cap);
        }
        pre.remove(&cand[i]);
    }
}

// ---- step G: a path's keys in the shape summary's words (spec §5f AT43's <path>) ----

/// Step G (spec §5f *The triage*, item 5: AT43's \<path\>, "that path's
/// keys in the shape summary's words (§7 `address`, *A path in words*:
/// "B", "2 of {B, C, F}")"): the keys of `path`, a path of slot `slot` of
/// shape `k` of `card` as [`openings`] or [`shortfall`] gives it (its leaves
/// are node ids of the slot's tree), each key a card seat's letter (the hot
/// seat's: its child letter). A key is its letter; a `multi` "\<k\> of {B,
/// C, F}" (its keys in the order written); a hash "a hash preimage"; the
/// parts of an `and` joined by " and "; the branches an `or` keeps joined by
/// " or "; a `thresh` the path collapses (spec §7: one path) is the parts
/// of its children that every signing set of the path needs (each holding
/// one of the path's locks), then, of its other children, "\<k′\> of {…}"
/// with k′ its threshold less those, or their parts when k′ is their number;
/// an `or` within an `and`, and an `and` or an `or` within a list, in
/// parentheses (§7 `address`, *Lists and groups*); locks are left out.
/// "no key" when the path needs none.
pub fn path_key_words(card: &Card, k: usize, slot: usize, path: &Path) -> String {
    let Ok(shape) = card.shape(k) else {
        return "no key".to_owned();
    };
    let ev = shape.evaluator();
    let map = shape.card_seat_map();
    let Ok(tree) = ev.shape_tree(slot) else {
        return "no key".to_owned();
    };
    let letter = |j: u8| -> String {
        let i = map.to_card(j);
        match card.seat_letters.get(usize::from(i)) {
            Some(l) => char::from(b'A' + l).to_string(),
            None => format!("@{i}"),
        }
    };
    let locks: BTreeSet<u32> = path.locks.iter().map(|l| l.node).collect();
    match key_words(tree, path, &locks, &letter) {
        Some(w) if !w.text.is_empty() => w.text,
        _ => "no key".to_owned(),
    }
}

/// How a part of [`path_key_words`] is formed, for its parentheses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordsKind {
    /// A key, a `multi`, a list or a hash: never in parentheses.
    Atom,
    /// Parts joined by " and ".
    And,
    /// Branches joined by " or ".
    Or,
}

/// A part of [`path_key_words`]: its words and how they are formed.
#[derive(Debug, Clone)]
struct KeyWords {
    text: String,
    kind: WordsKind,
}

/// `parts` joined by `sep` as a part of kind `kind`, each part of kind
/// `wrap` in parentheses; empty parts (a lock) left out; one part as it is.
fn joined(parts: Vec<KeyWords>, sep: &str, kind: WordsKind, wrap: WordsKind) -> KeyWords {
    let mut v: Vec<KeyWords> = parts.into_iter().filter(|p| !p.text.is_empty()).collect();
    if v.len() <= 1 {
        return v.pop().unwrap_or(KeyWords {
            text: String::new(),
            kind: WordsKind::Atom,
        });
    }
    let text = v
        .iter()
        .map(|p| {
            if p.kind == wrap {
                format!("({})", p.text)
            } else {
                p.text.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(sep);
    KeyWords { text, kind }
}

/// The parts joined as an `and` (an `or` part in parentheses).
fn and_of(parts: Vec<KeyWords>) -> KeyWords {
    joined(parts, " and ", WordsKind::And, WordsKind::Or)
}

/// The branches joined as an `or` (an `and` branch in parentheses).
fn or_of(parts: Vec<KeyWords>) -> KeyWords {
    joined(parts, " or ", WordsKind::Or, WordsKind::And)
}

/// The words of the part of `path` within node `n` ([`path_key_words`]);
/// `None` when no leaf or lock of the path is in `n`'s subtree.
fn key_words(
    n: &crate::tree::ENode,
    path: &Path,
    locks: &BTreeSet<u32>,
    letter: &dyn Fn(u8) -> String,
) -> Option<KeyWords> {
    use crate::tree::EBody;
    use md_codec::tag::Tag;
    let here = path.leaves.contains(&n.id);
    let atom = |text: String| KeyWords {
        text,
        kind: WordsKind::Atom,
    };
    match &n.body {
        EBody::KeyArg { index } => here.then(|| atom(letter(*index))),
        EBody::MultiKeys { k, indices } => here.then(|| {
            let keys: Vec<String> = indices.iter().map(|j| letter(*j)).collect();
            atom(format!("{k} of {{{}}}", keys.join(", ")))
        }),
        EBody::Hash256(_) | EBody::Hash160(_) => here.then(|| atom("a hash preimage".to_owned())),
        EBody::Lock(_) => (here || locks.contains(&n.id)).then(|| atom(String::new())),
        EBody::Empty => None,
        EBody::Tr { internal_key, tree } => {
            if path.key_path {
                if let md_codec::tree::InternalKey::Slot(i) = internal_key {
                    return here.then(|| atom(letter(*i)));
                }
                return None;
            }
            tree.as_deref()
                .and_then(|t| key_words(t, path, locks, letter))
        }
        EBody::Variable { k, children } => {
            let mut mand: Vec<KeyWords> = Vec::new();
            let mut rest: Vec<KeyWords> = Vec::new();
            for c in children {
                let Some(w) = key_words(c, path, locks, letter) else {
                    continue;
                };
                if locks.iter().any(|id| c.find(*id).is_some()) {
                    mand.push(w);
                } else {
                    rest.push(w);
                }
            }
            if mand.is_empty() && rest.is_empty() {
                return None;
            }
            let k_rest = usize::from(*k).saturating_sub(mand.len());
            let rest_words: Vec<KeyWords> =
                rest.into_iter().filter(|p| !p.text.is_empty()).collect();
            if k_rest > 0 && rest_words.len() > k_rest {
                let members: Vec<String> = rest_words
                    .iter()
                    .map(|p| {
                        if p.kind == WordsKind::Atom {
                            p.text.clone()
                        } else {
                            format!("({})", p.text)
                        }
                    })
                    .collect();
                mand.push(atom(format!("{k_rest} of {{{}}}", members.join(", "))));
            } else if k_rest > 0 {
                mand.extend(rest_words);
            }
            Some(and_of(mand))
        }
        EBody::Children(c) => {
            let parts = |v: &[crate::tree::ENode]| -> Vec<KeyWords> {
                v.iter()
                    .filter_map(|x| key_words(x, path, locks, letter))
                    .collect()
            };
            match n.tag {
                Tag::AndV | Tag::AndB => {
                    let v = parts(c);
                    (!v.is_empty()).then(|| and_of(v))
                }
                Tag::TapTree | Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => {
                    let v = parts(c);
                    (!v.is_empty()).then(|| or_of(v))
                }
                Tag::AndOr if c.len() == 3 => {
                    let left = parts(&c[..2]);
                    let right = parts(&c[2..]);
                    if left.is_empty() && right.is_empty() {
                        return None;
                    }
                    let mut v = Vec::new();
                    if !left.is_empty() {
                        v.push(and_of(left));
                    }
                    v.extend(right);
                    Some(or_of(v))
                }
                _ => {
                    let v = parts(c);
                    (!v.is_empty()).then(|| and_of(v))
                }
            }
        }
    }
}

// ---- step H: AT48's reads at one member (spec §5f *Paths*, *AT48*) ----

/// Step H: the [`Shortfall`] of \<U\> `u` on shape `k` of `card`, drawing
/// on the card seats `draw`, over member (e, s) alone, by [`shortfall`]'s
/// rule (the paths whose opening is now, the one needing the fewest seats
/// of `draw`, ties by the path's order). The older-epoch line's test
/// (spec §5f *Paths*: "a valid member (e, s), e ≠ e_s, could change a line
/// when that line, computed with (e, s) in place of (e_s, s), would read
/// otherwise or not print") reads AT48's "With \<letters\>" clause member by
/// member with it. `None` when member (e, s) is not valid, or no path of
/// it whose opening is now can be signed with `u` and `draw`.
pub fn shortfall_at(
    card: &Card,
    k: usize,
    u: &BTreeSet<u8>,
    draw: &BTreeSet<u8>,
    e: u64,
    s: usize,
    tip: Tip,
) -> Option<Shortfall> {
    let shape = card.shape(k).ok()?;
    let ev = shape.evaluator();
    let map = shape.card_seat_map();
    if !ev.member_valid(e, s) {
        return None;
    }
    let sets = ev.member_key_sets(e, s).ok()?;
    let mut best: Option<Shortfall> = None;
    for (path_index, (path, quorum)) in map.key_sets_to_card(&sets).into_iter().enumerate() {
        if form_of(&path.locks, tip, false).0 != Form::Now {
            continue;
        }
        let Some(alternatives) = fewest_with(ev, &map, s, &path, &quorum, u, draw) else {
            continue;
        };
        let d = alternatives.first().map_or(0, BTreeSet::len);
        if best
            .as_ref()
            .is_none_or(|b| d < b.alternatives.first().map_or(0, BTreeSet::len))
        {
            best = Some(Shortfall {
                alternatives,
                epoch: e,
                slot: s,
                path_index,
                path,
                quorum,
            });
        }
    }
    best
}

#[test]
fn time_lock_wait_rounds_any_partial_block_up() {
    let tip = Tip {
        height: 1_000_000,
        time: 1_800_000_000,
    };
    for (seconds, expected) in [(599, 1), (600, 1), (601, 2)] {
        let value = tip.time + seconds;
        let lock = PathLock {
            node: 0,
            kind: LockKind::Time,
            value,
            unclamped: value,
            clamped: false,
            origin: crate::paths::LockOrigin::Template,
        };
        for at_most in [false, true] {
            let (_, wait) = form_of(std::slice::from_ref(&lock), tip, at_most);
            assert_eq!(wait, expected, "{seconds} seconds, at_most={at_most}");
        }
    }
}
