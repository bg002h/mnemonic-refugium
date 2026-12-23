//! Helpers shared by the M9 test files (guardrails, tip, spending cost).
//!
//! Every expected value in the M9 tests is derived by hand in the test's own
//! comments from the spec's worked numbers, never computed with the code
//! under test.
#![allow(dead_code)]

use std::collections::BTreeSet;

use mr_codec::Error;
use mr_codec::Network;
use mr_codec::eval::{EpochAxis, Evaluator, Lead, Row, Tip};
use mr_codec::guard::{Ctx, Verb};
use mr_codec::template::{Keys, Template, parse_template};
use mr_codec::tree::NUMS_X_ONLY_HEX;
use mr_codec::walk::{Walk, unit_walk};

/// The tip time most tests use: 1,700,000,000 = 2023-11-14 22:13:20 UTC.
pub const T0: i64 = 1_700_000_000;

/// `--min-lead` 30 days: ⌈30 · 86,400 / 600⌉ = 4,320 blocks, 2,592,000 s.
pub const L30: Lead = Lead {
    blocks: 4_320,
    seconds: 2_592_000,
};

/// The owner-heir template of spec §7's presets.
pub const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// The long-sleep template (spec §10): the owner's recovery key after a
/// relative wait, the heir after a deadline.
pub const LONG_SLEEP: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";

/// The exact-decision template: the heir after a deadline and a relative
/// wait on one path.
pub const EXACT: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(20000)))))";

/// The narrow-interval template.
pub const NARROW: &str = "wsh(and_v(v:or_d(pk(@0),and_v(v:pk(@1),after(1260000))),or_i(and_v(v:pk(@2),older(30000)),and_v(v:pk(@3),older(40000)))))";

/// The transposed-unit template: the heir `after()` is unit 0, the decay
/// lock unit 1.
pub const TRANSPOSED: &str =
    "tr(NUMS,{and_v(v:pk(@0),after(1260000)),and_v(v:pk(@1),older(52560))})";

/// A transposed-unit template whose heir path also waits: `after(1260000)`
/// and `older(30000)` on @0's leaf, the decay lock `older(52560)` on @1's.
/// `to-wait` on unit 0 leaves the heir only its relative waits, so the path
/// opens earlier than slot 0's only once D(e) is far enough out: a genuine
/// later-epoch opening.
pub const TRANSPOSED_WAIT: &str =
    "tr(NUMS,{and_v(v:pk(@0),and_v(v:after(1260000),older(30000))),and_v(v:pk(@1),older(52560))})";

/// A time-axis variant of [`EXACT`]: a height deadline and a time-based
/// `older()` of 10 units (5,120 s) on the heir's path.
pub const EXACT_TIME: &str =
    "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(4194314)))))";

/// A height axis with delta `d` blocks and no anchor.
pub fn hx(d: u32) -> EpochAxis {
    EpochAxis {
        delta_height: Some(d),
        delta_time: None,
        anchor_height: None,
        anchor_time: None,
    }
}

/// A time axis with delta `d` seconds and no anchor.
pub fn tx(d: u32) -> EpochAxis {
    EpochAxis {
        delta_height: None,
        delta_time: Some(d),
        anchor_height: None,
        anchor_time: None,
    }
}

/// No epoch axis.
pub const NONE: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// `NUMS` in a template stands for the BIP-341 H point's x-only hex.
pub fn tpl(text: &str) -> Template {
    parse_template(
        &text.replace("NUMS", NUMS_X_ONLY_HEX),
        Keys::Synthetic,
        Network::Testnet,
    )
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}

pub fn walk(text: &str) -> Walk {
    unit_walk(&tpl(text).descriptor).unwrap()
}

pub fn rows(r: &[&str]) -> Vec<Row> {
    r.iter().map(|x| x.parse().unwrap()).collect()
}

/// A writer's evaluator (refuses what `Evaluator::new` refuses).
pub fn ev(text: &str, axis: EpochAxis, r: &[&str]) -> Evaluator {
    Evaluator::new(&tpl(text).descriptor, axis, rows(r))
        .unwrap_or_else(|e| panic!("{text} {r:?}: {e}"))
}

/// A decoder's evaluator (keeps what a card may carry).
pub fn ev_lenient(text: &str, axis: EpochAxis, r: &[&str]) -> Result<Evaluator, Error> {
    Evaluator::from_walk(walk(text), axis, rows(r))
}

pub fn tip(height: i64) -> Tip {
    Tip { height, time: T0 }
}

pub fn tip_at(height: i64, time: i64) -> Tip {
    Tip { height, time }
}

pub fn ctx(t: Tip, verb: Verb) -> Ctx {
    Ctx {
        tip: t,
        lead: L30,
        verb,
        horizon_years: mr_codec::guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    }
}

pub fn keys(k: &[u8]) -> BTreeSet<u8> {
    k.iter().copied().collect()
}

/// The committed corpus vector `name`, read from disk (never from the
/// generator), so each test pins the committed bytes against its own hand
/// values.
pub fn committed(name: &str) -> serde_json::Value {
    let path = format!("{}/tests/vectors/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(!text.contains('\r'), "{name}: CRLF in a committed vector");
    serde_json::from_str(&text).unwrap()
}

/// The committed vector traces to `row` in the committed manifest.
pub fn manifest_traces(name: &str, row: &str) {
    let path = format!("{}/tests/vectors/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let entry = m["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("manifest has no vector {name}"));
    assert!(
        entry["trace_rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == row),
        "{name} traces to {row}"
    );
    assert_eq!(entry["provisional"], serde_json::json!([]), "{name}");
}

/// A JSON array of integers as u8 keys.
pub fn jkeys(v: &serde_json::Value) -> BTreeSet<u8> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_u64().unwrap() as u8)
        .collect()
}
