//! M5 property tests: the row codec and the table resolution never panic on
//! arbitrary input, every rows-form header the decoder accepts re-encodes to
//! exactly the bits it read, and every table the writer produces decodes and
//! resolves back to its rows.
//!
//! The runs count what they exercised and assert floors, so a regression that
//! refuses everything (or accepts everything) fails instead of passing
//! vacuously. Seeds are fixed; a failing case is persisted to
//! `tests/m5_props.proptest-regressions` ([`persistence`]) and replayed first
//! on the next run.

use crate::m3_common;
use crate::m4_common;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use m4_common::{Bits, u_field};
use mr_codec::corpus_m5;
use mr_codec::eval::{EpochAxis, Op, Row};
use mr_codec::header::{self, Header, SeatMap, SlotTable};
use mr_codec::rows::{CardRows, canonical_table, resolve, row_bit_len, writer_table};
use mr_codec::walk::{Walk, unit_walk};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 3_000;
const SEED: u64 = 0x6d72_3135_726f_7773;

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

fn kind(e: &mr_codec::Error) -> String {
    let s = format!("{e:?}");
    s.split(['(', ' ', '{']).next().unwrap_or("").to_owned()
}

/// Templates by unit count, with an axis that gives every deadline function
/// the template can use.
fn pool() -> BTreeMap<u8, Vec<(Walk, EpochAxis)>> {
    let both = EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(31_536_000),
        anchor_height: Some(900_000),
        anchor_time: Some(1_800_000_000),
    };
    let mut m: BTreeMap<u8, Vec<(Walk, EpochAxis)>> = BTreeMap::new();
    for text in [
        corpus_m5::OWNER_HEIR,
        corpus_m5::THREE_OF_FIVE,
        corpus_m5::TWO_ANDOR,
        corpus_m5::ROOT_LOCKS,
        corpus_m5::MULTI,
        corpus_m5::SORTED,
        corpus_m5::SORTED_A,
        corpus_m5::L_WRAP,
        corpus_m5::NESTED,
        corpus_m5::WPKH,
        corpus_m5::TR_KEY,
    ] {
        let w = unit_walk(&m3_common::tpl(text).descriptor).unwrap();
        m.entry(w.units.len() as u8).or_default().push((w, both));
    }
    m
}

fn arg() -> impl Strategy<Value = i64> {
    prop_oneof![
        4 => -20i64..=20,
        4 => 1i64..=65_535,
        2 => -65_535i64..=65_535,
        1 => prop_oneof![
            Just(0i64),
            Just(65_536),
            Just(-65_536),
            Just(i64::MIN),
            Just(i64::MAX),
            Just(1 << 40)
        ],
    ]
}

fn op() -> impl Strategy<Value = Op> {
    (0u8..11, arg()).prop_map(|(c, a)| match c {
        0 => Op::Keep,
        1 => Op::Off,
        2 => Op::Scale(a),
        3 => Op::SetWait(a),
        4 => Op::AddWait(a),
        5 => Op::Shift(a),
        6 => Op::Open,
        7 => Op::ToWait(a),
        8 => Op::ToDeadline(a),
        9 => Op::AddDeadlineHeight(a),
        _ => Op::AddDeadlineTime(a),
    })
}

/// Mostly keep, as real rows are.
fn sparse_op() -> impl Strategy<Value = Op> {
    prop_oneof![3 => Just(Op::Keep), 2 => op()]
}

/// An operation with an in-range argument.
fn valid_op() -> impl Strategy<Value = Op> {
    let signed = (1i64..=65_535, any::<bool>()).prop_map(|(j, n)| if n { -j } else { j });
    let wait = 1i64..=65_535;
    prop_oneof![
        Just(Op::Off),
        (1i64..=15, any::<bool>()).prop_map(|(k, n)| Op::Scale(if n { -k } else { k })),
        wait.clone().prop_map(Op::SetWait),
        wait.clone().prop_map(Op::AddWait),
        signed.clone().prop_map(Op::Shift),
        Just(Op::Open),
        wait.prop_map(Op::ToWait),
        (-65_535i64..=65_535).prop_map(Op::ToDeadline),
        (-65_535i64..=65_535).prop_map(Op::AddDeadlineHeight),
        signed.prop_map(Op::AddDeadlineTime),
    ]
}

/// Mostly keep, otherwise mostly in range: what a writer is handed.
fn row_op() -> impl Strategy<Value = Op> {
    prop_oneof![60 => Just(Op::Keep), 38 => valid_op(), 2 => op()]
}

/// Failures persist beside this file, at the path proptest's default
/// (`SourceParallel`) falls back to for an integration test (it warns that
/// it finds no `lib.rs` or `main.rs`, then writes
/// `tests/<name>.proptest-regressions`, as M3's committed file shows).
/// Naming the path keeps it explicit and the warning quiet.
fn persistence() -> Option<Box<dyn proptest::test_runner::FailurePersistence>> {
    Some(Box::new(
        proptest::test_runner::FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/m5_props.proptest-regressions"
        )),
    ))
}

fn rows_header(units: u8, rows: Vec<Row>) -> Header {
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units,
        slots: rows.len() as u8 + 1,
        table: SlotTable::Rows(rows),
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: false,
        rounds: None,
        more_shapes: Vec::new(),
        room: 0,
        link: None,
        shape0_mapping: None,
    }
}

/// A rows-form prefix (version, flags with seat = letter, U, S).
fn prefix(u: u8, s: u8) -> Bits {
    let raw = m4_common::Raw {
        u_field: u_field(u),
        s_field: u64::from(s - 1),
        preset: None,
        ..m4_common::Raw::default()
    };
    raw.bits()
}

/// A raw row: per unit, keep or a random opcode 0 … 15 with a random varint,
/// sometimes non-minimal.
fn raw_row(u: u8) -> impl Strategy<Value = Bits> {
    proptest::collection::vec(
        proptest::option::weighted(
            0.4,
            (
                0u64..16,
                prop_oneof![0u32..40, 0u32..70_000, 131_060u32..131_080, 0u32..(1 << 29)],
                proptest::bool::weighted(0.1),
            ),
        ),
        usize::from(u),
    )
    .prop_map(|units| {
        let mut mask = Bits::new();
        let mut fields = Bits::new();
        for f in &units {
            mask.bit(f.is_some());
            if let Some((code, v, long)) = f {
                fields.push(*code, 4);
                if matches!(code, 0 | 5) {
                    continue;
                }
                let needed = 32 - v.leading_zeros() as usize;
                if *long && needed < 14 {
                    fields.varint_short(*v, needed + 1);
                } else {
                    fields.varint(*v);
                }
            }
        }
        mask.extend(&fields);
        mask
    })
}

/// Symbols from three sources: (0) a rows-form prefix and random bits; (1) a
/// valid rows-form header with flips, a cut or a tail; (2) raw rows with any
/// opcode and argument (and S = 1 sometimes).
fn symbols() -> impl Strategy<Value = (u8, Vec<u8>)> {
    let random = (
        1u8..=16,
        2u8..=32,
        proptest::collection::vec(any::<bool>(), 0..300),
    )
        .prop_map(|(u, s, bits)| {
            let mut b = prefix(u, s);
            for x in bits {
                b.bit(x);
            }
            (0u8, b.symbols())
        });
    let valid = (
        1u8..=4,
        1usize..=6,
        proptest::collection::vec(0usize..600, 0..3),
        0usize..3,
        proptest::collection::vec(0u8..32, 0..4),
    )
        .prop_flat_map(|(u, n, flips, how, tail)| {
            proptest::collection::vec(
                proptest::collection::vec(row_op(), usize::from(u)).prop_map(Row),
                n,
            )
            .prop_map(move |rows| {
                let h = rows_header(u, rows);
                let Ok(hb) = h.encode(&CardRows) else {
                    return (1u8, tail.clone());
                };
                let mut b = Bits::from_header(&hb);
                match how {
                    0 => {
                        for f in &flips {
                            let i = f % b.0.len();
                            b.0[i] = !b.0[i];
                        }
                    }
                    1 => {
                        let n = flips.first().copied().unwrap_or(0) % (b.0.len() + 1);
                        b.0.truncate(n);
                    }
                    _ => {}
                }
                let mut s = b.symbols();
                s.extend(tail.iter().copied());
                (1u8, s)
            })
        });
    let raw = (1u8..=4, 1u8..=5).prop_flat_map(|(u, s)| {
        proptest::collection::vec(raw_row(u), usize::from(s) - 1).prop_map(move |rows| {
            let mut b = prefix(u, s);
            for r in &rows {
                b.extend(r);
            }
            (2u8, b.symbols())
        })
    });
    prop_oneof![1 => random, 2 => valid, 2 => raw]
}

#[test]
fn m5_row_prop_decode_never_panics() {
    let pool = pool();
    let total = Cell::new(0);
    let accepted = Cell::new(0);
    let by_source = [Cell::new(0), Cell::new(0), Cell::new(0)];
    let table_ok = Cell::new(0);
    let table_refused = Cell::new(0);
    let writer_ok = Cell::new(0);
    let kinds = RefCell::new(BTreeSet::new());
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(SEED),
        ..Config::default()
    });
    let result = runner.run(
        &(symbols(), any::<prop::sample::Index>()),
        |((src, syms), pick)| {
            bump(&total);
            // A panic anywhere below fails the case (proptest catches it).
            match header::decode(&syms, &CardRows) {
                Ok(d) => {
                    bump(&accepted);
                    bump(&by_source[usize::from(src)]);
                    // Canonical: re-encodes to exactly the symbols it read.
                    let hb = d
                        .header
                        .encode(&CardRows)
                        .map_err(|e| TestCaseError::fail(e.to_string()))?;
                    prop_assert_eq!(hb.bit_len(), d.bit_len);
                    prop_assert_eq!(&hb.to_symbols()[..], &syms[..d.symbols]);
                    if let Some(ts) = pool.get(&d.header.units) {
                        let (w, axis) = &ts[pick.index(ts.len())];
                        match resolve(&d.header.table, d.header.slots, &w.units) {
                            Ok(rows) => {
                                bump(&table_ok);
                                prop_assert_eq!(rows.len() + 1, usize::from(d.header.slots));
                                if writer_table(w, *axis, rows).is_ok() {
                                    bump(&writer_ok);
                                }
                            }
                            Err(e) => {
                                bump(&table_refused);
                                kinds.borrow_mut().insert(kind(&e));
                            }
                        }
                    }
                }
                Err(e) => {
                    kinds.borrow_mut().insert(kind(&e));
                }
            }
            Ok(())
        },
    );
    result.unwrap();
    let (t, a) = (total.get(), accepted.get());
    let by: Vec<u32> = by_source.iter().map(Cell::get).collect();
    let kinds = kinds.into_inner();
    eprintln!(
        "decode fuzz: {t} cases, {a} accepted {by:?}, tables {} ok / {} refused, writer {} ok, kinds {kinds:?}",
        table_ok.get(),
        table_refused.get(),
        writer_ok.get()
    );
    assert_eq!(t, CASES, "every case ran");
    assert!(a * 10 >= t, "at least 10% accepted: {a}/{t}");
    assert!(t - a >= t / 4, "at least 25% refused");
    // Random bits after a prefix rarely end exactly on a row boundary with a
    // zero pad; that source is for the no-panic half, so no floor on it.
    assert!(by[1] >= 200 && by[2] >= 100, "accepted by source {by:?}");
    assert!(table_ok.get() >= 100, "tables resolved: {}", table_ok.get());
    assert!(
        table_refused.get() >= 100,
        "tables refused: {}",
        table_refused.get()
    );
    assert!(writer_ok.get() >= 20, "tables written: {}", writer_ok.get());
    for k in [
        "UnusedOpcode",
        "RowArgument",
        "NonMinimalVarint",
        "HeaderTruncated",
        "OpRefused",
    ] {
        assert!(kinds.contains(k), "{k} never reached: {kinds:?}");
    }
}

#[test]
fn m5_row_prop_roundtrip() {
    let total = Cell::new(0);
    let encoded = Cell::new(0);
    let refused = Cell::new(0);
    let opcodes = RefCell::new([0u32; 10]);
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(SEED ^ 1),
        ..Config::default()
    });
    let strat = (1u8..=16, prop_oneof![1usize..=6, 1usize..=31]).prop_flat_map(|(u, n)| {
        proptest::collection::vec(
            proptest::collection::vec(row_op(), usize::from(u)).prop_map(Row),
            n,
        )
        .prop_map(move |rows| (u, rows))
    });
    let result = runner.run(&strat, |(u, rows)| {
        bump(&total);
        let h = rows_header(u, rows.clone());
        match h.encode(&CardRows) {
            Ok(hb) => {
                bump(&encoded);
                let d = header::decode(&hb.to_symbols(), &CardRows)
                    .map_err(|e| TestCaseError::fail(format!("{e}: {h:?}")))?;
                prop_assert_eq!(&d.header, &h);
                prop_assert_eq!(d.bit_len, hb.bit_len());
                // The rows' bits are what row_bit_len says.
                let empty = rows_header(u, vec![Row::identity(usize::from(u))]);
                let base = empty.encode(&CardRows).unwrap().bit_len() - usize::from(u);
                let sum: usize = rows.iter().map(|r| row_bit_len(r, u).unwrap()).sum();
                prop_assert_eq!(hb.bit_len(), base + sum);
                let mut seen = opcodes.borrow_mut();
                for r in &rows {
                    for op in &r.0 {
                        if let Some(c) = op.opcode() {
                            seen[usize::from(c)] += 1;
                        }
                    }
                }
            }
            Err(e) => {
                bump(&refused);
                prop_assert!(
                    matches!(e, mr_codec::Error::RowArgument { .. }),
                    "only an argument out of range is refused: {e}"
                );
                prop_assert!(rows.iter().any(|r| row_bit_len(r, u).is_err()));
            }
        }
        Ok(())
    });
    result.unwrap();
    let seen = opcodes.into_inner();
    eprintln!(
        "roundtrip: {} cases, {} encoded, {} refused, opcodes {seen:?}",
        total.get(),
        encoded.get(),
        refused.get()
    );
    assert_eq!(total.get(), CASES);
    assert!(
        encoded.get() * 2 >= CASES,
        "at least 50% encoded: {}",
        encoded.get()
    );
    assert!(
        refused.get() * 20 >= CASES,
        "at least 5% refused: {}",
        refused.get()
    );
    assert!(
        seen.iter().all(|&n| n >= 20),
        "every opcode written: {seen:?}"
    );
}

#[test]
fn m5_row_prop_table_roundtrip() {
    let pool: Vec<Walk> = pool().into_values().flatten().map(|(w, _)| w).collect();
    let total = Cell::new(0);
    let written = Cell::new(0);
    let rows_form = Cell::new(0);
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(SEED ^ 2),
        ..Config::default()
    });
    let n = pool.len();
    let strat = (0..n, 0usize..=6).prop_flat_map(move |(i, k)| {
        // Rows of the chosen template's width.
        (Just(i), proptest::collection::vec(any::<u64>(), k))
    });
    let ops = proptest::collection::vec(sparse_op(), 16 * 6);
    let result = runner.run(&(strat, ops), |((i, seeds), ops)| {
        bump(&total);
        let w = &pool[i];
        let u = w.units.len();
        let rows: Vec<Row> = seeds
            .iter()
            .enumerate()
            .map(|(k, _)| Row(ops[k * u..(k + 1) * u].to_vec()))
            .collect();
        if let Ok((table, s)) = canonical_table(&w.units, rows.clone()) {
            bump(&written);
            if matches!(table, SlotTable::Rows(_)) {
                bump(&rows_form);
            }
            let h = Header {
                slots: s,
                table,
                ..rows_header(u as u8, vec![Row::identity(u)])
            };
            let hb = h
                .encode(&CardRows)
                .map_err(|e| TestCaseError::fail(format!("{e}: {h:?}")))?;
            let d = header::decode(&hb.to_symbols(), &CardRows)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            let got = resolve(&d.header.table, d.header.slots, &w.units)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(got, rows);
        }
        Ok(())
    });
    result.unwrap();
    eprintln!(
        "table roundtrip: {} cases, {} written ({} rows form)",
        total.get(),
        written.get(),
        rows_form.get()
    );
    assert_eq!(total.get(), CASES);
    assert!(
        written.get() * 10 >= CASES,
        "at least 10% written: {}",
        written.get()
    );
    assert!(
        rows_form.get() >= 100,
        "rows form written: {}",
        rows_form.get()
    );
}
