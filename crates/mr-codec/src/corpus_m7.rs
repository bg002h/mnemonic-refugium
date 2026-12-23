//! M7's vector family (plan §4): a card's identity, the set id and the card
//! digest (spec §3 "Identity", "Card digest", "Bit packing").
//!
//! A vector is a card (a single `mr1` string, or a chunked card's chunk
//! strings in M8's framing). Its JSON records, per network it is
//! decoded on, everything M6's card vectors record (the header, Lh, P, P⁺,
//! the (0, 0) md1 card and policy id) plus the identity: H, its alignment
//! pad, `total_bits`, the digest's pad and preimage, the digest, the set id's
//! header bits and preimage, the set id and its 32-bit prefix; or the
//! refusal.
//!
//! Tags: the header layout and the set-id hash are normative since the
//! owner closed §9 Q1 (2026-10-04), so they add no tag; a card
//! with the path convention adds none either since the owner closed §9 Q35
//! (spec PR 35: its P⁺ and (0, 0) policy id use the purpose number 270028,
//! which the card carries).
//!
//! The builders are public so the M7 tests build their cards the same way.

use serde_json::{Value, json};

use crate::card::{BitRun, Card, carried_bits};
use crate::corpus_m6::{
    self as c6, CardInput, CardVector, MAIN_SIGNET, NO_AXIS, OWNER_HEIR, SORTED3, bip48_paths,
    conv, header, keyless, none, raw_card, with_decl,
};
use crate::header::{
    AccountSeed, BundleEntry, Header, OwnMark, Purpose, SeatMap, SeatRound, SlotTable,
};
use crate::identity;
use crate::layout::Question;
use crate::rows::{CardRows, Preset};
use crate::{Error, Network};

/// Every network: identity does not depend on the network (spec §3: "a
/// mainnet and a signet card with the same content are the same bytes, with
/// one set id and one digest").
pub const ALL_NETWORKS: &[Network] = &[
    Network::Main,
    Network::Signet,
    Network::Testnet,
    Network::Regtest,
];

const T: Network = Network::Testnet;

/// Seat 1 at round 2 (spec §3: "and with seat 1 at round 2").
pub const SEAT1_ROUND2: [SeatRound; 1] = [SeatRound { seat: 1, round: 2 }];

/// The spec's three-seat card (`wsh(sortedmulti(2,@0,@1,@2))`, preset
/// `none`, the path convention) with `rounds`.
pub fn three_seat(rounds: Option<&[SeatRound]>) -> (Header, BitRun) {
    let d = keyless(SORTED3);
    let (t, s) = none();
    let mut h = header(&d, NO_AXIS, t, s, true);
    h.rounds = rounds.map(<[SeatRound]>::to_vec);
    let carried = carried_bits(&conv(&d, rounds, T), true).expect("carried");
    (h, carried)
}

/// The epoch axis of [`owner_heir_classic`]: Δ = 2,016 blocks, the
/// template's own `after()` anchoring it.
pub const OWNER_HEIR_CLASSIC_AXIS: crate::eval::EpochAxis = crate::eval::EpochAxis {
    delta_height: Some(2_016),
    ..NO_AXIS
};

/// The owner-heir card with preset `classic` and Δ = 2,016 blocks: Lh = 6
/// (the version and chunk flag) + 8 (the card flags) + 6 (shape block 0's
/// flags) + 15 (the varint of 2,016) + 5 + 5 + 2 + 27 (the purpose number,
/// spec PR 35) = 74.
pub fn owner_heir_classic() -> (Header, BitRun) {
    let d = keyless(OWNER_HEIR);
    let h = header(
        &d,
        OWNER_HEIR_CLASSIC_AXIS,
        SlotTable::Preset(Preset::Classic.id()),
        17,
        true,
    );
    let carried = carried_bits(&conv(&d, None, T), true).expect("carried");
    (h, carried)
}

/// [`owner_heir_classic`] with every field the set id leaves out set: a
/// horizon of 25 years, row 1 marked its own wallet with its consent bit,
/// a written seat map (B, A) and a bundle list (an md1 card and the BIP 84
/// account 0 of every seed held). Its set id is [`owner_heir_classic`]'s;
/// its digest is not.
pub fn owner_heir_outside_fields() -> (Header, BitRun) {
    with_outside_fields(owner_heir_classic())
}

/// An owner-heir card with every field the set id leaves out set.
fn with_outside_fields((mut h, carried): (Header, BitRun)) -> (Header, BitRun) {
    h.horizon = Some(25);
    let mut marks = vec![OwnMark::Unmarked; 16];
    marks[0] = OwnMark::Marked { open_consent: true };
    h.own_wallet = Some(marks);
    h.seat_map = SeatMap::Written(vec![1, 0]);
    h.bundle = Some(vec![
        BundleEntry::Md1 {
            policy_id_prefix: 0x1234_5678,
        },
        BundleEntry::Account {
            seed: AccountSeed::Held,
            purpose: Purpose::Bip84,
            account: 0,
        },
    ]);
    (h, carried)
}

/// Seat 1 at round 16, whose round varint is 9 bits.
pub const SEAT1_ROUND16: [SeatRound; 1] = [SeatRound { seat: 1, round: 16 }];

/// The first card of a pool, `card` with seat 1 at account round 1, 2, …
/// (another path, so another header length), whose Lh and `total_bits`
/// `want` accepts.
fn first_round(
    card: impl Fn(&[SeatRound]) -> (Header, BitRun),
    want: impl Fn(usize, usize) -> bool,
) -> (Header, BitRun) {
    (1..=1024)
        .map(|round| card(&[SeatRound { seat: 1, round }]))
        .find(|(h, p)| {
            let lh = h.encode(&CardRows).expect("header").bit_len();
            want(lh, p.bit_len())
        })
        .expect("a round of the pool")
}

/// A card whose Lh ≡ 1 (mod 5), so its alignment pad is 4 bits: the first
/// [`owner_heir_classic`] with rounds that has it.
pub fn lh_mod5() -> (Header, BitRun) {
    first_round(
        |rounds| {
            let (mut h, _) = owner_heir_classic();
            h.rounds = Some(rounds.to_vec());
            let d = conv(&keyless(OWNER_HEIR), Some(rounds), T);
            (h, carried_bits(&d, true).expect("carried"))
        },
        |lh, _| lh % 5 == 1,
    )
}

/// A card whose Lh + `total_bits` ≡ 0 (mod 8), so the digest's pad is empty
/// (the digest takes H ‖ u32be(total_bits) ‖ P, spec §3 *Shapes*): the first
/// [`three_seat`] card with rounds that has it.
pub fn pad_empty() -> (Header, BitRun) {
    first_round(
        |rounds| three_seat(Some(rounds)),
        |lh, total_bits| (lh + total_bits) % 8 == 0,
    )
}

/// What [`pad_empty`] shows.
pub const PAD_EMPTY_NOTE: &str = "the three-seat card with seat 1 at round 4, the first round that gives it: Lh = 76 and total_bits = 60, so Lh + total_bits = 136 ≡ 0 (mod 8) and the digest's pad is empty";

/// A flag-clear three-seat card whose seats 0 and 1 have letter A and one
/// BIP 48 path (the same-letter paths rule refuses it) and whose bundle list
/// names its own set id (the self-reference rule refuses it too).
pub fn self_ref_seat_paths() -> (Header, BitRun) {
    let mut decl = bip48_paths(3);
    if let md_codec::PathDeclPaths::Divergent(paths) = &mut decl.paths {
        paths[1] = paths[0].clone();
    }
    let d = with_decl(&keyless(SORTED3), decl);
    let (t, s) = none();
    let mut h = header(&d, NO_AXIS, t, s, false);
    h.seat_map = SeatMap::Written(vec![0, 0, 2]);
    let carried = carried_bits(&d, false).expect("carried");
    h.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: set_id_of(&h, &carried).prefix32(),
    }]);
    (h, carried)
}

/// A single-string card from a header and a carried run.
pub fn string(h: &Header, carried: &BitRun) -> String {
    c6::raw_string(h, carried, 0)
}

/// The set id of a header and carried run (no decode).
pub fn set_id_of(h: &Header, carried: &BitRun) -> identity::SetId {
    identity::set_id(h, &CardRows, carried).expect("set id")
}

fn vc(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    input: CardInput,
) -> CardVector {
    CardVector {
        name,
        trace_rows,
        note,
        input,
        networks: MAIN_SIGNET,
        convention: true,
        stock: false,
    }
}

/// Every M7 vector.
pub fn vectors() -> Vec<CardVector> {
    let (h0, p0) = three_seat(None);
    let (h2, p2) = three_seat(Some(&SEAT1_ROUND2));
    let (hc, pc) = lh_mod5();
    let (ho, po) = with_outside_fields(lh_mod5());
    let (he, pe) = pad_empty();

    // A flag-clear card: explicit BIP 48 paths in P.
    let flat = with_decl(&keyless(SORTED3), bip48_paths(3));
    let (tf, sf) = none();
    let h_flat = header(&flat, NO_AXIS, tf, sf, false);
    let flat_card = raw_card(&h_flat, &flat);

    // Two cards that name each other (spec §3: "the bundle list stays out so
    // that two cards can name each other").
    let id0 = set_id_of(&h0, &p0);
    let id2 = set_id_of(&h2, &p2);
    let mut ha = h0.clone();
    ha.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: id2.prefix32(),
    }]);
    let mut hb = h2.clone();
    hb.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: id0.prefix32(),
    }]);

    // A card naming itself: refused.
    let mut hs = h0.clone();
    hs.bundle = Some(vec![
        BundleEntry::Card {
            set_id_prefix: id2.prefix32(),
        },
        BundleEntry::Card {
            set_id_prefix: id0.prefix32(),
        },
    ]);

    // The order: a self-reference and an unknown TLV (step 2): the
    // payload's refusal.
    let mut unk = conv(&keyless(SORTED3), None, T);
    unk.tlv.unknown = vec![(0x05, vec![0b1010_0000], 3)];
    let p_unk = crate::corpus_m6::unchecked_carried(&unk, true);
    let mut h_unk = h0.clone();
    h_unk.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: set_id_of(&h0, &p_unk).prefix32(),
    }]);
    // A self-reference and U = 2 on a one-unit template (step 4): the
    // self-reference's refusal (step 3).
    let mut h_u = h0.clone();
    h_u.units = 2;
    let self_u = set_id_of(&h_u, &p0).prefix32();
    h_u.bundle = Some(vec![BundleEntry::Card {
        set_id_prefix: self_u,
    }]);
    // A self-reference and two same-letter seats at one path, both step 3:
    // the self-reference is checked first (errata E24; M7 review Minor-1).
    let (h_sp, p_sp) = self_ref_seat_paths();

    // The three-seat card's content as a chunked card of two chunks (M8's
    // framing: P then the zero bits to a byte): the same content, another
    // physical form.
    let chunked = crate::chunked::frame(
        &crate::chunked::content(&h0.encode(&CardRows).expect("header"), &p0),
        Some(2),
    )
    .expect("frames");

    vec![
        vc(
            "m7_id_vec_three_seat_round0",
            &[
                "m7_id_vec_three_seat_rounds",
                "m7_id_network_independent",
                "m7_id_setid_preimage",
                "m7_id_msb_first_packing",
                "m7_id_digest",
            ],
            "the spec's three-seat card wsh(sortedmulti(2,@0,@1,@2)) at round 0: P⁺, the (0, 0) md1 and policy id differ on mainnet and signet, the set id and digest do not",
            CardInput::String(string(&h0, &p0)),
        ),
        vc(
            "m7_id_vec_three_seat_round2",
            &[
                "m7_id_vec_three_seat_rounds",
                "m7_id_network_independent",
                "m7_id_rounds_in_setid",
            ],
            "the same card with seat 1 at round 2: a new set id (the rounds field stays in it)",
            CardInput::String(string(&h2, &p2)),
        ),
        vc(
            "m7_id_vec_digest_lh_mod5",
            &["m7_id_vec_digest_lh_mod5", "m7_id_digest"],
            "owner and heir, preset classic, Δ = 2,016 blocks, seat 1 at round 4: Lh = 91 ≡ 1 (mod 5), so the header's 4-bit alignment pad is on the card and not in the digest",
            CardInput::String(string(&hc, &pc)),
        ),
        vc(
            "m7_id_vec_digest_pad_empty",
            &["m7_id_vec_digest_pad_empty", "m7_id_digest"],
            PAD_EMPTY_NOTE,
            CardInput::String(string(&he, &pe)),
        ),
        vc(
            "m7_id_vec_setid_excludes_fields",
            &["m7_id_setid_excludes_fields", "m7_id_setid_preimage"],
            "m7_id_vec_digest_lh_mod5 with a horizon, an own-wallet mark and consent, a written seat map and a bundle list: the same set id, another digest",
            CardInput::String(string(&ho, &po)),
        ),
        CardVector {
            networks: ALL_NETWORKS,
            convention: false,
            ..vc(
                "m7_id_vec_flag_clear",
                &["m7_id_network_independent", "m7_id_setid_preimage"],
                "a flag-clear card at BIP 48 paths: P carries the paths, and the ids are the same on every network",
                CardInput::String(flat_card),
            )
        },
        vc(
            "m7_id_vec_mutual_a",
            &["m7_id_setid_preimage", "m7_id_bundle_self_ref_refused"],
            "the round-0 three-seat card naming the round-2 card by its set-id prefix (each names the other)",
            CardInput::String(string(&ha, &p0)),
        ),
        vc(
            "m7_id_vec_mutual_b",
            &["m7_id_setid_preimage", "m7_id_bundle_self_ref_refused"],
            "the round-2 three-seat card naming the round-0 card by its set-id prefix (each names the other)",
            CardInput::String(string(&hb, &p2)),
        ),
        vc(
            "m7_id_vec_bundle_self_ref_refused",
            &["m7_id_bundle_self_ref_refused"],
            "the round-0 three-seat card whose bundle list's second kind-0 entry is its own set-id prefix: refused",
            CardInput::String(string(&hs, &p0)),
        ),
        vc(
            "m7_id_vec_bundle_self_ref_order_payload",
            &["m7_id_bundle_self_ref_refused"],
            "a self-reference (step 3) and an unknown TLV (step 2): the payload's refusal",
            CardInput::String(string(&h_unk, &p_unk)),
        ),
        vc(
            "m7_id_vec_bundle_self_ref_order_u",
            &["m7_id_bundle_self_ref_refused"],
            "a self-reference (step 3) and U = 2 on a one-unit template (step 4): the self-reference's refusal",
            CardInput::String(string(&h_u, &p0)),
        ),
        CardVector {
            convention: false,
            networks: &[Network::Testnet],
            ..vc(
                "m7_id_vec_bundle_self_ref_order_seat_paths",
                &["m7_id_bundle_self_ref_refused"],
                "a self-reference and seats 0 and 1 with letter A at one BIP 48 path (both step 3): the self-reference's refusal, checked before the same-letter paths",
                CardInput::String(string(&h_sp, &p_sp)),
            )
        },
        vc(
            "m7_id_vec_chunked_form",
            &["m7_id_digest"],
            "m7_id_vec_three_seat_round0's content as a chunked card of 2 chunks (the chunked framing): the same set id and digest",
            CardInput::Chunks(chunked),
        ),
    ]
}

/// The questions a vector depends on.
pub fn provisional(vec: &CardVector) -> Vec<Question> {
    c6::provisional(vec)
}

fn bits_text(b: &[bool]) -> String {
    b.iter().map(|&x| if x { '1' } else { '0' }).collect()
}

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// A decoded card's identity JSON.
pub fn identity_json(c: &Card) -> Result<Value, Error> {
    let hb = c.header.encode(&CardRows)?;
    let sf = c.header.encode_set_id_form(&CardRows)?;
    let p = &c.payload.p;
    let lh = hb.bit_len();
    let sid_pre = identity::set_id_preimage(&c.header, &CardRows, p)?;
    let dig_pre = identity::digest_preimage(&hb, p)?;
    let sf_bits: Vec<bool> = (0..sf.bit_len()).map(|i| sf.bit(i) == Some(true)).collect();
    Ok(json!({
        "header_bits": hb.to_bit_string(),
        "lh": lh,
        "lh_mod_5": lh % 5,
        "header_pad_bits": hb.pad_bits(),
        "total_bits": p.bit_len(),
        "digest_pad_bits": (8 - (lh + p.bit_len()) % 8) % 8,
        "digest_preimage": hex(&dig_pre),
        "digest": c.digest().to_hex(),
        "set_id_header_bits": bits_text(&sf_bits),
        "set_id_preimage": hex(&sid_pre),
        "set_id": c.set_id().to_hex(),
        "set_id_prefix32": format!("{:08x}", c.set_id().prefix32()),
    }))
}

/// A vector's JSON.
pub fn vector_json(vec: &CardVector) -> Result<Value, Error> {
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "note": vec.note,
    });
    c6::input_json(&vec.input, &mut out);
    let mut per = serde_json::Map::new();
    for &net in vec.networks {
        let j = match c6::decode_input(&vec.input, net) {
            Ok(c) => {
                let mut j = c6::card_json(&c)?;
                j["identity"] = identity_json(&c)?;
                j
            }
            Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
        };
        per.insert(net.as_str().to_owned(), j);
    }
    out["decode"] = Value::Object(per);
    Ok(out)
}
