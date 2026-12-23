//! M5: rows and slot-table presets (spec §5a "The slot table", §5b
//! "Presets"; plan M5). One test per TRACE row, under the row's exact name.
//! Layout rows compare the codec's bits with an independent writer built from
//! the spec text (`m4_common::Raw` and [`RowBits`]); refusal rows build the
//! refused bits with that writer. Rows gated on Q11 hold for the provisional
//! row layout and preset ids in `mr_codec::layout`.

use crate::m3_common;
use crate::m4_common;

use m4_common::{Bits, Raw, u_field};
use mr_codec::Error;
use mr_codec::corpus_m5::{self, RowInput};
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row};
use mr_codec::header::{self, DecodedHeader, Header, SeatMap, SlotTable};
use mr_codec::layout::{PRESET_ID_BITS, PRESET_ID_CLASSIC, PRESET_ID_NONE};
use mr_codec::rows::{
    self, CardRows, Preset, canonical_table, check_row, resolve, row_bit_len, unzigzag,
    writer_table, zigzag,
};
use mr_codec::walk::{Unit, Walk, unit_walk};

const OWNER_HEIR: &str = corpus_m5::OWNER_HEIR;
const THREE_OF_FIVE: &str = corpus_m5::THREE_OF_FIVE;
const TWO_ANDOR: &str = corpus_m5::TWO_ANDOR;
const ROOT_LOCKS: &str = corpus_m5::ROOT_LOCKS;
const L_WRAP: &str = corpus_m5::L_WRAP;
const SORTED: &str = corpus_m5::SORTED;
const SORTED_A: &str = corpus_m5::SORTED_A;
const MULTI: &str = corpus_m5::MULTI;
const BOTH_AFTERS: &str = corpus_m5::BOTH_AFTERS;
const NESTED: &str = corpus_m5::NESTED;

fn walk(text: &str) -> Walk {
    unit_walk(&m3_common::tpl(text).descriptor).unwrap()
}

fn units(text: &str) -> Vec<Unit> {
    walk(text).units
}

fn r(text: &str) -> Row {
    text.parse().unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn rs(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|t| r(t)).collect()
}

fn hdr(units: u8, slots: u8, table: SlotTable) -> Header {
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units,
        slots,
        table,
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

fn rows_hdr(units: u8, rows: &[&str]) -> Header {
    hdr(units, rows.len() as u8 + 1, SlotTable::Rows(rs(rows)))
}

fn dec(syms: &[u8]) -> Result<DecodedHeader, Error> {
    header::decode(syms, &CardRows)
}

/// A rows-form header from the independent writer, U = `u`, the given row
/// bits.
fn raw_rows(u: u8, s: u8, rows: Bits) -> Raw {
    Raw {
        u_field: u_field(u),
        s_field: u64::from(s - 1),
        preset: None,
        rows,
        ..Raw::default()
    }
}

/// One row from the spec's text, written independently: a U-bit mask (unit
/// 0 first), then per changed unit its 4-bit opcode and, when it takes one,
/// its argument as md1's LP4-ext varint (zigzag for a signed one).
#[derive(Default)]
struct RowBits {
    mask: Vec<bool>,
    fields: Bits,
}

impl RowBits {
    fn new(u: usize) -> RowBits {
        RowBits {
            mask: vec![false; u],
            fields: Bits::new(),
        }
    }
    fn op(mut self, unit: usize, code: u64, arg: Option<u32>) -> RowBits {
        self.mask[unit] = true;
        self.fields.push(code, 4);
        if let Some(v) = arg {
            self.fields.varint(v);
        }
        self
    }
    fn bits(&self) -> Bits {
        let mut b = Bits::new();
        for &m in &self.mask {
            b.bit(m);
        }
        b.extend(&self.fields);
        b
    }
}

/// Zigzag from the spec's formula, written independently.
fn zz(n: i64) -> u32 {
    let z = ((n << 1) ^ (n >> 63)) as u64;
    u32::try_from(z).unwrap()
}

fn refusal_of(res: Result<impl std::fmt::Debug, Error>) -> Error {
    match res {
        Ok(v) => panic!("expected a refusal, got {v:?}"),
        Err(e) => e,
    }
}

/// The reason text of a structural refusal of `row` on `text`, at `unit`.
fn op_refused(text: &str, row: &str, unit: usize) -> String {
    let us = units(text);
    match refusal_of(check_row(&us, 1, &r(row))) {
        Error::OpRefused {
            slot,
            unit: u,
            reason,
            ..
        } => {
            assert_eq!(slot, 1);
            assert_eq!(u, unit, "{text} {row}");
            reason
        }
        other => panic!("{text} {row}: {other:?}"),
    }
}

/// The same refusal through the decode path: the rows-form header decodes,
/// then [`resolve`] refuses it on the template.
fn decode_then_resolve(text: &str, rows: &[&str]) -> Error {
    let us = units(text);
    let h = rows_hdr(us.len() as u8, rows);
    let hb = h.encode(&CardRows).unwrap();
    let d = dec(&hb.to_symbols()).unwrap();
    assert_eq!(d.header, h);
    refusal_of(resolve(&d.header.table, d.header.slots, &us))
}

// ---- §3 canonical bytes -------------------------------------------------------

/// Spec §3 "Canonical bytes (D)": "an S that disagrees with the preset's own
/// S".
#[test]
fn m5_row_preset_s_mismatch_refused() {
    let us = units(OWNER_HEIR);
    let none = SlotTable::Preset(PRESET_ID_NONE);
    let classic = SlotTable::Preset(PRESET_ID_CLASSIC);
    assert_eq!(resolve(&none, 1, &us).unwrap(), Vec::<Row>::new());
    assert_eq!(resolve(&classic, 17, &us).unwrap().len(), 16);
    for s in [2u8, 17, 32] {
        assert_eq!(
            resolve(&none, s, &us),
            Err(Error::PresetSlotMismatch {
                preset: "none",
                slots: s,
                expected: 1
            })
        );
    }
    for s in [1u8, 16, 18, 32] {
        assert_eq!(
            resolve(&classic, s, &us),
            Err(Error::PresetSlotMismatch {
                preset: "classic",
                slots: s,
                expected: 17
            })
        );
    }
    // Through the decode path. `none`'s own S is 1 whatever the template, so
    // the header refuses it as the preset id is read (M5 review n2);
    // `classic`'s needs the template, so the header decodes and the table on
    // the template is refused.
    let raw = |id: u8, s: u8| Raw {
        u_field: u_field(2),
        s_field: u64::from(s - 1),
        preset: Some(u64::from(id)),
        ..Raw::default()
    };
    assert_eq!(
        dec(&raw(PRESET_ID_NONE, 2).symbols()),
        Err(Error::PresetSlotMismatch {
            preset: "none",
            slots: 2,
            expected: 1
        })
    );
    let d = dec(&raw(PRESET_ID_CLASSIC, 16).symbols()).unwrap();
    assert!(matches!(
        resolve(&d.header.table, d.header.slots, &us),
        Err(Error::PresetSlotMismatch { .. })
    ));
    // The committed vectors.
    let v = vector(
        "m5_row_vec_none_s_mismatch_refused",
        "m5_row_preset_s_mismatch_refused",
    );
    assert_eq!(v["decode"]["ok"], false);
    let v = vector(
        "m5_row_vec_classic_s_mismatch_refused",
        "m5_row_preset_s_mismatch_refused",
    );
    assert_eq!(v["decode"]["ok"], true);
    assert_eq!(v["table"]["ok"], false);
}

/// Spec §3 "Canonical bytes (D)": "rows that equal a preset's expansion
/// written out (the preset form is canonical)".
#[test]
fn m5_row_equal_preset_refused() {
    for text in [OWNER_HEIR, THREE_OF_FIVE, ROOT_LOCKS, TWO_ANDOR] {
        let us = units(text);
        let exp = Preset::Classic.rows(&us);
        let s = exp.len() as u8 + 1;
        assert_eq!(
            resolve(&SlotTable::Rows(exp.clone()), s, &us),
            Err(Error::RowsEqualPreset("classic")),
            "{text}"
        );
        // The rows decode at the header (the codec does not know the
        // template); the table on the template is refused.
        let h = hdr(us.len() as u8, s, SlotTable::Rows(exp.clone()));
        let d = dec(&h.encode(&CardRows).unwrap().to_symbols()).unwrap();
        assert_eq!(
            resolve(&d.header.table, d.header.slots, &us),
            Err(Error::RowsEqualPreset("classic"))
        );
        // One row different, or one row fewer, is not the preset.
        let mut fewer = exp.clone();
        fewer.pop();
        assert_eq!(
            resolve(&SlotTable::Rows(fewer.clone()), s - 1, &us).unwrap(),
            fewer
        );
        // The writer turns the expansion into the preset form.
        assert_eq!(
            canonical_table(&us, exp).unwrap(),
            (SlotTable::Preset(PRESET_ID_CLASSIC), s)
        );
    }
    let v = vector(
        "m5_row_vec_rows_equal_classic_refused",
        "m5_row_equal_preset_refused",
    );
    assert_eq!(
        v["table"]["refusal"],
        Error::RowsEqualPreset("classic").to_string()
    );
}

// ---- §4 structural decode rules ----------------------------------------------

/// Spec §4 (D): "an operation on a missing target (including `open` on a unit
/// with no lock".
#[test]
fn m5_row_missing_target_refused() {
    // OWNER_HEIR: unit 0 pk(@0), no lock; unit 1 an after().
    assert_eq!(
        op_refused(OWNER_HEIR, "open keep", 0),
        "open on a unit with no lock"
    );
    assert_eq!(
        op_refused(OWNER_HEIR, "scale:-1 keep", 0),
        "scale on a unit with no older()"
    );
    assert_eq!(
        op_refused(OWNER_HEIR, "keep set-wait:10", 1),
        "set-wait on a unit with no older()"
    );
    assert_eq!(
        op_refused(OWNER_HEIR, "keep to-deadline:0", 1),
        "to-deadline on a unit with no older()"
    );
    assert_eq!(
        op_refused(OWNER_HEIR, "shift:+1 keep", 0),
        "shift on a unit with no after()"
    );
    assert_eq!(
        op_refused(OWNER_HEIR, "to-wait:1 keep", 0),
        "to-wait on a unit with no after()"
    );
    // TWO_ANDOR: every unit has an older().
    assert_eq!(
        op_refused(TWO_ANDOR, "keep add-wait:5 keep keep", 1),
        "add-wait on a unit that has an older()"
    );
    // The targets present: accepted.
    let us = units(OWNER_HEIR);
    for row in [
        "keep open",
        "keep shift:+1",
        "keep to-wait:1",
        "add-wait:1 keep",
    ] {
        check_row(&us, 1, &r(row)).unwrap();
    }
    // Through the decode path.
    assert!(matches!(
        decode_then_resolve(OWNER_HEIR, &["open keep"]),
        Error::OpRefused { unit: 0, .. }
    ));
    vector(
        "m5_row_vec_open_no_lock_refused",
        "m5_row_missing_target_refused",
    );
    vector(
        "m5_row_vec_scale_no_older_refused",
        "m5_row_missing_target_refused",
    );
}

/// Spec §4 (D): "add-deadline on a unit with an `after()`".
#[test]
fn m5_row_add_deadline_on_after_refused() {
    for op in ["add-deadline-height:+1", "add-deadline-time:-1"] {
        assert_eq!(
            op_refused(OWNER_HEIR, &format!("keep {op}"), 1),
            format!(
                "{} on a unit that has an after()",
                op.split(':').next().unwrap()
            )
        );
        // Of either kind: the time after() of BOTH_AFTERS' unit 1.
        op_refused(BOTH_AFTERS, &format!("keep {op}"), 1);
    }
    // On a unit with no after(): accepted by the structure rules.
    check_row(&units(OWNER_HEIR), 1, &r("add-deadline-height:+1 keep")).unwrap();
    assert!(matches!(
        decode_then_resolve(OWNER_HEIR, &["keep add-deadline-height:+1"]),
        Error::OpRefused { unit: 1, .. }
    ));
    vector(
        "m5_row_vec_add_deadline_on_after_refused",
        "m5_row_add_deadline_on_after_refused",
    );
}

/// Spec §4 (D): "scale k = 0 or |k| > 15, a wait of 0 or above 65,535, shift
/// j = 0 or |j| > 65,535" (and |j| > 65,535 for to-deadline and add-deadline).
#[test]
fn m5_row_arg_range_refused() {
    // Unit 1 of THREE_OF_FIVE has an older(), unit 2 an after(), unit 0 no
    // lock: every operation has its target.
    let us = units(THREE_OF_FIVE);
    let bad: [(usize, Op); 13] = [
        (1, Op::Scale(0)),
        (1, Op::Scale(16)),
        (1, Op::Scale(-16)),
        (1, Op::SetWait(0)),
        (1, Op::SetWait(65_536)),
        (0, Op::AddWait(0)),
        (0, Op::AddWait(65_536)),
        (2, Op::ToWait(0)),
        (2, Op::Shift(0)),
        (2, Op::Shift(-65_536)),
        (1, Op::ToDeadline(65_536)),
        (0, Op::AddDeadlineHeight(-65_536)),
        (0, Op::AddDeadlineTime(65_536)),
    ];
    let good: [(usize, Op); 12] = [
        (1, Op::Scale(15)),
        (1, Op::Scale(-15)),
        (1, Op::SetWait(1)),
        (1, Op::SetWait(65_535)),
        (0, Op::AddWait(65_535)),
        (2, Op::ToWait(1)),
        (2, Op::Shift(65_535)),
        (2, Op::Shift(-1)),
        (1, Op::ToDeadline(0)),
        (1, Op::ToDeadline(-65_535)),
        (0, Op::AddDeadlineHeight(65_535)),
        (0, Op::AddDeadlineTime(0)),
    ];
    let at = |unit: usize, op: Op| {
        let mut ops = vec![Op::Keep; 3];
        ops[unit] = op;
        Row(ops)
    };
    for (unit, op) in bad {
        let row = at(unit, op);
        // In memory: a structural refusal.
        assert!(
            matches!(check_row(&us, 1, &row), Err(Error::OpRefused { unit: u, .. }) if u == unit),
            "{row}"
        );
        // The writer cannot write it.
        let h = hdr(3, 2, SlotTable::Rows(vec![row.clone()]));
        assert!(
            matches!(h.encode(&CardRows), Err(Error::RowArgument { .. })),
            "{row}"
        );
        // Written raw, the codec refuses it as it reads.
        let (code, arg) = raw_op(op);
        let raw = raw_rows(3, 2, RowBits::new(3).op(unit, code, Some(arg)).bits());
        assert!(
            matches!(dec(&raw.symbols()), Err(Error::RowArgument { .. })),
            "{row}"
        );
    }
    for (unit, op) in good {
        let row = at(unit, op);
        check_row(&us, 1, &row).unwrap();
        let h = hdr(3, 2, SlotTable::Rows(vec![row.clone()]));
        let d = dec(&h.encode(&CardRows).unwrap().to_symbols()).unwrap();
        assert_eq!(d.header, h);
    }
    // Arguments far outside any range never panic (i64 extremes).
    for op in [
        Op::Scale(i64::MIN),
        Op::Shift(i64::MIN),
        Op::ToDeadline(i64::MIN),
        Op::AddDeadlineTime(i64::MAX),
        Op::SetWait(i64::MIN),
    ] {
        assert!(check_row(&us, 1, &at(1, op)).is_err());
        assert!(row_bit_len(&at(1, op), 3).is_err());
    }
    for name in [
        "m5_row_vec_arg_scale_zero_refused",
        "m5_row_vec_arg_scale_16_refused",
        "m5_row_vec_arg_wait_zero_refused",
        "m5_row_vec_arg_wait_65536_refused",
        "m5_row_vec_arg_shift_zero_refused",
        "m5_row_vec_arg_deadline_65536_refused",
    ] {
        let v = vector(name, "m5_row_arg_range_refused");
        assert_eq!(v["decode"]["ok"], false, "{name}");
        assert!(
            v["decode"]["refusal"]
                .as_str()
                .unwrap()
                .starts_with("row operation "),
            "{name}"
        );
    }
}

/// The opcode and the raw varint value of an operation (independent of the
/// codec: the spec's numbering and zigzag).
fn raw_op(op: Op) -> (u64, u32) {
    let unsigned = |v: i64| u32::try_from(v).unwrap();
    match op {
        Op::Scale(k) => (1, zz(k)),
        Op::SetWait(v) => (2, unsigned(v)),
        Op::AddWait(v) => (3, unsigned(v)),
        Op::Shift(j) => (4, zz(j)),
        Op::ToWait(v) => (6, unsigned(v)),
        Op::ToDeadline(j) => (7, zz(j)),
        Op::AddDeadlineHeight(j) => (8, zz(j)),
        Op::AddDeadlineTime(j) => (9, zz(j)),
        other => panic!("{other} takes no argument"),
    }
}

/// Spec §4 (D): "an operation other than keep on a constant `0` or `1`
/// alternative".
#[test]
fn m5_row_const_unit_nonkeep_refused() {
    let us = units(L_WRAP);
    assert!(us[1].constant);
    for op in [
        "off",
        "open",
        "add-wait:1",
        "add-deadline-height:+1",
        "scale:-1",
    ] {
        assert_eq!(
            op_refused(L_WRAP, &format!("keep {op} keep"), 1),
            "a constant 0 or 1 alternative takes only keep"
        );
    }
    check_row(&us, 1, &r("keep keep off")).unwrap();
    assert!(matches!(
        decode_then_resolve(L_WRAP, &["keep off keep"]),
        Error::OpRefused { unit: 1, .. }
    ));
    vector(
        "m5_row_vec_const_unit_nonkeep_refused",
        "m5_row_const_unit_nonkeep_refused",
    );
}

/// Spec §4 (D): "`off` on the root unit".
#[test]
fn m5_row_off_root_refused() {
    // A root unit holding the locks outside every branch, and a whole-script
    // root unit.
    assert_eq!(
        op_refused(ROOT_LOCKS, "keep keep off", 2),
        "off is not valid on the root unit"
    );
    assert_eq!(
        op_refused(MULTI, "off", 0),
        "off is not valid on the root unit"
    );
    check_row(&units(ROOT_LOCKS), 1, &r("off keep keep")).unwrap();
    assert!(matches!(
        decode_then_resolve(ROOT_LOCKS, &["keep keep off"]),
        Error::OpRefused { unit: 2, .. }
    ));
    vector("m5_row_vec_off_root_refused", "m5_row_off_root_refused");
}

/// Spec §4 (D): "add-wait or add-deadline on a root unit that is not the
/// whole script".
#[test]
fn m5_row_addwait_partial_root_refused() {
    for op in [
        "add-wait:10",
        "add-deadline-height:+1",
        "add-deadline-time:+1",
    ] {
        assert_eq!(
            op_refused(ROOT_LOCKS, &format!("keep keep {op}"), 2),
            format!(
                "{} is valid only on a branch or a root unit that is the whole script",
                op.split(':').next().unwrap()
            )
        );
    }
    // A whole-script root unit takes both.
    let us = units(MULTI);
    check_row(&us, 1, &r("add-wait:144")).unwrap();
    check_row(&us, 1, &r("add-deadline-height:+1")).unwrap();
    assert!(matches!(
        decode_then_resolve(ROOT_LOCKS, &["keep keep add-deadline-height:+1"]),
        Error::OpRefused { unit: 2, .. }
    ));
    vector(
        "m5_row_vec_addwait_partial_root_refused",
        "m5_row_addwait_partial_root_refused",
    );
}

const SORTED_REASON: &str =
    "on a sortedmulti or sortedmulti_a unit is refused (use multi or multi_a in a fixed key order)";

/// Spec §4 (D): "add-wait or add-deadline on a unit whose node is a
/// `sortedmulti` or `sortedmulti_a`".
#[test]
fn m5_row_addwait_sortedmulti_refused() {
    for op in [
        "add-wait:144",
        "add-deadline-height:+1",
        "add-deadline-time:-1",
    ] {
        let name = op.split(':').next().unwrap();
        assert_eq!(op_refused(SORTED, op, 0), format!("{name} {SORTED_REASON}"));
        assert_eq!(
            op_refused(SORTED_A, &format!("{op} keep"), 0),
            format!("{name} {SORTED_REASON}")
        );
    }
    // The other leaf of the tap tree takes an added deadline, and off on the
    // sorted leaf is accepted.
    check_row(&units(SORTED_A), 1, &r("keep add-deadline-height:+1")).unwrap();
    check_row(&units(SORTED_A), 1, &r("off keep")).unwrap();
    vector(
        "m5_row_vec_sortedmulti_addwait_refused",
        "m5_row_addwait_sortedmulti_refused",
    );
}

/// Spec §4 (D): "any operation other than keep on a **script-less root
/// unit**".
#[test]
fn m5_row_scriptless_root_nonkeep_refused() {
    for text in [
        corpus_m5::WPKH,
        corpus_m5::TR_KEY,
        "pkh(@0)",
        "sh(wpkh(@0))",
    ] {
        let us = units(text);
        assert_eq!(us.len(), 1, "{text}");
        for op in [
            "off",
            "scale:-1",
            "set-wait:1",
            "add-wait:1",
            "shift:+1",
            "open",
            "to-wait:1",
            "to-deadline:0",
            "add-deadline-height:+1",
            "add-deadline-time:+1",
        ] {
            assert_eq!(
                op_refused(text, op, 0),
                "a script-less root unit takes only keep",
                "{text} {op}"
            );
        }
        check_row(&us, 1, &r("keep")).unwrap();
    }
    assert!(matches!(
        decode_then_resolve(corpus_m5::WPKH, &["add-wait:144"]),
        Error::OpRefused { unit: 0, .. }
    ));
}

/// Spec §4 (D): "to-wait on a unit whose `after()`s are of both kinds".
#[test]
fn m5_row_towait_mixed_kinds_refused() {
    assert_eq!(
        op_refused(BOTH_AFTERS, "keep to-wait:1", 1),
        "to-wait on a unit whose after()s are of both kinds"
    );
    // One kind: accepted.
    check_row(&units(OWNER_HEIR), 1, &r("keep to-wait:1")).unwrap();
    assert!(matches!(
        decode_then_resolve(BOTH_AFTERS, &["keep to-wait:1"]),
        Error::OpRefused { unit: 1, .. }
    ));
    vector(
        "m5_row_vec_towait_mixed_refused",
        "m5_row_towait_mixed_kinds_refused",
    );
}

/// Spec §4 (D): "a decoder refuses codes 10–15".
#[test]
fn m5_row_opcode_10_15_refused() {
    for code in 10u8..=15 {
        for u in [1u8, 2, 16] {
            let raw = raw_rows(
                u,
                2,
                RowBits::new(usize::from(u))
                    .op(0, u64::from(code), None)
                    .bits(),
            );
            assert_eq!(
                dec(&raw.symbols()),
                Err(Error::UnusedOpcode(code)),
                "{code} U={u}"
            );
        }
    }
    // Codes 0 … 9 are in use: each reads (with an in-range argument).
    for code in 0u64..=9 {
        let arg = match code {
            0 | 5 => None,
            2 | 3 | 6 => Some(1),
            _ => Some(zz(-1)),
        };
        let raw = raw_rows(1, 2, RowBits::new(1).op(0, code, arg).bits());
        assert!(dec(&raw.symbols()).is_ok(), "code {code}");
    }
    for name in [
        "m5_row_vec_opcode_10_refused",
        "m5_row_vec_opcode_15_refused",
    ] {
        let v = vector(name, "m5_row_opcode_10_15_refused");
        assert!(
            v["decode"]["refusal"]
                .as_str()
                .unwrap()
                .starts_with("row opcode 1"),
            "{name}"
        );
    }
}

// ---- §5a ------------------------------------------------------------------------

/// Spec §5a: "such a template (U = 1) admits only S = 1" — a script-less root
/// unit takes only keep, and an all-keep row is refused.
#[test]
fn m5_row_scriptless_s1_only() {
    for text in [corpus_m5::WPKH, corpus_m5::TR_KEY] {
        let w = walk(text);
        // S = 1: preset none.
        assert_eq!(
            writer_table(&w, EpochAxis::none(), Vec::new()).unwrap(),
            (SlotTable::Preset(PRESET_ID_NONE), 1)
        );
        // Any S > 1 is refused: every row is all keep or refused structurally.
        for n in 1..=3usize {
            assert_eq!(
                writer_table(&w, EpochAxis::none(), vec![Row(vec![Op::Keep]); n]),
                Err(Error::AllKeepRow { slot: 1 })
            );
        }
        assert!(matches!(
            writer_table(&w, EpochAxis::none(), rs(&["open"])),
            Err(Error::OpRefused { .. })
        ));
        // classic's 15 all-keep rows: refused (L = 0).
        let classic = Preset::Classic.rows(&w.units);
        assert_eq!(classic.len(), 15);
        assert_eq!(
            writer_table(&w, EpochAxis::none(), classic),
            Err(Error::ClassicNoLock)
        );
    }
    let v = vector(
        "m5_row_vec_writer_scriptless_all_keep_refused",
        "m5_row_scriptless_s1_only",
    );
    assert_eq!(
        v["writer"]["refusal"],
        Error::AllKeepRow { slot: 1 }.to_string()
    );
    let v = vector(
        "m5_row_vec_writer_classic_no_lock_refused",
        "m5_row_scriptless_s1_only",
    );
    assert_eq!(v["writer"]["refusal"], Error::ClassicNoLock.to_string());
}

/// Spec §5a: "Slot 0 is the identity and is never encoded".
#[test]
fn m5_row_slot0_implicit() {
    let us = units(OWNER_HEIR);
    let rows = rs(&["keep shift:+1", "off keep"]);
    let h = hdr(2, 3, SlotTable::Rows(rows.clone()));
    let hb = h.encode(&CardRows).unwrap();
    // Exactly S − 1 rows follow S: the header is the preset-less prefix plus
    // the two rows' bits, nothing for slot 0.
    let row1 = RowBits::new(2).op(1, 4, Some(zz(1))).bits();
    let row2 = RowBits::new(2).op(0, 0, None).bits();
    let mut both = row1.clone();
    both.extend(&row2);
    let raw = raw_rows(2, 3, both);
    assert_eq!(hb.to_bit_string(), raw.bits().to_bit_string());
    let d = dec(&hb.to_symbols()).unwrap();
    let got = resolve(&d.header.table, d.header.slots, &us).unwrap();
    assert_eq!(got, rows);
    // Slot 0 is the identity in the evaluator built from the resolved rows.
    let ev = Evaluator::from_walk(walk(OWNER_HEIR), corpus_m5::HEIGHT, got).unwrap();
    assert_eq!(ev.slot_count(), 3);
    assert_eq!(ev.row(0), Row::identity(2));
    assert_eq!(ev.row(1), rows[0]);
    let v = vector("m5_row_vec_owner_heir_rows", "m5_row_slot0_implicit");
    assert_eq!(v["row_bits"].as_array().unwrap().len(), 2);
}

/// Spec §5a: "If there is none, the row has no spending path and is
/// refused" (P: `create` and `upgrade` refuse it; not a decode rule).
#[test]
fn m5_row_no_spending_path_refused() {
    let w = walk(NESTED);
    assert_eq!(
        writer_table(&w, EpochAxis::none(), rs(&["off off off"])),
        Err(Error::NoSpendingPath { slot: 1 })
    );
    assert_eq!(
        writer_table(&w, EpochAxis::none(), rs(&["keep off off", "off off off"])),
        Err(Error::NoSpendingPath { slot: 2 })
    );
    // Not a decode rule: the structure rules and the table accept it.
    let got = resolve(&SlotTable::Rows(rs(&["off off off"])), 2, &w.units).unwrap();
    assert_eq!(got, rs(&["off off off"]));
    // One alternative left: written.
    assert_eq!(
        writer_table(&w, EpochAxis::none(), rs(&["keep off off"])).unwrap(),
        (SlotTable::Rows(rs(&["keep off off"])), 2)
    );
    let v = vector(
        "m5_row_vec_writer_no_path_refused",
        "m5_row_no_spending_path_refused",
    );
    assert_eq!(
        v["writer"]["refusal"],
        Error::NoSpendingPath { slot: 1 }.to_string()
    );
}

/// Spec §5a: "**Sorted multisig takes no added lock (D).**"
#[test]
fn m5_row_sorted_no_added_lock() {
    // Both cases, through the decode path.
    for (text, row, unit) in [
        (SORTED, "add-wait:144", 0usize),
        (SORTED, "add-deadline-height:+1", 0),
        (SORTED_A, "add-deadline-height:+1 keep", 0),
        (SORTED_A, "add-wait:144 keep", 0),
    ] {
        match decode_then_resolve(text, &[row]) {
            Error::OpRefused {
                unit: u, reason, ..
            } => {
                assert_eq!(u, unit);
                assert!(reason.ends_with(SORTED_REASON), "{reason}");
            }
            other => panic!("{text} {row}: {other:?}"),
        }
    }
    // The syntactic rule is positional: a multi takes it.
    check_row(&units(MULTI), 1, &r("add-wait:144")).unwrap();
}

/// Spec §5a vector: "a bare `wsh(sortedmulti(2,@0,@1,@2))`, whose add-wait
/// and add-deadline rows are refused", the `sortedmulti_a` leaf's
/// `add-deadline-height:+1 keep` and add-wait rows refused, "while `off` on
/// that leaf is accepted".
#[test]
fn m5_row_vec_sorted_refusals() {
    for name in [
        "m5_row_vec_sortedmulti_addwait_refused",
        "m5_row_vec_sortedmulti_add_deadline_refused",
        "m5_row_vec_sortedmulti_a_leaf_add_deadline_refused",
        "m5_row_vec_sortedmulti_a_leaf_addwait_refused",
    ] {
        let v = vector(name, "m5_row_vec_sorted_refusals");
        assert_eq!(v["decode"]["ok"], true, "{name}");
        assert_eq!(v["table"]["ok"], false, "{name}");
        assert!(
            v["table"]["refusal"]
                .as_str()
                .unwrap()
                .ends_with(SORTED_REASON),
            "{name}"
        );
    }
    let v = vector(
        "m5_row_vec_sortedmulti_a_leaf_off",
        "m5_row_vec_sorted_refusals",
    );
    assert_eq!(v["table"]["ok"], true);
    assert_eq!(v["table"]["rows"][0], "off keep");
}

/// Spec §5a vector: "the script-less root units, a key-path-only `tr()` and
/// `wpkh(@0)` (U = 1, S = 1 only), whose root unit takes only keep, any other
/// operation refused (D)".
#[test]
fn m5_row_vec_scriptless_root() {
    for name in [
        "m5_row_vec_scriptless_wpkh_refused",
        "m5_row_vec_scriptless_tr_refused",
    ] {
        let v = vector(name, "m5_row_vec_scriptless_root");
        assert_eq!(v["units"].as_array().unwrap().len(), 1, "{name}");
        assert!(
            v["table"]["refusal"]
                .as_str()
                .unwrap()
                .ends_with("a script-less root unit takes only keep"),
            "{name}"
        );
    }
    let v = vector(
        "m5_row_vec_writer_scriptless_all_keep_refused",
        "m5_row_vec_scriptless_root",
    );
    assert_eq!(v["writer"]["ok"], false);
}

// ---- §5b ------------------------------------------------------------------------

/// Spec §5b: "`none`: S = 1, slot 0 only".
#[test]
fn m5_row_preset_none() {
    assert_eq!(Preset::None.id(), PRESET_ID_NONE);
    assert_eq!(Preset::from_id(PRESET_ID_NONE), Ok(Preset::None));
    assert_eq!(Preset::None.name(), "none");
    for text in [OWNER_HEIR, THREE_OF_FIVE, corpus_m5::WPKH, TWO_ANDOR] {
        let us = units(text);
        assert_eq!(Preset::None.slots(&us), 1);
        assert!(Preset::None.rows(&us).is_empty());
        assert!(
            resolve(&SlotTable::Preset(PRESET_ID_NONE), 1, &us)
                .unwrap()
                .is_empty()
        );
    }
    // Its header bits: the preset flag, S − 1 = 0, the Q11 id.
    let h = hdr(2, 1, SlotTable::Preset(PRESET_ID_NONE));
    let raw = Raw {
        u_field: u_field(2),
        preset: Some(u64::from(PRESET_ID_NONE)),
        ..Raw::default()
    };
    assert_eq!(
        h.encode(&CardRows).unwrap().to_bit_string(),
        raw.bits().to_bit_string()
    );
    let v = vector("m5_row_vec_preset_none", "m5_row_preset_none");
    assert_eq!(v["table"]["rows"].as_array().unwrap().len(), 0);
}

/// Spec §5b: "`classic`, modelled on the old universal table" — rows 1–14
/// scale k = −s on every unit with an `older()`, row 15 open on every
/// lock-holding unit, row 16 + k open on the k-th; S = 16 + L; duplicates
/// kept.
#[test]
fn m5_row_preset_classic() {
    assert_eq!(Preset::Classic.id(), PRESET_ID_CLASSIC);
    assert_eq!(Preset::from_id(PRESET_ID_CLASSIC), Ok(Preset::Classic));
    assert_ne!(PRESET_ID_NONE, PRESET_ID_CLASSIC);
    for id in 0u8..(1 << PRESET_ID_BITS) {
        if id != PRESET_ID_NONE && id != PRESET_ID_CLASSIC {
            assert_eq!(Preset::from_id(id), Err(Error::UnknownPreset(id)));
        }
    }
    let mut checked_l = std::collections::BTreeSet::new();
    for text in [
        OWNER_HEIR,
        THREE_OF_FIVE,
        TWO_ANDOR,
        ROOT_LOCKS,
        BOTH_AFTERS,
        corpus_m5::WPKH,
        MULTI,
    ] {
        let us = units(text);
        // Written from the spec's text, over the unit list.
        let has_older: Vec<bool> = us.iter().map(|u| !u.older_kinds.is_empty()).collect();
        let lock: Vec<usize> = us
            .iter()
            .filter(|u| !u.lock_ids.is_empty())
            .map(|u| u.index)
            .collect();
        let mut want = Vec::new();
        for s in 1..=14i64 {
            want.push(Row(has_older
                .iter()
                .map(|&o| if o { Op::Scale(-s) } else { Op::Keep })
                .collect()));
        }
        want.push(Row(us
            .iter()
            .map(|u| {
                if lock.contains(&u.index) {
                    Op::Open
                } else {
                    Op::Keep
                }
            })
            .collect()));
        for &k in &lock {
            want.push(Row(us
                .iter()
                .map(|u| if u.index == k { Op::Open } else { Op::Keep })
                .collect()));
        }
        let got = Preset::Classic.rows(&us);
        assert_eq!(got, want, "{text}");
        assert_eq!(Preset::Classic.slots(&us), 16 + lock.len(), "{text}");
        assert!(Preset::Classic.slots(&us) <= 32);
        assert_eq!(rows::lock_units(&us), lock);
        checked_l.insert(lock.len());
        // Every classic row is structurally valid on its template.
        for (i, row) in got.iter().enumerate() {
            check_row(&us, i + 1, row).unwrap();
        }
        // Resolved at its own S.
        let s = Preset::Classic.slots(&us) as u8;
        assert_eq!(
            resolve(&SlotTable::Preset(PRESET_ID_CLASSIC), s, &us).unwrap(),
            want
        );
    }
    // L = 0 (wpkh, multi), 1, 2 and 3 covered.
    assert!(checked_l.is_superset(&[0usize, 1, 2].into_iter().collect()));
    // Duplicates kept: owner-heir (no older) has 14 all-keep rows, and
    // rows 15 and 16 are the same.
    let oh = Preset::Classic.rows(&units(OWNER_HEIR));
    assert!(oh[..14].iter().all(|r| *r == Row::identity(2)));
    assert_eq!(oh[14], oh[15]);
    let v = vector(
        "m5_row_vec_preset_classic_owner_heir",
        "m5_row_preset_classic",
    );
    assert_eq!(v["table"]["rows"].as_array().unwrap().len(), 16);
    let v = vector("m5_row_vec_preset_classic_3of5", "m5_row_preset_classic");
    assert_eq!(v["table"]["rows"][0], "keep scale:-1 keep");
    assert_eq!(v["table"]["rows"][16], "keep keep open");
}

/// Spec §5b: "`create` writes a table with no rows as preset `none`".
#[test]
fn m5_row_writer_none() {
    for text in [OWNER_HEIR, THREE_OF_FIVE, corpus_m5::WPKH] {
        let w = walk(text);
        assert_eq!(
            canonical_table(&w.units, Vec::new()).unwrap(),
            (SlotTable::Preset(PRESET_ID_NONE), 1)
        );
        assert_eq!(
            writer_table(&w, corpus_m5::HEIGHT, Vec::new()).unwrap(),
            (SlotTable::Preset(PRESET_ID_NONE), 1)
        );
    }
    // The header writer refuses the rows form of one slot, so a writer that
    // forgot the canonical form cannot emit it.
    assert_eq!(
        hdr(2, 1, SlotTable::Rows(Vec::new())).encode(&CardRows),
        Err(Error::RowsFormSingleSlot)
    );
    let v = vector("m5_row_vec_writer_none", "m5_row_writer_none");
    assert_eq!(v["writer"]["table"]["preset"], "none");
    assert_eq!(v["writer"]["table"]["slots"], 1);
}

/// Spec §5b: "rows form with S = 1 equals `none`'s expansion and is refused
/// (D".
#[test]
fn m5_row_rows_form_s1_refused() {
    // At the header, as S is read: nothing follows for rows.
    for u in [1u8, 2, 16] {
        let raw = raw_rows(u, 1, Bits::new());
        assert_eq!(dec(&raw.symbols()), Err(Error::RowsFormSingleSlot));
        // Whatever row codec the reader has.
        assert_eq!(
            header::decode(&raw.symbols(), &header::PresetOnly),
            Err(Error::RowsFormSingleSlot)
        );
    }
    assert_eq!(
        hdr(2, 1, SlotTable::Rows(Vec::new())).encode(&CardRows),
        Err(Error::RowsFormSingleSlot)
    );
    assert_eq!(
        resolve(&SlotTable::Rows(Vec::new()), 1, &units(OWNER_HEIR)),
        Err(Error::RowsFormSingleSlot)
    );
    // A table whose row count is not S − 1 (only an in-memory header can
    // hold one) is a count error, not this one.
    assert_eq!(
        resolve(&SlotTable::Rows(Vec::new()), 3, &units(OWNER_HEIR)),
        Err(Error::RowCount { slots: 3, rows: 0 })
    );
    let v = vector(
        "m5_row_vec_rows_form_s1_refused",
        "m5_row_rows_form_s1_refused",
    );
    assert_eq!(
        v["decode"]["refusal"],
        Error::RowsFormSingleSlot.to_string()
    );
}

/// Spec §5b: "A row is encoded as a U-bit mask of the units it changes, then,
/// for each changed unit, a 4-bit opcode and its argument (§3); keep costs
/// nothing beyond its mask bit".
#[test]
fn m5_row_mask_encoding() {
    let cases: Vec<(u8, &str, RowBits)> = vec![
        (2, "keep keep", RowBits::new(2)),
        (2, "off keep", RowBits::new(2).op(0, 0, None)),
        (2, "keep open", RowBits::new(2).op(1, 5, None)),
        (
            4,
            "scale:-1 keep keep set-wait:144",
            RowBits::new(4).op(0, 1, Some(zz(-1))).op(3, 2, Some(144)),
        ),
        (
            3,
            "add-wait:144 keep shift:+2",
            RowBits::new(3).op(0, 3, Some(144)).op(2, 4, Some(zz(2))),
        ),
        (
            16,
            "keep keep keep keep keep keep keep keep keep keep keep keep keep keep keep open",
            RowBits::new(16).op(15, 5, None),
        ),
        (
            16,
            "open keep keep keep keep keep keep keep keep keep keep keep keep keep keep keep",
            RowBits::new(16).op(0, 5, None),
        ),
        (1, "keep", RowBits::new(1)),
    ];
    for (u, text, want) in cases {
        let row = r(text);
        let h = hdr(u, 2, SlotTable::Rows(vec![row.clone()]));
        let raw = raw_rows(u, 2, want.bits());
        let hb = h.encode(&CardRows).unwrap();
        assert_eq!(hb.to_bit_string(), raw.bits().to_bit_string(), "{text}");
        assert_eq!(dec(&hb.to_symbols()).unwrap().header, h, "{text}");
        assert_eq!(row_bit_len(&row, u).unwrap(), want.bits().len(), "{text}");
    }
    // The mask has exactly U bits: a row of the wrong width is not written.
    assert!(matches!(
        hdr(3, 2, SlotTable::Rows(rs(&["off keep"]))).encode(&CardRows),
        Err(Error::HeaderEncode(_))
    ));
    // A row cut short is refused, naming the field.
    let v = vector("m5_row_vec_truncated_refused", "m5_row_mask_encoding");
    assert_eq!(
        v["decode"]["refusal"],
        Error::HeaderTruncated("row opcode").to_string()
    );
    let v = vector("m5_row_vec_owner_heir_rows", "m5_row_mask_encoding");
    // keep shift:+1: mask 01, opcode 0100, zigzag 2 as `0010 10`.
    assert_eq!(v["row_bits"][0]["bits"], "010100001010");
    assert_eq!(v["row_bits"][1]["bits"], "100000");
}

/// Spec §5b: "off 0, scale 1, set-wait 2, add-wait 3, shift 4, open 5,
/// to-wait 6, to-deadline 7, add-deadline-height 8, add-deadline-time 9".
#[test]
fn m5_row_opcode_numbering() {
    let spec: [(Op, u64); 10] = [
        (Op::Off, 0),
        (Op::Scale(-1), 1),
        (Op::SetWait(7), 2),
        (Op::AddWait(7), 3),
        (Op::Shift(1), 4),
        (Op::Open, 5),
        (Op::ToWait(7), 6),
        (Op::ToDeadline(0), 7),
        (Op::AddDeadlineHeight(1), 8),
        (Op::AddDeadlineTime(-1), 9),
    ];
    for (op, code) in spec {
        let arg = match op {
            Op::Off | Op::Open => None,
            other => Some(raw_op(other).1),
        };
        let row = Row(vec![op]);
        let h = hdr(1, 2, SlotTable::Rows(vec![row.clone()]));
        let raw = raw_rows(1, 2, RowBits::new(1).op(0, code, arg).bits());
        assert_eq!(
            h.encode(&CardRows).unwrap().to_bit_string(),
            raw.bits().to_bit_string(),
            "{op}"
        );
        let d = dec(&raw.symbols()).unwrap();
        assert_eq!(d.header.table, SlotTable::Rows(vec![row]), "{op}");
        assert_eq!(op.opcode(), Some(code as u8));
    }
    assert_eq!(Op::Keep.opcode(), None);
    assert_eq!(rows::OPCODE_BITS, 4);
    assert_eq!(rows::OPCODES_IN_USE, 10);
    let v = vector("m5_row_vec_every_opcode", "m5_row_opcode_numbering");
    assert_eq!(v["table"]["ok"], true);
}

/// Spec §5b: "A signed argument … is mapped by zigzag, `(n << 1) ^ (n >>
/// 63)` (0 → 0, −1 → 1, 1 → 2), and written, like the waits, as md1's
/// LP4-ext varint".
#[test]
fn m5_row_zigzag_varint() {
    assert_eq!(zigzag(0), 0);
    assert_eq!(zigzag(-1), 1);
    assert_eq!(zigzag(1), 2);
    assert_eq!(zigzag(-2), 3);
    assert_eq!(zigzag(65_535), 131_070);
    assert_eq!(zigzag(-65_535), 131_069);
    for n in (-70_000i64..=70_000)
        .step_by(7)
        .chain([i64::MIN, i64::MAX, -1, 0, 1])
    {
        assert_eq!(unzigzag(zigzag(n)), n);
        assert_eq!(zigzag(n), ((n << 1) ^ (n >> 63)) as u64);
    }
    // Every signed argument's field is the LP4-ext varint of its zigzag, and
    // every wait's is the varint of the wait itself.
    for j in [-65_535i64, -300, -2, -1, 1, 2, 300, 65_535] {
        for (op, code) in [
            (Op::Shift(j), 4),
            (Op::ToDeadline(j), 7),
            (Op::AddDeadlineHeight(j), 8),
            (Op::AddDeadlineTime(j), 9),
        ] {
            let raw = raw_rows(1, 2, RowBits::new(1).op(0, code, Some(zz(j))).bits());
            let h = hdr(1, 2, SlotTable::Rows(vec![Row(vec![op])]));
            assert_eq!(
                h.encode(&CardRows).unwrap().to_bit_string(),
                raw.bits().to_bit_string(),
                "{op}"
            );
        }
    }
    for v in [1i64, 15, 16, 16_383, 16_384, 65_535] {
        let raw = raw_rows(1, 2, RowBits::new(1).op(0, 2, Some(v as u32)).bits());
        let h = hdr(1, 2, SlotTable::Rows(vec![Row(vec![Op::SetWait(v)])]));
        assert_eq!(
            h.encode(&CardRows).unwrap().to_bit_string(),
            raw.bits().to_bit_string()
        );
    }
    // A non-minimal varint in a row is refused: shift:+1 (zigzag 2) written
    // with L = 3, and set-wait:1 in the extension form.
    let mut long = RowBits::new(1);
    long.mask[0] = true;
    long.fields.push(4, 4).varint_short(2, 3);
    assert_eq!(
        dec(&raw_rows(1, 2, long.bits()).symbols()),
        Err(Error::NonMinimalVarint("row argument"))
    );
    let mut ext = RowBits::new(1);
    ext.mask[0] = true;
    ext.fields.push(2, 4).varint_ext(1, 0);
    assert_eq!(
        dec(&raw_rows(1, 2, ext.bits()).symbols()),
        Err(Error::NonMinimalVarint("row argument"))
    );
    let v = vector("m5_row_vec_arg_nonminimal_refused", "m5_row_zigzag_varint");
    assert_eq!(
        v["decode"]["refusal"],
        Error::NonMinimalVarint("row argument").to_string()
    );
    vector("m5_row_vec_every_opcode", "m5_row_zigzag_varint");
}

/// Spec §5b: "For a 4-unit template, a row that changes one or two units with
/// one numeric argument each costs about 13–32 bits".
#[test]
fn m5_row_vec_sizes() {
    let v = vector("m5_row_vec_sizes", "m5_row_vec_sizes");
    assert_eq!(v["units"].as_array().unwrap().len(), 4);
    let per = v["row_bits"].as_array().unwrap();
    assert_eq!(per.len(), 5);
    for p in per {
        let row = r(p["row"].as_str().unwrap());
        let len = p["len"].as_u64().unwrap() as usize;
        // Independently: 4 mask bits, then per changed unit 4 + the varint.
        let mut want = 4;
        let mut changed = 0;
        for op in &row.0 {
            if *op != Op::Keep {
                changed += 1;
                let (_, a) = raw_op(*op);
                want += 4 + Bits::new().varint(a).len();
            }
        }
        assert!((1..=2).contains(&changed), "{row}");
        assert_eq!(len, want, "{row}");
        assert_eq!(row_bit_len(&row, 4).unwrap(), want);
        assert!((13..=32).contains(&len), "{row}: {len} bits");
        assert_eq!(p["bits"].as_str().unwrap().len(), len);
    }
    // The smallest (one unit, scale −1) is 13 bits and the largest two-unit
    // row with 6-bit arguments is 32.
    assert_eq!(per[0]["len"], 13);
    assert_eq!(per[4]["len"], 32);
}

// ---- beyond the TRACE rows -----------------------------------------------------

/// The generated corpus, once per test binary.
fn corpus() -> &'static (
    mr_codec::corpus::Manifest,
    Vec<mr_codec::corpus::CorpusFile>,
) {
    static C: std::sync::OnceLock<(
        mr_codec::corpus::Manifest,
        Vec<mr_codec::corpus::CorpusFile>,
    )> = std::sync::OnceLock::new();
    C.get_or_init(|| mr_codec::corpus::generate().expect("corpus generates"))
}

/// The corpus vector `name`, which must trace to `row` and carry its tags.
fn vector(name: &str, row: &str) -> serde_json::Value {
    let (manifest, files) = corpus();
    let entry = manifest
        .vectors
        .iter()
        .find(|e| e.name == name)
        .unwrap_or_else(|| panic!("corpus has no vector {name}"));
    assert!(
        entry.trace_rows.iter().any(|r| r == row),
        "{name} traces to {row}"
    );
    assert!(
        corpus_m5::vectors().iter().any(|v| v.name == name),
        "{name} is an M5 vector"
    );
    // Spec PR 28 (§9 Q1 closed): no row vector carries a tag; a writer
    // vector never did.
    assert!(entry.provisional.is_empty(), "{name}");
    let json = files
        .iter()
        .find(|f| f.name == format!("{name}.json"))
        .unwrap_or_else(|| panic!("{name}.json"));
    serde_json::from_str(&json.contents).unwrap()
}

/// Every M5 refusal has at least one committed refusal vector (the M4
/// review's m-4 lesson): re-decoding the vector's symbols (or re-running the
/// writer) gives that refusal, and its JSON records the same text. Not
/// covered: `RowCount` and `RowWidth` (a decoded header always has S − 1 rows
/// of width U; U against the walk is M6's).
#[test]
fn m5_row_corpus_refusal_kinds() {
    use mr_codec::codex32::ALPHABET;
    use std::mem::discriminant;
    let required = [
        Error::UnusedOpcode(0),
        Error::RowArgument {
            op: String::new(),
            reason: String::new(),
        },
        Error::RowsFormSingleSlot,
        Error::RowsEqualPreset(""),
        Error::PresetSlotMismatch {
            preset: "",
            slots: 0,
            expected: 0,
        },
        Error::OpRefused {
            slot: 0,
            unit: 0,
            op: String::new(),
            reason: String::new(),
        },
        Error::AllKeepRow { slot: 0 },
        Error::ClassicNoLock,
        Error::NoSpendingPath { slot: 0 },
        Error::NonMinimalVarint(""),
        Error::HeaderTruncated(""),
    ];
    let mut covered = Vec::new();
    let mut reasons = std::collections::BTreeSet::new();
    let mut names = std::collections::BTreeSet::new();
    for vec in corpus_m5::vectors() {
        assert!(names.insert(vec.name), "{} twice", vec.name);
        assert!(vec.name.starts_with("m5_row_vec_"), "{}", vec.name);
        assert!(
            vec.trace_rows.iter().all(|r| r.starts_with("m5_row_")),
            "{}",
            vec.name
        );
        let j = corpus_m5::vector_json(&vec).unwrap();
        let text = vec
            .template
            .replace("NUMS", mr_codec::tree::NUMS_X_ONLY_HEX);
        let w = walk(&text);
        let outcome: Result<(), Error> = match &vec.input {
            RowInput::Writer(axis, rows) => {
                let got = writer_table(&w, *axis, rs(rows));
                match &got {
                    Ok(_) => assert_eq!(j["writer"]["ok"], true, "{}", vec.name),
                    Err(e) => assert_eq!(j["writer"]["refusal"], e.to_string(), "{}", vec.name),
                }
                got.map(|_| ())
            }
            _ => {
                let syms: Vec<u8> = j["symbols"]
                    .as_str()
                    .unwrap()
                    .chars()
                    .map(|c| ALPHABET.find(c).unwrap() as u8)
                    .collect();
                match dec(&syms) {
                    Err(e) => {
                        assert_eq!(j["decode"]["refusal"], e.to_string(), "{}", vec.name);
                        Err(e)
                    }
                    Ok(d) => {
                        assert_eq!(d.header.units as usize, w.units.len(), "{}", vec.name);
                        let got = resolve(&d.header.table, d.header.slots, &w.units);
                        match &got {
                            Ok(_) => assert_eq!(j["table"]["ok"], true, "{}", vec.name),
                            Err(e) => {
                                assert_eq!(j["table"]["refusal"], e.to_string(), "{}", vec.name)
                            }
                        }
                        got.map(|_| ())
                    }
                }
            }
        };
        match outcome {
            Ok(()) => assert!(!vec.name.ends_with("_refused"), "{}", vec.name),
            Err(e) => {
                assert!(vec.name.ends_with("_refused"), "{}: {e}", vec.name);
                if let Error::OpRefused { reason, .. } = &e {
                    reasons.insert(reason.clone());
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
    // A structural vector for each §4 rule M5 owns.
    for reason in [
        "open on a unit with no lock",
        "scale on a unit with no older()",
        "add-deadline-height on a unit that has an after()",
        "a constant 0 or 1 alternative takes only keep",
        "off is not valid on the root unit",
        "add-deadline-height is valid only on a branch or a root unit that is the whole script",
        "a script-less root unit takes only keep",
        "to-wait on a unit whose after()s are of both kinds",
    ] {
        assert!(reasons.contains(reason), "no vector for \"{reason}\"");
    }
    assert!(reasons.iter().any(|r| r.ends_with(SORTED_REASON)));
}

/// The committed M5 vectors equal the generated ones byte for byte (line
/// endings normalised, so a CRLF checkout does not fail it).
#[test]
fn m5_row_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (_, files) = corpus();
    let names: Vec<&str> = corpus_m5::vectors().iter().map(|v| v.name).collect();
    assert!(names.len() >= 35, "{}", names.len());
    for name in names {
        let f = files
            .iter()
            .find(|f| f.name == format!("{name}.json"))
            .unwrap();
        let committed = std::fs::read_to_string(dir.join(&f.name))
            .unwrap_or_else(|e| panic!("{}: {e}; rerun `mr vectors --out`", f.name))
            .replace("\r\n", "\n");
        assert!(
            committed == f.contents,
            "{} drifted; rerun `mr vectors --out`",
            f.name
        );
    }
}

/// A preset id is resolved by the Q11 ids, not by position: the header
/// refuses exactly the ids no preset has.
#[test]
fn m5_row_header_preset_ids() {
    for id in 0u64..(1 << PRESET_ID_BITS) {
        let raw = Raw {
            preset: Some(id),
            ..Raw::default()
        };
        let known = Preset::ALL.iter().any(|p| u64::from(p.id()) == id);
        match dec(&raw.symbols()) {
            Ok(d) => {
                assert!(known, "{id}");
                assert_eq!(d.header.table, SlotTable::Preset(id as u8));
            }
            Err(e) => {
                assert!(!known, "{id}");
                assert_eq!(e, Error::UnknownPreset(id as u8));
            }
        }
    }
}

// ---- RA re-anchor to spec 5a12acd (plan §3 RA stage A) ---------------------

/// Every md1 LP4-ext encoding of `v`, minimal or not.
fn every_encoding(v: u32) -> Vec<Bits> {
    let needed = 32 - v.leading_zeros() as usize;
    let mut out = Vec::new();
    for l in needed..=14 {
        let mut b = Bits::new();
        b.varint_short(v, l);
        out.push(b);
    }
    for hi in needed.saturating_sub(14)..=15 {
        let mut b = Bits::new();
        b.varint_ext(v, hi);
        out.push(b);
    }
    out
}

fn write_varint_text(v: u32) -> String {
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

/// A row argument whose bits differ from `write_varint(value)` is refused
/// (spec §3 "the rows' arguments, as for the payload's").
#[test]
fn m5_row_arg_varint_equals_write_varint() {
    let mut checked = 0;
    // Every argument-taking opcode: set-wait, add-wait, to-wait take the
    // wait; scale, shift, to-deadline and the add-deadlines take a zigzag.
    for (code, values) in [
        (2u64, vec![1u32, 144, 16_383, 16_384, 65_535]),
        (3, vec![1, 144, 65_535]),
        (6, vec![1, 144]),
        (1, vec![zz(-1), zz(-3)]),
        (4, vec![zz(1), zz(-2), zz(300), zz(65_535)]),
        (7, vec![zz(0), zz(5)]),
        (8, vec![zz(1), zz(-1)]),
        (9, vec![zz(1), zz(-1)]),
    ] {
        for v in values {
            for bits in every_encoding(v) {
                let mut row = RowBits::new(1);
                row.mask[0] = true;
                row.fields.push(code, 4).extend(&bits);
                let r = dec(&raw_rows(1, 2, row.bits()).symbols());
                let minimal = bits.to_bit_string() == write_varint_text(v);
                if minimal {
                    assert!(
                        !matches!(r, Err(Error::NonMinimalVarint(_))),
                        "opcode {code} {v}: {r:?}"
                    );
                } else {
                    assert_eq!(
                        r,
                        Err(Error::NonMinimalVarint("row argument")),
                        "opcode {code} {v} {}",
                        bits.to_bit_string()
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 200, "{checked}");
}

/// Preset id 0 is `none`, 1 `classic`; an unassigned id is refused as it is
/// read (spec §5b; E11, E13 folded; Q11-provisional ids).
#[test]
fn m5_row_preset_id_unassigned_refused() {
    assert_eq!(PRESET_ID_NONE, 0);
    assert_eq!(PRESET_ID_CLASSIC, 1);
    for id in 0u64..(1 << PRESET_ID_BITS) {
        let raw = Raw {
            u_field: u_field(2),
            preset: Some(id),
            ..Raw::default()
        };
        let bits = raw.bits();
        let got = dec(&bits.symbols());
        if id <= 1 {
            assert!(got.is_ok(), "{id}: {got:?}");
        } else {
            assert_eq!(got, Err(Error::UnknownPreset(id as u8)));
            // A later field the header would refuse is never reached.
            let with_more = Raw {
                own_wallet: Some((vec![true], vec![true])),
                ..raw.clone()
            };
            assert_eq!(
                dec(&with_more.symbols()),
                Err(Error::UnknownPreset(id as u8))
            );
        }
    }
}

/// The row mask is written unit 0 first; each changed unit's argument follows
/// its opcode at once; keep has no opcode (spec §5b; E14 folded; Q11).
#[test]
fn m5_row_mask_layout() {
    // U = 3: `shift:+1 keep set-wait:144`: mask 101, then unit 0's opcode and
    // argument, then unit 2's.
    let row = r("shift:+1 keep set-wait:144");
    let h = hdr(3, 2, SlotTable::Rows(vec![row.clone()]));
    let mut want = Bits::new();
    want.bit(true).bit(false).bit(true);
    want.push(4, 4).varint(zz(1));
    want.push(2, 4).varint(144);
    let raw = raw_rows(3, 2, want.clone());
    assert_eq!(
        h.encode(&CardRows).unwrap().to_bit_string(),
        raw.bits().to_bit_string()
    );
    // Not the other orders: opcodes first then arguments, or the mask
    // reversed.
    let mut ops_first = Bits::new();
    ops_first.bit(true).bit(false).bit(true);
    ops_first.push(4, 4).push(2, 4).varint(zz(1)).varint(144);
    assert_ne!(
        raw_rows(3, 2, ops_first).bits().to_bit_string(),
        raw.bits().to_bit_string()
    );
    // Keep writes nothing: an all-keep row is its mask alone.
    let keep = hdr(3, 2, SlotTable::Rows(vec![r("keep keep keep")]));
    let mut mask = Bits::new();
    mask.bit(false).bit(false).bit(false);
    assert_eq!(
        keep.encode(&CardRows).unwrap().to_bit_string(),
        raw_rows(3, 2, mask).bits().to_bit_string()
    );
    assert_eq!(row_bit_len(&r("keep keep keep"), 3).unwrap(), 3);
    assert_eq!(row_bit_len(&row, 3).unwrap(), want.len());
    assert_eq!(dec(&raw.symbols()).unwrap().header, h);
}

/// Preset `none` with S ≠ 1 is refused as the preset id is read; `classic`'s
/// own S and rows-equal-preset wait for the template (spec §5b; E16, r35
/// N-2).
#[test]
fn m5_row_none_s_ne_1_at_preset_id() {
    for s in [2u64, 3, 32] {
        let raw = Raw {
            s_field: s - 1,
            preset: Some(u64::from(PRESET_ID_NONE)),
            // A later field that would itself be refused: never reached.
            own_wallet: Some((vec![false; s as usize - 1], vec![])),
            ..Raw::default()
        };
        assert_eq!(
            dec(&raw.symbols()),
            Err(Error::PresetSlotMismatch {
                preset: "none",
                slots: s as u8,
                expected: 1,
            }),
            "S = {s}"
        );
    }
    // `classic` with any S decodes at the header; its own S is resolve's.
    for s in [2u64, 3, 32] {
        let raw = Raw {
            s_field: s - 1,
            preset: Some(u64::from(PRESET_ID_CLASSIC)),
            ..Raw::default()
        };
        assert!(dec(&raw.symbols()).is_ok(), "classic S = {s}");
    }
}
