//! Fold J slice J2's CLI fixtures: TRACE section "Fold J, slice J2",
//! **Fixtures** (plan `design/PLAN_build_fold-j2.md`, step 1, edit D2).
//! Every card is made by `mr create` exactly as TRACE writes its command;
//! J1's fixtures (N, A, S, X, HN and their notations) are `fj1_common`'s,
//! the roots and journeys `root_fixtures`'.
//!
//! Notation (TRACE): `FXn.L<i>r<r>` is [`fxrec`]`(&FXn, 'L', i, r)`,
//! `FXn.L1` [`fxword1`]`(&FXn, 'L')`, `<FXn.L words>` [`fxwords`]`(&FXn,
//! 'L')`; an ordinary seed's `L<i>r<r>` and `L1` are `fj1_common::rec(L,
//! i, r)` and `fj1_common::word1(L, i)`, the seed `own_seed(L, i, "")` of
//! the seat it fills.

#![allow(dead_code)]

pub use crate::fj1_common::Made;
use crate::fj1_common::{A_ROLES, HN_ROLES, N_ROLES};
use crate::fj1_common::{
    a_args, all, create, hn_args, key, made_from, n_args, roles, s, shapes, word1, words,
};
use crate::m13a_common::run_with_stdin;
use crate::root_fixtures::{
    self, FX1, FX3, FX4, FX5, FixtureRoot, J1_TEMPLATE, child_seed, j1, j3b, j4, tip_args,
};
use mr_codec::seeds::{Seed, SeedLanguage};
use std::process::Output;

use crate::fj1_common::NET;

// ---- seeds, records and words of the fixture roots ------------------------

/// Root `r`'s child of letter `l` on testnet, no passphrase
/// (`root_fixtures::child_seed(FXn, L, testnet, "", "")`).
pub fn fx(r: &FixtureRoot, l: char) -> Seed {
    child_seed(r, l, NET, "", "")
}

/// TRACE's `FXn.L<i>r<r>`: root `r`'s child `l`'s record at seat `seat`,
/// round `round` (`fj1_common::record_at`).
pub fn fxrec(r: &FixtureRoot, l: char, seat: u8, round: u32) -> String {
    crate::fj1_common::record_at(&fx(r, l), seat, round)
}

/// `--keys` value `@<seat>=<fxrec(r, l, seat, round)>`.
pub fn fxkey(r: &FixtureRoot, l: char, seat: u8, round: u32) -> String {
    format!("@{seat}={}", fxrec(r, l, seat, round))
}

/// TRACE's `FXn.L1`: root `r`'s child `l`'s first word.
pub fn fxword1(r: &FixtureRoot, l: char) -> String {
    fx(r, l).word1().to_owned()
}

/// TRACE's `<FXn.L words>`: root `r`'s child `l`'s words, one string.
pub fn fxwords(r: &FixtureRoot, l: char) -> String {
    fx(r, l).words_text().to_string()
}

/// The stdin of a `--root -` run with one root of `words` and no
/// passphrase (`root_fixtures::Journey::stdin` with no passphrase: its
/// words, an empty line, then the empty passphrase twice), then the hot
/// device's label `fj1_common::DEVICE` (J1 plan D9; a run that asks
/// nothing more ignores it).
pub fn root_stdin(words: &str) -> String {
    roots_stdin(&[words])
}

/// [`root_stdin`] for several roots, in `--root -` order, then
/// `fj1_common::DEVICE` once.
pub fn roots_stdin(words: &[&str]) -> String {
    let mut t = String::new();
    for w in words {
        t.push_str(&format!("{w}\n\n\n\n"));
    }
    t.push_str(crate::fj1_common::DEVICE);
    t
}

/// TRACE's "stdin FXn".
pub fn fx_stdin(r: &FixtureRoot) -> String {
    root_stdin(r.words)
}

/// `fj2_common::root_with_letters(<letters>)` (TRACE): the 24 words of a
/// test root whose entropy is letter A, the mask of `letters` (each a
/// capital B … P) and FX4's tail (spec §5c's entropy rule). Asserts that
/// `mr child --network testnet` with it prints "this plate names letters
/// <letters>" (each letter, joined as a list).
pub fn root_with_letters(letters: &str) -> String {
    let mut mask: u16 = 0;
    for c in letters.chars() {
        assert!(('B'..='P').contains(&c), "a mask letter: {c}");
        mask |= 1 << (15 - (c as u16 - 'A' as u16));
    }
    let mut e = [0u8; 32];
    for (k, b) in e[2..].iter_mut().enumerate() {
        *b = u8::from_str_radix(&FX4.tail[2 * k..2 * k + 2], 16).expect("hex");
    }
    e[0] = (mask >> 11) as u8;
    e[1] = ((mask >> 3) & 0xff) as u8;
    e[2] |= ((mask & 7) as u8) << 5;
    let w = Seed::from_entropy(SeedLanguage::English, &e, "")
        .expect("root words")
        .words_text()
        .to_string();
    let o = run_with_stdin(
        &s(&["child", "--network", "testnet", "--letters", &letters[..1]]),
        &root_stdin(&w),
    );
    let want: Vec<String> = letters.chars().map(|c| c.to_string()).collect();
    let list = match want.len() {
        1 => want[0].clone(),
        n => format!("{} and {}", want[..n - 1].join(", "), want[n - 1]),
    };
    let text = all(&o);
    assert!(
        text.contains(&format!("this plate names letters {list}")),
        "root_with_letters({letters}): `mr child` prints:\n{text}"
    );
    w
}

/// A root's child `l` on testnet, from the root's `words`.
pub fn child_of_words(words: &str, l: char) -> Seed {
    let e = mr_codec::root::read_root(1, words).expect("a root");
    let x = mr_codec::root::root_master(&e, "").expect("root master");
    let mask = mr_codec::seeds::mask_of(&e[..]);
    let n = l as u8 - b'A';
    assert!(mask & (1 << (15 - n)) != 0, "a mask letter");
    let link = mr_codec::bip85::grown(&x, mr_codec::root::coin(NET), n).expect("walk 2b");
    let child = mr_codec::root::words_entropy(&link.words).expect("its words");
    Seed::from_entropy(SeedLanguage::English, &child, "").expect("the child")
}

/// The record at `seat`, `round` of the child `l` of the root of `words`
/// (TRACE: "<its E0r1>" of `root_with_letters("E")`).
pub fn wrec(words: &str, l: char, seat: u8, round: u32) -> String {
    crate::fj1_common::record_at(&child_of_words(words, l), seat, round)
}

// ---- running `create` -----------------------------------------------------

/// Runs `mr create <args>` with `stdin`: adds `--network testnet` unless
/// `--network` is given, `--no-other-cards-on-these-paths` unless it or a
/// `--sibling` is given, and the tip unless `--height` is given. The
/// output, unchecked.
pub fn run_create(args: &[String], stdin: &str) -> Output {
    let mut a = vec!["create".to_owned()];
    a.extend(args.iter().cloned());
    if !args.iter().any(|x| x == "--network") {
        a.extend(s(&["--network", "testnet"]));
    }
    if !args
        .iter()
        .any(|x| x == "--sibling" || x == "--no-other-cards-on-these-paths")
    {
        a.push("--no-other-cards-on-these-paths".to_owned());
    }
    if !args.iter().any(|x| x == "--height") {
        a.extend(tip_args("testnet"));
    }
    run_with_stdin(&a, stdin)
}

/// [`run_create`], asserted to exit 0, read as a `Made`.
pub fn create_in(args: &[String], stdin: &str) -> Made {
    let o = run_create(args, stdin);
    made_from(args, &o)
}

/// `args` with `--root-first-card` added after the last `--root -` when a
/// `--root -` is given and the flag is not (a journey's arguments before
/// and after Build impact (17)).
pub fn first_card(mut args: Vec<String>) -> Vec<String> {
    if args.iter().any(|x| x == "--root-first-card") {
        return args;
    }
    if let Some(at) = args
        .windows(2)
        .rposition(|w| w[0] == "--root" && w[1] == "-")
    {
        args.insert(at + 2, "--root-first-card".to_owned());
    }
    args
}

/// A journey's `create` arguments on testnet in root mode, keys from its
/// roots' children, `--root-first-card` added: the leading "create" left
/// out (for [`run_create`]).
pub fn journey_args(mut j: root_fixtures::Journey) -> Vec<String> {
    j.keys_from_children(NET, "");
    let a = j.create_args("testnet", true);
    first_card(a[1..].to_vec())
}

/// A card's value as `--card` gives it (its strings joined by a space).
pub fn v(m: &Made) -> String {
    m.value()
}

// ---- RN and its chain -----------------------------------------------------

/// RN's arguments: `root_fixtures::j1()` on testnet with
/// `--root-first-card` (`mr create J1_TEMPLATE --network testnet --preset
/// none --root - --root-first-card --keys @0=FX1.B0r0 @1=FX1.D1r0 --role
/// alice=creator:B,D --role bob=heir:D --seat-map B,D
/// --no-other-cards-on-these-paths` and the tip).
pub fn rn_args() -> Vec<String> {
    journey_args(j1())
}

/// Fixture RN (root first card, FX1 {B, D}; one shape, room 16). Asserts
/// `mr decode` prints AT1 with 16 slots.
pub fn rn() -> Made {
    let m = create_in(&rn_args(), &fx_stdin(&FX1));
    let o = crate::fj1_common::run(&{
        let mut a = s(&["decode", "--network", "testnet"]);
        a.extend(m.strings.iter().cloned());
        a
    });
    let t = all(&o);
    assert!(
        t.contains("this set may have addenda: 16 slots of room are free"),
        "RN's decode prints AT1 with 16 slots (if not: stop and ask):\n{t}"
    );
    m
}

/// `RA.shapes` (and `RS2A.shapes`): one block `template
/// wsh(multi(2,@0,@2))`, `slots none`.
pub fn ra_shapes() -> String {
    shapes(&["wsh(multi(2,@0,@2))"])
}

/// RA's arguments on `rn` (addendum of RN adding co-signer Gina at @2),
/// `extra` appended.
pub fn ra_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rn.value(),
        "--no-other-addenda",
        "--shapes",
        &ra_shapes(),
        "--word1",
        &format!("@2={}", word1('G', 2)),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 0), key('G', 2, 0)]);
    a.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:D",
        "gina=cosigner:G",
    ]));
    // @0 spends alone on RN and sits in a quorum here.
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
        "--hot-cold-seed",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RA.
pub fn ra(rn: &Made) -> Made {
    create_in(&ra_args(rn, &[]), "")
}

/// RS's arguments on `rn` (carry-over successor, Bob's @1 replaced by the
/// ordinary seed H), `extra` appended.
pub fn rs_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", word1('H', 1)),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 0), key('H', 1, 1)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:H"]));
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RS.
pub fn rs(rn: &Made) -> Made {
    create_in(&rs_args(rn, &[]), "")
}

/// `RN.shapes`: one block `template` J1_TEMPLATE, `slots none`.
pub fn rn_shapes() -> String {
    shapes(&[J1_TEMPLATE])
}

/// RRm's arguments on `rn` (room successor, every seat kept), `extra`
/// appended.
pub fn rrm_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &rn_shapes(),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 1), fxkey(&FX1, 'D', 1, 1)]);
    a.extend(roles(&["alice=creator:B,D", "bob=heir:D"]));
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RRm.
pub fn rrm(rn: &Made) -> Made {
    create_in(&rrm_args(rn, &[]), "")
}

/// RSA's arguments (addendum of RS adding co-signer Gina at @2, RN given as
/// a retired card), `extra` appended.
pub fn rsa_args(rs: &Made, rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rs.value(),
        "--card",
        &rn.value(),
        "--no-other-addenda",
        "--no-other-retired-cards",
        "--shapes",
        &ra_shapes(),
        "--word1",
        &format!("@2={}", word1('G', 2)),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 0), key('G', 2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:H", "gina=cosigner:G"]));
    // @0 spends alone on RS and sits in a quorum here.
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
        "--hot-cold-seed",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RSA.
pub fn rsa(rs: &Made, rn: &Made) -> Made {
    create_in(&rsa_args(rs, rn, &[]), "")
}

/// RS2's arguments on `rn` (carry-over successor replacing both root-made
/// seats with the ordinary seeds C and H), `extra` appended.
pub fn rs2_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--word1",
        &format!("@0={}", word1('C', 0)),
        "--word1",
        &format!("@1={}", word1('H', 1)),
        "--keys",
    ]);
    a.extend([key('C', 0, 1), key('H', 1, 1)]);
    a.extend(roles(&["alice=creator:C", "bob=heir:H"]));
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RS2.
pub fn rs2(rn: &Made) -> Made {
    create_in(&rs2_args(rn, &[]), "")
}

/// RS2A's arguments (an addendum of RS2 adding heir Gina at @2, RN given,
/// with `--root -`: refused by AT21), `extra` appended; stdin
/// [`fx_stdin`]`(&FX1)`, never read.
pub fn rs2a_args(rs2: &Made, rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rs2.value(),
        "--card",
        &rn.value(),
        "--no-other-addenda",
        "--no-other-retired-cards",
        "--shapes",
        &ra_shapes(),
        "--word1",
        &format!("@2={}", word1('G', 2)),
        "--keys",
    ]);
    a.extend([key('C', 0, 1), key('G', 2, 0)]);
    a.extend(roles(&["alice=creator:C", "bob=heir:H", "gina=heir:G"]));
    a.extend(s(&[
        "--root",
        "-",
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// RSp's arguments on `rn` (carry-over successor privacy-replacing both
/// root-made seats), `extra` appended.
pub fn rsp_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--word1",
        &format!("@0={}", fxword1(&FX1, 'B')),
        "--word1",
        &format!("@1={}", fxword1(&FX1, 'D')),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 1), fxkey(&FX1, 'D', 1, 1)]);
    a.extend(roles(&["alice=creator:B,D", "bob=heir:D"]));
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RSp.
pub fn rsp(rn: &Made) -> Made {
    create_in(&rsp_args(rn, &[]), "")
}

/// RNR's arguments on `rn` (a new-root carry-over successor, FX4 {E, F}),
/// `extra` appended; stdin [`fx_stdin`]`(&FX4)`.
pub fn rnr_args(rn: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B,D",
        "--seat-map",
        "E,F",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--word1",
        &format!("@0={}", fxword1(&FX4, 'E')),
        "--word1",
        &format!("@1={}", fxword1(&FX4, 'F')),
        "--keys",
    ]);
    a.extend([fxkey(&FX4, 'E', 0, 1), fxkey(&FX4, 'F', 1, 1)]);
    a.extend(roles(&["alice=creator:E,F", "bob=heir:F"]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(s(extra));
    a
}

/// Fixture RNR.
pub fn rnr(rn: &Made) -> Made {
    create_in(&rnr_args(rn, &[]), &fx_stdin(&FX4))
}

// ---- RB and its chain -----------------------------------------------------

/// `RB.shapes`: one block `template wsh(multi(2,@0,@1,@2))`, `slots none`.
pub const RB_BLOCK: &str = "wsh(multi(2,@0,@1,@2))";
/// `RBA.shapes`'s block: `template wsh(multi(2,@0,@3))`.
pub const RBA_BLOCK: &str = "wsh(multi(2,@0,@3))";
/// RB's roles.
pub const RB_ROLES: [&str; 3] = ["alice=creator:B", "carol=cosigner:C", "dan=cosigner:D"];

/// RB's arguments (root FX5 {B} at one seat), `shapes_file` its
/// `--shapes`, `extra` appended; stdin [`fx_stdin`]`(&FX5)`.
pub fn rb_args_with(shapes_file: &str, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--shapes",
        shapes_file,
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "B,C,D",
        "--keys",
    ]);
    a.extend([fxkey(&FX5, 'B', 0, 0), key('C', 1, 0), key('D', 2, 0)]);
    a.extend(roles(&RB_ROLES));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(s(extra));
    a
}

/// RB's arguments, `extra` appended.
pub fn rb_args(extra: &[&str]) -> Vec<String> {
    rb_args_with(&shapes(&[RB_BLOCK]), extra)
}

/// Fixture RB.
pub fn rb() -> Made {
    create_in(&rb_args(&[]), &fx_stdin(&FX5))
}

/// RBA's arguments on `parent` (an addendum adding heir Gina at @3, with a
/// root: refused by AT21), the roles `rs`, `extra` appended; stdin
/// [`fx_stdin`]`(&FX5)`, never read. RBAc: `rs` with `gina=cosigner:G`;
/// RBAn: [`rban_args`].
pub fn rba_args_roles(parent: &Made, rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &parent.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&[RBA_BLOCK]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    a.extend([fxkey(&FX5, 'B', 0, 0), key('G', 3, 0)]);
    a.extend(roles(rs));
    a.extend(s(&[
        "--root",
        "-",
        "--root-letters",
        "B",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// RBA's roles.
pub const RBA_ROLES: [&str; 4] = [
    "alice=creator:B",
    "carol=cosigner:C",
    "dan=cosigner:D",
    "gina=heir:G",
];
/// RBAc's roles.
pub const RBAC_ROLES: [&str; 4] = [
    "alice=creator:B",
    "carol=cosigner:C",
    "dan=cosigner:D",
    "gina=cosigner:G",
];

/// RBA's arguments on `rb`, `extra` appended.
pub fn rba_args(rb: &Made, extra: &[&str]) -> Vec<String> {
    rba_args_roles(rb, &RBA_ROLES, extra)
}

/// RBAc's arguments on `rb`.
pub fn rbac_args(rb: &Made, extra: &[&str]) -> Vec<String> {
    rba_args_roles(rb, &RBAC_ROLES, extra)
}

/// RBAn's arguments on `rb`: RBA's without `--root-letters`.
pub fn rban_args(rb: &Made, extra: &[&str]) -> Vec<String> {
    let a = rba_args(rb, extra);
    crate::fj1_common::drop_flag(a, "--root-letters", 1)
}

/// `RBR.shapes`: RB's block then RBA's block.
pub fn rbr_shapes() -> String {
    shapes(&[RB_BLOCK, RBA_BLOCK])
}

/// RBR's arguments on `rb` (AT21 (2)'s command, run, as TRACE writes it),
/// `extra` appended; stdin [`fx_stdin`]`(&FX4)` ({E, F}).
pub fn rbr_args(rb: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--network",
        "testnet",
        "--root-letters",
        "B",
        "--room",
        "16",
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "E,C,D,F",
        "--replace",
        "@0",
        "--keys",
        &fxkey(&FX4, 'E', 0, 1),
        "--word1",
        &format!("@0={}", fxword1(&FX4, 'E')),
        "--keys",
        &fxkey(&FX4, 'F', 3, 0),
        "--word1",
        &format!("@3={}", fxword1(&FX4, 'F')),
        "--shapes",
        &rbr_shapes(),
    ]);
    a.extend(tip_args("testnet"));
    a.extend(roles(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=heir:F",
    ]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.push("--keys".to_owned());
    a.extend([key('C', 1, 1), key('D', 2, 1)]);
    a.extend(s(extra));
    a
}

/// Fixture RBR.
pub fn rbr(rb: &Made) -> Made {
    create_in(&rbr_args(rb, &[]), &fx_stdin(&FX4))
}

/// RB8's blocks (FOLLOWUPS `mr-fold-j2-r4-at21-eight-shapes`, plan
/// J2-PLAN-OPEN Q1 = A): block 0 RB's, block k (1 … 7) `template
/// wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(<52560+k>))))`, each
/// `slots none`. (The fix text's block k, `or_d(multi(2,@0,@1,@2),
/// and_v(v:pk(@1),…))`, names @1 twice, which `create` refuses: measured
/// at `d7447993`.)
pub fn rb8_blocks() -> Vec<String> {
    let mut b = vec![RB_BLOCK.to_owned()];
    for k in 1..=7u32 {
        b.push(format!(
            "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older({}))))",
            52560 + k
        ));
    }
    b
}

/// Fixture RB8: RB's command with `--shapes RB8.shapes` (asserted to exit
/// 0: if it does not, stop and ask).
pub fn rb8() -> Made {
    let b = rb8_blocks();
    let refs: Vec<&str> = b.iter().map(String::as_str).collect();
    create_in(&rb_args_with(&shapes(&refs), &[]), &fx_stdin(&FX5))
}

// ---- two roots: RJ and its successors -------------------------------------

/// RJ's arguments: `root_fixtures::j3b()` on testnet with
/// `--root-first-card`, keys from its children on testnet (seats @0 … @6
/// letters B, C, E, D, F, H, G; FX3 {B, C, D, G, H}, FX4 {E, F}); stdin
/// [`rj_stdin`].
pub fn rj_args() -> Vec<String> {
    journey_args(j3b())
}

/// RJ's stdin: FX3 then FX4, no passphrase.
pub fn rj_stdin() -> String {
    roots_stdin(&[FX3.words, FX4.words])
}

/// Fixture RJ.
pub fn rj() -> Made {
    create_in(&rj_args(), &rj_stdin())
}

/// RJS's arguments on `rj` (carry-over successor, @0 given the ordinary
/// seed K), `extra` appended.
pub fn rjs_args(rj: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rj.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('K', 0)),
        "--keys",
    ]);
    a.extend([
        key('K', 0, 1),
        fxkey(&FX3, 'C', 1, 0),
        fxkey(&FX4, 'E', 2, 0),
        fxkey(&FX3, 'D', 3, 0),
        fxkey(&FX4, 'F', 4, 0),
        fxkey(&FX3, 'H', 5, 0),
        fxkey(&FX3, 'G', 6, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:K,C,D,E,F,G,H",
        "bob=heir:D",
        "carol=heir:G",
    ]));
    a.extend(s(&[
        "--root-letters",
        "B,C,D,E,F,G,H",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RJS.
pub fn rjs(rj: &Made) -> Made {
    create_in(&rjs_args(rj, &[]), "")
}

/// RJS2's arguments on `rj` (carry-over successor after root 2's plate is
/// stolen: @2 and @4 given the ordinary seeds K and M), `extra` appended.
pub fn rjs2_args(rj: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rj.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--replace",
        "@4",
        "--word1",
        &format!("@2={}", word1('K', 2)),
        "--word1",
        &format!("@4={}", word1('M', 4)),
        "--keys",
    ]);
    a.extend([
        fxkey(&FX3, 'B', 0, 0),
        fxkey(&FX3, 'C', 1, 0),
        key('K', 2, 1),
        fxkey(&FX3, 'D', 3, 0),
        key('M', 4, 1),
        fxkey(&FX3, 'H', 5, 0),
        fxkey(&FX3, 'G', 6, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:B,C,D,G,H,K,M",
        "bob=heir:D",
        "carol=heir:G",
    ]));
    a.extend(s(&[
        "--root-letters",
        "B,C,D,E,F,G,H",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture RJS2.
pub fn rjs2(rj: &Made) -> Made {
    create_in(&rjs2_args(rj, &[]), "")
}

// ---- the hot root cards: RH, RHK ------------------------------------------

/// RH's arguments: `root_fixtures::j4()` on testnet with
/// `--root-first-card` (row `fj2_at21_hot_parent_root_made`); stdin
/// [`fx_stdin`]`(&FX1)`.
pub fn rh_args() -> Vec<String> {
    journey_args(j4())
}

/// Fixture RH.
pub fn rh() -> Made {
    create_in(&rh_args(), &fx_stdin(&FX1))
}

/// RHK's arguments (row `fj2_at80_kept_parent_not_deferred`: a root first
/// card whose hot parent is the ordinary seed C at @1); stdin
/// [`fx_stdin`]`(&FX5)`.
pub fn rhk_args() -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--shapes",
        &crate::fj1_common::hn_shapes(),
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "B,C,hot",
        "--hot-child",
        "C:24",
        "--hot",
        "@2",
        "--first-hot-child",
        "C",
        "--seeds",
        &words('C', 1),
        "--keys",
    ]);
    a.extend([fxkey(&FX5, 'B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&["alice=creator:B,C"]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a
}

/// Fixture RHK.
pub fn rhk() -> Made {
    create_in(&rhk_args(), &fx_stdin(&FX5))
}

// ---- no room: N0, HN0, N8 and their addenda -------------------------------

/// Fixture N0: J1's N command with `--room 0`.
pub fn n0() -> Made {
    create(&n_args(&["--room", "0"]))
}

/// AN0's arguments: J1's A command with `--addendum-to N0`.
pub fn an0_args(n0: &Made, extra: &[&str]) -> Vec<String> {
    a_args(n0, extra)
}

/// Fixture HN0: J1's HN command with `--room 0`.
pub fn hn0() -> Made {
    create(&hn_args(&HN_ROLES, &["--room", "0"]))
}

/// AHN0's arguments on `hn0`, `extra` appended (`A.shapes` J1's).
pub fn ahn0_args(hn0: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &hn0.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('G', 3, 0)]);
    a.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:D",
        "dan=cosigner:G",
    ]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(s(extra));
    a
}

/// N8's blocks: block 0 `template wsh(multi(2,@0,@1))`, block k (1 … 7)
/// `template wsh(or_d(pk(@0),and_v(v:pk(@1),older(<52560+k>))))`.
pub fn n8_blocks() -> Vec<String> {
    let mut b = vec!["wsh(multi(2,@0,@1))".to_owned()];
    for k in 1..=7u32 {
        b.push(format!(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older({}))))",
            52560 + k
        ));
    }
    b
}

/// N8's roles.
pub const N8_ROLES: [&str; 2] = ["alice=creator:B", "carol=cosigner:C"];

/// Fixture N8 (eight shapes, room 16).
pub fn n8() -> Made {
    let b = n8_blocks();
    let refs: Vec<&str> = b.iter().map(String::as_str).collect();
    let mut a = s(&["--shapes", &shapes(&refs), "--seat-map", "B,C", "--keys"]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N8_ROLES));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

/// AN8's arguments on `n8` (one block `template wsh(multi(1,@0,@1))`),
/// `extra` appended.
pub fn an8_args(n8: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--addendum-to",
        &n8.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(1,@0,@1))"]),
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N8_ROLES));
    a.extend(s(extra));
    a
}

/// J1's roles N and A, re-exported for the rows.
pub const J1_N_ROLES: [&str; 3] = N_ROLES;
/// J1's A roles.
pub const J1_A_ROLES: [&str; 4] = A_ROLES;

/// The FX roots the rows name.
pub const FX_1: &FixtureRoot = &FX1;
/// FX3.
pub const FX_3: &FixtureRoot = &FX3;
/// FX4.
pub const FX_4: &FixtureRoot = &FX4;
/// FX5.
pub const FX_5: &FixtureRoot = &FX5;

// ---- section C's helpers ---------------------------------------------------

/// Row `fj2_at17_text` (TRACE fixture LX, "J1's
/// `fj1_add_no_free_letter_refused` chain"): the arguments of that row's
/// run, an addendum of X given its three addenda (every letter A … P
/// named) adding a new seat @16 at letter A (`fj1_common::full_chain`,
/// `fj1_common::add_seats_args`, as the J1 row builds them).
pub fn lx_new_seat_args() -> Vec<String> {
    let (x, a1, a2, a3) = crate::fj1_common::full_chain();
    crate::fj1_common::add_seats_args(
        &x,
        &[&a1, &a2, &a3],
        ('K', 0),
        &[('A', 16)],
        &["alice=creator:K,A", "bob=heir:L", "carol=cosigner:M"],
    )
}

/// Row `fj2_at17_text` ("`fj1_hot_no_free_letter_for_new_parent`'s run"):
/// the arguments of that J1 row's first run, HS's carry-over successor
/// given HS's three addenda (every letter A … P named) with `--replace @2
/// --hot-child K:24`, built as the J1 row builds them.
pub fn hs16_new_parent_args() -> Vec<String> {
    use crate::fj1_common::{drop_flag, grow_chain, hot_children, hs, key, roles, s};
    let hs = hs();
    // HS names B, D, E and Y0's letter; the other twelve go to new seats
    // @3 … @14, four per addendum.
    let y0 = hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    let free: Vec<char> = (0..16u8)
        .filter(|l| !named.contains(l))
        .map(mr_codec::header::letter_char)
        .collect();
    assert_eq!(free.len(), 12);
    let rs_text: Vec<String> = vec![
        format!(
            "alice=creator:B,D,E,{}",
            free.iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        "bob=heir:D".to_owned(),
    ];
    let rs: Vec<&str> = rs_text.iter().map(String::as_str).collect();
    let groups: Vec<(usize, Vec<(char, u8)>)> = (0..3)
        .map(|g| {
            (
                4,
                (0..4)
                    .map(|k| (free[g * 4 + k], (3 + g * 4 + k) as u8))
                    .collect(),
            )
        })
        .collect();
    let added = grow_chain(&hs, &rs, &groups);
    let mut v = s(&["--supersedes", &hs.value(), "--no-other-addenda"]);
    v.extend(roles(&["alice=creator:B,D,E", "bob=heir:D"]));
    v = drop_flag(v, "--no-other-addenda", 0);
    for a in &added {
        v.extend(s(&["--card", &a.value()]));
    }
    v.extend(s(&["--replace", "@2", "--hot-child", "K:24", "--keys"]));
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v
}

// ---- J2-PLAN-OPEN Q2 = B: the heir plate check's `--keys` -----------------

/// A base output line as the J2 build prints it (J2-PLAN-OPEN Q2 = B and
/// the J2 plan's S1 fold; spec §7 `create` *Root mode: day-0 checks*, §5e
/// *The heir plate check on a later card*): a line holding "before sealing
/// " and ending with fold I's `--seeds "<UP>_PLATE" --keys
/// "<UP>_BAG_MK1_PLATES"` and its closing backtick gets `--seeds
/// "<UP>_PLATES" --keys "<UP>_BAG_MK1_PLATE_1" "<UP>_BAG_MK1_PLATE_2"`, the
/// backtick and ", <UP>_PLATES that bag's ms1 plates, comma-separated
/// inside the one pair of quotes, or one pair of quotes each, and
/// <UP>_BAG_MK1_PLATE_1, <UP>_BAG_MK1_PLATE_2 and so on that bag's mk1
/// plates, one quoted value each"; any other line is returned unchanged.
/// The guards map their base's lines with it.
pub fn heir_line_q2(line: &str) -> String {
    const OLD_END: &str = "_BAG_MK1_PLATES\"`";
    const KEYS: &str = " --keys \"";
    let Some(stem) = line.strip_suffix(OLD_END) else {
        return line.to_owned();
    };
    let Some(at) = stem.rfind(KEYS) else {
        return line.to_owned();
    };
    if !line.contains("before sealing ") {
        return line.to_owned();
    }
    let up = &stem[at + KEYS.len()..];
    let old_seeds = format!(" --seeds \"{up}_PLATE\"");
    let Some(head) = stem[..at].strip_suffix(old_seeds.as_str()) else {
        return line.to_owned();
    };
    format!(
        "{head} --seeds \"{up}_PLATES\" --keys \"{up}_BAG_MK1_PLATE_1\" \"{up}_BAG_MK1_PLATE_2\"`, {up}_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and {up}_BAG_MK1_PLATE_1, {up}_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each"
    )
}

// ---- section F's helpers (plan step 1, edit R200) -------------------------

/// A card as §5d prints it in a flag's value (TRACE "<X's strings>" in a
/// flag value): its one string bare, or its strings joined by one space in
/// one double-quoted value. Rows `fj2_flag_root_letters_values`,
/// `fj2_root_letters_no_seat`.
pub fn printed_value(m: &Made) -> String {
    match &m.strings[..] {
        [one] => one.clone(),
        many => format!("\"{}\"", many.join(" ")),
    }
}

/// `record` (`[fingerprint/path]xpub`) with its fingerprint written
/// `00000000` (row `fj2_t10_own_key_seat_letter_check`).
pub fn zero_fp(record: &str) -> String {
    let rest = record.strip_prefix('[').expect("a record opens with [");
    let (_, tail) = rest.split_once('/').expect("[fingerprint/path]");
    format!("[00000000/{tail}")
}

/// `t` with every run of whitespace one space (a help text as clap wraps it;
/// rows `fj2_at24_help_text`, `fj2_flag_root_letters_help`).
pub fn squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Asserts no root was read: stderr holds no root prompt (rows that give a
/// root on stdin to a run refused before any prompt).
pub fn no_root_prompt(o: &Output) {
    crate::fj1_common::lacks(&crate::fj1_common::err(o), "root 1: type its 24 words");
    crate::fj1_common::lacks(&crate::fj1_common::out(o), "card digest:");
}

/// `args` with `--no-other-cards-on-these-paths` replaced by `--sibling
/// <card>` (rows `fj2_t10_old_root_on_sibling`, `fj2_root_letters_no_seat`).
pub fn with_sibling(args: Vec<String>, card: &Made) -> Vec<String> {
    let mut a = crate::fj1_common::drop_flag(args, "--no-other-cards-on-these-paths", 0);
    a.extend(["--sibling".to_owned(), card.value()]);
    a
}

/// `args` with the value after `flag` replaced by `value` (`flag` given
/// once).
pub fn set_value(args: Vec<String>, flag: &str, value: &str) -> Vec<String> {
    let mut a = args;
    let at = a
        .iter()
        .position(|x| x == flag)
        .unwrap_or_else(|| panic!("no {flag} in {a:?}"));
    a[at + 1] = value.to_owned();
    a
}

// ---- section A's helpers (plan step 1, edit R300) -------------------------

/// The words of the whole `mr create --<verb>` command a refusal printed on
/// `o`'s stderr: the text inside its one backtick pair (spec §5e item 8),
/// split by `fj1_common::shell_words`, without its leading "mr" (its first
/// word is "create"). Rows `fj2_at21_option1_runs`, `fj2_at21_option2_runs`,
/// `fj2_at21_cosigner_seat_ordinary`, `fj2_at21_no_live_root_seat`,
/// `fj2_at21_hot_parent_root_made`, `fj2_at21_eight_shapes`,
/// `fj2_at18_slots_runs`, `fj2_at18_eight_shapes`, `fj2_at18_hot_line`.
pub fn printed_create(o: &Output, verb: &str) -> Vec<String> {
    crate::fj1_common::span_args(&crate::fj1_common::err(o), &format!("mr create --{verb} "))
}

/// A printed command's words filled as a row says: each word equal to a
/// `from` of `swaps` (`@<i>=KEY`, `@<i>=WORD1`, `<file>`) replaced by its
/// value, and the closing "…" by `rest`. Asserts each `from` and "…" occur
/// once. Rows: as [`printed_create`].
pub fn fill_printed(words: &[String], swaps: &[(&str, String)], rest: &[String]) -> Vec<String> {
    for (from, _) in swaps {
        assert_eq!(
            words.iter().filter(|w| w == from).count(),
            1,
            "{from} once in {words:?}"
        );
    }
    assert_eq!(
        words.iter().filter(|w| *w == "…").count(),
        1,
        "one … in {words:?}"
    );
    let mut out_ = Vec::new();
    for w in words {
        if w == "…" {
            out_.extend(rest.iter().cloned());
        } else if let Some((_, to)) = swaps.iter().find(|(f, _)| f == w) {
            out_.push(to.clone());
        } else {
            out_.push(w.clone());
        }
    }
    out_
}

/// Runs `mr` with exactly `words` (a filled printed command whose first word
/// is "create": nothing is added) and `stdin`. Rows: as [`printed_create`].
pub fn run_words(words: &[String], stdin: &str) -> Output {
    run_with_stdin(words, stdin)
}

/// The tip, a `--role` for each of `rs` and `--no-other-cards-on-these-paths`:
/// the part of "…" (spec §5d *What "…" stands for*) every filled command of
/// section A's rows gives. Rows: as [`printed_create`].
pub fn dots(rs: &[&str]) -> Vec<String> {
    let mut v = tip_args("testnet");
    v.extend(roles(rs));
    v.push("--no-other-cards-on-these-paths".to_owned());
    v
}

/// The index of the one line of `t` that begins `prefix` and ends `suffix`
/// (a line holding a shape's display id); asserts there is exactly one.
/// Rows `fj2_at21_option2_runs`, `fj2_at21_eight_shapes`,
/// `fj2_at18_eight_shapes`.
pub fn line_at(t: &str, prefix: &str, suffix: &str) -> usize {
    let at: Vec<usize> = t
        .lines()
        .enumerate()
        .filter(|(_, l)| l.starts_with(prefix) && l.ends_with(suffix))
        .map(|(k, _)| k)
        .collect();
    assert_eq!(at.len(), 1, "one line {prefix}…{suffix} in:\n{t}");
    at[0]
}

/// AT18's line 1 after its first sentence (spec §5e *No room*, line 1;
/// TRACE `fj2_at18_slots_text`), with its leading space. Rows `fj2_at18_*`,
/// `fj1_add_no_room_refused`, `fj1_add_eight_shapes_refused`.
pub const AT18_ROOM_LIT: &str = " Room is the spare slots kept at the first card so that a later shape's addresses never collide with an earlier one's. You do not need a new wallet: a room successor keeps your seeds, ms1 plates, root plate and letters, and gives every seat a new round, so new keys, new addresses and new mk1 plates, with fresh room; the funds are swept into it and each signer registers the new card. First each holder exports their seat's key at its new path:";

/// AT18's line 4's slots `<file>` clause (spec §5e *No room*, line 4;
/// TRACE `fj2_at18_slots_text`), without the consent-flag clause. Rows: as
/// [`AT18_ROOM_LIT`].
pub const AT18_FILE_SLOTS_LIT: &str = ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) and the shapes this addendum was to add; a room successor takes every shape from <file>, and one left out is dropped";

/// AT18's line 4's 8-shapes `<file>` clause (spec §5e *No room*, line 4;
/// TRACE `fj2_at18_eight_shapes`), without the consent-flag clause. Rows:
/// as [`AT18_ROOM_LIT`].
pub const AT18_FILE_EIGHT_LIT: &str = ", <file> holding at most 8 shapes, in card seats: the shapes of this set's chain you keep (the predecessor's and each addendum's) and the shapes this addendum was to add; a room successor takes every shape from <file>, and one left out is dropped";

/// AT18's line 5 (spec §5e *No room*; TRACE `fj2_at18_slots_text`). Rows:
/// as [`AT18_ROOM_LIT`].
pub const AT18_LINE5_LIT: &str = "Or start a new seed set with new seeds, giving every card of this set as `--sibling`. Never make a new first card from these seeds at round 0: it repeats this set's keys";

/// The consent-flag clause (spec §5e item 9; TRACE `fj2_at18_slots_text`,
/// `fj2_at21_text`), with its leading space. Rows `fj2_at18_*`,
/// `fj2_at21_*`, `fj1_add_no_room_refused`, `fj1_add_eight_shapes_refused`.
pub const CONSENT_LIT: &str = " (… also takes every consent flag, such as `--hot-cold-seed`, that this run was given or that a card of this set was made with, as its kit notes list them; the successor holds every shape on one card and checks them together, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)";

/// The `--hot-cold-seed` refusal a filled room successor meets when an added
/// shape puts @0, which spends alone in another shape, in a quorum (TRACE
/// `fj2_at21_no_live_root_seat`, `fj2_at21_hot_parent_root_made`,
/// `fj2_at18_hot_line`).
pub const HOT_COLD_LIT: &str = "mr: seat @0's seed alone spends now, and the same seed sits in a multi-key quorum at seat @0: whoever holds its device holds that quorum key too; pass `--hot-cold-seed` to accept";

/// `fj2_at21_text`'s AT21 line, literal (TRACE), with `v` RB's strings as a
/// flag's value ([`printed_value`]). Rows `fj2_at21_text`,
/// `fj2_at21_cosigner_seat_ordinary`, `fj2_at21_eight_shapes`.
pub fn at21_rba_line(v: &str) -> String {
    format!(
        "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, E, F, G, H, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v} --no-other-addenda --network testnet --root-letters B …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made (@0) with a new root's children, gives every other seat a new round, and sweeps every shape: new seeds and plates for each holder of those seats, a new key export for every other holder: make the new root with letters E and F, then run `mr create --supersedes {v} --no-other-addenda --network testnet --root-letters B --room 16 --root - --root-first-card --seat-map E,C,D,F --replace @0 --keys @0=KEY --word1 @0=WORD1 --keys @3=KEY --word1 @3=WORD1 --shapes <file> …`, <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) with the new person's seat added as seat @3, filled by the new root's child at F; a room successor takes every shape from <file>, and one left out is dropped (… also takes every consent flag, such as `--hot-cold-seed`, that this run was given or that a card of this set was made with, as its kit notes list them; the successor holds every shape on one card and checks them together, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)"
    )
}

/// Letters (0 … 15) joined as a list in capitals ("A", "A and B", "A, B and
/// C"): a test-side join of a fixture's letters, for a row whose literal
/// lists letters the fixture fixes. Rows `fj2_at21_hot_parent_root_made`.
pub fn letter_list(ls: &[u8]) -> String {
    let cs: Vec<String> = ls
        .iter()
        .map(|&l| mr_codec::header::letter_char(l).to_string())
        .collect();
    match cs.len() {
        0 => String::new(),
        1 => cs[0].clone(),
        n => format!("{} and {}", cs[..n - 1].join(", "), cs[n - 1]),
    }
}

/// AT21's *No room* form (spec §5e *AT21*, *No room*; review r1 `front` I1,
/// owner a) of the AT21 line `full` (as [`at21_rba_line`] gives it): option
/// (1) left out, the opener "mr: …, and this set's chain has no room for
/// this addendum. A new root for the whole set: ", then `full` from "a room
/// successor (a full move)" on. Rows `fj2_at21_eight_shapes`,
/// `fj2_at21_no_room_slots`.
pub fn at21_no_room_line(full: &str) -> String {
    let at = full
        .find("a room successor (a full move)")
        .expect("option (2)'s text");
    format!(
        "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here, and this set's chain has no room for this addendum. A new root for the whole set: {}",
        &full[at..]
    )
}

/// RS2A8c's eight added blocks (block k, 1 … 8, `template
/// wsh(or_d(multi(2,@0,@2),and_v(v:pk(@1),older(<52560+k>))))`, each
/// `slots none`): with RS2's one shape, more than 8. Row
/// `fj2_at21_no_room_no_seat`.
pub fn rs2a8_blocks() -> Vec<String> {
    (1..=8u32)
        .map(|k| {
            format!(
                "wsh(or_d(multi(2,@0,@2),and_v(v:pk(@1),older({}))))",
                52560 + k
            )
        })
        .collect()
}

// ---- section N's helpers (plan step 1, edit R400) -------------------------

/// TRACE's "<L1 of root_with_letters(..)>": the first word of child `l` of
/// the root of `words` (rows `fj2_root_letters_every_kit_line`,
/// `fj2_at80_kept_parent_not_deferred`, `fj2_at80_new_root_lacks_hot_parent`,
/// `fj2_at22_new_root_added_seats_only`, `fj2_newroot_carry_over_runs`).
pub fn wword1(words: &str, l: char) -> String {
    child_of_words(words, l).word1().to_owned()
}

/// The closing checklist of a `create` run's stdout: each line after
/// "closing checklist:" that begins "  - ", without it (rows
/// `fj2_newroot_carry_over_runs`, `fj2_heir_check_new_root_successor`).
pub fn checklist_of(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .skip_while(|l| *l != "closing checklist:")
        .skip(1)
        .take_while(|l| l.starts_with("  - "))
        .map(|l| l["  - ".len()..].to_owned())
        .collect()
}

/// The one line of `ls` that begins `prefix`, asserted to be one (rows
/// `fj2_newroot_carry_over_runs`, `fj2_heir_check_new_root_successor`,
/// `fj2_at80_new_root_lacks_hot_parent`).
pub fn one_line_starting(ls: &[String], prefix: &str) -> String {
    let v: Vec<&String> = ls.iter().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(
        v.len(),
        1,
        "one line beginning {prefix:?} in:\n{}",
        ls.join("\n")
    );
    v[0].clone()
}

/// A composed successor command's words (§5d *The successor command*, as
/// `fj1_common::span_args` splits it) filled as a row says: each
/// `@<i>=KEY` by `@<i>=` and `keys[i]`, each `@<i>=WORD1` by `@<i>=` and
/// `word1s[i]`, `<file>` by `file` and `…` by `rest` (row
/// `fj2_at80_new_root_lacks_hot_parent`). A placeholder left unfilled
/// panics.
pub fn fill_composed(
    words: &[String],
    keys: &std::collections::BTreeMap<u8, String>,
    word1s: &std::collections::BTreeMap<u8, String>,
    file: &str,
    rest: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for w in words {
        if w == "<file>" {
            out.push(file.to_owned());
        } else if w == "…" {
            out.extend(rest.iter().cloned());
        } else if let Some(i) = w.strip_prefix('@').and_then(|x| x.strip_suffix("=KEY")) {
            let i: u8 = i.parse().expect("a seat");
            out.push(format!(
                "@{i}={}",
                keys.get(&i).expect("a key for the seat")
            ));
        } else if let Some(i) = w.strip_prefix('@').and_then(|x| x.strip_suffix("=WORD1")) {
            let i: u8 = i.parse().expect("a seat");
            out.push(format!(
                "@{i}={}",
                word1s.get(&i).expect("a first word for the seat")
            ));
        } else {
            out.push(w.clone());
        }
    }
    out
}

/// The arguments of the addendum of RH that `fj2_at21_hot_parent_root_made`
/// runs (TRACE: "an addendum of RH adding heir seat @3 (`--word1 @3=G1
/// --keys @0=FX1.B0r0 @3=G3r0 --role gina=heir:G`, `--shapes` one block
/// `template wsh(multi(2,@0,@3))`) with `--root - --root-letters B,D`",
/// RH's roles kept); stdin [`fx_stdin`]`(&FX1)`, never read (row
/// `fj2_at80_new_root_lacks_hot_parent`).
pub fn rh_addendum_args(rh: &Made) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rh.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    a.extend([fxkey(&FX1, 'B', 0, 0), crate::fj1_common::key('G', 3, 0)]);
    a.extend(roles(&["alice=creator:B,D", "bob=heir:D", "gina=heir:G"]));
    a.extend(s(&[
        "--root",
        "-",
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a
}

// ---- section K's helpers (plan step 1, section K) --------------------------

/// The text between the backtick that opens the first span of `line`
/// beginning `prefix` and the next backtick (rows `fj2_t21_*`,
/// `fj2_child_*`, `fj2_heir_check_*`).
pub fn backticked(line: &str, prefix: &str) -> String {
    let open = format!("`{prefix}");
    let at = line
        .find(&open)
        .unwrap_or_else(|| panic!("no `{prefix}… in:\n{line}"))
        + 1;
    let end = at + line[at..].find('`').expect("a closed span");
    line[at..end].to_owned()
}

/// The stdout line of `m` that begins `prefix` (the first such line; rows
/// `fj2_t21_*`, `fj2_child_at27_addendum`, `fj2_heir_check_*`).
pub fn line_beginning(m: &Made, prefix: &str) -> String {
    m.lines()
        .into_iter()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line beginning {prefix:?} in:\n{}", m.stdout))
}

/// The stdout line of `m` right before the first line beginning `prefix`
/// (rows `fj2_t21_at28_*`, `fj2_t21_two_roots`, `fj2_t21_unused_root_plate`,
/// `fj2_at22_privacy_replacement_runs`, `fj2_at21_option1_runs`).
pub fn line_before(m: &Made, prefix: &str) -> String {
    let ls = m.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line beginning {prefix:?} in:\n{}", m.stdout));
    assert!(at > 0, "a line before {prefix:?}");
    ls[at - 1].clone()
}

/// The stdout line of `m` right after the first line beginning `prefix`
/// (rows `fj2_heir_check_*`).
pub fn line_after_prefix(m: &Made, prefix: &str) -> String {
    let ls = m.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line beginning {prefix:?} in:\n{}", m.stdout));
    ls.get(at + 1).cloned().unwrap_or_default()
}

/// The line "1. Engrave this addendum …" opens with (spec §5d *The order of
/// an addition*; rows `fj2_t21_at28_addendum`, `fj2_at21_option1_runs`).
pub const ENGRAVE_ADDENDUM: &str = "1. Engrave this addendum ";

/// The line "1. Engrave this successor …" opens with (spec §5d *The order
/// of a successor*; rows `fj2_t21_at28_successor_runs`,
/// `fj2_t21_at28_privacy_only`, `fj2_t21_two_roots`,
/// `fj2_t21_unused_root_plate`, `fj2_at22_privacy_replacement_runs`).
pub const ENGRAVE_SUCCESSOR: &str = "1. Engrave this successor";

/// A line AT28 opens with (TRACE: "no line beginning \"before you engrave
/// this card\""; row `fj2_t21_at28_successor_runs`).
pub const AT28_HEAD: &str = "before you engrave this card";

/// The command of `m`'s AT28 (the first span `mr child …` of its stdout line
/// beginning [`AT28_HEAD`], never ST-C-06's "if `mr child` asks"), split by
/// `fj1_common::shell_words`, `mr` left out: run what you print (rows
/// `fj2_t21_*`, `fj2_child_at27_addendum`).
pub fn at28_command(m: &Made) -> Vec<String> {
    let line = line_beginning(m, AT28_HEAD);
    let mut w = crate::fj1_common::shell_words(&backticked(&line, "mr child "));
    assert_eq!(w.remove(0), "mr", "{line}");
    w
}

/// Runs `mr <args>` with `stdin` (a root's words, [`fx_stdin`]; rows
/// `fj2_t21_*`, `fj2_child_*`).
pub fn mr_with(args: &[String], stdin: &str) -> Output {
    run_with_stdin(args, stdin)
}

/// The command of a rehearsal line `line` (its span `mr child …`), split,
/// `mr` left out, MR1_CARD filled with `card`'s strings, one argument each
/// (rows `fj2_t21_at28_privacy_only`, `fj2_t21_rehearsal_line_successor`,
/// `fj2_t21_two_roots`, `fj2_t21_unused_root_plate`).
pub fn rehearsal_command(line: &str, card: &Made) -> Vec<String> {
    let mut w = crate::fj1_common::shell_words(&backticked(line, "mr child"));
    assert_eq!(w.remove(0), "mr", "{line}");
    crate::fj1_common::fill(&w, &[("MR1_CARD", card.strings.clone())])
}

/// The heir plate check on a later card as TRACE writes it (spec §5e
/// *The heir plate check on a later card*, J2-PLAN-OPEN Q2 = B and the S1
/// fold's `--seeds \"<NAME>_PLATES\"`): heir `name`, its capitals `up`, the new card's set id `set_id` and its
/// `--card …` flags `chain` (rows `fj2_heir_check_*`).
pub fn heir_check_text(name: &str, up: &str, set_id: &str, chain: &str) -> String {
    format!(
        "before sealing {name}'s bag: `mr verify MR1_CARD --network testnet --set-id {set_id} --seeds - --keys \"{up}_BAG_MK1_PLATE_1\" \"{up}_BAG_MK1_PLATE_2\" {chain}`, {up}_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and {up}_BAG_MK1_PLATE_1, {up}_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each. Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card"
    )
}

/// The heir plate check's command (the span `mr verify …` of `line`),
/// split, `mr` left out, its CAPITALS filled by `subs`
/// (`fj1_common::fill`; rows `fj2_heir_check_*`).
pub fn heir_check_command(line: &str, subs: &[(&str, Vec<String>)]) -> Vec<String> {
    let line = crate::seeds_stdin::old_form(line);
    let mut w = crate::fj1_common::shell_words(&backticked(&line, "mr verify"));
    assert_eq!(w.remove(0), "mr", "{line}");
    crate::fj1_common::fill(&w, subs)
}

/// The mk1 plate the `mk encode …` command of `m`'s stdout line beginning
/// `prefix` mints, its `XPUB` (a plate the run cannot mint) filled with
/// `record`'s xpub (rows `fj2_heir_check_*`: a bag's plates as the kit
/// sheet lists them).
pub fn plate_minted(m: &Made, prefix: &str, record: Option<&str>) -> String {
    let line = line_beginning(m, prefix);
    let cmd = backticked(&line, "mk encode");
    let cmd = match record {
        Some(r) => cmd.replace(
            "--xpub XPUB",
            &format!("--xpub {}", crate::fj1_common::xpub_of(r)),
        ),
        None => cmd,
    };
    crate::fj1_common::plate_of(&cmd)
}

/// The BIP-85 index of root `r`'s child `l` on testnet, no passphrase (the
/// `<i>` of "child of this root at index <i>"; rows
/// `fj2_t21_at28_addendum_runs`).
pub fn fx_index(r: &FixtureRoot, l: char) -> u32 {
    let e = mr_codec::root::read_root(1, r.words).expect("a fixture root");
    let x = mr_codec::root::root_master(&e, "").expect("root master");
    let n = l as u8 - b'A';
    assert!(r.mask & (1 << (15 - n)) != 0, "a mask letter");
    mr_codec::bip85::grown(&x, mr_codec::root::coin(NET), n)
        .expect("walk 2b")
        .index
}

/// The procedure-end wipe clause (spec §5c *Root mode*; literal; row
/// `fj2_child_at27_successor`).
pub const PROCEDURE_END: &str = "do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; see \"The offline computer\" in `mr --help` says when each other procedure ends";

/// What a `--check` run adds (spec §5c *Root mode*; literal; row
/// `fj2_child_at27_successor`).
pub const CHECK_NOW: &str = "after this check on its own (the yearly rehearsal): now: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down";

/// T23 (spec §5c), which `mr child`'s no-seat-matched refusal ends with
/// (rows `fj2_child_at27_successor`, `fj2_t21_unused_root_plate`).
pub const T23: &str = "if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys";

// ---- J2-PLAN-OPEN Q3 = A: a successor whose only kept root-made seat is `@<h>`

/// RHB's arguments (J2-PLAN-OPEN Q3 = A): a `--root` first card whose hot
/// seat @0 is numbered below its parent B at @2 (root FX5 {B}); C at @1 an
/// ordinary seed given by its key; stdin [`fx_stdin`]`(&FX5)`.
pub fn rhb_args() -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))"]),
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "hot,C,B",
        "--hot-child",
        "B:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "B",
        "--keys",
    ]);
    a.extend([key('C', 1, 0), fxkey(&FX5, 'B', 2, 0)]);
    a.extend(roles(&["alice=creator:B,C"]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a
}

/// Fixture RHB.
pub fn rhb() -> Made {
    create_in(&rhb_args(), &fx_stdin(&FX5))
}

/// RHBR's arguments: RHB's room successor that drops @2 (B, the hot seat's
/// parent `@<p>`), keeping the hot seat @0 and C at @1; no `--root`, B's
/// words given by `--seeds` for the hot child; stdin `fj1_common::DEVICE`.
pub fn rhbr_args(rhb: &Made) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rhb.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))"]),
        "--keys",
    ]);
    a.push(key('C', 1, 1));
    a.extend(roles(&["alice=creator:B,C"]));
    a.extend(s(&[
        "--hot-child",
        "B:24",
        "--seeds",
        &fxwords(&FX5, 'B'),
        "--root-letters",
        "B",
        "--no-other-cards-on-these-paths",
    ]));
    a
}

// ---- section P: `mr procedure`, `mr --help`, the guard (plan step P) -------

/// Rows `fj2_proc_*`: the spec's text (`design/SPEC_refugium_mr1.md`).
pub fn spec_file_text() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/SPEC_refugium_mr1.md"),
    )
    .expect("the spec")
}

/// Rows `fj2_proc_page_*` and `fj2_proc_list_and_help`: page `title`'s
/// paragraphs as spec section `part` ("5d" or "5e") gives them, read from
/// the spec itself (never from `mr_codec`): the bullet that begins "-
/// **<title>** (", its heading ending at the first line that ends
/// "body:", then its quoted paragraphs, each kept on the spec's own lines,
/// its indent and outer quote marks removed and every `\"` read as `"`
/// (§5d's pages carry `--seeds -`, errata E92).
pub fn spec_page_of(part: &str, title: &str) -> Vec<String> {
    let spec = spec_file_text();
    let lines: Vec<&str> = spec.lines().collect();
    let start = format!("### {part}. ");
    let s = lines
        .iter()
        .position(|l| l.starts_with(&start))
        .unwrap_or_else(|| panic!("no §{part}"));
    let e = (s + 1..lines.len())
        .find(|&i| lines[i].starts_with("### "))
        .expect("the next section");
    let head = format!("- **{title}** (");
    let at: Vec<usize> = (s..e).filter(|&i| lines[i].starts_with(&head)).collect();
    assert_eq!(at.len(), 1, "page {title:?}: one heading in §{part}");
    let body = (at[0]..e)
        .find(|&i| lines[i].ends_with("body:"))
        .unwrap_or_else(|| panic!("page {title:?}: no \"body:\""));
    let mut paras = Vec::new();
    let mut cur: Option<Vec<String>> = None;
    for l in &lines[body + 1..e] {
        let t = l.trim();
        match cur.as_mut() {
            None if t.starts_with('"') => cur = Some(vec![t[1..].to_owned()]),
            None => break,
            Some(c) => c.push(t.to_owned()),
        }
        let c = cur.as_mut().expect("a paragraph");
        let last = c.last().expect("a line").clone();
        if last.ends_with('"') && !last.ends_with("\\\"") {
            *c.last_mut().expect("a line") = last[..last.len() - 1].to_owned();
            let p = c
                .iter()
                .map(|x| x.replace("\\\"", "\""))
                .collect::<Vec<_>>()
                .join("\n");
            paras.push(p);
            cur = None;
        }
    }
    assert!(cur.is_none(), "{title}: a paragraph left open");
    for (_, old, new) in SEED_LOAD.iter().filter(|s| s.0 == title) {
        let held = paras.iter().filter(|p| p.contains(old)).count();
        assert_eq!(held, 1, "page {title:?}: one paragraph holds {old:?}");
        for p in &mut paras {
            *p = p.replace(old, new);
        }
    }
    paras
}

/// Texts that the spec's pages do not have yet (it owes the errata): a seed
/// goes on, or is made on, no signer whose own seed is not backed up (page,
/// the spec's text, the page's text).
const SEED_LOAD: [(&str, &str, &str); 5] = [
    (
        "Replacing a seat",
        "A signer that makes its own words: check",
        "A new seed goes on a signer that is new or empty, or whose own seed is\nbacked up. A signer that makes its own words: check",
    ),
    (
        "A seed plate or signer is stolen",
        "generator if that signer was never stored with the stolen item;",
        "generator only if that signer was never stored with the stolen item,\nand only if it is new or empty or its own seed is backed up;",
    ),
    (
        "A seed plate or signer is stolen",
        "on a signer not at the scene, from new\n",
        "on a signer not at the scene that is new or\nempty, or whose own seed is backed up, from new\n",
    ),
    (
        "A seed plate or signer is stolen",
        "Load the words on a clean signer,\n",
        "Load the words on a clean signer,\nagain new or empty or with its own seed backed up,\n",
    ),
    (
        "A seed plate or signer is stolen",
        "seed for now. After the successor, load the hot child the\nsuccessor made (`create` prints it as child LEN/I of P (letter X)). If\n",
        "seed for now. After the successor, and only once that seed is\nbacked up, load the hot child the successor made (`create` prints it as\nchild LEN/I of P (letter X)). If\n",
    ),
];

/// Rows `fj2_proc_page_*`: `mr procedure <name>`'s stdout, asserted to
/// exit 0 with an empty stderr.
pub fn procedure_page(name: &str) -> String {
    let o = crate::fj1_common::run(&s(&["procedure", name]));
    crate::fj1_common::exit(&o, 0);
    assert!(
        crate::m11_common::err(&o).is_empty(),
        "{}",
        crate::m11_common::err(&o)
    );
    crate::m11_common::out(&o).replace("\r\n", "\n")
}

/// Rows `fj2_proc_list_and_help`, `fj2_proc_root_plate_text`,
/// `fj2_proc_later_cards_text`, `fj2_proc_first_sitting_text`: `mr
/// --help`'s stdout, asserted to exit 0.
pub fn mr_help() -> String {
    let o = crate::fj1_common::run(&s(&["--help"]));
    crate::fj1_common::exit(&o, 0);
    crate::m11_common::out(&o).replace("\r\n", "\n")
}

/// Rows `fj2_proc_*`: `t` with every run of whitespace one space, trimmed
/// (a phrase a page or `mr --help` wraps over two lines read as one).
pub fn squeezed(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Rows `fj2_proc_page_*` and `fj2_proc_first_sitting_text` (run what you
/// print): the text inside a backtick pair of `t` that begins with
/// `start`, its whitespace squeezed (a command printed over several lines
/// read as one). Asserts there is one such text (printed once or more,
/// each time the same).
pub fn backticked_command(t: &str, start: &str) -> String {
    let mut spans: Vec<String> = t
        .split('`')
        .skip(1)
        .step_by(2)
        .map(squeezed)
        .filter(|x| x.starts_with(start))
        .collect();
    spans.dedup();
    assert_eq!(
        spans.len(),
        1,
        "one backticked text beginning {start:?} in:\n{t}"
    );
    spans[0].clone()
}

/// Row `fj2_proc_first_sitting_text`: section `name` of `mr --help` (its
/// heading line, alone, to the next of `ends`' heading lines or the end).
pub fn help_section(help: &str, name: &str, ends: &[&str]) -> String {
    let ls: Vec<&str> = help.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == name)
        .unwrap_or_else(|| panic!("no heading line {name:?} in `mr --help`"));
    let end = (at + 1..ls.len())
        .find(|&k| ends.contains(&ls[k]))
        .unwrap_or(ls.len());
    ls[at..end].join("\n")
}

/// The guard row `fj2_root_outputs_gain_only_j2_lines`: one `create
/// --root -` run of the closed list [`root_guard_runs`].
#[derive(Debug, Clone)]
pub struct RootGuardRun {
    /// Its name in `tests/fj2_base/runs.json`.
    pub name: &'static str,
    /// `create`'s arguments (no leading "create"), `--root-first-card`
    /// left out; [`run_create`] adds the network, the sibling answer and
    /// the tip when they are missing.
    pub args: Vec<String>,
    /// Its stdin: each root's words, an empty line and the empty
    /// passphrase twice, then `fj1_common::DEVICE`.
    pub stdin: String,
    /// The roots, in `--root -` order.
    pub roots: Vec<&'static FixtureRoot>,
}

/// The guard row's runs (Build impact (17)), a closed list in this order:
/// fold I's root-mode journeys of `root_fixtures` that make a first card
/// on testnet with their keys from their roots' children (J1, J1c, J1d,
/// J2 with Dan at C, J3, J3b, J4, J4d; not J8, which T11m refuses by
/// design, and not J2 with Dan at A, whose own seed A prints a letter-A
/// phrase), then RB, the J2 rows' one first card that no journey makes
/// (RN is J1, RJ J3b and RH J4; not RHK, whose hot child's words on stderr
/// begin in letter A's block: `fi_root_scan_every_letter_a_phrase_is_listed`
/// refuses an unlisted letter-A phrase in `tests/`).
/// Each run's arguments have no `--root-first-card`: [`root_guard_head`]
/// adds it.
pub fn root_guard_runs() -> Vec<RootGuardRun> {
    let journey = |name: &'static str, mut j: root_fixtures::Journey| {
        j.keys_from_children(NET, "");
        let a: Vec<String> = j.create_args("testnet", true)[1..]
            .iter()
            .filter(|x| *x != "--root-first-card")
            .cloned()
            .collect();
        RootGuardRun {
            name,
            args: a,
            stdin: format!("{}{}", j.stdin(&[]), crate::fj1_common::DEVICE),
            roots: j.roots.clone(),
        }
    };
    let strip = |a: Vec<String>| -> Vec<String> {
        a.into_iter().filter(|x| x != "--root-first-card").collect()
    };
    vec![
        journey("j1", j1()),
        journey("j1c", root_fixtures::j1c()),
        journey("j1d", root_fixtures::j1d()),
        journey("j2c", root_fixtures::j2('C')),
        journey("j3", root_fixtures::j3()),
        journey("j3b", j3b()),
        journey("j4", j4()),
        journey("j4d", root_fixtures::j4d()),
        RootGuardRun {
            name: "rb",
            args: strip(rb_args(&[])),
            stdin: fx_stdin(&FX5),
            roots: vec![&FX5],
        },
    ]
}

/// The guard row: run `g`'s HEAD arguments, `--root-first-card` added
/// after its last `--root -` ([`first_card`]).
pub fn root_guard_head(g: &RootGuardRun) -> Vec<String> {
    first_card(g.args.clone())
}

/// The guard row: one run's exit code, stdout and stderr, each with this
/// machine's build paths written as `<TMP>` and `<DIR>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardOut {
    /// Exit code.
    pub code: i32,
    /// Stdout.
    pub stdout: String,
    /// Stderr.
    pub stderr: String,
}

/// The guard row: `mr create <args>` with `stdin` ([`run_create`]),
/// normalised.
pub fn guard_out(args: &[String], stdin: &str) -> GuardOut {
    let norm = |t: String| {
        crate::seeds_stdin::base_form(&t)
            .replace(env!("CARGO_TARGET_TMPDIR"), "<TMP>")
            .replace(env!("CARGO_MANIFEST_DIR"), "<DIR>")
    };
    let o = run_create(args, stdin);
    GuardOut {
        code: o.status.code().expect("an exit code"),
        stdout: norm(crate::m11_common::out(&o)),
        stderr: norm(crate::m11_common::err(&o)),
    }
}

/// The guard row's base directory, `crates/mr-cli/tests/fj2_base/`
/// (written once by `fj2_capture_base` at the J2 build's RED step).
pub fn fj2_base_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fj2_base")
}

/// The guard row: the later-card line at the J2 build's base (spec §7
/// `create` *Root mode: kits* before fold J slice J2), copied from the
/// base's output.
pub const OLD_LATER_CARD_LINE: &str = "later cards follow today's rules; root-made seeds are ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: see \"Restoring from the root plate\" in `mr --help`) or their keys";

/// The guard row: the reworded later-card line (spec §7 `create` *Root
/// mode: kits*, fold J slice J2), `<the procedure pointer "Restoring from
/// the root plate">` printed `see "Restoring from the root plate" in `mr
/// --help`` (§5c *The procedure pointer*), `<list>` `list`.
pub fn new_later_card_line(list: &str) -> String {
    format!(
        "later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: see \"Restoring from the root plate\" in `mr --help`) or their keys; give `create` `--root-letters {list}` on every later card of this set"
    )
}

/// The guard row: AT31 (spec §5e *T12, later cards keep fingerprints*).
pub const AT31_TEXT: &str = "later cards of this set keep fingerprints: `mr child` checks nothing without them, and the move check cannot pass";

/// The guard row: AT26 for root `n` on testnet (spec §5e
/// *`--root-first-card`*, *Printed back*).
pub fn at26_line(n: usize) -> String {
    format!("root {n}: you attested this is its first card on testnet")
}

/// The guard row: `<list>` of the later-card line for `roots`: every mask
/// letter of every root of the run, ascending, comma-separated.
pub fn root_letters_list(roots: &[&FixtureRoot]) -> String {
    let mut ls: Vec<char> = roots.iter().flat_map(|r| r.letters.chars()).collect();
    ls.sort_unstable();
    ls.dedup();
    ls.iter().map(char::to_string).collect::<Vec<_>>().join(",")
}
