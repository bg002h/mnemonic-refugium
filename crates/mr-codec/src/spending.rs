//! Neutral spending facts shared by declared plans and admitted reporting.

use std::collections::{BTreeMap, BTreeSet};

use crate::api::typed as tv;
use crate::eval::{Evaluator, Tip};
use crate::paths::{CountingFailure, LockKind, Path, Quorum};

pub(crate) const ACTUAL_COLLABORATOR_BUDGET: Option<u32> = None;

pub(crate) struct Collaboration {
    pub others: Option<Vec<usize>>,
    pub steps: u32,
}

#[derive(Debug)]
pub(crate) enum CollaborationFailure {
    Limit(u32),
    Counting(CountingFailure),
}

/// Cardinality/lexicographic collaborator search; None preserves actual reporting.
pub(crate) fn collaborators(
    sets: &[BTreeSet<u8>],
    person: usize,
    budget: Option<u32>,
    satisfied: impl Fn(&BTreeSet<u8>) -> Result<bool, CountingFailure>,
) -> Result<Collaboration, CollaborationFailure> {
    let union = sets.iter().flatten().copied().collect();
    if !satisfied(&union).map_err(CollaborationFailure::Counting)? {
        return Ok(Collaboration {
            others: None,
            steps: 0,
        });
    }
    let others: Vec<usize> = (0..sets.len()).filter(|&i| i != person).collect();
    let mut steps = 0u32;
    for size in 1..=others.len() {
        let mut indices: Vec<usize> = (0..size).collect();
        loop {
            if budget.is_some_and(|budget| steps >= budget) {
                return Err(CollaborationFailure::Limit(steps));
            }
            // Exact for every bounded draft run. The unbounded actual adapter
            // never uses this counter to terminate or classify its result.
            steps = steps.saturating_add(1);
            let mut held = sets[person].clone();
            for &i in &indices {
                held.extend(&sets[others[i]]);
            }
            if satisfied(&held).map_err(CollaborationFailure::Counting)? {
                return Ok(Collaboration {
                    others: Some(indices.iter().map(|&i| others[i]).collect()),
                    steps,
                });
            }
            if !next_combination(&mut indices, others.len()) {
                break;
            }
        }
    }
    Ok(Collaboration {
        others: None,
        steps,
    })
}

/// Direct access uses a hot parent/child declaration only for the hot seat.
pub(crate) fn held_seats(
    seats: impl IntoIterator<Item = u8>,
    hot: Option<u8>,
    hot_held: bool,
    ordinary: impl Fn(u8) -> bool,
) -> BTreeSet<u8> {
    seats
        .into_iter()
        .filter(|&i| {
            if hot == Some(i) {
                hot_held
            } else {
                ordinary(i)
            }
        })
        .collect()
}

/// Root regrowth adds cold seats only; it does not recursively grant hot access.
pub(crate) fn closed_seats(
    direct: &BTreeSet<u8>,
    root_made_cold: &BTreeSet<u8>,
    creator: bool,
) -> BTreeSet<u8> {
    let mut closed = direct.clone();
    if creator {
        closed.extend(root_made_cold);
    }
    closed
}

pub(crate) enum Creator {
    Holds,
    Regrow(usize),
    Never,
}

/// Creator regrowth requires a whole path, not merely its minimum quorum.
pub(crate) fn creator<'a>(
    seats: &BTreeSet<u8>,
    direct: &BTreeSet<u8>,
    closed: &BTreeSet<u8>,
    paths: impl IntoIterator<Item = &'a BTreeSet<u8>>,
) -> Creator {
    if !seats.is_disjoint(direct) {
        return Creator::Holds;
    }
    paths
        .into_iter()
        .position(|p| !p.is_empty() && p.is_subset(closed))
        .map_or(Creator::Never, Creator::Regrow)
}

/// Delete redundant seats in ascending order, preserving inclusion minimality.
pub(crate) fn minimal_witness<E>(
    keys: &BTreeSet<u8>,
    held: &BTreeSet<u8>,
    satisfies: impl Fn(&BTreeSet<u8>) -> Result<bool, E>,
) -> Result<BTreeSet<u8>, E> {
    let mut witness: BTreeSet<u8> = keys.intersection(held).copied().collect();
    for i in witness.clone() {
        let mut fewer = witness.clone();
        fewer.remove(&i);
        if satisfies(&fewer)? {
            witness = fewer;
        }
    }
    Ok(witness)
}

/// A path's signing rule in stored seats; only Tree needs the local evaluator.
pub(crate) enum Signs<'a> {
    Sets(Vec<BTreeSet<u8>>),
    Groups(BTreeSet<u8>, Vec<(usize, BTreeSet<u8>)>),
    Tree {
        ev: &'a Evaluator,
        map: Option<&'a [u8]>,
        path: Path,
    },
}

impl<'a> Signs<'a> {
    /// Actual reporting retains its legacy missing-map fallback. The draft
    /// adapter must prove a total injective map before reaching this helper.
    pub(crate) fn from_local(
        ev: &'a Evaluator,
        map: Option<&'a [u8]>,
        quorum: &Quorum,
        path: &Path,
    ) -> Self {
        let card = |set: &BTreeSet<u8>| {
            set.iter()
                .map(|&j| map.map_or(j, |m| m.get(usize::from(j)).copied().unwrap_or(j)))
                .collect()
        };
        match quorum {
            Quorum::Sets(sets) => Self::Sets(sets.iter().map(card).collect()),
            Quorum::Groups { mand, groups } => Self::Groups(
                card(mand),
                groups.iter().map(|(k, g)| (*k, card(g))).collect(),
            ),
            Quorum::Over => Self::Tree {
                ev,
                map,
                path: path.clone(),
            },
        }
    }

    pub(crate) fn satisfied_precise(&self, held: &BTreeSet<u8>) -> Result<bool, CountingFailure> {
        match self {
            Self::Sets(sets) => Ok(sets.iter().any(|s| s.is_subset(held))),
            Self::Groups(mand, groups) => Ok(mand.is_subset(held)
                && groups
                    .iter()
                    .all(|(k, g)| g.intersection(held).count() >= *k)),
            Self::Tree { ev, map, path } => {
                let local = match map {
                    None => held.clone(),
                    Some(m) => m
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| held.contains(c))
                        .map(|(j, _)| j as u8)
                        .collect(),
                };
                ev.min_signers_precise(0, path, &local).map(|n| n.is_some())
            }
        }
    }

    pub(crate) fn fewest_precise(&self) -> Result<Option<usize>, CountingFailure> {
        match self {
            Self::Sets(sets) => Ok(sets.iter().map(BTreeSet::len).min()),
            Self::Groups(mand, groups) => Ok(Some(
                mand.len() + groups.iter().map(|(k, _)| *k).sum::<usize>(),
            )),
            Self::Tree { ev, path, .. } => ev.min_signers_precise(0, path, &path.keys),
        }
    }

    /// Compatibility adapter for the existing admitted reporting route.
    pub(crate) fn satisfied_legacy(&self, held: &BTreeSet<u8>) -> bool {
        self.satisfied_precise(held).unwrap_or(false)
    }

    /// Preserve the existing actual fallback; the checked draft never uses it.
    pub(crate) fn fewest_legacy(&self, keys: &BTreeSet<u8>) -> usize {
        self.fewest_precise().ok().flatten().unwrap_or(match self {
            Self::Tree { path, .. } => path.keys.len(),
            _ => keys.len(),
        })
    }
}

/// A retained witness projected through seat identity, before display formatting.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Witness<G, R> {
    pub held_groups: Vec<G>,
    pub held_letters: Vec<char>,
    pub from_roots: Vec<(R, Vec<char>)>,
}

/// Project retained seats, never a hot parent's identity in place of its child.
pub(crate) fn project_witness<G: Copy + Ord, R: Copy + Ord>(
    retained: &BTreeSet<u8>,
    seat: impl Fn(u8) -> Option<(G, Option<char>, Option<R>)>,
) -> Option<Witness<G, R>> {
    let mut groups = Vec::new();
    let mut letters = BTreeSet::new();
    let mut roots = BTreeMap::<R, BTreeSet<char>>::new();
    for &i in retained {
        let (group, letter, root) = seat(i)?;
        match root {
            Some(root) => {
                roots.entry(root).or_default().insert(letter?);
            }
            None => {
                if !groups.contains(&group) {
                    groups.push(group);
                }
                letters.extend(letter);
            }
        }
    }
    Some(Witness {
        held_groups: groups,
        held_letters: letters.into_iter().collect(),
        from_roots: roots
            .into_iter()
            .map(|(root, ls)| (root, ls.into_iter().collect()))
            .collect(),
    })
}

/// Typed opening projection; raw reached locks remain the draft adapter’s responsibility.
pub(crate) fn opening_parts(tip: Tip, locks: &[crate::paths::PathLock]) -> Vec<tv::Opens> {
    let most = |k: LockKind| locks.iter().filter(|l| l.kind == k).map(|l| l.value).max();
    let mut parts = Vec::new();
    if let Some(h) = most(LockKind::Height).filter(|h| *h > tip.height) {
        let (early, late) = crate::tip::height_band(h, tip);
        parts.push(tv::Opens::Band {
            block: h as u32,
            early,
            late,
        });
    }
    if let Some(s) = most(LockKind::Time).filter(|s| *s >= tip.time) {
        parts.push(tv::Opens::TimeLock(crate::tip::format_date(s)));
    }
    // The lock that sets the wait: the largest, a block `older()` winning a
    // tie with a time lock (spec §17 item 2); a block wait prints its block
    // count and range (row 10), a time wait its days.
    let set = locks
        .iter()
        .filter_map(|l| match l.kind {
            LockKind::Blocks => Some((
                i128::from(l.value) * i128::from(crate::tip::DATE_SECONDS_PER_BLOCK),
                Some(i128::from(l.value)),
            )),
            LockKind::Seconds => Some((i128::from(l.value) * 512, None)),
            LockKind::Height | LockKind::Time => None,
        })
        .max_by_key(|&(w, b)| (w, b.is_some()));
    if let Some((w, blocks)) = set {
        parts.push(tv::Opens::AfterEachDeposit(match blocks {
            Some(b) => crate::hot::blocks_wait_text(b),
            None => crate::hot::days_text(w),
        }));
    }
    parts
}

/// Typed signer classification, before any holder names or formatting.
pub(crate) fn who_kind(keys: &BTreeSet<u8>, signs: &Signs<'_>) -> tv::Who {
    // The threshold readings: (required seats, k of the others).
    let threshold: Option<(BTreeSet<u8>, usize, BTreeSet<u8>)> = match signs {
        Signs::Sets(sets) if !sets.is_empty() => {
            if sets.len() == 1 && sets[0] == *keys {
                return if keys.len() == 1 {
                    tv::Who::Alone
                } else {
                    tv::Who::Together
                };
            }
            let union: BTreeSet<u8> = sets.iter().flatten().copied().collect();
            let mand: BTreeSet<u8> = sets[1..]
                .iter()
                .fold(sets[0].clone(), |a, b| a.intersection(b).copied().collect());
            let opt: BTreeSet<u8> = union.difference(&mand).copied().collect();
            let k = sets[0].len();
            let uniform = union == *keys
                && !opt.is_empty()
                && sets.iter().all(|x| x.len() == k)
                && binomial(opt.len(), k - mand.len()) == sets.len();
            uniform.then(|| (mand.clone(), k - mand.len(), opt))
        }
        Signs::Groups(mand, groups) => {
            if groups.is_empty() {
                return if keys.len() == 1 {
                    tv::Who::Alone
                } else {
                    tv::Who::Together
                };
            }
            match groups.as_slice() {
                [(k, g)] if mand.union(g).copied().collect::<BTreeSet<u8>>() == *keys => {
                    Some((mand.clone(), *k, g.clone()))
                }
                _ => None,
            }
        }
        _ => None,
    };
    match threshold {
        Some((req, m, _)) if !req.is_empty() => tv::Who::RequiredWith {
            required: req.into_iter().collect(),
            of: m,
        },
        Some(_) => tv::Who::AnyOf,
        None => tv::Who::AtLeast,
    }
}

/// C(n, k), saturating.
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

/// The next `idx.len()`-combination of `0..n` in lexicographic order, in
/// place; false after the last.
fn next_combination(idx: &mut [usize], n: usize) -> bool {
    let k = idx.len();
    let mut i = k;
    while i > 0 {
        i -= 1;
        if idx[i] != n - k + i {
            idx[i] += 1;
            for j in i + 1..k {
                idx[j] = idx[j - 1] + 1;
            }
            return true;
        }
    }
    false
}
