//! M4 property tests: the header decoder never panics on arbitrary symbols,
//! every header it accepts re-encodes to exactly the bits it read (the
//! canonical form is a bijection), and every header the writer accepts
//! decodes back to itself.
//!
//! The runs count what they exercised and assert floors, so a regression that
//! refuses everything (or accepts everything) fails instead of passing
//! vacuously (the M3 review's m6 lesson).

use crate::m4_common;

use std::cell::Cell;
use std::collections::BTreeSet;

use m4_common::*;
use mr_codec::eval::{EpochAxis, Op, Row};
use mr_codec::header::{
    AccountSeed, BundleEntry, Child, ChildLength, Header, OwnMark, Purpose, SeatMap, SeatRound,
    SlotTable,
};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 4_000;

/// A fixed seed, so every run (and its floors) is reproducible (M4 review
/// n-3); a failing case is also persisted to `m4_props.proptest-regressions`
/// by proptest's default file persistence, as M3's are.
const SEED: u64 = 0x6d72_3134_6864_7231;

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

/// Symbols from four sources: uniformly random; a valid version and flag
/// prefix followed by random symbols; a valid header with bit flips, a cut or
/// an extension; and raw encodings the writer cannot produce (a written
/// identity map, unsorted rounds, a round overflow; M4 review n-2).
fn symbols() -> impl Strategy<Value = (u8, Vec<u8>)> {
    prop_oneof![
        (0u8..3, 1u64..=16, 0u64..31, 16_777_216u32..(1 << 29)).prop_map(|(k, m, seat, round)| {
            let raw = match k {
                0 => Raw {
                    seat_map: Some((0..m).collect()),
                    ..Raw::default()
                },
                1 => Raw {
                    convention: true,
                    rounds: Some(vec![(seat + 1, vbits(1)), (seat, vbits(1))]),
                    ..Raw::default()
                },
                _ => Raw {
                    convention: true,
                    rounds: Some(vec![(seat, vbits(round))]),
                    ..Raw::default()
                },
            };
            (3u8, raw.symbols())
        }),
        proptest::collection::vec(0u8..32, 0..40).prop_map(|s| (0u8, s)),
        (0u64..1 << 12, proptest::collection::vec(0u8..32, 0..40)).prop_map(|(flags, rest)| {
            let mut b = Bits::new();
            b.push(
                u64::from(mr_codec::layout::VERSION),
                mr_codec::layout::VERSION_BITS as usize,
            );
            b.push(0, 1);
            // The successor flag (flag 5, value bit 6) clear.
            b.push(flags & !(1 << 6), 12);
            let mut s = b.symbols();
            s.extend(rest);
            (1u8, s)
        }),
        (
            header(),
            proptest::collection::vec(0usize..400, 0..3),
            0usize..3,
            proptest::collection::vec(0u8..32, 0..6)
        )
            .prop_map(|(h, flips, how, tail)| {
                let Ok(hb) = h.encode(&MaskRows) else {
                    return (2u8, tail);
                };
                let mut b = Bits::from_header(&hb);
                match how {
                    0 => {
                        for f in flips {
                            if !b.0.is_empty() {
                                let i = f % b.0.len();
                                b.0[i] = !b.0[i];
                            }
                        }
                    }
                    1 => {
                        let n = flips.first().copied().unwrap_or(0) % (b.0.len() + 1);
                        b.0.truncate(n);
                    }
                    _ => {}
                }
                let mut s = b.symbols();
                s.extend(tail);
                (2u8, s)
            },),
    ]
}

fn axis() -> impl Strategy<Value = EpochAxis> {
    (
        proptest::option::of(1u32..(1 << 29)),
        proptest::option::of(1u32..=u32::MAX),
        proptest::option::of(1u32..=499_999_999),
        proptest::option::of(500_000_000u32..=0x7FFF_FFFF),
    )
        .prop_map(|(db, ds, ah, at)| EpochAxis {
            delta_height: db,
            delta_time: ds,
            anchor_height: ah,
            anchor_time: at,
        })
}

fn entry() -> impl Strategy<Value = BundleEntry> {
    let purpose = prop_oneof![
        Just(Purpose::Bip44),
        Just(Purpose::Bip49),
        Just(Purpose::Bip84),
        Just(Purpose::Bip86)
    ];
    let child = (any::<bool>(), 0u8..16, 0u8..16).prop_map(|(l, index, child_letter)| Child {
        length: if l {
            ChildLength::Words24
        } else {
            ChildLength::Words12
        },
        index,
        child_letter,
    });
    let seed = prop_oneof![
        1 => Just(AccountSeed::Held),
        2 => (0u8..16, proptest::option::of(child)).prop_map(|(letter, child)| AccountSeed::Letter { letter, child }),
    ];
    prop_oneof![
        (0u32..4).prop_map(|p| BundleEntry::Card { set_id_prefix: p }),
        any::<u32>().prop_map(|p| BundleEntry::Md1 {
            policy_id_prefix: p
        }),
        (seed, purpose, prop_oneof![0u32..3, 0u32..(1 << 29)]).prop_map(
            |(seed, purpose, account)| {
                BundleEntry::Account {
                    seed,
                    purpose,
                    account,
                }
            }
        ),
    ]
}

/// Makes a bundle list valid: repeats dropped, a child whose letter is its
/// parent's given another letter, every child entry after the first dropped.
fn fix_bundle(entries: Vec<BundleEntry>) -> Vec<BundleEntry> {
    let mut out: Vec<BundleEntry> = Vec::new();
    for mut e in entries {
        if let BundleEntry::Account {
            seed:
                AccountSeed::Letter {
                    letter,
                    child: Some(c),
                },
            ..
        } = &mut e
        {
            if c.child_letter == *letter {
                c.child_letter = (*letter + 1) % 16;
            }
        }
        let is_child = |x: &BundleEntry| {
            matches!(
                x,
                BundleEntry::Account {
                    seed: AccountSeed::Letter { child: Some(_), .. },
                    ..
                }
            )
        };
        if out.contains(&e) || (is_child(&e) && out.iter().any(is_child)) {
            continue;
        }
        out.push(e);
    }
    // RA (spec 5a12acd "Entry order"): the list sorted by encoded bits, as
    // the writer writes it, so a round trip compares equal lists and a
    // property run never meets the order refusal by accident.
    out.sort_by_cached_key(|e| mr_codec::header::entry_bits(e).unwrap());
    out
}

/// Valid headers: every field over its valid range.
fn valid_header() -> impl Strategy<Value = Header> {
    (1u8..=16, 1u8..=32).prop_flat_map(|(units, slots)| {
        let rows = usize::from(slots) - 1;
        let row = proptest::collection::vec(
            prop_oneof![Just(Op::Keep), Just(Op::Off)],
            usize::from(units),
        )
        .prop_map(Row);
        let table = prop_oneof![
            (0u8..2).prop_map(SlotTable::Preset),
            proptest::collection::vec(row, rows..=rows).prop_map(SlotTable::Rows),
        ];
        let mark = prop_oneof![
            Just(OwnMark::Unmarked),
            any::<bool>().prop_map(|open_consent| OwnMark::Marked { open_consent }),
        ];
        let own =
            proptest::option::of(proptest::collection::vec(mark, rows..=rows)).prop_map(move |o| {
                o.filter(|_| rows > 0).map(|mut m| {
                    if m.iter().all(|x| *x == OwnMark::Unmarked) {
                        m[0] = OwnMark::Marked { open_consent: true };
                    }
                    m
                })
            });
        let seat_map = prop_oneof![
            Just(SeatMap::Identity),
            proptest::collection::vec(0u8..16, 1..=32).prop_map(SeatMap::from_letters),
        ];
        let bundle =
            proptest::option::of(proptest::collection::vec(entry(), 1..=16).prop_map(fix_bundle));
        let rounds = proptest::option::of(
            proptest::collection::btree_map(0u8..32, prop_oneof![1u32..5, 1u32..(1 << 24)], 1..=6)
                .prop_map(|m| {
                    m.into_iter()
                        .map(|(seat, round)| SeatRound { seat, round })
                        .collect::<Vec<_>>()
                }),
        );
        (
            axis(),
            proptest::option::of(11u8..=31),
            table,
            own,
            seat_map,
            bundle,
            any::<bool>(),
            rounds,
        )
            .prop_map(
                move |(
                    axis,
                    horizon,
                    table,
                    own_wallet,
                    seat_map,
                    bundle,
                    path_convention,
                    rounds,
                )| Header {
                    axis,
                    horizon,
                    units,
                    slots,
                    table,
                    own_wallet,
                    seat_map,
                    // The rounds flag needs the convention flag.
                    path_convention: path_convention || rounds.is_some(),
                    bundle,
                    rounds,
                    more_shapes: Vec::new(),
                    room: 0,
                    link: None,
                    shape0_mapping: None,
                },
            )
    })
}

/// One corruption the writer must refuse (and decode would refuse).
fn corrupt(mut h: Header, k: u8) -> Header {
    match k {
        0 => h.units = 17,
        1 => h.slots = 33,
        2 => h.horizon = Some(10),
        3 => h.axis.delta_height = Some(0),
        4 => h.axis.anchor_time = Some(100),
        5 => h.axis.anchor_height = Some(500_000_000),
        6 => {
            h.slots = 3;
            h.table = SlotTable::Preset(0);
            h.own_wallet = Some(vec![OwnMark::Unmarked; 2]);
        }
        7 => {
            h.path_convention = false;
            h.rounds = Some(vec![SeatRound { seat: 0, round: 1 }]);
        }
        8 => {
            h.path_convention = true;
            h.rounds = Some(vec![
                SeatRound { seat: 4, round: 1 },
                SeatRound { seat: 2, round: 1 },
            ]);
        }
        9 => {
            h.path_convention = true;
            h.rounds = Some(vec![SeatRound {
                seat: 0,
                round: 1 << 24,
            }]);
        }
        10 => h.bundle = Some(vec![BundleEntry::Card { set_id_prefix: 1 }; 2]),
        11 => h.seat_map = SeatMap::Written(vec![16]),
        12 => h.table = SlotTable::Preset(3),
        _ => h.bundle = Some(Vec::new()),
    }
    h
}

/// Headers, valid and not: a valid header, corrupted one time in three.
fn header() -> impl Strategy<Value = Header> {
    (valid_header(), proptest::option::weighted(0.33, 0u8..14)).prop_map(|(h, k)| match k {
        Some(k) => corrupt(h, k),
        None => h,
    })
}

#[test]
fn m4_hdr_prop_decode_never_panics() {
    let total = Cell::new(0);
    let accepted = Cell::new(0);
    let accepted_by_source = [Cell::new(0), Cell::new(0), Cell::new(0), Cell::new(0)];
    let refusals = std::cell::RefCell::new(BTreeSet::new());
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        rng_seed: RngSeed::Fixed(SEED),
        ..Config::default()
    });
    let result = runner.run(&symbols(), |(source, syms)| {
        bump(&total);
        // A panic inside decode fails the case (proptest catches it).
        match dec(&syms) {
            Ok(d) => {
                bump(&accepted);
                bump(&accepted_by_source[usize::from(source)]);
                prop_assert!(d.symbols <= syms.len());
                prop_assert_eq!(d.symbols, d.bit_len.div_ceil(5));
                // Canonical: the decoded header re-encodes to exactly the
                // symbols it was read from.
                let hb = d
                    .header
                    .encode(&MaskRows)
                    .map_err(|e| TestCaseError::fail(e.to_string()))?;
                prop_assert_eq!(hb.bit_len(), d.bit_len);
                prop_assert_eq!(&hb.to_symbols()[..], &syms[..d.symbols]);
            }
            Err(e) => {
                let s = format!("{e:?}");
                let kind = s.split(['(', ' ', '{']).next().unwrap_or("").to_owned();
                refusals.borrow_mut().insert(kind);
            }
        }
        Ok(())
    });
    result.unwrap();
    let (t, a) = (total.get(), accepted.get());
    let by: Vec<u32> = accepted_by_source.iter().map(Cell::get).collect();
    let kinds = refusals.into_inner();
    eprintln!("decode fuzz: {t} cases, {a} accepted {by:?}, refusal kinds {kinds:?}");
    assert_eq!(t, CASES, "every case ran");
    // Floors: the run exercised both outcomes, valid headers from the
    // encoder source, and many distinct refusals.
    assert!(a * 20 >= t, "at least 5% accepted: {a}/{t}");
    assert!(by[2] >= 150, "accepted by source {by:?}");
    assert!(t - a >= t / 4, "at least 25% refused");
    assert!(kinds.len() >= 12, "distinct refusal kinds: {kinds:?}");
    for k in ["WrittenIdentityMap", "RoundsUnsorted", "RoundOverflow"] {
        assert!(kinds.contains(k), "{k} never reached: {kinds:?}");
    }
    assert_eq!(by[3], 0, "the raw source writes only refused encodings");
}

#[test]
fn m4_hdr_prop_roundtrip() {
    let total = Cell::new(0);
    let encoded = Cell::new(0);
    let refused_enc = Cell::new(0);
    let rich = Cell::new(0);
    let mut runner = TestRunner::new(Config {
        cases: CASES,
        source_file: Some(file!()),
        rng_seed: RngSeed::Fixed(SEED),
        ..Config::default()
    });
    let result = runner.run(&header(), |h| {
        bump(&total);
        match h.encode(&MaskRows) {
            Ok(hb) => {
                bump(&encoded);
                let mut f = h.card_flags().to_vec();
                f.extend(h.shape_flags(0).expect("shape 0"));
                if f.iter().filter(|&&b| b).count() >= 5 {
                    bump(&rich);
                }
                let d = dec(&hb.to_symbols())
                    .map_err(|e| TestCaseError::fail(format!("{e}: {h:?}")))?;
                prop_assert_eq!(d.header, h.canonical());
                prop_assert_eq!(d.bit_len, hb.bit_len());
            }
            Err(_) => bump(&refused_enc),
        }
        Ok(())
    });
    result.unwrap();
    eprintln!(
        "roundtrip: {} cases, {} encoded ({} with 5+ flags), {} refused",
        total.get(),
        encoded.get(),
        rich.get(),
        refused_enc.get()
    );
    assert_eq!(total.get(), CASES);
    assert!(
        encoded.get() * 5 >= CASES,
        "at least 20% encodable: {}",
        encoded.get()
    );
    assert!(
        rich.get() >= 100,
        "headers with many fields: {}",
        rich.get()
    );
    assert!(
        refused_enc.get() * 10 >= CASES,
        "at least 10% refused: {}",
        refused_enc.get()
    );
}
