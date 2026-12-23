//! The hot seat and the seed guardrails (spec §5c "Same-seed guardrail",
//! "Hot seat and hot wallet", "Hot/cold guardrail", "Hot seed from a BIP-85
//! child"; §3's bundle child decode rule; plan M10a).
//!
//! - The **hot-seat test** is structural: it runs on the decoded md1 tree
//!   of the template with §5a's units ([`hot_seat_test`]).
//! - The **hot-child search** takes the first index above the floor, 0 …
//!   15, whose child's letter is free ([`hot_child_search`]); the floor and
//!   the history rules are [`crate::history`]'s (M10b).
//! - The **guardrails** compare seats by master fingerprint first and by
//!   letter only when a fingerprint is unknown; a hot child is its own seed.

use std::collections::BTreeSet;

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use md_codec::OriginPath;
use md_codec::tag::Tag;
use md_codec::tree::InternalKey;

use crate::Error;
use crate::Network;
use crate::eval::{Evaluator, Tip};
use crate::guard::{Ctx, SHORT_DELAY_BLOCKS, first_epochs};
use crate::header::{AccountSeed, BundleEntry, Child, ChildLength, Header, Purpose, letter_char};
use crate::paths::{
    Axis, LockKind, Path, Rate, Reading, axis_of, lock_opening, opening, tip_on, within_threshold,
};
use crate::seeds::{Seed, SeedSet};
use crate::template::Template;
use crate::tree::{EBody, ENode, is_wrapper};
use crate::walk::{Alt, UnitKind, Walk, unit_walk};

/// Every placeholder occurrence in a subtree (a multi fragment's keys, key
/// leaves and a `tr()` internal key), with repeats.
fn occurrences(n: &ENode, out: &mut Vec<u8>) {
    match &n.body {
        EBody::KeyArg { index } => out.push(*index),
        EBody::MultiKeys { indices, .. } => out.extend(indices.iter().copied()),
        EBody::Tr {
            internal_key: InternalKey::Slot(i),
            ..
        } => out.push(*i),
        _ => {}
    }
    for c in n.children() {
        occurrences(c, out);
    }
}

fn keys_in(n: &ENode) -> BTreeSet<u8> {
    let mut v = Vec::new();
    occurrences(n, &mut v);
    v.into_iter().collect()
}

/// Rule 3: a branch node holds only `seat`'s key leaf, locks and `1`, under
/// conjunctions and single-child wrappers.
fn branch_ok(n: &ENode, seat: u8) -> bool {
    match n.tag {
        Tag::PkK | Tag::PkH => matches!(n.body, EBody::KeyArg { index } if index == seat),
        Tag::Older | Tag::After | Tag::True => true,
        Tag::AndV | Tag::AndB => n.children().iter().all(|c| branch_ok(c, seat)),
        t if is_wrapper(t) => n.children().iter().all(|c| branch_ok(c, seat)),
        _ => false,
    }
}

/// What each hot-seat rule asks (spec §5c L3684), for [`Error::HotSeatTest`].
pub fn rule_text(rule: u8) -> &'static str {
    match rule {
        1 => "the key must occur exactly once, and not as the `tr()` internal key",
        2 => "the key must lie in a branch, not in the root unit",
        3 => {
            "its branch may hold only that one key (`pk` or `pkh`), `older`, `after` and `1`, \
             under conjunctions and single-child wrappers"
        }
        _ => "a conjunction that encloses its branch needs another key",
    }
}

/// The hot-seat test of stored seat `seat` on a template's walk (spec §5c
/// L3684, rules 1-4); [`Error::HotSeatTest`] names the first rule it fails.
pub fn hot_seat_test(walk: &Walk, seat: u8) -> Result<(), Error> {
    let fail = |rule: u8| Err(Error::HotSeatTest { seat, rule });
    let root = &walk.root;
    // 1. Exactly once, and not the internal key.
    let mut all = Vec::new();
    occurrences(root, &mut all);
    let internal = matches!(
        root.body,
        EBody::Tr {
            internal_key: InternalKey::Slot(i),
            ..
        } if i == seat
    );
    if internal || all.iter().filter(|&&k| k == seat).count() != 1 {
        return fail(1);
    }
    // 2. In a branch.
    let find = |id: u32| root.find(id).expect("unit node");
    let unit = walk.units.iter().find(|u| {
        u.kind == UnitKind::Branch
            && match u.alt {
                Some(Alt::Node(id)) => keys_in(find(id)).contains(&seat),
                Some(Alt::Pair { x, y }) => {
                    keys_in(find(x)).contains(&seat) || keys_in(find(y)).contains(&seat)
                }
                None => false,
            }
    });
    let Some(alt) = unit.and_then(|u| u.alt) else {
        return fail(2);
    };
    // 3. The branch's leaves and inner nodes.
    let (nodes, top): (Vec<&ENode>, u32) = match alt {
        Alt::Node(id) => (vec![find(id)], id),
        Alt::Pair { x, y } => (vec![find(x), find(y)], x),
    };
    if !nodes.iter().all(|n| branch_ok(n, seat)) {
        return fail(3);
    }
    // 4. No key in a conjunct of an enclosing conjunction. For a pair, the
    // andor itself is the branch's own conjunction, not an enclosing one.
    let path = root.path_to(top).expect("branch in tree");
    let depth = match alt {
        Alt::Node(_) => path.len(),
        Alt::Pair { .. } => path.len() - 1,
    };
    let mut node = root;
    for &ci in &path[..depth] {
        let kids = node.children();
        let others: Vec<usize> = match node.tag {
            Tag::AndV | Tag::AndB => (0..kids.len()).filter(|&j| j != ci).collect(),
            Tag::AndOr if ci < 2 => vec![1 - ci],
            _ => Vec::new(),
        };
        if others.iter().any(|&j| !keys_in(&kids[j]).is_empty()) {
            return fail(4);
        }
        node = &kids[ci];
    }
    Ok(())
}

/// Spec §3's decode rule (D): a child entry whose child letter is a seat's
/// letter, when that seat fails the hot-seat test, is refused. Skipped when
/// the template has no walk (step 4 of decode refuses it).
pub fn check_bundle_child_hot_seats(
    h: &Header,
    letters: &[u8],
    d: &Descriptor,
) -> Result<(), Error> {
    for e in h.bundle.iter().flatten() {
        let BundleEntry::Account {
            seed: AccountSeed::Letter { child: Some(c), .. },
            ..
        } = e
        else {
            continue;
        };
        let seats: Vec<usize> = (0..letters.len())
            .filter(|&i| letters[i] == c.child_letter)
            .collect();
        let [seat] = seats[..] else {
            continue;
        };
        let Ok(walk) = unit_walk(d) else {
            return Ok(());
        };
        hot_seat_test(&walk, seat as u8).map_err(|e| match e {
            Error::HotSeatTest { seat, rule } => Error::BundleChildSeatNotHot {
                letter: letter_char(c.child_letter),
                seat,
                rule,
            },
            e => e,
        })?;
    }
    Ok(())
}

/// `--hot @j` (typed) with or without `--hot-child` (spec §7 `create`
/// L5226): `--hot` needs `--hot-child`, `@j` must be a placeholder of the
/// template ([`Error::HotPlaceholderUnknown`]), and its seat (stored) must
/// pass the hot-seat test. Returns the stored seat.
pub fn hot_flag_check(
    t: &Template,
    hot: Option<u32>,
    hot_child: bool,
) -> Result<Option<u8>, Error> {
    let Some(j) = hot else {
        return Ok(None);
    };
    if !hot_child {
        return Err(Error::HotNeedsHotChild);
    }
    let seat = *t
        .typed_to_stored
        .get(&j)
        .ok_or(Error::HotPlaceholderUnknown(j))?;
    hot_seat_test(&unit_walk(&t.descriptor)?, seat)?;
    Ok(Some(seat))
}

/// The hot-child search's history inputs (spec §5c: the cards given with
/// `--sibling` or `--bundle-card`, `--retire-child`, `--first-hot-child`,
/// `--compromised`, and `--hot-on`, which is no history input of its own).
/// Empty: the floor is empty and no history input is given
/// ([`crate::history`], plan M10b).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HotHistory {
    /// The seat letters of the cards given with `--bundle-card` or
    /// `--sibling`. They never make a letter not free (spec §5c, "the ruled
    /// base rule"): a chosen child's letter that one of them uses is a
    /// warning, never a skip.
    pub other_card_letters: BTreeSet<u8>,
    /// The cards given with `--sibling` or `--bundle-card`.
    pub cards: Vec<crate::history::HistoryCard>,
    /// The md1 cards given with `--sibling` or `--bundle-card`
    /// ([`crate::history::HistoryCard::md1`]), read by the hot/cold
    /// guardrail's forward order only (review M13b r8 I-1): every seat is
    /// cold, with no letters, no child entry and no hot seat. `upgrade`'s
    /// own md1, set aside, is not among them.
    pub md1_cards: Vec<crate::history::HistoryCard>,
    /// `--retire-child <L>/<len>/<i>` (repeatable).
    pub retire: Vec<crate::history::ChildRef>,
    /// `--first-hot-child <L>`: the one-time attestation.
    pub first_hot_child: Option<u8>,
    /// `--compromised <set-id>` (repeatable): given cards, by set id.
    pub compromised: Vec<String>,
    /// `--accept-disproved-card <set-id>` (repeatable): given cards, by
    /// set id, that the parent may disprove beside `--first-hot-child`
    /// (errata E113).
    pub accept_disproved: Vec<String>,
    /// `--hot-on <set-id>` (repeatable): given cards, by set id.
    pub hot_on: Vec<String>,
    /// The `--supersedes` card's set id when a room successor keeps its hot
    /// child (spec §5d *A room successor that keeps the hot seat*): it is
    /// in `hot_on`, and the `--hot-on` checks run without the history-floor
    /// clause and the newer-or-shared-index clause.
    pub successor_keeps: Option<String>,
}

impl HotHistory {
    /// No history input: the floor is 0.
    pub fn none() -> HotHistory {
        HotHistory::default()
    }
}

/// The hot-child search (spec §5c L3865-3872, "One floor per parent"): the
/// first index above the floor of `history` (from 0 when it is empty)
/// through 15 whose child of `length` has a letter that is not the parent's
/// own and not in `taken` (the card's other seats and lettered bundle
/// entries). The seat letters of `--bundle-card`/`--sibling` cards
/// ([`HotHistory::other_card_letters`]) never make a letter not free (spec
/// §5c L4701, the ruled base rule). Refuses when no index is left
/// ([`crate::history::search_above`]). The history input rules are
/// [`crate::history::plan_hot_child`]'s.
pub fn hot_child_search(
    parent: &Seed,
    length: ChildLength,
    taken: &BTreeSet<u8>,
    history: &HotHistory,
) -> Result<(u32, Seed), Error> {
    let floor = crate::history::floors(parent, history)?.floor;
    crate::history::search_above(parent, length, taken, floor)
}

/// The hot-child search's choice ([`hot_child_choice`]).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct HotChildChoice {
    /// The child's index, 0 … 15.
    pub index: u32,
    /// The child.
    pub child: Seed,
    /// Whether a `--bundle-card`/`--sibling` card's seat uses the child's
    /// letter (never a skip, spec §5c: M13a's warning).
    pub letter_on_other_card: bool,
}

/// [`hot_child_search`] with the choice's letter reuse reported.
pub fn hot_child_choice(
    parent: &Seed,
    length: ChildLength,
    taken: &BTreeSet<u8>,
    history: &HotHistory,
) -> Result<HotChildChoice, Error> {
    let (index, child) = hot_child_search(parent, length, taken, history)?;
    let letter_on_other_card = history.other_card_letters.contains(&child.letter());
    Ok(HotChildChoice {
        index,
        child,
        letter_on_other_card,
    })
}

/// The hot entry for child `child` (spec §3: `A/24/i:86:0`, the parent's
/// letter, the child's length and index, and the child letter).
pub fn hot_entry(parent_letter: u8, child: &Seed) -> Result<BundleEntry, Error> {
    let (_, length, index) = child
        .child_of()
        .ok_or_else(|| Error::Bip85("the hot seed is not a derived child".into()))?;
    hot_entry_parts(parent_letter, length, index, child.letter())
}

/// The hot entry from its parts (spec §5c, §9 Q43: a hot child taken from
/// its public record, whose letter comes from its word 1): the parent's
/// letter, the child's length and index, and the child letter.
pub fn hot_entry_parts(
    parent_letter: u8,
    length: crate::header::ChildLength,
    index: u32,
    child_letter: u8,
) -> Result<BundleEntry, Error> {
    let index = u8::try_from(index)
        .ok()
        .filter(|i| u32::from(*i) < crate::bip85::HOT_RESERVED)
        .ok_or_else(|| Error::Bip85(format!("index {index} is outside the hot seat's 0 … 15")))?;
    Ok(BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: parent_letter,
            child: Some(Child {
                length,
                index,
                child_letter,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    })
}

/// The seat map with the hot seat's letter (spec §5c: "The hot seat carries
/// the hot child's own letter … which no other seat has").
pub fn with_hot_letter(
    cold: &[Option<u8>],
    hot_seat: u8,
    child_letter: u8,
) -> Result<Vec<u8>, Error> {
    let hot = usize::from(hot_seat);
    let mut out = Vec::with_capacity(cold.len().max(hot + 1));
    for i in 0..cold.len().max(hot + 1) {
        if i == hot {
            out.push(child_letter);
            continue;
        }
        match cold.get(i).copied().flatten() {
            Some(l) if l == child_letter => {
                return Err(Error::HotLetterOtherSeat {
                    letter: letter_char(l),
                    seat: i as u8,
                });
            }
            Some(l) => out.push(l),
            None => return Err(Error::SeatNoLetter(i as u8)),
        }
    }
    Ok(out)
}

/// A seed's 32 conventional children (spec §1a: 12- and 24-word, i = 0 …
/// 15), 12-word first.
pub fn conventional_children(seed: &Seed) -> Result<Vec<Seed>, Error> {
    let mut out = Vec::with_capacity(32);
    for length in [ChildLength::Words12, ChildLength::Words24] {
        for i in 0..crate::bip85::HOT_RESERVED {
            out.push(seed.bip85_child(length, i)?);
        }
    }
    Ok(out)
}

/// The `--hot-child <L>:<len>` parent (spec §5c L3865, L4234): the one given
/// seed with letter L, which must be given and must be a cold seed (not a
/// BIP-85 child of another given seed at the convention).
pub fn hot_child_parent(set: &SeedSet, letter: u8, length: ChildLength) -> Result<&Seed, Error> {
    let given = set.with_letter(letter);
    let parent = match given[..] {
        [] => {
            return Err(Error::HotChildParentMissing {
                letter: letter_char(letter),
                words: length.words(),
            });
        }
        [p] => p,
        _ => return Err(Error::HotParentSharedLetter(letter_char(letter))),
    };
    for other in &set.seeds {
        if other.same_seed(parent) {
            continue;
        }
        for c in conventional_children(other)? {
            if c.same_seed(parent) {
                let (_, len, index) = c.child_of().expect("derived child");
                return Err(Error::HotParentIsChild {
                    letter: letter_char(letter),
                    words: len.words(),
                    index,
                    parent: letter_char(other.letter()),
                });
            }
        }
    }
    Ok(parent)
}

/// The parent letter names one seed on the card (spec §5c L4242): refused
/// when two seats of letter `letter` have different known fingerprints, or
/// when a role lists `L#…` (`role_lists_fp`).
pub fn hot_parent_letter_check(
    letter: u8,
    seats: &[SeatKey],
    role_lists_fp: bool,
) -> Result<(), Error> {
    let fps: BTreeSet<Fingerprint> = seats
        .iter()
        .filter(|s| s.letter == Some(letter))
        .filter_map(|s| s.fingerprint)
        .collect();
    if role_lists_fp || fps.len() > 1 {
        return Err(Error::HotParentSharedLetter(letter_char(letter)));
    }
    Ok(())
}

/// What the guardrails know of one seat (index = stored `@i`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeatKey {
    /// Its letter.
    pub letter: Option<u8>,
    /// Its master fingerprint.
    pub fingerprint: Option<Fingerprint>,
    /// Its account xpub at the seat's origin.
    pub xpub: Option<Xpub>,
}

/// Whether two seats hold one seed (spec §5c: "decided by fingerprint first
/// … only when either fingerprint is unknown does the test fall back to
/// equal letters"); `None` when neither decides.
pub fn same_seed(a: &SeatKey, b: &SeatKey) -> Option<bool> {
    match (a.fingerprint, b.fingerprint, a.letter, b.letter) {
        (Some(x), Some(y), _, _) => Some(x == y),
        (_, _, Some(x), Some(y)) => Some(x == y),
        _ => None,
    }
}

/// The groups of seats one seed may fill ([`same_seed`]): each maximal set
/// of two or more seats that are pairwise one seed, sorted. With a
/// fingerprint unknown the test is not transitive (a and b share a letter,
/// b and c too, a and c have different fingerprints), so a seat can be in
/// two groups and two seats of different seeds never share one (errata E51
/// item 13, review r1-N-3).
pub fn same_seed_groups(seats: &[SeatKey]) -> Vec<Vec<u8>> {
    let adj = |a: usize, b: usize| same_seed(&seats[a], &seats[b]) == Some(true);
    let mut out = Vec::new();
    cliques(
        Vec::new(),
        (0..seats.len()).collect(),
        Vec::new(),
        &adj,
        &mut out,
    );
    out.sort();
    out
}

/// Bron-Kerbosch: every maximal clique of two or more extending `r` with
/// candidates `p`, none of `x`.
fn cliques(
    r: Vec<usize>,
    mut p: Vec<usize>,
    mut x: Vec<usize>,
    adj: &dyn Fn(usize, usize) -> bool,
    out: &mut Vec<Vec<u8>>,
) {
    if p.is_empty() && x.is_empty() {
        if r.len() > 1 {
            let mut g: Vec<u8> = r.iter().map(|i| *i as u8).collect();
            g.sort_unstable();
            out.push(g);
        }
        return;
    }
    while let Some(v) = p.first().copied() {
        let mut r2 = r.clone();
        r2.push(v);
        let p2 = p
            .iter()
            .copied()
            .filter(|u| *u != v && adj(v, *u))
            .collect();
        let x2 = x.iter().copied().filter(|u| adj(v, *u)).collect();
        cliques(r2, p2, x2, adj, out);
        p.remove(0);
        x.push(v);
    }
}

fn how(a: &SeatKey, b: &SeatKey) -> &'static str {
    if a.fingerprint.is_some() && b.fingerprint.is_some() {
        "equal master fingerprints"
    } else {
        "the same letter"
    }
}

/// Every co-required pair of seats (a < b) with its fragment, in pre-order.
fn co_required(n: &ENode, out: &mut Vec<(u8, u8, &'static str)>) {
    let mut push = |x: u8, y: u8, f: &'static str| {
        let p = (x.min(y), x.max(y), f);
        if x != y && !out.contains(&p) {
            out.push(p);
        }
    };
    match (&n.tag, &n.body) {
        (_, EBody::MultiKeys { indices, .. }) => {
            for (i, a) in indices.iter().enumerate() {
                for b in &indices[i + 1..] {
                    push(*a, *b, "multi fragment");
                }
            }
        }
        (Tag::Thresh, _) | (Tag::AndV | Tag::AndB | Tag::AndOr, _) => {
            let kids = n.children();
            let upto = if n.tag == Tag::AndOr { 2 } else { kids.len() };
            let what = if n.tag == Tag::Thresh {
                "`thresh`"
            } else {
                "conjunction"
            };
            let sets: Vec<BTreeSet<u8>> = kids[..upto].iter().map(keys_in).collect();
            for i in 0..sets.len() {
                for j in i + 1..sets.len() {
                    for a in &sets[i] {
                        for b in &sets[j] {
                            push(*a, *b, what);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    for c in n.children() {
        co_required(c, out);
    }
}

/// The same-seed guardrail (spec §5c L3642): refuses two seats of one seed
/// inside one `thresh` or multi fragment or on the two sides of one
/// conjunction, unless `accept` (`--same-seed`), which prints why.
pub fn same_seed_guard(walk: &Walk, seats: &[SeatKey], accept: bool) -> Result<Vec<String>, Error> {
    if seats
        .iter()
        .all(|s| s.letter.is_none() && s.fingerprint.is_none())
    {
        return Ok(vec![
            "the same-seed check was not possible: no seat has a letter or a master fingerprint"
                .into(),
        ]);
    }
    let mut pairs = Vec::new();
    co_required(&walk.root, &mut pairs);
    let mut lines = Vec::new();
    for (a, b, fragment) in pairs {
        let (Some(x), Some(y)) = (seats.get(usize::from(a)), seats.get(usize::from(b))) else {
            continue;
        };
        if same_seed(x, y) != Some(true) {
            continue;
        }
        if !accept {
            return Err(Error::SameSeed {
                a,
                b,
                fragment,
                how: how(x, y),
            });
        }
        lines.push(format!(
            "seats @{a} and @{b} hold one seed ({}) inside one {fragment}: one seed then supplies \
             several of the signatures the path requires, so the quorum is weaker than it looks",
            how(x, y)
        ));
    }
    Ok(lines)
}

/// What `create` prints when no seed is given (spec §5c L3665).
pub const CHILDREN_UNDETECTABLE: &str =
    "BIP-85 children cannot be detected: never put a BIP-85 child of a set's seed on a cold seat";

/// The BIP-85 children rule (spec §1a L1232, §5c L3665): given the seeds,
/// refuses (no override) a cold seat whose fingerprint or whose xpub at its
/// origin (`paths[i]`) belongs to one of a given seed's 32 conventional
/// children; without seeds prints [`CHILDREN_UNDETECTABLE`].
pub fn child_on_cold_seat(
    seeds: Option<&SeedSet>,
    seats: &[SeatKey],
    paths: &[DerivationPath],
    hot_seat: Option<u8>,
    network: Network,
) -> Result<Vec<String>, Error> {
    let Some(set) = seeds else {
        return Ok(vec![CHILDREN_UNDETECTABLE.into()]);
    };
    let mut children = Vec::new();
    for s in &set.seeds {
        for c in conventional_children(s)? {
            children.push((s.letter(), c));
        }
    }
    for (i, seat) in seats.iter().enumerate() {
        if Some(i as u8) == hot_seat {
            continue;
        }
        for (parent, c) in &children {
            let by_fp = seat.fingerprint == Some(c.master_fingerprint());
            let by_xpub = match (&seat.xpub, paths.get(i)) {
                (Some(x), Some(p)) => {
                    let cx = c.xpub_at(p, network)?;
                    cx.public_key == x.public_key && cx.chain_code == x.chain_code
                }
                _ => false,
            };
            if by_fp || by_xpub {
                let (_, len, index) = c.child_of().expect("derived child");
                return Err(Error::ChildOnColdSeat {
                    seat: i as u8,
                    words: len.words(),
                    index,
                    parent: letter_char(*parent),
                });
            }
        }
    }
    Ok(Vec::new())
}

/// The short-delay threshold on an axis (spec §6): 2,016 blocks, or 2,016 ·
/// 660 s.
fn threshold(axis: Axis) -> i128 {
    match axis {
        Axis::Height => SHORT_DELAY_BLOCKS,
        Axis::Time => SHORT_DELAY_BLOCKS * Rate::Slow.seconds(),
    }
}

/// How a one-sided test treats a delay equal to the short-delay threshold:
/// "within" and "under" are one test, closed (spec §6, r43 M-4; RB removed
/// the strict "under" of errata E31). One variant is left; the type is kept
/// for API stability, and a later API pass may remove it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tie {
    /// A delay equal to the threshold counts.
    Closed,
}

/// A block wait, printed as the block count and a day range (spec §17,
/// errata E88): `<N> blocks (<A> to <B> <unit>)`, and `1 block (<A> to <B>
/// <unit>)` for N = 1. A is N x 540 s and B is N x 660 s, each divided by
/// the unit's length, A rounded down and B rounded up. The unit is days
/// when N x 540 s is at least 86,400, else hours when it is at least
/// 3,600, else minutes; its word is always plural. N, A and B carry comma
/// thousands separators.
///
/// Precondition: `blocks >= 1` (no site passes less; a height the tip has
/// reached prints no wait). A debug build panics on less; a release build
/// adds no check.
pub fn blocks_wait_text(blocks: i128) -> String {
    debug_assert!(blocks >= 1, "blocks_wait_text: blocks >= 1, got {blocks}");
    let low = blocks * 540;
    let high = blocks * 660;
    let (unit, per) = if low >= 86_400 {
        ("days", 86_400)
    } else if low >= 3_600 {
        ("hours", 3_600)
    } else {
        ("minutes", 60)
    };
    let a = low / per;
    let b = (high + per - 1) / per;
    let count = if blocks == 1 {
        "1 block".to_owned()
    } else {
        format!("{} blocks", crate::tip::fmt_int(blocks))
    };
    format!(
        "{count} ({} to {} {unit})",
        crate::tip::fmt_int(a),
        crate::tip::fmt_int(b)
    )
}

/// The wait a counting reading prints (spec §17 item 2): the lock that sets
/// it decides. A block `older(v)` is `blocks_wait_text(v)`, a height
/// `after(H)` above the tip `blocks_wait_text(H - tip's height)`; any other
/// lock (a time lock, or none) keeps [`days_text`] of `wait`, in seconds.
/// The count comes from the lock, never from `wait / 540`.
pub(crate) fn reading_wait_text(r: &Reading, wait: i128, tip: Tip) -> String {
    match r.lock {
        Some(l) if l.kind == LockKind::Blocks => blocks_wait_text(i128::from(l.value)),
        Some(l) if l.kind == LockKind::Height => {
            blocks_wait_text(i128::from(l.value) - i128::from(tip.height))
        }
        _ => days_text(wait),
    }
}

/// A printed duration in the "after N days" family (errata E33): whole
/// days, rounded down; under one day whole hours, rounded down; under one
/// hour "less than 1 hour". Never "0 days" or "0 hours".
pub fn days_text(seconds: i128) -> String {
    let plural = |n: i128, unit: &str| {
        if n == 1 {
            format!("1 {unit}")
        } else {
            format!("{n} {unit}s")
        }
    };
    if seconds >= 86_400 {
        plural(seconds / 86_400, "day")
    } else if seconds >= 3_600 {
        plural(seconds / 3_600, "hour")
    } else {
        "less than 1 hour".into()
    }
}

/// When a path opens for a deposit at the tip, if within the short-delay
/// threshold: `(delay, "now" | "after N days")`. The test is one-sided,
/// decided at **660 s** a block for the path and the threshold alike (2,016
/// blocks, or 2,016 · 660 s; spec §5c, r35 M-7), a delay equal to the
/// threshold counting as `tie` says (errata E31). "after N days" is printed
/// at **540 s** a block, rounded down, a time `older` from its seconds,
/// hours under a day ([`days_text`], errata E33); `delay` is the decision's
/// (the axis's units, at 660 s), for choosing the earliest path.
pub fn opens_soon(p: &Path, tip: Tip, tie: Tie) -> Option<(i128, String)> {
    let axis = axis_of(&p.locks);
    let t = tip_on(axis, tip);
    let delay = opening(&p.locks, axis, Rate::Slow, tip).at(t) - t;
    let open = match tie {
        Tie::Closed => delay <= threshold(axis),
    };
    if !open {
        return None;
    }
    if delay <= 0 {
        return Some((0, "now".into()));
    }
    let at = opening(&p.locks, axis, Rate::Fast, tip).at(t);
    let print = at - t;
    let seconds = match axis {
        Axis::Height => print * Rate::Fast.seconds(),
        Axis::Time => print,
    };
    // The lock that sets the wait: the first block-based lock whose opening
    // at 540 s equals the path's (spec §17 item 2); its count, not the
    // seconds / 540, is printed. Any other lock keeps the days.
    let binding = p
        .locks
        .iter()
        .find(|l| l.kind.is_block_based() && lock_opening(l, axis, Rate::Fast, tip).at(t) == at);
    let wait = match binding {
        Some(l) if l.kind == LockKind::Blocks => blocks_wait_text(i128::from(l.value)),
        Some(l) => blocks_wait_text(i128::from(l.value) - i128::from(tip.height)),
        None => days_text(seconds),
    };
    Some((delay, format!("after {wait}")))
}

/// The hot/cold guardrail on one template (spec §5c L3750-3786): refuses,
/// with no override, the hot letter on any other seat and the hot key as
/// the `tr()` internal key; refuses unless `accept` (`--hot-cold-seed`) one
/// seed both on a single-key path whose opening time is **under** the
/// short-delay threshold (closed, at 660 s for path and threshold; spec §6
/// "Within" and "under", r43 M-4) and inside a multi-key quorum (§6's
/// definition, r44 I-1, r45 I-1/I-2), both by §6's counting reading
/// ([`crate::paths::Count`]), no signer path enumerated. "after N days" is
/// at 540 s a block (errata E33). The hot child is its own seed.
pub fn hot_cold_guard(
    ev: &Evaluator,
    seats: &[SeatKey],
    hot_seat: Option<u8>,
    accept: bool,
    ctx: &Ctx,
) -> Result<Vec<String>, Error> {
    if let Some(h) = hot_seat {
        let hk = seats.get(usize::from(h)).cloned().unwrap_or_default();
        if let Some(l) = hk.letter {
            if let Some(i) =
                (0..seats.len()).find(|&i| i != usize::from(h) && seats[i].letter == Some(l))
            {
                return Err(Error::HotLetterOtherSeat {
                    letter: letter_char(l),
                    seat: i as u8,
                });
            }
        }
        if matches!(
            ev.walk().root.body,
            EBody::Tr {
                internal_key: InternalKey::Slot(i),
                ..
            } if i == h
        ) {
            return Err(Error::HotInternalKey(h));
        }
    }
    // Slot 0 of the first receivable epochs, by §6's counting reading: a
    // single-key path is a seat σ whose v({σ}), at 660 s, is within the
    // threshold (closed) and below v(∅); a quorum seat is one §6's linear
    // test places inside a multi-key quorum.
    let none = BTreeSet::new();
    let mut singles: Vec<(u8, i128, String)> = Vec::new();
    let mut quorum: BTreeSet<u8> = BTreeSet::new();
    for e in first_epochs(ev, ctx)? {
        let slow = ev.member_count(e, 0, Rate::Slow, ctx.tip)?;
        let fast = ev.member_count(e, 0, Rate::Fast, ctx.tip)?;
        let open = slow.value(&none);
        for x in slow.seats() {
            if slow.in_quorum(x) {
                quorum.insert(x);
            }
            let alone = BTreeSet::from([x]);
            let v = slow.value(&alone);
            let below_empty = match (v, open) {
                (Some(v), Some(o)) => v < o,
                (Some(_), None) => true,
                (None, _) => false,
            };
            if !below_empty || !within_threshold(v, Rate::Slow) {
                continue;
            }
            let d = v.unwrap_or(0);
            let reading = fast.reading(&alone);
            let when = match reading.wait {
                Some(w) if d > 0 && w > 0 => {
                    format!("after {}", reading_wait_text(&reading, w, ctx.tip))
                }
                _ => "now".to_owned(),
            };
            match singles.iter_mut().find(|(s, _, _)| *s == x) {
                Some(s) if s.1 > d => *s = (x, d, when),
                Some(_) => {}
                None => singles.push((x, d, when)),
            }
        }
    }
    // σ is the lowest qualifying seat of its seed (r52 M-5, stored
    // numbering): take the candidates in seat order, not in the order the
    // epochs found them.
    singles.sort_by_key(|(seat, _, _)| *seat);
    let mut lines = Vec::new();
    for (a, _, when) in &singles {
        let Some(sa) = seats.get(usize::from(*a)) else {
            continue;
        };
        let same =
            |b: &u8| seats.get(usize::from(*b)).and_then(|sb| same_seed(sa, sb)) == Some(true);
        // Another seat of the seed first; the single-key seat itself when
        // it alone is in a quorum ("one seed … sits both on … and inside").
        let hit = quorum
            .iter()
            .copied()
            .find(|b| b != a && same(b))
            .or_else(|| quorum.contains(a).then_some(*a));
        let Some(b) = hit else {
            continue;
        };
        if !accept {
            return Err(Error::HotColdSeed {
                single: *a,
                quorum: b,
                when: when.clone(),
            });
        }
        lines.push(format!(
            "`--hot-cold-seed`: seat @{a}'s seed alone spends {when}, and the same seed sits in a \
             multi-key quorum at seat @{b}: whoever holds its device holds that quorum key too"
        ));
    }
    Ok(lines)
}

/// The per-slot hot-path warning (spec §5c L3720): every slot at which the
/// hot key alone spends now or within the short-delay threshold ("within"
/// closed, at 660 s for path and threshold; "after N days" at 540 s,
/// errata E31, E33), at the first receivable epoch for a deposit at the tip.
pub fn hot_open_slot_warnings(
    ev: &Evaluator,
    hot_seat: u8,
    ctx: &Ctx,
) -> Result<Vec<String>, Error> {
    let mut lines = Vec::new();
    for s in 0..ev.slot_count() {
        if ev.slot_refusal(s).is_some() {
            continue;
        }
        let mut best: Option<(i128, String)> = None;
        for e in first_epochs(ev, ctx)? {
            for p in ev.member_paths(e, s)? {
                if p.keys.len() != 1 || !p.keys.contains(&hot_seat) {
                    continue;
                }
                if let Some((d, when)) = opens_soon(&p, ctx.tip, Tie::Closed) {
                    if best.as_ref().is_none_or(|(b, _)| d < *b) {
                        best = Some((d, when));
                    }
                }
            }
        }
        if let Some((_, when)) = best {
            lines.push(format!(
                "at slot {s} the hot key alone spends {when}: a thief of the hot device can take \
                 deposits there"
            ));
        }
    }
    Ok(lines)
}

/// An md1 origin path as a BIP-32 derivation path.
pub fn derivation_path(o: &OriginPath) -> DerivationPath {
    DerivationPath::from(
        o.components
            .iter()
            .map(|c| {
                if c.hardened {
                    ChildNumber::Hardened { index: c.value }
                } else {
                    ChildNumber::Normal { index: c.value }
                }
            })
            .collect::<Vec<_>>(),
    )
}
