//! M6: the embedded payload, P⁺ and the decode checklist (spec §3 "The card",
//! §4 "Admission"; plan M6). One test per TRACE row, under the row's exact
//! name, plus the corpus checks. Cards are built through
//! `mr_codec::corpus_m6`'s builders (a header from `Header::encode`, the
//! carried bits from md-codec's unadmitted encoder); every bit-level claim is
//! checked against an independent construction (md-codec's own readers and
//! writers, or bit surgery on the carried run). Q35: the rebuilt paths use the
//! placeholder `Pr` (`layout::PURPOSE_NUMBER`).

use crate::m8_common;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use md_codec::bitstream::{BitReader, BitWriter};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use md_codec::use_site_path::{Alternative, UseSitePath};
use md_codec::{Descriptor, OriginPath, PathComponent, PathDecl, PathDeclPaths};
use mr_codec::card::{
    self, BitRun, Card, PayloadForm, Warning, carried_bits, convention_path, decode_card_symbols,
    decode_string, encode_card, rebuild_pplus, resolved_paths, template_mixes_timelocks,
};
use mr_codec::corpus::{self, CorpusFile, Manifest};
use mr_codec::corpus_m6::{
    self as c6, CardInput, HEIGHT, HEIGHT_ANCHORED, IDENTITY4, MIXED, MULTI3, NESTED, NO_AXIS,
    OLDER_HEIR, OWNER_HEIR, SORTED3, bip48_paths, conv, header, keyed, keyless, none, raw_card,
    raw_string, rows, splice, with_decl,
};
use mr_codec::eval::{EpochAxis, Evaluator};
use mr_codec::header::{
    AccountSeed, BundleEntry, Child, ChildLength, Purpose, SeatMap, SeatRound, SlotTable,
};
use mr_codec::layout::{PURPOSE_NUMBER, Question};
use mr_codec::rows::{self, CardRows};
use mr_codec::walk::unit_walk;
use mr_codec::{Error, Network};

const T: Network = Network::Testnet;

fn dec(s: &str) -> Result<Card, Error> {
    decode_string(s, T)
}

fn ok(s: &str) -> Card {
    dec(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

/// A chunked card (M8's framing) for header `h` and payload `d`, decoded.
fn chunked_card(h: &mr_codec::header::Header, d: &Descriptor) -> Result<Card, Error> {
    mr_codec::chunked::decode_chunks(&c6::raw_chunks(h, d), T)
}

/// A chunk set, decoded.
fn chunks(cs: &[String]) -> Result<Card, Error> {
    mr_codec::chunked::decode_chunks(cs, T)
}

/// A convention card of `d` (keyless) with `axis` and preset `none`.
fn conv_card(d: &Descriptor, axis: EpochAxis) -> String {
    let (t, s) = none();
    raw_card(&header(d, axis, t, s, true), &conv(d, None, T))
}

/// A convention card of `d` with a rows-form table.
fn conv_rows(d: &Descriptor, axis: EpochAxis, rs: &[&str]) -> String {
    let (t, s) = rows(rs);
    raw_card(&header(d, axis, t, s, true), &conv(d, None, T))
}

/// A flag-clear card of `d` (its own paths) with preset `none`.
fn clear_card(d: &Descriptor, axis: EpochAxis) -> String {
    let (t, s) = none();
    raw_card(&header(d, axis, t, s, false), d)
}

fn hardened(values: &[u32]) -> OriginPath {
    OriginPath {
        components: values
            .iter()
            .map(|&value| PathComponent {
                hardened: true,
                value,
            })
            .collect(),
    }
}

fn paths_text(c: &Card) -> Vec<String> {
    resolved_paths(c.descriptor())
        .unwrap()
        .iter()
        .map(card::path_text)
        .collect()
}

/// The carried run of a single-string card (every bit after the header's
/// pad).
fn carried_run(s: &str) -> BitRun {
    let syms = mr_codec::codex32::unwrap(s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    BitRun::from_symbols(&syms[hd.symbols..]).unwrap()
}

fn corpus_cached() -> &'static (Manifest, Vec<CorpusFile>) {
    static C: OnceLock<(Manifest, Vec<CorpusFile>)> = OnceLock::new();
    C.get_or_init(|| corpus::generate().expect("corpus generates"))
}

/// A corpus vector's manifest entry tags and JSON; it must trace to `row`.
fn vector(name: &str, row: &str) -> (Vec<Question>, serde_json::Value) {
    let (m, files) = corpus_cached();
    let e = m
        .vectors
        .iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no vector {name}"));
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

fn refusal(j: &serde_json::Value, net: &str) -> String {
    assert_eq!(j["decode"][net]["ok"], false, "{j}");
    j["decode"][net]["refusal"].as_str().unwrap().to_owned()
}

fn vec_card(name: &str) -> String {
    c6::vectors()
        .into_iter()
        .find(|v| v.name == name)
        .map(|v| match v.input {
            CardInput::String(s) => s,
            CardInput::Chunks(_) => panic!("{name} is chunked"),
        })
        .unwrap()
}

fn vec_chunks(name: &str) -> Vec<String> {
    c6::vectors()
        .into_iter()
        .find(|v| v.name == name)
        .map(|v| match v.input {
            CardInput::Chunks(s) => s,
            CardInput::String(_) => panic!("{name} is a string"),
        })
        .unwrap()
}

// ---- the carried run and P⁺ ------------------------------------------------

#[test]
fn m6_pay_carried_run_not_md1() {
    // Spec §3: the carried run of a convention card decodes under stock
    // md-codec at the elided canonical origin (the wrong keys) or fails with
    // MissingExplicitOrigin; mr rebuilds P⁺ and decodes that.
    let cases: [(&str, Option<&[u32]>); 5] = [
        ("wpkh(@0)", Some(&[84, 0, 0])),
        ("tr(@0)", Some(&[86, 0, 0])),
        (MULTI3, Some(&[48, 0, 0, 2])),
        ("sh(wsh(sortedmulti(2,@0,@1,@2)))", Some(&[48, 0, 0, 1])),
        (OWNER_HEIR, None),
    ];
    for (text, stock) in cases {
        let d = keyless(text);
        let axis = if text == OWNER_HEIR { HEIGHT } else { NO_AXIS };
        let s = conv_card(&d, axis);
        let run = carried_run(&s);
        let c = ok(&s);
        let n = usize::from(d.n);
        let want: Vec<String> = (0..n)
            .map(|i| format!("m/{PURPOSE_NUMBER}'/1'/{i}'"))
            .collect();
        assert_eq!(paths_text(&c), want, "{text}");
        match (md_codec::decode_payload(run.bytes(), run.bit_len()), stock) {
            (Ok(raw), Some(path)) => {
                let got: Vec<OriginPath> = resolved_paths(&raw).unwrap();
                assert!(got.iter().all(|p| *p == hardened(path)), "{text}: {got:?}");
                assert_ne!(raw, *c.descriptor(), "{text}");
            }
            (Err(md_codec::Error::MissingExplicitOrigin { idx: 0 }), None) => {}
            (r, _) => panic!("{text}: stock md-codec gave {r:?}"),
        }
        // mr's descriptor is exactly md-codec's strict decode of P⁺.
        let pp = c.payload.p_plus.as_ref().unwrap();
        assert_eq!(
            md_codec::decode_payload(pp.bytes(), pp.bit_len()).unwrap(),
            *c.descriptor()
        );
    }
}

#[test]
fn m6_pay_vec_sortedmulti_bip48_vs_pr() {
    let (tags, j) = vector(
        "m6_pay_vec_sortedmulti_bip48_vs_pr",
        "m6_pay_vec_sortedmulti_bip48_vs_pr",
    );
    assert!(tags.is_empty(), "{tags:?}");
    for (net, coin) in [("main", 0), ("signet", 1)] {
        let paths: Vec<String> = (0..3)
            .map(|i| format!("m/{PURPOSE_NUMBER}'/{coin}'/{i}'"))
            .collect();
        assert_eq!(j["decode"][net]["paths"], serde_json::json!(paths), "{net}");
    }
    // The same bytes on both networks; different P⁺ and policy ids.
    assert_eq!(
        j["decode"]["main"]["p_bits"],
        j["decode"]["signet"]["p_bits"]
    );
    assert_ne!(
        j["decode"]["main"]["p_plus_bits"],
        j["decode"]["signet"]["p_plus_bits"]
    );
    assert_ne!(
        j["decode"]["main"]["policy_id_00"],
        j["decode"]["signet"]["policy_id_00"]
    );
    let stock = &j["stock_md_codec_on_carried_run"];
    assert_eq!(stock["ok"], true);
    assert_eq!(
        stock["paths"],
        serde_json::json!(["m/48'/0'/0'/2'", "m/48'/0'/0'/2'", "m/48'/0'/0'/2'"])
    );
    assert_ne!(stock["policy_id"], j["decode"]["main"]["policy_id_00"]);
    // The vector is the spec's template.
    let c = ok(&vec_card("m6_pay_vec_sortedmulti_bip48_vs_pr"));
    assert_eq!(c.descriptor().tree, keyless(SORTED3).tree);
}

#[test]
fn m6_pay_carried_equals_pplus_emptied() {
    // Spec §3: the carried bits equal P⁺ with its path declaration replaced by
    // the empty one and the md1 header's divergent bit cleared.
    for text in [SORTED3, "wpkh(@0)", OWNER_HEIR, IDENTITY4] {
        let d = keyless(text);
        let axis = if text == SORTED3 || text == "wpkh(@0)" {
            NO_AXIS
        } else {
            HEIGHT
        };
        let s = conv_card(&d, axis);
        let c = ok(&s);
        let p = &c.payload.p;
        let pp = c.payload.p_plus.as_ref().unwrap();
        // Independent: re-emit P⁺ from md-codec's own decode, then write the
        // path-less form by hand.
        let decoded = md_codec::decode_payload(pp.bytes(), pp.bit_len()).unwrap();
        let (pp_bytes, pp_bits) = md_codec::encode_payload_unadmitted(&decoded).unwrap();
        assert_eq!(*pp, BitRun::new(&pp_bytes, pp_bits).unwrap());
        let mut r = BitReader::with_bit_limit(pp.bytes(), pp.bit_len());
        let h = md_codec::Header::read(&mut r).unwrap();
        assert_eq!(h.divergent_paths, d.n >= 2, "{text}");
        let decl = PathDecl::read(&mut r, h.divergent_paths).unwrap();
        let rest_at = r.save_position();
        let mut w = BitWriter::new();
        md_codec::Header {
            version: h.version,
            divergent_paths: false,
        }
        .write(&mut w);
        w.write_bits(u64::from(decl.n - 1), 5);
        w.write_bits(0, 4);
        let bits = pp.to_bits();
        for &b in &bits[rest_at..] {
            w.write_bits(u64::from(b), 1);
        }
        let n = w.bit_len();
        assert_eq!(*p, BitRun::new(&w.into_bytes(), n).unwrap(), "{text}");
        // And the card carries exactly P, then its pad.
        let run = carried_run(&s);
        assert_eq!(run.to_bits()[..p.bit_len()], p.to_bits()[..], "{text}");
        assert!(run.to_bits()[p.bit_len()..].iter().all(|b| !b));
    }
}

#[test]
fn m6_pay_pplus_rebuild() {
    // Spec §3: P⁺ is the carried md1 header with its divergent bit set when
    // n ≥ 2 (clear when n = 1), n, the n rebuilt paths (one shared path when
    // n = 1), then the rest of the carried payload, unchanged.
    let r2 = [SeatRound { seat: 1, round: 2 }];
    for (text, rounds) in [
        (SORTED3, None),
        (SORTED3, Some(&r2[..])),
        ("wpkh(@0)", None),
        (IDENTITY4, None),
    ] {
        let d = keyless(text);
        let axis = if text == IDENTITY4 { HEIGHT } else { NO_AXIS };
        for net in [Network::Main, Network::Signet] {
            let carried = carried_bits(&conv(&d, rounds, net), true).unwrap();
            let got = rebuild_pplus(&carried, rounds, net).unwrap();
            // Independent construction from the spec's description.
            let mut w = BitWriter::new();
            let head = carried.to_bits();
            // md1's header: the 5-bit version and the chunk flag as they
            // stand, then the divergent-paths bit, then n.
            for &b in &head[..6] {
                w.write_bits(u64::from(b), 1);
            }
            w.write_bits(u64::from(d.n >= 2), 1);
            w.write_bits(u64::from(d.n - 1), 5);
            let coin = net.coin_type();
            let n_paths = if d.n == 1 { 1 } else { usize::from(d.n) };
            for i in 0..n_paths as u32 {
                let r = rounds
                    .and_then(|r| r.iter().find(|e| u32::from(e.seat) == i))
                    .map_or(0, |e| e.round);
                w.write_bits(3, 4);
                for v in [PURPOSE_NUMBER, coin, 32 * r + i] {
                    w.write_bits(1, 1);
                    md_codec::varint::write_varint(&mut w, v).unwrap();
                }
            }
            for &b in &head[16..] {
                w.write_bits(u64::from(b), 1);
            }
            let n = w.bit_len();
            assert_eq!(
                got,
                BitRun::new(&w.into_bytes(), n).unwrap(),
                "{text} {net}"
            );
            // And it is what decode reports as P⁺, for a whole card.
            let mut h = header(&d, axis, none().0, 1, true);
            h.rounds = rounds.map(<[SeatRound]>::to_vec);
            let s = raw_card(&h, &conv(&d, rounds, net));
            let c = decode_string(&s, net).unwrap();
            assert_eq!(c.payload.p_plus.as_ref(), Some(&got), "{text} {net}");
        }
    }
    let (tags, _) = vector("m6_pay_vec_sortedmulti_round2", "m6_pay_pplus_rebuild");
    assert!(tags.is_empty());
}

#[test]
fn m6_pay_path_formula() {
    // Spec §3: m/Pr'/coin'/(32·r + i)'; coin 0 on mainnet, 1 elsewhere.
    for net in Network::ALL {
        let coin = if net == Network::Main { 0 } else { 1 };
        for (i, r) in [
            (0u8, 0u32),
            (5, 0),
            (31, 0),
            (1, 2),
            (3, 16_777_215),
            (31, 16_777_214),
        ] {
            assert_eq!(
                convention_path(i, r, net).unwrap(),
                hardened(&[PURPOSE_NUMBER, coin, 32 * r + u32::from(i)]),
                "{i} {r} {net}"
            );
        }
        // 32·r + i ≥ 2^29 cannot be written into P⁺ (spec §3, r19 M2).
        assert_eq!(
            convention_path(31, 16_777_215, net),
            Ok(hardened(&[PURPOSE_NUMBER, coin, (1 << 29) - 1]))
        );
        assert!(matches!(
            convention_path(0, 16_777_216, net),
            Err(Error::RoundOverflow { .. })
        ));
        assert!(convention_path(32, 0, net).is_err());
    }
    let (_, j) = vector("m6_pay_vec_sortedmulti_round2", "m6_pay_path_formula");
    assert_eq!(
        j["decode"]["main"]["paths"][1],
        format!("m/{PURPOSE_NUMBER}'/0'/65'")
    );
}

#[test]
fn m6_pay_carried_path_under_flag_refused() {
    let sorted = keyless(SORTED3);
    let h = header(&sorted, NO_AXIS, none().0, 1, true);
    // Explicit divergent paths under the flag.
    let s = raw_string(
        &h,
        &carried_bits(&with_decl(&sorted, bip48_paths(3)), false).unwrap(),
        0,
    );
    assert_eq!(dec(&s).unwrap_err(), Error::CarriedPathUnderConvention);
    // A shared non-empty path under the flag.
    let wpkh = keyless("wpkh(@0)");
    let h1 = header(&wpkh, NO_AXIS, none().0, 1, true);
    let s = raw_string(&h1, &carried_bits(&wpkh, false).unwrap(), 0);
    assert_eq!(dec(&s).unwrap_err(), Error::CarriedPathUnderConvention);
    // The divergent bit set with every path empty.
    let mut empty = with_decl(
        &sorted,
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Divergent(vec![OriginPath { components: vec![] }; 3]),
        },
    );
    empty.tlv = md_codec::TlvSection::new_empty();
    let s = raw_string(&h, &carried_bits(&empty, false).unwrap(), 0);
    assert_eq!(dec(&s).unwrap_err(), Error::CarriedPathUnderConvention);
    // The vector.
    let (_, j) = vector(
        "m6_pay_vec_carried_path_refused",
        "m6_pay_carried_path_under_flag_refused",
    );
    assert_eq!(
        refusal(&j, "main"),
        Error::CarriedPathUnderConvention.to_string()
    );
}

#[test]
fn m6_pay_vec_single_key() {
    let (tags, j) = vector("m6_pay_vec_single_key", "m6_pay_vec_single_key");
    assert!(tags.is_empty());
    for (net, coin) in [("main", 0), ("signet", 1)] {
        let d = &j["decode"][net];
        assert_eq!(d["ok"], true);
        assert_eq!(d["n"], 1);
        assert_eq!(
            d["paths"],
            serde_json::json!([format!("m/{PURPOSE_NUMBER}'/{coin}'/0'")])
        );
        // P⁺'s md1 header: divergent bit clear, one shared path.
        let pp = d["p_plus_bits"].as_str().unwrap();
        assert_eq!(&pp[..7], "0000100", "version 1, shared paths: {pp}");
        assert_eq!(&pp[7..12], "00000", "n - 1 = 0");
        assert_eq!(&pp[12..16], "0011", "one shared path of depth 3");
    }
}

#[test]
fn m6_pay_rounds_seat_ge_n_refused() {
    let sorted = keyless(SORTED3);
    for (seat, refused) in [(2u8, false), (3, true), (5, true), (31, true)] {
        let rounds = [SeatRound { seat, round: 1 }];
        let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
        h.rounds = Some(rounds.to_vec());
        let s = raw_card(&h, &conv(&sorted, Some(&rounds), T));
        match dec(&s) {
            Ok(c) => {
                assert!(!refused, "{seat}");
                assert_eq!(paths_text(&c)[2], format!("m/{PURPOSE_NUMBER}'/1'/34'"));
            }
            Err(e) => {
                assert!(refused, "{seat}: {e}");
                assert_eq!(e, Error::RoundsSeatNotBelowN { seat, n: 3 });
            }
        }
    }
    let (_, j) = vector(
        "m6_pay_vec_rounds_seat_ge_n_refused",
        "m6_pay_rounds_seat_ge_n_refused",
    );
    assert_eq!(
        refusal(&j, "main"),
        Error::RoundsSeatNotBelowN { seat: 5, n: 3 }.to_string()
    );
}

#[test]
fn m6_pay_convention_written_out_refused() {
    let sorted = keyless(SORTED3);
    let decl = |paths: Vec<OriginPath>| PathDecl {
        n: 3,
        paths: PathDeclPaths::Divergent(paths),
    };
    let pr = PURPOSE_NUMBER;
    for (paths, refused) in [
        // The convention on coin 1, seat 1 at round 1: refused on any network.
        (
            vec![
                hardened(&[pr, 1, 0]),
                hardened(&[pr, 1, 33]),
                hardened(&[pr, 1, 2]),
            ],
            true,
        ),
        // On coin 0.
        (
            vec![
                hardened(&[pr, 0, 0]),
                hardened(&[pr, 0, 1]),
                hardened(&[pr, 0, 2]),
            ],
            true,
        ),
        // Two coins: not the convention.
        (
            vec![
                hardened(&[pr, 0, 0]),
                hardened(&[pr, 1, 1]),
                hardened(&[pr, 1, 2]),
            ],
            false,
        ),
        // A seat off its own index: not the convention.
        (
            vec![
                hardened(&[pr, 1, 1]),
                hardened(&[pr, 1, 0]),
                hardened(&[pr, 1, 2]),
            ],
            false,
        ),
        // Coin 2: not the convention.
        (
            vec![
                hardened(&[pr, 2, 0]),
                hardened(&[pr, 2, 1]),
                hardened(&[pr, 2, 2]),
            ],
            false,
        ),
    ] {
        let d = with_decl(&sorted, decl(paths.clone()));
        let s = clear_card(&d, NO_AXIS);
        for net in Network::ALL {
            let r = decode_string(&s, net);
            if refused {
                assert_eq!(
                    r.unwrap_err(),
                    Error::ConventionWrittenOut,
                    "{paths:?} {net}"
                );
            } else {
                assert!(r.is_ok(), "{paths:?} {net}: {:?}", r.err());
            }
        }
    }
    let (tags, j) = vector(
        "m6_pay_vec_convention_written_out_refused",
        "m6_pay_convention_written_out_refused",
    );
    assert!(tags.is_empty(), "{tags:?}");
    for net in ["main", "testnet"] {
        assert_eq!(refusal(&j, net), Error::ConventionWrittenOut.to_string());
    }
}

// ---- canonical bits -----------------------------------------------------------

#[test]
fn m6_pay_missing_origin_refused() {
    let d = with_decl(
        &keyless(NESTED),
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Shared(OriginPath { components: vec![] }),
        },
    );
    assert_eq!(
        dec(&clear_card(&d, NO_AXIS)).unwrap_err(),
        Error::MissingOrigin(0)
    );
    // md-codec's partial decode would accept it; mr's strict decode does not.
    let run = carried_run(&clear_card(&d, NO_AXIS));
    assert!(
        md_codec::decode_payload_with_opts(
            run.bytes(),
            run.bit_len(),
            md_codec::decode::DecodeOpts::partial()
        )
        .is_ok()
    );
    let (_, j) = vector(
        "m6_pay_vec_missing_origin_refused",
        "m6_pay_missing_origin_refused",
    );
    assert_eq!(refusal(&j, "testnet"), Error::MissingOrigin(0).to_string());
    let (_, j) = vector(
        "m6_pay_vec_payload_garbage_refused",
        "m6_pay_missing_origin_refused",
    );
    assert!(refusal(&j, "testnet").starts_with("the embedded md1 payload does not decode"));
}

#[test]
fn m6_pay_bits_equal_p() {
    // Every valid card's carried bits are P, md-codec's unadmitted
    // re-serialisation of the decoded payload.
    for name in [
        "m6_pay_vec_sortedmulti_bip48_vs_pr",
        "m6_pay_vec_single_key",
        "m6_pay_vec_card_string_single",
        "m6_pay_vec_identity_map_abcd",
        "m6_pay_vec_no_path_slot",
    ] {
        let s = vec_card(name);
        let c = ok(&s);
        let run = carried_run(&s);
        let p = carried_bits(c.descriptor(), c.header.path_convention).unwrap();
        assert_eq!(c.payload.p, p, "{name}");
        assert_eq!(run.to_bits()[..p.bit_len()], p.to_bits()[..], "{name}");
    }
    // md1 has one version that is read, so no second reading of a tree has
    // other bits than P: the payload's bits are the card's for version 1
    // (above), and every other number of the 5 is refused before any payload
    // is made, from the run cut to its 7-bit md1 header. (A payload md-codec
    // reads but whose bits are not P: `m6_pay_nonminimal_varint_refused`.)
    let flat = with_decl(&keyless(SORTED3), bip48_paths(3));
    let p = carried_bits(&flat, false).unwrap();
    assert_eq!(p.to_bits()[..5], [false, false, false, false, true]);
    for v in (0u8..32).filter(|&v| v != 1) {
        let version: Vec<bool> = (0..5).rev().map(|i| (v >> i) & 1 == 1).collect();
        let run = splice(&p, 0, 5, &version);
        let head = BitRun::from_bits(&run.to_bits()[..7]);
        for convention in [false, true] {
            let h = header(&flat, NO_AXIS, none().0, 1, convention);
            assert_eq!(
                card::decode_payload_run(&head, &h, PayloadForm::Single, T).unwrap_err(),
                Error::UnknownMd1Version(v),
                "{v} {convention}"
            );
        }
        let h = header(&flat, NO_AXIS, none().0, 1, false);
        assert_eq!(
            dec(&raw_string(&h, &run, 0)).unwrap_err(),
            Error::UnknownMd1Version(v)
        );
    }
    // md1's legacy Check(pk_k) key shape is P: md-codec's unadmitted
    // re-serialisation keeps the Check tag (errata E21), so the card decodes.
    let (_, j) = vector("m6_pay_vec_legacy_check_admitted", "m6_pay_bits_equal_p");
    assert_eq!(j["decode"]["testnet"]["ok"], true, "{j}");
    let c = ok(&vec_card("m6_pay_vec_legacy_check_admitted"));
    let (b, n) = md_codec::encode_payload_unadmitted(c.descriptor()).unwrap();
    assert_eq!(c.payload.p, BitRun::new(&b, n).unwrap());
    assert!(has_legacy_check(&c.descriptor().tree));
}

#[test]
fn m6_pay_single_pad_0to4() {
    // Cards whose P ends at every offset in a symbol: pads 0 … 4 decode; one
    // extra zero symbol is refused (by mr when md-codec's ≤ 7-bit tolerance
    // passes it, by md-codec beyond).
    let mut seen = BTreeSet::new();
    for k in 2u8..=16 {
        for convention in [true, false] {
            let d = keyless(&c6::sorted_k(k));
            let s = if convention {
                conv_card(&d, NO_AXIS)
            } else {
                clear_card(
                    &with_decl(
                        &d,
                        PathDecl {
                            n: k,
                            paths: PathDeclPaths::Shared(hardened(&[48, 1, 0, 2])),
                        },
                    ),
                    NO_AXIS,
                )
            };
            let c = ok(&s);
            let pad = c.payload.pad_bits;
            assert!(pad <= 4);
            assert_eq!((c.payload.p.bit_len() + pad) % 5, 0);
            seen.insert(pad);
            let run = carried_run(&s).with_zeros(5);
            let h = c.header.encode(&CardRows).unwrap();
            let syms = card::assemble(&h, &run, 0);
            let e = decode_card_symbols(&syms, PayloadForm::Single, T).unwrap_err();
            if pad + 5 <= 7 {
                assert_eq!(
                    e,
                    Error::PayloadPadding {
                        bits: pad + 5,
                        max: 4
                    }
                );
                // A chunked card pads to a whole byte instead (M8, errata
                // E25): the same content as a chunk set carries exactly the
                // layout's 0 to 7 bits.
                let cs =
                    mr_codec::chunked::frame(&mr_codec::chunked::content(&h, &c.payload.p), None)
                        .unwrap();
                let cc = mr_codec::chunked::decode_chunks(&cs, T).unwrap();
                // The pad against M8's test oracle, written from E25's text,
                // not against the crate's `chunked_pad` (M8 review n2).
                assert_eq!(
                    cc.payload.pad_bits,
                    m8_common::pad_after_p(h.bit_len(), c.payload.p.bit_len())
                );
                assert_eq!(cc.digest(), c.digest());
            } else {
                assert!(matches!(e, Error::PayloadDecode(_)), "{e}");
            }
        }
    }
    assert_eq!(seen, (0..=4).collect(), "every pad 0 … 4 exercised");
}

#[test]
fn m6_pay_vec_extra_zero_symbol_refused() {
    let (_, j) = vector(
        "m6_pay_vec_extra_zero_symbol_refused",
        "m6_pay_vec_extra_zero_symbol_refused",
    );
    let bad = vec_card("m6_pay_vec_extra_zero_symbol_refused");
    let good = vec_card("m6_pay_vec_sortedmulti_bip48_vs_pr");
    // The same card with one more all-zero data symbol, checksum recomputed.
    let mut syms = mr_codec::codex32::unwrap(&good).unwrap();
    syms.push(0);
    assert_eq!(mr_codec::codex32::wrap(&syms).unwrap(), bad);
    let pad = ok(&good).payload.pad_bits;
    assert!(pad + 5 <= 7, "md-codec's own reader passes it");
    let want = Error::PayloadPadding {
        bits: pad + 5,
        max: 4,
    };
    assert_eq!(dec(&bad).unwrap_err(), want);
    for net in ["main", "signet"] {
        assert_eq!(refusal(&j, net), want.to_string());
    }
}

#[test]
fn m6_pay_nonminimal_varint_refused() {
    let s = vec_card("m6_pay_vec_nonminimal_varint_refused");
    // md-codec's own reader accepts the non-minimal varint …
    let run = carried_run(&s);
    let raw = md_codec::decode_payload(run.bytes(), run.bit_len()).unwrap();
    assert_eq!(raw.path_decl, bip48_paths(3));
    // … mr refuses the payload, since its bits are not P.
    assert_eq!(dec(&s).unwrap_err(), Error::PayloadNotCanonical);
    let (_, j) = vector(
        "m6_pay_vec_nonminimal_varint_refused",
        "m6_pay_nonminimal_varint_refused",
    );
    assert_eq!(
        refusal(&j, "testnet"),
        Error::PayloadNotCanonical.to_string()
    );
    // (Timelock values are fixed 32-bit fields in md1's tree, so the path
    // declaration's varints are where a non-minimal form can occur.)
}

#[test]
fn m6_pay_unknown_md1_version_refused() {
    let flat = with_decl(&keyless(SORTED3), bip48_paths(3));
    let p = carried_bits(&flat, false).unwrap();
    let h = header(&flat, NO_AXIS, none().0, 1, false);
    for (v, bits) in [
        (12u8, [false, true, true, false, false]),
        (0, [false; 5]),
        (2, [false, false, false, true, false]),
    ] {
        let s = raw_string(&h, &splice(&p, 0, 5, &bits), 0);
        assert_eq!(dec(&s).unwrap_err(), Error::UnknownMd1Version(v));
    }
    // Under the convention too (mr reads the carried md1 header itself).
    let sorted = keyless(SORTED3);
    let hc = header(&sorted, NO_AXIS, none().0, 1, true);
    let pc = carried_bits(&conv(&sorted, None, T), true).unwrap();
    let s = raw_string(
        &hc,
        &splice(&pc, 0, 5, &[false, true, true, false, false]),
        0,
    );
    assert_eq!(dec(&s).unwrap_err(), Error::UnknownMd1Version(12));
    let (_, j) = vector(
        "m6_pay_vec_unknown_md1_version_refused",
        "m6_pay_unknown_md1_version_refused",
    );
    assert_eq!(
        refusal(&j, "testnet"),
        Error::UnknownMd1Version(12).to_string()
    );
    // RA (spec 5a12acd, stress-2 ENC M5): mr checks the carried md1 header's
    // 5-bit version first, through md-codec: exactly the version md-codec
    // reads passes, every
    // other value is refused, whatever md-codec would make of it.
    for v in 0u8..32 {
        let bits: Vec<bool> = (0..5).rev().map(|k| (v >> k) & 1 == 1).collect();
        for (run, conv) in [(&p, false), (&pc, true)] {
            let spliced = splice(run, 0, 5, &bits);
            let got = card::md1_version(&spliced);
            if v == 1 {
                assert_eq!(got, Ok(v), "{v} {conv}");
            } else {
                assert_eq!(got, Err(Error::UnknownMd1Version(v)), "{v} {conv}");
                let hh = if conv { &hc } else { &h };
                assert_eq!(
                    dec(&raw_string(hh, &spliced, 0)).unwrap_err(),
                    Error::UnknownMd1Version(v),
                    "{v} {conv}"
                );
            }
        }
    }
    // A run too short to hold the md1 header is refused, not read as zeros.
    assert!(card::md1_version(&BitRun::from_bits(&[false, false, true])).is_err());
}

#[test]
fn m6_pay_total_bits_boundary() {
    // M6 review n2: 20,480 bits is accepted, 20,481 refused, for P and P⁺.
    assert_eq!(card::MAX_TOTAL_BITS, 20_480);
    for which in ["P", "P⁺"] {
        assert_eq!(card::check_total_bits(which, 20_480), Ok(()));
        assert_eq!(card::check_total_bits(which, 0), Ok(()));
        assert_eq!(
            card::check_total_bits(which, 20_481),
            Err(Error::TotalBitsCap {
                which,
                bits: 20_481
            })
        );
    }
}

#[test]
fn m6_pay_total_bits_cap() {
    // P over the cap (chunked form: no single string holds it).
    let d = c6::over_cap();
    match chunked_card(&header(&d, NO_AXIS, none().0, 1, false), &d).unwrap_err() {
        Error::TotalBitsCap { which: "P", bits } => assert!(bits > card::MAX_TOTAL_BITS),
        e => panic!("{e}"),
    }
    let (_, j) = vector("m6_pay_vec_total_bits_cap_refused", "m6_pay_total_bits_cap");
    assert!(refusal(&j, "testnet").starts_with("P is "));
    // P within the cap, P⁺ over it: 32 keyed seats at the largest round.
    let rounds: Vec<SeatRound> = (0..32u8)
        .map(|seat| SeatRound {
            seat,
            round: 16_777_215,
        })
        .collect();
    let hash = "a".repeat(64);
    let mut found = false;
    for j in 0..12 {
        let extra = format!("and_v(v:sha256({hash}),").repeat(j);
        let close: String = ")".repeat(j);
        let text = format!(
            "{}{close})",
            c6::multi_a(32, &extra).strip_suffix(')').unwrap()
        );
        // RB (`e69c7f1`, spec §4 r45 M-2): the template route refuses a hash
        // fragment, which md1 carries and decode admits; the padding
        // fragments are keyed and handed to md-codec's descriptor route
        // directly, as the lexer would after its checks.
        let mut keyed = text.replace("NUMS", mr_codec::tree::NUMS_X_ONLY_HEX);
        for k in (0..32u32).rev() {
            let key = mr_codec::template::synthetic_key(k, T).unwrap();
            keyed = keyed.replace(&format!("@{k}"), &format!("{key}/<0;1>/*"));
        }
        let Ok(d) = md_codec::descriptor_route::descriptor_from_text(&keyed) else {
            continue;
        };
        let pp = conv(&d, Some(&rounds), T);
        let p_len = carried_bits(&pp, true).unwrap().bit_len();
        let pp_len = carried_bits(&pp, false).unwrap().bit_len();
        if p_len > card::MAX_TOTAL_BITS || pp_len <= card::MAX_TOTAL_BITS {
            continue;
        }
        let mut h = header(&d, NO_AXIS, none().0, 1, true);
        h.rounds = Some(rounds.clone());
        assert_eq!(
            chunked_card(&h, &pp).unwrap_err(),
            Error::TotalBitsCap {
                which: "P⁺",
                bits: pp_len
            }
        );
        // The same payload at round 0: its P⁺ fits (the round is what
        // pushed it over).
        let p0 = carried_bits(&conv(&d, None, T), true).unwrap();
        let pp0 = card::rebuild_pplus(&p0, None, T).unwrap();
        assert!(pp0.bit_len() <= card::MAX_TOTAL_BITS);
        found = true;
        break;
    }
    assert!(found, "a card with P ≤ 20,480 < P⁺ was built");
}

// ---- TLVs ------------------------------------------------------------------------

#[test]
fn m6_pay_tlv_closed_set() {
    let base = with_decl(&keyed(SORTED3), bip48_paths(3));
    let override3 = Some(vec![(1u8, hardened(&[48, 1, 7, 2]))]);
    // Each admitted tag alone, and all three.
    let mut fps = base.clone();
    fps.tlv.pubkeys = None;
    let mut pks = base.clone();
    pks.tlv.fingerprints = None;
    let mut ops = with_decl(&keyless(SORTED3), bip48_paths(3));
    ops.tlv.origin_path_overrides = override3.clone();
    let mut all = base.clone();
    all.tlv.origin_path_overrides = override3;
    for (what, d) in [("0x01", fps), ("0x02", pks), ("0x03", ops), ("all", all)] {
        let c = chunked_card(&header(&d, NO_AXIS, none().0, 1, false), &d)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(*c.descriptor(), d, "{what}");
    }
    let c = chunks(&vec_chunks("m6_pay_vec_tlv_closed_set")).unwrap();
    assert!(c.descriptor().tlv.fingerprints.is_some());
    assert!(c.descriptor().tlv.pubkeys.is_some());
    assert!(c.descriptor().tlv.origin_path_overrides.is_some());
    assert_eq!(paths_text(&c)[1], "m/48'/1'/7'/2'");
    vector("m6_pay_vec_tlv_closed_set", "m6_pay_tlv_closed_set");
}

fn usesite(alts: &[u32], hardened_wildcard: bool) -> UseSitePath {
    UseSitePath {
        multipath: (!alts.is_empty()).then(|| {
            alts.iter()
                .map(|&value| Alternative {
                    hardened: false,
                    value,
                })
                .collect()
        }),
        wildcard_hardened: hardened_wildcard,
    }
}

#[test]
fn m6_pay_tlv_0x00_refused() {
    // Refused whatever it carries (an override md-codec itself admits).
    for alts in [&[2u32, 3][..], &[0, 2], &[4, 5]] {
        let mut d = with_decl(&keyless(SORTED3), bip48_paths(3));
        d.tlv.use_site_path_overrides = Some(vec![(1, usesite(alts, false))]);
        assert_eq!(
            dec(&clear_card(&d, NO_AXIS)).unwrap_err(),
            Error::UseSiteOverrideTlv,
            "{alts:?}"
        );
    }
    let (_, j) = vector("m6_pay_vec_tlv_0x00_refused", "m6_pay_tlv_0x00_refused");
    assert_eq!(
        refusal(&j, "testnet"),
        Error::UseSiteOverrideTlv.to_string()
    );
}

#[test]
fn m6_pay_tlv_0x03_convention_refused() {
    let sorted = keyless(SORTED3);
    let mut o3 = conv(&sorted, None, T);
    o3.tlv.origin_path_overrides = Some(vec![(1, hardened(&[48, 1, 7, 2]))]);
    let h = header(&sorted, NO_AXIS, none().0, 1, true);
    assert_eq!(
        dec(&raw_card(&h, &o3)).unwrap_err(),
        Error::OriginOverrideUnderConvention
    );
    // The same TLV on a flag-clear card is admitted.
    let mut clear = with_decl(&sorted, bip48_paths(3));
    clear.tlv.origin_path_overrides = Some(vec![(1, hardened(&[48, 1, 7, 2]))]);
    assert!(dec(&clear_card(&clear, NO_AXIS)).is_ok());
    let (tags, j) = vector(
        "m6_pay_vec_tlv_0x03_convention_refused",
        "m6_pay_tlv_0x03_convention_refused",
    );
    assert!(tags.is_empty());
    assert_eq!(
        refusal(&j, "main"),
        Error::OriginOverrideUnderConvention.to_string()
    );
}

#[test]
fn m6_pay_tlv_unknown_refused() {
    for tag in [0x04u8, 0x05, 0x10, 0x1f] {
        let mut d = with_decl(&keyless(SORTED3), bip48_paths(3));
        d.tlv.unknown = vec![(tag, vec![0b1010_0000], 3)];
        // No writer writes it: nothing is written.
        assert_eq!(carried_bits(&d, false).unwrap_err(), Error::UnknownTlv(tag));
        let (t, slots) = none();
        let h = header(&d, NO_AXIS, t, slots, false);
        assert_eq!(encode_card(&h, &d, T).unwrap_err(), Error::UnknownTlv(tag));
        // A card that carries it all the same (the field's bits appended by
        // hand): the field is there, md-codec refuses it, and so does mr.
        let s = clear_card(&d, NO_AXIS);
        let run = carried_run(&s);
        let mut opts = md_codec::DecodeOpts::default();
        opts.allow_unknown_fields = true;
        let raw = md_codec::decode_payload_with_opts(run.bytes(), run.bit_len(), opts).unwrap();
        assert_eq!(raw.tlv.unknown, d.tlv.unknown, "{tag}");
        assert_eq!(
            md_codec::decode_payload(run.bytes(), run.bit_len()).unwrap_err(),
            md_codec::Error::UnknownTlv { tag }
        );
        let e = dec(&s).unwrap_err();
        assert_eq!(e, Error::UnknownTlv(tag));
        assert_eq!(
            e.to_string(),
            format!("md1 field 0x{tag:02x} is not one this release reads")
        );
    }
    let (_, j) = vector(
        "m6_pay_vec_tlv_unknown_refused",
        "m6_pay_tlv_unknown_refused",
    );
    assert_eq!(refusal(&j, "testnet"), Error::UnknownTlv(5).to_string());
}

#[test]
fn m6_pay_usesite_not_01_refused() {
    for (u, text) in [
        (usesite(&[0, 1], true), "/<0;1>/*'"),
        (usesite(&[2, 3], false), "/<2;3>/*"),
        (usesite(&[1, 0], false), "/<1;0>/*"),
        (usesite(&[0, 1, 2], false), "/<0;1;2>/*"),
        (usesite(&[], false), "/*"),
    ] {
        let mut d = with_decl(&keyless(SORTED3), bip48_paths(3));
        d.use_site_path = u;
        assert_eq!(
            dec(&clear_card(&d, NO_AXIS)).unwrap_err(),
            Error::UseSiteNotStandard(text.into())
        );
    }
    let (_, j) = vector(
        "m6_pay_vec_usesite_hardened_refused",
        "m6_pay_usesite_not_01_refused",
    );
    assert_eq!(
        refusal(&j, "testnet"),
        Error::UseSiteNotStandard("/<0;1>/*'".into()).to_string()
    );
    vector(
        "m6_pay_vec_tlv_0x00_refused",
        "m6_pay_usesite_not_01_refused",
    );
}

#[test]
fn m6_pay_same_xpub_multipath_refused() {
    // Spec §5c: "The same xpub at different /<M;N> is refused by the §4
    // use-site rule": the only way to write it is a 0x00 override.
    let cs = vec_chunks("m6_pay_vec_tlv_0x00_refused");
    let run = {
        let content = mr_codec::chunked::check_set(&cs)
            .unwrap()
            .content_run()
            .unwrap();
        let hd = mr_codec::header::decode(&content.to_symbols(), &CardRows).unwrap();
        content.tail(hd.symbols * 5)
    };
    let raw = md_codec::decode_payload(run.bytes(), run.bit_len()).unwrap();
    let pks = raw.tlv.pubkeys.as_ref().unwrap();
    assert_eq!(pks[0].1, pks[1].1, "one xpub");
    assert!(
        raw.tlv.use_site_path_overrides.is_some(),
        "at two multipaths"
    );
    assert_eq!(chunks(&cs).unwrap_err(), Error::UseSiteOverrideTlv);
    vector(
        "m6_pay_vec_tlv_0x00_refused",
        "m6_pay_same_xpub_multipath_refused",
    );
}

// ---- admission independence ------------------------------------------------------

/// md-codec's admitting entry points by their own names. `split` is
/// admitting only as md-codec's chunk encoder (`chunk::split`, re-exported
/// at the crate root as `md_codec::split`); its unadmitted twin is the
/// distinct identifier `split_unadmitted`.
const ADMITTING: [&str; 3] = [
    "encode_payload",
    "canonical_payload_bytes",
    "encode_md1_string",
];
/// The functions that may call an admitting encoder: `card::mint_refusal`,
/// which discards the bytes, and `mint_check`, the name reserved for M13a's
/// `create` mint site (FOLLOWUPS `mr-m13a-create-mints-admitting`).
const ALLOWED: [&str; 2] = ["mint_refusal", "mint_check"];

/// One use of an admitting encoder found by [`scan`].
#[derive(Debug)]
struct Hit {
    line: usize,
    /// The enclosing function (empty at item level).
    in_fn: String,
    what: String,
    /// An alias, glob or crate rename: refused wherever it is declared,
    /// allowed function or not.
    evasion: bool,
}

impl Hit {
    fn violates(&self) -> bool {
        self.evasion || !ALLOWED.contains(&self.in_fn.as_str())
    }
}

/// Identifier tokens of `code` with the byte offset of each.
fn idents(code: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, ch) in code.char_indices() {
        let id = ch.is_alphanumeric() || ch == '_';
        match (id, start) {
            (true, None) => start = Some(i),
            (false, Some(s0)) => {
                out.push((s0, &code[s0..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s0) = start {
        out.push((s0, &code[s0..]));
    }
    out
}

/// Every use of md-codec's admitting encoders in Rust source `text`
/// (identifier-level, so a `use … as`, a glob import, a crate alias or a call
/// split across lines is seen; line comments are dropped). A tripwire, not a
/// proof: a macro could still hide a call.
fn scan(text: &str) -> Vec<Hit> {
    let code: String = text
        .replace("\r\n", "\n")
        .lines()
        .map(|l| match l.find("//") {
            Some(i) if !l[..i].contains('"') => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let toks = idents(&code);
    let after = |at: usize, t: &str| code[at + t.len()..].trim_start().to_owned();
    // Byte ranges of `use` statements that name md_codec.
    let mut md_uses = Vec::new();
    for (k, &(at, t)) in toks.iter().enumerate() {
        if t == "use" && toks.get(k + 1).is_some_and(|n| n.1 == "md_codec") {
            let end = code[at..].find(';').map_or(code.len(), |e| at + e);
            md_uses.push(at..end);
        }
    }
    let mut hits = Vec::new();
    let mut in_fn = String::new();
    for (k, &(at, t)) in toks.iter().enumerate() {
        if t == "fn" {
            if let Some(&(_, f)) = toks.get(k + 1) {
                in_fn = f.to_owned();
            }
        }
        let line = code[..at].matches('\n').count() + 1;
        let mut hit = |what: String, evasion: bool| {
            hits.push(Hit {
                line,
                in_fn: in_fn.clone(),
                what,
                evasion,
            })
        };
        // An alias of the crate hides every path below it.
        if t == "md_codec" && after(at, t).starts_with("as ") {
            hit("md_codec as …".into(), true);
        }
        // A glob import of md-codec's root or chunk module brings the
        // admitting encoders in under their own names.
        if matches!(t, "md_codec" | "chunk" | "authoring")
            && after(at, t)
                .replace(char::is_whitespace, "")
                .starts_with("::*")
        {
            hit(format!("{t}::*"), true);
        }
        let prev = k.checked_sub(1).map(|j| toks[j].1);
        let in_md_use = md_uses.iter().any(|r| r.contains(&at));
        let admitting = ADMITTING.contains(&t)
            || (t == "validate" && (prev == Some("authoring") || in_md_use))
            || (t == "split"
                && (matches!(prev, Some("chunk" | "md_codec" | "authoring")) || in_md_use));
        if admitting {
            // Renaming an admitting encoder is an evasion wherever it is
            // declared, inside an allowed function too.
            let renamed = after(at, t).starts_with("as ");
            hit(t.to_owned(), renamed);
        }
    }
    hits
}

#[test]
fn m6_pay_never_admitting_encoder() {
    // Spec §3: P is never computed with md-codec's admitting encoder. The
    // admitting entry points ([`ADMITTING`], and md-codec's chunk `split`)
    // may appear only inside an [`ALLOWED`] function, and never renamed. The
    // scan covers every workspace crate's `src/`, the way M3's
    // `to_miniscript_descriptor` scan does.
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            rs_files(&src, &mut files);
        }
    }
    assert!(files.iter().any(|p| p.ends_with("mr-codec/src/card.rs")));
    assert!(
        files
            .iter()
            .any(|p| p.starts_with(crates.join("mr-cli/src")))
    );
    let mut seen_mint_refusal = false;
    for p in &files {
        let name = p.strip_prefix(&crates).unwrap().display().to_string();
        for h in scan(&std::fs::read_to_string(p).unwrap()) {
            assert!(
                !h.violates(),
                "{name}:{}: `{}` in fn {}",
                h.line,
                h.what,
                h.in_fn
            );
            seen_mint_refusal |= name.ends_with("card.rs") && h.in_fn == "mint_refusal";
        }
    }
    assert!(seen_mint_refusal, "the scan sees mint_refusal's call");
    // The real scan, allow-list included, on planted text: every evasion is
    // a violation …
    for planted in [
        "use md_codec::encode_payload as e;\nfn f() { e(x) }",
        "fn f() { md_codec::encode_payload\n(x) }",
        "use md_codec::chunk::{split, reassemble};",
        "use md_codec::*;",
        "use md_codec::chunk::*;",
        "use md_codec as m;",
        "fn f(d) { md_codec::split(d) }",
        "fn f(d) { use md_codec::split as sp; sp(d) }",
        "use md_codec::{decode_payload, split};",
        "use md_codec::split as sp;",
        // An alias declared inside an allowed function is still refused.
        "fn mint_refusal(d) { use md_codec::encode_payload as zz; zz(d) }",
        "fn mint_check(d) { use md_codec::split as sp; sp(d) }",
        "fn f(d) { md_codec::chunk::split(d) }",
        "fn f(d) { md_codec::authoring::validate(d) }",
        "fn f(d) { md_codec::authoring::split(d) }",
        "fn f(d) { md_codec::authoring::encode_payload(d) }",
        "use md_codec::authoring::{validate, split};",
    ] {
        assert!(
            scan(planted).iter().any(Hit::violates),
            "not caught: {planted}"
        );
    }
    // … and the allowed uses, and the unadmitted twins, are not.
    for clean in [
        "fn mint_refusal(d) { md_codec::encode_payload(d).err() }",
        "fn mint_check(d) { md_codec::chunk::split(d) }",
        "fn f(d) { md_codec::encode_payload_unadmitted(d) }",
        "fn f(d) { md_codec::chunk::split_unadmitted(d) }",
        "use md_codec::chunk::split_unadmitted;",
        "fn f(s) { s.split(',') }",
        "// md_codec::encode_payload(d)",
    ] {
        assert!(
            !scan(clean).iter().any(Hit::violates),
            "false positive: {clean}"
        );
    }
    // Behaviour: the F-217 card decodes; its P is the unadmitted bytes, which
    // the admitting encoder refuses to produce.
    let c = chunks(&vec_chunks("m6_pay_vec_f217_decode")).unwrap();
    let (b, n) = md_codec::encode_payload_unadmitted(c.descriptor()).unwrap();
    assert_eq!(c.payload.p, BitRun::new(&b, n).unwrap());
    assert!(md_codec::encode_payload(c.descriptor()).is_err());
    vector("m6_pay_vec_f217_decode", "m6_pay_never_admitting_encoder");
}

#[test]
fn m6_pay_no_admission_dependency() {
    // F-217: two keys, one origin, one fingerprint.
    let f = c6::f217();
    assert!(matches!(
        md_codec::encode_payload(&f),
        Err(md_codec::Error::OriginKeyContradiction { .. })
    ));
    let c = chunked_card(&header(&f, NO_AXIS, none().0, 1, false), &f).unwrap();
    assert!(c.md1_00().unwrap().mint_refusal.is_some());
    // F-218: one xpub in two slots.
    let mut d = with_decl(&keyed(SORTED3), bip48_paths(3));
    if let Some(p) = d.tlv.pubkeys.as_mut() {
        p[1].1 = p[0].1;
    }
    assert!(md_codec::encode_payload(&d).is_err());
    let c = chunked_card(&header(&d, NO_AXIS, none().0, 1, false), &d).unwrap();
    assert!(c.md1_00().unwrap().mint_refusal.is_some());
    vector("m6_pay_vec_f217_decode", "m6_pay_no_admission_dependency");
}

#[test]
fn m6_pay_vec_f217_decode() {
    let (_, j) = vector("m6_pay_vec_f217_decode", "m6_pay_vec_f217_decode");
    let d = &j["decode"]["testnet"];
    assert_eq!(d["ok"], true);
    let warning = d["md1_00"]["warning"].as_str().unwrap();
    assert!(warning.starts_with("md-codec's mint policy would refuse this md1 today ("));
    assert!(warning.contains("declare the same key origin"), "{warning}");
    // The (0,0) md1 is printed through the unadmitted route: a chunk set that
    // stock md-codec reassembles to the card's payload, although its own
    // (admitting) split refuses the descriptor.
    let c = chunks(&vec_chunks("m6_pay_vec_f217_decode")).unwrap();
    let md1 = c.md1_00().unwrap();
    assert_eq!(serde_json::json!(md1.strings), d["md1_00"]["strings"]);
    let strs: Vec<&str> = md1.strings.iter().map(String::as_str).collect();
    assert_eq!(md_codec::chunk::reassemble(&strs).unwrap(), *c.descriptor());
    assert!(md_codec::chunk::split(c.descriptor()).is_err());
}

#[test]
fn m6_pay_distinct_origin_paths() {
    // Under the convention every seat's path is distinct by construction.
    let r = [SeatRound { seat: 2, round: 7 }];
    for (text, rounds) in [(SORTED3, None), (IDENTITY4, None), (SORTED3, Some(&r[..]))] {
        let d = keyless(text);
        let axis = if text == IDENTITY4 { HEIGHT } else { NO_AXIS };
        let mut h = header(&d, axis, none().0, 1, true);
        h.rounds = rounds.map(<[SeatRound]>::to_vec);
        let c = ok(&raw_card(&h, &conv(&d, rounds, T)));
        let p = paths_text(&c);
        assert_eq!(p.iter().collect::<BTreeSet<_>>().len(), p.len(), "{text}");
        assert!(c.warnings.is_empty());
    }
    // A flag-clear (upgrade) card with two seats at one path decodes with a
    // warning (spec §4: `upgrade` only warns, *default*; errata E22).
    let c = chunks(&vec_chunks("m6_pay_vec_f217_decode")).unwrap();
    assert_eq!(
        c.warnings,
        vec![Warning::SharedOriginPath {
            a: 0,
            b: 1,
            path: "m/48'/1'/0'/2'".into()
        }]
    );
}

// ---- seats ---------------------------------------------------------------------

#[test]
fn m6_pay_m_mismatch_refused() {
    let sorted = keyless(SORTED3);
    for (letters, m) in [(vec![1u8, 0, 2, 3], 4usize), (vec![1, 0], 2), (vec![5], 1)] {
        let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
        h.seat_map = SeatMap::Written(letters);
        assert_eq!(
            dec(&raw_card(&h, &conv(&sorted, None, T))).unwrap_err(),
            Error::SeatCountMismatch { m, n: 3 }
        );
    }
    let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
    h.seat_map = SeatMap::Written(vec![1, 0, 2]);
    assert_eq!(
        ok(&raw_card(&h, &conv(&sorted, None, T))).seat_letters,
        [1, 0, 2]
    );
    let (_, j) = vector("m6_pay_vec_m_mismatch_refused", "m6_pay_m_mismatch_refused");
    assert_eq!(
        refusal(&j, "main"),
        Error::SeatCountMismatch { m: 4, n: 3 }.to_string()
    );
}

#[test]
fn m6_pay_implied_identity_map() {
    for k in [1u8, 3, 16] {
        let d = keyless(&if k == 1 {
            "wpkh(@0)".to_owned()
        } else {
            c6::sorted_k(k)
        });
        let c = ok(&conv_card(&d, NO_AXIS));
        assert_eq!(c.header.seat_map, SeatMap::Identity);
        assert_eq!(c.seat_letters, (0..k).collect::<Vec<_>>(), "{k}");
    }
    let (_, j) = vector(
        "m6_pay_vec_identity_map_abcd",
        "m6_pay_implied_identity_map",
    );
    assert_eq!(
        j["decode"]["main"]["seat_letters"],
        serde_json::json!(["A", "B", "C", "D"])
    );
    assert_eq!(j["decode"]["main"]["header"]["seat_map"], "identity");
}

#[test]
fn m6_pay_seatflag_n_gt16_refused() {
    let d = keyless(&c6::sorted_k(17));
    assert_eq!(
        dec(&conv_card(&d, NO_AXIS)).unwrap_err(),
        Error::SeatLetterFlagTooManySeats(17)
    );
    // The same card with its map written decodes.
    let mut h = header(&d, NO_AXIS, none().0, 1, true);
    h.seat_map = SeatMap::Written((0..17u8).map(|i| i % 16).rev().collect());
    assert!(dec(&raw_card(&h, &conv(&d, None, T))).is_ok());
    let (_, j) = vector(
        "m6_pay_vec_identity_map_n17_refused",
        "m6_pay_seatflag_n_gt16_refused",
    );
    assert_eq!(
        refusal(&j, "main"),
        Error::SeatLetterFlagTooManySeats(17).to_string()
    );
}

#[test]
fn m6_pay_vec_identity_map_family() {
    let row = "m6_pay_vec_identity_map_family";
    let (tags, abcd) = vector("m6_pay_vec_identity_map_abcd", row);
    assert!(tags.is_empty(), "{tags:?}");
    let (_, acbd) = vector("m6_pay_vec_identity_map_acbd", row);
    let (_, written) = vector("m6_pay_vec_identity_map_written_refused", row);
    let (_, n17) = vector("m6_pay_vec_identity_map_n17_refused", row);
    assert_eq!(abcd["decode"]["main"]["ok"], true);
    assert_eq!(
        acbd["decode"]["main"]["seat_letters"],
        serde_json::json!(["A", "C", "B", "D"])
    );
    assert_eq!(
        refusal(&written, "main"),
        Error::WrittenIdentityMap.to_string()
    );
    assert_eq!(
        refusal(&n17, "main"),
        Error::SeatLetterFlagTooManySeats(17).to_string()
    );
    // The flag saves 5 + 4·4 = 21 header bits against the written-out map.
    let lh_flag = abcd["decode"]["main"]["lh"].as_u64().unwrap();
    let d = keyless(IDENTITY4);
    let h = header(&d, HEIGHT, none().0, 1, true);
    assert_eq!(h.encode(&CardRows).unwrap().bit_len() as u64, lh_flag);
    let written_bits = c6::written_identity_bits(&h, 4);
    assert_eq!(written_bits.bit_len() as u64, lh_flag + 21);
    assert_eq!(
        c6::vectors()
            .iter()
            .filter(|v| v.trace_rows.contains(&row))
            .count(),
        4
    );
}

#[test]
fn m6_pay_bundle_child_two_seats_refused() {
    let sorted = keyless(SORTED3);
    let child = |letter: u8| BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: letter,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    };
    for (map, refused) in [
        (vec![0u8, 10, 10], true),
        (vec![10, 1, 10], true),
        (vec![0, 1, 2], false),
    ] {
        let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
        h.seat_map = SeatMap::Written(map.clone());
        h.bundle = Some(vec![child(10)]);
        let r = dec(&raw_card(&h, &conv(&sorted, None, T)));
        if refused {
            assert_eq!(r.unwrap_err(), Error::BundleChildTwoSeats(10), "{map:?}");
        } else {
            assert!(r.is_ok(), "{map:?}: {:?}", r.err());
        }
    }
    // One seat with the child letter decoded here until M10a. Spec §3 L1555
    // (the hot-seat decode rule, M10a) now refuses it when that seat fails
    // the hot-seat test, which every `sortedmulti` seat does (rule 2).
    let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
    h.seat_map = SeatMap::Written(vec![0, 10, 1]);
    h.bundle = Some(vec![child(10)]);
    assert_eq!(
        dec(&raw_card(&h, &conv(&sorted, None, T))).unwrap_err(),
        Error::BundleChildSeatNotHot {
            letter: 'K',
            seat: 1,
            rule: 2
        }
    );
    let (_, j) = vector(
        "m6_pay_vec_bundle_child_two_seats_refused",
        "m6_pay_bundle_child_two_seats_refused",
    );
    assert_eq!(
        refusal(&j, "main"),
        Error::BundleChildTwoSeats(10).to_string()
    );
}

fn with_tail(p: &[u32], tail: &[(bool, u32)]) -> OriginPath {
    let mut o = hardened(p);
    o.components.extend(
        tail.iter()
            .map(|&(hardened, value)| PathComponent { hardened, value }),
    );
    o
}

#[test]
fn m6_pay_same_letter_paths_refused() {
    let sorted = keyless(SORTED3);
    let base = [48, 1, 0, 2];
    let other = hardened(&[48, 1, 2, 2]);
    for (p1, letters, refused) in [
        // One extends the other by unhardened steps: refused.
        (with_tail(&base, &[(false, 5)]), [0u8, 0, 1], true),
        (with_tail(&base, &[(false, 5), (false, 0)]), [0, 0, 1], true),
        // Equal paths: refused (the same key).
        (hardened(&base), [0, 0, 1], true),
        // A hardened step apart: admitted.
        (with_tail(&base, &[(true, 5)]), [0, 0, 1], false),
        (hardened(&[48, 1, 1, 2]), [0, 0, 1], false),
        // Different letters: the rule does not apply.
        (with_tail(&base, &[(false, 5)]), [0, 1, 2], false),
    ] {
        let d = with_decl(
            &sorted,
            PathDecl {
                n: 3,
                paths: PathDeclPaths::Divergent(vec![hardened(&base), p1.clone(), other.clone()]),
            },
        );
        let mut h = header(&d, NO_AXIS, none().0, 1, false);
        h.seat_map = SeatMap::from_letters(letters.to_vec());
        let r = dec(&raw_card(&h, &d));
        if refused {
            assert_eq!(
                r.unwrap_err(),
                Error::SameLetterPaths {
                    a: 0,
                    b: 1,
                    letter: 0
                },
                "{p1:?}"
            );
        } else {
            assert!(r.is_ok(), "{p1:?} {letters:?}: {:?}", r.err());
        }
    }
    // Exception (r21 I2): differing Fingerprints TLV entries are different
    // seeds, so two same-letter seats at one path decode, with no
    // shared-path warning (spec PR 50 item (11), journeys r6 J5 N4: the
    // warning is left out when the card declares the two seats different
    // fingerprints).
    let mut d = with_decl(
        &keyed(SORTED3),
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Divergent(vec![hardened(&base), hardened(&base), other.clone()]),
        },
    );
    let mut h = header(&d, NO_AXIS, none().0, 1, false);
    h.seat_map = SeatMap::Written(vec![0, 0, 1]);
    let c = chunked_card(&h, &d).unwrap();
    assert_eq!(c.warnings.len(), 0);
    // The same fingerprint: the rule applies again.
    if let Some(f) = d.tlv.fingerprints.as_mut() {
        f[1].1 = f[0].1;
    }
    assert_eq!(
        chunked_card(&h, &d).unwrap_err(),
        Error::SameLetterPaths {
            a: 0,
            b: 1,
            letter: 0
        }
    );
    // Only one of the two seats has a Fingerprints TLV entry: the exception
    // needs both, so the rule applies (errata, "Other readings pinned by M6").
    let mut d1 = with_decl(
        &keyed(SORTED3),
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Divergent(vec![hardened(&base), hardened(&base), other.clone()]),
        },
    );
    if let Some(f) = d1.tlv.fingerprints.as_mut() {
        f.retain(|e| e.0 != 1);
        assert_eq!(f.len(), 2);
    } else {
        panic!("keyed cards carry fingerprints");
    }
    assert_eq!(
        chunked_card(&h, &d1).unwrap_err(),
        Error::SameLetterPaths {
            a: 0,
            b: 1,
            letter: 0
        }
    );
    let (_, j) = vector(
        "m6_pay_vec_same_letter_paths_refused",
        "m6_pay_same_letter_paths_refused",
    );
    assert_eq!(
        refusal(&j, "testnet"),
        Error::SameLetterPaths {
            a: 0,
            b: 1,
            letter: 0
        }
        .to_string()
    );
}

// ---- the template -------------------------------------------------------------

#[test]
fn m6_pay_u_mismatch_refused() {
    let sorted = keyless(SORTED3);
    for u in [2u8, 16] {
        let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
        h.units = u;
        assert_eq!(
            dec(&raw_card(&h, &conv(&sorted, None, T))).unwrap_err(),
            Error::UnitCountMismatch { header: u, walk: 1 }
        );
    }
    let oh = keyless(OWNER_HEIR);
    let mut h = header(&oh, HEIGHT, none().0, 1, true);
    h.units = 1;
    assert_eq!(
        dec(&raw_card(&h, &conv(&oh, None, T))).unwrap_err(),
        Error::UnitCountMismatch { header: 1, walk: 2 }
    );
    let (_, j) = vector("m6_pay_vec_u_mismatch_refused", "m6_pay_u_mismatch_refused");
    assert_eq!(
        refusal(&j, "main"),
        Error::UnitCountMismatch { header: 2, walk: 1 }.to_string()
    );
}

#[test]
fn m6_pay_units_gt16_refused() {
    let s = vec_chunks("m6_pay_vec_units_gt16_refused");
    assert_eq!(chunks(&s).unwrap_err(), Error::TooManyUnits(17));
}

#[test]
fn m6_pay_older_bits_refused() {
    let base = keyless(OLDER_HEIR);
    for (v, refused) in [
        (65_536 + 144, true),
        ((1 << 23) | 144, true),
        ((1 << 31) | 144, true),
        (0, true),
        (1 << 22, true),
        (144, false),
        ((1 << 22) | 144, false),
        (65_535, false),
    ] {
        let d = c6::set_older(&base, v);
        let mut h = header(&base, NO_AXIS, none().0, 1, true);
        h.units = 2;
        let r = dec(&raw_card(&h, &conv(&d, None, T)));
        if refused {
            assert_eq!(r.unwrap_err(), Error::OlderBits(v), "{v:#x}");
        } else {
            assert!(r.is_ok(), "{v:#x}: {:?}", r.err());
        }
    }
    let (_, j) = vector("m6_pay_vec_older_bits_refused", "m6_pay_older_bits_refused");
    assert_eq!(refusal(&j, "main"), Error::OlderBits(65_680).to_string());
}

fn lock(tag: Tag, v: u32) -> Node {
    Node {
        tag,
        body: Body::Timelock(v),
    }
}

fn node(tag: Tag, children: Vec<Node>) -> Node {
    Node {
        tag,
        body: Body::Children(children),
    }
}

fn key() -> Node {
    Node {
        tag: Tag::PkK,
        body: Body::KeyArg { index: 0 },
    }
}

#[test]
fn m6_pay_timelock_mixing_refused() {
    let ah = || lock(Tag::After, 900_000);
    let at = || lock(Tag::After, 1_800_000_000);
    let ob = || lock(Tag::Older, 144);
    let ot = || lock(Tag::Older, (1 << 22) | 144);
    let wsh = |n: Node| node(Tag::Wsh, vec![n]);
    let and = |a: Node, b: Node| node(Tag::AndV, vec![node(Tag::Verify, vec![a]), b]);
    let or = |a: Node, b: Node| node(Tag::OrI, vec![a, b]);
    let thresh = |k: u8, c: Vec<Node>| Node {
        tag: Tag::Thresh,
        body: Body::Variable { k, children: c },
    };
    for (what, tree, mixed) in [
        (
            "height and time after on one path",
            wsh(and(ah(), and(at(), key()))),
            true,
        ),
        (
            "block and time older on one path",
            wsh(and(ob(), and(ot(), key()))),
            true,
        ),
        (
            "height and time after on two paths",
            wsh(or(and(ah(), key()), and(at(), key()))),
            false,
        ),
        (
            "absolute and relative of any kinds",
            wsh(and(ah(), and(ot(), key()))),
            false,
        ),
        (
            "time after and block older",
            wsh(and(at(), and(ob(), key()))),
            false,
        ),
        (
            "thresh(2) over both after kinds",
            wsh(thresh(2, vec![key(), ah(), at()])),
            true,
        ),
        (
            "thresh(3) of key, height, time",
            wsh(thresh(3, vec![key(), ah(), at()])),
            true,
        ),
        (
            "thresh(1) over both after kinds",
            wsh(thresh(1, vec![key(), ah(), at()])),
            false,
        ),
        (
            "andor pair and Z",
            wsh(node(Tag::AndOr, vec![ah(), key(), and(at(), key())])),
            false,
        ),
        (
            "andor X and Y",
            wsh(node(Tag::AndOr, vec![ah(), and(at(), key()), key()])),
            true,
        ),
        (
            "tap leaves apart",
            Node {
                tag: Tag::Tr,
                body: Body::Tr {
                    internal_key: md_codec::tree::InternalKey::NumsPoint,
                    tree: Some(Box::new(node(
                        Tag::TapTree,
                        vec![and(ah(), key()), and(at(), key())],
                    ))),
                },
            },
            false,
        ),
        (
            "a 0 alternative",
            wsh(or(node(Tag::False, vec![]), and(ah(), key()))),
            false,
        ),
    ] {
        assert_eq!(template_mixes_timelocks(&tree), mixed, "{what}");
    }
    // On a card.
    let s = vec_card("m6_pay_vec_timelock_mixing_refused");
    assert_eq!(dec(&s).unwrap_err(), Error::TimelockMixing);
    assert!(template_mixes_timelocks(&keyless(MIXED).tree));
    vector(
        "m6_pay_vec_timelock_mixing_refused",
        "m6_pay_timelock_mixing_refused",
    );
}

// ---- the epoch axis --------------------------------------------------------------

#[test]
fn m6_hdr_delta_blocks_presence() {
    // delta_blocks is present iff some slot produces a height after() (a
    // template after(), a to-deadline of a block older(), an
    // add-deadline-height) or the owner opted in (spec §3).
    let oh = keyless(OWNER_HEIR);
    let older = keyless(OLDER_HEIR);
    let multi = keyless(MULTI3);
    // The template's after().
    assert_eq!(
        dec(&conv_card(&oh, NO_AXIS)).unwrap_err(),
        Error::DeltaMissing("height")
    );
    assert!(dec(&conv_card(&oh, HEIGHT)).is_ok());
    // A to-deadline of a block older().
    assert!(matches!(
        dec(&conv_rows(&older, NO_AXIS, &["keep to-deadline:0"])).unwrap_err(),
        Error::OpRefused { .. }
    ));
    assert!(dec(&conv_rows(&older, HEIGHT_ANCHORED, &["keep to-deadline:0"])).is_ok());
    // An add-deadline-height.
    assert!(matches!(
        dec(&conv_rows(&multi, NO_AXIS, &["add-deadline-height:+1"])).unwrap_err(),
        Error::OpRefused { .. }
    ));
    assert!(
        dec(&conv_rows(
            &multi,
            HEIGHT_ANCHORED,
            &["add-deadline-height:+1"]
        ))
        .is_ok()
    );
    // The opt-in: nothing produces one, the delta is admitted.
    assert!(dec(&conv_card(&multi, HEIGHT_ANCHORED)).is_ok());
    // delta_seconds likewise.
    let time = keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))");
    assert_eq!(
        dec(&conv_card(&time, HEIGHT_ANCHORED)).unwrap_err(),
        Error::DeltaMissing("time")
    );
    let t = EpochAxis {
        delta_time: Some(31_536_000),
        ..NO_AXIS
    };
    assert!(dec(&conv_card(&time, t)).is_ok());
    vector(
        "m6_pay_vec_delta_absent_refused",
        "m6_hdr_delta_blocks_presence",
    );
}

#[test]
fn m6_hdr_anchor_presence() {
    // anchor_k is present iff delta_k is and the template has no after() of
    // kind k (spec §3).
    let oh = keyless(OWNER_HEIR);
    let multi = keyless(MULTI3);
    let ax = |dh: bool, ah: bool, dt: bool, at: bool| EpochAxis {
        delta_height: dh.then_some(52_560),
        anchor_height: ah.then_some(900_000),
        delta_time: dt.then_some(31_536_000),
        anchor_time: at.then_some(1_800_000_000),
    };
    for (d, text, has_after) in [(&oh, "owner-heir", true), (&multi, "multi", false)] {
        for dh in [false, true] {
            for ah in [false, true] {
                let r = dec(&conv_card(d, ax(dh, ah, false, false)));
                let valid = if has_after { dh && !ah } else { dh == ah };
                assert_eq!(r.is_ok(), valid, "{text} {dh} {ah}: {:?}", r.err());
            }
        }
        // The time kind on a template with no time after().
        assert!(
            dec(&conv_card(d, ax(has_after, false, true, true))).is_ok(),
            "{text}"
        );
        assert_eq!(
            dec(&conv_card(d, ax(has_after, false, false, true))).unwrap_err(),
            Error::AnchorWithoutDelta("time"),
            "{text}"
        );
    }
    vector(
        "m6_pay_vec_anchor_beside_after_refused",
        "m6_hdr_anchor_presence",
    );
    vector("m6_pay_vec_unused_delta", "m6_hdr_anchor_presence");
}

#[test]
fn m6_pay_delta_absent_needed_refused() {
    let s = vec_card("m6_pay_vec_delta_absent_refused");
    assert_eq!(dec(&s).unwrap_err(), Error::DeltaMissing("height"));
    let (_, j) = vector(
        "m6_pay_vec_delta_absent_refused",
        "m6_pay_delta_absent_needed_refused",
    );
    assert_eq!(
        refusal(&j, "main"),
        Error::DeltaMissing("height").to_string()
    );
}

#[test]
fn m6_pay_anchor_misplaced_refused() {
    assert_eq!(
        dec(&vec_card("m6_pay_vec_anchor_without_delta_refused")).unwrap_err(),
        Error::AnchorWithoutDelta("height")
    );
    assert_eq!(
        dec(&vec_card("m6_pay_vec_anchor_beside_after_refused")).unwrap_err(),
        Error::AnchorBesideTemplateAfter("height")
    );
    // A time anchor beside a template time after().
    let time = keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))");
    let a = EpochAxis {
        delta_time: Some(31_536_000),
        anchor_time: Some(1_700_000_000),
        ..NO_AXIS
    };
    assert_eq!(
        dec(&conv_card(&time, a)).unwrap_err(),
        Error::AnchorBesideTemplateAfter("time")
    );
    for name in [
        "m6_pay_vec_anchor_without_delta_refused",
        "m6_pay_vec_anchor_beside_after_refused",
    ] {
        vector(name, "m6_pay_anchor_misplaced_refused");
    }
}

#[test]
fn m6_pay_delta_without_anchor_refused() {
    assert_eq!(
        dec(&vec_card("m6_pay_vec_delta_without_anchor_refused")).unwrap_err(),
        Error::DeltaWithoutAnchor("height")
    );
    let t = EpochAxis {
        delta_time: Some(31_536_000),
        ..NO_AXIS
    };
    assert_eq!(
        dec(&conv_card(&keyless(MULTI3), t)).unwrap_err(),
        Error::DeltaWithoutAnchor("time")
    );
    vector(
        "m6_pay_vec_delta_without_anchor_refused",
        "m6_pay_delta_without_anchor_refused",
    );
}

#[test]
fn m6_pay_unused_delta_admitted() {
    let c = ok(&vec_card("m6_pay_vec_unused_delta"));
    let ev = c.evaluator();
    assert!(ev.axis().has_axis());
    assert!(ev.epoch_exists(1), "epochs by branch only");
    assert_eq!(ev.member(1, 0).unwrap().chain, 2);
    vector("m6_pay_vec_unused_delta", "m6_pay_unused_delta_admitted");
}

#[test]
fn m6_pay_no_epoch_axis() {
    // Valid exactly when no slot produces an after().
    let c = ok(&vec_card("m6_pay_vec_no_epoch_axis"));
    assert_eq!(
        c.evaluator().member(1, 0).unwrap_err(),
        Error::NoEpochAxis(1)
    );
    assert!(c.evaluator().member(0, 0).unwrap().valid);
    // An older()-only template, and add-wait rows, have no after() either.
    assert!(dec(&conv_card(&keyless(OLDER_HEIR), NO_AXIS)).is_ok());
    assert!(dec(&conv_rows(&keyless(MULTI3), NO_AXIS, &["add-wait:144"])).is_ok());
    // A template after() with no axis is refused.
    assert!(dec(&conv_card(&keyless(OWNER_HEIR), NO_AXIS)).is_err());
    vector("m6_pay_vec_no_epoch_axis", "m6_pay_no_epoch_axis");
}

#[test]
fn m6_pay_horizon_no_epoch_axis_refused() {
    let multi = keyless(MULTI3);
    for (axis, refused) in [
        (NO_AXIS, true),
        (HEIGHT_ANCHORED, false),
        (
            EpochAxis {
                delta_time: Some(31_536_000),
                anchor_time: Some(1_800_000_000),
                ..NO_AXIS
            },
            false,
        ),
    ] {
        let mut h = header(&multi, axis, none().0, 1, true);
        h.horizon = Some(25);
        let r = dec(&raw_card(&h, &conv(&multi, None, T)));
        if refused {
            assert_eq!(r.unwrap_err(), Error::HorizonNoEpochAxis);
        } else {
            assert!(r.is_ok(), "{:?}", r.err());
        }
    }
    vector(
        "m6_pay_vec_horizon_no_axis_refused",
        "m6_pay_horizon_no_epoch_axis_refused",
    );
}

#[test]
fn m6_pay_add_deadline_kind_no_delta_refused() {
    let multi = keyless(MULTI3);
    match dec(&vec_card("m6_pay_vec_add_deadline_no_delta_refused")).unwrap_err() {
        Error::OpRefused {
            slot: 1, reason, ..
        } => {
            assert!(reason.contains("height deadline function"), "{reason}")
        }
        e => panic!("{e}"),
    }
    // add-deadline-time beside a height axis.
    match dec(&conv_rows(
        &multi,
        HEIGHT_ANCHORED,
        &["add-deadline-time:+1"],
    ))
    .unwrap_err()
    {
        Error::OpRefused { reason, .. } => assert!(reason.contains("time deadline function")),
        e => panic!("{e}"),
    }
    assert!(
        dec(&conv_rows(
            &multi,
            HEIGHT_ANCHORED,
            &["add-deadline-height:+1"]
        ))
        .is_ok()
    );
    vector(
        "m6_pay_vec_add_deadline_no_delta_refused",
        "m6_pay_add_deadline_kind_no_delta_refused",
    );
}

#[test]
fn m6_pay_epoch0_invalid_refused() {
    assert_eq!(
        dec(&vec_card("m6_pay_vec_epoch0_invalid_refused")).unwrap_err(),
        Error::Epoch0Invalid {
            slot: 1,
            cause: ": its `after(501,000,000)` is a height of 500,000,000 or above, which would read as a time; the largest `after()` height is 499,999,999".into(),
        }
    );
    // The same card with the row's shift at 0 epochs is not writable (shift
    // j = 0 is refused), so the control is the card with no row.
    let high = keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(499000000))))");
    let axis = EpochAxis {
        delta_height: Some(2_000_000),
        ..NO_AXIS
    };
    assert!(dec(&conv_card(&high, axis)).is_ok());
    // Slot 0 itself: an after() at the top of the height range decodes, and
    // a to-deadline that lands past it at epoch 0 does not.
    let older = keyless(OLDER_HEIR);
    let late_anchor = EpochAxis {
        delta_height: Some(52_560),
        anchor_height: Some(499_999_999),
        ..NO_AXIS
    };
    assert_eq!(
        dec(&conv_rows(&older, late_anchor, &["keep to-deadline:1"])).unwrap_err(),
        Error::Epoch0Invalid {
            slot: 1,
            cause: ": its `after(500,052,559)` is a height of 500,000,000 or above, which would read as a time; the largest `after()` height is 499,999,999".into(),
        }
    );
    vector(
        "m6_pay_vec_epoch0_invalid_refused",
        "m6_pay_epoch0_invalid_refused",
    );
}

#[test]
fn m6_pay_epoch0_time_above_bound_refused() {
    assert_eq!(
        dec(&vec_card("m6_pay_vec_epoch0_time_above_bound_refused")).unwrap_err(),
        Error::Epoch0Invalid {
            slot: 1,
            cause: ": its `after(2,200,000,000)` is a time above 2,147,483,647 (2³¹ − 1), the largest `after()` time".into(),
        }
    );
    // An add-deadline-time past 2^31 − 1 at epoch 0.
    let multi = keyless(MULTI3);
    let t = EpochAxis {
        delta_time: Some(200_000_000),
        anchor_time: Some(2_000_000_000),
        ..NO_AXIS
    };
    assert_eq!(
        dec(&conv_rows(&multi, t, &["add-deadline-time:+1"])).unwrap_err(),
        Error::Epoch0Invalid {
            slot: 1,
            cause: ": its `after(2,200,000,000)` is a time above 2,147,483,647 (2³¹ − 1), the largest `after()` time".into(),
        }
    );
    assert!(dec(&conv_rows(&multi, t, &["add-deadline-time:0"])).is_ok());
    vector(
        "m6_pay_vec_epoch0_time_above_bound_refused",
        "m6_pay_epoch0_time_above_bound_refused",
    );
}

#[test]
fn m6_pay_no_path_slot_card_decodes() {
    let c = ok(&vec_card("m6_pay_vec_no_path_slot"));
    let ev = c.evaluator();
    assert_eq!(ev.slot_count(), 3);
    assert_eq!(ev.slot_refusal(1), Some(&Error::NoSpendingPath { slot: 1 }));
    assert_eq!(
        ev.member(0, 1).unwrap_err(),
        Error::NoSpendingPath { slot: 1 }
    );
    assert!(ev.member(0, 0).unwrap().valid);
    assert!(ev.member(0, 2).unwrap().valid);
    // The writer's evaluator refuses the table.
    let rows = rows::resolve(&c.header.table, c.header.slots, &c.walk().units).unwrap();
    assert!(Evaluator::new(c.descriptor(), c.header.axis, rows).is_err());
    let (_, j) = vector(
        "m6_pay_vec_no_path_slot",
        "m6_pay_no_path_slot_card_decodes",
    );
    assert_eq!(
        j["decode"]["main"]["slot_refusals"][0]["slot"],
        serde_json::json!(1)
    );
}

// ---- vectors of the string and card layers -----------------------------------

#[test]
fn m6_pay_vec_valid16_refused() {
    let s = "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth";
    // The string layer passes it …
    let symbols = mr_codec::codex32::unwrap(s).unwrap();
    assert_eq!(symbols[0], mr_codec::layout::VERSION);
    assert_eq!(symbols[1..], [0u8; 15]);
    // … the card layer refuses it (with this release's header layout, at
    // its U field: errata E23).
    let e = dec(s).unwrap_err();
    assert_eq!(e, Error::UnitCountField(0));
    let (tags, j) = vector("m6_pay_vec_valid16_refused", "m6_pay_vec_valid16_refused");
    assert!(tags.is_empty(), "{tags:?}");
    assert_eq!(refusal(&j, "testnet"), e.to_string());
}

#[test]
fn m6_pay_vec_card_string_single() {
    let (tags, j) = vector(
        "m6_pay_vec_card_string_single",
        "m6_pay_vec_card_string_single",
    );
    assert!(tags.is_empty(), "{tags:?}");
    let s = vec_card("m6_pay_vec_card_string_single");
    assert_eq!(j["card"], s.as_str());
    let data = mr_codec::codex32::unwrap(&s).unwrap();
    assert!(data.len() <= 80);
    for net in [Network::Main, Network::Signet] {
        let c = decode_string(&s, net).unwrap();
        // The writer produces exactly this string from the decoded content.
        assert_eq!(encode_card(&c.header, c.descriptor(), net).unwrap(), s);
        assert_eq!(c.evaluator().slot_count(), 17);
    }
}

// ---- the refusal order -----------------------------------------------------------

#[test]
fn m6_pay_vec_refusal_order() {
    let row = "m6_pay_vec_refusal_order";
    let get = |name: &str| {
        let (_, j) = vector(name, row);
        (vec_card(name), refusal(&j, "main"))
    };
    // (1) the header before the payload.
    let (s, r) = get("m6_pay_vec_refusal_order_header");
    assert_eq!(r, Error::HorizonNoEpochAxis.to_string());
    let syms = mr_codec::codex32::unwrap(&s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    let run = BitRun::from_symbols(&syms[hd.symbols..]).unwrap();
    assert_eq!(
        card::decode_payload_run(&run, &hd.header, PayloadForm::Single, Network::Main).unwrap_err(),
        Error::UnknownTlv(5),
        "its payload fails too"
    );
    // (2) the payload before U.
    let (s, r) = get("m6_pay_vec_refusal_order_payload");
    assert_eq!(r, Error::UnknownTlv(5).to_string());
    // md-codec refuses the field too: U is read past it.
    let mut opts = md_codec::DecodeOpts::default();
    opts.allow_unknown_fields = true;
    let (hd, d) = vector_payload_with(&s, Network::Main, opts);
    assert_eq!(d.tlv.unknown.len(), 1);
    assert_eq!(hd.units, 2);
    assert_eq!(unit_walk(&d).unwrap().units.len(), 1, "U fails too");
    // The version before the field (spec of the version rule, sections 3 and
    // 11): the same card with md1 version 2.
    let syms = mr_codec::codex32::unwrap(&s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    let run = BitRun::from_symbols(&syms[hd.symbols..]).unwrap();
    let v2 = splice(&run, 0, 5, &[false, false, false, true, false]);
    assert_eq!(
        dec(&raw_string(&hd.header, &v2, 0)).unwrap_err(),
        Error::UnknownMd1Version(2),
        "its field and its U fail too"
    );
    // (3) U before resolve and the evaluator.
    let (s, r) = get("m6_pay_vec_refusal_order_u");
    assert_eq!(
        r,
        Error::UnitCountMismatch { header: 3, walk: 2 }.to_string()
    );
    let (hd3, d3) = vector_payload(&s, Network::Main);
    let walk = unit_walk(&d3).unwrap();
    assert_eq!(walk.units.len(), 2);
    assert!(matches!(
        rows::resolve(&hd3.table, hd3.slots, &walk.units),
        Err(Error::RowWidth { .. })
    ));
    // (4) resolve before the evaluator.
    let (s, r) = get("m6_pay_vec_refusal_order_resolve");
    assert!(r.contains("scale on a unit with no older()"), "{r}");
    let syms = mr_codec::codex32::unwrap(&s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    let SlotTable::Rows(raw) = hd.header.table.clone() else {
        panic!("rows form")
    };
    assert!(Evaluator::from_walk(walk.clone(), hd.header.axis, raw).is_err());
    // … and with that row fixed the evaluator refuses (no delta).
    let oh = keyless(OWNER_HEIR);
    assert_eq!(
        dec(&conv_rows(&oh, NO_AXIS, &["keep open"])).unwrap_err(),
        Error::DeltaMissing("height")
    );
    // (5) the evaluator before the epoch axis.
    let (_, r) = get("m6_pay_vec_refusal_order_evaluator");
    assert!(r.contains("time deadline function"), "{r}");
    let two = keyless("wsh(or_d(pk(@0),pk(@1)))");
    let delta_only = EpochAxis {
        delta_height: Some(52_560),
        ..NO_AXIS
    };
    assert_eq!(
        dec(&conv_rows(&two, delta_only, &["keep keep"])).unwrap_err(),
        Error::DeltaWithoutAnchor("height"),
        "its epoch axis fails too"
    );
    // (6) the seats before the template: m = 4 against n = 3, and U = 2 on a
    // one-unit template.
    let (s, r) = get("m6_pay_vec_refusal_order_seats");
    assert_eq!(r, Error::SeatCountMismatch { m: 4, n: 3 }.to_string());
    let (hd, d) = vector_payload(&s, Network::Main);
    assert_eq!(d.n, 3);
    assert_eq!(hd.units, 2);
    assert_eq!(unit_walk(&d).unwrap().units.len(), 1, "U fails too");
}

/// A convention vector's header and its payload, as md-codec decodes the
/// P⁺ rebuilt by [`oracle_pplus`] (not by `mr_codec::card`).
fn vector_payload(s: &str, net: Network) -> (mr_codec::header::Header, Descriptor) {
    vector_payload_with(s, net, md_codec::DecodeOpts::default())
}

fn vector_payload_with(
    s: &str,
    net: Network,
    opts: md_codec::DecodeOpts,
) -> (mr_codec::header::Header, Descriptor) {
    let syms = mr_codec::codex32::unwrap(s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    let run = BitRun::from_symbols(&syms[hd.symbols..]).unwrap().to_bits();
    let pp = oracle_pplus(&run, hd.header.rounds.as_deref(), net);
    let r = BitRun::from_bits(&pp);
    // md-codec's reader tolerates the carried run's zero pad.
    let d = md_codec::decode_payload_with_opts(r.bytes(), r.bit_len(), opts).unwrap();
    (hd.header, d)
}

/// P⁺ from a path-less carried run, by the spec's construction (§3): the
/// md1 header with its divergent bit set when n ≥ 2, n, the n rebuilt
/// paths `m/Pr'/coin'/(32·r + i)'` (one shared path when n = 1), then the
/// carried bits from bit 16 on.
fn oracle_pplus(carried: &[bool], rounds: Option<&[SeatRound]>, net: Network) -> Vec<bool> {
    let n = carried[7..12]
        .iter()
        .fold(0u32, |a, &b| a * 2 + u32::from(b))
        + 1;
    let coin = if net == Network::Main { 0 } else { 1 };
    let mut w = BitWriter::new();
    for &b in &carried[..6] {
        w.write_bits(u64::from(b), 1);
    }
    w.write_bits(u64::from(n >= 2), 1);
    w.write_bits(u64::from(n - 1), 5);
    let n_paths = if n == 1 { 1 } else { n };
    for i in 0..n_paths {
        let r = rounds
            .and_then(|r| r.iter().find(|e| u32::from(e.seat) == i))
            .map_or(0, |e| e.round);
        w.write_bits(3, 4);
        for v in [PURPOSE_NUMBER, coin, 32 * r + i] {
            w.write_bits(1, 1);
            md_codec::varint::write_varint(&mut w, v).unwrap();
        }
    }
    for &b in &carried[16..] {
        w.write_bits(u64::from(b), 1);
    }
    let n = w.bit_len();
    BitRun::new(&w.into_bytes(), n).unwrap().to_bits()
}

fn bit_string(bits: &[bool]) -> String {
    bits.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

#[test]
fn m6_pay_committed_pplus_oracle() {
    // M6 review m4: the committed path-convention vectors' bits are checked
    // against an oracle that is not their generator. From the committed
    // card string alone (read from disk): the carried bits after the
    // header's pad are p_bits then pad_bits zeros; P⁺ built by the spec's
    // construction from those bits is p_plus_bits; and the (0, 0) md1
    // string, read by md-codec's own codex32 layer, carries exactly P⁺ then
    // a zero pad under 5 bits.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("manifest.json"))
            .unwrap()
            .replace("\r\n", "\n"),
    )
    .unwrap();
    let mut checked = 0;
    let mut md1_checked = 0;
    for e in manifest["vectors"].as_array().unwrap() {
        let name = e["name"].as_str().unwrap();
        if !name.starts_with("m6_pay_vec_") {
            continue;
        }
        let j: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{name}.json")))
                .unwrap()
                .replace("\r\n", "\n"),
        )
        .unwrap();
        // The convention vectors (decoded on mainnet and signet; they were
        // the Q35-tagged ones until spec PR 35 closed Q35).
        if j["decode"].get("main").is_none() {
            continue;
        }
        let Some(card) = j["card"].as_str() else {
            continue;
        };
        for (net_name, dj) in j["decode"].as_object().unwrap() {
            if dj["ok"] != true {
                continue;
            }
            let net = match net_name.as_str() {
                "main" => Network::Main,
                "signet" => Network::Signet,
                "testnet" => Network::Testnet,
                o => panic!("{o}"),
            };
            let syms = mr_codec::codex32::unwrap(card).unwrap();
            let all = BitRun::from_symbols(&syms).unwrap().to_bits();
            let lh = dj["lh"].as_u64().unwrap() as usize;
            let carried = &all[lh.div_ceil(5) * 5..];
            let p_bits = dj["p_bits"].as_str().unwrap();
            let p_len = dj["p_total_bits"].as_u64().unwrap() as usize;
            assert_eq!(p_bits.len(), p_len, "{name}");
            assert_eq!(bit_string(&carried[..p_len]), p_bits, "{name} {net_name}");
            assert!(carried[p_len..].iter().all(|b| !b), "{name}");
            assert_eq!(
                carried.len() - p_len,
                dj["pad_bits"].as_u64().unwrap() as usize,
                "{name}"
            );
            let rounds: Option<Vec<SeatRound>> = dj["header"]["rounds"].as_array().map(|a| {
                a.iter()
                    .map(|r| SeatRound {
                        seat: r["seat"].as_u64().unwrap() as u8,
                        round: r["round"].as_u64().unwrap() as u32,
                    })
                    .collect()
            });
            let pp = oracle_pplus(&carried[..p_len], rounds.as_deref(), net);
            let pp_bits = dj["p_plus_bits"].as_str().unwrap();
            assert_eq!(bit_string(&pp), pp_bits, "{name} {net_name}");
            assert_eq!(pp.len(), dj["p_plus_total_bits"].as_u64().unwrap() as usize);
            let strings = dj["md1_00"]["strings"].as_array().unwrap();
            if strings.len() == 1 {
                let (b, n) =
                    md_codec::codex32::unwrap_string(strings[0].as_str().unwrap()).unwrap();
                let md = BitRun::new(&b, n).unwrap().to_bits();
                assert_eq!(bit_string(&md[..pp.len()]), pp_bits, "{name}");
                assert!(md.len() - pp.len() < 5 && md[pp.len()..].iter().all(|b| !b));
                md1_checked += 1;
            }
            checked += 1;
        }
    }
    eprintln!("oracle: {checked} vector decodes, {md1_checked} md1 strings");
    assert!(checked >= 16, "{checked}");
    assert!(md1_checked >= 16, "{md1_checked}");
}

// ---- corpus --------------------------------------------------------------------------

#[test]
fn m6_pay_corpus_refusal_kinds() {
    use std::mem::discriminant;
    let required = [
        Error::CarriedPathUnderConvention,
        Error::OriginOverrideUnderConvention,
        Error::UseSiteOverrideTlv,
        Error::UnknownTlv(0),
        Error::UseSiteNotStandard(String::new()),
        Error::UnknownMd1Version(0),
        Error::MissingOrigin(0),
        Error::PayloadDecode(String::new()),
        Error::PayloadNotCanonical,
        Error::PayloadPadding { bits: 0, max: 0 },
        Error::TotalBitsCap { which: "", bits: 0 },
        Error::ConventionWrittenOut,
        Error::SeatLetterFlagTooManySeats(0),
        Error::SeatCountMismatch { m: 0, n: 0 },
        Error::UnitCountMismatch { header: 0, walk: 0 },
        Error::RoundsSeatNotBelowN { seat: 0, n: 0 },
        Error::BundleChildTwoSeats(0),
        Error::SameLetterPaths {
            a: 0,
            b: 0,
            letter: 0,
        },
        Error::HorizonNoEpochAxis,
        Error::AnchorWithoutDelta(""),
        Error::AnchorBesideTemplateAfter(""),
        Error::DeltaWithoutAnchor(""),
        Error::TimelockMixing,
        Error::Epoch0Invalid {
            slot: 0,
            cause: String::new(),
        },
        Error::TooManyUnits(0),
        Error::OlderBits(0),
        Error::DeltaMissing(""),
        Error::OpRefused {
            slot: 0,
            unit: 0,
            op: String::new(),
            reason: String::new(),
        },
    ];
    let mut covered = Vec::new();
    let mut names = BTreeSet::new();
    for v in c6::vectors() {
        assert!(names.insert(v.name), "{} twice", v.name);
        assert!(v.name.starts_with("m6_pay_vec_"), "{}", v.name);
        for &net in v.networks {
            if let Err(e) = c6::decode_input(&v.input, net) {
                covered.push(discriminant(&e));
            }
        }
    }
    for e in &required {
        assert!(
            covered.contains(&discriminant(e)),
            "no vector refuses with {e:?}"
        );
    }
}

#[test]
fn m6_pay_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (manifest, files) = corpus_cached();
    let names: Vec<&str> = c6::vectors().iter().map(|v| v.name).collect();
    assert!(names.len() >= 45, "{}", names.len());
    for name in names {
        let e = manifest.vectors.iter().find(|v| v.name == name).unwrap();
        assert!(e.provisional.is_empty(), "{name}");
        // M6's rows, or spec PR 35's purpose-number rows (its vectors are
        // M6 payload vectors).
        assert!(
            e.trace_rows
                .iter()
                .all(|r| r.starts_with("m6_") || r.starts_with("pr35_")),
            "{name}"
        );
        let f = files
            .iter()
            .find(|f| f.name == format!("{name}.json"))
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
    // No vector carries a tag: Q35 is closed (spec PR 35).
    for v in c6::vectors() {
        let e = manifest.vectors.iter().find(|e| e.name == v.name).unwrap();
        assert!(e.provisional.is_empty(), "{}", v.name);
    }
}

/// Whether `n` holds a key in md1's legacy `Check(pk_k|pk_h)` shape.
fn has_legacy_check(n: &Node) -> bool {
    let here = n.tag == Tag::Check
        && matches!(&n.body, Body::Children(c)
            if c.len() == 1 && matches!(c[0].tag, Tag::PkK | Tag::PkH));
    here || match &n.body {
        Body::Children(c) => c.iter().any(has_legacy_check),
        Body::Variable { children, .. } => children.iter().any(has_legacy_check),
        Body::Tr { tree: Some(t), .. } => has_legacy_check(t),
        _ => false,
    }
}

#[test]
fn m6_pay_legacy_check_admitted() {
    // FOLLOWUPS `mr-legacy-check-pk-wire-shape` (errata E21, owner ruling on
    // the M6 review's I1): md1's legacy Check(pk_k) key shape, which
    // pre-v0.30 md-cli and the toolkit wrote and which is already engraved,
    // decodes. md-codec's unadmitted re-serialisation keeps it, so spec §7's
    // `upgrade` embeds it with the template id and policy id unchanged.
    let bare = with_decl(&keyed(OWNER_HEIR), bip48_paths(2));
    let d = c6::legacy_check(&bare);
    assert!(has_legacy_check(&d.tree) && !has_legacy_check(&bare.tree));
    // The md1 it came from, as md-codec writes it (unadmitted).
    let (b, n) = md_codec::encode_payload_unadmitted(&d).unwrap();
    let md1: Vec<String> = match md_codec::codex32::wrap_payload(&b, n) {
        Ok(s) => vec![s],
        Err(_) => md_codec::chunk::split_unadmitted(&d).unwrap(),
    };
    let h = header(&d, HEIGHT, none().0, 1, false);
    let c = chunked_card(&h, &d).unwrap();
    // The card carries it unchanged …
    assert_eq!(c.descriptor(), &d);
    assert_eq!(c.payload.p, BitRun::new(&b, n).unwrap());
    // … its (0, 0) md1 is that md1, which stock md-codec reads back …
    let m = c.md1_00().unwrap();
    assert_eq!(m.strings, md1);
    let refs: Vec<&str> = m.strings.iter().map(String::as_str).collect();
    let back = if refs.len() == 1 {
        md_codec::decode_md1_string(refs[0]).unwrap()
    } else {
        md_codec::chunk::reassemble(&refs).unwrap()
    };
    assert_eq!(back, d);
    // … with the ids of the md1 it came from.
    assert_eq!(
        md_codec::compute_wallet_policy_id(c.descriptor()).unwrap(),
        md_codec::compute_wallet_policy_id(&d).unwrap()
    );
    assert_eq!(
        md_codec::identity::compute_wallet_descriptor_template_id(c.descriptor()).unwrap(),
        md_codec::identity::compute_wallet_descriptor_template_id(&d).unwrap()
    );
    // M3's renderer reads the shape as the bare key: member (0, 0) renders
    // exactly as the bare-key card's does.
    let cb = chunked_card(&header(&bare, HEIGHT, none().0, 1, false), &bare).unwrap();
    let render = |c: &Card| {
        let mem = c.evaluator().member(0, 0).unwrap();
        mr_codec::render::render_member(c.descriptor(), &mem, T)
            .unwrap()
            .receive
            .to_string()
    };
    assert_eq!(render(&c), render(&cb));
    // The committed vector (keyless, one string) is accepted too.
    let (_, j) = vector("m6_pay_vec_legacy_check_admitted", "m6_pay_bits_equal_p");
    assert_eq!(j["decode"]["testnet"]["ok"], true);
}

#[test]
fn m6_pay_create_writes_bare_keys() {
    // What mr's own writer is given for `create` comes from the template
    // parser, which goes through md-codec's canonical route: bare keys, never
    // the legacy Check shape (errata E21: only `upgrade` of an old md1 can
    // carry it).
    for text in [
        OWNER_HEIR, IDENTITY4, MIXED, NESTED, OLDER_HEIR, MULTI3, SORTED3,
    ] {
        assert!(!has_legacy_check(&keyed(text).tree), "{text}");
        assert!(!has_legacy_check(&keyless(text).tree), "{text}");
    }
    assert!(!has_legacy_check(
        &keyed("wsh(and_v(v:pkh(@0),pk(@1)))").tree
    ));
}

#[test]
fn m6_pay_encode_card_refuses_what_decode_refuses() {
    // The writer decodes what it writes: it refuses content decode refuses,
    // and a convention payload whose paths are not the convention's.
    let sorted = keyless(SORTED3);
    let mut h = header(&sorted, NO_AXIS, none().0, 1, true);
    assert!(encode_card(&h, &conv(&sorted, None, T), T).is_ok());
    assert!(encode_card(&h, &with_decl(&sorted, bip48_paths(3)), T).is_err());
    h.horizon = Some(20);
    assert_eq!(
        encode_card(&h, &conv(&sorted, None, T), T).unwrap_err(),
        Error::HorizonNoEpochAxis
    );
}

// ---- RA re-anchor to spec 5a12acd (plan §3 RA stage A) ---------------------

/// Convention cards of top-level `pkh(@0)` and `sh(wpkh(@0))`: stock md-codec
/// reads their carried runs at the BIP 44 and BIP 49 paths (md-codec's elided
/// canonical origin), `mr` at the `Pr` paths (spec §3; Q35).
#[test]
fn m6_pay_vec_pkh_shwpkh_bip44_49_vs_pr() {
    for (name, text, stock_path) in [
        ("m6_pay_vec_pkh_bip44_vs_pr", "pkh(@0)", "m/44'/0'/0'"),
        (
            "m6_pay_vec_shwpkh_bip49_vs_pr",
            "sh(wpkh(@0))",
            "m/49'/0'/0'",
        ),
    ] {
        let (tags, j) = vector(name, "m6_pay_vec_pkh_shwpkh_bip44_49_vs_pr");
        assert!(tags.is_empty(), "{name}: {tags:?}");
        for (net, coin) in [("main", 0), ("signet", 1)] {
            assert_eq!(
                j["decode"][net]["paths"],
                serde_json::json!([format!("m/{PURPOSE_NUMBER}'/{coin}'/0'")]),
                "{name} {net}"
            );
        }
        let stock = &j["stock_md_codec_on_carried_run"];
        assert_eq!(stock["ok"], true, "{name}");
        assert_eq!(stock["paths"], serde_json::json!([stock_path]), "{name}");
        let c = ok(&vec_card(name));
        assert_eq!(c.descriptor().tree, keyless(text).tree, "{name}");
    }
}

/// A card whose carried md1 version is 12 (md-codec's reserved value) is
/// refused by `mr`'s own check, under the path convention too, and
/// `card::md1_version` refuses its carried run (spec §3 "Versioning").
#[test]
fn m6_pay_vec_md1_version12_refused() {
    let (_, j) = vector(
        "m6_pay_vec_md1_version12_refused",
        "m6_pay_vec_md1_version12_refused",
    );
    for net in ["main", "signet"] {
        assert_eq!(
            refusal(&j, net),
            Error::UnknownMd1Version(12).to_string(),
            "{net}"
        );
    }
    let s = vec_card("m6_pay_vec_md1_version12_refused");
    assert_eq!(
        card::md1_version(&carried_run(&s)),
        Err(Error::UnknownMd1Version(12))
    );
    let syms = mr_codec::codex32::unwrap(&s).unwrap();
    let hd = mr_codec::header::decode(&syms, &CardRows).unwrap();
    assert!(hd.header.path_convention, "the convention form");
}

/// The (0, 0) md1 card is one string exactly when ⌈total_bits / 5⌉ ≤ 80,
/// else md-codec's chunk layout over the unadmitted bytes (spec §3 "Which
/// form"; stress-2 ENC M4).
#[test]
fn m6_pay_md1_card_form() {
    let mut single = 0;
    let mut chunked = 0;
    for v in c6::vectors() {
        let c = match &v.input {
            CardInput::String(s) => dec(s),
            CardInput::Chunks(cs) => chunks(cs),
        };
        let Ok(c) = c else { continue };
        let (bytes, bits) = md_codec::encode_payload_unadmitted(c.descriptor()).unwrap();
        let md1 = c.md1_00().unwrap();
        if bits.div_ceil(5) <= 80 {
            assert_eq!(md1.strings.len(), 1, "{}", v.name);
            assert_eq!(
                md1.strings[0],
                md_codec::codex32::wrap_payload(&bytes, bits).unwrap(),
                "{}",
                v.name
            );
            single += 1;
        } else {
            assert!(md1.strings.len() >= 2, "{}", v.name);
            assert_eq!(
                md1.strings,
                md_codec::chunk::split_unadmitted(c.descriptor()).unwrap(),
                "{}",
                v.name
            );
            chunked += 1;
        }
    }
    assert!(single > 5 && chunked >= 2, "{single} {chunked}");
}

/// A (0, 0) card in the F-217 shape, whose payload exceeds 80 symbols, is
/// printed as md1 chunks with the mint warning (spec §3; r38 N-9).
#[test]
fn m6_pay_vec_f217_md1_chunked() {
    let (_, j) = vector("m6_pay_vec_f217_md1_chunked", "m6_pay_vec_f217_md1_chunked");
    let md1 = &j["decode"]["testnet"]["md1_00"];
    let strings = md1["strings"].as_array().unwrap();
    assert!(strings.len() >= 2, "{md1}");
    assert!(
        md1["warning"]
            .as_str()
            .unwrap()
            .contains("declare the same key origin"),
        "{md1}"
    );
    let c = chunks(&vec_chunks("m6_pay_vec_f217_md1_chunked")).unwrap();
    let (_, bits) = md_codec::encode_payload_unadmitted(c.descriptor()).unwrap();
    assert!(bits.div_ceil(5) > 80);
    assert!(
        md_codec::encode_payload(c.descriptor()).is_err(),
        "F-217: the admitting encoder refuses"
    );
    assert!(
        c.descriptor().n >= 3,
        "more keys than the two-key F-217 vector"
    );
}

// ---- RB re-anchor to spec e69c7f1 (plan §3 RB stage B) ---------------------

/// Template text keyed with the synthetic keys and handed to md-codec's
/// descriptor route directly, past `mr`'s lexer (which refuses a repeated
/// placeholder and a hash fragment): a test writer of cards `mr` never
/// writes. md-codec gives one placeholder to one key, so a repeated `@j` is
/// a repeated index in the tree. The TLVs are dropped (keyless).
fn raw_keyless(text: &str) -> Descriptor {
    let mut keyed_text = text.to_owned();
    for k in (0..32u32).rev() {
        let key = mr_codec::template::synthetic_key(k, T).unwrap();
        keyed_text = keyed_text.replace(&format!("@{k}"), &format!("{key}/<0;1>/*"));
    }
    let mut d = md_codec::descriptor_route::descriptor_from_text(&keyed_text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    d.tlv = md_codec::TlvSection::new_empty();
    d
}

/// The key indexes of a tree, in script order.
fn tree_indexes(n: &Node, out: &mut Vec<u8>) {
    match &n.body {
        Body::KeyArg { index } => out.push(*index),
        Body::MultiKeys { indices, .. } => out.extend(indices),
        Body::Children(c) | Body::Variable { children: c, .. } => {
            c.iter().for_each(|c| tree_indexes(c, out))
        }
        Body::Tr { internal_key, tree } => {
            if let md_codec::tree::InternalKey::Slot(i) = internal_key {
                out.push(*i);
            }
            if let Some(t) = tree {
                tree_indexes(t, out);
            }
        }
        _ => {}
    }
}

#[test]
fn m6_pay_repeated_placeholder_refused() {
    // Spec §4 L3123 step (4) (r44 M-1, r45 M-3): decode refuses an mr1 card
    // whose carried md1 tree repeats a placeholder index, before the unit
    // walk, with the lexer's text; md-codec's decoder admits it.
    // md-codec's descriptor route gives each key its own placeholder, so the
    // raw writer edits the tree: the third leaf's @2 becomes @1, n = 2.
    let mut d = keyless("tr(@0,{pk(@1),pk(@2)})");
    fn relabel(n: &mut Node, from: u8, to: u8) {
        match &mut n.body {
            Body::KeyArg { index } if *index == from => *index = to,
            Body::Children(c) | Body::Variable { children: c, .. } => {
                c.iter_mut().for_each(|c| relabel(c, from, to))
            }
            Body::Tr { tree: Some(t), .. } => relabel(t, from, to),
            _ => {}
        }
    }
    relabel(&mut d.tree, 2, 1);
    d.n = 2;
    let d = with_decl(&d, bip48_paths(2));
    let mut idx = Vec::new();
    tree_indexes(&d.tree, &mut idx);
    assert_eq!(idx, vec![0, 1, 1], "md-codec carries @1 twice");
    let (bytes, bits) = md_codec::encode_payload_unadmitted(&d).unwrap();
    assert!(
        md_codec::decode_payload(&bytes, bits).is_ok(),
        "md-codec admits it"
    );
    let s = clear_card(&d, NO_AXIS);
    let want = Error::RepeatedPlaceholder { index: 1, count: 2 };
    assert_eq!(dec(&s).unwrap_err(), want);
    assert!(
        want.to_string()
            .starts_with("placeholder @1 occurs 2 times: no BIP 388 signer can register"),
        "{want}"
    );
    // A wsh() tree carrying @0 three times (no text parser writes it: the
    // tree is edited): refused the same way, naming @0 and its count.
    let base = with_decl(&keyless("wsh(and_v(v:pk(@0),pk(@1)))"), bip48_paths(2));
    let mut w = base.clone();
    let pk0 = || Node {
        tag: Tag::PkK,
        body: Body::KeyArg { index: 0 },
    };
    let Body::Children(c) = &mut w.tree.body else {
        panic!("wsh")
    };
    let inner = c[0].clone();
    c[0] = Node {
        tag: Tag::AndV,
        body: Body::Children(vec![
            Node {
                tag: Tag::Verify,
                body: Body::Children(vec![pk0()]),
            },
            Node {
                tag: Tag::AndV,
                body: Body::Children(vec![
                    Node {
                        tag: Tag::Verify,
                        body: Body::Children(vec![pk0()]),
                    },
                    inner,
                ]),
            },
        ]),
    };
    let mut idx = Vec::new();
    tree_indexes(&w.tree, &mut idx);
    assert_eq!(idx, vec![0, 0, 0, 1]);
    assert_eq!(
        dec(&clear_card(&w, NO_AXIS)).unwrap_err(),
        Error::RepeatedPlaceholder { index: 0, count: 3 }
    );
    // The committed vector: a tr() card written by a raw payload writer.
    let (_, j) = vector(
        "m6_pay_vec_repeated_placeholder_refused",
        "m6_pay_repeated_placeholder_refused",
    );
    assert_eq!(j["decode"]["testnet"]["refusal"], want.to_string());
    let card = j["card"].as_str().unwrap();
    assert_eq!(dec(card).unwrap_err(), want);
}

#[test]
fn m6_pay_hash_fragment_warn() {
    // Spec §4 L3226 (r45 M-2, r46 M-2): a card whose template has a hash
    // fragment decodes, and returns the warning the recovery verbs print.
    let text = "this card's template has a hash fragment: a path through it needs a preimage no kit holds, and mr's tests count it as never spendable";
    for (frag, tpl) in [
        (
            "sha256",
            format!("wsh(and_v(v:pk(@0),sha256({})))", "11".repeat(32)),
        ),
        (
            "hash256",
            format!(
                "wsh(or_d(pk(@0),and_v(v:hash256({}),pk(@1))))",
                "22".repeat(32)
            ),
        ),
        (
            "ripemd160",
            format!("wsh(and_v(v:pk(@0),ripemd160({})))", "33".repeat(20)),
        ),
        (
            "hash160",
            format!(
                "tr(@0,{{pk(@1),and_v(v:pk(@2),hash160({}))}})",
                "44".repeat(20)
            ),
        ),
    ] {
        let d = raw_keyless(&tpl);
        let d = with_decl(&d, bip48_paths(d.n));
        // A card over 80 data symbols is written chunked (spec §3).
        let (t, sl) = none();
        let h = header(&d, NO_AXIS, t, sl, false);
        let c = if c6::raw_symbols(&h, &d).len() <= 80 {
            dec(&clear_card(&d, NO_AXIS))
        } else {
            chunked_card(&h, &d)
        }
        .unwrap_or_else(|e| panic!("{frag}: {e}"));
        let hash: Vec<&Warning> = c
            .warnings
            .iter()
            .filter(|w| matches!(w, Warning::HashFragment(_)))
            .collect();
        assert_eq!(hash, vec![&Warning::HashFragment(frag)], "{frag}");
        assert_eq!(hash[0].to_string(), text);
    }
    // A hash-free card carries no such warning.
    let s = clear_card(&with_decl(&keyless(OWNER_HEIR), bip48_paths(2)), HEIGHT);
    assert!(
        !ok(&s)
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::HashFragment(_)))
    );
    let (_, j) = vector("m6_pay_vec_hash_fragment_warn", "m6_pay_hash_fragment_warn");
    let d = &j["decode"]["testnet"];
    assert_eq!(d["ok"], true, "{j}");
    assert!(
        d["warnings"].as_array().unwrap().iter().any(|w| w == text),
        "{j}"
    );
}
