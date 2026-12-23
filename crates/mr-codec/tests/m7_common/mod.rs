//! The M7 tests' independent oracle for the set id and the card digest,
//! written from spec §3's text ("Identity", "Card digest", "Bit packing")
//! and **not** from `mr_codec::identity`:
//!
//! - its own bit list and MSB-first packer;
//! - its own walk over a card's header bits, in the spec's field order ("Header
//!   fields, in order"), recording where each field sits (it reads a
//!   rows-form table's rows through `CardRows`, M5's row codec, to find where
//!   they end: the row layout is Q11's, not an identity rule);
//! - its own LP4-ext varint reader (md1 §4.1: `[L:4][payload:L]`, L = 15 an
//!   extension `[L_high:4][low:14][high:L_high]`);
//! - SHA-256 from the `sha2` crate (the crate hashes through
//!   `bitcoin::hashes`).
//!
//! The layout parameters (the version width, the U encoding, the preset-id
//! width, the set-id tag and width; normative since §9 Q1 and Q11 closed)
//! are read from
//! `mr_codec::layout`, where they are defined; the frozen ones (the
//! `"mr1/card"` tag, the 8-byte digest, the field widths) are written here as
//! the spec states them.

#![allow(dead_code)]

use std::ops::Range;

use md_codec::bitstream::BitReader;
use mr_codec::header::RowCodec;
use mr_codec::layout::{
    PRESET_ID_BITS, SET_ID_BYTES, SET_ID_TAG, U_ENCODING, UnitCountEncoding, VERSION_BITS,
};
use mr_codec::rows::CardRows;
use sha2::{Digest, Sha256};

/// The spec's digest tag: "those 8 ASCII bytes".
pub const DIGEST_TAG: &[u8; 8] = b"mr1/card";

/// Card flag bits the set id clears (spec §3 *Shapes*, "Identity": "the
/// horizon, bundle, seat-letter and every shape's own-wallet flag cleared"),
/// counted from 0 in the order of "card flags 8 bits: horizon,
/// successor(0), addendum(0), shape-table, bundle, path-convention, rounds,
/// seat=letter". Each shape's own-wallet flag ([`OWN_WALLET_FLAG`] of its
/// block) is cleared too.
pub const CLEARED_FLAGS: [usize; 3] = [0, 4, 7];

/// The path-convention card flag's index.
pub const PATH_CONVENTION_FLAG: usize = 5;

/// The own-wallet flag's index in a shape block's 6 flags ("delta_blocks,
/// delta_seconds, anchor_height, anchor_time, preset, own-wallet").
pub const OWN_WALLET_FLAG: usize = 5;

/// Codex32 symbols (5 bits each, MSB-first) as bits.
pub fn symbols_to_bits(syms: &[u8]) -> Vec<bool> {
    syms.iter()
        .flat_map(|&s| (0..5).rev().map(move |k| (s >> k) & 1 == 1))
        .collect()
}

/// `bits` packed MSB-first, the last byte zero-filled (spec §3 "Bit
/// packing": "the first bit of the string goes into the most significant bit
/// of its byte").
pub fn pack(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u8, |acc, (i, &b)| acc | (u8::from(b) << (7 - i)))
        })
        .collect()
}

/// `v`'s low `n` bits, MSB-first.
pub fn uint_bits(v: u64, n: usize) -> Vec<bool> {
    (0..n).rev().map(|k| (v >> k) & 1 == 1).collect()
}

/// A 0/1 string as bits.
pub fn parse_bits(s: &str) -> Vec<bool> {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '0' => false,
            '1' => true,
            _ => panic!("not a bit: {c}"),
        })
        .collect()
}

/// Bits as a 0/1 string.
pub fn bits_text(b: &[bool]) -> String {
    b.iter().map(|&x| if x { '1' } else { '0' }).collect()
}

struct Cursor<'a> {
    bits: &'a [bool],
    pos: usize,
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> u64 {
        let v = self.bits[self.pos..self.pos + n]
            .iter()
            .fold(0u64, |acc, &b| (acc << 1) | u64::from(b));
        self.pos += n;
        v
    }
    fn flag(&mut self) -> bool {
        self.take(1) == 1
    }
    /// md1's LP4-ext varint.
    fn varint(&mut self) -> u64 {
        let l = self.take(4) as usize;
        if l < 15 {
            self.take(l)
        } else {
            let high_len = self.take(4) as usize;
            let low = self.take(14);
            let high = self.take(high_len);
            (high << 14) | low
        }
    }
}

/// Where the fields of a card's header sit.
#[derive(Debug, Clone)]
pub struct HeaderScan {
    /// Lh: the header's field bits, without the pad.
    pub lh: usize,
    /// The bit index of card flag 0.
    pub flags_at: usize,
    /// The 8 card flags as read.
    pub flags: [bool; 8],
    /// The bit index of shape block 0's flag 0.
    pub shape_flags_at: usize,
    /// Shape block 0's 6 flags as read.
    pub shape_flags: [bool; 6],
    /// The bit ranges the set id omits (the horizon with its floor flag, the
    /// own-wallet field, m with the seat map, the bundle list).
    pub omitted: Vec<Range<usize>>,
}

/// Walks a one-shape card's header bits in the spec's field order (§3
/// *Shapes*, "The card's grammar"): the version, the 8 card flags, the
/// horizon and floor flag, K − 1 and S_total − 1 under the shape-table flag,
/// shape block 0, m and the seat map, the bundle list, the purpose number,
/// the rounds.
pub fn scan_header(bits: &[bool]) -> HeaderScan {
    let mut c = Cursor { bits, pos: 0 };
    c.take(VERSION_BITS as usize + 1);
    let flags_at = c.pos;
    let mut f = [false; 8];
    for x in &mut f {
        *x = c.flag();
    }
    let mut omitted = Vec::new();
    if f[0] {
        // The horizon (5 bits) and the reserved floor flag (1 bit).
        omitted.push(c.pos..c.pos + 6);
        c.take(6);
    }
    if f[3] {
        let k = c.take(3) + 1;
        assert_eq!(k, 1, "the M7 oracle maps one-shape cards");
        c.take(8); // S_total − 1
    }
    let shape_flags_at = c.pos;
    let mut sf = [false; 6];
    for x in &mut sf {
        *x = c.flag();
    }
    if sf[0] {
        c.varint(); // delta_blocks
    }
    if sf[1] {
        c.take(32); // delta_seconds
    }
    if sf[2] {
        c.varint(); // anchor_height
    }
    if sf[3] {
        c.take(32); // anchor_time
    }
    let u_field = c.take(5) as u8;
    let units = match U_ENCODING {
        UnitCountEncoding::Count => u_field,
        UnitCountEncoding::CountMinusOne => u_field + 1,
    };
    let slots = c.take(5) as usize + 1;
    if sf[4] {
        c.take(PRESET_ID_BITS as usize);
    } else {
        // The rows (Q11's layout): read through M5's codec to find their end.
        let bytes = pack(bits);
        let mut r = BitReader::with_bit_limit(&bytes, bits.len());
        r.restore_position(c.pos);
        for _ in 1..slots {
            CardRows.read_row(&mut r, units).expect("row");
        }
        c.pos = r.save_position();
    }
    if sf[OWN_WALLET_FLAG] {
        let start = c.pos;
        let marks: Vec<bool> = (1..slots).map(|_| c.flag()).collect();
        for _ in marks.iter().filter(|&&m| m) {
            c.flag(); // open-consent bit
        }
        omitted.push(start..c.pos);
    }
    if !f[7] {
        let start = c.pos;
        let m = c.take(5) as usize + 1;
        c.take(4 * m);
        omitted.push(start..c.pos);
    }
    if f[4] {
        let start = c.pos;
        let n = c.take(4) as usize + 1;
        for _ in 0..n {
            match c.take(2) {
                0 | 1 => {
                    c.take(32);
                }
                2 => {
                    let held = c.flag();
                    if !held {
                        c.take(4); // letter
                        if c.flag() {
                            c.take(1 + 4 + 4); // len, index, child letter
                        }
                    }
                    c.take(2); // purpose
                    c.varint(); // account
                }
                k => panic!("bundle kind {k}"),
            }
        }
        omitted.push(start..c.pos);
    }
    if f[PATH_CONVENTION_FLAG] {
        c.varint(); // the purpose number (spec PR 35), in the set id
    }
    if f[6] {
        let n = c.take(5) as usize + 1;
        for _ in 0..n {
            c.take(5);
            c.varint();
        }
    }
    HeaderScan {
        lh: c.pos,
        flags_at,
        flags: f,
        shape_flags_at,
        shape_flags: sf,
        omitted,
    }
}

/// The oracle's reading of one card.
#[derive(Debug, Clone)]
pub struct Oracle {
    /// H.
    pub h: Vec<bool>,
    /// The header's alignment pad, as carried.
    pub h_pad: Vec<bool>,
    /// P, as carried.
    pub p: Vec<bool>,
    /// The set id's header bits.
    pub h_set: Vec<bool>,
    /// The set id's preimage (no tag).
    pub set_id_preimage: Vec<u8>,
    /// The set id.
    pub set_id: Vec<u8>,
    /// The digest's whole preimage.
    pub digest_preimage: Vec<u8>,
    /// The digest.
    pub digest: Vec<u8>,
    /// The header scan.
    pub scan: HeaderScan,
}

fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().to_vec()
}

/// The digest of H and P from the spec's formula (§3 *Shapes*,
/// "Identity": `SHA-256("mr1/card" ‖ u32be(Lh) ‖ H ‖ Σ_k (u32be(total_bits_k)
/// ‖ P_k) ‖ pad)`, one shape here).
pub fn digest_of(h: &[bool], p: &[bool]) -> (Vec<u8>, Vec<u8>) {
    let mut pre = DIGEST_TAG.to_vec();
    pre.extend((h.len() as u32).to_be_bytes());
    let mut hp = h.to_vec();
    hp.extend(uint_bits(p.len() as u64, 32));
    hp.extend_from_slice(p);
    pre.extend(pack(&hp));
    let d = sha256(&[&pre])[..8].to_vec();
    (pre, d)
}

/// The set id of H' and P from the spec's preimage and hash (§3 "Identity").
pub fn set_id_of(h_set: &[bool], p: &[bool]) -> (Vec<u8>, Vec<u8>) {
    let mut bits = h_set.to_vec();
    bits.extend(uint_bits(p.len() as u64, 16));
    bits.extend_from_slice(p);
    let pre = pack(&bits);
    let id = sha256(&[SET_ID_TAG, &pre])[..SET_ID_BYTES].to_vec();
    (pre, id)
}

/// H' from H: the set id's flags cleared (the card flags of
/// [`CLEARED_FLAGS`] and shape block 0's own-wallet flag), its fields
/// omitted.
pub fn set_id_header(h: &[bool], scan: &HeaderScan) -> Vec<bool> {
    let mut out = Vec::new();
    for (i, &b) in h.iter().enumerate() {
        if scan.omitted.iter().any(|r| r.contains(&i)) {
            continue;
        }
        let cleared = CLEARED_FLAGS.iter().any(|&f| i == scan.flags_at + f)
            || i == scan.shape_flags_at + OWN_WALLET_FLAG;
        out.push(b && !cleared);
    }
    out
}

/// The oracle over a card's data symbols, given its `total_bits` (from the
/// decoder: where P ends is md-codec's to say). Checks the header pad and
/// P's padding are zero bits, as decode guarantees.
pub fn oracle(symbols: &[u8], total_bits: usize) -> Oracle {
    let bits = symbols_to_bits(symbols);
    let scan = scan_header(&bits);
    let lh = scan.lh;
    let h = bits[..lh].to_vec();
    let p_start = lh.div_ceil(5) * 5;
    let h_pad = bits[lh..p_start].to_vec();
    assert!(h_pad.iter().all(|&b| !b), "the header pad is zero bits");
    let p = bits[p_start..p_start + total_bits].to_vec();
    assert!(
        bits[p_start + total_bits..].iter().all(|&b| !b),
        "the bits after P are zero"
    );
    let h_set = set_id_header(&h, &scan);
    let (set_id_preimage, set_id) = set_id_of(&h_set, &p);
    let (digest_preimage, digest) = digest_of(&h, &p);
    Oracle {
        h,
        h_pad,
        p,
        h_set,
        set_id_preimage,
        set_id,
        digest_preimage,
        digest,
        scan,
    }
}

/// Lower-case hex.
pub fn hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}
