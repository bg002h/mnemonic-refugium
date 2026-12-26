//! The integration tests of `mr-codec`, built as ONE test binary (`codec_tests`).
//!
//! Each file under `tests/` used to be its own binary, and linking 140-odd of
//! them dominated CI (thread "CI Speedup"). The files stay where they are and
//! are listed here by `#[path]`, so `file!()`, proptest regression files and
//! fixture paths are unchanged. A test's name gains its file as a module
//! prefix: `<file>::<row>`.
//!
//! A NEW test file must be added below; `every_test_file_is_listed` fails
//! otherwise. Shared helpers (`<name>/mod.rs`) are declared once here and
//! reached from a test file with `use crate::<name>;`.
//!
//! Kept as separate binaries (Cargo.toml `[[test]]`): `scrub_residue.rs`
//! (it installs its own global allocator).

mod fj1_codec;
mod m10a_common;
mod m10b_common;
mod m3_common;
mod m4_common;
mod m7_common;
mod m8_common;
mod m9_common;
mod pr39_common;

#[path = "api.rs"]
mod api;
#[path = "api_first_epoch.rs"]
mod api_first_epoch;
#[path = "api_input_weights.rs"]
mod api_input_weights;
#[path = "api_member_policy.rs"]
mod api_member_policy;
#[path = "api_record_plates.rs"]
mod api_record_plates;
#[path = "b1_summary.rs"]
mod b1_summary;
#[path = "b2_row_paths.rs"]
mod b2_row_paths;
#[path = "e105_exit_codes.rs"]
mod e105_exit_codes;
#[path = "fi1_layout.rs"]
mod fi1_layout;
#[path = "fi2_root.rs"]
mod fi2_root;
#[path = "fi5_stubs.rs"]
mod fi5_stubs;
#[path = "fi_final_kits.rs"]
mod fi_final_kits;
#[path = "fj1_chain.rs"]
mod fj1_chain;
#[path = "fj1_wire.rs"]
mod fj1_wire;
#[path = "frozen_cards.rs"]
mod frozen_cards;
#[path = "gs_items.rs"]
mod gs_items;
#[path = "jf2_items.rs"]
mod jf2_items;
#[path = "jf3_items.rs"]
mod jf3_items;
#[path = "jf4_items.rs"]
mod jf4_items;
#[path = "jf6_items.rs"]
mod jf6_items;
#[path = "jf7_r72.rs"]
mod jf7_r72;
#[path = "jf8_codec.rs"]
mod jf8_codec;
#[path = "jf8_pr64_codec.rs"]
mod jf8_pr64_codec;
#[path = "jf_items.rs"]
mod jf_items;
#[path = "jf_seating.rs"]
mod jf_seating;
#[path = "kit_files.rs"]
mod kit_files;
#[path = "m10a_hot.rs"]
mod m10a_hot;
#[path = "m10a_kits.rs"]
mod m10a_kits;
#[path = "m10a_seating.rs"]
mod m10a_seating;
#[path = "m10a_seeds.rs"]
mod m10a_seeds;
#[path = "m10b_history.rs"]
mod m10b_history;
#[path = "m10b_hoton.rs"]
mod m10b_hoton;
#[path = "m10b_kitnotes.rs"]
mod m10b_kitnotes;
#[path = "m10b_vectors.rs"]
mod m10b_vectors;
#[path = "m13b_fold_r6.rs"]
mod m13b_fold_r6;
#[path = "m13b_fold_r7.rs"]
mod m13b_fold_r7;
#[path = "m13b_upgrade.rs"]
mod m13b_upgrade;
#[path = "m1_layout.rs"]
mod m1_layout;
#[path = "m1_scaffold.rs"]
mod m1_scaffold;
#[path = "m2_bch_adversarial.rs"]
mod m2_bch_adversarial;
#[path = "m2_bch_exhaustive_sweep.rs"]
mod m2_bch_exhaustive_sweep;
#[path = "m2_indel_reject_contract.rs"]
mod m2_indel_reject_contract;
#[path = "m2_mixed_case_reject.rs"]
mod m2_mixed_case_reject;
#[path = "m2_string.rs"]
mod m2_string;
#[path = "m3_eval.rs"]
mod m3_eval;
#[path = "m3_fold.rs"]
mod m3_fold;
#[path = "m3_props.rs"]
mod m3_props;
#[path = "m3_render.rs"]
mod m3_render;
#[path = "m3_walk.rs"]
mod m3_walk;
#[path = "m4_header.rs"]
mod m4_header;
#[path = "m4_props.rs"]
mod m4_props;
#[path = "m5_fold.rs"]
mod m5_fold;
#[path = "m5_props.rs"]
mod m5_props;
#[path = "m5_rows.rs"]
mod m5_rows;
#[path = "m6_payload.rs"]
mod m6_payload;
#[path = "m6_props.rs"]
mod m6_props;
#[path = "m7_identity.rs"]
mod m7_identity;
#[path = "m7_props.rs"]
mod m7_props;
#[path = "m8_chunks.rs"]
mod m8_chunks;
#[path = "m8_props.rs"]
mod m8_props;
#[path = "m9_cost.rs"]
mod m9_cost;
#[path = "m9_ehi.rs"]
mod m9_ehi;
#[path = "m9_guard.rs"]
mod m9_guard;
#[path = "m9_paths.rs"]
mod m9_paths;
#[path = "m9_props.rs"]
mod m9_props;
#[path = "m9_tip.rs"]
mod m9_tip;
#[path = "pe_items.rs"]
mod pe_items;
#[path = "pr31_seatkey.rs"]
mod pr31_seatkey;
#[path = "pr32_guard_horizon.rs"]
mod pr32_guard_horizon;
#[path = "pr34_passphrase_texts.rs"]
mod pr34_passphrase_texts;
#[path = "pr35_purpose_number.rs"]
mod pr35_purpose_number;
#[path = "pr35_tlv_shapes.rs"]
mod pr35_tlv_shapes;
#[path = "pr37_seatkey.rs"]
mod pr37_seatkey;
#[path = "pr39_cheapest_form.rs"]
mod pr39_cheapest_form;
#[path = "pr40_build.rs"]
mod pr40_build;
#[path = "pr41_build.rs"]
mod pr41_build;
#[path = "pr44_build.rs"]
mod pr44_build;
#[path = "pr48_build.rs"]
mod pr48_build;
#[path = "pr49_build.rs"]
mod pr49_build;
#[path = "pr51_build.rs"]
mod pr51_build;
#[path = "pr52_build.rs"]
mod pr52_build;
#[path = "secmn_payload_debug.rs"]
mod secmn_payload_debug;
#[path = "secmn_read_as.rs"]
mod secmn_read_as;
#[path = "sitting.rs"]
mod sitting;
#[path = "sitting_s2.rs"]
mod sitting_s2;
#[path = "spec_alone.rs"]
mod spec_alone;
#[path = "versioning.rs"]
mod versioning;
#[path = "w14s1_codec.rs"]
mod w14s1_codec;
#[path = "w14s2_codec.rs"]
mod w14s2_codec;
#[path = "w14s2_plan.rs"]
mod w14s2_plan;
#[path = "w14s2s2_boundary.rs"]
mod w14s2s2_boundary;
#[path = "w14s3_root.rs"]
mod w14s3_root;
#[path = "w14s4_root_texts.rs"]
mod w14s4_root_texts;

/// Every `tests/*.rs` file is either listed above or a separate `[[test]]`
/// target in Cargo.toml, and no `tests/<dir>/main.rs` target exists (Cargo no
/// longer discovers one), so no test silently stops running (Cargo.toml sets
/// `autotests = false`).
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let index = include_str!("all.rs").replace("\r\n", "\n");
    let separate: &[&str] = &["scrub_residue.rs", "secmn_freed_blocks.rs"];
    let manifest = std::fs::read_to_string(dir.join("../Cargo.toml"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut missing = Vec::new();
    for name in separate {
        if !manifest.contains(&format!("path = \"tests/{name}\"\n")) {
            missing.push(format!("{name} (no [[test]] in Cargo.toml)"));
        }
    }
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.join("main.rs").is_file() {
            missing.push(format!(
                "{name}/main.rs (a directory target is never built)"
            ));
            continue;
        }
        if !name.ends_with(".rs") || name == "all.rs" || separate.contains(&name.as_str()) {
            continue;
        }
        if !index.contains(&format!(
            "#[path = \"{name}\"]\nmod {};\n",
            &name[..name.len() - 3]
        )) {
            missing.push(name);
        }
    }
    assert!(
        missing.is_empty(),
        "not listed in tests/all.rs: {missing:?}"
    );
}
