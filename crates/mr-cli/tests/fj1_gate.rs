//! Fold J slice J1's rows: the `--kits-updated` gate. One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;
use mr_codec::chain_text::{KITS_UPDATED_USAGE, at2, at3_gate};
use std::process::Output;

/// A's hand-out command (`address` when `index`, else `member`) with the
/// plates of N's three seats and A's @3, A's @0 and @3 values, and `extra`.
fn a_handout(verb: &str, n: &Made, a: &Made, extra: &[&str]) -> Output {
    let mut c = Cmd::new(verb)
        .card(a)
        .net()
        .flag_card(n)
        .with(&["--epoch", "0", "--slot", "0"]);
    if verb == "address" {
        c = c.with(&["--index", "0"]);
    }
    c.keys(&[n.plate(0), n.plate(1), n.plate(2), a.plate(3)])
        .checks(&[sheet_value(a, 0), sheet_value(a, 3)])
        .with(extra)
        .tip()
        .go()
}

#[test]
fn fj1_gate_missing_refused() {
    let n = n();
    let a = a(&n);
    for verb in ["address", "member"] {
        let o = a_handout(verb, &n, &a, &[]);
        exit(&o, 8);
        stderr_is(
            &o,
            &[at2(15, &n.set_id), format!("mr: {}", at3_gate(&a.digest))],
        );
    }
}

#[test]
fn fj1_gate_wrong_value_refused() {
    let n = n();
    let a = a(&n);
    // A with `--kits-updated <dN>`: AT3 with <dA>.
    let o = a_handout("address", &n, &a, &["--kits-updated", &n.digest]);
    exit(&o, 8);
    holds(&err(&o), &format!("mr: {}", at3_gate(&a.digest)));
    // N, a first card, given a wrong value: AT3 with <dN>; the right one runs.
    let run = |d: &str| {
        Cmd::new("address")
            .card(&n)
            .net()
            .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
            .keys(&[n.plate(0), n.plate(1), n.plate(2)])
            .checks(&[sheet_value(&n, 0), sheet_value(&n, 1), sheet_value(&n, 2)])
            .with(&["--kits-updated", d])
            .tip()
            .go()
    };
    let o = run(&a.digest);
    exit(&o, 8);
    holds(&err(&o), &format!("mr: {}", at3_gate(&n.digest)));
    exit(&run(&n.digest), 0);
}

#[test]
fn fj1_gate_malformed_usage() {
    let n = n();
    let a = a(&n);
    let run = |d: &str| {
        Cmd::new("address")
            .card(&a)
            .net()
            .flag_card(&n)
            .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
            .seeds(&[words('B', 0), words('G', 3)])
            .with(&["--kits-updated", d])
            .tip()
            .go()
    };
    let o = run("12ab");
    exit(&o, 2);
    holds(&err(&o), KITS_UPDATED_USAGE);
    // Upper case is accepted (the run then stops at the card's own checks).
    let o = run(&a.digest.to_uppercase());
    assert_ne!(o.status.code(), Some(2), "{}", all(&o));
    lacks(&err(&o), KITS_UPDATED_USAGE);
}

#[test]
fn fj1_gate_with_for_spend_usage() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("member")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .seeds(&[words('B', 0), words('G', 3)])
        .with(&["--kits-updated", &a.digest])
        .tip()
        .go();
    clap_conflict(&o);
}

#[test]
fn fj1_gate_verify_digest_runs() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .with(&["--digest", &a.digest])
        .go();
    exit(&o, 0);
    holds(&out(&o), "card digest: matches");
}
