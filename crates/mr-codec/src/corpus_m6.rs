//! M6's vector family (plan §4): whole cards (spec §3 "The card", §4
//! "Admission"): the embedded payload, P⁺ and the decode checklist.
//!
//! A vector is a card: a single `mr1` string, or (for a payload no single
//! string holds) a chunked card, its chunk strings in M8's
//! framing ([`crate::chunked`]). Its JSON records, per network it is decoded on, the
//! decoded header, Lh, P, P⁺ (under the path convention), the padding, the
//! resolved origin paths, the seat letters, the unit list, S, the (0, 0) md1
//! card with md-codec's mint warning, the (0, 0) policy id and the warnings,
//! or the refusal. A vector marked `stock` also records what stock md-codec's
//! `decode_payload` makes of the carried run (spec §3: never an md1 card).
//!
//! Tags: a card's header is normative since the owner closed §9 Q1
//! (2026-10-04), so it adds no tag; a card with the path convention
//! has its P⁺ and derivations built on the purpose number it carries,
//! 270028, and adds none either since §9 Q35's closing (spec PR 35).
//!
//! The builders here are public so the M6 tests build their cards the same
//! way.

use std::collections::BTreeMap;

use bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv, Xpub};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use md_codec::use_site_path::{Alternative, UseSitePath};
use md_codec::{Descriptor, OriginPath, PathComponent, PathDecl, PathDeclPaths, TlvSection};
use serde_json::{Value, json};

use crate::card::{
    self, BitRun, Card, assemble, carried_bits, path_text, resolved_paths, with_convention_paths,
};
use crate::corpus_m4::header_json;
use crate::eval::{EpochAxis, Row};
use crate::header::{
    AccountSeed, BundleEntry, Child, ChildLength, Header, Purpose, SeatMap, SeatRound, SlotTable,
};
use crate::layout::Question;
use crate::rows::{CardRows, Preset};
use crate::template::{Keys, parse_template};
use crate::tree::NUMS_X_ONLY_HEX;
use crate::walk::unit_walk;
use crate::{Error, Network};

/// One M6 vector.
#[derive(Debug, Clone)]
pub struct CardVector {
    /// Name (file family).
    pub name: &'static str,
    /// TRACE rows it pins.
    pub trace_rows: &'static [&'static str],
    /// What the vector shows.
    pub note: &'static str,
    /// The card.
    pub input: CardInput,
    /// The networks it is decoded on.
    pub networks: &'static [Network],
    /// Whether the card carries the path convention (P⁺ depends on `Pr`).
    pub convention: bool,
    /// Also record stock md-codec's `decode_payload` of the carried run.
    pub stock: bool,
}

/// A vector's card.
#[derive(Debug, Clone)]
pub enum CardInput {
    /// A single `mr1` string.
    String(String),
    /// A chunked card: its chunk strings ([`crate::chunked`]).
    Chunks(Vec<String>),
}

/// The test networks every non-convention vector is decoded on.
pub const TESTNET: &[Network] = &[Network::Testnet];
/// Mainnet and signet (spec §3: "on mainnet and on signet").
pub const MAIN_SIGNET: &[Network] = &[Network::Main, Network::Signet];

/// The spec's owner-heir template (U = 2).
pub const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// The spec's decode test vector template (spec §3).
pub const SORTED3: &str = "wsh(sortedmulti(2,@0,@1,@2))";
/// A lockless whole-script root unit.
pub const MULTI3: &str = "wsh(multi(2,@0,@1,@2))";
/// The spec's seat-letter template (spec §5c).
pub const IDENTITY4: &str =
    "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))";
/// A unit with a height and a time `after()` on one spending path.
pub const MIXED: &str =
    "wsh(or_d(pk(@0),and_v(v:after(900000),and_v(v:pk(@1),after(1800000000)))))";
/// Three branches (M5's nested split).
pub const NESTED: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))";
/// Owner and heir with an `older()` heir branch.
pub const OLDER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";

/// Δ = 52,560 blocks, the template's own `after()` anchors it.
pub const HEIGHT: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// Δ = 52,560 blocks anchored in the header at 900,000.
pub const HEIGHT_ANCHORED: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// No epoch axis.
pub const NO_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// `text` (typed `@j`, `NUMS` for the H point's x-only hex) as a keyed md1
/// descriptor on the test networks: synthetic keys, Fingerprints and Pubkeys
/// TLVs.
pub fn keyed(text: &str) -> Descriptor {
    parse_template(
        &text.replace("NUMS", NUMS_X_ONLY_HEX),
        Keys::Synthetic,
        Network::Testnet,
    )
    .unwrap_or_else(|e| panic!("{text}: {e}"))
    .descriptor
}

/// `text` as a keyless md1 descriptor (no TLV).
pub fn keyless(text: &str) -> Descriptor {
    let mut d = keyed(text);
    d.tlv = TlvSection::new_empty();
    d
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

/// Seat i at `m/48'/1'/i'/2'` (a BIP 48 account per seat), explicit and
/// divergent: a flag-clear card's paths.
pub fn bip48_paths(n: u8) -> PathDecl {
    PathDecl {
        n,
        paths: PathDeclPaths::Divergent(
            (0..n)
                .map(|i| hardened(&[48, 1, u32::from(i), 2]))
                .collect(),
        ),
    }
}

/// `d` with `decl` as its path declaration.
pub fn with_decl(d: &Descriptor, decl: PathDecl) -> Descriptor {
    let mut d = d.clone();
    d.path_decl = decl;
    d
}

/// `d` in P⁺'s form (the convention's paths on `network`).
pub fn conv(d: &Descriptor, rounds: Option<&[SeatRound]>, network: Network) -> Descriptor {
    with_convention_paths(d, rounds, network).expect("convention paths")
}

/// A header for payload `d`: U from its walk, the identity seat map, nothing
/// optional.
pub fn header(
    d: &Descriptor,
    axis: EpochAxis,
    table: SlotTable,
    slots: u8,
    convention: bool,
) -> Header {
    let units = unit_walk(d).map(|w| w.units.len() as u8).unwrap_or(1);
    Header {
        axis,
        horizon: None,
        units,
        slots,
        table,
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: convention,
        rounds: None,
        more_shapes: Vec::new(),
        room: 0,
        link: None,
        shape0_mapping: None,
    }
}

/// Preset `none` (S = 1).
pub fn none() -> (SlotTable, u8) {
    (SlotTable::Preset(Preset::None.id()), 1)
}

/// A rows-form table.
pub fn rows(rows: &[&str]) -> (SlotTable, u8) {
    let rs: Vec<Row> = rows
        .iter()
        .map(|r| r.parse().unwrap_or_else(|e| panic!("{r}: {e}")))
        .collect();
    let s = rs.len() as u8 + 1;
    (SlotTable::Rows(rs), s)
}

/// A card string from a header and a carried run (no check: refusal vectors
/// are built here), with `extra` zero symbols after the payload's pad.
pub fn raw_string(h: &Header, carried: &BitRun, extra: usize) -> String {
    let hb = h.encode(&CardRows).expect("header encodes");
    crate::codex32::wrap(&assemble(&hb, carried, extra)).expect("fits one string")
}

/// [`carried_bits`] for a refusal vector. The md1 encoder refuses to write an
/// unknown field (the version rule), so such a field is appended here by
/// hand: its 5-bit tag, its bit length as a varint, its bits. Every unknown
/// tag these vectors use is above the known ones, so it goes last.
pub(crate) fn unchecked_carried(d: &Descriptor, path_convention: bool) -> BitRun {
    let mut known = d.clone();
    let unknown = std::mem::take(&mut known.tlv.unknown);
    let run = carried_bits(&known, path_convention).expect("payload encodes");
    let mut bits = run.to_bits();
    for (tag, payload, bit_len) in unknown {
        let mut w = md_codec::bitstream::BitWriter::new();
        w.write_bits(u64::from(tag), 5);
        md_codec::varint::write_varint(&mut w, bit_len as u32).expect("fits");
        let n = w.bit_len();
        bits.extend(BitRun::new(&w.into_bytes(), n).expect("fits").to_bits());
        let field = BitRun::new(&payload, bit_len).expect("fits");
        bits.extend(field.to_bits());
    }
    BitRun::from_bits(&bits)
}

/// A card's data symbols for header `h` and payload `d` (the chunked form's
/// input: a keyed card does not fit one string), with no check.
pub fn raw_symbols(h: &Header, d: &Descriptor) -> Vec<u8> {
    let hb = h.encode(&CardRows).expect("header encodes");
    assemble(&hb, &unchecked_carried(d, h.path_convention), 0)
}

/// A chunked card for header `h` and payload `d` (P⁺'s form when `h` has the
/// convention), carried and framed as the writer does it, in the fewest
/// chunks, with no check (refusal vectors are built here).
pub fn raw_chunks(h: &Header, d: &Descriptor) -> Vec<String> {
    let hb = h.encode(&CardRows).expect("header encodes");
    let carried = unchecked_carried(d, h.path_convention);
    crate::chunked::frame(&crate::chunked::content(&hb, &carried), None).expect("frames")
}

/// A card string for header `h` and payload `d` (P⁺'s form when `h` has the
/// convention), carried as the writer carries it, with no check.
pub fn raw_card(h: &Header, d: &Descriptor) -> String {
    raw_string(h, &unchecked_carried(d, h.path_convention), 0)
}

/// A carried run with `bits` replaced at `at` (a test hook for non-canonical
/// encodings).
pub fn splice(run: &BitRun, at: usize, remove: usize, insert: &[bool]) -> BitRun {
    let mut b = run.to_bits();
    b.splice(at..at + remove, insert.iter().copied());
    BitRun::from_bits(&b)
}

/// The xpub at `m/48'/1'/0'/2'` of the master of seed `[byte; 32]` on the test
/// networks, written with the fake origin fingerprint `fp`.
pub fn fake_origin_key(byte: u8, fp: &str) -> String {
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master = Xpriv::new_master(bitcoin::Network::Testnet, &[byte; 32]).expect("seed");
    let path = DerivationPath::from(
        [48, 1, 0, 2]
            .iter()
            .map(|&i| ChildNumber::from_hardened_idx(i).expect("index"))
            .collect::<Vec<_>>(),
    );
    let xprv = master.derive_priv(&secp, &path).expect("derive");
    format!("[{fp}/48'/1'/0'/2']{}", Xpub::from_priv(&secp, &xprv))
}

/// The F-217 origin/key shape (md-codec's mint refuses it, its decoder
/// accepts it): two different keys declared at one origin with one
/// fingerprint, on `wsh(sortedmulti(2,@0,@1))`.
pub fn f217() -> Descriptor {
    let mut keys = BTreeMap::new();
    keys.insert(0u32, fake_origin_key(1, "deadbeef"));
    keys.insert(1u32, fake_origin_key(2, "deadbeef"));
    parse_template(
        "wsh(sortedmulti(2,@0,@1))",
        Keys::Given(&keys),
        Network::Testnet,
    )
    .expect("F-217 shape parses")
    .descriptor
}

/// Wraps the key node of the first `pk()` in md1's legacy `Check` form.
pub fn legacy_check(d: &Descriptor) -> Descriptor {
    fn go(n: &mut Node) -> bool {
        if n.tag == Tag::PkK {
            let inner = n.clone();
            *n = Node {
                tag: Tag::Check,
                body: Body::Children(vec![inner]),
            };
            return true;
        }
        match &mut n.body {
            Body::Children(c) | Body::Variable { children: c, .. } => c.iter_mut().any(go),
            Body::Tr { tree: Some(t), .. } => go(t),
            _ => false,
        }
    }
    let mut d = d.clone();
    go(&mut d.tree);
    d
}

/// Sets the first `older()`'s consensus value to `v`.
pub fn set_older(d: &Descriptor, v: u32) -> Descriptor {
    fn go(n: &mut Node, v: u32) -> bool {
        if n.tag == Tag::Older {
            n.body = Body::Timelock(v);
            return true;
        }
        match &mut n.body {
            Body::Children(c) | Body::Variable { children: c, .. } => {
                c.iter_mut().any(|k| go(k, v))
            }
            Body::Tr { tree: Some(t), .. } => go(t, v),
            _ => false,
        }
    }
    let mut d = d.clone();
    go(&mut d.tree, v);
    d
}

/// The spec's letters as seat-map values (A = 0).
fn letters(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b - b'A').collect()
}

/// A template of `k` keys `@0 … @k−1` under `multi_a` (at most 32).
pub fn multi_a(k: u8, extra: &str) -> String {
    let keys: Vec<String> = (0..k).map(|i| format!("@{i}")).collect();
    format!("tr(NUMS,{extra}multi_a(2,{}))", keys.join(","))
}

/// A `wsh(sortedmulti(2, …))` of `k` keys.
pub fn sorted_k(k: u8) -> String {
    let keys: Vec<String> = (0..k).map(|i| format!("@{i}")).collect();
    format!("wsh(sortedmulti(2,{}))", keys.join(","))
}

/// 17 keys, each alone in a branch of a chain of `or_i`s: 17 units.
pub fn units17() -> String {
    let mut s = "pk(@16)".to_owned();
    for i in (0..16).rev() {
        s = format!("or_i(pk(@{i}),{s})");
    }
    format!("wsh({s})")
}

/// A flag-clear, keyed card payload whose P is over the 20,480-bit cap: 32
/// keys at paths of large components, the fewest components that cross the
/// cap, so that a chunk set (at most 64 × 45 bytes) still carries the card
/// (M8; M6 used 15 components, too long for any chunk set).
pub fn over_cap() -> Descriptor {
    let d = keyed(&multi_a(32, ""));
    let at = |components: u32| {
        let path = OriginPath {
            components: (0..components)
                .map(|i| PathComponent {
                    hardened: true,
                    value: (1 << 29) - 1 - i,
                })
                .collect(),
        };
        with_decl(
            &d,
            PathDecl {
                n: 32,
                paths: PathDeclPaths::Divergent(
                    (0..32u32)
                        .map(|i| {
                            let mut p = path.clone();
                            p.components[0].value = i;
                            p
                        })
                        .collect(),
                ),
            },
        )
    };
    (1..=15)
        .map(at)
        .find(|d| {
            carried_bits(d, false).expect("payload encodes").bit_len() > crate::card::MAX_TOTAL_BITS
        })
        .expect("15 components cross the cap")
}

fn v(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    s: String,
) -> CardVector {
    CardVector {
        name,
        trace_rows,
        note,
        input: CardInput::String(s),
        networks: TESTNET,
        convention: false,
        stock: false,
    }
}

fn vc(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    s: String,
) -> CardVector {
    CardVector {
        networks: MAIN_SIGNET,
        convention: true,
        ..v(name, trace_rows, note, s)
    }
}

/// Every M6 vector.
pub fn vectors() -> Vec<CardVector> {
    let t = Network::Testnet;
    let (none_t, s1) = none();
    let h_none = |d: &Descriptor, conv: bool| header(d, NO_AXIS, none_t.clone(), s1, conv);

    // ---- P⁺ and the path convention ------------------------------------
    let sorted = keyless(SORTED3);
    let sorted_card = raw_card(&h_none(&sorted, true), &conv(&sorted, None, t));
    let r2 = [SeatRound { seat: 1, round: 2 }];
    let mut h_r2 = h_none(&sorted, true);
    h_r2.rounds = Some(r2.to_vec());
    let sorted_r2 = raw_card(&h_r2, &conv(&sorted, Some(&r2), t));
    let single = keyless("wpkh(@0)");
    let single_card = raw_card(&h_none(&single, true), &conv(&single, None, t));
    let oh = keyless(OWNER_HEIR);
    let classic = SlotTable::Preset(Preset::Classic.id());
    let card_single = raw_card(&header(&oh, HEIGHT, classic, 17, true), &conv(&oh, None, t));

    // ---- the F-217 shape, flag clear -------------------------------------
    let f = f217();
    let f217_card = raw_chunks(&h_none(&f, false), &f);

    // ---- the seat-letter family (spec §5c) ---------------------------------
    let id4 = keyless(IDENTITY4);
    let id4c = conv(&id4, None, t);
    let (none4, _) = none();
    let h_id = header(&id4, HEIGHT, none4, 1, true);
    let id_abcd = raw_card(&h_id, &id4c);
    let mut h_acbd = h_id.clone();
    h_acbd.seat_map = SeatMap::Written(letters("ACBD"));
    let id_acbd = raw_card(&h_acbd, &id4c);
    // A written identity map: the header encoder writes the flag instead, so
    // the map is written by hand (the M4 layout: m − 1, then m letters).
    let id_written = {
        let written = crate::corpus_m6::written_identity_bits(&h_id, 4);
        let carried = carried_bits(&id4c, true).expect("carried");
        let mut syms = written.to_symbols();
        syms.extend(carried.to_symbols());
        crate::codex32::wrap(&syms).expect("fits")
    };
    let s17 = keyless(&sorted_k(17));
    let id_n17 = raw_card(&h_none(&s17, true), &conv(&s17, None, t));

    // ---- TLVs ---------------------------------------------------------------
    let sorted_keyed = with_decl(&keyed(SORTED3), bip48_paths(3));
    let mut tlv_all = sorted_keyed.clone();
    tlv_all.tlv.origin_path_overrides = Some(vec![(1, hardened(&[48, 1, 7, 2]))]);
    let tlv_all_card = raw_chunks(&h_none(&tlv_all, false), &tlv_all);
    let mut unknown = with_decl(&sorted, bip48_paths(3));
    unknown.tlv.unknown = vec![(0x05, vec![0b1010_0000], 3)];
    let unknown_card = raw_card(&h_none(&unknown, false), &unknown);
    let mut usesite_tlv = sorted_keyed.clone();
    // @1 carries @0's xpub at <2;3>: the same xpub at a different multipath.
    if let Some(pks) = usesite_tlv.tlv.pubkeys.as_mut() {
        pks[1].1 = pks[0].1;
    }
    usesite_tlv.tlv.use_site_path_overrides = Some(vec![(
        1,
        UseSitePath {
            multipath: Some(vec![
                Alternative {
                    hardened: false,
                    value: 2,
                },
                Alternative {
                    hardened: false,
                    value: 3,
                },
            ]),
            wildcard_hardened: false,
        },
    )]);
    let usesite_tlv_card = raw_chunks(&h_none(&usesite_tlv, false), &usesite_tlv);
    let mut o3 = conv(&sorted, None, t);
    o3.tlv.origin_path_overrides = Some(vec![(1, hardened(&[48, 1, 7, 2]))]);
    let o3_card = raw_card(&h_none(&sorted, true), &o3);
    let mut hardened_ws = with_decl(&sorted, bip48_paths(3));
    hardened_ws.use_site_path.wildcard_hardened = true;
    let hardened_ws_card = raw_card(&h_none(&hardened_ws, false), &hardened_ws);

    // ---- paths ----------------------------------------------------------------
    let carried_path = raw_string(
        &h_none(&sorted, true),
        &carried_bits(&with_decl(&sorted, bip48_paths(3)), false).expect("carried"),
        0,
    );
    let written_out = with_decl(
        &sorted,
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Divergent(vec![
                hardened(&[crate::layout::PURPOSE_NUMBER, 1, 0]),
                hardened(&[crate::layout::PURPOSE_NUMBER, 1, 33]),
                hardened(&[crate::layout::PURPOSE_NUMBER, 1, 2]),
            ]),
        },
    );
    let written_out_card = raw_card(&h_none(&written_out, false), &written_out);
    let mut h_r5 = h_none(&sorted, true);
    h_r5.rounds = Some(vec![SeatRound { seat: 5, round: 1 }]);
    let rounds_ge_n = raw_card(&h_r5, &conv(&sorted, None, t));
    let missing = with_decl(
        &keyless(NESTED),
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Shared(OriginPath {
                components: Vec::new(),
            }),
        },
    );
    let (nested_none, _) = none();
    let h_nested = header(&missing, EpochAxis::none(), nested_none, 1, false);
    let missing_card = raw_card(&h_nested, &missing);
    let same_letter = with_decl(
        &sorted,
        PathDecl {
            n: 3,
            paths: PathDeclPaths::Divergent(vec![
                hardened(&[48, 1, 0, 2]),
                OriginPath {
                    components: vec![
                        PathComponent {
                            hardened: true,
                            value: 48,
                        },
                        PathComponent {
                            hardened: true,
                            value: 1,
                        },
                        PathComponent {
                            hardened: true,
                            value: 0,
                        },
                        PathComponent {
                            hardened: true,
                            value: 2,
                        },
                        PathComponent {
                            hardened: false,
                            value: 5,
                        },
                    ],
                },
                hardened(&[48, 1, 2, 2]),
            ]),
        },
    );
    let mut h_same = h_none(&same_letter, false);
    h_same.seat_map = SeatMap::Written(letters("AAB"));
    let same_letter_card = raw_card(&h_same, &same_letter);

    // ---- canonical bits -----------------------------------------------------------
    let extra_zero = raw_string(
        &h_none(&sorted, true),
        &carried_bits(&conv(&sorted, None, t), true).expect("carried"),
        1,
    );
    let flat = with_decl(&sorted, bip48_paths(3));
    let p = carried_bits(&flat, false).expect("carried");
    // Seat 0's first component, 48' = hardened bit, L = 6, 110000: rewritten
    // with L = 7 (0110000), which md-codec reads as the same 48.
    let nonminimal = splice(
        &p,
        17,
        10,
        &[
            false, true, true, true, false, true, true, false, false, false, false,
        ],
    );
    let nonminimal_card = raw_string(&h_none(&flat, false), &nonminimal, 0);
    // md1 header version 12 (the format's last, unread by md-codec 0.48).
    let v12 = splice(&p, 0, 5, &[false, true, true, false, false]);
    let v12_card = raw_string(&h_none(&flat, false), &v12, 0);
    // RA (spec 5a12acd, "Versioning"): version 12 on a convention card, where
    // mr reads the carried md1 header itself.
    let sorted_conv = carried_bits(&conv(&sorted, None, t), true).expect("carried");
    let v12_conv_card = raw_string(
        &h_none(&sorted, true),
        &splice(&sorted_conv, 0, 5, &[false, true, true, false, false]),
        0,
    );
    // RA (spec §3, stress-2 ENC N1): top-level pkh(@0) and sh(wpkh(@0)) under
    // the convention; stock md-codec reads BIP 44 and BIP 49 paths.
    let pkh = keyless("pkh(@0)");
    let pkh_card = raw_card(&h_none(&pkh, true), &conv(&pkh, None, t));
    let shwpkh = keyless("sh(wpkh(@0))");
    let shwpkh_card = raw_card(&h_none(&shwpkh, true), &conv(&shwpkh, None, t));
    // RA (spec §3 "Which form", r38 N-9): the F-217 shape in a three-key
    // template, whose (0, 0) md1 exceeds 80 symbols and prints as chunks.
    let f3 = f217_three_keys();
    let f217_3_card = raw_chunks(&h_none(&f3, false), &f3);
    let garbage = raw_string(
        &h_none(&flat, false),
        &BitRun::from_bits(&p.to_bits()[..40]),
        0,
    );
    let legacy = legacy_check(&with_decl(&keyless(OWNER_HEIR), bip48_paths(2)));
    let legacy_card = raw_card(&header(&legacy, HEIGHT, none().0, 1, false), &legacy);
    let cap = over_cap();
    let cap_chunks = raw_chunks(&h_none(&cap, false), &cap);

    // ---- seats ---------------------------------------------------------------------
    let mut h_m = h_none(&sorted, true);
    h_m.seat_map = SeatMap::Written(letters("BACD"));
    let m_mismatch = raw_card(&h_m, &conv(&sorted, None, t));
    let mut h_child = h_none(&sorted, true);
    h_child.seat_map = SeatMap::Written(letters("AKK"));
    h_child.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }]);
    let child_two = raw_card(&h_child, &conv(&sorted, None, t));

    // ---- the template -------------------------------------------------------------
    let mut h_u = h_none(&sorted, true);
    h_u.units = 2;
    let u_mismatch = raw_card(&h_u, &conv(&sorted, None, t));
    let u17 = keyless(&units17());
    let mut h_u17 = h_none(&u17, true);
    h_u17.units = 16;
    // A written map (17 seats cannot take the seat-letter flag).
    h_u17.seat_map = SeatMap::Written((0..17u8).map(|i| (i + 1) % 16).collect());
    // 17 keys and a 17-letter map exceed one string: a chunked card.
    let units17_card = raw_chunks(&h_u17, &conv(&u17, None, t));
    let older_bits = set_older(&keyless(OLDER_HEIR), 65_536 + 144);
    let mut h_ob = h_none(&older_bits, true);
    h_ob.units = 2;
    let older_card = raw_card(&h_ob, &conv(&older_bits, None, t));
    let mixed = keyless(MIXED);
    let both = EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(31_536_000),
        anchor_height: None,
        anchor_time: None,
    };
    let (mixed_none, _) = none();
    let mixed_card = raw_card(
        &header(&mixed, both, mixed_none, 1, true),
        &conv(&mixed, None, t),
    );

    // ---- the epoch axis ------------------------------------------------------------
    let multi = keyless(MULTI3);
    let mut h_hz = h_none(&multi, true);
    h_hz.horizon = Some(20);
    let horizon_card = raw_card(&h_hz, &conv(&multi, None, t));
    let anchor_only = EpochAxis {
        delta_height: None,
        delta_time: None,
        anchor_height: Some(900_000),
        anchor_time: None,
    };
    let (n0, _) = none();
    let anchor_card = raw_card(
        &header(&multi, anchor_only, n0, 1, true),
        &conv(&multi, None, t),
    );
    let (n1, _) = none();
    let beside_card = raw_card(
        &header(&oh, HEIGHT_ANCHORED, n1, 1, true),
        &conv(&oh, None, t),
    );
    let delta_only = EpochAxis {
        delta_height: Some(52_560),
        ..NO_AXIS
    };
    let (n2, _) = none();
    let delta_card = raw_card(
        &header(&multi, delta_only, n2, 1, true),
        &conv(&multi, None, t),
    );
    let (n3, _) = none();
    let absent_card = raw_card(&header(&oh, NO_AXIS, n3, 1, true), &conv(&oh, None, t));
    let (t_add, s_add) = rows(&["add-deadline-height:+1"]);
    let multi_units = header(&multi, NO_AXIS, t_add, s_add, true);
    let add_card = raw_card(&multi_units, &conv(&multi, None, t));
    let (n4, _) = none();
    let unused = raw_card(
        &header(&multi, HEIGHT_ANCHORED, n4, 1, true),
        &conv(&multi, None, t),
    );
    let (n5, _) = none();
    let no_axis = raw_card(
        &header(&multi, NO_AXIS, n5, 1, true),
        &conv(&multi, None, t),
    );
    let high = keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(499000000))))");
    let (t_hi, s_hi) = rows(&["keep shift:1"]);
    let h_high = header(
        &high,
        EpochAxis {
            delta_height: Some(2_000_000),
            ..NO_AXIS
        },
        t_hi,
        s_hi,
        true,
    );
    let epoch0_card = raw_card(&h_high, &conv(&high, None, t));
    let late = keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(2100000000))))");
    let (t_late, s_late) = rows(&["keep shift:1"]);
    let h_late = header(
        &late,
        EpochAxis {
            delta_time: Some(100_000_000),
            ..NO_AXIS
        },
        t_late,
        s_late,
        true,
    );
    let late_card = raw_card(&h_late, &conv(&late, None, t));
    let nested = keyless(NESTED);
    let (t_np, s_np) = rows(&["off off off", "keep scale:1 keep"]);
    let no_path = raw_card(
        &header(&nested, NO_AXIS, t_np, s_np, true),
        &conv(&nested, None, t),
    );

    // ---- the refusal order -----------------------------------------------------
    // (1) the header refuses first: a horizon on an epoch-less card whose
    // payload also carries an unknown TLV.
    let mut unk_conv = conv(&sorted, None, t);
    unk_conv.tlv.unknown = vec![(0x05, vec![0b1010_0000], 3)];
    let order_header = raw_card(&h_hz_for(&sorted), &unk_conv);
    // (2) the payload before U: an unknown TLV and a wrong U.
    let order_payload = raw_card(&h_u, &unk_conv);
    // (3) U before resolve and the evaluator: U = 3 on a 2-unit template,
    // whose 3-wide row resolve refuses, and no delta for its after().
    let (t_u, s_u) = rows(&["keep keep add-deadline-height:+1"]);
    let mut h_ou = header(&oh, NO_AXIS, t_u, s_u, true);
    h_ou.units = 3;
    let order_u = raw_card(&h_ou, &conv(&oh, None, t));
    // (4) resolve before the evaluator: scale on a unit with no older(), and
    // no delta for the template's after().
    let (t_r, s_r) = rows(&["keep scale:1"]);
    let order_resolve = raw_card(&header(&oh, NO_AXIS, t_r, s_r, true), &conv(&oh, None, t));
    // (5) the evaluator before the epoch axis: an add-deadline-time with no
    // time delta, beside a height delta with neither an anchor nor a
    // template after() (which step 7 would refuse).
    let (t_e, s_e) = rows(&["keep add-deadline-time:+1"]);
    let two = keyless("wsh(or_d(pk(@0),pk(@1)))");
    let order_evaluator = raw_card(
        &header(&two, delta_only, t_e, s_e, true),
        &conv(&two, None, t),
    );
    // (6) the seats before the template: m = 4 against n = 3, and U = 2 on
    // a one-unit template.
    let mut h_os = h_none(&sorted, true);
    h_os.units = 2;
    h_os.seat_map = SeatMap::Written(vec![1, 0, 2, 3]);
    let order_seats = raw_card(&h_os, &conv(&sorted, None, t));

    // ---- the purpose number on the card (spec §3, spec PR 35) ---------------
    let h_sorted = h_none(&sorted, true);
    let sorted_carried = carried_bits(&conv(&sorted, None, t), true).expect("carried");
    let header_run = |cut: usize, field: &[bool]| -> Vec<u8> {
        let hb = h_sorted.encode(&CardRows).expect("header encodes");
        let mut b: Vec<bool> = (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect();
        // The purpose number is the header's last field here (no rounds).
        b.truncate(b.len() - cut);
        b.extend_from_slice(field);
        BitRun::from_bits(&b).to_symbols()
    };
    let purpose_with = |field: &[bool]| -> String {
        let mut syms = header_run(27, field);
        syms.extend(sorted_carried.to_symbols());
        crate::codex32::wrap(&syms).expect("fits one string")
    };
    let purpose_499 = purpose_with(&varint_bits(499));
    let purpose_0 = purpose_with(&varint_bits(0));
    // 270028 in the extension form with L_high = 6, one leading zero bit.
    let purpose_non_minimal = {
        let v = crate::layout::PURPOSE_NUMBER;
        let mut b = vec![true, true, true, true, false, true, true, false];
        b.extend((0..14).rev().map(|i| (v >> i) & 1 == 1));
        b.extend((0..6).rev().map(|i| ((v >> 14) >> i) & 1 == 1));
        purpose_with(&b)
    };
    // The card ends 10 bits into the purpose number (its pad, then nothing).
    let purpose_truncated = crate::codex32::wrap(&header_run(17, &[])).expect("fits");

    vec![
        // The purpose number on the card (spec §3, spec PR 35).
        vc(
            "m6_pay_vec_purpose_number",
            &[
                "pr35_vec_purpose_number_card",
                "pr35_pplus_rebuilt_at_270028",
            ],
            "a three-seat convention card of wsh(sortedmulti(2,@0,@1,@2)) carrying the purpose number 270028 (27 bits, after the bundle list, before the rounds field), with its P⁺ at m/270028'/coin'/i'",
            sorted_card.clone(),
        ),
        vc(
            "m6_pay_vec_purpose_499_refused",
            &["pr35_vec_purpose_number_refused"],
            "the same content with 499 (the build's old placeholder) written in the purpose number: refused",
            purpose_499,
        ),
        vc(
            "m6_pay_vec_purpose_0_refused",
            &["pr35_vec_purpose_number_refused"],
            "the same content with 0 written in the purpose number: refused",
            purpose_0,
        ),
        vc(
            "m6_pay_vec_purpose_non_minimal_refused",
            &["pr35_vec_purpose_number_refused"],
            "the same content with 270028 written as a non-minimal varint (extension form, L_high 6): refused",
            purpose_non_minimal,
        ),
        vc(
            "m6_pay_vec_purpose_truncated_refused",
            &["pr35_vec_purpose_number_refused"],
            "a card with the path-convention flag that ends inside its purpose number: refused, naming it",
            purpose_truncated,
        ),
        // P⁺ and the convention
        CardVector {
            stock: true,
            ..vc(
                "m6_pay_vec_sortedmulti_bip48_vs_pr",
                &[
                    "m6_pay_vec_sortedmulti_bip48_vs_pr",
                    "m6_pay_carried_run_not_md1",
                    "m6_pay_carried_equals_pplus_emptied",
                    "m6_pay_pplus_rebuild",
                    "m6_pay_path_formula",
                ],
                "a convention card of wsh(sortedmulti(2,@0,@1,@2)): stock md-codec reads its carried run at the BIP 48 paths, mr at the Pr paths",
                sorted_card,
            )
        },
        vc(
            "m6_pay_vec_sortedmulti_round2",
            &["m6_pay_pplus_rebuild", "m6_pay_path_formula"],
            "the same card with seat 1 at round 2: its path is m/Pr'/coin'/65'",
            sorted_r2,
        ),
        vc(
            "m6_pay_vec_single_key",
            &["m6_pay_vec_single_key", "m6_pay_pplus_rebuild"],
            "a single-key card (n = 1): P⁺ carries one shared rebuilt path and the divergent bit clear",
            single_card,
        ),
        vc(
            "m6_pay_vec_card_string_single",
            &["m6_pay_vec_card_string_single"],
            "one valid single-string card: owner and heir, preset classic, a height delta",
            card_single,
        ),
        CardVector {
            input: CardInput::Chunks(f217_card),
            ..v(
                "m6_pay_vec_f217_decode",
                &[
                    "m6_pay_vec_f217_decode",
                    "m6_pay_no_admission_dependency",
                    "m6_pay_never_admitting_encoder",
                    "m6_pay_distinct_origin_paths",
                ],
                "the F-217 origin/key shape (two keys, one fingerprint, one path): md-codec's mint refuses it, the card decodes and prints its (0,0) md1 with the warning",
                String::new(),
            )
        },
        vc(
            "m6_pay_vec_identity_map_abcd",
            &[
                "m6_pay_vec_identity_map_family",
                "m6_pay_implied_identity_map",
            ],
            "seeds A, B, C, D at @0 … @3: the seat-letter flag, no m and no map",
            id_abcd,
        ),
        vc(
            "m6_pay_vec_identity_map_acbd",
            &["m6_pay_vec_identity_map_family"],
            "seeds A, C, B, D at @0 … @3: the map is written",
            id_acbd,
        ),
        vc(
            "m6_pay_vec_identity_map_written_refused",
            &["m6_pay_vec_identity_map_family"],
            "the identity map written out (21 header bits longer than the flag): refused",
            id_written,
        ),
        vc(
            "m6_pay_vec_identity_map_n17_refused",
            &[
                "m6_pay_vec_identity_map_family",
                "m6_pay_seatflag_n_gt16_refused",
            ],
            "the seat-letter flag on a 17-key card: refused",
            id_n17,
        ),
        CardVector {
            input: CardInput::Chunks(tlv_all_card),
            ..v(
                "m6_pay_vec_tlv_closed_set",
                &["m6_pay_tlv_closed_set"],
                "a flag-clear card carrying Fingerprints, Pubkeys and OriginPathOverrides decodes",
                String::new(),
            )
        },
        vc(
            "m6_pay_vec_no_path_slot",
            &["m6_pay_no_path_slot_card_decodes"],
            "slot 1's row leaves no spending path: the card decodes, slot 1 alone is refused, slot 2 derives",
            no_path,
        ),
        vc(
            "m6_pay_vec_unused_delta",
            &[
                "m6_pay_unused_delta_admitted",
                "m6_hdr_delta_blocks_presence",
                "m6_hdr_anchor_presence",
            ],
            "an anchor-only height delta on a lockless template (the opt-in): decodes",
            unused,
        ),
        vc(
            "m6_pay_vec_no_epoch_axis",
            &["m6_pay_no_epoch_axis"],
            "a lockless template with no delta and no anchor: one epoch",
            no_axis,
        ),
        // canonical bits
        vc(
            "m6_pay_vec_extra_zero_symbol_refused",
            &[
                "m6_pay_vec_extra_zero_symbol_refused",
                "m6_pay_single_pad_0to4",
            ],
            "a single string with one extra all-zero data symbol after P: refused",
            extra_zero,
        ),
        v(
            "m6_pay_vec_nonminimal_varint_refused",
            &["m6_pay_nonminimal_varint_refused", "m6_pay_bits_equal_p"],
            "a path component written as a non-minimal varint (md-codec reads it): refused",
            nonminimal_card,
        ),
        v(
            "m6_pay_vec_unknown_md1_version_refused",
            &["m6_pay_unknown_md1_version_refused"],
            "an md1 payload header of version 12: refused",
            v12_card,
        ),
        v(
            "m6_pay_vec_payload_garbage_refused",
            &["m6_pay_missing_origin_refused"],
            "a payload cut short, which md-codec's strict decoder refuses",
            garbage,
        ),
        v(
            "m6_pay_vec_missing_origin_refused",
            &["m6_pay_missing_origin_refused"],
            "a flag-clear card with an empty path on a shape with no canonical origin: MissingExplicitOrigin, refused",
            missing_card,
        ),
        v(
            "m6_pay_vec_legacy_check_admitted",
            &["m6_pay_bits_equal_p"],
            "a key in md1's legacy Check(pk_k) form, as pre-v0.30 md-cli wrote it: md-codec's unadmitted re-serialisation keeps it, so it is P and the card decodes (errata E21)",
            legacy_card,
        ),
        CardVector {
            input: CardInput::Chunks(cap_chunks),
            ..v(
                "m6_pay_vec_total_bits_cap_refused",
                &["m6_pay_total_bits_cap"],
                "a payload of more than 20,480 bits (a chunked card): refused",
                String::new(),
            )
        },
        // TLVs
        v(
            "m6_pay_vec_tlv_unknown_refused",
            &["m6_pay_tlv_unknown_refused"],
            "a payload carrying TLV tag 0x05, outside the closed set: refused",
            unknown_card,
        ),
        CardVector {
            input: CardInput::Chunks(usesite_tlv_card),
            ..v(
                "m6_pay_vec_tlv_0x00_refused",
                &[
                    "m6_pay_tlv_0x00_refused",
                    "m6_pay_usesite_not_01_refused",
                    "m6_pay_same_xpub_multipath_refused",
                ],
                "a UseSitePathOverrides TLV putting @0's xpub at <2;3> for @1: refused",
                String::new(),
            )
        },
        vc(
            "m6_pay_vec_tlv_0x03_convention_refused",
            &["m6_pay_tlv_0x03_convention_refused"],
            "an OriginPathOverrides TLV on a convention card: refused",
            o3_card,
        ),
        v(
            "m6_pay_vec_usesite_hardened_refused",
            &["m6_pay_usesite_not_01_refused"],
            "the use site /<0;1>/*' (hardened wildcard): refused",
            hardened_ws_card,
        ),
        // paths
        vc(
            "m6_pay_vec_carried_path_refused",
            &["m6_pay_carried_path_under_flag_refused"],
            "a convention card carrying explicit paths: refused",
            carried_path,
        ),
        CardVector {
            networks: &[Network::Main, Network::Testnet],
            ..v(
                "m6_pay_vec_convention_written_out_refused",
                &["m6_pay_convention_written_out_refused"],
                "a flag-clear card at m/Pr'/1'/0', m/Pr'/1'/33', m/Pr'/1'/2' (seat 1 at round 1): refused on every network",
                written_out_card,
            )
        },
        vc(
            "m6_pay_vec_rounds_seat_ge_n_refused",
            &["m6_pay_rounds_seat_ge_n_refused"],
            "a rounds entry for seat 5 on a 3-key card: refused",
            rounds_ge_n,
        ),
        v(
            "m6_pay_vec_same_letter_paths_refused",
            &["m6_pay_same_letter_paths_refused"],
            "seats 0 and 1 share letter A, and seat 1's path is seat 0's followed by /5: refused",
            same_letter_card,
        ),
        // seats
        vc(
            "m6_pay_vec_m_mismatch_refused",
            &["m6_pay_m_mismatch_refused"],
            "a written seat map of 4 letters (B, A, C, D) on a 3-key card: refused",
            m_mismatch,
        ),
        vc(
            "m6_pay_vec_bundle_child_two_seats_refused",
            &["m6_pay_bundle_child_two_seats_refused"],
            "a child entry whose child letter K is the letter of seats 1 and 2: refused",
            child_two,
        ),
        // the template
        vc(
            "m6_pay_vec_u_mismatch_refused",
            &["m6_pay_u_mismatch_refused"],
            "U = 2 on a one-unit template: refused",
            u_mismatch,
        ),
        CardVector {
            input: CardInput::Chunks(units17_card),
            ..vc(
                "m6_pay_vec_units_gt16_refused",
                &["m6_pay_units_gt16_refused"],
                "a template of 17 units (a chunked card): refused",
                String::new(),
            )
        },
        vc(
            "m6_pay_vec_older_bits_refused",
            &["m6_pay_older_bits_refused"],
            "older(65680): bit 16 set outside the value field: refused",
            older_card,
        ),
        vc(
            "m6_pay_vec_timelock_mixing_refused",
            &["m6_pay_timelock_mixing_refused"],
            "a spending path with a height and a time after(): refused",
            mixed_card,
        ),
        // the epoch axis
        vc(
            "m6_pay_vec_horizon_no_axis_refused",
            &["m6_pay_horizon_no_epoch_axis_refused"],
            "a horizon on a card with no epoch axis: refused",
            horizon_card,
        ),
        vc(
            "m6_pay_vec_anchor_without_delta_refused",
            &["m6_pay_anchor_misplaced_refused"],
            "anchor_height with no delta_blocks: refused",
            anchor_card,
        ),
        vc(
            "m6_pay_vec_anchor_beside_after_refused",
            &["m6_pay_anchor_misplaced_refused", "m6_hdr_anchor_presence"],
            "anchor_height beside the template's own height after(): refused",
            beside_card,
        ),
        vc(
            "m6_pay_vec_delta_without_anchor_refused",
            &["m6_pay_delta_without_anchor_refused"],
            "delta_blocks with neither anchor_height nor a template height after(): refused",
            delta_card,
        ),
        vc(
            "m6_pay_vec_delta_absent_refused",
            &[
                "m6_pay_delta_absent_needed_refused",
                "m6_hdr_delta_blocks_presence",
            ],
            "a template height after() with no delta_blocks: refused",
            absent_card,
        ),
        vc(
            "m6_pay_vec_add_deadline_no_delta_refused",
            &["m6_pay_add_deadline_kind_no_delta_refused"],
            "an add-deadline-height row on a card with no height delta: refused",
            add_card,
        ),
        vc(
            "m6_pay_vec_epoch0_invalid_refused",
            &["m6_pay_epoch0_invalid_refused"],
            "slot 1 shifts after(499000000) by Δ = 2,000,000 to a height of 501,000,000 at epoch 0: refused",
            epoch0_card,
        ),
        vc(
            "m6_pay_vec_epoch0_time_above_bound_refused",
            &["m6_pay_epoch0_time_above_bound_refused"],
            "slot 1 shifts after(2100000000) by Δ = 100,000,000 s above 2^31 - 1 at epoch 0: refused",
            late_card,
        ),
        v(
            "m6_pay_vec_valid16_refused",
            &["m6_pay_vec_valid16_refused"],
            "the checksum-valid 16-zero-symbol string: refused after the string layer",
            "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth".to_owned(),
        ),
        // the refusal order
        vc(
            "m6_pay_vec_refusal_order_header",
            &["m6_pay_vec_refusal_order"],
            "a horizon with no epoch axis (step 1) and an unknown TLV (step 2): the header's refusal",
            order_header,
        ),
        vc(
            "m6_pay_vec_refusal_order_payload",
            &["m6_pay_vec_refusal_order"],
            "an unknown TLV (step 2) and a wrong U (step 4): the payload's refusal",
            order_payload,
        ),
        vc(
            "m6_pay_vec_refusal_order_u",
            &["m6_pay_vec_refusal_order"],
            "a wrong U (step 4), a row resolve refuses (step 5), no delta (step 6): the U refusal",
            order_u,
        ),
        vc(
            "m6_pay_vec_refusal_order_resolve",
            &["m6_pay_vec_refusal_order"],
            "scale on a unit with no older() (step 5), no delta for the after() (step 6): resolve's refusal",
            order_resolve,
        ),
        vc(
            "m6_pay_vec_refusal_order_evaluator",
            &["m6_pay_vec_refusal_order"],
            "add-deadline-time with no time delta (step 6), a height delta with no anchor (step 7): the evaluator's refusal",
            order_evaluator,
        ),
        vc(
            "m6_pay_vec_refusal_order_seats",
            &["m6_pay_vec_refusal_order"],
            "m = 4 against n = 3 (step 3) and U = 2 on a one-unit template (step 4): the seats' refusal",
            order_seats,
        ),
        CardVector {
            stock: true,
            ..vc(
                "m6_pay_vec_pkh_bip44_vs_pr",
                &["m6_pay_vec_pkh_shwpkh_bip44_49_vs_pr"],
                "a convention card of top-level pkh(@0): stock md-codec reads its carried run at the BIP 44 path, mr at the Pr path",
                pkh_card,
            )
        },
        CardVector {
            stock: true,
            ..vc(
                "m6_pay_vec_shwpkh_bip49_vs_pr",
                &["m6_pay_vec_pkh_shwpkh_bip44_49_vs_pr"],
                "a convention card of sh(wpkh(@0)): stock md-codec reads its carried run at the BIP 49 path, mr at the Pr path",
                shwpkh_card,
            )
        },
        vc(
            "m6_pay_vec_md1_version12_refused",
            &[
                "m6_pay_vec_md1_version12_refused",
                "m6_pay_unknown_md1_version_refused",
            ],
            "a convention card whose carried md1 header has version 12: refused by mr's own check before md-codec",
            v12_conv_card,
        ),
        CardVector {
            input: CardInput::Chunks(f217_3_card),
            ..v(
                "m6_pay_vec_f217_md1_chunked",
                &["m6_pay_vec_f217_md1_chunked", "m6_pay_md1_card_form"],
                "the F-217 shape in wsh(sortedmulti(2,@0,@1,@2)): its (0,0) md1 exceeds 80 symbols and prints as md1 chunks, with the mint warning",
                String::new(),
            )
        },
        // ---- RB (spec e69c7f1 §4 step (4), r44 M-1, r45 M-2/M-3) -----------
        v(
            "m6_pay_vec_repeated_placeholder_refused",
            &["m6_pay_repeated_placeholder_refused"],
            "tr(@0,{pk(@1),pk(@1)}) flag clear, written by a raw payload writer (md-codec's decoder admits a repeated index; mr never writes one): refused at step (4) with the lexer's text",
            {
                let d = repeated_tr();
                clear(&d)
            },
        ),
        v(
            "m6_pay_vec_hash_fragment_warn",
            &["m6_pay_hash_fragment_warn"],
            "wsh(and_v(v:pk(@0),sha256(11…11))) flag clear, written by a raw payload writer past mr's lexer: decodes, with the hash-fragment warning the recovery verbs print",
            {
                let d = raw_keyless(&format!("wsh(and_v(v:pk(@0),sha256({})))", "11".repeat(32)));
                clear(&with_decl(&d, bip48_paths(d.n)))
            },
        ),
    ]
}

/// A flag-clear card of `d` (its own paths), preset `none`, no epoch axis.
fn clear(d: &Descriptor) -> String {
    let (t, s) = none();
    raw_card(&header(d, NO_AXIS, t, s, false), d)
}

/// `text` keyed with the synthetic keys and handed to md-codec's descriptor
/// route directly, past `mr`'s lexer (which refuses a repeated placeholder
/// and a hash fragment): a test writer of cards `mr` never writes. The TLVs
/// are dropped (keyless).
pub fn raw_keyless(text: &str) -> Descriptor {
    let mut keyed_text = text.to_owned();
    for k in (0..32u32).rev() {
        let key = crate::template::synthetic_key(k, Network::Testnet).expect("synthetic key");
        keyed_text = keyed_text.replace(&format!("@{k}"), &format!("{key}/<0;1>/*"));
    }
    let mut d = md_codec::descriptor_route::descriptor_from_text(&keyed_text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    d.tlv = TlvSection::new_empty();
    d
}

/// `tr(@0,{pk(@1),pk(@1)})` as a carried tree (n = 2, BIP 48 paths): the
/// template `tr(@0,{pk(@1),pk(@2)})` with its `@2` leaf relabelled `@1`
/// (md-codec's descriptor route gives each key its own index, so the raw
/// writer edits the tree).
pub fn repeated_tr() -> Descriptor {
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
    let mut d = keyless("tr(@0,{pk(@1),pk(@2)})");
    relabel(&mut d.tree, 2, 1);
    d.n = 2;
    with_decl(&d, bip48_paths(2))
}

/// The F-217 origin/key shape in a three-key template: `@0` and `@1` two
/// different keys at one origin with one fingerprint, `@2` its own (RA, spec
/// §3 "Which form": "in a template carrying enough keys that its payload
/// exceeds 80 symbols").
pub fn f217_three_keys() -> Descriptor {
    let mut keys = BTreeMap::new();
    keys.insert(0u32, fake_origin_key(1, "deadbeef"));
    keys.insert(1u32, fake_origin_key(2, "deadbeef"));
    keys.insert(2u32, fake_origin_key(3, "cafebabe"));
    parse_template(
        "wsh(sortedmulti(2,@0,@1,@2))",
        Keys::Given(&keys),
        Network::Testnet,
    )
    .expect("the three-key F-217 shape parses")
    .descriptor
}

/// A horizon header on `d` with no epoch axis.
fn h_hz_for(d: &Descriptor) -> Header {
    let (t, s) = none();
    let mut h = header(d, NO_AXIS, t, s, true);
    h.horizon = Some(20);
    h
}

/// Header bits with the identity seat map written out (m = `n`), which the
/// encoder never writes (it sets the seat-letter flag).
pub fn written_identity_bits(h: &Header, n: u8) -> BitRun {
    let mut hw = h.clone();
    // Encode with a non-identity map of the same length, then patch the
    // flag and letters: the written map sits last before the bundle,
    // purpose-number and rounds fields; this header has no bundle and no
    // rounds, and its purpose number (under the path-convention flag, spec
    // PR 35) follows the map.
    hw.seat_map = SeatMap::Written(vec![15; usize::from(n)]);
    assert!(hw.bundle.is_none() && hw.rounds.is_none());
    let hb = hw.encode(&CardRows).expect("header");
    let mut bits: Vec<bool> = (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect();
    let tail = hw.purpose_number().map_or(0, |pr| varint_bits(pr).len());
    let len = bits.len() - tail;
    let map_bits = 4 * usize::from(n);
    for (k, i) in (0..n).enumerate() {
        for b in 0..4 {
            bits[len - map_bits + 4 * k + b] = (i >> (3 - b)) & 1 == 1;
        }
    }
    BitRun::from_bits(&bits)
}

/// md-codec's `write_varint(v)` as bits.
fn varint_bits(v: u32) -> Vec<bool> {
    let mut w = md_codec::bitstream::BitWriter::new();
    md_codec::varint::write_varint(&mut w, v).expect("fits");
    let n = w.bit_len();
    BitRun::new(&w.into_bytes(), n).expect("run").to_bits()
}

/// The questions a vector depends on: none since Q35's closing (spec PR
/// 35: the purpose number is on the card and normative), as for Q1's.
pub fn provisional(_vec: &CardVector) -> Vec<Question> {
    Vec::new()
}

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// A decoded card's JSON (shared with M7's family, `crate::corpus_m7`).
pub(crate) fn card_json(c: &Card) -> Result<Value, Error> {
    let d = c.descriptor();
    let md1 = c.md1_00()?;
    let policy = md_codec::compute_wallet_policy_id(d)
        .map(|id| hex(id.as_bytes()))
        .map_err(|e| Error::Md(e.to_string()))?;
    Ok(json!({
        "ok": true,
        "header": header_json(&c.header),
        "lh": c.header_bit_len,
        "p_bits": c.payload.p.to_bit_string(),
        "p_total_bits": c.payload.p.bit_len(),
        "p_plus_bits": c.payload.p_plus.as_ref().map(BitRun::to_bit_string),
        "p_plus_total_bits": c.payload.p_plus.as_ref().map(BitRun::bit_len),
        "pad_bits": c.payload.pad_bits,
        "n": d.n,
        "paths": resolved_paths(d)?.iter().map(path_text).collect::<Vec<_>>(),
        "seat_letters": c.seat_letters.iter().map(|&l| crate::header::letter_char(l).to_string()).collect::<Vec<_>>(),
        "units": c.walk().units.iter().map(|u| u.text.clone()).collect::<Vec<_>>(),
        "slots": c.evaluator().slot_count(),
        "slot_refusals": (0..c.evaluator().slot_count())
            .filter_map(|s| c.evaluator().slot_refusal(s).map(|e| json!({ "slot": s, "refusal": e.to_string() })))
            .collect::<Vec<_>>(),
        "md1_00": { "strings": md1.strings, "warning": md1.warning() },
        "policy_id_00": policy,
        "warnings": c.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
    }))
}

/// A vector's JSON.
pub fn vector_json(vec: &CardVector) -> Result<Value, Error> {
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "note": vec.note,
    });
    input_json(&vec.input, &mut out);
    let mut per = serde_json::Map::new();
    for &net in vec.networks {
        let j = match decode_input(&vec.input, net) {
            Ok(c) => card_json(&c)?,
            Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
        };
        per.insert(net.as_str().to_owned(), j);
    }
    out["decode"] = Value::Object(per);
    if vec.stock {
        out["stock_md_codec_on_carried_run"] = stock_json(&vec.input)?;
    }
    Ok(out)
}

/// Records a vector's card in its JSON: `"card"` for one string; for a
/// chunked card its `"form"` and `"chunks"` (shared with M7's family).
pub(crate) fn input_json(input: &CardInput, out: &mut Value) {
    match input {
        CardInput::String(s) => out["card"] = json!(s),
        CardInput::Chunks(c) => {
            out["form"] = json!("chunked (spec §3 Chunked form, M8)");
            out["chunks"] = json!(c);
        }
    }
}

/// Decodes a vector's card on `network`: one string, or a chunk set.
pub fn decode_input(input: &CardInput, network: Network) -> Result<Card, Error> {
    match input {
        CardInput::String(s) => card::decode_string(s, network),
        CardInput::Chunks(c) => crate::chunked::decode_chunks(c, network),
    }
}

/// A card's bits from the header's first symbol on: a single string's data
/// symbols, or a chunk set's reassembled content.
fn card_bits(input: &CardInput) -> Result<BitRun, Error> {
    match input {
        CardInput::String(s) => BitRun::from_symbols(&crate::codex32::unwrap(s)?),
        CardInput::Chunks(c) => crate::chunked::check_set(c)?.content_run(),
    }
}

/// What stock md-codec's `decode_payload` makes of a card's carried run
/// (spec §3: the run "must never be decoded as one").
fn stock_json(input: &CardInput) -> Result<Value, Error> {
    let bits = card_bits(input)?;
    let hd = crate::header::decode(&bits.to_symbols(), &CardRows)?;
    let run = bits.tail(hd.symbols * crate::header::SYMBOL_BITS);
    Ok(match md_codec::decode_payload(run.bytes(), run.bit_len()) {
        Ok(d) => json!({
            "ok": true,
            "paths": resolved_paths(&d)?.iter().map(path_text).collect::<Vec<_>>(),
            "policy_id": md_codec::compute_wallet_policy_id(&d).map(|id| hex(id.as_bytes())).map_err(|e| Error::Md(e.to_string()))?,
        }),
        Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
    })
}
