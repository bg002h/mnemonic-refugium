//! FIX_xr_codec_refusals item C: `network::check_tlv_handout` reads every
//! shape's Pubkeys TLV (spec §7 `--network`; spec §3 *Shapes*: each shape
//! carries its own), each entry's local `@j` named by its card seat.

use md_codec::Descriptor;
use mr_codec::card::{self, Card};
use mr_codec::chunked;
use mr_codec::corpus_m6 as c6;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, ShapeHeader, SlotTable};
use mr_codec::rows::Preset;
use mr_codec::{Error, Network};

const T: Network = Network::Signet;
const J1: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
const WAIT: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";

fn units(d: &Descriptor) -> u8 {
    mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8
}

/// `local` keyless at card seats `seats`, with Pubkeys TLV entries `keyed`
/// (local seat, chain code ‖ key).
fn shape_d(local: &str, seats: &[u8], keyed: &[(u8, [u8; 65])]) -> Descriptor {
    let mut d = c6::keyless(local);
    if !keyed.is_empty() {
        d.tlv.pubkeys = Some(keyed.to_vec());
    }
    card::with_convention_seat_paths(&d, seats, None, T).expect("seat paths")
}

fn shape_h(d: &Descriptor, mapping: &[u8]) -> ShapeHeader {
    ShapeHeader {
        axis: EpochAxis::none(),
        units: units(d),
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        n: d.n,
        mapping: mapping.to_vec(),
    }
}

/// A signet path-convention card of two shapes: shape 0 on card seats @0,
/// @1 with no Pubkeys TLV; shape 1 on card seats @0, @2, its seat @2 (used
/// by shape 1 alone) keyed by its Pubkeys TLV.
fn two_shape_card() -> Card {
    let key = c6::keyed(J1).tlv.pubkeys.expect("keyed")[0].1;
    let d0 = shape_d(J1, &[0, 1], &[]);
    let d1 = shape_d(WAIT, &[0, 2], &[(1, key)]);
    let h = Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: units(&d0),
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: vec![shape_h(&d1, &[0, 2])],
        room: 0,
        link: None,
        shape0_mapping: None,
    };
    let strings = chunked::encode_card_shapes(&h, &[d0, d1], T).expect("the card writes");
    chunked::decode_strings(&strings, T).expect("the card decodes")
}

/// Spec §7 `--network` (L26942-26954): a hand-out "that fills a seat from
/// the Pubkeys TLV is refused on a card with the path-convention flag,
/// whatever its keys, when `--network` was not given". Shape 1's seat @2
/// is filled from its TLV entry, so the card must be refused.
#[test]
fn pr35_tlv_handout_later_shape_refused() {
    let card = two_shape_card();
    assert!(card.header.path_convention);
    assert!(
        card.shape(1).unwrap().descriptor().tlv.pubkeys.is_some(),
        "shape 1 keys card seat @2 by its Pubkeys TLV"
    );
    let r = mr_codec::network::check_tlv_handout(&card, false);
    assert!(
        matches!(r, Err(Error::TlvHandoutNetworkNotGiven { ref seats }) if seats == &vec![2]),
        "a TLV-keyed seat of shape 1 must be refused with no --network: got {r:?}"
    );
}
