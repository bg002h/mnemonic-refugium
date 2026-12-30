//! Fold J, slice J1: a chain of cards (spec §5d *Chains: addendum and
//! successor cards*, *Reading a chain*, the room signal, *Reports*).
//!
//! A chain run gives `mr` its cards in order: the positional card (or
//! `create`'s `--addendum-to` / `--supersedes` card) first, then each
//! `--card` in the order given. Every index below is a position in that
//! slice.

use crate::card::Card;
use crate::chain_text;
use crate::header::{AccountSeed, BundleEntry, CardLink, letter_char};

/// A chain finding: the not-linked refusal, AT7, AT74 or a chain-wide
/// check (spec §5d). Its `Display` is the text with neither "mr: " nor
/// "warning: " in front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainError {
    /// The not-linked refusal, the named card a later card: `names` is
    /// "card \<pred digest\>" or "set \<parent set id\>".
    NotLinkedNames {
        /// The named card's digest.
        card: String,
        /// What it names.
        names: String,
    },
    /// The not-linked refusal, the named card a first card.
    NotLinkedFirst {
        /// The named card's digest.
        card: String,
    },
    /// AT7: two given successors with one `pred_digest`.
    TwoSuccessors {
        /// The predecessor's digest (`pred_digest`).
        pred: String,
        /// The first successor given.
        first: String,
        /// The second successor given.
        second: String,
    },
    /// AT74, x > y.
    SlotGap {
        /// σ_base, x.
        x: u16,
        /// The addendum's digest.
        card: String,
        /// The chain's next slot, y.
        y: u16,
    },
    /// AT74, x < y.
    SlotOverlap {
        /// σ_base, x.
        x: u16,
        /// The addendum's digest.
        card: String,
        /// The chain's next slot, y.
        y: u16,
        /// The addendum whose range it overlaps.
        other: String,
    },
    /// Chain-wide check 1.
    TooManyShapes(usize),
    /// Chain-wide check 2.
    TooManySeats(usize),
    /// Chain-wide check 3.
    NewSeatsStart {
        /// The addendum's digest.
        card: String,
        /// Its first new seat.
        first: u8,
        /// The chain's next seat.
        next: u8,
    },
    /// Chain-wide check 4.
    HotSeatTwoCards {
        /// The hot seat.
        seat: u8,
        /// The first shape and its card's digest.
        a: (usize, String),
        /// The second shape and its card's digest.
        b: (usize, String),
    },
    /// Chain-wide check 5.
    SameShape {
        /// The first shape and its card's digest.
        a: (usize, String),
        /// The second shape and its card's digest.
        b: (usize, String),
    },
    /// Chain-wide check 6, an entry in one shape and not in the other.
    TlvMissing {
        /// The card seat.
        seat: u8,
        /// "Fingerprints" or "Pubkeys".
        kind: &'static str,
        /// The shape that has the entry and its card's digest.
        with: (usize, String),
        /// The shape that lacks it and its card's digest.
        without: (usize, String),
    },
    /// Chain-wide check 6, two unequal entries.
    TlvDiffers {
        /// The card seat.
        seat: u8,
        /// "Fingerprints" or "Pubkeys".
        kind: &'static str,
        /// The first shape and its card's digest.
        a: (usize, String),
        /// The second shape and its card's digest.
        b: (usize, String),
    },
    /// Chain-wide check 7.
    Repeats {
        /// The addendum's digest.
        card: String,
        /// "seat @\<i\>'s letter", "seat @\<i\>'s round", "the purpose
        /// number", "S_total" or "the horizon".
        what: String,
        /// Its value as printed.
        its: String,
        /// The card that set the value.
        other: String,
        /// That card's value as printed.
        value: String,
    },
}

impl std::fmt::Display for ChainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let t = match self {
            ChainError::NotLinkedNames { card, names } => chain_text::not_linked_names(card, names),
            ChainError::NotLinkedFirst { card } => chain_text::not_linked_first(card),
            ChainError::TwoSuccessors {
                pred,
                first,
                second,
            } => chain_text::at7(pred, first, second),
            ChainError::SlotGap { x, card, y } => chain_text::at74_gap(*x, card, *y),
            ChainError::SlotOverlap { x, card, y, other } => {
                chain_text::at74_overlap(*x, card, *y, other, true)
            }
            ChainError::TooManyShapes(n) => chain_text::chain_shapes(*n),
            ChainError::TooManySeats(n) => chain_text::chain_seats(*n),
            ChainError::NewSeatsStart { card, first, next } => {
                chain_text::new_seats_start(card, *first, *next, false)
            }
            ChainError::HotSeatTwoCards { seat, a, b } => {
                chain_text::hot_seat_two_cards(*seat, a.0, &a.1, b.0, &b.1)
            }
            ChainError::SameShape { a, b } => chain_text::same_shape(a.0, &a.1, b.0, &b.1),
            ChainError::TlvMissing {
                seat,
                kind,
                with,
                without,
            } => chain_text::tlv_missing(*seat, kind, with.0, &with.1, without.0, &without.1),
            ChainError::TlvDiffers { seat, kind, a, b } => {
                chain_text::tlv_differs(*seat, kind, a.0, &a.1, b.0, &b.1)
            }
            ChainError::Repeats {
                card,
                what,
                its,
                other,
                value,
            } => chain_text::repeats(card, what, its, other, value),
        };
        f.write_str(&t)
    }
}

impl std::error::Error for ChainError {}

impl ChainError {
    /// The text a room successor run prints: AT74's x < y form without its
    /// last clause (spec §5d *The contiguity check*), chain check 3 with the
    /// room-successor ending (J1 Q8); every other finding's own text.
    pub fn room_successor_text(&self) -> String {
        match self {
            ChainError::SlotOverlap { x, card, y, other } => {
                chain_text::at74_overlap(*x, card, *y, other, false)
            }
            ChainError::NewSeatsStart { card, first, next } => {
                chain_text::new_seats_start(card, *first, *next, true)
            }
            e => e.to_string(),
        }
    }
}

/// A chain read from the cards of one run (spec §5d *Reading a chain*).
#[derive(Debug, Clone)]
pub struct Chain {
    /// Each card's link: the index of the card it links to.
    link: Vec<Option<usize>>,
    /// Each card's linked group (the group's lowest index).
    group: Vec<usize>,
    /// Whether each card is a base card (a first card or a successor).
    base: Vec<bool>,
    /// Whether each card is retired.
    retired: Vec<bool>,
    /// The findings, in [`Chain::warnings`]'s order.
    warnings: Vec<ChainError>,
    /// The not-linked refusal, when the cards form more than one group.
    not_linked: Option<ChainError>,
    /// The chain's room for the positional card.
    room: u16,
    /// σ_base of a new addendum of the positional card's live chain.
    next_slot: u16,
    /// The first new seat of a new addendum of it.
    next_seat: u8,
    /// Each card's live base cards, in the order given.
    live_of: Vec<Vec<usize>>,
    /// Each card given twice: the index of its first copy (J1 plan review
    /// r2 s1-3 I-1, owner ruling 2026-10-15 R6).
    dup: Vec<Option<usize>>,
}

impl Chain {
    /// Reads the chain of `cards` (the positional card first). The
    /// not-linked refusal is the only `Err` (every verb but `export`).
    pub fn read(cards: &[Card]) -> Result<Chain, ChainError> {
        let chain = Chain::read_all(cards);
        match chain.not_linked.clone() {
            Some(e) => Err(e),
            None => Ok(chain),
        }
    }

    /// `export`'s reading: never refuses; linked groups are read as they
    /// are.
    pub fn read_all(cards: &[Card]) -> Chain {
        let n = cards.len();
        let base: Vec<bool> = cards.iter().map(|c| !c.header.is_addendum()).collect();
        // A card given twice (J1 plan review r2 s1-3 I-1, owner ruling
        // 2026-10-15 R6): a card whose digest equals an earlier card's is
        // that card given again, read once.
        let dup: Vec<Option<usize>> = (0..n)
            .map(|i| (0..i).find(|&j| cards[j].digest() == cards[i].digest()))
            .collect();
        // Links (spec §5d *Links*): a successor to the card whose digest is
        // its `pred_digest`; an addendum to the base card whose set id is
        // its `parent_set_id`, else to a successor whose `pred_set_id` is;
        // the first such card in the order given. A copy links to nothing
        // and no card links to a copy.
        let link: Vec<Option<usize>> = (0..n)
            .map(|i| match cards[i].header.link {
                _ if dup[i].is_some() => None,
                Some(CardLink::Successor { pred_digest, .. }) => (0..n).find(|&j| {
                    j != i && dup[j].is_none() && *cards[j].digest().as_bytes() == pred_digest
                }),
                Some(CardLink::Addendum { parent_set_id, .. }) => (0..n)
                    .find(|&j| {
                        j != i
                            && dup[j].is_none()
                            && base[j]
                            && *cards[j].set_id().as_bytes() == parent_set_id
                    })
                    .or_else(|| {
                        (0..n).find(|&j| {
                            j != i
                                && dup[j].is_none()
                                && matches!(cards[j].header.link,
                                    Some(CardLink::Successor { pred_set_id, .. })
                                        if pred_set_id == parent_set_id)
                        })
                    }),
                None => None,
            })
            .collect();
        // Linked groups: either direction, any number of links.
        let mut group: Vec<usize> = (0..n).collect();
        fn root(g: &mut [usize], i: usize) -> usize {
            let mut r = i;
            while g[r] != r {
                r = g[r];
            }
            g[i] = r;
            r
        }
        for (i, l) in link.iter().enumerate() {
            if let Some(j) = *l {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                let (lo, hi) = (a.min(b), a.max(b));
                group[hi] = lo;
            }
        }
        for i in 0..n {
            group[i] = root(&mut group, i);
        }
        // A copy is in its first copy's group (its first copy comes first).
        for i in 0..n {
            if let Some(o) = dup[i] {
                group[i] = group[o];
            }
        }
        // Retired (spec §5d *Live and retired*): a base card a given
        // successor names, and an addendum whose parent is retired (its link
        // a retired base card, or a successor through its `pred_set_id`).
        let names_it =
            |b: usize| (0..n).any(|j| link[j] == Some(b) && cards[j].header.is_successor());
        let mut retired: Vec<bool> = (0..n)
            .map(|i| match (base[i], link[i]) {
                (true, _) => names_it(i),
                // Its parent given: retired with it.
                (false, Some(t)) if parent_is(cards, i, t) => names_it(t),
                // Linked through a successor's `pred_set_id`: its parent
                // is that successor's predecessor, which it replaced.
                (false, Some(_)) => true,
                // Linked to no card given: a card read alone is its own
                // live chain.
                (false, None) => false,
            })
            .collect();
        for i in 0..n {
            if let Some(o) = dup[i] {
                retired[i] = retired[o];
            }
        }
        // Each card's live base cards, in the order given.
        let mut live_of: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, out) in live_of.iter_mut().enumerate() {
            let mut seen = vec![false; n];
            let mut stack = vec![i];
            let mut found = Vec::new();
            while let Some(c) = stack.pop() {
                if std::mem::replace(&mut seen[c], true) {
                    continue;
                }
                if base[c] && !retired[c] {
                    found.push(c);
                    continue;
                }
                if base[c] {
                    // Retired: every successor that names it.
                    stack.extend((0..n).filter(|&j| link[j] == Some(c) && base[j]));
                } else if let Some(t) = link[c] {
                    stack.push(t);
                }
            }
            found.sort_unstable();
            *out = found;
        }
        for i in 0..n {
            if let Some(o) = dup[i] {
                live_of[i] = live_of[o].clone();
            }
        }
        let mut chain = Chain {
            link,
            group,
            base,
            retired,
            warnings: Vec::new(),
            not_linked: None,
            room: 0,
            next_slot: 0,
            next_seat: 0,
            live_of,
            dup,
        };
        chain.not_linked = chain.not_linked_error(cards);
        chain.warnings = chain.findings(cards);
        chain.layout(cards);
        chain
    }

    /// AT7, then AT74 (per base card given, in the order given), then
    /// chain-wide checks 1 to 7 (per live chain, in the order its base card
    /// was given; the first failing pair per check).
    pub fn warnings(&self) -> &[ChainError] {
        &self.warnings
    }

    /// The number of cards given.
    pub fn len(&self) -> usize {
        self.link.len()
    }

    /// Whether no card was given (never, on a read chain).
    pub fn is_empty(&self) -> bool {
        self.link.is_empty()
    }

    /// The linked groups, each ascending, ordered by their lowest index.
    pub fn groups(&self) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = Vec::new();
        for (i, &g) in self.group.iter().enumerate() {
            match out.iter_mut().find(|v| self.group[v[0]] == g) {
                Some(v) => v.push(i),
                None => out.push(vec![i]),
            }
        }
        out
    }

    /// The live base cards given, in the order given (a card given twice
    /// once, at its first copy).
    pub fn live_bases(&self) -> Vec<usize> {
        (0..self.len())
            .filter(|&i| self.base[i] && !self.retired[i] && self.dup[i].is_none())
            .collect()
    }

    /// When card `i` is a card given earlier again (the same digest): the
    /// index of its first copy. That card is read once: it has no link, no
    /// link targets it, its group, retired state and live base cards are
    /// its first copy's, and AT7, AT74, the chain-wide checks and the
    /// layout skip it (J1 plan review r2 s1-3 I-1, owner ruling 2026-10-15
    /// R6).
    pub fn dup_of(&self, i: usize) -> Option<usize> {
        self.dup.get(i).copied().flatten()
    }

    /// Whether card `i` is retired.
    pub fn is_retired(&self, i: usize) -> bool {
        self.retired[i]
    }

    /// The first of [`Chain::live_bases_of`].
    pub fn live_base_of(&self, i: usize) -> Option<usize> {
        self.live_of.get(i).and_then(|v| v.first().copied())
    }

    /// Card `i`'s live base cards, in the order given (several on a forked
    /// chain).
    pub fn live_bases_of(&self, i: usize) -> Vec<usize> {
        self.live_of.get(i).cloned().unwrap_or_default()
    }

    /// The card card `i` links to (its predecessor or parent given, or the
    /// successor whose `pred_set_id` is its `parent_set_id`).
    pub fn link_of(&self, i: usize) -> Option<usize> {
        self.link.get(i).copied().flatten()
    }

    /// Each link as (newer, older), in the order given of the newer card.
    pub fn links(&self) -> Vec<(usize, usize)> {
        self.link
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.map(|o| (i, o)))
            .collect()
    }

    /// AT1's or AT2's \<r\>.
    pub fn room(&self) -> u16 {
        self.room
    }

    /// σ_base of a new addendum of the positional card's live chain.
    pub fn next_free_slot(&self) -> u16 {
        self.next_slot
    }

    /// The first new seat of a new addendum of it.
    pub fn next_seat(&self) -> u8 {
        self.next_seat
    }
}

/// AT1 or AT2 for the positional card `cards[0]`, `None` when the chain's
/// room is 0 (spec §5d *The room signal*).
pub fn room_line(chain: &Chain, cards: &[Card]) -> Option<String> {
    let c = cards.first()?;
    if chain.room() == 0 {
        return None;
    }
    Some(match c.header.link {
        Some(CardLink::Addendum { parent_set_id, .. }) => {
            chain_text::at2(chain.room(), &hex8(&parent_set_id))
        }
        _ => {
            let live = if chain.is_retired(0) {
                chain.live_base_of(0).unwrap_or(0)
            } else {
                0
            };
            chain_text::at1(chain.room(), &cards[live].set_id().to_hex())
        }
    })
}

/// The hot seat of `card`: the seat whose letter is the child letter of
/// its bundle list's child entry (spec §5c), if any.
pub fn hot_seat(card: &Card) -> Option<u8> {
    card.header.bundle.iter().flatten().find_map(|e| match e {
        BundleEntry::Account {
            seed: AccountSeed::Letter { child: Some(c), .. },
            ..
        } => card
            .seat_letters
            .iter()
            .position(|&l| l == c.child_letter)
            .map(|i| i as u8),
        _ => None,
    })
}

/// How a reader takes a successor (spec §5d *Which kind a reader sees*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A carry-over successor.
    CarryOver,
    /// A room successor.
    Room,
}

/// One AT8 line as `export` reprints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    /// The successor's shape.
    pub k: usize,
    /// Its display id (8 hex digits).
    pub id: String,
    /// The card that held the chain shape (its digest).
    pub holder: String,
    /// The chain shape's number on that card.
    pub j: usize,
}

/// AT8 and AT9 for a successor (spec §5d *Reports*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The kind the reader sees.
    pub kind: Kind,
    /// The report's lines, in the successor's shape order, then the
    /// dropped chain shapes in σ order.
    pub lines: Vec<String>,
    /// The shapes reported carried (AT8), in shape order.
    pub carried: Vec<Carried>,
}

/// The report of successor `cards[succ]` against the cards given, `None`
/// when it is not a successor or the card whose digest is its
/// `pred_digest` is not given.
pub fn report(cards: &[Card], succ: usize) -> Option<Report> {
    let s = cards.get(succ)?;
    let Some(CardLink::Successor { pred_digest, .. }) = s.header.link else {
        return None;
    };
    let p =
        (0..cards.len()).find(|&j| j != succ && *cards[j].digest().as_bytes() == pred_digest)?;
    let pred = &cards[p];
    // The kind (spec §5d *Which kind a reader sees*).
    let common = m(pred).min(m(s)) as u8;
    let kind = if !pred.header.path_convention || (0..common).all(|i| round(s, i) > round(pred, i))
    {
        Kind::Room
    } else {
        Kind::CarryOver
    };
    // The chain shapes given, in σ order: (card, k, first chain slot).
    // A card given twice counts once (J1 plan review r2 s1-3 I-1, R6).
    let mut addenda: Vec<usize> = (0..cards.len())
        .filter(|&a| {
            cards[a].header.is_addendum()
                && parent_is(cards, a, p)
                && (0..a).all(|j| cards[j].digest() != cards[a].digest())
        })
        .collect();
    addenda.sort_by_key(|&a| (sigma_base(&cards[a]), a));
    let chain: Vec<(usize, usize, u16)> = std::iter::once(p)
        .chain(addenda)
        .flat_map(|c| (0..cards[c].shape_count()).map(move |k| (c, k, cards[c].header.base(k))))
        .collect();
    let id = |c: usize, k: usize| {
        cards[c]
            .shape(k)
            .map(|x| x.display_hex())
            .unwrap_or_default()
    };
    let mut replaced = vec![false; chain.len()];
    let mut lines = Vec::new();
    let mut carried = Vec::new();
    for k in 0..s.shape_count() {
        let my = id(succ, k);
        let hit = match kind {
            Kind::CarryOver => {
                let slot = s.header.base(k);
                chain.iter().position(|x| x.2 == slot)
            }
            Kind::Room => {
                (0..chain.len()).find(|&x| !replaced[x] && id(chain[x].0, chain[x].1) == my)
            }
        };
        let Some(x) = hit else {
            lines.push(match kind {
                Kind::CarryOver => chain_text::at9_not_given(k, &my),
                Kind::Room => chain_text::at9_new(k, &my),
            });
            continue;
        };
        replaced[x] = true;
        let (c, j, _) = chain[x];
        let holder = cards[c].digest().to_hex();
        let changed = s
            .shape(k)
            .map(|sh| sh.seats())
            .unwrap_or_default()
            .iter()
            .any(|&i| {
                usize::from(i) >= m(&cards[c])
                    || cards[c].seat_letters[usize::from(i)] != s.seat_letters[usize::from(i)]
                    || round(&cards[c], i) != round(s, i)
            });
        if kind == Kind::CarryOver && !changed {
            lines.push(chain_text::at8(k, &my, &holder));
            carried.push(Carried {
                k,
                id: my,
                holder,
                j,
            });
        } else {
            lines.push(chain_text::at9(k, &my, j, &holder));
        }
    }
    for (x, &(c, j, _)) in chain.iter().enumerate() {
        if !replaced[x] {
            lines.push(chain_text::at9_dropped(
                j,
                &id(c, j),
                &cards[c].digest().to_hex(),
            ));
        }
    }
    Some(Report {
        kind,
        lines,
        carried,
    })
}

/// Whether card `t` is addendum `i`'s parent: a base card whose set id is
/// its `parent_set_id`.
fn parent_is(cards: &[Card], i: usize, t: usize) -> bool {
    matches!(cards[i].header.link,
        Some(CardLink::Addendum { parent_set_id, .. })
            if !cards[t].header.is_addendum() && *cards[t].set_id().as_bytes() == parent_set_id)
}

/// An addendum's `σ_base` (0 on a base card).
fn sigma_base(c: &Card) -> u16 {
    match c.header.link {
        Some(CardLink::Addendum { sigma_base, .. }) => u16::from(sigma_base),
        _ => 0,
    }
}

/// An addendum's `n_new` (0 on a base card).
fn n_new(c: &Card) -> usize {
    match c.header.link {
        Some(CardLink::Addendum { n_new, .. }) => usize::from(n_new),
        _ => 0,
    }
}

/// Σ S_k of a card.
fn slot_sum(c: &Card) -> u16 {
    u16::try_from(c.header.slot_sum()).unwrap_or(u16::MAX)
}

/// A card's m.
fn m(c: &Card) -> usize {
    c.seat_letters.len()
}

/// Seat `i`'s round on a card.
fn round(c: &Card, i: u8) -> u32 {
    crate::card::round_of(c.header.rounds.as_deref(), i)
}

fn hex8(b: &[u8; 8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(&b[..])
}

impl Chain {
    /// The addenda given whose parent given is base card `b`, in σ_base
    /// order (two with one σ_base in the order given).
    fn addenda_of(&self, cards: &[Card], b: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..cards.len())
            .filter(|&a| {
                !self.base[a]
                    && self.dup[a].is_none()
                    && self.link[a] == Some(b)
                    && parent_is(cards, a, b)
            })
            .collect();
        v.sort_by_key(|&a| (sigma_base(&cards[a]), a));
        v
    }

    /// Spec §5d *Not linked*: with more than one linked group, the first
    /// card in the order given linked to no other card given, or, when
    /// each is linked to another, the first card outside the positional
    /// card's group.
    fn not_linked_error(&self, cards: &[Card]) -> Option<ChainError> {
        let groups = self.groups();
        if groups.len() < 2 {
            return None;
        }
        let i = groups
            .iter()
            .filter(|g| g.len() == 1)
            .map(|g| g[0])
            .min()
            .unwrap_or_else(|| {
                (0..cards.len())
                    .find(|&i| self.group[i] != self.group[0])
                    .expect("two groups")
            });
        let card = cards[i].digest().to_hex();
        Some(match cards[i].header.link {
            Some(CardLink::Successor { pred_digest, .. }) => ChainError::NotLinkedNames {
                card,
                names: format!("card {}", hex8(&pred_digest)),
            },
            Some(CardLink::Addendum { parent_set_id, .. }) => ChainError::NotLinkedNames {
                card,
                names: format!("set {}", hex8(&parent_set_id)),
            },
            None => ChainError::NotLinkedFirst { card },
        })
    }

    /// AT7, AT74 and the chain-wide checks, in [`Chain::warnings`]'s order.
    fn findings(&self, cards: &[Card]) -> Vec<ChainError> {
        let n = cards.len();
        let d = |i: usize| cards[i].digest().to_hex();
        let mut out = Vec::new();
        // AT7: per predecessor digest, the first two successors given.
        let succ: Vec<usize> = (0..n)
            .filter(|&i| cards[i].header.is_successor() && self.dup[i].is_none())
            .collect();
        let mut done: Vec<[u8; 8]> = Vec::new();
        for &a in &succ {
            let Some(CardLink::Successor { pred_digest, .. }) = cards[a].header.link else {
                continue;
            };
            if done.contains(&pred_digest) {
                continue;
            }
            done.push(pred_digest);
            if let Some(&b) = succ.iter().find(|&&b| {
                b > a
                    && matches!(cards[b].header.link,
                        Some(CardLink::Successor { pred_digest: p, .. }) if p == pred_digest)
            }) {
                out.push(ChainError::TwoSuccessors {
                    pred: hex8(&pred_digest),
                    first: d(a),
                    second: d(b),
                });
            }
        }
        // AT74: per base card given, in the order given.
        for b in (0..n).filter(|&b| self.base[b] && self.dup[b].is_none()) {
            let mut y = slot_sum(&cards[b]);
            let mut prev: Option<usize> = None;
            for a in self.addenda_of(cards, b) {
                let x = sigma_base(&cards[a]);
                match x.cmp(&y) {
                    std::cmp::Ordering::Greater => {
                        out.push(ChainError::SlotGap { x, card: d(a), y });
                    }
                    std::cmp::Ordering::Less => out.push(ChainError::SlotOverlap {
                        x,
                        card: d(a),
                        y,
                        other: d(prev.unwrap_or(b)),
                    }),
                    std::cmp::Ordering::Equal => {}
                }
                y = x + slot_sum(&cards[a]);
                prev = Some(a);
            }
        }
        // The chain-wide checks, per live chain in the order its base card
        // was given; the first failing pair per check.
        for b in self.live_bases() {
            let mut members = vec![b];
            members.extend(self.addenda_of(cards, b));
            out.extend(wide_checks(cards, &members));
        }
        out
    }

    /// The room, the next free slot and the next seat of the positional
    /// card's live chain (spec §5d *The room signal*, *The addendum*).
    fn layout(&mut self, cards: &[Card]) {
        if cards.is_empty() {
            return;
        }
        let live = if self.base[0] && !self.retired[0] {
            Some(0)
        } else {
            self.live_base_of(0)
        };
        match live {
            Some(b) => {
                let addenda = self.addenda_of(cards, b);
                self.room = match addenda.last() {
                    Some(&a) => {
                        let c = &cards[a];
                        c.header
                            .s_total()
                            .saturating_sub(sigma_base(c) + slot_sum(c))
                    }
                    None => cards[b].header.room,
                };
                self.next_slot =
                    slot_sum(&cards[b]) + addenda.iter().map(|&a| slot_sum(&cards[a])).sum::<u16>();
                self.next_seat = std::iter::once(b)
                    .chain(addenda)
                    .map(|i| m(&cards[i]))
                    .max()
                    .unwrap_or(0) as u8;
            }
            None => {
                // An addendum read without its chain is its own live chain.
                let c = &cards[0];
                self.room = c
                    .header
                    .s_total()
                    .saturating_sub(sigma_base(c) + slot_sum(c));
                self.next_slot = sigma_base(c) + slot_sum(c);
                self.next_seat = m(c) as u8;
            }
        }
    }
}

/// A shape (card, k) that uses a seat, with its TLV entry there.
type TlvUse = ((usize, usize), Option<Vec<u8>>);

/// The chain-wide checks 1 to 7 over one live chain: `members` the live
/// base card, then its live addenda in σ_base order (spec §5d *Chain-wide
/// checks*).
fn wide_checks(cards: &[Card], members: &[usize]) -> Vec<ChainError> {
    let d = |i: usize| cards[i].digest().to_hex();
    let b = members[0];
    let addenda = &members[1..];
    // The chain's shapes in σ order: (card, k).
    let shapes: Vec<(usize, usize)> = members
        .iter()
        .flat_map(|&c| (0..cards[c].shape_count()).map(move |k| (c, k)))
        .collect();
    let seats_of = |(c, k): (usize, usize)| -> Vec<u8> {
        cards[c].shape(k).map(|s| s.seats()).unwrap_or_default()
    };
    let mut out = Vec::new();
    // 1.
    if shapes.len() > 8 {
        out.push(ChainError::TooManyShapes(shapes.len()));
    }
    // 2. "Card seats" of a chain (J1 plan Q11 = A): the live base card's m
    // plus Σ n_new of its live addenda, overlapping addenda counted twice (the
    // check fails closed before check 3).
    let seats = m(&cards[b]) + addenda.iter().map(|&a| n_new(&cards[a])).sum::<usize>();
    if seats > 32 {
        out.push(ChainError::TooManySeats(seats));
    }
    // 3.
    let mut next = m(&cards[b]);
    for &a in addenda {
        let c = &cards[a];
        if n_new(c) >= 1 && m(c) - n_new(c) != next {
            out.push(ChainError::NewSeatsStart {
                card: d(a),
                first: (m(c) - n_new(c)) as u8,
                next: next as u8,
            });
            break;
        }
        next = next.max(m(c));
    }
    // 4. The live base card's hot seat in shapes of two cards.
    if let Some(h) = hot_seat(&cards[b]) {
        let using: Vec<(usize, usize)> = shapes
            .iter()
            .copied()
            .filter(|&s| seats_of(s).contains(&h))
            .collect();
        if let Some(&first) = using.first() {
            if let Some(&other) = using.iter().find(|s| s.0 != first.0) {
                out.push(ChainError::HotSeatTwoCards {
                    seat: h,
                    a: (first.1, d(first.0)),
                    b: (other.1, d(other.0)),
                });
            }
        }
    }
    // 5. Two equal B_k on two cards.
    let block = |(c, k): (usize, usize)| -> Option<Vec<u8>> {
        let p = cards[c].shape(k).ok()?.payload().p.clone();
        crate::identity::shape_block(&cards[c].header, &crate::rows::CardRows, k, &p).ok()
    };
    let blocks: Vec<Option<Vec<u8>>> = shapes.iter().map(|&s| block(s)).collect();
    'equal: for j in 1..shapes.len() {
        for i in 0..j {
            if shapes[i].0 != shapes[j].0 && blocks[i].is_some() && blocks[i] == blocks[j] {
                out.push(ChainError::SameShape {
                    a: (shapes[i].1, d(shapes[i].0)),
                    b: (shapes[j].1, d(shapes[j].0)),
                });
                break 'equal;
            }
        }
    }
    // 6. Each card seat's Fingerprints, then Pubkeys, entries.
    let top = members.iter().map(|&c| m(&cards[c])).max().unwrap_or(0);
    'tlv: for (kind, pubkeys) in [("Fingerprints", false), ("Pubkeys", true)] {
        for seat in 0..top as u8 {
            let using: Vec<TlvUse> = shapes
                .iter()
                .copied()
                .filter_map(|s| {
                    let j = seats_of(s).iter().position(|&x| x == seat)? as u8;
                    let tlv = &cards[s.0].shape(s.1).ok()?.descriptor().tlv;
                    let e = if pubkeys {
                        tlv.pubkeys
                            .as_ref()
                            .and_then(|v| v.iter().find(|(i, _)| *i == j))
                            .map(|(_, x)| x.key.to_vec())
                    } else {
                        tlv.fingerprints
                            .as_ref()
                            .and_then(|v| v.iter().find(|(i, _)| *i == j))
                            .map(|(_, x)| x.to_vec())
                    };
                    Some((s, e))
                })
                .collect();
            let Some((s0, e0)) = using.first().cloned() else {
                continue;
            };
            for (s, e) in using.iter().skip(1) {
                if s.0 == s0.0 || *e == e0 {
                    continue;
                }
                out.push(match (&e0, e) {
                    (Some(_), None) => ChainError::TlvMissing {
                        seat,
                        kind,
                        with: (s0.1, d(s0.0)),
                        without: (s.1, d(s.0)),
                    },
                    (None, Some(_)) => ChainError::TlvMissing {
                        seat,
                        kind,
                        with: (s.1, d(s.0)),
                        without: (s0.1, d(s0.0)),
                    },
                    _ => ChainError::TlvDiffers {
                        seat,
                        kind,
                        a: (s0.1, d(s0.0)),
                        b: (s.1, d(s.0)),
                    },
                });
                break 'tlv;
            }
        }
    }
    // 7. Every value an addendum repeats, against the card that set it.
    'repeat: for (x, &a) in addenda.iter().enumerate() {
        let c = &cards[a];
        for i in 0..m(c) {
            let setter = if i < m(&cards[b]) {
                Some(b)
            } else {
                addenda[..x]
                    .iter()
                    .copied()
                    .find(|&e| m(&cards[e]) - n_new(&cards[e]) <= i && i < m(&cards[e]))
            };
            let Some(t) = setter else { continue };
            let o = &cards[t];
            if c.seat_letters[i] != o.seat_letters[i] {
                out.push(ChainError::Repeats {
                    card: d(a),
                    what: format!("seat @{i}'s letter"),
                    its: letter_char(c.seat_letters[i]).to_string(),
                    other: d(t),
                    value: letter_char(o.seat_letters[i]).to_string(),
                });
                break 'repeat;
            }
            if round(c, i as u8) != round(o, i as u8) {
                out.push(ChainError::Repeats {
                    card: d(a),
                    what: format!("seat @{i}'s round"),
                    its: round(c, i as u8).to_string(),
                    other: d(t),
                    value: round(o, i as u8).to_string(),
                });
                break 'repeat;
            }
        }
        let base = &cards[b];
        let shown = |p: Option<u32>| p.map_or("none".to_owned(), |v| v.to_string());
        for (what, its, value) in [
            (
                "the purpose number",
                shown(c.header.purpose_number()),
                shown(base.header.purpose_number()),
            ),
            (
                "S_total",
                c.header.s_total().to_string(),
                base.header.s_total().to_string(),
            ),
            (
                "the horizon",
                shown(c.header.horizon.map(u32::from)),
                shown(base.header.horizon.map(u32::from)),
            ),
        ] {
            if its != value {
                out.push(ChainError::Repeats {
                    card: d(a),
                    what: what.to_owned(),
                    its,
                    other: d(b),
                    value,
                });
                break 'repeat;
            }
        }
    }
    out
}

/// The set id a card's set is named by (spec §7 *Recovery*, a set with
/// addenda; J1 plan Q15): an addendum's `parent_set_id`, any other card's
/// own set id.
pub fn set_key(card: &Card) -> [u8; 8] {
    match card.header.link {
        Some(crate::header::CardLink::Addendum { parent_set_id, .. }) => parent_set_id,
        _ => *card.set_id().as_bytes(),
    }
}

/// The other cards of card `i`'s set among `cards` (spec §5d *`export` on a
/// chain*): the index of every card with card `i`'s [`set_key`], in the
/// order given, each digest once and none with card `i`'s digest, when card
/// `i` or one of them is an addendum; otherwise none. A printed command of
/// card `i` (`export`'s spend lines, the `mr current` commands of `address`,
/// `member`, `current` and `create --addendum-to`) ends with `--card
/// <strings>` for each, so it reads the set-wide e_hi the run read (spec §7
/// *Recovery*).
pub fn set_peers<C: core::borrow::Borrow<Card>>(cards: &[C], i: usize) -> Vec<usize> {
    let card = cards[i].borrow();
    let key = set_key(card);
    let peers: Vec<usize> = (0..cards.len())
        .filter(|&j| {
            let c = cards[j].borrow();
            j != i
                && set_key(c) == key
                && c.digest() != card.digest()
                && (0..j).all(|e| cards[e].borrow().digest() != c.digest())
        })
        .collect();
    let has_addendum = card.header.is_addendum()
        || peers
            .iter()
            .any(|&j| cards[j].borrow().header.is_addendum());
    if has_addendum { peers } else { Vec::new() }
}

/// Every shape of every card among `cards` whose [`set_key`] is `key`, in the
/// order given, shapes ascending (J1 plan Q15: a new addendum's set peers in
/// `create`).
pub fn set_shapes(
    cards: &[Card],
    key: &[u8; 8],
) -> Result<Vec<crate::eval::Evaluator>, crate::Error> {
    let mut out = Vec::new();
    for c in cards.iter().filter(|c| set_key(c) == *key) {
        for k in 0..c.shape_count() {
            out.push(c.shape(k)?.evaluator().clone());
        }
    }
    Ok(out)
}

/// Shape `k` of card `i` with its set's other shapes as set peers (spec §7
/// *Recovery*; J1 plan Q15): when some card among `cards` with card `i`'s
/// [`set_key`] is an addendum, the peers are every shape of every such card
/// but shape `k` of card `i`; otherwise none, and a set without addenda
/// keeps each shape's own e_hi.
pub fn set_evaluator(
    cards: &[Card],
    i: usize,
    k: usize,
) -> Result<crate::eval::Evaluator, crate::Error> {
    let key = set_key(&cards[i]);
    let ev = cards[i].shape(k)?.evaluator().clone();
    let has_addendum = cards.iter().any(|c| {
        set_key(c) == key
            && matches!(
                c.header.link,
                Some(crate::header::CardLink::Addendum { .. })
            )
    });
    if !has_addendum {
        return Ok(ev);
    }
    let mut peers = Vec::new();
    for (j, c) in cards.iter().enumerate().filter(|(_, c)| set_key(c) == key) {
        for kk in 0..c.shape_count() {
            if (j, kk) != (i, k) {
                peers.push(c.shape(kk)?.evaluator().clone());
            }
        }
    }
    Ok(ev.with_set_peers(peers))
}

/// The successor command's part 5 and its source lines (spec §5d *The
/// successor command*; Build impact (12)), which J2 and J3 reuse.
pub use crate::chain_text::{HotClause, HotClauseIn, hot_flags, source_line};

/// The successor command composed whole (spec §5d *The successor command*,
/// with fold J slice J2's part 1b, part 3's new-root form, part 4a and §5e
/// item 8; Build impact (4) of J2), and AT21's option (1) command.
pub use crate::chain_text::{
    ChainCmdHead, SuccessorCmd, addendum_command, hs_new_root_source_line, successor_command,
};
