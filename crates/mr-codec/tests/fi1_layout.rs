//! Fold I, phase FI-1: the card layout and identity (spec §3 *Shapes*,
//! L10021–10158; plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3 FI-1).
//!
//! The header bits are checked against [`Spec`], a writer of the card's
//! grammar written here from the spec text (L10048–10087), never from
//! `header.rs`. Refusal cases are built with it: a header the build would
//! not write, then the shapes' payloads as the build carries them.
//!
//! No key here is anyone's: the payloads are keyless templates with
//! made-up fingerprints, or the synthetic keys of `corpus_m6`.

use md_codec::Descriptor;
use mr_codec::card::{self, BitRun, CardSeats};
use mr_codec::chunked;
use mr_codec::corpus_m6 as c6;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{
    self, CARD_FLAG_COUNT, Header, SHAPE_FLAG_COUNT, SeatMap, ShapeHeader, SlotTable, card_flag,
    shape_flag,
};
use mr_codec::identity;
use mr_codec::layout::PURPOSE_NUMBER;
use mr_codec::rows::{CardRows, Preset};
use mr_codec::{Error, Network};

const T: Network = Network::Testnet;

/// J1's template (owner + heir after a wait), shape 0 of most cards here.
const J1: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// A second shape over the owner's seat and another (local numbering).
const WAIT: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";
/// The owner-heir template with an absolute lock (an epoch axis).
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

// ---- the spec's grammar, written from the spec text ------------------------

/// Bits, most significant first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct W(Vec<bool>);

impl W {
    fn put(&mut self, v: u64, n: usize) {
        for i in (0..n).rev() {
            self.0.push((v >> i) & 1 == 1);
        }
    }

    /// md1's LP4-ext varint (spec §3: "md1 LP4-ext varint, minimal").
    fn varint(&mut self, v: u32) {
        let l = if v == 0 {
            0
        } else {
            32 - v.leading_zeros() as usize
        };
        if l <= 14 {
            self.put(l as u64, 4);
            self.put(u64::from(v), l);
        } else {
            self.put(15, 4);
            self.put((l - 14) as u64, 4);
            self.put(u64::from(v) & 0x3fff, 14);
            self.put(u64::from(v) >> 14, l - 14);
        }
    }

    fn extend(&mut self, b: &[bool]) {
        self.0.extend_from_slice(b);
    }

    fn pad_to(&mut self, unit: usize) {
        while self.0.len() % unit != 0 {
            self.0.push(false);
        }
    }

    fn text(&self) -> String {
        self.0.iter().map(|&b| if b { '1' } else { '0' }).collect()
    }
}

/// A shape block (spec §3 *Shapes*, fields a … l).
#[derive(Debug, Clone)]
struct Block {
    delta_blocks: Option<u32>,
    delta_seconds: Option<u32>,
    anchor_height: Option<u32>,
    anchor_time: Option<u32>,
    /// The preset id; `None` writes `rows` (S − 1 rows' bits).
    preset: Option<u8>,
    rows: Vec<bool>,
    /// The own-wallet field's bits.
    own: Option<Vec<bool>>,
    units: u8,
    slots: u8,
    /// (j), (k): written when `Some` (k ≥ 1).
    seats: Option<Vec<u8>>,
    /// (j) written as this n in place of the mapping's length.
    n_over: Option<u8>,
    /// (l): written when `Some`.
    total_bits: Option<u32>,
    /// (l) written as these bits in place of the minimal varint.
    total_raw: Option<Vec<bool>>,
}

impl Block {
    /// A lockless block: preset `none`, S = 1.
    fn plain(units: u8) -> Block {
        Block {
            delta_blocks: None,
            delta_seconds: None,
            anchor_height: None,
            anchor_time: None,
            preset: Some(Preset::None.id()),
            rows: Vec::new(),
            own: None,
            units,
            slots: 1,
            seats: None,
            n_over: None,
            total_bits: None,
            total_raw: None,
        }
    }

    fn write(&self, w: &mut W) {
        // (a) the 6 shape flags.
        for b in [
            self.delta_blocks.is_some(),
            self.delta_seconds.is_some(),
            self.anchor_height.is_some(),
            self.anchor_time.is_some(),
            self.preset.is_some(),
            self.own.is_some(),
        ] {
            w.put(u64::from(b), 1);
        }
        // (b) … (e).
        if let Some(d) = self.delta_blocks {
            w.varint(d);
        }
        if let Some(d) = self.delta_seconds {
            w.put(u64::from(d), 32);
        }
        if let Some(a) = self.anchor_height {
            w.varint(a);
        }
        if let Some(a) = self.anchor_time {
            w.put(u64::from(a), 32);
        }
        // (f) U as its value, (g) S_k − 1.
        w.put(u64::from(self.units), 5);
        w.put(u64::from(self.slots - 1), 5);
        // (h) the preset id (2 bits) or the rows.
        match self.preset {
            Some(id) => w.put(u64::from(id), 2),
            None => w.extend(&self.rows),
        }
        // (i).
        if let Some(o) = &self.own {
            w.extend(o);
        }
        // (j), (k).
        if let Some(seats) = &self.seats {
            let n = self.n_over.unwrap_or(seats.len() as u8);
            w.put(u64::from(n - 1), 5);
            for &s in seats {
                w.put(u64::from(s), 5);
            }
        }
        // (l).
        if let Some(raw) = &self.total_raw {
            w.extend(raw);
        } else if let Some(t) = self.total_bits {
            w.varint(t);
        }
    }
}

/// A card header in the spec's grammar (L10048–10057).
#[derive(Debug, Clone)]
struct Spec {
    version: u8,
    horizon: Option<u8>,
    floor: bool,
    successor: bool,
    addendum: bool,
    /// (K, S_total) when the shape-table flag is set.
    shape_table: Option<(u8, u16)>,
    blocks: Vec<Block>,
    /// The written seat map; `None` sets seat = letter.
    seat_map: Option<Vec<u8>>,
    /// The bundle list's bits (count included).
    bundle: Option<Vec<bool>>,
    convention: bool,
    rounds: Option<Vec<(u8, u32)>>,
}

impl Spec {
    fn new(blocks: Vec<Block>) -> Spec {
        Spec {
            version: 1,
            horizon: None,
            floor: false,
            successor: false,
            addendum: false,
            shape_table: None,
            blocks,
            seat_map: None,
            bundle: None,
            convention: true,
            rounds: None,
        }
    }

    fn card_flags(&self) -> [bool; 8] {
        [
            self.horizon.is_some(),
            self.successor,
            self.addendum,
            self.shape_table.is_some(),
            self.bundle.is_some(),
            self.convention,
            self.rounds.is_some(),
            self.seat_map.is_none(),
        ]
    }

    fn bits(&self) -> W {
        let mut w = W::default();
        w.put(u64::from(self.version), 5);
        w.put(0, 1);
        for b in self.card_flags() {
            w.put(u64::from(b), 1);
        }
        if let Some(y) = self.horizon {
            w.put(u64::from(y), 5);
            w.put(u64::from(self.floor), 1);
        }
        if let Some((k, total)) = self.shape_table {
            w.put(u64::from(k - 1), 3);
            w.put(u64::from(total - 1), 8);
        }
        for b in &self.blocks {
            b.write(&mut w);
        }
        if let Some(m) = &self.seat_map {
            w.put((m.len() - 1) as u64, 5);
            for &l in m {
                w.put(u64::from(l), 4);
            }
        }
        if let Some(b) = &self.bundle {
            w.extend(b);
        }
        if self.convention {
            w.varint(PURPOSE_NUMBER);
        }
        if let Some(r) = &self.rounds {
            w.put((r.len() - 1) as u64, 5);
            for &(seat, round) in r {
                w.put(u64::from(seat), 5);
                w.varint(round);
            }
        }
        w
    }

    /// The card's strings: `card := header ‖ pad to 5 bits ‖ P_0 ‖ … ‖
    /// P_{K−1} ‖ final pad` (one string when it fits 80 symbols, else the
    /// chunked content: the same, padded to a byte, framed).
    fn strings(&self, ps: &[BitRun]) -> Vec<String> {
        let mut w = self.bits();
        w.pad_to(5);
        for p in ps {
            w.extend(&p.to_bits());
        }
        let mut single = w.clone();
        single.pad_to(5);
        let symbols: Vec<u8> = single
            .0
            .chunks(5)
            .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
            .collect();
        if symbols.len() <= 80 {
            return vec![mr_codec::codex32::wrap(&symbols).expect("wraps")];
        }
        w.pad_to(8);
        let bytes: Vec<u8> =
            w.0.chunks(8)
                .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
                .collect();
        chunked::frame(&bytes, None).expect("frames")
    }
}

// ---- payloads and headers ---------------------------------------------------

/// A made-up master fingerprint for card seat `s`.
fn fp(s: u8) -> [u8; 4] {
    [0x10 + s, 0x20, 0x30, 0x40]
}

/// `local` (typed in the shape's own `@j`) keyless, each local seat j at
/// card seat `seats[j]`'s convention path, with the Fingerprints TLV of
/// [`fp`] by card seat when `fps`.
fn shape_d(local: &str, seats: &[u8], fps: bool) -> Descriptor {
    let mut d = c6::keyless(local);
    if fps {
        d.tlv.fingerprints = Some(
            seats
                .iter()
                .enumerate()
                .map(|(j, &s)| (j as u8, fp(s)))
                .collect(),
        );
    }
    card::with_convention_seat_paths(&d, seats, None, T).expect("seat paths")
}

fn units(d: &Descriptor) -> u8 {
    mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8
}

/// P_k as the card carries it (path-less under the convention).
fn carried(d: &Descriptor) -> BitRun {
    card::carried_bits(d, true).expect("carried")
}

/// Shape k ≥ 1's header: preset `none`, no axis.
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

/// A convention header with shape 0 of payload `d0` (preset `none`, no
/// axis, the seat-letter flag) and `more`.
fn card_h(d0: &Descriptor, more: Vec<ShapeHeader>, room: u16) -> Header {
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: units(d0),
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: more,
        room,
        link: None,
        shape0_mapping: None,
    }
}

/// The two-shape card most rows start from: shape 0 J1 on seats @0, @1;
/// shape 1 [`WAIT`] on card seats @0 and @2.
struct Two {
    d0: Descriptor,
    d1: Descriptor,
    h: Header,
}

fn two() -> Two {
    let d0 = shape_d(J1, &[0, 1], true);
    let d1 = shape_d(WAIT, &[0, 2], true);
    let h = card_h(&d0, vec![shape_h(&d1, &[0, 2])], 0);
    Two { d0, d1, h }
}

impl Two {
    fn ps(&self) -> Vec<BitRun> {
        vec![carried(&self.d0), carried(&self.d1)]
    }

    /// The spec header of this card, as the build should write it.
    fn spec(&self) -> Spec {
        let ps = self.ps();
        let mut b0 = Block::plain(units(&self.d0));
        b0.total_bits = Some(ps[0].bit_len() as u32);
        let mut b1 = Block::plain(units(&self.d1));
        b1.seats = Some(vec![0, 2]);
        let mut s = Spec::new(vec![b0, b1]);
        s.shape_table = Some((2, 2));
        s
    }

    fn decode_spec(&self, s: &Spec) -> Result<card::Card, Error> {
        chunked::decode_strings(&s.strings(&self.ps()), T)
    }
}

fn decode_with(s: &Spec, ps: &[BitRun]) -> Result<card::Card, Error> {
    chunked::decode_strings(&s.strings(ps), T)
}

#[track_caller]
fn refused(r: Result<card::Card, Error>, want: Error) {
    match r {
        Ok(_) => panic!("decoded; want {want:?}"),
        Err(e) => assert_eq!(e, want, "{e}"),
    }
}

// ---- rows -------------------------------------------------------------------

#[test]
fn fi_card_header_eight_card_flags_and_shape_block_fields() {
    // Spec §3 *Shapes* L10044–10055, L10070–10081: version, 8 card flags,
    // horizon + floor, K − 1 and S_total − 1, the shape blocks (a … l), m
    // and the seat map, bundle list, purpose number, rounds.
    assert_eq!(CARD_FLAG_COUNT, 8);
    assert_eq!(SHAPE_FLAG_COUNT, 6);
    assert_eq!(
        [
            card_flag::HORIZON,
            card_flag::SUCCESSOR,
            card_flag::ADDENDUM,
            card_flag::SHAPE_TABLE,
            card_flag::BUNDLE,
            card_flag::PATH_CONVENTION,
            card_flag::ROUNDS,
            card_flag::SEAT_LETTER,
        ],
        [0, 1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(
        [
            shape_flag::DELTA_BLOCKS,
            shape_flag::DELTA_SECONDS,
            shape_flag::ANCHOR_HEIGHT,
            shape_flag::ANCHOR_TIME,
            shape_flag::PRESET,
            shape_flag::OWN_WALLET,
        ],
        [0, 1, 2, 3, 4, 5]
    );

    // Two shapes with every per-shape field kind, a written seat map, a
    // rounds field and room 5: S_total = 1 + 1 + 5.
    let h = Header {
        axis: EpochAxis {
            delta_height: Some(52_560),
            delta_time: None,
            anchor_height: Some(900_000),
            anchor_time: None,
        },
        horizon: Some(20),
        units: 2,
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        seat_map: SeatMap::Written(vec![1, 3, 2]),
        bundle: None,
        path_convention: true,
        rounds: Some(vec![header::SeatRound { seat: 2, round: 1 }]),
        more_shapes: vec![ShapeHeader {
            axis: EpochAxis {
                delta_height: None,
                delta_time: Some(9_830_400),
                anchor_height: None,
                anchor_time: Some(1_900_000_000),
            },
            units: 2,
            slots: 1,
            table: SlotTable::Preset(Preset::None.id()),
            own_wallet: None,
            n: 2,
            mapping: vec![0, 2],
        }],
        room: 5,
        link: None,
        shape0_mapping: None,
    };
    assert_eq!(h.shape_count(), 2);
    assert_eq!(h.s_total(), 7);
    assert_eq!(
        h.card_flags(),
        [true, false, false, true, false, true, true, false]
    );
    assert_eq!(
        h.shape_flags(0),
        Some([true, false, true, false, true, false])
    );
    assert_eq!(
        h.shape_flags(1),
        Some([false, true, false, true, true, false])
    );
    assert_eq!(h.shape_flags(2), None);
    let mut b0 = Block::plain(2);
    b0.delta_blocks = Some(52_560);
    b0.anchor_height = Some(900_000);
    b0.total_bits = Some(123);
    let mut b1 = Block::plain(2);
    b1.delta_seconds = Some(9_830_400);
    b1.anchor_time = Some(1_900_000_000);
    b1.seats = Some(vec![0, 2]);
    let mut s = Spec::new(vec![b0, b1]);
    s.horizon = Some(20);
    s.shape_table = Some((2, 7));
    s.seat_map = Some(vec![1, 3, 2]);
    s.rounds = Some(vec![(2, 1)]);
    let got = h.encode_with_lengths(&CardRows, &[123]).expect("encodes");
    assert_eq!(got.to_bit_string(), s.bits().text());

    // One shape and no room: no shape table, no (j), (k), (l).
    let one = Header {
        more_shapes: Vec::new(),
        room: 0,
        seat_map: SeatMap::Identity,
        rounds: None,
        horizon: None,
        ..h.clone()
    };
    let mut b = Block::plain(2);
    b.delta_blocks = Some(52_560);
    b.anchor_height = Some(900_000);
    let s1 = Spec::new(vec![b]);
    assert_eq!(
        one.encode(&CardRows).expect("encodes").to_bit_string(),
        s1.bits().text()
    );
    assert_eq!(one.s_total(), 1);

    // The two-shape card: written bits equal the spec's, and decode reads
    // them back.
    let t = two();
    let card = t.decode_spec(&t.spec()).expect("decodes");
    assert_eq!(card.header, t.h);
    assert_eq!(
        chunked::encode_card_shapes(&t.h, &[t.d0.clone(), t.d1.clone()], T).expect("writes"),
        t.spec().strings(&t.ps())
    );
}

#[test]
fn fi1_one_shape_no_room_layout() {
    // Spec L10092–10094 (canonical rule 2) and L10035 (`upgrade` 0): a
    // one-shape card without room writes no shape table, its shape block
    // right after the card flags, with no (j), (k) or (l).
    let d = c6::conv(&c6::keyless(OH), None, T);
    let mut h = c6::header(
        &d,
        EpochAxis {
            delta_height: Some(65_536),
            ..EpochAxis::none()
        },
        SlotTable::Preset(Preset::None.id()),
        1,
        true,
    );
    h.seat_map = SeatMap::Identity;
    let s = chunked::encode_card_strings(&h, &d, T).expect("writes");
    let card = chunked::decode_strings(&s, T).expect("decodes");
    assert_eq!(card.header.room, 0);
    assert_eq!(card.header.s_total(), 1);
    let mut b = Block::plain(units(&d));
    b.delta_blocks = Some(65_536);
    let spec = Spec::new(vec![b]);
    assert_eq!(s, spec.strings(&[carried(&d)]));
    assert!(!spec.card_flags()[card_flag::SHAPE_TABLE]);
}

#[test]
fn fi_card_header_shape0_fields_equal_the_shape_view() {
    // Plan D3: `Header`'s own fields are shape 0's; `Card::shape(0)` reads
    // the same, shape k ≥ 1 its own block.
    let t = two();
    let strings = chunked::encode_card_shapes(&t.h, &[t.d0.clone(), t.d1.clone()], T).unwrap();
    let card = chunked::decode_strings(&strings, T).unwrap();
    assert_eq!(card.shape_count(), 2);
    let s0 = card.shape(0).unwrap();
    assert!(std::ptr::eq(s0.evaluator(), card.evaluator()));
    assert_eq!(s0.descriptor(), card.descriptor());
    assert_eq!(s0.table(), &card.header.table);
    assert_eq!(s0.own_wallet(), card.header.own_wallet.as_ref());
    assert_eq!(s0.payload(), &card.payload);
    let s1 = card.shape(1).unwrap();
    assert_eq!(s1.table(), &card.header.more_shapes[0].table);
    assert_eq!(s1.descriptor(), &t.d1);
    assert_eq!(s1.own_wallet(), None);
    assert!(card.shape(2).is_err());
    // A one-shape card has the one shape.
    let one = chunked::decode_strings(
        &chunked::encode_card_strings(&card_h(&t.d0, Vec::new(), 0), &t.d0, T).unwrap(),
        T,
    )
    .unwrap();
    assert_eq!(one.shape_count(), 1);
    assert_eq!(one.shape(0).unwrap().descriptor(), one.descriptor());
}

#[test]
fn fi_card_canon_1_successor_addendum_floor_refused() {
    // Spec §3 *Shapes* canonical rule 1 as fold J, slice J1 writes it, each
    // refused when the later of its two flags is read. Since W-14 stage 1
    // rule 1 refuses only both link flags: the bit after the horizon's 5 low
    // bits, fold I's floor flag, is the horizon's high bit (spec §3
    // *Reserved flags*: "No refusal reads it").
    let t = two();
    let mut s = t.spec();
    s.successor = true;
    s.addendum = true;
    refused(t.decode_spec(&s), Error::SuccessorAndAddendum);
    // This first card has no epoch axis, so its header decodes and the
    // payload's horizon rule refuses it, with the bit set as with it clear.
    let mut s = t.spec();
    s.horizon = Some(20);
    let clear = t.decode_spec(&s).unwrap_err();
    s.floor = true;
    let set = t.decode_spec(&s).unwrap_err();
    assert_eq!(clear, Error::HorizonNoEpochAxis);
    assert_eq!(set, clear);
    let mut s = t.spec();
    s.addendum = true;
    s.shape_table = None;
    refused(t.decode_spec(&s), Error::AddendumWithoutShapeTable);
    let mut s = t.spec();
    s.successor = true;
    s.convention = false;
    refused(t.decode_spec(&s), Error::SuccessorWithoutConvention);
    let mut s = t.spec();
    s.addendum = true;
    s.convention = false;
    refused(t.decode_spec(&s), Error::AddendumWithoutConvention);
    let mut s = t.spec();
    s.addendum = true;
    s.bundle = Some(child_bundle(1, 2));
    refused(t.decode_spec(&s), Error::AddendumWithBundle);
    for (e, text) in [
        (
            Error::SuccessorAndAddendum,
            "malformed: the successor and addendum flags are both set",
        ),
        (
            Error::AddendumWithoutShapeTable,
            "malformed: an addendum card without the shape table",
        ),
        (
            Error::SuccessorWithoutConvention,
            "malformed: a successor card without the path convention",
        ),
        (
            Error::AddendumWithoutConvention,
            "malformed: an addendum card without the path convention",
        ),
        (
            Error::AddendumWithBundle,
            "malformed: an addendum card with a bundle list",
        ),
    ] {
        assert_eq!(e.to_string(), text);
    }
}

#[test]
fn fi_card_canon_2_shape_table_flag_noncanonical_refused() {
    // Spec L10092–10094: rule 2.
    let t = two();
    // The shape-table flag with K = 1 and S_total = S_0.
    let mut b = Block::plain(units(&t.d0));
    b.total_bits = None;
    let mut s = Spec::new(vec![b]);
    s.shape_table = Some((1, 1));
    refused(
        decode_with(&s, &[carried(&t.d0)]),
        Error::ShapeTableNotCanonical,
    );
    // With room it is canonical.
    s.shape_table = Some((1, 17));
    let c = decode_with(&s, &[carried(&t.d0)]).expect("room 16 decodes");
    assert_eq!(c.header.room, 16);
    // S_total < Σ S_k.
    let mut s = t.spec();
    s.shape_table = Some((2, 1));
    refused(
        t.decode_spec(&s),
        Error::SlotTotalBelowShapes { total: 1, sum: 2 },
    );
    // The shape-table flag without the path convention.
    let mut s = t.spec();
    s.convention = false;
    refused(t.decode_spec(&s), Error::ShapeTableWithoutConvention);
}

#[test]
fn fi_card_canon_3_identity_seat_map_written_refused() {
    // Spec L10094: rule 3, under seat = letter clear, an identity seat map.
    let t = two();
    let mut s = t.spec();
    s.seat_map = Some(vec![0, 1, 2]);
    refused(t.decode_spec(&s), Error::WrittenIdentityMap);
    s.seat_map = Some(vec![1, 0, 2]);
    let c = t
        .decode_spec(&s)
        .expect("a written map that is not the identity");
    assert_eq!(c.seat_letters, vec![1, 0, 2]);
}

#[test]
fn fi_card_canon_4_mapping_duplicates_n_and_sortedmulti_order_refused() {
    // Spec L10095–10097: rule 4.
    let t = two();
    // Two equal mapping entries.
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![2, 2]);
    refused(
        t.decode_spec(&s),
        Error::ShapeMappingRepeat { shape: 1, seat: 2 },
    );
    // n_k ≠ P_k's md1 n.
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 2, 1]);
    refused(
        t.decode_spec(&s),
        Error::ShapeSeatCount {
            shape: 1,
            written: 3,
            n: 2,
        },
    );
    // A sortedmulti's card seats not strictly ascending.
    let sorted = "wsh(sortedmulti(1,@0,@1))";
    for (mapping, ok) in [([2u8, 0], false), ([0, 2], true)] {
        let d1 = shape_d(sorted, &mapping, true);
        let ps = vec![carried(&t.d0), carried(&d1)];
        let mut b0 = Block::plain(units(&t.d0));
        b0.total_bits = Some(ps[0].bit_len() as u32);
        let mut b1 = Block::plain(units(&d1));
        b1.seats = Some(mapping.to_vec());
        let mut s = Spec::new(vec![b0, b1]);
        s.shape_table = Some((2, 2));
        let r = decode_with(&s, &ps);
        if ok {
            r.expect("ascending card seats decode");
        } else {
            refused(r, Error::SortedSeatsOrder { shape: 1 });
        }
    }
}

#[test]
fn fi_card_canon_5_unused_or_out_of_range_card_seat_refused() {
    // Spec L10097–10098: rule 5.
    let t = two();
    // Under seat = letter, m = 1 + the highest card seat: seat @2 unused.
    let d1 = shape_d(WAIT, &[0, 3], true);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 3]);
    refused(decode_with(&s, &ps), Error::CardSeatUnused(2));
    // A written map of 4 seats, seat @3 used by no shape.
    let mut s = t.spec();
    s.seat_map = Some(vec![1, 0, 2, 5]);
    refused(t.decode_spec(&s), Error::CardSeatUnused(3));
    // A written map of 3 seats and a shape using seat @3.
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 3]);
    s.seat_map = Some(vec![1, 0, 2]);
    refused(
        decode_with(&s, &ps),
        Error::CardSeatOutOfRange {
            shape: 1,
            seat: 3,
            m: 3,
        },
    );
}

#[test]
fn fi_card_canon_6_total_bits_and_nonminimal_varint_refused() {
    // Spec L10098–10099: rule 6.
    let t = two();
    let ps = t.ps();
    let len = ps[0].bit_len();
    // total_bits_0 one too long: P_0 is followed by a zero bit.
    let mut s = t.spec();
    s.blocks[0].total_bits = Some(len as u32 + 1);
    let p0 = ps[0].with_zeros(1);
    refused(
        decode_with(&s, &[p0, ps[1].clone()]),
        Error::ShapeLength {
            shape: 0,
            written: len + 1,
            canonical: len,
        },
    );
    // total_bits_0 as a non-minimal varint (a length one bit too wide).
    let mut w = W::default();
    let need = 32 - (len as u32).leading_zeros() as usize;
    assert!(need < 14);
    w.put(need as u64 + 1, 4);
    w.put(len as u64, need + 1);
    let mut s = t.spec();
    s.blocks[0].total_raw = Some(w.0);
    refused(t.decode_spec(&s), Error::NonMinimalVarint("total_bits"));
}

/// The bundle list of one child entry: parent `parent`, child 24/0, child
/// letter `child`, BIP 84, account 0 (spec §3 "Bundle list").
fn child_bundle(parent: u8, child: u8) -> Vec<bool> {
    let mut w = W::default();
    w.put(0, 4); // one entry
    w.put(2, 2); // kind 2
    w.put(0, 1); // held = 0
    w.put(u64::from(parent), 4);
    w.put(1, 1); // the child flag
    w.put(1, 1); // 24 words
    w.put(0, 4); // index 0
    w.put(u64::from(child), 4);
    w.put(2, 2); // BIP 84
    w.varint(0);
    w.0
}

#[test]
fn fi_card_canon_8_hot_seat_in_two_shapes_refused() {
    // Spec L10100: rule 8, the hot seat (the seat the child entry's letter
    // names) in more than one shape.
    let t = two();
    // Shape 1's heir branch on card seat @1: the hot seat @1 is in both.
    let d1 = shape_d(WAIT, &[2, 1], true);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![2, 1]);
    s.bundle = Some(child_bundle(5, 1));
    refused(
        decode_with(&s, &ps),
        Error::HotSeatInShapes {
            seat: 1,
            a: 0,
            b: 1,
        },
    );
    // The hot seat in one shape only: shape 1 on @0 and @2.
    let ps = t.ps();
    let mut s = t.spec();
    s.bundle = Some(child_bundle(5, 1));
    let c = decode_with(&s, &ps).expect("a hot seat in one shape decodes");
    assert_eq!(c.shape_count(), 2);
}

#[test]
fn fi_card_canon_9_tap_branch_order_refused() {
    // Spec L10101–10105: rule 9, a tap branch of a shape k ≥ 1 whose first
    // subtree does not hold the lower card seat.
    let t = two();
    let tap = "tr(@0,{pk(@1),pk(@2)})";
    for (mapping, ok) in [([0u8, 3, 2], false), ([0, 2, 3], true)] {
        let d1 = shape_d(tap, &mapping, true);
        let ps = vec![carried(&t.d0), carried(&d1)];
        let mut b0 = Block::plain(units(&t.d0));
        b0.total_bits = Some(ps[0].bit_len() as u32);
        let mut b1 = Block::plain(units(&d1));
        b1.seats = Some(mapping.to_vec());
        let mut s = Spec::new(vec![b0, b1]);
        s.shape_table = Some((2, 2));
        let r = decode_with(&s, &ps);
        if ok {
            r.expect("branches in card-seat order decode");
        } else {
            refused(r, Error::TapBranchOrder { shape: 1 });
        }
    }
}

/// Shape 0's mapping is its seats `0 … n − 1`, n read from the carried md1
/// header (7 bits, then n): two shapes of the same template on seats 0, 1
/// are equal.
#[test]
fn versioning_mr_carried_md1_key_count() {
    let t = two();
    let d1 = shape_d(J1, &[0, 1], true);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 1]);
    refused(decode_with(&s, &ps), Error::EqualShapes { a: 0, b: 1 });
}

#[test]
fn fi_card_canon_10_equal_shape_blocks_refused() {
    // Spec L10105: rule 10, two shapes with equal B_k.
    let t = two();
    let d1 = shape_d(J1, &[0, 1], true);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 1]);
    refused(decode_with(&s, &ps), Error::EqualShapes { a: 0, b: 1 });
    // The same template on other seats is another shape.
    let d1 = shape_d(J1, &[0, 2], true);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let mut s = t.spec();
    s.blocks[1].seats = Some(vec![0, 2]);
    s.blocks[1].units = units(&d1);
    decode_with(&s, &ps).expect("another mapping decodes");
}

#[test]
fn fi_card_canon_11_tlv_entry_text_30() {
    // Spec L10106–10110: rule 11 and text 30.
    let t = two();
    // Shape 1 without its Fingerprints TLV: seat @0's entry is in shape 0
    // only.
    let d1 = shape_d(WAIT, &[0, 2], false);
    let ps = vec![carried(&t.d0), carried(&d1)];
    let e = decode_with(&t.spec(), &ps).unwrap_err();
    assert_eq!(
        e,
        Error::TlvEntryShapes {
            seat: 0,
            kind: "Fingerprints",
            j: 0,
            k: 1
        }
    );
    assert_eq!(
        e.to_string(),
        "malformed: seat @0's Fingerprints entry is in shape 0 but not in shape 1"
    );
    // Shape 1 declaring another fingerprint for card seat @0.
    let mut d1 = shape_d(WAIT, &[0, 2], true);
    d1.tlv.fingerprints.as_mut().unwrap()[0].1 = [9, 9, 9, 9];
    let ps = vec![carried(&t.d0), carried(&d1)];
    let e = decode_with(&t.spec(), &ps).unwrap_err();
    assert_eq!(
        e.to_string(),
        "malformed: seat @0's Fingerprints entry differs between shapes 0 and 1"
    );
    // The Pubkeys TLV: seat @0 keyed in shape 0 only.
    let key = c6::keyed(J1).tlv.pubkeys.unwrap()[0].1;
    let mut d0 = t.d0.clone();
    d0.tlv.pubkeys = Some(vec![(0, key)]);
    let ps = vec![carried(&d0), carried(&t.d1)];
    let mut s = t.spec();
    s.blocks[0].total_bits = Some(ps[0].bit_len() as u32);
    let e = decode_with(&s, &ps).unwrap_err();
    assert_eq!(
        e.to_string(),
        "malformed: seat @0's Pubkeys entry is in shape 0 but not in shape 1"
    );
    // Keyed alike in both: decodes.
    let mut d1 = t.d1.clone();
    d1.tlv.pubkeys = Some(vec![(0, key)]);
    let ps = vec![carried(&d0), carried(&d1)];
    decode_with(&s, &ps).expect("equal entries decode");
    // The same key with another parent fingerprint: the two shapes of one
    // card come from one input, so the whole entry is compared.
    let mut other = key;
    other.parent_fingerprint[0] ^= 1;
    d1.tlv.pubkeys = Some(vec![(0, other)]);
    let ps = vec![carried(&d0), carried(&d1)];
    assert_eq!(
        decode_with(&s, &ps).unwrap_err().to_string(),
        "malformed: seat @0's Pubkeys entry differs between shapes 0 and 1"
    );
}

#[test]
fn fi_card_m_from_all_shapes_over_16_refused() {
    // Spec L10085: under seat = letter and K ≥ 2, m is 1 + the highest card
    // seat any shape maps; m > 16 refused.
    let keys: Vec<String> = (0..16).map(|i| format!("@{i}")).collect();
    let wide = format!("wsh(multi(1,{}))", keys.join(","));
    let seats: Vec<u8> = (0..16).collect();
    let d0 = shape_d(&wide, &seats, true);
    let d1 = shape_d("wsh(pk(@0))", &[16], true);
    let ps = vec![carried(&d0), carried(&d1)];
    let mut b0 = Block::plain(units(&d0));
    b0.total_bits = Some(ps[0].bit_len() as u32);
    let mut b1 = Block::plain(units(&d1));
    b1.seats = Some(vec![16]);
    let mut s = Spec::new(vec![b0, b1]);
    s.shape_table = Some((2, 2));
    refused(
        decode_with(&s, &ps),
        Error::SeatLetterFlagTooManyCardSeats(17),
    );
    // Written out, 17 seats are a card's.
    s.seat_map = Some((0..17u8).map(|i| i % 16).collect());
    let c = decode_with(&s, &ps).expect("a written map of 17 seats");
    assert_eq!(c.seat_letters.len(), 17);
    assert_eq!(c.card_seats().paths.len(), 17);
}

#[test]
fn fi_card_per_shape_p_cap_20480() {
    // Spec L10087: each P_k keeps the 20,480-bit cap (`identity.rs`
    // `check_p`).
    let t = two();
    let over = BitRun::new(&vec![0u8; 2561], 20_481).unwrap();
    let cap = Error::TotalBitsCap {
        which: "P",
        bits: 20_481,
    };
    assert_eq!(
        identity::set_id_shapes(&t.h, &CardRows, &[carried(&t.d0), over.clone()]).unwrap_err(),
        cap
    );
    assert_eq!(identity::shape_display_id(&t.h, 1, &over).unwrap_err(), cap);
    let hb =
        t.h.encode_with_lengths(&CardRows, &[carried(&t.d0).bit_len()])
            .unwrap();
    assert_eq!(
        identity::card_digest_shapes(&hb, &[carried(&t.d0), over]).unwrap_err(),
        cap
    );
    // At the cap, each shape's payload is accepted.
    let at = BitRun::new(&vec![0u8; 2560], 20_480).unwrap();
    identity::set_id_shapes(&t.h, &CardRows, &[carried(&t.d0), at]).expect("at the cap");
}

// ---- the independent identity vectors (plan D4) ----------------------------

fn hex_bytes(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

fn hex4(b: [u8; 4]) -> String {
    format!("{:08x}", u32::from_be_bytes(b))
}

fn opt_u32(v: &serde_json::Value) -> Option<u32> {
    v.as_u64().map(|x| x as u32)
}

/// Rows 1 … S − 1 read from their bits with the card's row codec.
fn rows_of(bits: &str, units: u8, slots: u8) -> SlotTable {
    let b: Vec<bool> = bits.chars().map(|c| c == '1').collect();
    let run = BitRun::from_bits(&b);
    let mut r = md_codec::bitstream::BitReader::with_bit_limit(run.bytes(), run.bit_len());
    let rows = (1..slots)
        .map(|_| header::RowCodec::read_row(&CardRows, &mut r, units).expect("row"))
        .collect();
    SlotTable::Rows(rows)
}

fn own_of(v: &serde_json::Value) -> Option<Vec<header::OwnMark>> {
    v.as_array().map(|a| {
        a.iter()
            .map(|m| match m.as_bool() {
                Some(c) => header::OwnMark::Marked { open_consent: c },
                None => header::OwnMark::Unmarked,
            })
            .collect()
    })
}

struct Fields {
    axis: EpochAxis,
    units: u8,
    slots: u8,
    table: SlotTable,
    own: Option<Vec<header::OwnMark>>,
}

fn fields(s: &serde_json::Value) -> Fields {
    let units = s["units"].as_u64().unwrap() as u8;
    let slots = s["slots"].as_u64().unwrap() as u8;
    Fields {
        axis: EpochAxis {
            delta_height: opt_u32(&s["delta_blocks"]),
            delta_time: opt_u32(&s["delta_seconds"]),
            anchor_height: opt_u32(&s["anchor_height"]),
            anchor_time: opt_u32(&s["anchor_time"]),
        },
        units,
        slots,
        table: match s["preset"].as_u64() {
            Some(id) => SlotTable::Preset(id as u8),
            None => rows_of(s["rows_bits"].as_str().unwrap(), units, slots),
        },
        own: own_of(&s["own_wallet"]),
    }
}

#[test]
fn fi_card_identity_matches_independent_script() {
    // Spec L10115, L10120, L10121 (plan D4): the set id, digest, display
    // ids and chain indexes of the seven cards, against
    // `scripts/fold-i-identity.py`'s JSON. Each card is rebuilt here from
    // the script's inputs (header fields, each P_k), written by the build,
    // decoded, and every output compared.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/vectors/fold_i_identity.json"
    );
    let text = std::fs::read_to_string(path).expect("fold_i_identity.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let cards = v["cards"].as_array().expect("cards");
    assert_eq!(cards.len(), 7, "the seven cards of plan D4");
    for c in cards {
        let name = c["name"].as_str().unwrap();
        let network: Network = c["network"].as_str().unwrap().parse().expect("network");
        let hj = &c["header"];
        let convention = hj["convention"].as_bool().unwrap();
        let rounds: Option<Vec<header::SeatRound>> = hj["rounds"].as_array().map(|a| {
            a.iter()
                .map(|r| header::SeatRound {
                    seat: r[0].as_u64().unwrap() as u8,
                    round: r[1].as_u64().unwrap() as u32,
                })
                .collect()
        });
        let shapes = hj["shapes"].as_array().unwrap();
        let pj = c["shapes"].as_array().unwrap();
        let ps: Vec<BitRun> = pj
            .iter()
            .map(|p| {
                BitRun::new(
                    &hex_bytes(p["p_hex"].as_str().unwrap()),
                    p["p_bits"].as_u64().unwrap() as usize,
                )
                .unwrap()
            })
            .collect();
        let mut ds = Vec::new();
        for (k, p) in ps.iter().enumerate() {
            let d = if convention {
                let seats: Vec<u8> = if k == 0 {
                    // P's md1 n: bits 5 … 9 (n − 1).
                    let n =
                        (7..12).fold(0u8, |a, i| (a << 1) | u8::from(p.bit(i) == Some(true))) + 1;
                    (0..n).collect()
                } else {
                    shapes[k]["mapping"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_u64().unwrap() as u8)
                        .collect()
                };
                let pp = card::rebuild_pplus_seats(
                    p,
                    PURPOSE_NUMBER,
                    &seats,
                    rounds.as_deref(),
                    network,
                )
                .expect("P+");
                md_codec::decode_payload(pp.bytes(), pp.bit_len()).expect("decodes")
            } else {
                md_codec::decode_payload(p.bytes(), p.bit_len()).expect("decodes")
            };
            ds.push(d);
        }
        let f0 = fields(&shapes[0]);
        let more = shapes[1..]
            .iter()
            .map(|s| {
                let f = fields(s);
                ShapeHeader {
                    axis: f.axis,
                    units: f.units,
                    slots: f.slots,
                    table: f.table,
                    own_wallet: f.own,
                    n: s["n"].as_u64().unwrap() as u8,
                    mapping: s["mapping"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_u64().unwrap() as u8)
                        .collect(),
                }
            })
            .collect();
        let h = Header {
            axis: f0.axis,
            horizon: hj["horizon"].as_u64().map(|y| y as u8),
            units: f0.units,
            slots: f0.slots,
            table: f0.table,
            own_wallet: f0.own,
            seat_map: match hj["seat_map"].as_array() {
                Some(l) => SeatMap::Written(l.iter().map(|x| x.as_u64().unwrap() as u8).collect()),
                None => SeatMap::Identity,
            },
            bundle: None,
            path_convention: convention,
            rounds,
            more_shapes: more,
            room: hj["room"].as_u64().unwrap() as u16,
            link: None,
            shape0_mapping: None,
        };
        assert!(hj["bundle"].is_null(), "{name}: no bundle list");
        let strings =
            chunked::encode_card_shapes(&h, &ds, network).unwrap_or_else(|e| panic!("{name}: {e}"));
        let card = chunked::decode_strings(&strings, network).expect("decodes");
        let out = &c["out"];
        let lengths: Vec<usize> = ps[..ps.len() - 1].iter().map(BitRun::bit_len).collect();
        assert_eq!(
            card.header
                .encode_with_lengths(&CardRows, &lengths)
                .unwrap()
                .to_bit_string(),
            out["header_bits"].as_str().unwrap(),
            "{name}: header bits"
        );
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
                hex4(shape.display_id()),
                id.as_str().unwrap(),
                "{name}: shape {k}"
            );
            assert_eq!(shape.payload().p, ps[k], "{name}: P_{k}");
        }
        for ch in out["chains"].as_array().unwrap() {
            let [k, e, s, want] = [0, 1, 2, 3].map(|i| ch[i].as_u64().unwrap());
            let m = card
                .shape(k as usize)
                .unwrap()
                .evaluator()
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

#[test]
fn fi_card_version_stays_0_other_values_refused() {
    // Spec L10060–10070 (guard), under the version rule: the 5-bit version is
    // written 1 and every other value is refused as unread.
    let d = c6::conv(&c6::keyless(J1), None, T);
    let h = c6::header(
        &d,
        EpochAxis::none(),
        SlotTable::Preset(Preset::None.id()),
        1,
        true,
    );
    let s = chunked::encode_card_strings(&h, &d, T).unwrap();
    assert_eq!(s.len(), 1);
    let symbols = mr_codec::codex32::unwrap(&s[0]).unwrap();
    assert_eq!(symbols[0], 1, "version 1");
    for v in (0u8..32).filter(|&v| v != 1) {
        let mut x = symbols.clone();
        x[0] = v;
        let e = chunked::decode_strings(&[mr_codec::codex32::wrap(&x).unwrap()], T).unwrap_err();
        assert_eq!(e, Error::UnknownVersion(u64::from(v)));
    }
}

#[test]
fn fi_card_chain_formula_s_total() {
    // Spec §3 L10031 and §5 L12251: member (e, s) of shape k at
    // c = 2·(S_total·e + base_k + s).
    let d0 = shape_d(OH, &[0, 1], true);
    let d1 = shape_d(OH, &[2, 1], true);
    let axis = EpochAxis {
        delta_height: Some(52_560),
        ..EpochAxis::none()
    };
    let mut s1 = shape_h(&d1, &[2, 1]);
    s1.axis = axis;
    let mut h = card_h(&d0, vec![s1], 3);
    h.axis = axis;
    assert_eq!(h.s_total(), 5);
    let card = chunked::decode_strings(
        &chunked::encode_card_shapes(&h, &[d0, d1], T).expect("writes"),
        T,
    )
    .expect("decodes");
    let chain = |k: usize, e: u64, s: usize| {
        card.shape(k)
            .unwrap()
            .evaluator()
            .member(e, s)
            .unwrap()
            .chain
    };
    assert_eq!(chain(0, 0, 0), 0);
    assert_eq!(chain(1, 0, 0), 2);
    assert_eq!(chain(0, 1, 0), 10);
    assert_eq!(chain(1, 1, 0), 12);
    assert_eq!(chain(1, 2, 0), 22);
}

#[test]
fn fi_card_room_slots_and_last_epoch() {
    // Spec L10033: S_k ≤ 32, S_total ≤ 256, the last epoch ⌊2²⁸/S_total⌋ − 1.
    let d = shape_d(OH, &[0, 1], true);
    let axis = EpochAxis {
        delta_height: Some(52_560),
        ..EpochAxis::none()
    };
    let mut h = card_h(&d, Vec::new(), 16);
    h.axis = axis;
    let card = chunked::decode_strings(&chunked::encode_card_strings(&h, &d, T).unwrap(), T)
        .expect("room 16");
    assert_eq!(card.header.s_total(), 17);
    assert_eq!(card.evaluator().index_limit_epoch(), (1 << 28) / 17 - 1);
    assert_eq!(card.evaluator().member(1, 0).unwrap().chain, 34);
    // S_total = 256: the last epoch the index allows is 1,048,575.
    h.room = 255;
    let card = chunked::decode_strings(&chunked::encode_card_strings(&h, &d, T).unwrap(), T)
        .expect("S_total 256");
    assert_eq!(card.evaluator().index_limit_epoch(), 1_048_575);
    // S_total = 257 refused.
    h.room = 256;
    assert_eq!(
        chunked::encode_card_strings(&h, &d, T).unwrap_err(),
        Error::ShapeCapacity {
            shapes: 1,
            slots: 257
        }
    );
    // A shape of 33 slots refused.
    let (rows, _) = c6::rows(&vec!["keep keep"; 32]);
    let mut h = card_h(&d, Vec::new(), 0);
    h.axis = axis;
    h.table = rows;
    h.slots = 33;
    assert_eq!(
        chunked::encode_card_strings(&h, &d, T).unwrap_err(),
        Error::SlotCount(33)
    );
}

#[test]
fn fi_card_card_seats_equal_shape_0_on_one_shape_cards() {
    // Plan D3 (guard): on a one-shape card `card_seats()` is
    // `CardSeats::of_descriptor` of shape 0: a convention card, and the
    // BIP 48 card `upgrade` writes (flag clear, explicit paths).
    let conv = c6::conv(&c6::keyed(J1), None, T);
    let h = c6::header(
        &conv,
        EpochAxis::none(),
        SlotTable::Preset(Preset::None.id()),
        1,
        true,
    );
    let bip48 = c6::with_decl(&c6::keyed(OH), c6::bip48_paths(2));
    let h48 = c6::header(
        &bip48,
        EpochAxis {
            delta_height: Some(65_536),
            ..EpochAxis::none()
        },
        SlotTable::Preset(Preset::None.id()),
        1,
        false,
    );
    for (h, d) in [(h, conv), (h48, bip48)] {
        let card =
            chunked::decode_strings(&chunked::encode_card_strings(&h, &d, T).unwrap(), T).unwrap();
        assert_eq!(
            card.card_seats(),
            &CardSeats::of_descriptor(card.descriptor()).unwrap()
        );
        assert_eq!(card.card_seats().paths.len(), usize::from(d.n));
    }
}

#[test]
fn fi_card_shape_k_payload_bits_handed_to_md_codec() {
    // Spec L10082: the payloads follow each other with no padding, and `mr`
    // hands md-codec exactly P_k's bits.
    let t = two();
    let strings = chunked::encode_card_shapes(&t.h, &[t.d0.clone(), t.d1.clone()], T).unwrap();
    let card = chunked::decode_strings(&strings, T).unwrap();
    let ps = t.ps();
    assert_eq!(card.shape(0).unwrap().payload().p, ps[0]);
    assert_eq!(card.shape(1).unwrap().payload().p, ps[1]);
    assert_eq!(card.shape(1).unwrap().descriptor(), &t.d1);
    // In the card's bits P_1 starts right where P_0 ends.
    let w = t.spec().bits();
    let start = w.0.len().div_ceil(5) * 5;
    let all: Vec<bool> = if strings.len() == 1 {
        BitRun::from_symbols(&mr_codec::codex32::unwrap(&strings[0]).unwrap())
            .unwrap()
            .to_bits()
    } else {
        chunked::check_set(&strings)
            .unwrap()
            .content_run()
            .unwrap()
            .to_bits()
    };
    let p0 = ps[0].to_bits();
    let p1 = ps[1].to_bits();
    assert_eq!(&all[start..start + p0.len()], &p0[..]);
    assert_eq!(&all[start + p0.len()..start + p0.len() + p1.len()], &p1[..]);
    // The P⁺_1 md-codec decodes is shape 1's own payload at its card seats'
    // paths.
    let pp = card::rebuild_pplus_seats(&ps[1], PURPOSE_NUMBER, &[0, 2], None, T).unwrap();
    assert_eq!(
        md_codec::decode_payload(pp.bytes(), pp.bit_len()).unwrap(),
        t.d1
    );
}
