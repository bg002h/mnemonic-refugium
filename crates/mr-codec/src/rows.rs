//! Rows and slot-table presets (spec §5a "The slot table", §5b "Presets";
//! plan M5).
//!
//! Three layers, each usable alone:
//!
//! - **The row codec** ([`CardRows`], a [`RowCodec`]): a row's bits, read and
//!   written with the header (spec §5b "Size": "a U-bit mask of the units it
//!   changes, then, for each changed unit, a 4-bit opcode and its argument").
//!   It needs only U, so it refuses what it can without the template: codes
//!   10–15, arguments out of range, non-minimal varints, a truncated row.
//! - **The table on a template** ([`resolve`]): the decode side. It expands a
//!   preset over the template's unit list (M3's walk), refuses an S that
//!   disagrees with the preset's own S, rows that equal a preset's expansion,
//!   and every row that breaks a structural rule of §5a (spec §4 D). The
//!   header decoder refuses the rows form with S = 1 itself, as it is read.
//! - **The writer** ([`canonical_table`], [`writer_table`]): rows → the
//!   canonical form (spec §5b: "`create` writes a table with no rows as
//!   preset `none`"), and the policy refusals (P) of `create` and `upgrade`
//!   that need only the rows: an all-keep row, `classic` with no lock, a row
//!   with no spending path.
//!
//! **Not here.** The rules that need the header's epoch axis (an
//! add-deadline or to-deadline of a kind with no deadline function; a delta
//! absent for a kind some slot produces) are M6's checklist, which builds an
//! [`Evaluator::from_walk`] from the resolved rows (it keeps every other slot
//! of a card with a no-path row, which is P, not D); U against the walk's
//! unit count is M6's too, and comes before [`resolve`]. The row check of members (well-typed, non-malleable, no mixing,
//! limits, duplicate rows) is M9's.
//!
//! Ruled by the owner's Q11 ruling (2026-09-29; plan D6): the mask's bit order
//! ([`ROW_MASK_ORDER`]), where each changed unit's opcode and
//! argument sit ([`ROW_FIELD_ORDER`]), and the preset ids
//! ([`PRESET_ID_NONE`], [`PRESET_ID_CLASSIC`]). The
//! 4-bit opcode, its numbering, zigzag and the LP4-ext varint are the spec's.

use md_codec::bitstream::{BitReader, BitWriter};

use crate::Error;
use crate::eval::{EpochAxis, Evaluator, Op, Row, check_op_argument, check_op_structure};
use crate::header::{RowCodec, SlotTable, read_varint_minimal, varint_len, write_varint_checked};
use crate::layout::{
    PRESET_ID_CLASSIC, PRESET_ID_NONE, ROW_FIELD_ORDER, ROW_MASK_ORDER, RowFieldOrder, RowMaskOrder,
};
use crate::walk::{Unit, Walk};

/// Width of a row opcode (spec §5b: "a 4-bit opcode").
pub const OPCODE_BITS: usize = 4;

/// The opcodes in use, 0 … 9 (spec §5b); codes 10 … 15 are refused.
pub const OPCODES_IN_USE: u8 = 10;

/// The most slots a card has (spec §4 D: "More than 32 slots").
const MAX_SLOTS: usize = 32;

/// Zigzag, `(n << 1) ^ (n >> 63)` (spec §5b; 0 → 0, −1 → 1, 1 → 2).
pub fn zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

/// The inverse of [`zigzag`].
pub fn unzigzag(z: u64) -> i64 {
    ((z >> 1) as i64) ^ -((z & 1) as i64)
}

/// How an operation's argument is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arg {
    /// No argument (off, open).
    None,
    /// An unsigned varint (the waits).
    Unsigned,
    /// A zigzag varint (scale's k, the j of shift, to-deadline, add-deadline).
    Signed,
}

fn arg_kind(opcode: u8) -> Arg {
    match opcode {
        0 | 5 => Arg::None,
        2 | 3 | 6 => Arg::Unsigned,
        _ => Arg::Signed,
    }
}

/// The operation of `opcode` (0 … 9) with argument `a`.
fn op_of(opcode: u8, a: i64) -> Op {
    match opcode {
        0 => Op::Off,
        1 => Op::Scale(a),
        2 => Op::SetWait(a),
        3 => Op::AddWait(a),
        4 => Op::Shift(a),
        5 => Op::Open,
        6 => Op::ToWait(a),
        7 => Op::ToDeadline(a),
        8 => Op::AddDeadlineHeight(a),
        _ => Op::AddDeadlineTime(a),
    }
}

/// An operation's argument, if it takes one.
fn arg_of(op: Op) -> Option<i64> {
    match op {
        Op::Keep | Op::Off | Op::Open => None,
        Op::Scale(a)
        | Op::SetWait(a)
        | Op::AddWait(a)
        | Op::Shift(a)
        | Op::ToWait(a)
        | Op::ToDeadline(a)
        | Op::AddDeadlineHeight(a)
        | Op::AddDeadlineTime(a) => Some(a),
    }
}

fn arg_refused(op: Op, reason: String) -> Error {
    Error::RowArgument {
        op: op.to_string(),
        reason,
    }
}

/// The varint an operation's argument is written as (its range checked).
fn arg_field(op: Op) -> Result<Option<u32>, Error> {
    check_op_argument(op).map_err(|r| arg_refused(op, r))?;
    let Some(code) = op.opcode() else {
        return Ok(None);
    };
    let Some(a) = arg_of(op) else {
        return Ok(None);
    };
    let v = match arg_kind(code) {
        Arg::None => return Ok(None),
        Arg::Unsigned => u64::try_from(a).ok(),
        Arg::Signed => Some(zigzag(a)),
    };
    // In range, every argument is below 2^18, far under the varint's 2^29.
    v.and_then(|v| u32::try_from(v).ok())
        .map(Some)
        .ok_or_else(|| arg_refused(op, "the argument does not fit a varint".into()))
}

/// The row layout of the card (spec §5b; the ruled order, Q11 closed): a U-bit
/// change mask, unit 0's bit first, then per changed unit in unit order its
/// 4-bit opcode and its argument, an LP4-ext varint (zigzag for a signed
/// argument). Keep costs only its clear mask bit.
///
/// Reading refuses codes 10–15, an argument out of range, a non-minimal
/// varint and a truncated row; writing refuses a row of the wrong width and
/// an argument out of range. So every row it reads re-encodes to exactly its
/// bits, and every row it writes reads back as itself. Never panics.
#[derive(Debug, Clone, Copy, Default)]
pub struct CardRows;

impl RowCodec for CardRows {
    fn read_row(&self, r: &mut BitReader<'_>, units: u8) -> Result<Row, Error> {
        let RowMaskOrder::UnitZeroFirst = ROW_MASK_ORDER;
        let RowFieldOrder::OpcodeThenArgumentPerUnit = ROW_FIELD_ORDER;
        let mut mask = Vec::with_capacity(usize::from(units));
        for _ in 0..units {
            let b = r
                .read_bits(1)
                .map_err(|_| Error::HeaderTruncated("row mask"))?;
            mask.push(b == 1);
        }
        let mut ops = Vec::with_capacity(mask.len());
        for changed in mask {
            if !changed {
                ops.push(Op::Keep);
                continue;
            }
            let code = r
                .read_bits(OPCODE_BITS)
                .map_err(|_| Error::HeaderTruncated("row opcode"))? as u8;
            if code >= OPCODES_IN_USE {
                return Err(Error::UnusedOpcode(code));
            }
            let op = match arg_kind(code) {
                Arg::None => op_of(code, 0),
                Arg::Unsigned => {
                    let v = read_varint_minimal(r, "row argument")?;
                    op_of(code, i64::from(v))
                }
                Arg::Signed => {
                    let v = read_varint_minimal(r, "row argument")?;
                    op_of(code, unzigzag(u64::from(v)))
                }
            };
            check_op_argument(op).map_err(|reason| arg_refused(op, reason))?;
            ops.push(op);
        }
        Ok(Row(ops))
    }

    fn write_row(&self, w: &mut BitWriter, units: u8, row: &Row) -> Result<(), Error> {
        let RowMaskOrder::UnitZeroFirst = ROW_MASK_ORDER;
        let RowFieldOrder::OpcodeThenArgumentPerUnit = ROW_FIELD_ORDER;
        if row.0.len() != usize::from(units) {
            return Err(Error::HeaderEncode(format!(
                "a row of {} operations for U = {units}",
                row.0.len()
            )));
        }
        // Check every argument before writing any bit.
        let mut fields = Vec::with_capacity(row.0.len());
        for &op in &row.0 {
            fields.push(arg_field(op)?);
        }
        for op in &row.0 {
            w.write_bits(u64::from(*op != Op::Keep), 1);
        }
        for (op, field) in row.0.iter().zip(fields) {
            if let Some(code) = op.opcode() {
                w.write_bits(u64::from(code), OPCODE_BITS);
                if let Some(v) = field {
                    write_varint_checked(w, v, "row argument")?;
                }
            }
        }
        Ok(())
    }
}

/// The length in bits of `row` as [`CardRows`] writes it for U = `units`.
pub fn row_bit_len(row: &Row, units: u8) -> Result<usize, Error> {
    if row.0.len() != usize::from(units) {
        return Err(Error::HeaderEncode(format!(
            "a row of {} operations for U = {units}",
            row.0.len()
        )));
    }
    let mut n = usize::from(units);
    for &op in &row.0 {
        let field = arg_field(op)?;
        if op != Op::Keep {
            n += OPCODE_BITS;
        }
        if let Some(v) = field {
            n += varint_len(v);
        }
    }
    Ok(n)
}

/// The two presets (spec §5b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// `none`: S = 1, slot 0 only.
    None,
    /// `classic`: rows 1–14 scale −s, row 15 open all, row 16 + k open the
    /// k-th lock-holding unit; S = 16 + L.
    Classic,
}

impl Preset {
    /// Both presets.
    pub const ALL: [Preset; 2] = [Preset::None, Preset::Classic];

    /// The preset of a preset id (the ruled ids, Q11 closed).
    pub fn from_id(id: u8) -> Result<Preset, Error> {
        match id {
            PRESET_ID_NONE => Ok(Preset::None),
            PRESET_ID_CLASSIC => Ok(Preset::Classic),
            _ => Err(Error::UnknownPreset(id)),
        }
    }

    /// Its preset id (ruled, Q11 closed).
    pub fn id(self) -> u8 {
        match self {
            Preset::None => PRESET_ID_NONE,
            Preset::Classic => PRESET_ID_CLASSIC,
        }
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Preset::None => "none",
            Preset::Classic => "classic",
        }
    }

    /// Its rows 1 … S − 1 over a template's units (slot 0 is implicit).
    pub fn rows(self, units: &[Unit]) -> Vec<Row> {
        match self {
            Preset::None => Vec::new(),
            Preset::Classic => classic_rows(units),
        }
    }

    /// Its S on a template (`none` 1; `classic` 16 + L).
    pub fn slots(self, units: &[Unit]) -> usize {
        match self {
            Preset::None => 1,
            Preset::Classic => 16 + lock_units(units).len(),
        }
    }
}

/// The units that hold a lock in the template as written, root included,
/// in unit order (spec §5b: "Let L be the number of units that hold a lock").
pub fn lock_units(units: &[Unit]) -> Vec<usize> {
    units
        .iter()
        .filter(|u| u.has_lock())
        .map(|u| u.index)
        .collect()
}

/// `classic`'s rows (spec §5b): rows 1–14 scale with k = −s on every unit
/// that has an `older()` (keep elsewhere); row 15 open on every unit that
/// holds a lock; row 16 + k open on the k-th lock-holding unit. Duplicate and
/// all-keep rows are kept.
fn classic_rows(units: &[Unit]) -> Vec<Row> {
    let mut rows = Vec::new();
    for s in 1..=14i64 {
        rows.push(Row(units
            .iter()
            .map(|u| {
                if u.older_kinds.is_empty() {
                    Op::Keep
                } else {
                    Op::Scale(-s)
                }
            })
            .collect()));
    }
    rows.push(Row(units
        .iter()
        .map(|u| if u.has_lock() { Op::Open } else { Op::Keep })
        .collect()));
    for k in lock_units(units) {
        rows.push(Row(units
            .iter()
            .map(|u| if u.index == k { Op::Open } else { Op::Keep })
            .collect()));
    }
    rows
}

/// The structural rules of one row on a template (spec §5a, §4 D): its width,
/// then every operation through M3's [`check_op_structure`] (a missing
/// target, `off` on the root unit, an added lock on a root unit that is not
/// the whole script or on a sorted multisig unit, a non-keep on a constant or
/// script-less unit, to-wait on both `after()` kinds, argument ranges).
pub fn check_row(units: &[Unit], slot: usize, row: &Row) -> Result<(), Error> {
    if row.0.len() != units.len() {
        return Err(Error::RowWidth {
            slot,
            got: row.0.len(),
            want: units.len(),
        });
    }
    for (u, &op) in units.iter().zip(&row.0) {
        check_op_structure(u, op).map_err(|reason| Error::OpRefused {
            slot,
            unit: u.index,
            op: op.to_string(),
            reason,
        })?;
    }
    Ok(())
}

/// The decode side: a decoded header's table on its template's units → rows
/// 1 … S − 1. Refuses an unknown preset id, an S that disagrees with the
/// preset's own S, the rows form with S = 1, rows that equal a preset's
/// expansion, a row count other than S − 1, and every row [`check_row`]
/// refuses (all D). Never panics.
pub fn resolve(table: &SlotTable, slots: u8, units: &[Unit]) -> Result<Vec<Row>, Error> {
    match table {
        SlotTable::Preset(id) => {
            let p = Preset::from_id(*id)?;
            let expected = p.slots(units);
            if usize::from(slots) != expected {
                return Err(Error::PresetSlotMismatch {
                    preset: p.name(),
                    slots,
                    expected,
                });
            }
            Ok(p.rows(units))
        }
        SlotTable::Rows(rows) => {
            if slots <= 1 {
                return Err(Error::RowsFormSingleSlot);
            }
            if rows.len() != usize::from(slots) - 1 {
                return Err(Error::RowCount {
                    slots,
                    rows: rows.len(),
                });
            }
            for (i, row) in rows.iter().enumerate() {
                check_row(units, i + 1, row)?;
            }
            if *rows == Preset::Classic.rows(units) {
                return Err(Error::RowsEqualPreset(Preset::Classic.name()));
            }
            Ok(rows.clone())
        }
    }
}

/// The writer's canonical form of rows 1 … S − 1 on a template: no rows →
/// preset `none`; `classic`'s expansion → preset `classic`; else the rows
/// form. Refuses what [`resolve`] would refuse of the result (each row's
/// structure, more than 32 slots), so the result always resolves back to
/// `rows`. Returns the table and S.
pub fn canonical_table(units: &[Unit], rows: Vec<Row>) -> Result<(SlotTable, u8), Error> {
    for (i, row) in rows.iter().enumerate() {
        check_row(units, i + 1, row)?;
    }
    let s = rows.len() + 1;
    if s > MAX_SLOTS {
        return Err(Error::SlotCount(s));
    }
    // s ≤ 32, so it fits a u8.
    let s8 = s as u8;
    if rows.is_empty() {
        return Ok((SlotTable::Preset(Preset::None.id()), s8));
    }
    if rows == Preset::Classic.rows(units) {
        return Ok((SlotTable::Preset(Preset::Classic.id()), s8));
    }
    Ok((SlotTable::Rows(rows), s8))
}

/// What `create` and `upgrade` write for rows 1 … S − 1 on a template with
/// epoch axis `axis`: [`canonical_table`], then the policy refusals (P) that
/// need only the rows: `classic` on a template with no lock
/// ([`Error::ClassicNoLock`]), an all-keep row ([`Error::AllKeepRow`]), and
/// every refusal of M3's [`Evaluator`] (a row with no spending path, a
/// deadline operation of a kind with no deadline function, a delta missing
/// for a kind some slot produces). A script-less template (U = 1) therefore
/// admits only S = 1. Then M9's tip-free checks
/// ([`crate::guard::writer_rows_check`]): each row's epoch-0 member valid
/// ([`Error::Epoch0Invalid`]), the member row check at epoch 0 and at the
/// slot's last valid epoch E_s (no spending path, a height/time mix, a
/// misplaced sorted fragment, a type or sanity failure), and the duplicate-row
/// rule (`classic` excepted). The checks at the first receivable epoch need a
/// tip: [`crate::guard::writer_policy`]. Decoding stays lenient: none of this
/// runs on a card read by a recovery verb
/// ([`crate::guard::policy_warnings`] names what it finds instead).
pub fn writer_table(
    walk: &Walk,
    axis: EpochAxis,
    rows: Vec<Row>,
) -> Result<(SlotTable, u8), Error> {
    // Slot 0 is the template itself: a template whose paths pass the work
    // limit (errata E26) refuses at once, not after the whole slot table
    // (errata E52 R2-11; 24 s under `classic` for an 8-of-16 `thresh`).
    slot0_path_limit(walk, axis)?;
    writer_structure(walk, axis, rows)
}

/// Neutral writer structure, after the actual writer's early cost check.
/// Public planning shares row/member validation without claiming cost admission.
pub(crate) fn writer_structure(
    walk: &Walk,
    axis: EpochAxis,
    rows: Vec<Row>,
) -> Result<(SlotTable, u8), Error> {
    let (table, s) = canonical_table(&walk.units, rows)?;
    match &table {
        SlotTable::Preset(id) if *id == Preset::Classic.id() => {
            if lock_units(&walk.units).is_empty() {
                // A bare `sh()` takes no lock row: `none` and `wsh()` only
                // (spec §5b, review r211 M-4).
                if crate::eval::is_bare_sh_working(&walk.root) {
                    return Err(Error::ClassicNoLockBareSh);
                }
                return Err(Error::ClassicNoLock);
            }
        }
        SlotTable::Rows(rows) => {
            for (i, row) in rows.iter().enumerate() {
                if row.0.iter().all(|op| *op == Op::Keep) {
                    return Err(Error::AllKeepRow { slot: i + 1 });
                }
            }
        }
        SlotTable::Preset(_) => {}
    }
    let expanded = resolve(&table, s, &walk.units)?;
    let ev = Evaluator::from_walk(walk.clone(), axis, expanded)?;
    // A slot with no spending path is P: decode keeps the other slots, the
    // writer refuses the table (spec §5a L2487).
    if let Some(e) = (0..ev.slot_count()).find_map(|s| ev.slot_refusal(s)) {
        return Err(e.clone());
    }
    crate::guard::writer_rows_check(&ev, &table)?;
    Ok((table, s))
}

/// Slot 0's path count against the work limit ([`Error::TooManyPaths`]):
/// the template's own member is every slot's starting point. The limit is
/// first met where the spending cost lists each `thresh` subset's own path
/// ([`crate::cost::tree_costs`], errata E28), which `create` reaches only
/// after every guardrail has walked every slot and epoch; this runs that
/// one enumeration on slot 0 first. Any other outcome is left to the
/// checks that follow.
fn slot0_path_limit(walk: &Walk, axis: EpochAxis) -> Result<(), Error> {
    // Member (0, 0)'s tree, when it can be built; else (an out-of-range
    // `after()` at epoch 0, or an evaluator that cannot be built yet) the
    // template's own working tree: the number of paths does not depend on
    // the epoch (errata E52 N-3, M2 review r1).
    let from_member = Evaluator::from_walk(walk.clone(), axis, Vec::new())
        .ok()
        .and_then(|ev| ev.member(0, 0).ok())
        .and_then(|m| {
            m.tree()
                .ok()
                .map(|t| crate::cost::tree_costs(t).map(|_| ()))
        });
    match from_member.unwrap_or_else(|| crate::cost::path_limit(&walk.root)) {
        Err(e @ Error::TooManyPaths(_)) => Err(e),
        _ => Ok(()),
    }
}
