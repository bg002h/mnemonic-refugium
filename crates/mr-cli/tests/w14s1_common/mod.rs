//! W-14 stage 1's CLI fixtures: TRACE section "W-14, stage 1: derivation
//! and record grammar (spec)", **Fixtures** (plan
//! `design/PLAN_build_w14-stage1.md`, step 1). RN, RA, RS, RNR are
//! `fj2_common`'s, N and A `fj1_common`'s; this module adds R3 (j3b's card
//! from two roots), its addendum R3A and its carry-over successor R3S, and
//! the helpers that replace a fixture's own `--root-letters` values.

#![allow(dead_code)]

pub use crate::fj1_common::Made;
use crate::fj1_common::{key, roles, s, shapes, word1};
use crate::fj2_common::{create_in, fxkey, journey_args, roots_stdin, run_create};
use crate::root_fixtures::{FX3, FX4, j3b};
use std::process::Output;

/// R3's arguments: `fj2_common::journey_args(root_fixtures::j3b())` on
/// testnet (j3b's card, seats @0 B, @1 C, @2 E, @3 D, @4 F, @5 H, @6 G,
/// from root 1 FX3 {B, C, D, G, H} and root 2 FX4 {E, F}).
pub fn r3_args() -> Vec<String> {
    journey_args(j3b())
}

/// R3's stdin: FX3, then FX4, each with no passphrase, then the hot
/// device's label once (`fj2_common::roots_stdin`; plan decision on review
/// r4 S1 M1).
pub fn r3_stdin() -> String {
    roots_stdin(&[FX3.words, FX4.words])
}

/// Fixture R3.
pub fn r3() -> Made {
    create_in(&r3_args(), &r3_stdin())
}

/// R3A's `--shapes` file: one block `template wsh(multi(2,@0,@7))`, `slots
/// none`.
pub fn r3a_shapes() -> String {
    shapes(&["wsh(multi(2,@0,@7))"])
}

/// R3A's arguments on `r3` (an addendum adding co-signer Ivy at @7 with
/// the ordinary seed I), its two `--root-letters` values and `--grown none`
/// as TRACE gives them, `extra` appended.
pub fn r3a_args(r3: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &r3.value(),
        "--no-other-addenda",
        "--shapes",
        &r3a_shapes(),
        "--word1",
        &format!("@7={}", word1('I', 7)),
        "--keys",
    ]);
    a.extend([fxkey(&FX3, 'B', 0, 0), key('I', 7, 0)]);
    a.extend(roles(&[
        "alice=creator:B,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G",
        "ivy=cosigner:I",
    ]));
    a.extend(s(&[
        "--root-letters",
        "1:B,C,D,G,H",
        "--root-letters",
        "2:E,F",
        "--grown",
        "none",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture R3A.
pub fn r3a(r3: &Made) -> Made {
    create_in(&r3a_args(r3, &[]), "")
}

/// R3S's arguments on `r3` (a carry-over successor replacing root 2's seats
/// @2 (E) and @4 (F) by the ordinary seeds I and J), `extra` appended.
pub fn r3s_args(r3: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &r3.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--replace",
        "@4",
        "--word1",
        &format!("@2={}", word1('I', 2)),
        "--word1",
        &format!("@4={}", word1('J', 4)),
        "--keys",
    ]);
    a.extend([
        fxkey(&FX3, 'B', 0, 0),
        fxkey(&FX3, 'C', 1, 0),
        key('I', 2, 1),
        fxkey(&FX3, 'D', 3, 0),
        key('J', 4, 1),
        fxkey(&FX3, 'H', 5, 0),
        fxkey(&FX3, 'G', 6, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:B,C,D,G,H,I,J",
        "bob=heir:D",
        "carol=heir:G",
    ]));
    a.extend(s(&[
        "--root-letters",
        "1:B,C,D,G,H",
        "--root-letters",
        "2:E,F",
        "--grown",
        "none",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture R3S.
pub fn r3s(r3: &Made) -> Made {
    create_in(&r3s_args(r3, &[]), "")
}

/// `args` with every `--root-letters` flag and its value removed and
/// `values` given in their place, in that order, where the first one stood
/// (TRACE: "<fixture>'s command with X" for a `--root-letters` X: X
/// replaces the fixture's own values; plan decision on review r2 M1).
pub fn with_root_letters(args: &[String], values: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut at: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--root-letters" {
            at.get_or_insert(out.len());
            i += 2;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    let at = at.expect("the fixture gives --root-letters");
    let add: Vec<String> = values
        .iter()
        .flat_map(|v| ["--root-letters".to_owned(), (*v).to_owned()])
        .collect();
    out.splice(at..at, add);
    out
}

/// `args` with `--root-letters` and its value removed wherever given.
pub fn without_root_letters(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--root-letters" {
            i += 2;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    out
}

/// Runs `mr create` with `args` and `stdin` ([`run_create`]), unchecked.
pub fn create_out(args: &[String], stdin: &str) -> Output {
    run_create(args, stdin)
}
