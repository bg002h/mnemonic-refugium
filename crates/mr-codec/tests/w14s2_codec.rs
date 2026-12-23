//! W-14 stage 2's codec rows (TRACE section "W-14, stage 2: roles, refuges
//! and timelocks (spec)"; plan `design/PLAN_build_w14-stage2.md`). Each test
//! is named as its TRACE row (or plan row). The CLI rows are in
//! `crates/mr-cli/tests/w14s2_cli.rs`.

#![allow(unused_imports)]

use mr_codec::eval::Tip;

// ---- step 1: the date band ----

/// The fixtures' tip (TRACE fixture Q): block 973,352 at 1,793,000,000
/// (2026-10-26).
const Q_TIP: Tip = Tip {
    height: 973_352,
    time: 1_793_000_000,
};

fn pair(e: &str, l: &str) -> (String, String) {
    (e.to_owned(), l.to_owned())
}

#[test]
fn w14s2_height_band_codec() {
    // TRACE: `tip::height_band(1_000_000, Tip { height: 973_352, time:
    // 1_793_000_000 })` is ("2027-04-20", "2027-05-08"); 1,260,000
    // ("2031-12-30", "2032-07-16"); 2,812,952 ("2060-01-17", "2063-07-18")
    // (the design note's §6.8 table, recomputed by the formula of spec §6
    // *Dates are estimates*: the tip's time plus (H - the tip's height) x
    // 570 s and x 630 s, outside the code); an edge past the year 9999 reads
    // "after the year 9999".
    for (h, e, l) in [
        (1_000_000, "2027-04-20", "2027-05-08"),
        (1_260_000, "2031-12-30", "2032-07-16"),
        (1_312_560, "2032-12-11", "2033-08-03"),
        (2_812_952, "2060-01-17", "2063-07-18"),
        // The late edge alone is past the year 9999.
        (420_000_000, "9595-07-10", "after the year 9999"),
        (430_000_000, "9776-02-23", "after the year 9999"),
        // Both edges are.
        (499_988_960, "after the year 9999", "after the year 9999"),
    ] {
        assert_eq!(
            mr_codec::tip::height_band(h, Q_TIP),
            pair(e, l),
            "height {h}"
        );
    }
}

// ---- step 2: the token `executor` ----

// ---- step 4: the bare creator, the role grammar ----

use mr_codec::kits::{Listed, Role, parse_role};

#[test]
fn w14s2_role_parse_codec() {
    // TRACE: `mr_codec::kits::parse_role` on "erin=executor" gives role
    // `Executor` with no letters, on "erin=executor:H" `Executor` with H, on
    // "alice=creator" `Creator` with no letters; on "carol=boss:I" the error
    // text "`--role carol=boss:I`: unknown role `boss` (creator, heir,
    // cosigner, executor or helper); write `--role NAME=ROLE[:LETTERS]`"; and
    // on "bob=gift:B" the same error naming `gift` (the word is no role).
    let r = parse_role("erin=executor").expect("a letterless executor");
    assert_eq!((r.name.as_str(), r.role), ("erin", Role::Executor));
    assert!(r.listed.is_empty());
    let r = parse_role("erin=executor:H").expect("an executor with letters");
    assert_eq!((r.name.as_str(), r.role), ("erin", Role::Executor));
    assert_eq!(r.listed.len(), 1);
    assert!(matches!(r.listed[0], Listed::Seed(_)));
    let r = parse_role("alice=creator").expect("a creator with no letters");
    assert_eq!((r.name.as_str(), r.role), ("alice", Role::Creator));
    assert!(r.listed.is_empty());
    let e = parse_role("carol=boss:I").expect_err("an unknown role");
    assert_eq!(
        e.to_string(),
        "`--role carol=boss:I`: unknown role `boss` (creator, heir, cosigner, executor or helper); write `--role NAME=ROLE[:LETTERS]`"
    );
    let e = parse_role("bob=gift:B").expect_err("gift is no role");
    assert!(
        e.to_string()
            .contains("unknown role `gift` (creator, heir, cosigner, executor or helper)"),
        "{e}"
    );
}
