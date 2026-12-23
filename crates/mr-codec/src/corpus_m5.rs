//! M5's vector family (plan §4): rows and slot-table presets (spec §5a, §5b).
//!
//! A vector is a template and either a header (encoded with the card's row
//! layout, [`CardRows`]), raw header bits (an encoding the writer cannot
//! produce), or rows given to the writer ([`writer_table`]). Its JSON records
//! the template's unit list; for a header, H as a `0`/`1` string, Lh, its
//! symbols (codex32 alphabet, no `mr1`, no checksum), the decoded header or
//! its refusal, each row's bits, and the table [`resolve`] gives on the
//! template or its refusal; for the writer, the canonical table or the
//! refusal. As M4's, a header is not a card, so each vector is
//! `<name>.json` alone (*default*).
//!
//! Tags: none. A header vector carries the version field, normative since
//! the owner closed §9 Q1 (2026-10-04), and the row layout and preset ids are
//! ruled (Q11 closed); a writer vector's output names a preset by name, not
//! id.

use serde_json::{Value, json};

use crate::Error;
use crate::corpus_m4::{B, bit_string, card_bit, header_json, shape_bit, symbols_of};
use crate::eval::{EpochAxis, Row};
use crate::header::{self, Header, RowCodec, SeatMap, SlotTable};
use crate::layout::{Question, VERSION};
use crate::rows::{CardRows, OPCODE_BITS, Preset, resolve, writer_table};
use crate::template::{Keys, parse_template};
use crate::tree::NUMS_X_ONLY_HEX;
use crate::walk::unit_walk;

/// One M5 vector.
#[derive(Debug, Clone)]
pub struct RowVector {
    /// Name (file family).
    pub name: &'static str,
    /// TRACE rows it pins.
    pub trace_rows: &'static [&'static str],
    /// What the vector shows.
    pub note: &'static str,
    /// The template (`NUMS` stands for the BIP-341 H point's x-only hex).
    pub template: &'static str,
    /// The input.
    pub input: RowInput,
}

/// A vector's input.
#[derive(Debug, Clone)]
pub enum RowInput {
    /// A header the writer encodes with [`CardRows`].
    Header(Box<Header>),
    /// Raw header bits, zero-padded to a symbol boundary.
    Bits(Vec<bool>),
    /// Rows (text) given to [`writer_table`] with this epoch axis.
    Writer(EpochAxis, Vec<&'static str>),
}

const V: u64 = VERSION as u64;

/// The spec's owner-heir template (U = 2, L = 1).
pub const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// The spec's 3-of-5 with two heirs (U = 3, L = 2).
pub const THREE_OF_FIVE: &str = "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after(1260000)))))";
/// Spec §5a's two-`andor` shape (U = 4, every unit an `older()`).
pub const TWO_ANDOR: &str = "wsh(and_v(v:andor(pk(@0),older(5),and_v(v:pk(@1),older(10))),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))";
/// A root unit that holds the lock outside every branch (U = 3).
pub const ROOT_LOCKS: &str = "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))";
/// A whole-script root unit.
pub const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// A bare `sortedmulti` root unit.
pub const SORTED: &str = "wsh(sortedmulti(2,@0,@1,@2))";
/// Spec §5a's `sortedmulti_a` tap leaf.
pub const SORTED_A: &str = "tr(NUMS,{sortedmulti_a(2,@0,@1,@2),and_v(v:pk(@3),older(52560))})";
/// A constant `0` alternative from `l:` (unit 1).
pub const L_WRAP: &str = "wsh(or_d(pk(@0),l:and_v(v:pk(@1),older(144))))";
/// A unit with `after()`s of both kinds (unit 1).
pub const BOTH_AFTERS: &str =
    "wsh(or_d(pk(@0),and_v(v:after(900000),and_v(v:pk(@1),after(1800000000)))))";
/// A split whose alternatives are both branches, inside the Z of an `or_d`.
pub const NESTED: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))";
/// Script-less root units.
pub const WPKH: &str = "wpkh(@0)";
/// A key-path-only `tr()`.
pub const TR_KEY: &str = "tr(@0)";

/// Δ = 52,560 blocks; the template's own `after()` anchors it.
pub const HEIGHT: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// Δ = 52,560 blocks anchored in the header at 900,000 (a template with no
/// height `after()`).
pub const HEIGHT_HEADER_ANCHOR: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// Both kinds: Δ = 52,560 blocks, the template's height anchor; Δ = one year
/// of seconds, anchored in the header.
pub const BOTH: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: None,
    anchor_time: Some(1_800_000_000),
};

/// Both deltas, each kind anchored by the template's own `after()`.
pub const BOTH_TEMPLATE_ANCHORS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: None,
    anchor_time: None,
};

/// No epoch axis.
pub const NO_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

fn row(text: &str) -> Row {
    text.parse().expect("vector rows parse")
}

/// A header on `units` units with `axis`, the rows form (or `table`).
fn hdr(units: u8, axis: EpochAxis, table: SlotTable, slots: u8) -> Header {
    Header {
        axis,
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

fn rows_hdr(units: u8, axis: EpochAxis, rows: &[&str]) -> Header {
    let rs: Vec<Row> = rows.iter().map(|r| row(r)).collect();
    let s = rs.len() as u8 + 1;
    hdr(units, axis, SlotTable::Rows(rs), s)
}

fn h(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    template: &'static str,
    hd: Header,
) -> RowVector {
    RowVector {
        name,
        trace_rows,
        note,
        template,
        input: RowInput::Header(Box::new(hd)),
    }
}

fn raw(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    template: &'static str,
    b: B,
) -> RowVector {
    RowVector {
        name,
        trace_rows,
        note,
        template,
        input: RowInput::Bits(b.0),
    }
}

fn w(
    name: &'static str,
    trace_rows: &'static [&'static str],
    note: &'static str,
    template: &'static str,
    axis: EpochAxis,
    rows: &[&'static str],
) -> RowVector {
    RowVector {
        name,
        trace_rows,
        note,
        template,
        input: RowInput::Writer(axis, rows.to_vec()),
    }
}

/// A rows-form header prefix with no epoch axis (spec §3 *Shapes*'
/// order): version, the card flags (seat = letter only), shape block 0's
/// flags (none set), U and S; the rows follow.
fn rows_prefix(units: u64, slots: u64) -> B {
    let mut b = B::start(V, &[card_bit::SEAT_LETTER]);
    b.shape(&[]);
    let u = match crate::layout::U_ENCODING {
        crate::layout::UnitCountEncoding::Count => units,
        crate::layout::UnitCountEncoding::CountMinusOne => units - 1,
    };
    b.push(u, header::UNITS_BITS)
        .push(slots - 1, header::SLOTS_BITS);
    b
}

/// A two-unit header (owner-heir's U) whose one row changes unit 1 with
/// `opcode` and the argument bits `arg` written by `f`.
fn one_op(opcode: u64, f: impl FnOnce(&mut B)) -> B {
    let mut b = rows_prefix(2, 2);
    b.push(0b01, 2).push(opcode, OPCODE_BITS);
    f(&mut b);
    b
}

/// Every M5 vector, in generation order.
pub fn vectors() -> Vec<RowVector> {
    const S1: &[&str] = &["m5_row_scriptless_s1_only"];
    const SORTED_V: &[&str] = &[
        "m5_row_vec_sorted_refusals",
        "m5_row_addwait_sortedmulti_refused",
    ];
    const SCRIPTLESS_V: &[&str] = &[
        "m5_row_vec_scriptless_root",
        "m5_row_scriptless_root_nonkeep_refused",
    ];
    const ARG: &[&str] = &["m5_row_arg_range_refused"];

    // Raw encodings the writer cannot produce.
    // Nothing follows S: the rows form of one slot has no row.
    let s1 = rows_prefix(2, 1);
    // Preset none (id 0) with S = 2, no epoch axis.
    let none_s2 = {
        let mut b = B::start(V, &[card_bit::SEAT_LETTER]);
        b.shape(&[shape_bit::PRESET]);
        let u = match crate::layout::U_ENCODING {
            crate::layout::UnitCountEncoding::Count => 2,
            crate::layout::UnitCountEncoding::CountMinusOne => 1,
        };
        b.push(u, header::UNITS_BITS)
            .push(1, header::SLOTS_BITS)
            .push(
                u64::from(Preset::None.id()),
                crate::layout::PRESET_ID_BITS as usize,
            );
        b
    };
    let op10 = {
        let mut b = rows_prefix(2, 2);
        b.push(0b10, 2).push(10, OPCODE_BITS);
        b
    };
    let op15 = {
        let mut b = rows_prefix(2, 2);
        b.push(0b10, 2).push(15, OPCODE_BITS);
        b
    };
    // Mask 1111 on U = 4, then the bits end inside the first opcode.
    let truncated = {
        let mut b = rows_prefix(4, 2);
        b.push(0b1111, 4);
        b
    };
    // shift:+1 (zigzag 2) written with L = 3 (`0011 010`) instead of `0010 10`.
    let nonminimal = one_op(4, |b| {
        b.push(3, 4).push(2, 3);
    });
    let scale0 = one_op(1, |b| {
        b.varint(0);
    });
    let scale16 = one_op(1, |b| {
        b.varint(32);
    });
    let wait0 = one_op(2, |b| {
        b.varint(0);
    });
    let wait65536 = one_op(6, |b| {
        b.varint(65_536);
    });
    let shift0 = one_op(4, |b| {
        b.varint(0);
    });
    let deadline65536 = one_op(7, |b| {
        b.varint(131_071);
    });

    let classic_owner_heir: Vec<&str> = vec![
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep keep",
        "keep open",
        "keep open",
    ];

    vec![
        // ---- accepted headers -------------------------------------------
        h(
            "m5_row_vec_owner_heir_rows",
            &["m5_row_mask_encoding", "m5_row_slot0_implicit"],
            "owner-heir in rows form, S = 3: slot 0 is not written; each row is a 2-bit mask then the changed units' opcodes and arguments",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["keep shift:+1", "off keep"]),
        ),
        h(
            "m5_row_vec_every_opcode",
            &["m5_row_opcode_numbering", "m5_row_zigzag_varint"],
            "every opcode 0-9 with its argument, extremes of each range included",
            THREE_OF_FIVE,
            rows_hdr(
                3,
                BOTH,
                &[
                    "add-wait:144 scale:-1 shift:+1",
                    "add-deadline-height:+2 set-wait:1000 to-wait:4320",
                    "add-deadline-time:-3 to-deadline:0 open",
                    "off open keep",
                    "keep to-deadline:-65535 shift:-65535",
                    "add-wait:65535 scale:+15 shift:+65535",
                    "add-wait:1 scale:-15 to-wait:1",
                ],
            ),
        ),
        h(
            "m5_row_vec_sizes",
            &["m5_row_vec_sizes"],
            "a 4-unit template: rows changing one or two units with one numeric argument each cost 13 to 32 bits",
            TWO_ANDOR,
            rows_hdr(
                4,
                NO_AXIS,
                &[
                    "scale:-1 keep keep keep",
                    "set-wait:1 keep keep keep",
                    "scale:+2 keep keep scale:-2",
                    "scale:-1 keep set-wait:144 keep",
                    "set-wait:63 keep set-wait:63 keep",
                ],
            ),
        ),
        h(
            "m5_row_vec_preset_none",
            &["m5_row_preset_none", "m5_row_writer_none"],
            "preset none: S = 1, slot 0 only",
            OWNER_HEIR,
            hdr(2, HEIGHT, SlotTable::Preset(Preset::None.id()), 1),
        ),
        h(
            "m5_row_vec_preset_classic_owner_heir",
            &["m5_row_preset_classic"],
            "preset classic on owner-heir (L = 1, no older()): 14 all-keep rows, open all, open the heir branch; S = 17, duplicates kept",
            OWNER_HEIR,
            hdr(2, HEIGHT, SlotTable::Preset(Preset::Classic.id()), 17),
        ),
        h(
            "m5_row_vec_preset_classic_3of5",
            &["m5_row_preset_classic"],
            "preset classic on 3of5-2heirs (L = 2): rows 1-14 scale the older() unit by -s; S = 18",
            THREE_OF_FIVE,
            hdr(3, HEIGHT, SlotTable::Preset(Preset::Classic.id()), 18),
        ),
        h(
            "m5_row_vec_sortedmulti_a_leaf_off",
            SORTED_V,
            "off on the sortedmulti_a leaf is accepted",
            SORTED_A,
            rows_hdr(2, NO_AXIS, &["off keep"]),
        ),
        // ---- header-level refusals (no template needed) -----------------
        raw(
            "m5_row_vec_rows_form_s1_refused",
            &["m5_row_rows_form_s1_refused"],
            "rows form with S = 1 is none written out",
            OWNER_HEIR,
            s1,
        ),
        raw(
            "m5_row_vec_opcode_10_refused",
            &["m5_row_opcode_10_15_refused"],
            "opcode 10 is unused",
            OWNER_HEIR,
            op10,
        ),
        raw(
            "m5_row_vec_opcode_15_refused",
            &["m5_row_opcode_10_15_refused"],
            "opcode 15 is unused",
            OWNER_HEIR,
            op15,
        ),
        raw(
            "m5_row_vec_truncated_refused",
            &["m5_row_mask_encoding"],
            "U = 4, mask 1111, and the bits end inside the first opcode",
            TWO_ANDOR,
            truncated,
        ),
        raw(
            "m5_row_vec_arg_nonminimal_refused",
            &["m5_row_zigzag_varint"],
            "shift:+1 with its zigzag varint written with one length bit too many",
            OWNER_HEIR,
            nonminimal,
        ),
        raw(
            "m5_row_vec_arg_scale_zero_refused",
            ARG,
            "scale k = 0",
            OWNER_HEIR,
            scale0,
        ),
        raw(
            "m5_row_vec_arg_scale_16_refused",
            ARG,
            "scale k = +16 (zigzag 32)",
            OWNER_HEIR,
            scale16,
        ),
        raw(
            "m5_row_vec_arg_wait_zero_refused",
            ARG,
            "set-wait 0",
            OWNER_HEIR,
            wait0,
        ),
        raw(
            "m5_row_vec_arg_wait_65536_refused",
            ARG,
            "to-wait 65,536",
            OWNER_HEIR,
            wait65536,
        ),
        raw(
            "m5_row_vec_arg_shift_zero_refused",
            ARG,
            "shift j = 0",
            OWNER_HEIR,
            shift0,
        ),
        raw(
            "m5_row_vec_arg_deadline_65536_refused",
            ARG,
            "to-deadline j = -65,536 (zigzag 131,071)",
            OWNER_HEIR,
            deadline65536,
        ),
        // ---- table refusals on the template -----------------------------
        raw(
            "m5_row_vec_none_s_mismatch_refused",
            &["m5_row_preset_s_mismatch_refused"],
            "preset none with S = 2: none's own S is 1, refused at the header \
             as the preset id is read (the writer cannot produce it)",
            OWNER_HEIR,
            none_s2,
        ),
        h(
            "m5_row_vec_classic_s_mismatch_refused",
            &["m5_row_preset_s_mismatch_refused"],
            "preset classic with S = 16 on owner-heir, whose classic S is 17",
            OWNER_HEIR,
            hdr(2, HEIGHT, SlotTable::Preset(Preset::Classic.id()), 16),
        ),
        h(
            "m5_row_vec_rows_equal_classic_refused",
            &["m5_row_equal_preset_refused"],
            "owner-heir's classic expansion written out as rows",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &classic_owner_heir),
        ),
        h(
            "m5_row_vec_open_no_lock_refused",
            &["m5_row_missing_target_refused"],
            "open on a unit with no lock",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["open keep"]),
        ),
        h(
            "m5_row_vec_scale_no_older_refused",
            &["m5_row_missing_target_refused"],
            "scale on a unit with no older()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["keep scale:-1"]),
        ),
        h(
            "m5_row_vec_set_wait_no_older_refused",
            &["m5_row_missing_target_refused"],
            "set-wait on a unit with no older()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["keep set-wait:10"]),
        ),
        h(
            "m5_row_vec_to_deadline_no_older_refused",
            &["m5_row_missing_target_refused"],
            "to-deadline on a unit with no older()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["keep to-deadline:0"]),
        ),
        h(
            "m5_row_vec_shift_no_after_refused",
            &["m5_row_missing_target_refused"],
            "shift on a unit with no after()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["shift:+1 keep"]),
        ),
        h(
            "m5_row_vec_to_wait_no_after_refused",
            &["m5_row_missing_target_refused"],
            "to-wait on a unit with no after()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["to-wait:1 keep"]),
        ),
        h(
            "m5_row_vec_addwait_on_older_refused",
            &["m5_row_missing_target_refused"],
            "add-wait on a unit that has an older()",
            TWO_ANDOR,
            rows_hdr(4, NO_AXIS, &["keep add-wait:5 keep keep"]),
        ),
        h(
            "m5_row_vec_add_deadline_on_after_refused",
            &["m5_row_add_deadline_on_after_refused"],
            "add-deadline-height on a unit that has an after()",
            OWNER_HEIR,
            rows_hdr(2, HEIGHT, &["keep add-deadline-height:+1"]),
        ),
        h(
            "m5_row_vec_const_unit_nonkeep_refused",
            &["m5_row_const_unit_nonkeep_refused"],
            "off on the constant 0 of an l: wrapper",
            L_WRAP,
            rows_hdr(3, NO_AXIS, &["keep off keep"]),
        ),
        h(
            "m5_row_vec_off_root_refused",
            &["m5_row_off_root_refused"],
            "off on the root unit",
            ROOT_LOCKS,
            rows_hdr(3, HEIGHT, &["keep keep off"]),
        ),
        h(
            "m5_row_vec_addwait_partial_root_refused",
            &["m5_row_addwait_partial_root_refused"],
            "add-wait on a root unit that is not the whole script",
            ROOT_LOCKS,
            rows_hdr(3, HEIGHT, &["keep keep add-wait:10"]),
        ),
        h(
            "m5_row_vec_add_deadline_partial_root_refused",
            &["m5_row_addwait_partial_root_refused"],
            "add-deadline-height on a root unit that is not the whole script",
            ROOT_LOCKS,
            rows_hdr(3, HEIGHT, &["keep keep add-deadline-height:+1"]),
        ),
        h(
            "m5_row_vec_sortedmulti_addwait_refused",
            SORTED_V,
            "add-wait on a bare sortedmulti root unit",
            SORTED,
            rows_hdr(1, NO_AXIS, &["add-wait:144"]),
        ),
        h(
            "m5_row_vec_sortedmulti_add_deadline_refused",
            SORTED_V,
            "add-deadline-height on a bare sortedmulti root unit",
            SORTED,
            rows_hdr(1, HEIGHT_HEADER_ANCHOR, &["add-deadline-height:+1"]),
        ),
        h(
            "m5_row_vec_sortedmulti_a_leaf_add_deadline_refused",
            SORTED_V,
            "the spec's `add-deadline-height:+1 keep` on the sortedmulti_a leaf",
            SORTED_A,
            rows_hdr(2, HEIGHT_HEADER_ANCHOR, &["add-deadline-height:+1 keep"]),
        ),
        h(
            "m5_row_vec_sortedmulti_a_leaf_addwait_refused",
            SORTED_V,
            "add-wait on the sortedmulti_a leaf",
            SORTED_A,
            rows_hdr(2, NO_AXIS, &["add-wait:144 keep"]),
        ),
        h(
            "m5_row_vec_scriptless_wpkh_refused",
            SCRIPTLESS_V,
            "add-wait on wpkh(@0)'s script-less root unit",
            WPKH,
            rows_hdr(1, NO_AXIS, &["add-wait:144"]),
        ),
        h(
            "m5_row_vec_scriptless_tr_refused",
            SCRIPTLESS_V,
            "add-deadline-height on a key-path-only tr()'s script-less root unit",
            TR_KEY,
            rows_hdr(1, HEIGHT_HEADER_ANCHOR, &["add-deadline-height:+1"]),
        ),
        h(
            "m5_row_vec_towait_mixed_refused",
            &["m5_row_towait_mixed_kinds_refused"],
            "to-wait on a unit whose after()s are of both kinds",
            BOTH_AFTERS,
            rows_hdr(2, BOTH_TEMPLATE_ANCHORS, &["keep to-wait:1"]),
        ),
        // ---- the writer (create and upgrade) ----------------------------
        w(
            "m5_row_vec_writer_none",
            &["m5_row_writer_none"],
            "a table with no rows is written as preset none",
            OWNER_HEIR,
            HEIGHT,
            &[],
        ),
        w(
            "m5_row_vec_writer_classic",
            &["m5_row_preset_classic", "m5_row_equal_preset_refused"],
            "classic's expansion given as rows is written as preset classic",
            OWNER_HEIR,
            HEIGHT,
            &classic_owner_heir,
        ),
        w(
            "m5_row_vec_writer_scriptless_all_keep_refused",
            &["m5_row_scriptless_s1_only", "m5_row_vec_scriptless_root"],
            "wpkh(@0): the only row its root unit admits is all keep, which is refused, so S = 1 only",
            WPKH,
            NO_AXIS,
            &["keep"],
        ),
        w(
            "m5_row_vec_writer_classic_no_lock_refused",
            S1,
            "classic on a lockless template (L = 0) is refused",
            WPKH,
            NO_AXIS,
            &[
                "keep", "keep", "keep", "keep", "keep", "keep", "keep", "keep", "keep", "keep",
                "keep", "keep", "keep", "keep", "keep",
            ],
        ),
        w(
            "m5_row_vec_writer_no_path_refused",
            &["m5_row_no_spending_path_refused"],
            "removing every branch leaves no spending path",
            NESTED,
            NO_AXIS,
            &["off off off"],
        ),
    ]
}

/// The questions a vector depends on: none (the version field is normative
/// since Q1's closing, the row layout and preset ids since Q11's).
pub fn provisional(_vec: &RowVector) -> Vec<Question> {
    Vec::new()
}

fn table_json(table: &SlotTable, slots: u8) -> Value {
    match table {
        SlotTable::Preset(id) => json!({
            "preset": Preset::from_id(*id).map(Preset::name).unwrap_or("?"),
            "slots": slots,
        }),
        SlotTable::Rows(rows) => json!({
            "rows": rows.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "slots": slots,
        }),
    }
}

fn axis_json(a: &EpochAxis) -> Value {
    json!({
        "delta_blocks": a.delta_height,
        "delta_seconds": a.delta_time,
        "anchor_height": a.anchor_height,
        "anchor_time": a.anchor_time,
    })
}

/// A vector's JSON.
pub fn vector_json(vec: &RowVector) -> Result<Value, Error> {
    let text = vec.template.replace("NUMS", NUMS_X_ONLY_HEX);
    let tpl = parse_template(&text, Keys::Synthetic, crate::Network::Testnet)?;
    let walk = unit_walk(&tpl.descriptor)?;
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "note": vec.note,
        "template": text,
        "units": walk.units.iter().map(|u| u.text.clone()).collect::<Vec<_>>(),
    });
    let bits: Vec<bool> = match &vec.input {
        RowInput::Writer(axis, rows) => {
            out["axis"] = axis_json(axis);
            out["rows_given"] = json!(rows);
            let rs: Result<Vec<Row>, Error> = rows.iter().map(|r| r.parse::<Row>()).collect();
            out["writer"] = match rs.and_then(|rs| writer_table(&walk, *axis, rs)) {
                Ok((table, s)) => json!({ "ok": true, "table": table_json(&table, s) }),
                Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
            };
            return Ok(out);
        }
        RowInput::Header(hd) => {
            let hb = hd.encode(&CardRows)?;
            (0..hb.bit_len()).map(|i| hb.bit(i) == Some(true)).collect()
        }
        RowInput::Bits(b) => b.clone(),
    };
    let symbols = symbols_of(&bits);
    out["header_bits"] = json!(bit_string(&bits));
    out["lh"] = json!(bits.len());
    out["symbols"] = json!(
        symbols
            .iter()
            .map(|&s| crate::codex32::symbol_char(s, false))
            .collect::<String>()
    );
    match header::decode(&symbols, &CardRows) {
        Ok(d) => {
            out["decode"] =
                json!({ "ok": true, "header": header_json(&d.header), "symbols_used": d.symbols });
            if let SlotTable::Rows(rows) = &d.header.table {
                let mut per = Vec::new();
                for r in rows {
                    let mut wr = md_codec::bitstream::BitWriter::new();
                    CardRows.write_row(&mut wr, d.header.units, r)?;
                    let n = wr.bit_len();
                    let bytes = wr.into_bytes();
                    let rb: Vec<bool> = (0..n)
                        .map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
                        .collect();
                    per.push(json!({ "row": r.to_string(), "bits": bit_string(&rb), "len": n }));
                }
                out["row_bits"] = json!(per);
            }
            out["table"] = match resolve(&d.header.table, d.header.slots, &walk.units) {
                Ok(rows) => json!({
                    "ok": true,
                    "slots": d.header.slots,
                    "rows": rows.iter().map(ToString::to_string).collect::<Vec<_>>(),
                }),
                Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
            };
        }
        Err(e) => out["decode"] = json!({ "ok": false, "refusal": e.to_string() }),
    }
    Ok(out)
}
