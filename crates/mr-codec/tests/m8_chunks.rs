//! M8: chunked cards (spec §3 "String layer and checksum", "The card",
//! "Card digest", §9 Q11; plan M8; errata E25). One test per TRACE row, under
//! the row's exact name, plus the corpus and oracle checks.
//!
//! Every framing claim is checked against `m8_common`, an oracle written from
//! the spec's and E25's text (its own codex32 checksum, bit lists, chunk
//! header, slicing and chunk-set id), never against `mr_codec::chunked`
//! itself; every id against `m7_common`, M7's oracle. The card content the
//! oracle frames is built from a single string's bits, or from header bits
//! written by `m4_common::Raw` (M4's test-local layout writer) and md-codec's
//! own P encoder, never from mr's header or content writer. The chunk layout
//! (Q11) and the header (Q1) are ruled; Q35: the placeholder `Pr` of
//! convention cards.

use crate::m4_common;
use crate::m7_common;
use crate::m8_common;

use std::sync::OnceLock;

use m8_common as o;
use md_codec::{Descriptor, OriginPath, PathDecl, PathDeclPaths};
use mr_codec::card::{self, BitRun, Card, PayloadForm, decode_card_bits, decode_string};
use mr_codec::chunked::{
    self, ChunkHeader, check_set, decode_chunks, decode_strings, encode_card_chunked,
    encode_card_strings, frame, read_chunk,
};
use mr_codec::corpus::{self, CorpusFile, Manifest};
use mr_codec::corpus_m6::{self as c6, CardInput};
use mr_codec::corpus_m7 as c7;
use mr_codec::corpus_m8::{self as c8, ChunkInput};
use mr_codec::header::{BundleEntry, Header, SeatMap, SlotTable};
use mr_codec::layout::{self, CHUNK_BYTES_MAX, CHUNK_HEADER_BITS, Question};
use mr_codec::repair::{self, EXIT_FAILED};
use mr_codec::rows::CardRows;
use mr_codec::{Error, Network};

const T: Network = Network::Testnet;

fn corpus_cached() -> &'static (Manifest, Vec<CorpusFile>) {
    static C: OnceLock<(Manifest, Vec<CorpusFile>)> = OnceLock::new();
    C.get_or_init(|| corpus::generate().expect("corpus generates"))
}

/// A corpus vector's manifest tags and JSON; it must trace to `row`.
fn vector(name: &str, row: &str) -> (Vec<Question>, serde_json::Value) {
    let (m, files) = corpus_cached();
    let e = m
        .vectors
        .iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no vector {name} in the corpus"));
    assert!(
        e.trace_rows.iter().any(|r| r == row),
        "{name} does not trace to {row}"
    );
    let f = files
        .iter()
        .find(|f| f.name == format!("{name}.json"))
        .unwrap();
    (
        e.provisional.clone(),
        serde_json::from_str(&f.contents).unwrap(),
    )
}

fn m8_vec(name: &str) -> c8::ChunkVector {
    c8::vectors()
        .into_iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no M8 vector {name}"))
}

fn vec_chunks(name: &str) -> Vec<String> {
    match m8_vec(name).input {
        ChunkInput::Chunks(c) => c,
        ChunkInput::Pair { chunks, .. } => chunks,
        ChunkInput::Strings(s) => s,
        ChunkInput::Frame { .. } => panic!("{name} frames bytes"),
    }
}

/// The refusal a vector's JSON records under `key` (`decode` per network,
/// or `repair`).
fn decode_refusal(j: &serde_json::Value) -> String {
    let d = &j["decode"]["testnet"];
    assert_eq!(d["ok"], false, "{j}");
    d["refusal"].as_str().unwrap().to_owned()
}

fn repair_refusal(j: &serde_json::Value) -> String {
    assert_eq!(j["repair"]["exit"], u64::from(EXIT_FAILED), "{j}");
    j["repair"]["refusal"].as_str().unwrap().to_owned()
}

/// The refusal inside an `InString` wrapper, with the string's index.
fn in_string(e: Error) -> (usize, Error) {
    match e {
        Error::InString { index, error } => (index, *error),
        e => panic!("not a per-string refusal: {e}"),
    }
}

/// A card's header field bits and P as the oracle reads them from its
/// single string (M7's oracle: its own header walk).
fn oracle_parts_of_single(s: &str, total_bits: usize) -> (Vec<bool>, Vec<bool>) {
    let syms = o::unwrap(s).expect("valid single string");
    let or = m7_common::oracle(&syms, total_bits);
    (or.h, or.p)
}

/// A card's P as md-codec writes it (independent of mr's carried-bits
/// writer): `encode_payload_unadmitted`, with the path declaration emptied
/// under the path convention (spec §3).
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

/// A header's field bits as `m4_common::Raw` writes them: M4's test-local
/// writer of the header layout, written from spec §3's field list and not
/// from `mr_codec::header` (M8 review n6). Only the fields the M8 cards use
/// are mapped: a rows-form table, an own-wallet field or a kind-2 bundle
/// entry panics rather than guess.
fn header_bits(h: &Header) -> Vec<bool> {
    use m4_common::{Bits, Raw, card_entry, md1_entry, u_field, vbits};
    assert!(
        h.more_shapes.is_empty(),
        "the M8 oracle maps one-shape cards"
    );
    let raw = Raw {
        // Spec §3 *Shapes*: "K−1 3 bits, S_total−1 8 bits iff shape-table
        // flag", set on a card with room.
        shape_table: (h.room > 0).then(|| (0, u64::from(h.slots) + u64::from(h.room) - 1)),
        delta_blocks: h.axis.delta_height.map(vbits),
        delta_seconds: h.axis.delta_time.map(u64::from),
        anchor_height: h.axis.anchor_height.map(vbits),
        anchor_time: h.axis.anchor_time.map(u64::from),
        horizon: h.horizon.map(|y| (u64::from(y), false)),
        successor: false,
        u_field: u_field(h.units),
        s_field: u64::from(h.slots - 1),
        preset: match h.table {
            SlotTable::Preset(id) => Some(u64::from(id)),
            SlotTable::Rows(_) => panic!("the M8 oracle maps preset tables only"),
        },
        rows: Bits::new(),
        own_wallet: h
            .own_wallet
            .as_ref()
            .map(|_| panic!("the M8 oracle maps no own-wallet field")),
        seat_map: match &h.seat_map {
            SeatMap::Identity => None,
            SeatMap::Written(l) => Some(l.iter().map(|&x| u64::from(x)).collect()),
        },
        bundle: h.bundle.as_ref().map(|es| {
            es.iter()
                .map(|e| match e {
                    BundleEntry::Card { set_id_prefix } => card_entry(*set_id_prefix),
                    BundleEntry::Md1 { policy_id_prefix } => md1_entry(*policy_id_prefix),
                    _ => panic!("the M8 oracle maps kind-0 and kind-1 entries only"),
                })
                .collect()
        }),
        convention: h.path_convention,
        rounds_flag: false,
        rounds: h.rounds.as_ref().map(|rs| {
            rs.iter()
                .map(|r| (u64::from(r.seat), vbits(r.round)))
                .collect()
        }),
        ..Raw::default()
    };
    raw.bits().0
}

/// The oracle's content of a card: its header bits and md-codec's P.
fn oracle_content(h: &Header, d: &Descriptor) -> Vec<u8> {
    o::content(&header_bits(h), &md_codec_p(d, h.path_convention))
}

/// Asserts a decoded card's ids equal M7's oracle over its content.
fn assert_ids_match_oracle(what: &str, c: &Card, content: &[u8]) {
    let total = c.payload.p.bit_len();
    let syms = o::bits_symbols(&o::bytes_bits(content));
    let or = m7_common::oracle(&syms, total);
    assert_eq!(
        m7_common::hex(c.digest().as_bytes()),
        m7_common::hex(&or.digest),
        "{what}: digest"
    );
    assert_eq!(
        m7_common::hex(c.set_id().as_bytes()),
        m7_common::hex(&or.set_id),
        "{what}: set id"
    );
}

/// `chunk` with its header fields rewritten by the oracle and its checksum
/// recomputed by the oracle (md-codec's `restamp_chunk_header`, built from
/// E25's text, not from `corpus_m8::restamp`).
fn restamp(chunk: &str, f: impl FnOnce(&mut o::Chunk)) -> String {
    let data = o::unwrap(chunk).expect("valid chunk");
    let mut c = o::parse(chunk).expect("a chunk");
    f(&mut c);
    let mut b = o::header_bits(c.version, c.flag, c.set_id, c.count, c.index);
    b.extend_from_slice(&o::symbols_bits(&data)[CHUNK_HEADER_BITS..]);
    o::wrap(&o::bits_symbols(&b))
}

/// `s` with data symbol `pos` XORed with `mask` (no checksum change).
fn substitute(s: &str, pos: usize, mask: u8) -> String {
    let mut c: Vec<u8> = s.bytes().collect();
    let i = 3 + pos;
    let v = o::ALPHABET
        .iter()
        .position(|&a| a == c[i].to_ascii_lowercase())
        .unwrap() as u8;
    let n = o::ALPHABET[usize::from((v ^ mask) & 31)];
    c[i] = if c[i].is_ascii_uppercase() {
        n.to_ascii_uppercase()
    } else {
        n
    };
    String::from_utf8(c).unwrap()
}

// ---- the chunk header ------------------------------------------------------

#[test]
fn m8_chunk_oracle_self_check() {
    // The oracle's checksum is the spec's: its pinned vectors (§3).
    assert_eq!(
        o::wrap(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth"
    );
    assert_eq!(
        o::unwrap("mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth"),
        Some(vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    );
    assert!(o::unwrap("mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth").is_none());
    assert!(o::unwrap("mr1pqqqqqqqqqqqqqqqkgy93kk4mxq7f").is_none());
    // The residue is the spec's formula's (SHA-256 of the domain string).
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(b"shibbolethnumsrefugium");
    let top = u128::from_be_bytes(d[..16].try_into().unwrap()) >> (128 - 65);
    assert_eq!(top, o::MR_CONST);
}

#[test]
fn m8_chunk_header_layout() {
    // The version rule: 5-bit version, chunk flag, 20-bit set id, 6-bit count − 1,
    // 6-bit index: 38 bits, as md1's and mk1's.
    assert_eq!(CHUNK_HEADER_BITS, 38);
    // RB (`e69c7f1`, the owner's Q11 ruling, build items (1), (4)): the
    // chunk layout is ruled and no chunk constant is
    // provisional any more.
    assert!(
        layout::PROVISIONAL
            .iter()
            .all(|p| p.question != Question::Q11 && !p.name.contains("CHUNK")),
        "{:?}",
        layout::PROVISIONAL
    );
    // A hand-written header: version 1, flag 1, id 0xABCDE, count 3, index 1.
    let mut w = md_codec::bitstream::BitWriter::new();
    ChunkHeader {
        version: 1,
        set_id: 0xABCDE,
        count: 3,
        index: 1,
    }
    .write(&mut w)
    .unwrap();
    assert_eq!(w.bit_len(), 38);
    let run = BitRun::new(&w.into_bytes(), 38).unwrap();
    assert_eq!(
        run.to_bit_string(),
        "00001".to_owned() + "1" + "10101011110011011110" + "000010" + "000001"
    );
    // The writer's bits are the oracle's for a sweep of fields.
    for (id, count, index) in [(0u32, 2u8, 0u8), (0xFFFFF, 64, 63), (0x12345, 7, 6)] {
        let mut w = md_codec::bitstream::BitWriter::new();
        ChunkHeader {
            version: 1,
            set_id: id,
            count,
            index,
        }
        .write(&mut w)
        .unwrap();
        let b = BitRun::new(&w.into_bytes(), 38).unwrap().to_bits();
        assert_eq!(b, o::header_bits(1, true, id, count, index));
    }
    // A count outside 2 … 64 is refused by the writer with its own error
    // (M8 review n3).
    for count in [0u8, 1, 65, 255] {
        let mut w = md_codec::bitstream::BitWriter::new();
        let e = ChunkHeader {
            version: 1,
            set_id: 1,
            count,
            index: 0,
        }
        .write(&mut w)
        .unwrap_err();
        assert_eq!(e, Error::ChunkCountRange(count));
        assert_eq!(
            e.to_string(),
            format!("a chunk header's count must be 2 to 64, not {count}")
        );
    }
    // mr reads the oracle's chunks field for field.
    let content: Vec<u8> = (0..130u8).collect();
    let strings = o::frame(&content, 3);
    for (i, s) in strings.iter().enumerate() {
        let c = read_chunk(s).unwrap();
        let oc = o::parse(s).unwrap();
        assert_eq!(c.header.version, 1);
        assert!(s.starts_with("mr1p"), "{s}");
        assert_eq!(c.header.set_id, oc.set_id);
        assert_eq!(c.header.set_id, o::set_id(&content));
        assert_eq!(c.header.count, 3);
        assert_eq!(usize::from(c.header.index), i);
        assert_eq!(c.bytes, oc.bytes);
        assert!(oc.tail.len() < 5 && oc.tail.iter().all(|&b| !b));
    }
    // A 45-byte slice is exactly 80 data symbols; a chunk string never
    // carries more.
    let full = o::frame(&[7u8; 90], 2);
    for s in &full {
        assert_eq!(o::unwrap(s).unwrap().len(), 80);
    }
    assert_eq!(frame(&[7u8; 90], Some(2)).unwrap(), full);
    // Each field's refusal, on chunks the oracle builds.
    let base = &strings[1];
    let refused = |s: String| in_string(check_set(&[strings[0].clone(), s]).unwrap_err());
    // Any version but 1 is refused, 0
    // included; a count of 1 and an index not below the count are set rules
    // now (§3 *Chunked form*; build item (6)).
    for v in [0u8, 2, 7, 15] {
        assert_eq!(
            refused(restamp(base, |c| c.version = v)),
            (1, Error::UnknownVersion(u64::from(v)))
        );
    }
    assert_eq!(
        refused(restamp(base, |c| c.flag = false)),
        (1, Error::ChunkFlagClear)
    );
    assert_eq!(
        check_set(&[strings[0].clone(), restamp(base, |c| c.count = 1)])
            .unwrap_err()
            .to_string(),
        "string 1 (strings count from 0, as in `mr repair`) says the card has 1 chunks, but string 0 says 3"
    );
    assert_eq!(
        refused(restamp(base, |c| c.index = 3)),
        (1, Error::ChunkIndexOutOfRange { index: 3, count: 3 })
    );
    assert_eq!(
        refused(o::wrap(&[1u8, 0, 0, 0, 0, 0, 0])),
        (1, Error::ChunkTooShort(7))
    );
    // 38 bits need 8 symbols: 7 is short, 8 passes the length check (and
    // this one is refused for its version 0).
    assert_eq!(
        read_chunk(&o::wrap(&[0u8; 8])).unwrap_err(),
        Error::UnknownVersion(0)
    );
    // One extra zero symbol after the chunk's bytes: 5 or more tail bits.
    let data = o::unwrap(base).unwrap();
    let mut longer = data.clone();
    longer.push(0);
    let tail = (longer.len() * 5 - 38) % 8;
    assert!(tail >= 5);
    assert_eq!(refused(o::wrap(&longer)), (1, Error::ChunkPadding(tail)));
    // A one bit in the 0-4-bit tail.
    let bits = o::symbols_bits(&data);
    let tail = (bits.len() - 38) % 8;
    if tail > 0 {
        let mut b = bits.clone();
        let last = b.len() - 1;
        b[last] = true;
        assert_eq!(
            refused(o::wrap(&o::bits_symbols(&b))),
            (1, Error::ChunkPadding(tail))
        );
    }
    // The committed per-chunk refusal vectors.
    for (name, e) in [
        ("m8_chunk_vec_too_short_refused", Error::ChunkTooShort(7)),
        ("m8_chunk_vec_version_refused", Error::UnknownVersion(2)),
        ("m8_chunk_vec_flag_clear_refused", Error::ChunkFlagClear),
    ] {
        let (_, j) = vector(name, "m8_chunk_header_layout");
        let want = Error::InString {
            index: 1,
            error: Box::new(e),
        }
        .to_string();
        assert_eq!(decode_refusal(&j), want, "{name}");
        assert_eq!(repair_refusal(&j), want, "{name}");
    }
    // RB (R0 r1 I-1): chunk 0 saying 1 chunk is a count mismatch at string
    // 1; an index at or above the count is the set's index rule, naming its
    // string.
    let (_, j) = vector("m8_chunk_vec_count_one_refused", "m8_chunk_header_layout");
    assert_eq!(
        decode_refusal(&j),
        "string 1 (strings count from 0, as in `mr repair`) says the card has 4 chunks, but string 0 says 1"
    );
    let (_, j) = vector(
        "m8_chunk_vec_index_out_of_range_refused",
        "m8_chunk_header_layout",
    );
    assert_eq!(
        decode_refusal(&j),
        "string 2: the chunk header gives index 6 in a set of 4 chunks (indexes 0 to 3)"
    );
    let (_, j) = vector(
        "m8_chunk_vec_chunk_padding_refused",
        "m8_chunk_header_layout",
    );
    assert!(decode_refusal(&j).starts_with("string 1: the chunk ends in"));
    // The committed chunk set's headers are the oracle's reading.
    let (_, j) = vector("m8_chunk_vec_chunked_card", "m8_chunk_header_layout");
    for (s, h) in vec_chunks("m8_chunk_vec_chunked_card")
        .iter()
        .zip(j["chunk_headers"].as_array().unwrap())
    {
        let oc = o::parse(s).unwrap();
        assert_eq!(h["chunk_set_id"], format!("{:05x}", oc.set_id));
        assert_eq!(h["count"], oc.count);
        assert_eq!(h["index"], oc.index);
        assert_eq!(h["content_bytes"], oc.bytes.len());
    }
}

// ---- split and reassemble ----------------------------------------------------

/// The chunked cards the split tests use: (what, header, payload).
fn big_cards() -> Vec<(&'static str, Header, Descriptor)> {
    let (hk, dk) = c8::keyed_owner_heir();
    let (hs, ds) = c8::keyed_sorted3();
    let f = c6::f217();
    let hf = c6::header(&f, c6::NO_AXIS, c6::none().0, 1, false);
    vec![
        ("keyed owner-heir", hk, dk),
        ("keyed 2-of-3", hs, ds),
        ("F-217", hf, f),
    ]
}

/// Every order of `v` for up to 4 items; rotations and the reverse beyond.
fn orders(n: usize) -> Vec<Vec<usize>> {
    fn perms(v: Vec<usize>) -> Vec<Vec<usize>> {
        if v.len() <= 1 {
            return vec![v];
        }
        let mut out = Vec::new();
        for i in 0..v.len() {
            let mut rest = v.clone();
            let x = rest.remove(i);
            for mut p in perms(rest) {
                p.insert(0, x);
                out.push(p);
            }
        }
        out
    }
    let idx: Vec<usize> = (0..n).collect();
    if n <= 4 {
        return perms(idx);
    }
    let mut out: Vec<Vec<usize>> = (0..n)
        .map(|r| idx.iter().map(|i| (i + r) % n).collect())
        .collect();
    out.push(idx.iter().rev().copied().collect());
    out
}

#[test]
fn m8_chunk_split_reassemble() {
    for (what, h, d) in big_cards() {
        let content = oracle_content(&h, &d);
        let min = o::min_count(content.len());
        for count in min..=min + 2 {
            // RA (spec 5a12acd, §9 Q11): only max(2, ⌈len / 45⌉) decodes; the
            // writer refuses any other count, and decode refuses the oracle's
            // framing at it (`m8_chunk_count_canonical_refused`).
            if count != min {
                assert!(
                    matches!(
                        encode_card_chunked(&h, &d, T, Some(count)),
                        Err(Error::ChunkSizes { .. })
                    ),
                    "{what} in {count}"
                );
                assert!(matches!(
                    decode_chunks(&o::frame(&content, count), T),
                    Err(Error::ChunkSizes { .. })
                ));
                continue;
            }
            // The writer's chunks are the oracle's, byte for byte.
            let mine = encode_card_chunked(&h, &d, T, Some(count)).unwrap();
            assert_eq!(mine, o::frame(&content, count), "{what} in {count}");
            assert_eq!(o::reassemble(&mine).unwrap(), content, "{what}");
            // Any order reassembles to the same card.
            let first = decode_chunks(&mine, T).unwrap();
            assert_eq!(*first.descriptor(), d, "{what}");
            assert_eq!(first.header, h.canonical(), "{what}");
            assert_ids_match_oracle(what, &first, &content);
            for ord in orders(count) {
                let shuffled: Vec<String> = ord.iter().map(|&i| mine[i].clone()).collect();
                let c = decode_chunks(&shuffled, T).unwrap();
                assert_eq!(c.digest(), first.digest(), "{what} {ord:?}");
                assert_eq!(c.set_id(), first.set_id(), "{what} {ord:?}");
            }
            // Display forms: upper case (per string) and separators.
            let mut shown = mine.clone();
            shown[0] = shown[0].to_ascii_uppercase();
            shown[1] = shown[1]
                .chars()
                .enumerate()
                .flat_map(|(i, c)| (i % 4 == 3).then_some('-').into_iter().chain([c]))
                .collect();
            assert_eq!(decode_chunks(&shown, T).unwrap().digest(), first.digest());
            // decode_strings reads two or more strings as a chunked card.
            assert_eq!(decode_strings(&mine, T).unwrap().digest(), first.digest());
        }
        // The fewest is the writer's default.
        assert_eq!(
            encode_card_chunked(&h, &d, T, None).unwrap(),
            o::frame(&content, min)
        );
    }
    // A small card chunks too when asked, and its single string reads alone.
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    let s = decode_string(&single, T).unwrap();
    let (hbits, pbits) = oracle_parts_of_single(&single, s.payload.p.bit_len());
    let content = o::content(&hbits, &pbits);
    for count in 2..=o::min_count(content.len()) + 3 {
        let chunks = frame(
            &mr_codec::chunked::content(&h0.encode(&CardRows).unwrap(), &p0),
            Some(count),
        );
        match o::sizes(content.len(), count) {
            Some(_) => assert_eq!(chunks.unwrap(), o::frame(&content, count)),
            None => assert!(matches!(chunks, Err(Error::ChunkCountUnusable { .. }))),
        }
    }
    assert_eq!(
        decode_strings(&[single.clone()], T).unwrap().digest(),
        s.digest()
    );

    // Set-level refusals the other rows do not own.
    let (hk, dk) = c8::keyed_owner_heir();
    let big = encode_card_chunked(&hk, &dk, T, None).unwrap();
    assert_eq!(decode_chunks::<&str>(&[], T).unwrap_err(), Error::NoStrings);
    assert_eq!(
        decode_chunks(&big[..1], T).unwrap_err(),
        Error::ChunkSetTooSmall
    );
    // RB (R0 r1 I-1, §3 *Chunked form*): a surplus string always repeats
    // an index, so the index rules refuse it first.
    let mut too_many = big.clone();
    too_many.push(big[1].clone());
    assert_eq!(
        decode_chunks(&too_many, T).unwrap_err(),
        Error::ChunkDuplicate(1)
    );
    // Case is M2's rule, per string (E25; M8 review m4). One upper-case
    // letter inside chunk 1: that string mixes case, so decode and repair
    // refuse the whole set, naming string 1.
    let (_, j) = vector(
        "m8_chunk_vec_mixed_case_refused",
        "m8_chunk_split_reassemble",
    );
    let mixed = vec_chunks("m8_chunk_vec_mixed_case_refused");
    assert_eq!(mixed.len(), big.len());
    let differs: Vec<usize> = (0..big.len()).filter(|&i| mixed[i] != big[i]).collect();
    assert_eq!(differs, vec![1]);
    assert_eq!(mixed[1].to_ascii_lowercase(), big[1]);
    assert!(mixed[1].bytes().any(|c| c.is_ascii_uppercase()));
    assert!(mixed[1].bytes().any(|c| c.is_ascii_lowercase()));
    let want = Error::InString {
        index: 1,
        error: Box::new(Error::MixedCase),
    };
    assert_eq!(decode_chunks(&mixed, T).unwrap_err(), want);
    assert_eq!(repair::repair_card(&mixed).unwrap_err(), want);
    assert_eq!(decode_refusal(&j), want.to_string());
    assert_eq!(repair_refusal(&j), want.to_string());
    // The oracle agrees: a mixed-case string is no codex32 string.
    assert!(o::unwrap(&mixed[1]).is_none());
    // Chunk 2 wholly upper case among lower-case chunks: accepted, the same
    // card as the lower-case set; repair corrects nothing and keeps the case.
    let (_, j) = vector(
        "m8_chunk_vec_upper_chunk_accepted",
        "m8_chunk_split_reassemble",
    );
    let upper = vec_chunks("m8_chunk_vec_upper_chunk_accepted");
    assert_eq!(upper[2], big[2].to_ascii_uppercase());
    assert_eq!(
        upper
            .iter()
            .map(|c| c.to_ascii_lowercase())
            .collect::<Vec<_>>(),
        big
    );
    assert!(o::unwrap(&upper[2]).is_some());
    let a = decode_chunks(&upper, T).unwrap();
    let b = decode_chunks(&big, T).unwrap();
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.set_id(), b.set_id());
    let r = repair::repair_card(&upper).unwrap();
    assert_eq!(r.exit_code(T), 0);
    assert_eq!(r.strings, upper);
    assert_eq!(j["decode"]["testnet"]["ok"], true, "{j}");
    assert_eq!(j["repair"]["exit"], 0u64);
    // A chunk re-wrapped with md1's prefix and residue: the string layer.
    let (_, j) = vector("m8_chunk_vec_md_hrp_refused", "m8_chunk_split_reassemble");
    assert_eq!(
        decode_refusal(&j),
        Error::InString {
            index: 1,
            error: Box::new(Error::WrongPrefix)
        }
        .to_string()
    );
    // The same content sliced as no writer slices it: one byte moved from
    // the last chunk to the first, framed by the oracle.
    let content = oracle_content(&hk, &dk);
    let n = big.len();
    let sz = o::sizes(content.len(), n).unwrap();
    let mut moved = sz.clone();
    moved[0] += 1;
    moved[n - 1] -= 1;
    let id = o::set_id(&content);
    let mut at = 0;
    let odd: Vec<String> = moved
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            let mut b = o::header_bits(o::VERSION, true, id, n as u8, i as u8);
            b.extend(o::bytes_bits(&content[at..at + k]));
            at += k;
            o::wrap(&o::bits_symbols(&b))
        })
        .collect();
    assert_eq!(
        decode_chunks(&odd, T).unwrap_err(),
        Error::ChunkSizes {
            got: moved.clone(),
            want: sz,
            total: content.len(),
            count: n as u8
        }
    );
    let (_, j) = vector("m8_chunk_vec_sizes_refused", "m8_chunk_split_reassemble");
    assert!(decode_refusal(&j).starts_with("the chunks carry ["));
    let (_, j) = vector("m8_chunk_vec_too_many_refused", "m8_chunk_split_reassemble");
    assert_eq!(decode_refusal(&j), Error::ChunkDuplicate(1).to_string());
    assert_eq!(vec_chunks("m8_chunk_vec_too_many_refused").len(), n + 1);
    let (_, j) = vector(
        "m8_chunk_vec_one_string_refused",
        "m8_chunk_split_reassemble",
    );
    assert_eq!(decode_refusal(&j), Error::ChunkSetTooSmall.to_string());
    // The writer's own refusals.
    let over = frame(&vec![0u8; 64 * 45 + 1], None).unwrap_err();
    assert_eq!(
        over,
        Error::ChunkCountOverMax {
            bytes: 2881,
            needed: 65
        }
    );
    assert_eq!(frame(&vec![0u8; 64 * 45], None).unwrap().len(), 64);
    for (bytes, count) in [(100, 1), (100, 65), (100, 2), (2, 3), (0, 2)] {
        let r = frame(&vec![0u8; bytes], Some(count));
        assert_eq!(
            r.is_ok(),
            o::sizes(bytes, count).is_some(),
            "{bytes} in {count}"
        );
    }
    let (_, j) = vector(
        "m8_chunk_vec_frame_over_64_refused",
        "m8_chunk_split_reassemble",
    );
    assert_eq!(j["frame"]["refusal"], over.to_string());
    let (_, j) = vector(
        "m8_chunk_vec_frame_count_unusable_refused",
        "m8_chunk_split_reassemble",
    );
    assert_eq!(
        j["frame"]["refusal"],
        Error::ChunkCountUnusable {
            bytes: 100,
            count: 1
        }
        .to_string()
    );
}

// ---- padding -------------------------------------------------------------------

#[test]
fn m8_chunk_pad_le7() {
    // Spec §3: "for a chunked card, exactly the padding Q11's layout writes,
    // which must be at most 7 bits". E25: the zero bits to the next byte.
    for pad in 0..=7 {
        let (h, d) = c8::card_with_pad(pad);
        let chunks = encode_card_chunked(&h, &d, T, None).unwrap();
        let c = decode_chunks(&chunks, T).unwrap();
        let lh = c.header_bit_len;
        let total = c.payload.p.bit_len();
        assert_eq!(o::pad_after_p(lh, total), pad, "the oracle's pad");
        assert_eq!(c.payload.pad_bits, pad);
        let content = o::reassemble(&chunks).unwrap();
        assert_eq!(content.len() * 8, lh.div_ceil(5) * 5 + total + pad);
        assert_eq!(content, oracle_content(&h, &d));
        // The same content read as bits, with any other padding: refused.
        let bits = o::bytes_bits(&content);
        for extra in 1..=7usize {
            let mut b = bits.clone();
            b.extend(std::iter::repeat_n(false, extra));
            let e = decode_card_bits(&BitRun::from_bits(&b), PayloadForm::Chunked, T).unwrap_err();
            if pad + extra <= 7 {
                assert_eq!(
                    e,
                    Error::ChunkedPadding {
                        bits: pad + extra,
                        want: pad
                    }
                );
            } else {
                // 8 or more bits: md-codec's TLV reader reads an entry and
                // refuses it before mr's rule (E25).
                assert!(matches!(e, Error::PayloadDecode(_)), "{e}");
            }
        }
        if pad > 0 {
            // One bit short of the byte: refused too.
            let run = BitRun::from_bits(&bits[..bits.len() - 1]);
            assert_eq!(
                decode_card_bits(&run, PayloadForm::Chunked, T).unwrap_err(),
                Error::ChunkedPadding {
                    bits: pad - 1,
                    want: pad
                }
            );
        }
    }
    // More than 7: a whole extra zero byte, which md-codec's TLV reader reads
    // as an entry and refuses before mr's padding rule (E25).
    let (_, j) = vector("m8_chunk_vec_pad_extra_byte_refused", "m8_chunk_pad_le7");
    let r = decode_refusal(&j);
    assert!(
        r.starts_with("the embedded md1 payload does not decode"),
        "{r}"
    );
    let (_, j) = vector("m8_chunk_vec_pad7", "m8_chunk_pad_le7");
    assert_eq!(j["decode"]["testnet"]["pad_bits"], 7);
    // A single string still pads 0 to 4 only (M6), whatever its chunked pad.
    let (h, d) = c8::card_with_pad(7);
    if let Ok(s) = card::encode_card(&h, &d, T) {
        assert!(decode_string(&s, T).unwrap().payload.pad_bits <= 4);
    }
}

// ---- over 80 symbols ---------------------------------------------------------------

#[test]
fn m8_chunk_over_80_symbols() {
    // Spec §3: "a single codex32 string carries at most 80 data symbols, so
    // an md1 card near that limit becomes a chunked `mr1`".
    let mut singles = 0;
    let mut chunked_cards = 0;
    let mut pool: Vec<(Header, Descriptor)> =
        big_cards().into_iter().map(|(_, h, d)| (h, d)).collect();
    for pad in 0..=7 {
        pool.push(c8::card_with_pad(pad));
    }
    for (h, d) in pool {
        let hb = h.encode(&CardRows).unwrap();
        let data_symbols =
            (hb.bit_len().div_ceil(5) * 5 + md_codec_p(&d, h.path_convention).len()).div_ceil(5);
        let strings = encode_card_strings(&h, &d, T).unwrap();
        if data_symbols <= 80 {
            singles += 1;
            assert_eq!(strings, vec![card::encode_card(&h, &d, T).unwrap()]);
        } else {
            chunked_cards += 1;
            assert_eq!(
                card::encode_card(&h, &d, T).unwrap_err(),
                Error::TooManyDataSymbols(data_symbols)
            );
            let content = oracle_content(&h, &d);
            assert_eq!(strings.len(), o::min_count(content.len()));
            assert_eq!(strings, o::frame(&content, strings.len()));
            for s in &strings {
                assert!(o::unwrap(s).unwrap().len() <= 80);
            }
            let c = decode_strings(&strings, T).unwrap();
            assert_eq!(*c.descriptor(), d);
        }
    }
    assert!(
        singles >= 3 && chunked_cards >= 3,
        "{singles} {chunked_cards}"
    );
}

// ---- vectors ---------------------------------------------------------------------

#[test]
fn m8_chunk_vec_chunked_card() {
    let (tags, j) = vector("m8_chunk_vec_chunked_card", "m8_chunk_vec_chunked_card");
    // RB (`e69c7f1`): the chunk layout is ruled, so no Q11 tag; spec PR 28
    // closed Q1 (the header), so `Pr` (Q35) alone stays.
    assert!(tags.is_empty(), "{tags:?}");
    let chunks = vec_chunks("m8_chunk_vec_chunked_card");
    assert!(chunks.len() >= 3);
    for c in &chunks {
        assert!(c.starts_with("mr1p"), "{c}");
        assert_eq!(o::parse(c).unwrap().version, 1);
    }
    // The chunks are the oracle's framing of the card's content.
    let (hk0, dk0) = c8::keyed_owner_heir();
    assert_eq!(chunks, o::frame(&oracle_content(&hk0, &dk0), chunks.len()));
    assert_eq!(j["chunks"], serde_json::json!(chunks));
    let d = &j["decode"]["testnet"];
    assert_eq!(d["ok"], true);
    let c = decode_chunks(&chunks, T).unwrap();
    let (hk, dk) = c8::keyed_owner_heir();
    assert_eq!(*c.descriptor(), dk);
    let content = oracle_content(&hk, &dk);
    assert_eq!(o::reassemble(&chunks).unwrap(), content);
    assert_eq!(d["content"], m7_common::hex(&content));
    assert_eq!(d["chunk_set_id"], format!("{:05x}", o::set_id(&content)));
    assert_ids_match_oracle("chunked card", &c, &content);
    assert_eq!(d["identity"]["digest"], c.digest().to_hex());
    assert_eq!(d["identity"]["set_id"], c.set_id().to_hex());
    // Its (0, 0) md1 is printed through md-codec's split_unadmitted, which
    // stock md-codec reassembles to the card's payload.
    let md1 = c.md1_00().unwrap();
    assert!(md1.strings.len() >= 2, "a chunked md1");
    assert_eq!(
        md1.strings,
        md_codec::chunk::split_unadmitted(c.descriptor()).unwrap()
    );
    assert_eq!(serde_json::json!(md1.strings), d["md1_00"]["strings"]);
    let refs: Vec<&str> = md1.strings.iter().map(String::as_str).collect();
    assert_eq!(md_codec::chunk::reassemble(&refs).unwrap(), *c.descriptor());
    // repair leaves a clean set as it is.
    assert_eq!(j["repair"]["exit"], 0u64);
    assert_eq!(j["repair"]["strings"], serde_json::json!(chunks));
}

#[test]
fn m8_chunk_vec_digest_single_eq_chunked() {
    // Spec §3: "the same content as a single string and as a chunked card,
    // with one digest". Re-asserts M7's equality over framed chunks
    // (FOLLOWUPS `mr-m8-identity-framed-chunks`).
    let (tags, j) = vector(
        "m8_chunk_vec_digest_single_eq_chunked",
        "m8_chunk_vec_digest_single_eq_chunked",
    );
    // RB (`e69c7f1`): no Q11 tag (the chunk layout is ruled); no Q1 tag
    // (closed, spec PR 28).
    assert!(tags.is_empty(), "{tags:?}");
    let (single, chunks) = match m8_vec("m8_chunk_vec_digest_single_eq_chunked").input {
        ChunkInput::Pair { single, chunks } => (single, chunks),
        _ => panic!("a pair"),
    };
    let s = decode_string(&single, T).unwrap();
    let c = decode_chunks(&chunks, T).unwrap();
    assert_eq!(chunks.len(), 2);
    assert_eq!(s.digest(), c.digest());
    assert_eq!(s.set_id(), c.set_id());
    // Both equal M7's oracle over the single string's own bits, and the
    // chunks carry exactly that content.
    let (hbits, pbits) = oracle_parts_of_single(&single, s.payload.p.bit_len());
    let content = o::content(&hbits, &pbits);
    assert_eq!(o::reassemble(&chunks).unwrap(), content);
    assert_eq!(chunks, o::frame(&content, 2));
    assert_ids_match_oracle("pair", &c, &content);
    let sj = &j["single_decode"]["testnet"]["identity"];
    let cj = &j["decode"]["testnet"]["identity"];
    assert_eq!(sj["digest"], cj["digest"]);
    assert_eq!(sj["set_id"], cj["set_id"]);
    // Its one chunking (RA, spec 5a12acd §9 Q11: count = max(2, ⌈len / 45⌉),
    // any other count refused) has the single string's digest; M7's
    // three-seat card and the chunked cards (whose single form does not
    // exist) likewise.
    for count in 2..=5 {
        let cs = o::frame(&content, count);
        if count == o::min_count(content.len()) {
            assert_eq!(
                decode_chunks(&cs, T).unwrap().digest(),
                s.digest(),
                "{count}"
            );
        } else {
            assert!(
                matches!(decode_chunks(&cs, T), Err(Error::ChunkSizes { .. })),
                "{count}"
            );
        }
    }
    let m7 = |name: &str| {
        let v = c7::vectors().into_iter().find(|v| v.name == name).unwrap();
        c6::decode_input(&v.input, T).unwrap()
    };
    let three = m7("m7_id_vec_three_seat_round0");
    let framed = m7("m7_id_vec_chunked_form");
    assert!(matches!(
        c7::vectors()
            .into_iter()
            .find(|v| v.name == "m7_id_vec_chunked_form")
            .unwrap()
            .input,
        CardInput::Chunks(ref v) if v.len() == 2
    ));
    assert_eq!(three.digest(), framed.digest());
    assert_eq!(three.set_id(), framed.set_id());
    for (what, h, d) in big_cards() {
        let min = o::min_count(oracle_content(&h, &d).len());
        let a = decode_chunks(&encode_card_chunked(&h, &d, T, Some(min)).unwrap(), T).unwrap();
        let single_form = mr_codec::card::encode_card(&h, &d, T);
        if let Ok(s1) = single_form {
            assert_eq!(
                decode_string(&s1, T).unwrap().digest(),
                a.digest(),
                "{what}"
            );
        }
        // RA (spec 5a12acd §9 Q11): one more chunk is not another form of
        // the card; it is refused.
        assert!(
            matches!(
                decode_chunks(&o::frame(&oracle_content(&h, &d), min + 1), T),
                Err(Error::ChunkSizes { .. })
            ),
            "{what}"
        );
    }
}

// ---- repair ------------------------------------------------------------------------

#[test]
fn m8_chunk_repair_atomic() {
    // Spec §3: `mr repair` "is atomic over a chunked set (one uncorrectable
    // string fails the whole call, with no partial output), and exits 0 when
    // nothing was corrected, 5 when something was and 2 when it fails"
    // (E105: a corrected chunked card exits 16).
    let (hk, dk) = c8::keyed_owner_heir();
    let big = o::frame(&oracle_content(&hk, &dk), 4);
    assert_eq!(big, encode_card_chunked(&hk, &dk, T, Some(4)).unwrap());
    let clean = repair::repair_card(&big).unwrap();
    assert_eq!(clean.exit_code(T), 0);
    assert!(!clean.incomplete() && clean.prints(clean.decodes(T)));
    let partial = repair::repair_card(&big[..1]).unwrap();
    assert!(partial.incomplete() && partial.prints(partial.decodes(T)));
    assert_eq!(partial.exit_code(T), 0);
    assert_eq!(clean.strings, big);
    // Up to 4 substitutions in each of several chunks: all corrected.
    let mut bad = big.clone();
    bad[0] = substitute(&substitute(&bad[0], 3, 1), 40, 7);
    bad[2] = substitute(
        &substitute(&substitute(&substitute(&bad[2], 0, 3), 20, 9), 50, 30),
        70,
        1,
    );
    // Every other verb refuses the set (verify only).
    assert_eq!(
        in_string(decode_chunks(&bad, T).unwrap_err()),
        (0, Error::ChecksumInvalid)
    );
    let r = repair::repair_card(&bad).unwrap();
    assert_eq!(r.exit_code(T), 16);
    assert_eq!(r.strings, big);
    let at: Vec<(usize, usize)> = r
        .corrections
        .iter()
        .map(|c| (c.string_index, c.position))
        .collect();
    assert_eq!(at, vec![(0, 3), (0, 40), (2, 0), (2, 20), (2, 50), (2, 70)]);
    assert_eq!(decode_chunks(&r.strings, T).unwrap().descriptor(), &dk);
    // The same set with one chunk past t = 4: the whole call fails, and no
    // corrected string comes back (the Result carries none).
    let mut worse = bad.clone();
    for (k, pos) in [2usize, 9, 17, 25, 33].into_iter().enumerate() {
        worse[1] = substitute(&worse[1], pos, 1 + k as u8);
    }
    let e = repair::repair_card(&worse).unwrap_err();
    // The refusal is chunk 1's own; a set-level one (unwrapped) would fail
    // `in_string`.
    assert_eq!(in_string(e), (1, Error::Uncorrectable));
    // Upper case survives repair, per string.
    let mut up = bad.clone();
    up[0] = up[0].to_ascii_uppercase();
    let r = repair::repair_card(&up).unwrap();
    assert_eq!(r.strings[0], big[0].to_ascii_uppercase());
    // One string is repaired as a single-string card (M2 unchanged).
    assert_eq!(
        repair::repair_card(&[bad[0].clone()]).unwrap(),
        repair::repair(&[bad[0].clone()]).unwrap()
    );
    assert_eq!(
        repair::repair_chunks(&[bad[0].clone()]).unwrap_err(),
        Error::ChunkSetTooSmall
    );
    // The committed vectors.
    let (_, j) = vector("m8_chunk_vec_repair_corrected", "m8_chunk_repair_atomic");
    assert_eq!(j["repair"]["exit"], 16u64);
    assert_eq!(
        j["repair"]["strings"],
        serde_json::json!(vec_chunks("m8_chunk_vec_chunked_card"))
    );
    assert!(decode_refusal(&j).contains("checksum does not verify"));
    let (_, j) = vector(
        "m8_chunk_vec_repair_uncorrectable_refused",
        "m8_chunk_repair_atomic",
    );
    assert!(repair_refusal(&j).starts_with("string 1: "));
    assert!(j["repair"].get("strings").is_none());
}

/// A set's decode and repair both refuse with `want` (the set as given, and
/// with a correctable substitution in chunk 0 that repair would otherwise
/// fix), and the whole call returns nothing.
fn refuse_whole_set(set: &[String], want: &Error) {
    assert_eq!(&decode_chunks(set, T).unwrap_err(), want);
    assert_eq!(&repair::repair_card(set).unwrap_err(), want);
    let mut sub = set.to_vec();
    sub[0] = substitute(&sub[0], 12, 5);
    assert!(
        repair::repair(&sub).unwrap().corrected(),
        "correctable alone"
    );
    assert_eq!(&repair::repair_card(&sub).unwrap_err(), want);
    assert_eq!(&repair::repair_chunks(&sub).unwrap_err(), want);
}

/// An incomplete set (errata E105): decode refuses with `want`, and repair
/// returns the chunks as given (exit 0) or, with a correctable substitution
/// in chunk 0, corrected chunk by chunk (exit 16); neither reads the card.
fn incomplete_set(set: &[String], want: &Error, missing: &[u8]) {
    assert_eq!(&decode_chunks(set, T).unwrap_err(), want);
    let r = repair::repair_card(set).unwrap();
    assert_eq!(r.strings, set);
    assert!(r.incomplete());
    assert_eq!(
        r.form,
        repair::Form::Chunks {
            count: 4,
            missing: missing.to_vec()
        }
    );
    assert_eq!(r.exit_code(T), 0);
    let mut sub = set.to_vec();
    sub[0] = substitute(&sub[0], 12, 5);
    let r = repair::repair_card(&sub).unwrap();
    assert_eq!(r.strings, set);
    assert_eq!(r.exit_code(T), 16);
    assert_eq!(repair::repair_chunks(&sub).unwrap().strings, set);
}

fn big_set() -> (Vec<String>, Vec<u8>) {
    let (hk, dk) = c8::keyed_owner_heir();
    let content = oracle_content(&hk, &dk);
    (o::frame(&content, 4), content)
}

#[test]
fn m8_chunk_repair_count_mismatch() {
    // md-codec's T2e: chunk 0's count one more than the others'.
    let (big, _) = big_set();
    let mut cs = big.clone();
    cs[0] = restamp(&cs[0], |c| c.count += 1);
    refuse_whole_set(
        &cs,
        &Error::ChunkCountMismatch {
            first_index: 0,
            index: 1,
            expected: 5,
            got: 4,
        },
    );
    // Chunk 2's count lower (every index still in range).
    let mut cs = big.clone();
    cs[1] = restamp(&cs[1], |c| c.count = 3);
    refuse_whole_set(
        &cs,
        &Error::ChunkCountMismatch {
            first_index: 0,
            index: 1,
            expected: 4,
            got: 3,
        },
    );
    let (_, j) = vector(
        "m8_chunk_vec_count_mismatch_refused",
        "m8_chunk_repair_count_mismatch",
    );
    assert_eq!(decode_refusal(&j), repair_refusal(&j));
    assert!(
        decode_refusal(&j)
            .starts_with("string 1 (strings count from 0, as in `mr repair`) says the card has")
    );
    let (_, j) = vector(
        "m8_chunk_vec_repair_count_mismatch_refused",
        "m8_chunk_repair_count_mismatch",
    );
    assert!(repair_refusal(&j).starts_with(
        "string 1 (strings count from 0, as in `mr repair`) says the card has 5 chunks"
    ));
}

#[test]
fn m8_chunk_repair_index_gap() {
    // md-codec's T2f: chunk 1 restamped to index 0, a repeated index and so a
    // gap at 1; and plain gaps (a middle chunk, the last chunk missing).
    let (big, _) = big_set();
    let mut dup = big.clone();
    dup[1] = restamp(&dup[1], |c| c.index = 0);
    refuse_whole_set(
        &dup,
        &Error::ChunkDuplicateMissing {
            index: 0,
            missing: 1,
            count: 4,
        },
    );
    let mut gap = big.clone();
    gap.remove(1);
    incomplete_set(&gap, &Error::ChunkMissing { index: 1, count: 4 }, &[1]);
    // RB (R0 r1 I-1, r49 m4): a missing index is named by the lowest one.
    let mut gaps = big.clone();
    gaps.remove(2);
    gaps.remove(0);
    let e = decode_chunks(&gaps, T).unwrap_err();
    assert_eq!(
        e.to_string(),
        "the chunk set lacks chunk 0 of 4 (indexes from 0)"
    );
    assert!(repair::repair_card(&gaps).unwrap().incomplete());
    let mut last = big.clone();
    last.pop();
    incomplete_set(&last, &Error::ChunkMissing { index: 3, count: 4 }, &[3]);
    let mut two_last = big.clone();
    two_last.truncate(2);
    assert_eq!(
        decode_chunks(&two_last, T).unwrap_err().to_string(),
        "the chunk set lacks chunk 2 of 4 (indexes from 0)"
    );
    let (_, j) = vector(
        "m8_chunk_vec_duplicate_refused",
        "m8_chunk_repair_index_gap",
    );
    assert_eq!(decode_refusal(&j), repair_refusal(&j));
    // Errata E105: an incomplete set is repaired chunk by chunk.
    for name in [
        "m8_chunk_vec_index_gap_refused",
        "m8_chunk_vec_missing_last_refused",
    ] {
        let (_, j) = vector(name, "m8_chunk_repair_index_gap");
        decode_refusal(&j);
        assert_eq!(j["repair"]["exit"], 0, "{name}");
        assert_eq!(j["repair"]["strings"], j["chunks"], "{name}");
    }
    let (_, j) = vector(
        "m8_chunk_vec_index_gap_refused",
        "m8_chunk_repair_index_gap",
    );
    assert_eq!(
        decode_refusal(&j),
        Error::ChunkMissing { index: 1, count: 4 }.to_string()
    );
    let (_, j) = vector(
        "m8_chunk_vec_repair_index_gap_refused",
        "m8_chunk_repair_index_gap",
    );
    assert_eq!(j["repair"]["exit"], 16);
    assert_eq!(j["repair"]["corrections"].as_array().map(Vec::len), Some(1));
}

#[test]
fn m8_chunk_repair_set_id_mismatch() {
    // md-codec's T2g, both halves: a chunk whose id field disagrees with the
    // set's, and a set whose fields agree on an id the content does not have.
    let (big, content) = big_set();
    let id = o::set_id(&content);
    let mut one = big.clone();
    one[1] = restamp(&one[1], |c| c.set_id ^= 1);
    refuse_whole_set(
        &one,
        &Error::ChunkSetIdMismatch {
            first_index: 0,
            index: 1,
            expected: id,
            got: id ^ 1,
            expected_count: 4,
            got_count: 4,
        },
    );
    let foreign: Vec<String> = big
        .iter()
        .map(|c| restamp(c, |h| h.set_id = 0x0_aaaa))
        .collect();
    assert_ne!(id, 0xaaaa);
    refuse_whole_set(
        &foreign,
        &Error::ChunkSetIdContent {
            field: 0xaaaa,
            derived: id,
        },
    );
    // Chunks of two cards (mixed sets), with equal counts so only the ids
    // tell them apart.
    let (hs, ds) = c8::keyed_sorted3();
    let other_content = oracle_content(&hs, &ds);
    let n = o::min_count(content.len()).max(o::min_count(other_content.len()));
    let mine = o::frame(&content, n);
    let other = o::frame(&other_content, n);
    let mut mixed = mine.clone();
    mixed[2] = other[2].clone();
    refuse_whole_set(
        &mixed,
        &Error::ChunkSetIdMismatch {
            first_index: 0,
            index: 2,
            expected: id,
            got: o::parse(&other[2]).unwrap().set_id,
            expected_count: 6,
            got_count: 6,
        },
    );
    // The same card's content in 4 and 5 chunks, mixed: one id, other counts.
    let five = o::frame(&content, 5);
    let mut counts = big.clone();
    counts[3] = five[3].clone();
    assert!(matches!(
        decode_chunks(&counts, T).unwrap_err(),
        Error::ChunkCountMismatch { index: 3, .. }
    ));
    for name in [
        "m8_chunk_vec_set_id_mismatch_refused",
        "m8_chunk_vec_set_id_content_refused",
        "m8_chunk_vec_mixed_sets_refused",
    ] {
        let (_, j) = vector(name, "m8_chunk_repair_set_id_mismatch");
        assert_eq!(decode_refusal(&j), repair_refusal(&j), "{name}");
        // The content refusal still says chunks (the chunk set's id and the
        // card's own); the id mismatches name strings (errata E53 M-n).
        let t = decode_refusal(&j);
        assert!(
            t.contains("these strings are not one card")
                || (name.ends_with("content_refused")
                    && t.contains("these chunks are not one card")),
            "{name}: {t}"
        );
    }
    let (_, j) = vector(
        "m8_chunk_vec_repair_set_id_mismatch_refused",
        "m8_chunk_repair_set_id_mismatch",
    );
    assert!(repair_refusal(&j).starts_with(
        "string 1 (strings count from 0, as in `mr repair`) is of the chunk set that begins"
    ));
}

// ---- the corpus -------------------------------------------------------------------

#[test]
fn m8_chunk_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (manifest, files) = corpus_cached();
    let vs = c8::vectors();
    assert!(vs.len() >= 25, "{}", vs.len());
    for v in &vs {
        assert!(v.name.starts_with("m8_chunk_vec_"), "{}", v.name);
        let e = manifest.vectors.iter().find(|e| e.name == v.name).unwrap();
        assert!(
            e.trace_rows.iter().all(|r| r.starts_with("m8_")),
            "{}",
            v.name
        );
        // The chunk layout is ruled (Q11 closed, RB): no vector is Q11-tagged.
        assert!(!e.provisional.contains(&Question::Q11), "{}", v.name);
        // Spec PR 28 closed Q1, spec PR 35 Q35: no tag is left.
        assert!(e.provisional.is_empty(), "{}", v.name);
        let f = files
            .iter()
            .find(|f| f.name == format!("{}.json", v.name))
            .unwrap();
        let committed = std::fs::read_to_string(dir.join(&f.name))
            .unwrap_or_else(|e| panic!("{}: {e}; rerun `mr vectors --out`", f.name))
            .replace("\r\n", "\n");
        assert!(
            committed == f.contents,
            "{} drifted; rerun `mr vectors --out`",
            f.name
        );
        // A convention card is exactly one whose decoded header says so.
        if let ChunkInput::Chunks(c) | ChunkInput::Pair { chunks: c, .. } = &v.input {
            if let Ok(card) = decode_chunks(c, T) {
                assert_eq!(card.header.path_convention, v.convention, "{}", v.name);
            }
        }
    }
    // Every M8 TRACE row has a vector or a test by its exact name here.
    for row in [
        "m8_chunk_pad_le7",
        "m8_chunk_vec_chunked_card",
        "m8_chunk_repair_atomic",
        "m8_chunk_repair_count_mismatch",
        "m8_chunk_repair_index_gap",
        "m8_chunk_repair_set_id_mismatch",
        "m8_chunk_vec_digest_single_eq_chunked",
        "m8_chunk_split_reassemble",
        "m8_chunk_header_layout",
        "m8_chunk_over_80_symbols",
    ] {
        assert!(
            manifest
                .vectors
                .iter()
                .any(|v| v.trace_rows.iter().any(|r| r == row)),
            "no vector traces to {row}"
        );
    }
}

/// Every refusal a vector's input gets: decode, repair and the writer.
fn refusals_of(v: &c8::ChunkVector) -> Vec<Error> {
    let unwrap = |e: Error| match e {
        Error::InString { error, .. } => *error,
        e => e,
    };
    let mut out = Vec::new();
    match &v.input {
        ChunkInput::Chunks(c) | ChunkInput::Pair { chunks: c, .. } => {
            if let Err(e) = decode_chunks(c, T) {
                out.push(unwrap(e));
            }
            if let Err(e) = repair::repair_chunks(c) {
                out.push(unwrap(e));
            }
        }
        ChunkInput::Strings(c) => {
            if let Err(e) = decode_strings(c, T) {
                out.push(unwrap(e));
            }
        }
        ChunkInput::Frame { bytes, count } => {
            if let Err(e) = frame(&vec![0u8; *bytes], *count) {
                out.push(e);
            }
        }
    }
    out
}

#[test]
fn m8_chunk_corpus_refusal_kinds() {
    use std::mem::discriminant;
    let required = [
        Error::NoStrings,
        Error::ChunkSetTooSmall,
        Error::ChunkTooShort(0),
        Error::UnknownVersion(0),
        Error::ChunkFlagClear,
        Error::ChunkIndexOutOfRange { index: 0, count: 0 },
        Error::ChunkPadding(0),
        Error::ChunkSetIdMismatch {
            first_index: 0,
            index: 0,
            expected: 0,
            got: 0,
            expected_count: 4,
            got_count: 4,
        },
        Error::ChunkCountMismatch {
            first_index: 0,
            index: 0,
            expected: 0,
            got: 0,
        },
        Error::ChunkDuplicate(0),
        Error::ChunkMissing { index: 0, count: 0 },
        Error::ChunkSizes {
            got: vec![],
            want: vec![],
            total: 0,
            count: 0,
        },
        Error::ChunkSetIdContent {
            field: 0,
            derived: 0,
        },
        Error::ChunkCountOverMax {
            bytes: 0,
            needed: 0,
        },
        Error::ChunkCountUnusable { bytes: 0, count: 0 },
        Error::Uncorrectable,
        Error::WrongPrefix,
        Error::ChecksumInvalid,
        Error::MixedCase,
        Error::LoneChunk { index: 0, count: 0 },
        Error::SeparateCards(0),
    ];
    let covered: Vec<_> = c8::vectors()
        .iter()
        .flat_map(refusals_of)
        .map(|e| discriminant(&e))
        .collect();
    for e in &required {
        // NoStrings has no vector input (an empty list); pinned here.
        if matches!(e, Error::NoStrings) {
            assert_eq!(check_set::<&str>(&[]).unwrap_err(), Error::NoStrings);
            continue;
        }
        assert!(
            covered.contains(&discriminant(e)),
            "no M8 vector is refused with {e:?}"
        );
    }
    // ChunkedPadding cannot come from chunk strings while md-codec's TLV
    // reader refuses 8 or more trailing bits (E25): the extra-byte vector is
    // refused first by md-codec, and m8_chunk_pad_le7 pins ChunkedPadding on
    // the bit-level entry point.
    let v = m8_vec("m8_chunk_vec_pad_extra_byte_refused");
    assert!(matches!(refusals_of(&v)[0], Error::PayloadDecode(_)));
}

#[test]
fn m8_chunk_regenerated_m6_vectors() {
    // The five unframed chunked M6 vectors and M7's chunked form are framed
    // chunk sets now (FOLLOWUPS `mr-m8-chunked-payload-form`,
    // `mr-m8-identity-framed-chunks`), each a valid set by the oracle, with
    // the outcome M6 pinned.
    let m6: Vec<_> = c6::vectors();
    let get = |name: &str| -> Vec<String> {
        match &m6.iter().find(|v| v.name == name).unwrap().input {
            CardInput::Chunks(c) => c.clone(),
            CardInput::String(_) => panic!("{name} is one string"),
        }
    };
    let expect: [(&str, Option<Error>); 5] = [
        ("m6_pay_vec_f217_decode", None),
        ("m6_pay_vec_tlv_closed_set", None),
        (
            "m6_pay_vec_tlv_0x00_refused",
            Some(Error::UseSiteOverrideTlv),
        ),
        (
            "m6_pay_vec_units_gt16_refused",
            Some(Error::TooManyUnits(17)),
        ),
        ("m6_pay_vec_total_bits_cap_refused", None),
    ];
    for (name, want) in expect {
        let cs = get(name);
        assert!(cs.len() >= 2, "{name}");
        for s in &cs {
            let oc = o::parse(s).unwrap_or_else(|| panic!("{name}: not a chunk"));
            assert_eq!((oc.version, oc.flag), (1, true));
            assert!(o::unwrap(s).unwrap().len() <= 80);
        }
        let content = o::reassemble(&cs).unwrap();
        assert_eq!(cs, o::frame(&content, cs.len()), "{name}");
        let r = decode_chunks(&cs, T);
        match (name, want) {
            ("m6_pay_vec_total_bits_cap_refused", _) => assert!(
                matches!(r, Err(Error::TotalBitsCap { which: "P", bits }) if bits > card::MAX_TOTAL_BITS),
                "{name}"
            ),
            (_, None) => assert!(r.is_ok(), "{name}: {r:?}"),
            (_, Some(e)) => assert_eq!(r.unwrap_err(), e, "{name}"),
        }
    }
    // No M6 or M7 vector is left in the unframed symbol form.
    for v in c6::vectors().into_iter().chain(c7::vectors()) {
        if let CardInput::Chunks(cs) = &v.input {
            assert!(chunked::check_set(cs).is_ok(), "{}", v.name);
        }
    }
}

/// The form is picked by the string count; a refusal names the likelier
/// cause (E25; M8 review m2). Nothing refused one way is accepted the other.
#[test]
fn m8_chunk_form_diagnosed() {
    let (hk, dk) = c8::keyed_owner_heir();
    let big = encode_card_chunked(&hk, &dk, T, None).unwrap();
    let count = big.len() as u8;
    // Every chunk given alone: named as chunk i of n.
    for (i, s) in big.iter().enumerate() {
        let oc = o::parse(s).expect("the oracle reads a chunk");
        assert_eq!((oc.index as usize, oc.count), (i, count));
        assert!(decode_string(s, T).is_err(), "chunk {i} decodes as a card");
        let e = decode_strings(&[s.clone()], T).unwrap_err();
        assert_eq!(
            e,
            Error::LoneChunk {
                index: i as u8,
                count
            }
        );
        // The missing chunks, in `repair`'s words (errata E52 R2-43).
        let others: Vec<usize> = (0..usize::from(count)).filter(|k| *k != i).collect();
        let missing = match others.as_slice() {
            [one] => format!("chunk {one} is"),
            many => {
                let mut runs: Vec<String> = Vec::new();
                let mut k = 0;
                while k < many.len() {
                    let mut e = k;
                    while e + 1 < many.len() && many[e + 1] == many[e] + 1 {
                        e += 1;
                    }
                    runs.push(if e == k {
                        many[k].to_string()
                    } else {
                        format!("{}-{}", many[k], many[e])
                    });
                    k = e + 1;
                }
                format!("chunks {} are", runs.join(", "))
            }
        };
        assert_eq!(
            e.to_string(),
            format!(
                "this string is chunk {i} of a {count}-chunk card (chunks are numbered from 0), not a card on its own: {missing} missing; give all {count} chunks together"
            )
        );
    }
    let (_, j) = vector(
        "m8_chunk_vec_lone_chunk_refused",
        "m8_chunk_split_reassemble",
    );
    let lone = vec_chunks("m8_chunk_vec_lone_chunk_refused");
    assert_eq!(lone, vec![big[1].clone()]);
    let want = Error::LoneChunk { index: 1, count };
    assert_eq!(j["decode_strings"]["testnet"]["refusal"], want.to_string());
    // A lone string that is neither a card nor a chunk keeps its own refusal.
    let broken = substitute(&big[1], 5, 1);
    assert_eq!(
        decode_strings(&[broken.clone()], T).unwrap_err(),
        decode_string(&broken, T).unwrap_err()
    );
    // A single-string card still decodes alone.
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    let one = decode_strings(&[single.clone()], T).unwrap();
    assert_eq!(one.digest(), decode_string(&single, T).unwrap().digest());

    // Two single-string cards given together: named as separate cards.
    let (_, j) = vector(
        "m8_chunk_vec_separate_cards_refused",
        "m8_chunk_split_reassemble",
    );
    let sep = vec_chunks("m8_chunk_vec_separate_cards_refused");
    assert_eq!(sep.len(), 2);
    for s in &sep {
        assert!(decode_string(s, T).is_ok());
    }
    assert!(decode_chunks(&sep, T).is_err());
    assert_eq!(
        decode_strings(&sep, T).unwrap_err(),
        Error::SeparateCards(2)
    );
    assert_eq!(
        j["decode_strings"]["testnet"]["refusal"],
        Error::SeparateCards(2).to_string()
    );
    assert_eq!(
        Error::SeparateCards(3).to_string(),
        "these 3 strings are 3 separate single-string cards, not one chunk set: give one card per run (`export` takes the others with `--card`)"
    );
    // A card and a chunk together: not all cards; the set's own refusal is
    // at the card's chunk header, which names the card (errata E51
    // "fix-list Minors and Nits", journey J7 F4).
    let pair = vec![single.clone(), big[0].clone()];
    // (Read as a chunk, the card string has version 1 and its chunk flag
    // clear.)
    assert_eq!(
        decode_chunks(&pair, T).unwrap_err(),
        Error::InString {
            index: 0,
            error: Box::new(Error::ChunkFlagClear),
        }
    );
    assert_eq!(decode_strings(&pair, T).unwrap_err(), Error::NotAChunk(0));
    // A whole chunk set still decodes through the same entry point.
    assert_eq!(
        decode_strings(&big, T).unwrap().digest(),
        decode_chunks(&big, T).unwrap().digest()
    );
}

/// The symbol and bare-run entry points refuse the chunked form: its content
/// is bits, and its padding depends on where P starts (M8 review n4).
#[test]
fn m8_chunk_chunked_form_needs_bits() {
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    let syms = o::unwrap(&single).unwrap();
    assert!(card::decode_card_symbols(&syms, PayloadForm::Single, T).is_ok());
    assert_eq!(
        card::decode_card_symbols(&syms, PayloadForm::Chunked, T).unwrap_err(),
        Error::ChunkedFormNeedsBits
    );
    let c = decode_string(&single, T).unwrap();
    let run = BitRun::from_symbols(&syms)
        .unwrap()
        .tail(c.header_bit_len.div_ceil(5) * 5);
    assert!(card::decode_payload_run(&run, &c.header, PayloadForm::Single, T).is_ok());
    assert_eq!(
        card::decode_payload_run(&run, &c.header, PayloadForm::Chunked, T).unwrap_err(),
        Error::ChunkedFormNeedsBits
    );
}

// ---- RA re-anchor to spec 5a12acd (plan §3 RA stage A) ---------------------

/// A chunk set whose count is not max(2, ⌈len / 45⌉) for its content length
/// is refused (`ChunkSizes`), although its slices are the writer's for that
/// count (spec §9 Q11, r36 N-5; Q11-provisional).
#[test]
fn m8_chunk_count_canonical_refused() {
    for (what, h, d) in big_cards() {
        let content = oracle_content(&h, &d);
        let total = content.len();
        let min = o::min_count(total);
        assert_eq!(chunked::chunk_count_min(total), min);
        // The minimum count decodes.
        assert!(decode_chunks(&o::frame(&content, min), T).is_ok(), "{what}");
        // Every larger count whose slices a writer could cut is refused.
        for count in min + 1..=(min + 3).min(64) {
            if o::sizes(total, count).is_none() {
                continue;
            }
            let got = decode_chunks(&o::frame(&content, count), T).unwrap_err();
            match got {
                Error::ChunkSizes {
                    total: t,
                    count: c,
                    ref want,
                    ..
                } => {
                    assert_eq!((t, usize::from(c)), (total, count), "{what}");
                    assert_eq!(want, &o::sizes(total, min).unwrap(), "{what}");
                }
                e => panic!("{what} at {count}: {e:?}"),
            }
        }
    }
    // The spec's example: 100 content bytes at count 64 would leave the last
    // chunk empty; at 4 (above the minimum 3) the slices are full, and still
    // refused.
    let content = vec![8u8; 100];
    assert_eq!(o::min_count(100), 3);
    assert!(check_set(&o::frame(&content, 3)).is_ok());
    assert!(matches!(
        check_set(&o::frame(&content, 4)),
        Err(Error::ChunkSizes {
            count: 4,
            total: 100,
            ..
        })
    ));
    let (_, j) = vector(
        "m8_chunk_vec_count_noncanonical_refused",
        "m8_chunk_count_canonical_refused",
    );
    assert!(
        j["decode"]["testnet"]["refusal"]
            .as_str()
            .unwrap_or_default()
            .contains("chunks, but a card of"),
        "{j}"
    );
}

// ---- RB re-anchor to spec e69c7f1 (plan §3 RB stage B) ---------------------

/// Every chunk string of every committed chunk set, and every single-string
/// card, of the M6, M7 and M8 corpora (the inputs a decode accepts).
fn committed_strings() -> (Vec<String>, Vec<String>) {
    let mut chunks = Vec::new();
    let mut singles = Vec::new();
    for v in c6::vectors().into_iter().chain(c7::vectors()) {
        match v.input {
            CardInput::Chunks(cs) => {
                if decode_chunks(&cs, T).is_ok() || chunked::check_set(&cs).is_ok() {
                    chunks.extend(cs)
                }
            }
            CardInput::String(s) => {
                if decode_string(&s, T).is_ok() {
                    singles.push(s)
                }
            }
        }
    }
    for v in c8::vectors() {
        match v.input {
            ChunkInput::Chunks(cs) => {
                if decode_chunks(&cs, T).is_ok() {
                    chunks.extend(cs)
                }
            }
            ChunkInput::Pair { single, chunks: cs } => {
                singles.push(single);
                chunks.extend(cs);
            }
            _ => {}
        }
    }
    (chunks, singles)
}

#[test]
fn m8_chunk_vec_first_symbol_l() {
    // The version rule: the first symbol of every `mr1` string is its
    // version 1, the symbol `p` (index 1 of the BIP 173 alphabet), chunk and
    // single-string card alike.
    assert_eq!(o::ALPHABET[1], b'p');
    let (chunks, singles) = committed_strings();
    assert!(
        chunks.len() >= 20 && singles.len() >= 10,
        "{} {}",
        chunks.len(),
        singles.len()
    );
    for c in &chunks {
        assert!(c.to_ascii_lowercase().starts_with("mr1p"), "{c}");
    }
    for s in &singles {
        assert!(s.to_ascii_lowercase().starts_with("mr1p"), "{s}");
    }
    // The writer's output for the family's big cards, and any content.
    for (what, h, d) in big_cards() {
        for c in encode_card_chunked(&h, &d, T, None).unwrap() {
            assert!(c.starts_with("mr1p"), "{what}: {c}");
        }
    }
    for c in frame(&[9u8; 700], None).unwrap() {
        assert!(c.starts_with("mr1p"), "{c}");
    }
}

#[test]
fn m8_chunk_decode_step0_order() {
    // Spec §4 L3107 decode step (0) (r47 m2, r48 n1, r49 m3, n3): first
    // every string's string layer; then each chunk in the order given, its
    // header (too short, version 15, chunked flag) then its symbol pad; then
    // the set rules; all before the card header's fields.
    let (big, _) = big_set();
    // A header fault in string 1 and a string-layer fault in string 2: the
    // string layer of every string comes first.
    let mut cs = big.clone();
    cs[1] = restamp(&cs[1], |c| c.version = 2);
    cs[2] = substitute(&cs[2], 20, 3);
    let want = Error::InString {
        index: 2,
        error: Box::new(Error::ChecksumInvalid),
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    let (_, j) = vector(
        "m8_chunk_vec_step0_string_layer_first",
        "m8_chunk_decode_step0_order",
    );
    assert_eq!(vec_chunks("m8_chunk_vec_step0_string_layer_first"), cs);
    assert_eq!(decode_refusal(&j), want.to_string());
    // An index at or above the count in the first string and a set-id
    // mismatch in the second: the index is a set rule, after the ids.
    let mut cs = big.clone();
    cs[0] = restamp(&cs[0], |c| c.index = 9);
    cs[1] = restamp(&cs[1], |c| c.set_id ^= 2);
    let id = o::parse(&big[0]).unwrap().set_id;
    let want = Error::ChunkSetIdMismatch {
        first_index: 0,
        index: 1,
        expected: id,
        got: id ^ 2,
        expected_count: 4,
        got_count: 4,
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    let (_, j) = vector(
        "m8_chunk_vec_step0_index_at_set_rule",
        "m8_chunk_decode_step0_order",
    );
    assert_eq!(vec_chunks("m8_chunk_vec_step0_index_at_set_rule"), cs);
    assert_eq!(decode_refusal(&j), want.to_string());
    // Chunk by chunk: string 1's pad before string 2's header.
    let mut cs = big.clone();
    cs[1] = c8::extend_zero(&cs[1], 1);
    cs[2] = restamp(&cs[2], |c| c.flag = false);
    let pad1 = in_string(decode_chunks(&cs, T).unwrap_err());
    assert_eq!(pad1.0, 1);
    assert!(
        matches!(
            pad1.1,
            Error::ChunkPadding(_) | Error::TooManyDataSymbols(_)
        ),
        "{:?}",
        pad1.1
    );
    // Within a chunk: the header before the pad.
    let longer = (0..big.len())
        .map(|i| c8::extend_zero(&big[i], 1))
        .enumerate()
        .find(|(_, s)| o::unwrap(s).is_some())
        .expect("a chunk under 80 symbols");
    let mut cs = big.clone();
    cs[longer.0] = restamp(&longer.1, |c| c.version = 3);
    assert_eq!(
        in_string(decode_chunks(&cs, T).unwrap_err()),
        (longer.0, Error::UnknownVersion(3))
    );
    // Everything in step (0) comes before the card header: a set whose
    // content has card version 7 is refused at a string's fault first.
    let (hk, dk) = c8::keyed_owner_heir();
    let mut content = oracle_content(&hk, &dk);
    content[0] = (content[0] & 0x07) | (7 << 3);
    let mut cs = o::frame(&content, big.len());
    cs[3] = restamp(&cs[3], |c| c.flag = false);
    assert_eq!(
        in_string(decode_chunks(&cs, T).unwrap_err()),
        (3, Error::ChunkFlagClear)
    );
}

#[test]
fn m8_chunk_too_short_refused() {
    // Spec §3 L2965: a chunk too short to hold the 38-bit chunk header,
    // fewer than 8 data symbols, is refused (`ChunkTooShort`) before its
    // version is read; a chunk of 8 symbols (header and 3 pad bits, no
    // byte) passes step (0) and is refused at the slices (every slice holds
    // at least 1 byte).
    let (big, _) = big_set();
    let h1 = o::parse(&big[1]).unwrap();
    for n in 0..=7usize {
        let mut cs = big.clone();
        let mut short = vec![31u8; n];
        if let Some(v) = short.first_mut() {
            *v = 1;
        }
        cs[1] = o::wrap(&short);
        assert_eq!(
            in_string(decode_chunks(&cs, T).unwrap_err()),
            (1, Error::ChunkTooShort(n)),
            "{n}"
        );
    }
    // Eight symbols: chunk 1's own header, no byte.
    let mut b = o::header_bits(o::VERSION, true, h1.set_id, h1.count, h1.index);
    b.extend([false; 2]);
    let eight = o::wrap(&o::bits_symbols(&b));
    assert_eq!(o::unwrap(&eight).unwrap().len(), 8);
    let c = read_chunk(&eight).unwrap();
    assert!(c.bytes.is_empty());
    let mut cs = big.clone();
    cs[1] = eight;
    assert!(
        matches!(decode_chunks(&cs, T).unwrap_err(), Error::ChunkSizes { .. }),
        "an empty slice is refused at the slices"
    );
    // The committed vector is 7 data symbols.
    let (_, j) = vector("m8_chunk_vec_too_short_refused", "m8_chunk_header_layout");
    assert_eq!(
        o::unwrap(&vec_chunks("m8_chunk_vec_too_short_refused")[1])
            .unwrap()
            .len(),
        7
    );
    assert_eq!(
        decode_refusal(&j),
        Error::InString {
            index: 1,
            error: Box::new(Error::ChunkTooShort(7))
        }
        .to_string()
    );
}

#[test]
fn m8_chunk_set_rule_order() {
    // Spec §3 L2955 (build item (9), r48 m4): the set rules in order: the
    // same id and count as the first string, per string; every index below
    // the count, distinct, none missing; the count rule; the slices; the
    // recomputed id.
    let (big, content) = big_set();
    let id = o::set_id(&content);
    // A count mismatch in string 2 and an id mismatch in string 3: refused
    // naming string 2 (the build compared every id first).
    let mut cs = big.clone();
    cs[2] = restamp(&cs[2], |c| c.count = 5);
    cs[3] = restamp(&cs[3], |c| c.set_id ^= 4);
    let want = Error::ChunkCountMismatch {
        first_index: 0,
        index: 2,
        expected: 4,
        got: 5,
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    let (_, j) = vector(
        "m8_chunk_vec_set_order_count_before_id",
        "m8_chunk_set_rule_order",
    );
    assert_eq!(vec_chunks("m8_chunk_vec_set_order_count_before_id"), cs);
    assert_eq!(decode_refusal(&j), want.to_string());
    // The id and count rules before the index rules.
    let mut cs = big.clone();
    cs[1] = restamp(&cs[1], |c| c.index = 0);
    cs[3] = restamp(&cs[3], |c| c.set_id ^= 1);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err(),
        Error::ChunkSetIdMismatch {
            first_index: 0,
            index: 3,
            expected: id,
            got: id ^ 1,
            expected_count: 4,
            got_count: 4
        }
    );
    // A surplus string always repeats an index: the index rules, never a
    // "too many" refusal ahead of them.
    for extra in 0..big.len() {
        let mut cs = big.clone();
        cs.push(big[extra].clone());
        assert_eq!(
            decode_chunks(&cs, T).unwrap_err(),
            Error::ChunkDuplicate(extra as u8)
        );
    }
    // Index below the count, before distinct, before missing.
    let mut cs = big.clone();
    cs[0] = restamp(&cs[0], |c| c.index = 2);
    cs[3] = restamp(&cs[3], |c| c.index = 7);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err(),
        Error::InString {
            index: 3,
            error: Box::new(Error::ChunkIndexOutOfRange { index: 7, count: 4 })
        }
    );
    cs[3] = big[3].clone();
    // The repeat leaves a gap: both are named (errata E53 M-n).
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err(),
        Error::ChunkDuplicateMissing {
            index: 2,
            missing: 0,
            count: 4
        }
    );
    // The count rule before the slices; both are `ChunkSizes`; the slices
    // before the recomputed id.
    let more = o::frame(&content, big.len() + 1);
    assert!(matches!(
        decode_chunks(&more, T).unwrap_err(),
        Error::ChunkSizes { count: 5, .. }
    ));
    let foreign: Vec<String> = more
        .iter()
        .map(|c| restamp(c, |h| h.set_id = 0xaaaa))
        .collect();
    assert!(matches!(
        decode_chunks(&foreign, T).unwrap_err(),
        Error::ChunkSizes { .. }
    ));
}

#[test]
fn m8_chunk_set_refusal_names() {
    // Spec §3 L2956 (r49 m4): an id or count mismatch names the first
    // string that differs from the first string given; a missing index is
    // named by the lowest missing index; every other set refusal names its
    // chunk.
    let (big, content) = big_set();
    let id = o::set_id(&content);
    // String 1 differs in its count, string 2 in its id: string 1.
    let mut cs = big.clone();
    cs[1] = restamp(&cs[1], |c| c.count = 6);
    cs[2] = restamp(&cs[2], |c| c.set_id ^= 1);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err().to_string(),
        "string 1 (strings count from 0, as in `mr repair`) says the card has 6 chunks, but string 0 says 4"
    );
    // String 1 differs in its id, string 2 in its count: string 1.
    let mut cs = big.clone();
    cs[1] = restamp(&cs[1], |c| c.set_id ^= 1);
    cs[2] = restamp(&cs[2], |c| c.count = 6);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err().to_string(),
        format!(
            "string 1 (strings count from 0, as in `mr repair`) is of the chunk set that begins `{}`, but string 0 of the set that begins `{}`: these strings are not one card",
            engraved(id ^ 1, 4),
            engraved(id, 4)
        )
    );
    // Missing indexes 0 and 2: the lowest, 0.
    let cs = vec![big[1].clone(), big[3].clone()];
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err().to_string(),
        "the chunk set lacks chunk 0 of 4 (indexes from 0)"
    );
    // An index out of range names its string.
    let mut cs = big.clone();
    cs[2] = restamp(&cs[2], |c| c.index = 40);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err().to_string(),
        "string 2: the chunk header gives index 40 in a set of 4 chunks (indexes 0 to 3)"
    );
    // A repeated index names that index.
    let mut cs = big.clone();
    cs[3] = restamp(&cs[3], |c| c.index = 1);
    assert_eq!(
        decode_chunks(&cs, T).unwrap_err().to_string(),
        "chunk 1 is given twice and chunk 3 not at all: give all 4 chunks of the card, each once (chunks are numbered from 0)"
    );
}

/// A chunk set id as the engraving shows it (errata E53 M-n): `mr1p` and the
/// five symbols of the chunk flag (1), the 20-bit set id and the top 4 bits of
/// count − 1.
fn engraved(id: u32, count: u8) -> String {
    let a = mr_codec::codex32::ALPHABET.as_bytes();
    let v = (1u32 << 24) | (id << 4) | (u32::from(count - 1) >> 2);
    let mut s = String::from("mr1p");
    for k in (0..5).rev() {
        s.push(char::from(a[((v >> (5 * k)) & 31) as usize]));
    }
    s
}

#[test]
fn m8_chunk_vec_version0_refused() {
    // Spec §3 L2969 (build item (1)): a chunk with chunk version 0, the
    // build's provisional layout, is refused.
    let (_, j) = vector(
        "m8_chunk_vec_version0_refused",
        "m8_chunk_vec_version0_refused",
    );
    let cs = vec_chunks("m8_chunk_vec_version0_refused");
    let (big, _) = big_set();
    assert_eq!(cs[1], restamp(&big[1], |c| c.version = 0));
    assert_eq!(o::parse(&cs[1]).unwrap().version, 0);
    assert!(cs[1].starts_with("mr1q"), "version 0: `q`");
    let want = Error::InString {
        index: 1,
        error: Box::new(Error::UnknownVersion(0)),
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    assert_eq!(decode_refusal(&j), want.to_string());
    assert_eq!(repair_refusal(&j), want.to_string());
    // A whole set at version 0 (the build's old framing) is refused at its
    // first string.
    let old: Vec<String> = big.iter().map(|c| restamp(c, |h| h.version = 0)).collect();
    assert_eq!(
        in_string(decode_chunks(&old, T).unwrap_err()),
        (0, Error::UnknownVersion(0))
    );
}

#[test]
fn m8_chunk_vec_flag_clear_v15_refused() {
    // A chunk of the read version with its
    // chunk flag clear is refused.
    let (_, j) = vector(
        "m8_chunk_vec_flag_clear_v15_refused",
        "m8_chunk_vec_flag_clear_v15_refused",
    );
    let cs = vec_chunks("m8_chunk_vec_flag_clear_v15_refused");
    let oc = o::parse(&cs[1]).unwrap();
    assert_eq!((oc.version, oc.flag), (1, false));
    assert!(cs[1].starts_with("mr1p"), "{}", cs[1]);
    let want = Error::InString {
        index: 1,
        error: Box::new(Error::ChunkFlagClear),
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    assert_eq!(decode_refusal(&j), want.to_string());
}

/// The extra-symbol case of spec §3 L1752 and L2978 on chunk `i` of `cs`:
/// one all-zero data symbol after its slice, checksum recomputed.
fn with_extra_symbol(cs: &[String], i: usize) -> Vec<String> {
    let mut out = cs.to_vec();
    let mut data = o::unwrap(&cs[i]).unwrap();
    data.push(0);
    out[i] = o::wrap(&data);
    out
}

/// The slice length of chunk `i` of `cs`.
fn slice_len(cs: &[String], i: usize) -> usize {
    o::parse(&cs[i]).unwrap().bytes.len()
}

#[test]
fn m8_chunk_vec_pad_extra_symbol_refused() {
    // Spec §3 L1752 (build item (8), r48 I-1, r49 m1): a chunk whose slice
    // length is 0, 2 or 4 mod 5 (canonical pad 0 to 2 bits) with one extra
    // all-zero data symbol (5 to 7 pad bits, checksum recomputed) is refused
    // at its symbol pad in step (0); on a full 45-byte chunk the extra symbol
    // is the string layer's length refusal instead.
    for len in 2..=200usize {
        let content: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let cs = o::frame(&content, o::min_count(len));
        for i in 0..cs.len() {
            let n = slice_len(&cs, i);
            if ![0, 2, 4].contains(&(n % 5)) || n == 45 {
                continue;
            }
            let pad = (5 - (38 + 8 * n) % 5) % 5;
            assert_eq!(
                in_string(check_set(&with_extra_symbol(&cs, i)).unwrap_err()),
                (i, Error::ChunkPadding(pad + 5)),
                "{len} {i}"
            );
        }
    }
    let full = o::frame(&[1u8; 90], 2);
    assert_eq!(slice_len(&full, 0), 45);
    let mut data = o::unwrap(&full[0]).unwrap();
    data.push(0);
    assert!(mr_codec::codex32::wrap(&data).is_err(), "81 data symbols");
    // The committed vector.
    let (_, j) = vector(
        "m8_chunk_vec_pad_extra_symbol_refused",
        "m8_chunk_vec_pad_extra_symbol_refused",
    );
    let v = m8_vec("m8_chunk_vec_pad_extra_symbol_refused");
    let ChunkInput::Chunks(cs) = v.input else {
        panic!("chunks")
    };
    let (i, e) = in_string(decode_chunks(&cs, T).unwrap_err());
    let data = o::unwrap(&cs[i]).unwrap();
    let n = (data.len() * 5 - 38) / 8;
    assert!([0, 2, 4].contains(&(n % 5)) && n < 45, "{n}");
    assert!(matches!(e, Error::ChunkPadding(5..=7)), "{e:?}");
    assert!(decode_refusal(&j).starts_with(&format!("string {i}: the chunk ends in")));
}

#[test]
fn m8_chunk_vec_pad34_extra_byte_refused() {
    // Spec §3 L2978 (build item (8), r49 m1): the same on a chunk with pad
    // 3 or 4 (slice length 1 or 3 mod 5) reads as one extra zero byte and is
    // refused at the slices (`ChunkSizes`) or the recomputed id.
    for len in 2..=200usize {
        let mut content: Vec<u8> = (0..len).map(|i| (i * 7) as u8).collect();
        content[0] = 8;
        let cs = o::frame(&content, o::min_count(len));
        for i in 0..cs.len() {
            let n = slice_len(&cs, i);
            if ![1, 3].contains(&(n % 5)) || n == 45 {
                continue;
            }
            let e = check_set(&with_extra_symbol(&cs, i)).unwrap_err();
            assert!(
                matches!(
                    e,
                    Error::ChunkSizes { .. } | Error::ChunkSetIdContent { .. }
                ),
                "{len} {i}: {e:?}"
            );
        }
    }
    let (_, j) = vector(
        "m8_chunk_vec_pad34_extra_byte_refused",
        "m8_chunk_vec_pad34_extra_byte_refused",
    );
    let cs = vec_chunks("m8_chunk_vec_pad34_extra_byte_refused");
    assert!(
        cs.iter()
            .any(|c| o::unwrap(c).is_some_and(|d| (d.len() * 5 - 38) % 8 <= 1)),
        "a chunk read with an extra byte"
    );
    let e = decode_chunks(&cs, T).unwrap_err();
    assert!(
        matches!(
            e,
            Error::ChunkSizes { .. } | Error::ChunkSetIdContent { .. }
        ),
        "{e:?}"
    );
    assert_eq!(decode_refusal(&j), e.to_string());
}

#[test]
fn m8_chunk_vec_pad_nonzero_bit_refused() {
    // Spec §3 L2980 (build item (8), r49 m2): a chunk whose symbol pad has a
    // non-zero bit (checksum recomputed) is refused.
    let (_, j) = vector(
        "m8_chunk_vec_pad_nonzero_bit_refused",
        "m8_chunk_vec_pad_nonzero_bit_refused",
    );
    let cs = vec_chunks("m8_chunk_vec_pad_nonzero_bit_refused");
    let (i, e) = in_string(decode_chunks(&cs, T).unwrap_err());
    let oc = o::parse(&cs[i]).unwrap();
    assert!(!oc.tail.is_empty() && oc.tail.len() <= 4);
    assert!(oc.tail.iter().any(|&b| b), "a one in the pad");
    assert_eq!(e, Error::ChunkPadding(oc.tail.len()));
    assert_eq!(
        decode_refusal(&j),
        Error::InString {
            index: i,
            error: Box::new(e)
        }
        .to_string()
    );
}

#[test]
fn m8_chunk_vec_reassembled_version7_unknown() {
    // Spec §3 L2984 (build item (2), r47 m4, r48 m5; Q1): a chunk set whose
    // reassembled content has card version 7 is refused as an unknown
    // version, not named as a chunk.
    let (tags, j) = vector(
        "m8_chunk_vec_reassembled_version7_unknown",
        "m8_chunk_vec_reassembled_version7_unknown",
    );
    // Spec PR 28 (§9 Q1 closed): its header adds no tag.
    assert!(tags.is_empty(), "{tags:?}");
    let cs = vec_chunks("m8_chunk_vec_reassembled_version7_unknown");
    let content = o::reassemble(&cs).unwrap();
    assert_eq!(content[0] >> 3, 7);
    assert_eq!(cs, o::frame(&content, cs.len()));
    let want = Error::VersionDisagrees { outer: 1, inner: 7 };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    assert_eq!(decode_refusal(&j), want.to_string());
    assert_eq!(chunked::check_set(&cs).unwrap_err(), want);
}

#[test]
fn m8_chunk_symbol_pad_refused() {
    // Spec §3 L2945 (build item (8), r48 I-1, r49 m2) — RB confirm: a chunk
    // whose data after the header is not whole bytes and 0 to 4 zero bits is
    // refused, 5 to 7 trailing bits included, and a non-zero pad bit too.
    // Built on the writer's own chunks, over content lengths that give every
    // slice length mod 5.
    let mut seen_long = false;
    let mut seen_bit = false;
    for len in 2..=120usize {
        let content: Vec<u8> = (0..len).map(|i| (i * 3) as u8).collect();
        let big = frame(&content, None).unwrap();
        for i in 0..big.len() {
            let data = mr_codec::codex32::unwrap(&big[i]).unwrap();
            let bits = data.len() * 5;
            let tail = (bits - CHUNK_HEADER_BITS) % 8;
            let mut longer = data.clone();
            longer.push(0);
            if let Ok(s) = mr_codec::codex32::wrap(&longer) {
                let t2 = (longer.len() * 5 - CHUNK_HEADER_BITS) % 8;
                if t2 >= 5 {
                    let mut cs = big.clone();
                    cs[i] = s;
                    assert_eq!(
                        check_set(&cs).unwrap_err(),
                        Error::InString {
                            index: i,
                            error: Box::new(Error::ChunkPadding(t2))
                        }
                    );
                    seen_long = true;
                }
            }
            if tail > 0 {
                let run = BitRun::from_symbols(&data).unwrap();
                let mut b = run.to_bits();
                let last = b.len() - 1;
                b[last] = true;
                let mut cs = big.clone();
                cs[i] = mr_codec::codex32::wrap(&BitRun::from_bits(&b).to_symbols()).unwrap();
                assert_eq!(
                    check_set(&cs).unwrap_err(),
                    Error::InString {
                        index: i,
                        error: Box::new(Error::ChunkPadding(tail))
                    }
                );
                seen_bit = true;
            }
        }
    }
    assert!(seen_long && seen_bit);
}

#[test]
fn m8_chunk_form_by_string_count() {
    // Spec §3 L2891 — RB confirm: one string is a single-string card, two or
    // more one chunk set; nothing in a string is read to choose the form.
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    assert_eq!(
        decode_strings(&[single.clone()], T).unwrap().digest(),
        decode_string(&single, T).unwrap().digest()
    );
    // A chunk given alone is read as a single-string card: refused, never
    // reassembled.
    let (hk, dk) = c8::keyed_owner_heir();
    let big = encode_card_chunked(&hk, &dk, T, None).unwrap();
    let alone = decode_strings(&big[..1], T).unwrap_err();
    assert!(decode_string(&big[0], T).is_err());
    assert!(!matches!(alone, Error::ChunkSetTooSmall), "{alone:?}");
    // Two single-string cards are read as one chunk set (and refused).
    let (h3, p3) = c7::three_seat(None);
    let two = vec![single.clone(), c7::string(&h3, &p3)];
    assert!(decode_chunks(&two, T).is_err());
    assert!(decode_strings(&two, T).is_err());
    // A whole set through the same entry point.
    assert_eq!(
        decode_strings(&big, T).unwrap().digest(),
        decode_chunks(&big, T).unwrap().digest()
    );
}

#[test]
fn m8_chunk_two_chunk_framing_admitted() {
    // Spec §3 L2557 (r47 m3, r48 n3) — RB confirm: content that fits one
    // string, framed as 2 chunks (count max(2, 1)), decodes: the one
    // non-canonical physical form decode admits.
    let (h0, p0) = c7::owner_heir_classic();
    let single = c7::string(&h0, &p0);
    let content = mr_codec::chunked::content(&h0.encode(&CardRows).unwrap(), &p0);
    assert!(content.len() <= CHUNK_BYTES_MAX);
    let two = frame(&content, Some(2)).unwrap();
    assert_eq!(two.len(), 2);
    let c = decode_chunks(&two, T).unwrap();
    assert_eq!(c.digest(), decode_string(&single, T).unwrap().digest());
    // Its count is the canonical one for its length.
    assert_eq!(chunked::chunk_count_min(content.len()), 2);
}

// ---- RC stage C: content under 2 bytes (spec `9c0dc44`, E38, r52 M-1-M-3) ---------

/// A chunk of `bytes` content bytes, built by the oracle: the 38-bit chunk
/// header (count 2, `index`, set id `0x5a5a5`), the bytes, zero padding to
/// a whole symbol. 0 bytes is 8 data symbols (38 + 2 bits), 1 byte 10 (38 +
/// 8 bits + 4).
fn short_chunk(index: u8, bytes: &[u8]) -> String {
    let mut b = o::header_bits(o::VERSION, true, 0x5a5a5, 2, index);
    b.extend(o::bytes_bits(bytes));
    while b.len() % 5 != 0 {
        b.push(false);
    }
    o::wrap(&o::bits_symbols(&b))
}

/// The under-2-bytes text, `<got>` each chunk's byte count in index order.
fn under_two(got: &str, total: usize) -> String {
    format!(
        "the chunks carry {got} bytes, {total} in all, but every chunk of a set carries at least 1 byte and a set has at least 2 chunks, so no release writes it"
    )
}

/// Spec §3 L3296 (V, E38; r52 M-3): a set of two 8-data-symbol chunks
/// (content 0 bytes) passes step (0) and the count rule (max(2, ⌈0 / 45⌉) =
/// 2) and is refused at the slices (`ChunkSizes`) with the under-2-bytes
/// text, `<got>` `[0, 0]`.
#[test]
fn m8_chunk_vec_two_empty_chunks_refused() {
    let cs = vec![short_chunk(0, &[]), short_chunk(1, &[])];
    for c in &cs {
        assert_eq!(o::unwrap(c).unwrap().len(), 8);
        assert!(read_chunk(c).unwrap().bytes.is_empty());
    }
    let want = Error::ChunkSizes {
        got: vec![0, 0],
        want: vec![],
        total: 0,
        count: 2,
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    assert_eq!(want.to_string(), under_two("[0, 0]", 0));
    let (q, j) = vector(
        "m8_chunk_vec_two_empty_chunks_refused",
        "m8_chunk_vec_two_empty_chunks_refused",
    );
    // Untagged since spec PR 28 closed Q1 (and RB Q11).
    assert!(q.is_empty(), "{q:?}");
    assert_eq!(vec_chunks("m8_chunk_vec_two_empty_chunks_refused"), cs);
    assert_eq!(decode_refusal(&j), want.to_string());
}

/// Spec §3 L3298 (V, E38; r52 M-1, M-2): a 9- and an 8-symbol chunk
/// (content 1 byte) is refused likewise, `<got>` `[1, 0]`: the formula
/// slices 1 byte in 2 as [1, 0], which "each at least 1 byte" refuses, so
/// the text is the under-2-bytes one, not the slices text; the chunks in
/// the other order carry `[0, 1]`.
#[test]
fn m8_chunk_vec_one_byte_pair_refused() {
    let cs = vec![short_chunk(0, &[0xa5]), short_chunk(1, &[])];
    assert_eq!(o::unwrap(&cs[0]).unwrap().len(), 10);
    assert_eq!(o::unwrap(&cs[1]).unwrap().len(), 8);
    // The bare formula: ⌈1 / 2⌉ = 1, then the rest, 0.
    assert_eq!(o::sizes(1, 2), None);
    let want = Error::ChunkSizes {
        got: vec![1, 0],
        want: vec![],
        total: 1,
        count: 2,
    };
    assert_eq!(decode_chunks(&cs, T).unwrap_err(), want);
    assert_eq!(want.to_string(), under_two("[1, 0]", 1));
    // Given out of order, the chunks are read by index: still [1, 0].
    let swapped = vec![cs[1].clone(), cs[0].clone()];
    assert_eq!(decode_chunks(&swapped, T).unwrap_err(), want);
    // The byte in chunk 1 instead: [0, 1], the spec's example.
    let other = vec![short_chunk(0, &[]), short_chunk(1, &[0xa5])];
    assert_eq!(
        decode_chunks(&other, T).unwrap_err().to_string(),
        under_two("[0, 1]", 1)
    );
    let (_, j) = vector(
        "m8_chunk_vec_one_byte_pair_refused",
        "m8_chunk_vec_one_byte_pair_refused",
    );
    assert_eq!(vec_chunks("m8_chunk_vec_one_byte_pair_refused"), cs);
    assert_eq!(decode_refusal(&j), want.to_string());
}

#[test]
fn m8_chunk_mixed_count_positions() {
    let (big, _) = big_set();
    let newer = restamp(&big[0], |c| c.version = 2);
    let changed = restamp(&big[1], |c| c.count = 3);
    let error =
        repair::repair_chunks(&[substitute(&newer, 12, 5), big[0].clone(), changed]).unwrap_err();
    assert!(error.to_string().contains("but string 1 says 4"), "{error}");
}
