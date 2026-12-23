//! Layout inputs: the provisional ones (plan D6) and the ruled ones.
//!
//! Every value the spec leaves open lives here as a `PROVISIONAL_*` item,
//! registered in [`PROVISIONAL`] with the open question that closes it. None
//! is open now: **Q35 is closed** (owner 2026-10-05, spec PR 35: the purpose
//! number is on the card, and version 0 writes 270028, [`PURPOSE_NUMBER`]),
//! so its constant is normative, its registry item and its vector tags are
//! retired, as Q1's were (spec PR 28).
//!
//! **Q1 is closed** (owner ruling "Keep both", 2026-10-04, spec PR 28): the
//! header's format version. The version rule (`SPEC_versioning_v0_1.md`)
//! made it 5 bits, value 1, with no reserved version ([`VERSION_BITS`],
//! [`VERSION`]); the set id is `SHA-256("mr1/set" ‖ preimage)` cut to 8 bytes
//! ([`SET_ID_HASH`], [`SET_ID_TAG`], [`SET_ID_BYTES`]). As Q11's were, these
//! constants are normative and carry no `PROVISIONAL_` prefix, and no vector
//! is tagged Q1. (U's encoding is normative since spec `5a12acd`:
//! [`U_ENCODING`].)
//!
//! **Q11 is closed** (owner ruling 2026-09-29, spec PR 6 at `e69c7f1`, §3
//! *Chunked form*): the row layout, the preset ids and the chunk layout the
//! build used are ruled; a chunk header opens with the card's version and a
//! chunk flag (the version rule). Their constants below are normative and carry no
//! `PROVISIONAL_` prefix (build item (4)). [`Question::Q11`] remains for Q11's
//! one open owner sub-item (the `--no-fingerprints` capacity lever, M13a and
//! M13b), which no layout value depends on.
//!
//! A question opened later lives here the same way, and every test vector
//! that depends on it is tagged with its question in the corpus manifest
//! ([`crate::corpus`]).

use serde::{Deserialize, Serialize};

/// An open spec question a provisional value (and every vector built on it)
/// depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Question {
    /// Closed for the layout by the owner's ruling (spec PR 6); kept for its
    /// open sub-item, the `--no-fingerprints` capacity lever (M13a, M13b).
    Q11,
}

impl Question {
    /// Whether a v0.1.0 corpus may still carry this tag (plan §4: `Q11` may
    /// not; Q1 and Q35, closed, have their tags retired).
    pub fn allowed_in_final_corpus(self) -> bool {
        match self {
            Question::Q11 => false,
        }
    }
}

impl std::fmt::Display for Question {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Question::Q11 => "Q11",
        })
    }
}

/// One registered provisional item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionalItem {
    /// The constant's name in this module.
    pub name: &'static str,
    /// The question whose closing fixes it.
    pub question: Question,
}

/// How the header writes the unit count U (spec §3: "U, the unit count (5
/// bits, 1…16"), **written as its value, not U − 1**; normative since spec
/// `5a12acd`, stress-2 ENCODING M3; it was Q1's before).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitCountEncoding {
    /// The field holds U itself (1 … 16).
    Count,
    /// The field holds U − 1 (0 … 15), as S is written.
    CountMinusOne,
}

/// How a chunked `mr1` lays out its chunks (spec §3 *Chunked form*;
/// [`crate::chunked`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkLayout {
    /// md-codec's md1 chunk-header field widths (`chunk.rs` `ChunkHeader`: a
    /// 5-bit version, a chunked flag, a 20-bit chunk-set id, a 6-bit count − 1
    /// and a 6-bit index, 38 bits), each followed by a whole-byte slice of the
    /// card's **content**: the header's symbols, then P, then the zero bits
    /// to the next byte boundary (0 to 7, exact). The version value (1), the
    /// chunk-set id's hash and the slicing are mr's own (spec §3 *Chunked
    /// form*).
    MdCodecChunkHeader,
}

/// The order of a row's U-bit change mask (ruled with Q11, spec §5b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowMaskOrder {
    /// The first bit read is unit 0's, the last unit U − 1's (unit order,
    /// MSB-first).
    UnitZeroFirst,
}

/// Where a changed unit's opcode and argument sit in a row (ruled with Q11,
/// spec §5b: "a U-bit mask of the units it changes, then, for each changed
/// unit, a 4-bit opcode and its argument").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowFieldOrder {
    /// After the mask, each changed unit in unit order: its 4-bit opcode,
    /// then its argument (if the operation takes one).
    OpcodeThenArgumentPerUnit,
}

/// Width in bits of the header's format version field (normative, spec §3;
/// Q1 closed by the owner, 2026-10-04).
pub const VERSION_BITS: u32 = 5;

/// The one version this release writes and reads, on a single card and on
/// every chunk (`SPEC_versioning_v0_1.md`: the version number stands first
/// and alone).
pub const VERSION: u8 = 1;

/// The header's encoding of U: U itself, a normative constant, outside the
/// provisional set (spec §3: "written as its value, not U − 1 … a U of 0 or
/// of 17 … 31 is refused (D) when U is read").
pub const U_ENCODING: UnitCountEncoding = UnitCountEncoding::Count;

/// How the set id is hashed from its preimage (spec §3 "Identity",
/// normative since the owner closed §9 Q1, 2026-10-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetIdHash {
    /// `SHA-256(SET_ID_TAG ‖ preimage)`, the first
    /// [`SET_ID_BYTES`] bytes kept: SHA-256 with a byte prefix
    /// (not BIP-340 tagged hashing), the card digest's own construction with
    /// its own domain prefix.
    PrefixedSha256,
}

/// The set-id hash construction (spec §3 "Identity").
pub const SET_ID_HASH: SetIdHash = SetIdHash::PrefixedSha256;

/// Domain tag of the set-id hash, `SHA-256(tag ‖ preimage)`, those 7 ASCII
/// bytes, mirroring the card digest's `"mr1/card"` (spec §3 "Identity").
pub const SET_ID_TAG: &[u8] = b"mr1/set";

/// Bytes of the set-id hash kept: 8, 64 bits (spec §3 "Identity").
pub const SET_ID_BYTES: usize = 8;

/// Width in bits of the preset id (ruled with Q11; two presets, `none` and
/// `classic`).
pub const PRESET_ID_BITS: u32 = 2;

/// The preset id of `none` (ruled with Q11; spec §5b lists `none` first).
pub const PRESET_ID_NONE: u8 = 0;

/// The preset id of `classic` (ruled with Q11).
pub const PRESET_ID_CLASSIC: u8 = 1;

/// Width in bits of the shape table's K − 1 field (spec §3 *Shapes*: "K−1
/// 3 bits"; *default*).
pub const SHAPE_COUNT_BITS: usize = 3;

/// The most shapes a card carries (spec §3 *Shapes*: "K shapes (1 … 8,
/// *default*)").
pub const MAX_SHAPES: usize = 1 << SHAPE_COUNT_BITS;

/// Width in bits of the shape table's S_total − 1 field (spec §3 *Shapes*:
/// "S_total−1 8 bits"; *default*).
pub const SLOT_TOTAL_BITS: usize = 8;

/// The most slots a card has in all, room included (spec §3 *Shapes*:
/// "S_total ≤ 256").
pub const MAX_SLOT_TOTAL: u32 = 1 << SLOT_TOTAL_BITS;

/// Width in bits of a shape k ≥ 1's n_k − 1 field (spec §3 *Shapes*, field
/// (j): "n_k − 1, 5 bits").
pub const SHAPE_SEAT_COUNT_BITS: usize = 5;

/// Width in bits of one card seat in a shape's mapping (spec §3 *Shapes*,
/// field (k): "seat mapping, 5 bits × n_k").
pub const CARD_SEAT_BITS: usize = 5;

/// The room `create` reserves by default (spec §3 *Shapes*: "`create`
/// reserves 16 by default, *default*"; plan D8). `upgrade` reserves none.
pub const CREATE_ROOM: u16 = 16;

/// Domain prefix of a shape's display id, `SHA-256("mr1/shape" ‖ B_k)` cut
/// to 32 bits (spec §3 *Shapes*, "Per-shape display id"; *default*).
pub const SHAPE_ID_TAG: &[u8] = b"mr1/shape";

/// The bit order of a row's change mask (ruled with Q11).
pub const ROW_MASK_ORDER: RowMaskOrder = RowMaskOrder::UnitZeroFirst;

/// The order of a row's opcodes and arguments (ruled with Q11).
pub const ROW_FIELD_ORDER: RowFieldOrder = RowFieldOrder::OpcodeThenArgumentPerUnit;

/// Width in bits of a chunk header's chunk-set id (md-codec's width).
pub const CHUNK_SET_ID_BITS: usize = 20;

/// Width in bits of a chunk header's count field, which holds count − 1
/// (md-codec's width): a chunked card has at most 64 chunks.
pub const CHUNK_COUNT_BITS: usize = 6;

/// Width in bits of a chunk header's index field (md-codec's width).
pub const CHUNK_INDEX_BITS: usize = 6;

/// The fewest chunks a chunked card has: count = max(2, ⌈len / 45⌉), and one
/// string is always a single-string card (spec §3 *Chunked form*).
pub const CHUNK_COUNT_MIN: u8 = 2;

/// Domain prefix of the chunk-set id's hash (spec §3): the id is the first
/// [`CHUNK_SET_ID_BITS`] bits of `SHA-256(tag ‖ content)`, where
/// content is the reassembled card content (header symbols ‖ P ‖ pad, whole
/// bytes). SHA-256 with a byte prefix, as the set id's
/// [`SetIdHash::PrefixedSha256`].
pub const CHUNK_SET_ID_TAG: &[u8] = b"mr1/chunks";

/// Bits of a chunk header: 5 + 1 + 20 + 6 + 6 = 38, md-codec's: the version
/// every `mr1` string starts with, the chunk flag, the set id, count and index.
pub const CHUNK_HEADER_BITS: usize =
    VERSION_BITS as usize + 1 + CHUNK_SET_ID_BITS + CHUNK_COUNT_BITS + CHUNK_INDEX_BITS;

/// The most content bytes one chunk carries: the whole bytes that fit
/// one string's 80 data symbols after the chunk header, (400 − 38) / 8 = 45.
pub const CHUNK_BYTES_MAX: usize = (80 * 5 - CHUNK_HEADER_BITS) / 8;

/// The card's **purpose number** `Pr`, used hardened as the first component
/// of `m/Pr'/coin'/(32·r + i)'` (spec §3 *Purpose number on the card*; owner
/// 2026-10-05: "270028 works for me, it's bg002h, my bitcoin talk username in
/// code", closing §9 Q35). Every release of version 0 writes it in the header
/// after the bundle list, before the rounds field, as an md1 LP4-ext varint,
/// 27 bits, and a decoder refuses any other value
/// ([`crate::Error::PurposeNumber`]). Frozen per version (spec §3
/// "Versioning"). It replaces the build's placeholder 499 (plan D13).
pub const PURPOSE_NUMBER: u32 = 270_028;

/// The provisional purpose number a pre-release build minted its keys at
/// (plan D13, retired by spec PR 35): no release reads or writes it; it is
/// named only to tell a pre-release plate or record from another round's
/// (errata E55 R5-3).
pub const PRE_RELEASE_PURPOSE: u32 = 499;

/// The card digest's domain tag (spec §3 "Card digest": `"mr1/card"`, those
/// 8 ASCII bytes). Frozen, not provisional.
pub const CARD_DIGEST_TAG: &[u8; 8] = b"mr1/card";

/// Every `PROVISIONAL_*` item and the question that closes it: none since
/// Q35 closed (spec PR 35).
pub const PROVISIONAL: &[ProvisionalItem] = &[];

const _: () = assert!(PURPOSE_NUMBER < (1 << 31));
const _: () = assert!(SET_ID_BYTES * 8 == 64);
const _: () = assert!(PRESET_ID_NONE != PRESET_ID_CLASSIC);
const _: () = assert!(PRESET_ID_NONE < (1 << PRESET_ID_BITS));
const _: () = assert!(PRESET_ID_CLASSIC < (1 << PRESET_ID_BITS));
const _: () = assert!(CHUNK_HEADER_BITS == 38);
const _: () = assert!(CHUNK_BYTES_MAX == 45);
const _: () = assert!(CHUNK_COUNT_MIN >= 2);
