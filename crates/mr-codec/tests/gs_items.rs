//! Phase GS (guard-sweep speed, `design/PLAN_mr_guard_sweep_speed.md`): a
//! path skeleton per (slot, form) behind a per-slot `OnceLock`, and a
//! per-slot memo of `guard::open_somewhere`. No behaviour changes: these rows
//! pin how often the work runs (through the `path_enumerations` and
//! `open_sweeps` test hooks) and that every answer, `Err` included, is the
//! one a fresh evaluator gives.
//!
//! The fixtures use a coarse Δ = 262,144 (about 1,900 epochs), as phase PE's
//! do (`pe_items.rs`).

use crate::m9_common;

use std::sync::Barrier;

use m9_common::{OWNER_HEIR, ev, ev_lenient, hx};
use mr_codec::Error;
use mr_codec::describe;
use mr_codec::eval::{EpochAxis, Evaluator};
use mr_codec::guard::{self, MAX_GUARD_EPOCHS};
use mr_codec::header::OwnMark;
use mr_codec::par;

/// The coarse Δ of these fixtures.
const D: u32 = 262_144;

/// Two height `after()`s in different units (`pe_items.rs`): slot 0 dies at
/// E_0 = 1,302; a row that opens unit 2 lives to 1,902.
const TWO_AFTERS: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(158546400)))))";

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

/// Rows of 16 operations: `add-deadline-height:1` on unit r of row r,
/// `keep` on every other (the CLI table's rows).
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

/// The tr16 evaluator with `n` rows, anchored at 1,300,000 (the CLI's
/// `--anchor-height`).
fn tr16_ev(n: usize) -> Evaluator {
    let rows = tr16_rows(n);
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    ev(
        &tr16(),
        EpochAxis {
            anchor_height: Some(1_300_000),
            ..hx(D)
        },
        &rows,
    )
}

/// A fixture's evaluator, built afresh on each call.
type Build = Box<dyn Fn() -> Evaluator>;

/// An `open_somewhere` answer.
type Answer = Result<Option<bool>, Error>;

/// A result's comparable form: `Ok` by value, `Err` by its text.
fn text<V>(r: &Result<V, Error>) -> Result<&V, String> {
    r.as_ref().map_err(ToString::to_string)
}

#[test]
fn gs_paths_enumerated_once_per_slot() {
    // One collapsed skeleton per slot, slot 0 included, however many epochs
    // the open scans visit and on however many workers.
    let e = tr16_ev(4);
    let slots = e.slot_count() as u64;
    assert_eq!(slots, 5);
    par::with_threads(4, || {
        for s in 0..e.slot_count() {
            guard::open_somewhere(&e, s).expect("an answer");
        }
    });
    assert_eq!(
        e.path_enumerations(),
        slots,
        "one collapsed skeleton per slot"
    );
    // The per-subset form of slot 1 (`member_key_sets` reads it through
    // `member_leaf_paths`), at two epochs valid for slot 1 (R0 N-2).
    let last = e.last_valid_epoch(1).expect("slot 1 has a valid epoch");
    assert!(last > 0);
    for at in [0, last] {
        e.member_key_sets(at, 1).expect("key sets");
    }
    assert_eq!(
        e.path_enumerations(),
        slots + 1,
        "and one per-subset skeleton"
    );
}

#[test]
fn gs_member_paths_errors_unchanged_and_build_nothing() {
    // Five refusals, each on a cold evaluator (no enumeration runs) and on
    // one whose caches are warm (the same `Err`, by `==` and by text).
    let warm = |e: &Evaluator| {
        for s in 0..e.slot_count() {
            if e.slot_refusal(s).is_none() {
                let _ = e.member_paths(0, s);
                let _ = guard::open_somewhere(e, s);
            }
        }
    };
    let builds: Vec<(&str, Build, u64, usize)> = vec![
        (
            "slot out of range",
            Box::new(|| ev(OWNER_HEIR, hx(D), &["keep shift:+1"])),
            0,
            2,
        ),
        (
            "no epoch axis",
            Box::new(|| ev("wsh(multi(2,@0,@1,@2))", EpochAxis::none(), &[])),
            1,
            0,
        ),
        (
            "epoch gone",
            Box::new(|| ev(OWNER_HEIR, hx(D), &["keep shift:+1"])),
            1_903,
            1,
        ),
        (
            "refused slot",
            Box::new(|| {
                ev_lenient(OWNER_HEIR, hx(D), &["off off", "keep shift:+1"]).expect("recovery")
            }),
            3,
            1,
        ),
        (
            "invalid member",
            Box::new(|| ev(TWO_AFTERS, hx(D), &["keep keep open"])),
            1_303,
            0,
        ),
    ];
    let want_kinds = [
        "SlotOutOfRange",
        "NoEpochAxis",
        "EpochPastEnd",
        "NoSpendingPath",
        "InvalidMember",
    ];
    for ((what, build, at, s), kind) in builds.iter().zip(want_kinds) {
        let cold = build();
        let a = cold.member_paths(*at, *s);
        let b = cold.member_key_sets(*at, *s).map(|_| ());
        assert!(format!("{a:?}").contains(kind), "{what}: {a:?}");
        assert_eq!(
            cold.path_enumerations(),
            0,
            "{what}: a refusal builds nothing"
        );
        let hot = build();
        warm(&hot);
        let c = hot.member_paths(*at, *s);
        let d = hot.member_key_sets(*at, *s).map(|_| ());
        assert_eq!(a, c, "{what}");
        assert_eq!(text(&a), text(&c), "{what}");
        assert_eq!(b, d, "{what}");
        assert!(a.is_err() && b.is_err(), "{what}");
    }
}

#[test]
fn gs_skeleton_one_build_under_contention() {
    // Eight threads ask slot 1 at eight different epochs of a cold
    // evaluator at once: one enumeration, eight answers equal to a fresh
    // evaluator's serial ones.
    let build = || ev(OWNER_HEIR, hx(D), &["keep shift:+1"]);
    let e = build();
    let early = e.clone();
    let last = e.last_valid_epoch(1).expect("a last epoch");
    let epochs: Vec<u64> = (0..8).map(|i| i * last / 7).collect();
    let gate = Barrier::new(epochs.len());
    let got: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = epochs
            .iter()
            .map(|&at| {
                let (e, gate) = (&e, &gate);
                sc.spawn(move || {
                    gate.wait();
                    e.member_paths(at, 1)
                })
            })
            .collect();
        hs.into_iter()
            .map(|h| h.join().expect("a worker"))
            .collect()
    });
    for (at, g) in epochs.iter().zip(&got) {
        let want = build().member_paths(*at, 1);
        assert!(want.is_ok(), "epoch {at}");
        assert_eq!(g, &want, "epoch {at}");
    }
    assert_eq!(e.path_enumerations(), 1, "one build under contention");
    // Clones share the cache and its count, before and after warming.
    let late = e.clone();
    for &at in &epochs {
        assert_eq!(early.member_paths(at, 1), late.member_paths(at, 1));
    }
    assert_eq!(early.path_enumerations(), 1);
    assert_eq!(late.path_enumerations(), 1);
}

#[test]
fn gs_evaluator_send_sync_and_debug_unchanged() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Evaluator>();
    let e = ev(OWNER_HEIR, hx(D), &["keep shift:+1"]);
    let before = format!("{e:?}");
    for s in 0..e.slot_count() {
        e.member_paths(0, s).expect("paths");
        e.member_key_sets(0, s).expect("key sets");
        guard::open_somewhere(&e, s).expect("open");
    }
    assert!(e.path_enumerations() > 0);
    assert_eq!(format!("{e:?}"), before, "the caches do not show in Debug");
    assert!(!before.contains("caches"), "{before}");
}

#[test]
fn gs_open_somewhere_sweeps_once_per_slot() {
    // decode's sequence: `slot_lines` for every slot, then the consent-bit
    // warning, which re-asks `open_somewhere` for each row whose bit is set.
    let e = tr16_ev(3);
    let marks = [
        OwnMark::Marked { open_consent: true },
        OwnMark::Marked {
            open_consent: false,
        },
        OwnMark::Unmarked,
    ];
    // Slot 1's sweep runs (R0 M-3), so a second sweep would show.
    assert!(e.slot_refusal(1).is_none());
    let last = e.last_valid_epoch(1).expect("slot 1 has a valid epoch 0");
    assert!(last < MAX_GUARD_EPOCHS);
    let runs = (0..e.slot_count())
        .filter(|&s| {
            e.slot_refusal(s).is_none()
                && e.last_valid_epoch(s).is_some_and(|l| l < MAX_GUARD_EPOCHS)
        })
        .count() as u64;
    assert_eq!(runs, 4);
    for s in 0..e.slot_count() {
        describe::slot_lines(&e, s, Some(&marks));
    }
    guard::unneeded_consent_warning(&e, &marks).expect("a verdict");
    assert_eq!(e.open_sweeps(), runs, "one sweep per slot");
}

#[test]
fn gs_open_somewhere_memo_same_answers() {
    // Each answer, asked twice of one evaluator, equals a fresh evaluator's
    // at one thread (an `Err` by `==` and by text; R0 I-1).
    let cases: Vec<(&str, Build, usize, Answer)> = vec![
        (
            "open, then errors",
            Box::new(|| ev(TWO_AFTERS, hx(D), &["keep keep open"])),
            1,
            Ok(Some(true)),
        ),
        (
            "never open",
            Box::new(|| ev(OWNER_HEIR, hx(D), &["keep shift:+1"])),
            1,
            Ok(Some(false)),
        ),
        (
            "a refused slot",
            Box::new(|| ev_lenient(OWNER_HEIR, hx(D), &["off off"]).expect("recovery")),
            1,
            Ok(None),
        ),
        (
            "too many epochs",
            Box::new(|| ev(OWNER_HEIR, hx(1_000), &["keep shift:+1"])),
            1,
            Ok(None),
        ),
        (
            "outside the table",
            Box::new(|| ev(OWNER_HEIR, hx(D), &["keep shift:+1"])),
            2,
            Ok(None),
        ),
        (
            // Its first error (member (1303, 0)) until journeys r8 R8-11
            // (errata E58 Part A): slot 0's reference paths decide it.
            "outlives slot 0",
            Box::new(|| ev(TWO_AFTERS, hx(D), &["keep keep off"])),
            1,
            Ok(Some(false)),
        ),
    ];
    for (what, build, s, want) in &cases {
        let e = build();
        if *what == "too many epochs" {
            assert!(e.last_valid_epoch(*s).expect("a last epoch") >= MAX_GUARD_EPOCHS);
        }
        let first = guard::open_somewhere(&e, *s);
        let second = guard::open_somewhere(&e, *s);
        if *what == "outlives slot 0" {
            // The answer past slot 0's last epoch is memoised: two calls, one
            // sweep (per-evaluator counter, so not racy under parallel
            // tests). An `Err` had this fixture until R8-11.
            assert_eq!(e.open_sweeps(), 1, "{what}: the answer is memoised");
        }
        // Slot 0 on the same evaluator answers as a fresh one does, and slot s
        // again from its entry (a memo keyed without the slot would fail here).
        if *what == "never open" {
            let other = guard::open_somewhere(&e, 0);
            let want0 = par::with_threads(1, || guard::open_somewhere(&build(), 0));
            assert_eq!(other, want0, "{what}: slot 0 on the same evaluator");
            assert_eq!(guard::open_somewhere(&e, *s), first, "{what}: s again");
        }
        let fresh = par::with_threads(1, || guard::open_somewhere(&build(), *s));
        for (n, got) in [("first", &first), ("second", &second), ("fresh", &fresh)] {
            assert_eq!(got, want, "{what}: {n}");
            assert_eq!(text(got), text(want), "{what}: {n}");
        }
    }
    // The outliving fixture's describe block, cold and warm: the same lines,
    // the open line among them literally ("not decided (member (1303, 0) is
    // invalid …)" until R8-11).
    let e = ev(TWO_AFTERS, hx(D), &["keep keep off"]);
    let cold = describe::slot_lines(&e, 1, None);
    let warm = describe::slot_lines(&e, 1, None);
    assert_eq!(cold, warm);
    assert!(cold.iter().any(|l| l == "  open: no"), "{cold:#?}");
    assert!(!cold.iter().any(|l| l.contains("not decided")), "{cold:#?}");
}
