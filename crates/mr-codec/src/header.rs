//! The epoch header of an `mr1` card (spec §3 "The card"; plan M4).
//!
//! The header is the first run of a card's data symbols, in spec §3
//! *Shapes*' grammar (fold I): a format version, the 8 card flags
//! ([`card_flag`]), the horizon (its 5 low bits, then its high bit), K − 1 and S_total − 1
//! under the shape-table flag, one shape block per shape (its 6 shape flags,
//! [`shape_flag`], then fields (b) … (i), and for k ≥ 1 n_k, the mapping
//! and, but for the last shape, total_bits_k), then m and the seat map, the
//! bundle list, the purpose number and the rounds, zero-padded to a codex32
//! symbol boundary. The payloads P_0 … P_{K−1} follow it (M6). Shape 0's
//! fields are [`Header`]'s own; shapes 1 … K − 1 are
//! [`Header::more_shapes`].
//!
//! This module reads and writes the header's bits and applies the decode
//! rules TRACE gives M4. Two more rules need only the header's flags but are
//! M6's by TRACE, and **this decoder does not apply them**: a horizon on a
//! card with no epoch axis (neither delta present;
//! `m6_pay_horizon_no_epoch_axis_refused`) and an anchor present without its
//! delta (`m6_pay_anchor_misplaced_refused`); M6 applies them (FOLLOWUPS
//! `mr-m6-header-decidable-rules`). The rules that need the payload (U and m
//! against the walk and md1's n, the seat-letter flag with n > 16, a rounds
//! seat not below n, the delta presence rules and an anchor beside a
//! template `after()`, the bundle child-letter rules that look at the seat
//! map or the tree) are M6's and M10a's, and the set-id self-reference of a
//! kind-0 bundle entry is M7's ([`crate::identity::check_bundle_self_reference`],
//! step 3 of [`crate::card`]'s checklist). **A header this module accepts is
//! not yet a decodable card**: a set id or digest is a card's only once the
//! whole checklist has passed ([`crate::card::Card::set_id`],
//! [`crate::card::Card::digest`]). The checklist computes the set id itself,
//! for the self-reference rule, once the payload is decoded.
//!
//! [`Header::encode_set_id_form`] writes the header as the set id's preimage
//! takes it (spec §3 "Identity"; plan M7).
//!
//! The header opens with the 5-bit version, written as 1, and the chunk flag,
//! 0 on a card header (the version rule)
//! ([`VERSION_BITS`], [`VERSION`]).
//! The U field holds
//! U itself ([`U_ENCODING`], normative since spec `5a12acd`: "written as its
//! value, not U − 1"). Every other width here is the spec's. The preset-id width is ruled
//! (Q11 closed; [`PRESET_ID_BITS`]); the rows themselves are read and written
//! through a [`RowCodec`], the card's being [`crate::rows::CardRows`]. The
//! rows form with S = 1 and preset `none` with S ≠ 1 are refused here, as the
//! table is read; every other table rule (`classic`'s own S, rows equal to a
//! preset, the rows' structure) needs the template and is
//! [`crate::rows::resolve`]'s.
//!
//! **Canonical form.** Decode refuses the non-canonical encodings of the
//! header's own fields (non-minimal varints, a non-zero pad bit, a written
//! identity seat map, reserved flags set), and [`Header::encode`] refuses
//! every header decode would refuse, so a decoded header re-encodes to
//! exactly the bits it was read from. The two flag rules above are not
//! applied here, so this is not yet the whole canonical gate (M6 is).

use md_codec::bitstream::{BitReader, BitWriter};

use crate::Error;
use crate::eval::{EpochAxis, Row};
use crate::layout::{
    CARD_SEAT_BITS, MAX_SHAPES, MAX_SLOT_TOTAL, PRESET_ID_BITS, SHAPE_COUNT_BITS,
    SHAPE_SEAT_COUNT_BITS, SLOT_TOTAL_BITS, U_ENCODING, UnitCountEncoding, VERSION, VERSION_BITS,
};

/// The number of card flags (spec §3 *Shapes*, "card flags 8 bits").
pub const CARD_FLAG_COUNT: usize = 8;

/// The number of shape flags in each shape block (spec §3 *Shapes*, "(a) 6
/// shape flags").
pub const SHAPE_FLAG_COUNT: usize = 6;

/// Card flag bit positions, counted from 0 in the order the header writes
/// them (spec §3 *Shapes*: "horizon, successor(0), addendum(0), shape-table,
/// bundle, path-convention, rounds, seat=letter").
pub mod card_flag {
    /// The horizon field (its 5 low bits and its high bit) present.
    pub const HORIZON: usize = 0;
    /// The reserved successor flag (0).
    pub const SUCCESSOR: usize = 1;
    /// The reserved addendum flag (0).
    pub const ADDENDUM: usize = 2;
    /// K and S_total written.
    pub const SHAPE_TABLE: usize = 3;
    /// The bundle list present.
    pub const BUNDLE: usize = 4;
    /// The Refugium path convention.
    pub const PATH_CONVENTION: usize = 5;
    /// The rounds field present.
    pub const ROUNDS: usize = 6;
    /// Seat = letter: m and the seat map are implied.
    pub const SEAT_LETTER: usize = 7;
}

/// Shape flag bit positions within a shape block (spec §3 *Shapes*: "(a) 6
/// shape flags: delta_blocks, delta_seconds, anchor_height, anchor_time,
/// preset, own-wallet").
pub mod shape_flag {
    /// `delta_blocks` present.
    pub const DELTA_BLOCKS: usize = 0;
    /// `delta_seconds` present.
    pub const DELTA_SECONDS: usize = 1;
    /// `anchor_height` present.
    pub const ANCHOR_HEIGHT: usize = 2;
    /// `anchor_time` present.
    pub const ANCHOR_TIME: usize = 3;
    /// The table is a preset id.
    pub const PRESET: usize = 4;
    /// The own-wallet field present.
    pub const OWN_WALLET: usize = 5;
}

/// The refusal text of a reserved flag set on a v1 card (spec §3, pinned:
/// "malformed: reserved flag set on a v1 card").
pub const RESERVED_FLAG_REFUSAL: &str = "malformed: reserved flag set on a v1 card";

/// Width of the fixed time fields `delta_seconds` and `anchor_time` (spec §3:
/// "each written as 32 bits, an unsigned integer MSB-first").
pub const TIME_BITS: usize = 32;
/// Width of the horizon field's low part (spec §3 *Horizon*: "its 5 low bits
/// are written first, as before, then its high bit"; W-14 stage 1): the
/// field is these 5 bits and one high bit, whole years, 11 … 63.
pub const HORIZON_BITS: usize = 5;
/// The smallest horizon a card may carry (spec §3: "a value of 0 … 10 is
/// refused").
pub const HORIZON_MIN: u8 = 11;
/// A link field's set id or card digest: 64 bits (spec §3 *Shapes*, fold J
/// slice J1: `pred_digest`, `pred_set_id`, `parent_set_id`).
pub const LINK_ID_BITS: usize = 64;
/// An addendum's `σ_base`: 8 bits (1 … 255).
pub const SIGMA_BASE_BITS: usize = 8;
/// An addendum's `n_new`: 5 bits (0 … 31).
pub const NEW_SEAT_BITS: usize = 5;
/// Width of the U field (spec §3: "U, the unit count (5 bits, 1…16").
pub const UNITS_BITS: usize = 5;
/// The most units a card may have (spec §5a, §4 D).
pub const MAX_UNITS: u8 = 16;
/// Width of the S field (spec §3: "S (5 bits, S − 1)").
pub const SLOTS_BITS: usize = 5;
/// The most slots a card may have (spec §4 D: "More than 32 slots").
pub const MAX_SLOTS: u8 = 32;
/// Width of the m field (spec §3: "m, the placeholder count (5 bits, m − 1").
pub const SEAT_COUNT_BITS: usize = 5;
/// The most seats a written seat map may have (spec §5c: "m ≤ 32").
pub const MAX_SEATS: usize = 32;
/// Width of a seed letter (spec §5c: "the **4-bit letter**").
pub const LETTER_BITS: usize = 4;
/// Width of the bundle list's count (spec §3: "A 4-bit count (n − 1, 1 … 16
/// entries)").
pub const BUNDLE_COUNT_BITS: usize = 4;
/// The most entries a bundle list may have.
pub const MAX_BUNDLE_ENTRIES: usize = 16;
/// Width of a bundle entry's kind (spec §3: "a 2-bit kind").
pub const BUNDLE_KIND_BITS: usize = 2;
/// Width of a kind-0 or kind-1 entry's identifier prefix (spec §3: "the
/// first 32 bits").
pub const ID_PREFIX_BITS: usize = 32;
/// Width of a child entry's BIP-85 index (spec §3: "the 4-bit index i (0 …
/// 15)").
pub const CHILD_INDEX_BITS: usize = 4;
/// Width of a kind-2 entry's purpose (spec §3: "The 2-bit purpose is BIP 44,
/// 49, 84 or 86, in that order").
pub const PURPOSE_BITS: usize = 2;
/// The field name of a shape's payload length, field (l) (spec §3
/// *Shapes*: "total_bits_k, md1 LP4-ext varint, minimal").
pub const TOTAL_BITS_FIELD: &str = "total_bits";
/// The purpose number's field name, as the header's refusals name it
/// ("the card header ends inside its purpose number field").
pub const PURPOSE_FIELD: &str = "purpose number";
/// Width of the rounds field's count (spec §3: "a 5-bit count (entries −
/// 1)").
pub const ROUND_COUNT_BITS: usize = 5;
/// The most entries a rounds field may have.
pub const MAX_ROUND_ENTRIES: usize = 32;
/// Width of a rounds entry's seat (spec §3: "the seat (5 bits)").
pub const ROUND_SEAT_BITS: usize = 5;
/// The largest value an md1 LP4-ext varint carries (spec §3: "LP4-ext, at
/// most 2²⁹ − 1").
pub const VARINT_MAX: u32 = (1 << 29) - 1;
/// `anchor_height`'s range (spec §4: "at least 1 and below 500,000,000").
pub const ANCHOR_HEIGHT_RANGE: std::ops::RangeInclusive<u32> = 1..=499_999_999;
/// `anchor_time`'s range in this release (spec §3: "an `anchor_time` outside
/// 500,000,000 … 0x7FFF_FFFF … is refused at decode").
pub const ANCHOR_TIME_RANGE: std::ops::RangeInclusive<u32> = 500_000_000..=0x7FFF_FFFF;
/// The number of presets a preset id may name (spec §5b: `none` and
/// `classic`); which id is which is ruled ([`crate::rows::Preset::from_id`]; Q11 closed).
pub const PRESET_COUNT: u8 = 2;
/// The codex32 symbol width the header is padded to.
pub const SYMBOL_BITS: usize = 5;

/// Reads and writes the S − 1 rows of a rows-form table (spec §5a, §5b).
///
/// The row layout is M5's (ruled, Q11 closed): the header codec hands each row to this
/// trait at its place in the field order, between S and the own-wallet
/// field. A codec reads exactly one row's bits, refusing a row it cannot
/// read, and writes a row it accepts in the same canonical form.
pub trait RowCodec {
    /// Reads one row of `units` operations.
    fn read_row(&self, r: &mut BitReader<'_>, units: u8) -> Result<Row, Error>;
    /// Writes one row of `units` operations.
    fn write_row(&self, w: &mut BitWriter, units: u8, row: &Row) -> Result<(), Error>;
}

/// A [`RowCodec`] that reads and writes no rows: the preset form only; a
/// rows-form header is refused with [`Error::RowCodecMissing`]. The card's
/// row layout is [`crate::rows::CardRows`]; this stays for readers that need
/// only preset-form headers.
#[derive(Debug, Clone, Copy, Default)]
pub struct PresetOnly;

impl RowCodec for PresetOnly {
    fn read_row(&self, _r: &mut BitReader<'_>, _units: u8) -> Result<Row, Error> {
        Err(Error::RowCodecMissing)
    }
    fn write_row(&self, _w: &mut BitWriter, _units: u8, _row: &Row) -> Result<(), Error> {
        Err(Error::RowCodecMissing)
    }
}

/// The slot table's form (spec §3: "a preset id or the S − 1 encoded rows").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotTable {
    /// A preset id ([`crate::rows::Preset::from_id`]); its expansion and its
    /// own S need the template ([`crate::rows::resolve`]).
    Preset(u8),
    /// Rows 1 … S − 1 (slot 0 is implicit).
    Rows(Vec<Row>),
}

/// One row's own-wallet state (spec §3 "Own-wallet field").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnMark {
    /// The row is not marked as its own wallet.
    Unmarked,
    /// The row is its own wallet; `open_consent` is its open-consent bit.
    Marked {
        /// `create` or `upgrade` found the row open and was given
        /// `--open-slot`.
        open_consent: bool,
    },
}

/// The seat map (spec §5c "Seat map").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatMap {
    /// Seat i is filled by the seed with letter i, and m is the payload's n
    /// (the seat-letter flag, spec §3 "Seat = letter").
    Identity,
    /// One 4-bit letter per stored `@i`, m = the length (1 … 32).
    Written(Vec<u8>),
}

impl SeatMap {
    /// The writer's form of a full letter list: [`SeatMap::Identity`] when
    /// seat i holds letter i for every seat (spec §5c: "`create` and
    /// `upgrade` set the header's **seat-letter flag**"), else the written
    /// map.
    pub fn from_letters(letters: Vec<u8>) -> SeatMap {
        if is_identity(&letters) {
            SeatMap::Identity
        } else {
            SeatMap::Written(letters)
        }
    }
}

fn is_identity(letters: &[u8]) -> bool {
    !letters.is_empty()
        && letters.len() <= 16
        && letters
            .iter()
            .enumerate()
            .all(|(i, &l)| usize::from(l) == i)
}

/// A kind-2 entry's BIP 43 purpose (spec §3: "BIP 44, 49, 84 or 86, in that
/// order").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Purpose {
    /// BIP 44 (field value 0).
    Bip44,
    /// BIP 49 (1).
    Bip49,
    /// BIP 84 (2).
    Bip84,
    /// BIP 86 (3).
    Bip86,
}

impl Purpose {
    /// The purpose number.
    pub fn number(self) -> u32 {
        match self {
            Purpose::Bip44 => 44,
            Purpose::Bip49 => 49,
            Purpose::Bip84 => 84,
            Purpose::Bip86 => 86,
        }
    }

    fn code(self) -> u64 {
        match self {
            Purpose::Bip44 => 0,
            Purpose::Bip49 => 1,
            Purpose::Bip84 => 2,
            Purpose::Bip86 => 3,
        }
    }

    fn from_code(c: u64) -> Purpose {
        match c & 3 {
            0 => Purpose::Bip44,
            1 => Purpose::Bip49,
            2 => Purpose::Bip84,
            _ => Purpose::Bip86,
        }
    }
}

/// A BIP-85 child's mnemonic length (spec §3: "the 1-bit length (0 = 12
/// words, 1 = 24)").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChildLength {
    /// 12 words (field value 0).
    Words12,
    /// 24 words (1).
    Words24,
}

impl ChildLength {
    /// The number of words.
    pub fn words(self) -> u32 {
        match self {
            ChildLength::Words12 => 12,
            ChildLength::Words24 => 24,
        }
    }
}

/// The child a child-flag entry names (spec §3: "`len(1) | index(4) |
/// child_letter(4)`").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Child {
    /// The child's mnemonic length.
    pub length: ChildLength,
    /// The BIP-85 index i (0 … 15).
    pub index: u8,
    /// The child's own letter (0 … 15).
    pub child_letter: u8,
}

/// Whose account a kind-2 entry names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountSeed {
    /// `held` = 1: every seed the heir holds.
    Held,
    /// The seed with this letter (0 … 15), or, with a child, that seed's
    /// BIP-85 child.
    Letter {
        /// The seed letter (the parent's, for a child entry).
        letter: u8,
        /// The child, when the child flag is set.
        child: Option<Child>,
    },
}

/// One bundle-list entry (spec §3 "Bundle list").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BundleEntry {
    /// Kind 0: another `mr1` card, by the first 32 bits of its set id.
    Card {
        /// The set id's first 32 bits.
        set_id_prefix: u32,
    },
    /// Kind 1: an md1 card, by the first 32 bits of its `WalletPolicyId`.
    Md1 {
        /// The `WalletPolicyId`'s first 32 bits.
        policy_id_prefix: u32,
    },
    /// Kind 2: a standard single-sig account.
    Account {
        /// Whose account.
        seed: AccountSeed,
        /// The purpose `create` set up.
        purpose: Purpose,
        /// The account number (a varint, at most 2²⁹ − 1).
        account: u32,
    },
}

impl BundleEntry {
    fn child(&self) -> Option<(u8, Child)> {
        match self {
            BundleEntry::Account {
                seed:
                    AccountSeed::Letter {
                        letter,
                        child: Some(c),
                    },
                ..
            } => Some((*letter, *c)),
            _ => None,
        }
    }
}

/// A rounds-field entry (spec §3 "Rounds field").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeatRound {
    /// The seat i (0 … 31).
    pub seat: u8,
    /// Its key round r (≥ 1; 32·r + i < 2²⁹).
    pub round: u32,
}

/// A card's epoch header, as decoded (spec §3 "Header fields, in order").
///
/// The horizon's high bit (W-14 stage 1, in the place of fold I's reserved
/// floor flag) is part of [`Header::horizon`]. The successor and addendum
/// flags are [`Header::link`] (fold J, slice J1, spec §5d).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// `delta_blocks`, `delta_seconds`, `anchor_height`, `anchor_time`, each
    /// present iff its flag is set.
    pub axis: EpochAxis,
    /// The horizon in whole years (11 … 63), when flagged.
    pub horizon: Option<u8>,
    /// U, the unit count (1 … 16).
    pub units: u8,
    /// S, the slot count (1 … 32).
    pub slots: u8,
    /// A preset id or rows 1 … S − 1.
    pub table: SlotTable,
    /// The own-wallet field, when flagged: one mark per row 1 … S − 1.
    pub own_wallet: Option<Vec<OwnMark>>,
    /// The seat map (implied under the seat-letter flag).
    pub seat_map: SeatMap,
    /// The bundle list (1 … 16 entries), when flagged.
    pub bundle: Option<Vec<BundleEntry>>,
    /// The path-convention flag. Under it the header also writes the
    /// purpose number ([`Header::purpose_number`], spec §3), which has no
    /// field here: version 0 holds one value.
    pub path_convention: bool,
    /// The rounds field (1 … 32 entries, seats ascending), when flagged.
    pub rounds: Option<Vec<SeatRound>>,
    /// Shapes 1 … K − 1 (spec §3 *Shapes*), each with its own block; the
    /// fields above are shape 0's. Empty on a one-shape card.
    pub more_shapes: Vec<ShapeHeader>,
    /// The room: slots in [Σ S_k, S_total) that an addendum's shapes take,
    /// spec §5d; 0 on a card with no room.
    pub room: u16,
    /// A later card's link fields (spec §3 *Shapes*, the grammar; §5d):
    /// `None` on a first card.
    pub link: Option<CardLink>,
    /// Shape 0's mapping, fields (j) and (k), which an addendum always
    /// writes (spec §3 *Shapes*, §5d): the card seat of shape 0's local
    /// `@0`, `@1`, … in order. `Some` exactly when `link` is an addendum's.
    pub shape0_mapping: Option<Vec<u8>>,
}

/// A later card's link fields (spec §3 *Shapes*, the grammar; §5d), read
/// straight after the horizon field, each written MSB-first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardLink {
    /// The successor link: the card digest and the set id of the base card
    /// it replaces (64 bits each).
    Successor {
        /// `pred_digest`.
        pred_digest: [u8; 8],
        /// `pred_set_id`.
        pred_set_id: [u8; 8],
    },
    /// The addendum link: the parent's set id (64 bits), the first chain
    /// slot its shapes use (8 bits, 1 … 255) and the seats it adds (5
    /// bits, 0 … 31).
    Addendum {
        /// `parent_set_id`.
        parent_set_id: [u8; 8],
        /// `σ_base`.
        sigma_base: u8,
        /// `n_new`.
        n_new: u8,
    },
}

/// One shape k ≥ 1's block (spec §3 *Shapes*, "Shape block k", fields a … k;
/// shape 0's fields are [`Header`]'s own).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeHeader {
    /// The shape's deltas and anchors (fields b … e).
    pub axis: EpochAxis,
    /// U, the shape's unit count (field f).
    pub units: u8,
    /// S_k, the shape's slot count (field g).
    pub slots: u8,
    /// A preset id or rows 1 … S_k − 1 (field h).
    pub table: SlotTable,
    /// The shape's own-wallet field, when flagged (field i).
    pub own_wallet: Option<Vec<OwnMark>>,
    /// n_k, the shape's placeholder count (field j).
    pub n: u8,
    /// The card seat of local `@0`, `@1`, … in order (field k).
    pub mapping: Vec<u8>,
}

impl Header {
    /// The header a writer emits for this content: a written seat map that
    /// is the identity becomes [`SeatMap::Identity`] (spec §5c: the writer
    /// sets the seat-letter flag). Everything else is unchanged.
    ///
    /// [`Header::card_flags`] and [`Header::encode`] (through its form) call it,
    /// so the flags and bits a writer emits always describe the canonical
    /// header (RA whole-diff n-5).
    pub fn canonical(&self) -> Header {
        let mut h = self.clone();
        if let SeatMap::Written(l) = &h.seat_map {
            if is_identity(l) {
                h.seat_map = SeatMap::Identity;
            }
        }
        // Spec §3 "Entry order (D)": the writer lists the bundle entries in
        // ascending order of their encoded bits, whatever order it was given.
        // An entry that does not encode sorts first; the writer refuses it.
        if let Some(entries) = h.bundle.as_mut() {
            entries.sort_by_cached_key(|e| entry_bits(e).unwrap_or_default());
        }
        h
    }

    /// The card's purpose number (spec §3 *Purpose number on the card*):
    /// present iff the path-convention flag is set, and then
    /// [`crate::layout::PURPOSE_NUMBER`], the one value version 0 writes and
    /// reads (a decoder refuses any other, so a decoded header holds it).
    /// P⁺'s first path component is this value, hardened.
    pub fn purpose_number(&self) -> Option<u32> {
        self.path_convention
            .then_some(crate::layout::PURPOSE_NUMBER)
    }

    /// K, the number of shapes (spec §3 *Shapes*: 1 … 8).
    pub fn shape_count(&self) -> usize {
        1 + self.more_shapes.len()
    }

    /// Σ S_k, the slots of every shape.
    pub fn slot_sum(&self) -> u32 {
        u32::from(self.slots)
            + self
                .more_shapes
                .iter()
                .map(|s| u32::from(s.slots))
                .sum::<u32>()
    }

    /// S_total: Σ S_k plus the room (spec §3 *Shapes*). A sum past
    /// `u16::MAX` (never a card's: the writer refuses S_total > 256) reads
    /// as `u16::MAX`.
    pub fn s_total(&self) -> u16 {
        u16::try_from(self.slot_sum() + u32::from(self.room)).unwrap_or(u16::MAX)
    }

    /// base_k = Σ_{j<k} S_j, shape k's first slot in the card's chain
    /// (spec §3 *Shapes*: "σ = base_k + s"); on an addendum σ_base +
    /// Σ_{j<k} S_j (spec §5d: "σ = σ_base + Σ_{j<k} S_j + s").
    pub fn base(&self, k: usize) -> u16 {
        let mut b = match self.link {
            Some(CardLink::Addendum { sigma_base, .. }) => u16::from(sigma_base),
            _ => 0u16,
        };
        for j in 0..k.min(self.shape_count()) {
            b += u16::from(self.shape_fields(j).map_or(0, |f| f.slots));
        }
        b
    }

    /// Whether the header writes the shape table (K and S_total): on a card
    /// of several shapes or with room (spec §3 *Shapes*, canonical rule 2).
    pub fn has_shape_table(&self) -> bool {
        !self.more_shapes.is_empty() || self.room > 0 || self.is_addendum()
    }

    /// Whether the header is an addendum's (spec §5d).
    pub fn is_addendum(&self) -> bool {
        matches!(self.link, Some(CardLink::Addendum { .. }))
    }

    /// Whether the header is a successor's (spec §5d).
    pub fn is_successor(&self) -> bool {
        matches!(self.link, Some(CardLink::Successor { .. }))
    }

    /// Shape k's per-shape fields: shape 0's are the header's own.
    fn shape_fields(&self, k: usize) -> Option<ShapeFields<'_>> {
        if k == 0 {
            return Some(ShapeFields {
                axis: &self.axis,
                units: self.units,
                slots: self.slots,
                table: &self.table,
                own_wallet: self.own_wallet.as_ref(),
                mapping: self
                    .shape0_mapping
                    .as_ref()
                    .map(|m| (u8::try_from(m.len()).unwrap_or(u8::MAX), m)),
            });
        }
        self.more_shapes.get(k - 1).map(|s| ShapeFields {
            axis: &s.axis,
            units: s.units,
            slots: s.slots,
            table: &s.table,
            own_wallet: s.own_wallet.as_ref(),
            mapping: Some((s.n, &s.mapping)),
        })
    }

    /// The 8 card flags this header writes, in order (index = card flag
    /// bit; spec §3 *Shapes*).
    pub fn card_flags(&self) -> [bool; CARD_FLAG_COUNT] {
        let h = self.canonical();
        let mut f = [false; CARD_FLAG_COUNT];
        f[card_flag::HORIZON] = h.horizon.is_some();
        f[card_flag::SUCCESSOR] = h.is_successor();
        f[card_flag::ADDENDUM] = h.is_addendum();
        f[card_flag::SHAPE_TABLE] = h.has_shape_table();
        f[card_flag::BUNDLE] = h.bundle.is_some();
        f[card_flag::PATH_CONVENTION] = h.path_convention;
        f[card_flag::ROUNDS] = h.rounds.is_some();
        f[card_flag::SEAT_LETTER] = h.seat_map == SeatMap::Identity;
        f
    }

    /// Shape k's 6 shape flags, in order (index = shape flag bit); `None`
    /// past the last shape.
    pub fn shape_flags(&self, k: usize) -> Option<[bool; SHAPE_FLAG_COUNT]> {
        self.shape_fields(k).map(|s| s.flags())
    }

    /// Writes the header's field bits (H, without its pad). Refuses every
    /// header decode would refuse, so the result always decodes back to
    /// [`Header::canonical`]. A card of several shapes needs each shape's
    /// payload length: [`Header::encode_with_lengths`].
    pub fn encode(&self, rows: &dyn RowCodec) -> Result<HeaderBits, Error> {
        self.encode_form(rows, Form::Card, &[])
    }

    /// Writes the header's field bits (H, without its pad) with each shape
    /// k < K − 1's payload length `lengths[k]` (field (l), spec §3
    /// *Shapes*); a one-shape card takes none.
    pub fn encode_with_lengths(
        &self,
        rows: &dyn RowCodec,
        lengths: &[usize],
    ) -> Result<HeaderBits, Error> {
        self.encode_form(rows, Form::Card, lengths)
    }

    fn encode_form(
        &self,
        rows: &dyn RowCodec,
        form: Form,
        lengths: &[usize],
    ) -> Result<HeaderBits, Error> {
        let h = self.canonical();
        // The set id's form leaves these fields out (and so clears their
        // flags); the card writes them.
        let card = form == Form::Card;
        let bad = |s: String| Err(Error::HeaderEncode(s));
        let k_count = h.shape_count();
        let total = h.slot_sum() + u32::from(h.room);
        if k_count > MAX_SHAPES || total > MAX_SLOT_TOTAL {
            return Err(Error::ShapeCapacity {
                shapes: k_count,
                slots: total,
            });
        }
        // Fold J, slice J1 (spec §3 *Shapes*, canonical rules 1, 2 and 5):
        // every link rule decode applies.
        if h.shape0_mapping.is_some() != h.is_addendum() {
            return bad("shape 0's mapping is written exactly on an addendum".into());
        }
        if h.is_addendum() && h.bundle.is_some() {
            return Err(Error::AddendumWithBundle);
        }
        if h.link.is_some() && !h.path_convention {
            return Err(if h.is_addendum() {
                Error::AddendumWithoutConvention
            } else {
                Error::SuccessorWithoutConvention
            });
        }
        if let Some(CardLink::Addendum {
            sigma_base, n_new, ..
        }) = h.link
        {
            if sigma_base == 0 {
                return Err(Error::SigmaBaseZero);
            }
            if u32::from(sigma_base) + h.slot_sum() > total {
                return Err(Error::AddendumSlotsBeyondTotal {
                    total,
                    first: u32::from(sigma_base),
                    last: u32::from(sigma_base) + h.slot_sum() - 1,
                });
            }
            if usize::from(n_new) >= 1 << NEW_SEAT_BITS {
                return bad(format!("n_new {n_new} does not fit {NEW_SEAT_BITS} bits"));
            }
            let m = match &h.seat_map {
                SeatMap::Written(l) => l.len(),
                SeatMap::Identity => {
                    1 + usize::from(
                        h.shape0_mapping
                            .iter()
                            .chain(h.more_shapes.iter().map(|x| &x.mapping))
                            .flatten()
                            .copied()
                            .max()
                            .unwrap_or(0),
                    )
                }
            };
            if usize::from(n_new) > m {
                return Err(Error::AddendumNewSeats { n_new, m });
            }
        }
        if h.has_shape_table() && !h.path_convention {
            return Err(Error::ShapeTableWithoutConvention);
        }
        if lengths.len() != k_count - 1 {
            return bad(format!(
                "a card of {k_count} shapes writes {} payload lengths; {} were given",
                k_count - 1,
                lengths.len()
            ));
        }
        let mut w = BitWriter::new();

        w.write_bits(u64::from(VERSION), VERSION_BITS as usize);
        // The chunk flag: a card header is not a chunk header.
        w.write_bits(0, 1);
        let mut flags = h.card_flags();
        if !card {
            for f in SET_ID_CLEARED_FLAGS {
                flags[f] = false;
            }
        }
        for b in flags {
            w.write_bits(u64::from(b), 1);
        }

        if let Some(y) = h.horizon.filter(|_| card) {
            if y < HORIZON_MIN {
                return Err(Error::HorizonTooSmall(y));
            }
            if y > 63 {
                return bad(format!("horizon {y} does not fit 6 bits"));
            }
            // Spec §3 *Horizon* (W-14 stage 1): the 5 low bits, then the
            // high bit.
            w.write_bits(u64::from(y & 31), HORIZON_BITS);
            w.write_bits(u64::from(y >> 5), 1);
        }

        // The link fields, straight after the horizon field, in both forms
        // (spec §3 *Shapes*: they stay in B).
        match h.link {
            Some(CardLink::Successor {
                pred_digest,
                pred_set_id,
            }) => {
                w.write_bits(u64::from_be_bytes(pred_digest), LINK_ID_BITS);
                w.write_bits(u64::from_be_bytes(pred_set_id), LINK_ID_BITS);
            }
            Some(CardLink::Addendum {
                parent_set_id,
                sigma_base,
                n_new,
            }) => {
                w.write_bits(u64::from_be_bytes(parent_set_id), LINK_ID_BITS);
                w.write_bits(u64::from(sigma_base), SIGMA_BASE_BITS);
                w.write_bits(u64::from(n_new), NEW_SEAT_BITS);
            }
            None => {}
        }

        if h.has_shape_table() {
            w.write_bits((k_count - 1) as u64, SHAPE_COUNT_BITS);
            w.write_bits(u64::from(total - 1), SLOT_TOTAL_BITS);
        }

        for k in 0..k_count {
            let s = h.shape_fields(k).expect("k < K");
            s.write(&mut w, rows, card)?;
            if let Some((n, mapping)) = s.mapping {
                if !(1..=MAX_SEATS).contains(&usize::from(n)) || mapping.len() != usize::from(n) {
                    return bad(format!(
                        "shape {k} declares {n} seats and maps {}",
                        mapping.len()
                    ));
                }
                w.write_bits(u64::from(n - 1), SHAPE_SEAT_COUNT_BITS);
                for (j, &seat) in mapping.iter().enumerate() {
                    if usize::from(seat) >= MAX_SEATS {
                        return bad(format!("shape {k} maps a seat to card seat @{seat}"));
                    }
                    if mapping[..j].contains(&seat) {
                        return Err(Error::ShapeMappingRepeat { shape: k, seat });
                    }
                    w.write_bits(u64::from(seat), CARD_SEAT_BITS);
                }
            }
            // Field (l) for every shape but the last (`lengths` is K − 1
            // long, checked above).
            if let Some(&len) = lengths.get(k) {
                let len = u32::try_from(len).unwrap_or(u32::MAX);
                write_varint_checked(&mut w, len, TOTAL_BITS_FIELD)?;
            }
        }

        if let Some(letters) = match &h.seat_map {
            SeatMap::Written(l) if card => Some(l),
            _ => None,
        } {
            if letters.is_empty() || letters.len() > MAX_SEATS {
                return bad(format!(
                    "a seat map has 1 to {MAX_SEATS} seats; this one has {}",
                    letters.len()
                ));
            }
            w.write_bits((letters.len() - 1) as u64, SEAT_COUNT_BITS);
            for &l in letters {
                check_letter(l)?;
                w.write_bits(u64::from(l), LETTER_BITS);
            }
        }

        if let Some(entries) = h.bundle.as_ref().filter(|_| card) {
            if entries.is_empty() || entries.len() > MAX_BUNDLE_ENTRIES {
                return bad(format!(
                    "a bundle list has 1 to {MAX_BUNDLE_ENTRIES} entries; this one has {}",
                    entries.len()
                ));
            }
            w.write_bits((entries.len() - 1) as u64, BUNDLE_COUNT_BITS);
            for (i, e) in entries.iter().enumerate() {
                check_bundle_entry(entries, i)?;
                write_bundle_entry(&mut w, e)?;
            }
        }

        // Spec §3 *Purpose number on the card*: under the path-convention
        // flag, after the bundle list and before the rounds field, with no
        // flag of its own; in the set id's form too.
        if let Some(pr) = h.purpose_number() {
            write_varint_checked(&mut w, pr, PURPOSE_FIELD)?;
        }

        if let Some(rounds) = &h.rounds {
            if !h.path_convention {
                return Err(Error::RoundsWithoutConvention);
            }
            if rounds.is_empty() || rounds.len() > MAX_ROUND_ENTRIES {
                return bad(format!(
                    "a rounds field has 1 to {MAX_ROUND_ENTRIES} entries; this one has {}",
                    rounds.len()
                ));
            }
            w.write_bits((rounds.len() - 1) as u64, ROUND_COUNT_BITS);
            let mut prev: Option<u8> = None;
            for r in rounds {
                if r.seat >= 1 << ROUND_SEAT_BITS {
                    return bad(format!(
                        "seat {} does not fit {ROUND_SEAT_BITS} bits",
                        r.seat
                    ));
                }
                check_round(prev, *r)?;
                prev = Some(r.seat);
                w.write_bits(u64::from(r.seat), ROUND_SEAT_BITS);
                write_varint_checked(&mut w, r.round, "round")?;
            }
        }

        let bit_len = w.bit_len();
        Ok(HeaderBits {
            bytes: w.into_bytes(),
            bit_len,
        })
    }

    /// The header's bits as the set id's preimage takes them (spec §3
    /// *Shapes*, "Identity": "the header re-encoded with the horizon,
    /// bundle, seat-letter and every shape's own-wallet flag cleared, the
    /// horizon field, m, the seat map, the bundle list and every own-wallet
    /// field omitted, the `total_bits_k` varints kept"). The
    /// path-convention flag, the shape table, the purpose number and the
    /// rounds field stay in. No alignment pad. A one-shape card's form;
    /// [`Header::encode_set_id_form_with_lengths`] takes a card of several.
    /// Refuses every header [`Header::encode`] refuses.
    pub fn encode_set_id_form(&self, rows: &dyn RowCodec) -> Result<HeaderBits, Error> {
        self.encode_set_id_form_with_lengths(rows, &[])
    }

    /// [`Header::encode_set_id_form`] with each shape k < K − 1's payload
    /// length (field (l)).
    pub fn encode_set_id_form_with_lengths(
        &self,
        rows: &dyn RowCodec,
        lengths: &[usize],
    ) -> Result<HeaderBits, Error> {
        // Every rule the card's form applies, including those on the
        // fields this form leaves out.
        self.encode_form(rows, Form::Card, lengths)?;
        self.encode_form(rows, Form::SetId, lengths)
    }

    /// Shape k's fields (a) … (h) with its own-wallet flag cleared (spec §3
    /// *Shapes*, the display id's B_k), MSB-first, no pad; `None` past the
    /// last shape.
    pub fn shape_display_bits(
        &self,
        rows: &dyn RowCodec,
        k: usize,
    ) -> Result<Option<HeaderBits>, Error> {
        let h = self.canonical();
        let Some(s) = h.shape_fields(k) else {
            return Ok(None);
        };
        let mut w = BitWriter::new();
        s.write(&mut w, rows, false)?;
        let bit_len = w.bit_len();
        Ok(Some(HeaderBits {
            bytes: w.into_bytes(),
            bit_len,
        }))
    }
}

/// One shape's fields as the header writes them (shape 0's are the
/// header's own).
struct ShapeFields<'a> {
    axis: &'a EpochAxis,
    units: u8,
    slots: u8,
    table: &'a SlotTable,
    own_wallet: Option<&'a Vec<OwnMark>>,
    /// (n_k, the mapping) for k ≥ 1.
    mapping: Option<(u8, &'a Vec<u8>)>,
}

impl ShapeFields<'_> {
    fn flags(&self) -> [bool; SHAPE_FLAG_COUNT] {
        let mut f = [false; SHAPE_FLAG_COUNT];
        f[shape_flag::DELTA_BLOCKS] = self.axis.delta_height.is_some();
        f[shape_flag::DELTA_SECONDS] = self.axis.delta_time.is_some();
        f[shape_flag::ANCHOR_HEIGHT] = self.axis.anchor_height.is_some();
        f[shape_flag::ANCHOR_TIME] = self.axis.anchor_time.is_some();
        f[shape_flag::PRESET] = matches!(self.table, SlotTable::Preset(_));
        f[shape_flag::OWN_WALLET] = self.own_wallet.is_some();
        f
    }

    /// Fields (a) … (i): the own-wallet flag and field only when `own`.
    fn write(&self, w: &mut BitWriter, rows: &dyn RowCodec, own: bool) -> Result<(), Error> {
        let bad = |s: String| Err(Error::HeaderEncode(s));
        let mut flags = self.flags();
        if !own {
            flags[shape_flag::OWN_WALLET] = false;
        }
        for b in flags {
            w.write_bits(u64::from(b), 1);
        }
        if let Some(d) = self.axis.delta_height {
            if d == 0 {
                return Err(Error::DeltaZero("height"));
            }
            write_varint_checked(w, d, "delta_blocks")?;
        }
        if let Some(d) = self.axis.delta_time {
            if d == 0 {
                return Err(Error::DeltaZero("time"));
            }
            w.write_bits(u64::from(d), TIME_BITS);
        }
        if let Some(a) = self.axis.anchor_height {
            if !ANCHOR_HEIGHT_RANGE.contains(&a) {
                return Err(Error::AnchorHeightRange(a));
            }
            write_varint_checked(w, a, "anchor_height")?;
        }
        if let Some(a) = self.axis.anchor_time {
            if !ANCHOR_TIME_RANGE.contains(&a) {
                return Err(Error::AnchorTimeRange(a));
            }
            w.write_bits(u64::from(a), TIME_BITS);
        }

        if !(1..=MAX_UNITS).contains(&self.units) {
            return Err(Error::UnitCountField(self.units));
        }
        let u_field = match U_ENCODING {
            UnitCountEncoding::Count => self.units,
            UnitCountEncoding::CountMinusOne => self.units - 1,
        };
        w.write_bits(u64::from(u_field), UNITS_BITS);

        if !(1..=MAX_SLOTS).contains(&self.slots) {
            return Err(Error::SlotCount(usize::from(self.slots)));
        }
        w.write_bits(u64::from(self.slots - 1), SLOTS_BITS);

        match self.table {
            SlotTable::Preset(id) => {
                check_preset_slots(crate::rows::Preset::from_id(*id)?, self.slots)?;
                w.write_bits(u64::from(*id), PRESET_ID_BITS as usize);
            }
            SlotTable::Rows(rs) => {
                if self.slots == 1 {
                    return Err(Error::RowsFormSingleSlot);
                }
                if rs.len() != usize::from(self.slots) - 1 {
                    return bad(format!(
                        "S = {} needs {} rows; the table has {}",
                        self.slots,
                        self.slots - 1,
                        rs.len()
                    ));
                }
                for r in rs {
                    rows.write_row(w, self.units, r)?;
                }
            }
        }

        if let Some(marks) = self.own_wallet {
            if self.slots == 1 {
                return Err(Error::OwnWalletSingleSlot);
            }
            if marks.len() != usize::from(self.slots) - 1 {
                return bad(format!(
                    "the own-wallet field has {} marks for S = {}",
                    marks.len(),
                    self.slots
                ));
            }
            if marks.iter().all(|m| *m == OwnMark::Unmarked) {
                return Err(Error::OwnWalletNoMarks);
            }
            if own {
                for m in marks {
                    w.write_bits(u64::from(matches!(m, OwnMark::Marked { .. })), 1);
                }
                for m in marks {
                    if let OwnMark::Marked { open_consent } = m {
                        w.write_bits(u64::from(*open_consent), 1);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Which bits [`Header::encode_form`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The card's header, H.
    Card,
    /// The set id's form of it (spec §3 "Identity").
    SetId,
}

/// The card flags the set id's header form clears (spec §3 *Shapes*,
/// "Identity": "the horizon, bundle, seat-letter and every shape's
/// own-wallet flag cleared"); their fields (the horizon with its high bit, m
/// and the seat map, the bundle list) are omitted, and so is every shape's
/// own-wallet field. The path-convention flag, the shape table, the purpose
/// number and the rounds stay in.
pub const SET_ID_CLEARED_FLAGS: [usize; 3] = [
    card_flag::HORIZON,
    card_flag::BUNDLE,
    card_flag::SEAT_LETTER,
];

/// A header's field bits H (spec §3 "Card digest": "every field present on
/// the card in header order, **without** its alignment pad"), packed
/// MSB-first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderBits {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl HeaderBits {
    /// Lh, the length of H in bits.
    pub fn bit_len(&self) -> usize {
        self.bit_len
    }

    /// H packed MSB-first, the last byte zero-filled.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Bit `i` of H (`None` past its end).
    pub fn bit(&self, i: usize) -> Option<bool> {
        (i < self.bit_len).then(|| (self.bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
    }

    /// H as a string of `0` and `1`.
    pub fn to_bit_string(&self) -> String {
        (0..self.bit_len)
            .map(|i| if self.bit(i) == Some(true) { '1' } else { '0' })
            .collect()
    }

    /// The number of zero bits that pad H to a symbol boundary (0 … 4).
    pub fn pad_bits(&self) -> usize {
        (SYMBOL_BITS - self.bit_len % SYMBOL_BITS) % SYMBOL_BITS
    }

    /// H zero-padded to a codex32 symbol boundary, as 5-bit symbols (spec
    /// §3: "an epoch header, **padded to a 5-bit boundary**").
    pub fn to_symbols(&self) -> Vec<u8> {
        let n = self.bit_len.div_ceil(SYMBOL_BITS);
        (0..n)
            .map(|s| {
                (0..SYMBOL_BITS).fold(0u8, |acc, k| {
                    (acc << 1) | u8::from(self.bit(s * SYMBOL_BITS + k) == Some(true))
                })
            })
            .collect()
    }
}

/// A decoded header and where it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedHeader {
    /// The header.
    pub header: Header,
    /// Lh: the header's field bits, without the pad.
    pub bit_len: usize,
    /// The symbols the header and its pad take; the md1 payload starts at
    /// this symbol.
    pub symbols: usize,
    /// total_bits_k of each shape k < K − 1, as written (field (l)).
    pub total_bits: Vec<usize>,
}

/// Decodes the epoch header at the start of a card's data symbols (spec §3),
/// applying M4's decode rules (not the two flag rules M6 applies, see the
/// module doc), and checks its pad to the next symbol boundary is zero. The symbols after [`DecodedHeader::symbols`] are
/// the payload, untouched.
///
/// Never panics: any symbol list is either decoded or refused.
pub fn decode(symbols: &[u8], rows: &dyn RowCodec) -> Result<DecodedHeader, Error> {
    let mut w = BitWriter::new();
    for &s in symbols {
        if s >= 1 << SYMBOL_BITS {
            return Err(Error::SymbolOutOfRange(s));
        }
        w.write_bits(u64::from(s), SYMBOL_BITS);
    }
    let total = symbols.len() * SYMBOL_BITS;
    let bytes = w.into_bytes();
    let mut r = BitReader::with_bit_limit(&bytes, total);
    let (header, total_bits) = read_header(&mut r, rows)?;
    let bit_len = r.save_position();
    let pad = (SYMBOL_BITS - bit_len % SYMBOL_BITS) % SYMBOL_BITS;
    if read(&mut r, pad, "pad")? != 0 {
        return Err(Error::NonZeroPad);
    }
    Ok(DecodedHeader {
        header,
        bit_len,
        symbols: (bit_len + pad) / SYMBOL_BITS,
        total_bits,
    })
}

fn read(r: &mut BitReader<'_>, n: usize, field: &'static str) -> Result<u64, Error> {
    r.read_bits(n).map_err(|_| Error::HeaderTruncated(field))
}

fn read_bit(r: &mut BitReader<'_>, field: &'static str) -> Result<bool, Error> {
    Ok(read(r, 1, field)? == 1)
}

fn read_header(r: &mut BitReader<'_>, rows: &dyn RowCodec) -> Result<(Header, Vec<usize>), Error> {
    // The version first and alone, then the chunk flag, before any field.
    let version = read(r, VERSION_BITS as usize, "version")?;
    if version != u64::from(VERSION) {
        return Err(Error::UnknownVersion(version));
    }
    if read_bit(r, "chunk flag")? {
        return Err(crate::chunked::chunk_where_card(r));
    }
    // Each flag rule fires when its flag is read, before any later bit
    // (spec §3: "when the flag is read and before any later field").
    let mut f = [false; CARD_FLAG_COUNT];
    for i in 0..CARD_FLAG_COUNT {
        f[i] = read_bit(r, "flags")?;
        // Canonical rule 1 (fold J, slice J1), each when the later of its
        // two flags is read.
        if i == card_flag::ADDENDUM && f[i] && f[card_flag::SUCCESSOR] {
            return Err(Error::SuccessorAndAddendum);
        }
        if i == card_flag::SHAPE_TABLE && f[card_flag::ADDENDUM] && !f[i] {
            return Err(Error::AddendumWithoutShapeTable);
        }
        if i == card_flag::BUNDLE && f[card_flag::ADDENDUM] && f[i] {
            return Err(Error::AddendumWithBundle);
        }
        if i == card_flag::PATH_CONVENTION && !f[i] {
            if f[card_flag::SUCCESSOR] {
                return Err(Error::SuccessorWithoutConvention);
            }
            if f[card_flag::ADDENDUM] {
                return Err(Error::AddendumWithoutConvention);
            }
        }
        // Canonical rule 2: the shape table needs the path convention.
        if i == card_flag::PATH_CONVENTION && f[card_flag::SHAPE_TABLE] && !f[i] {
            return Err(Error::ShapeTableWithoutConvention);
        }
        if i == card_flag::ROUNDS && f[i] && !f[card_flag::PATH_CONVENTION] {
            return Err(Error::RoundsWithoutConvention);
        }
    }

    let horizon = if f[card_flag::HORIZON] {
        // Spec §3 *Horizon* (W-14 stage 1): the 5 low bits, then the high
        // bit, both read as the horizon field; the value is the 5 bits plus
        // 32 × the high bit, refused below 11 once both parts are read.
        let low = read(r, HORIZON_BITS, "horizon")? as u8;
        let high = read_bit(r, "horizon")?;
        let y = low + if high { 32 } else { 0 };
        if y < HORIZON_MIN {
            return Err(Error::HorizonTooSmall(y));
        }
        Some(y)
    } else {
        None
    };

    // The link fields (fold J, slice J1), straight after the horizon field.
    let link = if f[card_flag::SUCCESSOR] {
        let pred_digest = read(r, LINK_ID_BITS, "pred_digest")?.to_be_bytes();
        let pred_set_id = read(r, LINK_ID_BITS, "pred_set_id")?.to_be_bytes();
        Some(CardLink::Successor {
            pred_digest,
            pred_set_id,
        })
    } else if f[card_flag::ADDENDUM] {
        let parent_set_id = read(r, LINK_ID_BITS, "parent_set_id")?.to_be_bytes();
        let sigma_base = read(r, SIGMA_BASE_BITS, "σ_base")? as u8;
        if sigma_base == 0 {
            return Err(Error::SigmaBaseZero);
        }
        let n_new = read(r, NEW_SEAT_BITS, "n_new")? as u8;
        Some(CardLink::Addendum {
            parent_set_id,
            sigma_base,
            n_new,
        })
    } else {
        None
    };
    let addendum = f[card_flag::ADDENDUM];

    let (k_count, s_total) = if f[card_flag::SHAPE_TABLE] {
        let k = read(r, SHAPE_COUNT_BITS, "K")? as usize + 1;
        let t = read(r, SLOT_TOTAL_BITS, "S_total")? as u32 + 1;
        (k, Some(t))
    } else {
        (1, None)
    };

    let mut shapes = Vec::with_capacity(k_count);
    let mut lengths = Vec::with_capacity(k_count - 1);
    for k in 0..k_count {
        let s = read_shape(r, rows)?;
        let mapping = if k >= 1 || addendum {
            let n = read(r, SHAPE_SEAT_COUNT_BITS, "n")? as u8 + 1;
            let mut m = Vec::with_capacity(usize::from(n));
            for _ in 0..n {
                let seat = read(r, CARD_SEAT_BITS, "seat mapping")? as u8;
                // Canonical rule 4: two equal mapping entries.
                if m.contains(&seat) {
                    return Err(Error::ShapeMappingRepeat { shape: k, seat });
                }
                m.push(seat);
            }
            Some((n, m))
        } else {
            None
        };
        if k + 1 < k_count {
            lengths.push(read_varint_minimal(r, TOTAL_BITS_FIELD)? as usize);
        }
        shapes.push((s, mapping));
    }

    // Canonical rule 2, once every S_k is read.
    let sum: u32 = shapes.iter().map(|(s, _)| u32::from(s.slots)).sum();
    let room = match (s_total, link) {
        (None, _) => 0,
        // On an addendum (spec §3 canonical rule 2, fold J slice J1): S_total
        // < σ_base + Σ S_k in place of S_total < Σ S_k, and no K = 1 clause.
        (Some(t), Some(CardLink::Addendum { sigma_base, .. })) => {
            let first = u32::from(sigma_base);
            if t < first + sum {
                return Err(Error::AddendumSlotsBeyondTotal {
                    total: t,
                    first,
                    last: first + sum - 1,
                });
            }
            (t - sum) as u16
        }
        (Some(t), _) if t < sum => {
            return Err(Error::SlotTotalBelowShapes { total: t, sum });
        }
        (Some(t), _) if k_count == 1 && t == sum => return Err(Error::ShapeTableNotCanonical),
        (Some(t), _) => (t - sum) as u16,
    };

    let seat_map = if f[card_flag::SEAT_LETTER] {
        SeatMap::Identity
    } else {
        let m = read(r, SEAT_COUNT_BITS, "m")? as usize + 1;
        // Canonical rule 5 on an addendum (fold J, slice J1): `n_new` > m,
        // when m is read.
        if let Some(CardLink::Addendum { n_new, .. }) = link {
            if usize::from(n_new) > m {
                return Err(Error::AddendumNewSeats { n_new, m });
            }
        }
        let mut letters = Vec::with_capacity(m);
        for _ in 0..m {
            letters.push(read(r, LETTER_BITS, "seat map")? as u8);
        }
        if is_identity(&letters) {
            return Err(Error::WrittenIdentityMap);
        }
        SeatMap::Written(letters)
    };

    let bundle = if f[card_flag::BUNDLE] {
        let n = read(r, BUNDLE_COUNT_BITS, "bundle count")? as usize + 1;
        let mut entries = Vec::with_capacity(n);
        for i in 0..n {
            entries.push(read_bundle_entry(r)?);
            check_bundle_entry(&entries, i)?;
        }
        check_bundle_order(&entries)?;
        Some(entries)
    } else {
        None
    };

    // Spec §3 *Purpose number on the card*: version 0 writes 270028, and a
    // decoder refuses any other value (*default*, review r132 M-2, M-3).
    if f[card_flag::PATH_CONVENTION] {
        let pr = read_varint_minimal(r, PURPOSE_FIELD)?;
        if pr != crate::layout::PURPOSE_NUMBER {
            return Err(Error::PurposeNumber(pr));
        }
    }

    let rounds = if f[card_flag::ROUNDS] {
        let n = read(r, ROUND_COUNT_BITS, "rounds count")? as usize + 1;
        let mut out = Vec::with_capacity(n);
        let mut prev: Option<u8> = None;
        for _ in 0..n {
            let seat = read(r, ROUND_SEAT_BITS, "rounds seat")? as u8;
            let round = read_varint_minimal(r, "round")?;
            let e = SeatRound { seat, round };
            check_round(prev, e)?;
            prev = Some(seat);
            out.push(e);
        }
        Some(out)
    } else {
        None
    };

    let mut shapes = shapes.into_iter();
    let (s0, m0) = shapes.next().expect("K ≥ 1");
    let more_shapes = shapes
        .map(|(s, m)| {
            let (n, mapping) = m.expect("k ≥ 1 reads its mapping");
            ShapeHeader {
                axis: s.axis,
                units: s.units,
                slots: s.slots,
                table: s.table,
                own_wallet: s.own_wallet,
                n,
                mapping,
            }
        })
        .collect();
    Ok((
        Header {
            axis: s0.axis,
            horizon,
            units: s0.units,
            slots: s0.slots,
            table: s0.table,
            own_wallet: s0.own_wallet,
            seat_map,
            bundle,
            path_convention: f[card_flag::PATH_CONVENTION],
            rounds,
            more_shapes,
            room,
            link,
            shape0_mapping: m0.map(|(_, m)| m),
        },
        lengths,
    ))
}

/// One shape block's fields (a) … (i) as read.
struct ReadShape {
    axis: EpochAxis,
    units: u8,
    slots: u8,
    table: SlotTable,
    own_wallet: Option<Vec<OwnMark>>,
}

/// Reads a shape block's fields (a) … (i) (spec §3 *Shapes*), each rule
/// firing as its field is read.
fn read_shape(r: &mut BitReader<'_>, rows: &dyn RowCodec) -> Result<ReadShape, Error> {
    let mut f = [false; SHAPE_FLAG_COUNT];
    for b in f.iter_mut() {
        *b = read_bit(r, "shape flags")?;
    }
    let mut axis = EpochAxis::none();
    if f[shape_flag::DELTA_BLOCKS] {
        let d = read_varint_minimal(r, "delta_blocks")?;
        if d == 0 {
            return Err(Error::DeltaZero("height"));
        }
        axis.delta_height = Some(d);
    }
    if f[shape_flag::DELTA_SECONDS] {
        let d = read(r, TIME_BITS, "delta_seconds")? as u32;
        if d == 0 {
            return Err(Error::DeltaZero("time"));
        }
        axis.delta_time = Some(d);
    }
    if f[shape_flag::ANCHOR_HEIGHT] {
        let a = read_varint_minimal(r, "anchor_height")?;
        if !ANCHOR_HEIGHT_RANGE.contains(&a) {
            return Err(Error::AnchorHeightRange(a));
        }
        axis.anchor_height = Some(a);
    }
    if f[shape_flag::ANCHOR_TIME] {
        let a = read(r, TIME_BITS, "anchor_time")? as u32;
        if !ANCHOR_TIME_RANGE.contains(&a) {
            return Err(Error::AnchorTimeRange(a));
        }
        axis.anchor_time = Some(a);
    }

    let u_field = read(r, UNITS_BITS, "U")? as u8;
    let units = match U_ENCODING {
        UnitCountEncoding::Count => u_field,
        UnitCountEncoding::CountMinusOne => u_field + 1,
    };
    if !(1..=MAX_UNITS).contains(&units) {
        return Err(Error::UnitCountField(units));
    }
    let slots = read(r, SLOTS_BITS, "S")? as u8 + 1;

    let table = if f[shape_flag::PRESET] {
        let id = read(r, PRESET_ID_BITS as usize, "preset id")? as u8;
        check_preset_slots(crate::rows::Preset::from_id(id)?, slots)?;
        SlotTable::Preset(id)
    } else {
        // Spec §5b: "rows form with S = 1 equals `none`'s expansion and is
        // refused (D" — decidable here, before any row.
        if slots == 1 {
            return Err(Error::RowsFormSingleSlot);
        }
        let mut rs = Vec::with_capacity(usize::from(slots) - 1);
        for _ in 1..slots {
            rs.push(rows.read_row(r, units)?);
        }
        SlotTable::Rows(rs)
    };

    let own_wallet = if f[shape_flag::OWN_WALLET] {
        if slots == 1 {
            return Err(Error::OwnWalletSingleSlot);
        }
        let mut marked = Vec::with_capacity(usize::from(slots) - 1);
        for _ in 1..slots {
            marked.push(read_bit(r, "own-wallet marks")?);
        }
        if !marked.iter().any(|&m| m) {
            return Err(Error::OwnWalletNoMarks);
        }
        let mut marks = Vec::with_capacity(marked.len());
        for m in marked {
            marks.push(if m {
                OwnMark::Marked {
                    open_consent: read_bit(r, "own-wallet consents")?,
                }
            } else {
                OwnMark::Unmarked
            });
        }
        Some(marks)
    } else {
        None
    };
    Ok(ReadShape {
        axis,
        units,
        slots,
        table,
        own_wallet,
    })
}

/// `none`'s own S is 1 on every template, so an S ≠ 1 beside it is refused
/// as the preset id is read (spec §3 "Canonical bytes (D)": "an S that
/// disagrees with the preset's own S"; M5 review n2). `classic`'s own S needs
/// the template and is [`crate::rows::resolve`]'s.
fn check_preset_slots(p: crate::rows::Preset, slots: u8) -> Result<(), Error> {
    if p == crate::rows::Preset::None && slots != 1 {
        return Err(Error::PresetSlotMismatch {
            preset: p.name(),
            slots,
            expected: 1,
        });
    }
    Ok(())
}

fn check_letter(l: u8) -> Result<(), Error> {
    if l >= 1 << LETTER_BITS {
        return Err(Error::HeaderEncode(format!(
            "letter {l} does not fit {LETTER_BITS} bits"
        )));
    }
    Ok(())
}

/// The bundle-list rules that need only the list (spec §3: "a repeated
/// entry … is refused, and so is a child entry whose child letter equals its
/// own (parent's) letter"; "a second kind-2 entry with the child flag"),
/// applied to entry `i` against entries `0 … i − 1`.
fn check_bundle_entry(entries: &[BundleEntry], i: usize) -> Result<(), Error> {
    let e = &entries[i];
    if entries[..i].contains(e) {
        return Err(Error::BundleRepeat(i));
    }
    if let Some((letter, c)) = e.child() {
        if c.child_letter == letter {
            return Err(Error::BundleChildLetterIsParent(letter));
        }
        if entries[..i].iter().any(|p| p.child().is_some()) {
            return Err(Error::BundleTwoChildEntries);
        }
    }
    Ok(())
}

/// Spec §3 "Entry order (D)": the entries in strictly ascending order of
/// their encoded bits, compared MSB-first as bit strings (so by kind first).
/// Checked once the list is read, after every per-entry rule
/// ([`check_bundle_entry`]) and before the rounds field (errata E30: the
/// own-set-id and two-seats rules run later, at the checklist's step 3).
fn check_bundle_order(entries: &[BundleEntry]) -> Result<(), Error> {
    let bits = entries
        .iter()
        .map(entry_bits)
        .collect::<Result<Vec<_>, Error>>()?;
    for k in 1..bits.len() {
        if bits[k] <= bits[k - 1] {
            return Err(Error::BundleOrder(k));
        }
    }
    Ok(())
}

/// A bundle entry's encoded bits, MSB-first (the order key of spec §3
/// "Entry order": entries are self-delimiting, so no entry's bits are a
/// prefix of another's, and `Vec<bool>`'s lexicographic order is the
/// spec's). Refuses an entry the writer refuses.
pub fn entry_bits(e: &BundleEntry) -> Result<Vec<bool>, Error> {
    let mut w = BitWriter::new();
    write_bundle_entry(&mut w, e)?;
    let n = w.bit_len();
    let bytes = w.into_bytes();
    Ok((0..n)
        .map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
        .collect())
}

fn read_bundle_entry(r: &mut BitReader<'_>) -> Result<BundleEntry, Error> {
    match read(r, BUNDLE_KIND_BITS, "bundle kind")? {
        0 => Ok(BundleEntry::Card {
            set_id_prefix: read(r, ID_PREFIX_BITS, "bundle set id")? as u32,
        }),
        1 => Ok(BundleEntry::Md1 {
            policy_id_prefix: read(r, ID_PREFIX_BITS, "bundle policy id")? as u32,
        }),
        2 => {
            let seed = if read_bit(r, "bundle held")? {
                AccountSeed::Held
            } else {
                let letter = read(r, LETTER_BITS, "bundle letter")? as u8;
                let child = if read_bit(r, "bundle child flag")? {
                    let length = if read_bit(r, "bundle child length")? {
                        ChildLength::Words24
                    } else {
                        ChildLength::Words12
                    };
                    let index = read(r, CHILD_INDEX_BITS, "bundle child index")? as u8;
                    let child_letter = read(r, LETTER_BITS, "bundle child letter")? as u8;
                    Some(Child {
                        length,
                        index,
                        child_letter,
                    })
                } else {
                    None
                };
                AccountSeed::Letter { letter, child }
            };
            let purpose = Purpose::from_code(read(r, PURPOSE_BITS, "bundle purpose")?);
            let account = read_varint_minimal(r, "bundle account")?;
            Ok(BundleEntry::Account {
                seed,
                purpose,
                account,
            })
        }
        k => Err(Error::BundleKind(k as u8)),
    }
}

fn write_bundle_entry(w: &mut BitWriter, e: &BundleEntry) -> Result<(), Error> {
    match e {
        BundleEntry::Card { set_id_prefix } => {
            w.write_bits(0, BUNDLE_KIND_BITS);
            w.write_bits(u64::from(*set_id_prefix), ID_PREFIX_BITS);
        }
        BundleEntry::Md1 { policy_id_prefix } => {
            w.write_bits(1, BUNDLE_KIND_BITS);
            w.write_bits(u64::from(*policy_id_prefix), ID_PREFIX_BITS);
        }
        BundleEntry::Account {
            seed,
            purpose,
            account,
        } => {
            w.write_bits(2, BUNDLE_KIND_BITS);
            match seed {
                AccountSeed::Held => w.write_bits(1, 1),
                AccountSeed::Letter { letter, child } => {
                    w.write_bits(0, 1);
                    check_letter(*letter)?;
                    w.write_bits(u64::from(*letter), LETTER_BITS);
                    match child {
                        None => w.write_bits(0, 1),
                        Some(c) => {
                            w.write_bits(1, 1);
                            w.write_bits(u64::from(c.length == ChildLength::Words24), 1);
                            if c.index >= 1 << CHILD_INDEX_BITS {
                                return Err(Error::HeaderEncode(format!(
                                    "child index {} does not fit {CHILD_INDEX_BITS} bits",
                                    c.index
                                )));
                            }
                            w.write_bits(u64::from(c.index), CHILD_INDEX_BITS);
                            check_letter(c.child_letter)?;
                            w.write_bits(u64::from(c.child_letter), LETTER_BITS);
                        }
                    }
                }
            }
            w.write_bits(purpose.code(), PURPOSE_BITS);
            write_varint_checked(w, *account, "bundle account")?;
        }
    }
    Ok(())
}

/// The rounds rules (spec §3: "seats strictly ascending; a round of 0
/// (absent means 0); … 32·r + i ≥ 2²⁹").
fn check_round(prev: Option<u8>, e: SeatRound) -> Result<(), Error> {
    if prev.is_some_and(|p| e.seat <= p) {
        return Err(Error::RoundsUnsorted(e.seat));
    }
    if e.round == 0 {
        return Err(Error::RoundZero(e.seat));
    }
    if 32 * u64::from(e.round) + u64::from(e.seat) > u64::from(VARINT_MAX) {
        return Err(Error::RoundOverflow {
            seat: e.seat,
            round: e.round,
        });
    }
    Ok(())
}

/// The length in bits of `v`'s minimal md1 LP4-ext encoding.
pub fn varint_len(v: u32) -> usize {
    let needed = (32 - v.leading_zeros()) as usize;
    if needed <= 14 { 4 + needed } else { 8 + needed }
}

/// Reads an md1 LP4-ext varint and refuses a non-minimal one (spec §3
/// "Canonical bytes": "a non-minimal varint … refused").
pub fn read_varint_minimal(r: &mut BitReader<'_>, field: &'static str) -> Result<u32, Error> {
    let start = r.save_position();
    let v = md_codec::varint::read_varint(r).map_err(|_| Error::HeaderTruncated(field))?;
    if r.save_position() - start != varint_len(v) {
        return Err(Error::NonMinimalVarint(field));
    }
    Ok(v)
}

/// Writes an md1 LP4-ext varint, refusing a value above 2²⁹ − 1.
pub fn write_varint_checked(w: &mut BitWriter, v: u32, field: &'static str) -> Result<(), Error> {
    if v > VARINT_MAX {
        return Err(Error::HeaderEncode(format!(
            "{field} {v} exceeds the varint's 2^29 - 1"
        )));
    }
    md_codec::varint::write_varint(w, v).map_err(|e| Error::HeaderEncode(format!("{field}: {e}")))
}

/// A seed letter's name (spec §5c: "0 = A … 15 = P"); `?` for a value that
/// is not a 4-bit letter.
pub fn letter_char(l: u8) -> char {
    if l < 16 { char::from(b'A' + l) } else { '?' }
}
