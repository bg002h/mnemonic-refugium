//! A member's spending paths and their opening times (spec §6 "Opening
//! times"; plan M9).
//!
//! A **path** of a member is one way to satisfy its script: the leaves
//! (keys, hashes, locks) one satisfaction needs. It corresponds to the same
//! path of slot 0 ("the same alternatives chosen, before any removal"): a row
//! keeps every template node's id while it rewrites the tree around it, so a
//! member path and its slot-0 path satisfy the same **template leaves**
//! ([`Path::leaves`]); only a lock a row adds (add-wait, add-deadline) is new.
//!
//! Paths through a `thresh` or a multi fragment are enumerated as the
//! distinct sets of locks their satisfying subsets carry, key-only subsets
//! collapsed into one (spec §6: "so a `thresh` does not multiply paths
//! combinatorially"); a collapsed path's keys and leaves are the union over
//! the subsets it stands for (*default*, errata E26). A `tr()` key path is a
//! path with no lock; an unspendable internal key (NUMS or Liana-style) has
//! no key path.
//!
//! A path's **opening time** for a deposit confirming at t is the latest of
//! its locks, a relative lock opening its value after confirmation and an
//! absolute lock at its value, and never before the deposit itself (a path
//! with no lock opens at t; *default*, errata E26). On one axis every opening
//! time is `max(fixed, t + wait)`: piecewise linear in t with integer
//! breakpoints, which [`decision_points`] turns into the finite set of
//! deposits that decides a comparison exactly (spec §6 "Exact decision").
//! All arithmetic is in `i128`: the inputs are `i64` tips and lock values,
//! and no product of two of them is formed, so nothing can overflow.

use std::collections::{BTreeMap, BTreeSet};

use md_codec::tag::Tag;
use md_codec::tree::InternalKey;

use crate::Error;
use crate::eval::{Evaluator, Op, Tip};
use crate::tree::{AbsKind, AfterVal, EBody, ENode, Lock, RelKind, is_wrapper};

/// The most paths one member may have before enumeration is refused
/// ([`Error::TooManyPaths`]): a bound on work, never reached by a template
/// of at most 16 units without a very wide `thresh`.
pub const MAX_PATHS: usize = 4096;

/// A lock's kind and units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LockKind {
    /// An absolute height lock (`after(n)`, n < 500,000,000).
    Height,
    /// An absolute time lock (`after(n)`, n ≥ 500,000,000).
    Time,
    /// A block-based `older(v)`.
    Blocks,
    /// A time-based `older()`: its value field counts units of 512 s.
    Seconds,
}

impl LockKind {
    /// Whether the lock is absolute (`after()`).
    pub fn is_absolute(self) -> bool {
        matches!(self, LockKind::Height | LockKind::Time)
    }

    /// Whether the lock is in blocks or a height (spec §6 "Axis").
    pub fn is_block_based(self) -> bool {
        matches!(self, LockKind::Height | LockKind::Blocks)
    }
}

/// What made a lock (evaluation step 2): the guardrails treat each origin
/// differently (the deadline guardrail excludes consented `open` locks; the
/// far-lock test counts a shift as j·Δ and measures a deadline lock at the
/// worst tip phase; `--accept-clamped` names a clamped shift or deadline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockOrigin {
    /// A template lock, possibly retuned (scale, set-wait, to-wait).
    Template,
    /// A template `after()` shifted j epochs (j ≠ 0).
    Shift(i64),
    /// A lock made by to-deadline or add-deadline with argument j.
    Deadline(i64),
    /// A lock `open` set to its kind's minimum.
    Open,
    /// A lock add-wait added.
    Added,
}

/// One lock of a path, valued at the member's epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathLock {
    /// The lock node's id in the working tree.
    pub node: u32,
    /// Its kind.
    pub kind: LockKind,
    /// An absolute lock's value after the clamp; a relative lock's value
    /// field (blocks, or 512-s units).
    pub value: i64,
    /// An absolute lock's value before the clamp (equal to `value` for a
    /// relative lock).
    pub unclamped: i64,
    /// Whether the clamp raised it to its kind's minimum.
    pub clamped: bool,
    /// What made it.
    pub origin: LockOrigin,
}

/// One spending path of a member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    /// The template leaves (keys, hashes, template locks) the path satisfies,
    /// by node id: equal for a member path and its slot-0 path.
    pub leaves: BTreeSet<u32>,
    /// The placeholders `@i` whose signatures the path needs.
    pub keys: BTreeSet<u8>,
    /// Its locks, by node id.
    pub locks: Vec<PathLock>,
    /// Whether it is a `tr()` key path.
    pub key_path: bool,
}

impl Path {
    /// Whether the path has no lock.
    pub fn is_lockless(&self) -> bool {
        self.locks.is_empty()
    }

    /// Whether the path opens exactly as `other` does: the same locks, by
    /// kind and value (spec §6: such a path is neither open nor reordered,
    /// errata E26).
    pub fn same_opening(&self, other: &Path) -> bool {
        let key = |p: &Path| {
            let mut v: Vec<(LockKind, i64)> = p.locks.iter().map(|l| (l.kind, l.value)).collect();
            v.sort();
            v
        };
        key(self) == key(other)
    }

    /// The path's keys as text, `@0, @2`.
    pub fn keys_text(&self) -> String {
        keys_text(&self.keys)
    }
}

/// A shape's mapping from its own `@j` to card seats, and back (J3 plan
/// must-decide `mr-fold-j3-r4-renumbered-shape-mapping`, review r4 I-1;
/// spec §3 *Shapes*: "shape k ≥ 1 carries a mapping from its local `@j`
/// to card seats"). Every reader that compares a shape's
/// [`crate::eval::Evaluator::member_key_sets`] or `member_paths` with card
/// seats maps through this one helper, by one rule: compare in card seats,
/// call the shape's evaluator in its local seats, print card seats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSeatMap {
    /// The card seat of each local `@j`, by j.
    seats: Vec<u8>,
}

impl CardSeatMap {
    /// The map whose local `@j` is card seat `seats[j]` (a shape's
    /// [`crate::card::CardShape::seats`]).
    pub fn new(seats: Vec<u8>) -> CardSeatMap {
        CardSeatMap { seats }
    }

    /// Whether every local `@j` is card seat j.
    pub fn is_identity(&self) -> bool {
        self.seats
            .iter()
            .enumerate()
            .all(|(j, &i)| usize::from(i) == j)
    }

    /// The card seat of local `@j` (a `j` past the map is kept, as
    /// [`crate::card::in_card_seats`] keeps it).
    pub fn to_card(&self, j: u8) -> u8 {
        self.seats.get(usize::from(j)).copied().unwrap_or(j)
    }

    /// The local `@j` of card seat `i`, `None` when the shape does not use
    /// that seat.
    pub fn to_local(&self, i: u8) -> Option<u8> {
        self.seats
            .iter()
            .position(|&x| x == i)
            .and_then(|j| u8::try_from(j).ok())
    }

    /// Each local seat of `s` as its card seat.
    pub fn set_to_card(&self, s: &BTreeSet<u8>) -> BTreeSet<u8> {
        s.iter().map(|&j| self.to_card(j)).collect()
    }

    /// Each card seat of `s` that the shape uses, as its local seat (a card
    /// seat the shape does not use is left out).
    pub fn set_to_local(&self, s: &BTreeSet<u8>) -> BTreeSet<u8> {
        s.iter().filter_map(|&i| self.to_local(i)).collect()
    }

    /// `p` with its keys in card seats (its leaves and locks are node ids,
    /// unchanged).
    pub fn path_to_card(&self, p: &Path) -> Path {
        Path {
            keys: self.set_to_card(&p.keys),
            ..p.clone()
        }
    }

    /// `q` in card seats; [`Quorum::Sets`] sorted again by size, then by
    /// card seats.
    pub fn quorum_to_card(&self, q: &Quorum) -> Quorum {
        match q {
            Quorum::Sets(v) => {
                let mut w: Vec<BTreeSet<u8>> = v.iter().map(|s| self.set_to_card(s)).collect();
                w.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
                Quorum::Sets(w)
            }
            Quorum::Groups { mand, groups } => Quorum::Groups {
                mand: self.set_to_card(mand),
                groups: groups
                    .iter()
                    .map(|(k, g)| (*k, self.set_to_card(g)))
                    .collect(),
            },
            Quorum::Over => Quorum::Over,
        }
    }

    /// [`crate::eval::Evaluator::member_key_sets`]' output in card seats,
    /// each path in its order.
    pub fn key_sets_to_card(&self, v: &[(Path, Quorum)]) -> Vec<(Path, Quorum)> {
        v.iter()
            .map(|(p, q)| (self.path_to_card(p), self.quorum_to_card(q)))
            .collect()
    }
}

/// Keys as text, `@0, @2` (`no key` for none).
pub fn keys_text(keys: &BTreeSet<u8>) -> String {
    if keys.is_empty() {
        return "no key".to_owned();
    }
    keys.iter()
        .map(|k| format!("@{k}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A path under construction: its template leaves, keys and locks.
#[derive(Debug, Clone, Default)]
struct Partial {
    leaves: BTreeSet<u32>,
    keys: BTreeSet<u8>,
    locks: BTreeMap<u32, PathLock>,
    key_path: bool,
}

impl Partial {
    fn merge(&self, other: &Partial) -> Partial {
        let mut out = self.clone();
        out.leaves.extend(other.leaves.iter().copied());
        out.keys.extend(other.keys.iter().copied());
        out.locks.extend(other.locks.iter().map(|(k, v)| (*k, *v)));
        out.key_path = false;
        out
    }

    fn into_path(self) -> Path {
        Path {
            leaves: self.leaves,
            keys: self.keys,
            locks: self.locks.into_values().collect(),
            key_path: self.key_path,
        }
    }
}

/// An `after()`'s value and clamp flag from its value before the clamp
/// (evaluation step 3): `(max(unclamped, minimum), unclamped < minimum)`.
/// The one formula that both the enumeration and the re-valuing of a cached
/// path skeleton use, so the two cannot drift.
fn after_fields(kind: AbsKind, unclamped: i64) -> (i64, bool) {
    (unclamped.max(kind.minimum()), unclamped < kind.minimum())
}

struct Walker<'a> {
    id_limit: u32,
    opened: &'a BTreeSet<u32>,
    value: &'a dyn Fn(AbsKind, AfterVal) -> i64,
    /// Group a `thresh`'s satisfying subsets by their locks (the guardrails'
    /// paths), or keep one path per subset (costing, errata E28). A multi is
    /// one leaf needing its keys' union: the key-set tests read the counting
    /// tree ([`Count`]), never split paths.
    collapse: bool,
}

fn check_count(n: usize) -> Result<(), Error> {
    if n > MAX_PATHS {
        Err(Error::TooManyPaths(MAX_PATHS))
    } else {
        Ok(())
    }
}

fn cross(a: &[Partial], b: &[Partial]) -> Result<Vec<Partial>, Error> {
    check_count(a.len().saturating_mul(b.len()))?;
    Ok(a.iter()
        .flat_map(|x| b.iter().map(move |y| x.merge(y)))
        .collect())
}

impl Walker<'_> {
    fn leaf(&self, n: &ENode) -> Partial {
        let mut p = Partial::default();
        if n.id < self.id_limit {
            p.leaves.insert(n.id);
        }
        p
    }

    fn lock(&self, n: &ENode, l: Lock) -> PathLock {
        match l {
            Lock::After { kind, val } => {
                let unclamped = (self.value)(kind, val);
                let (value, clamped) = after_fields(kind, unclamped);
                let origin = match val {
                    AfterVal::Open => LockOrigin::Open,
                    AfterVal::Deadline { j } => LockOrigin::Deadline(j),
                    AfterVal::Template { shift: 0, .. } => LockOrigin::Template,
                    AfterVal::Template { shift, .. } => LockOrigin::Shift(shift),
                };
                PathLock {
                    node: n.id,
                    kind: match kind {
                        AbsKind::Height => LockKind::Height,
                        AbsKind::Time => LockKind::Time,
                    },
                    value,
                    unclamped,
                    clamped,
                    origin,
                }
            }
            Lock::Older { kind, value } => {
                let origin = if n.id >= self.id_limit {
                    LockOrigin::Added
                } else if self.opened.contains(&n.id) {
                    LockOrigin::Open
                } else {
                    LockOrigin::Template
                };
                PathLock {
                    node: n.id,
                    kind: match kind {
                        RelKind::Blocks => LockKind::Blocks,
                        RelKind::Time => LockKind::Seconds,
                    },
                    value: i64::from(value),
                    unclamped: i64::from(value),
                    clamped: false,
                    origin,
                }
            }
        }
    }

    fn paths(&self, n: &ENode) -> Result<Vec<Partial>, Error> {
        match &n.body {
            EBody::KeyArg { index } => {
                let mut p = self.leaf(n);
                p.keys.insert(*index);
                Ok(vec![p])
            }
            EBody::MultiKeys { indices, .. } => {
                let mut p = self.leaf(n);
                p.keys.extend(indices.iter().copied());
                Ok(vec![p])
            }
            EBody::Hash256(_) | EBody::Hash160(_) => Ok(vec![self.leaf(n)]),
            EBody::Lock(l) => {
                let mut p = self.leaf(n);
                p.locks.insert(n.id, self.lock(n, *l));
                Ok(vec![p])
            }
            EBody::Empty => Ok(if n.tag == Tag::True {
                vec![Partial::default()]
            } else {
                Vec::new()
            }),
            EBody::Tr { internal_key, tree } => {
                let mut out = Vec::new();
                if let InternalKey::Slot(i) = internal_key {
                    let mut p = self.leaf(n);
                    p.keys.insert(*i);
                    p.key_path = true;
                    out.push(p);
                }
                if let Some(t) = tree {
                    out.extend(self.paths(t)?);
                }
                check_count(out.len())?;
                Ok(out)
            }
            EBody::Variable { k, children } => self.thresh(usize::from(*k), children),
            EBody::Children(c) => match n.tag {
                t if is_wrapper(t) => self.paths(&c[0]),
                Tag::Wsh | Tag::Sh => self.paths(&c[0]),
                Tag::AndV | Tag::AndB => cross(&self.paths(&c[0])?, &self.paths(&c[1])?),
                Tag::TapTree | Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => {
                    let mut out = Vec::new();
                    for x in c {
                        out.extend(self.paths(x)?);
                    }
                    check_count(out.len())?;
                    Ok(out)
                }
                Tag::AndOr => {
                    let mut out = cross(&self.paths(&c[0])?, &self.paths(&c[1])?)?;
                    out.extend(self.paths(&c[2])?);
                    check_count(out.len())?;
                    Ok(out)
                }
                t => Err(Error::Md(format!("no spending paths for {t:?}"))),
            },
        }
    }

    /// k of the children satisfied, the rest dissatisfied: grouped by the
    /// set of locks, keys and leaves the union over each group (with
    /// `collapse` off, grouped by locks and leaves: one path per subset).
    fn thresh(&self, k: usize, children: &[ENode]) -> Result<Vec<Partial>, Error> {
        let mut states: Vec<BTreeMap<Vec<u32>, Partial>> = vec![BTreeMap::new(); k + 1];
        states[0].insert(Vec::new(), Partial::default());
        for c in children {
            let cp = self.paths(c)?;
            let mut next = states.clone();
            for count in 0..k {
                for p in states[count].values() {
                    for q in &cp {
                        let m = p.merge(q);
                        let mut key: Vec<u32> = m.locks.keys().copied().collect();
                        if !self.collapse {
                            key.push(u32::MAX);
                            key.extend(m.leaves.iter().copied());
                        }
                        match next[count + 1].get_mut(&key) {
                            Some(e) => {
                                e.leaves.extend(m.leaves.iter().copied());
                                e.keys.extend(m.keys.iter().copied());
                            }
                            None => {
                                next[count + 1].insert(key, m);
                            }
                        }
                        check_count(next[count + 1].len())?;
                    }
                }
            }
            states = next;
        }
        Ok(states.pop().unwrap_or_default().into_values().collect())
    }
}

/// The paths of a working tree whose `after()`s are valued by `value`
/// (evaluation step 2, before the clamp). Nodes with an id below `id_limit`
/// are the template's; `opened` holds the ids of the `older()`s a row's
/// `open` set to 1 (an `open` `after()` says so itself). Refuses more than
/// [`MAX_PATHS`] paths. Paths come in a fixed order: by keys, then leaves.
pub fn tree_paths(
    tree: &ENode,
    id_limit: u32,
    opened: &BTreeSet<u32>,
    value: &dyn Fn(AbsKind, AfterVal) -> i64,
) -> Result<Vec<Path>, Error> {
    enumerate(tree, id_limit, opened, value, true)
}

/// [`tree_paths`] with each `thresh` satisfying subset its own path (not
/// grouped by locks): what the spending cost weighs, since subsets with the
/// same locks can differ in witness size (errata E28).
pub fn subset_paths(
    tree: &ENode,
    id_limit: u32,
    opened: &BTreeSet<u32>,
    value: &dyn Fn(AbsKind, AfterVal) -> i64,
) -> Result<Vec<Path>, Error> {
    enumerate(tree, id_limit, opened, value, false)
}

fn enumerate(
    tree: &ENode,
    id_limit: u32,
    opened: &BTreeSet<u32>,
    value: &dyn Fn(AbsKind, AfterVal) -> i64,
    collapse: bool,
) -> Result<Vec<Path>, Error> {
    let w = Walker {
        id_limit,
        opened,
        value,
        collapse,
    };
    let mut out: Vec<Path> = w.paths(tree)?.into_iter().map(Partial::into_path).collect();
    out.sort_by(|a, b| (&a.keys, &a.leaves).cmp(&(&b.keys, &b.leaves)));
    Ok(out)
}

// ---- the counting reading (spec §6 *Signer paths*; RB stage C) -------------

/// A member's tree as the counting reading sees it (spec §6 *Signer paths*):
/// the descriptor layer and the wrappers are gone, a `tr()` is the
/// alternative of its key path and its leaves, an `andor(X,Y,Z)` the
/// alternative of the `and` of X with Y against Z, and each lock its wait
/// from a deposit at the tip at one rate. Children keep the member's script
/// text order (a lock a row adds included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Count {
    /// A key, by seat.
    Key(u8),
    /// A `multi`, `sortedmulti`, `multi_a` or `sortedmulti_a` of threshold
    /// `k` over `keys`: never split into its k-subsets.
    Multi {
        /// The threshold.
        k: usize,
        /// Its seats.
        keys: Vec<u8>,
    },
    /// `1` (true) or `0` (false); an unspendable `tr()` internal key is
    /// `Const(false)`.
    Const(bool),
    /// A hash fragment: never satisfied by keys (∞).
    Hash,
    /// A lock: its wait in seconds from the deposit (0 when already past:
    /// the lock does not bind, [`Count::reading`]'s tie rule), and the lock
    /// itself.
    Lock {
        /// The wait, in seconds at the reading's rate.
        wait: i128,
        /// The lock.
        lock: PathLock,
    },
    /// An `and` form: the largest of its subs.
    And(Vec<Count>),
    /// An alternative: the smallest of its subs.
    Or(Vec<Count>),
    /// `thresh(k,…)`: the k-th smallest of its subs.
    Thresh {
        /// The threshold.
        k: usize,
        /// Its subs.
        subs: Vec<Count>,
    },
}

/// A key set's value v(S) (`None` for ∞, never) and the lock that sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// v(S): the earliest wait in seconds after the deposit at which S can
    /// satisfy the tree, `None` meaning never.
    pub wait: Option<i128>,
    /// The lock that sets it (none for a key or a constant).
    pub lock: Option<PathLock>,
}

/// ∞-aware order key: a finite wait before ∞.
fn key(w: Option<i128>) -> (bool, i128) {
    (w.is_none(), w.unwrap_or(0))
}

/// Among the readings that tie on `want` (an order key), the one that
/// carries the lock: the first block-based lock in script text order, else
/// the first of them (spec §6 *Paths* r45 M-6 as errata E88 amends it).
fn tied_reading(rs: &[Reading], want: (bool, i128)) -> Option<Reading> {
    let mut tied = rs.iter().filter(|x| key(x.wait) == want);
    let first = tied.next().copied()?;
    if first.lock.is_some_and(|l| l.kind.is_block_based()) {
        return Some(first);
    }
    Some(
        tied.find(|x| x.lock.is_some_and(|l| l.kind.is_block_based()))
            .copied()
            .unwrap_or(first),
    )
}

impl Count {
    /// The counting tree of a working tree whose `after()`s are valued by
    /// `value` (as [`tree_paths`] takes them), each lock's wait taken from a
    /// deposit at `tip` at `rate` (0 when already past: the lock does not
    /// bind): a relative lock its
    /// blocks at the rate or its 512-s units, an absolute height its distance
    /// from the tip's height at the rate, a time its distance from the tip's
    /// time.
    pub fn from_tree(
        tree: &ENode,
        id_limit: u32,
        opened: &BTreeSet<u32>,
        value: &dyn Fn(AbsKind, AfterVal) -> i64,
        rate: Rate,
        tip: Tip,
    ) -> Result<Count, Error> {
        let w = Walker {
            id_limit,
            opened,
            value,
            collapse: true,
        };
        count_node(&w, tree, rate, tip)
    }

    /// v(S): the earliest wait after the deposit at which the seats `s` can
    /// satisfy the tree, `None` meaning never.
    pub fn value(&self, s: &BTreeSet<u8>) -> Option<i128> {
        self.reading(s).wait
    }

    /// v(S) and the lock that sets it: a lock carries itself, a key or a
    /// constant none, an `and` form the lock of its largest sub, an
    /// alternative or a `thresh` the lock of the sub whose value it takes;
    /// on a tie the first block-based lock in script text order, else the
    /// first (spec §6, r45 M-6 as errata E88 amends it).
    pub fn reading(&self, s: &BTreeSet<u8>) -> Reading {
        let r = |wait: Option<i128>| Reading { wait, lock: None };
        match self {
            Count::Key(k) => r(s.contains(k).then_some(0)),
            Count::Multi { k, keys } => {
                r((keys.iter().filter(|x| s.contains(x)).count() >= *k).then_some(0))
            }
            Count::Const(b) => r(b.then_some(0)),
            Count::Hash => r(None),
            Count::Lock { wait, lock } => Reading {
                wait: Some(*wait),
                lock: Some(*lock),
            },
            Count::And(subs) => {
                let rs: Vec<Reading> = subs.iter().map(|c| c.reading(s)).collect();
                if rs.iter().any(|x| x.wait.is_none()) {
                    return r(None);
                }
                // The largest; on a tie the first block-based lock in text
                // order, else the first.
                let top = rs.iter().map(|x| key(x.wait)).max().unwrap_or((false, 0));
                tied_reading(&rs, top).unwrap_or(r(Some(0)))
            }
            Count::Or(subs) => {
                let rs: Vec<Reading> = subs.iter().map(|c| c.reading(s)).collect();
                let Some(least) = rs.iter().map(|x| key(x.wait)).min() else {
                    return r(None);
                };
                tied_reading(&rs, least).unwrap_or(r(None))
            }
            Count::Thresh { k, subs } => {
                let rs: Vec<Reading> = subs.iter().map(|c| c.reading(s)).collect();
                if *k == 0 {
                    return r(Some(0));
                }
                let mut waits: Vec<(bool, i128)> = rs.iter().map(|x| key(x.wait)).collect();
                waits.sort();
                let Some(&kth) = waits.get(k - 1) else {
                    return r(None);
                };
                // The sub with the k-th value; on a tie the first
                // block-based lock in text order, else the first.
                tied_reading(&rs, kth).unwrap_or(r(None))
            }
        }
    }

    /// Every seat of the tree.
    pub fn seats(&self) -> BTreeSet<u8> {
        let mut out = BTreeSet::new();
        self.collect_seats(&mut out);
        out
    }

    fn collect_seats(&self, out: &mut BTreeSet<u8>) {
        match self {
            Count::Key(k) => {
                out.insert(*k);
            }
            Count::Multi { keys, .. } => out.extend(keys.iter().copied()),
            Count::And(c) | Count::Or(c) | Count::Thresh { subs: c, .. } => {
                c.iter().for_each(|x| x.collect_seats(out))
            }
            _ => {}
        }
    }

    fn lock_waits(&self, out: &mut BTreeSet<i128>) {
        match self {
            Count::Lock { wait, .. } => {
                out.insert(*wait);
            }
            Count::And(c) | Count::Or(c) | Count::Thresh { subs: c, .. } => {
                c.iter().for_each(|x| x.lock_waits(out))
            }
            _ => {}
        }
    }

    fn holds(&self, x: u8) -> bool {
        match self {
            Count::Key(k) => *k == x,
            Count::Multi { keys, .. } => keys.contains(&x),
            Count::And(c) | Count::Or(c) | Count::Thresh { subs: c, .. } => {
                c.iter().any(|d| d.holds(x))
            }
            _ => false,
        }
    }

    /// Whether seat `x` is relevant at `t` (spec §6's linear test): at every
    /// node from the root to x's key leaf (or its multi fragment), the other
    /// subs d of an `and` form have v_d(A) ≤ t, those of an alternative
    /// v_d(∅) > t, and at a `thresh(k)` #{d : v_d(∅) ≤ t} ≤ k − 1 ≤
    /// #{d : v_d(A) ≤ t}.
    fn relevant(&self, x: u8, t: i128, all: &BTreeSet<u8>) -> bool {
        let none = BTreeSet::new();
        let le = |w: Option<i128>| w.is_some_and(|w| w <= t);
        let (subs, j) = match self {
            Count::Key(_) | Count::Multi { .. } => return self.holds(x),
            Count::And(c) | Count::Or(c) | Count::Thresh { subs: c, .. } => {
                match c.iter().position(|d| d.holds(x)) {
                    Some(j) => (c, j),
                    None => return false,
                }
            }
            _ => return false,
        };
        let others = || subs.iter().enumerate().filter(move |(i, _)| *i != j);
        let here = match self {
            Count::And(_) => others().all(|(_, d)| le(d.value(all))),
            Count::Or(_) => others().all(|(_, d)| !le(d.value(&none))),
            Count::Thresh { k, .. } => {
                let lo = others().filter(|(_, d)| le(d.value(&none))).count();
                let hi = others().filter(|(_, d)| le(d.value(all))).count();
                *k >= 1 && lo < *k && *k - 1 <= hi
            }
            _ => false,
        };
        here && subs[j].relevant(x, t, all)
    }

    /// Whether seat `x` sits inside a multi-key quorum (spec §6, r44 I-1,
    /// r45 I-1/I-2): some key set S of two or more seats, x among them, with
    /// v(S) < v(S \ {τ}) for every τ of S. Decided by §6's linear test: for
    /// some t in T (0 and every lock's wait), v({x}) > t and x is relevant
    /// at t. Every placeholder occurs once (E32), which the test needs.
    pub fn in_quorum(&self, x: u8) -> bool {
        let all = self.seats();
        if !all.contains(&x) {
            return false;
        }
        let mut ts = BTreeSet::from([0]);
        self.lock_waits(&mut ts);
        let alone = key(self.value(&BTreeSet::from([x])));
        ts.into_iter()
            .any(|t| alone > key(Some(t)) && self.relevant(x, t, &all))
    }
}

/// Converts one working-tree node (spec §6: the descriptor layer and the
/// wrappers pass through; `tr()` and `andor` become alternatives).
fn count_node(w: &Walker<'_>, n: &ENode, rate: Rate, tip: Tip) -> Result<Count, Error> {
    let sub = |c: &ENode| count_node(w, c, rate, tip);
    Ok(match &n.body {
        EBody::KeyArg { index } => Count::Key(*index),
        EBody::MultiKeys { k, indices } => Count::Multi {
            k: usize::from(*k),
            keys: indices.clone(),
        },
        EBody::Hash256(_) | EBody::Hash160(_) => Count::Hash,
        EBody::Lock(l) => {
            let lock = w.lock(n, *l);
            let o = lock_opening(&lock, Axis::Time, rate, tip);
            let t0 = i128::from(tip.time);
            Count::Lock {
                wait: (o.at(t0) - t0).max(0),
                lock,
            }
        }
        EBody::Empty => Count::Const(n.tag == Tag::True),
        EBody::Tr { internal_key, tree } => {
            let key = match internal_key {
                InternalKey::Slot(i) => Count::Key(*i),
                _ => Count::Const(false),
            };
            match tree {
                Some(t) => Count::Or(vec![key, sub(t)?]),
                None => key,
            }
        }
        EBody::Variable { k, children } => Count::Thresh {
            k: usize::from(*k),
            subs: children.iter().map(sub).collect::<Result<_, _>>()?,
        },
        EBody::Children(c) => match n.tag {
            t if is_wrapper(t) => sub(&c[0])?,
            Tag::Wsh | Tag::Sh => sub(&c[0])?,
            Tag::AndV | Tag::AndB => Count::And(c.iter().map(sub).collect::<Result<_, _>>()?),
            Tag::TapTree | Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => {
                Count::Or(c.iter().map(sub).collect::<Result<_, _>>()?)
            }
            Tag::AndOr => Count::Or(vec![
                Count::And(vec![sub(&c[0])?, sub(&c[1])?]),
                sub(&c[2])?,
            ]),
            t => return Err(Error::Md(format!("no counting reading for {t:?}"))),
        },
    })
}

/// Whether a wait is within the short-delay threshold at `rate`: at most
/// 2,016 blocks at the rate ("within" and "under" are one test, closed;
/// spec §6, r43 M-4). ∞ never is.
pub fn within_threshold(wait: Option<i128>, rate: Rate) -> bool {
    wait.is_some_and(|w| w <= crate::guard::SHORT_DELAY_BLOCKS * rate.seconds())
}

impl Evaluator {
    /// Member (e, s)'s counting tree at `rate` for a deposit at `tip`
    /// (spec §6 *Signer paths*). Refuses what [`Evaluator::member_paths`]
    /// refuses (an invalid member among them), but enumerates no path.
    pub fn member_count(&self, e: u64, s: usize, rate: Rate, tip: Tip) -> Result<Count, Error> {
        let slots = self.slot_count();
        if s >= slots {
            return Err(Error::SlotOutOfRange { slot: s, slots });
        }
        if !self.axis().has_axis() && e >= 1 {
            return Err(Error::NoEpochAxis(e));
        }
        if !self.epoch_exists(e) {
            return Err(self.epoch_gone(e));
        }
        let tree = self.shape_tree(s)?;
        let value = |k: AbsKind, v: AfterVal| self.after_unclamped(k, v, e);
        if !afters_in_range(tree, &value) {
            return Err(Error::InvalidMember { epoch: e, slot: s });
        }
        let row = self.row(s);
        let mut opened = BTreeSet::new();
        for (u, op) in self.units().iter().zip(&row.0) {
            if *op == Op::Open {
                opened.extend(u.lock_ids.iter().copied());
            }
        }
        Count::from_tree(tree, self.template_id_limit(), &opened, &value, rate, tip)
    }
}

/// Whether every `after()` of `tree`, valued by `value` and clamped, is
/// within its kind's range (spec §5 "Member (e, s) is valid").
fn afters_in_range(tree: &ENode, value: &dyn Fn(AbsKind, AfterVal) -> i64) -> bool {
    if let EBody::Lock(Lock::After { kind, val }) = tree.body {
        if !kind.in_range(value(kind, val).max(kind.minimum())) {
            return false;
        }
    }
    tree.children().iter().all(|c| afters_in_range(c, value))
}

impl Evaluator {
    /// The paths of member (e, s). Refuses what [`Evaluator::member`] refuses,
    /// and an invalid member ([`Error::InvalidMember`]).
    pub fn member_paths(&self, e: u64, s: usize) -> Result<Vec<Path>, Error> {
        self.member_paths_as(e, s, true)
    }

    /// [`Evaluator::member_paths`] with each `thresh` satisfying subset its
    /// own path ([`subset_paths`]; a multi stays one leaf): the kit note's
    /// hot-branch opening, which reads the locks of the hot key's own path.
    /// The key-set tests use [`Evaluator::member_count`] instead.
    pub(crate) fn member_leaf_paths(&self, e: u64, s: usize) -> Result<Vec<Path>, Error> {
        self.member_paths_as(e, s, false)
    }

    /// The checks run first and in their order, then slot s's skeleton for
    /// the form (built once, by the first call) is re-valued at e (plan
    /// `design/PLAN_mr_guard_sweep_speed.md` D1: the enumeration depends on
    /// the epoch only through each `after()`'s value). A slot with no
    /// skeleton is enumerated directly.
    fn member_paths_as(&self, e: u64, s: usize, collapse: bool) -> Result<Vec<Path>, Error> {
        let tree = self.member_paths_checks(e, s, true)?;
        self.paths_of(tree, e, s, collapse)
    }

    /// Slot 0's reference paths at epoch e (spec §6 "Opening times",
    /// journeys r8 R8-11): the template's paths at e, every lock set by
    /// §5's rule and kept at its value, in its kind's range or not. Past
    /// slot 0's last valid epoch E_0 slot 0 has no member (§5,
    /// [`Error::InvalidMember`]), but a row may outlive it, and §6's
    /// comparisons with slot 0 read lock values and opening times, never
    /// scripts: an out-of-range lock opens at its value, which no deposit
    /// reaches. Every other refusal of [`Evaluator::member_paths`] stands.
    pub fn reference_paths(&self, e: u64) -> Result<Vec<Path>, Error> {
        let tree = self.member_paths_checks(e, 0, false)?;
        self.paths_of(tree, e, 0, true)
    }

    /// Slot s's paths at e for one form, from its cached skeleton when it
    /// has one ([`Evaluator::member_paths_as`]).
    fn paths_of(&self, tree: &ENode, e: u64, s: usize, collapse: bool) -> Result<Vec<Path>, Error> {
        let count = || {
            self.caches()
                .enumerations
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        };
        let Some(cells) = self.caches().skeletons.get(s) else {
            count();
            return self.enumerate_at(tree, e, s, collapse);
        };
        let built = cells[usize::from(collapse)].get_or_init(|| {
            count();
            Skeleton::build(
                tree,
                self.template_id_limit(),
                &self.opened_ids(s),
                collapse,
            )
        });
        match built {
            Err(x) => Err(x.clone()),
            Ok(Some(sk)) => Ok(sk.at(self, e)),
            Ok(None) => {
                count();
                self.enumerate_at(tree, e, s, collapse)
            }
        }
    }

    /// The refusals of [`Evaluator::member_paths`], in their order: the slot
    /// range, no epoch axis, an epoch that does not exist, a refused slot,
    /// an invalid member (only when `in_range`). Returns slot s's tree.
    fn member_paths_checks(&self, e: u64, s: usize, in_range: bool) -> Result<&ENode, Error> {
        let slots = self.slot_count();
        if s >= slots {
            return Err(Error::SlotOutOfRange { slot: s, slots });
        }
        if !self.axis().has_axis() && e >= 1 {
            return Err(Error::NoEpochAxis(e));
        }
        if !self.epoch_exists(e) {
            return Err(self.epoch_gone(e));
        }
        let tree = self.shape_tree(s)?;
        let value = |k: AbsKind, v: AfterVal| self.after_unclamped(k, v, e);
        if in_range && !afters_in_range(tree, &value) {
            return Err(Error::InvalidMember { epoch: e, slot: s });
        }
        Ok(tree)
    }

    /// The ids of the `older()`s row s's `open` set to 1.
    fn opened_ids(&self, s: usize) -> BTreeSet<u32> {
        let row = self.row(s);
        let mut opened = BTreeSet::new();
        for (u, op) in self.units().iter().zip(&row.0) {
            if *op == Op::Open {
                opened.extend(u.lock_ids.iter().copied());
            }
        }
        opened
    }

    /// Slot s's tree enumerated at epoch e, directly (no cache).
    fn enumerate_at(
        &self,
        tree: &ENode,
        e: u64,
        s: usize,
        collapse: bool,
    ) -> Result<Vec<Path>, Error> {
        let value = |k: AbsKind, v: AfterVal| self.after_unclamped(k, v, e);
        let opened = self.opened_ids(s);
        if collapse {
            tree_paths(tree, self.template_id_limit(), &opened, &value)
        } else {
            subset_paths(tree, self.template_id_limit(), &opened, &value)
        }
    }

    /// [`Evaluator::member_paths_as`] computed directly, every check then the
    /// enumeration, touching no cache and no counter: the oracle of the
    /// phase GS unit rows.
    #[cfg(test)]
    fn member_paths_direct(&self, e: u64, s: usize, collapse: bool) -> Result<Vec<Path>, Error> {
        let tree = self.member_paths_checks(e, s, true)?;
        self.enumerate_at(tree, e, s, collapse)
    }

    /// The state of slot s's cached skeleton for one form (a test hook).
    #[cfg(test)]
    fn skeleton_state(&self, s: usize, collapse: bool) -> SkelState {
        match self
            .caches()
            .skeletons
            .get(s)
            .and_then(|c| c[usize::from(collapse)].get())
        {
            None => SkelState::NotBuilt,
            Some(Ok(Some(_))) => SkelState::Skeleton,
            Some(Ok(None)) => SkelState::Fallback,
            Some(Err(_)) => SkelState::Refused,
        }
    }
}

/// A slot's paths for one form with every `after()` valued by the
/// placeholder 0, and where each absolute lock sits (plan
/// `design/PLAN_mr_guard_sweep_speed.md` D1). The path set, its order, every
/// lock's node, kind and origin and every relative lock do not depend on
/// the epoch; only an absolute lock's `value`, `unclamped` and `clamped` do,
/// and [`Skeleton::at`] sets those. It holds no epoch's values.
#[derive(Debug)]
pub(crate) struct Skeleton {
    /// The enumeration with every `after()` valued by the placeholder 0.
    paths: Vec<Path>,
    /// Each absolute lock's position (path index, lock index) and the
    /// (kind, val) of its node, in path then lock order.
    afters: Vec<(usize, usize, AbsKind, AfterVal)>,
}

impl Skeleton {
    /// The skeleton of `tree` for one form, or `Ok(None)` when it cannot have
    /// one: a node id seen twice (a hand-built walk; direct enumeration
    /// keeps the later of two same-id locks, which a lookup by id need not),
    /// or an absolute lock with no `after()` node. The enumeration's `Err`
    /// is the same at every epoch.
    pub(crate) fn build(
        tree: &ENode,
        id_limit: u32,
        opened: &BTreeSet<u32>,
        collapse: bool,
    ) -> Result<Option<Skeleton>, Error> {
        let mut ids = BTreeSet::new();
        let mut nodes = BTreeMap::new();
        if !after_nodes(tree, &mut ids, &mut nodes) {
            return Ok(None);
        }
        let placeholder = |_: AbsKind, _: AfterVal| 0;
        let paths = enumerate(tree, id_limit, opened, &placeholder, collapse)?;
        let mut afters = Vec::new();
        for (i, p) in paths.iter().enumerate() {
            for (j, l) in p.locks.iter().enumerate() {
                if l.kind.is_absolute() {
                    let Some(&(kind, val)) = nodes.get(&l.node) else {
                        return Ok(None);
                    };
                    afters.push((i, j, kind, val));
                }
            }
        }
        Ok(Some(Skeleton { paths, afters }))
    }

    /// The paths at epoch e: each absolute lock valued as the enumeration
    /// values it (evaluation step 2, then [`after_fields`]).
    fn at(&self, ev: &Evaluator, e: u64) -> Vec<Path> {
        let mut out = self.paths.clone();
        for &(i, j, kind, val) in &self.afters {
            let unclamped = ev.after_unclamped(kind, val, e);
            let (value, clamped) = after_fields(kind, unclamped);
            let l = &mut out[i].locks[j];
            l.value = value;
            l.unclamped = unclamped;
            l.clamped = clamped;
        }
        out
    }
}

/// Records every node id of `n` in `ids` and each `after()` node's (kind,
/// val) in `afters`; false when an id is seen twice.
fn after_nodes(
    n: &ENode,
    ids: &mut BTreeSet<u32>,
    afters: &mut BTreeMap<u32, (AbsKind, AfterVal)>,
) -> bool {
    if !ids.insert(n.id) {
        return false;
    }
    if let EBody::Lock(Lock::After { kind, val }) = n.body {
        afters.insert(n.id, (kind, val));
    }
    n.children().iter().all(|c| after_nodes(c, ids, afters))
}

/// The state of one skeleton cell (a test hook, phase GS).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkelState {
    /// No call has built it yet.
    NotBuilt,
    /// A skeleton the calls re-value.
    Skeleton,
    /// No skeleton (a duplicate node id): the calls enumerate directly.
    Fallback,
    /// The enumeration's error, the same at every epoch.
    Refused,
}

/// The most minimal key sets [`Evaluator::member_key_sets`] works through
/// for one path.
pub const MAX_KEY_SETS: usize = 4096;

impl Evaluator {
    /// Each path of member (e, s) ([`Evaluator::member_paths`]) with the
    /// minimal key sets that sign it (the role table's threshold, errata E51
    /// item 13): its `thresh` subsets and each multi's k-subsets, supersets
    /// dropped, by size then seats. A path whose sets number more than
    /// [`MAX_KEY_SETS`], or every path when the subsets exceed [`MAX_PATHS`],
    /// takes its quorum from the tree instead ([`Quorum::Groups`], else
    /// [`Quorum::Over`]; review r1-M-1).
    pub fn member_key_sets(&self, e: u64, s: usize) -> Result<Vec<(Path, Quorum)>, Error> {
        let paths = self.member_paths(e, s)?;
        let subsets = match self.member_leaf_paths(e, s) {
            Ok(v) => Some(v),
            Err(Error::TooManyPaths(_)) => None,
            Err(x) => return Err(x),
        };
        let quorums = path_quorums(self.shape_tree(s)?, &paths, subsets.as_deref());
        Ok(paths.into_iter().zip(quorums).collect())
    }
}

/// The quorum of each of `paths` of `tree`, from its signing subsets where
/// they were counted ([`Evaluator::member_key_sets`]).
pub(crate) fn path_quorums(tree: &ENode, paths: &[Path], subsets: Option<&[Path]>) -> Vec<Quorum> {
    let mut multis = BTreeMap::new();
    collect_multis(tree, &mut multis);
    paths
        .iter()
        .map(|p| match subsets.and_then(|v| key_sets(p, v, &multis)) {
            Some(v) => Quorum::Sets(v),
            None => groups_of(tree, p),
        })
        .collect()
}

/// What signs one path (errata E51 item 13): its minimal key sets, or, past
/// [`MAX_KEY_SETS`], what the tree's `multi` and `thresh` nodes say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quorum {
    /// The minimal key sets, by size then seats.
    Sets(Vec<BTreeSet<u8>>),
    /// Too many sets to list: the seats every set needs, and each k-of
    /// group (k, its seats), read from a `multi` or a `thresh` of single
    /// keys.
    Groups {
        /// The seats every set needs.
        mand: BTreeSet<u8>,
        /// Each k-of group.
        groups: Vec<(usize, BTreeSet<u8>)>,
    },
    /// Too many sets to list, and no k-of form fits.
    Over,
}

impl Quorum {
    /// The role table's text ([`quorum_text`]); `None` when every key of
    /// the path must sign.
    /// Past the cap: "8 of @0, …, @15", "@0 + 8 of @1, …" (`None` with no
    /// group: every key signs), or "a quorum over @0, … (too many signing
    /// sets to list)", never a "with" that says every key signs (review
    /// r1-M-1).
    pub fn text(&self, keys: &BTreeSet<u8>, name: &dyn Fn(u8) -> String) -> Option<String> {
        let list = |v: &BTreeSet<u8>| v.iter().map(|x| name(*x)).collect::<Vec<_>>().join(", ");
        match self {
            Quorum::Sets(v) => quorum_text(keys, v, name),
            Quorum::Groups { groups, .. } if groups.is_empty() => None,
            Quorum::Groups { mand, groups } => {
                let mut parts: Vec<String> = mand.iter().map(|k| name(*k)).collect();
                parts.extend(groups.iter().map(|(k, g)| format!("{k} of {}", list(g))));
                Some(parts.join(" + "))
            }
            Quorum::Over => Some(format!(
                "a quorum over {} (too many signing sets to list)",
                list(keys)
            )),
        }
    }

    /// The keys of path `p` as every line names them: this quorum
    /// ([`Quorum::text`]), else all of them.
    pub fn path_text(&self, p: &Path) -> String {
        self.text(&p.keys, &|k| format!("@{k}"))
            .unwrap_or_else(|| p.keys_text())
    }
}

/// Path `p`'s quorum read from the tree, with no enumeration: the seats of
/// its key leaves outside any `thresh` (every set needs them), each `multi`
/// and each `thresh` of single keys a k-of group; [`Quorum::Over`] when a
/// `thresh` on the path has another child, or the seats do not add up to
/// the path's.
fn groups_of(tree: &ENode, p: &Path) -> Quorum {
    let mut mand = BTreeSet::new();
    let mut groups = Vec::new();
    if plain(tree, p, &mut mand, &mut groups) {
        let mut all = mand.clone();
        for (_, g) in &groups {
            all.extend(g.iter().copied());
        }
        if all == p.keys {
            return Quorum::Groups { mand, groups };
        }
    }
    Quorum::Over
}

/// A node that is one key under wrappers: (the key leaf's id, its seat).
fn single_key(n: &ENode) -> Option<(u32, u8)> {
    match &n.body {
        EBody::KeyArg { index } => Some((n.id, *index)),
        EBody::Children(c) if is_wrapper(n.tag) && c.len() == 1 => single_key(&c[0]),
        _ => None,
    }
}

fn touches(n: &ENode, p: &Path) -> bool {
    p.leaves.contains(&n.id) || n.children().iter().any(|c| touches(c, p))
}

/// [`groups_of`]'s walk; false when no k-of form fits. Outside a `thresh`
/// every leaf of a collapsed path is needed (an `and` crosses, an `or` is
/// another path); only a `thresh` merges its satisfying subsets.
fn plain(
    n: &ENode,
    p: &Path,
    mand: &mut BTreeSet<u8>,
    groups: &mut Vec<(usize, BTreeSet<u8>)>,
) -> bool {
    let on = p.leaves.contains(&n.id);
    let mut group = |k: usize, g: BTreeSet<u8>| {
        if k >= g.len() {
            mand.extend(g);
        } else {
            groups.push((k, g));
        }
    };
    match &n.body {
        EBody::KeyArg { index } => {
            if on {
                mand.insert(*index);
            }
            true
        }
        EBody::MultiKeys { k, indices } => {
            if on {
                group(usize::from(*k), indices.iter().copied().collect());
            }
            true
        }
        EBody::Tr {
            internal_key,
            tree: t,
        } => {
            if let (true, InternalKey::Slot(i)) = (on, internal_key) {
                mand.insert(*i);
            }
            t.as_deref().is_none_or(|t| plain(t, p, mand, groups))
        }
        EBody::Variable { k, children } => {
            if !children.iter().any(|c| touches(c, p)) {
                return true;
            }
            let Some(keys) = children.iter().map(single_key).collect::<Option<Vec<_>>>() else {
                return false;
            };
            let g: BTreeSet<u8> = keys.iter().map(|(_, i)| *i).collect();
            if g.len() != keys.len() || !keys.iter().all(|(id, _)| p.leaves.contains(id)) {
                return false;
            }
            group(usize::from(*k), g);
            true
        }
        _ => n.children().iter().all(|c| plain(c, p, mand, groups)),
    }
}

/// The fewest signatures that satisfy a subtree with each set of locks
/// (by node id), within one path's leaves and one set of seats.
type Signs = BTreeMap<BTreeSet<u32>, usize>;

/// Internal counting failures stay distinct from a valid absent witness.
#[derive(Debug)]
pub(crate) enum CountingFailure {
    Limit,
    UnsupportedTree,
    Tree(Error),
}

/// Exact lock-set recurrence shared by the plan route and compatibility wrapper.
/// An empty map is an exact absent witness, never a work-limit sentinel.
pub(crate) fn signing_states(
    tree: &ENode,
    path: &Path,
    held: &BTreeSet<u8>,
    id_limit: u32,
) -> Result<Signs, CountingFailure> {
    signs(tree, path, held, &BTreeSet::new(), id_limit)
}

impl Evaluator {
    /// Reason-bearing counting for the checked public-plan route.
    pub(crate) fn min_signers_precise(
        &self,
        slot: usize,
        path: &Path,
        held: &BTreeSet<u8>,
    ) -> Result<Option<usize>, CountingFailure> {
        let tree = self.shape_tree(slot).map_err(CountingFailure::Tree)?;
        let counts = signing_states(tree, path, held, self.template_id_limit())?;
        Ok(counts.get(&lock_nodes(path)).copied())
    }
}

fn signs_alt(a: &mut Signs, b: Signs) -> Result<(), CountingFailure> {
    for (l, v) in b {
        let e = a.entry(l).or_insert(usize::MAX);
        *e = (*e).min(v);
    }
    if a.len() > MAX_PATHS {
        Err(CountingFailure::Limit)
    } else {
        Ok(())
    }
}

fn signs_cross(a: &Signs, b: &Signs) -> Result<Signs, CountingFailure> {
    if a.len().saturating_mul(b.len()) > MAX_PATHS {
        return Err(CountingFailure::Limit);
    }
    let mut out = Signs::new();
    for (l, v) in a {
        for (l2, v2) in b {
            let mut u = l.clone();
            u.extend(l2.iter().copied());
            signs_alt(&mut out, Signs::from([(u, v + v2)]))?;
        }
    }
    Ok(out)
}

/// The shared counting walk. Bounds apply to every intermediate prefix/count
/// state, exactly as the earlier unrestricted collapsed walker checks them.
/// A seat of `free` (within `g`) signs and is not counted.
fn signs(
    n: &ENode,
    p: &Path,
    g: &BTreeSet<u8>,
    free: &BTreeSet<u8>,
    limit: u32,
) -> Result<Signs, CountingFailure> {
    let on = n.id >= limit || p.leaves.contains(&n.id);
    let one = |locks: BTreeSet<u32>, c: usize| Ok(Signs::from([(locks, c)]));
    let none = || Ok(Signs::new());
    let rec = |c: &ENode| signs(c, p, g, free, limit);
    let cost = |i: &u8| usize::from(!free.contains(i));
    match &n.body {
        EBody::KeyArg { index } if on && g.contains(index) => one(BTreeSet::new(), cost(index)),
        EBody::MultiKeys { k, indices }
            if on && indices.iter().filter(|x| g.contains(x)).count() >= usize::from(*k) =>
        {
            let gratis = indices
                .iter()
                .filter(|x| g.contains(x) && free.contains(x))
                .count();
            one(BTreeSet::new(), usize::from(*k).saturating_sub(gratis))
        }
        EBody::Hash256(_) | EBody::Hash160(_) if on => one(BTreeSet::new(), 0),
        EBody::Lock(_) if on => one(BTreeSet::from([n.id]), 0),
        EBody::Empty if n.tag == Tag::True => one(BTreeSet::new(), 0),
        EBody::KeyArg { .. }
        | EBody::MultiKeys { .. }
        | EBody::Hash256(_)
        | EBody::Hash160(_)
        | EBody::Lock(_)
        | EBody::Empty => none(),
        EBody::Tr {
            internal_key,
            tree: t,
        } => {
            let mut out = Signs::new();
            if let InternalKey::Slot(i) = internal_key {
                if p.key_path && p.leaves.contains(&n.id) && g.contains(i) {
                    out.insert(BTreeSet::new(), cost(i));
                }
            }
            if let Some(t) = t {
                signs_alt(&mut out, rec(t)?)?;
            }
            Ok(out)
        }
        EBody::Variable { k, children } => {
            let k = usize::from(*k);
            let mut states: Vec<Signs> = vec![Signs::new(); k + 1];
            states[0].insert(BTreeSet::new(), 0);
            for c in children {
                let cs = rec(c)?;
                let mut next = states.clone();
                for count in 0..k {
                    let add = signs_cross(&states[count], &cs)?;
                    signs_alt(&mut next[count + 1], add)?;
                }
                states = next;
            }
            states.pop().ok_or(CountingFailure::UnsupportedTree)
        }
        EBody::Children(c) => match n.tag {
            t if is_wrapper(t) => rec(&c[0]),
            Tag::Wsh | Tag::Sh => rec(&c[0]),
            Tag::AndV | Tag::AndB => signs_cross(&rec(&c[0])?, &rec(&c[1])?),
            Tag::TapTree | Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI => {
                let mut out = Signs::new();
                for x in c {
                    signs_alt(&mut out, rec(x)?)?;
                }
                Ok(out)
            }
            Tag::AndOr => {
                let mut out = signs_cross(&rec(&c[0])?, &rec(&c[1])?)?;
                signs_alt(&mut out, rec(&c[2])?)?;
                Ok(out)
            }
            _ => Err(CountingFailure::UnsupportedTree),
        },
    }
}

impl Evaluator {
    /// The fewest signatures seats `g` alone give to sign path `p` of slot
    /// `s` (a path of [`Evaluator::member_paths`]: within its leaves, with
    /// exactly its locks), read from the tree with no enumeration; `None`
    /// when they cannot, or when the tree has more than [`MAX_PATHS`] lock
    /// sets (the `--same-seed` quorum check past the cap, review r1-M-1).
    pub fn min_signers_within(
        &self,
        s: usize,
        p: &Path,
        g: &BTreeSet<u8>,
    ) -> Result<Option<usize>, Error> {
        match self.min_signers_precise(s, p, g) {
            Ok(value) => Ok(value),
            Err(CountingFailure::Tree(error)) => Err(error),
            // Preserve the existing public wrapper's intentionally lossy contract.
            Err(CountingFailure::Limit | CountingFailure::UnsupportedTree) => Ok(None),
        }
    }

    /// The fewest seats of `g` outside `free` that, with the seats of
    /// `free` (within `g`), sign path `p` of slot `s`, read from the tree
    /// as [`Evaluator::min_signers_within`] reads it (a seat of `free`
    /// signs and is not counted); `None` when `g` cannot sign it, or past
    /// the same limits.
    pub(crate) fn min_extra_signers_within(
        &self,
        s: usize,
        p: &Path,
        g: &BTreeSet<u8>,
        free: &BTreeSet<u8>,
    ) -> Option<usize> {
        let tree = self.shape_tree(s).ok()?;
        let counts = signs(tree, p, g, free, self.template_id_limit()).ok()?;
        counts.get(&lock_nodes(p)).copied()
    }
}

/// Every multi fragment of a tree: node id → (k, seats).
fn collect_multis(n: &ENode, out: &mut BTreeMap<u32, (usize, Vec<u8>)>) {
    if let EBody::MultiKeys { k, indices } = &n.body {
        out.insert(n.id, (usize::from(*k), indices.clone()));
    }
    for c in n.children() {
        collect_multis(c, out);
    }
}

fn lock_nodes(p: &Path) -> BTreeSet<u32> {
    p.locks.iter().map(|l| l.node).collect()
}

/// n choose k, saturating.
fn binomial(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut r: usize = 1;
    for i in 0..k {
        r = r.saturating_mul(n - i) / (i + 1);
    }
    r
}

/// The k-subsets of `items`.
fn combinations(items: &[u8], k: usize) -> Vec<Vec<u8>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (i, x) in items.iter().enumerate() {
        if items.len() - i < k {
            break;
        }
        for mut rest in combinations(&items[i + 1..], k - 1) {
            rest.insert(0, *x);
            out.push(rest);
        }
    }
    out
}

/// The minimal key sets of collapsed path `p`: the subset paths with its
/// locks and within its leaves, each multi leaf expanded to its k-subsets.
fn key_sets(
    p: &Path,
    subsets: &[Path],
    multis: &BTreeMap<u32, (usize, Vec<u8>)>,
) -> Option<Vec<BTreeSet<u8>>> {
    let locks = lock_nodes(p);
    let mut sets: Vec<BTreeSet<u8>> = Vec::new();
    for q in subsets.iter().filter(|q| {
        q.key_path == p.key_path && q.leaves.is_subset(&p.leaves) && lock_nodes(q) == locks
    }) {
        let ms: Vec<&(usize, Vec<u8>)> = q.leaves.iter().filter_map(|l| multis.get(l)).collect();
        let mut base = q.keys.clone();
        for (_, idx) in &ms {
            for x in idx {
                base.remove(x);
            }
        }
        let mut partial = vec![base];
        for (k, idx) in ms {
            if binomial(idx.len(), *k).saturating_mul(partial.len()) > MAX_KEY_SETS {
                return None;
            }
            let combos = combinations(idx, *k);
            partial = partial
                .iter()
                .flat_map(|a| {
                    combos.iter().map(move |c| {
                        let mut u = a.clone();
                        u.extend(c.iter().copied());
                        u
                    })
                })
                .collect();
        }
        sets.extend(partial);
        if sets.len() > MAX_KEY_SETS {
            return None;
        }
    }
    sets.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
    sets.dedup();
    let mut out: Vec<BTreeSet<u8>> = Vec::new();
    for x in sets {
        if !out.iter().any(|m| m.is_subset(&x)) {
            out.push(x);
        }
    }
    Some(out)
}

/// The most "one of" alternatives [`quorum_text`] prints.
pub const MAX_ALTS: usize = 8;

/// A path's signing requirement as the role table prints it (errata E51
/// item 13), `None` when every key of the path must sign: "2 of @0, @1,
/// @2", "@0 + 1 of @1, @2", or, when no threshold form fits, "one of @0 +
/// @1 or @2 + @3" (the first [`MAX_ALTS`] sets and the count, past that).
/// `name` prints a seat.
pub fn quorum_text(
    keys: &BTreeSet<u8>,
    sets: &[BTreeSet<u8>],
    name: &dyn Fn(u8) -> String,
) -> Option<String> {
    if sets.is_empty() || (sets.len() == 1 && sets[0] == *keys) {
        return None;
    }
    let list = |v: &mut dyn Iterator<Item = &u8>| v.map(|x| name(*x)).collect::<Vec<_>>();
    let union: BTreeSet<u8> = sets.iter().flatten().copied().collect();
    let mand: BTreeSet<u8> = sets[1..]
        .iter()
        .fold(sets[0].clone(), |a, b| a.intersection(b).copied().collect());
    let opt: Vec<u8> = union.difference(&mand).copied().collect();
    let k = sets[0].len();
    let uniform = union == *keys
        && !opt.is_empty()
        && sets.iter().all(|x| x.len() == k)
        && binomial(opt.len(), k - mand.len()) == sets.len();
    if uniform {
        let mut parts = list(&mut mand.iter());
        let m = k - mand.len();
        parts.push(format!("{m} of {}", list(&mut opt.iter()).join(", ")));
        return Some(parts.join(" + "));
    }
    let alts: Vec<String> = sets
        .iter()
        .take(MAX_ALTS)
        .map(|x| list(&mut x.iter()).join(" + "))
        .collect();
    if sets.len() > MAX_ALTS {
        // Review r1-N-3: a long list is cut, and says how long it is.
        return Some(format!(
            "one of {} or … ({} signing sets in all)",
            alts.join(" or "),
            sets.len()
        ));
    }
    Some(format!("one of {}", alts.join(" or ")))
}

impl Evaluator {
    /// The paths of slot s at any epoch, for the tests that ask only which
    /// paths carry a lock (a lock-up, an unlocked path): its locks are valued
    /// at epoch 0 with no range check (whether a path has a lock does not
    /// depend on the epoch).
    pub fn shape_paths(&self, s: usize) -> Result<Vec<Path>, Error> {
        let tree = self.shape_tree(s)?;
        let value = |k: AbsKind, v: AfterVal| self.after_unclamped(k, v, 0);
        tree_paths(tree, self.template_id_limit(), &BTreeSet::new(), &value)
    }
}

/// For each member path, its slot-0 path: the one with the same template
/// leaves, else (a collapsed `thresh` whose grouping a removal changed) the
/// first whose leaves contain the member path's. A member path with no
/// slot-0 path is refused as an internal error (rows never add a path).
pub fn correspond<'a>(
    member: &'a [Path],
    slot0: &'a [Path],
) -> Result<Vec<(&'a Path, &'a Path)>, Error> {
    member
        .iter()
        .map(|m| {
            slot0
                .iter()
                .find(|p| p.leaves == m.leaves)
                .or_else(|| slot0.iter().find(|p| p.leaves.is_superset(&m.leaves)))
                .map(|p| (m, p))
                .ok_or_else(|| {
                    Error::Md(format!(
                        "internal: the {} path has no slot-0 path",
                        m.keys_text()
                    ))
                })
        })
        .collect()
}

/// The slot-0 paths the row removed (no member path has their leaves).
pub fn removed<'a>(member: &[Path], slot0: &'a [Path]) -> Vec<&'a Path> {
    let kept: Vec<&Path> = correspond(member, slot0)
        .map(|v| v.into_iter().map(|(_, p)| p).collect())
        .unwrap_or_default();
    slot0
        .iter()
        .filter(|p| !kept.iter().any(|k| std::ptr::eq(*k, *p)))
        .collect()
}

/// The axis a comparison is decided on (spec §6 "Axis").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The deposit's height: every lock involved is in blocks or a height.
    Height,
    /// The deposit's time in seconds.
    Time,
}

/// The axis of a set of locks: height when every lock is in blocks or a
/// height, time otherwise.
pub fn axis_of<'a>(locks: impl IntoIterator<Item = &'a PathLock>) -> Axis {
    if locks.into_iter().all(|l| l.kind.is_block_based()) {
        Axis::Height
    } else {
        Axis::Time
    }
}

/// A block's length in seconds on one side of a comparison (spec §6: "a
/// converted block counted as exactly 540 s (9 minutes), 600 s or 660 s (11
/// minutes)").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// 9 minutes.
    Fast,
    /// The nominal 10 minutes.
    Nominal,
    /// 11 minutes.
    Slow,
}

impl Rate {
    /// Seconds per block.
    pub fn seconds(self) -> i128 {
        match self {
            Rate::Fast => 540,
            Rate::Nominal => 600,
            Rate::Slow => 660,
        }
    }
}

/// The tip's position on an axis: its height or its time.
pub fn tip_on(axis: Axis, tip: Tip) -> i128 {
    match axis {
        Axis::Height => i128::from(tip.height),
        Axis::Time => i128::from(tip.time),
    }
}

/// An opening time on one axis: `max(fixed, t + wait)` over the parts
/// present, t the deposit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    /// The latest absolute lock, on the axis.
    pub fixed: Option<i128>,
    /// The longest relative wait, on the axis (`Some(0)` for a path, which
    /// never opens before its deposit).
    pub wait: Option<i128>,
}

impl Opening {
    /// The opening for a deposit at t.
    pub fn at(&self, t: i128) -> i128 {
        match (self.fixed, self.wait) {
            (Some(f), Some(w)) => f.max(t + w),
            (Some(f), None) => f,
            (None, Some(w)) => t + w,
            (None, None) => t,
        }
    }

    /// The opening, doubled, for a doubled deposit t2 (half-units, spec §6:
    /// "in half-units, to stay in integers").
    pub fn at2(&self, t2: i128) -> i128 {
        match (self.fixed, self.wait) {
            (Some(f), Some(w)) => (2 * f).max(t2 + 2 * w),
            (Some(f), None) => 2 * f,
            (None, Some(w)) => t2 + 2 * w,
            (None, None) => t2,
        }
    }
}

/// One lock's own opening on an axis at one side's rate (no deposit floor):
/// an absolute lock at its value, a relative one at t plus its wait. On the
/// time axis a height converts as the tip's time plus its distance from the
/// tip's height at the rate, a block wait at the rate, and a 512-s unit as
/// 512 s. (On the height axis, which no lock of the other kind reaches, a
/// time converts back at the rate, rounded down, and 512-s units rounded
/// up.) The lock-up window and the dates use it; the open, reorder and
/// far-lock tests use [`lock_piece`] at a common rate (errata E28).
pub fn lock_opening(lock: &PathLock, axis: Axis, rate: Rate, tip: Tip) -> Opening {
    let r = rate.seconds();
    let v = i128::from(lock.value);
    let (h0, t0) = (i128::from(tip.height), i128::from(tip.time));
    let (fixed, wait) = match (axis, lock.kind) {
        (Axis::Height, LockKind::Height) | (Axis::Time, LockKind::Time) => (Some(v), None),
        (Axis::Height, LockKind::Blocks) => (None, Some(v)),
        (Axis::Height, LockKind::Time) => (Some(h0 + (v - t0).div_euclid(r)), None),
        (Axis::Height, LockKind::Seconds) => (None, Some((512 * v + r - 1).div_euclid(r))),
        (Axis::Time, LockKind::Height) => (Some(t0 + (v - h0) * r), None),
        (Axis::Time, LockKind::Blocks) => (None, Some(v * r)),
        (Axis::Time, LockKind::Seconds) => (None, Some(512 * v)),
    };
    Opening { fixed, wait }
}

/// A path's opening on an axis at a side's rate: the latest of its locks,
/// never before the deposit.
pub fn opening(locks: &[PathLock], axis: Axis, rate: Rate, tip: Tip) -> Opening {
    let mut fixed: Option<i128> = None;
    let mut wait: i128 = 0;
    for l in locks {
        let o = lock_opening(l, axis, rate, tip);
        if let Some(f) = o.fixed {
            fixed = Some(fixed.map_or(f, |x| x.max(f)));
        }
        if let Some(w) = o.wait {
            wait = wait.max(w);
        }
    }
    Opening {
        fixed,
        wait: Some(wait),
    }
}

// ---- the common-rate rule (errata E28) ------------------------------------

/// The range of the common block rate ρ, in seconds per block: 9 to 11
/// minutes.
pub const RATE_MIN: i128 = 540;
/// See [`RATE_MIN`].
pub const RATE_MAX: i128 = 660;

/// An affine function `a·t + b·ρ + c` of the deposit t and the common block
/// rate ρ (errata E28): one lock's opening, the deposit floor, or a
/// threshold line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    /// The deposit's coefficient.
    pub a: i128,
    /// The rate's coefficient.
    pub b: i128,
    /// The constant.
    pub c: i128,
}

impl Piece {
    /// The deposit itself, `t`.
    pub const DEPOSIT: Piece = Piece { a: 1, b: 0, c: 0 };

    /// Its value at a deposit and an integer rate.
    pub fn at(&self, t: i128, rho: i128) -> Result<i128, Error> {
        let v = self
            .a
            .checked_mul(t)
            .zip(self.b.checked_mul(rho))
            .and_then(|(x, y)| x.checked_add(y))
            .and_then(|x| x.checked_add(self.c));
        v.ok_or(Error::GuardArithmetic)
    }

    /// The piece at a fixed rate: no longer a function of ρ.
    pub fn at_rate(&self, rho: i128) -> Result<Piece, Error> {
        let c = self
            .b
            .checked_mul(rho)
            .and_then(|x| x.checked_add(self.c))
            .ok_or(Error::GuardArithmetic)?;
        Ok(Piece { a: self.a, b: 0, c })
    }
}

/// A lock's opening as a [`Piece`] on an axis. On the time axis: a time at
/// its value, a height at the tip's time plus its distance from the tip's
/// height at ρ per block, a block wait at t plus ρ per block, a 512-s unit
/// at t plus 512 s. On the height axis every lock involved is in blocks or
/// a height (the axis rule), so ρ does not appear; the conversions no lock
/// reaches there take the nominal 600 s.
pub fn lock_piece(lock: &PathLock, axis: Axis, tip: Tip) -> Piece {
    let v = i128::from(lock.value);
    let (h0, t0) = (i128::from(tip.height), i128::from(tip.time));
    let (a, b, c) = match (axis, lock.kind) {
        (Axis::Time, LockKind::Time) | (Axis::Height, LockKind::Height) => (0, 0, v),
        (Axis::Time, LockKind::Height) => (0, v - h0, t0),
        (Axis::Time, LockKind::Blocks) => (1, v, 0),
        (Axis::Time, LockKind::Seconds) => (1, 0, 512 * v),
        (Axis::Height, LockKind::Blocks) => (1, 0, v),
        (Axis::Height, LockKind::Time) => (0, 0, h0 + (v - t0).div_euclid(600)),
        (Axis::Height, LockKind::Seconds) => (1, 0, (512 * v + 599).div_euclid(600)),
    };
    Piece { a, b, c }
}

/// A path's opening as the pieces it is the maximum of: each lock's, and
/// the deposit (a path never opens before it).
pub fn pieces(locks: &[PathLock], axis: Axis, tip: Tip) -> Vec<Piece> {
    let mut out: Vec<Piece> = locks.iter().map(|l| lock_piece(l, axis, tip)).collect();
    out.push(Piece::DEPOSIT);
    out
}

/// The largest value of `f` over its pieces at a deposit and rate.
pub fn max_at(f: &[Piece], t: i128, rho: i128) -> Result<i128, Error> {
    let mut best: Option<i128> = None;
    for p in f {
        let v = p.at(t, rho)?;
        best = Some(best.map_or(v, |b| b.max(v)));
    }
    best.ok_or(Error::GuardArithmetic)
}

/// An exact rational `n / d`, d > 0.
#[derive(Debug, Clone, Copy)]
pub struct Rat {
    /// Numerator.
    pub n: i128,
    /// Denominator, positive.
    pub d: i128,
}

impl Rat {
    fn new(n: i128, d: i128) -> Rat {
        if d < 0 {
            Rat { n: -n, d: -d }
        } else {
            Rat { n, d }
        }
    }

    /// The largest integer at or below it.
    pub fn floor(&self) -> i128 {
        self.n.div_euclid(self.d)
    }

    /// The smallest integer at or above it.
    pub fn ceil(&self) -> i128 {
        -(-self.n).div_euclid(self.d)
    }
}

impl PartialEq for Rat {
    fn eq(&self, o: &Rat) -> bool {
        self.cmp(o) == std::cmp::Ordering::Equal
    }
}

impl Eq for Rat {}

impl PartialOrd for Rat {
    fn partial_cmp(&self, o: &Rat) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Rat {
    fn cmp(&self, o: &Rat) -> std::cmp::Ordering {
        cmp_products(self.n, o.d, o.n, self.d)
    }
}

/// `a·b` against `c·d`, exactly (256-bit products, no overflow).
fn cmp_products(a: i128, b: i128, c: i128, d: i128) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn wide(x: i128, y: i128) -> (i8, u128, u128) {
        let sign = if x == 0 || y == 0 {
            0
        } else if (x < 0) == (y < 0) {
            1
        } else {
            -1
        };
        const M: u128 = u64::MAX as u128;
        let (x, y) = (x.unsigned_abs(), y.unsigned_abs());
        let (x1, x0, y1, y0) = (x >> 64, x & M, y >> 64, y & M);
        let (p00, p01, p10, p11) = (x0 * y0, x0 * y1, x1 * y0, x1 * y1);
        let mid = (p00 >> 64) + (p01 & M) + (p10 & M);
        let lo = (p00 & M) | (mid << 64);
        let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
        (sign, hi, lo)
    }
    let (s1, h1, l1) = wide(a, b);
    let (s2, h2, l2) = wide(c, d);
    match s1.cmp(&s2) {
        Ordering::Equal => {}
        o => return o,
    }
    let mag = (h1, l1).cmp(&(h2, l2));
    match s1 {
        1 => mag,
        -1 => mag.reverse(),
        _ => Ordering::Equal,
    }
}

/// A linear condition `a·t + b·ρ + c < 0` (strict) or `≤ 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cons {
    a: i128,
    b: i128,
    c: i128,
    strict: bool,
}

fn diff(p: Piece, q: Piece, k: i128, strict: bool) -> Result<Cons, Error> {
    let c =
        p.c.checked_add(k)
            .and_then(|x| x.checked_sub(q.c))
            .ok_or(Error::GuardArithmetic)?;
    Ok(Cons {
        a: p.a - q.a,
        b: p.b - q.b,
        c,
        strict,
    })
}

/// `p + k < q`.
pub fn lt(p: Piece, q: Piece, k: i128) -> Result<Cons, Error> {
    diff(p, q, k, true)
}

/// `p + k ≤ q`.
pub fn le(p: Piece, q: Piece, k: i128) -> Result<Cons, Error> {
    diff(p, q, k, false)
}

fn ck(x: Option<i128>) -> Result<i128, Error> {
    x.ok_or(Error::GuardArithmetic)
}

/// The deposits over which the conditions `cons` hold for some common rate
/// ρ in [[`RATE_MIN`], [`RATE_MAX`]], among the deposits `lo ..= hi`: the
/// infimum and supremum (as exact rationals), or `None` when they hold at
/// none.
///
/// The set of (t, ρ) where every condition holds is a convex polygon P
/// less the edges of its strict conditions. Its closure's extent in t is
/// the least and greatest t over P's vertices (each where two condition
/// lines, bounds included, cross). The set itself is nonempty exactly when
/// P is and no strict condition's line holds all of P (a line that does not
/// contain P misses its relative interior), so the vertices decide that
/// too. Everything is exact integer arithmetic; an overflow is
/// [`Error::GuardArithmetic`].
pub fn span(cons: &[Cons], lo: i128, hi: i128) -> Result<Option<(Rat, Rat)>, Error> {
    let mut lines: Vec<Cons> = Vec::with_capacity(cons.len() + 4);
    for c in cons {
        if c.a == 0 && c.b == 0 {
            let holds = if c.strict { c.c < 0 } else { c.c <= 0 };
            if !holds {
                return Ok(None);
            }
        } else {
            lines.push(*c);
        }
    }
    let conds = lines.len();
    let bound = |a, b, c| Cons {
        a,
        b,
        c,
        strict: false,
    };
    lines.push(bound(-1, 0, lo));
    lines.push(bound(1, 0, ck(0i128.checked_sub(hi))?));
    lines.push(bound(0, -1, RATE_MIN));
    lines.push(bound(0, 1, -RATE_MAX));
    // Vertices as (t·D, ρ·D, D), D > 0.
    let mut verts: Vec<(i128, i128, i128)> = Vec::new();
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            let (p, q) = (lines[i], lines[j]);
            let det = ck(p
                .a
                .checked_mul(q.b)
                .zip(p.b.checked_mul(q.a))
                .and_then(|(x, y)| x.checked_sub(y)))?;
            if det == 0 {
                continue;
            }
            // a1 t + b1 ρ = −c1, a2 t + b2 ρ = −c2.
            let tn = ck(p
                .b
                .checked_mul(q.c)
                .zip(q.b.checked_mul(p.c))
                .and_then(|(x, y)| x.checked_sub(y)))?;
            let rn = ck(q
                .a
                .checked_mul(p.c)
                .zip(p.a.checked_mul(q.c))
                .and_then(|(x, y)| x.checked_sub(y)))?;
            let (tn, rn, d) = if det < 0 {
                (-tn, -rn, -det)
            } else {
                (tn, rn, det)
            };
            let mut ok = true;
            for l in &lines {
                if eval(l, tn, rn, d)? > 0 {
                    ok = false;
                    break;
                }
            }
            if ok {
                verts.push((tn, rn, d));
            }
        }
    }
    if verts.is_empty() {
        return Ok(None);
    }
    for l in &lines[..conds] {
        if l.strict {
            let mut all_on = true;
            for &(tn, rn, d) in &verts {
                if eval(l, tn, rn, d)? != 0 {
                    all_on = false;
                    break;
                }
            }
            if all_on {
                return Ok(None);
            }
        }
    }
    let ts: Vec<Rat> = verts.iter().map(|&(tn, _, d)| Rat::new(tn, d)).collect();
    let min = ts.iter().min().copied().ok_or(Error::GuardArithmetic)?;
    let max = ts.iter().max().copied().ok_or(Error::GuardArithmetic)?;
    Ok(Some((min, max)))
}

/// `a·t + b·ρ + c` at the vertex (t·D, ρ·D, D), times D.
fn eval(l: &Cons, tn: i128, rn: i128, d: i128) -> Result<i128, Error> {
    ck(l.a
        .checked_mul(tn)
        .zip(l.b.checked_mul(rn))
        .and_then(|(x, y)| x.checked_add(y))
        .zip(l.c.checked_mul(d))
        .and_then(|(x, y)| x.checked_add(y)))
}

/// The union of [`span`]s: where some region holds.
pub fn span_any(regions: &[Vec<Cons>], lo: i128, hi: i128) -> Result<Option<(Rat, Rat)>, Error> {
    let mut out: Option<(Rat, Rat)> = None;
    for r in regions {
        if let Some((a, b)) = span(r, lo, hi)? {
            out = Some(match out {
                None => (a, b),
                Some((x, y)) => (x.min(a), y.max(b)),
            });
        }
    }
    Ok(out)
}

/// The largest of `max(f) − max(g)` over the common rates ρ in
/// [[`RATE_MIN`], [`RATE_MAX`]] at deposit t, exactly: between two rates
/// where some pair of pieces cross, every piece keeps its order, so the
/// difference is affine there and its largest value is at such a rate or
/// at an end.
pub fn max_gap(f: &[Piece], g: &[Piece], t: i128) -> Result<Rat, Error> {
    let all: Vec<Piece> = f.iter().chain(g).copied().collect();
    // Candidate rates p / q.
    let mut rates: Vec<(i128, i128)> = vec![(RATE_MIN, 1), (RATE_MAX, 1)];
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let (p, q) = (all[i], all[j]);
            let db = p.b - q.b;
            if db == 0 {
                continue;
            }
            let num = ck((p.a - q.a)
                .checked_mul(t)
                .and_then(|x| x.checked_add(p.c))
                .and_then(|x| x.checked_sub(q.c)))?;
            let r = Rat::new(-num, db);
            if r >= Rat::new(RATE_MIN, 1) && r <= Rat::new(RATE_MAX, 1) {
                rates.push((r.n, r.d));
            }
        }
    }
    let mut best: Option<Rat> = None;
    for (rn, rd) in rates {
        // Each piece times rd: a·t·rd + b·rn + c·rd.
        let val = |p: &Piece| -> Result<i128, Error> {
            ck(p.a
                .checked_mul(t)
                .and_then(|x| x.checked_mul(rd))
                .zip(p.b.checked_mul(rn))
                .and_then(|(x, y)| x.checked_add(y))
                .zip(p.c.checked_mul(rd))
                .and_then(|(x, y)| x.checked_add(y)))
        };
        let mut mf: Option<i128> = None;
        for p in f {
            let v = val(p)?;
            mf = Some(mf.map_or(v, |x| x.max(v)));
        }
        let mut mg: Option<i128> = None;
        for p in g {
            let v = val(p)?;
            mg = Some(mg.map_or(v, |x| x.max(v)));
        }
        let (Some(a), Some(b)) = (mf, mg) else {
            return Err(Error::GuardArithmetic);
        };
        let r = Rat::new(ck(a.checked_sub(b))?, rd);
        best = Some(best.map_or(r, |x| x.max(r)));
    }
    best.ok_or(Error::GuardArithmetic)
}

/// The doubled deposits that decide every comparison `f(t) + k` against
/// `g(t)` among `openings`, for each offset k in `offsets` (and 0), over the
/// deposits `lo ..= hi` (`hi = None`: no upper end). Returned ascending: both
/// ends, every point where an opening changes slope or two of them (offset
/// by k) are equal, and the midpoint of each piece, all doubled so the
/// midpoints are integers. With `hi = None` one deposit past the last point
/// stands for the rest (every comparison is constant there).
///
/// Every opening is `max(c, t + r)` (or one part of it), so two of them,
/// one offset by k, can only change order where `t = c − r ± k` for a
/// constant c of one and a wait r of the other (a wait of 0 included, for
/// a lone constant); between two consecutive such points every comparison
/// is constant.
pub fn decision_points(
    openings: &[&Opening],
    offsets: &[i128],
    lo: i128,
    hi: Option<i128>,
) -> Vec<i128> {
    let consts: BTreeSet<i128> = openings.iter().filter_map(|o| o.fixed).collect();
    let mut waits: BTreeSet<i128> = openings.iter().filter_map(|o| o.wait).collect();
    waits.insert(0);
    let mut ks: BTreeSet<i128> = offsets.iter().copied().collect();
    ks.insert(0);
    let mut pts: BTreeSet<i128> = BTreeSet::new();
    pts.insert(lo);
    for c in &consts {
        for r in &waits {
            for k in &ks {
                for x in [c - r + k, c - r - k] {
                    if x > lo && hi.is_none_or(|h| x < h) {
                        pts.insert(x);
                    }
                }
            }
        }
    }
    match hi {
        Some(h) if h > lo => {
            pts.insert(h);
        }
        Some(_) => {}
        None => {
            let last = pts.iter().next_back().copied().unwrap_or(lo);
            pts.insert(last + 1);
        }
    }
    let v: Vec<i128> = pts.into_iter().collect();
    let mut out = Vec::with_capacity(v.len() * 2);
    for (i, p) in v.iter().enumerate() {
        if i > 0 {
            out.push(v[i - 1] + p);
        }
        out.push(2 * p);
    }
    out
}

/// Where a condition holds over [`decision_points`]' doubled points: the
/// infimum and supremum of the deposits (on the axis) at which it holds, or
/// `None` when it holds at none. `open_end` says the last point stands for
/// every later deposit (the supremum is then [`i128::MAX`] when the
/// condition holds there).
pub fn extent(points: &[i128], holds: &[bool], open_end: bool) -> Option<(i128, i128)> {
    let first = holds.iter().position(|h| *h)?;
    let last = holds.iter().rposition(|h| *h)?;
    // Even indexes are points (doubled), odd ones midpoints.
    let inf = if first % 2 == 1 {
        points[first - 1] / 2
    } else {
        points[first] / 2
    };
    let sup = if open_end && last == points.len() - 1 {
        i128::MAX
    } else if last % 2 == 1 {
        points[last + 1] / 2
    } else {
        points[last] / 2
    };
    Some((inf, sup))
}

// ---- phase GS rows (plan `design/PLAN_mr_guard_sweep_speed.md`) ------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EpochAxis, Row};
    use crate::template::{Keys, parse_template};
    use crate::tree::NUMS_X_ONLY_HEX;

    /// The coarse Δ of these fixtures (about 1,900 epochs on a height axis
    /// anchored near 1,260,000).
    const D: u32 = 262_144;

    const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
    const LONG_SLEEP: &str =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";
    const TRANSPOSED_WAIT: &str = "tr(NUMS,{and_v(v:pk(@0),and_v(v:after(1260000),older(30000))),and_v(v:pk(@1),older(52560))})";
    const TWO_AFTERS: &str =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(158546400)))))";

    fn hx(d: u32) -> EpochAxis {
        EpochAxis {
            delta_height: Some(d),
            ..EpochAxis::none()
        }
    }

    fn hxa(d: u32, a: u32) -> EpochAxis {
        EpochAxis {
            anchor_height: Some(a),
            ..hx(d)
        }
    }

    fn tx(d: u32) -> EpochAxis {
        EpochAxis {
            delta_time: Some(d),
            ..EpochAxis::none()
        }
    }

    fn walk_of(text: &str) -> crate::walk::Walk {
        let t = parse_template(
            &text.replace("NUMS", NUMS_X_ONLY_HEX),
            Keys::Synthetic,
            crate::Network::Testnet,
        )
        .unwrap_or_else(|e| panic!("{text}: {e}"));
        crate::walk::unit_walk(&t.descriptor).unwrap()
    }

    fn rows(r: &[&str]) -> Vec<Row> {
        r.iter().map(|x| x.parse().unwrap()).collect()
    }

    /// A writer's evaluator.
    fn ev(text: &str, axis: EpochAxis, r: &[&str]) -> Evaluator {
        let t = parse_template(
            &text.replace("NUMS", NUMS_X_ONLY_HEX),
            Keys::Synthetic,
            crate::Network::Testnet,
        )
        .unwrap_or_else(|e| panic!("{text}: {e}"));
        Evaluator::new(&t.descriptor, axis, rows(r)).unwrap_or_else(|e| panic!("{text} {r:?}: {e}"))
    }

    /// The CLI's 16-unit height-axis template (`jf3_items.rs`, `tr16`).
    fn tr16() -> String {
        let leaf = |i: usize| format!("and_v(v:pk(@{}),older({}))", i + 1, 1000 + i * 10);
        let pair = |a: usize, b: usize| format!("{{{},{}}}", leaf(a), leaf(b));
        let quad = |a: usize| format!("{{{},{}}}", pair(a, a + 1), pair(a + 2, a + 3));
        let oct = |a: usize| format!("{{{},{}}}", quad(a), quad(a + 4));
        let t = format!(
            "{{{},{{{},{{{},{{{},pk(@0)}}}}}}}}",
            oct(0),
            quad(8),
            pair(12, 13),
            leaf(14)
        );
        format!("tr(UNSPENDABLE(liana),{t})")
    }

    /// Rows of 16 operations: `add-deadline-height:1` on unit r.
    fn tr16_rows(n: usize) -> Vec<String> {
        (0..n)
            .map(|r| {
                (0..16)
                    .map(|u| {
                        if u == r {
                            "add-deadline-height:1"
                        } else {
                            "keep"
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    /// The oracle row's fixtures: (name, evaluator).
    fn fixtures() -> Vec<(String, Evaluator)> {
        let t16 = tr16();
        let r16 = tr16_rows(4);
        let r16: Vec<&str> = r16.iter().map(String::as_str).collect();
        let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
        let pair2 = "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(1260000)))))";
        let pair1 = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1260000),after(1260000)))))";
        let thresh = "wsh(or_d(pk(@0),thresh(2,pk(@1),s:pk(@2),sln:after(1260000))))";
        let multi = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";
        let keypath = "tr(@0,{and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),older(1000))})";
        let keys: Vec<String> = (1..15).map(|i| format!("s:pk(@{i})")).collect();
        let wide = format!("wsh(thresh(8,pk(@0),{}))", keys.join(","));
        vec![
            ("tr16".into(), ev(&t16, hxa(D, 1_300_000), &r16)),
            (
                "owner/heir".into(),
                ev(
                    OWNER_HEIR,
                    hx(D),
                    &["keep shift:-6", "keep shift:+1", "add-wait:4320 keep"],
                ),
            ),
            (
                "time".into(),
                ev(
                    time,
                    tx(1_200_000),
                    &[
                        "keep shift:-1",
                        "keep shift:-1100",
                        "add-deadline-time:1 keep",
                        "keep open",
                    ],
                ),
            ),
            (
                "equal pair, two branches".into(),
                ev(
                    pair2,
                    hx(D),
                    &["keep keep keep", "keep shift:-6 keep", "keep keep open"],
                ),
            ),
            (
                "equal pair, one path".into(),
                ev(pair1, hx(D), &["keep keep", "keep shift:-6", "keep open"]),
            ),
            (
                "two afters".into(),
                ev(TWO_AFTERS, hx(D), &["keep keep open", "keep keep off"]),
            ),
            (
                "transposed wait".into(),
                ev(TRANSPOSED_WAIT, hx(D), &["to-wait:1 keep", "keep keep"]),
            ),
            (
                "long sleep".into(),
                ev(
                    LONG_SLEEP,
                    hx(D),
                    &[
                        "keep open keep",
                        "keep to-deadline:1 keep",
                        "keep keep shift:+2",
                    ],
                ),
            ),
            (
                "thresh".into(),
                ev(thresh, hx(D), &["keep keep", "keep shift:+1"]),
            ),
            ("multi".into(), ev(multi, hx(D), &["keep shift:+1"])),
            ("key path".into(), ev(keypath, hx(D), &["shift:+1 keep"])),
            ("wide thresh".into(), ev(&wide, EpochAxis::none(), &[])),
            (
                "no axis".into(),
                ev("wsh(multi(2,@0,@1,@2))", EpochAxis::none(), &[]),
            ),
        ]
    }

    /// The `after()` nodes of slot s's tree.
    fn afters_of(n: &ENode, out: &mut Vec<(AbsKind, AfterVal)>) {
        if let EBody::Lock(Lock::After { kind, val }) = n.body {
            out.push((kind, val));
        }
        for c in n.children() {
            afters_of(c, out);
        }
    }

    /// The epochs the oracle row visits for slot s, in a scrambled order
    /// whose first is a late epoch (R0 M-6).
    fn epochs_for(ev: &Evaluator, s: usize) -> Vec<u64> {
        let mut set = BTreeSet::new();
        let Some(last) = ev.last_existing_epoch() else {
            return vec![0, 1];
        };
        if !ev.axis().has_axis() {
            // e = 0, and e = 1 for NoEpochAxis.
            return vec![1, 0];
        }
        let es = ev.last_valid_epoch(s);
        let mut points = vec![0, last, last + 1];
        if let Some(e0) = ev.last_valid_epoch(0) {
            points.push(e0);
        }
        if let Some(es) = es {
            points.extend([es, es + 1, es + 2]);
        }
        // Each clamp flip: the first epoch whose value reaches the minimum.
        if let Ok(tree) = ev.shape_tree(s) {
            let mut afters = Vec::new();
            afters_of(tree, &mut afters);
            for (kind, val) in afters {
                let reached = |e: u64| ev.after_unclamped(kind, val, e) >= kind.minimum();
                if reached(0) || !reached(last) {
                    continue;
                }
                let (mut lo, mut hi) = (0, last);
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if reached(mid) { hi = mid } else { lo = mid }
                }
                points.push(hi);
            }
        }
        if last <= 300 {
            set.extend(0..=last + 1);
        } else {
            let top = es.unwrap_or(last);
            set.extend((0..=top).step_by(37));
        }
        for p in points {
            for d in 0..=3u64 {
                set.insert(p + d);
                set.insert(p.saturating_sub(d));
            }
        }
        set.retain(|&e| e <= last + 3);
        let mut v: Vec<u64> = set.into_iter().collect();
        v.sort_by_key(|&e| e.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // The first call at a late epoch: E_s (or the last epoch) first.
        let first = es.unwrap_or(last);
        v.retain(|&e| e != first);
        v.insert(0, first);
        v
    }

    #[test]
    fn gs_skeleton_paths_equal_direct_enumeration() {
        // Preconditions the fixtures must keep (R0 I-2): a clamp flip per
        // kind, and a path holding two equal-valued locks on two nodes.
        let mut flip = [false; 2];
        let mut equal_pair = false;
        let mut refused = false;
        let mut forms_differ = false;
        // The clamp flips the plan derives by hand (R0 r2 I-2): owner/heir
        // `keep shift:-6` at Δ 262,144 is 1,260,000 + (e − 6)·262,144, below
        // 1 exactly for e ≤ 1; the time fixture's `keep shift:-1100` on
        // `tx(1_200_000)` is 1,800,000,000 + (e − 1,100)·1,200,000, below
        // 500,000,000 exactly for e ≤ 16.
        let fx = fixtures();
        let clamped_at = |name: &str, s: usize, e: u64| {
            let ev = &fx.iter().find(|(n, _)| n == name).unwrap().1;
            let p = ev.member_paths_direct(e, s, true).unwrap();
            let l = p
                .iter()
                .flat_map(|p| &p.locks)
                .find(|l| l.kind.is_absolute());
            l.unwrap().clamped
        };
        assert!(clamped_at("owner/heir", 1, 1) && !clamped_at("owner/heir", 1, 2));
        assert!(clamped_at("time", 2, 16) && !clamped_at("time", 2, 17));
        // The wide thresh: its per-subset form exceeds MAX_PATHS, its
        // collapsed form does not (the cached `Err`).
        let wide = &fx.iter().find(|(n, _)| n == "wide thresh").unwrap().1;
        assert!(wide.member_paths_direct(0, 0, true).is_ok());
        assert_eq!(
            wide.member_paths_direct(0, 0, false),
            Err(Error::TooManyPaths(MAX_PATHS))
        );
        // The refusal is memoised: two calls enumerate once and leave the
        // cell `Refused` (the evaluator's counters are its own, so this holds
        // under parallel tests).
        assert_eq!(wide.path_enumerations(), 0);
        for _ in 0..2 {
            assert_eq!(
                wide.member_paths_as(0, 0, false),
                Err(Error::TooManyPaths(MAX_PATHS))
            );
        }
        assert_eq!(wide.path_enumerations(), 1, "an Err is memoised");
        assert_eq!(wide.skeleton_state(0, false), SkelState::Refused);
        for (name, ev) in fx {
            for s in 0..ev.slot_count() {
                if let (Ok(a), Ok(b)) = (
                    ev.member_paths_direct(0, s, true),
                    ev.member_paths_direct(0, s, false),
                ) {
                    forms_differ |= a != b && a.iter().any(|p| !p.locks.is_empty());
                }
                let epochs = epochs_for(&ev, s);
                for collapse in [true, false] {
                    let mut seen_clamped = [false; 2];
                    let mut seen_free = [false; 2];
                    for &e in &epochs {
                        let got = ev.member_paths_as(e, s, collapse);
                        let want = ev.member_paths_direct(e, s, collapse);
                        assert_eq!(
                            got, want,
                            "{name}: slot {s}, epoch {e}, collapse {collapse}"
                        );
                        if let Err(Error::TooManyPaths(_)) = &want {
                            refused = true;
                        }
                        for p in want.iter().flatten() {
                            for l in &p.locks {
                                let k = match l.kind {
                                    LockKind::Height => 0,
                                    LockKind::Time => 1,
                                    _ => continue,
                                };
                                if l.clamped {
                                    assert_ne!(l.value, l.unclamped, "{name}");
                                    seen_clamped[k] = true;
                                } else {
                                    seen_free[k] = true;
                                }
                            }
                            for (i, a) in p.locks.iter().enumerate() {
                                for b in &p.locks[i + 1..] {
                                    if a.kind.is_absolute()
                                        && (a.kind, a.value) == (b.kind, b.value)
                                        && a.node != b.node
                                    {
                                        equal_pair = true;
                                    }
                                }
                            }
                        }
                    }
                    for k in 0..2 {
                        flip[k] |= seen_clamped[k] && seen_free[k];
                    }
                    assert_ne!(
                        ev.skeleton_state(s, collapse),
                        SkelState::Fallback,
                        "{name}: slot {s}, collapse {collapse}"
                    );
                }
            }
        }
        assert_eq!(flip, [true, true], "a clamp flip per kind (height, time)");
        assert!(equal_pair, "a path with two equal-valued locks");
        assert!(refused, "an enumeration that is refused (TooManyPaths)");
        assert!(forms_differ, "a thresh with locks whose two forms differ");
    }

    #[test]
    fn gs_after_fields_matches_inline_formula() {
        // Today's inline expressions, `(u.max(minimum), u < minimum)`, with
        // the expected values written out: the height minimum is 1, the time
        // minimum 500,000,000 (LOCKTIME_THRESHOLD).
        let cases: [(AbsKind, i64, i64, bool); 15] = [
            (AbsKind::Height, i64::MIN / 4, 1, true),
            (AbsKind::Height, -1, 1, true),
            (AbsKind::Height, 0, 1, true),
            (AbsKind::Height, 1, 1, false),
            (AbsKind::Height, 2, 2, false),
            (AbsKind::Height, 499_999_999, 499_999_999, false),
            (AbsKind::Height, 500_000_000, 500_000_000, false),
            (AbsKind::Height, 2_147_483_647, 2_147_483_647, false),
            (AbsKind::Time, i64::MIN / 4, 500_000_000, true),
            (AbsKind::Time, -1, 500_000_000, true),
            (AbsKind::Time, 0, 500_000_000, true),
            (AbsKind::Time, 499_999_999, 500_000_000, true),
            (AbsKind::Time, 500_000_000, 500_000_000, false),
            (AbsKind::Time, 500_000_001, 500_000_001, false),
            (AbsKind::Time, 2_147_483_647, 2_147_483_647, false),
        ];
        assert_eq!(AbsKind::Height.minimum(), 1);
        assert_eq!(AbsKind::Time.minimum(), 500_000_000);
        for (kind, u, value, clamped) in cases {
            assert_eq!(after_fields(kind, u), (value, clamped), "{kind:?} {u}");
        }
    }

    #[test]
    fn gs_skeleton_fallback_on_duplicate_ids() {
        // Two after()s on one path, of different values; node 9 given node
        // 8's id (R0 r2 M-1: `Partial::merge` then keeps the later lock).
        let text = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1260000),after(1300000)))))";
        let unique = Evaluator::from_walk(walk_of(text), hx(D), rows(&["keep keep"])).unwrap();
        let mut w = walk_of(text);
        let mut ids = Vec::new();
        w.root.lock_ids(&mut ids);
        assert_eq!(ids, vec![8, 9]);
        let at = w.root.path_to(9).unwrap();
        w.root.at_mut(&at).id = 8;
        let dup = Evaluator::from_walk(w, hx(D), rows(&["keep keep"])).unwrap();
        let heir = dup.member_paths(0, 0).unwrap();
        let locks: Vec<(u32, i64)> = heir
            .iter()
            .flat_map(|p| p.locks.iter().map(|l| (l.node, l.value)))
            .collect();
        assert_eq!(locks, vec![(8, 1_300_000)], "the later lock is kept");
        // After one member_paths call per slot and form (R0 r2 N-3).
        for s in 0..2 {
            for collapse in [true, false] {
                dup.member_paths_as(0, s, collapse).unwrap();
                unique.member_paths_as(0, s, collapse).unwrap();
                assert_eq!(dup.skeleton_state(s, collapse), SkelState::Fallback);
                assert_eq!(unique.skeleton_state(s, collapse), SkelState::Skeleton);
            }
        }
        let last = dup.last_existing_epoch().unwrap();
        for s in 0..2 {
            for e in 0..=last + 1 {
                for collapse in [true, false] {
                    assert_eq!(
                        dup.member_paths_as(e, s, collapse),
                        dup.member_paths_direct(e, s, collapse),
                        "slot {s}, epoch {e}"
                    );
                }
            }
        }
    }
}
