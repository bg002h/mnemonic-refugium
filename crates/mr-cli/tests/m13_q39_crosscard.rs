//! Spec §9 Q39 (closed as *default*, spec thread 2026-10-01; errata E47
//! amendment, Build impact (4)): the cross-card-impossible print.
//!
//! On a run given `--hot-child` (in `create` or `upgrade`, with or without
//! `--hot`), one line per given md1 card with a seat that no fingerprint,
//! identified key or candidate key decides: "the cross-card hot/cold check
//! was not possible for md1 <policy id prefix>'s seats @i, …: no
//! fingerprints and no `--sibling-keys` tie them to the hot child (§5c)".
//! A declared `00000000` is no fingerprint; a seat its Pubkeys TLV keys is
//! decided; the md1 `upgrade` sets aside is not listed; a run without
//! `--hot-child` gets no such print.
//!
//! Every seed is a public test seed (see `m13a_common`, `m13b_common`); the
//! hot child's words go to stderr's seed-print channel only, and no test
//! prints or snapshots any words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13a_common::{Cr, card_strings, ok};
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// What every form of the print starts with.
const HEAD: &str = "the cross-card hot/cold check was not possible for ";

/// The print for md1 `name` (`md1 <prefix>`) and its seats `seats`.
fn line(name: &str, seats: &str) -> String {
    format!(
        "the cross-card hot/cold check was not possible for {name}'s seats {seats}: no fingerprints and no `--sibling-keys` tie them to the hot child (§5c)"
    )
}

/// The stdout lines that carry the print, `\r\n` normalised.
fn prints(o: &Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .split('\n')
        .filter(|l| l.contains(HEAD))
        .map(str::to_owned)
        .collect()
}

/// Asserts the run printed exactly `want`, in this order.
#[track_caller]
fn prints_exactly(o: &Output, want: &[String]) {
    assert_eq!(prints(o), want, "in:\n{}", all(o));
}

/// `flag <card> --sibling-keys <keys…>`.
fn given(flag: &str, card: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), card.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// An md1's 32-bit id prefix as `mr` names it: its wallet policy id, or
/// its template id when it is no wallet policy.
fn md1_name(u: &Up) -> String {
    let d = u.descriptor();
    let id = if d.is_wallet_policy() {
        policy_id(&d)
    } else {
        template_id(&d)
    };
    format!("md1 {}", &id[..8])
}

/// A shared path off every path the runs' own cards use.
fn shared_at(account: u32) -> Paths {
    Paths::SharedAt(format!("m/48'/1'/{account}'/2'").parse().unwrap())
}

/// A given md1 of `template` on `paths`, its seats holding seeds of tag
/// `tag` (none the runs' own), without a Fingerprints TLV.
fn md1(template: &str, paths: Paths, tag: &str) -> Up {
    let mut u = Up::new(template);
    u.owners = (0..u.n()).map(|i| SeedSpec::tag(3 + i, tag)).collect();
    u.paths = paths;
    u.md1_fps = false;
    u
}

/// The given 2-of-3 md1 on `m/48'/1'/5'/2'`, no fingerprints.
fn multi() -> Up {
    md1(MULTI, shared_at(5), "q39")
}

/// `create`: the owner-heir preset with `--hot @0 --hot-child A:24
/// --first-hot-child A` (seed A fills no seat), every seat at round 1.
fn create_hot() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// `create`: the owner-heir preset with `--hot-child A:24
/// --first-hot-child A` and no `--hot` (a cheap hot wallet only; seed A
/// fills seat @0), every seat at round 1.
fn create_cheap() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    c.seat_map_off = true;
    let mut c = c
        .seeds_of(&[0, 1])
        .with(&["--hot-child", "A:24", "--first-hot-child", "A"]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// `create`: the owner-heir preset, no `--hot-child`, every seat at round
/// 1, with or without `--seeds`.
fn create_cold(seeds: bool) -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    if seeds {
        c.seat_map_off = true;
        c = c.seeds_of(&[0, 1]);
    }
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// Runs `create` `c` with `sibling` as its sibling answer.
fn create_with(c: &Cr, sibling: Vec<String>) -> Output {
    let mut run = c.clone();
    run.sibling = sibling;
    run.run_in(DEV)
}

/// `upgrade`: the owner-heir md1 whose seat @0 is the hot child of seed A
/// (`--hot @0 --hot-child A:24 --first-hot-child A --seeds A`).
fn upgrade_hot() -> Up {
    Up::new(OH)
        .hot(0, SeedSpec::tag(0, m13a_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// `upgrade`: the owner-heir md1 with `--hot-child A:24 --first-hot-child
/// A --seeds A` and no `--hot` (seed A fills seat @0).
fn upgrade_cheap() -> Up {
    let u = Up::new(OH).roles(&["alice=creator:A", "bob=heir:B"]);
    let a = seeds_arg(&[&u.owners[0]]);
    u.with(&[
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
        "--seeds",
        &a,
    ])
}

/// `upgrade`: the owner-heir md1, no `--hot-child`.
fn upgrade_cold() -> Up {
    Up::new(OH).roles(&["alice=creator:A", "bob=heir:B"])
}

/// Runs `upgrade` `u` with `sibling` as its sibling answer.
fn upgrade_with(u: &Up, sibling: Vec<String>) -> Output {
    let mut run = u.clone();
    run.sibling = sibling;
    run.run_in(DEV)
}

#[test]
fn m13a_create_q39_hot_lists_undecided_seats() {
    // `create --hot @0 --hot-child A:24`: a given 2-of-3 md1 on another
    // path with no fingerprints and no keys: one line, every seat listed
    // (the multi-seat list), as `--sibling` and as `--bundle-card`.
    let u = multi();
    for flag in ["--sibling", "--bundle-card"] {
        let o = create_with(&create_hot(), given(flag, &u.md1(), &[]));
        ok(&o);
        prints_exactly(&o, &[line(&md1_name(&u), "@0, @1 and @2")]);
    }
}

#[test]
fn m13a_create_q39_hot_child_without_hot() {
    // `--hot-child` without `--hot` (a cheap hot wallet only) is a run
    // with a hot child: the print appears.
    let u = multi();
    let o = create_with(&create_cheap(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@0, @1 and @2")]);
}

#[test]
fn m13a_create_q39_fingerprint_decides_seat() {
    // A seat whose Fingerprints TLV entry is a real fingerprint is decided:
    // only the seats without one are listed.
    let mut u = multi();
    u.md1_fps = true;
    u.fp_over.insert(1, None);
    u.fp_over.insert(2, None);
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
    // Every seat declaring one: nothing is listed.
    let mut u = multi();
    u.md1_fps = true;
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[]);
}

#[test]
fn m13a_create_q39_zero_fingerprint_listed() {
    // A declared `00000000` is no fingerprint: seat @1, declaring it, is
    // listed beside seat @2, declaring nothing; seat @0's real fingerprint
    // decides it.
    let mut u = multi();
    u.md1_fps = true;
    u.fp_over.insert(1, Some([0u8; 4]));
    u.fp_over.insert(2, None);
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
}

#[test]
fn m13a_create_q39_identified_key_decides_seat() {
    // A `--sibling-keys` key identified with its seat decides it: bound
    // (`@0=`), only @1 and @2 are listed.
    let u = multi();
    let keys = vec![format!("@0={}", u.record(0))];
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &keys));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
    // Unbound, identified by its path (one seat per path): only @0 and @1
    // are listed.
    let paths: Vec<bitcoin::bip32::DerivationPath> = (0..3)
        .map(|i| format!("m/48'/1'/{}'/2'", 5 + i).parse().unwrap())
        .collect();
    let u = md1(MULTI, Paths::Divergent(paths), "q39");
    let keys = vec![u.record(2)];
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &keys));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@0 and @1")]);
}

#[test]
fn m13a_create_q39_candidate_keys_decide_seats() {
    // Unbound `--sibling-keys` that fill a path's undistinguished seats
    // give each seat its candidate keys: decided, nothing listed.
    let u = multi();
    let keys: Vec<String> = (0..3).map(|i| u.record(i)).collect();
    let o = create_with(&create_hot(), given("--sibling", &u.md1(), &keys));
    ok(&o);
    prints_exactly(&o, &[]);
}

#[test]
fn m13a_create_q39_mr1_card_not_listed() {
    // The print lists md1 cards only: a given `mr1` card with no
    // fingerprints and no keys (its seat map's letters) is not listed.
    let m = Cr::new(m13a_common::MULTI).with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    let o = m.run();
    ok(&o);
    let card = card_strings(&o);
    let o = create_with(&create_hot(), given("--sibling", &card, &[]));
    ok(&o);
    prints_exactly(&o, &[]);
}

#[test]
fn m13a_create_q39_two_md1_two_lines() {
    // Two given md1 cards, each with undecided seats: one line each, in
    // the order given.
    let a = multi();
    let b = md1(OH, shared_at(6), "q39-b");
    let mut sibling = given("--sibling", &a.md1(), &[]);
    sibling.extend(given("--bundle-card", &b.md1(), &[]));
    let o = create_with(&create_hot(), sibling);
    ok(&o);
    prints_exactly(
        &o,
        &[
            line(&md1_name(&a), "@0, @1 and @2"),
            line(&md1_name(&b), "@0 and @1"),
        ],
    );
}

#[test]
fn m13a_create_q39_no_hot_child_no_print() {
    // A run without `--hot-child` has no hot child and no print, with or
    // without `--seeds` (the old trigger, a run given no seeds, is gone).
    let u = multi();
    for seeds in [false, true] {
        let o = create_with(&create_cold(seeds), given("--sibling", &u.md1(), &[]));
        ok(&o);
        prints_exactly(&o, &[]);
        lacks(&o, "was not possible");
    }
}

#[test]
fn m13b_upgrade_q39_hot_lists_undecided_seats() {
    // `upgrade --hot @0 --hot-child A:24`: a given 2-of-3 md1 on another
    // path, nothing deciding its seats: one line, every seat listed.
    let u = multi();
    for flag in ["--sibling", "--bundle-card"] {
        let o = upgrade_with(&upgrade_hot(), given(flag, &u.md1(), &[]));
        ok(&o);
        prints_exactly(&o, &[line(&md1_name(&u), "@0, @1 and @2")]);
    }
}

#[test]
fn m13b_upgrade_q39_hot_child_without_hot() {
    // `upgrade --hot-child A:24` without `--hot`: the print appears.
    let u = multi();
    let o = upgrade_with(&upgrade_cheap(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@0, @1 and @2")]);
}

#[test]
fn m13b_upgrade_q39_decided_seats_not_listed() {
    // In `upgrade` as in `create`: a real fingerprint, a bound key and a
    // Pubkeys TLV key each decide their seat; a declared `00000000` does
    // not. Seats: @0 fingerprint, @1 `00000000` keyed by the Pubkeys TLV,
    // @2 `00000000` and bound: none listed. Without the TLV and the key,
    // @1 and @2 are.
    let mut u = multi();
    u.md1_fps = true;
    u.fp_over.insert(1, Some([0u8; 4]));
    u.fp_over.insert(2, Some([0u8; 4]));
    u.keyed = vec![1];
    let keys = vec![format!("@2={}", u.record(2))];
    let o = upgrade_with(&upgrade_hot(), given("--sibling", &u.md1(), &keys));
    ok(&o);
    prints_exactly(&o, &[]);
    u.keyed = Vec::new();
    let o = upgrade_with(&upgrade_hot(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
}

#[test]
fn m13b_upgrade_q39_set_aside_md1_not_listed() {
    // The md1 `upgrade` sets aside (the one being upgraded, given back as
    // `--sibling`) is not read, so not listed, though no fingerprint
    // decides its seats; another md1 given beside it is.
    let mut up = upgrade_hot();
    up.md1_fps = false;
    let own = up.md1();
    let other = multi();
    let mut sibling = given("--sibling", &own, &[]);
    sibling.extend(given("--sibling", &other.md1(), &[]));
    let o = upgrade_with(&up, sibling);
    ok(&o);
    has(
        &o,
        &format!(
            "`--sibling` {}: it has the same payload as the md1 being upgraded and no key known for it differs, so it is not its own sibling (§7): set aside",
            md1_name(&up)
        ),
    );
    prints_exactly(&o, &[line(&md1_name(&other), "@0, @1 and @2")]);
}

#[test]
fn m13b_upgrade_q39_no_hot_child_no_print() {
    // `upgrade` without `--hot-child`: no print.
    let u = multi();
    let o = upgrade_with(&upgrade_cold(), given("--sibling", &u.md1(), &[]));
    ok(&o);
    prints_exactly(&o, &[]);
    lacks(&o, "was not possible");
}

#[test]
fn m13a_create_q39_md1_given_twice_one_line() {
    // One md1 given twice (as `--sibling` and as `--bundle-card`, the
    // bundle list's "same card": one bundle entry), nothing deciding its
    // seats: one line for the card, not one per occurrence. Given again
    // after another md1, it keeps its first place.
    let u = multi();
    let mut sibling = given("--sibling", &u.md1(), &[]);
    sibling.extend(given("--bundle-card", &u.md1(), &[]));
    let o = create_with(&create_hot(), sibling);
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@0, @1 and @2")]);
    let b = md1(OH, shared_at(6), "q39-b");
    let mut sibling = given("--sibling", &u.md1(), &[]);
    sibling.extend(given("--sibling", &b.md1(), &[]));
    sibling.extend(given("--bundle-card", &u.md1(), &[]));
    let o = create_with(&create_hot(), sibling);
    ok(&o);
    prints_exactly(
        &o,
        &[
            line(&md1_name(&u), "@0, @1 and @2"),
            line(&md1_name(&b), "@0 and @1"),
        ],
    );
}

#[test]
fn m13a_create_q39_md1_given_twice_merged_seats() {
    // One md1 given twice, `@0=` bound on the first occurrence only: the
    // guard read @0 through that occurrence, so @0 is decided for the
    // card: one line, "@1 and @2", whichever occurrence carries the key.
    let u = multi();
    let keys = vec![format!("@0={}", u.record(0))];
    let mut first = given("--sibling", &u.md1(), &keys);
    first.extend(given("--bundle-card", &u.md1(), &[]));
    let mut second = given("--sibling", &u.md1(), &[]);
    second.extend(given("--bundle-card", &u.md1(), &keys));
    for sibling in [first, second] {
        let o = create_with(&create_hot(), sibling);
        ok(&o);
        prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
    }
    // Each occurrence deciding a different seat: only @2 is left.
    let mut sibling = given("--sibling", &u.md1(), &keys);
    sibling.extend(given(
        "--bundle-card",
        &u.md1(),
        &[format!("@1={}", u.record(1))],
    ));
    let o = create_with(&create_hot(), sibling);
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@2")]);
}

#[test]
fn m13b_upgrade_q39_md1_given_twice_merged_seats() {
    // In `upgrade` as in `create`: one md1 given twice, `@0=` bound on one
    // occurrence: one line, "@1 and @2".
    let u = multi();
    let keys = vec![format!("@0={}", u.record(0))];
    let mut sibling = given("--sibling", &u.md1(), &keys);
    sibling.extend(given("--bundle-card", &u.md1(), &[]));
    let o = upgrade_with(&upgrade_hot(), sibling);
    ok(&o);
    prints_exactly(&o, &[line(&md1_name(&u), "@1 and @2")]);
}
