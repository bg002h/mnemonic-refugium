//! Parallel epoch sweeps (phase PE, `design/PLAN_mr_parallel_epochs.md`).
//!
//! `create` and `upgrade` run four guardrails at every epoch of a row's
//! range (spec §6). Each epoch's test is a pure function of the evaluator,
//! the epoch, the slot and the tip and lead, so the epochs of a sweep can be
//! computed on several threads. `for_each_ordered` (crate-private) does
//! that and hands the results back **in input order**, so every fold sees
//! exactly what the serial loop saw: the same first error, the same early
//! exit, the same lines. Output is byte-identical for every thread count;
//! no non-test code here reads a clock or a thread id, and workers never
//! touch the output.
//!
//! The number of workers is [`threads`]: std's estimate of the available
//! parallelism, capped at [`MAX_THREADS`]. Work is split by
//! [`MIN_PER_THREAD`] (see [`layout`]); a worker runs on a [`STACK_BYTES`]
//! stack with the thread count set to 1, so a sweep nested inside another
//! is serial.

use std::any::Any;
use std::cell::Cell;
use std::ops::{ControlFlow, Range};
use std::panic::{self, AssertUnwindSafe};
use std::thread;

/// The stack of every thread that runs the library's recursive walks
/// (miniscript typing, path enumeration, seating): `mr`'s verb thread and
/// every sweep worker. The main thread's stack is the platform's (1 MiB on
/// Windows, 8 MiB on Linux); this gives the same room on every platform. On
/// 64-bit Linux the stack is backed lazily; on Windows Rust reserves it
/// (`STACK_SIZE_PARAM_IS_A_RESERVATION`) rather than committing it.
pub const STACK_BYTES: usize = 64 << 20;

/// The most workers a sweep uses.
pub const MAX_THREADS: usize = 64;

/// The items per worker a sweep aims at: a sweep of fewer than twice this
/// many items runs serially on the calling thread, the first batch is
/// `k · MIN_PER_THREAD` items at `k` threads, and a batch of `len` items is
/// split into at most `⌈len / MIN_PER_THREAD⌉` chunks.
pub const MIN_PER_THREAD: usize = 16;

/// The largest batch, per thread: batches double from
/// `k · MIN_PER_THREAD` up to `k · MAX_PER_THREAD` items, which bounds the
/// results held at once and the work done past an early stop.
const MAX_PER_THREAD: usize = 256;

thread_local! {
    /// The calling thread's override of [`threads`] ([`with_threads`]).
    static OVERRIDE: Cell<Option<usize>> = const { Cell::new(None) };
    /// How many workers the calling thread has spawned ([`spawned`]).
    static SPAWNED: Cell<u64> = const { Cell::new(0) };
}

/// The number of threads a sweep uses: the calling thread's override when
/// one is set ([`with_threads`]), else std's `available_parallelism()`
/// capped at [`MAX_THREADS`], else 1 when std cannot say. Never 0.
///
/// `available_parallelism()` is an **estimate**, not a promise: on Linux it
/// honours the affinity mask and the cgroup quota when they can be queried;
/// it can overcount under sandboxing, Windows job objects or an
/// overcommitted VM. It is not cached, so each sweep reads it once.
pub fn threads() -> usize {
    if let Some(n) = OVERRIDE.with(Cell::get) {
        return n;
    }
    thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS))
}

/// Runs `f` with [`threads`] overridden to `n` (read as at least 1 and at
/// most [`MAX_THREADS`]) on the calling thread; the previous value is
/// restored afterwards, also when `f` panics. A test hook (and what every
/// worker runs under, with 1): no flag or environment variable sets it.
#[doc(hidden)]
pub fn with_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    /// Restores the previous override when dropped, also on unwind.
    struct Restore(Option<usize>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(OVERRIDE.with(|c| c.replace(Some(n.clamp(1, MAX_THREADS)))));
    f()
}

/// How many workers the calling thread has spawned, in all its sweeps
/// (counted per thread, so exact when tests share a process). A test hook;
/// nothing in the output reads it.
#[doc(hidden)]
pub fn spawned() -> u64 {
    SPAWNED.with(Cell::get)
}

/// How `for_each_ordered` splits `len` items at `k` threads: its batches
/// in order, each a list of contiguous chunks of item indices, each chunk
/// run by one worker when its batch has two or more (a batch of one chunk
/// runs on the calling thread). A test hook for the chunk boundaries.
///
/// With `k ≤ 1` or fewer than `2 · MIN_PER_THREAD` items, one batch of one
/// chunk (the serial loop). Otherwise the first batch is
/// `k · MIN_PER_THREAD` items, each next one twice the last, up to
/// `k · 256`; a batch of `n` items is split into
/// `w = min(k, ⌈n / MIN_PER_THREAD⌉)` contiguous chunks of `⌊n / w⌋` or
/// `⌈n / w⌉` items.
#[doc(hidden)]
pub fn layout(len: usize, k: usize) -> Vec<Vec<Range<usize>>> {
    if len == 0 {
        return Vec::new();
    }
    if k <= 1 || len < 2 * MIN_PER_THREAD {
        return vec![std::iter::once(0..len).collect()];
    }
    let cap = k.saturating_mul(MAX_PER_THREAD);
    let mut size = k.saturating_mul(MIN_PER_THREAD);
    let mut out = Vec::new();
    let mut start = 0;
    while start < len {
        let n = size.min(len - start);
        let w = k.min(n.div_ceil(MIN_PER_THREAD));
        if w < 2 {
            out.push(std::iter::once(start..start + n).collect());
        } else {
            out.push(
                (0..w)
                    .map(|i| start + n * i / w..start + n * (i + 1) / w)
                    .collect(),
            );
        }
        start += n;
        size = size.saturating_mul(2).min(cap);
    }
    out
}

/// A panic's payload, caught in a chunk and re-raised in order.
type Payload = Box<dyn Any + Send + 'static>;

/// One chunk's outcome: the results of its items up to the first panic,
/// and that panic's payload.
type ChunkOut<R> = (Vec<R>, Option<Payload>);

/// Computes `f` over `chunk` in order, each item under `catch_unwind`,
/// stopping at the first panic.
fn run_chunk<T, R>(chunk: &[T], f: &impl Fn(&T) -> R) -> ChunkOut<R> {
    let mut out = Vec::with_capacity(chunk.len());
    for item in chunk {
        match panic::catch_unwind(AssertUnwindSafe(|| f(item))) {
            Ok(r) => out.push(r),
            Err(p) => return (out, Some(p)),
        }
    }
    (out, None)
}

/// Whether the next spawn is to fail (the fault hook; never in a build).
fn spawn_fails() -> bool {
    #[cfg(test)]
    {
        FAIL_SPAWNS.with(|c| {
            let n = c.get();
            c.set(n.saturating_sub(1));
            n > 0
        })
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// Calls `visit` on `f(item)` for each item **in input order**, stopping
/// when `visit` breaks.
///
/// [`threads`] is read once. At one thread, or with fewer than
/// `2 · MIN_PER_THREAD` items, this is a plain serial loop on the calling
/// thread. Otherwise the items are taken in the batches of [`layout`]; each
/// chunk of a batch of two or more runs on its own worker (a
/// [`STACK_BYTES`] stack, under `with_threads(1, …)`), the caller joins
/// every worker in chunk order and then walks the chunks in order: their
/// results go to `visit` one by one, a break ends the sweep, and a chunk's
/// panic is re-raised after that chunk's earlier results. So an error or an
/// early exit at an earlier item wins over a panic at a later one, as in the
/// serial loop (only the panic hook's line, printed when the worker panics,
/// can differ). A spawn that fails runs its chunk on the calling thread,
/// also under `with_threads(1, …)`.
pub(crate) fn for_each_ordered<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
    mut visit: impl FnMut(R) -> ControlFlow<()>,
) {
    let k = threads();
    for batch in layout(items.len(), k) {
        if batch.len() < 2 {
            for r in &batch {
                for item in &items[r.clone()] {
                    if visit(f(item)).is_break() {
                        return;
                    }
                }
            }
            continue;
        }
        let f = &f;
        let outs: Vec<ChunkOut<R>> = thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|r| {
                    let chunk = &items[r.clone()];
                    if spawn_fails() {
                        return None;
                    }
                    let h = thread::Builder::new()
                        .stack_size(STACK_BYTES)
                        .spawn_scoped(scope, move || with_threads(1, || run_chunk(chunk, f)))
                        .ok()?;
                    SPAWNED.with(|c| c.set(c.get() + 1));
                    Some(h)
                })
                .collect();
            // A chunk whose spawn failed runs here, as a worker would.
            let mut fallback: Vec<Option<ChunkOut<R>>> = batch
                .iter()
                .zip(&handles)
                .map(|(r, h)| {
                    h.is_none()
                        .then(|| with_threads(1, || run_chunk(&items[r.clone()], f)))
                })
                .collect();
            // Join every handle, in chunk order.
            handles
                .into_iter()
                .zip(fallback.iter_mut())
                .map(|(h, fb)| match h {
                    Some(h) => h.join().unwrap_or_else(|p| (Vec::new(), Some(p))),
                    None => fb.take().unwrap_or_else(|| (Vec::new(), None)),
                })
                .collect()
        });
        for (results, payload) in outs {
            for r in results {
                if visit(r).is_break() {
                    return;
                }
            }
            if let Some(p) = payload {
                panic::resume_unwind(p);
            }
        }
    }
}

/// [`for_each_ordered`] over a fallible `f`: stops at the first `Err` in
/// input order and returns it, as a serial loop with `?` does.
pub(crate) fn try_for_each_ordered<T: Sync, V: Send, E: Send>(
    items: &[T],
    f: impl Fn(&T) -> Result<V, E> + Sync,
    mut visit: impl FnMut(V) -> ControlFlow<()>,
) -> Result<(), E> {
    let mut err = None;
    for_each_ordered(items, f, |r| match r {
        Ok(v) => visit(v),
        Err(e) => {
            err = Some(e);
            ControlFlow::Break(())
        }
    });
    err.map_or(Ok(()), Err)
}

#[cfg(test)]
thread_local! {
    /// Fails the calling thread's next n spawns (the fallback row).
    static FAIL_SPAWNS: Cell<usize> = const { Cell::new(0) };
}

/// Makes the calling thread's next `n` worker spawns fail.
#[cfg(test)]
fn fail_next_spawns(n: usize) {
    FAIL_SPAWNS.with(|c| c.set(n));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::panic::{self, AssertUnwindSafe};
    use std::sync::Mutex;
    use std::thread::{self, ThreadId};

    /// Serialises the tests that swap the process-wide panic hook.
    static HOOK: Mutex<()> = Mutex::new(());

    /// Runs `f` with a no-op panic hook (the panics here are the tests').
    /// The hook is process-wide: under `cargo test`'s shared process, a
    /// different test failing at the same moment would have its panic
    /// message silenced (its failure is still reported).
    fn quiet<R>(f: impl FnOnce() -> R) -> R {
        let _g = HOOK.lock().unwrap_or_else(|p| p.into_inner());
        let old = panic::take_hook();
        panic::set_hook(Box::new(|_| {}));
        let r = panic::catch_unwind(AssertUnwindSafe(f));
        panic::set_hook(old);
        match r {
            Ok(r) => r,
            Err(p) => panic::resume_unwind(p),
        }
    }

    fn collect<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
        let mut out = Vec::new();
        for_each_ordered(items, f, |r| {
            out.push(r);
            ControlFlow::Continue(())
        });
        out
    }

    /// Visits until `stop` says so; returns what was visited.
    fn visit_until(items: &[u64], stop: impl Fn(u64) -> bool) -> Vec<u64> {
        let mut seen = Vec::new();
        for_each_ordered(
            items,
            |x| *x,
            |x| {
                seen.push(x);
                if stop(x) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        );
        seen
    }

    #[test]
    fn pe_threads_is_available_parallelism_capped() {
        let want = thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
        assert_eq!(threads(), want);
        assert!(threads() >= 1);
        assert!(threads() <= MAX_THREADS);
        if let Ok(n) = thread::available_parallelism() {
            assert!(threads() <= n.get());
        }
        assert_eq!(with_threads(1, threads), 1);
    }

    #[test]
    fn pe_with_threads_overrides_and_restores() {
        let base = threads();
        assert_eq!(with_threads(3, threads), 3);
        assert_eq!(threads(), base);
        assert_eq!(with_threads(0, threads), 1, "0 reads as 1");
        assert_eq!(with_threads(1_000, threads), MAX_THREADS);
        with_threads(2, || {
            assert_eq!(threads(), 2);
            assert_eq!(with_threads(5, threads), 5);
            assert_eq!(threads(), 2);
        });
        assert_eq!(threads(), base);
        // Restored after a panic in `f`.
        let r = quiet(|| {
            panic::catch_unwind(|| {
                with_threads(7, || {
                    assert_eq!(threads(), 7);
                    panic!("pe unwind");
                })
            })
        });
        assert!(r.is_err());
        assert_eq!(threads(), base);
    }

    #[test]
    fn pe_for_each_ordered_keeps_order() {
        let items: Vec<u64> = (0..10_000).collect();
        let want: Vec<u64> = items.iter().map(|x| x * x + 1).collect();
        for n in [1, 2, 3, 7, 64] {
            with_threads(n, || {
                assert_eq!(collect(&items, |x| x * x + 1), want, "{n} threads");
                assert!(collect(&[] as &[u64], |x| *x).is_empty(), "{n}: empty");
                assert_eq!(collect(&[9u64], |x| x + 1), vec![10], "{n}: one item");
                // A visit that breaks on item 4,999 visits items 0 … 4,999
                // and no later item.
                let seen = visit_until(&items, |x| x == 4_999);
                assert_eq!(seen, (0..5_000).collect::<Vec<u64>>(), "{n} threads");
            });
        }
    }

    /// An item of the `open_somewhere`-like sweeps below.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Item {
        Closed,
        Open,
        Fails(usize),
    }

    /// `open_somewhere`'s fold over `items`: the first error or the first
    /// open item, whichever comes first.
    fn open_like(items: &[Item]) -> Result<bool, usize> {
        let mut open = false;
        try_for_each_ordered(
            items,
            |it| match it {
                Item::Closed => Ok(false),
                Item::Open => Ok(true),
                Item::Fails(i) => Err(*i),
            },
            |o| {
                if o {
                    open = true;
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        )?;
        Ok(open)
    }

    #[test]
    fn pe_error_before_later_open_wins() {
        let len = 2_000;
        for n in [2, 3, 8] {
            let batch = &layout(len, n)[0];
            assert!(batch.len() >= 2, "{n}: the first batch has two chunks");
            // An error a few items into the second chunk, an open item in
            // the last chunk of the batch (or, at 2 threads, later in the
            // same chunk) and in the next batch.
            let err_at = batch[1].start + 3;
            let open_in_batch = if batch.len() > 2 {
                batch[batch.len() - 1].start + 1
            } else {
                batch[1].end - 1
            };
            let open_next = layout(len, n)[1][0].start + 2;
            for later in [open_in_batch, open_next] {
                // An error before a later open item: the error wins.
                let mut items = vec![Item::Closed; len];
                items[err_at] = Item::Fails(err_at);
                items[later] = Item::Open;
                assert_eq!(with_threads(1, || open_like(&items)), Err(err_at), "serial");
                assert_eq!(
                    with_threads(n, || open_like(&items)),
                    Err(err_at),
                    "{n} threads, error at {err_at}, open at {later}"
                );
                // The converse: an open item before a later error.
                let mut items = vec![Item::Closed; len];
                items[err_at] = Item::Open;
                items[later] = Item::Fails(later);
                assert_eq!(with_threads(1, || open_like(&items)), Ok(true), "serial");
                assert_eq!(
                    with_threads(n, || open_like(&items)),
                    Ok(true),
                    "{n} threads, open at {err_at}, error at {later}"
                );
            }
        }
    }

    #[test]
    fn pe_spawn_failure_keeps_order() {
        let items: Vec<u64> = (0..3_000).collect();
        let want: Vec<u64> = items.iter().map(|x| x * 3).collect();
        let k = 4;
        let spawns: u64 = layout(items.len(), k)
            .iter()
            .filter(|b| b.len() >= 2)
            .map(|b| b.len() as u64)
            .sum();
        for fail in [0, 1, usize::MAX] {
            with_threads(k, || {
                fail_next_spawns(fail);
                let before = spawned();
                let ones = Mutex::new(BTreeSet::new());
                let got = collect(&items, |x| {
                    ones.lock().unwrap().insert(threads());
                    x * 3
                });
                let grew = spawned() - before;
                fail_next_spawns(0);
                assert_eq!(got, want, "fail {fail}");
                assert_eq!(
                    ones.into_inner().unwrap(),
                    BTreeSet::from([1]),
                    "fail {fail}: every chunk runs with one thread"
                );
                let want_spawns = spawns.saturating_sub(fail as u64);
                assert_eq!(grew, want_spawns, "fail {fail}: successful spawns");
                // A break.
                fail_next_spawns(fail);
                let seen = visit_until(&items, |x| x == 100);
                fail_next_spawns(0);
                assert_eq!(seen, (0..=100).collect::<Vec<u64>>(), "fail {fail}");
                // A panic's payload.
                let r = quiet(|| {
                    fail_next_spawns(fail);
                    let r = panic::catch_unwind(AssertUnwindSafe(|| {
                        collect(&items, |x| {
                            if *x == 40 {
                                panic!("pe fallback");
                            }
                            *x
                        })
                    }));
                    fail_next_spawns(0);
                    r
                });
                let p = r.expect_err("the panic is raised");
                assert_eq!(p.downcast_ref::<&str>(), Some(&"pe fallback"));
            });
        }
    }

    #[test]
    fn pe_for_each_ordered_spawns_workers() {
        let items: Vec<u64> = (0..1_000).collect();
        let me = thread::current().id();
        let ids = |n: usize| {
            with_threads(n, || {
                let before = spawned();
                let ids = Mutex::new(BTreeSet::<String>::new());
                let seen = Mutex::new(Vec::<ThreadId>::new());
                let _ = collect(&items, |x| {
                    let id = thread::current().id();
                    ids.lock().unwrap().insert(format!("{id:?}"));
                    seen.lock().unwrap().push(id);
                    *x
                });
                (
                    spawned() - before,
                    ids.into_inner().unwrap(),
                    seen.into_inner().unwrap(),
                )
            })
        };
        let (grew, distinct, seen) = ids(4);
        assert!(grew > 0, "spawned() grows under 4 threads");
        assert!(distinct.len() > 1, "{distinct:?}");
        assert!(!seen.contains(&me), "the caller only joins");
        let (grew, distinct, seen) = ids(1);
        assert_eq!(grew, 0);
        assert_eq!(distinct.len(), 1);
        assert!(seen.iter().all(|id| *id == me));
    }

    #[test]
    fn pe_earlier_break_wins_over_later_panic() {
        let items: Vec<u64> = (0..200).collect();
        // At 4 threads the first batch is 64 items in chunks of 16.
        assert_eq!(
            layout(items.len(), 4)[0],
            vec![0..16, 16..32, 32..48, 48..64]
        );
        let boom = |at: u64| {
            move |x: &u64| -> u64 {
                if *x == at {
                    panic!("pe boom");
                }
                *x
            }
        };
        quiet(|| {
            for n in [1, 4] {
                with_threads(n, || {
                    for (brk, pan) in [(5, 40), (20, 25)] {
                        // A break in an earlier chunk (5 in chunk 0, 40 in
                        // chunk 2), then in the same chunk (20, 25 in chunk 1).
                        let mut seen = Vec::new();
                        for_each_ordered(&items, boom(pan), |x| {
                            seen.push(x);
                            if x == brk {
                                ControlFlow::Break(())
                            } else {
                                ControlFlow::Continue(())
                            }
                        });
                        assert_eq!(seen, (0..=brk).collect::<Vec<u64>>(), "{n}: {brk}/{pan}");
                    }
                    // No earlier break: the caller unwinds with the payload,
                    // having seen every item before it.
                    let mut seen = Vec::new();
                    let r = panic::catch_unwind(AssertUnwindSafe(|| {
                        for_each_ordered(&items, boom(30), |x| {
                            seen.push(x);
                            ControlFlow::Continue(())
                        })
                    }));
                    let p = r.expect_err("the panic is raised");
                    assert_eq!(p.downcast_ref::<&str>(), Some(&"pe boom"), "{n}");
                    assert_eq!(seen, (0..30).collect::<Vec<u64>>(), "{n}");
                });
            }
        });
    }

    /// Recurses `n + 1` frames deep, each holding a 1 MiB array.
    fn deep(n: usize) -> u8 {
        let a = std::hint::black_box([n as u8; 1 << 20]);
        let below = if n == 0 { 0 } else { deep(n - 1) };
        below.wrapping_add(std::hint::black_box(&a)[n])
    }

    #[test]
    fn pe_worker_stack_is_large() {
        // 4 · 16 · 4 = 256 items at 4 threads: batches of 64, 128 and 64,
        // every one split in 4, so every item runs on a worker (none on this
        // 2 MiB test thread, which 8 MiB of frames would overflow).
        let items: Vec<usize> = (0..4 * MIN_PER_THREAD * 4).collect();
        assert!(layout(items.len(), 4).iter().all(|b| b.len() == 4));
        let got = with_threads(4, || collect(&items, |_| deep(7)));
        assert_eq!(got.len(), items.len());
        assert!(got.iter().all(|v| *v == got[0]));
    }

    #[test]
    fn pe_worker_runs_with_one_thread() {
        let items: Vec<u64> = (0..256).collect();
        with_threads(4, || {
            let before = spawned();
            let inside = collect(&items, |_| threads());
            assert!(spawned() > before, "the items ran on workers");
            assert!(inside.iter().all(|t| *t == 1), "{inside:?}");
            assert_eq!(threads(), 4);
        });
    }
}
