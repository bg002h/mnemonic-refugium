//! M7 property tests: over generated cards, the set id and the card digest
//! equal the independent oracle's (`m7_common`), the set id ignores exactly
//! the fields spec §3 leaves out of it, and the digest separates every
//! distinct card.
//!
//! The runs count what they exercised and assert floors, so a generator
//! regression that stops varying a field (or a decoder that refuses
//! everything) fails instead of passing vacuously. Seeds are fixed; a failing
//! case is persisted to `tests/m7_props.proptest-regressions` and replayed
//! first on the next run.

use crate::m7_common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use mr_codec::card::decode_string;
use mr_codec::corpus_m7 as c7;
use mr_codec::header::{AccountSeed, BundleEntry, Header, OwnMark, Purpose, SeatMap, SeatRound};
use mr_codec::identity::{self, CardDigest, SetId};
use mr_codec::rows::CardRows;
use mr_codec::{Error, Network, codex32};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 1_000;
const SEED: u64 = 0x6d72_3137_6964_656e;
const T: Network = Network::Testnet;

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

fn persistence() -> Option<Box<dyn proptest::test_runner::FailurePersistence>> {
    Some(Box::new(
        proptest::test_runner::FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/m7_props.proptest-regressions"
        )),
    ))
}

fn config(cases: u32, seed: u64) -> Config {
    Config {
        cases,
        source_file: Some(file!()),
        failure_persistence: persistence(),
        rng_seed: RngSeed::Fixed(seed),
        ..Config::default()
    }
}

/// The fields the set id leaves out, as generated.
#[derive(Debug, Clone)]
struct Outside {
    horizon: Option<u8>,
    marks: Option<Vec<(bool, bool)>>,
    seat_map: Option<(u8, u8)>,
    bundle: Vec<(u8, u32)>,
}

fn outside() -> impl Strategy<Value = Outside> {
    (
        prop::option::of(11u8..=31),
        prop::option::of(prop::collection::vec((any::<bool>(), any::<bool>()), 16)),
        prop::option::of((0u8..16, 0u8..16)),
        prop::collection::vec((0u8..3, any::<u32>()), 0..5),
    )
        .prop_map(|(horizon, marks, seat_map, bundle)| Outside {
            horizon,
            marks,
            seat_map,
            bundle,
        })
}

/// The owner-heir classic card with `o`'s fields; `None` when the header
/// rules refuse the combination (no mark set, the identity map, a repeated
/// entry), which the generator then skips.
fn build(o: &Outside) -> Option<Header> {
    let (mut h, _) = c7::owner_heir_classic();
    h.horizon = o.horizon;
    if let Some(m) = &o.marks {
        if !m.iter().any(|x| x.0) {
            return None;
        }
        h.own_wallet = Some(
            m.iter()
                .map(|&(mark, consent)| {
                    if mark {
                        OwnMark::Marked {
                            open_consent: consent,
                        }
                    } else {
                        OwnMark::Unmarked
                    }
                })
                .collect(),
        );
    }
    if let Some((a, b)) = o.seat_map {
        if (a, b) == (0, 1) {
            return None;
        }
        h.seat_map = SeatMap::Written(vec![a, b]);
    }
    if !o.bundle.is_empty() {
        let mut entries: Vec<BundleEntry> = Vec::new();
        for &(k, x) in &o.bundle {
            let e = match k {
                0 => BundleEntry::Card { set_id_prefix: x },
                1 => BundleEntry::Md1 {
                    policy_id_prefix: x,
                },
                _ => BundleEntry::Account {
                    seed: AccountSeed::Held,
                    purpose: Purpose::Bip84,
                    account: x >> 3,
                },
            };
            if entries.contains(&e) {
                return None;
            }
            entries.push(e);
        }
        // RA (spec 5a12acd "Entry order"): sorted, as the writer writes it.
        entries.sort_by_cached_key(|e| mr_codec::header::entry_bits(e).unwrap());
        h.bundle = Some(entries);
    }
    Some(h)
}

#[test]
fn m7_props_outside_fields() {
    let (base_h, p) = c7::owner_heir_classic();
    let base_id = identity::set_id(&base_h, &CardRows, &p).unwrap();
    let base_digest = decode_string(&c7::string(&base_h, &p), T).unwrap().digest();
    let decoded = Cell::new(0u32);
    let skipped = Cell::new(0u32);
    let with = [Cell::new(0u32), Cell::new(0), Cell::new(0), Cell::new(0)];
    let digests: RefCell<BTreeMap<CardDigest, String>> = RefCell::new(BTreeMap::new());
    digests
        .borrow_mut()
        .insert(base_digest, c7::string(&base_h, &p));
    let mut runner = TestRunner::new(config(CASES, SEED));
    runner
        .run(&outside(), |o| {
            let Some(h) = build(&o) else {
                bump(&skipped);
                return Ok(());
            };
            let s = c7::string(&h, &p);
            let c = match decode_string(&s, T) {
                Ok(c) => c,
                // A kind-0 entry equal to the card's own prefix (chance
                // 2^-32 per entry).
                Err(Error::BundleSelfReference { prefix, .. }) => {
                    prop_assert_eq!(prefix, base_id.prefix32());
                    return Ok(());
                }
                Err(e) => return Err(TestCaseError::fail(format!("{s}: {e}"))),
            };
            bump(&decoded);
            for (i, set) in [
                h.horizon.is_some(),
                h.own_wallet.is_some(),
                matches!(h.seat_map, SeatMap::Written(_)),
                h.bundle.is_some(),
            ]
            .into_iter()
            .enumerate()
            {
                if set {
                    bump(&with[i]);
                }
            }
            let syms = codex32::unwrap(&s).unwrap();
            let or = m7_common::oracle(&syms, c.payload.p.bit_len());
            prop_assert_eq!(c.set_id(), base_id);
            prop_assert_eq!(c.set_id().as_bytes().to_vec(), or.set_id.clone());
            prop_assert_eq!(c.digest().as_bytes().to_vec(), or.digest.clone());
            // Distinct cards, distinct digests.
            let mut d = digests.borrow_mut();
            match d.get(&c.digest()) {
                Some(prev) => prop_assert_eq!(prev, &s),
                None => {
                    d.insert(c.digest(), s);
                }
            }
            Ok(())
        })
        .unwrap();
    let n = decoded.get();
    assert!(n >= 500, "decoded {n}, skipped {}", skipped.get());
    for (i, c) in with.iter().enumerate() {
        assert!(c.get() >= 150, "field {i} set on {} cards", c.get());
    }
    assert!(digests.borrow().len() >= 400, "{}", digests.borrow().len());
}

#[test]
fn m7_props_rounds() {
    // The rounds field is in the set id: every rounds field gives the
    // oracle's set id, and distinct fields distinct ids.
    let strategy = prop::collection::btree_map(0u8..3, 1u32..(1 << 20), 1..=3);
    let ids: RefCell<BTreeMap<SetId, String>> = RefCell::new(BTreeMap::new());
    let decoded = Cell::new(0u32);
    let mut runner = TestRunner::new(config(400, SEED ^ 1));
    runner
        .run(&strategy, |m| {
            let rounds: Vec<SeatRound> = m
                .iter()
                .map(|(&seat, &round)| SeatRound { seat, round })
                .collect();
            let (h, p) = c7::three_seat(Some(&rounds));
            let s = c7::string(&h, &p);
            let c = decode_string(&s, T).map_err(|e| TestCaseError::fail(format!("{s}: {e}")))?;
            bump(&decoded);
            let or = m7_common::oracle(&codex32::unwrap(&s).unwrap(), c.payload.p.bit_len());
            prop_assert_eq!(c.set_id().as_bytes().to_vec(), or.set_id.clone());
            prop_assert_eq!(c.digest().as_bytes().to_vec(), or.digest.clone());
            let key = format!("{rounds:?}");
            let mut ids = ids.borrow_mut();
            match ids.get(&c.set_id()) {
                Some(prev) => prop_assert_eq!(prev, &key),
                None => {
                    ids.insert(c.set_id(), key);
                }
            }
            Ok(())
        })
        .unwrap();
    assert!(decoded.get() >= 350, "{}", decoded.get());
    assert!(ids.borrow().len() >= 300, "{}", ids.borrow().len());
}
