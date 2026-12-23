//! M11 rows for `mr units` and `mr repair` (spec §7 `units`, `repair`; §3
//! string layer; §5a).

use crate::m11_common;

use m11_common::*;

fn units(input: &str) -> std::process::Output {
    mr(&["units", input, "--network", "testnet"])
}

#[test]
fn m11_units_flag_template_or_card() {
    // A template…
    let o = units("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    code(&o, 0);
    has(&o, "unit 0");
    has(&o, "unit 1");
    // …or a card (one string or a chunk set), which lists the same units.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    let mut a = args("units", &fx.strings(), &[]);
    a.extend(testnet());
    let o2 = mr(&a);
    code(&o2, 0);
    has(&o2, "unit 0 (branch): `pk(@0)`");
    has(&o2, "unit 1 (branch): `and_v(v:pkh(@1),after(1260000))`");
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let mut a = args("units", &big.strings(), &[]);
    a.extend(testnet());
    code(&mr(&a), 0);
    // Neither is a refusal; nothing is a usage error.
    code(&units("wsh(frob(@0))"), 2);
    code(&mr(&["units"]), 64);
}

#[test]
fn m11_units_listing() {
    // Units in order, each with its keys and locks and what it takes.
    let o = units(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))",
    );
    code(&o, 0);
    has(&o, "unit 0 (branch): `pk(@0)`; keys @0; no lock");
    has(
        &o,
        "unit 1 (branch): `and_v(v:pkh(@1),older(52560))`; keys @1; locks older(52560)",
    );
    has(
        &o,
        "unit 2 (branch): `and_v(v:pkh(@2),after(1260000))`; keys @2; locks after(1260000)",
    );
    has(&o, "off: available");
    // A branchless template: its one whole-script root unit.
    let o = units("wsh(multi(2,@0,@1,@2))");
    has(&o, "unit 0 (root, the whole script): `multi(2,@0,@1,@2)`");
    has(&o, "off: unavailable (off is not valid on the root unit)");
    // A template with no miniscript: its script-less root unit, keep only.
    let o = units("wpkh(@0)");
    code(&o, 0);
    has(&o, "unit 0 (root, no script)");
    has(&o, "takes only keep");
    // A template typed out of first-appearance order is listed in the stored
    // numbering, with the typed placeholders beside it.
    let o = units("wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))");
    code(&o, 0);
    has(
        &o,
        "stored numbering: typed @1 = stored @0, typed @0 = stored @1",
    );
}

#[test]
fn m11_units_sorted_marks() {
    // add-wait and add-deadline unavailable on a sortedmulti root unit and a
    // sortedmulti_a leaf, suggesting multi (multi_a).
    let o = units("wsh(sortedmulti(2,@0,@1,@2))");
    code(&o, 0);
    has(
        &o,
        "add-wait: unavailable (add-wait on a sortedmulti or sortedmulti_a unit is refused (use multi or multi_a in a fixed key order))",
    );
    has(
        &o,
        "add-deadline-height: unavailable (add-deadline-height on a sortedmulti",
    );
    let o = units("tr(UNSPENDABLE(liana),{sortedmulti_a(2,@0,@1),pk(@2)})");
    code(&o, 0);
    has(
        &o,
        "add-wait: unavailable (add-wait on a sortedmulti or sortedmulti_a unit",
    );
}

#[test]
fn m11_units_tr_internal_key_notice() {
    let notice = "the internal key can spend every member of this set at once, whatever the locks; this row constrains only the script paths";
    // A spendable internal key: printed once.
    let o = units("tr(@0,{pk(@1),and_v(v:pk(@2),after(1260000))})");
    code(&o, 0);
    assert_eq!(all(&o).matches(notice).count(), 1, "{}", all(&o));
    // An unspendable one: not printed.
    let o = units("tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})");
    code(&o, 0);
    lacks(&o, notice);
}

#[test]
fn m11_units_mark_refusable_ops() {
    // Structural refusals: off on the root, add-wait on a unit with older(),
    // add-deadline on a unit with after().
    let o = units("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    code(&o, 0);
    has(
        &o,
        "add-deadline-height: unavailable (add-deadline-height on a unit that has an after())",
    );
    let o = units("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))");
    has(
        &o,
        "add-wait: unavailable (add-wait on a unit that has an older())",
    );
    // decode marks the same on a card.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))");
    let mut a = args("decode", &fx.strings(), &[]);
    a.extend(testnet());
    let o = mr(&a);
    code(&o, 0);
    has(
        &o,
        "add-wait: unavailable (add-wait on a unit that has an older())",
    );
}

#[test]
fn m11_units_vec_or_i_removal_marked() {
    // Spec §5a (r50 I-2): `off` on `pk(@0)` leaves the or_d's X
    // `and_v(v:pk(@1),pk(@2))`, never dissatisfiable: the member row check
    // refuses it, and `mr units` marks the unit.
    let o = units("wsh(or_d(or_i(pk(@0),and_v(v:pk(@1),pk(@2))),pk(@3)))");
    code(&o, 0);
    let text = all(&o);
    let line = text
        .lines()
        .skip_while(|l| !l.contains("unit 0 (branch): `pk(@0)`"))
        .take_while(|l| !l.contains("unit 1 "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        line.contains("off: refused by the member row check"),
        "{text}"
    );
    // The other branch's off is available.
    let other = text
        .lines()
        .skip_while(|l| !l.contains("unit 1 (branch)"))
        .take_while(|l| !l.contains("unit 2 "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(other.contains("off: available"), "{text}");
}

const VECTOR: &str = "m2_repair_vec_pos2";

/// The vector's engraved input (its `.card.txt`, one substitution at data
/// position 2).
fn card_text(name: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mr-codec/tests/vectors")
        .join(format!("{name}.card.txt"));
    std::fs::read_to_string(p)
        .unwrap()
        .replace("\r\n", "\n")
        .trim()
        .to_owned()
}

/// The vector's corrected string.
fn good() -> String {
    vector(VECTOR)["repair"]["strings"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

fn flip(c: char) -> char {
    if c == 'q' { 'p' } else { 'q' }
}

#[test]
fn m11_repair_flag_strings() {
    // One string: every corrected position printed, exactly the library
    // vector's report.
    let v = vector(VECTOR);
    let input = card_text(VECTOR);
    let o = mr(&["repair", &input]);
    code(&o, 22);
    assert_eq!(
        out(&o).replace("\r\n", "\n"),
        v["repair"]["report"].as_str().unwrap()
    );
    has(&o, "# Repair report");
    has(&o, "position 2:");
    has(&o, &good());
    // A chunk set: one call, atomic.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let chunks = fx.strings();
    let mut broken = chunks.clone();
    let mut c: Vec<char> = broken[1].chars().collect();
    c[10] = flip(c[10]);
    broken[1] = c.iter().collect();
    let mut a = vec!["repair".to_owned()];
    a.extend(broken.clone());
    let o = mr(&a);
    code(&o, 16);
    has(&o, "mr1 string 1: 1 correction at position 7");
    for s in &chunks {
        has(&o, s);
    }
    // Atomic: one uncorrectable string fails the whole call, no output.
    let mut c: Vec<char> = broken[0].chars().collect();
    for i in [5, 9, 13, 17, 21] {
        c[i] = flip(c[i]);
    }
    broken[0] = c.iter().collect();
    let mut a = vec!["repair".to_owned()];
    a.extend(broken);
    let o = mr(&a);
    code(&o, 2);
    assert!(out(&o).is_empty(), "{}", out(&o));
    // No string is a usage error.
    code(&mr(&["repair"]), 64);
}

#[test]
fn m11_repair_exit_codes() {
    let good = good();
    // Nothing corrected, and no card: 2, nothing printed (errata E105,
    // decision 6 as ruled 2026-11-26).
    let o = mr(&["repair", &good]);
    code(&o, 2);
    assert_eq!(out(&o), "");
    // 5: something corrected.
    let mut chars: Vec<char> = good.chars().collect();
    chars[8] = flip(chars[8]);
    let one: String = chars.iter().collect();
    code(&mr(&["repair", &one]), 22);
    // 2: it fails (five substitutions, beyond BCH's four).
    let mut chars: Vec<char> = good.chars().collect();
    for i in [5, 9, 13, 17, 21] {
        chars[i] = flip(chars[i]);
    }
    let five: String = chars.iter().collect();
    let o = mr(&["repair", &five]);
    code(&o, 2);
    has(&o, "mr: ");
}
