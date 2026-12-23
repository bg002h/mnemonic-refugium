//! A card's identity: the **set id** and the **card digest** (spec §3
//! "Identity", "Card digest", "Bit packing"; plan M7).
//!
//! Both are hashes over bit strings packed into bytes **most significant bit
//! first** (spec §3 "Bit packing"): the first bit of a string goes into the
//! most significant bit of its byte, H's bits in the order the card carries
//! them and P's as md-codec writes them. Both are computed from the
//! **decoded** content, never from the bits as carried, so they do not depend
//! on the card's physical form (a single string or a chunked set) or on the
//! network (P is the carried payload, path-less under the path convention).
//!
//! - **Card digest**: the first 8 bytes of `SHA-256("mr1/card" ‖ u32be(Lh)
//!   ‖ H ‖ Σ_k (u32be(total_bits_k) ‖ P_k) ‖ pad)` (spec §3 *Shapes*,
//!   "Identity", fold I), where H is the header's field bits without its
//!   alignment pad, Lh its length, each P_k a shape's canonical payload
//!   without any padding, and pad the 0 to 7 zero bits that bring the whole
//!   to a byte ([`card_digest_shapes`]). It covers every field of the card
//!   and names an **engraving**.
//! - **Set id**: a hash over the preimage B (spec §3 *Shapes*,
//!   "Identity"): the header re-encoded with the horizon, bundle,
//!   seat-letter and every shape's own-wallet flag cleared and the horizon
//!   field (with its high bit), m, the seat map, the bundle list
//!   and every own-wallet field omitted, the `total_bits_k` varints kept
//!   ([`crate::header::Header::encode_set_id_form_with_lengths`]), then
//!   `u16be(total_bits_k) ‖ P_k` per shape, zero-padded to a byte
//!   ([`set_id_preimage_shapes`]). Each shape also has a 32-bit display id
//!   ([`shape_display_id`]). It
//!   names a **set** (the template, deltas, anchors, slot table, the
//!   path-convention flag and the rounds), not an engraving. The hash, its
//!   domain tag and its width are normative since the owner closed §9 Q1
//!   (2026-10-04): `SHA-256("mr1/set" ‖ preimage)`, the first 8 bytes kept
//!   ([`SET_ID_HASH`], [`SET_ID_TAG`], [`SET_ID_BYTES`]; 64 bits).
//!
//! **Readings the spec leaves open** (errata E24): the set id's header bits
//! carry no alignment pad and no length prefix, and `u16be(total_bits)`
//! follows them bit-contiguously (the whole preimage is one bit string); the
//! tag is prefixed as whole bytes before it, as the card digest's is.
//!
//! [`Card::set_id`](crate::card::Card::set_id) and
//! [`Card::digest`](crate::card::Card::digest) give a decoded card's ids; the
//! functions here take the decoded parts, so M8's chunked decoder computes the
//! same values from the same content.

use bitcoin::hashes::{Hash, HashEngine, sha256};
use md_codec::bitstream::{BitWriter, re_emit_bits};

use crate::Error;
use crate::card::{BitRun, MD1_HEADER_BITS, MD1_N_BITS};
use crate::header::{BundleEntry, Header, HeaderBits, RowCodec};
use crate::layout::{CARD_DIGEST_TAG, SET_ID_BYTES, SET_ID_HASH, SET_ID_TAG, SetIdHash};

/// The card digest's width in bytes (spec §3: "the first 8 bytes (64 bits,
/// printed as 16 hex digits)"). Frozen.
pub const DIGEST_BYTES: usize = 8;

/// The width in bits of a bundle list's kind-0 set-id prefix (spec §3: "by
/// the first 32 bits of its set id").
pub const SET_ID_PREFIX_BITS: usize = 32;

const _: () = assert!(SET_ID_BYTES * 8 >= SET_ID_PREFIX_BITS);

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// A set id (spec §3 "Identity"): [`SET_ID_BYTES`] bytes, 64 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetId([u8; SET_ID_BYTES]);

impl SetId {
    /// The set id's bytes.
    pub fn as_bytes(&self) -> &[u8; SET_ID_BYTES] {
        &self.0
    }

    /// Its first 32 bits, as a bundle list's kind-0 entry names it (spec §3).
    pub fn prefix32(&self) -> u32 {
        u32::from_be_bytes([self.0[0], self.0[1], self.0[2], self.0[3]])
    }

    /// Lower-case hex, two digits per byte.
    pub fn to_hex(&self) -> String {
        hex(&self.0)
    }
}

impl std::fmt::Display for SetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// 16 hex digits as 8 bytes (a set id or digest as printed), or `None`.
pub fn hex_to_bytes8(h: &str) -> Option<[u8; 8]> {
    if h.len() != 16 || !h.is_ascii() {
        return None;
    }
    let mut out = [0u8; 8];
    for (k, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&h[2 * k..2 * k + 2], 16).ok()?;
    }
    Some(out)
}

/// A card digest (spec §3 "Card digest"): 8 bytes, printed as 16 hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardDigest([u8; DIGEST_BYTES]);

impl CardDigest {
    /// The digest's bytes.
    pub fn as_bytes(&self) -> &[u8; DIGEST_BYTES] {
        &self.0
    }

    /// Lower-case hex, 16 digits.
    pub fn to_hex(&self) -> String {
        hex(&self.0)
    }
}

impl std::fmt::Display for CardDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// `bits` bits of `bytes` (MSB-first) appended to `w`.
fn append(w: &mut BitWriter, bytes: &[u8], bits: usize) -> Result<(), Error> {
    re_emit_bits(w, bytes, bits).map_err(|e| Error::Md(e.to_string()))
}

/// Refuses a payload no card carries (spec §3: `total_bits` ≤ 20,480, "so
/// `total_bits` always fits the `u16be` of the set id").
fn check_p(p: &BitRun) -> Result<(), Error> {
    crate::card::check_total_bits("P", p.bit_len())
}

/// SHA-256 over `parts`, the first `N` bytes.
fn sha256_prefix<const N: usize>(parts: &[&[u8]]) -> [u8; N] {
    let mut e = sha256::Hash::engine();
    for p in parts {
        e.input(p);
    }
    let full = sha256::Hash::from_engine(e).to_byte_array();
    let mut out = [0; N];
    out.copy_from_slice(&full[..N]);
    out
}

/// The card digest's whole preimage for a one-shape card:
/// [`digest_preimage_shapes`] of `[p]`.
pub fn digest_preimage(h: &HeaderBits, p: &BitRun) -> Result<Vec<u8>, Error> {
    digest_preimage_shapes(h, std::slice::from_ref(p))
}

/// The card digest's whole preimage (spec §3 *Shapes*, "Identity"):
/// `"mr1/card" ‖ u32be(Lh) ‖ H ‖ Σ_k (u32be(total_bits_k) ‖ P_k) ‖ pad`,
/// packed MSB-first. `h` is the header's field bits without its alignment
/// pad, each `ps[k]` shape k's canonical payload as carried, without
/// padding; pad is the 0 to 7 zero bits that bring the whole to a byte.
/// Refuses a payload over the 20,480-bit cap.
pub fn digest_preimage_shapes(h: &HeaderBits, ps: &[BitRun]) -> Result<Vec<u8>, Error> {
    for p in ps {
        check_p(p)?;
    }
    let mut w = BitWriter::new();
    for &b in CARD_DIGEST_TAG {
        w.write_bits(u64::from(b), 8);
    }
    // Lh and total_bits are far below 2^32 (a card's data is at most 64
    // chunks); the casts cannot truncate.
    w.write_bits(h.bit_len() as u64, 32);
    append(&mut w, h.bytes(), h.bit_len())?;
    for p in ps {
        w.write_bits(p.bit_len() as u64, 32);
        append(&mut w, p.bytes(), p.bit_len())?;
    }
    // BitWriter zero-fills the last byte: that is the pad.
    Ok(w.into_bytes())
}

/// The card digest of a one-shape card's header bits `h` and payload `p`.
pub fn card_digest(h: &HeaderBits, p: &BitRun) -> Result<CardDigest, Error> {
    card_digest_shapes(h, std::slice::from_ref(p))
}

/// The card digest (spec §3 *Shapes*, "Identity": the first 8 bytes of
/// the SHA-256 of [`digest_preimage_shapes`]).
pub fn card_digest_shapes(h: &HeaderBits, ps: &[BitRun]) -> Result<CardDigest, Error> {
    Ok(CardDigest(sha256_prefix(&[&digest_preimage_shapes(
        h, ps,
    )?])))
}

/// The lengths field (l) carries: every shape's but the last.
fn lengths(ps: &[BitRun]) -> Vec<usize> {
    ps[..ps.len().saturating_sub(1)]
        .iter()
        .map(BitRun::bit_len)
        .collect()
}

/// Refuses payloads that are not one per shape of `h`.
fn check_shape_count(h: &Header, ps: &[BitRun]) -> Result<(), Error> {
    if ps.len() != h.shape_count() {
        return Err(Error::HeaderEncode(format!(
            "a card of {} shapes has {} payloads",
            h.shape_count(),
            ps.len()
        )));
    }
    Ok(())
}

/// The set id's preimage of a one-shape card: [`set_id_preimage_shapes`]
/// of `[p]`.
pub fn set_id_preimage(h: &Header, rows: &dyn RowCodec, p: &BitRun) -> Result<Vec<u8>, Error> {
    set_id_preimage_shapes(h, rows, std::slice::from_ref(p))
}

/// The set id's preimage B, **without** the hash's domain tag (spec §3
/// *Shapes*, "Identity"): the header's set-id form
/// ([`Header::encode_set_id_form_with_lengths`], the `total_bits_k`
/// varints kept), then `u16be(total_bits_k) ‖ P_k` per shape, zero-padded to
/// a byte, packed MSB-first. `rows` writes a rows-form table
/// ([`crate::rows::CardRows`] on a card). Refuses a header the writer
/// refuses and a payload over the 20,480-bit cap.
pub fn set_id_preimage_shapes(
    h: &Header,
    rows: &dyn RowCodec,
    ps: &[BitRun],
) -> Result<Vec<u8>, Error> {
    for p in ps {
        check_p(p)?;
    }
    check_shape_count(h, ps)?;
    let hs = h.encode_set_id_form_with_lengths(rows, &lengths(ps))?;
    let mut w = BitWriter::new();
    append(&mut w, hs.bytes(), hs.bit_len())?;
    for p in ps {
        // total_bits ≤ MAX_TOTAL_BITS < 2^16 (checked above).
        w.write_bits(p.bit_len() as u64, 16);
        append(&mut w, p.bytes(), p.bit_len())?;
    }
    Ok(w.into_bytes())
}

/// The set id of a one-shape card's header `h` and payload `p`.
pub fn set_id(h: &Header, rows: &dyn RowCodec, p: &BitRun) -> Result<SetId, Error> {
    set_id_shapes(h, rows, std::slice::from_ref(p))
}

/// The set id of a card of K shapes (spec §3 *Shapes*, "Identity":
/// `SHA-256("mr1/set" ‖ B)` cut to 64 bits): header `h` and each shape's
/// payload `ps[k]`.
pub fn set_id_shapes(h: &Header, rows: &dyn RowCodec, ps: &[BitRun]) -> Result<SetId, Error> {
    let pre = set_id_preimage_shapes(h, rows, ps)?;
    Ok(SetId(match SET_ID_HASH {
        SetIdHash::PrefixedSha256 => sha256_prefix(&[SET_ID_TAG, &pre]),
    }))
}

/// The md1 n a carried payload declares (n − 1 in the 5 bits after md1's
/// header).
fn payload_n(p: &BitRun) -> Result<u8, Error> {
    let end = MD1_HEADER_BITS + MD1_N_BITS;
    if p.bit_len() < end {
        return Err(Error::PayloadDecode(
            "the payload ends inside its md1 header".into(),
        ));
    }
    Ok((MD1_HEADER_BITS..end).fold(0u8, |a, i| (a << 1) | u8::from(p.bit(i) == Some(true))) + 1)
}

/// Shape k's B_k (spec §3 *Shapes*, "Per-shape display id"): fields a–h
/// with the own-wallet flag cleared ‖ u8(n_k) ‖ the mapping as n_k 5-bit
/// card seats (shape 0: 0 … n₀ − 1) ‖ u16be(total_bits_k) ‖ P_k, MSB-first,
/// zero-padded to a byte. Canonical rule 10 compares these.
pub fn shape_block(
    h: &Header,
    rows: &dyn RowCodec,
    k: usize,
    p: &BitRun,
) -> Result<Vec<u8>, Error> {
    check_p(p)?;
    let Some(fields) = h.shape_display_bits(rows, k)? else {
        return Err(Error::HeaderEncode(format!(
            "shape {k} of a card of {} shapes",
            h.shape_count()
        )));
    };
    let mapping: Vec<u8> = match k {
        0 => match &h.shape0_mapping {
            Some(m) => m.clone(),
            None => (0..payload_n(p)?).collect(),
        },
        _ => h.more_shapes[k - 1].mapping.clone(),
    };
    let mut w = BitWriter::new();
    append(&mut w, fields.bytes(), fields.bit_len())?;
    w.write_bits(mapping.len() as u64, 8);
    for &s in &mapping {
        w.write_bits(u64::from(s), crate::layout::CARD_SEAT_BITS);
    }
    w.write_bits(p.bit_len() as u64, 16);
    append(&mut w, p.bytes(), p.bit_len())?;
    Ok(w.into_bytes())
}

/// Shape k's display id (spec §3 *Shapes*, "Per-shape display id"): the
/// first 32 bits of `SHA-256("mr1/shape" ‖ B_k)` ([`shape_block`]),
/// printed "shape k (id 3f2a9c01)".
pub fn shape_display_id(h: &Header, k: usize, p: &BitRun) -> Result<[u8; 4], Error> {
    let b = shape_block(h, &crate::rows::CardRows, k, p)?;
    Ok(sha256_prefix(&[crate::layout::SHAPE_ID_TAG, &b]))
}

/// Spec §3 (D): "a kind-0 entry equal to the card's own set id prefix" is
/// refused. `id` is the card's own set id (which leaves the bundle list out,
/// so it is computed before this rule without a cycle). The first such entry
/// is named.
pub fn check_bundle_self_reference(h: &Header, id: &SetId) -> Result<(), Error> {
    let own = id.prefix32();
    for (index, e) in h.bundle.iter().flatten().enumerate() {
        if *e == (BundleEntry::Card { set_id_prefix: own }) {
            return Err(Error::BundleSelfReference { index, prefix: own });
        }
    }
    Ok(())
}
