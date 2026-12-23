//! The M8 tests' independent oracle for the chunk framing, written from the
//! text of spec §3 ("String layer and checksum", "The card", and *Chunked
//! form* at `e69c7f1`, the owner's Q11 ruling; RB rewrote it from that
//! section, R0 r1 I-1), and **not** from `mr_codec::chunked`,
//! `mr_codec::codex32` or `mr_codec::bch`:
//!
//! - its own codex32 string layer: the BIP 173 alphabet, BIP 93's
//!   `ms32_polymod` (generator and init as BIP 93 prints them) over
//!   `hrp_expand("mr") ‖ data ‖ checksum`, and the spec's target residue
//!   `0x085d21404aee15059` written as the spec writes it;
//! - its own bit lists, MSB-first;
//! - the chunk layout of §3 *Chunked form*, written from its text: a 4-bit
//!   **chunk version, 15** (`1111`), a chunked flag 1 (so every chunk's first
//!   symbol is `l`), a 20-bit chunk-set id, a 6-bit count − 1, a 6-bit index,
//!   then whole content bytes, zero bits to a symbol boundary; the content
//!   cut into `count` slices of `ceil(len / count)` bytes, the last taking the
//!   rest, at most 45 bytes each, the fewest chunks at least 2; the chunk-set
//!   id the first 20 bits of `SHA-256("mr1/chunks" ‖ content)` (SHA-256 from
//!   the `sha2` crate);
//! - a card's content: the header's field bits, zero bits to a multiple of 5,
//!   P, zero bits to a multiple of 8.
//!
//! Its self-check (`m8_chunk_oracle_self_check`) verifies the spec's pinned
//! string `mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth` and refuses the one-substitution
//! string, so its checksum is anchored to the spec's text, not to the crate.

#![allow(dead_code)]

use sha2::{Digest, Sha256};

/// The BIP 173 data alphabet (spec §3).
pub const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// The spec's `MR_REGULAR_CONST` ("Computed in this fold:
/// **`0x085d21404aee15059`**").
pub const MR_CONST: u128 = 0x085d21404aee15059;

/// BIP 93's `ms32_polymod`, term for term.
pub fn ms32_polymod(values: &[u8]) -> u128 {
    const GEN: [u128; 5] = [
        0x19dc500ce73fde210,
        0x1bfae00def77fe529,
        0x1fbd920fffe7bee52,
        0x1739640bdeee3fdad,
        0x07729a039cfc75f5a,
    ];
    let mut residue: u128 = 0x23181b3;
    for &v in values {
        let b = residue >> 60;
        residue = ((residue & 0x0fff_ffff_ffff_ffff) << 5) ^ u128::from(v);
        for (i, g) in GEN.iter().enumerate() {
            if (b >> i) & 1 == 1 {
                residue ^= g;
            }
        }
    }
    residue
}

/// BIP 173's `hrp_expand`.
pub fn hrp_expand(hrp: &str) -> Vec<u8> {
    let mut v: Vec<u8> = hrp.bytes().map(|c| c >> 5).collect();
    v.push(0);
    v.extend(hrp.bytes().map(|c| c & 31));
    v
}

/// The string `mr1 ‖ data ‖ checksum` (spec §3's checksum construction).
pub fn wrap(data: &[u8]) -> String {
    let mut input = hrp_expand("mr");
    input.extend_from_slice(data);
    input.extend([0u8; 13]);
    let p = ms32_polymod(&input) ^ MR_CONST;
    let mut s = String::from("mr1");
    for &d in data {
        s.push(ALPHABET[usize::from(d)] as char);
    }
    for i in 0..13 {
        s.push(ALPHABET[((p >> (5 * (12 - i))) & 31) as usize] as char);
    }
    s
}

/// The data symbols of a valid lower- or upper-case `mr1` string (checksum
/// removed), or `None`.
pub fn unwrap(s: &str) -> Option<Vec<u8>> {
    let lower = s.to_ascii_lowercase();
    if lower != s && s.to_ascii_uppercase() != s {
        return None;
    }
    let rest = lower.strip_prefix("mr1")?;
    let syms: Vec<u8> = rest
        .bytes()
        .map(|c| ALPHABET.iter().position(|&a| a == c).map(|p| p as u8))
        .collect::<Option<_>>()?;
    if syms.len() < 13 || syms.len() > 93 {
        return None;
    }
    let mut input = hrp_expand("mr");
    input.extend_from_slice(&syms);
    (ms32_polymod(&input) == MR_CONST).then(|| syms[..syms.len() - 13].to_vec())
}

/// `v`'s low `n` bits, MSB-first.
pub fn bits(v: u64, n: usize) -> Vec<bool> {
    (0..n).rev().map(|k| (v >> k) & 1 == 1).collect()
}

/// Bytes as bits, MSB-first.
pub fn bytes_bits(b: &[u8]) -> Vec<bool> {
    b.iter().flat_map(|&x| bits(u64::from(x), 8)).collect()
}

/// Bits (a multiple of 8) as bytes, MSB-first.
pub fn bits_bytes(b: &[bool]) -> Vec<u8> {
    assert_eq!(b.len() % 8, 0, "whole bytes");
    b.chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &x| (a << 1) | u8::from(x)))
        .collect()
}

/// Bits zero-filled to a multiple of 5, as symbols.
pub fn bits_symbols(b: &[bool]) -> Vec<u8> {
    let mut b = b.to_vec();
    while b.len() % 5 != 0 {
        b.push(false);
    }
    b.chunks(5)
        .map(|c| c.iter().fold(0u8, |a, &x| (a << 1) | u8::from(x)))
        .collect()
}

/// Symbols as bits.
pub fn symbols_bits(s: &[u8]) -> Vec<bool> {
    s.iter().flat_map(|&x| bits(u64::from(x), 5)).collect()
}

fn read(b: &[bool], at: usize, n: usize) -> u64 {
    b[at..at + n]
        .iter()
        .fold(0u64, |a, &x| (a << 1) | u64::from(x))
}

/// A card's content from its header's field bits `h` and its P `p` (§3 *Chunked form*):
/// `h`, zero bits to a multiple of 5, `p`, zero bits to a multiple of 8.
pub fn content(h: &[bool], p: &[bool]) -> Vec<u8> {
    let mut b = h.to_vec();
    while b.len() % 5 != 0 {
        b.push(false);
    }
    b.extend_from_slice(p);
    while b.len() % 8 != 0 {
        b.push(false);
    }
    bits_bytes(&b)
}

/// The zero bits after P in a card's content (§3 *Chunked form*).
pub fn pad_after_p(lh: usize, total_bits: usize) -> usize {
    let start = lh.div_ceil(5) * 5;
    (8 - (start + total_bits) % 8) % 8
}

/// The chunk-set id of a content (§3 *Chunked form*).
pub fn set_id(content: &[u8]) -> u32 {
    let mut h = Sha256::new();
    h.update(b"mr1/chunks");
    h.update(content);
    let d = h.finalize();
    (u32::from(d[0]) << 12) | (u32::from(d[1]) << 4) | (u32::from(d[2]) >> 4)
}

/// The fewest chunks for `len` bytes (§3 *Chunked form*).
pub fn min_count(len: usize) -> usize {
    len.div_ceil(45).max(2)
}

/// The slices of `len` bytes in `count` chunks (§3 *Chunked form*), or `None`.
pub fn sizes(len: usize, count: usize) -> Option<Vec<usize>> {
    if !(2..=64).contains(&count) {
        return None;
    }
    let per = len.div_ceil(count);
    if per == 0 || per > 45 || per * (count - 1) >= len {
        return None;
    }
    let mut v = vec![per; count - 1];
    v.push(len - per * (count - 1));
    Some(v)
}

/// A chunk header's 38 bits (§3 *Chunked form*), unchecked.
pub fn header_bits(version: u8, flag: bool, set_id: u32, count: u8, index: u8) -> Vec<bool> {
    let mut b = bits(u64::from(version), 5);
    b.push(flag);
    b.extend(bits(u64::from(set_id), 20));
    b.extend(bits(u64::from(count) - 1, 6));
    b.extend(bits(u64::from(index), 6));
    b
}

/// The version every chunk carries (the version rule: the number every `mr1`
/// string starts with).
pub const VERSION: u8 = 1;

/// The chunk strings of `content` in `count` chunks (§3 *Chunked form*).
pub fn frame(content: &[u8], count: usize) -> Vec<String> {
    let sz = sizes(content.len(), count).expect("usable count");
    let id = set_id(content);
    let mut at = 0;
    sz.iter()
        .enumerate()
        .map(|(i, &n)| {
            let mut b = header_bits(VERSION, true, id, count as u8, i as u8);
            b.extend(bytes_bits(&content[at..at + n]));
            at += n;
            wrap(&bits_symbols(&b))
        })
        .collect()
}

/// One chunk as the oracle reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The version field.
    pub version: u8,
    /// The flag.
    pub flag: bool,
    /// The chunk-set id.
    pub set_id: u32,
    /// The count (the field plus 1).
    pub count: u8,
    /// The index.
    pub index: u8,
    /// The content bytes.
    pub bytes: Vec<u8>,
    /// The bits after the last whole byte.
    pub tail: Vec<bool>,
}

/// Reads a valid chunk string's fields (no rule checked but the checksum and
/// the length: §3 *Chunked form*, "a chunk too short to hold the 38-bit
/// header, fewer than 8 data symbols, is refused"; 8 symbols carry the
/// header and no byte).
pub fn parse(s: &str) -> Option<Chunk> {
    let data = unwrap(s)?;
    let b = symbols_bits(&data);
    if data.len() < 8 {
        return None;
    }
    let n = (b.len() - 38) / 8;
    Some(Chunk {
        version: read(&b, 0, 5) as u8,
        flag: b[5],
        set_id: read(&b, 6, 20) as u32,
        count: read(&b, 26, 6) as u8 + 1,
        index: read(&b, 32, 6) as u8,
        bytes: bits_bytes(&b[38..38 + 8 * n]),
        tail: b[38 + 8 * n..].to_vec(),
    })
}

/// The content of a valid chunk set, reassembled by index (no rule checked).
pub fn reassemble(strings: &[String]) -> Option<Vec<u8>> {
    let mut cs: Vec<Chunk> = strings.iter().map(|s| parse(s)).collect::<Option<_>>()?;
    cs.sort_by_key(|c| c.index);
    Some(cs.into_iter().flat_map(|c| c.bytes).collect())
}
