//! M4: the epoch header codec (spec §3 "The card"; plan M4). One test per
//! TRACE row, under the row's exact name. Layout rows compare the encoder's
//! bits with an independent writer built from the spec text
//! (`m4_common::Raw`); refusal rows build the refused bits with that writer.
//! The version width, version value and U encoding are `mr_codec::layout`'s,
//! normative since the owner closed §9 Q1 (2026-10-04).

use crate::m4_common;

use m4_common::*;
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Op, Row};
use mr_codec::header::{
    self, AccountSeed, BundleEntry, Child, ChildLength, Header, OwnMark, PresetOnly, Purpose,
    SeatMap, SeatRound, SlotTable, card_flag, shape_flag,
};
use mr_codec::layout::{PRESET_ID_CLASSIC, PRESET_ID_NONE, VERSION, VERSION_BITS};

const VB: usize = VERSION_BITS as usize;
/// The first card flag bit: after the version and the chunk flag.
const FB: usize = VB + 1;

/// Preset `classic`: M5 refuses preset `none` with S != 1 at the header
/// (review n2), so a header row that needs S > 1 on a preset card names
/// classic, whose S the header does not check (it needs the template).
const CLASSIC: u64 = PRESET_ID_CLASSIC as u64;

fn classic() -> SlotTable {
    SlotTable::Preset(PRESET_ID_CLASSIC)
}

fn axis(db: Option<u32>, ds: Option<u32>, ah: Option<u32>, at: Option<u32>) -> EpochAxis {
    EpochAxis {
        delta_height: db,
        delta_time: ds,
        anchor_height: ah,
        anchor_time: at,
    }
}

fn written(letters: &[u8]) -> Header {
    Header {
        seat_map: SeatMap::Written(letters.to_vec()),
        ..base()
    }
}

fn account(seed: AccountSeed, purpose: Purpose, account: u32) -> BundleEntry {
    BundleEntry::Account {
        seed,
        purpose,
        account,
    }
}

fn letter(l: u8) -> AccountSeed {
    AccountSeed::Letter {
        letter: l,
        child: None,
    }
}

fn child(parent: u8, length: ChildLength, index: u8, child_letter: u8) -> AccountSeed {
    AccountSeed::Letter {
        letter: parent,
        child: Some(Child {
            length,
            index,
            child_letter,
        }),
    }
}

fn with_bundle(entries: Vec<BundleEntry>) -> Header {
    Header {
        bundle: Some(entries),
        ..base()
    }
}

fn with_rounds(rounds: &[(u8, u32)]) -> Header {
    Header {
        path_convention: true,
        rounds: Some(
            rounds
                .iter()
                .map(|&(seat, round)| SeatRound { seat, round })
                .collect(),
        ),
        ..base()
    }
}

// ---- layout (A rows) ------------------------------------------------------

/// Spec §3 "an epoch header, **padded to a 5-bit boundary**, followed by the
/// **md1 payload bits verbatim**".
#[test]
fn m4_hdr_pad_to_symbol_boundary() {
    let mut residues = [false; 5];
    let payload: Vec<u8> = vec![31, 0, 17, 5, 9, 30];
    for m in 1..=6usize {
        // m letters of a non-identity map: Lh grows by 4 per seat.
        let letters: Vec<u8> = (0..m).map(|i| (15 - i) as u8).collect();
        for convention in [false, true] {
            let h = Header {
                path_convention: convention,
                ..written(&letters)
            };
            let hb = enc(&h);
            let lh = hb.bit_len();
            residues[lh % 5] = true;
            let syms = hb.to_symbols();
            assert_eq!(syms.len(), lh.div_ceil(5));
            assert_eq!(hb.pad_bits(), (5 - lh % 5) % 5);
            // The pad is zero bits.
            let last = *syms.last().unwrap();
            assert_eq!(last & ((1u8 << hb.pad_bits()) - 1), 0);
            // The payload's symbols follow the header's, unchanged.
            let mut card = syms.clone();
            card.extend(&payload);
            let d = dec(&card).unwrap();
            assert_eq!(d.bit_len, lh);
            assert_eq!(d.symbols, syms.len());
            assert_eq!(&card[d.symbols..], &payload[..]);
            assert_eq!(d.header, h);
        }
    }
    assert_eq!(residues, [true; 5], "every pad length 0 … 4 exercised");
}

/// Spec §3 "**Header fields, in order:** a format version; …": every field
/// present, in the spec's order.
#[test]
fn m4_hdr_field_order() {
    let h = Header {
        axis: axis(
            Some(52_560),
            Some(31_536_000),
            Some(900_000),
            Some(1_800_000_000),
        ),
        horizon: Some(25),
        units: 3,
        slots: 3,
        table: SlotTable::Rows(vec![
            Row(vec![Op::Off, Op::Keep, Op::Keep]),
            Row(vec![Op::Keep, Op::Keep, Op::Off]),
        ]),
        own_wallet: Some(vec![
            OwnMark::Marked { open_consent: true },
            OwnMark::Unmarked,
        ]),
        seat_map: SeatMap::Written(vec![1, 0, 2]),
        bundle: Some(vec![
            BundleEntry::Card {
                set_id_prefix: 0x3f2a_0001,
            },
            account(AccountSeed::Held, Purpose::Bip84, 0),
        ]),
        path_convention: true,
        rounds: Some(vec![SeatRound { seat: 1, round: 2 }]),
        more_shapes: Vec::new(),
        room: 0,
        link: None,
        shape0_mapping: None,
    };
    let mut rows = Bits::new();
    rows.push(0b100, 3).push(0b001, 3);
    let raw = Raw {
        delta_blocks: Some(vbits(52_560)),
        delta_seconds: Some(31_536_000),
        anchor_height: Some(vbits(900_000)),
        anchor_time: Some(1_800_000_000),
        horizon: Some((25, false)),
        u_field: u_field(3),
        s_field: 2,
        preset: None,
        rows,
        own_wallet: Some((vec![true, false], vec![true])),
        seat_map: Some(vec![1, 0, 2]),
        bundle: Some(vec![card_entry(0x3f2a_0001), held_entry(2, 0)]),
        convention: true,
        rounds: Some(vec![(1, vbits(2))]),
        ..Raw::default()
    };
    // Every flag but the reserved successor and addendum, the shape table,
    // seat = letter and the preset.
    let f = raw.flags();
    assert_eq!(f.iter().filter(|&&b| b).count(), 9);
    pin(&h, &raw);
}

/// Spec §3 *Shapes* L10051: "card flags 8 bits: horizon, successor(0),
/// addendum(0), shape-table, bundle, path-convention, rounds, seat=letter";
/// seat = letter is card flag bit 7, and shape block 0's 6 flags follow the
/// card fields.
#[test]
fn m4_hdr_flag_bit11_position() {
    assert_eq!(card_flag::ROUNDS, 6);
    assert_eq!(card_flag::SEAT_LETTER, 7);
    assert_eq!(header::CARD_FLAG_COUNT, 8);
    assert_eq!(header::SHAPE_FLAG_COUNT, 6);
    // Identity map, a delta: card bit FB + 7 is set, shape block 0's flags
    // are FB + 8 … FB + 13, and delta_blocks starts at FB + 14.
    let h = Header {
        axis: axis(Some(1), None, None, None),
        ..base()
    };
    let hb = enc(&h);
    assert_eq!(hb.bit(FB + card_flag::SEAT_LETTER), Some(true));
    assert_eq!(hb.bit(FB + card_flag::ROUNDS), Some(false));
    assert_eq!(hb.bit(FB + 8 + shape_flag::DELTA_BLOCKS), Some(true));
    // The varint for 1 is 0001 1.
    let s = hb.to_bit_string();
    assert_eq!(&s[FB + 14..FB + 19], "00011");
    // A written map clears it.
    assert_eq!(
        enc(&written(&[1, 0])).bit(FB + card_flag::SEAT_LETTER),
        Some(false)
    );
    // Flags in order: set exactly one field at a time, a card flag or a
    // shape flag (shape block 0's flags follow the horizon field).
    let one = |h: Header, card: Option<usize>, shape: Option<usize>| {
        let hb = enc(&h);
        for i in 0..8 {
            let want = Some(i) == card || i == card_flag::SEAT_LETTER;
            assert_eq!(hb.bit(FB + i), Some(want), "card flag {i} for {card:?}");
        }
        let at = FB + 8 + if h.horizon.is_some() { 6 } else { 0 };
        for i in 0..6 {
            let want = Some(i) == shape || i == shape_flag::PRESET;
            assert_eq!(hb.bit(at + i), Some(want), "shape flag {i} for {shape:?}");
        }
    };
    one(
        Header {
            axis: axis(Some(9), None, None, None),
            ..base()
        },
        None,
        Some(shape_flag::DELTA_BLOCKS),
    );
    one(
        Header {
            axis: axis(None, Some(9), None, None),
            ..base()
        },
        None,
        Some(shape_flag::DELTA_SECONDS),
    );
    one(
        Header {
            axis: axis(None, None, Some(9), None),
            ..base()
        },
        None,
        Some(shape_flag::ANCHOR_HEIGHT),
    );
    one(
        Header {
            axis: axis(None, None, None, Some(600_000_000)),
            ..base()
        },
        None,
        Some(shape_flag::ANCHOR_TIME),
    );
    one(
        Header {
            horizon: Some(20),
            ..base()
        },
        Some(card_flag::HORIZON),
        None,
    );
    one(
        Header {
            slots: 2,
            table: classic(),
            own_wallet: Some(vec![OwnMark::Marked {
                open_consent: false,
            }]),
            ..base()
        },
        None,
        Some(shape_flag::OWN_WALLET),
    );
    one(
        with_bundle(vec![BundleEntry::Card { set_id_prefix: 1 }]),
        Some(card_flag::BUNDLE),
        None,
    );
    one(
        Header {
            path_convention: true,
            ..base()
        },
        Some(card_flag::PATH_CONVENTION),
        None,
    );
}

/// Spec §3 "a height 1 … 499,999,999, a time 500,000,000 … 2³¹ − 1".
#[test]
fn m4_hdr_anchor_range() {
    for a in [1u32, 2, 900_000, 499_999_999] {
        let h = Header {
            axis: axis(Some(52_560), None, Some(a), None),
            ..base()
        };
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
    for t in [500_000_000u32, 1_800_000_000, 0x7FFF_FFFF] {
        let h = Header {
            axis: axis(None, Some(31_536_000), None, Some(t)),
            ..base()
        };
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
    for a in [0u32, 500_000_000, (1 << 29) - 1] {
        let raw = Raw {
            anchor_height: Some(vbits(a)),
            ..Raw::default()
        };
        refused(&raw, Error::AnchorHeightRange(a));
    }
    for t in [0u64, 100, 499_999_999, 0x8000_0000, 0xFFFF_FFFF] {
        let raw = Raw {
            anchor_time: Some(t),
            ..Raw::default()
        };
        refused(&raw, Error::AnchorTimeRange(t as u32));
    }
}

/// Spec §3 grammar "horizon 6 bits: 5, then the high bit iff horizon flag"
/// (W-14 stage 1): the 5 low bits, then the high bit, in the place of fold
/// I's floor flag; 11 … 63.
#[test]
fn m4_hdr_horizon_field() {
    for y in 11u8..=63 {
        let h = Header {
            horizon: Some(y),
            ..base()
        };
        let raw = Raw {
            horizon: Some((u64::from(y & 31), y >> 5 == 1)),
            ..Raw::default()
        };
        pin(&h, &raw);
    }
    // Absent: no bits at all.
    assert_eq!(
        enc(&base()).bit_len() + 6,
        enc(&Header {
            horizon: Some(11),
            ..base()
        })
        .bit_len()
    );
    let hb = enc(&Header {
        horizon: Some(25),
        ..base()
    });
    // Right after the 8 card flags: 11001, then the high bit 0.
    let s = hb.to_bit_string();
    assert_eq!(&s[FB + 8..FB + 14], "110010");
    // 52: 5 low bits 20 (10100), then the high bit 1.
    let s = enc(&Header {
        horizon: Some(52),
        ..base()
    })
    .to_bit_string();
    assert_eq!(&s[FB + 8..FB + 14], "101001");
}

/// Spec §3 "U, the unit count (5 bits, 1…16", written as its value
/// (normative at `5a12acd`; `layout::U_ENCODING`).
#[test]
fn m4_hdr_u_field() {
    for u in 1u8..=16 {
        let h = Header { units: u, ..base() };
        let raw = Raw {
            u_field: u_field(u),
            ..Raw::default()
        };
        pin(&h, &raw);
    }
    // Every 5-bit field value: exactly the sixteen of 1 … 16 decode.
    let mut ok = 0;
    for v in 0u64..32 {
        let raw = Raw {
            u_field: v,
            ..Raw::default()
        };
        match raw.decode() {
            Ok(d) => {
                ok += 1;
                assert!((1..=16).contains(&d.header.units));
                assert_eq!(u_field(d.header.units), v);
            }
            Err(Error::UnitCountField(u)) => assert!(u == 0 || u > 16, "{u}"),
            Err(e) => panic!("{e}"),
        }
    }
    assert_eq!(ok, 16);
    for u in [0u8, 17, 31] {
        assert_eq!(
            Header { units: u, ..base() }.encode(&MaskRows),
            Err(Error::UnitCountField(u))
        );
    }
}

/// Spec §3 "S (5 bits, S − 1)".
#[test]
fn m4_hdr_s_field() {
    for s in 1u8..=32 {
        let id = if s == 1 {
            PRESET_ID_NONE
        } else {
            PRESET_ID_CLASSIC
        };
        let h = Header {
            slots: s,
            table: SlotTable::Preset(id),
            ..base()
        };
        let raw = Raw {
            s_field: u64::from(s - 1),
            preset: Some(u64::from(id)),
            ..Raw::default()
        };
        pin(&h, &raw);
    }
}

/// Spec §3 "the mark bits (S − 1 bits, one per row 1 … S − 1 in row order),
/// then one **open-consent bit** per set mark bit, in the same order".
#[test]
fn m4_hdr_ownwallet_layout() {
    let h = Header {
        slots: 5,
        table: classic(),
        own_wallet: Some(vec![
            OwnMark::Marked { open_consent: true },
            OwnMark::Unmarked,
            OwnMark::Marked {
                open_consent: false,
            },
            OwnMark::Marked { open_consent: true },
        ]),
        ..base()
    };
    let raw = Raw {
        s_field: 4,
        preset: Some(CLASSIC),
        own_wallet: Some((vec![true, false, true, true], vec![true, false, true])),
        ..Raw::default()
    };
    pin(&h, &raw);
    // The consent bits are any values.
    for c in 0u8..4 {
        let h = Header {
            slots: 3,
            table: classic(),
            own_wallet: Some(vec![
                OwnMark::Marked {
                    open_consent: c & 1 == 1,
                },
                OwnMark::Marked {
                    open_consent: c & 2 == 2,
                },
            ]),
            ..base()
        };
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
}

/// Spec §3 "unless the seat-letter flag is set, m, the placeholder count (5
/// bits, m − 1, as md1 writes n), then the seat map, m 4-bit seed letters".
#[test]
fn m4_hdr_seatmap_layout() {
    let h = written(&[2, 0, 1]);
    let raw = Raw {
        seat_map: Some(vec![2, 0, 1]),
        ..Raw::default()
    };
    pin(&h, &raw);
    // Under the flag, neither m nor the map is written.
    pin(&base(), &Raw::default());
    assert_eq!(enc(&h).bit_len(), enc(&base()).bit_len() + 5 + 12);
}

/// Spec §3 "whose written seat map is the identity is refused as
/// non-canonical".
#[test]
fn m4_hdr_written_identity_map_refused() {
    for m in [1u64, 2, 3, 4, 16] {
        let raw = Raw {
            seat_map: Some((0..m).collect()),
            ..Raw::default()
        };
        refused(&raw, Error::WrittenIdentityMap);
    }
    // Seventeen seats cannot be the identity (no letter for seat 16).
    let raw = Raw {
        seat_map: Some((0..17).map(|i| i % 16).collect()),
        ..Raw::default()
    };
    assert!(raw.decode().is_ok());
    // A permutation is not the identity.
    let raw = Raw {
        seat_map: Some(vec![0, 2, 1, 3]),
        ..Raw::default()
    };
    assert!(raw.decode().is_ok());
}

/// Spec §3 "A flagged card is 5 + 4m bits (17 for three seats, 21 for four)
/// shorter than the same content with its map written out".
#[test]
fn m4_hdr_vec_seatflag_saving() {
    // The spec's 2-of-3-with-heir template: seeds A, B, C, D at @0 … @3.
    let two_of_three = Header {
        axis: axis(Some(52_560), None, None, None),
        units: 4,
        ..base()
    };
    for (m, saving, net) in [(3usize, 17usize, 16usize), (4, 21, 20)] {
        let identity: Vec<u8> = (0..m as u8).collect();
        let flagged = Header {
            seat_map: SeatMap::from_letters(identity.clone()),
            ..two_of_three.clone()
        };
        assert_eq!(flagged.seat_map, SeatMap::Identity);
        // The same content with the map written out, which decode refuses.
        let mut raw = Raw {
            delta_blocks: Some(vbits(52_560)),
            u_field: u_field(4),
            seat_map: Some(identity.iter().map(|&l| u64::from(l)).collect()),
            ..Raw::default()
        };
        refused(&raw, Error::WrittenIdentityMap);
        let flagged_len = enc(&flagged).bit_len();
        assert_eq!(raw.bits().len() - flagged_len, saving, "m = {m}");
        assert_eq!(saving, 5 + 4 * m);
        // Against the layout before the flag existed (one flag bit fewer).
        assert_eq!(raw.bits().len() - 1 - flagged_len, net);
        // A, C, B, D: written, one bit longer than without the flag.
        let mut perm: Vec<u8> = identity.clone();
        perm.swap(1, 2);
        let w = Header {
            seat_map: SeatMap::from_letters(perm.clone()),
            ..two_of_three.clone()
        };
        raw.seat_map = Some(perm.iter().map(|&l| u64::from(l)).collect());
        pin(&w, &raw);
        assert_eq!(enc(&w).bit_len() - flagged_len, saving);
    }
}

/// Spec §3 "Varint encoding as md1 (LP4-ext, at most 2²⁹ − 1)".
#[test]
fn m4_hdr_varint_lp4ext() {
    for v in [
        1u32,
        2,
        3,
        52_560,
        16_383,
        16_384,
        1 << 20,
        499_999_999,
        (1 << 29) - 1,
    ] {
        let h = Header {
            axis: axis(Some(v), None, None, None),
            ..base()
        };
        let raw = Raw {
            delta_blocks: Some(vbits(v)),
            ..Raw::default()
        };
        pin(&h, &raw);
        assert_eq!(header::varint_len(v), vbits(v).len());
    }
    // 2²⁹ does not fit.
    assert!(matches!(
        Header {
            axis: axis(Some(1 << 29), None, None, None),
            ..base()
        }
        .encode(&MaskRows),
        Err(Error::HeaderEncode(_))
    ));
}

/// Spec §3 "**Time fields are fixed 32-bit**": `delta_seconds` and
/// `anchor_time` are 32 bits MSB-first with no length prefix.
#[test]
fn m4_hdr_time_fields_u32() {
    for d in [1u32, 9_830_400, 31_536_000, 0xFFFF_FFFF] {
        let h = Header {
            axis: axis(None, Some(d), None, None),
            ..base()
        };
        let raw = Raw {
            delta_seconds: Some(u64::from(d)),
            ..Raw::default()
        };
        pin(&h, &raw);
        // Always 32 bits, whatever the value.
        assert_eq!(enc(&h).bit_len(), enc(&base()).bit_len() + 32);
    }
    let h = Header {
        axis: axis(None, Some(31_536_000), None, Some(1_800_000_000)),
        ..base()
    };
    // Inside shape block 0, fields (c) and (e): after the 8 card flags and
    // the 6 shape flags.
    let s = enc(&h).to_bit_string();
    assert_eq!(&s[FB + 14..FB + 46], format!("{:032b}", 31_536_000u32));
    assert_eq!(&s[FB + 46..FB + 78], format!("{:032b}", 1_800_000_000u32));
}

/// Spec §3 "an `anchor_time` outside 500,000,000 … 0x7FFF_FFFF … is refused
/// at decode".
#[test]
fn m4_hdr_anchor_time_range_refused() {
    for t in [499_999_999u32, 100, 0x8000_0000, 0xFFFF_FFFF] {
        let raw = Raw {
            delta_seconds: Some(31_536_000),
            anchor_time: Some(u64::from(t)),
            ..Raw::default()
        };
        refused(&raw, Error::AnchorTimeRange(t));
        assert_eq!(
            Header {
                axis: axis(None, Some(31_536_000), None, Some(t)),
                ..base()
            }
            .encode(&MaskRows),
            Err(Error::AnchorTimeRange(t))
        );
    }
}

/// Spec §3 "The height fields stay varints".
#[test]
fn m4_hdr_height_fields_varint() {
    let len = |db: u32, ah: u32| {
        enc(&Header {
            axis: axis(Some(db), None, Some(ah), None),
            ..base()
        })
        .bit_len()
    };
    let b = enc(&base()).bit_len();
    assert_eq!(len(1, 1), b + 5 + 5);
    assert_eq!(
        len(52_560, 900_000),
        b + vbits(52_560).len() + vbits(900_000).len()
    );
    assert_eq!(len(1, 499_999_999), b + 5 + 8 + 29);
    let raw = Raw {
        delta_blocks: Some(vbits(52_560)),
        anchor_height: Some(vbits(900_000)),
        ..Raw::default()
    };
    pin(
        &Header {
            axis: axis(Some(52_560), None, Some(900_000), None),
            ..base()
        },
        &raw,
    );
}

/// Spec §3 "a value of 0 … 10 is refused".
#[test]
fn m4_hdr_horizon_le10_refused() {
    for y in 0u8..=10 {
        let raw = Raw {
            horizon: Some((u64::from(y), false)),
            ..Raw::default()
        };
        refused(&raw, Error::HorizonTooSmall(y));
        assert_eq!(
            Header {
                horizon: Some(y),
                ..base()
            }
            .encode(&MaskRows),
            Err(Error::HorizonTooSmall(y))
        );
    }
    let raw = Raw {
        horizon: Some((11, false)),
        ..Raw::default()
    };
    assert_eq!(raw.decode().unwrap().header.horizon, Some(11));
}

/// Spec §3 *Shapes* canonical rule 1 as fold J, slice J1 writes it: each
/// refused "when the later of its two flags is read, before any later
/// field".
#[test]
fn m4_hdr_reserved_successor_flag() {
    // The successor flag without the path-convention flag: at bit 5.
    let raw = Raw {
        successor: true,
        ..Raw::default()
    };
    let e = raw.decode().unwrap_err();
    assert_eq!(e, Error::SuccessorWithoutConvention);
    assert_eq!(
        e.to_string(),
        "malformed: a successor card without the path convention"
    );
    // Before any later field: the bits after the successor flag (card flag
    // bit 1) are ones, so the addendum flag is set too, refused at bit 2.
    let mut b = Bits::new();
    b.push(u64::from(VERSION), VB)
        .push(0, 1)
        .bit(true)
        .bit(true);
    let s = b.symbols_pad(true);
    assert_eq!(dec(&s), Err(Error::SuccessorAndAddendum));
    // A card that ends right after the successor flag ends inside the
    // card flags.
    let mut cut = Bits::new();
    cut.push(u64::from(VERSION), VB).push(0, 1).bit(true);
    while cut.len() % 5 != 0 {
        cut.bit(false);
    }
    assert!(cut.len() < FB + 8, "the card ends inside the card flags");
    assert_eq!(dec(&cut.symbols()), Err(Error::HeaderTruncated("flags")));
    // The addendum flag without the shape-table flag: at bit 3.
    let raw = Raw {
        addendum: true,
        ..Raw::default()
    };
    let e = raw.decode().unwrap_err();
    assert_eq!(e, Error::AddendumWithoutShapeTable);
    assert_eq!(
        e.to_string(),
        "malformed: an addendum card without the shape table"
    );
    // With the shape table and without the path convention: at bit 5,
    // canonical rule 1's text before rule 2's.
    let raw = Raw {
        addendum: true,
        shape_table: Some((0, 1)),
        ..Raw::default()
    };
    assert_eq!(raw.decode().unwrap_err(), Error::AddendumWithoutConvention);
}

/// Spec §3 *Reserved flags* (W-14 stage 1): the bit after the horizon's 5
/// low bits, fold I's floor flag, is the horizon's high bit; "No refusal
/// reads it". The former floor-flag vector, 5 low bits 20 with that bit set,
/// is a valid header of horizon 52.
#[test]
fn m4_hdr_reserved_floor_flag() {
    let raw = Raw {
        horizon: Some((20, true)),
        ..Raw::default()
    };
    assert_eq!(
        raw.decode().expect("horizon 52 decodes").header.horizon,
        Some(52)
    );
    // The writer writes those bits for horizon 52.
    pin(
        &Header {
            horizon: Some(52),
            ..base()
        },
        &raw,
    );
    // The bit is read only after a horizon: without the horizon flag the
    // same bit is one of shape block 0's flags.
    let raw = Raw {
        u_field: u_field(1),
        ..Raw::default()
    };
    assert!(raw.decode().is_ok());
}

/// Spec §3 "`create` and `upgrade` always write 0" in the reserved flags.
#[test]
fn m4_hdr_writer_reserved_zero() {
    let headers = [
        base(),
        Header {
            horizon: Some(31),
            ..base()
        },
        Header {
            horizon: Some(11),
            axis: axis(Some(52_560), Some(31_536_000), None, None),
            ..written(&[3, 3, 7])
        },
    ];
    for h in headers {
        let hb = enc(&h);
        assert_eq!(hb.bit(FB + card_flag::SUCCESSOR), Some(false));
        assert_eq!(hb.bit(FB + card_flag::ADDENDUM), Some(false));
        assert!(!h.card_flags()[card_flag::SUCCESSOR]);
        assert!(!h.card_flags()[card_flag::ADDENDUM]);
        if let Some(y) = h.horizon {
            // The floor flag is the bit after the 5-bit horizon, which
            // follows the 8 card flags.
            let start = FB + 8;
            let s = hb.to_bit_string();
            assert_eq!(&s[start..start + 5], format!("{y:05b}"));
            assert_eq!(hb.bit(start + 5), Some(false));
        }
    }
}

/// Spec §3 "the flag is refused when S = 1".
#[test]
fn m4_hdr_ownwallet_s1_refused() {
    let raw = Raw {
        s_field: 0,
        own_wallet: Some((vec![], vec![])),
        ..Raw::default()
    };
    refused(&raw, Error::OwnWalletSingleSlot);
    assert_eq!(
        Header {
            own_wallet: Some(vec![]),
            ..base()
        }
        .encode(&MaskRows),
        Err(Error::OwnWalletSingleSlot)
    );
}

/// Spec §3 "the flag with every mark bit clear is refused (absent means all
/// clear)".
#[test]
fn m4_hdr_ownwallet_no_marks_refused() {
    let raw = Raw {
        s_field: 3,
        preset: Some(CLASSIC),
        own_wallet: Some((vec![false, false, false], vec![])),
        ..Raw::default()
    };
    refused(&raw, Error::OwnWalletNoMarks);
    assert_eq!(
        Header {
            slots: 4,
            table: classic(),
            own_wallet: Some(vec![OwnMark::Unmarked; 3]),
            ..base()
        }
        .encode(&MaskRows),
        Err(Error::OwnWalletNoMarks)
    );
}

/// Spec §3 "A 4-bit count (n − 1, 1 … 16 entries), then each entry as a
/// 2-bit kind".
#[test]
fn m4_hdr_bundle_count_kinds() {
    for n in [1usize, 2, 16] {
        let entries: Vec<BundleEntry> = (0..n)
            .map(|i| match i % 3 {
                0 => BundleEntry::Card {
                    set_id_prefix: i as u32,
                },
                1 => BundleEntry::Md1 {
                    policy_id_prefix: i as u32,
                },
                _ => account(AccountSeed::Held, Purpose::Bip84, i as u32),
            })
            .collect();
        let mut raw_entries: Vec<Bits> = (0..n)
            .map(|i| match i % 3 {
                0 => card_entry(i as u32),
                1 => md1_entry(i as u32),
                _ => held_entry(2, i as u32),
            })
            .collect();
        // RA (spec 5a12acd "Entry order"): the writer lists the entries in
        // ascending order of their bits.
        raw_entries.sort_by(|a, b| a.0.cmp(&b.0));
        let raw = Raw {
            bundle: Some(raw_entries),
            ..Raw::default()
        };
        pin(&with_bundle(entries), &raw);
    }
    // 17 entries do not fit the count.
    let seventeen = (0..17)
        .map(|i| BundleEntry::Card { set_id_prefix: i })
        .collect();
    assert!(matches!(
        with_bundle(seventeen).encode(&MaskRows),
        Err(Error::HeaderEncode(_))
    ));
}

/// Spec §3 kind 0: "another `mr1` card, by the first 32 bits of its set id".
#[test]
fn m4_hdr_bundle_kind0() {
    let h = with_bundle(vec![BundleEntry::Card {
        set_id_prefix: 0x3f2a_9c41,
    }]);
    let raw = Raw {
        bundle: Some(vec![card_entry(0x3f2a_9c41)]),
        ..Raw::default()
    };
    pin(&h, &raw);
    assert_eq!(card_entry(0).len(), 34);
}

/// Spec §3 kind 1: "an md1 card, by the first 32 bits of its
/// `WalletPolicyId`".
#[test]
fn m4_hdr_bundle_kind1() {
    let h = with_bundle(vec![BundleEntry::Md1 {
        policy_id_prefix: 0xdead_beef,
    }]);
    let raw = Raw {
        bundle: Some(vec![md1_entry(0xdead_beef)]),
        ..Raw::default()
    };
    pin(&h, &raw);
}

/// Spec §3 "`kind(2) | held(1) | [if held = 0: letter(4) | child(1) | [if
/// child = 1: len(1) | index(4) | child_letter(4)]] | purpose(2) |
/// account(varint)`".
#[test]
fn m4_hdr_bundle_kind2_layout() {
    // Purposes in the order BIP 44, 49, 84, 86.
    for (code, p) in [
        (0u64, Purpose::Bip44),
        (1, Purpose::Bip49),
        (2, Purpose::Bip84),
        (3, Purpose::Bip86),
    ] {
        pin(
            &with_bundle(vec![account(AccountSeed::Held, p, 7)]),
            &Raw {
                bundle: Some(vec![held_entry(code, 7)]),
                ..Raw::default()
            },
        );
    }
    assert_eq!(
        [
            Purpose::Bip44,
            Purpose::Bip49,
            Purpose::Bip84,
            Purpose::Bip86
        ]
        .map(Purpose::number),
        [44, 49, 84, 86]
    );
    // A lettered entry: seed L at BIP 84, account 3.
    pin(
        &with_bundle(vec![account(letter(11), Purpose::Bip84, 3)]),
        &Raw {
            bundle: Some(vec![letter_entry(11, 2, 3)]),
            ..Raw::default()
        },
    );
    // The hot seed's cheap wallet `A/24/0:86:0`, child letter K; a 12-word
    // child at index 15; a large account varint.
    pin(
        &with_bundle(vec![account(
            child(0, ChildLength::Words24, 0, 10),
            Purpose::Bip86,
            0,
        )]),
        &Raw {
            bundle: Some(vec![child_entry(0, true, 0, 10, 3, 0)]),
            ..Raw::default()
        },
    );
    pin(
        &with_bundle(vec![account(
            child(3, ChildLength::Words12, 15, 4),
            Purpose::Bip44,
            100_000,
        )]),
        &Raw {
            bundle: Some(vec![child_entry(3, false, 15, 4, 0, 100_000)]),
            ..Raw::default()
        },
    );
    assert_eq!(ChildLength::Words24.words(), 24);
    assert_eq!(ChildLength::Words12.words(), 12);
}

/// Spec §3 "**3** is refused (D), for a later version".
#[test]
fn m4_hdr_bundle_kind3_refused() {
    let mut e = Bits::new();
    e.push(3, 2).push(0, 32);
    let raw = Raw {
        bundle: Some(vec![card_entry(1), e]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleKind(3));
}

/// Spec §3 "a repeated entry … refused".
#[test]
fn m4_hdr_bundle_repeat_refused() {
    let cases: [(Bits, Bits); 4] = [
        (card_entry(7), card_entry(7)),
        (md1_entry(7), md1_entry(7)),
        (held_entry(2, 0), held_entry(2, 0)),
        (letter_entry(11, 2, 0), letter_entry(11, 2, 0)),
    ];
    for (a, b) in cases {
        let raw = Raw {
            bundle: Some(vec![a.clone(), card_entry(99), b]),
            ..Raw::default()
        };
        refused(&raw, Error::BundleRepeat(2));
    }
    assert_eq!(
        with_bundle(vec![
            BundleEntry::Card { set_id_prefix: 7 },
            BundleEntry::Card { set_id_prefix: 7 },
        ])
        .encode(&MaskRows),
        Err(Error::BundleRepeat(1))
    );
    // Entries that differ in any field are not repeats: the same prefix as
    // a card and as an md1, the same seed at two purposes or accounts.
    let ok = with_bundle(vec![
        BundleEntry::Card { set_id_prefix: 7 },
        BundleEntry::Md1 {
            policy_id_prefix: 7,
        },
        account(letter(2), Purpose::Bip84, 0),
        account(letter(2), Purpose::Bip86, 0),
        account(letter(2), Purpose::Bip84, 1),
        account(AccountSeed::Held, Purpose::Bip84, 0),
    ]);
    // RA (spec 5a12acd "Entry order"): the writer sorts, so the round trip
    // gives the canonical (sorted) list.
    assert_eq!(dec(&enc(&ok).to_symbols()).unwrap().header, ok.canonical());
}

/// Spec §3 "a child entry whose child letter equals its own (parent's)
/// letter" is refused (the §9 Q25 spec note).
#[test]
fn m4_hdr_bundle_child_eq_parent_refused() {
    let raw = Raw {
        bundle: Some(vec![child_entry(0, true, 1, 0, 3, 0)]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleChildLetterIsParent(0));
    let e = Error::BundleChildLetterIsParent(0).to_string();
    assert!(e.contains("child letter A"), "{e}");
    assert_eq!(
        with_bundle(vec![account(
            child(5, ChildLength::Words12, 3, 5),
            Purpose::Bip84,
            0
        )])
        .encode(&MaskRows),
        Err(Error::BundleChildLetterIsParent(5))
    );
}

/// Spec §3 "a second kind-2 entry with the child flag"; refusal vector: "a
/// card listing `A/24/1:86:0` (child letter K) and `A/12/0:84:0`".
#[test]
fn m4_hdr_bundle_two_child_entries_refused() {
    // The second child's letter is not given by the spec; any letter other
    // than A is the same refusal (M is used here and in the corpus).
    let raw = Raw {
        bundle: Some(vec![
            child_entry(0, true, 1, 10, 3, 0),
            child_entry(0, false, 0, 12, 2, 0),
        ]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleTwoChildEntries);
    assert_eq!(
        with_bundle(vec![
            account(child(0, ChildLength::Words24, 1, 10), Purpose::Bip86, 0),
            account(letter(1), Purpose::Bip84, 0),
            account(child(1, ChildLength::Words12, 0, 12), Purpose::Bip84, 0),
        ])
        .encode(&MaskRows),
        Err(Error::BundleTwoChildEntries)
    );
    // One child entry beside lettered entries of the same seed is fine.
    let ok = with_bundle(vec![
        account(child(0, ChildLength::Words24, 1, 10), Purpose::Bip86, 0),
        account(letter(0), Purpose::Bip84, 0),
    ]);
    assert!(dec(&enc(&ok).to_symbols()).is_ok());
}

/// Spec §3 "A letter the seat map does not use is **not** refused".
#[test]
fn m4_hdr_bundle_seatless_letter_ok() {
    // Seats hold B, A, C; the entries name L, and a child of P with letter O.
    let h = Header {
        bundle: Some(vec![
            account(letter(11), Purpose::Bip84, 0),
            account(child(15, ChildLength::Words24, 2, 14), Purpose::Bip86, 0),
        ]),
        ..written(&[1, 0, 2])
    };
    assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    // Under the identity flag too.
    let h = Header {
        seat_map: SeatMap::Identity,
        ..h
    };
    assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
}

/// Spec §3 "Sizes: a card entry is 34 bits, a `held` account 0 entry 9 bits,
/// a lettered one 14 … and a child one 23"; "4 + 34 + 34 + 23 = 95 bits, 19
/// symbols (one card and the hot wallet: 61 bits, 13 symbols); with a
/// lettered entry in its place …, 86 bits, 18 symbols, and 52 bits, 11
/// symbols".
#[test]
fn m4_hdr_vec_bundle_sizes() {
    let b = enc(&base()).bit_len();
    let size = |entries: Vec<BundleEntry>| enc(&with_bundle(entries)).bit_len() - b;
    let card = |p| BundleEntry::Card { set_id_prefix: p };
    let hot = account(child(0, ChildLength::Words24, 0, 10), Purpose::Bip86, 0);
    let lettered = account(letter(11), Purpose::Bip84, 0);
    let held = account(AccountSeed::Held, Purpose::Bip84, 0);
    // Entry sizes (each list size minus the 4-bit count).
    assert_eq!(size(vec![card(1)]) - 4, 34);
    assert_eq!(size(vec![held]) - 4, 9);
    assert_eq!(size(vec![lettered]) - 4, 14);
    assert_eq!(size(vec![hot]) - 4, 23);
    for (entries, bits, symbols) in [
        (vec![card(1), card(2), hot], 95usize, 19usize),
        (vec![card(1), hot], 61, 13),
        (vec![card(1), card(2), lettered], 86, 18),
        (vec![card(1), lettered], 52, 11),
    ] {
        assert_eq!(size(entries), bits);
        assert_eq!(bits.div_ceil(5), symbols);
    }
}

/// Spec §3 "**Canonical bytes (D):** a non-minimal varint".
#[test]
fn m4_hdr_nonminimal_varint_refused() {
    let short = |v, l| {
        let mut b = Bits::new();
        b.varint_short(v, l);
        b
    };
    let ext = |v, hi| {
        let mut b = Bits::new();
        b.varint_ext(v, hi);
        b
    };
    // delta_blocks: a too-long short form, an extension form for a short
    // value, an extension form with a longer high part than needed.
    for bits in [
        short(1, 2),
        short(52_560 & 0x3fff, 14),
        ext(5, 0),
        ext(52_560, 3),
        ext(1 << 20, 15),
    ] {
        let raw = Raw {
            delta_blocks: Some(bits.clone()),
            ..Raw::default()
        };
        refused(&raw, Error::NonMinimalVarint("delta_blocks"));
    }
    // A leading zero in the short form of zero-length: 0 as L = 1.
    let raw = Raw {
        rounds: Some(vec![(1, short(1, 3))]),
        convention: true,
        ..Raw::default()
    };
    refused(&raw, Error::NonMinimalVarint("round"));
    let raw = Raw {
        anchor_height: Some(ext(900_000, 7)),
        ..Raw::default()
    };
    refused(&raw, Error::NonMinimalVarint("anchor_height"));
    let mut e = Bits::new();
    e.push(2, 2).bit(true).push(2, 2).varint_short(0, 1);
    let raw = Raw {
        bundle: Some(vec![e]),
        ..Raw::default()
    };
    refused(&raw, Error::NonMinimalVarint("bundle account"));
    // The minimal forms decode.
    let raw = Raw {
        delta_blocks: Some(vbits(52_560)),
        anchor_height: Some(vbits(900_000)),
        ..Raw::default()
    };
    assert!(raw.decode().is_ok());
}

/// Spec §3 "**Canonical bytes (D):** … a non-zero padding bit" (the header's
/// pad to the symbol boundary).
#[test]
fn m4_hdr_nonzero_pad_refused() {
    let mut tested = 0;
    for m in 1..=5u8 {
        let letters: Vec<u8> = (0..m).map(|i| 15 - i).collect();
        let hb = enc(&written(&letters));
        let lh = hb.bit_len();
        for p in 0..hb.pad_bits() {
            let mut b = Bits::from_header(&hb);
            for q in 0..hb.pad_bits() {
                b.bit(q == p);
            }
            assert_eq!(b.len() % 5, 0);
            assert_eq!(
                dec(&b.symbols()),
                Err(Error::NonZeroPad),
                "Lh {lh}, bit {p}"
            );
            tested += 1;
        }
    }
    assert!(tested >= 6);
}

/// Spec §3 "(present iff its flag is set; the flag without the
/// path-convention flag is refused, D)".
#[test]
fn m4_hdr_rounds_without_convention_refused() {
    let raw = Raw {
        rounds: Some(vec![(0, vbits(1))]),
        convention: false,
        ..Raw::default()
    };
    refused(&raw, Error::RoundsWithoutConvention);
    // Refused at the flag (card flag bit 6, after the path-convention flag):
    // a card ending inside the card flags.
    let mut b = Bits::new();
    b.push(u64::from(VERSION), VB);
    b.bit(false);
    for i in 0..=card_flag::ROUNDS {
        b.bit(i == card_flag::ROUNDS);
    }
    assert_eq!(dec(&b.symbols()), Err(Error::RoundsWithoutConvention));
    assert_eq!(
        Header {
            path_convention: false,
            ..with_rounds(&[(0, 1)])
        }
        .encode(&MaskRows),
        Err(Error::RoundsWithoutConvention)
    );
    // The convention flag alone is fine.
    let raw = Raw {
        convention: true,
        ..Raw::default()
    };
    assert!(raw.decode().unwrap().header.path_convention);
}

/// Spec §3 "a 5-bit count (entries − 1), then per entry the seat (5 bits)
/// and its round as an md1 LP4-ext varint".
#[test]
fn m4_hdr_rounds_layout() {
    let h = with_rounds(&[(0, 1), (2, 3), (31, 16_777_215)]);
    let raw = Raw {
        convention: true,
        rounds: Some(vec![(0, vbits(1)), (2, vbits(3)), (31, vbits(16_777_215))]),
        ..Raw::default()
    };
    pin(&h, &raw);
    let all: Vec<(u8, u32)> = (0..32).map(|i| (i, 1)).collect();
    let h = with_rounds(&all);
    assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
}

/// Spec §3 "seats strictly ascending".
#[test]
fn m4_hdr_rounds_unsorted_refused() {
    for (seats, bad) in [
        (vec![2u64, 1], 1u8),
        (vec![1, 1], 1),
        (vec![0, 5, 5], 5),
        (vec![3, 4, 0], 0),
    ] {
        let raw = Raw {
            convention: true,
            rounds: Some(seats.iter().map(|&s| (s, vbits(1))).collect()),
            ..Raw::default()
        };
        refused(&raw, Error::RoundsUnsorted(bad));
    }
    assert_eq!(
        with_rounds(&[(4, 1), (3, 1)]).encode(&MaskRows),
        Err(Error::RoundsUnsorted(3))
    );
}

/// Spec §3 "a round of 0 (absent means 0)".
#[test]
fn m4_hdr_rounds_zero_refused() {
    let raw = Raw {
        convention: true,
        rounds: Some(vec![(1, vbits(2)), (3, vbits(0))]),
        ..Raw::default()
    };
    refused(&raw, Error::RoundZero(3));
    assert_eq!(
        with_rounds(&[(0, 0)]).encode(&MaskRows),
        Err(Error::RoundZero(0))
    );
}

/// Spec §3 "32·r + i ≥ 2²⁹, so r is at most 16,777,215" (V: 16,777,216).
#[test]
fn m4_hdr_rounds_overflow_refused() {
    for (seat, round) in [(0u8, 16_777_216u32), (5, 16_777_216), (0, (1 << 29) - 1)] {
        let raw = Raw {
            convention: true,
            rounds: Some(vec![(u64::from(seat), vbits(round))]),
            ..Raw::default()
        };
        refused(&raw, Error::RoundOverflow { seat, round });
        assert_eq!(
            with_rounds(&[(seat, round)]).encode(&MaskRows),
            Err(Error::RoundOverflow { seat, round })
        );
    }
    // The largest round fits at every seat: 32·16,777,215 + 31 = 2²⁹ − 1.
    for seat in [0u8, 1, 31] {
        let h = with_rounds(&[(seat, 16_777_215)]);
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
}

/// Spec §3 "One seat at round 1 costs 15 bits; moving a three-seat set to
/// round 1 costs 35".
#[test]
fn m4_hdr_vec_rounds_sizes() {
    let conv = enc(&Header {
        path_convention: true,
        ..base()
    })
    .bit_len();
    assert_eq!(enc(&with_rounds(&[(1, 1)])).bit_len() - conv, 15);
    assert_eq!(
        enc(&with_rounds(&[(0, 1), (1, 1), (2, 1)])).bit_len() - conv,
        35
    );
}

/// Spec §3 "A decoder refuses an unknown `mr` version", before any flag.
#[test]
fn m4_hdr_unknown_version_refused() {
    let mut refused_count = 0;
    for v in 0u64..(1 << VB) {
        if v == u64::from(VERSION) {
            continue;
        }
        // The successor flag set too: the version is refused first.
        let raw = Raw {
            version: v,
            successor: true,
            ..Raw::default()
        };
        refused(&raw, Error::UnknownVersion(v));
        // A card that is only the version field.
        let mut b = Bits::new();
        b.push(v, VB);
        assert_eq!(dec(&b.symbols_pad(true)), Err(Error::UnknownVersion(v)));
        refused_count += 1;
    }
    assert_eq!(refused_count, (1 << VB) - 1);
}

/// Spec §4 "A delta of zero" is refused (D).
#[test]
fn m4_hdr_delta_zero_refused() {
    refused(
        &Raw {
            delta_blocks: Some(vbits(0)),
            ..Raw::default()
        },
        Error::DeltaZero("height"),
    );
    refused(
        &Raw {
            delta_seconds: Some(0),
            ..Raw::default()
        },
        Error::DeltaZero("time"),
    );
    assert_eq!(
        Header {
            axis: axis(Some(0), None, None, None),
            ..base()
        }
        .encode(&MaskRows),
        Err(Error::DeltaZero("height"))
    );
    assert_eq!(
        Header {
            axis: axis(None, Some(0), None, None),
            ..base()
        }
        .encode(&MaskRows),
        Err(Error::DeltaZero("time"))
    );
}

/// Spec §4 "`anchor_height` must be at least 1 and below 500,000,000"
/// (and the V: "a time anchor of 100 would otherwise decode").
#[test]
fn m4_hdr_anchor_height_range_refused() {
    for a in [0u32, 500_000_000, 500_000_001, (1 << 29) - 1] {
        refused(
            &Raw {
                delta_blocks: Some(vbits(52_560)),
                anchor_height: Some(vbits(a)),
                ..Raw::default()
            },
            Error::AnchorHeightRange(a),
        );
        assert_eq!(
            Header {
                axis: axis(Some(52_560), None, Some(a), None),
                ..base()
            }
            .encode(&MaskRows),
            Err(Error::AnchorHeightRange(a))
        );
    }
    refused(
        &Raw {
            delta_seconds: Some(31_536_000),
            anchor_time: Some(100),
            ..Raw::default()
        },
        Error::AnchorTimeRange(100),
    );
}

/// Spec §4 "More than 32 slots" (D): the 5-bit S − 1 field holds at most 32,
/// and the writer refuses more.
#[test]
fn m4_hdr_slots_gt32_refused() {
    for s in [0u8, 33, 255] {
        assert_eq!(
            Header { slots: s, ..base() }.encode(&MaskRows),
            Err(Error::SlotCount(usize::from(s)))
        );
    }
    for v in 0u64..32 {
        let d = Raw {
            s_field: v,
            preset: Some(CLASSIC),
            ..Raw::default()
        }
        .decode()
        .unwrap();
        assert!(d.header.slots <= 32);
        assert_eq!(u64::from(d.header.slots), v + 1);
    }
}

/// Spec §5c "one entry per stored `@i`, so m entries with m ≤ 32", each a
/// 4-bit letter.
#[test]
fn m4_hdr_seatmap_letters() {
    for m in [1usize, 2, 16, 17, 31, 32] {
        let letters: Vec<u8> = (0..m).map(|i| ((i * 7 + 3) % 16) as u8).collect();
        let h = written(&letters);
        let raw = Raw {
            seat_map: Some(letters.iter().map(|&l| u64::from(l)).collect()),
            ..Raw::default()
        };
        pin(&h, &raw);
    }
    // 33 seats do not fit m; a letter above 15 does not fit 4 bits.
    assert!(matches!(
        written(&[1; 33]).encode(&MaskRows),
        Err(Error::HeaderEncode(_))
    ));
    assert!(matches!(
        written(&[16]).encode(&MaskRows),
        Err(Error::HeaderEncode(_))
    ));
    assert!(matches!(
        written(&[]).encode(&MaskRows),
        Err(Error::HeaderEncode(_))
    ));
}

/// Spec §5c "It may use all **16 distinct letters** …; every 4-bit map meets
/// it, so no decode rule is needed", and "Any 4-bit values are canonical".
#[test]
fn m4_hdr_seatmap_any_values() {
    // Every two-seat map but the identity decodes and re-encodes to itself.
    let mut ok = 0;
    for a in 0u64..16 {
        for b in 0u64..16 {
            let raw = Raw {
                seat_map: Some(vec![a, b]),
                ..Raw::default()
            };
            if (a, b) == (0, 1) {
                refused(&raw, Error::WrittenIdentityMap);
                continue;
            }
            let d = raw.decode().unwrap();
            assert_eq!(d.header.seat_map, SeatMap::Written(vec![a as u8, b as u8]));
            assert_eq!(enc(&d.header).to_bit_string(), raw.bits().to_bit_string());
            ok += 1;
        }
    }
    assert_eq!(ok, 255);
    // Repeated, unsorted, sparse, all sixteen letters.
    for letters in [
        vec![15u8, 3, 3],
        vec![7; 10],
        (0..16).rev().collect::<Vec<u8>>(),
        (0..32).map(|i| (i % 16) as u8).collect(),
    ] {
        let h = written(&letters);
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
}

/// Spec §5c "**Identity map** …: `create` and `upgrade` set the header's
/// **seat-letter flag** and the card omits m and the map".
#[test]
fn m4_hdr_writer_identity_flag() {
    for m in 1..=16u8 {
        let id: Vec<u8> = (0..m).collect();
        assert_eq!(SeatMap::from_letters(id.clone()), SeatMap::Identity);
        // A header handed the identity written out is written with the flag.
        let h = written(&id);
        let hb = enc(&h);
        assert_eq!(hb, enc(&base()));
        assert_eq!(hb.bit(FB + card_flag::SEAT_LETTER), Some(true));
        assert_eq!(
            dec(&hb.to_symbols()).unwrap().header.seat_map,
            SeatMap::Identity
        );
        assert_eq!(h.canonical().seat_map, SeatMap::Identity);
    }
    assert_eq!(
        SeatMap::from_letters(vec![0, 2, 1, 3]),
        SeatMap::Written(vec![0, 2, 1, 3])
    );
    assert_eq!(SeatMap::from_letters(vec![1]), SeatMap::Written(vec![1]));
    // Seventeen seats are never the identity.
    let seventeen: Vec<u8> = (0..17).map(|i| (i % 16) as u8).collect();
    assert!(matches!(
        SeatMap::from_letters(seventeen),
        SeatMap::Written(_)
    ));
}

// ---- beyond the TRACE rows ---------------------------------------------------

/// A rows-form header without a row codec is refused, never misread.
#[test]
fn m4_hdr_rows_form_needs_codec() {
    let h = Header {
        units: 2,
        slots: 2,
        table: SlotTable::Rows(vec![Row(vec![Op::Off, Op::Keep])]),
        ..base()
    };
    assert_eq!(h.encode(&PresetOnly), Err(Error::RowCodecMissing));
    let syms = enc(&h).to_symbols();
    assert_eq!(
        header::decode(&syms, &PresetOnly),
        Err(Error::RowCodecMissing)
    );
    // The preset form needs none.
    assert!(header::decode(&enc(&base()).to_symbols(), &PresetOnly).is_ok());
}

/// Preset ids beyond the two presets are refused (spec §5b: `none` and
/// `classic`).
#[test]
fn m4_hdr_unknown_preset_refused() {
    for id in header::PRESET_COUNT as u64..(1 << mr_codec::layout::PRESET_ID_BITS) {
        refused(
            &Raw {
                preset: Some(id),
                ..Raw::default()
            },
            Error::UnknownPreset(id as u8),
        );
    }
    for id in 0..header::PRESET_COUNT {
        let h = Header {
            table: SlotTable::Preset(id),
            ..base()
        };
        assert_eq!(dec(&enc(&h).to_symbols()).unwrap().header, h);
    }
}

/// A symbol above 31 is refused, and truncation inside any field is a
/// refusal naming the field.
#[test]
fn m4_hdr_symbols_and_truncation() {
    assert_eq!(dec(&[0, 32]), Err(Error::SymbolOutOfRange(32)));
    assert!(matches!(dec(&[]), Err(Error::HeaderTruncated("version"))));
    let h = Header {
        axis: axis(
            Some(52_560),
            Some(31_536_000),
            Some(900_000),
            Some(1_800_000_000),
        ),
        horizon: Some(20),
        slots: 3,
        table: classic(),
        own_wallet: Some(vec![
            OwnMark::Marked { open_consent: true },
            OwnMark::Unmarked,
        ]),
        bundle: Some(vec![account(
            child(0, ChildLength::Words24, 0, 10),
            Purpose::Bip86,
            0,
        )]),
        path_convention: true,
        rounds: Some(vec![SeatRound { seat: 2, round: 3 }]),
        ..written(&[2, 2, 5])
    };
    let full = Bits::from_header(&enc(&h));
    assert_eq!(dec(&full.symbols()).unwrap().header, h);
    // Every proper prefix, zero-padded to whole symbols, is refused (the
    // zero fill may trip a field's own rule before the end is reached).
    let mut truncated = 0;
    for cut in 0..full.len() {
        let prefix = Bits(full.0[..cut].to_vec());
        let syms = prefix.symbols();
        if syms.len() * 5 >= full.len() {
            continue; // the zero pad completes the header
        }
        let r = dec(&syms);
        assert!(r.is_err(), "cut at {cut} decoded: {r:?}");
        if matches!(r, Err(Error::HeaderTruncated(_))) {
            truncated += 1;
        }
    }
    assert!(truncated >= 10, "{truncated}");
}

/// The M4 corpus family: every vector decodes as its name says, carries the
/// spec's sizes, traces only to M4 rows and carries no tag (the version
/// field is normative since spec PR 28 closed §9 Q1; the preset ids are
/// ruled, RB).
/// The version-7 vector is a whole card, whose sizes are M6's.
#[test]
fn m4_hdr_corpus_family() {
    use mr_codec::corpus_m4::{provisional, vector_json, vectors};
    let vs = vectors();
    assert!(vs.len() >= 19);
    for v in &vs {
        let j = vector_json(v).unwrap();
        let refused = v.name.ends_with("_refused");
        assert_eq!(j["decode"]["ok"], !refused, "{}: {}", v.name, j["decode"]);
        // M4's rows, and W-14 stage 1's header rows (`w14s1_hdr_`).
        assert!(
            v.trace_rows
                .iter()
                .all(|r| r.starts_with("m4_hdr_") || r.starts_with("w14s1_hdr_")),
            "{}",
            v.name
        );
        // Spec PR 28 (§9 Q1 closed): the version field is normative.
        assert!(provisional(v).is_empty());
        if j.get("card").is_some() {
            continue;
        }
        // The symbols are the header bits, zero-padded.
        let lh = j["lh"].as_u64().unwrap() as usize;
        assert_eq!(j["symbols"].as_str().unwrap().len(), lh.div_ceil(5));
    }
    let get = |n: &str| vector_json(vs.iter().find(|v| v.name == n).unwrap()).unwrap();
    for (n, bits, syms) in [
        ("m4_hdr_vec_bundle_two_cards_hot", 95, 19),
        ("m4_hdr_vec_bundle_one_card_hot", 61, 13),
        ("m4_hdr_vec_bundle_two_cards_lettered", 86, 18),
        ("m4_hdr_vec_bundle_one_card_lettered", 52, 11),
    ] {
        let j = get(n);
        assert_eq!(j["bundle_list_bits"], bits, "{n}");
        assert_eq!(j["bundle_list_symbols"], syms, "{n}");
    }
    assert_eq!(get("m4_hdr_vec_rounds_one_seat")["rounds_field_bits"], 15);
    assert_eq!(
        get("m4_hdr_vec_rounds_three_seats")["rounds_field_bits"],
        35
    );
    let lh = |n: &str| get(n)["lh"].as_u64().unwrap();
    assert_eq!(
        lh("m4_hdr_vec_seatflag_written_acbd") - lh("m4_hdr_vec_seatflag_identity_abcd"),
        21
    );
    assert_eq!(
        lh("m4_hdr_vec_written_identity_refused") - lh("m4_hdr_vec_seatflag_identity_abcd"),
        21
    );
    // W-14 stage 1: the floor-flag vector is the horizon-52 vector, and
    // the high bit's two other vectors decode.
    assert!(!vs.iter().any(|v| v.name == "m4_hdr_vec_floor_flag_refused"));
    for (n, y) in [
        ("m4_hdr_vec_horizon_52_high_bit", 52),
        ("m4_hdr_vec_horizon_42_high_bit", 42),
        ("m4_hdr_vec_horizon_63", 63),
    ] {
        assert_eq!(get(n)["decode"]["header"]["horizon"], y, "{n}");
    }
    assert_eq!(
        get("m4_hdr_vec_successor_flag_refused")["decode"]["refusal"],
        "malformed: a successor card without the path convention"
    );
}

/// Two identical child entries are refused as a repeat, which is checked
/// before the one-child rule (errata E9; M4 review m-2).
#[test]
fn m4_hdr_bundle_identical_children_repeat_first() {
    let raw = Raw {
        bundle: Some(vec![
            child_entry(0, true, 1, 10, 3, 0),
            child_entry(0, true, 1, 10, 3, 0),
        ]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleRepeat(1));
    let e = account(child(0, ChildLength::Words24, 1, 10), Purpose::Bip86, 0);
    assert_eq!(
        with_bundle(vec![e, e]).encode(&MaskRows),
        Err(Error::BundleRepeat(1))
    );
    // Two child entries that differ: the one-child rule.
    let raw = Raw {
        bundle: Some(vec![
            child_entry(0, true, 1, 10, 3, 0),
            child_entry(0, true, 1, 10, 3, 1),
        ]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleTwoChildEntries);
}

/// Every refusal the M4 header decoder owns has at least one committed
/// refusal vector (M4 review m-4): the vector's symbols decode to that
/// refusal. `SymbolOutOfRange` cannot be written in the codex32 alphabet
/// and `RowCodecMissing` is the rows form's (M5), so neither has one.
#[test]
fn m4_hdr_corpus_refusal_kinds() {
    use mr_codec::codex32::ALPHABET;
    use mr_codec::corpus_m4::{vector_json, vectors};
    use std::mem::discriminant;
    let required = [
        Error::UnknownVersion(0),
        Error::HeaderTruncated(""),
        Error::NonMinimalVarint(""),
        Error::NonZeroPad,
        Error::AnchorHeightRange(0),
        Error::AnchorTimeRange(0),
        Error::HorizonTooSmall(0),
        Error::UnitCountField(0),
        Error::UnknownPreset(0),
        Error::OwnWalletSingleSlot,
        Error::OwnWalletNoMarks,
        Error::WrittenIdentityMap,
        Error::BundleKind(0),
        Error::BundleRepeat(0),
        Error::BundleChildLetterIsParent(0),
        Error::BundleTwoChildEntries,
        Error::BundleOrder(0),
        Error::RoundsWithoutConvention,
        Error::RoundsUnsorted(0),
        Error::RoundZero(0),
        Error::RoundOverflow { seat: 0, round: 0 },
        Error::DeltaZero(""),
    ];
    let mut covered = Vec::new();
    let mut flags = Vec::new();
    for v in vectors() {
        let j = vector_json(&v).unwrap();
        // The version-7 card is read by the card decoder, in its form
        // (m4_hdr_vec_version7_single_refused).
        if j.get("card").is_some() {
            continue;
        }
        let syms: Vec<u8> = j["symbols"]
            .as_str()
            .unwrap()
            .chars()
            .map(|c| ALPHABET.find(c).unwrap() as u8)
            .collect();
        match header::decode(&syms, &PresetOnly) {
            Ok(_) => assert!(!v.name.ends_with("_refused"), "{}", v.name),
            Err(e) => {
                assert!(v.name.ends_with("_refused"), "{}: {e}", v.name);
                assert_eq!(j["decode"]["refusal"], e.to_string(), "{}", v.name);
                if let Error::ReservedFlag(f) = e {
                    flags.push(f);
                }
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
    // W-14 stage 1: no reserved flag is left for the decoder to refuse (the
    // floor flag is the horizon's high bit).
    assert!(flags.is_empty(), "{flags:?}");
}

// ---- RA re-anchor to spec 5a12acd (plan §3 RA stage A) ---------------------

/// Every md1 LP4-ext encoding of a sample of values, minimal or not: short
/// forms of every length 0 … 14 that hold the value, and extension forms of
/// every high length 0 … 15 that hold it.
fn every_varint_encoding(values: &[u32]) -> Vec<(u32, Bits)> {
    let mut out = Vec::new();
    for &v in values {
        let needed = 32 - v.leading_zeros() as usize;
        for l in needed..=14 {
            let mut b = Bits::new();
            b.varint_short(v, l);
            out.push((v, b));
        }
        let high_needed = needed.saturating_sub(14);
        for hi in high_needed..=15 {
            let mut b = Bits::new();
            b.varint_ext(v, hi);
            out.push((v, b));
        }
    }
    out
}

/// md-codec's own `write_varint(value)` bits.
fn write_varint_bits(v: u32) -> String {
    let mut w = md_codec::bitstream::BitWriter::new();
    md_codec::varint::write_varint(&mut w, v).unwrap();
    let n = w.bit_len();
    let bytes = w.into_bytes();
    (0..n)
        .map(|i| {
            if (bytes[i / 8] >> (7 - i % 8)) & 1 == 1 {
                '1'
            } else {
                '0'
            }
        })
        .collect()
}

/// A 16-unit header's U field decodes; U = 0 and U = 17 are refused as U is
/// read, before the S field or any row (spec §3 "written as its value, not
/// U − 1"; stress-2 ENC M3).
#[test]
fn m4_hdr_vec_u_raw_16_0_17() {
    use mr_codec::corpus_m4::{vector_json, vectors};
    let vs = vectors();
    let get = |n: &str| {
        let v = vs
            .iter()
            .find(|v| v.name == n)
            .unwrap_or_else(|| panic!("no vector {n}"));
        assert!(
            v.trace_rows.contains(&"m4_hdr_vec_u_raw_16_0_17"),
            "{n} traces to the row"
        );
        vector_json(v).unwrap()
    };
    let j16 = get("m4_hdr_vec_u_raw_16");
    assert_eq!(j16["decode"]["ok"], true);
    assert_eq!(j16["decode"]["header"]["units"], 16);
    let bits = j16["header_bits"].as_str().unwrap().to_owned();
    // U is shape block 0's field (f), after the 8 card flags and the 6
    // shape flags.
    assert_eq!(&bits[FB + 14..FB + 19], "10000", "U written as its value");
    for (n, u) in [
        ("m4_hdr_vec_u_raw_0_refused", 0u8),
        ("m4_hdr_vec_u_raw_17_refused", 17),
    ] {
        let j = get(n);
        assert_eq!(
            j["decode"]["refusal"],
            Error::UnitCountField(u).to_string(),
            "{n}"
        );
        let bits = j["header_bits"].as_str().unwrap();
        assert_eq!(
            u8::from_str_radix(&bits[FB + 14..FB + 19], 2).unwrap(),
            u,
            "{n}: the raw field is the value"
        );
    }
    // Refused as U is read: the S field and the table are never reached (a
    // U = 0 header cut right after the U field still names U).
    for u in [0u64, 17] {
        let mut b = Bits::new();
        b.push(u64::from(VERSION), VB);
        b.bit(false);
        for i in 0..8 {
            b.bit(i == card_flag::SEAT_LETTER);
        }
        for i in 0..6 {
            b.bit(i == shape_flag::PRESET);
        }
        b.push(u, 5);
        assert_eq!(dec(&b.symbols()), Err(Error::UnitCountField(u as u8)));
    }
    // U is normative now: no longer in the provisional registry.
    assert!(
        !mr_codec::layout::PROVISIONAL
            .iter()
            .any(|p| p.name.contains("U_ENCODING")),
        "U's encoding is normative (spec 5a12acd)"
    );
}

/// The header's own decode rules apply as each field is read, in header
/// order: a card breaking two refuses at the earlier field; a truncated card
/// is refused naming the field it ends in (spec §3, E8 folded).
#[test]
fn m4_hdr_rules_in_field_order() {
    // A horizon of 10 and delta_blocks = 0: the horizon, read first (spec §3
    // *Shapes*: the horizon field follows the card flags, before shape
    // block 0's fields).
    let raw = Raw {
        delta_blocks: Some(vbits(0)),
        horizon: Some((10, false)),
        ..Raw::default()
    };
    refused(&raw, Error::HorizonTooSmall(10));
    // delta_blocks = 0 and U = 0: the delta.
    let raw = Raw {
        delta_blocks: Some(vbits(0)),
        u_field: 0,
        ..Raw::default()
    };
    refused(&raw, Error::DeltaZero("height"));
    // U = 17 and an own-wallet field with S = 1: U.
    let raw = Raw {
        u_field: 17,
        own_wallet: Some((vec![], vec![])),
        ..Raw::default()
    };
    refused(&raw, Error::UnitCountField(17));
    // The own-wallet flag with S = 1 and a written identity map: own-wallet.
    let raw = Raw {
        own_wallet: Some((vec![], vec![])),
        seat_map: Some(vec![0, 1]),
        ..Raw::default()
    };
    refused(&raw, Error::OwnWalletSingleSlot);
    // A written identity map and a kind-3 bundle entry: the map.
    let mut k3 = Bits::new();
    k3.push(3, 2).push(0, 32);
    let raw = Raw {
        seat_map: Some(vec![0, 1]),
        bundle: Some(vec![k3.clone()]),
        ..Raw::default()
    };
    refused(&raw, Error::WrittenIdentityMap);
    // A kind-3 entry and a round of 0: the bundle list.
    let raw = Raw {
        bundle: Some(vec![k3]),
        convention: true,
        rounds: Some(vec![(1, vbits(0))]),
        ..Raw::default()
    };
    refused(&raw, Error::BundleKind(3));
    // A truncated card names the field it ends in.
    let full = Raw {
        delta_blocks: Some(vbits(52_560)),
        anchor_height: Some(vbits(900_000)),
        horizon: Some((20, false)),
        seat_map: Some(vec![1, 0]),
        bundle: Some(vec![card_entry(7)]),
        convention: true,
        rounds: Some(vec![(1, vbits(2))]),
        ..Raw::default()
    };
    let bits = full.bits();
    let mut named = std::collections::BTreeSet::new();
    for cut in 0..bits.len() {
        // A cut on a symbol boundary: no zero fill past the cut.
        if cut % 5 == 0 {
            let prefix = Bits(bits.0[..cut].to_vec());
            if let Err(Error::HeaderTruncated(f)) = dec(&prefix.symbols()) {
                named.insert(f);
            }
        }
    }
    for f in [
        "version",
        "flags",
        "delta_blocks",
        "anchor_height",
        "horizon",
    ] {
        assert!(named.contains(f), "a cut inside {f} names it: {named:?}");
    }
}

/// Bundle entries are in strictly ascending order of their encoded bits; a
/// list out of order is refused once every entry is read and its per-entry
/// rules have run, before the rounds field (spec §3 "Entry order (D)",
/// errata E30).
#[test]
fn m4_hdr_bundle_entries_ascending_refused() {
    // The spec's vector: `--hot-child A:24 --bundle-account A:84:0
    // --bundle-card X`: kind 0 for X, then A:84:0, then the child entry. The
    // other five orders are refused.
    let x = card_entry(0x3f2a_9c41);
    let a84 = letter_entry(0, 2, 0);
    let hot = child_entry(0, true, 0, 10, 3, 0);
    let sorted = vec![x.clone(), a84.clone(), hot.clone()];
    assert!(
        Raw {
            bundle: Some(sorted.clone()),
            ..Raw::default()
        }
        .decode()
        .is_ok()
    );
    let perms: [[usize; 3]; 5] = [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for p in perms {
        let entries: Vec<Bits> = p.iter().map(|&i| sorted[i].clone()).collect();
        let first_bad = (1..3).find(|&k| p[k] < p[k - 1]).unwrap();
        refused(
            &Raw {
                bundle: Some(entries),
                ..Raw::default()
            },
            Error::BundleOrder(first_bad),
        );
    }
    // Checked once the list is read: a repeat later in an out-of-order list
    // refuses as a repeat, and a kind-3 entry as kind 3.
    refused(
        &Raw {
            bundle: Some(vec![card_entry(99), card_entry(7), card_entry(99)]),
            ..Raw::default()
        },
        Error::BundleRepeat(2),
    );
    let mut k3 = Bits::new();
    k3.push(3, 2).push(0, 32);
    refused(
        &Raw {
            bundle: Some(vec![card_entry(99), card_entry(7), k3]),
            ..Raw::default()
        },
        Error::BundleKind(3),
    );
    // Before the rounds field: an out-of-order list and unsorted rounds.
    refused(
        &Raw {
            bundle: Some(vec![card_entry(99), card_entry(7)]),
            convention: true,
            rounds: Some(vec![(2, vbits(1)), (1, vbits(1))]),
            ..Raw::default()
        },
        Error::BundleOrder(1),
    );
    // By kind first: an md1 entry before a card entry is refused whatever
    // their prefixes.
    refused(
        &Raw {
            bundle: Some(vec![md1_entry(0), card_entry(u32::MAX)]),
            ..Raw::default()
        },
        Error::BundleOrder(1),
    );
    let e = Error::BundleOrder(1).to_string();
    assert!(e.contains("ascending"), "{e}");
    // The committed refusal vector (built by swapping two entries of a sorted
    // encoding).
    let j = mr_codec::corpus_m4::vectors()
        .into_iter()
        .find(|v| v.name == "m4_hdr_vec_bundle_order_refused")
        .map(|v| mr_codec::corpus_m4::vector_json(&v).unwrap())
        .expect("the order refusal vector");
    assert_eq!(j["decode"]["refusal"], Error::BundleOrder(1).to_string());
}

/// The header writer sorts the bundle list by encoded bits whatever order it
/// is given, so equal inputs give equal bytes and digest (spec §3).
#[test]
fn m4_hdr_bundle_entries_written_sorted() {
    let x = BundleEntry::Card {
        set_id_prefix: 0x3f2a_9c41,
    };
    let a84 = account(letter(0), Purpose::Bip84, 0);
    let hot = account(child(0, ChildLength::Words24, 0, 10), Purpose::Bip86, 0);
    let want = Raw {
        bundle: Some(vec![
            card_entry(0x3f2a_9c41),
            letter_entry(0, 2, 0),
            child_entry(0, true, 0, 10, 3, 0),
        ]),
        ..Raw::default()
    }
    .bits()
    .to_bit_string();
    let orders = [
        [x, a84, hot],
        [x, hot, a84],
        [a84, x, hot],
        [a84, hot, x],
        [hot, x, a84],
        [hot, a84, x],
    ];
    for o in orders {
        let h = with_bundle(o.to_vec());
        assert_eq!(enc(&h).to_bit_string(), want, "{o:?}");
        let d = dec(&enc(&h).to_symbols()).unwrap();
        assert_eq!(d.header.bundle, Some(vec![x, a84, hot]));
        assert_eq!(d.header, h.canonical(), "canonical() sorts the list");
    }
    // Held after lettered (the held bit), purpose then account within a seed,
    // md1 after card: the writer's order is the bits'.
    let mixed = vec![
        account(AccountSeed::Held, Purpose::Bip84, 0),
        account(letter(2), Purpose::Bip86, 0),
        account(letter(2), Purpose::Bip84, 1),
        account(letter(2), Purpose::Bip84, 0),
        BundleEntry::Md1 {
            policy_id_prefix: 7,
        },
        BundleEntry::Card { set_id_prefix: 7 },
    ];
    let d = dec(&enc(&with_bundle(mixed.clone())).to_symbols()).unwrap();
    let mut rev = mixed.clone();
    rev.reverse();
    assert_eq!(d.header.bundle, Some(rev));
}

/// Every bundle-list refusal vector still refuses for its own reason (spec
/// §3: "So each refusal vector above refuses for its own reason"): the
/// header's per-entry rules run before the order check, so their vectors
/// refuse for their own reason even out of order; the two card-level rules
/// (a self-reference, a child letter on two seats) run at §4's step (3),
/// and their vectors are in order (errata E30).
#[test]
fn m4_hdr_vec_bundle_refusals_keep_reason() {
    use mr_codec::corpus_m4::{vector_json, vectors};
    let vs = vectors();
    let refusal = |n: &str| {
        vector_json(vs.iter().find(|v| v.name == n).unwrap()).unwrap()["decode"]["refusal"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        refusal("m4_hdr_vec_bundle_repeat_refused"),
        Error::BundleRepeat(1).to_string()
    );
    assert_eq!(
        refusal("m4_hdr_vec_bundle_two_children_refused"),
        Error::BundleTwoChildEntries.to_string()
    );
    assert_eq!(
        refusal("m4_hdr_vec_bundle_child_eq_parent_refused"),
        Error::BundleChildLetterIsParent(0).to_string()
    );
    assert_eq!(
        refusal("m4_hdr_vec_bundle_kind3_refused"),
        Error::BundleKind(3).to_string()
    );
    // Out of order, each still refuses for its own reason.
    let k3 = {
        let mut b = Bits::new();
        b.push(3, 2).push(0, 32);
        b
    };
    for (entries, want) in [
        (
            vec![card_entry(9), card_entry(7), card_entry(9)],
            Error::BundleRepeat(2),
        ),
        (
            vec![
                child_entry(0, true, 1, 10, 3, 0),
                child_entry(0, false, 0, 12, 2, 0),
            ],
            Error::BundleTwoChildEntries,
        ),
        // RA whole-diff m-5: the child entry first, so this case is out of
        // order (a card entry, kind 0, sorts before a child entry).
        (
            vec![child_entry(0, true, 1, 0, 3, 0), card_entry(9)],
            Error::BundleChildLetterIsParent(0),
        ),
        (vec![md1_entry(9), card_entry(7), k3], Error::BundleKind(3)),
    ] {
        refused(
            &Raw {
                bundle: Some(entries),
                ..Raw::default()
            },
            want,
        );
    }
    // The card-level vectors: in order, so they refuse for their own reason.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    for (n, key, reason) in [
        (
            "m7_id_vec_bundle_self_ref_refused",
            "main",
            "names this card's own set id",
        ),
        (
            "m6_pay_vec_bundle_child_two_seats_refused",
            "main",
            "is the letter of two seats",
        ),
    ] {
        let j: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{n}.json"))).unwrap())
                .unwrap();
        let r = j["decode"][key]["refusal"].as_str().unwrap();
        assert!(r.contains(reason), "{n}: {r}");
        let card = j["card"].as_str().unwrap();
        let syms = mr_codec::codex32::unwrap(card).unwrap();
        let hd = header::decode(&syms, &mr_codec::rows::CardRows).unwrap();
        assert!(hd.header.bundle.is_some(), "{n}");
    }
}

/// A header varint is minimal exactly when its bits equal md-codec's
/// `write_varint(value)`, for every header varint: the heights, the rounds
/// and the bundle-list account numbers (spec §3 "Canonical bytes (D)").
#[test]
fn m4_hdr_varint_equals_write_varint() {
    let values = [
        1u32,
        2,
        7,
        144,
        16_383,
        16_384,
        52_560,
        900_000,
        (1 << 24) - 1,
        (1 << 29) - 1,
    ];
    let mut checked = 0;
    for (v, bits) in every_varint_encoding(&values) {
        let minimal = bits.to_bit_string() == write_varint_bits(v);
        // delta_blocks.
        let r = Raw {
            delta_blocks: Some(bits.clone()),
            ..Raw::default()
        }
        .decode();
        assert_eq!(
            r.is_ok(),
            minimal,
            "delta_blocks {v} {}",
            bits.to_bit_string()
        );
        if !minimal {
            assert_eq!(r, Err(Error::NonMinimalVarint("delta_blocks")));
        }
        // anchor_height (in range).
        if v < 500_000_000 {
            let r = Raw {
                delta_blocks: Some(vbits(144)),
                anchor_height: Some(bits.clone()),
                ..Raw::default()
            }
            .decode();
            assert_eq!(r.is_ok(), minimal, "anchor_height {v}");
        }
        // A round (32·r + i < 2^29).
        if v < (1 << 24) {
            let r = Raw {
                convention: true,
                rounds: Some(vec![(1, bits.clone())]),
                ..Raw::default()
            }
            .decode();
            assert_eq!(r.is_ok(), minimal, "round {v}");
        }
        // A bundle account number.
        let mut e = Bits::new();
        e.push(2, 2).bit(true).push(2, 2).extend(&bits);
        let r = Raw {
            bundle: Some(vec![e]),
            ..Raw::default()
        }
        .decode();
        assert_eq!(r.is_ok(), minimal, "bundle account {v}");
        checked += 1;
    }
    assert!(checked > 150, "{checked}");
    // Zero, where a field admits it (an account): only the empty short form.
    for (v, bits) in every_varint_encoding(&[0]) {
        let mut e = Bits::new();
        e.push(2, 2).bit(true).push(2, 2).extend(&bits);
        let r = Raw {
            bundle: Some(vec![e]),
            ..Raw::default()
        }
        .decode();
        assert_eq!(
            r.is_ok(),
            bits.to_bit_string() == write_varint_bits(v),
            "{}",
            bits.to_bit_string()
        );
    }
}

// ---- RB re-anchor to spec e69c7f1 (plan §3 RB stage B) ---------------------

/// The version rule (spec_versioning 2 and 4): the 5-bit version is the first
/// symbol of every `mr1` string and is read before any flag; a number this
/// release does not read is refused as a version, the all-ones 31 among them.
/// (The former reserved card version 7 is an ordinary unread number.)
#[test]
fn m4_hdr_version_all_ones_reserved() {
    assert_eq!(VB, 5, "the version is one codex32 symbol");
    // The writer writes version 1 and the chunk flag 0.
    let hb = enc(&base());
    assert_eq!(&hb.to_bit_string()[..VB + 1], "000010");
    // The version comes first: another flag set changes nothing.
    let raw = Raw {
        version: 7,
        successor: true,
        ..Raw::default()
    };
    assert_eq!(
        header::decode(&raw.symbols(), &MaskRows).unwrap_err(),
        Error::UnknownVersion(7)
    );
    // Every other version is unknown.
    for v in (0u64..32).filter(|&v| v != u64::from(VERSION)) {
        let syms = Raw {
            version: v,
            ..Raw::default()
        }
        .symbols();
        assert_eq!(
            header::decode(&syms, &MaskRows).unwrap_err(),
            Error::UnknownVersion(v)
        );
    }
}

/// A single string whose version is 7 is refused as the version is read,
/// through `card::decode_string` and `chunked::decode_strings`; a lone chunk
/// (version 1, chunk flag set) given alone to the single-card read is refused
/// as a lone chunk, and `decode_strings` names its index and count.
#[test]
fn m4_hdr_vec_version7_single_refused() {
    use mr_codec::Network;
    use mr_codec::corpus_m4::{provisional, vector_json, vectors};
    const T: Network = Network::Testnet;
    let vs = vectors();
    let v = vs
        .iter()
        .find(|v| v.name == "m4_hdr_vec_version7_single_refused")
        .expect("the version-7 single-string vector");
    assert!(v.trace_rows.contains(&"m4_hdr_vec_version7_single_refused"));
    // Spec PR 28 (§9 Q1 closed): no tag.
    assert!(provisional(v).is_empty());
    let j = vector_json(v).unwrap();
    let card = j["card"].as_str().unwrap();
    // Its first symbol is 7 and nothing else is wrong with it: the same
    // string with version 1 decodes.
    let syms = mr_codec::codex32::unwrap(card).unwrap();
    assert_eq!(syms[0], 7);
    let mut fixed = syms.clone();
    fixed[0] = VERSION;
    let good = mr_codec::codex32::wrap(&fixed).unwrap();
    assert!(mr_codec::card::decode_string(&good, T).is_ok());
    let want = Error::UnknownVersion(7);
    assert_eq!(mr_codec::card::decode_string(card, T).unwrap_err(), want);
    assert!(matches!(
        mr_codec::chunked::decode_strings(&[card], T).unwrap_err(),
        e if e == want
    ));
    assert_eq!(j["decode"]["refusal"], want.to_string());
    assert_eq!(j["decode_strings"]["refusal"], want.to_string());
    // A lone chunk reads version 1, then its chunk flag.
    let lone = mr_codec::corpus_m8::vectors()
        .into_iter()
        .find(|v| v.name == "m8_chunk_vec_lone_chunk_refused")
        .unwrap();
    let mr_codec::corpus_m8::ChunkInput::Strings(ls) = lone.input else {
        panic!("strings")
    };
    assert!(ls[0].starts_with("mr1p"), "{}", ls[0]);
    assert!(matches!(
        mr_codec::card::decode_string(&ls[0], T).unwrap_err(),
        Error::LoneChunk { index: 1, .. }
    ));
    assert!(matches!(
        mr_codec::chunked::decode_strings(&ls, T).unwrap_err(),
        Error::LoneChunk { index: 1, .. }
    ));
}

#[test]
fn reserved_flag_display_matches_header_contract() {
    assert_eq!(
        Error::ReservedFlag("bit 7").to_string(),
        mr_codec::header::RESERVED_FLAG_REFUSAL
    );
}
