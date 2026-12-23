//! The M5 whole-diff review fold (`design/agent-reports/whole-diff-mr-M5.md`;
//! plan §13 "M5 whole-diff fold"). TRACE rows in "Added by the M5 whole-diff
//! review fold".

use crate::m3_common;
use crate::m4_common;

use m4_common::Raw;
use mr_codec::Error;
use mr_codec::corpus_m5;
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row};
use mr_codec::header::{self, Header, OwnMark, SeatMap, SlotTable};
use mr_codec::layout::{PRESET_ID_CLASSIC, PRESET_ID_NONE};
use mr_codec::rows::{CardRows, resolve, writer_table};
use mr_codec::walk::{Walk, unit_walk};

fn walk(text: &str) -> Walk {
    unit_walk(&m3_common::tpl(text).descriptor).unwrap()
}

fn rs(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|t| t.parse().unwrap()).collect()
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

fn vector(name: &str) -> serde_json::Value {
    let vec = corpus_m5::vectors()
        .into_iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no vector {name}"));
    corpus_m5::vector_json(&vec).unwrap()
}

/// Review I1; spec §5a *Rows must yield valid members*: "These checks are
/// **not** decode rules"; for a row with no spending path, §4's warning
/// ends "recovery derives every other member and names this one". A card
/// whose table has one row
/// with no spending path decodes; slot 0 and every other row derive, and
/// only that slot's members are refused, with the no-path refusal.
#[test]
fn m5_row_no_path_slot_recovery() {
    let w = walk(corpus_m5::NESTED);
    let rows = rs(&["keep off off", "off off off", "off keep keep"]);
    // The card as decoded: header, then the table on the template.
    let h = hdr(3, 4, SlotTable::Rows(rows.clone()));
    let d = header::decode(&h.encode(&CardRows).unwrap().to_symbols(), &CardRows).unwrap();
    let got = resolve(&d.header.table, d.header.slots, &w.units).unwrap();
    assert_eq!(got, rows);
    let ev = Evaluator::from_walk(w.clone(), EpochAxis::none(), got).unwrap();
    assert_eq!(ev.slot_count(), 4);
    for s in [0usize, 1, 3] {
        let m = ev.member(0, s).unwrap();
        assert!(m.valid, "slot {s}");
        assert!(ev.slot_refusal(s).is_none(), "slot {s}");
    }
    assert_eq!(ev.member(0, 1).unwrap().script, "wsh(pk(@0))");
    assert_eq!(ev.member(0, 2), Err(Error::NoSpendingPath { slot: 2 }));
    assert_eq!(ev.slot_refusal(2), Some(&Error::NoSpendingPath { slot: 2 }));
    assert!(!ev.member_valid(0, 2));
    assert_eq!(ev.last_valid_epoch(2), None);
    assert_eq!(ev.last_valid_epoch(0), Some(0));
    assert_eq!(ev.set_last_valid_epoch(), Some(0));
    // A slot outside the table is still that refusal, not the no-path one.
    assert!(matches!(ev.member(0, 4), Err(Error::SlotOutOfRange { .. })));
    // With an epoch axis: every epoch of the other slots derives.
    let oh = walk(corpus_m5::OWNER_HEIR);
    let ev =
        Evaluator::from_walk(oh, corpus_m5::HEIGHT, rs(&["off off", "keep shift:+1"])).unwrap();
    assert_eq!(ev.member(3, 1), Err(Error::NoSpendingPath { slot: 1 }));
    assert!(ev.member(3, 0).unwrap().valid);
    assert!(ev.member(3, 2).unwrap().valid);
    // The writer (create, upgrade) still refuses the table, naming the slot.
    assert_eq!(
        writer_table(&w, EpochAxis::none(), rows),
        Err(Error::NoSpendingPath { slot: 2 })
    );
    // Evaluator::new keeps its M3 behaviour: the writer-side constructor
    // refuses a table with any slot that has no path.
    assert_eq!(
        Evaluator::new(
            &m3_common::tpl(corpus_m5::NESTED).descriptor,
            EpochAxis::none(),
            rs(&["off off off"])
        )
        .err(),
        Some(Error::NoSpendingPath { slot: 1 })
    );
}

/// Review n2: `none`'s own S is 1 on every template, so the header refuses
/// preset `none` with S ≠ 1 as the preset id is read, before any later field.
#[test]
fn m5_row_hdr_none_s_mismatch_refused() {
    for s in [2u8, 3, 17, 32] {
        let raw = Raw {
            s_field: u64::from(s - 1),
            preset: Some(u64::from(PRESET_ID_NONE)),
            ..Raw::default()
        };
        let want = Err(Error::PresetSlotMismatch {
            preset: "none",
            slots: s,
            expected: 1,
        });
        assert_eq!(header::decode(&raw.symbols(), &CardRows).map(|_| ()), want);
        assert_eq!(
            header::decode(&raw.symbols(), &header::PresetOnly).map(|_| ()),
            want
        );
        assert_eq!(
            hdr(1, s, SlotTable::Preset(PRESET_ID_NONE))
                .encode(&CardRows)
                .map(|_| ()),
            want
        );
        // classic's S needs the template: the header decodes it.
        let classic = Raw {
            s_field: u64::from(s - 1),
            preset: Some(u64::from(PRESET_ID_CLASSIC)),
            ..Raw::default()
        };
        assert!(header::decode(&classic.symbols(), &CardRows).is_ok());
    }
    // Refused before the own-wallet field that follows (header order).
    let raw = Raw {
        s_field: 4,
        preset: Some(u64::from(PRESET_ID_NONE)),
        own_wallet: Some((vec![false; 4], vec![])),
        ..Raw::default()
    };
    assert!(matches!(
        header::decode(&raw.symbols(), &CardRows),
        Err(Error::PresetSlotMismatch { .. })
    ));
    let h = Header {
        own_wallet: Some(vec![OwnMark::Marked { open_consent: true }; 4]),
        ..hdr(1, 5, SlotTable::Preset(PRESET_ID_NONE))
    };
    assert!(matches!(
        h.encode(&CardRows),
        Err(Error::PresetSlotMismatch { .. })
    ));
    let v = vector("m5_row_vec_none_s_mismatch_refused");
    assert_eq!(v["decode"]["ok"], false);
    assert_eq!(
        v["decode"]["refusal"],
        Error::PresetSlotMismatch {
            preset: "none",
            slots: 2,
            expected: 1
        }
        .to_string()
    );
}

/// Review n3: one vector per missing-target sub-rule of spec §5a ("scale,
/// set-wait or to-deadline on a unit with no `older()`; shift or to-wait on
/// one with no `after()`; open on one with no lock; add-wait on a unit that
/// has an `older()`; add-deadline on a unit that has an `after()`").
#[test]
fn m5_row_missing_target_vectors() {
    for (name, reason) in [
        (
            "m5_row_vec_open_no_lock_refused",
            "open on a unit with no lock",
        ),
        (
            "m5_row_vec_scale_no_older_refused",
            "scale on a unit with no older()",
        ),
        (
            "m5_row_vec_set_wait_no_older_refused",
            "set-wait on a unit with no older()",
        ),
        (
            "m5_row_vec_to_deadline_no_older_refused",
            "to-deadline on a unit with no older()",
        ),
        (
            "m5_row_vec_shift_no_after_refused",
            "shift on a unit with no after()",
        ),
        (
            "m5_row_vec_to_wait_no_after_refused",
            "to-wait on a unit with no after()",
        ),
        (
            "m5_row_vec_addwait_on_older_refused",
            "add-wait on a unit that has an older()",
        ),
        (
            "m5_row_vec_add_deadline_on_after_refused",
            "add-deadline-height on a unit that has an after()",
        ),
    ] {
        let v = vector(name);
        assert_eq!(v["decode"]["ok"], true, "{name}");
        let got = v["table"]["refusal"].as_str().unwrap_or("");
        assert!(got.ends_with(&format!(": {reason}")), "{name}: {got}");
    }
}

/// Review n1: the partial-root vectors exercise what their names say, one
/// add-wait and one add-deadline.
#[test]
fn m5_row_partial_root_vectors() {
    for (name, op) in [
        ("m5_row_vec_addwait_partial_root_refused", "add-wait"),
        (
            "m5_row_vec_add_deadline_partial_root_refused",
            "add-deadline-height",
        ),
    ] {
        let v = vector(name);
        let got = v["table"]["refusal"].as_str().unwrap();
        assert!(
            got.ends_with(&format!(
                ": {op} is valid only on a branch or a root unit that is the whole script"
            )),
            "{name}: {got}"
        );
    }
}

/// Review n4: a signed argument prints with an explicit sign, except zero,
/// which prints bare (`to-deadline:0`); `+0` and `-0` do not parse. One
/// spelling per value, and it is the one the vectors carry.
#[test]
fn m5_row_zero_argument_text() {
    for (op, text) in [
        (Op::ToDeadline(0), "to-deadline:0"),
        (Op::AddDeadlineHeight(0), "add-deadline-height:0"),
        (Op::AddDeadlineTime(0), "add-deadline-time:0"),
        (Op::ToDeadline(1), "to-deadline:+1"),
        (Op::Shift(-1), "shift:-1"),
        (Op::Scale(15), "scale:+15"),
    ] {
        assert_eq!(op.to_string(), text);
        assert_eq!(text.parse::<Op>().unwrap(), op);
    }
    for bad in ["to-deadline:+0", "to-deadline:-0", "shift:+0", "scale:-0"] {
        assert!(bad.parse::<Op>().is_err(), "{bad}");
    }
    let v = vector("m5_row_vec_every_opcode");
    let rows: Vec<&str> = v["table"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(rows.contains(&"add-deadline-time:-3 to-deadline:0 open"));
}

/// Review r2 n1: the header refuses preset `none` with S != 1 without the
/// template, so its refusal names no template; `none`'s S is 1 everywhere,
/// and `classic`'s text (checked on the template) reads the same way.
#[test]
fn m5_row_preset_s_mismatch_text() {
    let none = Error::PresetSlotMismatch {
        preset: "none",
        slots: 2,
        expected: 1,
    }
    .to_string();
    assert_eq!(none, "preset none has S = 1; the card says S = 2");
    assert!(!none.contains("template"));
    assert_eq!(
        vector("m5_row_vec_none_s_mismatch_refused")["decode"]["refusal"],
        none
    );
    let classic = Error::PresetSlotMismatch {
        preset: "classic",
        slots: 16,
        expected: 17,
    }
    .to_string();
    assert_eq!(classic, "preset classic has S = 17; the card says S = 16");
}
