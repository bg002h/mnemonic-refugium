//! Helpers shared by the M3 test files (unit walk, evaluator, rendering).
#![allow(dead_code)]

use mr_codec::corpus;
use mr_codec::eval::{EpochAxis, Evaluator, Member, Row, member_analysis};
use mr_codec::template::{Keys, Template, parse_template};
use mr_codec::tree::NUMS_X_ONLY_HEX;
use mr_codec::walk::UnitKind;
use mr_codec::{Error, Network};

pub const NET: Network = Network::Testnet;

/// The height axis of the spec's examples: Δ = 52,560 (one year of blocks),
/// header anchor 900,000 (used only when the template has no height after).
pub const H: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// A one-year time axis (Δ = 31,536,000 s).
pub const T: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: Some(31_536_000),
    anchor_height: None,
    anchor_time: None,
};

/// No epoch axis.
pub const NONE: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

pub const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
pub const OWNER_HEIR_TR: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";
pub const OR_C: &str = "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))";

/// `NUMS` in a template stands for the BIP-341 H point's x-only hex.
pub fn tpl(text: &str) -> Template {
    try_tpl(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

pub fn try_tpl(text: &str) -> Result<Template, Error> {
    parse_template(&text.replace("NUMS", NUMS_X_ONLY_HEX), Keys::Synthetic, NET)
}

pub fn rows(rows: &[&str]) -> Vec<Row> {
    rows.iter().map(|r| r.parse().unwrap()).collect()
}

pub fn ev(text: &str, axis: EpochAxis, r: &[&str]) -> Result<Evaluator, Error> {
    Evaluator::new(&tpl(text).descriptor, axis, rows(r))
}

pub fn ev_ok(text: &str, axis: EpochAxis, r: &[&str]) -> Evaluator {
    ev(text, axis, r).unwrap_or_else(|e| panic!("{text} {r:?}: {e}"))
}

/// Member (e, 1) of a one-row set.
pub fn member1(text: &str, axis: EpochAxis, row: &str, e: u64) -> Member {
    ev_ok(text, axis, &[row]).member(e, 1).unwrap()
}

/// The checked-form script of member (0, 1) of a one-row set, `NUMS` spelt
/// back. The M3 rewrite rows pin the rewrites, which define the checked
/// form (spec §5a, spec PR 39 "The forms below are checked forms"); the
/// written form of an added lock is pinned by `pr39_cheapest_form.rs`.
pub fn script(text: &str, axis: EpochAxis, row: &str) -> String {
    nums_back(member1(text, axis, row, 0).checked_script())
}

pub fn nums_back(s: &str) -> String {
    s.replace(NUMS_X_ONLY_HEX, "NUMS")
}

/// The refusal a one-row set gets.
pub fn refusal(text: &str, axis: EpochAxis, row: &str) -> Error {
    match ev(text, axis, &[row]) {
        Ok(e) => panic!(
            "{text} [{row}] accepted: {}",
            e.member(0, 1).unwrap().script
        ),
        Err(e) => e,
    }
}

pub fn assert_sane(m: &Member) {
    let a = member_analysis(m.tree().unwrap());
    assert_eq!(a.type_error, None, "{}", m.script);
    assert_eq!(a.sanity_error, None, "{}", m.script);
}

/// The unit texts of a template.
pub fn unit_texts(text: &str) -> Vec<String> {
    ev_ok(text, NONE_OR_H(text), &[])
        .units()
        .iter()
        .map(|u| nums_back(&u.text))
        .collect()
}

pub fn unit_kinds(text: &str) -> Vec<UnitKind> {
    ev_ok(text, NONE_OR_H(text), &[])
        .units()
        .iter()
        .map(|u| u.kind)
        .collect()
}

/// A walk needs no axis, but a template with an after() needs its kind's
/// delta to build an evaluator.
#[allow(non_snake_case)]
pub fn NONE_OR_H(text: &str) -> EpochAxis {
    if text.contains("after(") {
        EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(31_536_000),
            anchor_height: None,
            anchor_time: None,
        }
    } else {
        NONE
    }
}

/// The generated corpus, built once per test process: `corpus::generate`
/// builds every vector, and a test that looks up many vectors rebuilt it at
/// each lookup (`m3_walk_vec_corpus` took 52 s; nextest runs each test in
/// its own process, so each test still builds it fresh).
pub fn generated() -> &'static (corpus::Manifest, Vec<corpus::CorpusFile>) {
    static GENERATED: std::sync::OnceLock<(corpus::Manifest, Vec<corpus::CorpusFile>)> =
        std::sync::OnceLock::new();
    GENERATED.get_or_init(|| corpus::generate().expect("corpus generates"))
}

/// The corpus vector `name` (manifest entry and JSON), which must trace to
/// `row`.
pub fn corpus_vector(name: &str, row: &str) -> serde_json::Value {
    let (manifest, files) = generated();
    let entry = manifest
        .vectors
        .iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("corpus has no vector {name}"));
    assert!(
        entry.trace_rows.iter().any(|r| r == row),
        "{name} traces to {row}"
    );
    let json = files
        .iter()
        .find(|f| f.name == format!("{name}.json"))
        .unwrap_or_else(|| panic!("{name}.json"));
    serde_json::from_str(&json.contents).unwrap()
}

/// The member scripts of a per-row corpus vector, in row order (a refusal is
/// `REFUSED: <text>`).
pub fn corpus_row_scripts(v: &serde_json::Value) -> Vec<String> {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        // The checked form (spec PR 39): `checked_script` where an added
        // lock was lowered, else `script`.
        .map(
            |r| match r["checked_script"].as_str().or(r["script"].as_str()) {
                Some(s) => nums_back(s),
                None => format!("REFUSED: {}", r["refusal"].as_str().unwrap()),
            },
        )
        .collect()
}
