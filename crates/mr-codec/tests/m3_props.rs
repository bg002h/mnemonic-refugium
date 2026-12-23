//! M3 property tests over the six template presets (plan M3 "property tests
//! over the preset templates"): a valid member of any accepted row is sane
//! (rust-miniscript's type and sanity checks), and a row never adds a key or
//! a spending path (every key set that satisfies the member, locks aside,
//! satisfies the template).
//!
//! The axis carries both deltas and both anchors, and e runs past the point
//! where a time lock leaves its range, so add-deadline-time is accepted and
//! invalid members occur (each must be refused by `render_member`). The run
//! counts what it exercised and asserts floors (M3 review m6): a regression
//! that starts refusing every row fails instead of passing vacuously.

use crate::m3_common;

use std::str::FromStr;

use m3_common::*;
use miniscript::Descriptor;
use miniscript::policy::{Liftable, Semantic};
use mr_codec::Error;
use mr_codec::corpus_m3::PRESETS;
use mr_codec::eval::EpochAxis;
use mr_codec::eval::{Evaluator, Op, Row, member_analysis};
use mr_codec::render::render_member;
use mr_codec::tree::{Ids, from_md1, typing_text_valued};
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use std::cell::Cell;

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => Just(Op::Keep),
        3 => Just(Op::Off),
        1 => (-15i64..=15).prop_map(Op::Scale),
        1 => (1i64..=65_535).prop_map(Op::SetWait),
        2 => (1i64..=65_535).prop_map(Op::AddWait),
        2 => (-60i64..=60).prop_map(Op::Shift),
        1 => Just(Op::Open),
        1 => (1i64..=65_535).prop_map(Op::ToWait),
        1 => (-60i64..=60).prop_map(Op::ToDeadline),
        2 => (-60i64..=60).prop_map(Op::AddDeadlineHeight),
        3 => (-2i64..=2).prop_map(Op::AddDeadlineTime),
    ]
}

/// The member's text with keys `K<i>`, lifted to a semantic policy.
fn lift(tree: &md_codec::tree::Node) -> Option<Semantic<String>> {
    let e = from_md1(tree, &mut Ids(0)).ok()?;
    Descriptor::<String>::from_str(&typing_text_valued(&e).ok()?)
        .ok()?
        .lift()
        .ok()
}

fn keys(p: &Semantic<String>, out: &mut Vec<String>) {
    match p {
        Semantic::Key(k) => out.push(k.clone()),
        Semantic::Thresh(t) => t.iter().for_each(|c| keys(c, out)),
        _ => {}
    }
}

/// Whether `have` satisfies `p` with every lock taken as met. The Liana
/// internal key `KL` is never had (no one knows its discrete log).
fn sat(p: &Semantic<String>, have: &[String]) -> bool {
    match p {
        Semantic::Unsatisfiable => false,
        Semantic::Trivial | Semantic::After(_) | Semantic::Older(_) => true,
        Semantic::Key(k) => have.contains(k),
        Semantic::Thresh(t) => t.iter().filter(|c| sat(c, have)).count() >= t.k(),
        _ => false,
    }
}

/// Both deltas and anchors (time anchor 1,800,000,000: a time lock leaves
/// its range after about eleven one-year epochs).
const HT: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_800_000_000),
};

const CASES: u32 = 512;

#[derive(Default)]
struct Counts {
    total: Cell<u32>,
    exercised: Cell<u32>,
    non_identity: Cell<u32>,
    add_deadline_time: Cell<u32>,
    invalid: Cell<u32>,
}

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

fn check(counts: &Counts, preset: usize, ops: &[Op], e: u64) -> Result<(), TestCaseError> {
    bump(&counts.total);
    let t = tpl(PRESETS[preset].1);
    let units = Evaluator::new(&t.descriptor, HT, vec![])
        .unwrap()
        .units()
        .len();
    let row = Row(ops[..units].to_vec());
    let Ok(ev) = Evaluator::new(&t.descriptor, HT, vec![row.clone()]) else {
        return Ok(());
    };
    let Ok(m) = ev.member(e, 1) else {
        return Ok(());
    };
    if !m.valid {
        bump(&counts.invalid);
        prop_assert!(
            matches!(
                render_member(&t.descriptor, &m, NET),
                Err(Error::InvalidMember { .. })
            ),
            "an invalid member rendered: {} [{}]",
            PRESETS[preset].0,
            row
        );
        return Ok(());
    }
    bump(&counts.exercised);
    if row != Row::identity(units) {
        bump(&counts.non_identity);
    }
    if row.0.iter().any(|o| matches!(o, Op::AddDeadlineTime(_))) {
        bump(&counts.add_deadline_time);
    }
    let a = member_analysis(m.tree().unwrap());
    prop_assert_eq!(
        a.type_error,
        None,
        "{} [{}] -> {}",
        PRESETS[preset].0,
        row,
        m.script
    );
    prop_assert_eq!(
        a.sanity_error,
        None,
        "{} [{}] -> {}",
        PRESETS[preset].0,
        row,
        m.script
    );

    let base = ev.member(e, 0).unwrap();
    let (Some(pm), Some(pt)) = (lift(m.tree().unwrap()), lift(base.tree().unwrap())) else {
        return Err(TestCaseError::fail(format!("lift failed: {}", m.script)));
    };
    let mut mk = Vec::new();
    keys(&pm, &mut mk);
    let mut tk = Vec::new();
    keys(&pt, &mut tk);
    for k in &mk {
        prop_assert!(tk.contains(k), "row added key {} in {}", k, m.script);
    }
    tk.sort();
    tk.dedup();
    tk.retain(|k| k != "KL");
    prop_assert!(tk.len() <= 12);
    for mask in 0u32..(1 << tk.len()) {
        let have: Vec<String> = tk
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, k)| k.clone())
            .collect();
        prop_assert!(
            !sat(&pm, &have) || sat(&pt, &have),
            "row added a path for {:?}: {} vs {}",
            have,
            m.script,
            base.script
        );
    }
    Ok(())
}

#[test]
fn m3_prop_preset_members_sane_and_never_add() {
    let counts = Counts::default();
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        ..Config::default()
    });
    let strategy = (
        0usize..PRESETS.len(),
        proptest::collection::vec(op(), 3),
        // Half the epochs where every time lock is in range (e ≤ 11 at
        // j = 0), half up to 40, past it.
        prop_oneof![0u64..12, 0u64..40],
    );
    let result = runner.run(&strategy, |(preset, ops, e)| {
        check(&counts, preset, &ops, e)
    });
    if let Err(e) = result {
        panic!("{e}");
    }
    // Floors, well under what a healthy run exercises (the M3 review measured
    // 38.7% exercised and 32.4% non-identity over 20,000 cases on a height
    // axis): a regression that refuses most rows fails here.
    let total = counts.total.get();
    eprintln!(
        "m3_prop: {total} cases, {} exercised, {} non-identity, {} with add-deadline-time, {} invalid (refused by render_member)",
        counts.exercised.get(),
        counts.non_identity.get(),
        counts.add_deadline_time.get(),
        counts.invalid.get()
    );
    let pct = |n: u32| n * 100 / total.max(1);
    assert!(total >= CASES, "{total}");
    assert!(
        pct(counts.exercised.get()) >= 20,
        "exercised {} of {total}",
        counts.exercised.get()
    );
    assert!(
        pct(counts.non_identity.get()) >= 10,
        "non-identity {} of {total}",
        counts.non_identity.get()
    );
    assert!(
        counts.add_deadline_time.get() >= 5,
        "add-deadline-time exercised {} times",
        counts.add_deadline_time.get()
    );
    assert!(counts.invalid.get() >= 1, "no invalid member reached");
}
