//! M7: a card's identity, the set id and the card digest (spec §3
//! "Identity", "Card digest", "Bit packing"; plan M7). One test per TRACE
//! row, under the row's exact name, plus the corpus and sweep checks.
//!
//! Every id is checked against `m7_common`, an oracle written from the spec's
//! text (its own header walk, bit packer and varint reader, SHA-256 from the
//! `sha2` crate), never against `mr_codec::identity` itself; a few values are
//! also written out by hand from the spec's field widths. Cards are built
//! through `mr_codec::corpus_m7`'s builders. The set-id hash and the header
//! layout are normative (§9 Q1, closed by the owner 2026-10-04); Q35: the
//! rebuilt paths use the placeholder `Pr`.

use crate::m7_common;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use m7_common::{
    Oracle, bits_text, hex, oracle, pack, parse_bits, set_id_header, symbols_to_bits, uint_bits,
};
use mr_codec::card::{
    BitRun, Card, PayloadForm, decode_card_bits, decode_card_symbols, decode_string, encode_card,
};
use mr_codec::corpus::{self, CorpusFile, Manifest};
use mr_codec::corpus_m6::{self as c6, CardInput, CardVector, conv, keyless};
use mr_codec::corpus_m7::{self as c7, ALL_NETWORKS, SEAT1_ROUND2, SEAT1_ROUND16};
use mr_codec::header::{AccountSeed, BundleEntry, Header, OwnMark, Purpose, SeatMap};
use mr_codec::identity::{self, DIGEST_BYTES};
use mr_codec::layout::{
    self, CARD_DIGEST_TAG, Question, SET_ID_BYTES, SET_ID_HASH, SET_ID_TAG, SetIdHash,
};
use mr_codec::rows::CardRows;
use mr_codec::{Error, Network, codex32};
use sha2::{Digest, Sha256};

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

fn m7_vec(name: &str) -> CardVector {
    c7::vectors()
        .into_iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no M7 vector {name}"))
}

/// A vector's card bits as symbols: a string's data symbols, or (M8) a
/// chunk set's reassembled content zero-filled to a symbol.
fn symbols_of(v: &CardVector) -> (Vec<u8>, PayloadForm) {
    match &v.input {
        CardInput::String(s) => (codex32::unwrap(s).unwrap(), PayloadForm::Single),
        CardInput::Chunks(c) => (
            mr_codec::chunked::check_set(c)
                .unwrap()
                .content_run()
                .unwrap()
                .to_symbols(),
            PayloadForm::Chunked,
        ),
    }
}

/// Decodes [`symbols_of`]'s output: a chunked card's content is cut back to
/// whole bytes, as its chunks reassemble it.
fn decode_syms(syms: &[u8], form: PayloadForm, net: Network) -> Result<Card, Error> {
    match form {
        PayloadForm::Single => decode_card_symbols(syms, form, net),
        PayloadForm::Chunked => {
            let bits = BitRun::from_symbols(syms)?.to_bits();
            decode_card_bits(&BitRun::from_bits(&bits[..bits.len() / 8 * 8]), form, net)
        }
    }
}

fn decode_vec(name: &str, net: Network) -> Result<Card, Error> {
    let v = m7_vec(name);
    let (s, f) = symbols_of(&v);
    let c = decode_syms(&s, f, net);
    // The framed form decodes to the same card (M8).
    if let CardInput::Chunks(cs) = &v.input {
        let framed = mr_codec::chunked::decode_chunks(cs, net);
        assert_eq!(
            framed
                .as_ref()
                .map(Card::digest)
                .map_err(ToString::to_string),
            c.as_ref().map(Card::digest).map_err(ToString::to_string)
        );
    }
    c
}

fn ok_vec(name: &str, net: Network) -> Card {
    decode_vec(name, net).unwrap_or_else(|e| panic!("{name} on {net:?}: {e}"))
}

/// The oracle over a decoded card's symbols.
fn oracle_of(syms: &[u8], card: &Card) -> Oracle {
    oracle(syms, card.payload.p.bit_len())
}

fn card_of(h: &Header, p: &mr_codec::card::BitRun, net: Network) -> (Vec<u8>, Card) {
    let s = c7::string(h, p);
    let syms = codex32::unwrap(&s).unwrap();
    let card = decode_string(&s, net).unwrap_or_else(|e| panic!("{s}: {e}"));
    (syms, card)
}

/// Asserts a decoded card's ids and preimages equal the oracle's.
fn assert_matches_oracle(what: &str, syms: &[u8], card: &Card) -> Oracle {
    let o = oracle_of(syms, card);
    assert_eq!(card.header_bit_len, o.scan.lh, "{what}: Lh");
    assert_eq!(
        hex(card.set_id().as_bytes()),
        hex(&o.set_id),
        "{what}: set id"
    );
    assert_eq!(
        hex(card.digest().as_bytes()),
        hex(&o.digest),
        "{what}: digest"
    );
    let hb = card.header.encode(&CardRows).unwrap();
    assert_eq!(
        hex(&identity::digest_preimage(&hb, &card.payload.p).unwrap()),
        hex(&o.digest_preimage),
        "{what}: digest preimage"
    );
    assert_eq!(
        hex(&identity::set_id_preimage(&card.header, &CardRows, &card.payload.p).unwrap()),
        hex(&o.set_id_preimage),
        "{what}: set-id preimage"
    );
    o
}

/// The three-seat card's H, by hand from spec §3 *Shapes*' grammar and the
/// version rule: version 00001 (5 bits, value 1), the chunk flag 0, the 8
/// card flags with the path convention (5) and seat = letter (7) set, shape
/// block 0's 6 flags with the preset form (4) set, U = 1 (5 bits), S − 1 = 0
/// (5 bits), preset `none` (Q11: id 0 in 2 bits), then the purpose number
/// 270028 as an LP4-ext varint (spec PR 35: 15, L_high 5, the low 14 bits,
/// the high 5). Lh = 59.
const THREE_SEAT_H: &str = "00001 0 00000101 000010 00001 00000 00 1111 0101 01111011001100 10000";
/// Its set-id header bits: card flag 7 (seat = letter) cleared, nothing
/// omitted (the card has no horizon, own-wallet field, written map or
/// bundle list).
const THREE_SEAT_H_SET: &str =
    "00001 0 00000100 000010 00001 00000 00 1111 0101 01111011001100 10000";

// ---- the card digest ---------------------------------------------------------

#[test]
fn m7_id_digest() {
    // Spec §3 *Shapes* "Identity": the first 8 bytes of
    // SHA-256("mr1/card" ‖ u32be(Lh) ‖ H ‖ u32be(total_bits) ‖ P ‖ pad).
    assert_eq!(CARD_DIGEST_TAG, b"mr1/card");
    assert_eq!(DIGEST_BYTES, 8);

    // By hand on the three-seat card: H from the field list, P from the
    // carried run, the hash from sha2.
    let name = "m7_id_vec_three_seat_round0";
    let (syms, _) = symbols_of(&m7_vec(name));
    let card = ok_vec(name, Network::Main);
    let h = parse_bits(THREE_SEAT_H);
    assert_eq!(card.header_bit_len, h.len());
    let bits = symbols_to_bits(&syms);
    assert_eq!(&bits[..59], &h[..]);
    // P starts after the 1-bit header pad (59 → 60) and is 60 bits.
    assert_eq!(card.payload.p.bit_len(), 60);
    let p = &bits[60..120];
    assert_eq!(bits_text(p), card.payload.p.to_bit_string());
    let mut pre = b"mr1/card".to_vec();
    pre.extend(59u32.to_be_bytes());
    let mut hp = h.clone();
    hp.extend(uint_bits(60, 32));
    hp.extend_from_slice(p);
    assert_eq!(hp.len(), 151);
    pre.extend(pack(&hp)); // 151 bits → 19 bytes, a 1-bit pad
    assert_eq!(pre.len(), 12 + 19);
    let want = Sha256::digest(&pre);
    assert_eq!(card.digest().as_bytes()[..], want[..8]);
    assert_eq!(card.digest().to_hex().len(), 16);
    assert_eq!(card.digest().to_string(), card.digest().to_hex());
    assert!(
        card.digest()
            .to_hex()
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );

    // The digest covers every card field: each vector's differs.
    let mut seen = BTreeSet::new();
    for v in c7::vectors() {
        let (s, f) = symbols_of(&v);
        if let Ok(c) = decode_syms(&s, f, v.networks[0]) {
            assert_matches_oracle(v.name, &s, &c);
            seen.insert((c.digest(), matches!(v.input, CardInput::Chunks(_))));
        }
    }
    assert!(seen.len() >= 8, "{}", seen.len());

    // Independent of the physical form: the chunked form of the same content
    // (M8's framing: 2 chunks, the zero bits to a byte after P) has the same
    // digest (and set id).
    let single = ok_vec(name, Network::Main);
    let chunked = ok_vec("m7_id_vec_chunked_form", Network::Main);
    assert_eq!(single.payload.pad_bits, 0);
    let lh = single.header_bit_len;
    let total = single.payload.p.bit_len();
    assert_eq!(
        chunked.payload.pad_bits,
        (8 - (lh.div_ceil(5) * 5 + total) % 8) % 8
    );
    assert_eq!(single.digest(), chunked.digest());
    assert_eq!(single.set_id(), chunked.set_id());
}

#[test]
fn m7_id_msb_first_packing() {
    // Spec §3 "Bit packing": "the first bit of the string goes into the most
    // significant bit of its byte". The three-seat card's preimages, by
    // hand.
    let card = ok_vec("m7_id_vec_three_seat_round0", Network::Main);
    let hb = card.header.encode(&CardRows).unwrap();
    let dp = identity::digest_preimage(&hb, &card.payload.p).unwrap();
    assert_eq!(&dp[..8], b"mr1/card");
    assert_eq!(&dp[8..12], &[0, 0, 0, 59]);
    // H = 00001000 00010100 00100000 10000000 …: bit 0 of H is the MSB of
    // byte 12, so the version's 1 at H bit 4 is 0x08 of byte 12, and the
    // card flags' 1 at H bit 11 (the path convention) is 0x10 of byte 13.
    assert_eq!(
        &dp[12..19],
        &[
            0b0000_1000,
            0b0001_0100,
            0b0010_0000,
            0b1000_0000,
            0b1111_0101,
            0b0111_1011,
            0b0011_0010,
        ]
    );
    // H is 59 bits: its last 3 (000) open byte 19, then u32be(total_bits) =
    // 60, then P, with no pad between them.
    let p = card.payload.p.to_bits();
    let mut tail = vec![false; 3];
    tail.extend(uint_bits(60, 32));
    tail.extend_from_slice(&p);
    assert_eq!(&dp[19..], &pack(&tail)[..]);
    // 59 + 32 + 60 = 151 bits, a 1-bit pad.
    assert_eq!(dp.len(), 12 + 19);

    // The set id's preimage: H' differs in seat = letter only (byte 1 is
    // 00010000), then u16be(60) and P.
    let sp = identity::set_id_preimage(&card.header, &CardRows, &card.payload.p).unwrap();
    assert_eq!(
        &sp[..7],
        &[
            0b0000_1000,
            0b0001_0000,
            0b0010_0000,
            0b1000_0000,
            0b1111_0101,
            0b0111_1011,
            0b0011_0010,
        ]
    );
    let mut tail = vec![false; 3];
    tail.extend(uint_bits(60, 16));
    tail.extend_from_slice(&p);
    assert_eq!(&sp[7..], &pack(&tail)[..]);
    // 59 + 16 + 60 = 135 bits: 17 bytes, a 1-bit pad.
    assert_eq!(sp.len(), 17);

    // Every card's preimages are the MSB-first packing of the oracle's bits.
    for v in c7::vectors() {
        let (s, f) = symbols_of(&v);
        if let Ok(c) = decode_syms(&s, f, v.networks[0]) {
            assert_matches_oracle(v.name, &s, &c);
        }
    }
}

// ---- the set id --------------------------------------------------------------

#[test]
fn m7_id_setid_preimage() {
    // Spec §3 "Identity": the header re-encoded with the horizon, own-wallet,
    // bundle-list and seat-letter flags cleared and those fields (with m and
    // the seat map) omitted, then u16be(total_bits) ‖ P, zero-padded.
    let card = ok_vec("m7_id_vec_three_seat_round0", Network::Main);
    let sf = card.header.encode_set_id_form(&CardRows).unwrap();
    assert_eq!(sf.to_bit_string(), bits_text(&parse_bits(THREE_SEAT_H_SET)));
    // P is the carried payload, path-less under the convention: not P⁺.
    let pp = card.payload.p_plus.as_ref().unwrap();
    assert_ne!(pp.bit_len(), card.payload.p.bit_len());
    let mut want = parse_bits(THREE_SEAT_H_SET);
    want.extend(uint_bits(60, 16));
    want.extend(card.payload.p.to_bits());
    assert_eq!(
        hex(&identity::set_id_preimage(&card.header, &CardRows, &card.payload.p).unwrap()),
        hex(&pack(&want))
    );

    // Every field the set id omits, alone and together: the set-id header
    // bits are the base card's.
    let (hc, pc) = c7::owner_heir_classic();
    let base = hc.encode_set_id_form(&CardRows).unwrap();
    let full = hc.encode(&CardRows).unwrap();
    // H' is H with card flag 7 (seat = letter) cleared (the base card has
    // none of the others).
    let mut h_bits: Vec<bool> = (0..full.bit_len())
        .map(|i| full.bit(i) == Some(true))
        .collect();
    h_bits[6 + 7] = false;
    assert_eq!(base.to_bit_string(), bits_text(&h_bits));
    let (ho, po) = c7::owner_heir_outside_fields();
    let mut variants: Vec<Header> = vec![ho];
    let mut h1 = hc.clone();
    h1.horizon = Some(31);
    variants.push(h1);
    let mut h2 = hc.clone();
    let mut marks = vec![OwnMark::Unmarked; 16];
    marks[15] = OwnMark::Marked {
        open_consent: false,
    };
    h2.own_wallet = Some(marks);
    variants.push(h2);
    let mut h3 = hc.clone();
    h3.seat_map = SeatMap::Written(vec![3, 9]);
    variants.push(h3);
    let mut h4 = hc.clone();
    h4.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: 0xdead_beef,
    }]);
    variants.push(h4);
    assert_eq!(po, pc);
    for h in &variants {
        assert_eq!(
            h.encode_set_id_form(&CardRows).unwrap().to_bit_string(),
            base.to_bit_string(),
            "{h:?}"
        );
        let (syms, c) = card_of(h, &pc, T);
        let o = assert_matches_oracle("variant", &syms, &c);
        assert_eq!(bits_text(&o.h_set), base.to_bit_string());
    }

    // The bundle list stays out so that two cards can name each other.
    let a = ok_vec("m7_id_vec_mutual_a", Network::Main);
    let b = ok_vec("m7_id_vec_mutual_b", Network::Main);
    let r0 = ok_vec("m7_id_vec_three_seat_round0", Network::Main);
    let r2 = ok_vec("m7_id_vec_three_seat_round2", Network::Main);
    assert_eq!(a.set_id(), r0.set_id());
    assert_eq!(b.set_id(), r2.set_id());
    assert_eq!(
        a.header.bundle,
        Some(vec![BundleEntry::Card {
            set_id_prefix: b.set_id().prefix32()
        }])
    );
    assert_eq!(
        b.header.bundle,
        Some(vec![BundleEntry::Card {
            set_id_prefix: a.set_id().prefix32()
        }])
    );

    // The committed vectors record the preimage and header bits the oracle
    // gives.
    for name in [
        "m7_id_vec_three_seat_round0",
        "m7_id_vec_setid_excludes_fields",
        "m7_id_vec_flag_clear",
        "m7_id_vec_mutual_a",
    ] {
        let (_, j) = vector(name, "m7_id_setid_preimage");
        let (syms, _) = symbols_of(&m7_vec(name));
        let net = m7_vec(name).networks[0];
        let c = ok_vec(name, net);
        let o = oracle_of(&syms, &c);
        let id = &j["decode"][net.as_str()]["identity"];
        assert_eq!(id["set_id_header_bits"], bits_text(&o.h_set), "{name}");
        assert_eq!(id["set_id_preimage"], hex(&o.set_id_preimage), "{name}");
        assert_eq!(id["set_id"], hex(&o.set_id), "{name}");
    }
}

#[test]
fn m7_id_setid_hash() {
    // Normative since the owner closed §9 Q1 (spec PR 28): SHA-256("mr1/set"
    // ‖ preimage), the first 8 bytes, 64 bits; no longer registered as
    // provisional.
    assert_eq!(SET_ID_HASH, SetIdHash::PrefixedSha256);
    assert_eq!(SET_ID_TAG, b"mr1/set");
    const _: () = assert!(SET_ID_BYTES * 8 == 64);
    for name in ["SET_ID_HASH", "SET_ID_TAG", "SET_ID_BYTES"] {
        assert!(
            layout::PROVISIONAL.iter().all(|p| !p.name.ends_with(name)),
            "{name} is normative"
        );
    }
    // The tag separates the set id from the digest's domain.
    assert_ne!(SET_ID_TAG, CARD_DIGEST_TAG.as_slice());

    let mut ids = BTreeSet::new();
    for v in c7::vectors() {
        let (s, f) = symbols_of(&v);
        let Ok(c) = decode_syms(&s, f, v.networks[0]) else {
            continue;
        };
        let pre = identity::set_id_preimage(&c.header, &CardRows, &c.payload.p).unwrap();
        let mut h = Sha256::new();
        h.update(SET_ID_TAG);
        h.update(&pre);
        let full = h.finalize();
        assert_eq!(
            c.set_id().as_bytes()[..],
            full[..SET_ID_BYTES],
            "{}",
            v.name
        );
        assert_eq!(c.set_id().as_bytes().len(), SET_ID_BYTES);
        assert_eq!(c.set_id().to_hex().len(), 2 * SET_ID_BYTES);
        assert_eq!(
            c.set_id().prefix32(),
            u32::from_be_bytes(full[..4].try_into().unwrap())
        );
        // The set id is not the digest.
        assert_ne!(c.set_id().as_bytes()[..], c.digest().as_bytes()[..]);
        ids.insert(c.set_id());
    }
    // round 0, round 2, round 16, owner-heir, flag clear.
    assert!(ids.len() >= 5, "{}", ids.len());
}

#[test]
fn m7_id_rounds_in_setid() {
    // Spec §3: "The path-convention flag and the rounds field **stay in**
    // the set id's header … so a set moved to new rounds gets a new set id".
    let (h0, p0) = c7::three_seat(None);
    let (h2, p2) = c7::three_seat(Some(&SEAT1_ROUND2));
    let (h16, p16) = c7::three_seat(Some(&SEAT1_ROUND16));
    // The carried P is the same: only the header's rounds field differs.
    assert_eq!(p0, p2);
    assert_eq!(p0, p16);
    let mut ids = BTreeSet::new();
    for (h, p) in [(&h0, &p0), (&h2, &p2), (&h16, &p16)] {
        let (syms, c) = card_of(h, p, T);
        let o = assert_matches_oracle("rounds", &syms, &c);
        // The rounds field is in H' (the scan omits nothing on these cards).
        assert!(o.scan.omitted.is_empty());
        assert_eq!(o.h_set.len(), o.h.len());
        // So is the path-convention flag.
        assert!(o.h_set[o.scan.flags_at + m7_common::PATH_CONVENTION_FLAG]);
        ids.insert(c.set_id());
    }
    assert_eq!(ids.len(), 3);
    // Every round of one seat gives its own set id.
    let mut per_round = BTreeSet::new();
    for r in 1..=40u32 {
        let rr = [mr_codec::header::SeatRound { seat: 2, round: r }];
        let (h, p) = c7::three_seat(Some(&rr));
        per_round.insert(identity::set_id(&h, &CardRows, &p).unwrap());
    }
    assert_eq!(per_round.len(), 40);
    // The path-convention flag stays in: clear on the flag-clear card.
    let (syms, c) = {
        let v = m7_vec("m7_id_vec_flag_clear");
        let (s, _) = symbols_of(&v);
        let c = decode_syms(&s, PayloadForm::Single, T).unwrap();
        (s, c)
    };
    let o = assert_matches_oracle("flag clear", &syms, &c);
    assert!(!o.h_set[o.scan.flags_at + m7_common::PATH_CONVENTION_FLAG]);
    // Flipping only that bit of the oracle's preimage changes the id.
    let mut flipped = o.h_set.clone();
    flipped[o.scan.flags_at + m7_common::PATH_CONVENTION_FLAG] = true;
    assert_ne!(m7_common::set_id_of(&flipped, &o.p).1, o.set_id);
}

#[test]
fn m7_id_setid_excludes_fields() {
    // Spec §3: "Two cards can share one set id and differ in the fields
    // outside it (seat map, horizon, own-wallet field, bundle list)"; only
    // the digest tells them apart.
    let a = ok_vec("m7_id_vec_digest_lh_mod5", Network::Main);
    let b = ok_vec("m7_id_vec_setid_excludes_fields", Network::Main);
    assert_eq!(a.set_id(), b.set_id());
    assert_ne!(a.digest(), b.digest());
    assert!(a.header.horizon.is_none() && b.header.horizon == Some(25));
    assert!(a.header.own_wallet.is_none() && b.header.own_wallet.is_some());
    assert_eq!(a.header.seat_map, SeatMap::Identity);
    assert_eq!(b.header.seat_map, SeatMap::Written(vec![1, 0]));
    assert!(a.header.bundle.is_none() && b.header.bundle.is_some());

    // Each field alone.
    let (hc, pc) = c7::owner_heir_classic();
    let (_, base) = card_of(&hc, &pc, T);
    let mut digests = BTreeSet::from([base.digest()]);
    let variants: Vec<Header> = vec![
        Header {
            horizon: Some(11),
            ..hc.clone()
        },
        Header {
            own_wallet: Some({
                let mut m = vec![OwnMark::Unmarked; 16];
                m[3] = OwnMark::Marked {
                    open_consent: false,
                };
                m
            }),
            ..hc.clone()
        },
        Header {
            seat_map: SeatMap::Written(vec![0, 0]),
            ..hc.clone()
        },
        Header {
            bundle: Some(vec![BundleEntry::Account {
                seed: AccountSeed::Letter {
                    letter: 2,
                    child: None,
                },
                purpose: Purpose::Bip86,
                account: 7,
            }]),
            ..hc.clone()
        },
    ];
    for h in &variants {
        let (syms, c) = card_of(h, &pc, T);
        assert_matches_oracle("variant", &syms, &c);
        assert_eq!(c.set_id(), base.set_id(), "{h:?}");
        assert!(digests.insert(c.digest()), "{h:?}");
    }

    // The committed vectors agree.
    let (q, ja) = vector("m7_id_vec_digest_lh_mod5", "m7_id_digest");
    let (_, jb) = vector(
        "m7_id_vec_setid_excludes_fields",
        "m7_id_setid_excludes_fields",
    );
    assert!(q.is_empty(), "{q:?}");
    for net in ["main", "signet"] {
        let ia = &ja["decode"][net]["identity"];
        let ib = &jb["decode"][net]["identity"];
        assert_eq!(ia["set_id"], ib["set_id"]);
        assert_ne!(ia["digest"], ib["digest"]);
    }
}

// ---- network independence and the spec's vectors ----------------------------

#[test]
fn m7_id_network_independent() {
    // Spec §3: "P⁺ depends on the network; the card does not: a mainnet and
    // a signet card with the same content are the same bytes, with one set
    // id and one digest, and give different keys."
    let (h0, p0) = c7::three_seat(None);
    let d = keyless(mr_codec::corpus_m6::SORTED3);
    // The writer's bytes are the same whichever network's P⁺ it is given.
    let per_net: Vec<String> = ALL_NETWORKS
        .iter()
        .map(|&n| encode_card(&h0, &conv(&d, None, n), n).unwrap())
        .collect();
    assert!(per_net.windows(2).all(|w| w[0] == w[1]));
    assert_eq!(per_net[0], c7::string(&h0, &p0));

    for name in [
        "m7_id_vec_three_seat_round0",
        "m7_id_vec_three_seat_round2",
        "m7_id_vec_flag_clear",
    ] {
        let (syms, form) = symbols_of(&m7_vec(name));
        let cards: Vec<Card> = ALL_NETWORKS
            .iter()
            .map(|&n| decode_syms(&syms, form, n).unwrap())
            .collect();
        for c in &cards {
            assert_matches_oracle(name, &syms, c);
            assert_eq!(c.set_id(), cards[0].set_id(), "{name}");
            assert_eq!(c.digest(), cards[0].digest(), "{name}");
            assert_eq!(c.payload.p, cards[0].payload.p, "{name}");
        }
        if name != "m7_id_vec_flag_clear" {
            // Different keys: P⁺, the (0, 0) policy id and md1 differ
            // between mainnet (coin 0) and signet (coin 1).
            let (main, signet) = (&cards[0], &cards[1]);
            assert_ne!(main.payload.p_plus, signet.payload.p_plus, "{name}");
            let pid = |c: &Card| md_codec::compute_wallet_policy_id(c.descriptor()).unwrap();
            assert_ne!(pid(main), pid(signet), "{name}");
            assert_ne!(
                main.md1_00().unwrap().strings,
                signet.md1_00().unwrap().strings
            );
        }
    }
    let (_, j) = vector("m7_id_vec_flag_clear", "m7_id_network_independent");
    let ids: BTreeSet<String> = ["main", "signet", "testnet", "regtest"]
        .iter()
        .map(|n| j["decode"][n]["identity"].to_string())
        .collect();
    assert_eq!(ids.len(), 1, "{ids:?}");
}

#[test]
fn m7_id_vec_three_seat_rounds() {
    // Spec §3: "a three-seat card at round 0, and with seat 1 at round 2,
    // each with its P⁺, (0, 0) md1 card and policy id on mainnet and on
    // signet, and one set id and digest for both networks".
    let mut set_ids = BTreeSet::new();
    for (name, seat1) in [
        ("m7_id_vec_three_seat_round0", 1u32),
        ("m7_id_vec_three_seat_round2", 65),
    ] {
        let (q, j) = vector(name, "m7_id_vec_three_seat_rounds");
        assert!(q.is_empty(), "{name}: {q:?}");
        let (syms, _) = symbols_of(&m7_vec(name));
        let main = &j["decode"]["main"];
        let signet = &j["decode"]["signet"];
        assert_eq!(main["ok"], true, "{name}");
        assert_eq!(signet["ok"], true, "{name}");
        // One set id and digest, as the oracle computes them.
        assert_eq!(main["identity"], signet["identity"], "{name}");
        let c = ok_vec(name, Network::Main);
        let o = oracle_of(&syms, &c);
        assert_eq!(main["identity"]["set_id"], hex(&o.set_id));
        assert_eq!(main["identity"]["digest"], hex(&o.digest));
        // Different P⁺, (0, 0) md1 and policy id.
        for k in ["p_plus_bits", "md1_00", "policy_id_00"] {
            assert_ne!(main[k], signet[k], "{name}: {k}");
        }
        // Seat 1's path: m/Pr'/coin'/(32·r + 1)'.
        let pr = layout::PURPOSE_NUMBER;
        assert_eq!(main["paths"][1], format!("m/{pr}'/0'/{seat1}'"));
        assert_eq!(signet["paths"][1], format!("m/{pr}'/1'/{seat1}'"));
        set_ids.insert(main["identity"]["set_id"].to_string());
    }
    assert_eq!(set_ids.len(), 2);
}

#[test]
fn m7_id_vec_digest_lh_mod5() {
    // Spec §3: "a header whose Lh ≡ 1 (mod 5), so its alignment pad is 4
    // bits and is excluded".
    let name = "m7_id_vec_digest_lh_mod5";
    let (q, j) = vector(name, "m7_id_vec_digest_lh_mod5");
    assert!(q.is_empty(), "{q:?}");
    let id = &j["decode"]["main"]["identity"];
    // 6 (version and chunk flag) + 8 + 6 (the card and shape flags, spec §3
    // *Shapes*) + 15 (the varint of 2,016) + 5 + 5 + 2 (preset classic) + 27
    // (the purpose number, spec PR 35) + 5 (rounds count) + 5 (seat) + 7
    // (the varint of round 4).
    assert_eq!(id["lh"], 91);
    assert_eq!(id["lh_mod_5"], 1);
    assert_eq!(id["header_pad_bits"], 4);
    let (syms, _) = symbols_of(&m7_vec(name));
    let c = ok_vec(name, Network::Main);
    let o = assert_matches_oracle(name, &syms, &c);
    assert_eq!(o.h.len(), 91);
    assert_eq!(o.h_pad, vec![false; 4]);
    // With the pad left in, the digest would differ.
    let mut padded = o.h.clone();
    padded.extend(&o.h_pad);
    let wrong = m7_common::digest_of(&padded, &o.p).1;
    assert_ne!(wrong, o.digest);
    assert_eq!(id["digest"], hex(&o.digest));
    assert_eq!(id["digest_preimage"], hex(&o.digest_preimage));
}

#[test]
fn m7_id_vec_digest_pad_empty() {
    // Spec §3: "a card whose Lh + `total_bits` ≡ 0 (mod 8), so pad is empty".
    let name = "m7_id_vec_digest_pad_empty";
    let (_, j) = vector(name, "m7_id_vec_digest_pad_empty");
    let id = &j["decode"]["main"]["identity"];
    // The first round of seat 1 that gives it (the writer searches): H has
    // 76 bits and P 60, 136 = 17 × 8.
    assert_eq!(id["lh"], 76);
    assert_eq!(id["total_bits"], 60);
    assert_eq!(id["digest_pad_bits"], 0);
    let (syms, _) = symbols_of(&m7_vec(name));
    let c = ok_vec(name, Network::Main);
    let o = assert_matches_oracle(name, &syms, &c);
    assert_eq!((o.h.len() + o.p.len()) % 8, 0);
    // 12 bytes of tag and Lh, then exactly (76 + 32 + 60) / 8 = 21 bytes.
    assert_eq!(o.digest_preimage.len(), 12 + 21);
    let hb = c.header.encode(&CardRows).unwrap();
    assert_eq!(
        identity::digest_preimage(&hb, &c.payload.p).unwrap().len(),
        33
    );
    assert_eq!(id["digest"], hex(&o.digest));
}

// ---- the bundle self-reference --------------------------------------------------

#[test]
fn m7_id_bundle_self_ref_refused() {
    // Spec §3 (D): "a kind-0 entry equal to the card's own set id prefix" is
    // refused.
    let (h0, p0) = c7::three_seat(None);
    let own = identity::set_id(&h0, &CardRows, &p0).unwrap();
    // The oracle's prefix is the same.
    let (s0, c0) = card_of(&h0, &p0, T);
    let o = assert_matches_oracle("round0", &s0, &c0);
    assert_eq!(
        own.prefix32(),
        u32::from_be_bytes(o.set_id[..4].try_into().unwrap())
    );

    let name = "m7_id_vec_bundle_self_ref_refused";
    let (q, j) = vector(name, "m7_id_bundle_self_ref_refused");
    assert!(q.is_empty(), "{q:?}");
    let want = Error::BundleSelfReference {
        index: 1,
        prefix: own.prefix32(),
    }
    .to_string();
    for net in ALL_NETWORKS {
        let e = decode_vec(name, *net).unwrap_err();
        assert!(
            matches!(e, Error::BundleSelfReference { index: 1, prefix } if prefix == own.prefix32()),
            "{e:?}"
        );
    }
    for net in ["main", "signet"] {
        assert_eq!(j["decode"][net]["ok"], false);
        assert_eq!(j["decode"][net]["refusal"], want);
    }
    assert_eq!(
        want,
        format!(
            "bundle entry 1 names this card's own set id (prefix {:08x}): a card cannot list itself",
            own.prefix32()
        )
    );

    // Alone, as the first entry, and given in any position: the writer sorts
    // the list (RA, spec 5a12acd "Entry order"), so the kind-0 entry is
    // always written first and named as entry 0.
    for pos in 0..3 {
        let mut entries = vec![
            BundleEntry::Md1 {
                policy_id_prefix: 7,
            },
            BundleEntry::Account {
                seed: AccountSeed::Held,
                purpose: Purpose::Bip84,
                account: 0,
            },
        ];
        entries.insert(
            pos,
            BundleEntry::Card {
                set_id_prefix: own.prefix32(),
            },
        );
        let mut h = h0.clone();
        h.bundle = Some(entries);
        let e = decode_string(&c7::string(&h, &p0), T).unwrap_err();
        assert!(
            matches!(e, Error::BundleSelfReference { index: 0, .. }),
            "{e:?}"
        );
        // The writer refuses what decode refuses.
        assert!(encode_card(&h, &conv(&keyless(c6::SORTED3), None, T), T).is_err());
    }
    // A kind-0 entry one bit off its own prefix names another card: decoded.
    let mut h = h0.clone();
    h.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: own.prefix32() ^ 1,
    }]);
    assert!(decode_string(&c7::string(&h, &p0), T).is_ok());
    // A kind-1 entry equal to the prefix is an md1 policy id: not refused.
    let mut h = h0.clone();
    h.bundle = Some(vec![BundleEntry::Md1 {
        policy_id_prefix: own.prefix32(),
    }]);
    assert!(decode_string(&c7::string(&h, &p0), T).is_ok());
    // The mutual vectors decode.
    for name in ["m7_id_vec_mutual_a", "m7_id_vec_mutual_b"] {
        let (_, j) = vector(name, "m7_id_bundle_self_ref_refused");
        assert_eq!(j["decode"]["main"]["ok"], true, "{name}");
    }

    // The refusal order (errata E20, E24): the payload (step 2) before the
    // self-reference (step 3), the self-reference before U against the walk
    // (step 4).
    let (_, j) = vector(
        "m7_id_vec_bundle_self_ref_order_payload",
        "m7_id_bundle_self_ref_refused",
    );
    assert_eq!(
        j["decode"]["main"]["refusal"],
        Error::UnknownTlv(0x05).to_string()
    );
    // It does carry a self-reference: its entry is the set id over its own
    // header and P (M7 review n1).
    {
        let v = m7_vec("m7_id_vec_bundle_self_ref_order_payload");
        let CardInput::String(s) = &v.input else {
            panic!()
        };
        let syms = codex32::unwrap(s).unwrap();
        let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
        let run = mr_codec::card::BitRun::from_symbols(&syms[hd.symbols..]).unwrap();
        // P: the carried payload, rebuilt to P⁺, which md-codec refuses for
        // its unknown field. Read past that field, the known part is
        // re-serialised path-less and the field appended again by hand (no
        // md-codec writer writes it).
        let pp = mr_codec::card::rebuild_pplus(&run, hd.header.rounds.as_deref(), T).unwrap();
        assert_eq!(
            md_codec::decode_payload(pp.bytes(), pp.bit_len()).unwrap_err(),
            md_codec::Error::UnknownTlv { tag: 0x05 }
        );
        let mut opts = md_codec::DecodeOpts::default();
        opts.allow_unknown_fields = true;
        let mut dd = md_codec::decode_payload_with_opts(pp.bytes(), pp.bit_len(), opts).unwrap();
        let unknown = std::mem::take(&mut dd.tlv.unknown);
        let [(tag, field, field_bits)] = unknown.as_slice() else {
            panic!("one unknown field: {unknown:?}")
        };
        let mut p = mr_codec::card::carried_bits(&dd, true).unwrap().to_bits();
        p.extend(uint_bits(u64::from(*tag), 5));
        let mut w = md_codec::bitstream::BitWriter::new();
        md_codec::varint::write_varint(&mut w, *field_bits as u32).unwrap();
        let n = w.bit_len();
        p.extend(BitRun::new(&w.into_bytes(), n).unwrap().to_bits());
        p.extend(BitRun::new(field, *field_bits).unwrap().to_bits());
        // The card carries exactly P, then its zero pad.
        assert_eq!(run.to_bits()[..p.len()], p[..]);
        assert!(run.to_bits()[p.len()..].iter().all(|&b| !b));
        let p = BitRun::from_bits(&p);
        let o = oracle(&syms, p.bit_len());
        let own = u32::from_be_bytes(o.set_id[..4].try_into().unwrap());
        assert_eq!(
            hd.header.bundle,
            Some(vec![BundleEntry::Card { set_id_prefix: own }])
        );
        assert_eq!(
            identity::set_id(&hd.header, &CardRows, &p)
                .unwrap()
                .prefix32(),
            own
        );
    }
    // Both refusals in step 3: the self-reference before the same-letter
    // paths (errata E24; M7 review Minor-1).
    let (_, j) = vector(
        "m7_id_vec_bundle_self_ref_order_seat_paths",
        "m7_id_bundle_self_ref_refused",
    );
    let r = j["decode"]["testnet"]["refusal"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        r.starts_with("bundle entry 0 names this card's own set id"),
        "{r}"
    );
    {
        let (h, p) = c7::self_ref_seat_paths();
        let e = decode_string(&c7::string(&h, &p), T).unwrap_err();
        assert!(
            matches!(e, Error::BundleSelfReference { index: 0, .. }),
            "{e:?}"
        );
        // Without the self-reference, the same-letter paths refuse it.
        let mut h2 = h.clone();
        h2.bundle = None;
        let e = decode_string(&c7::string(&h2, &p), T).unwrap_err();
        assert!(
            matches!(
                e,
                Error::SameLetterPaths {
                    a: 0,
                    b: 1,
                    letter: 0
                }
            ),
            "{e:?}"
        );
    }
    let (_, j) = vector(
        "m7_id_vec_bundle_self_ref_order_u",
        "m7_id_bundle_self_ref_refused",
    );
    let r = j["decode"]["main"]["refusal"].as_str().unwrap().to_owned();
    assert!(
        r.starts_with("bundle entry 0 names this card's own set id"),
        "{r}"
    );
    // Each vector also fails its other step: without the self-reference,
    // the U card is refused for its U, and the TLV card still for its TLV.
    let v = m7_vec("m7_id_vec_bundle_self_ref_order_u");
    let CardInput::String(s) = &v.input else {
        panic!()
    };
    let c = decode_string(s, T);
    assert!(c.is_err());
    let syms = codex32::unwrap(s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    let mut h = hd.header.clone();
    h.bundle = None;
    let e = decode_string(&c7::string(&h, &p0), T).unwrap_err();
    assert!(matches!(e, Error::UnitCountMismatch { .. }), "{e:?}");
}

// ---- the corpus and the sweep -----------------------------------------------

#[test]
fn m7_id_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (manifest, files) = corpus_cached();
    let vs = c7::vectors();
    assert!(vs.len() >= 12, "{}", vs.len());
    for v in &vs {
        let e = manifest
            .vectors
            .iter()
            .find(|e| e.name == v.name)
            .unwrap_or_else(|| panic!("{} is not in the manifest", v.name));
        assert!(
            e.trace_rows.iter().all(|r| r.starts_with("m7_")),
            "{}",
            v.name
        );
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
    }
    // Every M7 TRACE row is pinned by at least one vector or test; the V
    // rows by a vector.
    for row in [
        "m7_id_bundle_self_ref_refused",
        "m7_id_network_independent",
        "m7_id_vec_three_seat_rounds",
        "m7_id_vec_digest_lh_mod5",
        "m7_id_vec_digest_pad_empty",
    ] {
        assert!(
            vs.iter().any(|v| v.trace_rows.contains(&row)),
            "no vector traces to {row}"
        );
    }
}

#[test]
fn m7_id_oracle_sweep() {
    // Every decodable card of the M6 and M7 families, on every network it is
    // decoded on: the ids equal the oracle's, and the invariants hold.
    let mut checked = 0;
    let mut lh_mod5 = BTreeSet::new();
    let mut pads = BTreeSet::new();
    let all: Vec<CardVector> = c6::vectors().into_iter().chain(c7::vectors()).collect();
    for v in &all {
        let (syms, form) = symbols_of(v);
        for &net in v.networks {
            let Ok(c) = decode_syms(&syms, form, net) else {
                continue;
            };
            let o = assert_matches_oracle(v.name, &syms, &c);
            // The header pad makes Lh + pad a multiple of 5.
            assert_eq!((o.h.len() + o.h_pad.len()) % 5, 0);
            lh_mod5.insert(o.h.len() % 5);
            pads.insert((8 - (o.h.len() + o.p.len()) % 8) % 8);
            // The set-id header bits never carry the cleared flags.
            for f in m7_common::CLEARED_FLAGS {
                assert!(!o.h_set[o.scan.flags_at + f], "{}", v.name);
            }
            assert_eq!(set_id_header(&o.h, &o.scan), o.h_set);
            checked += 1;
        }
    }
    assert!(checked >= 40, "{checked}");
    assert!(lh_mod5.contains(&1), "{lh_mod5:?}");
    assert!(pads.contains(&0) && pads.len() >= 4, "{pads:?}");
}

// ---- RA re-anchor to spec 5a12acd (plan §3 RA stage A) ---------------------

/// The set id's preimage carries the re-encoded header bits with **no
/// alignment pad and no length prefix**: `u16be(total_bits)` follows them
/// directly, and the whole preimage is one bit string, zero-padded to a byte
/// once at its end (spec §3 "Identity"; E24 folded; Q1).
#[test]
fn m7_id_setid_preimage_no_pad() {
    let mut lens = BTreeSet::new();
    for (h, p) in [
        c7::three_seat(None),
        c7::three_seat(Some(&SEAT1_ROUND2)),
        c7::owner_heir_classic(),
        c7::owner_heir_outside_fields(),
        c7::pad_empty(),
    ] {
        let hs = h.encode_set_id_form(&CardRows).unwrap();
        let hbits: Vec<bool> = (0..hs.bit_len()).map(|i| hs.bit(i) == Some(true)).collect();
        lens.insert(hs.bit_len() % 8);
        // The spec's preimage, written from its text.
        let mut bits = hbits.clone();
        bits.extend(uint_bits(p.bit_len() as u64, 16));
        bits.extend(p.to_bits());
        let want = pack(&bits);
        let got = identity::set_id_preimage(&h, &CardRows, &p).unwrap();
        assert_eq!(hex(&got), hex(&want));
        // Not the padded forms: header padded to a byte or to a symbol, or a
        // length prefix before it.
        if hs.bit_len() % 8 != 0 {
            let mut padded = hbits.clone();
            while padded.len() % 8 != 0 {
                padded.push(false);
            }
            padded.extend(uint_bits(p.bit_len() as u64, 16));
            padded.extend(p.to_bits());
            assert_ne!(hex(&pack(&padded)), hex(&got));
        }
        let mut prefixed = uint_bits(hs.bit_len() as u64, 16);
        prefixed.extend(&bits);
        assert_ne!(hex(&pack(&prefixed)), hex(&got));
        // The preimage is exactly ⌈(Lh' + 16 + total_bits) / 8⌉ bytes.
        assert_eq!(got.len(), (hs.bit_len() + 16 + p.bit_len()).div_ceil(8));
    }
    assert!(
        lens.iter().any(|&l| l != 0),
        "some header is not byte-aligned: {lens:?}"
    );
}
