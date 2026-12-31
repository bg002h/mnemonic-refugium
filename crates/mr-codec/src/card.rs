//! The card: its embedded md1 payload, P⁺, and the whole decode checklist
//! (spec §3 "The card", §4 "Admission"; plan M6).
//!
//! A card's data symbols are the epoch header ([`crate::header`]), zero-padded
//! to a codex32 symbol boundary, then the **carried** md1 payload bits and
//! their zero padding. The carried bits are **P**, the canonical payload:
//! md-codec's [`encode_payload_unadmitted`] of the decoded payload, never the
//! admitting encoder (spec §3: "P is never computed with md-codec's admitting
//! encoder").
//!
//! **The path convention.** On a card with the path-convention flag the
//! carried run is P with its path declaration emptied (the shared form with
//! zero components) and the md1 header's divergent bit cleared. That run is
//! **not an md1 card** (spec §3: "must never be decoded as one"): stock
//! md-codec reads its empty path as the elided canonical origin (BIP 44/48/
//! 84/86) or refuses it. The decoder rebuilds **P⁺** first ([`rebuild_pplus`]:
//! the carried md1 header with its divergent bit set when n ≥ 2, n, each
//! seat's path `m/Pr'/coin'/(32·r + i)'` ([`convention_path`]), then the rest
//! of the carried run unchanged) and hands P⁺, never the carried run, to
//! md-codec's strict [`decode_payload`].
//!
//! **The checklist and its order** ([`decode_card_symbols`]; errata E20).
//! A card is refused at the first step that fails:
//!
//! 1. **the header**: [`header::decode`] with [`CardRows`] (another
//!    version or a chunk header where a card header belongs), then
//!    [`check_header_flags`] (a horizon with no epoch axis, an anchor
//!    without its delta: the two M6 rules the header alone decides);
//! 2. **the payload** ([`decode_payload_run`]): P⁺ rebuilt under the
//!    convention, strict decode, the carried bits equal to P, the padding
//!    (0 to 4 bits single; chunked, exactly the zero bits that bring the
//!    content to a whole byte, at most 7), `total_bits` ≤ 20,480 for P
//!    and P⁺, the closed TLV set, the use site `/<0;1>/*`, and a flag-clear
//!    card whose paths are the convention written out (md1's legacy
//!    `Check(pk_k|pk_h)` key shape is admitted: errata E21);
//! 3. **the seats and the bundle list**: the seat-letter flag with n > 16, m
//!    against n, a rounds seat not below n, a bundle child letter on two
//!    seats, a kind-0 bundle entry naming the card's own set id (M7; errata
//!    E24), the same-letter origin-path rule (and the shared-origin warning);
//! 4. **the template**: a placeholder repeated in the carried tree
//!    ([`Error::RepeatedPlaceholder`]; a hash fragment is a warning,
//!    [`Warning::HashFragment`]), the unit walk (more than 16 units, a template
//!    `older()`'s bits), U against the walk's unit count, timelock mixing on
//!    a template spending path;
//! 5. [`rows::resolve`] on the walk's units;
//! 6. the evaluator ([`Evaluator::from_walk`]: a deadline operation of a kind
//!    with no deadline function, a delta absent for a kind some slot
//!    produces);
//! 7. **the epoch axis**: an anchor beside a template `after()` of its kind,
//!    a delta with neither an anchor nor a template `after()`, and epoch-0
//!    validity over every slot whose row has a spending path.
//!
//! Steps 1, 4, 5 and 6 are the order the plan pins (M5 whole-diff fold,
//! review m3: header, U against the walk, `resolve`, the evaluator).
//!
//! **The two forms.** A single-string card is read from its data symbols
//! ([`decode_string`], [`decode_card_symbols`]). A chunked card is read from
//! its **content**, the bits its chunks reassemble to ([`decode_card_bits`],
//! called by [`crate::chunked::decode_chunks`]): the header's symbols, then
//! P, then the zero bits up to the next byte boundary (spec §3 *Chunked
//! form*). Both forms share every rule but the padding, and a card's
//! identity ([`Card::set_id`], [`Card::digest`]) comes from its decoded
//! content, so it is the same in either form.
//!
//! Never panics: any symbol list or bit run is decoded or refused.

use md_codec::bitstream::{BitReader, BitWriter, re_emit_bits};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use md_codec::use_site_path::UseSitePath;
use md_codec::{
    Descriptor, OriginPath, PathComponent, PathDecl, PathDeclPaths, decode_payload,
    encode_payload_unadmitted,
};

use crate::eval::{EpochAxis, Evaluator};
use crate::header::{self, BundleEntry, Header, HeaderBits, SeatMap, SeatRound};
use crate::identity::{self, CardDigest, SetId};
use crate::rows::{self, CardRows};
use crate::tree::{AbsKind, LOCKTIME_THRESHOLD, OLDER_TIME_FLAG};
use crate::walk::{Walk, unit_walk};
use crate::{Error, Network};

/// md1's payload cap (spec §3: "`total_bits` ≤ 20,480 (D), for P and, under
/// the path convention, for P⁺"; 64 chunks × 320 bits).
pub const MAX_TOTAL_BITS: usize = 20_480;
/// The most zero bits after P on a single-string card (spec §3: "the zero
/// bits up to the next codex32 symbol boundary (0 to 4 bits)").
pub const SINGLE_PAD_MAX: usize = 4;
/// The most zero bits after P on a chunked card (spec §3 *Chunked form*: "0
/// to 7, exact"). The exact count is the layout's: the zero bits that bring
/// the content to a whole byte (errata E25).
pub const CHUNKED_PAD_MAX: usize = 7;
/// The most seats the seat-letter flag can imply (spec §3: "the flag with
/// n > 16 (no letter for seat 16 on) is refused").
pub const MAX_IDENTITY_SEATS: u8 = 16;
/// The md1 payload header's width (md-codec `header.rs`: the 5-bit version,
/// the chunk flag, the divergent-paths bit).
pub(crate) const MD1_HEADER_BITS: usize = 7;
/// md1's n field (5 bits, n − 1).
pub(crate) const MD1_N_BITS: usize = 5;
/// md1's origin-path depth field (4 bits).
const MD1_DEPTH_BITS: usize = 4;

/// How the card's payload run is framed (spec §3: for a single-string card,
/// the zero bits up to the next codex32 symbol boundary (0 to 4 bits); for a
/// chunked card, *Chunked form*'s "zero bits that bring the whole to a byte
/// boundary (0 to 7, exact; any other padding is refused, D)").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadForm {
    /// One `mr1` string: at most [`SINGLE_PAD_MAX`] zero bits after P.
    Single,
    /// A chunked card (M8, spec §3 *Chunked form*): exactly the zero bits after P that bring the
    /// card's content (header symbols ‖ P ‖ pad) to a whole byte, 0 to
    /// [`CHUNKED_PAD_MAX`] (errata E25). Its content is read from bits
    /// ([`decode_card_bits`]); [`decode_card_symbols`] and
    /// [`decode_payload_run`] refuse it.
    Chunked,
}

impl PayloadForm {
    /// The most padding bits the form admits after P (a chunked card admits
    /// exactly one count at or below it, [`chunked_pad`]).
    pub fn pad_max(self) -> usize {
        match self {
            PayloadForm::Single => SINGLE_PAD_MAX,
            PayloadForm::Chunked => CHUNKED_PAD_MAX,
        }
    }
}

/// A run of bits, packed MSB-first (spec §3 "Bit packing").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitRun {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitRun {
    /// The first `bit_len` bits of `bytes`, bits past it cleared. Refuses a
    /// length longer than the bytes hold.
    pub fn new(bytes: &[u8], bit_len: usize) -> Result<BitRun, Error> {
        if bit_len > bytes.len().saturating_mul(8) {
            return Err(Error::PayloadDecode(format!(
                "a run of {} bits in {} bytes",
                crate::tip::fmt_int(bit_len as i128),
                crate::tip::fmt_int(bytes.len() as i128)
            )));
        }
        let mut b = bytes[..bit_len.div_ceil(8)].to_vec();
        if bit_len % 8 != 0 {
            if let Some(last) = b.last_mut() {
                *last &= 0xFFu8 << (8 - bit_len % 8);
            }
        }
        Ok(BitRun { bytes: b, bit_len })
    }

    /// A run from bits.
    pub fn from_bits(bits: &[bool]) -> BitRun {
        let mut w = BitWriter::new();
        for &b in bits {
            w.write_bits(u64::from(b), 1);
        }
        let bit_len = w.bit_len();
        BitRun {
            bytes: w.into_bytes(),
            bit_len,
        }
    }

    /// A run from codex32 symbols (5 bits each). Refuses a value above 31.
    pub fn from_symbols(symbols: &[u8]) -> Result<BitRun, Error> {
        let mut w = BitWriter::new();
        for &s in symbols {
            if s > 0x1f {
                return Err(Error::SymbolOutOfRange(s));
            }
            w.write_bits(u64::from(s), header::SYMBOL_BITS);
        }
        let bit_len = w.bit_len();
        Ok(BitRun {
            bytes: w.into_bytes(),
            bit_len,
        })
    }

    /// The run's length in bits.
    pub fn bit_len(&self) -> usize {
        self.bit_len
    }

    /// The run packed MSB-first, the last byte zero-filled.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Bit `i` (`None` past the end).
    pub fn bit(&self, i: usize) -> Option<bool> {
        (i < self.bit_len).then(|| (self.bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
    }

    /// The bits.
    pub fn to_bits(&self) -> Vec<bool> {
        (0..self.bit_len)
            .map(|i| self.bit(i) == Some(true))
            .collect()
    }

    /// The run as a string of `0` and `1`.
    pub fn to_bit_string(&self) -> String {
        (0..self.bit_len)
            .map(|i| if self.bit(i) == Some(true) { '1' } else { '0' })
            .collect()
    }

    /// Bits `start ..` of the run (empty past the end).
    pub fn tail(&self, start: usize) -> BitRun {
        let bits = self.to_bits();
        BitRun::from_bits(bits.get(start..).unwrap_or(&[]))
    }

    /// The run followed by `n` zero bits.
    pub fn with_zeros(&self, n: usize) -> BitRun {
        let mut bits = self.to_bits();
        bits.extend(std::iter::repeat_n(false, n));
        BitRun::from_bits(&bits)
    }

    /// The run zero-padded to a symbol boundary, as codex32 symbols.
    pub fn to_symbols(&self) -> Vec<u8> {
        let n = self.bit_len.div_ceil(header::SYMBOL_BITS);
        (0..n)
            .map(|s| {
                (0..header::SYMBOL_BITS).fold(0u8, |acc, k| {
                    (acc << 1) | u8::from(self.bit(s * header::SYMBOL_BITS + k) == Some(true))
                })
            })
            .collect()
    }

    /// Whether this run begins with `prefix`.
    pub fn starts_with(&self, prefix: &BitRun) -> bool {
        prefix.bit_len <= self.bit_len && (0..prefix.bit_len).all(|i| self.bit(i) == prefix.bit(i))
    }
}

/// The Refugium path of seat `seat` at key round `round` (spec §3:
/// "`m/Pr'/coin'/(32·r + i)'`"; coin 0 on mainnet, 1 on the test networks),
/// with Pr the purpose number version 0 writes
/// ([`crate::layout::PURPOSE_NUMBER`], 270028). Refuses a seat of 32 or
/// more and 32·r + i above 2²⁹ − 1, which an md1 path component cannot
/// carry.
pub fn convention_path(seat: u8, round: u32, network: Network) -> Result<OriginPath, Error> {
    convention_path_at(crate::layout::PURPOSE_NUMBER, seat, round, network)
}

/// [`convention_path`] at purpose number `purpose` (a card's own, spec §3
/// *Purpose number on the card*: "P⁺'s first path component is that value,
/// hardened").
pub fn convention_path_at(
    purpose: u32,
    seat: u8,
    round: u32,
    network: Network,
) -> Result<OriginPath, Error> {
    let last = 32 * u64::from(round) + u64::from(seat);
    if seat >= 32 || last > u64::from(header::VARINT_MAX) {
        return Err(Error::RoundOverflow { seat, round });
    }
    let h = |value: u32| PathComponent {
        hardened: true,
        value,
    };
    Ok(OriginPath {
        components: vec![
            h(purpose),
            h(network.coin_type()),
            // last ≤ 2^29 − 1, so it fits a u32.
            h(last as u32),
        ],
    })
}

/// Seat `seat`'s round in a rounds field (0 when absent).
pub(crate) fn round_of(rounds: Option<&[SeatRound]>, seat: u8) -> u32 {
    rounds
        .and_then(|r| r.iter().find(|e| e.seat == seat))
        .map_or(0, |e| e.round)
}

/// P⁺'s path declaration for `n` seats (spec §3: "the n rebuilt paths (one
/// shared path when n = 1)").
pub fn convention_path_decl(
    n: u8,
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<PathDecl, Error> {
    convention_path_decl_at(crate::layout::PURPOSE_NUMBER, n, rounds, network)
}

/// [`convention_path_decl`] at purpose number `purpose`.
pub fn convention_path_decl_at(
    purpose: u32,
    n: u8,
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<PathDecl, Error> {
    if !(1..=32).contains(&n) {
        return Err(Error::PayloadDecode(format!(
            "md1 has 1 to 32 keys, not {n}"
        )));
    }
    convention_seat_decl_at(purpose, &(0..n).collect::<Vec<u8>>(), rounds, network)
}

/// P⁺_k's path declaration: local seat j at card seat `seats[j]`'s
/// convention path (spec §3 *Shapes*: "shape k ≥ 1 carries a mapping from
/// its local `@j` to card seats"; shape 0's seats are 0 … n₀ − 1).
fn convention_seat_decl_at(
    purpose: u32,
    seats: &[u8],
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<PathDecl, Error> {
    let n = u8::try_from(seats.len())
        .ok()
        .filter(|n| (1..=32).contains(n))
        .ok_or_else(|| {
            Error::PayloadDecode(format!("md1 has 1 to 32 keys, not {}", seats.len()))
        })?;
    let paths = seats
        .iter()
        .map(|&s| convention_path_at(purpose, s, round_of(rounds, s), network))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PathDecl {
        n,
        paths: if n == 1 {
            PathDeclPaths::Shared(paths.into_iter().next().unwrap_or(OriginPath {
                components: Vec::new(),
            }))
        } else {
            PathDeclPaths::Divergent(paths)
        },
    })
}

/// `d` with its paths replaced by the convention's (the P⁺ form of a
/// descriptor): what `create` builds before encoding, and what decode gives.
pub fn with_convention_paths(
    d: &Descriptor,
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<Descriptor, Error> {
    let mut out = d.clone();
    out.path_decl = convention_path_decl(d.n, rounds, network)?;
    Ok(out)
}

/// `d` with each local seat j at card seat `seats[j]`'s convention path
/// (a shape k ≥ 1's P⁺_k, spec §3 *Shapes*). Refuses a seat list that is
/// not `d`'s n long.
pub fn with_convention_seat_paths(
    d: &Descriptor,
    seats: &[u8],
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<Descriptor, Error> {
    if seats.len() != usize::from(d.n) {
        return Err(Error::HeaderEncode(format!(
            "{} card seats for a payload of {} keys",
            seats.len(),
            d.n
        )));
    }
    let mut out = d.clone();
    out.path_decl = convention_seat_decl_at(crate::layout::PURPOSE_NUMBER, seats, rounds, network)?;
    Ok(out)
}

/// P⁺_k from shape k's carried run: [`rebuild_pplus_at`] with local seat j
/// at card seat `seats[j]`'s convention path. Refuses a seat list that is
/// not the carried n long.
pub fn rebuild_pplus_seats(
    run: &BitRun,
    purpose: u32,
    seats: &[u8],
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<BitRun, Error> {
    let (h, n, rest) = read_carried_prefix(run)?;
    if seats.len() != usize::from(n) {
        return Err(Error::PayloadDecode(format!(
            "{} card seats for a payload of {n} keys",
            seats.len()
        )));
    }
    let decl = convention_seat_decl_at(purpose, seats, rounds, network)?;
    let mut w = BitWriter::new();
    md_codec::Header {
        version: h.version,
        divergent_paths: n >= 2,
    }
    .write(&mut w);
    decl.write(&mut w).map_err(md_err)?;
    let tail = run.tail(rest);
    re_emit_bits(&mut w, tail.bytes(), tail.bit_len()).map_err(md_err)?;
    let bit_len = w.bit_len();
    BitRun::new(&w.into_bytes(), bit_len)
}

/// The md1 n a carried run declares (its md1 header, then n − 1 in 5 bits),
/// read without md-codec.
fn carried_n(run: &BitRun) -> Result<u8, Error> {
    if run.bit_len() < MD1_HEADER_BITS + MD1_N_BITS {
        return Err(Error::PayloadDecode(
            "the payload ends inside its md1 header".into(),
        ));
    }
    Ok((MD1_HEADER_BITS..MD1_HEADER_BITS + MD1_N_BITS)
        .fold(0u8, |a, i| (a << 1) | u8::from(run.bit(i) == Some(true)))
        + 1)
}

fn empty_path_decl(n: u8) -> PathDecl {
    PathDecl {
        n,
        paths: PathDeclPaths::Shared(OriginPath {
            components: Vec::new(),
        }),
    }
}

fn md_err(e: md_codec::Error) -> Error {
    match e {
        md_codec::Error::WireVersionMismatch { got } => Error::UnknownMd1Version(got),
        md_codec::Error::MissingExplicitOrigin { idx } => Error::MissingOrigin(idx),
        md_codec::Error::UnknownTlv { tag } => Error::UnknownTlv(tag),
        e => Error::PayloadDecode(e.to_string()),
    }
}

fn encode(d: &Descriptor) -> Result<BitRun, Error> {
    let (bytes, bits) = encode_payload_unadmitted(d).map_err(md_err)?;
    BitRun::new(&bytes, bits)
}

/// The carried bits of a card for payload `d` (spec §3): P, md-codec's
/// [`encode_payload_unadmitted`] of `d`, with the path declaration emptied
/// (and so the md1 header's divergent bit cleared) under the path convention.
/// `d` is the payload as decoded: with its explicit paths (P⁺'s under the
/// convention).
pub fn carried_bits(d: &Descriptor, path_convention: bool) -> Result<BitRun, Error> {
    if path_convention {
        let mut p = d.clone();
        p.path_decl = empty_path_decl(d.n);
        encode(&p)
    } else {
        encode(d)
    }
}

/// The carried md1 header's payload version, read before any other md-codec
/// call: md-codec's own header read, so `mr` reads the md1 versions its
/// md-codec reads and keeps no list of its own (the version rule). Refuses
/// any other version ([`Error::UnknownMd1Version`]) and a run too short to
/// hold the md1 header.
pub fn md1_version(run: &BitRun) -> Result<u8, Error> {
    if run.bit_len() < MD1_HEADER_BITS {
        return Err(Error::PayloadDecode(
            "the payload ends inside its md1 header".into(),
        ));
    }
    let mut r = BitReader::with_bit_limit(run.bytes(), run.bit_len());
    md_codec::Header::read(&mut r)
        .map(|h| h.version)
        .map_err(md_err)
}

/// The carried md1 header and n of a convention card, and where the rest of
/// the carried run starts. Refuses an unknown md1 version and any path
/// declaration but the empty shared one (spec §3: "a card with the flag and
/// any other path declaration is refused (D)").
fn read_carried_prefix(run: &BitRun) -> Result<(md_codec::Header, u8, usize), Error> {
    let mut r = BitReader::with_bit_limit(run.bytes(), run.bit_len());
    let truncated = |_| Error::PayloadDecode("the payload ends inside its md1 header".into());
    let h = md_codec::Header::read(&mut r).map_err(|e| match e {
        md_codec::Error::WireVersionMismatch { got } => Error::UnknownMd1Version(got),
        e => truncated(e),
    })?;
    let n = r.read_bits(MD1_N_BITS).map_err(truncated)? as u8 + 1;
    let depth = r.read_bits(MD1_DEPTH_BITS).map_err(truncated)?;
    if h.divergent_paths || depth != 0 {
        return Err(Error::CarriedPathUnderConvention);
    }
    Ok((h, n, MD1_HEADER_BITS + MD1_N_BITS + MD1_DEPTH_BITS))
}

/// P⁺ from a convention card's carried run (spec §3 "Rebuilt before md-codec
/// decodes"): the carried md1 header with its divergent bit set when n ≥ 2,
/// n, the n rebuilt paths (one shared path when n = 1), then the rest of the
/// run unchanged, padding included. `rounds` is the header's rounds field;
/// a seat not below n is ignored here and refused after the payload.
pub fn rebuild_pplus(
    run: &BitRun,
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<BitRun, Error> {
    rebuild_pplus_at(run, crate::layout::PURPOSE_NUMBER, rounds, network)
}

/// [`rebuild_pplus`] at purpose number `purpose`: the decoder passes the
/// card's own ([`Header::purpose_number`], spec §3 "Rebuilt before md-codec
/// decodes": "Pr from the card's purpose number, the coin type from
/// `--network`").
pub fn rebuild_pplus_at(
    run: &BitRun,
    purpose: u32,
    rounds: Option<&[SeatRound]>,
    network: Network,
) -> Result<BitRun, Error> {
    let (h, n, rest) = read_carried_prefix(run)?;
    let decl = convention_path_decl_at(purpose, n, rounds, network)?;
    let mut w = BitWriter::new();
    md_codec::Header {
        version: h.version,
        divergent_paths: n >= 2,
    }
    .write(&mut w);
    decl.write(&mut w).map_err(md_err)?;
    let tail = run.tail(rest);
    re_emit_bits(&mut w, tail.bytes(), tail.bit_len()).map_err(md_err)?;
    let bit_len = w.bit_len();
    BitRun::new(&w.into_bytes(), bit_len)
}

/// Refuses a payload (`which` is "P" or "P⁺") longer than [`MAX_TOTAL_BITS`]
/// (spec §3: `total_bits` ≤ 20,480).
pub fn check_total_bits(which: &'static str, bits: usize) -> Result<(), Error> {
    if bits > MAX_TOTAL_BITS {
        return Err(Error::TotalBitsCap { which, bits });
    }
    Ok(())
}

/// The decoded payload of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    /// The md1 payload as md-codec decodes it: P⁺'s under the path
    /// convention (explicit Refugium paths), P's otherwise.
    pub descriptor: Descriptor,
    /// P, the canonical carried payload (path-less under the convention),
    /// exactly `total_bits` long.
    pub p: BitRun,
    /// P⁺, under the path convention.
    pub p_plus: Option<BitRun>,
    /// The zero bits after P in the run.
    pub pad_bits: usize,
}

/// The padding a chunked card writes after P (spec §3 *Chunked form*, errata E25): the zero bits
/// that bring `offset + p_bits` to a whole byte, where `offset` is where P
/// starts in the content (the header's symbols).
pub fn chunked_pad(offset: usize, p_bits: usize) -> usize {
    (8 - (offset + p_bits) % 8) % 8
}

/// Decodes a card's payload run (every bit after the header's pad) under
/// `header`'s path-convention flag and rounds: the payload-layer rules of the
/// checklist (step 2, see the module doc). `network` gives the coin type of
/// the rebuilt paths. [`PayloadForm::Chunked`] is refused
/// ([`Error::ChunkedFormNeedsBits`]): a chunked card's padding depends on
/// where P starts in its content, which a bare run does not carry; decode it
/// through [`decode_card_bits`].
pub fn decode_payload_run(
    run: &BitRun,
    header: &Header,
    form: PayloadForm,
    network: Network,
) -> Result<Payload, Error> {
    if form == PayloadForm::Chunked {
        return Err(Error::ChunkedFormNeedsBits);
    }
    decode_payload_at(run, 0, header, form, None, network)
}

/// The payload layer's rules on one shape's run (every bit after P left to
/// the caller): md1's version, P⁺ rebuilt at the shape's card seats
/// (`seats`, shape 0's when `None`) under the convention, strict decode,
/// the canonical forms, the caps, the closed TLV set, the use site and the
/// convention written out. Returns the descriptor, P and P⁺.
fn decode_payload_core(
    run: &BitRun,
    header: &Header,
    seats: Option<&[u8]>,
    network: Network,
) -> Result<(Descriptor, BitRun, Option<BitRun>), Error> {
    // Spec §3 "Versioning": mr checks the carried md1 version itself, before
    // md-codec sees the bits.
    md1_version(run)?;
    let rounds = header.rounds.as_deref();
    let (descriptor, p, p_plus) = if let Some(purpose) = header.purpose_number() {
        let built = match seats {
            Some(seats) => rebuild_pplus_seats(run, purpose, seats, rounds, network)?,
            None => rebuild_pplus_at(run, purpose, rounds, network)?,
        };
        let d = decode_payload(built.bytes(), built.bit_len()).map_err(md_err)?;
        let pp = encode(&d)?;
        if !built.starts_with(&pp) {
            return Err(Error::PayloadNotCanonical);
        }
        let p = carried_bits(&d, true)?;
        (d, p, Some(pp))
    } else {
        let d = decode_payload(run.bytes(), run.bit_len()).map_err(md_err)?;
        let p = encode(&d)?;
        (d, p, None)
    };
    check_total_bits("P", p.bit_len())?;
    if let Some(pp) = &p_plus {
        check_total_bits("P⁺", pp.bit_len())?;
    }
    if !run.starts_with(&p) {
        return Err(Error::PayloadNotCanonical);
    }
    check_tlv_set(&descriptor, header.path_convention)?;
    if descriptor.use_site_path != UseSitePath::standard_multipath() {
        return Err(Error::UseSiteNotStandard(use_site_text(
            &descriptor.use_site_path,
        )));
    }
    if !header.path_convention && is_convention_written_out(&descriptor)? {
        return Err(Error::ConventionWrittenOut);
    }
    Ok((descriptor, p, p_plus))
}

/// [`decode_payload_run`] for the last (or only) shape, its run starting
/// `offset` bits into the card's content (the chunked padding depends on
/// it), at card seats `seats` (shape 0's when `None`).
fn decode_payload_at(
    run: &BitRun,
    offset: usize,
    header: &Header,
    form: PayloadForm,
    seats: Option<&[u8]>,
    network: Network,
) -> Result<Payload, Error> {
    let (descriptor, p, p_plus) = decode_payload_core(run, header, seats, network)?;
    let pad_bits = run.bit_len() - p.bit_len();
    if (p.bit_len()..run.bit_len()).any(|i| run.bit(i) == Some(true)) {
        return Err(Error::PayloadNotCanonical);
    }
    match form {
        PayloadForm::Single if pad_bits > SINGLE_PAD_MAX => {
            return Err(Error::PayloadPadding {
                bits: pad_bits,
                max: SINGLE_PAD_MAX,
            });
        }
        PayloadForm::Chunked => {
            let want = chunked_pad(offset, p.bit_len());
            if pad_bits != want {
                return Err(Error::ChunkedPadding {
                    bits: pad_bits,
                    want,
                });
            }
        }
        PayloadForm::Single => {}
    }
    Ok(Payload {
        descriptor,
        p,
        p_plus,
        pad_bits,
    })
}

/// Shape k < K − 1's payload, exactly `total_bits_k` long: canonical rule 6
/// (spec §3 *Shapes*: "total_bits_k ≠ P_k's canonical length" refused).
fn decode_payload_exact(
    run: &BitRun,
    k: usize,
    header: &Header,
    seats: Option<&[u8]>,
    network: Network,
) -> Result<Payload, Error> {
    let (descriptor, p, p_plus) = decode_payload_core(run, header, seats, network)?;
    if p.bit_len() != run.bit_len() {
        return Err(Error::ShapeLength {
            shape: k,
            written: run.bit_len(),
            canonical: p.bit_len(),
        });
    }
    Ok(Payload {
        descriptor,
        p,
        p_plus,
        pad_bits: 0,
    })
}

/// Spec §3 "Closed TLV set (D)": Fingerprints (0x01), Pubkeys (0x02) and,
/// without the path convention, OriginPathOverrides (0x03). UseSitePathOverrides
/// (0x00) and any other tag, including one md-codec keeps as unknown, are
/// refused.
fn check_tlv_set(d: &Descriptor, path_convention: bool) -> Result<(), Error> {
    if d.tlv.use_site_path_overrides.is_some() {
        return Err(Error::UseSiteOverrideTlv);
    }
    if let Some((tag, _, _)) = d.tlv.unknown.first() {
        return Err(Error::UnknownTlv(*tag));
    }
    if path_convention && d.tlv.origin_path_overrides.is_some() {
        return Err(Error::OriginOverrideUnderConvention);
    }
    Ok(())
}

/// A use-site path as BIP 389 text (`/<0;1>/*`).
pub fn use_site_text(u: &UseSitePath) -> String {
    let step = |h: bool, v: u32| if h { format!("{v}'") } else { v.to_string() };
    let mut s = String::new();
    if let Some(alts) = &u.multipath {
        let a: Vec<String> = alts.iter().map(|a| step(a.hardened, a.value)).collect();
        s.push_str(&format!("/<{}>", a.join(";")));
    }
    s.push_str(if u.wildcard_hardened { "/*'" } else { "/*" });
    s
}

/// Every key's resolved origin path, as md-codec resolves it
/// (`expand_per_at_n`: an OriginPathOverrides entry over the path
/// declaration), with an elided (empty) path read as the wrapper's canonical
/// origin, as md-codec's policy id reads it.
pub fn resolved_paths(d: &Descriptor) -> Result<Vec<OriginPath>, Error> {
    let keys = md_codec::canonicalize::expand_per_at_n(d).map_err(md_err)?;
    Ok(keys
        .into_iter()
        .map(|k| {
            if k.origin_path.components.is_empty() {
                md_codec::canonical_origin::canonical_origin(&d.tree).unwrap_or(k.origin_path)
            } else {
                k.origin_path
            }
        })
        .collect())
}

/// A card's seats as one list, card seat 0 … m − 1 (plan D3, O5): each seat's
/// resolved origin path, its Fingerprints TLV entry, its Pubkeys TLV entry
/// (as an xpub at the seat's path) and the seats nothing on the card ties a
/// plate's key to ([`crate::seating::untied_possible_seats`]). On a
/// one-shape card it is [`CardSeats::of_descriptor`] over shape 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSeats {
    /// Each card seat's resolved origin path.
    pub paths: Vec<OriginPath>,
    /// Each card seat's declared master fingerprint (Fingerprints TLV).
    pub fingerprints: Vec<Option<bitcoin::bip32::Fingerprint>>,
    /// Each card seat's Pubkeys TLV entry, as an xpub at the seat's origin
    /// (depth and child number from the path; its
    /// network kind is mainnet's, which a reader that knows the network
    /// replaces).
    pub xpubs: Vec<Option<bitcoin::bip32::Xpub>>,
    /// The card seats with no Pubkeys TLV entry.
    pub untied: std::collections::BTreeSet<u8>,
}

impl CardSeats {
    /// The seats of one payload `d`: [`resolved_paths`], its Fingerprints
    /// and Pubkeys TLVs and [`crate::seating::untied_possible_seats`], as
    /// they are today, convention or not.
    pub fn of_descriptor(d: &Descriptor) -> Result<CardSeats, Error> {
        let paths = resolved_paths(d)?;
        let n = paths.len();
        let fp = |i: usize| {
            d.tlv
                .fingerprints
                .as_ref()
                .and_then(|v| v.iter().find(|(k, _)| usize::from(*k) == i))
                .map(|(_, f)| bitcoin::bip32::Fingerprint::from(*f))
        };
        let xpub = |i: usize| {
            let bytes = d
                .tlv
                .pubkeys
                .as_ref()?
                .iter()
                .find(|(k, _)| usize::from(*k) == i)
                .map(|(_, b)| *b)?;
            key_xpub(&bytes, &paths[i])
        };
        Ok(CardSeats {
            fingerprints: (0..n).map(fp).collect(),
            xpubs: (0..n).map(xpub).collect(),
            untied: crate::seating::untied_possible_seats(d)?,
            paths,
        })
    }
}

/// A Pubkeys TLV entry (chain code ‖ compressed key) as an xpub at `path`.
fn key_xpub(entry: &md_codec::AccountKey, path: &OriginPath) -> Option<bitcoin::bip32::Xpub> {
    let path = crate::hot::derivation_path(path);
    let mut cc = [0u8; 32];
    cc.copy_from_slice(&entry.key[..32]);
    Some(bitcoin::bip32::Xpub {
        network: bitcoin::NetworkKind::Main,
        depth: path.len() as u8,
        // A key at an empty path is a master key, which has no parent.
        parent_fingerprint: if path.is_empty() {
            bitcoin::bip32::Fingerprint::default()
        } else {
            entry.parent_fingerprint.into()
        },
        child_number: path
            .as_ref()
            .last()
            .copied()
            .unwrap_or(bitcoin::bip32::ChildNumber::Normal { index: 0 }),
        public_key: bitcoin::secp256k1::PublicKey::from_slice(&entry.key[32..]).ok()?,
        chain_code: cc.into(),
    })
}

/// Spec §3 "Cards without the convention": every one of the n resolved paths
/// has the form `m/270028'/c'/(32·r_i + i)'` for one c of 0 or 1.
fn is_convention_written_out(d: &Descriptor) -> Result<bool, Error> {
    Ok(convention_form(d)?.is_some())
}

/// The coin type c and each seat's round r_i when every one of `d`'s n
/// resolved paths has the convention's form `m/270028'/c'/(32·r_i + i)'`,
/// for one c of 0 or 1 (spec §3 "Cards without the convention", spec PR 35:
/// the purpose number version 0 writes; `upgrade` writes such an md1 as the
/// flag, the purpose number and the rounds); `None` otherwise, so an md1 at
/// any other purpose (BIP 84's `m/84'/0'/0'`, or the build's old 499')
/// keeps its explicit paths.
pub fn convention_form(d: &Descriptor) -> Result<Option<(u32, Vec<u32>)>, Error> {
    let paths = resolved_paths(d)?;
    let mut coin = None;
    let mut rounds = Vec::with_capacity(paths.len());
    for (i, p) in paths.iter().enumerate() {
        let [pr, c, last] = p.components.as_slice() else {
            return Ok(None);
        };
        let ok = pr.hardened
            && pr.value == crate::layout::PURPOSE_NUMBER
            && c.hardened
            && c.value <= 1
            && last.hardened
            && last.value as usize % 32 == i;
        if !ok || coin.is_some_and(|x| x != c.value) {
            return Ok(None);
        }
        coin = Some(c.value);
        rounds.push(last.value / 32);
    }
    Ok(coin.map(|c| (c, rounds)))
}

/// A decoded card's warnings: decodable, printed by `decode` and `verify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// Two seats share a resolved origin path (spec §4: `upgrade` "only
    /// warns *(default)* when two stored `@i` share a resolved origin path").
    SharedOriginPath {
        /// The first seat.
        a: u8,
        /// The second seat.
        b: u8,
        /// The path.
        path: String,
    },
    /// The template has a hash fragment (spec §4, r45 M-2, r46 M-2): the
    /// card decodes, and the recovery verbs print this warning. The field is
    /// the first fragment in script order.
    HashFragment(&'static str),
    /// The card's explicit origin paths all carry one coin type that the
    /// network it is read on does not use (errata E51 item 10, review
    /// r1-I-2).
    CoinType {
        /// The coin type the paths carry.
        coin: u32,
        /// The network the card is read on.
        network: crate::Network,
        /// Whether `--network` was given.
        given: bool,
        /// The form of the rerun the warning names (spec §7 `--network`
        /// *The tip in a rerun*, text (d)).
        rerun: crate::plates::Rerun,
    },
    /// One seat's origin path carries the other network's coin type, on a
    /// card whose paths do not all carry one (errata E118;
    /// [`crate::network::mixed_coin_seats`]).
    CoinTypeSeat {
        /// The seat.
        seat: u8,
        /// Its path's coin type.
        coin: u32,
        /// The network the card is read on.
        network: crate::Network,
    },
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Warning::SharedOriginPath { a, b, path } => write!(
                f,
                "@{a} and @{b} share the origin path {path}: mk1 plates cannot be told apart by path, so seating needs fingerprints or seeds (spec §4)"
            ),
            Warning::HashFragment(_) => f.write_str(
                "this card's template has a hash fragment: a path through it needs a preimage no kit holds, and mr's tests count it as never spendable",
            ),
            Warning::CoinTypeSeat {
                seat,
                coin,
                network,
            } => write!(
                f,
                "seat @{seat}'s origin path carries coin type {coin}' ({}), but --network is \
                 {network}: the card keeps the path as written and gives {network} keys and \
                 addresses",
                crate::network::coin_networks(*coin)
            ),
            Warning::CoinType {
                coin,
                network,
                given,
                rerun,
            } => {
                let other = crate::network::coin_networks(*coin);
                let other_or = if *coin == 0 {
                    "mainnet"
                } else {
                    "signet, testnet or regtest"
                };
                write!(
                    f,
                    "this card's origin paths carry coin type {coin}' ({other}), but --network is \
                     {network}{}: the card is read on {network}{}; if the wallet is on {other_or}, \
                     rerun with {}",
                    if *given { "" } else { " (the default)" },
                    if *given { ", as given" } else { "" },
                    match (*coin == 0, rerun) {
                        (true, crate::plates::Rerun::Bare) => "`--network main`",
                        (true, crate::plates::Rerun::Tip) => {
                            "`--network main` and a mainnet tip in `--height` and `--time`"
                        }
                        (false, crate::plates::Rerun::Bare) => {
                            "`--network signet`, `--network testnet` or `--network regtest`"
                        }
                        (false, crate::plates::Rerun::Tip) => {
                            "`--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`"
                        }
                    }
                )
            }
        }
    }
}

/// An origin path as BIP 32 text (`m/48'/1'/0'/2'`).
pub fn path_text(p: &OriginPath) -> String {
    let mut s = String::from("m");
    for c in &p.components {
        s.push_str(&format!(
            "/{}{}",
            c.value,
            if c.hardened { "'" } else { "" }
        ));
    }
    s
}

/// A decoded card: every rule of the checklist passed.
///
/// Its identity ([`Card::set_id`], [`Card::digest`]; spec §3 "Identity",
/// "Card digest") is computed from the decoded content, so it does not depend
/// on the form the card was read in or on the network.
#[derive(Debug, Clone)]
pub struct Card {
    /// The epoch header.
    pub header: Header,
    /// Lh, the header's field bits without its pad.
    pub header_bit_len: usize,
    /// The payload.
    pub payload: Payload,
    /// Each seat's letter (the seat map, implied or written).
    pub seat_letters: Vec<u8>,
    /// Warnings (the card decodes).
    pub warnings: Vec<Warning>,
    evaluator: Evaluator,
    set_id: SetId,
    digest: CardDigest,
    card_seats: CardSeats,
    /// Shape 0's display id.
    display_id: [u8; 4],
    /// Shapes 1 … K − 1 (spec §3 *Shapes*).
    shapes: Vec<ShapeData>,
}

/// A shape k ≥ 1 of a decoded card.
#[derive(Debug, Clone)]
struct ShapeData {
    payload: Payload,
    evaluator: Evaluator,
    display_id: [u8; 4],
}

/// The (0, 0) md1 card a card prints (spec §3: "Every md1 card `mr` prints
/// outside `create` … is re-serialised with `encode_payload_unadmitted` and
/// the matching unadmitted string form").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md1Card {
    /// The md1 strings: one, or md-codec's chunk set over the unadmitted
    /// bytes when P⁺ does not fit one string.
    pub strings: Vec<String>,
    /// md-codec's mint-time refusal of this descriptor, when its admitting
    /// encoder would refuse it (spec §3: "the verb prints the card with a
    /// warning naming the rule, and never fails on it").
    pub mint_refusal: Option<String>,
}

impl Md1Card {
    /// The warning a verb prints beside the card (*default* text).
    pub fn warning(&self) -> Option<String> {
        self.mint_refusal.as_ref().map(|r| {
            format!(
                "md-codec's mint policy would refuse this md1 today ({r}); it is printed unadmitted because the card already exists"
            )
        })
    }
}

impl Card {
    /// The card's set id (spec §3 "Identity": `SHA-256("mr1/set" ‖
    /// preimage)`, 8 bytes; §9 Q1 closed).
    pub fn set_id(&self) -> SetId {
        self.set_id
    }

    /// The card digest (spec §3 "Card digest"): names this engraving.
    pub fn digest(&self) -> CardDigest {
        self.digest
    }

    /// The evaluator of the card's slot table.
    pub fn evaluator(&self) -> &Evaluator {
        &self.evaluator
    }

    /// This card with its evaluator rebuilt, as recovery builds it, with
    /// another [`crate::eval::Lowering`]: a test hook for the verbs' wiring
    /// of the written-form assertion (spec §5a; review m-2 of the spec PR 40
    /// build), which no verb calls.
    #[doc(hidden)]
    pub fn with_lowering(mut self, lowering: crate::eval::Lowering) -> Result<Card, Error> {
        let ev = &self.evaluator;
        let rows = (1..ev.slot_count()).map(|s| ev.row(s)).collect();
        let (s_total, base) = ev.chain_layout();
        self.evaluator =
            Evaluator::from_walk_lowered(ev.walk().clone(), ev.axis(), rows, false, lowering)?
                .with_chain(s_total, base);
        Ok(self)
    }

    /// The template's unit walk.
    pub fn walk(&self) -> &Walk {
        self.evaluator.walk()
    }

    /// The embedded md1 payload (P⁺'s under the path convention).
    pub fn descriptor(&self) -> &Descriptor {
        &self.payload.descriptor
    }

    /// K, the card's number of shapes.
    pub fn shape_count(&self) -> usize {
        1 + self.shapes.len()
    }

    /// Shape k (0 … K − 1); past the last shape, T14's usage text.
    pub fn shape(&self, k: usize) -> Result<CardShape<'_>, Error> {
        if k >= self.shape_count() {
            return Err(Error::ShapeIndex {
                k,
                shapes: self.shape_count(),
            });
        }
        Ok(CardShape { card: self, k })
    }

    /// The card's seats, card seat 0 … m − 1 ([`CardSeats`]), computed once
    /// at decode.
    pub fn card_seats(&self) -> &CardSeats {
        &self.card_seats
    }

    /// Member (0, 0)'s descriptor and the card seat of each of its `@j`: the
    /// payload's own on every card but an addendum, whose first wallet is on
    /// address chains 2·σ_base and 2·σ_base + 1 (its `sigma_base`), never the
    /// payload's 0 and 1 (errata E164). Refuses
    /// [`Error::LianaMd1OnlyAtOrigin`] on an addendum whose internal key is
    /// `UNSPENDABLE(liana)`: no md1 card holds its first wallet.
    pub fn first_member(&self) -> Result<(Descriptor, Vec<u8>), Error> {
        let seats = self.shape(0)?.seats();
        if !matches!(self.header.link, Some(header::CardLink::Addendum { .. })) {
            return Ok((self.payload.descriptor.clone(), seats));
        }
        let member = self.evaluator.member(0, 0)?;
        let (d, order) = crate::render::member_md1(&self.payload.descriptor, &member)?;
        let seats = order
            .iter()
            .map(|j| seats.get(usize::from(*j)).copied().unwrap_or(*j))
            .collect();
        Ok((d, seats))
    }

    /// The address chains of member (0, 0) on an addendum (receive, change);
    /// `None` on any other card, where they are 0 and 1.
    pub fn addendum_chains(&self) -> Option<(u32, u32)> {
        match self.header.link {
            Some(header::CardLink::Addendum { sigma_base, .. }) => {
                let c = 2 * u32::from(sigma_base);
                Some((c, c + 1))
            }
            _ => None,
        }
    }

    /// The (0, 0) md1 card: member (0, 0) ([`Card::first_member`]) as an md1
    /// string through the unadmitted encoder, chunked through
    /// `chunk::split_unadmitted` when it does not fit one string, with the
    /// mint policy's refusal as a warning.
    pub fn md1_00(&self) -> Result<Md1Card, Error> {
        md1_card(&self.first_member()?.0)
    }

    /// The "(0, 0) md1 card:" lines of `create`, `upgrade` and `decode`: the
    /// strings, and on an addendum what its key plates' ties say of it; on an
    /// addendum that has no md1 card, why. With the mint policy's warning.
    pub fn md1_00_lines(&self) -> Result<(Vec<String>, Option<String>), Error> {
        let chains = self.addendum_chains();
        match (self.md1_00(), chains) {
            (Err(Error::LianaMd1OnlyAtOrigin), Some((c, d))) => {
                Ok((vec![crate::chain_text::md1_00_none(c, d)], None))
            }
            (md1, chains) => {
                let md1 = md1?;
                let mut v = vec!["(0, 0) md1 card:".to_owned()];
                v.extend(md1.strings.iter().map(|s| format!("  {s}")));
                if let Some((c, d)) = chains {
                    v.push(crate::chain_text::md1_00_addendum(c, d));
                }
                Ok((v, md1.warning()))
            }
        }
    }

    /// The "(0, 0) policy id:" line of `decode` and `verify`.
    pub fn policy_id_00_line(&self) -> String {
        let d = match self.first_member() {
            Ok((d, _)) => d,
            Err(_) => return "(0, 0) policy id: none (no md1 card holds this wallet)".to_owned(),
        };
        match md_codec::compute_wallet_policy_id(&d) {
            Ok(id) => format!(
                "(0, 0) policy id: {}",
                bitcoin::hex::DisplayHex::to_lower_hex_string(&id.as_bytes()[..])
            ),
            Err(e) => format!("(0, 0) policy id: none ({e})"),
        }
    }
}

/// One shape of a card (spec §3 *Shapes*): shape 0 is the card's own
/// fields ([`Card::evaluator`], [`Card::descriptor`], [`Card::payload`]).
pub struct CardShape<'a> {
    card: &'a Card,
    k: usize,
}

impl<'a> CardShape<'a> {
    /// The shape's index k.
    pub fn index(&self) -> usize {
        self.k
    }

    fn data(&self) -> Option<&'a ShapeData> {
        self.k.checked_sub(1).map(|j| &self.card.shapes[j])
    }

    /// The shape's evaluator (its chain at base_k of S_total).
    pub fn evaluator(&self) -> &'a Evaluator {
        self.data().map_or(&self.card.evaluator, |d| &d.evaluator)
    }

    /// The shape's payload descriptor (P⁺_k's under the convention, its
    /// own `@j` at their card seats' paths).
    pub fn descriptor(&self) -> &'a Descriptor {
        &self.payload().descriptor
    }

    /// The shape's payload.
    pub fn payload(&self) -> &'a Payload {
        self.data().map_or(&self.card.payload, |d| &d.payload)
    }

    /// The shape's slot table.
    pub fn table(&self) -> &'a header::SlotTable {
        match self.k {
            0 => &self.card.header.table,
            k => &self.card.header.more_shapes[k - 1].table,
        }
    }

    /// The shape's own-wallet field.
    pub fn own_wallet(&self) -> Option<&'a Vec<header::OwnMark>> {
        match self.k {
            0 => self.card.header.own_wallet.as_ref(),
            k => self.card.header.more_shapes[k - 1].own_wallet.as_ref(),
        }
    }

    /// The card seat of each of the shape's own `@j` (shape 0: `@j` is card
    /// seat j, but on an addendum, whose shape 0 writes its mapping).
    pub fn seats(&self) -> Vec<u8> {
        match self.k {
            0 => match &self.card.header.shape0_mapping {
                Some(m) => m.clone(),
                None => (0..self.card.payload.descriptor.n).collect(),
            },
            k => self.card.header.more_shapes[k - 1].mapping.clone(),
        }
    }

    /// The shape's display id (spec §3 *Shapes*, "Per-shape display id").
    pub fn display_id(&self) -> [u8; 4] {
        self.data().map_or(self.card.display_id, |d| d.display_id)
    }

    /// The display id as printed: 8 lower-case hex digits.
    pub fn display_hex(&self) -> String {
        let id = self.display_id();
        format!("{:02x}{:02x}{:02x}{:02x}", id[0], id[1], id[2], id[3])
    }

    /// The shape as every verb names it: "shape k (id 3f2a9c01)" (spec §3
    /// *Shapes*, "Per-shape display id").
    pub fn label(&self) -> String {
        format!("shape {} (id {})", self.k, self.display_hex())
    }

    /// `text` (a template or unit text in the shape's own `@j`) with each
    /// `@j` written as its card seat (spec §3 *Shapes*: "A shape's template
    /// is typed in card seats"); shape 0's are the card seats already.
    pub fn in_card_seats(&self, text: &str) -> String {
        in_card_seats(text, &self.seats())
    }

    /// The shape's [`crate::paths::CardSeatMap`] (its [`CardShape::seats`]):
    /// the one mapping every reader of its key sets uses (J3 plan
    /// must-decide `mr-fold-j3-r4-renumbered-shape-mapping`).
    pub fn card_seat_map(&self) -> crate::paths::CardSeatMap {
        crate::paths::CardSeatMap::new(self.seats())
    }
}

/// `text` with each placeholder `@j` (decimal) written `@<seats[j]>`; a
/// `@j` past `seats` is kept.
pub fn in_card_seats(text: &str, seats: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            continue;
        }
        let j: usize = rest[..digits].parse().unwrap_or(usize::MAX);
        match seats.get(j) {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str(&rest[..digits]),
        }
        rest = &rest[digits..];
    }
    out.push_str(rest);
    out
}

/// Any descriptor as a printed md1 card (spec §3; `member --as md1` prints a
/// member's this way): the unadmitted encoder, one string or md-codec's
/// chunk set over the unadmitted bytes, with the mint policy's refusal as a
/// warning. [`Card::md1_00`] is this over the card's payload.
pub fn md1_card(d: &Descriptor) -> Result<Md1Card, Error> {
    let (bytes, bits) = encode_payload_unadmitted(d).map_err(md_err)?;
    let strings = match md_codec::codex32::wrap_payload(&bytes, bits) {
        Ok(s) => vec![s],
        Err(md_codec::Error::PayloadTooLongForSingleString { .. }) => {
            md_codec::chunk::split_unadmitted(d).map_err(md_err)?
        }
        Err(e) => return Err(md_err(e)),
    };
    Ok(Md1Card {
        strings,
        mint_refusal: mint_refusal(d),
    })
}

/// `create`'s mint through md-codec's **admitting** encoder (spec §3:
/// "`create` still mints through the admitting encoder, whose bytes are the
/// same"; FOLLOWUPS `mr-m13a-create-mints-admitting`): md-codec's
/// authoring check (`md_codec::authoring::validate`: a miniscript policy, a
/// recorded origin for every key on the card) and mint policy must admit `d`,
/// and its admitted bytes must equal the unadmitted
/// ones P is computed from. The admitted bytes are compared and discarded:
/// P never comes from them.
pub fn mint_check(d: &Descriptor) -> Result<(), Error> {
    md_codec::authoring::validate(d).map_err(|e| {
        // md-codec's NotMiniscript also covers a typed script over a
        // resource limit (201 opcodes); name mr's own cause then.
        let a = crate::eval::member_analysis(&d.tree);
        match (&e, a.type_error, a.size_error.or(a.sanity_error)) {
            (md_codec::authoring::AuthoringError::NotMiniscript { .. }, None, Some(r)) => {
                Error::MintRefused(format!("not sane miniscript: {r}"))
            }
            _ => Error::MintRefused(e.to_string()),
        }
    })?;
    let admitted = md_codec::encode_payload(d).map_err(|e| Error::MintRefused(e.to_string()))?;
    let unadmitted = encode_payload_unadmitted(d).map_err(md_err)?;
    if admitted != unadmitted {
        return Err(Error::MintRefused(
            "its admitted bytes differ from the unadmitted bytes the card carries".into(),
        ));
    }
    Ok(())
}

/// The payload `create` writes for a template (spec §3, §5c): the template's
/// descriptor `template` (stored numbering, any keys) with its paths
/// replaced by the path convention's at `rounds`, no Pubkeys TLV, and the
/// Fingerprints TLV of `fingerprints` (one per stored seat) unless `None`
/// (`--no-fingerprints`).
pub fn create_payload(
    template: &Descriptor,
    rounds: Option<&[SeatRound]>,
    fingerprints: Option<&[bitcoin::bip32::Fingerprint]>,
    network: Network,
) -> Result<Descriptor, Error> {
    let mut d = with_convention_paths(template, rounds, network)?;
    d.tlv = md_codec::TlvSection::new_empty();
    if let Some(fps) = fingerprints {
        if fps.len() != usize::from(d.n) {
            return Err(Error::HeaderEncode(format!(
                "{} fingerprints for {} seats",
                fps.len(),
                d.n
            )));
        }
        d.tlv.fingerprints = Some(
            fps.iter()
                .enumerate()
                .map(|(i, f)| (i as u8, f.to_bytes()))
                .collect(),
        );
    }
    Ok(d)
}

/// md-codec's mint-time admission of `d`, asked only to name the rule a
/// printed md1 card breaks: its bytes are discarded, and P never comes from
/// it (spec §3: "P is never computed with md-codec's admitting encoder").
fn mint_refusal(d: &Descriptor) -> Option<String> {
    md_codec::encode_payload(d).err().map(|e| e.to_string())
}

/// The two M6 rules the header alone decides (FOLLOWUPS
/// `mr-m6-header-decidable-rules`): a horizon on a card with no epoch axis
/// (spec §3: "the flag is refused on a card with no epoch axis"), and an
/// anchor present without its delta (spec §3: "an anchor present without its
/// delta"). Height first, then time.
pub fn check_header_flags(h: &Header) -> Result<(), Error> {
    let axes: Vec<&EpochAxis> = std::iter::once(&h.axis)
        .chain(h.more_shapes.iter().map(|s| &s.axis))
        .collect();
    // Only a first card (no link field) refuses a horizon with no epoch
    // axis: an addendum carries its parent's horizon and a successor its
    // predecessor's (or a room successor its `--horizon`), whether or not
    // its own shapes have an epoch axis (spec §3 *Horizon*, §5d; owner
    // rulings 2026-10-15, J1 plan Q3 and Q16 = B3).
    let first_card = h.link.is_none();
    if h.horizon.is_some() && first_card && !axes.iter().any(|a| a.has_axis()) {
        return Err(Error::HorizonNoEpochAxis);
    }
    for axis in axes {
        if axis.anchor_height.is_some() && axis.delta_height.is_none() {
            return Err(Error::AnchorWithoutDelta("height"));
        }
        if axis.anchor_time.is_some() && axis.delta_time.is_none() {
            return Err(Error::AnchorWithoutDelta("time"));
        }
    }
    Ok(())
}

/// Decodes a single `mr1` string: the string layer ([`crate::codex32`]), then
/// [`decode_card_symbols`].
pub fn decode_string(s: &str, network: Network) -> Result<Card, Error> {
    let symbols = crate::codex32::unwrap(s)?;
    decode_card_symbols(&symbols, PayloadForm::Single, network)
}

/// Decodes a card from its data symbols: the whole checklist, in the order of
/// the module doc. `network` gives the coin type of the rebuilt paths (a
/// card's bytes do not depend on it). [`PayloadForm::Chunked`] is refused
/// ([`Error::ChunkedFormNeedsBits`]): a chunk set reassembles to whole
/// bytes, not symbols; decode it through [`crate::chunked::decode_chunks`]
/// or [`decode_card_bits`].
pub fn decode_card_symbols(
    symbols: &[u8],
    form: PayloadForm,
    network: Network,
) -> Result<Card, Error> {
    if form == PayloadForm::Chunked {
        return Err(Error::ChunkedFormNeedsBits);
    }
    decode_card_bits(&BitRun::from_symbols(symbols)?, form, network)
}

/// Decodes a card from its bits: the header's symbols, then the payload run.
/// This is the chunked form's entry point (FOLLOWUPS
/// `mr-m8-chunked-payload-form`): a chunk set reassembles to whole bytes,
/// generally not whole symbols. The whole checklist, in the order of the
/// module doc.
pub fn decode_card_bits(run: &BitRun, form: PayloadForm, network: Network) -> Result<Card, Error> {
    // 1. The header. Its symbols are read from the run zero-filled to a
    // symbol boundary; a header that ends in that fill leaves no payload,
    // which step 2 refuses.
    let hd = header::decode(&run.to_symbols(), &CardRows)?;
    let h = hd.header;
    check_header_flags(&h)?;
    let k_count = h.shape_count();

    // 2. The payloads, P_0 ‖ … ‖ P_{K−1} (spec §3 *Shapes*): every shape
    // but the last exactly total_bits_k long, the last up to the final pad.
    let mut pos = hd.symbols * header::SYMBOL_BITS;
    let mut payloads: Vec<Payload> = Vec::with_capacity(k_count);
    for k in 0..k_count {
        let seats = match k.checked_sub(1) {
            Some(j) => Some(h.more_shapes[j].mapping.as_slice()),
            // An addendum's shape 0 writes its mapping (spec §5d).
            None => h.shape0_mapping.as_deref(),
        };
        let last = k + 1 == k_count;
        let sub = if last {
            run.tail(pos)
        } else {
            let len = hd.total_bits[k];
            if pos + len > run.bit_len() {
                return Err(Error::PayloadDecode(format!(
                    "the card ends inside shape {k}'s payload"
                )));
            }
            BitRun::new(run.tail(pos).bytes(), len)?
        };
        // Canonical rule 4: n_k is P_k's md1 n.
        if let Some(seats) = seats {
            let n = carried_n(&sub)?;
            if usize::from(n) != seats.len() {
                return Err(Error::ShapeSeatCount {
                    shape: k,
                    written: seats.len() as u8,
                    n,
                });
            }
        }
        let payload = if last {
            decode_payload_at(&sub, pos, &h, form, seats, network)?
        } else {
            decode_payload_exact(&sub, k, &h, seats, network)?
        };
        pos += sub.bit_len();
        payloads.push(payload);
    }
    let d = &payloads[0].descriptor;

    // 3. The seats.
    let shape_seats: Vec<Vec<u8>> = (0..k_count)
        .map(|k| match k {
            0 => h
                .shape0_mapping
                .clone()
                .unwrap_or_else(|| (0..payloads[0].descriptor.n).collect()),
            k => h.more_shapes[k - 1].mapping.clone(),
        })
        .collect();
    // A mapped shape 0 (an addendum's) reads as a card of several shapes.
    let mapped = k_count > 1 || h.is_addendum();
    let seat_letters = if mapped {
        card_seat_letters(&h, &shape_seats)?
    } else {
        seat_letters(&h, d.n)?
    };
    let m = seat_letters.len();
    if let Some(r) = h
        .rounds
        .as_deref()
        .and_then(|r| r.iter().find(|e| usize::from(e.seat) >= m))
    {
        return Err(Error::RoundsSeatNotBelowN {
            seat: r.seat,
            n: m as u8,
        });
    }
    // On an addendum, rules 4 and 9 apply to shape 0 too (spec §3 *Shapes*).
    let first = if h.is_addendum() { 0 } else { 1 };
    for k in first..k_count {
        check_shape_order(k, &payloads[k].descriptor.tree, &shape_seats[k])?;
    }
    let ps: Vec<BitRun> = payloads.iter().map(|p| p.p.clone()).collect();
    if k_count > 1 {
        // Canonical rule 10: two shapes with equal B_k.
        let blocks = (0..k_count)
            .map(|k| identity::shape_block(&h, &CardRows, k, &ps[k]))
            .collect::<Result<Vec<_>, _>>()?;
        for b in 1..k_count {
            if let Some(a) = (0..b).find(|&a| blocks[a] == blocks[b]) {
                return Err(Error::EqualShapes { a, b });
            }
        }
        check_shape_tlvs(&payloads, &shape_seats, m)?;
    }
    check_bundle_child_seats(&h, &seat_letters)?;
    if !mapped {
        // Spec §3 (D): a child letter on a seat that fails the hot-seat test
        // (FOLLOWUPS `mr-m10a-hot-bundle-child-decode`).
        crate::hot::check_bundle_child_hot_seats(&h, &seat_letters, d)?;
    } else {
        check_shape_hot_seat(&h, &seat_letters, &payloads, &shape_seats)?;
    }
    // The set id leaves the bundle list out, so a card's own id is known
    // before its bundle list is checked against it (spec §3).
    let set_id = identity::set_id_shapes(&h, &CardRows, &ps)?;
    identity::check_bundle_self_reference(&h, &set_id)?;
    let card_seats = if !mapped {
        CardSeats::of_descriptor(d)?
    } else {
        multi_shape_seats(&h, &payloads, &shape_seats, m, network)?
    };
    let fps: Vec<Option<[u8; 4]>> = card_seats
        .fingerprints
        .iter()
        .map(|f| f.map(|f| f.to_bytes()))
        .collect();
    let mut warnings = check_seat_paths(&card_seats.paths, &fps, &seat_letters)?;

    // 4 … 7, per shape: the template, the table, the evaluator, the epoch
    // axis.
    let s_total = h.s_total();
    let mut evaluators = Vec::with_capacity(k_count);
    for (k, payload) in payloads.iter().enumerate() {
        let d = &payload.descriptor;
        let (axis, units, slots, table) = match k {
            0 => (h.axis, h.units, h.slots, &h.table),
            k => {
                let s = &h.more_shapes[k - 1];
                (s.axis, s.units, s.slots, &s.table)
            }
        };
        // 4. A placeholder repeated in the carried tree (md-codec's decoder
        // checks first occurrences only), with the lexer's text (spec §4
        // step (4), r44 M-1, r45 M-3).
        check_repeated_placeholder(&d.tree)?;
        if let Some(fragment) = crate::template::hash_fragment_in_tree(&d.tree) {
            let w = Warning::HashFragment(fragment);
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        let walk = unit_walk(d)?;
        if walk.units.len() != usize::from(units) {
            return Err(Error::UnitCountMismatch {
                header: units,
                walk: walk.units.len(),
            });
        }
        if template_mixes_timelocks(&d.tree) {
            return Err(Error::TimelockMixing);
        }
        // 5. The table on the template.
        let rows = rows::resolve(table, slots, &walk.units)?;
        // 6. The evaluator, at its chain (spec §3 *Shapes*, §5).
        let evaluator = Evaluator::from_walk(walk, axis, rows)?.with_chain(s_total, h.base(k));
        // 7. The epoch axis.
        check_axis_presence(&axis, &d.tree)?;
        check_epoch0(&evaluator)?;
        evaluators.push(evaluator);
    }

    // The digest from the decoded content: H re-encoded (a decoded header
    // re-encodes to exactly the bits it was read from) and every P_k.
    let lengths: Vec<usize> = ps[..k_count - 1].iter().map(BitRun::bit_len).collect();
    let digest = identity::card_digest_shapes(&h.encode_with_lengths(&CardRows, &lengths)?, &ps)?;
    let display_ids = (0..k_count)
        .map(|k| identity::shape_display_id(&h, k, &ps[k]))
        .collect::<Result<Vec<_>, _>>()?;

    let mut payloads = payloads.into_iter();
    let mut evaluators = evaluators.into_iter();
    let payload = payloads.next().expect("K ≥ 1");
    let evaluator = evaluators.next().expect("K ≥ 1");
    let shapes = payloads
        .zip(evaluators)
        .zip(display_ids.iter().skip(1))
        .map(|((payload, evaluator), &display_id)| ShapeData {
            payload,
            evaluator,
            display_id,
        })
        .collect();
    Ok(Card {
        header: h,
        header_bit_len: hd.bit_len,
        payload,
        seat_letters,
        warnings,
        evaluator,
        set_id,
        digest,
        card_seats,
        display_id: display_ids[0],
        shapes,
    })
}

/// The card seats' letters on a card of several shapes (spec §3 *Shapes*):
/// m is 1 + the highest card seat any shape maps under the seat-letter flag
/// (m > 16 refused), the written map's length otherwise; canonical rule 5
/// refuses a seat ≥ m in a shape and a seat in 0 … m − 1 no shape uses.
fn card_seat_letters(h: &Header, shape_seats: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
    let top = shape_seats.iter().flatten().copied().max().unwrap_or(0);
    let m = match &h.seat_map {
        SeatMap::Identity => {
            let m = usize::from(top) + 1;
            if m > usize::from(MAX_IDENTITY_SEATS) {
                return Err(Error::SeatLetterFlagTooManyCardSeats(m));
            }
            m
        }
        SeatMap::Written(l) => l.len(),
    };
    for (k, seats) in shape_seats.iter().enumerate() {
        if let Some(&seat) = seats.iter().find(|&&s| usize::from(s) >= m) {
            return Err(Error::CardSeatOutOfRange { shape: k, seat, m });
        }
    }
    // Canonical rule 5 on an addendum (fold J, slice J1): `n_new` > m (m
    // worked out here under seat = letter), m equal to 1 + the highest
    // card seat any shape maps, and the first clause over its new seats
    // m − n_new … m − 1 only.
    let unused_from = match h.link {
        Some(header::CardLink::Addendum { n_new, .. }) => {
            if usize::from(n_new) > m {
                return Err(Error::AddendumNewSeats { n_new, m });
            }
            if m != usize::from(top) + 1 {
                return Err(Error::CardSeatUnused((m - 1) as u8));
            }
            m - usize::from(n_new)
        }
        _ => 0,
    };
    if let Some(s) = (unused_from..m).find(|&s| !shape_seats.iter().any(|v| v.contains(&(s as u8))))
    {
        return Err(Error::CardSeatUnused(s as u8));
    }
    Ok(match &h.seat_map {
        SeatMap::Identity => (0..m as u8).collect(),
        SeatMap::Written(l) => l.clone(),
    })
}

/// Canonical rules 4 (the card seats of a `sortedmulti` / `sortedmulti_a`
/// node's keys strictly ascending) and 9 (a tap-tree branch's first subtree
/// holds the lower card seat; a keyless subtree sorts after one with a key;
/// two keyless subtrees refused) in shape k ≥ 1, whose `@j` is card seat
/// `seats[j]` (spec §3 *Shapes*).
fn check_shape_order(k: usize, tree: &Node, seats: &[u8]) -> Result<(), Error> {
    let card = |j: u8| seats.get(usize::from(j)).copied().unwrap_or(u8::MAX);
    let mut stack = vec![tree];
    while let Some(n) = stack.pop() {
        match (&n.tag, &n.body) {
            (Tag::SortedMulti | Tag::SortedMultiA, Body::MultiKeys { indices, .. }) => {
                let cs: Vec<u8> = indices.iter().map(|&j| card(j)).collect();
                if cs.windows(2).any(|w| w[0] >= w[1]) {
                    return Err(Error::SortedSeatsOrder { shape: k });
                }
            }
            (Tag::TapTree, Body::Children(c)) if c.len() == 2 => {
                let lowest = |t: &Node| {
                    let mut v = Vec::new();
                    tree_placeholders(t, &mut v);
                    v.into_iter().map(card).min()
                };
                match (lowest(&c[0]), lowest(&c[1])) {
                    (Some(a), Some(b)) if a < b => {}
                    (Some(_), None) => {}
                    _ => return Err(Error::TapBranchOrder { shape: k }),
                }
                stack.extend(c.iter());
            }
            (_, Body::Children(c)) | (_, Body::Variable { children: c, .. }) => {
                stack.extend(c.iter())
            }
            (_, Body::Tr { tree: Some(t), .. }) => stack.push(t),
            _ => {}
        }
    }
    Ok(())
}

/// Canonical rule 11 and text 30 (spec §3 *Shapes*): for each TLV kind
/// (Fingerprints, then Pubkeys), a card seat's entry present in some shapes
/// that use the seat and absent in others, or unequal between two shapes,
/// compared as card seats; the lowest seat, then the first pair of shapes.
fn check_shape_tlvs(payloads: &[Payload], shape_seats: &[Vec<u8>], m: usize) -> Result<(), Error> {
    type Entry = Option<Vec<u8>>;
    let entry = |k: usize, seat: u8, pubkeys: bool| -> Option<Entry> {
        let j = shape_seats[k].iter().position(|&s| s == seat)? as u8;
        let tlv = &payloads[k].descriptor.tlv;
        Some(if pubkeys {
            tlv.pubkeys
                .as_ref()
                .and_then(|v| v.iter().find(|(i, _)| *i == j))
                .map(|(_, k)| [&k.parent_fingerprint[..], &k.key[..]].concat())
        } else {
            tlv.fingerprints
                .as_ref()
                .and_then(|v| v.iter().find(|(i, _)| *i == j))
                .map(|(_, b)| b.to_vec())
        })
    };
    for (kind, pubkeys) in [("Fingerprints", false), ("Pubkeys", true)] {
        for seat in 0..m as u8 {
            let using: Vec<(usize, Entry)> = (0..payloads.len())
                .filter_map(|k| entry(k, seat, pubkeys).map(|e| (k, e)))
                .collect();
            for b in 1..using.len() {
                for a in 0..b {
                    let ((j, x), (k, y)) = (&using[a], &using[b]);
                    match (x, y) {
                        (Some(_), None) => {
                            return Err(Error::TlvEntryShapes {
                                seat,
                                kind,
                                j: *j,
                                k: *k,
                            });
                        }
                        (None, Some(_)) => {
                            return Err(Error::TlvEntryShapes {
                                seat,
                                kind,
                                j: *k,
                                k: *j,
                            });
                        }
                        (Some(x), Some(y)) if x != y => {
                            return Err(Error::TlvEntryDiffers {
                                seat,
                                kind,
                                j: *j,
                                k: *k,
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    Ok(())
}

/// The hot seat on a card of several shapes (spec §3 *Shapes*: "The hot
/// seat is in exactly one shape"): canonical rule 8, then the hot-seat test
/// of that seat in the shape that uses it (spec §3 (D), as
/// [`crate::hot::check_bundle_child_hot_seats`] runs it on one shape).
fn check_shape_hot_seat(
    h: &Header,
    letters: &[u8],
    payloads: &[Payload],
    shape_seats: &[Vec<u8>],
) -> Result<(), Error> {
    for e in h.bundle.iter().flatten() {
        let BundleEntry::Account {
            seed: header::AccountSeed::Letter { child: Some(c), .. },
            ..
        } = e
        else {
            continue;
        };
        let seats: Vec<usize> = (0..letters.len())
            .filter(|&i| letters[i] == c.child_letter)
            .collect();
        let [seat] = seats[..] else {
            continue;
        };
        let seat = seat as u8;
        let users: Vec<usize> = (0..shape_seats.len())
            .filter(|&k| shape_seats[k].contains(&seat))
            .collect();
        if let [a, b, ..] = users[..] {
            return Err(Error::HotSeatInShapes { seat, a, b });
        }
        let Some(&k) = users.first() else {
            continue;
        };
        let local = shape_seats[k].iter().position(|&s| s == seat).unwrap_or(0) as u8;
        let Ok(walk) = unit_walk(&payloads[k].descriptor) else {
            return Ok(());
        };
        crate::hot::hot_seat_test(&walk, local).map_err(|e| match e {
            Error::HotSeatTest { rule, .. } => Error::BundleChildSeatNotHot {
                letter: header::letter_char(c.child_letter),
                seat,
                rule,
            },
            e => e,
        })?;
    }
    Ok(())
}

/// [`CardSeats`] of a card of several shapes (plan D3): each card seat's
/// convention path, and its Fingerprints and Pubkeys TLV entries from any
/// shape that uses it (canonical rule 11 makes them equal); `untied` the
/// union of each shape's untied seats, as card seats.
fn multi_shape_seats(
    h: &Header,
    payloads: &[Payload],
    shape_seats: &[Vec<u8>],
    m: usize,
    network: Network,
) -> Result<CardSeats, Error> {
    let rounds = h.rounds.as_deref();
    let paths = (0..m as u8)
        .map(|s| convention_path(s, round_of(rounds, s), network))
        .collect::<Result<Vec<_>, _>>()?;
    let mut fingerprints = vec![None; m];
    let mut xpubs = vec![None; m];
    let mut untied = std::collections::BTreeSet::new();
    for (k, p) in payloads.iter().enumerate() {
        let one = CardSeats::of_descriptor(&p.descriptor)?;
        for (j, &seat) in shape_seats[k].iter().enumerate() {
            let s = usize::from(seat);
            if fingerprints[s].is_none() {
                fingerprints[s] = one.fingerprints.get(j).copied().flatten();
            }
            if xpubs[s].is_none() {
                xpubs[s] = one.xpubs.get(j).copied().flatten();
            }
            if one.untied.contains(&(j as u8)) {
                untied.insert(seat);
            }
        }
    }
    Ok(CardSeats {
        paths,
        fingerprints,
        xpubs,
        untied,
    })
}

/// Every placeholder index of a carried tree, in script order: key
/// arguments, multi-family keys and a taproot internal key.
fn tree_placeholders(n: &Node, out: &mut Vec<u8>) {
    match &n.body {
        Body::KeyArg { index } => out.push(*index),
        Body::MultiKeys { indices, .. } => out.extend(indices),
        Body::Children(c) | Body::Variable { children: c, .. } => {
            c.iter().for_each(|c| tree_placeholders(c, out))
        }
        Body::Tr { internal_key, tree } => {
            if let md_codec::tree::InternalKey::Slot(i) = internal_key {
                out.push(*i);
            }
            if let Some(t) = tree {
                tree_placeholders(t, out);
            }
        }
        _ => {}
    }
}

/// Spec §4 step (4): a carried tree that repeats a placeholder index is
/// refused ([`Error::RepeatedPlaceholder`], the lexer's text), naming the
/// first repeated index in script order and its count.
pub fn check_repeated_placeholder(tree: &Node) -> Result<(), Error> {
    let mut seen = Vec::new();
    tree_placeholders(tree, &mut seen);
    for (i, &p) in seen.iter().enumerate() {
        if seen[..i].contains(&p) {
            continue;
        }
        let count = seen.iter().filter(|&&q| q == p).count();
        if count > 1 {
            return Err(Error::RepeatedPlaceholder {
                index: u32::from(p),
                count,
            });
        }
    }
    Ok(())
}

/// Each seat's letter: the written map, or under the seat-letter flag seat i
/// has letter i (spec §3: "the decoder takes m from the payload's n and gives
/// seat i the letter i"). Refuses the flag with n > 16 and a written map
/// whose m is not n.
fn seat_letters(h: &Header, n: u8) -> Result<Vec<u8>, Error> {
    match &h.seat_map {
        SeatMap::Identity => {
            if n > MAX_IDENTITY_SEATS {
                return Err(Error::SeatLetterFlagTooManySeats(n));
            }
            Ok((0..n).collect())
        }
        SeatMap::Written(l) => {
            if l.len() != usize::from(n) {
                return Err(Error::SeatCountMismatch { m: l.len(), n });
            }
            Ok(l.clone())
        }
    }
}

/// Spec §3: a child entry whose child letter "is the letter of two seats of
/// the seat map" is refused (the hot child fills one seat).
fn check_bundle_child_seats(h: &Header, letters: &[u8]) -> Result<(), Error> {
    for e in h.bundle.iter().flatten() {
        if let BundleEntry::Account {
            seed: header::AccountSeed::Letter { child: Some(c), .. },
            ..
        } = e
        {
            if letters.iter().filter(|&&l| l == c.child_letter).count() >= 2 {
                return Err(Error::BundleChildTwoSeats(c.child_letter));
            }
        }
    }
    Ok(())
}

/// Whether `b` is `a` followed only by unhardened steps (none included).
fn extends_unhardened(a: &OriginPath, b: &OriginPath) -> bool {
    b.components.len() >= a.components.len()
        && b.components.starts_with(&a.components)
        && b.components[a.components.len()..]
            .iter()
            .all(|c| !c.hardened)
}

/// Spec §5c "Admission": two placeholders with the same letter must have
/// resolved origin paths of which neither equals the other followed only by
/// unhardened steps (D), unless their Fingerprints TLV entries differ. Two
/// seats sharing a resolved path are a warning (spec §4, errata E22).
fn check_seat_paths(
    paths: &[OriginPath],
    fps: &[Option<[u8; 4]>],
    letters: &[u8],
) -> Result<Vec<Warning>, Error> {
    let fp = |i: usize| fps.get(i).copied().flatten();
    let mut warnings = Vec::new();
    for i in 0..paths.len() {
        for j in i + 1..paths.len() {
            let differ = matches!((fp(i), fp(j)), (Some(a), Some(b)) if a != b);
            if letters.get(i) == letters.get(j)
                && !differ
                && (extends_unhardened(&paths[i], &paths[j])
                    || extends_unhardened(&paths[j], &paths[i]))
            {
                return Err(Error::SameLetterPaths {
                    a: i as u8,
                    b: j as u8,
                    letter: letters.get(i).copied().unwrap_or(0),
                });
            }
            // Left out when the card declares the two seats different
            // fingerprints (spec §4, §7 `verify`, journeys r6 J5 N4).
            if paths[i] == paths[j] && !differ {
                warnings.push(Warning::SharedOriginPath {
                    a: i as u8,
                    b: j as u8,
                    path: path_text(&paths[i]),
                });
            }
        }
    }
    Ok(warnings)
}

// ---- timelock mixing -------------------------------------------------------

const AFTER_HEIGHT: u8 = 1;
const AFTER_TIME: u8 = 2;
const OLDER_BLOCKS: u8 = 4;
const OLDER_TIME: u8 = 8;

/// A set of lock-kind masks (bit m set: some spending path satisfies exactly
/// the kinds in mask m).
type Masks = u16;

fn combine(a: Masks, b: Masks) -> Masks {
    let mut out = 0;
    for x in 0..16 {
        if a & (1 << x) == 0 {
            continue;
        }
        for y in 0..16 {
            if b & (1 << y) != 0 {
                out |= 1 << (x | y);
            }
        }
    }
    out
}

/// The kinds of lock each spending path of `n` satisfies.
fn path_masks(n: &Node) -> Masks {
    match (&n.tag, &n.body) {
        (Tag::After, Body::Timelock(v)) => {
            1 << if i64::from(*v) < LOCKTIME_THRESHOLD {
                AFTER_HEIGHT
            } else {
                AFTER_TIME
            }
        }
        (Tag::Older, Body::Timelock(v)) => {
            1 << if v & OLDER_TIME_FLAG != 0 {
                OLDER_TIME
            } else {
                OLDER_BLOCKS
            }
        }
        (Tag::False, _) => 0,
        (Tag::AndV | Tag::AndB, Body::Children(c)) => {
            c.iter().fold(1, |m, k| combine(m, path_masks(k)))
        }
        (Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI | Tag::TapTree, Body::Children(c)) => {
            c.iter().fold(0, |m, k| m | path_masks(k))
        }
        (Tag::AndOr, Body::Children(c)) if c.len() == 3 => {
            combine(path_masks(&c[0]), path_masks(&c[1])) | path_masks(&c[2])
        }
        (Tag::Thresh, Body::Variable { k, children }) => {
            // dp[j]: the masks of every choice of j satisfied children.
            let k = usize::from(*k);
            let mut dp = vec![0 as Masks; k + 1];
            dp[0] = 1;
            for c in children {
                let m = path_masks(c);
                for j in (0..k).rev() {
                    dp[j + 1] |= combine(dp[j], m);
                }
            }
            dp[k]
        }
        (Tag::Tr, Body::Tr { tree, .. }) => 1 | tree.as_deref().map_or(0, path_masks),
        (_, Body::Children(c)) if c.len() == 1 => path_masks(&c[0]),
        _ => 1,
    }
}

/// Spec §4 (D): "A template spending path with both a height and a time
/// `after()`, or both a block and a time `older()` (BIP 379, Timelock Type
/// Mixing)", checked explicitly over every spending path (a `thresh` over
/// every choice of k satisfied children).
pub fn template_mixes_timelocks(tree: &Node) -> bool {
    let masks = path_masks(tree);
    (0..16u8).any(|m| {
        masks & (1 << m) != 0
            && ((m & (AFTER_HEIGHT | AFTER_TIME)) == (AFTER_HEIGHT | AFTER_TIME)
                || (m & (OLDER_BLOCKS | OLDER_TIME)) == (OLDER_BLOCKS | OLDER_TIME))
    })
}

// ---- the epoch axis ----------------------------------------------------------

fn template_after_kinds(n: &Node) -> [bool; 2] {
    let mut out = [false; 2];
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        match &n.body {
            Body::Timelock(v) if n.tag == Tag::After => {
                out[usize::from(i64::from(*v) >= LOCKTIME_THRESHOLD)] = true;
            }
            Body::Children(c) | Body::Variable { children: c, .. } => stack.extend(c.iter()),
            Body::Tr { tree: Some(t), .. } => stack.push(t),
            _ => {}
        }
    }
    out
}

/// Spec §3 (D): "an anchor present … beside a template `after()` of its
/// kind, and a delta present with neither an anchor nor a template `after()`
/// of its kind". (A delta absent for a kind some slot produces is the
/// evaluator's refusal; an anchor without its delta is the header's.)
fn check_axis_presence(axis: &EpochAxis, tree: &Node) -> Result<(), Error> {
    let after = template_after_kinds(tree);
    for (k, delta, anchor) in [
        (
            AbsKind::Height,
            axis.delta_height.is_some(),
            axis.anchor_height.is_some(),
        ),
        (
            AbsKind::Time,
            axis.delta_time.is_some(),
            axis.anchor_time.is_some(),
        ),
    ] {
        let has_after = after[usize::from(k == AbsKind::Time)];
        if anchor && has_after {
            return Err(Error::AnchorBesideTemplateAfter(k.as_str()));
        }
        if delta && !anchor && !has_after {
            return Err(Error::DeltaWithoutAnchor(k.as_str()));
        }
    }
    Ok(())
}

/// Spec §4 (D): "A slot table under which any member of epoch 0 is invalid".
/// A slot whose row has no spending path ([`Evaluator::slot_refusal`]) is
/// skipped: that is P, and only that slot is named later (FOLLOWUPS
/// `mr-m6-rows-resolve`).
fn check_epoch0(ev: &Evaluator) -> Result<(), Error> {
    for s in 0..ev.slot_count() {
        if ev.slot_refusal(s).is_some() {
            continue;
        }
        match ev.member(0, s) {
            Ok(m) if m.valid => {}
            Ok(_) | Err(Error::EpochDoesNotExist(_) | Error::EpochPastEnd { .. }) => {
                return Err(Error::Epoch0Invalid {
                    slot: s,
                    cause: crate::guard::epoch0_cause(ev, s),
                });
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

// ---- the writer ----------------------------------------------------------------

/// A card's data symbols: the header's field bits zero-padded to a symbol
/// boundary, then `carried` zero-padded to a symbol boundary, then
/// `extra_zero_symbols` zero symbols (a test hook: no release writes them).
pub fn assemble(header: &HeaderBits, carried: &BitRun, extra_zero_symbols: usize) -> Vec<u8> {
    let mut s = header.to_symbols();
    s.extend(carried.to_symbols());
    s.extend(std::iter::repeat_n(0u8, extra_zero_symbols));
    s
}

/// Writes a single-string card for `header` and payload `d` (P⁺'s form under
/// the path convention: its paths must be the convention's on `network`).
/// Refuses what decode would refuse: the string is decoded before it is
/// returned, and must decode back to `header` and `d`. It applies **no**
/// md-codec mint policy: `create` must also run md-codec's admitting encoder
/// (spec §3, FOLLOWUPS `mr-m13a-create-mints-admitting`), while `upgrade`
/// carries what the md1 already holds.
pub fn encode_card(header: &Header, d: &Descriptor, network: Network) -> Result<String, Error> {
    let (hb, carried) = writer_parts(header, d, network)?;
    let s = crate::codex32::wrap(&assemble(&hb, &carried, 0))?;
    let card = decode_string(&s, network)?;
    check_round_trip(&card, header, d)?;
    Ok(s)
}

/// What the writer puts on a card for `header` and `d`, in either form: the
/// header's field bits and the carried run. Refuses a convention header whose
/// payload paths are not the convention's.
pub(crate) fn writer_parts(
    header: &Header,
    d: &Descriptor,
    network: Network,
) -> Result<(HeaderBits, BitRun), Error> {
    if header.is_addendum() {
        return Err(Error::HeaderEncode(
            "an addendum card is written by `chunked::encode_card_shapes`".into(),
        ));
    }
    if header.path_convention {
        let want = with_convention_paths(d, header.rounds.as_deref(), network)?;
        if resolved_paths(&want)? != resolved_paths(d)? {
            return Err(Error::HeaderEncode(
                "the payload's paths are not the path convention's for this header".into(),
            ));
        }
    }
    let hb = header.encode(&CardRows)?;
    let carried = carried_bits(d, header.path_convention)?;
    Ok((hb, carried))
}

/// Refuses a written card that does not decode back to `header` and `d`.
pub(crate) fn check_round_trip(card: &Card, header: &Header, d: &Descriptor) -> Result<(), Error> {
    if card.header != header.canonical() || card.payload.descriptor != *d {
        return Err(Error::HeaderEncode(
            "the card does not decode back to its content".into(),
        ));
    }
    Ok(())
}
