//! M8 property tests: chunk reassembly, decoding and `repair` never panic on
//! arbitrary chunk lists; every list they accept is the card the chunks were
//! cut from; and every card the chunk writer frames is the oracle's framing
//! and decodes back to its content in any order.
//!
//! The runs count what they exercised and assert floors, so a regression that
//! refuses everything (or accepts everything) fails instead of passing
//! vacuously. Seeds are fixed; a failing case is persisted to
//! `tests/m8_props.proptest-regressions` and replayed first on the next run.

use crate::m7_common;
use crate::m8_common;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use m8_common as o;
use md_codec::{Descriptor, OriginPath, PathDecl, PathDeclPaths};
use mr_codec::chunked::{check_set, decode_chunks, encode_card_chunked};
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m7 as c7;
use mr_codec::corpus_m8::{self as c8, ChunkInput};
use mr_codec::header::Header;
use mr_codec::identity::CardDigest;
use mr_codec::rows::CardRows;
use mr_codec::{Error, Network, repair};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 3_000;
const SEED: u64 = 0x6d72_3843_6875_6e6b;
const T: Network = Network::Testnet;

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

/// A refusal's kind, looking inside a per-string wrapper.
fn kind(e: &Error) -> String {
    let e = match e {
        Error::InString { error, .. } => error.as_ref(),
        e => e,
    };
    let s = format!("{e:?}");
    s.split(['(', ' ', '{']).next().unwrap_or("").to_owned()
}

fn persistence() -> Option<Box<dyn proptest::test_runner::FailurePersistence>> {
    Some(Box::new(
        proptest::test_runner::FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/m8_props.proptest-regressions"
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

/// A seed chunk set and its card's digest.
#[derive(Debug, Clone)]
struct SeedSet {
    chunks: Vec<String>,
    digest: CardDigest,
}

fn seeds() -> Vec<SeedSet> {
    let mut sets: Vec<Vec<String>> = Vec::new();
    let (hk, dk) = c8::keyed_owner_heir();
    let (hs, ds) = c8::keyed_sorted3();
    for count in [None, Some(5), Some(7), Some(8)] {
        // A count too small for a card's content is skipped; `None` always
        // frames.
        sets.extend(encode_card_chunked(&hk, &dk, T, count).ok());
        sets.extend(encode_card_chunked(&hs, &ds, T, count).ok());
    }
    // RA (spec 5a12acd §9 Q11): only the canonical count writes, so each
    // card gives one set.
    assert!(sets.len() >= 2, "seed sets framed: {}", sets.len());
    // RA: more cards at their one count, in place of the extra counts the
    // canonical-count rule removed (a padding of each length 0 … 7).
    for pad in 0..8 {
        let (h, d) = c8::card_with_pad(pad);
        sets.extend(encode_card_chunked(&h, &d, T, None).ok());
    }
    let (h0, p0) = c7::owner_heir_classic();
    let content = mr_codec::chunked::content(&h0.encode(&CardRows).unwrap(), &p0);
    for count in [2, 3] {
        sets.push(mr_codec::chunked::frame(&content, Some(count)).unwrap());
    }
    for v in c8::vectors() {
        if let ChunkInput::Chunks(c) | ChunkInput::Pair { chunks: c, .. } = v.input {
            sets.push(c);
        }
    }
    sets.into_iter()
        .filter_map(|chunks| {
            let digest = decode_chunks(&chunks, T).ok()?.digest();
            Some(SeedSet { chunks, digest })
        })
        .collect()
}

/// One operation on a chunk list.
#[derive(Debug, Clone)]
enum Op {
    /// Reorder by sort keys.
    Shuffle(Vec<u16>),
    /// Remove one chunk.
    Drop(prop::sample::Index),
    /// Repeat one chunk.
    Duplicate(prop::sample::Index),
    /// XOR one data symbol, checksum unchanged (a substitution).
    Corrupt(prop::sample::Index, prop::sample::Index, u8),
    /// XOR one data symbol and recompute the checksum (reaches the framing).
    Rewrite(prop::sample::Index, prop::sample::Index, u8),
    /// Set one header field of one chunk, checksum recomputed.
    Restamp(prop::sample::Index, u8, u32),
    /// Put a chunk of another seed set at a position.
    MixIn(
        prop::sample::Index,
        prop::sample::Index,
        prop::sample::Index,
    ),
    /// Cut the last `k` characters of one chunk.
    Truncate(prop::sample::Index, u8),
    /// Upper-case one chunk.
    Upper(prop::sample::Index),
}

impl Op {
    fn name(&self) -> &'static str {
        match self {
            Op::Shuffle(_) => "shuffle",
            Op::Drop(_) => "drop",
            Op::Duplicate(_) => "duplicate",
            Op::Corrupt(..) => "corrupt",
            Op::Rewrite(..) => "rewrite",
            Op::Restamp(..) => "restamp",
            Op::MixIn(..) => "mix",
            Op::Truncate(..) => "truncate",
            Op::Upper(_) => "upper",
        }
    }
}

fn idx() -> impl Strategy<Value = prop::sample::Index> {
    any::<prop::sample::Index>()
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => prop::collection::vec(any::<u16>(), 1..=8).prop_map(Op::Shuffle),
        2 => idx().prop_map(Op::Drop),
        2 => idx().prop_map(Op::Duplicate),
        3 => (idx(), idx(), 1u8..32).prop_map(|(a, b, m)| Op::Corrupt(a, b, m)),
        2 => (idx(), idx(), 1u8..32).prop_map(|(a, b, m)| Op::Rewrite(a, b, m)),
        3 => (idx(), 0u8..5, any::<u32>()).prop_map(|(a, f, v)| Op::Restamp(a, f, v)),
        2 => (idx(), idx(), idx()).prop_map(|(a, b, c)| Op::MixIn(a, b, c)),
        1 => (idx(), 1u8..20).prop_map(|(a, k)| Op::Truncate(a, k)),
        1 => idx().prop_map(Op::Upper),
    ]
}

/// A chunk string's data symbols rewritten by `f`, checksum recomputed by
/// the oracle.
fn rewrite(s: &str, f: impl FnOnce(&mut Vec<bool>)) -> String {
    let Some(data) = o::unwrap(s) else {
        return s.to_owned();
    };
    let mut b = o::symbols_bits(&data);
    f(&mut b);
    o::wrap(&o::bits_symbols(&b))
}

fn apply(list: &mut Vec<String>, op: &Op, seeds: &[SeedSet]) {
    let n = list.len();
    match op {
        Op::Shuffle(keys) => {
            let mut keyed: Vec<(u16, String)> = list
                .drain(..)
                .enumerate()
                .map(|(i, s)| (keys[i % keys.len()].wrapping_add(i as u16), s))
                .collect();
            keyed.sort_by_key(|(k, _)| *k);
            list.extend(keyed.into_iter().map(|(_, s)| s));
        }
        Op::Drop(i) if n > 0 => {
            list.remove(i.index(n));
        }
        Op::Duplicate(i) if n > 0 => {
            let c = list[i.index(n)].clone();
            list.push(c);
        }
        Op::Corrupt(i, at, m) if n > 0 => {
            let s = &mut list[i.index(n)];
            let mut c: Vec<u8> = s.bytes().collect();
            if c.len() > 3 {
                let k = 3 + at.index(c.len() - 3);
                if let Some(v) = o::ALPHABET
                    .iter()
                    .position(|&a| a == c[k].to_ascii_lowercase())
                {
                    c[k] = o::ALPHABET[(v ^ usize::from(*m)) & 31];
                    *s = String::from_utf8(c).unwrap().to_ascii_lowercase();
                }
            }
        }
        Op::Rewrite(i, at, m) if n > 0 => {
            let k = i.index(n);
            list[k] = rewrite(&list[k], |b| {
                let sym = at.index(b.len() / 5);
                for bit in 0..5 {
                    if (m >> (4 - bit)) & 1 == 1 {
                        b[sym * 5 + bit] ^= true;
                    }
                }
            });
        }
        Op::Restamp(i, field, v) if n > 0 => {
            let k = i.index(n);
            list[k] = rewrite(&list[k], |b| {
                // (offset, width) of version, flag, set id, count − 1, index.
                let (at, w) = [(0, 4), (4, 1), (5, 20), (25, 6), (31, 6)][usize::from(*field)];
                if b.len() >= at + w {
                    let small = [0u32, 1, 2, 3][(*v as usize) % 4];
                    let val = if v & 4 == 0 { small } else { *v };
                    for j in 0..w {
                        b[at + j] = (val >> (w - 1 - j)) & 1 == 1;
                    }
                }
            });
        }
        Op::MixIn(s, c, at) => {
            let other = &seeds[s.index(seeds.len())].chunks;
            let chunk = other[c.index(other.len())].clone();
            if n > 0 {
                list[at.index(n)] = chunk;
            } else {
                list.push(chunk);
            }
        }
        Op::Truncate(i, k) if n > 0 => {
            let s = &mut list[i.index(n)];
            let keep = s.len().saturating_sub(usize::from(*k));
            s.truncate(keep);
        }
        Op::Upper(i) if n > 0 => {
            let s = &mut list[i.index(n)];
            *s = s.to_ascii_uppercase();
        }
        _ => {}
    }
}

#[test]
fn m8_chunk_prop_reassembly_never_panics() {
    let seeds = seeds();
    assert!(seeds.len() >= 12, "seed sets: {}", seeds.len());
    let total = Cell::new(0);
    let accepted = Cell::new(0);
    let accepted_changed = Cell::new(0);
    let repaired = Cell::new(0);
    let ops_seen: RefCell<BTreeMap<&'static str, u32>> = RefCell::new(BTreeMap::new());
    let kinds = RefCell::new(BTreeSet::new());
    let strategy = (idx(), prop::collection::vec(op(), 1..=3));
    let mut runner = TestRunner::new(config(CASES, SEED));
    let result = runner.run(&strategy, |(seed, ops)| {
        bump(&total);
        let s = &seeds[seed.index(seeds.len())];
        let mut list = s.chunks.clone();
        for op in &ops {
            *ops_seen.borrow_mut().entry(op.name()).or_default() += 1;
            apply(&mut list, op, &seeds);
        }
        // Nothing below may panic (proptest catches a panic as a failure).
        let _ = check_set(&list);
        match decode_chunks(&list, T) {
            Ok(c) => {
                bump(&accepted);
                if list != s.chunks {
                    bump(&accepted_changed);
                }
                // Whatever was done, an accepted set is the seed's card:
                // the chunk-set id ties the chunks to their content.
                prop_assert_eq!(c.digest(), s.digest);
            }
            Err(e) => {
                kinds.borrow_mut().insert(kind(&e));
            }
        }
        match repair::repair_card(&list) {
            Ok(r) => {
                if r.corrected() {
                    bump(&repaired);
                    // A repaired set is a set of the seed's card, or (when
                    // one string is left) a string repair does not read, or
                    // (errata E105) chunks of an incomplete set, corrected
                    // chunk by chunk and not read as a card.
                    // Strings of a version this release does not read are
                    // printed and are no set.
                    if r.refused.is_some() {
                        prop_assert!(decode_chunks(&r.strings, T).is_err());
                    } else if r.strings.len() >= 2 && !r.incomplete() {
                        let c = decode_chunks(&r.strings, T)
                            .map_err(|e| TestCaseError::fail(format!("{e}")))?;
                        prop_assert_eq!(c.digest(), s.digest);
                    }
                }
            }
            Err(e) => {
                kinds.borrow_mut().insert(kind(&e));
            }
        }
        Ok(())
    });
    result.unwrap();
    let kinds = kinds.into_inner();
    let ops_seen = ops_seen.into_inner();
    let (t, a) = (total.get(), accepted.get());
    eprintln!(
        "chunk fuzz: {t} cases, {a} accepted ({} changed), {} repaired, ops {ops_seen:?}, {} kinds {kinds:?}",
        accepted_changed.get(),
        repaired.get(),
        kinds.len()
    );
    assert_eq!(t, CASES, "every case ran");
    assert!(a >= 150, "at least 150 accepted: {a}");
    assert!(
        accepted_changed.get() >= 100,
        "shuffled or re-cased sets accepted"
    );
    assert!(t - a >= t / 2, "at least half refused: {a}/{t}");
    assert!(repaired.get() >= 100, "sets repaired: {}", repaired.get());
    for (name, n) in &ops_seen {
        assert!(*n >= 150, "op {name} ran {n} times");
    }
    assert_eq!(ops_seen.len(), 9, "every op ran: {ops_seen:?}");
    for k in [
        "ChecksumInvalid",
        "ChunkSetIdMismatch",
        "ChunkSetIdContent",
        "ChunkCountMismatch",
        "ChunkDuplicate",
        "ChunkMissing",
        "UnknownVersion",
        "ChunkFlagClear",
        "ChunkIndexOutOfRange",
        "ChunkSetTooSmall",
        "Uncorrectable",
    ] {
        assert!(kinds.contains(k), "{k} never reached: {kinds:?}");
    }
    assert!(kinds.len() >= 15, "refusal kinds: {kinds:?}");
}

// ---- round trip ------------------------------------------------------------------

/// The templates the round trip draws from, with an axis each can carry.
fn templates() -> Vec<(&'static str, mr_codec::eval::EpochAxis)> {
    vec![
        (c6::OWNER_HEIR, c6::HEIGHT),
        (c6::SORTED3, c6::NO_AXIS),
        (c6::MULTI3, c6::NO_AXIS),
        (c6::IDENTITY4, c6::HEIGHT),
        (c6::NESTED, c6::NO_AXIS),
        (c6::OLDER_HEIR, c6::NO_AXIS),
    ]
}

/// md-codec's P of `d` (path declaration emptied under the convention).
fn md_codec_p(d: &Descriptor, convention: bool) -> Vec<bool> {
    let mut d = d.clone();
    if convention {
        d.path_decl = PathDecl {
            n: d.n,
            paths: PathDeclPaths::Shared(OriginPath {
                components: Vec::new(),
            }),
        };
    }
    let (bytes, n) = md_codec::encode_payload_unadmitted(&d).unwrap();
    o::bytes_bits(&bytes)[..n].to_vec()
}

fn card(template: usize, keyed: bool, convention: bool) -> (Header, Descriptor) {
    let (text, axis) = templates()[template];
    let base = if keyed {
        c6::keyed(text)
    } else {
        c6::keyless(text)
    };
    let d = if convention {
        c6::conv(&base, None, T)
    } else {
        c6::with_decl(&base, c6::bip48_paths(base.n))
    };
    (c6::header(&d, axis, c6::none().0, 1, convention), d)
}

#[test]
fn m8_chunk_prop_round_trip() {
    let n = templates().len();
    let total = Cell::new(0);
    let over_two = Cell::new(0);
    let noncanonical = Cell::new(0);
    let with_single = Cell::new(0);
    let chunked_only = Cell::new(0);
    let strategy = (
        0..n,
        any::<bool>(),
        any::<bool>(),
        // RA: a count above the canonical one is refused, so most cases
        // take the canonical count (extra 0) and a quarter test the refusal.
        prop_oneof![3 => Just(0usize), 1 => 1usize..4],
        prop::collection::vec(any::<u16>(), 8),
    );
    let mut runner = TestRunner::new(config(400, SEED ^ 1));
    let result = runner.run(&strategy, |(t, keyed, convention, extra, keys)| {
        bump(&total);
        let (h, d) = card(t, keyed, convention);
        let hbits: Vec<bool> = {
            let hb = h.encode(&CardRows).unwrap();
            (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect()
        };
        let content = o::content(&hbits, &md_codec_p(&d, convention));
        let count = o::min_count(content.len()) + extra;
        let Some(_) = o::sizes(content.len(), count) else {
            // The writer refuses what the oracle cannot slice.
            prop_assert!(encode_card_chunked(&h, &d, T, Some(count)).is_err());
            return Ok(());
        };
        if extra > 0 {
            // RA (spec 5a12acd §9 Q11): any count but max(2, ⌈len / 45⌉) is
            // refused, by the writer and at decode.
            bump(&noncanonical);
            let w = encode_card_chunked(&h, &d, T, Some(count));
            prop_assert!(
                matches!(w, Err(Error::ChunkSizes { .. })),
                "writer at {}: {:?}",
                count,
                w
            );
            let r = decode_chunks(&o::frame(&content, count), T).map(|c| c.digest());
            prop_assert!(
                matches!(r, Err(Error::ChunkSizes { .. })),
                "decode at {}: {:?}",
                count,
                r
            );
            return Ok(());
        }
        if count > 2 {
            bump(&over_two);
        }
        let mine = encode_card_chunked(&h, &d, T, Some(count))
            .map_err(|e| TestCaseError::fail(format!("{e}")))?;
        // The writer's framing is the oracle's.
        prop_assert_eq!(&mine, &o::frame(&content, count));
        // Any order decodes back to the content.
        let mut order: Vec<(u16, String)> = mine
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, s)| (keys[i % keys.len()].wrapping_add(i as u16), s))
            .collect();
        order.sort_by_key(|(k, _)| *k);
        let shuffled: Vec<String> = order.into_iter().map(|(_, s)| s).collect();
        let c = decode_chunks(&shuffled, T).map_err(|e| TestCaseError::fail(format!("{e}")))?;
        prop_assert_eq!(&c.header, &h.canonical());
        prop_assert_eq!(c.descriptor(), &d);
        // One digest in either form, equal to M7's oracle.
        let syms = o::bits_symbols(&o::bytes_bits(&content));
        let or = m7_common::oracle(&syms, c.payload.p.bit_len());
        prop_assert_eq!(c.digest().as_bytes().to_vec(), or.digest);
        prop_assert_eq!(c.set_id().as_bytes().to_vec(), or.set_id);
        match mr_codec::card::encode_card(&h, &d, T) {
            Ok(s) => {
                bump(&with_single);
                let single = mr_codec::card::decode_string(&s, T).unwrap();
                prop_assert_eq!(single.digest(), c.digest());
                prop_assert_eq!(single.set_id(), c.set_id());
            }
            Err(Error::TooManyDataSymbols(_)) => bump(&chunked_only),
            Err(e) => return Err(TestCaseError::fail(format!("{e}"))),
        }
        Ok(())
    });
    result.unwrap();
    eprintln!(
        "round trip: {} cases, {} over 2 chunks, {} with a single form, {} chunked only, {} non-canonical counts refused",
        total.get(),
        over_two.get(),
        with_single.get(),
        chunked_only.get(),
        noncanonical.get()
    );
    assert_eq!(total.get(), 400);
    assert!(over_two.get() >= 100, "{}", over_two.get());
    assert!(with_single.get() >= 50, "{}", with_single.get());
    assert!(chunked_only.get() >= 50, "{}", chunked_only.get());
    assert!(noncanonical.get() >= 50, "{}", noncanonical.get());
}
