//! M4's vector family (plan §4): epoch headers (spec §3 "The card").
//!
//! A header is not a card (the md1 payload and the checksum are M6's), so
//! each vector is `<name>.json` alone (*default*, as M3's). It records the
//! header's field bits H as a `0`/`1` string, Lh, its symbols after the pad
//! (in the codex32 alphabet, without `mr1` or checksum), the decoded fields
//! and, for a negative vector, the refusal. Every header starts with the
//! version field, normative since the owner closed §9 Q1 (2026-10-04), so
//! no vector carries a tag (the preset ids are ruled too, Q11 closed).

use serde_json::{Value, json};

use crate::Error;
use crate::eval::EpochAxis;
use crate::header::{
    self, AccountSeed, BundleEntry, Child, ChildLength, Header, OwnMark, PresetOnly, Purpose,
    SeatMap, SeatRound, SlotTable,
};
use crate::layout::{Question, VERSION, VERSION_BITS};

/// One M4 vector.
#[derive(Debug, Clone)]
pub struct HeaderVector {
    /// Name (file family).
    pub name: &'static str,
    /// TRACE rows it pins.
    pub trace_rows: &'static [&'static str],
    /// What the vector shows.
    pub note: &'static str,
    /// The input bits.
    pub input: Input,
}

/// A vector's input.
#[derive(Debug, Clone)]
pub enum Input {
    /// A header the writer encodes.
    Header(Box<Header>),
    /// Raw bits (a refused encoding the writer cannot produce), padded with
    /// zeros to a symbol boundary.
    Bits(Vec<bool>),
    /// A whole single-string card (an `mr1` string): for a refusal that
    /// depends on the form the string is read in (card version 7, spec §3
    /// *Chunked form*, RB).
    Card(String),
}

/// A raw bit builder for the refused encodings (M5's family uses it too).
#[derive(Default)]
pub(crate) struct B(pub(crate) Vec<bool>);

impl B {
    pub(crate) fn push(&mut self, v: u64, n: usize) -> &mut B {
        for k in (0..n).rev() {
            self.0.push((v >> k) & 1 == 1);
        }
        self
    }
    pub(crate) fn varint(&mut self, v: u32) -> &mut B {
        let mut w = md_codec::bitstream::BitWriter::new();
        md_codec::varint::write_varint(&mut w, v).expect("vector varint fits");
        let n = w.bit_len();
        let bytes = w.into_bytes();
        for i in 0..n {
            self.0.push((bytes[i / 8] >> (7 - i % 8)) & 1 == 1);
        }
        self
    }
    /// The version, the chunk flag (0), and the 8 card flags (spec §3 *Shapes*: "card flags 8
    /// bits: horizon, successor(0), addendum(0), shape-table, bundle,
    /// path-convention, rounds, seat=letter"), `card` naming the card flag
    /// bits that are 1 ([`card_bit`]'s positions, written here from the spec
    /// text, not read from the header codec under test).
    pub(crate) fn start(version: u64, card: &[usize]) -> B {
        let mut b = B::default();
        b.push(version, VERSION_BITS as usize);
        b.0.push(false);
        for i in 0..8 {
            b.0.push(card.contains(&i));
        }
        b
    }
    /// A shape block's 6 shape flags (spec §3 *Shapes*, field (a):
    /// "delta_blocks, delta_seconds, anchor_height, anchor_time, preset,
    /// own-wallet"), `set` naming the bits that are 1 ([`shape_bit`]).
    pub(crate) fn shape(&mut self, set: &[usize]) -> &mut B {
        for i in 0..6 {
            self.0.push(set.contains(&i));
        }
        self
    }
    /// U = 1 (the U field as `U_ENCODING` writes it), S = 1, preset 0.
    fn u1_s1_preset0(&mut self) -> &mut B {
        self.u_s_preset(1, 1, 0)
    }
    /// The U field for `u` units (`u` may be out of range), the S
    /// field for `s` slots, and preset id `preset`.
    fn u_s_preset(&mut self, u: u64, s: u64, preset: u64) -> &mut B {
        let u = match crate::layout::U_ENCODING {
            crate::layout::UnitCountEncoding::Count => u,
            crate::layout::UnitCountEncoding::CountMinusOne => u - 1,
        };
        self.push(u, header::UNITS_BITS)
            .push(s - 1, header::SLOTS_BITS)
            .push(preset, crate::layout::PRESET_ID_BITS as usize)
    }
    /// A kind-2 child entry, account 0.
    fn child(&mut self, parent: u64, len24: u64, index: u64, child: u64, purpose: u64) -> &mut B {
        self.push(2, 2)
            .push(0, 1)
            .push(parent, header::LETTER_BITS)
            .push(1, 1)
            .push(len24, 1)
            .push(index, header::CHILD_INDEX_BITS)
            .push(child, header::LETTER_BITS)
            .push(purpose, header::PURPOSE_BITS)
            .varint(0)
    }
}

const V: u64 = VERSION as u64;

/// The card flags' positions (spec §3 *Shapes*, "card flags 8 bits").
pub(crate) mod card_bit {
    pub(crate) const HORIZON: usize = 0;
    pub(crate) const SUCCESSOR: usize = 1;
    pub(crate) const BUNDLE: usize = 4;
    pub(crate) const PATH_CONVENTION: usize = 5;
    pub(crate) const ROUNDS: usize = 6;
    pub(crate) const SEAT_LETTER: usize = 7;
}

/// A shape block's flag positions (spec §3 *Shapes*, field (a)).
pub(crate) mod shape_bit {
    pub(crate) const DELTA_BLOCKS: usize = 0;
    pub(crate) const DELTA_SECONDS: usize = 1;
    pub(crate) const ANCHOR_HEIGHT: usize = 2;
    pub(crate) const ANCHOR_TIME: usize = 3;
    pub(crate) const PRESET: usize = 4;
    pub(crate) const OWN_WALLET: usize = 5;
}

fn base() -> Header {
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: 1,
        slots: 1,
        table: SlotTable::Preset(0),
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: false,
        rounds: None,
        more_shapes: Vec::new(),
        room: 0,
        link: None,
        shape0_mapping: None,
    }
}

fn hot() -> BundleEntry {
    // `A/24/0:86:0`, child letter K.
    BundleEntry::Account {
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
    }
}

fn lettered() -> BundleEntry {
    // `L:84:0`, a Lightning seed that fills no seat.
    BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 11,
            child: None,
        },
        purpose: Purpose::Bip84,
        account: 0,
    }
}

fn card(p: u32) -> BundleEntry {
    BundleEntry::Card { set_id_prefix: p }
}

fn h(
    name: &'static str,
    rows: &'static [&'static str],
    note: &'static str,
    hd: Header,
) -> HeaderVector {
    HeaderVector {
        name,
        trace_rows: rows,
        note,
        input: Input::Header(Box::new(hd)),
    }
}

fn raw(
    name: &'static str,
    rows: &'static [&'static str],
    note: &'static str,
    b: B,
) -> HeaderVector {
    HeaderVector {
        name,
        trace_rows: rows,
        note,
        input: Input::Bits(b.0),
    }
}

/// Every M4 vector, in generation order.
pub fn vectors() -> Vec<HeaderVector> {
    use card_bit::{BUNDLE, HORIZON, PATH_CONVENTION, ROUNDS, SEAT_LETTER, SUCCESSOR};
    use shape_bit::{ANCHOR_HEIGHT, ANCHOR_TIME, DELTA_BLOCKS, DELTA_SECONDS, OWN_WALLET, PRESET};
    let two_of_three = Header {
        axis: EpochAxis {
            delta_height: Some(52_560),
            ..EpochAxis::none()
        },
        units: 4,
        ..base()
    };
    let bundle = |entries: Vec<BundleEntry>| Header {
        bundle: Some(entries),
        ..base()
    };
    let rounds = |r: &[(u8, u32)]| Header {
        path_convention: true,
        rounds: Some(
            r.iter()
                .map(|&(seat, round)| SeatRound { seat, round })
                .collect(),
        ),
        ..base()
    };
    // Every raw header below is laid out in the spec's field order (§3
    // *Shapes*): version, the 8 card flags, the horizon (5 low bits, then
    // its high bit),
    // shape block 0 (its 6 shape flags, deltas, anchors, U, S − 1, the
    // preset id or rows, the own-wallet field), m and the seat map, the
    // bundle list, the purpose number, the rounds.
    // The written identity map A, B, C, D (seat = letter clear).
    let mut written_identity = B::start(V, &[]);
    written_identity
        .shape(&[DELTA_BLOCKS, PRESET])
        .varint(52_560);
    match crate::layout::U_ENCODING {
        crate::layout::UnitCountEncoding::Count => written_identity.push(4, header::UNITS_BITS),
        crate::layout::UnitCountEncoding::CountMinusOne => {
            written_identity.push(3, header::UNITS_BITS)
        }
    };
    written_identity
        .push(0, header::SLOTS_BITS)
        .push(0, crate::layout::PRESET_ID_BITS as usize)
        .push(3, header::SEAT_COUNT_BITS);
    for l in 0..4 {
        written_identity.push(l, header::LETTER_BITS);
    }
    let mut successor = B::start(V, &[SUCCESSOR, SEAT_LETTER]);
    successor.shape(&[PRESET]).u1_s1_preset0();
    // W-14 stage 1 (spec §3 *Horizon*): the bit after the 5 low bits is the
    // horizon's high bit, so 20 then 1 is a valid horizon of 52 (before it,
    // fold I's floor-flag vector).
    let mut horizon52 = B::start(V, &[HORIZON, SEAT_LETTER]);
    horizon52
        .push(20, header::HORIZON_BITS)
        .push(1, 1)
        .shape(&[PRESET])
        .u1_s1_preset0();
    let mut horizon42 = B::start(V, &[HORIZON, SEAT_LETTER]);
    horizon42
        .push(10, header::HORIZON_BITS)
        .push(1, 1)
        .shape(&[PRESET])
        .u1_s1_preset0();
    let mut horizon63 = B::start(V, &[HORIZON, SEAT_LETTER]);
    horizon63
        .push(31, header::HORIZON_BITS)
        .push(1, 1)
        .shape(&[PRESET])
        .u1_s1_preset0();
    let mut horizon10 = B::start(V, &[HORIZON, SEAT_LETTER]);
    horizon10
        .push(10, header::HORIZON_BITS)
        .push(0, 1)
        .shape(&[PRESET])
        .u1_s1_preset0();
    let mut version = B::start(V ^ 1, &[SEAT_LETTER]);
    version.shape(&[PRESET]).u1_s1_preset0();
    let mut delta0 = B::start(V, &[SEAT_LETTER]);
    delta0
        .shape(&[DELTA_BLOCKS, PRESET])
        .varint(0)
        .u1_s1_preset0();
    let mut time100 = B::start(V, &[SEAT_LETTER]);
    time100
        .shape(&[DELTA_SECONDS, ANCHOR_TIME, PRESET])
        .push(31_536_000, header::TIME_BITS)
        .push(100, header::TIME_BITS)
        .u1_s1_preset0();
    let mut overflow = B::start(V, &[PATH_CONVENTION, ROUNDS, SEAT_LETTER]);
    overflow
        .shape(&[PRESET])
        .u1_s1_preset0()
        .varint(crate::layout::PURPOSE_NUMBER)
        .push(0, header::ROUND_COUNT_BITS)
        .push(0, header::ROUND_SEAT_BITS)
        .varint(16_777_216);
    // `A/24/1:86:0` (child letter K) and `A/12/0:84:0` (child letter M).
    let mut two_children = B::start(V, &[BUNDLE, SEAT_LETTER]);
    two_children
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(1, header::BUNDLE_COUNT_BITS)
        .child(0, 1, 1, 10, 3)
        .child(0, 0, 0, 12, 2);
    // `A/24/1:86:0` whose child letter is A, its parent's.
    let mut child_is_parent = B::start(V, &[BUNDLE, SEAT_LETTER]);
    child_is_parent
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(0, header::BUNDLE_COUNT_BITS)
        .child(0, 1, 1, 0, 3);
    let mut repeat = B::start(V, &[BUNDLE, SEAT_LETTER]);
    repeat
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(1, header::BUNDLE_COUNT_BITS)
        .push(0, header::BUNDLE_KIND_BITS)
        .push(0x3f2a_9c41, header::ID_PREFIX_BITS)
        .push(0, header::BUNDLE_KIND_BITS)
        .push(0x3f2a_9c41, header::ID_PREFIX_BITS);
    let mut kind3 = B::start(V, &[BUNDLE, SEAT_LETTER]);
    kind3
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(0, header::BUNDLE_COUNT_BITS)
        .push(3, header::BUNDLE_KIND_BITS)
        .push(0, header::ID_PREFIX_BITS);
    let mut rounds_no_conv = B::start(V, &[ROUNDS, SEAT_LETTER]);
    rounds_no_conv
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(0, header::ROUND_COUNT_BITS)
        .push(1, header::ROUND_SEAT_BITS)
        .varint(1);
    let mut round_zero = B::start(V, &[PATH_CONVENTION, ROUNDS, SEAT_LETTER]);
    round_zero
        .shape(&[PRESET])
        .u1_s1_preset0()
        .varint(crate::layout::PURPOSE_NUMBER)
        .push(0, header::ROUND_COUNT_BITS)
        .push(1, header::ROUND_SEAT_BITS)
        .varint(0);
    let mut unsorted = B::start(V, &[PATH_CONVENTION, ROUNDS, SEAT_LETTER]);
    unsorted
        .shape(&[PRESET])
        .u1_s1_preset0()
        .varint(crate::layout::PURPOSE_NUMBER)
        .push(1, header::ROUND_COUNT_BITS)
        .push(2, header::ROUND_SEAT_BITS)
        .varint(1)
        .push(1, header::ROUND_SEAT_BITS)
        .varint(1);
    // delta_blocks = 1 written with L = 2 (`0010 01`) instead of `0001 1`.
    let mut nonminimal = B::start(V, &[SEAT_LETTER]);
    nonminimal
        .shape(&[DELTA_BLOCKS, PRESET])
        .push(2, 4)
        .push(1, 2)
        .u1_s1_preset0();
    // The minimal header (Lh = 29) with its 1-bit pad `1`.
    let mut pad = B::start(V, &[SEAT_LETTER]);
    pad.shape(&[PRESET]).u1_s1_preset0().push(1, 1);
    let mut ow_s1 = B::start(V, &[SEAT_LETTER]);
    ow_s1.shape(&[PRESET, OWN_WALLET]).u1_s1_preset0();
    let mut ow_none = B::start(V, &[SEAT_LETTER]);
    // Preset classic (id 1), not none: M5 refuses none with S != 1 at the
    // header, before the own-wallet field this vector exercises.
    ow_none
        .shape(&[PRESET, OWN_WALLET])
        .u_s_preset(1, 3, 1)
        .push(0, 2);
    let mut anchor_h = B::start(V, &[SEAT_LETTER]);
    anchor_h
        .shape(&[DELTA_BLOCKS, ANCHOR_HEIGHT, PRESET])
        .varint(52_560)
        .varint(500_000_000)
        .u1_s1_preset0();
    let mut units17 = B::start(V, &[SEAT_LETTER]);
    units17.shape(&[PRESET]).u_s_preset(17, 1, 0);
    // RA (spec 5a12acd): U written as its value; 0 and 17 refused as U is
    // read.
    let mut units0 = B::start(V, &[SEAT_LETTER]);
    units0
        .shape(&[PRESET])
        .push(0, header::UNITS_BITS)
        .push(0, header::SLOTS_BITS)
        .push(0, crate::layout::PRESET_ID_BITS as usize);
    let mut units17_raw = B::start(V, &[SEAT_LETTER]);
    units17_raw
        .shape(&[PRESET])
        .push(17, header::UNITS_BITS)
        .push(0, header::SLOTS_BITS)
        .push(0, crate::layout::PRESET_ID_BITS as usize);
    // RA (spec 5a12acd, "Entry order (D)"): the two-card list with its
    // entries' bit ranges swapped out of the writer's ascending order.
    let mut order = B::start(V, &[BUNDLE, SEAT_LETTER]);
    order
        .shape(&[PRESET])
        .u1_s1_preset0()
        .push(1, header::BUNDLE_COUNT_BITS)
        .push(0, header::BUNDLE_KIND_BITS)
        .push(0x3f2a_9c41, header::ID_PREFIX_BITS)
        .push(0, header::BUNDLE_KIND_BITS)
        .push(0x0123_4567, header::ID_PREFIX_BITS);
    let mut preset3 = B::start(V, &[SEAT_LETTER]);
    preset3.shape(&[PRESET]).u_s_preset(1, 1, 3);
    // Two symbols: the version and seven of the eight card flags.
    let mut truncated = B::default();
    truncated.push(V, VERSION_BITS as usize);
    while truncated.0.len() < 2 * header::SYMBOL_BITS {
        truncated.0.push(false);
    }

    vec![
        h(
            "m4_hdr_vec_minimal",
            &["m4_hdr_field_order", "m4_hdr_pad_to_symbol_boundary"],
            "the smallest header: no epoch axis, U = 1, S = 1, preset 0, identity seat map",
            base(),
        ),
        h(
            "m4_hdr_vec_all_fields",
            &["m4_hdr_field_order", "m4_hdr_flag_bit11_position"],
            "every optional field present, the seat map written",
            Header {
                axis: EpochAxis {
                    delta_height: Some(52_560),
                    delta_time: Some(31_536_000),
                    anchor_height: Some(900_000),
                    anchor_time: Some(1_800_000_000),
                },
                horizon: Some(25),
                units: 3,
                slots: 17,
                table: SlotTable::Preset(1),
                own_wallet: Some(
                    (1..17)
                        .map(|s| match s {
                            15 => OwnMark::Marked { open_consent: true },
                            16 => OwnMark::Marked {
                                open_consent: false,
                            },
                            _ => OwnMark::Unmarked,
                        })
                        .collect(),
                ),
                seat_map: SeatMap::Written(vec![1, 0, 2]),
                bundle: Some(vec![card(0x3f2a_9c41), hot()]),
                path_convention: true,
                rounds: Some(vec![SeatRound { seat: 1, round: 2 }]),
                more_shapes: Vec::new(),
                room: 0,
                link: None,
                shape0_mapping: None,
            },
        ),
        h(
            "m4_hdr_vec_seatflag_identity_abcd",
            &["m4_hdr_vec_seatflag_saving", "m4_hdr_writer_identity_flag"],
            "seeds A, B, C, D at @0 … @3: the seat-letter flag, no m, no map",
            Header {
                seat_map: SeatMap::from_letters(vec![0, 1, 2, 3]),
                ..two_of_three.clone()
            },
        ),
        h(
            "m4_hdr_vec_seatflag_written_acbd",
            &["m4_hdr_vec_seatflag_saving", "m4_hdr_seatmap_layout"],
            "seeds A, C, B, D at @0 … @3: the map written, 21 bits longer",
            Header {
                seat_map: SeatMap::from_letters(vec![0, 2, 1, 3]),
                ..two_of_three
            },
        ),
        raw(
            "m4_hdr_vec_written_identity_refused",
            &[
                "m4_hdr_written_identity_map_refused",
                "m4_hdr_vec_seatflag_saving",
            ],
            "the identity A, B, C, D written out with the flag clear",
            written_identity,
        ),
        raw(
            "m4_hdr_vec_successor_flag_refused",
            &["m4_hdr_reserved_successor_flag"],
            "a successor-flagged card without the path convention (fold J, slice J1)",
            successor,
        ),
        raw(
            "m4_hdr_vec_horizon_52_high_bit",
            &["m4_hdr_reserved_floor_flag", "w14s1_hdr_horizon_vectors"],
            "a horizon of 52: 5 low bits 20, then the high bit 1 (W-14 stage 1; before it, the floor-flag vector, refused)",
            horizon52,
        ),
        raw(
            "m4_hdr_vec_horizon_42_high_bit",
            &["w14s1_hdr_horizon_vectors"],
            "a horizon of 42: 5 low bits 10, then the high bit 1 (W-14 stage 1)",
            horizon42,
        ),
        raw(
            "m4_hdr_vec_horizon_63",
            &["w14s1_hdr_horizon_vectors"],
            "a horizon of 63: 5 low bits 31, then the high bit 1 (W-14 stage 1)",
            horizon63,
        ),
        raw(
            "m4_hdr_vec_horizon_10_refused",
            &["m4_hdr_horizon_le10_refused"],
            "a horizon of 10",
            horizon10,
        ),
        raw(
            "m4_hdr_vec_unknown_version_refused",
            &["m4_hdr_unknown_version_refused"],
            "a version this release does not read",
            version,
        ),
        raw(
            "m4_hdr_vec_delta_zero_refused",
            &["m4_hdr_delta_zero_refused"],
            "delta_blocks = 0",
            delta0,
        ),
        raw(
            "m4_hdr_vec_time_anchor_100_refused",
            &[
                "m4_hdr_anchor_time_range_refused",
                "m4_hdr_anchor_height_range_refused",
            ],
            "a time anchor of 100 (spec §4)",
            time100,
        ),
        h(
            "m4_hdr_vec_bundle_two_cards_hot",
            &["m4_hdr_vec_bundle_sizes"],
            "two cards and the hot wallet: 95 bits, 19 symbols",
            bundle(vec![card(0x0123_4567), card(0x3f2a_9c41), hot()]),
        ),
        h(
            "m4_hdr_vec_bundle_one_card_hot",
            &["m4_hdr_vec_bundle_sizes"],
            "one card and the hot wallet: 61 bits, 13 symbols",
            bundle(vec![card(0x3f2a_9c41), hot()]),
        ),
        h(
            "m4_hdr_vec_bundle_two_cards_lettered",
            &[
                "m4_hdr_vec_bundle_sizes",
                "m4_hdr_bundle_seatless_letter_ok",
            ],
            "two cards and a lettered entry: 86 bits, 18 symbols",
            bundle(vec![card(0x0123_4567), card(0x3f2a_9c41), lettered()]),
        ),
        h(
            "m4_hdr_vec_bundle_one_card_lettered",
            &["m4_hdr_vec_bundle_sizes"],
            "one card and a lettered entry: 52 bits, 11 symbols",
            bundle(vec![card(0x3f2a_9c41), lettered()]),
        ),
        raw(
            "m4_hdr_vec_bundle_two_children_refused",
            &["m4_hdr_bundle_two_child_entries_refused"],
            "A/24/1:86:0 (child letter K) and A/12/0:84:0 (child letter M)",
            two_children,
        ),
        h(
            "m4_hdr_vec_rounds_one_seat",
            &["m4_hdr_vec_rounds_sizes", "m4_hdr_rounds_layout"],
            "seat 1 at round 1: 15 bits",
            rounds(&[(1, 1)]),
        ),
        h(
            "m4_hdr_vec_rounds_three_seats",
            &["m4_hdr_vec_rounds_sizes", "m4_hdr_rounds_layout"],
            "a three-seat set moved to round 1: 35 bits",
            rounds(&[(0, 1), (1, 1), (2, 1)]),
        ),
        raw(
            "m4_hdr_vec_rounds_without_convention_refused",
            &["m4_hdr_rounds_without_convention_refused"],
            "the rounds flag without the path-convention flag",
            rounds_no_conv,
        ),
        raw(
            "m4_hdr_vec_round_zero_refused",
            &["m4_hdr_rounds_zero_refused"],
            "seat 1 listed at round 0",
            round_zero,
        ),
        raw(
            "m4_hdr_vec_rounds_unsorted_refused",
            &["m4_hdr_rounds_unsorted_refused"],
            "rounds seats 2 then 1",
            unsorted,
        ),
        raw(
            "m4_hdr_vec_bundle_kind3_refused",
            &["m4_hdr_bundle_kind3_refused"],
            "a bundle entry of kind 3",
            kind3,
        ),
        raw(
            "m4_hdr_vec_bundle_repeat_refused",
            &["m4_hdr_bundle_repeat_refused"],
            "the same kind-0 entry twice",
            repeat,
        ),
        raw(
            "m4_hdr_vec_bundle_child_eq_parent_refused",
            &["m4_hdr_bundle_child_eq_parent_refused"],
            "A/24/1:86:0 with child letter A, its parent's",
            child_is_parent,
        ),
        raw(
            "m4_hdr_vec_nonminimal_varint_refused",
            &["m4_hdr_nonminimal_varint_refused"],
            "delta_blocks = 1 as a 2-bit short-form varint",
            nonminimal,
        ),
        raw(
            "m4_hdr_vec_nonzero_pad_refused",
            &["m4_hdr_nonzero_pad_refused"],
            "the minimal header with its pad bit 1",
            pad,
        ),
        raw(
            "m4_hdr_vec_ownwallet_s1_refused",
            &["m4_hdr_ownwallet_s1_refused"],
            "the own-wallet flag with S = 1",
            ow_s1,
        ),
        raw(
            "m4_hdr_vec_ownwallet_no_marks_refused",
            &["m4_hdr_ownwallet_no_marks_refused"],
            "the own-wallet flag with S = 3 and both marks clear",
            ow_none,
        ),
        raw(
            "m4_hdr_vec_anchor_height_refused",
            &["m4_hdr_anchor_height_range_refused", "m4_hdr_anchor_range"],
            "anchor_height = 500,000,000",
            anchor_h,
        ),
        raw(
            "m4_hdr_vec_units_17_refused",
            &["m4_hdr_u_field"],
            "a U field giving 17 units",
            units17,
        ),
        h(
            "m4_hdr_vec_u_raw_16",
            &["m4_hdr_vec_u_raw_16_0_17"],
            "a 16-unit header: U written as its value, 10000",
            Header {
                units: 16,
                ..base()
            },
        ),
        raw(
            "m4_hdr_vec_u_raw_0_refused",
            &["m4_hdr_vec_u_raw_16_0_17"],
            "a U field of 0: refused as U is read",
            units0,
        ),
        raw(
            "m4_hdr_vec_u_raw_17_refused",
            &["m4_hdr_vec_u_raw_16_0_17"],
            "a U field of 17 (10001): refused as U is read",
            units17_raw,
        ),
        raw(
            "m4_hdr_vec_bundle_order_refused",
            &["m4_hdr_bundle_entries_ascending_refused"],
            "the kind-0 entries 3f2a9c41 then 01234567, not in ascending order of their bits",
            order,
        ),
        raw(
            "m4_hdr_vec_unknown_preset_refused",
            &["m4_hdr_field_order"],
            "preset id 3, which names no preset",
            preset3,
        ),
        raw(
            "m4_hdr_vec_truncated_refused",
            &["m4_hdr_field_order"],
            "a card that ends inside the card flags",
            truncated,
        ),
        raw(
            "m4_hdr_vec_round_overflow_refused",
            &["m4_hdr_rounds_overflow_refused"],
            "seat 0 at round 16,777,216",
            overflow,
        ),
        HeaderVector {
            name: "m4_hdr_vec_version7_single_refused",
            trace_rows: &["m4_hdr_vec_version7_single_refused"],
            note: "M7's owner-heir classic card with its card version set to 7 (its first symbol 7), the rest unchanged: a single string refused as the version is read; decoded for testnet",
            input: Input::Card(version7_card()),
        },
    ]
}

/// M7's owner-heir classic card with card version 7, rewrapped (a valid
/// checksum): no writer emits it.
fn version7_card() -> String {
    let (h, p) = crate::corpus_m7::owner_heir_classic();
    let s = crate::corpus_m7::string(&h, &p);
    let mut syms = crate::codex32::unwrap(&s).expect("M7's card is a valid string");
    // The version is the whole first symbol.
    syms[0] = 7;
    crate::codex32::wrap(&syms).expect("80 data symbols or fewer")
}

/// The questions every M4 vector depends on: none since Q1's closing (the
/// version field is normative, spec §3).
pub fn provisional(_vec: &HeaderVector) -> Vec<Question> {
    Vec::new()
}

pub(crate) fn bit_string(bits: &[bool]) -> String {
    bits.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

pub(crate) fn symbols_of(bits: &[bool]) -> Vec<u8> {
    let mut b = bits.to_vec();
    while b.len() % header::SYMBOL_BITS != 0 {
        b.push(false);
    }
    b.chunks(header::SYMBOL_BITS)
        .map(|c| c.iter().fold(0u8, |a, &x| (a << 1) | u8::from(x)))
        .collect()
}

fn letter(l: u8) -> String {
    header::letter_char(l).to_string()
}

fn entry_json(e: &BundleEntry) -> Value {
    match e {
        BundleEntry::Card { set_id_prefix } => {
            json!({ "kind": 0, "set_id_prefix": format!("{set_id_prefix:08x}") })
        }
        BundleEntry::Md1 { policy_id_prefix } => {
            json!({ "kind": 1, "policy_id_prefix": format!("{policy_id_prefix:08x}") })
        }
        BundleEntry::Account {
            seed,
            purpose,
            account,
        } => {
            let mut v = json!({ "kind": 2, "purpose": purpose.number(), "account": account });
            match seed {
                AccountSeed::Held => v["held"] = json!(true),
                AccountSeed::Letter { letter: l, child } => {
                    v["held"] = json!(false);
                    v["letter"] = json!(letter(*l));
                    if let Some(c) = child {
                        v["child"] = json!({
                            "words": c.length.words(),
                            "index": c.index,
                            "child_letter": letter(c.child_letter),
                        });
                    }
                }
            }
            v
        }
    }
}

pub(crate) fn header_json(hd: &Header) -> Value {
    json!({
        "delta_blocks": hd.axis.delta_height,
        "delta_seconds": hd.axis.delta_time,
        "anchor_height": hd.axis.anchor_height,
        "anchor_time": hd.axis.anchor_time,
        "horizon": hd.horizon,
        "units": hd.units,
        "slots": hd.slots,
        "table": match &hd.table {
            SlotTable::Preset(id) => json!({ "preset": id }),
            SlotTable::Rows(rows) => json!({ "rows": rows.iter().map(ToString::to_string).collect::<Vec<_>>() }),
        },
        "own_wallet": hd.own_wallet.as_ref().map(|marks| marks.iter().enumerate().filter_map(|(i, m)| match m {
            OwnMark::Unmarked => None,
            OwnMark::Marked { open_consent } => Some(json!({ "row": i + 1, "open_consent": open_consent })),
        }).collect::<Vec<_>>()),
        "seat_map": match &hd.seat_map {
            SeatMap::Identity => json!("identity"),
            SeatMap::Written(l) => json!(l.iter().map(|&x| letter(x)).collect::<Vec<_>>()),
        },
        "bundle": hd.bundle.as_ref().map(|b| b.iter().map(entry_json).collect::<Vec<_>>()),
        "path_convention": hd.path_convention,
        "purpose_number": hd.purpose_number(),
        "rounds": hd.rounds.as_ref().map(|r| r.iter().map(|e| json!({ "seat": e.seat, "round": e.round })).collect::<Vec<_>>()),
    })
}

/// A vector's JSON.
pub fn vector_json(vec: &HeaderVector) -> Result<Value, Error> {
    if let Input::Card(card) = &vec.input {
        let network = crate::Network::Testnet;
        let refusal = |r: Result<crate::card::Card, Error>| match r {
            Ok(_) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
        };
        return Ok(json!({
            "name": vec.name,
            "trace_rows": vec.trace_rows,
            "note": vec.note,
            "card": card,
            "decode": refusal(crate::card::decode_string(card, network)),
            "decode_strings": refusal(crate::chunked::decode_strings(&[card], network)),
        }));
    }
    let bits: Vec<bool> = match &vec.input {
        Input::Header(hd) => {
            let hb = hd.encode(&PresetOnly)?;
            (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect()
        }
        Input::Bits(b) => b.clone(),
        Input::Card(_) => unreachable!("returned above"),
    };
    let symbols = symbols_of(&bits);
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "note": vec.note,
        "header_bits": bit_string(&bits),
        "lh": bits.len(),
        "symbols": symbols.iter().map(|&s| crate::codex32::symbol_char(s, false)).collect::<String>(),
    });
    match header::decode(&symbols, &PresetOnly) {
        Ok(d) => {
            out["decode"] =
                json!({ "ok": true, "header": header_json(&d.header), "symbols_used": d.symbols });
            if d.header.bundle.is_some() {
                let without = Header {
                    bundle: None,
                    ..d.header.clone()
                };
                let list_bits = bits.len() - without.encode(&PresetOnly)?.bit_len();
                out["bundle_list_bits"] = json!(list_bits);
                out["bundle_list_symbols"] = json!(list_bits.div_ceil(header::SYMBOL_BITS));
            }
            if d.header.rounds.is_some() {
                let without = Header {
                    rounds: None,
                    ..d.header.clone()
                };
                out["rounds_field_bits"] =
                    json!(bits.len() - without.encode(&PresetOnly)?.bit_len());
            }
        }
        Err(e) => out["decode"] = json!({ "ok": false, "refusal": e.to_string() }),
    }
    Ok(out)
}
