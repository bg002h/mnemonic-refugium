//! M9 property test: removing a branch never makes a member open, and adding
//! a lock (add-wait, add-deadline, even one clamped at its minimum) never
//! opens a path earlier than slot 0's (spec §6 L4522).
//!
//! The pool draws every shape, including paths that mix a height deadline
//! with a time-based `older()` and a time deadline with a block `older()`:
//! an absolute lock converts at the nominal 10 minutes on both sides, and a
//! lock the member path shares with slot 0's compares exactly, so the rates
//! bias only a changed relative wait and the full statement holds (errata
//! E28, which retires E26's narrowing).
//!
//! The runs count what they exercised and assert floors; a positive control
//! (rows with `open` and short set-waits) must find open members, so the
//! open test is not vacuous. Seeds are fixed; a failing case persists to
//! `tests/m9_props.proptest-regressions` and replays first.

use crate::m9_common;

use std::cell::Cell;

use m9_common::*;
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row};
use mr_codec::guard;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 1_000;
/// The positive control rejects more rows (its operations fit fewer units).
const CONTROL_CASES: u32 = 4_000;
const SEED: u64 = 0x6d72_396f_7065_6e21;

fn persistence() -> Option<Box<dyn proptest::test_runner::FailurePersistence>> {
    Some(Box::new(
        proptest::test_runner::FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/m9_props.proptest-regressions"
        )),
    ))
}

const AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_800_000_000),
};

fn pool() -> Vec<&'static str> {
    vec![
        OWNER_HEIR,
        LONG_SLEEP,
        EXACT,
        NARROW,
        "wsh(multi(2,@0,@1,@2))",
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(20000))))",
        "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))",
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))",
        EXACT_TIME,
        "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1800000000),older(3000)))))",
        TRANSPOSED_WAIT,
    ]
}

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

/// Keep, off, add-wait, add-deadline-height or add-deadline-time (j over
/// the whole range, so some clamp at the minimum).
fn narrowing_op() -> impl Strategy<Value = Op> {
    prop_oneof![
        5 => Just(Op::Keep),
        2 => Just(Op::Off),
        2 => (1i64..=65_535).prop_map(Op::AddWait),
        2 => (-65_535i64..=65_535).prop_map(Op::AddDeadlineHeight),
        2 => (-65_535i64..=65_535).prop_map(Op::AddDeadlineTime),
    ]
}

/// Operations that can open a path.
fn opening_op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => Just(Op::Keep),
        2 => Just(Op::Open),
        2 => (1i64..=3_000).prop_map(Op::SetWait),
        1 => (-15i64..=-1).prop_map(Op::Scale),
        1 => (-3i64..=-1).prop_map(Op::Shift),
    ]
}

struct Case {
    ev: Evaluator,
    epoch: u64,
    tip: mr_codec::eval::Tip,
    row: Row,
}

fn build(i: usize, ops: Vec<Op>, h: i64, ep: u64) -> Option<Case> {
    let text = pool()[i];
    let units = walk(text).units.len();
    let row = Row(ops.into_iter().take(units).collect());
    if row.0.len() != units || row.0.iter().all(|o| *o == Op::Keep) {
        return None;
    }
    let e = Evaluator::new(&tpl(text).descriptor, AXIS, vec![row.clone()]).ok()?;
    let last = e.last_valid_epoch(1)?;
    let epoch = ep.min(last);
    if !e.member_valid(epoch, 0) {
        return None;
    }
    Some(Case {
        ev: e,
        epoch,
        tip: tip(h),
        row,
    })
}

fn strat(op: BoxedStrategy<Op>) -> impl Strategy<Value = (usize, Vec<Op>, i64, u64)> {
    (
        0..pool().len(),
        proptest::collection::vec(op, 4),
        0i64..2_000_000,
        prop_oneof![Just(0u64), 0u64..60],
    )
}

/// Spec §6 L4522: removal and added locks never open a member.
#[test]
fn m9_guard_open_monotone_property() {
    let (built, removals, added, clamped, ranged, mixed) = (
        Cell::new(0),
        Cell::new(0),
        Cell::new(0),
        Cell::new(0),
        Cell::new(0),
        Cell::new(0),
    );
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(SEED),
        ..Config::default()
    });
    let result = runner.run(&strat(narrowing_op().boxed()), |(i, ops, h, ep)| {
        let Some(c) = build(i, ops, h, ep) else {
            return Ok(());
        };
        bump(&built);
        if c.row.0.contains(&Op::Off) {
            bump(&removals);
        }
        if c.row.0.iter().any(|o| {
            matches!(
                o,
                Op::AddWait(_) | Op::AddDeadlineHeight(_) | Op::AddDeadlineTime(_)
            )
        }) {
            bump(&added);
        }
        if c.row.0.iter().any(|o| matches!(o, Op::AddDeadlineTime(_)))
            && c.ev
                .member_paths(c.epoch, 1)
                .map(|p| {
                    p.iter()
                        .any(|p| p.locks.iter().any(|l| !l.kind.is_block_based()))
                })
                .unwrap_or(false)
        {
            bump(&mixed);
        }
        if c.ev
            .member(c.epoch, 1)
            .map(|m| m.locks.iter().any(|l| l.clamped))
            .unwrap_or(false)
        {
            bump(&clamped);
        }
        let at = guard::open_at_tip(&c.ev, c.epoch, 1, c.tip).expect("open test runs");
        prop_assert!(
            at.is_empty(),
            "{:?} at {}: {at:?}",
            c.row.to_string(),
            c.epoch
        );
        if let Ok(r) = guard::open_over_range(&c.ev, c.epoch, 1, c.tip, L30) {
            bump(&ranged);
            prop_assert!(
                r.is_empty(),
                "{:?} over the range: {r:?}",
                c.row.to_string()
            );
        }
        Ok(())
    });
    result.unwrap();
    assert!(built.get() >= 300, "only {} cases built", built.get());
    assert!(removals.get() >= 60, "only {} removals", removals.get());
    assert!(added.get() >= 150, "only {} added locks", added.get());
    assert!(
        clamped.get() >= 10,
        "only {} clamped added deadlines",
        clamped.get()
    );
    assert!(ranged.get() >= 300, "only {} range tests", ranged.get());
    assert!(
        mixed.get() >= 30,
        "only {} added time deadlines",
        mixed.get()
    );

    // The positive control: rows that can open a path do, often.
    let (tested, found) = (Cell::new(0), Cell::new(0));
    let mut runner = TestRunner::new(Config {
        cases: CONTROL_CASES,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(SEED ^ 1),
        ..Config::default()
    });
    runner
        .run(&strat(opening_op().boxed()), |(i, ops, h, ep)| {
            let Some(c) = build(i, ops, h, ep) else {
                return Ok(());
            };
            bump(&tested);
            if !guard::open_at_tip(&c.ev, c.epoch, 1, c.tip)
                .expect("open test runs")
                .is_empty()
            {
                bump(&found);
            }
            Ok(())
        })
        .unwrap();
    assert!(tested.get() >= 300, "only {} control cases", tested.get());
    assert!(
        found.get() >= 50,
        "the open test found only {}",
        found.get()
    );
}
