//! Chunked cards (spec §3 "String layer and checksum", *Chunked form*, §4
//! decode step (0); plan M8, RB).
//!
//! A card whose data does not fit one `mr1` string (80 data symbols) is
//! engraved as a **chunk set**: two or more `mr1` strings, each a full codex32
//! codeword with its own checksum. The layout is ruled (owner ruling
//! 2026-09-29, closing §9 Q11; [`crate::layout`]'s `CHUNK_*` items):
//!
//! - **Content.** The card's content is its header's symbols (the header's
//!   field bits zero-padded to a symbol boundary, as on a single string),
//!   then P, then the zero bits up to the next byte boundary (0 to 7,
//!   exact). [`content`] builds it; decode reads it through
//!   [`crate::card::decode_card_bits`], which refuses any other padding
//!   ([`Error::ChunkedPadding`]).
//! - **Chunk header**, 38 bits, md-codec's field widths (`chunk.rs`
//!   `ChunkHeader`), MSB-first: the 5-bit version every `mr1` string starts
//!   with ([`VERSION`]), a
//!   chunked flag (1), a 20-bit chunk-set id, the count − 1 in 6 bits and
//!   the index in 6 bits ([`ChunkHeader`]). The first character is the
//!   version's: it does not tell a chunk from a single card. The flag does.
//! - **Chunk-set id**: the first 20 bits of `SHA-256("mr1/chunks" ‖ content)`
//!   ([`chunk_set_id`]). It ties the chunks to the content they reassemble
//!   to, as md-codec's ties them to the md1 encoding id; it is framing, and is
//!   neither the card's set id nor its digest, which come from the decoded
//!   card ([`crate::card::Card::set_id`], [`crate::card::Card::digest`]).
//! - **Slicing**: the content is cut into `count` whole-byte slices, every
//!   slice but the last `ceil(len / count)` bytes and the last the rest (at
//!   least one byte), as md-codec's `split` slices; each slice is at most
//!   [`CHUNK_BYTES_MAX`] (45) bytes, so a chunk is at most 80 data
//!   symbols. The writer's count is the fewest that fit (at least 2,
//!   [`chunk_count_min`]); [`frame`] frames bits at any count the caller asks
//!   for, but decode accepts only count = max(2, ⌈len / 45⌉) with the
//!   writer's slices for it ([`Error::ChunkSizes`]), so a card is written at
//!   that count.
//! - **A chunk string** is `mr1`, the chunk header, the slice's bytes, zero
//!   bits to a symbol boundary (0 to 4), and the 13-symbol checksum.
//!
//! **Reassembly** ([`check_set`]) is §4's decode step (0), and refuses the
//! whole set at the first rule that fails, in this order: no strings; one
//! string; the string layer of **every** string ([`crate::codex32::unwrap`]:
//! a mixed-case string, a prefix other than `mr1`, a checksum, …); then the
//! version of every string; then each
//! chunk in the order given: too short for the 38-bit header (fewer than 8
//! data symbols), the chunked flag, the chunk's symbol padding;
//! then the set rules: per string, its chunk-set id and its count against
//! the first string's (md-codec's T2g, T2e; the refusal names the first
//! string that differs in either); every index below the count, distinct,
//! none missing (the lowest missing index named, T2f); the count rule; the
//! writer's slices; the content's version against the strings'; and the
//! content's own chunk-set id against the one the
//! chunks carry. A per-string refusal comes wrapped in [`Error::InString`].
//! The card is then decoded from the content ([`decode_chunks`]). A network
//! is not on the wire, so chunks cannot mix networks; each string's case is
//! its own.
//!
//! Never panics: any list of strings is reassembled or refused.

use bitcoin::hashes::{Hash, HashEngine, sha256};
use md_codec::bitstream::{BitReader, BitWriter, re_emit_bits};

use crate::card::{self, BitRun, Card, PayloadForm};
use crate::header::{self, Header, HeaderBits};
use crate::layout::{
    CHUNK_BYTES_MAX, CHUNK_COUNT_BITS, CHUNK_COUNT_MIN, CHUNK_HEADER_BITS, CHUNK_INDEX_BITS,
    CHUNK_SET_ID_BITS, CHUNK_SET_ID_TAG, VERSION, VERSION_BITS,
};
use crate::{Error, Network};

/// The most chunks a set has: the count field holds count − 1 in 6 bits.
pub const MAX_CHUNKS: usize = 1 << CHUNK_COUNT_BITS;

/// One chunk's 38-bit header (Q11; the module doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkHeader {
    /// The version of the card ([`VERSION`]).
    pub version: u8,
    /// The 20-bit chunk-set id every chunk of a set carries.
    pub set_id: u32,
    /// The number of chunks in the set, 2 to 64.
    pub count: u8,
    /// This chunk's 0-based index, below `count`.
    pub index: u8,
}

impl ChunkHeader {
    /// Writes the header's 38 bits. Refuses a field out of its range: a
    /// version over 5 bits, a set id over 20 bits, a count outside 2 … 64 or
    /// an index not below the count.
    pub fn write(&self, w: &mut BitWriter) -> Result<(), Error> {
        if self.version >= 1 << VERSION_BITS {
            return Err(Error::UnknownVersion(u64::from(self.version)));
        }
        if self.set_id >= 1 << CHUNK_SET_ID_BITS {
            return Err(Error::HeaderEncode(format!(
                "chunk set id {:#x} is over 20 bits",
                self.set_id
            )));
        }
        if usize::from(self.count) > MAX_CHUNKS || self.count < CHUNK_COUNT_MIN {
            return Err(Error::ChunkCountRange(self.count));
        }
        if self.index >= self.count {
            return Err(Error::ChunkIndexOutOfRange {
                index: self.index,
                count: self.count,
            });
        }
        w.write_bits(u64::from(self.version), VERSION_BITS as usize);
        w.write_bits(1, 1);
        w.write_bits(u64::from(self.set_id), CHUNK_SET_ID_BITS);
        w.write_bits(u64::from(self.count - 1), CHUNK_COUNT_BITS);
        w.write_bits(u64::from(self.index), CHUNK_INDEX_BITS);
        Ok(())
    }

    /// Reads a header's 38 bits, refusing (in this order) a version this
    /// release does not read and a clear chunked flag. A count of 1 and an
    /// index not below the count are set rules ([`check_set`]), not read
    /// here. The caller has checked that 38 bits are there.
    pub fn read(r: &mut BitReader<'_>) -> Result<ChunkHeader, Error> {
        let mut take = |n: usize| {
            r.read_bits(n)
                .map_err(|_| Error::ChunkTooShort(CHUNK_HEADER_BITS / 5))
        };
        let version = take(VERSION_BITS as usize)? as u8;
        if version != VERSION {
            return Err(Error::UnknownVersion(u64::from(version)));
        }
        if take(1)? != 1 {
            return Err(Error::ChunkFlagClear);
        }
        let set_id = take(CHUNK_SET_ID_BITS)? as u32;
        let count = take(CHUNK_COUNT_BITS)? as u8 + 1;
        let index = take(CHUNK_INDEX_BITS)? as u8;
        Ok(ChunkHeader {
            version,
            set_id,
            count,
            index,
        })
    }
}

/// The refusal of a header whose chunk flag is set where a card header
/// belongs, `r` just after the flag: a chunk on its own is named with its
/// index and count.
pub(crate) fn chunk_where_card(r: &mut BitReader<'_>) -> Error {
    let symbols = (r.save_position() + r.remaining_bits()) / header::SYMBOL_BITS;
    let mut take = |n: usize| r.read_bits(n).map_err(|_| Error::ChunkTooShort(symbols));
    let fields = take(CHUNK_SET_ID_BITS)
        .and_then(|_| take(CHUNK_COUNT_BITS))
        .and_then(|c| Ok((c as u8 + 1, take(CHUNK_INDEX_BITS)? as u8)));
    match fields {
        Err(e) => e,
        Ok((count, _)) if count < CHUNK_COUNT_MIN => Error::ChunkCountRange(count),
        Ok((count, index)) if index >= count => Error::ChunkIndexOutOfRange { index, count },
        Ok((count, index)) => Error::LoneChunk { index, count },
    }
}

/// One chunk: its header and its slice of the content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The chunk header.
    pub header: ChunkHeader,
    /// The content bytes it carries.
    pub bytes: Vec<u8>,
}

/// A card's content for header bits `h` and carried run `carried`: the
/// header's symbols, the carried bits, then zero bits to a byte boundary
/// (the module doc).
pub fn content(h: &HeaderBits, carried: &BitRun) -> Vec<u8> {
    let mut w = BitWriter::new();
    for s in h.to_symbols() {
        w.write_bits(u64::from(s), header::SYMBOL_BITS);
    }
    // A BitRun's bytes hold exactly bit_len bits, so this cannot fail.
    let _ = re_emit_bits(&mut w, carried.bytes(), carried.bit_len());
    // BitWriter zero-fills the last byte: that is the pad.
    w.into_bytes()
}

/// The 20-bit chunk-set id of a card's content (Q11): the first 20 bits of
/// `SHA-256(`[`CHUNK_SET_ID_TAG`]` ‖ content)`, MSB-first.
pub fn chunk_set_id(content: &[u8]) -> u32 {
    let mut e = sha256::Hash::engine();
    e.input(CHUNK_SET_ID_TAG);
    e.input(content);
    let h = sha256::Hash::from_engine(e).to_byte_array();
    (u32::from(h[0]) << 12) | (u32::from(h[1]) << 4) | (u32::from(h[2]) >> 4)
}

/// The fewest chunks that carry `total` content bytes: at least 2, and
/// enough that no slice exceeds [`CHUNK_BYTES_MAX`]. It may be
/// over 64, which [`frame`] refuses.
pub fn chunk_count_min(total: usize) -> usize {
    total
        .div_ceil(CHUNK_BYTES_MAX)
        .max(usize::from(CHUNK_COUNT_MIN))
}

/// The writer's slices of `total` content bytes in `count` chunks: every
/// slice but the last `ceil(total / count)` bytes, the last the rest. `None`
/// when `count` is outside 2 … 64, a slice would exceed 45 bytes, or the last
/// slice would be empty.
pub fn chunk_sizes(total: usize, count: usize) -> Option<Vec<usize>> {
    if !(usize::from(CHUNK_COUNT_MIN)..=MAX_CHUNKS).contains(&count) {
        return None;
    }
    let per = total.div_ceil(count);
    let before = per.checked_mul(count - 1)?;
    if per == 0 || per > CHUNK_BYTES_MAX || before >= total {
        return None;
    }
    let mut sizes = vec![per; count - 1];
    sizes.push(total - before);
    Some(sizes)
}

/// Frames a card's content as chunk strings (lower case): `count` chunks, or
/// the fewest that fit ([`chunk_count_min`]) when `None`. Refuses content
/// that needs more than 64 chunks ([`Error::ChunkCountOverMax`]) and a count
/// the writer cannot use ([`Error::ChunkCountUnusable`]). This frames bits
/// only: [`encode_card_chunked`] is the card writer.
pub fn frame(content: &[u8], count: Option<usize>) -> Result<Vec<String>, Error> {
    let total = content.len();
    let count = match count {
        Some(c) => c,
        None => {
            let needed = chunk_count_min(total);
            if needed > MAX_CHUNKS {
                return Err(Error::ChunkCountOverMax {
                    bytes: total,
                    needed,
                });
            }
            needed
        }
    };
    let sizes = chunk_sizes(total, count).ok_or(Error::ChunkCountUnusable {
        bytes: total,
        count,
    })?;
    let set_id = chunk_set_id(content);
    let mut out = Vec::with_capacity(count);
    let mut at = 0;
    for (index, &n) in sizes.iter().enumerate() {
        let mut w = BitWriter::new();
        ChunkHeader {
            version: VERSION,
            set_id,
            // count ≤ 64 and index < count (chunk_sizes checked).
            count: count as u8,
            index: index as u8,
        }
        .write(&mut w)?;
        for &b in &content[at..at + n] {
            w.write_bits(u64::from(b), 8);
        }
        at += n;
        let bits = w.bit_len();
        let run = BitRun::new(&w.into_bytes(), bits)?;
        out.push(crate::codex32::wrap(&run.to_symbols())?);
    }
    Ok(out)
}

/// Parses one chunk from its data symbols (after [`crate::codex32::unwrap`]):
/// refuses a chunk too short for its 38-bit header (fewer than 8 data
/// symbols), the header's own refusals ([`ChunkHeader::read`]: the version,
/// the chunked flag), and symbol padding other than the 0 to 4 zero bits
/// after the chunk's whole bytes. A chunk of 8 symbols carries no byte; the
/// slices refuse it ([`check_set`]).
pub fn parse_chunk(data: &[u8]) -> Result<Chunk, Error> {
    let bits = data.len() * header::SYMBOL_BITS;
    if bits < CHUNK_HEADER_BITS {
        return Err(Error::ChunkTooShort(data.len()));
    }
    let run = BitRun::from_symbols(data)?;
    let mut r = BitReader::with_bit_limit(run.bytes(), run.bit_len());
    let header = ChunkHeader::read(&mut r)?;
    let n = (bits - CHUNK_HEADER_BITS) / 8;
    let tail = bits - CHUNK_HEADER_BITS - 8 * n;
    if tail >= header::SYMBOL_BITS {
        return Err(Error::ChunkPadding(tail));
    }
    let mut bytes = Vec::with_capacity(n);
    for _ in 0..n {
        bytes.push(
            r.read_bits(8)
                .map_err(|_| Error::ChunkTooShort(data.len()))? as u8,
        );
    }
    if tail > 0
        && r.read_bits(tail)
            .map_err(|_| Error::ChunkTooShort(data.len()))?
            != 0
    {
        return Err(Error::ChunkPadding(tail));
    }
    Ok(Chunk { header, bytes })
}

/// Reads one chunk string: the string layer, then [`parse_chunk`].
pub fn read_chunk(s: &str) -> Result<Chunk, Error> {
    parse_chunk(&crate::codex32::unwrap(s)?)
}

/// A chunk set that passed every framing rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSet {
    /// The chunk-set id every chunk carries (and the content's own).
    pub set_id: u32,
    /// The chunks, by index.
    pub chunks: Vec<Chunk>,
    /// The reassembled content (header symbols ‖ P ‖ pad), whole bytes.
    pub content: Vec<u8>,
}

impl ChunkSet {
    /// The content as a bit run.
    pub fn content_run(&self) -> Result<BitRun, Error> {
        BitRun::new(&self.content, self.content.len() * 8)
    }
}

/// Checks and reassembles a chunk set, in the caller's order: §4's decode
/// step (0), every rule of the module doc's "Reassembly" but the card's own
/// checklist. Atomic: the first failing rule refuses the whole set.
pub fn check_set<S: AsRef<str>>(strings: &[S]) -> Result<ChunkSet, Error> {
    match strings.len() {
        0 => return Err(Error::NoStrings),
        1 => return Err(Error::ChunkSetTooSmall),
        _ => {}
    }
    let in_string = |index: usize| {
        move |error: Error| Error::InString {
            index,
            error: Box::new(error),
        }
    };
    // Step (0): the string layer of every string first.
    let data = strings
        .iter()
        .enumerate()
        .map(|(index, s)| crate::codex32::unwrap(s.as_ref()).map_err(in_string(index)))
        .collect::<Result<Vec<Vec<u8>>, Error>>()?;
    // Then every string's version, before any flag or field: the first symbol.
    for (index, d) in data.iter().enumerate() {
        if let Some(&v) = d.first().filter(|&&v| v != VERSION) {
            return Err(in_string(index)(Error::UnknownVersion(u64::from(v))));
        }
    }
    // Then each chunk in the order given: header, then symbol pad.
    let chunks = data
        .iter()
        .enumerate()
        .map(|(index, d)| parse_chunk(d).map_err(in_string(index)))
        .collect::<Result<Vec<Chunk>, Error>>()?;
    // The set rules (spec §3 *Chunked form*), in order. Per string, its id
    // and then its count against the first string's.
    let first = chunks[0].header;
    for (index, c) in chunks.iter().enumerate() {
        if c.header.set_id != first.set_id {
            return Err(Error::ChunkSetIdMismatch {
                first_index: 0,
                index,
                expected: first.set_id,
                got: c.header.set_id,
                expected_count: first.count,
                got_count: c.header.count,
            });
        }
        if c.header.count != first.count {
            return Err(Error::ChunkCountMismatch {
                first_index: 0,
                index,
                expected: first.count,
                got: c.header.count,
            });
        }
    }
    let count = first.count;
    // Every index below the count (naming its string), distinct, none
    // missing (the lowest named). A surplus string always repeats an index.
    // The order is the spec's ("index < count, distinct"): every index is
    // range-checked in one pass before any duplicate is looked for, so an
    // out-of-range index is named even when an earlier pair repeats.
    for (index, c) in chunks.iter().enumerate() {
        if c.header.index >= count {
            return Err(in_string(index)(Error::ChunkIndexOutOfRange {
                index: c.header.index,
                count,
            }));
        }
    }
    let mut seen = vec![false; usize::from(count)];
    let mut repeated = None;
    for c in &chunks {
        let slot = &mut seen[usize::from(c.header.index)];
        if *slot && repeated.is_none() {
            repeated = Some(c.header.index);
        }
        *slot = true;
    }
    let missing = (0..count).find(|&i| !seen[usize::from(i)]);
    match (repeated, missing) {
        // A repeat with a gap (errata E53 M-n): the repeated string stands
        // where the missing one belongs, so name both. A surplus string
        // repeats an index with no gap: the old refusal.
        (Some(index), Some(missing)) => {
            return Err(Error::ChunkDuplicateMissing {
                index,
                missing,
                count,
            });
        }
        (Some(index), None) => return Err(Error::ChunkDuplicate(index)),
        (None, Some(index)) => return Err(Error::ChunkMissing { index, count }),
        (None, None) => {}
    }
    let mut chunks = chunks;
    chunks.sort_by_key(|c| c.header.index);
    let got: Vec<usize> = chunks.iter().map(|c| c.bytes.len()).collect();
    let total: usize = got.iter().sum();
    // The count rule, count = max(2, ⌈len / 45⌉) (r36 N-5), then the
    // writer's slicing for that count: two refusals, both `ChunkSizes`.
    let canonical = chunk_count_min(total);
    let want = chunk_sizes(total, canonical);
    // `want` is `None` only when no writer slicing exists: content under 2
    // bytes (a chunk of 8 symbols carries no byte, so step (0) passes it),
    // or over 64 × 45 bytes, which the string layer's 80-symbol cap and the
    // 6-bit count rule out (RA whole-diff n-4, RB).
    debug_assert!(
        want.is_some() || total < usize::from(CHUNK_COUNT_MIN),
        "no writer slicing for {total} bytes"
    );
    if usize::from(count) != canonical || want.as_ref() != Some(&got) {
        return Err(Error::ChunkSizes {
            got,
            want: want.unwrap_or_default(),
            total,
            count,
        });
    }
    let content: Vec<u8> = chunks
        .iter()
        .flat_map(|c| c.bytes.iter().copied())
        .collect();
    // The content repeats the version the strings say, checked before the set
    // id is recomputed from it.
    if let Some(&byte) = content.first() {
        let inner = byte >> (8 - VERSION_BITS);
        if inner != VERSION {
            return Err(Error::VersionDisagrees {
                outer: VERSION,
                inner,
            });
        }
    }
    let derived = chunk_set_id(&content);
    if derived != first.set_id {
        return Err(Error::ChunkSetIdContent {
            field: first.set_id,
            derived,
        });
    }
    Ok(ChunkSet {
        set_id: first.set_id,
        chunks,
        content,
    })
}

/// Decodes a chunked card: [`check_set`], then the whole card checklist on
/// the content ([`card::decode_card_bits`] in [`PayloadForm::Chunked`]). The
/// card's set id and digest come from the decoded card, as a single string's
/// do.
pub fn decode_chunks<S: AsRef<str>>(strings: &[S], network: Network) -> Result<Card, Error> {
    let set = check_set(strings)?;
    // The content is a card: its own chunk flag, the bit after its version, is 0.
    if set.content.first().is_some_and(|first| first & 0b100 != 0) {
        return Err(Error::ChunkAsContent);
    }
    card::decode_card_bits(&set.content_run()?, PayloadForm::Chunked, network)
}

/// The longest group a card's strings are written in, in characters: a
/// later argument longer than this is a string, not a group (review r1-M-1
/// of the fix-list Minors; the hand-out parser's hint uses the same bound).
pub const GROUP_MAX: usize = 12;

/// Refuses two or more arguments of which the first begins `mr1` and a
/// later one does not, as [`Error::GroupsSplit`]: the groups of one string
/// the shell split at its spaces (errata E51 "fix-list Minors and Nits",
/// journey J7 F15), rather than the first group's own refusal ("the string
/// has 1 symbol after mr1"). Only when every later argument that does not
/// begin `mr1` is a group's length, at most [`GROUP_MAX`] characters: a
/// longer one is a string whose prefix is misread (`nr1…`), refused as
/// itself with its index (review r1-M-1).
pub fn check_not_split<S: AsRef<str>>(strings: &[S]) -> Result<(), Error> {
    let mr1 = |s: &str| s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("mr1"));
    let others: Vec<&str> = strings
        .iter()
        .skip(1)
        .map(|s| s.as_ref().trim())
        .filter(|s| !mr1(s))
        .collect();
    match strings {
        [first, ..]
            if mr1(first.as_ref().trim_start())
                && !others.is_empty()
                && others.iter().all(|s| s.chars().count() <= GROUP_MAX) =>
        {
            Err(Error::GroupsSplit)
        }
        _ => Ok(()),
    }
}

/// A chunk set's refusal at string `index`'s chunk header (its
/// chunked flag), named [`Error::NotAChunk`] when that string decodes as a
/// single-string card on some network (errata E51 "fix-list Minors and
/// Nits", journey J7 F4); any other refusal unchanged.
pub fn name_single_card<S: AsRef<str>>(strings: &[S], e: Error) -> Error {
    let Error::InString { index, error } = &e else {
        return e;
    };
    if !matches!(**error, Error::ChunkFlagClear) {
        return e;
    }
    let card = strings.get(*index).is_some_and(|s| {
        [
            Network::Main,
            Network::Signet,
            Network::Testnet,
            Network::Regtest,
        ]
        .into_iter()
        .any(|n| card::decode_string(s.as_ref(), n).is_ok())
    });
    if card { Error::NotAChunk(*index) } else { e }
}

/// Decodes a card given as one string (a single-string card) or as two or
/// more (a chunked card). The form is chosen by the count alone; only a
/// refusal looks further, to name a likelier cause (errata E25, M8 review
/// m2):
///
/// - one string that does not decode as a card but reads as a chunk (a
///   valid checksum, a chunk header this release reads, a count of 2 or
///   more and an index below it) is refused as [`Error::LoneChunk`];
/// - two or more strings that are not one chunk set, but each decode as a
///   single-string card, are refused as [`Error::SeparateCards`];
/// - two or more whose first begins `mr1` and a later one does not, as
///   [`Error::GroupsSplit`] ([`check_not_split`]), before anything else;
/// - a single-string card among chunks, as [`Error::NotAChunk`]
///   ([`name_single_card`]).
///
/// Otherwise the refusal is the form's own. Nothing refused one way is ever
/// accepted the other way.
pub fn decode_strings<S: AsRef<str>>(strings: &[S], network: Network) -> Result<Card, Error> {
    match strings {
        [] => Err(Error::NoStrings),
        [one] => {
            card::decode_string(one.as_ref(), network).map_err(|e| match read_chunk(one.as_ref()) {
                // A chunk this release reads, whose header could be part of
                // a set (count ≥ 2, index below it): named with its index
                // and count. Otherwise the single string's own refusal (for
                // a chunk, its refusal as a single card).
                Ok(c) if c.header.count >= CHUNK_COUNT_MIN && c.header.index < c.header.count => {
                    Error::LoneChunk {
                        index: c.header.index,
                        count: c.header.count,
                    }
                }
                _ => e,
            })
        }
        _ => {
            check_not_split(strings)?;
            decode_chunks(strings, network).map_err(|e| {
                if strings
                    .iter()
                    .all(|s| card::decode_string(s.as_ref(), network).is_ok())
                {
                    Error::SeparateCards(strings.len())
                } else {
                    name_single_card(strings, e)
                }
            })
        }
    }
}

/// Writes a chunked card for `header` and payload `d` (as
/// [`card::encode_card`] takes them) in `count` chunks, or the fewest that
/// fit. The chunks are decoded before they are returned and must decode back
/// to `header` and `d`. Like [`card::encode_card`] it applies no md-codec
/// mint policy.
pub fn encode_card_chunked(
    header: &Header,
    d: &md_codec::Descriptor,
    network: Network,
    count: Option<usize>,
) -> Result<Vec<String>, Error> {
    let (hb, carried) = card::writer_parts(header, d, network)?;
    let strings = frame(&content(&hb, &carried), count)?;
    let c = decode_chunks(&strings, network)?;
    card::check_round_trip(&c, header, d)?;
    Ok(strings)
}

/// A card's size against the chunked capacity (spec §7 `create`): the
/// header's field bits, the payload P's bits and the content's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    /// The header's field bits (its symbols, 5 bits each).
    pub header_bits: usize,
    /// The carried payload's bits (P).
    pub payload_bits: usize,
    /// The content's bytes, as a chunked card frames it.
    pub content_bytes: usize,
}

impl Capacity {
    /// The most content bytes a card carries: 64 chunks × 45 bytes.
    pub const MAX_BYTES: usize = MAX_CHUNKS * CHUNK_BYTES_MAX;

    /// Whether the content fits.
    pub fn fits(&self) -> bool {
        self.content_bytes <= Self::MAX_BYTES
    }
}

/// The size of the card `header` and `d` make (as [`encode_card_strings`]
/// would write it), before anything is written.
pub fn capacity(
    header: &Header,
    d: &md_codec::Descriptor,
    network: Network,
) -> Result<Capacity, Error> {
    let (hb, carried) = card::writer_parts(header, d, network)?;
    Ok(Capacity {
        header_bits: hb.to_symbols().len() * header::SYMBOL_BITS,
        payload_bits: carried.bit_len(),
        content_bytes: content(&hb, &carried).len(),
    })
}

/// `create`'s up-front capacity refusal (spec §7 `create`, r35 N-3, Q11
/// closed): a card whose content exceeds 64 × 45 = 2,880 bytes is refused
/// with the header bytes, the payload bytes (P), the bound and the lever,
/// naming `--no-fingerprints` when `fingerprints` (the card is to carry a
/// Fingerprints TLV).
pub fn check_capacity(
    header: &Header,
    d: &md_codec::Descriptor,
    network: Network,
    fingerprints: bool,
) -> Result<Capacity, Error> {
    let c = capacity(header, d, network)?;
    if c.fits() {
        return Ok(c);
    }
    Err(Error::CardOverCapacity {
        content_bytes: c.content_bytes,
        header_bytes: c.content_bytes.saturating_sub(c.payload_bits.div_ceil(8)),
        payload_bytes: c.payload_bits.div_ceil(8),
        fingerprints,
    })
}

/// Writes a card as one string when its data fits one (at most 80 data
/// symbols), else as the fewest chunks (spec §3: "an md1 card near that
/// limit becomes a chunked `mr1`").
pub fn encode_card_strings(
    header: &Header,
    d: &md_codec::Descriptor,
    network: Network,
) -> Result<Vec<String>, Error> {
    let (hb, carried) = card::writer_parts(header, d, network)?;
    if card::assemble(&hb, &carried, 0).len() <= crate::bch::DATA_SYMBOLS_MAX {
        Ok(vec![card::encode_card(header, d, network)?])
    } else {
        encode_card_chunked(header, d, network, None)
    }
}

/// Writes a card of K shapes (spec §3 *Shapes*: `card := header ‖ pad to
/// 5 bits ‖ P_0 ‖ … ‖ P_{K−1} ‖ final pad`): `header` with shapes 1 … K − 1
/// in `header.more_shapes`, and each shape's payload `ds[k]` in P⁺'s form
/// (shape k's own `@j` at card seat `mapping[j]`'s convention path). One
/// string when it fits 80 data symbols, else the fewest chunks of the
/// content (header symbols ‖ the payloads ‖ the zero bits to a byte). The
/// strings are decoded before they are returned and must decode back to
/// `header` and `ds`. Like [`card::encode_card`] it applies no md-codec
/// mint policy. A one-shape card is [`encode_card_strings`]'s.
pub fn encode_card_shapes(
    header: &Header,
    ds: &[md_codec::Descriptor],
    network: Network,
) -> Result<Vec<String>, Error> {
    if ds.len() != header.shape_count() {
        return Err(Error::HeaderEncode(format!(
            "a card of {} shapes has {} payloads",
            header.shape_count(),
            ds.len()
        )));
    }
    if let ([d], false) = (ds, header.is_addendum()) {
        return encode_card_strings(header, d, network);
    }
    let (hb, run) = shapes_parts(header, ds, network)?;
    let symbols = card::assemble(&hb, &run, 0);
    let strings = if symbols.len() <= crate::bch::DATA_SYMBOLS_MAX {
        vec![crate::codex32::wrap(&symbols)?]
    } else {
        frame(&content(&hb, &run), None)?
    };
    let c = decode_strings(&strings, network)?;
    let back = (0..ds.len()).all(|k| c.shape(k).is_ok_and(|s| s.descriptor() == &ds[k]));
    if c.header != header.canonical() || !back {
        return Err(Error::HeaderEncode(
            "the card does not decode back to its content".into(),
        ));
    }
    Ok(strings)
}

/// `create`'s capacity refusal ([`check_capacity`]) for a card of K shapes
/// (spec §3 *Shapes*: each P_k keeps its cap, refused by
/// [`card::check_total_bits`], and the card its 64-chunk cap): the payload
/// bytes are the shapes' payloads together.
pub fn check_capacity_shapes(
    header: &Header,
    ds: &[md_codec::Descriptor],
    network: Network,
    fingerprints: bool,
) -> Result<Capacity, Error> {
    if let ([d], false) = (ds, header.is_addendum()) {
        return check_capacity(header, d, network, fingerprints);
    }
    let (hb, run) = shapes_parts(header, ds, network)?;
    let c = Capacity {
        header_bits: hb.to_symbols().len() * header::SYMBOL_BITS,
        payload_bits: run.bit_len(),
        content_bytes: content(&hb, &run).len(),
    };
    if c.fits() {
        return Ok(c);
    }
    Err(Error::CardOverCapacity {
        content_bytes: c.content_bytes,
        header_bytes: c.content_bytes.saturating_sub(c.payload_bits.div_ceil(8)),
        payload_bytes: c.payload_bits.div_ceil(8),
        fingerprints,
    })
}

/// The header bits and the payloads P_0 ‖ … ‖ P_{K−1} of a card of K
/// shapes ([`encode_card_shapes`]).
fn shapes_parts(
    header: &Header,
    ds: &[md_codec::Descriptor],
    network: Network,
) -> Result<(HeaderBits, BitRun), Error> {
    let rounds = header.rounds.as_deref();
    let mut carried = Vec::with_capacity(ds.len());
    for (k, d) in ds.iter().enumerate() {
        if header.path_convention {
            let seats: Vec<u8> = match k {
                0 => header
                    .shape0_mapping
                    .clone()
                    .unwrap_or_else(|| (0..d.n).collect()),
                k => header.more_shapes[k - 1].mapping.clone(),
            };
            let want = card::with_convention_seat_paths(d, &seats, rounds, network)?;
            if card::resolved_paths(&want)? != card::resolved_paths(d)? {
                return Err(Error::HeaderEncode(format!(
                    "shape {k}'s payload paths are not the path convention's for its card seats"
                )));
            }
        }
        let p = card::carried_bits(d, header.path_convention)?;
        card::check_total_bits("P", p.bit_len())?;
        carried.push(p);
    }
    let lengths: Vec<usize> = carried[..carried.len() - 1]
        .iter()
        .map(BitRun::bit_len)
        .collect();
    let hb = header.encode_with_lengths(&crate::rows::CardRows, &lengths)?;
    let all: Vec<bool> = carried.iter().flat_map(BitRun::to_bits).collect();
    Ok((hb, BitRun::from_bits(&all)))
}
