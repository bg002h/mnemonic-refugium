//! M3's vector families (plan §4): the unit walk, the member evaluator and
//! D11's rendering. Each vector is a template, an epoch axis and rows; its
//! JSON records the lexer's result, the ordered unit list, and per row the
//! member script (or the refusal), its valued locks and what rust-miniscript
//! says of it. Vectors with keys (descriptors, addresses, the Liana key)
//! depend on the purpose number 270028 through the synthetic keys' origin
//! paths (untagged since §9 Q35's closing, spec PR 35); the rest are
//! key-independent.
//!
//! An M3 vector has no card yet (the header and row codecs are M4/M5), so
//! its file family is `<name>.json` alone (*default*).

use bitcoin::bip32::Xpub;
use serde_json::{Value, json};

use crate::eval::{EpochAxis, Evaluator, Row, member_analysis};
use crate::layout::Question;
use crate::template::{Keys, parse_template};
use crate::tree::{AbsKind, NUMS_X_ONLY_HEX};
use crate::walk::UnitKind;
use crate::{Network, render};

/// How a vector evaluates its rows.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    /// Each row alone as slot 1 of a two-slot table, member (0, 1) (the
    /// spec's "template → ordered unit list → per-row member script, or the
    /// expected refusal").
    PerRow,
    /// The rows as one table, members at the given (e, s).
    Table(&'static [(u64, usize)]),
}

/// One M3 vector.
#[derive(Debug, Clone)]
pub struct EvalVector {
    /// Name (file family).
    pub name: &'static str,
    /// TRACE rows it pins.
    pub trace_rows: &'static [&'static str],
    /// Template text (typed numbering).
    pub template: String,
    /// The epoch axis.
    pub axis: EpochAxis,
    /// Rows, in `op op …` text.
    pub rows: Vec<String>,
    /// Evaluation mode.
    pub mode: Mode,
    /// Render descriptors, addresses and the BIP 388 policy (keyed).
    pub keyed: bool,
}

const HEIGHT_AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// The axis of a template whose only `after()`s are heights: Δ = 52,560, the
/// template supplies the anchor (a header anchor is ignored then).
const H: EpochAxis = HEIGHT_AXIS;

/// No epoch axis.
const NONE: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

fn v(
    name: &'static str,
    trace_rows: &'static [&'static str],
    template: &str,
    axis: EpochAxis,
    rows: &[&str],
) -> EvalVector {
    EvalVector {
        name,
        trace_rows,
        template: template.replace("NUMS", NUMS_X_ONLY_HEX),
        axis,
        rows: rows.iter().map(|r| (*r).to_owned()).collect(),
        mode: Mode::PerRow,
        keyed: false,
    }
}

fn t(
    name: &'static str,
    trace_rows: &'static [&'static str],
    template: &str,
    axis: EpochAxis,
    rows: &[&str],
    points: &'static [(u64, usize)],
) -> EvalVector {
    EvalVector {
        mode: Mode::Table(points),
        ..v(name, trace_rows, template, axis, rows)
    }
}

const CORPUS: &[&str] = &["m3_walk_vec_corpus"];
const FAMILY: &[&str] = &["m3_eval_vec_eval_family"];

/// The six template presets (spec §7 `create`, "Template presets").
pub const PRESETS: [(&str, &str); 6] = [
    (
        "owner-heir",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    ),
    (
        "owner-heir-tr",
        "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
    ),
    (
        "2of3-heir",
        "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))",
    ),
    (
        "2of3-heir-tr",
        "tr(UNSPENDABLE(liana),{thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pk(@3),after(1260000))})",
    ),
    (
        "3of5-2heirs",
        "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after(1260000)))))",
    ),
    (
        "3of5-2heirs-tr",
        "tr(UNSPENDABLE(liana),{thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),{and_v(v:pk(@5),older(65535)),and_v(v:pk(@6),after(1260000))}})",
    ),
];

/// Every M3 vector, in generation order.
pub fn vectors() -> Vec<EvalVector> {
    let or_c = "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))";
    let owner_heir = PRESETS[0].1;
    let owner_heir_tr = PRESETS[1].1;
    let mut out = vec![
        // ---- each preset's unit list (spec §7 presets "units" column) ----
        v(
            "m3_walk_vec_preset_owner_heir",
            &["m3_walk_branch_order"],
            PRESETS[0].1,
            H,
            &["keep off", "off keep"],
        ),
        v(
            "m3_walk_vec_preset_owner_heir_tr",
            &["m3_walk_branch_order"],
            PRESETS[1].1,
            H,
            &["keep off", "off keep"],
        ),
        v(
            "m3_walk_vec_preset_2of3_heir",
            &["m3_walk_branch_order"],
            PRESETS[2].1,
            H,
            &["keep off"],
        ),
        v(
            "m3_walk_vec_preset_2of3_heir_tr",
            &["m3_walk_branch_order"],
            PRESETS[3].1,
            H,
            &["keep off"],
        ),
        v(
            "m3_walk_vec_preset_3of5_2heirs",
            &["m3_walk_branch_order"],
            PRESETS[4].1,
            H,
            &["keep off keep", "keep scale:-1 keep"],
        ),
        v(
            "m3_walk_vec_preset_3of5_2heirs_tr",
            &["m3_walk_branch_order"],
            PRESETS[5].1,
            H,
            &["keep off keep", "keep scale:-1 keep"],
        ),
        // ---- §5a walk corpus ----
        v(
            "m3_walk_vec_two_andor",
            &["m3_walk_vec_two_andor", "m3_walk_vec_corpus"],
            "wsh(and_v(v:andor(pk(@0),older(5),and_v(v:pk(@1),older(10))),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))",
            NONE,
            &[
                "off keep keep keep",
                "keep off keep off",
                "open keep keep keep",
                "off off keep keep",
            ],
        ),
        v(
            "m3_walk_vec_thresh_disjunction",
            CORPUS,
            "wsh(or_i(thresh(2,pk(@0),a:pk(@1),a:or_b(pk(@2),a:pk(@3))),and_v(v:pk(@4),after(900000))))",
            H,
            &["keep off", "off keep", "add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_l_wrapper",
            CORPUS,
            "wsh(or_d(pk(@0),l:and_v(v:pk(@1),older(144))))",
            NONE,
            &["keep keep off", "keep keep scale:-1", "keep off keep"],
        ),
        v(
            "m3_walk_vec_u_wrapper",
            CORPUS,
            "wsh(or_d(pk(@0),u:and_v(v:pk(@1),older(144))))",
            NONE,
            &["keep off keep"],
        ),
        v(
            "m3_walk_vec_and_n_zero",
            CORPUS,
            "wsh(or_d(pk(@0),and_n(pk(@1),older(144))))",
            NONE,
            &["keep off keep", "keep set-wait:10 keep"],
        ),
        v(
            "m3_walk_vec_tr_nested_right",
            CORPUS,
            "tr(@0,{pk(@1),{pk(@2),pk(@3)}})",
            NONE,
            &["keep off keep", "off keep keep", "off off off"],
        ),
        v(
            "m3_walk_vec_tr_nested_left",
            CORPUS,
            "tr(@0,{{pk(@1),pk(@2)},pk(@3)})",
            NONE,
            &["keep off keep", "keep keep off", "off off off"],
        ),
        v(
            "m3_walk_vec_one_leaf_real",
            CORPUS,
            "tr(@0,and_v(v:pk(@1),after(900000)))",
            H,
            &["shift:+1", "off"],
        ),
        v(
            "m3_walk_vec_one_leaf_nums",
            CORPUS,
            "tr(NUMS,and_v(v:pk(@0),after(900000)))",
            H,
            &["shift:+1", "off"],
        ),
        v(
            "m3_walk_vec_leaf_or_d",
            CORPUS,
            "tr(@0,{or_d(pk(@1),and_v(v:pk(@2),older(144))),pk(@3)})",
            NONE,
            &["off keep keep", "keep off keep", "keep keep off"],
        ),
        v(
            "m3_walk_vec_remove_or_b",
            CORPUS,
            "wsh(or_b(pk(@0),s:pk(@1)))",
            NONE,
            &["off keep", "keep off"],
        ),
        v(
            "m3_walk_vec_remove_or_c",
            CORPUS,
            or_c,
            NONE,
            &["off keep", "keep off"],
        ),
        v(
            "m3_walk_vec_remove_or_d",
            CORPUS,
            owner_heir,
            H,
            &["off keep", "keep off"],
        ),
        v(
            "m3_walk_vec_remove_or_i",
            CORPUS,
            "wsh(or_i(and_v(v:pk(@0),older(144)),pk(@1)))",
            NONE,
            &["off keep", "keep off"],
        ),
        v(
            "m3_walk_vec_remove_andor",
            CORPUS,
            "wsh(andor(pk(@0),older(144),pk(@1)))",
            NONE,
            &["off keep", "keep off"],
        ),
        v(
            "m3_walk_vec_remove_andor_v",
            CORPUS,
            "wsh(and_v(andor(pk(@0),v:pk(@1),v:pk(@2)),pk(@3)))",
            NONE,
            &["keep off", "off keep"],
        ),
        v(
            "m3_walk_vec_remove_in_or_d_x",
            CORPUS,
            "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))",
            NONE,
            &["keep off keep", "off keep keep", "add-wait:9 keep keep"],
        ),
        // r35 N-1: the spec's own shape of the removal in an or_d's X.
        v(
            "m3_walk_vec_remove_andor_z_in_or_d_x",
            &["m3_walk_vec_remove_andor_z_in_or_d_x"],
            "wsh(or_d(andor(pk(@0),pk(@1),pk(@2)),pk(@3)))",
            NONE,
            &["keep off keep"],
        ),
        // r50 I-2 (build item (6)): the `or_i` removal in an or_d's X that
        // leaves an `and_v`, never dissatisfiable: the member row check
        // refuses it.
        v(
            "m3_walk_vec_remove_or_i_in_or_d_x_refused",
            &["m3_walk_vec_remove_or_i_in_or_d_x_refused"],
            "wsh(or_d(or_i(pk(@0),and_v(v:pk(@1),pk(@2))),pk(@3)))",
            NONE,
            &["off keep keep"],
        ),
        v(
            "m3_walk_vec_c_andor_x",
            CORPUS,
            "wsh(or_d(c:andor(pk(@0),pk_k(@1),pk_k(@2)),and_v(v:pk(@3),older(144))))",
            NONE,
            &["keep off"],
        ),
        v(
            "m3_walk_vec_nested_empty",
            CORPUS,
            "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))",
            NONE,
            &["keep off off", "off off off"],
        ),
        // add-wait in each position
        v(
            "m3_walk_vec_addwait_c",
            CORPUS,
            "wsh(or_i(pk(@0),pkh(@1)))",
            NONE,
            &["keep add-wait:144"],
        ),
        v(
            "m3_walk_vec_addwait_vc",
            CORPUS,
            or_c,
            NONE,
            &["keep add-wait:144", "off add-wait:144"],
        ),
        v(
            "m3_walk_vec_addwait_j",
            CORPUS,
            "wsh(or_i(j:multi(2,@0,@1),pk(@2)))",
            NONE,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_andor_pair",
            CORPUS,
            "wsh(andor(pk(@0),pk(@1),and_v(v:pk(@2),after(900000))))",
            H,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_or_d_x",
            CORPUS,
            owner_heir,
            H,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_n_or_d_x",
            CORPUS,
            "wsh(or_d(n:pk(@0),and_v(v:pk(@1),after(900000))))",
            H,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_or_b",
            CORPUS,
            "wsh(or_b(pk(@0),s:pk(@1)))",
            NONE,
            &["add-wait:144 keep", "keep add-wait:144"],
        ),
        v(
            "m3_walk_vec_addwait_or_i_in_or_d_x",
            CORPUS,
            "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))",
            NONE,
            &["keep add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_or_d_z_in_or_d_x",
            CORPUS,
            "wsh(or_d(or_d(pk(@0),pk(@1)),and_v(v:pk(@2),after(900000))))",
            H,
            &["keep add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_d_non_e_thresh",
            CORPUS,
            "wsh(or_i(thresh(2,pk(@0),s:pk(@1),sln:after(900000)),pk(@2)))",
            H,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_e_non_u_a1",
            CORPUS,
            "wsh(or_i(j:and_v(v:pk(@0),after(900000)),pk(@1)))",
            H,
            &["add-wait:144 keep"],
        ),
        v(
            "m3_walk_vec_addwait_n1_tap",
            CORPUS,
            "tr(NUMS,and_v(v:pk(@0),or_i(dv:after(900000),pk(@1))))",
            H,
            &["add-wait:144 keep", "keep add-wait:144"],
        ),
        v(
            "m3_walk_vec_liana_leaf_removed",
            CORPUS,
            owner_heir_tr,
            H,
            &["off keep"],
        ),
        v(
            "m3_walk_vec_to_deadline_header_anchor",
            CORPUS,
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
            H,
            &["keep to-deadline:0", "keep to-deadline:+2"],
        ),
        // branchless templates
        v(
            "m3_walk_vec_bare_multi",
            CORPUS,
            "wsh(multi(2,@0,@1,@2))",
            H,
            &["add-wait:144", "add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_bare_pk",
            CORPUS,
            "wsh(pk(@0))",
            H,
            &["add-wait:144", "add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_bare_thresh_keys",
            CORPUS,
            "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))",
            H,
            &["add-wait:144", "add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_bare_thresh_older",
            CORPUS,
            "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))",
            H,
            &["add-deadline-height:0", "add-wait:144"],
        ),
        v(
            "m3_walk_vec_bare_thresh_after",
            CORPUS,
            "wsh(thresh(2,pk(@0),s:pk(@1),sln:after(900000)))",
            H,
            &["add-wait:144", "add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_bare_sortedmulti",
            CORPUS,
            "wsh(sortedmulti(2,@0,@1,@2))",
            H,
            &["add-wait:144", "add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_tap_sortedmulti_a",
            CORPUS,
            "tr(NUMS,{sortedmulti_a(2,@0,@1,@2),and_v(v:pk(@3),older(52560))})",
            H,
            &[
                "add-deadline-height:+1 keep",
                "add-wait:144 keep",
                "off keep",
            ],
        ),
        v(
            "m3_walk_vec_scriptless_tr",
            CORPUS,
            "tr(@0)",
            NONE,
            &["keep", "off", "scale:-1"],
        ),
        v(
            "m3_walk_vec_scriptless_wpkh",
            CORPUS,
            "wpkh(@0)",
            NONE,
            &["keep", "open", "add-wait:144"],
        ),
        // add-deadline in each form
        v(
            "m3_walk_vec_add_deadline_or_d_x",
            CORPUS,
            owner_heir,
            H,
            &["add-deadline-height:+1 keep", "keep add-deadline-height:0"],
        ),
        v(
            "m3_walk_vec_add_deadline_or_c_x",
            CORPUS,
            or_c,
            H,
            &["add-deadline-height:0 keep"],
        ),
        v(
            "m3_walk_vec_add_deadline_mixing",
            CORPUS,
            "wsh(and_v(v:or_d(pk(@0),pk(@1)),or_d(pk(@2),and_v(v:pk(@3),after(1800000000)))))",
            EpochAxis {
                delta_height: Some(52_560),
                delta_time: Some(31_536_000),
                anchor_height: Some(900_000),
                anchor_time: None,
            },
            &[
                "add-deadline-height:0 keep keep keep",
                "add-deadline-time:0 keep keep keep",
            ],
        ),
        v(
            "m3_walk_vec_root_locks",
            &[
                "m3_walk_root_unit_cases",
                "m3_walk_branch_def",
                "m3_walk_vec_corpus",
            ],
            "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))",
            H,
            &["keep keep scale:-2", "keep shift:+1 keep"],
        ),
        // ---- §5a evaluation vectors ----
        t(
            "m3_eval_vec_clamp_shift",
            FAMILY,
            owner_heir,
            H,
            &["keep shift:-30"],
            &[(0, 1), (10, 1), (30, 1)],
        ),
        t(
            "m3_eval_vec_to_deadline_neg_j",
            FAMILY,
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
            H,
            &["keep to-deadline:-3"],
            &[(1, 1)],
        ),
        t(
            "m3_eval_vec_time_below_threshold",
            FAMILY,
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(500000100))))",
            EpochAxis {
                delta_height: None,
                delta_time: Some(9_830_400),
                anchor_height: None,
                anchor_time: None,
            },
            &["keep shift:-1"],
            &[(0, 1), (1, 1)],
        ),
        t(
            "m3_eval_vec_open_e5",
            FAMILY,
            owner_heir,
            H,
            &["keep open"],
            &[(5, 0), (5, 1)],
        ),
        t(
            "m3_eval_vec_addwait_or_d_off_z",
            FAMILY,
            owner_heir,
            H,
            &["add-wait:144 off"],
            &[(0, 1)],
        ),
        t(
            "m3_eval_vec_addwait_or_c_off_z",
            FAMILY,
            or_c,
            NONE,
            &["add-wait:144 off"],
            &[(0, 1)],
        ),
        t(
            "m3_eval_vec_add_deadline_neg_j",
            FAMILY,
            "wsh(or_i(pk(@0),pk(@1)))",
            EpochAxis {
                delta_height: Some(52_560),
                delta_time: None,
                anchor_height: Some(100_000),
                anchor_time: None,
            },
            &["keep add-deadline-height:-5"],
            &[(1, 1), (6, 1)],
        ),
        t(
            "m3_eval_vec_root_addwait_multi",
            &["m3_eval_vec_root_addwait_multi"],
            "wsh(multi(2,@0,@1,@2))",
            NONE,
            &["add-wait:144"],
            &[(0, 0), (0, 1)],
        ),
        t(
            "m3_eval_vec_include_every_path_keep_off",
            &["m3_eval_vec_include_every_path_keep_off"],
            "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pk(@3),after(1260000))))",
            H,
            &["keep off"],
            &[(0, 0), (0, 1)],
        ),
        t(
            "m3_eval_vec_time_epochs_0_11",
            &["m3_eval_vec_time_epochs_0_11"],
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1800000000))))",
            EpochAxis {
                delta_height: None,
                delta_time: Some(31_536_000),
                anchor_height: None,
                anchor_time: None,
            },
            &[],
            &[(0, 0), (11, 0)],
        ),
        t(
            "m3_eval_vec_height_epochs_9495",
            &["m3_eval_vec_height_epochs_9495"],
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(900000))))",
            H,
            &[],
            &[(0, 0), (9495, 0)],
        ),
        t(
            "m3_eval_vec_index_limit",
            &["m3_eval_vec_index_limit"],
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(100))))",
            EpochAxis {
                delta_height: Some(1),
                delta_time: None,
                anchor_height: None,
                anchor_time: None,
            },
            &["keep keep"; 31],
            &[(0, 0), (8_388_607, 31)],
        ),
        t(
            "m3_eval_vec_index_limit_s1",
            &["m3_eval_vec_index_limit"],
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(100))))",
            EpochAxis {
                delta_height: Some(1),
                delta_time: None,
                anchor_height: None,
                anchor_time: None,
            },
            &[],
            &[(0, 0), (268_435_455, 0)],
        ),
        // A value above its kind's range makes that member invalid (stress-2
        // ENC I2): slot 1 ends at epoch 20, slot 0 at 30,440.
        t(
            "m3_eval_vec_epoch21_member_invalid",
            &["m3_eval_vec_epoch21_member_invalid", "m3_eval_step3_clamp"],
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
            EpochAxis {
                delta_height: Some(16_384),
                delta_time: None,
                anchor_height: None,
                anchor_time: None,
            },
            &["keep shift:+30420"],
            &[(20, 1), (21, 1), (21, 0)],
        ),
        // ---- D11: keyed members ----
        EvalVector {
            keyed: true,
            ..t(
                "m3_eval_vec_liana_00_64_65",
                &["m3_eval_vec_liana_00_64_65"],
                owner_heir_tr,
                H,
                &["keep keep"; 31],
                &[(0, 0), (1, 0)],
            )
        },
        EvalVector {
            keyed: true,
            ..t(
                "m3_render_vec_liana_c_ge2",
                &["m3_render_liana_c_ge2"],
                owner_heir_tr,
                H,
                &["keep shift:+1", "off keep"],
                &[(0, 1), (2, 1), (2, 2)],
            )
        },
        EvalVector {
            keyed: true,
            ..t(
                "m3_render_vec_dropped_key",
                &["m3_eval_dropped_key_renumber"],
                "wsh(or_d(multi(2,@0,@1,@2),or_i(and_v(v:pk(@3),older(52560)),and_v(v:pk(@4),after(1260000)))))",
                H,
                &["keep off keep"],
                &[(0, 1), (1, 1)],
            )
        },
        // ---- M3 whole-diff review fold: what the output routes refuse ----
        // A height after() crossing 500,000,000 at epoch 1: member (1, 0) is
        // invalid, has no script, and every output route refuses it.
        EvalVector {
            keyed: true,
            ..t(
                "m3_render_vec_invalid_member",
                &["m3_render_invalid_member_refused"],
                "wsh(or_d(pk(@0),and_v(v:pk(@1),after(499990000))))",
                EpochAxis {
                    delta_height: Some(52_560),
                    delta_time: Some(31_536_000),
                    anchor_height: Some(900_000),
                    anchor_time: Some(1_800_000_000),
                },
                &[],
                &[(0, 0), (1, 0)],
            )
        },
        // Every leaf off under an unspendable internal key: a key-path-only
        // tr() with no spending path, which no output route renders.
        EvalVector {
            keyed: true,
            ..t(
                "m3_render_vec_keypath_only_unspendable",
                &["m3_render_keypath_only_unspendable_refused"],
                owner_heir_tr,
                H,
                &["off off"],
                &[(0, 0), (0, 1)],
            )
        },
    ];
    // m3_walk_vec_bare_* and the tap sortedmulti_a leaf need the header anchor
    // for add-deadline-height where the template has no height after; H
    // carries it.
    for vec in &mut out {
        debug_assert!(!vec.trace_rows.is_empty());
    }
    out
}

fn axis_json(a: &EpochAxis) -> Value {
    json!({
        "delta_blocks": a.delta_height,
        "delta_seconds": a.delta_time,
        "anchor_height": a.anchor_height,
        "anchor_time": a.anchor_time,
    })
}

fn kind_str(k: UnitKind) -> &'static str {
    match k {
        UnitKind::Branch => "branch",
        UnitKind::RootLocks => "root-locks",
        UnitKind::RootWholeScript => "root-whole-script",
        UnitKind::RootScriptless => "root-scriptless",
    }
}

fn member_json(
    ev: &Evaluator,
    template: &md_codec::Descriptor,
    seated: &[Option<render::Seat>],
    e: u64,
    s: usize,
    keyed: bool,
) -> Value {
    let m = match ev.member(e, s) {
        Ok(m) => m,
        Err(err) => return json!({ "epoch": e, "slot": s, "refusal": err.to_string() }),
    };
    // An invalid member has no tree: nothing to analyse.
    let a = m.tree().ok().map(member_analysis);
    let mut out = json!({
        "epoch": e,
        "slot": s,
        "chain": m.chain,
        "row": ev.row(s).to_string(),
        "script": m.script,
        // Every absolute lock within its kind's range (spec §5 "Member (e, s)
        // is valid"). Not the row check: that verdict is M9's, so every
        // member says so rather than implying a pass.
        "locks_in_range": m.valid,
        "row_check": "deferred-M9",
        "removed_units": m.removed_units,
        "locks": m.locks.iter().map(|l| json!({
            "kind": l.kind.as_str(),
            "unclamped": l.unclamped,
            "value": l.value,
            "clamped": l.clamped,
            "in_range": l.in_range,
        })).collect::<Vec<_>>(),
        "type_error": a.as_ref().map(|a| a.type_error.clone()),
        "sanity_error": a.as_ref().map(|a| a.sanity_error.clone()),
    });
    // Spec §5a "Cheapest form of an added lock" (spec PR 39): `script` is
    // the written form; a member whose added lock was lowered also records
    // the checked form the row check judges.
    if m.checked_script() != m.script {
        out["checked_script"] = json!(m.checked_script());
    }
    if keyed {
        let net = Network::Testnet;
        let r = render::render_member(template, &m, net);
        out["render"] = match r {
            Ok(r) => {
                let [rx, cx] = r.split_chain();
                json!({
                    "receive": rx,
                    "change": cx,
                    "address_receive_0": r.address(false, 0).map(|a| a.to_string()).unwrap_or_else(|e| e.to_string()),
                    "address_change_0": r.address(true, 0).map(|a| a.to_string()).unwrap_or_else(|e| e.to_string()),
                })
            }
            Err(e) => json!({ "refusal": e.to_string() }),
        };
        // The policy with the seeds' own xpubs (the synthetic keys' seeds,
        // as M10a seats them), so its key information is exact.
        out["policy"] = match render::bip388_policy(template, &m, net, seated) {
            Ok(p) => match p.for_registration() {
                Ok((text, keys)) => json!({
                    "template": text,
                    "keys": keys,
                    "map": render::format_key_map(p.map(), template.n),
                    "registrable": true,
                }),
                Err(e) => json!({
                    "registrable": false,
                    "refusal": e.to_string(),
                    "display_only": {
                        "template": p.display_only().0,
                        "keys": p.display_only().1,
                    },
                    "map": render::format_key_map(p.map(), template.n),
                }),
            },
            Err(e) => json!({ "refusal": e.to_string() }),
        };
        out["md1"] = match render::member_md1(template, &m) {
            Ok((d, _)) => json!(
                md_codec::encode_payload_unadmitted(&d)
                    .map(|(b, bits)| format!(
                        "{bits} bits: {}",
                        bitcoin::hex::DisplayHex::to_lower_hex_string(&b[..])
                    ))
                    .unwrap_or_else(|e| e.to_string())
            ),
            Err(e) => json!({ "refusal": e.to_string() }),
        };
    }
    out
}

/// The seated xpubs of a synthetic-keyed template, by stored `@i`: each
/// synthetic key's own xpub (its seed's real depth, parent fingerprint and
/// child number).
fn seated_synthetic(tpl: &crate::template::Template, net: Network) -> Vec<Option<render::Seat>> {
    let mut v = vec![None; usize::from(tpl.descriptor.n)];
    for (j, i) in &tpl.typed_to_stored {
        let key = crate::template::synthetic_key(*j, net).expect("j < MAX_KEYS");
        let x = key
            .rsplit(']')
            .next()
            .and_then(|x| x.parse::<Xpub>().ok())
            .expect("a synthetic key is [origin]xpub");
        v[usize::from(*i)] = Some(render::Seat {
            xpub: x,
            master_fingerprint: None,
            disputed: false,
            plate: None,
        });
    }
    v
}

/// A vector's JSON.
pub fn vector_json(vec: &EvalVector) -> Value {
    let net = Network::Testnet;
    let mut out = json!({
        "name": vec.name,
        "trace_rows": vec.trace_rows,
        "template": vec.template,
        "network": net.as_str(),
        "axis": axis_json(&vec.axis),
    });
    let tpl = match parse_template(&vec.template, Keys::Synthetic, net) {
        Ok(t) => t,
        Err(e) => {
            out["lexer"] = json!({ "refusal": e.to_string() });
            return out;
        }
    };
    let seated = seated_synthetic(&tpl, net);
    out["lexer"] = json!({
        "stored": md_codec::descriptor_to_template(&tpl.descriptor).unwrap_or_default(),
        "typed_to_stored": tpl.typed_to_stored.iter().map(|(j, i)| format!("@{j}->@{i}")).collect::<Vec<_>>(),
    });
    let rows: Result<Vec<Row>, _> = vec.rows.iter().map(|r| r.parse::<Row>()).collect();
    let rows = match rows {
        Ok(r) => r,
        Err(e) => {
            out["rows_error"] = json!(e.to_string());
            return out;
        }
    };
    let walk_ev = match Evaluator::new(&tpl.descriptor, vec.axis, Vec::new()) {
        Ok(ev) => ev,
        Err(e) => {
            out["walk"] = json!({ "refusal": e.to_string() });
            return out;
        }
    };
    let slot0 = walk_ev
        .member(0, 0)
        .and_then(|m| m.tree().map(member_analysis));
    out["template_analysis"] = match slot0 {
        Ok(a) => json!({ "type_error": a.type_error, "sanity_error": a.sanity_error }),
        Err(e) => json!({ "refusal": e.to_string() }),
    };
    out["units"] = json!(
        walk_ev
            .units()
            .iter()
            .map(|u| json!({
                "index": u.index,
                "kind": kind_str(u.kind),
                "text": u.text,
                "constant": u.constant,
                "sorted": u.sorted,
                "afters": u.after_kinds.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
                "olders": u.older_kinds.len(),
            }))
            .collect::<Vec<_>>()
    );
    match vec.mode {
        Mode::PerRow => {
            let per: Vec<Value> = rows
                .iter()
                .map(
                    |row| match Evaluator::new(&tpl.descriptor, vec.axis, vec![row.clone()]) {
                        Ok(ev) => member_json(&ev, &tpl.descriptor, &seated, 0, 1, vec.keyed),
                        Err(e) => json!({ "row": row.to_string(), "refusal": e.to_string() }),
                    },
                )
                .collect();
            out["rows"] = json!(per);
        }
        Mode::Table(points) => match Evaluator::new(&tpl.descriptor, vec.axis, rows) {
            Ok(ev) => {
                out["slots"] = json!(ev.slot_count());
                out["last_existing_epoch"] = json!(ev.last_existing_epoch());
                out["last_valid_epoch"] = json!(
                    (0..ev.slot_count().min(3))
                        .map(|s| ev.last_valid_epoch(s))
                        .collect::<Vec<_>>()
                );
                out["deadline_height_e0"] = json!(ev.deadline(AbsKind::Height, 0));
                out["deadline_time_e0"] = json!(ev.deadline(AbsKind::Time, 0));
                out["members"] = json!(
                    points
                        .iter()
                        .map(|(e, s)| {
                            member_json(&ev, &tpl.descriptor, &seated, *e, *s, vec.keyed)
                        })
                        .collect::<Vec<_>>()
                );
                if vec.keyed {
                    out["liana_xpub"] = json!(
                        render::template_liana_xpub(&tpl.descriptor, net)
                            .ok()
                            .flatten()
                            .map(|x| x.to_string())
                    );
                }
            }
            Err(e) => out["table"] = json!({ "refusal": e.to_string() }),
        },
    }
    out
}

/// The questions a vector depends on: none since Q35's closing (spec PR
/// 35; its keyed members' keys sit at the normative purpose number).
pub fn provisional(_vec: &EvalVector) -> Vec<Question> {
    Vec::new()
}

/// The seat-check vectors (spec §7 `member`, journeys r7 R7-2, review r233
/// I-2, r234 I-1; they replace r37 N-4's one-key vector): a card of three
/// seats with set id `17df92c526428c7b` whose seats hold BIP 32 test
/// vectors 1, 2 and 3's master keys, and each seat's seat check. As (name,
/// TRACE rows, body).
pub fn seat_check_vectors() -> Vec<(&'static str, Vec<&'static str>, Value)> {
    const SET_ID: &str = "17df92c526428c7b";
    const SEATS: [(&str, &str); 3] = [
        (
            "873dff81c02f525623fd1fe5167eac3a55a049de3d314bb42ee227ffed37d508",
            "0339a36013301597daef41fbe593a02cc513d0b55527ec2df1050e2e8ff49c85c2",
        ),
        (
            "60499f801b896d83179a4374aeb7822aaeaceaa0db1f85ee3e904c4defbd9689",
            "03cbcaa9c98c877a26977d00825c956a238e8dddfbd322cce4f74b0b5bd6ace4a7",
        ),
        (
            "01d28a3e53cffa419ec122c968b3259e16b65076495494d97cae10bbfec3c36f",
            "03683af1ba5743bdfc798cf814efeeab2735ec52d95eced528e692b8e34c4e5669",
        ),
    ];
    let bytes = |h: &str| -> Vec<u8> {
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
            .collect()
    };
    let set_id: [u8; 8] = bytes(SET_ID).try_into().expect("8 bytes");
    let keys: Vec<render::SeatKey> = SEATS
        .iter()
        .map(|(cc, key)| {
            (
                bytes(cc).try_into().expect("32 bytes"),
                bytes(key).try_into().expect("33 bytes"),
            )
        })
        .collect();
    let name = "m3_render_seat_check_vec_bip32_tv1";
    let rows = vec![
        name,
        "m3_render_seat_check",
        "jf7_r72_seat_check_spec_vectors",
    ];
    vec![(
        name,
        rows.clone(),
        json!({
            "name": name,
            "trace_rows": rows,
            "key_tag": "mr1/sc-key",
            "wallet_tag": "mr1/sc-wallet",
            "set_id": SET_ID,
            "seats": SEATS
                .iter()
                .map(|(cc, key)| json!({ "chain_code": cc, "key": key }))
                .collect::<Vec<_>>(),
            "seat_checks": (0..3u8)
                .map(|i| render::seat_check_over(&set_id, i, &keys))
                .collect::<Vec<_>>(),
        }),
    )]
}
