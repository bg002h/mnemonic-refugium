//! M8's vector family (plan §4): chunked cards (spec §3 *Chunked form*;
//! [`crate::chunked`]).
//!
//! A vector is a list of `mr1` strings given as one chunked card. Its JSON
//! records each string's chunk header (or why it is not a chunk), what
//! reassembly and decoding make of the set ([`crate::chunked::decode_chunks`]:
//! the decoded card, its identity and its (0, 0) md1, or the refusal), and
//! what `mr repair` makes of it ([`crate::repair::repair_chunks`]: the
//! corrected strings and exit code, or the refusal and exit code 2). A pair
//! vector also records the same card as one string, a strings vector what
//! [`crate::chunked::decode_strings`] makes of strings whose form it must
//! pick, and a writer vector what the chunk writer refuses.
//!
//! Tags: none (its header is normative since the owner closed §9 Q1,
//! 2026-10-04; the purpose number since §9 Q35's closing, spec PR 35; the
//! chunk layout is ruled).
//!
//! The builders are public so the M8 tests build their sets the same way.

use md_codec::Descriptor;
use md_codec::bitstream::BitWriter;
use serde_json::{Value, json};

use crate::card::BitRun;
use crate::chunked::{self, check_set, content, frame, read_chunk};
use crate::corpus_m6::{
    self as c6, HEIGHT, NO_AXIS, OWNER_HEIR, SORTED3, bip48_paths, conv, header, keyed, none,
    with_decl,
};
use crate::corpus_m7::{self as c7, identity_json};
use crate::header::Header;
use crate::layout::{
    CHUNK_COUNT_BITS, CHUNK_HEADER_BITS, CHUNK_INDEX_BITS, CHUNK_SET_ID_BITS, Question,
    VERSION_BITS,
};
use crate::rows::{CardRows, Preset};
use crate::{Error, Network, codex32, repair};

const T: Network = Network::Testnet;

/// One M8 vector.
#[derive(Debug, Clone)]
pub struct ChunkVector {
    /// Name (file family).
    pub name: &'static str,
    /// TRACE rows it pins.
    pub trace_rows: &'static [&'static str],
    /// What the vector shows.
    pub note: &'static str,
    /// Its input.
    pub input: ChunkInput,
    /// Whether the card carries the path convention (its P⁺ uses `Pr`).
    pub convention: bool,
}

/// A vector's input.
#[derive(Debug, Clone)]
pub enum ChunkInput {
    /// Strings given as one chunked card.
    Chunks(Vec<String>),
    /// One card as a single string and as a chunk set.
    Pair {
        /// The single string.
        single: String,
        /// The chunk set.
        chunks: Vec<String>,
    },
    /// Strings given to [`crate::chunked::decode_strings`], which picks the
    /// form by their count (a reader that does not know the form).
    Strings(Vec<String>),
    /// The chunk writer asked to frame `bytes` zero bytes in `count` chunks
    /// (the fewest when `None`).
    Frame {
        /// The content's length in bytes.
        bytes: usize,
        /// The count asked for.
        count: Option<usize>,
    },
}

/// A chunk header's fields as written, unchecked (a test hook for refused
/// headers): the 5-bit version, the flag, the 20-bit set id, the 6-bit count
/// field (count − 1) and the 6-bit index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawHeader {
    /// The version field.
    pub version: u8,
    /// The chunked flag.
    pub flag: bool,
    /// The chunk-set id field.
    pub set_id: u32,
    /// The count field, count − 1.
    pub count_field: u8,
    /// The index field.
    pub index: u8,
}

/// Strings whose data symbols are `data`, with the checksum recomputed.
fn rewrap(data: &[u8], upper: bool) -> String {
    let mut word = data.to_vec();
    word.extend(crate::bch::create_checksum(data));
    codex32::render(&word, upper)
}

/// `chunk` with its 38 header bits replaced by `f` of their raw fields and
/// its checksum recomputed (md-codec's `restamp_chunk_header`), so the
/// changed header passes the string layer and reaches the set's checks.
pub fn restamp(chunk: &str, f: impl FnOnce(&mut RawHeader)) -> String {
    let parsed = codex32::parse(chunk).expect("a chunk string");
    let data = &parsed.symbols[..parsed.symbols.len() - crate::bch::CHECKSUM_SYMBOLS];
    let bits = BitRun::from_symbols(data).expect("symbols").to_bits();
    let field = |at: usize, n: usize| {
        bits[at..at + n]
            .iter()
            .fold(0u32, |acc, &b| (acc << 1) | u32::from(b))
    };
    let v = VERSION_BITS as usize;
    let s = CHUNK_SET_ID_BITS;
    let c = CHUNK_COUNT_BITS;
    let mut raw = RawHeader {
        version: field(0, v) as u8,
        flag: bits[v],
        set_id: field(v + 1, s),
        count_field: field(v + 1 + s, c) as u8,
        index: field(v + 1 + s + c, CHUNK_INDEX_BITS) as u8,
    };
    f(&mut raw);
    let mut w = BitWriter::new();
    w.write_bits(u64::from(raw.version), v);
    w.write_bits(u64::from(raw.flag), 1);
    w.write_bits(u64::from(raw.set_id), s);
    w.write_bits(u64::from(raw.count_field), c);
    w.write_bits(u64::from(raw.index), CHUNK_INDEX_BITS);
    let mut out = BitRun::new(&w.into_bytes(), CHUNK_HEADER_BITS)
        .expect("38 bits")
        .to_bits();
    out.extend_from_slice(&bits[CHUNK_HEADER_BITS..]);
    rewrap(&BitRun::from_bits(&out).to_symbols(), parsed.upper)
}

/// `s` with the symbol at data position `pos` (0-indexed after `mr1`) XORed
/// with `mask`, checksum left as it was (a substitution `repair` corrects).
pub fn substitute(s: &str, pos: usize, mask: u8) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let i = codex32::PREFIX.len() + pos;
    let sym = codex32::ALPHABET
        .find(c[i].to_ascii_lowercase())
        .expect("alphabet") as u8;
    c[i] = codex32::symbol_char((sym ^ mask) & 0x1f, c[i].is_ascii_uppercase());
    c.into_iter().collect()
}

/// `s` with `extra` zero data symbols appended and the checksum recomputed.
pub fn extend_zero(s: &str, extra: usize) -> String {
    let mut data = codex32::unwrap(s).expect("valid");
    data.extend(std::iter::repeat_n(0u8, extra));
    rewrap(&data, false)
}

/// A chunk string of the data symbols `data` (checksum computed).
pub fn chunk_string(data: &[u8]) -> String {
    rewrap(data, false)
}

/// The chunked card of the family: the spec's owner-heir template with
/// synthetic keys (Fingerprints and Pubkeys TLVs), preset `classic`, a
/// height delta and the path convention. Its content is too long for one
/// string.
pub fn keyed_owner_heir() -> (Header, Descriptor) {
    let d = conv(&keyed(OWNER_HEIR), None, T);
    let h = header(
        &d,
        HEIGHT,
        crate::header::SlotTable::Preset(Preset::Classic.id()),
        17,
        true,
    );
    (h, d)
}

/// A flag-clear keyed 2-of-3 (`wsh(sortedmulti(2,@0,@1,@2))`) at BIP 48
/// paths, preset `none`: a second chunked card.
pub fn keyed_sorted3() -> (Header, Descriptor) {
    let d = with_decl(&keyed(SORTED3), bip48_paths(3));
    let h = header(&d, NO_AXIS, none().0, 1, false);
    (h, d)
}

/// A card's content (header symbols ‖ P ‖ pad) for header `h` and payload
/// `d` as the writer carries it.
pub fn card_content(h: &Header, d: &Descriptor) -> Vec<u8> {
    let hb = h.encode(&CardRows).expect("header encodes");
    let carried = crate::card::carried_bits(d, h.path_convention).expect("payload encodes");
    content(&hb, &carried)
}

/// The chunks of `h` and `d` in `count` chunks (the fewest when `None`).
pub fn chunks_of(h: &Header, d: &Descriptor, count: Option<usize>) -> Vec<String> {
    frame(&card_content(h, d), count).expect("frames")
}

/// The keyless cards the pad search draws from: (template, convention).
fn pad_pool() -> Vec<(Header, Descriptor)> {
    let mut out = Vec::new();
    for text in [
        SORTED3,
        OWNER_HEIR,
        c6::MULTI3,
        c6::IDENTITY4,
        c6::NESTED,
        c6::OLDER_HEIR,
    ] {
        for keyed_card in [false, true] {
            let base = if keyed_card {
                keyed(text)
            } else {
                c6::keyless(text)
            };
            let axis = if text == OWNER_HEIR || text == c6::IDENTITY4 {
                HEIGHT
            } else {
                NO_AXIS
            };
            for convention in [false, true] {
                let d = if convention {
                    conv(&base, None, T)
                } else {
                    with_decl(&base, bip48_paths(base.n))
                };
                out.push((header(&d, axis, none().0, 1, convention), d));
            }
        }
    }
    // The three-seat convention card with seat 1 at rounds of every varint
    // width, with and without one slot of room (spec §3 *Shapes*: the shape
    // table's 11 bits): the header's length moves the pad.
    for room in [0u16, 1] {
        for round in [1u32, 2, 16, 300, 70_000, 1 << 20] {
            for seats in [&[1u8][..], &[1, 2]] {
                let rounds: Vec<_> = seats
                    .iter()
                    .map(|&seat| crate::header::SeatRound { seat, round })
                    .collect();
                let d = conv(&c6::keyless(SORTED3), Some(&rounds), T);
                let mut h = header(&d, NO_AXIS, none().0, 1, true);
                h.rounds = Some(rounds);
                h.room = room;
                out.push((h, d));
            }
        }
    }
    out
}

/// The first card of the pad pool whose chunked padding after P is `pad`
/// bits (the pool covers every value 0 … 7).
pub fn card_with_pad(pad: usize) -> (Header, Descriptor) {
    pad_pool()
        .into_iter()
        .find(|(h, d)| {
            let hb = h.encode(&CardRows).expect("header");
            let p = crate::card::carried_bits(d, h.path_convention).expect("payload");
            crate::card::chunked_pad(hb.to_symbols().len() * 5, p.bit_len()) == pad
        })
        .unwrap_or_else(|| panic!("no pool card has a chunked pad of {pad} bits"))
}

fn vector(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    input: ChunkInput,
) -> ChunkVector {
    ChunkVector {
        name,
        trace_rows,
        note,
        input,
        convention: false,
    }
}

/// Every M8 vector.
pub fn vectors() -> Vec<ChunkVector> {
    let (hk, dk) = keyed_owner_heir();
    let big = chunks_of(&hk, &dk, None);
    let (hs, ds) = keyed_sorted3();
    let other = chunks_of(&hs, &ds, None);
    assert!(big.len() >= 3, "the keyed owner-heir card spans 3 chunks");

    // The same content as a single string and as a chunk set (spec §3).
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    let pair = frame(
        &content(&h0.encode(&CardRows).expect("header"), &p0),
        Some(2),
    )
    .expect("frames");

    // Padding: a card whose chunked pad is 7 bits, and one extra zero byte.
    let (h7, d7) = card_with_pad(7);
    let pad7 = chunks_of(&h7, &d7, None);
    let mut extra = card_content(&hs, &ds);
    extra.push(0);
    let extra_byte = frame(&extra, None).expect("frames");

    // Per-chunk refusals.
    let mut too_short = big.clone();
    too_short[1] = chunk_string(&[1, 0, 0, 0, 0, 0, 0]);
    let restamped = |i: usize, f: fn(&mut RawHeader)| {
        let mut cs = big.clone();
        cs[i] = restamp(&cs[i], f);
        cs
    };
    let version = restamped(1, |h| h.version = 2);
    let flag = restamped(1, |h| h.flag = false);
    let count_one = restamped(0, |h| h.count_field = 0);
    let index_high = restamped(2, |h| h.index = 3 + h.count_field);
    let mut chunk_pad = big.clone();
    chunk_pad[1] = extend_zero(&chunk_pad[1], 1);
    let mut md_hrp = big.clone();
    md_hrp[1] = {
        let data = codex32::unwrap(&big[1]).expect("valid");
        let mut input = md_codec::bch::hrp_expand("md");
        input.extend_from_slice(&data);
        input.extend([0u8; 13]);
        let p = md_codec::bch::polymod_run(&input) ^ md_codec::bch::MD_REGULAR_CONST;
        let mut w = data.clone();
        w.extend((0..13).map(|i| ((p >> (5 * (12 - i))) & 0x1f) as u8));
        format!("md1{}", &codex32::render(&w, false)[3..])
    };

    // Set refusals (md-codec's T2e, T2f, T2g and the rest).
    let set_id_field = restamped(1, |h| h.set_id ^= 1);
    let foreign: Vec<String> = big
        .iter()
        .map(|c| restamp(c, |h| h.set_id = 0x0_aaaa))
        .collect();
    let mut mixed = big.clone();
    mixed[1] = other[1].clone();
    let count_mismatch = restamped(0, |h| h.count_field += 1);
    let mut too_many = big.clone();
    too_many.push(big[1].clone());
    let duplicate = restamped(1, |h| h.index = 0);
    let mut gap = big.clone();
    gap.remove(1);
    let mut last = big.clone();
    last.pop();
    // One byte moved from the last chunk to the first: the same content,
    // sliced as no writer slices it.
    let sizes = {
        // Sliced from the content, not read back from `big`, so the
        // generator never leans on the reader it feeds.
        let whole = card_content(&hk, &dk);
        let set_id = chunked::chunk_set_id(&whole);
        let n = big.len();
        let mut at = 0;
        let mut slices: Vec<Vec<u8>> = chunked::chunk_sizes(whole.len(), n)
            .expect("the writer's own count")
            .into_iter()
            .map(|k| {
                at += k;
                whole[at - k..at].to_vec()
            })
            .collect();
        let moved = slices[n - 1].remove(0);
        slices[0].push(moved);
        let count = n as u8;
        slices
            .iter()
            .enumerate()
            .map(|(i, bytes)| {
                let mut w = BitWriter::new();
                chunked::ChunkHeader {
                    version: crate::layout::VERSION,
                    set_id,
                    count,
                    index: i as u8,
                }
                .write(&mut w)
                .expect("header");
                for &b in bytes {
                    w.write_bits(u64::from(b), 8);
                }
                let bits = w.bit_len();
                chunk_string(
                    &BitRun::new(&w.into_bytes(), bits)
                        .expect("bits")
                        .to_symbols(),
                )
            })
            .collect::<Vec<_>>()
    };

    // RA (spec §9 Q11, r36 N-5): the same content framed at one chunk more
    // than max(2, ⌈len / 45⌉), each slice the writer's for that count.
    let noncanonical = {
        let whole = card_content(&hk, &dk);
        frame(&whole, Some(chunked::chunk_count_min(whole.len()) + 1)).expect("frames")
    };

    // RB (spec e69c7f1 §3 *Chunked form*, §4 step (0)): the chunk version
    // 0 of the build's old framing; the symbol-pad cases, each on the first
    // chunk of the set whose slice length fits.
    let version0 = restamped(1, |h| h.version = 0);
    let flag_clear_v15 = restamped(1, |h| h.flag = false);
    let slice_len = |c: &str| {
        (codex32::unwrap(c).expect("valid").len() * crate::header::SYMBOL_BITS - CHUNK_HEADER_BITS)
            / 8
    };
    // The family's sets in turn (the keyed owner-heir, the keyed 2-of-3,
    // the 7-bit-pad card, the 2-chunk pair), first chunk that fits.
    let pad_sets = [
        (big.clone(), hk.path_convention),
        (other.clone(), hs.path_convention),
        (pad7.clone(), h7.path_convention),
        (pair.clone(), h0.path_convention),
    ];
    let pad_case = |mods: &[usize], f: &dyn Fn(&str) -> String| {
        let ((set, convention), i) = pad_sets
            .iter()
            .find_map(|entry| {
                let set = &entry.0;
                (0..set.len())
                    .find(|&i| {
                        let n = slice_len(&set[i]);
                        mods.contains(&(n % 5)) && n < crate::layout::CHUNK_BYTES_MAX
                    })
                    .map(|i| (entry, i))
            })
            .expect("a chunk of the family has a slice length that fits");
        let mut cs = set.clone();
        cs[i] = f(&cs[i]);
        (cs, *convention)
    };
    let pad_extra_symbol = pad_case(&[0, 2, 4], &|c| extend_zero(c, 1));
    let pad34_extra_byte = pad_case(&[1, 3], &|c| extend_zero(c, 1));
    let pad_nonzero_bit = pad_case(&[0, 1, 2, 3], &|c| {
        let data = codex32::unwrap(c).expect("valid");
        let mut b = BitRun::from_symbols(&data).expect("symbols").to_bits();
        let last = b.len() - 1;
        b[last] = true;
        chunk_string(&BitRun::from_bits(&b).to_symbols())
    });
    // Card version 7 in a set's reassembled content, framed soundly.
    let version7_content = {
        let mut c = card_content(&hk, &dk);
        c[0] = (c[0] & 0x07) | (7 << 3);
        frame(&c, Some(big.len())).expect("frames")
    };
    // Step (0) and the set-rule order.
    let step0_string_layer = {
        let mut cs = restamped(1, |h| h.version = 2);
        cs[2] = substitute(&cs[2], 20, 3);
        cs
    };
    let step0_index = {
        let mut cs = restamped(0, |h| h.index = 9);
        cs[1] = restamp(&cs[1], |h| h.set_id ^= 2);
        cs
    };
    let count_before_id = {
        let mut cs = restamped(2, |h| h.count_field = 4);
        cs[3] = restamp(&cs[3], |h| h.set_id ^= 4);
        cs
    };

    // Repair: corrections in two chunks; an uncorrectable chunk; and the
    // three header cells with a correctable substitution beside them.
    let mut corrected = big.clone();
    corrected[0] = substitute(&substitute(&corrected[0], 3, 1), 40, 7);
    corrected[2] = substitute(&corrected[2], 10, 31);
    let mut uncorrectable = corrected.clone();
    for (k, pos) in [2usize, 9, 17, 25, 33].into_iter().enumerate() {
        uncorrectable[1] = substitute(&uncorrectable[1], pos, 1 + k as u8);
    }
    let with_sub = |mut cs: Vec<String>| {
        cs[0] = substitute(&cs[0], 12, 5);
        cs
    };

    // Case (M2's rule, per string): one upper-case letter inside chunk 1,
    // and chunk 2 wholly upper case.
    let mut mixed_case = big.clone();
    mixed_case[1] = {
        let mut b: Vec<u8> = mixed_case[1].bytes().collect();
        let i = (3..b.len())
            .find(|&i| b[i].is_ascii_lowercase())
            .expect("a letter");
        b[i] = b[i].to_ascii_uppercase();
        String::from_utf8(b).expect("ascii")
    };
    let mut upper_chunk = big.clone();
    upper_chunk[2] = upper_chunk[2].to_ascii_uppercase();

    // The form told apart only on refusal (M8 review m2): one chunk given
    // alone, and two single-string cards given together.
    let lone = big[1..2].to_vec();
    let (h3, p3) = c7::three_seat(None);
    let separate = vec![single.clone(), c7::string(&h3, &p3)];
    let separate_convention = h0.path_convention || h3.path_convention;

    // RC stage C (spec `9c0dc44`, E38, r52 M-1-M-3): content under 2 bytes,
    // two chunks of 0 and 1 byte in all (8 data symbols: the 38-bit header
    // and 3 pad bits; 9: the header and 1 byte), set id 0x5a5a5.
    let short_set = |slices: &[&[u8]]| -> Vec<String> {
        slices
            .iter()
            .enumerate()
            .map(|(i, bytes)| {
                let mut w = BitWriter::new();
                chunked::ChunkHeader {
                    version: crate::layout::VERSION,
                    set_id: 0x5a5a5,
                    count: slices.len() as u8,
                    index: i as u8,
                }
                .write(&mut w)
                .expect("header");
                for &b in *bytes {
                    w.write_bits(u64::from(b), 8);
                }
                let bits = w.bit_len();
                chunk_string(
                    &BitRun::new(&w.into_bytes(), bits)
                        .expect("bits")
                        .to_symbols(),
                )
            })
            .collect()
    };
    let two_empty = short_set(&[&[], &[]]);
    let one_byte = short_set(&[&[0xa5], &[]]);

    let conv_card = |v: ChunkVector| ChunkVector {
        convention: true,
        ..v
    };
    vec![
        conv_card(vector(
            "m8_chunk_vec_chunked_card",
            &[
                "m8_chunk_vec_chunked_card",
                "m8_chunk_over_80_symbols",
                "m8_chunk_split_reassemble",
                "m8_chunk_header_layout",
            ],
            "a keyed owner-heir card (preset classic, a height delta, the path convention) too long for one string: a chunk set that decodes, with its (0, 0) md1 printed through md-codec's split_unadmitted",
            ChunkInput::Chunks(big.clone()),
        )),
        conv_card(vector(
            "m8_chunk_vec_digest_single_eq_chunked",
            &["m8_chunk_vec_digest_single_eq_chunked"],
            "the owner-heir card (preset classic, Lh = 71) as one string and as 2 chunks: one set id and one digest",
            ChunkInput::Pair {
                single,
                chunks: pair,
            },
        )),
        ChunkVector {
            convention: h7.path_convention,
            ..vector(
                "m8_chunk_vec_pad7",
                &["m8_chunk_pad_le7"],
                "a chunked card whose content needs 7 zero bits after P to reach a byte: accepted",
                ChunkInput::Chunks(pad7),
            )
        },
        vector(
            "m8_chunk_vec_pad_extra_byte_refused",
            &["m8_chunk_pad_le7"],
            "the keyed 2-of-3 with one more zero byte after its content: more than 7 bits after P, refused; repair prints nothing (errata E105: exit 2)",
            ChunkInput::Chunks(extra_byte),
        ),
        conv_card(vector(
            "m8_chunk_vec_one_string_refused",
            &["m8_chunk_split_reassemble"],
            "one chunk given alone as a chunked card: refused (one string is a single-string card)",
            ChunkInput::Chunks(big[..1].to_vec()),
        )),
        conv_card(vector(
            "m8_chunk_vec_too_short_refused",
            &["m8_chunk_header_layout"],
            "chunk 1 is 7 data symbols (35 bits), too short for its 38-bit chunk header: refused",
            ChunkInput::Chunks(too_short),
        )),
        conv_card(vector(
            "m8_chunk_vec_version_refused",
            &["m8_chunk_header_layout"],
            "chunk 1 carries version 2: refused",
            ChunkInput::Chunks(version),
        )),
        conv_card(vector(
            "m8_chunk_vec_flag_clear_refused",
            &["m8_chunk_header_layout"],
            "chunk 1's chunked flag is clear: refused",
            ChunkInput::Chunks(flag),
        )),
        conv_card(vector(
            "m8_chunk_vec_count_one_refused",
            &["m8_chunk_header_layout"],
            "chunk 0 says the card has 1 chunk: the others say 4, so a count mismatch at string 1 (a count of 1 is a set rule): refused",
            ChunkInput::Chunks(count_one),
        )),
        conv_card(vector(
            "m8_chunk_vec_index_out_of_range_refused",
            &["m8_chunk_header_layout"],
            "chunk 2 carries index 6 in a set of 4: refused at the set's index rule, naming string 2",
            ChunkInput::Chunks(index_high),
        )),
        conv_card(vector(
            "m8_chunk_vec_chunk_padding_refused",
            &["m8_chunk_header_layout"],
            "chunk 1 carries one extra zero data symbol (5 or more bits after its last byte): refused",
            ChunkInput::Chunks(chunk_pad),
        )),
        conv_card(vector(
            "m8_chunk_vec_md_hrp_refused",
            &["m8_chunk_split_reassemble"],
            "chunk 1 re-wrapped as an md1 string (HRP md, md1's residue): refused at the string layer",
            ChunkInput::Chunks(md_hrp),
        )),
        conv_card(vector(
            "m8_chunk_vec_set_id_mismatch_refused",
            &["m8_chunk_repair_set_id_mismatch"],
            "chunk 1 carries another chunk-set id (md-codec's T2g, the fields disagree): refused",
            ChunkInput::Chunks(set_id_field),
        )),
        conv_card(vector(
            "m8_chunk_vec_set_id_content_refused",
            &["m8_chunk_repair_set_id_mismatch"],
            "every chunk carries the chunk-set id 0x0aaaa, which is not the content's (md-codec's T2g, the derived id): refused",
            ChunkInput::Chunks(foreign),
        )),
        conv_card(vector(
            "m8_chunk_vec_mixed_sets_refused",
            &["m8_chunk_repair_set_id_mismatch"],
            "chunk 1 of another card (the keyed 2-of-3) in the keyed owner-heir set: refused",
            ChunkInput::Chunks(mixed),
        )),
        conv_card(vector(
            "m8_chunk_vec_count_mismatch_refused",
            &["m8_chunk_repair_count_mismatch"],
            "chunk 0 says the card has one chunk more than the others do (md-codec's T2e): refused",
            ChunkInput::Chunks(count_mismatch),
        )),
        conv_card(vector(
            "m8_chunk_vec_too_many_refused",
            &["m8_chunk_split_reassemble"],
            "chunk 1 given twice, one string more than the count: a surplus string repeats an index, refused as that duplicate",
            ChunkInput::Chunks(too_many),
        )),
        conv_card(vector(
            "m8_chunk_vec_duplicate_refused",
            &["m8_chunk_repair_index_gap"],
            "chunk 1 restamped to index 0 (md-codec's T2f: a repeated index, and so a gap): refused",
            ChunkInput::Chunks(duplicate),
        )),
        conv_card(vector(
            "m8_chunk_vec_index_gap_refused",
            &["m8_chunk_repair_index_gap"],
            "chunk 1 missing (an index gap): decode refuses, naming the lowest missing index; repair returns the chunks as given (errata E105: exit 0; the name's `refused` is decode's)",
            ChunkInput::Chunks(gap),
        )),
        conv_card(vector(
            "m8_chunk_vec_missing_last_refused",
            &["m8_chunk_repair_index_gap"],
            "the last chunk missing: decode refuses; repair returns the chunks as given (errata E105: exit 0; the name's `refused` is decode's)",
            ChunkInput::Chunks(last),
        )),
        conv_card(vector(
            "m8_chunk_vec_sizes_refused",
            &["m8_chunk_split_reassemble"],
            "the same content with one byte moved from the last chunk to the first, as no writer slices it: refused",
            ChunkInput::Chunks(sizes),
        )),
        conv_card(vector(
            "m8_chunk_vec_count_noncanonical_refused",
            &["m8_chunk_count_canonical_refused"],
            "the keyed owner-heir card's content framed in one chunk more than max(2, ceil(len / 45)), sliced as the writer slices that count: refused",
            ChunkInput::Chunks(noncanonical),
        )),
        conv_card(vector(
            "m8_chunk_vec_repair_corrected",
            &["m8_chunk_repair_atomic"],
            "two substitutions in chunk 0 and one in chunk 2: every verb but repair refuses the set, repair corrects all three (exit 16)",
            ChunkInput::Chunks(corrected),
        )),
        conv_card(vector(
            "m8_chunk_vec_repair_uncorrectable_refused",
            &["m8_chunk_repair_atomic"],
            "the corrected vector's substitutions plus five in chunk 1: repair fails the whole set with no output (exit 2)",
            ChunkInput::Chunks(uncorrectable),
        )),
        conv_card(vector(
            "m8_chunk_vec_repair_count_mismatch_refused",
            &["m8_chunk_repair_count_mismatch"],
            "the count mismatch (T2e) with a correctable substitution in chunk 0: repair refuses the whole set (exit 2)",
            ChunkInput::Chunks(with_sub(restamped(1, |h| h.count_field += 1))),
        )),
        conv_card(vector(
            "m8_chunk_vec_repair_index_gap_refused",
            &["m8_chunk_repair_index_gap"],
            "chunk 1 missing (T2f) with a correctable substitution in chunk 0: decode refuses; repair corrects chunk 0 and returns the incomplete set (errata E105: exit 16; the name's `refused` is decode's)",
            ChunkInput::Chunks(with_sub({
                let mut g = big.clone();
                g.remove(1);
                g
            })),
        )),
        conv_card(vector(
            "m8_chunk_vec_repair_set_id_mismatch_refused",
            &["m8_chunk_repair_set_id_mismatch"],
            "chunk 1 with another chunk-set id (T2g) and a correctable substitution in chunk 0: repair refuses the whole set (exit 2)",
            ChunkInput::Chunks(with_sub(restamped(1, |h| h.set_id ^= 0x8_0000))),
        )),
        vector(
            "m8_chunk_vec_frame_over_64_refused",
            &["m8_chunk_split_reassemble"],
            "content of 2,881 bytes needs 65 chunks of at most 45 bytes: the writer refuses",
            ChunkInput::Frame {
                bytes: 64 * 45 + 1,
                count: None,
            },
        ),
        vector(
            "m8_chunk_vec_frame_count_unusable_refused",
            &["m8_chunk_split_reassemble"],
            "content of 100 bytes asked for in 1 chunk (a chunked card has 2 to 64): the writer refuses",
            ChunkInput::Frame {
                bytes: 100,
                count: Some(1),
            },
        ),
        conv_card(vector(
            "m8_chunk_vec_mixed_case_refused",
            &["m8_chunk_split_reassemble"],
            "chunk 1 with one letter upper case: that string mixes case, refused as M2 refuses it, and the whole set with it",
            ChunkInput::Chunks(mixed_case),
        )),
        conv_card(vector(
            "m8_chunk_vec_upper_chunk_accepted",
            &["m8_chunk_split_reassemble"],
            "chunk 2 wholly upper case among lower-case chunks: case is per string (M2), so the set decodes as the lower-case one does",
            ChunkInput::Chunks(upper_chunk),
        )),
        conv_card(vector(
            "m8_chunk_vec_lone_chunk_refused",
            &["m8_chunk_split_reassemble"],
            "chunk 1 of the keyed owner-heir card given alone to a reader that picks the form by count: not a card, and named as chunk 1 of 4",
            ChunkInput::Strings(lone),
        )),
        conv_card(vector(
            "m8_chunk_vec_version0_refused",
            &["m8_chunk_vec_version0_refused"],
            "chunk 1 restamped to version 0 (first symbol q): refused in step (0)",
            ChunkInput::Chunks(version0),
        )),
        conv_card(vector(
            "m8_chunk_vec_flag_clear_v15_refused",
            &["m8_chunk_vec_flag_clear_v15_refused"],
            "chunk 1 at the read version with its chunked flag clear: refused in step (0)",
            ChunkInput::Chunks(flag_clear_v15),
        )),
        ChunkVector {
            convention: pad_extra_symbol.1,
            ..vector(
                "m8_chunk_vec_pad_extra_symbol_refused",
                &["m8_chunk_vec_pad_extra_symbol_refused"],
                "a chunk whose slice length is 0, 2 or 4 mod 5 with one extra all-zero data symbol (5 to 7 pad bits, checksum recomputed): refused at its symbol pad in step (0)",
                ChunkInput::Chunks(pad_extra_symbol.0),
            )
        },
        ChunkVector {
            convention: pad34_extra_byte.1,
            ..vector(
                "m8_chunk_vec_pad34_extra_byte_refused",
                &["m8_chunk_vec_pad34_extra_byte_refused"],
                "a chunk whose slice length is 1 or 3 mod 5 (pad 3 or 4) with one extra all-zero data symbol, read as one extra zero byte: refused at the slices or the recomputed id",
                ChunkInput::Chunks(pad34_extra_byte.0),
            )
        },
        ChunkVector {
            convention: pad_nonzero_bit.1,
            ..vector(
                "m8_chunk_vec_pad_nonzero_bit_refused",
                &["m8_chunk_vec_pad_nonzero_bit_refused"],
                "a chunk whose symbol pad ends in a one bit (checksum recomputed): refused at its symbol pad in step (0)",
                ChunkInput::Chunks(pad_nonzero_bit.0),
            )
        },
        conv_card(vector(
            "m8_chunk_vec_reassembled_version7_unknown",
            &["m8_chunk_vec_reassembled_version7_unknown"],
            "the keyed owner-heir card's content with card version 7, framed soundly: refused because the strings and their content say different versions; repair prints nothing (errata E105: exit 2)",
            ChunkInput::Chunks(version7_content),
        )),
        conv_card(vector(
            "m8_chunk_vec_step0_string_layer_first",
            &["m8_chunk_decode_step0_order"],
            "chunk 1 at version 2 and a substitution in chunk 2: every string's string layer runs first, so refused at string 2's checksum",
            ChunkInput::Chunks(step0_string_layer),
        )),
        conv_card(vector(
            "m8_chunk_vec_step0_index_at_set_rule",
            &["m8_chunk_decode_step0_order"],
            "chunk 0 at index 9 of 4 and chunk 1 with another chunk-set id: the index is a set rule after the ids, so refused at string 1's id",
            ChunkInput::Chunks(step0_index),
        )),
        conv_card(vector(
            "m8_chunk_vec_set_order_count_before_id",
            &["m8_chunk_set_rule_order"],
            "chunk 2 says 5 chunks and chunk 3 carries another chunk-set id: id and count are checked per string, so refused at string 2's count",
            ChunkInput::Chunks(count_before_id),
        )),
        vector(
            "m8_chunk_vec_two_empty_chunks_refused",
            &["m8_chunk_vec_two_empty_chunks_refused"],
            "two chunks of 8 data symbols, content 0 bytes: the count rule passes (max(2, ceil(0 / 45)) = 2), and the set is refused at the slices with the under-2-bytes text, got [0, 0] (E38)",
            ChunkInput::Chunks(two_empty),
        ),
        vector(
            "m8_chunk_vec_one_byte_pair_refused",
            &["m8_chunk_vec_one_byte_pair_refused"],
            "a 10- and an 8-data-symbol chunk, content 1 byte: the formula slices it [1, 0], which each-at-least-1-byte refuses, with the under-2-bytes text, got [1, 0] (E38, r52 M-2)",
            ChunkInput::Chunks(one_byte),
        ),
        ChunkVector {
            convention: separate_convention,
            ..vector(
                "m8_chunk_vec_separate_cards_refused",
                &["m8_chunk_split_reassemble"],
                "two single-string cards given together: not one chunk set, and named as two separate cards",
                ChunkInput::Strings(separate),
            )
        },
    ]
}

/// The questions a vector depends on: none since Q35's closing (spec PR
/// 35).
pub fn provisional(_vec: &ChunkVector) -> Vec<Question> {
    Vec::new()
}

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// Each string's chunk header, as read.
fn chunks_json(strings: &[String]) -> Value {
    Value::Array(
        strings
            .iter()
            .map(|s| match read_chunk(s) {
                Ok(c) => json!({
                    "ok": true,
                    "version": c.header.version,
                    "chunk_set_id": format!("{:05x}", c.header.set_id),
                    "count": c.header.count,
                    "index": c.header.index,
                    "content_bytes": c.bytes.len(),
                }),
                Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
            })
            .collect(),
    )
}

/// What decoding makes of `strings` as a chunked card on the test network.
fn decode_json(strings: &[String]) -> Result<Value, Error> {
    let mut per = serde_json::Map::new();
    let j = match chunked::decode_chunks(strings, T) {
        Ok(c) => {
            let set = check_set(strings)?;
            let mut j = c6::card_json(&c)?;
            j["identity"] = identity_json(&c)?;
            j["chunk_set_id"] = json!(format!("{:05x}", set.set_id));
            j["content"] = json!(hex(&set.content));
            j
        }
        Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
    };
    per.insert(T.as_str().to_owned(), j);
    Ok(Value::Object(per))
}

/// What `mr repair` makes of `strings` as one chunked card.
fn repair_json(strings: &[String]) -> Value {
    match repair::repair_chunks(strings) {
        // Errata E105: a result `mr repair` does not print is its refusal.
        Ok(r) if !r.prints(r.decodes(crate::Network::Main)) => json!({
            "exit": r.exit_code(crate::Network::Main),
            "refusal": crate::chunked::decode_strings(&r.strings, crate::Network::Main)
                .err()
                .map(|e| e.to_string()),
        }),
        Ok(r) => json!({
            "exit": r.exit_code(crate::Network::Main),
            "strings": r.strings,
            "corrections": r.corrections.iter().map(|c| json!({
                "string_index": c.string_index,
                "position": c.position,
                "was": c.was.to_string(),
                "now": c.now.to_string(),
            })).collect::<Vec<_>>(),
            "report": r.render_text(),
        }),
        Err(e) => json!({ "exit": repair::EXIT_FAILED, "refusal": e.to_string() }),
    }
}

/// A vector's JSON.
pub fn vector_json(vec: &ChunkVector) -> Result<Value, Error> {
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "note": vec.note,
    });
    match &vec.input {
        ChunkInput::Chunks(strings) => {
            out["chunks"] = json!(strings);
            out["chunk_headers"] = chunks_json(strings);
            out["decode"] = decode_json(strings)?;
            out["repair"] = repair_json(strings);
        }
        ChunkInput::Pair { single, chunks } => {
            out["card"] = json!(single);
            let s = crate::card::decode_string(single, T)?;
            let mut sj = c6::card_json(&s)?;
            sj["identity"] = identity_json(&s)?;
            out["single_decode"] = json!({ T.as_str(): sj });
            out["chunks"] = json!(chunks);
            out["chunk_headers"] = chunks_json(chunks);
            out["decode"] = decode_json(chunks)?;
        }
        ChunkInput::Strings(strings) => {
            out["strings"] = json!(strings);
            out["chunk_headers"] = chunks_json(strings);
            let j = match chunked::decode_strings(strings, T) {
                Ok(c) => {
                    let mut j = c6::card_json(&c)?;
                    j["identity"] = identity_json(&c)?;
                    j
                }
                Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
            };
            out["decode_strings"] = json!({ T.as_str(): j });
        }
        ChunkInput::Frame { bytes, count } => {
            out["frame"] = match frame(&vec![0u8; *bytes], *count) {
                Ok(s) => json!({ "content_bytes": bytes, "count": count, "ok": true, "chunks": s }),
                Err(e) => json!({
                    "content_bytes": bytes,
                    "count": count,
                    "ok": false,
                    "refusal": e.to_string(),
                }),
            };
        }
    }
    Ok(out)
}
