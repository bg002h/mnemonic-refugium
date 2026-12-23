//! Spec PR 35 (owner, 2026-10-05: "the purpose number on the card", the
//! number 270028): at the library.
//!
//! A card with the path-convention flag carries its purpose number, an md1
//! LP4-ext varint (minimal, as every header varint), after the bundle list
//! and before the rounds field, with no flag of its own (spec §3 *Purpose
//! number on the card*). Version 0 writes 270028, 27 bits in the extension
//! form (4 + 4 + 14 + 5), and a decoder refuses any other value. P⁺ is
//! rebuilt at the card's number. §9 Q35 is closed: `Pr` is no longer a
//! placeholder, so its constant is normative and no vector carries a `Q35`
//! tag. The mainnet gate (`MainnetUntilPr`) and the refusal of a card read
//! with no `--network` (`NetworkNotGiven`) are retired (§7 `--network`).

use md_codec::bitstream::BitWriter;
use mr_codec::Network;
use mr_codec::card::{self, BitRun};
use mr_codec::corpus_m6::{SORTED3, conv, header, keyless, none};
use mr_codec::header::{self as hdr, BundleEntry, Header, SeatRound};
use mr_codec::rows::CardRows;

/// The 27 bits of md-codec's `write_varint(v)`.
fn varint_bits(v: u32) -> Vec<bool> {
    let mut w = BitWriter::new();
    md_codec::varint::write_varint(&mut w, v).expect("fits");
    let n = w.bit_len();
    BitRun::new(&w.into_bytes(), n).expect("run").to_bits()
}

/// The three-seat sortedmulti header on the convention, nothing optional.
fn conv_header() -> (Header, md_codec::Descriptor) {
    let d = keyless(SORTED3);
    let (t, s) = none();
    (header(&d, mr_codec::eval::EpochAxis::none(), t, s, true), d)
}

fn bits_of(h: &Header) -> Vec<bool> {
    let hb = h.encode(&CardRows).expect("encodes");
    (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect()
}

/// The convention header with its last 27 bits (the purpose number, last
/// when there is no rounds field) replaced by `field`, as symbols padded
/// with zeros.
fn with_field(field: &[bool]) -> Vec<u8> {
    let (h, _) = conv_header();
    let mut b = bits_of(&h);
    b.truncate(b.len() - 27);
    b.extend_from_slice(field);
    BitRun::from_bits(&b).to_symbols()
}

/// Spec §3: Pr is the card's purpose number, 270028 in every release of
/// version 0; §9 Q35 is closed, so nothing is registered as provisional, and
/// every rebuilt path's first component is 270028'.
#[test]
fn pr35_layout_purpose_number_270028() {
    assert_eq!(mr_codec::layout::PURPOSE_NUMBER, 270_028);
    assert!(
        mr_codec::layout::PROVISIONAL.is_empty(),
        "no provisional item is registered once Q35 is closed"
    );
    for (net, coin) in [(Network::Main, 0), (Network::Signet, 1)] {
        let p = card::convention_path(2, 1, net).expect("path");
        assert_eq!(card::path_text(&p), format!("m/270028'/{coin}'/34'"));
    }
    // 270028 needs 19 bits: the varint's extension form, 4 + 4 + 14 + 5.
    assert_eq!(varint_bits(270_028).len(), 27);
}

/// Spec §3 *Purpose number on the card*: present iff the path-convention
/// flag is set, after the bundle list and before the rounds field, 27 bits;
/// it stays in the set id's header form; it decodes back.
#[test]
fn pr35_header_purpose_number_field() {
    let (h, _) = conv_header();
    let mut clear = h.clone();
    clear.path_convention = false;
    let (b, bc) = (bits_of(&h), bits_of(&clear));
    assert_eq!(b.len(), bc.len() + 27, "the field is 27 bits");
    assert_eq!(b[b.len() - 27..], varint_bits(270_028)[..]);
    assert_eq!(h.purpose_number(), Some(270_028));
    assert_eq!(clear.purpose_number(), None);
    // After the bundle list, before the rounds field.
    let mut hr = h.clone();
    hr.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: 0x3f2a_0000,
    }]);
    let mut hr_rounds = hr.clone();
    hr_rounds.rounds = Some(vec![SeatRound { seat: 1, round: 2 }]);
    let (with_b, with_r) = (bits_of(&hr), bits_of(&hr_rounds));
    let at = with_b.len() - 27;
    assert_eq!(with_b[at..], varint_bits(270_028)[..]);
    assert_eq!(with_r[at..at + 27], varint_bits(270_028)[..]);
    // The set id's form keeps it (the bundle list is left out there).
    let sid = |h: &Header| h.encode_set_id_form(&CardRows).expect("set id").bit_len();
    assert_eq!(sid(&h), sid(&clear) + 27);
    // It decodes back.
    let syms = BitRun::from_bits(&with_r).to_symbols();
    let dh = hdr::decode(&syms, &CardRows).expect("decodes");
    assert_eq!(dh.header.purpose_number(), Some(270_028));
    assert_eq!(dh.header, hr_rounds.canonical());
}

/// Spec §3: a decoder refuses any value other than 270028, "purpose number
/// <v>: this version's cards carry 270028" (499, the build's old
/// placeholder, and 0).
#[test]
fn pr35_header_purpose_value_refused() {
    for v in [499u32, 0, 270_027, 270_029] {
        let e = hdr::decode(&with_field(&varint_bits(v)), &CardRows).unwrap_err();
        assert_eq!(
            e.to_string(),
            format!(
                "purpose number {v}: this version's cards carry 270028; {}",
                mr_codec::error::PRE_RELEASE_REMINT
            )
        );
    }
}

/// Spec §3 "Canonical bytes (D)": a non-minimal varint of 270028 (the
/// extension form with one leading zero payload bit) is refused.
#[test]
fn pr35_header_purpose_non_minimal_refused() {
    // L = 15, L_high = 6, payload_low (14 bits), payload_high (6 bits, its
    // top bit 0).
    let v = 270_028u32;
    let mut b = vec![true, true, true, true, false, true, true, false];
    for i in (0..14).rev() {
        b.push((v >> i) & 1 == 1);
    }
    for i in (0..6).rev() {
        b.push(((v >> 14) >> i) & 1 == 1);
    }
    let e = hdr::decode(&with_field(&b), &CardRows).unwrap_err();
    assert_eq!(
        e.to_string(),
        format!(
            "the header's purpose number varint is not minimal; {}",
            mr_codec::error::PRE_RELEASE_REMINT
        )
    );
}

/// Spec §3: a card with the flag set that ends inside the purpose number is
/// refused, naming it, with the re-mint sentence (journeys round 6 fix-list
/// items, item 7).
#[test]
fn pr35_header_purpose_truncated_refused() {
    let (h, _) = conv_header();
    let mut b = bits_of(&h);
    b.truncate(b.len() - 27 + 10);
    let e = hdr::decode(&BitRun::from_bits(&b).to_symbols(), &CardRows).unwrap_err();
    assert_eq!(
        e.to_string(),
        format!(
            "the card header ends inside its purpose number field; {}",
            mr_codec::error::PRE_RELEASE_REMINT
        )
    );
}

/// Spec §3 "Rebuilt before md-codec decodes": P⁺ is rebuilt with Pr from the
/// card's purpose number, the coin type from `--network`; one card, one set
/// id and digest on both networks.
#[test]
fn pr35_pplus_rebuilt_at_270028() {
    let (h, d) = conv_header();
    let s = mr_codec::card::encode_card(&h, &conv(&d, None, Network::Signet), Network::Signet)
        .expect("encodes");
    let main = card::decode_string(&s, Network::Main).expect("main");
    let signet = card::decode_string(&s, Network::Signet).expect("signet");
    for (c, coin) in [(&main, 0), (&signet, 1)] {
        let paths: Vec<String> = card::resolved_paths(c.descriptor())
            .expect("paths")
            .iter()
            .map(card::path_text)
            .collect();
        assert_eq!(
            paths,
            (0..3)
                .map(|i| format!("m/270028'/{coin}'/{i}'"))
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(main.set_id(), signet.set_id());
    assert_eq!(main.digest(), signet.digest());
}

/// The corpus vectors of spec §3 *Purpose number on the card*.
fn committed(name: &str) -> serde_json::Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/vectors")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&p).expect(name)).expect("json")
}

/// Spec §3 test vector: a three-seat card at 270028 with its P⁺, on mainnet
/// and signet.
#[test]
fn pr35_vec_purpose_number_card() {
    let j = committed("m6_pay_vec_purpose_number");
    let traces: Vec<String> = serde_json::from_value(j["trace_rows"].clone()).expect("rows");
    assert!(traces.contains(&"pr35_vec_purpose_number_card".to_owned()));
    for (net, coin) in [("main", 0), ("signet", 1)] {
        let r = &j["decode"][net];
        assert_eq!(r["ok"], true, "{net}: {r}");
        assert_eq!(r["header"]["purpose_number"], 270_028);
        assert_eq!(r["paths"][1], format!("m/270028'/{coin}'/1'"));
        assert!(r["p_plus_bits"].is_string());
    }
}

/// Spec §3 test vectors: the same content with 499 or 0 written in the
/// field, a non-minimal varint of 270028, and a card that ends inside the
/// purpose number, each refused.
#[test]
fn pr35_vec_purpose_number_refused() {
    let pre = mr_codec::error::PRE_RELEASE_REMINT;
    for (name, want) in [
        (
            "m6_pay_vec_purpose_499_refused",
            format!("purpose number 499: this version's cards carry 270028; {pre}"),
        ),
        (
            "m6_pay_vec_purpose_0_refused",
            format!("purpose number 0: this version's cards carry 270028; {pre}"),
        ),
        (
            "m6_pay_vec_purpose_non_minimal_refused",
            format!("the header's purpose number varint is not minimal; {pre}"),
        ),
        (
            "m6_pay_vec_purpose_truncated_refused",
            format!("the card header ends inside its purpose number field; {pre}"),
        ),
    ] {
        let j = committed(name);
        let traces: Vec<String> = serde_json::from_value(j["trace_rows"].clone()).expect("rows");
        assert!(
            traces.contains(&"pr35_vec_purpose_number_refused".to_owned()),
            "{name}"
        );
        for net in ["main", "signet"] {
            let r = &j["decode"][net];
            assert_eq!(r["ok"], false, "{name} {net}");
            assert_eq!(r["refusal"], want, "{name} {net}");
        }
    }
}

/// Spec §3 "Cards without the convention": the convention written out is
/// checked at 270028; an md1 at the build's old 499' or at BIP 84's
/// `m/84'/0'/0'` keeps its explicit paths.
#[test]
fn pr35_convention_written_out_at_270028() {
    let d = keyless(SORTED3);
    let at = |pr: u32| {
        let mut x = d.clone();
        x.path_decl = md_codec::PathDecl {
            n: 3,
            paths: md_codec::PathDeclPaths::Divergent(
                (0..3u32)
                    .map(|i| md_codec::OriginPath {
                        components: [pr, 1, i]
                            .iter()
                            .map(|&value| md_codec::PathComponent {
                                hardened: true,
                                value,
                            })
                            .collect(),
                    })
                    .collect(),
            ),
        };
        x
    };
    assert_eq!(
        card::convention_form(&at(270_028)).expect("form"),
        Some((1, vec![0, 0, 0]))
    );
    assert_eq!(card::convention_form(&at(499)).expect("form"), None);
}

/// Spec §9 Q35 closed: no generated vector and nothing in the committed
/// manifest carries a `Q35` tag.
#[test]
fn pr35_no_q35_tags() {
    let (m, _) = mr_codec::corpus::generate().expect("generates");
    assert!(m.vectors.iter().all(|v| v.provisional.is_empty()));
    let committed = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/manifest.json"),
    )
    .expect("manifest");
    assert!(!committed.contains("Q35"));
}

/// Spec §7 `--network` (spec PR 35): a card read with no `--network` is a
/// mainnet read: neither path-convention nor explicit-path cards are
/// refused by the network check.
#[test]
fn pr35_card_network_not_given_reads_mainnet() {
    let (h, d) = conv_header();
    let s = mr_codec::card::encode_card(&h, &conv(&d, None, Network::Main), Network::Main)
        .expect("encodes");
    let c = card::decode_string(&s, Network::Main).expect("decodes");
    assert_eq!(
        mr_codec::network::check_card_network(
            &c,
            Network::Main,
            false,
            mr_codec::plates::Rerun::Bare
        )
        .expect("no refusal"),
        None
    );
}

/// Spec §4, §7 (spec PR 35 build impact (4)): the error texts' example paths
/// are at 270028.
#[test]
fn pr35_error_text_paths_270028() {
    for t in [
        mr_codec::plates::MERGED_RECORDS_HINT,
        mr_codec::plates::STRIPPED_RECORD_HINT,
    ] {
        assert!(
            t.contains("`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`"),
            "{t}"
        );
        assert!(!t.contains("499"), "{t}");
    }
    let k = mr_codec::template::synthetic_key(1, Network::Signet).expect("key");
    assert!(k.contains("/270028'/1'/1']"), "{k}");
}
