//! M6 property tests: the card checklist never panics on arbitrary input,
//! every single-string card it accepts re-encodes (through `encode_card`) to
//! exactly the string it read, and every card the writer builds from
//! generated content decodes back to that content.
//!
//! The runs count what they exercised and assert floors, so a regression that
//! refuses everything (or accepts everything) fails instead of passing
//! vacuously. Seeds are fixed; a failing case is persisted to
//! `tests/m6_props.proptest-regressions` ([`persistence`]) and replayed first
//! on the next run.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use mr_codec::Network;
use mr_codec::card::{self, BitRun, PayloadForm, decode_card_bits, decode_string, encode_card};
use mr_codec::codex32;
use mr_codec::corpus_m6::{self as c6, CardInput};
use mr_codec::eval::EpochAxis;
use mr_codec::header::{SeatMap, SeatRound};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};

const CASES: u32 = 3_000;
const SEED: u64 = 0x6d72_3136_6361_7264;
const T: Network = Network::Testnet;

fn bump(c: &Cell<u32>) {
    c.set(c.get() + 1);
}

fn kind(e: &mr_codec::Error) -> String {
    let s = format!("{e:?}");
    s.split(['(', ' ', '{']).next().unwrap_or("").to_owned()
}

/// Failures persist beside this file (see `m5_props.rs` for why the path is
/// named).
fn persistence() -> Option<Box<dyn proptest::test_runner::FailurePersistence>> {
    Some(Box::new(
        proptest::test_runner::FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/m6_props.proptest-regressions"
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

/// A seed card's data symbols, its form and the network it decodes on. A
/// chunked card's symbols are its content (M8: the bits its chunks
/// reassemble to) zero-filled to a symbol, and are read back cut to whole
/// bytes ([`chunked_bits`]).
#[derive(Debug, Clone)]
struct SeedCard {
    symbols: Vec<u8>,
    form: PayloadForm,
    network: Network,
}

/// Every M6 vector that decodes, as data symbols.
fn seeds() -> Vec<SeedCard> {
    let mut out = Vec::new();
    for v in c6::vectors() {
        let network = v.networks[0];
        match v.input {
            CardInput::String(s) => {
                if decode_string(&s, network).is_ok() {
                    out.push(SeedCard {
                        symbols: codex32::unwrap(&s).unwrap(),
                        form: PayloadForm::Single,
                        network,
                    });
                }
            }
            CardInput::Chunks(cs) => {
                if mr_codec::chunked::decode_chunks(&cs, network).is_ok() {
                    let content = mr_codec::chunked::check_set(&cs)
                        .unwrap()
                        .content_run()
                        .unwrap();
                    out.push(SeedCard {
                        symbols: content.to_symbols(),
                        form: PayloadForm::Chunked,
                        network,
                    });
                }
            }
        }
    }
    // Plus a card per pool template, with and without the path convention.
    for (text, axis) in templates() {
        let kl = c6::keyless(text);
        for convention in [false, true] {
            let (table, slots) = c6::none();
            let h = c6::header(&kl, axis, table, slots, convention);
            let d = if convention {
                c6::conv(&kl, None, T)
            } else {
                c6::with_decl(&kl, c6::bip48_paths(kl.n))
            };
            let s = encode_card(&h, &d, T).unwrap();
            out.push(SeedCard {
                symbols: codex32::unwrap(&s).unwrap(),
                form: PayloadForm::Single,
                network: T,
            });
        }
    }
    out
}

/// A mutation of a seed card's symbols.
#[derive(Debug, Clone)]
enum Mutation {
    /// Flip bit `bit` of symbol `at`.
    Flip { at: prop::sample::Index, bit: u8 },
    /// Two flips.
    Flip2 {
        a: prop::sample::Index,
        b: prop::sample::Index,
        bit: u8,
    },
    /// Drop the symbol at `at`.
    Delete(prop::sample::Index),
    /// Insert `sym` before `at`.
    Insert(prop::sample::Index, u8),
    /// Keep a prefix.
    Truncate(prop::sample::Index),
    /// Append `n` zero symbols.
    Zeros(u8),
    /// Append random symbols.
    Tail(Vec<u8>),
    /// Replace everything from `at` with random symbols.
    Rewrite(prop::sample::Index, Vec<u8>),
}

fn sym() -> impl Strategy<Value = u8> {
    0u8..32
}

fn mutation() -> impl Strategy<Value = Mutation> {
    use prop::sample::Index;
    prop_oneof![
        4 => (any::<Index>(), 0u8..5).prop_map(|(at, bit)| Mutation::Flip { at, bit }),
        2 => (any::<Index>(), any::<Index>(), 0u8..5)
            .prop_map(|(a, b, bit)| Mutation::Flip2 { a, b, bit }),
        2 => any::<Index>().prop_map(Mutation::Delete),
        2 => (any::<Index>(), sym()).prop_map(|(at, s)| Mutation::Insert(at, s)),
        2 => any::<Index>().prop_map(Mutation::Truncate),
        2 => (1u8..4).prop_map(Mutation::Zeros),
        1 => prop::collection::vec(sym(), 1..8).prop_map(Mutation::Tail),
        2 => (any::<Index>(), prop::collection::vec(sym(), 0..40))
            .prop_map(|(at, v)| Mutation::Rewrite(at, v)),
    ]
}

fn mutate(s: &[u8], m: &Mutation) -> Vec<u8> {
    let mut v = s.to_vec();
    let n = v.len().max(1);
    match m {
        Mutation::Flip { at, bit } => {
            let i = at.index(n);
            if i < v.len() {
                v[i] ^= 1 << bit;
            }
        }
        Mutation::Flip2 { a, b, bit } => {
            let (i, j) = (a.index(n), b.index(n));
            if i < v.len() {
                v[i] ^= 1 << bit;
            }
            if j < v.len() && j != i {
                v[j] ^= 1 << ((bit + 1) % 5);
            }
        }
        Mutation::Delete(at) => {
            let i = at.index(n);
            if i < v.len() {
                v.remove(i);
            }
        }
        Mutation::Insert(at, s) => v.insert(at.index(v.len() + 1), *s),
        Mutation::Truncate(at) => v.truncate(at.index(n)),
        Mutation::Zeros(k) => v.extend(std::iter::repeat_n(0, usize::from(*k))),
        Mutation::Tail(t) => v.extend(t),
        Mutation::Rewrite(at, t) => {
            v.truncate(at.index(n));
            v.extend(t);
        }
    }
    v
}

/// A fuzz input: a mutated seed card, or random symbols (source 1: a single
/// string; source 2: a chunked run).
#[derive(Debug, Clone)]
enum Input {
    Mutated(prop::sample::Index, Mutation),
    Random(Vec<u8>),
    RandomChunked(Vec<u8>),
}

fn input() -> impl Strategy<Value = Input> {
    prop_oneof![
        8 => (any::<prop::sample::Index>(), mutation()).prop_map(|(i, m)| Input::Mutated(i, m)),
        1 => prop::collection::vec(sym(), 1..=80).prop_map(Input::Random),
        1 => prop::collection::vec(sym(), 1..=200).prop_map(Input::RandomChunked),
    ]
}

#[test]
fn m6_pay_prop_decode_never_panics() {
    let seeds = seeds();
    assert!(seeds.len() >= 25, "seed cards: {}", seeds.len());
    let total = Cell::new(0);
    let accepted = Cell::new(0);
    let accepted_mutated = Cell::new(0);
    let reencoded = Cell::new(0);
    let chunked_ok = Cell::new(0);
    let kinds = RefCell::new(BTreeSet::new());
    let mut runner = TestRunner::new(config(CASES, SEED));
    let result = runner.run(&input(), |inp| {
        bump(&total);
        // A panic anywhere below fails the case (proptest catches it).
        let (symbols, form, network, mutated) = match &inp {
            Input::Mutated(i, m) => {
                let s = &seeds[i.index(seeds.len())];
                (mutate(&s.symbols, m), s.form, s.network, true)
            }
            Input::Random(v) => (v.clone(), PayloadForm::Single, T, false),
            Input::RandomChunked(v) => (v.clone(), PayloadForm::Chunked, T, false),
        };
        let res = match form {
            PayloadForm::Single => match codex32::wrap(&symbols) {
                Ok(s) => decode_string(&s, network).map(|c| (c, Some(s))),
                Err(e) => Err(e),
            },
            PayloadForm::Chunked => {
                decode_card_bits(&chunked_bits(&symbols), PayloadForm::Chunked, network)
                    .map(|c| (c, None))
            }
        };
        match res {
            Ok((c, s)) => {
                bump(&accepted);
                if mutated {
                    bump(&accepted_mutated);
                }
                // Its (0,0) md1 prints without panicking.
                let _ = c.md1_00();
                match s {
                    Some(s) => {
                        // Canonical: the writer rebuilds exactly this string.
                        let again = encode_card(&c.header, &c.payload.descriptor, network)
                            .map_err(|e| TestCaseError::fail(format!("{s}: {e}")))?;
                        prop_assert_eq!(again, s);
                        bump(&reencoded);
                    }
                    None => bump(&chunked_ok),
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
    let (t, a) = (total.get(), accepted.get());
    eprintln!(
        "card fuzz: {t} cases, {a} accepted ({} mutated), {} re-encoded, {} chunked, {} kinds {kinds:?}",
        accepted_mutated.get(),
        reencoded.get(),
        chunked_ok.get(),
        kinds.len()
    );
    assert_eq!(t, CASES, "every case ran");
    assert!(a >= 100, "at least 100 accepted: {a}");
    assert!(t - a >= t / 2, "at least half refused: {a}/{t}");
    assert!(accepted_mutated.get() >= 50, "mutations that still decode");
    assert!(reencoded.get() >= 50, "single cards re-encoded");
    assert!(chunked_ok.get() >= 10, "chunked cards accepted");
    assert!(kinds.len() >= 12, "refusal kinds: {kinds:?}");
    for k in ["PayloadNotCanonical", "PayloadDecode", "PayloadPadding"] {
        assert!(kinds.contains(k), "{k} never reached: {kinds:?}");
    }
}

/// Symbols read as a chunked card's content: their bits cut to whole bytes
/// (a chunk set always reassembles to whole bytes).
fn chunked_bits(symbols: &[u8]) -> BitRun {
    let run = BitRun::from_symbols(symbols).unwrap();
    let bits = run.to_bits();
    BitRun::from_bits(&bits[..bits.len() / 8 * 8])
}

/// The keyless templates the round trip draws from, with an axis each can
/// carry.
fn templates() -> Vec<(&'static str, EpochAxis)> {
    vec![
        (c6::OWNER_HEIR, c6::HEIGHT),
        (c6::SORTED3, c6::NO_AXIS),
        (c6::MULTI3, c6::NO_AXIS),
        (c6::IDENTITY4, c6::HEIGHT),
        (c6::NESTED, c6::NO_AXIS),
        (c6::OLDER_HEIR, c6::NO_AXIS),
        ("wpkh(@0)", c6::NO_AXIS),
        ("tr(@0)", c6::NO_AXIS),
    ]
}

/// Generated card content.
#[derive(Debug, Clone)]
struct Content {
    template: prop::sample::Index,
    convention: bool,
    /// Candidate rounds, one per possible seat (0 = no entry).
    rounds: Vec<u32>,
    /// A permutation to write as the seat map (identity = the flag).
    shuffle: Vec<prop::sample::Index>,
    written: bool,
    network: prop::sample::Index,
}

fn round() -> impl Strategy<Value = u32> {
    prop_oneof![
        4 => Just(0u32),
        3 => 1u32..=40,
        1 => 1u32..=16_777_215,
        1 => Just(16_777_215u32),
    ]
}

fn content() -> impl Strategy<Value = Content> {
    (
        any::<prop::sample::Index>(),
        any::<bool>(),
        prop::collection::vec(round(), 4),
        prop::collection::vec(any::<prop::sample::Index>(), 4),
        any::<bool>(),
        any::<prop::sample::Index>(),
    )
        .prop_map(
            |(template, convention, rounds, shuffle, written, network)| Content {
                template,
                convention,
                rounds,
                shuffle,
                written,
                network,
            },
        )
}

#[test]
fn m6_pay_prop_roundtrip() {
    let pool = templates();
    let networks = [Network::Main, Network::Testnet, Network::Signet];
    let total = Cell::new(0);
    let convention = Cell::new(0);
    let with_rounds = Cell::new(0);
    let written = Cell::new(0);
    let mut runner = TestRunner::new(config(1_000, SEED ^ 0x7274));
    let result = runner.run(&content(), |c| {
        bump(&total);
        let (text, axis) = pool[c.template.index(pool.len())];
        let network = networks[c.network.index(networks.len())];
        let kl = c6::keyless(text);
        let n = kl.n;
        let (table, slots) = c6::none();
        let mut h = c6::header(&kl, axis, table, slots, c.convention);
        let d = if c.convention {
            let rounds: Vec<SeatRound> = c
                .rounds
                .iter()
                .enumerate()
                .take(usize::from(n))
                .filter(|&(_, &r)| r > 0)
                .map(|(i, &round)| SeatRound {
                    seat: i as u8,
                    round,
                })
                .collect();
            if !rounds.is_empty() {
                h.rounds = Some(rounds);
            }
            c6::conv(&kl, h.rounds.as_deref(), network)
        } else {
            c6::with_decl(&kl, c6::bip48_paths(n))
        };
        if c.written && n >= 2 {
            // A permutation of 0 … n−1 (Fisher–Yates on the drawn indices).
            let mut letters: Vec<u8> = (0..n).collect();
            for i in (1..usize::from(n)).rev() {
                let j = c.shuffle[i].index(i + 1);
                letters.swap(i, j);
            }
            h.seat_map = SeatMap::Written(letters);
        }
        let s = encode_card(&h, &d, network)
            .map_err(|e| TestCaseError::fail(format!("{text} {h:?}: {e}")))?;
        let card = decode_string(&s, network).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(&card.header, &h.canonical());
        prop_assert_eq!(&card.payload.descriptor, &d);
        prop_assert!(card.payload.pad_bits <= card::SINGLE_PAD_MAX);
        prop_assert_eq!(card.payload.p_plus.is_some(), h.path_convention);
        // The writer is a function of the content.
        prop_assert_eq!(
            encode_card(&card.header, &card.payload.descriptor, network).unwrap(),
            s
        );
        if h.path_convention {
            bump(&convention);
        }
        if h.rounds.is_some() {
            bump(&with_rounds);
        }
        if matches!(card.header.seat_map, SeatMap::Written(_)) {
            bump(&written);
        }
        Ok(())
    });
    result.unwrap();
    eprintln!(
        "card round trip: {} cases, {} convention, {} with rounds, {} written maps",
        total.get(),
        convention.get(),
        with_rounds.get(),
        written.get()
    );
    assert_eq!(total.get(), 1_000);
    assert!(convention.get() >= 300, "convention cards");
    assert!(with_rounds.get() >= 150, "cards with rounds");
    assert!(written.get() >= 150, "written seat maps");
}
