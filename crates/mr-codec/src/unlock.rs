//! The unlock-order facts of a member's spending paths (spec §16: the
//! per-coin order warning, the secondary heir's 455 days and the reminder
//! boundary). Pure functions over each path's `after()` and `older()`
//! values; the texts are printed by `kits::refuges` and `current`.

use crate::paths::{LockKind, Path};

/// The most blocks an `older()` waits at mr's cap (item 3, the 455 days).
pub const BLOCK_CAP: i64 = 65_535;

/// The most seconds an `older()` waits at mr's cap (65,535 · 600).
pub const TIME_CAP: i64 = 39_321_000;

/// One spending path's locks as items 2 to 5 read them (A_P and O_P).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    /// A_P: the latest height `after()`, absent when it has none.
    pub a: Option<i64>,
    /// The latest time `after()`, absent when it has none.
    pub t: Option<i64>,
    /// O_P: the largest block `older()`, 0 when it has none.
    pub o: i64,
    /// Whether the path has a time `older()`.
    pub time_older: bool,
}

/// The facts of one path.
pub fn facts(p: &Path) -> Facts {
    let mut f = Facts::default();
    for l in &p.locks {
        match l.kind {
            LockKind::Height => f.a = Some(f.a.map_or(l.value, |a| a.max(l.value))),
            LockKind::Time => f.t = Some(f.t.map_or(l.value, |t| t.max(l.value))),
            LockKind::Blocks => f.o = f.o.max(l.value),
            LockKind::Seconds => f.time_older = true,
        }
    }
    f
}

/// One line of item 2: path `j` opens before path `i` for a coin deposited
/// at height `h` or later; `b` blocks of `older()` on `j` keep the order.
/// The paths are 0-based here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderWarn {
    /// The path that opens first.
    pub j: usize,
    /// The path it opens before.
    pub i: usize,
    /// max(A_j − O_i + 1, tip).
    pub h: i64,
    /// O_i.
    pub b: i64,
}

/// Item 2 (S5, S9): for each j with a qualifying i, one warning naming the
/// qualifying i with the largest O_i (on a tie, the smallest i), j
/// ascending. `tip` is the run's height.
pub fn order_warnings(f: &[Facts], tip: i64) -> Vec<OrderWarn> {
    let mut out = Vec::new();
    for (j, fj) in f.iter().enumerate() {
        let Some(aj) = fj.a else { continue };
        let mut best: Option<usize> = None;
        for (i, fi) in f.iter().enumerate() {
            if i == j || fj.o >= fi.o || fi.a.is_some_and(|ai| ai >= aj) {
                continue;
            }
            if best.is_none_or(|b| fi.o > f[b].o) {
                best = Some(i);
            }
        }
        if let Some(i) = best {
            out.push(OrderWarn {
                j,
                i,
                h: (aj - f[i].o + 1).max(tip),
                b: f[i].o,
            });
        }
    }
    out
}

/// A height path and a time path whose order by the estimate changes in a
/// later epoch (spec §16 item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swap {
    /// The path with the height, 0-based.
    pub height: usize,
    /// The path with the date, 0-based.
    pub time: usize,
    /// Whether the height path opens first at the first epoch.
    pub height_first: bool,
    /// How many epochs later the order is the other one.
    pub after: u64,
}

/// For each path with only a height `after()`, the first path with only a
/// time `after()` that changes places with it within `more` epochs. Heights
/// are dated at 600 seconds a block, so the distance moves by the same step
/// each epoch. `steps` is (Δ blocks, Δ seconds); `same` tells paths with the
/// same keys, which are left out.
pub fn order_swaps(
    f: &[Facts],
    steps: (i64, i64),
    tip: (i64, i64),
    more: u64,
    same: impl Fn(usize, usize) -> bool,
) -> Vec<Swap> {
    let step = i128::from(steps.0) * 600 - i128::from(steps.1);
    let only = |x: &Facts| x.o == 0 && !x.time_older;
    let mut out = Vec::new();
    for (i, fi) in f.iter().enumerate() {
        let (Some(a), None, true) = (fi.a, fi.t, only(fi)) else {
            continue;
        };
        for (j, fj) in f.iter().enumerate() {
            let (None, Some(t), true) = (fj.a, fj.t, only(fj)) else {
                continue;
            };
            if same(i, j) {
                continue;
            }
            // Below 0: the height path opens first.
            let d = i128::from(tip.1) + (i128::from(a) - i128::from(tip.0)) * 600 - i128::from(t);
            if d == 0 || step == 0 || d.signum() == step.signum() {
                continue;
            }
            let after = d.unsigned_abs() / step.unsigned_abs() + 1;
            if after <= u128::from(more) {
                out.push(Swap {
                    height: i,
                    time: j,
                    height_first: d < 0,
                    after: after as u64,
                });
                break;
            }
        }
    }
    out
}

/// Item 2's time-lock note: the refuge has an `after()` (either unit) and a
/// time lock (a time `after()` or a time `older()`).
pub fn time_lock_note(f: &[Facts]) -> bool {
    f.iter().any(|x| x.a.is_some() || x.t.is_some())
        && f.iter().any(|x| x.t.is_some() || x.time_older)
}

/// Item 3's `n` for path `j`, when it warns: an `after()` that opens under
/// the cap past the tip on a path whose `older()` is under the cap.
/// `Some((n, true))` is a height (blocks), `Some((n, false))` a time (seconds).
pub fn heir_after(f: &Facts, tip_height: i64, tip_time: i64) -> Option<(i64, bool)> {
    if f.o >= BLOCK_CAP {
        return None;
    }
    if let Some(a) = f.a {
        let n = a - tip_height;
        return (n > 0 && n < BLOCK_CAP).then_some((n, true));
    }
    if let Some(t) = f.t {
        let n = t - tip_time;
        return (n > 0 && n < TIME_CAP).then_some((n, false));
    }
    None
}

/// The epoch-move boundary of a member and its pair (item 4), paths 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    /// B = A_j − O_i.
    pub value: i64,
    /// The path i.
    pub i: usize,
    /// The path j.
    pub j: usize,
}

/// Item 4 (S12): the least A_j − O_i over the pairs where `j_ok(j)` and j
/// has a height `after()`, i ≠ j has O_i > 0, and A_i is absent or below
/// A_j; a tie names the smallest j, then the smallest i.
pub fn boundary(f: &[Facts], j_ok: impl Fn(usize) -> bool) -> Option<Pair> {
    let mut best: Option<Pair> = None;
    for (j, fj) in f.iter().enumerate() {
        let Some(aj) = fj.a else { continue };
        if !j_ok(j) {
            continue;
        }
        for (i, fi) in f.iter().enumerate() {
            if i == j || fi.o <= 0 || fi.a.is_some_and(|ai| ai >= aj) {
                continue;
            }
            let value = aj - fi.o;
            if best.is_none_or(|b| value < b.value) {
                best = Some(Pair { value, i, j });
            }
        }
    }
    best
}

#[cfg(test)]
mod w14s2s2_bound_tests {
    use super::*;

    fn fa(a: i64, o: i64) -> Facts {
        Facts {
            a: Some(a),
            o,
            ..Facts::default()
        }
    }

    #[test]
    fn w14s2s2_bound_heir_after_edges() {
        // item 3: n must be under 65,535 blocks / 39,321,000 seconds and above 0.
        let h = |n: i64| heir_after(&fa(1_000 + n, 0), 1_000, 0);
        assert_eq!(h(65_534), Some((65_534, true)));
        assert_eq!(h(65_535), None);
        assert_eq!(h(1), Some((1, true)));
        assert_eq!(h(0), None);
        let t = |n: i64| {
            heir_after(
                &Facts {
                    t: Some(5_000 + n),
                    ..Facts::default()
                },
                0,
                5_000,
            )
        };
        assert_eq!(t(39_320_999), Some((39_320_999, false)));
        assert_eq!(t(39_321_000), None);
        assert_eq!(t(0), None);
    }

    #[test]
    fn w14s2s2_bound_equal_after_dates() {
        // items 2 and 4: a path whose after() equals j's is not an i (A_i < A_j).
        let f = [fa(500, 10), fa(500, 0)];
        assert!(order_warnings(&f, 0).is_empty());
        assert_eq!(boundary(&f, |_| true), None);
    }

    #[test]
    fn e190_order_swaps_counts_the_epochs() {
        // Errata E190: the height 100 is 60,000 s after the tip (0, 0), the
        // date 60,300 s; each step brings them 100 s nearer. After 3 steps
        // they are equal, which is no change of order; after 4 they changed.
        let height = |a| Facts {
            a: Some(a),
            ..Facts::default()
        };
        let time = |t| Facts {
            t: Some(t),
            ..Facts::default()
        };
        let f = [Facts::default(), height(100), time(60_300)];
        let swaps = |f: &[Facts], steps, more| order_swaps(f, steps, (0, 0), more, |_, _| false);
        let want = Swap {
            height: 1,
            time: 2,
            height_first: true,
            after: 4,
        };
        assert_eq!(swaps(&f, (1, 500), 4), [want]);
        assert_eq!(swaps(&f, (1, 500), 3), []);
        // The other way round, the date first.
        let back = Swap {
            height_first: false,
            ..want
        };
        let g = [Facts::default(), height(100), time(59_700)];
        assert_eq!(swaps(&g, (1, 700), 9), [back]);
        // Steps that move them apart, equal steps, a tie at the first epoch.
        assert_eq!(swaps(&f, (1, 700), 9), []);
        assert_eq!(swaps(&f, (1, 600), 9), []);
        assert_eq!(swaps(&[height(100), time(60_000)], (1, 500), 9), []);
        // The first date path that changes places, one line a height path.
        let h = [height(100), time(70_000), time(60_300), time(60_200)];
        let first = Swap {
            height: 0,
            time: 2,
            ..want
        };
        assert_eq!(swaps(&h, (1, 500), 9), [first]);
        // The same keys on both, and a path with a wait beside its lock.
        assert_eq!(order_swaps(&f, (1, 500), (0, 0), 9, |_, _| true), []);
        let waits = Facts {
            o: 10,
            ..height(100)
        };
        assert_eq!(swaps(&[waits, time(60_300)], (1, 500), 9), []);
    }
}
