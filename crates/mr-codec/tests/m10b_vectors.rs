//! M10b stage C: the spec's hot-child history vectors (spec §5c, "Test
//! vector (r26 I-1, two thefts; r28)" through "(r29 M-3, two sets in one
//! first ceremony)", and the reverse-order hot/cold vector), each checked
//! against the committed corpus file and against what the spec says of it.
//!
//! Parent `A13`: 24-word children K D E J L J E E J J A L A K A K; 12-word
//! B B O K A M F L F G E L D E C N.

use crate::m10b_common;

use m10b_common::m10a_common::*;
use serde_json::Value;

/// The committed vector `name`, checked equal to what the generator writes
/// and traced to `name` in the manifest.
fn vector(name: &str) -> Value {
    let v = committed(name);
    manifest_traces(name, name);
    let generated = mr_codec::corpus_m10b::vectors()
        .unwrap()
        .into_iter()
        .find(|g| g.name == name)
        .unwrap_or_else(|| panic!("the generator writes no {name}"));
    assert_eq!(
        v, generated.body,
        "{name} drifted; rerun `mr vectors --out`"
    );
    v
}

/// The outcome of the step whose label starts with `label`.
fn step<'a>(v: &'a Value, label: &str) -> &'a Value {
    &v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"].as_str().unwrap().starts_with(label))
        .unwrap_or_else(|| panic!("no step {label}"))["outcome"]
}

fn child(o: &Value) -> &str {
    o["child"]
        .as_str()
        .unwrap_or_else(|| panic!("no child: {o}"))
}

fn refusal(o: &Value) -> &str {
    o["refusal"]
        .as_str()
        .unwrap_or_else(|| panic!("not refused: {o}"))
}

fn prints(o: &Value) -> Vec<&str> {
    o["prints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect()
}

fn no_hint(o: &Value) {
    assert!(
        !prints(o).iter().any(|p| p.contains("pass `--hot-on")),
        "{o}"
    );
}

fn index(o: &Value) -> u32 {
    child(o).rsplit('/').next().unwrap().parse().unwrap()
}

/// Spec §5c "Test vector (r26 I-1, two thefts; r28)".
#[test]
fn m10b_floor_vec_two_thefts() {
    let v = vector("m10b_floor_vec_two_thefts");
    assert_eq!(child(step(&v, "S1:")), "A/24/0");
    // S2: floor 0 with S1's child retired; 24/1; no hint.
    let s2 = step(&v, "S2 (");
    assert_eq!(child(s2), "A/24/1");
    assert_eq!(s2["floor"], 0);
    no_hint(s2);
    assert!(refusal(step(&v, "S2 with --hot-on S1")).starts_with("set S1 is compromised"));
    // S3: floor 1, "indexes ≤ 1 … skipped", no hint, first free of 2 … 15.
    let s3 = step(&v, "S3 (");
    assert_eq!(child(s3), "A/24/2");
    assert!(
        prints(s3)
            .iter()
            .any(|p| p.starts_with("indexes ≤ 1 of seed A's children, both lengths, skipped"))
    );
    no_hint(s3);
    assert!(refusal(step(&v, "S3 with --hot-on S2")).starts_with("set S2 is compromised"));
    assert!(refusal(step(&v, "S3 with --hot-on S1:")).starts_with("set S1 is compromised"));
    assert!(
        refusal(step(&v, "S3 with --hot-on S1 beside"))
            .starts_with("set S2's hot child 24/1 is newer than set S1's hot child 24/0")
    );
    assert!(
        refusal(step(&v, "S3 with no history"))
            .starts_with("seed A's hot-child history is missing")
    );
    assert!(
        refusal(step(&v, "S3 with --first-hot-child")).starts_with("`--first-hot-child A` attests")
    );
}

/// Spec §5c "Test vector (r28 I-1, a new set with no card on its paths;
/// r29 I-2)".
#[test]
fn m10b_floor_vec_r28i1() {
    let v = vector("m10b_floor_vec_r28i1");
    let r1 = step(&v, "R1 (");
    assert_eq!(child(r1), "A/24/1");
    no_hint(r1);
    assert!(refusal(step(&v, "R1 with --hot-on S1")).starts_with("set S1 is compromised"));
    assert!(refusal(step(&v, "a new vault")).starts_with("seed A's hot-child history is missing"));
    let nv = step(&v, "the new vault with --bundle-card R1");
    assert_eq!(nv["floor"], 1);
    assert!(index(nv) >= 2);
}

/// Spec §5c "Test vector (r27 I-2, a retirement above a sibling's index;
/// r28 I-2)".
#[test]
fn m10b_floor_vec_r27i2() {
    let v = vector("m10b_floor_vec_r27i2");
    assert_eq!(child(step(&v, "T:")), "A/24/2");
    let u = step(&v, "U (");
    assert_eq!(u["floor"], 5);
    assert_eq!(
        child(u),
        "A/24/6",
        "the first of 6 … 15 whose letter is free"
    );
    let e = refusal(step(&v, "V for phone P2"));
    assert!(
        e.starts_with("set U's hot child 24/6 is newer than set T's hot child 24/2"),
        "{e}"
    );
    let vv = step(&v, "V by the search");
    assert!(index(vv) > 6);
    let w = step(&v, "W:");
    assert!(w["floor"].as_u64().unwrap() > 6);
    assert_ne!(child(w), "A/24/5", "never the stolen key");
}

/// Spec §5c "Test vector (r28, a length switch shares the floor)".
#[test]
fn m10b_floor_vec_length_switch() {
    let v = vector("m10b_floor_vec_length_switch");
    assert_eq!(child(step(&v, "O:")), "A/24/5");
    let r = step(&v, "R (");
    assert_eq!(r["floor"], 5);
    no_hint(r);
    assert_eq!(child(r), "A/12/6");
    let later = step(&v, "later --hot-child A:24 with --sibling R");
    assert_eq!(later["floor"], 6);
    assert_eq!(child(later), "A/24/7");
    let alone = step(&v, "later --hot-child A:24 with --retire-child");
    assert_eq!(alone["floor"], 6);
    assert!(index(alone) >= 7);
}

/// Spec §5c "Test vector (r29 I-1, a stale `--hot-on` history; r30 M-1)".
#[test]
fn m10b_floor_vec_r29i1_stale() {
    let v = vector("m10b_floor_vec_r29i1_stale");
    assert_eq!(child(step(&v, "S:")), "A/24/0");
    let t = step(&v, "T:");
    assert_eq!(child(t), "A/24/1");
    assert!(t["creator_notes"].as_array().unwrap().iter().any(|n| {
        n.as_str()
            .unwrap()
            .starts_with("newest hot child of seed A known to this create: 24/1, set T")
    }));
    let vv = step(&v, "V for phone P");
    assert_eq!(child(vv), "A/24/0");
    assert_eq!(vv["from_search"], false);
    let notes: Vec<&str> = vv["creator_notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("set V shares child 24/0 with set S"))
    );
    assert!(!notes.iter().any(|n| n.starts_with("newest hot child")));
    // W given V alone takes tablet Q's live child; given T, or T's line's
    // retirement, 24/2 or higher.
    assert_eq!(child(step(&v, "W: --sibling V alone")), "A/24/1");
    assert!(index(step(&v, "W given T")) >= 2);
    assert!(index(step(&v, "W with --retire-child")) >= 2);
    let rep = step(&v, "tablet Q stolen");
    assert_eq!(rep["floor"], 1);
    assert!(index(rep) >= 2);
    assert!(refusal(step(&v, "the same with --hot-on T")).starts_with("set T is compromised"));
    assert_eq!(child(step(&v, "given V alone")), "A/24/1");
}

/// Spec §5c "Test vector (r30 M-2, a cheap-wallet-only child on the lost
/// device)".
#[test]
fn m10b_floor_vec_r30m2_cheap_only() {
    let v = vector("m10b_floor_vec_r30m2_cheap_only");
    assert_eq!(child(step(&v, "S:")), "A/24/0");
    assert_eq!(child(step(&v, "U:")), "A/24/1");
    assert_eq!(child(step(&v, "V (stale)")), "A/24/0");
    let rep = step(&v, "tablet Q stolen");
    assert_eq!(rep["floor"], 1);
    assert!(index(rep) >= 2);
    assert_eq!(
        child(step(&v, "given V alone")),
        "A/24/1",
        "the thief's key"
    );
}

/// Spec §5c "Test vector (r29 M-2, the hot/cold guardrail in the reverse
/// order; r30 M-3)".
#[test]
fn m10b_hotcold_vec_reverse() {
    let v = vector("m10b_hotcold_vec_reverse");
    assert_eq!(child(&v["steps"][0]["outcome"]), "A/24/0");
    assert_eq!(v["steps"][0]["outcome"]["child_letter"], "K");
    let c = &v["vault_c"];
    assert_eq!(
        c["with_sibling_s"]["refusal"],
        "seed K is set S's hot child 24/0: a BIP-85 child may fill only the hot seat"
    );
    assert_eq!(
        c["with_seed_a_no_sibling"]["refusal"],
        "seat @0 is child 24/0 of seed A: a BIP-85 child may fill only the hot seat"
    );
    assert_eq!(
        c["with_s_no_fingerprint"]["lines"][0],
        "seed K has the letter of set S's hot child 24/0: if these are that child's words, stop, since device phone P's loss would compromise this set"
    );
}

/// Spec §5c "Test vector (r29 M-3, two sets in one first ceremony)".
#[test]
fn m10b_floor_vec_r29m3_first_ceremony() {
    let v = vector("m10b_floor_vec_r29m3_first_ceremony");
    assert_eq!(
        child(step(&v, "S:")),
        "A/24/1",
        "index 0's letter is taken on S"
    );
    assert_eq!(
        refusal(step(&v, "V: --first-hot-child A --sibling S")),
        "`--first-hot-child A` attests that seed A never issued a hot child, but set S's child entry names A/24/1: drop `--first-hot-child A`"
    );
    let vv = step(&v, "V: --sibling S alone");
    assert_eq!(vv["floor"], 1);
    assert!(index(vv) >= 2);
    // An unconfirmed card does not contradict the attestation.
    let u = step(&v, "V with S unconfirmed");
    assert_eq!(
        (u["floor"].as_u64(), u["history_floor"].as_u64()),
        (Some(1), None)
    );
}

/// Every M10b vector file equals, byte for byte, what the corpus generator
/// writes.
#[test]
fn m10b_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (_, files) = mr_codec::corpus::generate().expect("corpus generates");
    for v in mr_codec::corpus_m10b::vectors().unwrap() {
        let f = files
            .iter()
            .find(|f| f.name == format!("{}.json", v.name))
            .unwrap_or_else(|| panic!("the corpus writes no {}.json", v.name));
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
