//! Helpers shared by the M4 header tests.
//!
//! [`Raw`] is a second, independent writer of the header layout (spec §3
//! "Header fields, in order"), written from the spec text and not from
//! `mr_codec::header`: it writes raw field values with no validation, so the
//! tests can pin the layout bit for bit and build every encoding decode must
//! refuse. [`MaskRows`] is a test double for M5's row codec.
#![allow(dead_code)]

use md_codec::bitstream::{BitReader, BitWriter};
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Op, Row};
use mr_codec::header::{self, DecodedHeader, Header, HeaderBits, RowCodec, SeatMap, SlotTable};
use mr_codec::layout::{PRESET_ID_BITS, U_ENCODING, UnitCountEncoding, VERSION, VERSION_BITS};

/// A bit string under construction, MSB-first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bits(pub Vec<bool>);

impl Bits {
    pub fn new() -> Bits {
        Bits(Vec::new())
    }
    /// Appends the low `n` bits of `v`, MSB first.
    pub fn push(&mut self, v: u64, n: usize) -> &mut Bits {
        for k in (0..n).rev() {
            self.0.push((v >> k) & 1 == 1);
        }
        self
    }
    pub fn bit(&mut self, b: bool) -> &mut Bits {
        self.0.push(b);
        self
    }
    /// md1's LP4-ext varint, written from its definition: `[L:4][payload:L]`
    /// for up to 14 payload bits, else `[15:4][L_high:4][low:14][high:L_high]`.
    pub fn varint(&mut self, v: u32) -> &mut Bits {
        let needed = 32 - v.leading_zeros() as usize;
        if needed <= 14 {
            self.push(needed as u64, 4).push(u64::from(v), needed)
        } else {
            let hi = needed - 14;
            self.push(15, 4)
                .push(hi as u64, 4)
                .push(u64::from(v) & 0x3fff, 14)
                .push(u64::from(v) >> 14, hi)
        }
    }
    /// A short-form varint with an explicit (possibly too large) length.
    pub fn varint_short(&mut self, v: u32, l: usize) -> &mut Bits {
        assert!(l <= 14);
        self.push(l as u64, 4).push(u64::from(v), l)
    }
    /// An extension-form varint with an explicit L_high.
    pub fn varint_ext(&mut self, v: u32, hi: usize) -> &mut Bits {
        self.push(15, 4)
            .push(hi as u64, 4)
            .push(u64::from(v) & 0x3fff, 14)
            .push(u64::from(v) >> 14, hi)
    }
    pub fn extend(&mut self, o: &Bits) -> &mut Bits {
        self.0.extend_from_slice(&o.0);
        self
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// Zero-padded to a symbol boundary, as 5-bit symbols.
    pub fn symbols(&self) -> Vec<u8> {
        self.symbols_pad(false)
    }
    /// Padded with `pad` bits to a symbol boundary.
    pub fn symbols_pad(&self, pad: bool) -> Vec<u8> {
        let mut b = self.0.clone();
        while b.len() % 5 != 0 {
            b.push(pad);
        }
        b.chunks(5)
            .map(|c| c.iter().fold(0u8, |a, &x| (a << 1) | u8::from(x)))
            .collect()
    }
    pub fn to_bit_string(&self) -> String {
        self.0.iter().map(|&b| if b { '1' } else { '0' }).collect()
    }
    pub fn from_header(h: &HeaderBits) -> Bits {
        Bits((0..h.bit_len()).map(|i| h.bit(i).unwrap()).collect())
    }
}

/// The U field value for U under the normative encoding (`U_ENCODING`).
pub fn u_field(u: u8) -> u64 {
    match U_ENCODING {
        UnitCountEncoding::Count => u64::from(u),
        UnitCountEncoding::CountMinusOne => u64::from(u - 1),
    }
}

/// A bundle entry's raw bits.
pub fn card_entry(prefix: u32) -> Bits {
    let mut b = Bits::new();
    b.push(0, 2).push(u64::from(prefix), 32);
    b
}
pub fn md1_entry(prefix: u32) -> Bits {
    let mut b = Bits::new();
    b.push(1, 2).push(u64::from(prefix), 32);
    b
}
/// `held | purpose code | account`.
pub fn held_entry(purpose: u64, account: u32) -> Bits {
    let mut b = Bits::new();
    b.push(2, 2).bit(true).push(purpose, 2).varint(account);
    b
}
/// `letter | purpose code | account`, no child.
pub fn letter_entry(letter: u8, purpose: u64, account: u32) -> Bits {
    let mut b = Bits::new();
    b.push(2, 2)
        .bit(false)
        .push(u64::from(letter), 4)
        .bit(false)
        .push(purpose, 2)
        .varint(account);
    b
}
/// A child entry: parent letter, len24, index, child letter, purpose code,
/// account.
pub fn child_entry(
    letter: u8,
    len24: bool,
    index: u8,
    child: u8,
    purpose: u64,
    account: u32,
) -> Bits {
    let mut b = Bits::new();
    b.push(2, 2)
        .bit(false)
        .push(u64::from(letter), 4)
        .bit(true)
        .bit(len24)
        .push(u64::from(index), 4)
        .push(u64::from(child), 4)
        .push(purpose, 2)
        .varint(account);
    b
}

/// Raw header fields, written in the spec's order with no validation.
#[derive(Debug, Clone)]
pub struct Raw {
    pub version: u64,
    pub delta_blocks: Option<Bits>,
    pub delta_seconds: Option<u64>,
    pub anchor_height: Option<Bits>,
    pub anchor_time: Option<u64>,
    /// (value, floor flag).
    pub horizon: Option<(u64, bool)>,
    pub successor: bool,
    /// The reserved addendum card flag (spec §3 *Shapes*).
    pub addendum: bool,
    /// (K − 1, S_total − 1) under the shape-table flag.
    pub shape_table: Option<(u64, u64)>,
    pub u_field: u64,
    pub s_field: u64,
    /// `Some(id)`: preset form; `None`: rows form with `rows` bits.
    pub preset: Option<u64>,
    pub rows: Bits,
    /// (mark bits, consent bits).
    pub own_wallet: Option<(Vec<bool>, Vec<bool>)>,
    /// `None`: seat-letter flag set; `Some(letters)`: m − 1 and the letters.
    pub seat_map: Option<Vec<u64>>,
    /// Raw entries (the count is written as len − 1).
    pub bundle: Option<Vec<Bits>>,
    pub convention: bool,
    /// The purpose number's bits (spec PR 35), written when the
    /// path-convention flag is set; `None`: the varint of 270028.
    pub purpose: Option<Bits>,
    /// Rounds flag forced (without entries) when set and `rounds` is None.
    pub rounds_flag: bool,
    /// (seat, round varint bits).
    pub rounds: Option<Vec<(u64, Bits)>>,
    /// Flag bits forced to a value after the presence flags are derived.
    pub force_flags: Vec<(usize, bool)>,
}

impl Default for Raw {
    fn default() -> Raw {
        Raw {
            version: u64::from(VERSION),
            delta_blocks: None,
            delta_seconds: None,
            anchor_height: None,
            anchor_time: None,
            horizon: None,
            successor: false,
            addendum: false,
            shape_table: None,
            u_field: u_field(1),
            s_field: 0,
            preset: Some(0),
            rows: Bits::new(),
            own_wallet: None,
            seat_map: None,
            bundle: None,
            convention: false,
            purpose: None,
            rounds_flag: false,
            rounds: None,
            force_flags: Vec::new(),
        }
    }
}

pub fn vbits(v: u32) -> Bits {
    let mut b = Bits::new();
    b.varint(v);
    b
}

impl Raw {
    /// The flag bits in the order the header writes them (spec §3
    /// *Shapes*, "The card's grammar"): the 8 card flags (horizon,
    /// successor, addendum, shape-table, bundle, path-convention, rounds,
    /// seat=letter) at 0 … 7, then shape block 0's 6 shape flags
    /// (delta_blocks, delta_seconds, anchor_height, anchor_time, preset,
    /// own-wallet) at 8 … 13. `force_flags` indices are these.
    pub fn flags(&self) -> [bool; 14] {
        let mut f = [
            self.horizon.is_some(),
            self.successor,
            self.addendum,
            self.shape_table.is_some(),
            self.bundle.is_some(),
            self.convention,
            self.rounds.is_some() || self.rounds_flag,
            self.seat_map.is_none(),
            self.delta_blocks.is_some(),
            self.delta_seconds.is_some(),
            self.anchor_height.is_some(),
            self.anchor_time.is_some(),
            self.preset.is_some(),
            self.own_wallet.is_some(),
        ];
        for &(i, v) in &self.force_flags {
            f[i] = v;
        }
        f
    }

    /// The header's bits in the spec's field order (§3 *Shapes*): the
    /// version, the 8 card flags, the horizon and its floor flag, K − 1 and
    /// S_total − 1 under the shape-table flag, shape block 0 (its 6 flags,
    /// deltas, anchors, U, S − 1, the preset id or rows, the own-wallet
    /// field), m and the seat map, the bundle list, the purpose number, the
    /// rounds.
    pub fn bits(&self) -> Bits {
        let f = self.flags();
        let mut b = Bits::new();
        b.push(self.version, VERSION_BITS as usize);
        b.bit(false);
        for &x in &f[..8] {
            b.bit(x);
        }
        if let Some((y, floor)) = self.horizon {
            b.push(y, 5).bit(floor);
        }
        if let Some((k, t)) = self.shape_table {
            b.push(k, 3).push(t, 8);
        }
        for &x in &f[8..] {
            b.bit(x);
        }
        if let Some(d) = &self.delta_blocks {
            b.extend(d);
        }
        if let Some(d) = self.delta_seconds {
            b.push(d, 32);
        }
        if let Some(a) = &self.anchor_height {
            b.extend(a);
        }
        if let Some(a) = self.anchor_time {
            b.push(a, 32);
        }
        b.push(self.u_field, 5).push(self.s_field, 5);
        match self.preset {
            Some(id) => {
                b.push(id, PRESET_ID_BITS as usize);
            }
            None => {
                b.extend(&self.rows);
            }
        }
        if let Some((marks, consents)) = &self.own_wallet {
            for &m in marks {
                b.bit(m);
            }
            for &c in consents {
                b.bit(c);
            }
        }
        if let Some(letters) = &self.seat_map {
            b.push(letters.len() as u64 - 1, 5);
            for &l in letters {
                b.push(l, 4);
            }
        }
        if let Some(entries) = &self.bundle {
            b.push(entries.len() as u64 - 1, 4);
            for e in entries {
                b.extend(e);
            }
        }
        if f[5] {
            b.extend(
                &self
                    .purpose
                    .clone()
                    .unwrap_or_else(|| vbits(mr_codec::layout::PURPOSE_NUMBER)),
            );
        }
        if let Some(rounds) = &self.rounds {
            b.push(rounds.len() as u64 - 1, 5);
            for (seat, r) in rounds {
                b.push(*seat, 5).extend(r);
            }
        }
        b
    }

    pub fn symbols(&self) -> Vec<u8> {
        self.bits().symbols()
    }

    pub fn decode(&self) -> Result<DecodedHeader, Error> {
        header::decode(&self.symbols(), &MaskRows)
    }
}

/// A test double for M5's row codec: a U-bit mask, a set bit meaning `off`
/// and a clear bit `keep`. It is **not** the row layout (Q11, M5); it only
/// gives the header a self-delimiting row to place in the field order.
pub struct MaskRows;

impl RowCodec for MaskRows {
    fn read_row(&self, r: &mut BitReader<'_>, units: u8) -> Result<Row, Error> {
        let mut ops = Vec::new();
        for _ in 0..units {
            let b = r
                .read_bits(1)
                .map_err(|_| Error::HeaderTruncated("test rows"))?;
            ops.push(if b == 1 { Op::Off } else { Op::Keep });
        }
        Ok(Row(ops))
    }
    fn write_row(&self, w: &mut BitWriter, units: u8, row: &Row) -> Result<(), Error> {
        if row.0.len() != usize::from(units) {
            return Err(Error::HeaderEncode("test row width".into()));
        }
        for op in &row.0 {
            match op {
                Op::Keep => w.write_bits(0, 1),
                Op::Off => w.write_bits(1, 1),
                _ => return Err(Error::HeaderEncode("test rows carry keep/off".into())),
            }
        }
        Ok(())
    }
}

/// The smallest valid header: no epoch axis, U = 1, S = 1, preset 0, the
/// identity seat map.
pub fn base() -> Header {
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

pub fn enc(h: &Header) -> HeaderBits {
    h.encode(&MaskRows).expect("header encodes")
}

pub fn dec(symbols: &[u8]) -> Result<DecodedHeader, Error> {
    header::decode(symbols, &MaskRows)
}

/// Encodes, checks the bits against `raw`, decodes and checks the round trip.
pub fn pin(h: &Header, raw: &Raw) {
    let hb = enc(h);
    let want = raw.bits();
    assert_eq!(
        hb.to_bit_string(),
        want.to_bit_string(),
        "encoder bits differ from the spec layout"
    );
    let d = dec(&hb.to_symbols()).expect("decodes");
    assert_eq!(d.header, h.canonical());
    assert_eq!(d.bit_len, want.len());
}

/// Asserts the raw encoding decodes to `want`.
pub fn refused(raw: &Raw, want: Error) {
    assert_eq!(raw.decode(), Err(want), "{}", raw.bits().to_bit_string());
}
