//! Phase PE (parallel epoch sweeps, `design/PLAN_mr_parallel_epochs.md`):
//! **thread-count equivalence**. Each guardrail sweep that runs over a row's
//! epochs gives the same verdict at 1, 2, 3 and 8 threads: `Ok` by `==`,
//! `Err` by its text.
//!
//! Every count gets a **fresh** evaluator (clones share the reorder memo, so
//! a second ask would be answered from it), and the memo is asserted empty
//! before each reorder ask. Every case asserts that its sweep has at least
//! `8 · 2 · MIN_PER_THREAD = 256` epochs and that the calling thread really
//! spawned workers at 2, 3 and 8 threads (none at 1).
//!
//! The fixtures use a coarse Δ = 262,144 (about 1,900 epochs); the library
//! enforces no minimum Δ, and the slow height table is left to the CLI
//! snapshot (`crates/mr-cli/tests/pe_items.rs`).

use crate::m9_common;

use std::collections::BTreeSet;

use m9_common::{OWNER_HEIR, TRANSPOSED_WAIT, ev, hx, tip, tip_at};
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Evaluator, Tip};
use mr_codec::guard::{self, Ctx, Verb};
use mr_codec::header::OwnMark;
use mr_codec::par::{self, MIN_PER_THREAD};

/// The run context with `--check-all-epochs` (spec PR 32, §6 "How far
/// `create` checks"): the reorder and lock-up window sweeps then reach each
/// row's E_s, so each sweep still covers the 256 epochs or more that
/// [`long_sweep`] asserts (two horizons past these tips is a few epochs at
/// this Δ).
fn ctx(t: Tip, verb: Verb) -> Ctx {
    Ctx {
        check_all_epochs: true,
        ..m9_common::ctx(t, verb)
    }
}

/// The coarse Δ of these fixtures.
const D: u32 = 262_144;

/// The thread counts compared with the serial run.
const COUNTS: [usize; 3] = [2, 3, 8];

const MARKED: OwnMark = OwnMark::Marked {
    open_consent: false,
};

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

/// A height axis with delta `d` and anchor `a` (the CLI's
/// `--delta-blocks d --anchor-height a`).
fn hxa(d: u32, a: u32) -> EpochAxis {
    EpochAxis {
        anchor_height: Some(a),
        ..hx(d)
    }
}

/// Rows of 16 operations: `add-deadline-height:1` on unit r, `keep` on
/// every other (the CLI table's rows).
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

/// Two height `after()`s in different units, H2 = H1 + 600·Δ (R0 r2): the
/// heir H1 = 1,260,000 (unit 1), the second heir H2 = 158,546,400 (unit 2).
/// Slot 0 dies at E_0 = ⌊(499,999,999 − H2)/Δ⌋ = 1,302; a row that opens
/// unit 2 lives to ⌊(499,999,999 − H1)/Δ⌋ = 1,902.
const TWO_AFTERS: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(158546400)))))";

/// The verdict's comparable form: `Ok` by `Debug` of the value (compared
/// with `==` below), `Err` by its text.
fn text<V>(r: &Result<V, Error>) -> Result<&V, String> {
    r.as_ref().map_err(ToString::to_string)
}

/// Runs `run` on a fresh evaluator at 1 thread, then at each of
/// [`COUNTS`], asserting the same answer and that workers were spawned
/// (none at 1). `memo` asserts the reorder memo empty before each run.
/// Returns the serial answer.
fn same_at_every_count<V: PartialEq + std::fmt::Debug>(
    what: &str,
    build: impl Fn() -> Evaluator,
    memo: bool,
    run: impl Fn(&Evaluator) -> Result<V, Error>,
) -> Result<V, Error> {
    let at = |n: usize| {
        let e = build();
        if memo {
            assert_eq!(e.reorder_memo_len(), 0, "{what}: a fresh memo");
        }
        let before = par::spawned();
        let r = par::with_threads(n, || run(&e));
        (r, par::spawned() - before)
    };
    let (serial, grew) = at(1);
    assert_eq!(grew, 0, "{what}: 1 thread spawns nothing");
    for n in COUNTS {
        let (r, grew) = at(n);
        assert!(
            grew >= n as u64,
            "{what}: {n} threads spawned {grew} workers (the sweep is not parallel)"
        );
        assert_eq!(text(&r), text(&serial), "{what}: {n} threads");
    }
    serial
}

/// Asserts the sweep of slot `s` has at least 256 epochs.
fn long_sweep(e: &Evaluator, s: usize, c: &Ctx) -> Vec<u64> {
    let epochs = guard::swept_epochs(e, s, c).expect("swept epochs");
    assert!(
        epochs.len() >= 8 * 2 * MIN_PER_THREAD,
        "slot {s}: {} epochs",
        epochs.len()
    );
    epochs
}

#[test]
fn pe_reorder_verdict_same_at_every_thread_count() {
    // The 16-unit height-axis table (three of the CLI table's rows) and the
    // owner/heir row `keep shift:+1`.
    let t = tr16();
    let rows = tr16_rows(3);
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let c = ctx(tip_at(1_000_000, 1_900_000_000), Verb::Create);
    let build = || ev(&t, hxa(D, 1_300_000), &rows);
    let mut changed = 0;
    for s in 1..=rows.len() {
        long_sweep(&build(), s, &c);
        let v = same_at_every_count(&format!("tr16 slot {s}"), build, true, |e| {
            guard::reorder_verdict(e, s, &c, false)
        })
        .expect("a verdict");
        if !v.lines.is_empty() {
            changed += 1;
        }
    }
    assert!(changed > 0, "the table has inversions");
    // The owner/heir fixture, created and upgraded.
    for verb in [Verb::Create, Verb::Upgrade] {
        let c = ctx(tip(900_000), verb);
        let build = || ev(OWNER_HEIR, hx(D), &["keep shift:+1"]);
        long_sweep(&build(), 1, &c);
        for marked in [false, true] {
            same_at_every_count("owner/heir", build, true, |e| {
                guard::reorder_verdict(e, 1, &c, marked)
            })
            .expect("a verdict");
        }
    }
}

#[test]
fn pe_open_verdict_marked_same_at_every_thread_count() {
    // TRANSPOSED_WAIT, `to-wait:1 keep`: not open at epoch 0, open at later
    // epochs (m9_guard_vec_transposed_units).
    let c = ctx(tip(1_242_000), Verb::Create);
    let build = || ev(TRANSPOSED_WAIT, hx(D), &["to-wait:1 keep"]);
    long_sweep(&build(), 1, &c);
    let v = same_at_every_count("transposed wait", build, false, |e| {
        guard::open_verdict(e, 1, &c, MARKED)
    })
    .expect("a verdict");
    assert_eq!(v.outcome, guard::Outcome::Refuse, "{:?}", v.lines);
    // A marked row found open nowhere.
    let build = || ev(OWNER_HEIR, hx(D), &["keep shift:+1"]);
    long_sweep(&build(), 1, &c);
    let v = same_at_every_count("owner/heir", build, false, |e| {
        guard::open_verdict(e, 1, &c, MARKED)
    })
    .expect("a verdict");
    assert_eq!(v.outcome, guard::Outcome::Pass, "{:?}", v.lines);
}

#[test]
fn pe_lockup_window_verdict_same_at_every_thread_count() {
    // OWNER_HEIR, `add-wait:4320 keep`: a lock-up; tip 1,251,500 is short
    // at epoch 0 (m9_guard_lockup_window), the later epochs are not.
    for h in [1_251_500, 1_200_000] {
        let c = ctx(tip(h), Verb::Create);
        let build = || ev(OWNER_HEIR, hx(D), &["add-wait:4320 keep"]);
        assert!(guard::is_lockup(&build(), 1).unwrap());
        long_sweep(&build(), 1, &c);
        same_at_every_count("lock-up", build, false, |e| {
            guard::lockup_window_verdict(e, 1, &c)
        })
        .expect("a verdict");
    }
    // Lines that span epochs (review M-3): two heirs whose deadlines are 100
    // blocks apart on a fine axis (Δ = 16) and an owner path waiting 4,320
    // blocks, so the owner path opens no earlier than the heirs' for the
    // epochs 20 … 289 and every one of them is short. The verdict's lines
    // merge those epochs into ranges and dedupe them, across the chunks of
    // the sweep.
    let close = "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(499984000)),\
                 and_v(v:pkh(@2),after(499984100)))))";
    let build = || ev(close, hx(16), &["add-wait:4320 keep keep"]);
    let c = ctx(tip(499_980_000), Verb::Create);
    let e = build();
    assert!(guard::is_lockup(&e, 1).unwrap());
    let epochs = long_sweep(&e, 1, &c);
    let short: Vec<usize> = epochs
        .iter()
        .enumerate()
        .filter(|(_, ep)| {
            !guard::lockup_window(&e, **ep, 1, c.tip, c.lead)
                .expect("a window")
                .is_empty()
        })
        .map(|(i, _)| i)
        .collect();
    assert!(short.len() >= 256, "{} short epochs", short.len());
    for n in COUNTS {
        let chunks: BTreeSet<(usize, usize)> = short
            .iter()
            .map(|&i| chunk_of(epochs.len(), n, i))
            .collect();
        assert!(
            chunks.len() >= 2,
            "{n} threads: the short epochs lie in {chunks:?}"
        );
    }
    let v = same_at_every_count("lock-up, epoch ranges", build, false, |e| {
        guard::lockup_window_verdict(e, 1, &c)
    })
    .expect("a verdict");
    assert!(
        v.lines
            .iter()
            .any(|l| l.starts_with("slot 1, epochs 20-289:")),
        "{:?}",
        v.lines
    );
    assert!(
        v.lines
            .iter()
            .any(|l| l.starts_with("slot 1, epochs 20-283:")),
        "{:?}",
        v.lines
    );
}

/// The batch rule's chunk of item `i` at `k` threads: (batch, chunk).
fn chunk_of(len: usize, k: usize, i: usize) -> (usize, usize) {
    for (b, batch) in par::layout(len, k).iter().enumerate() {
        for (c, r) in batch.iter().enumerate() {
            if r.contains(&i) {
                return (b, c);
            }
        }
    }
    panic!("item {i} of {len} in no chunk");
}

/// The epochs of `epochs` at which slot 0 has no member (each sweep fails
/// there), by index in the sweep.
fn erring(e: &Evaluator, epochs: &[u64]) -> Vec<usize> {
    epochs
        .iter()
        .enumerate()
        .filter(|(_, ep)| e.member_paths(**ep, 0).is_err())
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn pe_sweep_returns_the_first_error_in_epoch_order() {
    // TWO_AFTERS with row `keep keep open` (unit 2 is H2's, checked) and
    // `keep keep off`, and the lock-up `add-wait:4320 keep open`: the row
    // outlives slot 0, and every sweep failed with InvalidMember { epoch: e,
    // slot: 0 } at every e in 1,303 … 1,902. Since journeys r8 R8-11
    // (errata E58 Part A) the sweeps compare those epochs with slot 0's
    // reference paths and decide them: each verdict is `Ok`, the same at
    // every thread count. Slot 0's own member still errs there. The first
    // error in epoch order across chunks is the `par` row
    // `pe_error_before_later_open_wins` (synthetic failures); this row keeps
    // the long sweep across chunk boundaries.
    let units = ev(TWO_AFTERS, hx(D), &["keep keep keep"]);
    assert!(units.units()[2].text.contains("after(158546400)"));
    assert!(units.units()[1].text.contains("after(1260000)"));
    let c = ctx(tip(900_000), Verb::Create);
    for row in ["keep keep open", "keep keep off", "add-wait:4320 keep open"] {
        let build = || ev(TWO_AFTERS, hx(D), &[row]);
        let e = build();
        assert_eq!(e.last_valid_epoch(0), Some(1_302), "{row}");
        assert_eq!(e.last_valid_epoch(1), Some(1_902), "{row}");
        let epochs = long_sweep(&e, 1, &c);
        let bad = erring(&e, &epochs);
        assert!(bad.len() >= 2, "{row}: at least two epochs err");
        let (first, last) = (bad[0], bad[bad.len() - 1]);
        assert!(
            first >= 512,
            "{row}: the first error at sweep index {first}"
        );
        for n in COUNTS {
            assert_ne!(
                chunk_of(epochs.len(), n, first),
                chunk_of(epochs.len(), n, last),
                "{row}: {n} threads, the first and last errors in one chunk"
            );
        }
        assert!(
            matches!(
                e.member_paths(epochs[first], 0),
                Err(Error::InvalidMember { slot: 0, .. })
            ),
            "{row}"
        );
        let r = same_at_every_count(&format!("{row} reorder"), build, true, |e| {
            guard::reorder_verdict(e, 1, &c, false)
        });
        assert!(r.is_ok(), "{row}: {r:?}");
        let r = same_at_every_count(&format!("{row} open"), build, false, |e| {
            guard::open_verdict(e, 1, &c, MARKED)
        });
        assert!(r.is_ok(), "{row}: {r:?}");
        // The lock-up window sweep is reached only by a lock-up row (review
        // M-2): its verdict is the same at every thread count.
        let lockup = guard::is_lockup(&e, 1).unwrap();
        assert_eq!(lockup, row.starts_with("add-wait"), "{row}");
        if lockup {
            let r = same_at_every_count(&format!("{row} lock-up"), build, false, |e| {
                guard::lockup_window_verdict(e, 1, &c)
            });
            assert!(r.is_ok(), "{row}: {r:?}");
        }
    }
}

#[test]
fn pe_open_somewhere_same_at_every_thread_count() {
    // (a) Open, followed by erring epochs: TWO_AFTERS `keep keep open` is
    // open at epoch 0 and fails from 1,303 on. No fixture can be first open
    // at an epoch ≥ 512 within this release's bound of 100,000 epochs (see
    // the PE build log): the case of an open item past index 512 followed by
    // errors is `pe_error_before_later_open_wins`'s converse.
    let build = || ev(TWO_AFTERS, hx(D), &["keep keep open"]);
    let e = build();
    assert!(e.last_valid_epoch(1).unwrap() + 1 >= 256);
    let all: Vec<u64> = (0..=e.last_valid_epoch(1).unwrap()).collect();
    assert!(!erring(&e, &all).is_empty(), "erring epochs follow");
    let r = same_at_every_count("open, then errors", build, false, |e| {
        guard::open_somewhere(e, 1)
    });
    assert_eq!(r, Ok(Some(true)));
    // (b) Never open: owner/heir `keep shift:+1`.
    let build = || ev(OWNER_HEIR, hx(D), &["keep shift:+1"]);
    assert!(build().last_valid_epoch(1).unwrap() + 1 >= 256);
    let r = same_at_every_count("never open", build, false, |e| guard::open_somewhere(e, 1));
    assert_eq!(r, Ok(Some(false)));
    // (c) The outlives-slot-0 fixture: its first error, until journeys r8
    // R8-11 (errata E58 Part A); its epochs past slot 0's last are now
    // compared with slot 0's reference paths, and it never opens early.
    let build = || ev(TWO_AFTERS, hx(D), &["keep keep off"]);
    let r = same_at_every_count("outlives slot 0", build, false, |e| {
        guard::open_somewhere(e, 1)
    });
    assert_eq!(r, Ok(Some(false)));
}

/// The default (capped) sweep (spec PR 32) at several thread counts (spec PR
/// 31/32 minors, PR 32 review N-1): on a fine axis (Δ = 6,000, a row's E_s
/// about 83,000, under the writer's 100,000) and a 30-year horizon the cap
/// is epoch 530, so the capped sweep still holds 256 epochs or more and
/// splits across workers, and stops short of the row's E_s.
#[test]
fn pe_capped_sweep_same_at_every_thread_count() {
    const FINE: u32 = 6_000;
    let capped = |c: Ctx| Ctx {
        horizon_years: 30,
        ..c
    };
    let c = capped(m9_common::ctx(tip(900_000), Verb::Create));
    assert!(!c.check_all_epochs);
    let build = || ev(OWNER_HEIR, hx(FINE), &["keep shift:+1"]);
    let e = build();
    let swept = long_sweep(&e, 1, &c);
    let last = e.last_valid_epoch(1).expect("a last epoch");
    assert!(
        swept.last().copied() < Some(last),
        "capped: {:?} of {last}",
        swept.last()
    );
    same_at_every_count("capped reorder", build, true, |e| {
        guard::reorder_verdict(e, 1, &c, false)
    })
    .expect("a verdict");
    let c = capped(m9_common::ctx(tip(1_200_000), Verb::Create));
    let build = || ev(OWNER_HEIR, hx(FINE), &["add-wait:4320 keep"]);
    let e = build();
    let swept = long_sweep(&e, 1, &c);
    let last = e.last_valid_epoch(1).expect("a last epoch");
    assert!(
        swept.last().copied() < Some(last),
        "capped: {:?} of {last}",
        swept.last()
    );
    same_at_every_count("capped lock-up", build, false, |e| {
        guard::lockup_window_verdict(e, 1, &c)
    })
    .expect("a verdict");
}
