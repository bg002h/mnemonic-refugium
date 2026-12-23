//! Port of md-codec's `tests/bch_exhaustive_sweep.rs` to mr1 (plan M2 RED).
//!
//! The oracle is md's: build a valid codeword with the *encoder*
//! ([`bch::create_checksum`]), XOR a known pattern of at most 2 errors into
//! it, correct it through mr's own residue ([`bch::polymod`] ⊕
//! [`MR_REGULAR_CONST`]) and md-codec's `decode_regular_errors`, and require
//! the pre-corruption word back. Minimum distance ≥ 9 makes that answer
//! unique. The cells run through [`repair::repair`] as well, so the position
//! mapping of the repair core is swept, not just md-codec's decoder.

use md_codec::bch_decode::decode_regular_errors;
use mr_codec::bch::{self, MR_REGULAR_CONST};
use mr_codec::codex32;
use mr_codec::repair;

const DATA_SYMBOLS: usize = 80;
const CODEWORD_LEN: usize = 93;

fn base_data() -> Vec<u8> {
    (0..DATA_SYMBOLS as u8)
        .map(|i| i.wrapping_mul(7).wrapping_add(3) & 0x1F)
        .collect()
}

fn valid_codeword(data: &[u8]) -> Vec<u8> {
    let mut cw = data.to_vec();
    cw.extend_from_slice(&bch::create_checksum(data));
    cw
}

fn residue_of(dwc: &[u8]) -> u128 {
    bch::polymod(dwc) ^ MR_REGULAR_CONST
}

fn bch_correct(corrupted: &[u8]) -> Option<Vec<u8>> {
    let (positions, magnitudes) = decode_regular_errors(residue_of(corrupted), corrupted.len())?;
    let mut fixed = corrupted.to_vec();
    for (&p, &m) in positions.iter().zip(&magnitudes) {
        fixed[p] ^= m;
    }
    Some(fixed)
}

/// The same word through the repair core, as a string.
fn repair_correct(corrupted: &[u8]) -> Option<Vec<u8>> {
    let s = codex32::render(corrupted, false);
    let r = repair::repair(&[s.as_str()]).ok()?;
    Some(codex32::parse(&r.strings[0]).unwrap().symbols)
}

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    fn magnitude(&mut self) -> u8 {
        ((self.next_u64() as u8) & 0x1F).max(1)
    }
}

#[test]
fn m2_port_bch_sweep_exhaustive_single_error() {
    let original = valid_codeword(&base_data());
    assert_eq!(original.len(), CODEWORD_LEN);
    assert_eq!(bch_correct(&original).as_deref(), Some(original.as_slice()));
    assert_eq!(
        repair_correct(&original).as_deref(),
        Some(original.as_slice())
    );
    let mut checked = 0usize;
    for pos in 0..CODEWORD_LEN {
        for mag in 1u8..32 {
            let mut w = original.clone();
            w[pos] ^= mag;
            assert_eq!(
                bch_correct(&w).as_deref(),
                Some(original.as_slice()),
                "pos {pos} mag {mag:05b}"
            );
            let s = codex32::render(&w, false);
            let r = repair::repair(&[s.as_str()]).unwrap();
            assert_eq!(codex32::parse(&r.strings[0]).unwrap().symbols, original);
            assert_eq!(r.corrections.len(), 1);
            assert_eq!(r.corrections[0].position, pos, "mag {mag:05b}");
            checked += 1;
        }
    }
    assert_eq!(checked, CODEWORD_LEN * 31);
}

const TWO_ERROR_MAG_SAMPLES: usize = 8;

#[test]
fn m2_port_bch_sweep_bounded_two_error() {
    let original = valid_codeword(&base_data());
    let mut rng = Rng(0xB0BA_FE77_1234_5678);
    let mut pairs = 0usize;
    for p1 in 0..CODEWORD_LEN {
        for p2 in (p1 + 1)..CODEWORD_LEN {
            for k in 0..TWO_ERROR_MAG_SAMPLES {
                let m1 = rng.magnitude();
                let m2 = rng.magnitude();
                let mut w = original.clone();
                w[p1] ^= m1;
                w[p2] ^= m2;
                assert_eq!(
                    bch_correct(&w).as_deref(),
                    Some(original.as_slice()),
                    "({p1},{m1:05b})+({p2},{m2:05b})"
                );
                // The repair core on one sample per pair.
                if k == 0 {
                    assert_eq!(
                        repair_correct(&w).as_deref(),
                        Some(original.as_slice()),
                        "repair ({p1},{m1:05b})+({p2},{m2:05b})"
                    );
                }
            }
            pairs += 1;
        }
    }
    assert_eq!(pairs, CODEWORD_LEN * (CODEWORD_LEN - 1) / 2);
}

#[test]
#[ignore = "exhaustive 4.1M-decode sweep (~40 s at opt-level 2); run on demand"]
fn m2_port_bch_sweep_full_two_error() {
    let original = valid_codeword(&base_data());
    for p1 in 0..CODEWORD_LEN {
        for p2 in (p1 + 1)..CODEWORD_LEN {
            for m1 in 1u8..32 {
                for m2 in 1u8..32 {
                    let mut w = original.clone();
                    w[p1] ^= m1;
                    w[p2] ^= m2;
                    assert_eq!(
                        bch_correct(&w).as_deref(),
                        Some(original.as_slice()),
                        "({p1},{m1:05b})+({p2},{m2:05b})"
                    );
                }
            }
        }
    }
}

const ACCEPTANCE_SEED: u64 = 0x1234_5678_9ABC_DEF0;
const ACCEPTANCE_TRIALS: u32 = 100_000;
/// Re-measured for mr's residue at this cell's (L = 93, seed, e ∈ 5..=8):
/// 10, the same as md's (the decoder sees only the error pattern's syndrome,
/// which the target residue cancels out of). 5× headroom, as md.
const ACCEPTANCE_BOUND: u32 = 50;

#[test]
fn m2_port_bch_sweep_beyond_t_acceptance_rate_tripwire() {
    let original = valid_codeword(&base_data());
    let l = original.len();
    let mut rng = Rng(ACCEPTANCE_SEED);
    let mut any_some = 0u32;
    let mut repaired = 0u32;
    for trial in 0..ACCEPTANCE_TRIALS {
        let e = 5 + rng.below(4);
        let mut positions = std::collections::BTreeSet::new();
        while positions.len() < e {
            positions.insert(rng.below(l));
        }
        let mut w = original.clone();
        for &p in &positions {
            w[p] ^= rng.magnitude();
        }
        if decode_regular_errors(residue_of(&w), l).is_some() {
            any_some += 1;
        }
        // The repair core on every 50th trial: it never returns the original.
        if trial % 50 == 0 {
            if let Some(fixed) = repair_correct(&w) {
                assert_ne!(fixed, original);
                repaired += 1;
            }
        }
    }
    assert!(
        any_some <= ACCEPTANCE_BOUND,
        "beyond-t acceptance spiked: {any_some} over {ACCEPTANCE_TRIALS} (bound \
         {ACCEPTANCE_BOUND}, baseline 10)"
    );
    assert!(repaired <= any_some);
}
