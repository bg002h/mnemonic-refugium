//! The integration tests of `mr-cli`, built as ONE test binary (`cli_tests`).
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
//! Kept as separate binaries (Cargo.toml `[[test]]`): `m14_regtest.rs`.

mod advice_runs;
mod bin_cache;
mod fj1_common;
mod fj2_common;
mod fj3_common;
mod m11_common;
mod m12_common;
mod m13a_common;
mod m13a_guard;
mod m13b_common;
#[path = "parent_wallets.rs"]
mod parent_wallets;
mod root_fixtures;
mod seeds_stdin;
mod w14s1_common;

#[path = "api_m0r.rs"]
mod api_m0r;
#[path = "api_parity.rs"]
mod api_parity;
#[path = "b1_items.rs"]
mod b1_items;
#[path = "b3_items.rs"]
mod b3_items;
#[path = "b3n_nits.rs"]
mod b3n_nits;
#[path = "chain_seeds_random.rs"]
mod chain_seeds_random;
#[path = "create_fp_checks.rs"]
mod create_fp_checks;
#[path = "current_chain_address.rs"]
mod current_chain_address;
#[path = "current_chain_current.rs"]
mod current_chain_current;
#[path = "e105_exit_codes.rs"]
mod e105_exit_codes;
#[path = "e158_lost.rs"]
mod e158_lost;
#[path = "e163_items.rs"]
mod e163_items;
#[path = "e168_items.rs"]
mod e168_items;
#[path = "e181_items.rs"]
mod e181_items;
#[path = "e194_lost.rs"]
mod e194_lost;
#[path = "every_path_dated.rs"]
mod every_path_dated;
#[path = "fh_items.rs"]
mod fh_items;
#[path = "fi10_pointer.rs"]
mod fi10_pointer;
#[path = "fi1_cards.rs"]
mod fi1_cards;
#[path = "fi2_scan.rs"]
mod fi2_scan;
#[path = "fi3_root_child.rs"]
mod fi3_root_child;
#[path = "fi4_shapes.rs"]
mod fi4_shapes;
#[path = "fi5_ties.rs"]
mod fi5_ties;
#[path = "fi6_create_root.rs"]
mod fi6_create_root;
#[path = "fi7_kits.rs"]
mod fi7_kits;
#[path = "fi8_checklist.rs"]
mod fi8_checklist;
#[path = "fi9_ms_cli.rs"]
mod fi9_ms_cli;
#[path = "fi_final.rs"]
mod fi_final;
#[path = "fix_seeds_argv.rs"]
mod fix_seeds_argv;
#[path = "fix_seeds_file.rs"]
mod fix_seeds_file;
#[path = "fj1_add.rs"]
mod fj1_add;
#[path = "fj1_gate.rs"]
mod fj1_gate;
#[path = "fj1_guard.rs"]
mod fj1_guard;
#[path = "fj1_hot.rs"]
mod fj1_hot;
#[path = "fj1_kits.rs"]
mod fj1_kits;
#[path = "fj1_kits_fp.rs"]
mod fj1_kits_fp;
#[path = "fj1_proc.rs"]
mod fj1_proc;
#[path = "fj1_read.rs"]
mod fj1_read;
#[path = "fj1_succ.rs"]
mod fj1_succ;
#[path = "fj2_guard.rs"]
mod fj2_guard;
#[path = "fj2_pages.rs"]
mod fj2_pages;
#[path = "fj2_room.rs"]
mod fj2_room;
#[path = "fj2_root.rs"]
mod fj2_root;
#[path = "fj2_seats.rs"]
mod fj2_seats;
#[path = "fj2_t21.rs"]
mod fj2_t21;
#[path = "fj3_at47.rs"]
mod fj3_at47;
#[path = "fj3_kits.rs"]
mod fj3_kits;
#[path = "fj3_los.rs"]
mod fj3_los;
#[path = "fj3_lost.rs"]
mod fj3_lost;
#[path = "fj3_lost_bound.rs"]
mod fj3_lost_bound;
#[path = "fj3_member.rs"]
mod fj3_member;
#[path = "fj3_nofp_letter.rs"]
mod fj3_nofp_letter;
#[path = "fj3_pages.rs"]
mod fj3_pages;
#[path = "fj3_zero_fp.rs"]
mod fj3_zero_fp;
#[path = "fjf_create.rs"]
mod fjf_create;
#[path = "fjf_lost.rs"]
mod fjf_lost;
#[path = "flag_coverage.rs"]
mod flag_coverage;
#[path = "fr7_disproved.rs"]
mod fr7_disproved;
#[path = "fx_export_epoch_axis.rs"]
mod fx_export_epoch_axis;
#[path = "grade_cli.rs"]
mod grade_cli;
#[path = "gs_items.rs"]
mod gs_items;
#[path = "gui_schema.rs"]
mod gui_schema;
#[path = "heir_command.rs"]
mod heir_command;
#[path = "held_position.rs"]
mod held_position;
#[path = "hmr_member_rows.rs"]
mod hmr_member_rows;
#[path = "hmr_rows_turned.rs"]
mod hmr_rows_turned;
#[path = "hmr_seeds_and_fps.rs"]
mod hmr_seeds_and_fps;
#[path = "hot_cold_chain.rs"]
mod hot_cold_chain;
#[path = "in_dash_stdin.rs"]
mod in_dash_stdin;
#[path = "item_position.rs"]
mod item_position;
#[path = "jf2_items.rs"]
mod jf2_items;
#[path = "jf3_items.rs"]
mod jf3_items;
#[path = "jf4_items.rs"]
mod jf4_items;
#[path = "jf5_items.rs"]
mod jf5_items;
#[path = "jf6_items.rs"]
mod jf6_items;
#[path = "jf7_importants.rs"]
mod jf7_importants;
#[path = "jf7_items.rs"]
mod jf7_items;
#[path = "jf7_nits.rs"]
mod jf7_nits;
#[path = "jf7_rr.rs"]
mod jf7_rr;
#[path = "jf7_s58.rs"]
mod jf7_s58;
#[path = "jf7_spec59.rs"]
mod jf7_spec59;
#[path = "jf8_b_advice.rs"]
mod jf8_b_advice;
#[path = "jf8_c_r1.rs"]
mod jf8_c_r1;
#[path = "jf8_c_r2.rs"]
mod jf8_c_r2;
#[path = "jf8_d_items.rs"]
mod jf8_d_items;
#[path = "jf8_e_pr67.rs"]
mod jf8_e_pr67;
#[path = "jf8_e_pr69.rs"]
mod jf8_e_pr69;
#[path = "jf8_f_a2.rs"]
mod jf8_f_a2;
#[path = "jf8_f_pr70.rs"]
mod jf8_f_pr70;
#[path = "jf8_f_pr71.rs"]
mod jf8_f_pr71;
#[path = "jf8_items.rs"]
mod jf8_items;
#[path = "jf8_pr63.rs"]
mod jf8_pr63;
#[path = "jf8_pr64.rs"]
mod jf8_pr64;
#[path = "jf8_runprint.rs"]
mod jf8_runprint;
#[path = "jf_items.rs"]
mod jf_items;
#[path = "jf_wrong_seed.rs"]
mod jf_wrong_seed;
#[path = "loss_order.rs"]
mod loss_order;
#[path = "m11_address.rs"]
mod m11_address;
#[path = "m11_cross.rs"]
mod m11_cross;
#[path = "m11_current.rs"]
mod m11_current;
#[path = "m11_decode.rs"]
mod m11_decode;
#[path = "m11_fold.rs"]
mod m11_fold;
#[path = "m11_golden.rs"]
mod m11_golden;
#[path = "m11_member.rs"]
mod m11_member;
#[path = "m11_units_repair.rs"]
mod m11_units_repair;
#[path = "m11_verify.rs"]
mod m11_verify;
#[path = "m12_export_bundle.rs"]
mod m12_export_bundle;
#[path = "m12_export_fold.rs"]
mod m12_export_fold;
#[path = "m12_export_heir.rs"]
mod m12_export_heir;
#[path = "m12_export_history.rs"]
mod m12_export_history;
#[path = "m12_export_keyed.rs"]
mod m12_export_keyed;
#[path = "m12_export_scan.rs"]
mod m12_export_scan;
#[path = "m12_export_seating.rs"]
mod m12_export_seating;
#[path = "m12_fold_e45.rs"]
mod m12_fold_e45;
#[path = "m12_fold_e46.rs"]
mod m12_fold_e46;
#[path = "m12_fold_r2.rs"]
mod m12_fold_r2;
#[path = "m12_fold_r3.rs"]
mod m12_fold_r3;
#[path = "m12_golden.rs"]
mod m12_golden;
#[path = "m13_q39_crosscard.rs"]
mod m13_q39_crosscard;
#[path = "m13a_create_close.rs"]
mod m13a_create_close;
#[path = "m13a_create_core.rs"]
mod m13a_create_core;
#[path = "m13a_create_guard.rs"]
mod m13a_create_guard;
#[path = "m13a_create_hot.rs"]
mod m13a_create_hot;
#[path = "m13a_create_kits.rs"]
mod m13a_create_kits;
#[path = "m13a_create_seeds.rs"]
mod m13a_create_seeds;
#[path = "m13a_create_sibling.rs"]
mod m13a_create_sibling;
#[path = "m13a_fold_r2.rs"]
mod m13a_fold_r2;
#[path = "m13a_fold_r3.rs"]
mod m13a_fold_r3;
#[path = "m13a_fold_r4.rs"]
mod m13a_fold_r4;
#[path = "m13a_fold_r5.rs"]
mod m13a_fold_r5;
#[path = "m13a_fold_r6.rs"]
mod m13a_fold_r6;
#[path = "m13a_fold_r7.rs"]
mod m13a_fold_r7;
#[path = "m13a_fold_r8.rs"]
mod m13a_fold_r8;
#[path = "m13a_fold_review.rs"]
mod m13a_fold_review;
#[path = "m13b_fold_r10.rs"]
mod m13b_fold_r10;
#[path = "m13b_fold_r2.rs"]
mod m13b_fold_r2;
#[path = "m13b_fold_r3.rs"]
mod m13b_fold_r3;
#[path = "m13b_fold_r4.rs"]
mod m13b_fold_r4;
#[path = "m13b_fold_r5.rs"]
mod m13b_fold_r5;
#[path = "m13b_fold_r6.rs"]
mod m13b_fold_r6;
#[path = "m13b_fold_r7.rs"]
mod m13b_fold_r7;
#[path = "m13b_fold_r8_matrix.rs"]
mod m13b_fold_r8_matrix;
#[path = "m13b_fold_r9.rs"]
mod m13b_fold_r9;
#[path = "m13b_fold_review.rs"]
mod m13b_fold_review;
#[path = "m13b_upgrade_core.rs"]
mod m13b_upgrade_core;
#[path = "m13b_upgrade_guard.rs"]
mod m13b_upgrade_guard;
#[path = "m13b_upgrade_hot.rs"]
mod m13b_upgrade_hot;
#[path = "m13b_upgrade_kits.rs"]
mod m13b_upgrade_kits;
#[path = "m13b_upgrade_seating.rs"]
mod m13b_upgrade_seating;
#[path = "m15_offline.rs"]
mod m15_offline;
#[path = "m1_cli.rs"]
mod m1_cli;
#[path = "mixed_coin_type.rs"]
mod mixed_coin_type;
#[path = "mra1205_shapes.rs"]
mod mra1205_shapes;
#[path = "output_errors.rs"]
mod output_errors;
#[path = "p13s_items.rs"]
mod p13s_items;
#[path = "passphrase_random.rs"]
mod passphrase_random;
#[path = "pe_items.rs"]
mod pe_items;
#[path = "pp_rv_items.rs"]
mod pp_rv_items;
#[path = "pr31_heir_cards.rs"]
mod pr31_heir_cards;
#[path = "pr32_guard_horizon.rs"]
mod pr32_guard_horizon;
#[path = "pr34_journeys_r4.rs"]
mod pr34_journeys_r4;
#[path = "pr35_purpose_number.rs"]
mod pr35_purpose_number;
#[path = "pr35_tlv_shapes.rs"]
mod pr35_tlv_shapes;
#[path = "pr37_build_readings.rs"]
mod pr37_build_readings;
#[path = "pr38_kit_notes.rs"]
mod pr38_kit_notes;
#[path = "pr39_no_bare.rs"]
mod pr39_no_bare;
#[path = "pr40_build.rs"]
mod pr40_build;
#[path = "pr41_build.rs"]
mod pr41_build;
#[path = "pr43_journeys_r5.rs"]
mod pr43_journeys_r5;
#[path = "pr44_build.rs"]
mod pr44_build;
#[path = "pr45_build.rs"]
mod pr45_build;
#[path = "pr48_build.rs"]
mod pr48_build;
#[path = "pr49_build.rs"]
mod pr49_build;
#[path = "pr51_build.rs"]
mod pr51_build;
#[path = "pr52_build.rs"]
mod pr52_build;
#[path = "pr54_build.rs"]
mod pr54_build;
#[path = "printed_roads.rs"]
mod printed_roads;
#[path = "process_closed.rs"]
mod process_closed;
#[path = "record_compared.rs"]
mod record_compared;
#[path = "release_kits.rs"]
mod release_kits;
#[path = "sch_alias.rs"]
mod sch_alias;
#[path = "sealed_paper.rs"]
mod sealed_paper;
#[path = "sec_export_shape0.rs"]
mod sec_export_shape0;
#[path = "sec_export_shapek.rs"]
mod sec_export_shapek;
#[path = "sec_tl_mtp.rs"]
mod sec_tl_mtp;
#[path = "short_path_plates.rs"]
mod short_path_plates;
#[path = "ssv_items.rs"]
mod ssv_items;
#[path = "stdio_contract.rs"]
mod stdio_contract;
#[path = "sw1122_items.rs"]
mod sw1122_items;
#[path = "sw1122b_items.rs"]
mod sw1122b_items;
#[path = "sw1122c_items.rs"]
mod sw1122c_items;
#[path = "teu_verdict.rs"]
mod teu_verdict;
#[path = "tie_new_seat.rs"]
mod tie_new_seat;
#[path = "tie_plates.rs"]
mod tie_plates;
#[path = "tie_random.rs"]
mod tie_random;
#[path = "triage_ver.rs"]
mod triage_ver;
#[path = "two_parents_random.rs"]
mod two_parents_random;
#[path = "upgrade_key_kind.rs"]
mod upgrade_key_kind;
#[path = "verify_card_only.rs"]
mod verify_card_only;
#[path = "version_stamp.rs"]
mod version_stamp;
#[path = "w14s1_cli.rs"]
mod w14s1_cli;
#[path = "w14s2_cli.rs"]
mod w14s2_cli;
#[path = "w14s2s2_order.rs"]
mod w14s2s2_order;
#[path = "w14s3_cli.rs"]
mod w14s3_cli;
#[path = "w1p0_child_pass.rs"]
mod w1p0_child_pass;
#[path = "w1p0_root_record.rs"]
mod w1p0_root_record;
#[path = "w1p0_stop7_texts.rs"]
mod w1p0_stop7_texts;
#[path = "w1p3_texts.rs"]
mod w1p3_texts;
#[path = "w1t_hot_letter.rs"]
mod w1t_hot_letter;
#[path = "xr_key_kind.rs"]
mod xr_key_kind;

/// Every `tests/*.rs` file is either listed above or a separate `[[test]]`
/// target in Cargo.toml, and no `tests/<dir>/main.rs` target exists (Cargo no
/// longer discovers one), so no test silently stops running (Cargo.toml sets
/// `autotests = false`).
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let index = include_str!("all.rs").replace("\r\n", "\n");
    let separate: &[&str] = &["m14_regtest.rs", "triage_cli_4.rs", "pre_secret_read.rs"];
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
#[path = "upgrade_fp_checks.rs"]
mod upgrade_fp_checks;
#[path = "upgrade_letter_consent.rs"]
mod upgrade_letter_consent;
#[path = "upgrade_random.rs"]
mod upgrade_random;
#[path = "upgrade_witness_fp.rs"]
mod upgrade_witness_fp;
#[path = "versioning.rs"]
mod versioning;

#[path = "one_person_quorum.rs"]
mod one_person_quorum;
