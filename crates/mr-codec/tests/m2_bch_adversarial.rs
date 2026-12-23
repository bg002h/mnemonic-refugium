//! Port of md-codec's `tests/bch_adversarial.rs` to mr1 (plan M2 RED).
//!
//! md-codec drives correction through its descriptor-level
//! `decode_with_correction`; mr's string layer carries symbols, so the port
//! drives [`repair::repair`] over strings built from data symbols. The
//! cross-chunk header cells (md's T2e/T2f/T2g: count mismatch, index gap,
//! chunk-set-id mismatch) need mr's chunk layout (Q11) and are ported in M8,
//! in `tests/m8_chunks.rs`, through `repair::repair_chunks`: TRACE rows
//! `m8_chunk_repair_count_mismatch`, `m8_chunk_repair_index_gap` and
//! `m8_chunk_repair_set_id_mismatch` (FOLLOWUPS
//! `mr-m8-bch-adversarial-header-cells`, resolved; errata E25).

use mr_codec::Error;
use mr_codec::bch::{self, MR_REGULAR_CONST};
use mr_codec::codex32::{self, ALPHABET};
use mr_codec::repair;

fn corrupt(s: &str, pos: usize, mask: u8) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let i = 3 + pos;
    let sym = ALPHABET.find(c[i].to_ascii_lowercase()).unwrap() as u8;
    c[i] = ALPHABET.as_bytes()[((sym ^ mask) & 31) as usize] as char;
    c.into_iter().collect()
}

/// A clean string of `n` data symbols, bypassing the encoder's 80-symbol cap
/// (md's `forge_clean_md1`).
fn forge_clean(n: usize) -> String {
    let data: Vec<u8> = (0..n).map(|i| (i as u8) & 0x1F).collect();
    let mut input = md_codec::bch::hrp_expand("mr");
    input.extend_from_slice(&data);
    input.extend([0u8; 13]);
    let p = md_codec::bch::polymod_run(&input) ^ MR_REGULAR_CONST;
    let mut s = String::from("mr1");
    for &d in &data {
        s.push(ALPHABET.as_bytes()[d as usize] as char);
    }
    for i in 0..13 {
        s.push(ALPHABET.as_bytes()[((p >> (5 * (12 - i))) & 31) as usize] as char);
    }
    s
}

/// Strings of 3 lengths: short, middling, the full 80 data symbols.
fn strings() -> Vec<String> {
    [12usize, 45, 80]
        .iter()
        .map(|&n| {
            let data: Vec<u8> = (0..n).map(|i| ((i * 13 + 7) % 32) as u8).collect();
            codex32::wrap(&data).unwrap()
        })
        .collect()
}

/// A set of four strings (md's `multi_chunk_descriptor`, as a string set).
fn set() -> Vec<String> {
    (0..4u8).map(|k| codex32::wrap(&[k; 60]).unwrap()).collect()
}

// md H6: an oversize payload refuses the single-string encoder.
#[test]
fn m2_port_bch_adversarial_encode_rejects_oversize() {
    assert_eq!(
        codex32::wrap(&[1u8; 81]),
        Err(Error::TooManyDataSymbols(81))
    );
    assert_eq!(
        codex32::wrap(&[1u8; 200]),
        Err(Error::TooManyDataSymbols(200))
    );
    assert!(codex32::wrap(&[1u8; 80]).is_ok());
}

// md M4 #1: a > 93-symbol word with an error is refused, typed.
#[test]
fn m2_port_bch_adversarial_rejects_over_93_symbol_string() {
    let clean = forge_clean(90);
    assert_eq!(clean.chars().count(), 3 + 103);
    let syms: Vec<u8> = clean[3..]
        .chars()
        .map(|c| ALPHABET.find(c).unwrap() as u8)
        .collect();
    assert!(bch::verify(&syms), "a clean (forged) over-length word");
    let bad = corrupt(&clean, 7, 0x1F);
    match repair::repair(&[bad.as_str()]) {
        Err(Error::InString { index: 0, error }) => {
            assert_eq!(*error, Error::TooManySymbols(103));
        }
        other => panic!("over-93 must refuse, got {other:?}"),
    }
}

// md M4 #4: a legitimate set within the cap still repairs.
#[test]
fn m2_port_bch_adversarial_valid_set_still_repairs() {
    let s = set();
    let mut cs = s.clone();
    cs[0] = corrupt(&cs[0], 2, 0x1F);
    let r = repair::repair(&cs).unwrap();
    assert_eq!(r.strings, s);
    assert_eq!(r.corrections.len(), 1);
}

// md T2a: 1..=4 errors across 3 lengths.
#[test]
fn m2_port_bch_adversarial_t2a_correct_1_to_4_errors_across_lengths() {
    for s in strings() {
        for count in 1..=4usize {
            let mut bad = s.clone();
            for p in 1..=count {
                bad = corrupt(&bad, p, 0x1F);
            }
            let r = repair::repair(&[bad.as_str()])
                .unwrap_or_else(|e| panic!("t={count} must correct: {e:?}"));
            assert_eq!(r.strings, vec![s.clone()], "t={count}");
            assert_eq!(r.corrections.len(), count);
        }
    }
}

// md T2b: errors inside the trailing 13-symbol checksum.
#[test]
fn m2_port_bch_adversarial_t2b_correct_checksum_region_errors() {
    let s = &strings()[1];
    let dp = s.len() - 3;
    let bad = corrupt(&corrupt(s, dp - 1, 0x1F), dp - 7, 0x1F);
    let r = repair::repair(&[bad.as_str()]).unwrap();
    assert_eq!(&r.strings[0], s);
    let pos: Vec<usize> = r.corrections.iter().map(|c| c.position).collect();
    assert_eq!(pos, vec![dp - 7, dp - 1]);
}

// Five positions md's T2d pins; verified uncorrectable on `strings()[1]`.
const UNCORRECTABLE_5ERR: [usize; 5] = [1, 4, 7, 10, 13];

// md T2c: 5..=8 errors never return the original.
#[test]
fn m2_port_bch_adversarial_t2c_five_to_eight_errors_never_return_original() {
    let s = strings()[1].clone();
    let dp = s.len() - 3;
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for trial in 0..300u32 {
        for n_err in 5..=8usize {
            let mut positions = std::collections::BTreeSet::new();
            while positions.len() < n_err {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                positions.insert((x as usize) % dp);
            }
            let mut bad = s.clone();
            for &p in &positions {
                bad = corrupt(&bad, p, ((x as u8) | 1) & 0x1F);
            }
            if let Ok(r) = repair::repair(&[bad.as_str()]) {
                assert_ne!(
                    r.strings,
                    vec![s.clone()],
                    "trial {trial} n_err {n_err}: silently returned the original"
                );
            }
        }
    }
}

// md T2d: the pinned 5-error pattern is refused.
#[test]
fn m2_port_bch_adversarial_t2d_deterministic_five_error_is_err() {
    let s = &strings()[1];
    let mut bad = s.clone();
    for p in UNCORRECTABLE_5ERR {
        bad = corrupt(&bad, p, 0x1F);
    }
    match repair::repair(&[bad.as_str()]) {
        Err(Error::InString { index: 0, error }) => assert_eq!(*error, Error::Uncorrectable),
        other => panic!(
            "UNCORRECTABLE_5ERR must be refused; if the fixture changed pick another \
             pattern: {other:?}"
        ),
    }
}

// md T2h: two different strings, each within t.
#[test]
fn m2_port_bch_adversarial_t2h_two_strings_corrupted_within_t() {
    let s = set();
    let mut cs = s.clone();
    cs[0] = corrupt(&cs[0], 2, 0x1F);
    let last = cs.len() - 1;
    cs[last] = corrupt(&corrupt(&cs[last], 2, 0x1F), 40, 0x03);
    let r = repair::repair(&cs).unwrap();
    assert_eq!(r.strings, s);
    let who: Vec<(usize, usize)> = r
        .corrections
        .iter()
        .map(|c| (c.string_index, c.position))
        .collect();
    assert_eq!(who, vec![(0, 2), (last, 2), (last, 40)]);
}

// md T2i: one string over t in a set never silently yields the original set;
// the refusal is atomic (no strings come back) and names the string.
#[test]
fn m2_port_bch_adversarial_t2i_one_string_over_t_never_returns_original() {
    let s = set();
    let mut cs = s.clone();
    cs[1] = corrupt(&cs[1], 30, 0x1F);
    for p in [1usize, 4, 7, 10, 13] {
        cs[2] = corrupt(&cs[2], p, 0x1F);
    }
    // Measured: string 2 is refused as uncorrectable, deterministically; a
    // regression to a miscorrection (any `Ok`) fails here.
    assert_eq!(
        repair::repair(&cs),
        Err(Error::InString {
            index: 2,
            error: Box::new(Error::Uncorrectable)
        })
    );
}
