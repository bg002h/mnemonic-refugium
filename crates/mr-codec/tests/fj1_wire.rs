//! Fold J, slice J1, the wire (TRACE section "Fold J, slice J1", rows
//! `fj1_hdr_*` and `fj1_id_*`; spec §3 *Shapes*, §5d).

use crate::fj1_codec::{self as f, RawLink};
use mr_codec::Error;
use mr_codec::header::{CardLink, card_flag};
use mr_codec::rows::CardRows;

#[test]
fn fj1_hdr_identity_matches_independent_script() {
    // Spec §3 *Shapes* ("The successor link is 128 bits; the addendum link
    // 77 bits"), §5d: the cards N, A, A2, S, SA and R rebuilt from
    // `scripts/fold-j1-identity.py`'s inputs, written by the build, decoded,
    // and every output compared with the script's.
    let cards = f::json()["cards"].as_array().expect("cards");
    let names: Vec<&str> = cards.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["N", "A", "A2", "S", "SA", "R"]);
    for name in names {
        let card = f::card(name);
        let out = &f::entry(name)["out"];
        let ps = f::payloads(name);
        let lengths: Vec<usize> = ps[..ps.len() - 1].iter().map(|p| p.bit_len()).collect();
        assert_eq!(
            card.header
                .encode_with_lengths(&CardRows, &lengths)
                .unwrap()
                .to_bit_string(),
            out["header_bits"].as_str().unwrap(),
            "{name}: header bits"
        );
        // The spec's grammar, written in the test, gives the same card.
        assert_eq!(
            f::spec(name).strings(&ps),
            f::strings(name),
            "{name}: the spec writer"
        );
        assert_eq!(card.header.link, f::link(name), "{name}: Header::link");
        assert_eq!(
            card.set_id().to_hex(),
            out["set_id"].as_str().unwrap(),
            "{name}: set id"
        );
        assert_eq!(
            card.digest().to_hex(),
            out["digest"].as_str().unwrap(),
            "{name}: digest"
        );
        let ids = out["display_ids"].as_array().unwrap();
        assert_eq!(card.shape_count(), ids.len(), "{name}");
        for (k, id) in ids.iter().enumerate() {
            let shape = card.shape(k).unwrap();
            assert_eq!(
                f::hex4(shape.display_id()),
                id.as_str().unwrap(),
                "{name}: shape {k}"
            );
            assert_eq!(shape.payload().p, ps[k], "{name}: P_{k}");
            assert_eq!(
                shape.seats(),
                f::shape_seats(name)[k],
                "{name}: shape {k}'s seats"
            );
        }
        for ch in out["chains"].as_array().unwrap() {
            let [k, e, s, want] = [0, 1, 2, 3].map(|i| ch[i].as_u64().unwrap());
            // The cards have no epoch axis, so only epoch 0 is a member;
            // every (e, s) is checked on the chain layout the evaluator
            // carries (S_total, base_k), epoch 0 on the member too.
            let ev = card.shape(k as usize).unwrap().evaluator();
            let (s_total, base) = ev.chain_layout();
            assert_eq!(
                2 * (u64::from(s_total) * e + u64::from(base) + s),
                want,
                "{name}: shape {k} ({e}, {s})"
            );
            if e == 0 {
                let m = ev
                    .member(e, s as usize)
                    .unwrap_or_else(|x| panic!("{name}: ({k}, {e}, {s}): {x}"));
                assert_eq!(
                    u64::from(m.chain),
                    want,
                    "{name}: shape {k} member ({e}, {s})"
                );
            }
        }
    }
}

#[test]
fn fj1_hdr_both_flags_refused() {
    // Spec §3 *Shapes*, decode texts: both flags set, refused when flag
    // bit 2 is read; a card ending at bit 2 gives the same text.
    let mut s = f::spec("N");
    s.successor_flag = Some(true);
    s.addendum_flag = Some(true);
    f::refused(
        s.decode(&f::payloads("N")),
        Error::SuccessorAndAddendum,
        "malformed: the successor and addendum flags are both set",
    );
    let mut w = f::W::default();
    w.put(1, 5);
    w.put(0, 1);
    for i in 0..=card_flag::ADDENDUM {
        w.put(
            u64::from(i == card_flag::SUCCESSOR || i == card_flag::ADDENDUM),
            1,
        );
    }
    w.pad_to(5);
    let symbols: Vec<u8> =
        w.0.chunks(5)
            .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
            .collect();
    assert_eq!(
        mr_codec::header::decode(&symbols, &CardRows).unwrap_err(),
        Error::SuccessorAndAddendum
    );
}

#[test]
fn fj1_hdr_sigma_base_zero_refused() {
    let mut s = f::spec("A");
    let Some(RawLink::Addendum(p, _, n)) = s.link else {
        panic!("A is an addendum")
    };
    s.link = Some(RawLink::Addendum(p, 0, n));
    f::refused(
        s.decode(&f::payloads("A")),
        Error::SigmaBaseZero,
        "malformed: σ_base is 0 on an addendum card",
    );
}

#[test]
fn fj1_hdr_addendum_s_total_below_slots_refused() {
    let mut s = f::spec("A");
    let Some(RawLink::Addendum(p, _, n)) = s.link else {
        panic!("A is an addendum")
    };
    s.link = Some(RawLink::Addendum(p, 18, n));
    f::refused(
        s.decode(&f::payloads("A")),
        Error::AddendumSlotsBeyondTotal {
            total: 18,
            first: 18,
            last: 18,
        },
        "malformed: S_total is 18, below the addendum's slots 18 … 18",
    );
    s.link = Some(RawLink::Addendum(p, 17, n));
    let c = s.decode(&f::payloads("A")).expect("σ_base 17 decodes");
    assert!(matches!(
        c.header.link,
        Some(CardLink::Addendum { sigma_base: 17, .. })
    ));
}

#[test]
fn fj1_hdr_addendum_n_new_above_m_refused() {
    let mut s = f::spec("A");
    let Some(RawLink::Addendum(p, sigma, _)) = s.link else {
        panic!("A is an addendum")
    };
    s.link = Some(RawLink::Addendum(p, sigma, 5));
    f::refused(
        s.decode(&f::payloads("A")),
        Error::AddendumNewSeats { n_new: 5, m: 4 },
        "malformed: an addendum card adds 5 seats but has 4",
    );
}

#[test]
fn fj1_hdr_addendum_rule_5_new_seats_only() {
    // A decodes although its shapes use neither @1 nor @2.
    f::card("A");
    let mut s = f::spec("A");
    let Some(RawLink::Addendum(p, sigma, _)) = s.link else {
        panic!("A is an addendum")
    };
    s.link = Some(RawLink::Addendum(p, sigma, 2));
    f::refused(
        s.decode(&f::payloads("A")),
        Error::CardSeatUnused(2),
        "malformed: card seat @2 is used by no shape",
    );
}

#[test]
fn fj1_hdr_grammar_link_fields() {
    // Spec §3 *Shapes*, the grammar: a successor writes pred_digest then
    // pred_set_id after the horizon field and before K; an addendum
    // parent_set_id, σ_base, n_new, and shape 0's fields (j) and (k). The
    // spec writer equals the build's header on S, A and SA, and each
    // decodes back to its header.
    for name in ["S", "A", "SA"] {
        let ps = f::payloads(name);
        let lengths: Vec<usize> = ps[..ps.len() - 1].iter().map(|p| p.bit_len()).collect();
        let want = f::header(name);
        let bits = want
            .encode_with_lengths(&CardRows, &lengths)
            .unwrap()
            .to_bit_string();
        let spec: String = f::spec(name)
            .bits()
            .0
            .iter()
            .map(|&b| if b { '1' } else { '0' })
            .collect();
        assert_eq!(bits, spec, "{name}: the header bits");
        let card = f::card(name);
        assert_eq!(card.header, want.canonical(), "{name}: decodes back");
        assert!(card.header.link.is_some(), "{name}: Header::link");
        // No horizon: the link starts right after the 5 + 1 + 8 bits.
        let link = &bits[14..];
        match want.link {
            Some(CardLink::Successor {
                pred_digest,
                pred_set_id,
            }) => {
                let hex = |b: &[u8; 8]| -> String {
                    b.iter().fold(String::new(), |t, x| t + &format!("{x:08b}"))
                };
                assert_eq!(&link[..64], hex(&pred_digest), "{name}: pred_digest");
                assert_eq!(&link[64..128], hex(&pred_set_id), "{name}: pred_set_id");
                // K − 1 then S_total − 1 follow.
                assert_eq!(&link[128..131], format!("{:03b}", card.shape_count() - 1));
            }
            Some(CardLink::Addendum {
                parent_set_id,
                sigma_base,
                n_new,
            }) => {
                let hex = |b: &[u8; 8]| -> String {
                    b.iter().fold(String::new(), |t, x| t + &format!("{x:08b}"))
                };
                assert_eq!(&link[..64], hex(&parent_set_id), "{name}: parent_set_id");
                assert_eq!(&link[64..72], format!("{sigma_base:08b}"));
                assert_eq!(&link[72..77], format!("{n_new:05b}"));
                assert_eq!(card.header.shape0_mapping, Some(vec![0, 3]));
            }
            None => panic!("{name} is a later card"),
        }
    }
}

#[test]
fn fj1_hdr_addendum_without_shape_table_refused() {
    let mut s = f::spec("A");
    s.shape_table = None;
    f::refused(
        s.decode(&f::payloads("A")),
        Error::AddendumWithoutShapeTable,
        "malformed: an addendum card without the shape table",
    );
}

#[test]
fn fj1_hdr_link_without_convention_refused() {
    let mut s = f::spec("S");
    s.convention = false;
    f::refused(
        s.decode(&f::payloads("S")),
        Error::SuccessorWithoutConvention,
        "malformed: a successor card without the path convention",
    );
    let mut s = f::spec("A");
    s.convention = false;
    f::refused(
        s.decode(&f::payloads("A")),
        Error::AddendumWithoutConvention,
        "malformed: an addendum card without the path convention",
    );
}

#[test]
fn fj1_hdr_addendum_bundle_flag_refused() {
    let mut s = f::spec("A");
    s.bundle = Some(f::child_bundle(1, 6));
    f::refused(
        s.decode(&f::payloads("A")),
        Error::AddendumWithBundle,
        "malformed: an addendum card with a bundle list",
    );
}

#[test]
fn fj1_hdr_floor_flag_still_refused() {
    // W-14 stage 1 (spec §3 *Reserved flags*): the bit after the horizon's 5
    // low bits, fold I's floor flag, is the horizon's high bit, and no
    // refusal reads it. N (a first card, no epoch axis): its header decodes
    // and the payload's horizon rule refuses it, the bit set as clear.
    let mut s = f::spec("N");
    s.horizon = Some(20);
    let clear = s.decode(&f::payloads("N")).unwrap_err();
    s.floor = true;
    assert_eq!(clear, Error::HorizonNoEpochAxis);
    assert_eq!(s.decode(&f::payloads("N")).unwrap_err(), clear);
    // S and A (each carries a horizon without an axis): 5 low bits 20 and
    // the bit set decode as horizon 52.
    for n in ["S", "A"] {
        let mut s = f::spec(n);
        s.horizon = Some(20);
        s.floor = true;
        assert_eq!(
            s.decode(&f::payloads(n))
                .unwrap_or_else(|e| panic!("{n}: {e}"))
                .header
                .horizon,
            Some(52),
            "{n}"
        );
    }
    // The successor and addendum flags are no longer reserved.
    assert!(matches!(
        f::card("S").header.link,
        Some(CardLink::Successor { .. })
    ));
    assert!(matches!(
        f::card("A").header.link,
        Some(CardLink::Addendum { .. })
    ));
}

#[test]
fn fj1_hdr_addendum_shape0_rules_4_and_9() {
    // Rule 4: shape 0 with two equal mapping entries.
    let mut s = f::spec("A");
    s.blocks[0].seats = Some(vec![0, 0]);
    f::refused(
        s.decode(&f::payloads("A")),
        Error::ShapeMappingRepeat { shape: 0, seat: 0 },
        "malformed: shape 0 maps two of its seats to card seat @0",
    );
    // Rule 9: a two-leaf tap tree whose leaves sit on card seats 3, 0 in
    // that branch order (the internal key on seat 1); in the canonical
    // order 0, 3 it decodes.
    let n = f::card("N");
    let tap = "tr(@0,{pk(@1),pk(@2)})";
    let (s, ps) = f::raw_addendum(&n, 2, 1, Some(vec![1, 2, 5, 6]), &[(tap, &[1, 3, 0])]);
    f::refused(
        s.decode(&ps),
        Error::TapBranchOrder { shape: 0 },
        "malformed: shape 0 has a tap-tree branch whose first subtree does not hold the lower card seat",
    );
    let (s, ps) = f::raw_addendum(&n, 2, 1, Some(vec![1, 2, 5, 6]), &[(tap, &[1, 0, 3])]);
    s.decode(&ps).expect("the canonical branch order decodes");
}

#[test]
fn fj1_hdr_addendum_m_from_shapes() {
    // Under seat = letter with identity letters A … D: m = 4 from the
    // shapes, the new seat @3.
    let mut s = f::spec("A");
    s.seat_map = None;
    let c = s.decode(&f::payloads("A")).expect("decodes");
    assert_eq!(c.seat_letters, vec![0, 1, 2, 3]);
    assert!(matches!(
        c.header.link,
        Some(CardLink::Addendum { n_new: 1, .. })
    ));
}

#[test]
fn fj1_hdr_addendum_m_is_highest_mapped_plus_one() {
    // AM: n_new 0, one shape on card seats 0 and 1, seat = letter clear.
    let n = f::card("N");
    let am = [("wsh(multi(1,@0,@1))", &[0u8, 1][..])];
    let (s, ps) = f::raw_addendum(&n, 2, 0, Some(vec![1, 2, 5]), &am);
    f::refused(
        s.decode(&ps),
        Error::CardSeatUnused(2),
        "malformed: card seat @2 is used by no shape",
    );
    let (s, ps) = f::raw_addendum(&n, 2, 0, Some(vec![1, 2]), &am);
    assert_eq!(s.decode(&ps).expect("m 2 decodes").seat_letters.len(), 2);
    assert_eq!(f::card("A").seat_letters.len(), 4);
}

#[test]
fn fj1_id_link_fields_in_set_id_and_digest() {
    let (n, s, a) = (f::card("N"), f::card("S"), f::card("A"));
    assert_ne!(s.set_id(), n.set_id());
    assert_ne!(a.set_id(), n.set_id());
    let ps = f::payloads("S");
    let mut zero = f::spec("S");
    zero.link = Some(RawLink::Successor([0; 8], [0; 8]));
    let z = zero.decode(&ps).expect("decodes");
    assert_ne!(z.set_id(), s.set_id(), "the link fields are in B");
    let Some(RawLink::Successor(mut d, id)) = f::spec("S").link else {
        panic!("S is a successor")
    };
    d[7] ^= 1;
    let mut one = f::spec("S");
    one.link = Some(RawLink::Successor(d, id));
    let o = one.decode(&ps).expect("decodes");
    assert_ne!(o.set_id(), s.set_id());
    assert_ne!(o.digest(), s.digest());
}

#[test]
fn fj1_id_addendum_shape0_display_id() {
    // B_0 = fields a–h ‖ u8(n) ‖ the mapping 0, 3 as two 5-bit card seats ‖
    // u16be(total_bits) ‖ P_0, MSB-first, one zero pad.
    use sha2::Digest;
    let p = &f::payloads("A")[0];
    let mut w = f::W::default();
    for b in [false, false, false, false, true, false] {
        w.put(u64::from(b), 1);
    }
    w.put(1, 5); // U
    w.put(0, 5); // S − 1
    w.put(0, 2); // preset none
    w.put(2, 8); // n
    w.put(0, 5);
    w.put(3, 5);
    w.put(p.bit_len() as u64, 16);
    w.0.extend(p.to_bits());
    w.pad_to(8);
    let bytes: Vec<u8> =
        w.0.chunks(8)
            .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
            .collect();
    let mut h = sha2::Sha256::new();
    h.update(b"mr1/shape");
    h.update(&bytes);
    let id: [u8; 4] = h.finalize()[..4].try_into().unwrap();
    let a = f::card("A");
    assert_eq!(a.shape(0).unwrap().display_id(), id);
    // N's display ids are unchanged by J1 (measured at the J1 build's base).
    let n = f::card("N");
    assert_eq!(n.shape(0).unwrap().display_hex(), "e57ec4f8");
    assert_eq!(n.shape(1).unwrap().display_hex(), "ebef426b");
}
