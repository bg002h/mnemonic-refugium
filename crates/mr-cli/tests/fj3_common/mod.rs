//! Fold J slice J3's CLI fixtures: TRACE section "Fold J, slice J3",
//! **Fixtures** (plan `design/PLAN_build_fold-j3.md`, step 1, edit D2).
//! Every card is made by `mr create` exactly as TRACE writes its command;
//! J1's fixtures (N, A, AX, S, S′, X, N1P, S1P, HN, HN1, HS, U, AH, LX and
//! their notations) are `fj1_common`'s, J2's (RN, N0, the roots)
//! `fj2_common`'s. `mr lost-or-stolen` runs go through [`los`] (the
//! network and the tip appended) or [`los_raw`] (exactly as given).

#![allow(dead_code)]

pub use crate::fj1_common::Made;
use crate::fj1_common::{all, create, err, key, mr, out, roles, s, shapes};
use crate::root_fixtures::tip_args;
use mr_codec::seeds::Seed;
use std::process::Output;

/// TRACE's H, the tip's height (`root_fixtures::tip_args("testnet")`).
pub const H: i64 = 1_000_000;

/// TRACE's T, the tip's time.
pub const T: i64 = 1_900_000_000;

/// TRACE's `<date>`: the UTC date of T, as YYYY-MM-DD.
pub const DATE: &str = "2030-03-17";

/// `mr lost-or-stolen` with `args`, then `--network testnet` and the tip
/// (TRACE: "every `mr lost-or-stolen` run below passes `--network testnet
/// --height H --time T`"); the output, unchecked.
pub fn los(args: &[String]) -> Output {
    let mut a = vec!["lost-or-stolen".to_owned()];
    a.extend(args.iter().cloned());
    a.extend(s(&["--network", "testnet"]));
    a.extend(tip_args("testnet"));
    mr(&a)
}

/// `mr lost-or-stolen` with exactly `args` (a row that leaves out or
/// changes the network or the tip); the output, unchecked.
pub fn los_raw(args: &[String]) -> Output {
    let mut a = vec!["lost-or-stolen".to_owned()];
    a.extend(args.iter().cloned());
    mr(&a)
}

/// The arguments of a run over `cards`: the first card's strings bare (the
/// positional card), then `items` (each one argument, split on spaces),
/// then `--card <value>` for each other card, in order.
pub fn los_args(cards: &[&Made], items: &str) -> Vec<String> {
    let mut a = cards[0].strings.clone();
    a.extend(items.split_whitespace().map(str::to_owned));
    for c in &cards[1..] {
        a.push("--card".to_owned());
        a.push(c.value());
    }
    a
}

/// [`los`] over [`los_args`]`(cards, items)`.
pub fn los_on(cards: &[&Made], items: &str) -> Output {
    los(&los_args(cards, items))
}

/// Stdout's lines.
pub fn out_lines(o: &Output) -> Vec<String> {
    out(o).lines().map(str::to_owned).collect()
}

/// Stderr's lines.
pub fn err_lines(o: &Output) -> Vec<String> {
    err(o).lines().map(str::to_owned).collect()
}

/// The UTC date of a unix time, as YYYY-MM-DD (civil-from-days).
pub fn utc_date(t: i64) -> String {
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// The display ids `mr decode <m> --network testnet` prints, in shape
/// order (TRACE's `<idN0>`, `<idN1>`, …): each line `shape <k> (id <id>)`.
pub fn ids(m: &Made) -> Vec<String> {
    let mut a = vec!["decode".to_owned()];
    a.extend(m.strings.iter().cloned());
    a.extend(s(&["--network", "testnet"]));
    let o = mr(&a);
    assert_eq!(o.status.code(), Some(0), "decode:\n{}", all(&o));
    let mut v = Vec::new();
    for l in out(&o).lines() {
        let l = l.trim_start();
        if let Some(rest) = l.strip_prefix("shape ") {
            if let Some(at) = rest.find("(id ") {
                let id = &rest[at + 4..at + 12];
                if !v.contains(&id.to_owned()) {
                    v.push(id.to_owned());
                }
            }
        }
    }
    assert!(!v.is_empty(), "no display id in decode's output");
    v
}

/// Seed A's seat-`i` seed. TRACE: "seed A is `root_fixtures::own_seed('A',
/// i, "")` for its seat i", and "a collision fails the fixture: the build
/// then changes `own_seed`'s label for that seed, never a row". Measured
/// for the J3 plan: child 24/0 of `own_seed('A', 0, "")` has letter E, a
/// collision (HS's hot parent), so seed A is built as `own_seed` builds a
/// seed (sha256 of its label, the first four bits the letter's) from the
/// label "root_fixtures own seed A @<i> (fold J slice J3, 0)": child 24/0
/// of seat 0's then has letter M (plan §3.1, decision D6).
pub fn seed_a(i: usize) -> Seed {
    use bitcoin::hashes::{Hash, sha256};
    let mut e = sha256::Hash::hash(
        format!("root_fixtures own seed A @{i} (fold J slice J3, 0)").as_bytes(),
    )
    .to_byte_array();
    e[0] &= 0x0f;
    Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e, "").expect("seed A")
}

/// Seed A's seat-`i` words (TRACE `<seed A's words>`; the H-N row's seed
/// A, which fills no seat, is seat 0's: plan decision D6).
pub fn awords(i: usize) -> String {
    seed_a(i).words_text().to_string()
}

/// TRACE `A1` for seat `i`: seed A's first word.
pub fn aword1(i: usize) -> String {
    seed_a(i).word1().to_owned()
}

/// TRACE `A<i>r<r>`: seed A's record at seat `i`'s path at round `r`.
pub fn arec(i: u8, r: u32) -> String {
    crate::fj1_common::record_at(&seed_a(usize::from(i)), i, r)
}

/// `@<i>=A<i>r<r>`, as a `--keys` value.
pub fn akey(i: u8, r: u32) -> String {
    format!("@{i}={}", arec(i, r))
}

/// TRACE's `<XA>`: the letter of child 24/0 of seed A (seat 0's, decision
/// D6), with the fixture's assertions: X0, Y0 and `<XA>` are not A, and
/// `<XA>` is none of B, D, E, X0 and Y0.
pub fn xa() -> char {
    let (x0, _x1, y0) = crate::fj1_common::hot_children();
    let xa = crate::fj1_common::child(&seed_a(0), 0);
    let l = |x: &Seed| (b'A' + x.letter()) as char;
    assert_ne!(l(&x0), 'A', "X0 is A");
    assert_ne!(l(&y0), 'A', "Y0 is A");
    assert_ne!(l(&xa), 'A', "<XA> is A");
    for o in ['B', 'D', 'E', l(&x0), l(&y0)] {
        assert_ne!(l(&xa), o, "<XA> collides with {o}");
    }
    l(&xa)
}

/// The letter of a seed, as a capital.
pub fn letter_of(x: &Seed) -> char {
    (b'A' + x.letter()) as char
}

/// TRACE's X0, X1 and Y0 (the hot children's letters).
pub fn hot_letters() -> (char, char, char) {
    let (x0, x1, y0) = crate::fj1_common::hot_children();
    (letter_of(&x0), letter_of(&x1), letter_of(&y0))
}

/// The roles RV, NS and OM share (N's).
pub const N3_ROLES: [&str; 3] = ["alice=creator:B", "bob=heir:C", "carol=cosigner:F"];

/// The roles NA and OD share.
pub const N2_ROLES: [&str; 2] = ["alice=creator:B", "bob=heir:C"];

/// A three-seat fixture over `blocks` (`--seat-map B,C,F`, records B0r0,
/// C1r0, F2r0, N's roles, `--hot-cold-seed`).
fn three_seats(blocks: &[&str]) -> Vec<String> {
    let mut a = s(&["--shapes", &shapes(blocks), "--seat-map", "B,C,F", "--keys"]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&N3_ROLES));
    a.push("--hot-cold-seed".to_owned());
    a
}

/// A two-seat fixture over `blocks` (`--seat-map B,C`, records B0r0, C1r0,
/// roles alice creator B and bob heir C).
fn two_seats(blocks: &[&str]) -> Vec<String> {
    let mut a = s(&["--shapes", &shapes(blocks), "--seat-map", "B,C", "--keys"]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    a
}

/// RV's two blocks (review r4 I-1).
pub const RV_BLOCKS: [&str; 2] = [
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(999000))))\nslots none\ndelta-blocks 52560",
    "template wsh(or_d(multi(2,@0,@2),and_v(v:pkh(@1),after(999000))))\nslots none\ndelta-blocks 52560",
];

/// RV's command's arguments.
pub fn rv_args() -> Vec<String> {
    three_seats(&RV_BLOCKS)
}

/// Fixture RV (review r4 I-1; J3 plan must-decide
/// `mr-fold-j3-r4-renumbered-shape-mapping`): shape 1 stores the card's
/// `multi(2,@0,@2) … pkh(@1)` as `multi(2,@0,@1) … pkh(@2)`. Asserts that
/// `mr member <RV> --shape 1` prints "member @1 = card @2" and "member @2 =
/// card @1".
pub fn rv() -> Made {
    let m = create(&rv_args());
    let mut a = vec!["member".to_owned()];
    a.extend(m.strings.iter().cloned());
    a.extend(s(&[
        "--network",
        "testnet",
        "--shape",
        "1",
        "--epoch",
        "0",
        "--slot",
        "0",
        "--for-spend",
        "--seeds",
    ]));
    a.push(crate::fj1_common::words('B', 0));
    a.push("--keys".to_owned());
    a.push(m.plate(1));
    a.push(m.plate(2));
    a.extend(tip_args("testnet"));
    let o = mr(&a);
    assert_eq!(o.status.code(), Some(0), "RV's member run:\n{}", all(&o));
    let t = all(&o);
    for l in ["member @1 = card @2", "member @2 = card @1"] {
        assert!(
            t.lines().any(|x| x.trim() == l),
            "RV: no line {l:?} in:\n{t}"
        );
    }
    m
}

/// NA's two blocks (J3-OPEN Q3's sweep-order rows): member (0, 0)'s lock is
/// height H + 1000.
pub const NA_BLOCKS: [&str; 2] = [
    "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1001000))))\nslots none\ndelta-blocks 52560",
    "template wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))\nslots none",
];

/// Fixture NA.
pub fn na() -> Made {
    create(&two_seats(&NA_BLOCKS))
}

/// NS's two blocks: N's two blocks in the other order.
pub const NS_BLOCKS: [&str; 2] = [
    "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
    "wsh(multi(2,@0,@1,@2))",
];

/// Fixture NS.
pub fn ns() -> Made {
    create(&three_seats(&NS_BLOCKS))
}

/// OD's one block (review r1 I-5; J3-OPEN-R1 Q4, option A).
pub const OD_BLOCK: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(999000))))\nslots none\ndelta-blocks 52560";

/// The `create` line OD and OM print for the C path's opening.
pub const OD_C_LINE: &str =
    "slot 0: the @1 path is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560)";

/// Fixture OD: e_0 = 1. Asserts that `create` prints [`OD_C_LINE`].
pub fn od() -> Made {
    let m = create(&two_seats(&[OD_BLOCK]));
    assert!(
        m.lines().iter().any(|l| l.trim() == OD_C_LINE),
        "OD: no line {OD_C_LINE:?} in:\n{}",
        m.stdout
    );
    m
}

/// OM's shape 1 block (J3-OPEN-R3 Q1, option B).
pub const OM_BLOCK_1: &str = "template wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),after(999000))))\nslots none\ndelta-blocks 52560";

/// The `create` line OM prints for shape 1's F path.
pub const OM_F_LINE: &str =
    "slot 0: the @2 path is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560)";

/// Fixture OM. Asserts that `create` prints [`OD_C_LINE`] after its line
/// starting "shape 0" and [`OM_F_LINE`] after its line starting "shape 1".
pub fn om() -> Made {
    let m = create(&three_seats(&[OD_BLOCK, OM_BLOCK_1]));
    let ls: Vec<String> = m.lines().iter().map(|l| l.trim().to_owned()).collect();
    let at = |p: &str| {
        ls.iter()
            .position(|l| l.starts_with(p))
            .unwrap_or_else(|| panic!("OM: no line starting {p:?} in:\n{}", m.stdout))
    };
    let s0 = at("shape 0");
    let s1 = at("shape 1");
    let c = ls
        .iter()
        .position(|l| l == OD_C_LINE)
        .expect("OM: the C path's line");
    let f = ls
        .iter()
        .position(|l| l == OM_F_LINE)
        .expect("OM: the F path's line");
    assert!(
        s0 < c && s1 < f && c < s1,
        "OM's opening lines out of place:\n{}",
        m.stdout
    );
    m
}

/// Fixture AY (J1's, `fj1_succ_overlap_with_new_seats_refused`):
/// `--addendum-to N --no-other-addenda` over `wsh(multi(2,@1,@3))`, @3 seed
/// K, roles as A with K for G.
pub fn ay(n: &Made) -> Made {
    let mut v = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@3))"]),
        "--word1",
        &format!("@3={}", crate::fj1_common::word1('K', 3)),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('K', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B,K",
        "bob=heir:C",
        "carol=cosigner:F",
        "dan=cosigner:K",
    ]));
    create(&v)
}

// ---- section M: `member --for-spend` in card seats, the cross-verb audit ----

/// `mr member <RV's strings> --network testnet --shape 1 --epoch 0 --slot 0
/// --for-spend [--compromised] --seeds "<seeds>" --keys <plates> --height H
/// --time T`, as the rows write it (each plate one argument); the output,
/// unchecked. Rows `fj3_member_renumbered_shape_paths`,
/// `fj3_member_renumbered_recipe_lines`.
pub fn m_rv_spend(rv: &Made, compromised: bool, seeds: &str, plates: &[String]) -> Output {
    let mut a = vec!["member".to_owned()];
    a.extend(rv.strings.iter().cloned());
    a.extend(s(&[
        "--network",
        "testnet",
        "--shape",
        "1",
        "--epoch",
        "0",
        "--slot",
        "0",
        "--for-spend",
    ]));
    if compromised {
        a.push("--compromised".to_owned());
    }
    a.push("--seeds".to_owned());
    a.push(seeds.to_owned());
    a.push("--keys".to_owned());
    a.extend(plates.iter().cloned());
    a.extend(tip_args("testnet"));
    mr(&a)
}

/// `mr <verb> <m's strings> --network testnet --shape 1 --epoch 1 --slot 0
/// [--index 0] --seeds "<seed B's words>" --keys <m's @1 plate> <m's @2
/// plate> <alice's seat checks> --height H --time T` (`--index 0` for
/// `address`): Alice's run of her own kit at RV's or SK's first receivable
/// member; the output, unchecked. Rows `fj3_member_renumbered_cost_lines`,
/// `fj3_member_renumbered_single_key_line`,
/// `fj3_address_renumbered_single_key_line`.
pub fn m_alice_run(verb: &str, m: &Made) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(m.strings.iter().cloned());
    a.extend(s(&[
        "--network",
        "testnet",
        "--shape",
        "1",
        "--epoch",
        "1",
        "--slot",
        "0",
    ]));
    if verb == "address" {
        a.extend(s(&["--index", "0"]));
    }
    a.push("--seeds".to_owned());
    a.push(crate::fj1_common::words('B', 0));
    a.push("--keys".to_owned());
    a.push(m.plate(1));
    a.push(m.plate(2));
    a.extend(m.seat_check_args("alice"));
    a.extend(tip_args("testnet"));
    mr(&a)
}

/// SK's shape 1 block (the cross-verb audit): card seat @2 (F) alone spends
/// now, and is the shape's own `@0`.
pub const M_SK_BLOCK_1: &str =
    "template wsh(or_d(pk(@2),and_v(v:pkh(@0),after(999000))))\nslots none\ndelta-blocks 52560";

/// Fixture SK (the cross-verb audit, FOLLOWUPS
/// `mr-fold-j3-cross-verb-local-seat-audit`): RV's command with RV's shape
/// 0 and [`M_SK_BLOCK_1`] as shape 1 (shape 1's own `@0` is card seat @2,
/// its `@1` card seat @0). Asserts that `create` names shape 1's lone F
/// path by its card seat ("shape 1:   the @2 path: …", `create`'s cost
/// line). Rows `fj3_member_renumbered_single_key_line`,
/// `fj3_address_renumbered_single_key_line`.
pub fn m_sk() -> Made {
    let m = create(&three_seats(&[RV_BLOCKS[0], M_SK_BLOCK_1]));
    assert!(
        m.lines()
            .iter()
            .any(|l| l.starts_with("shape 1:   the @2 path: ")),
        "SK: no shape 1 line for the @2 path in:\n{}",
        m.stdout
    );
    m
}

/// RV's shape 1 template (review r4 I-1), whose own `@0, @1, @2` are card
/// seats @0, @2, @1.
pub const M_RV_SHAPE_1: &str = "wsh(or_d(multi(2,@0,@2),and_v(v:pkh(@1),after(999000))))";

/// Fixture RVR (the cross-verb audit): RV's command with RV's shape 0 and,
/// as shape 1, [`M_RV_SHAPE_1`] over the slot table `rows` (one rows file,
/// slot 0 then slot 1), the block's `extra` lines (each ended by a newline)
/// and `delta-blocks 52560`, then `flags` (create's consents). Rows
/// `fj3_member_renumbered_guard_texts`, `fj3_address_renumbered_guard_texts`,
/// `fj3_member_renumbered_member_lines`,
/// `fj3_address_renumbered_member_lines`, `fj3_decode_renumbered_shape_lines`,
/// `fj3_current_renumbered_lines`.
pub fn m_rvr(rows: &str, extra: &str, flags: &[&str]) -> Made {
    let f = crate::root_fixtures::write_shapes_file(&format!("{rows}\n"));
    let b1 = format!("template {M_RV_SHAPE_1}\nslots {f}\n{extra}delta-blocks 52560");
    let mut a = three_seats(&[RV_BLOCKS[0], &b1]);
    a.extend(s(flags));
    create(&a)
}

/// Fixture OL (the cross-verb audit): RV's command with RV's shape 0 and,
/// as shape 1, `wsh(or_d(multi(2,@0,@2),and_v(v:pkh(@1),older(52560))))`,
/// `slots none` (C's path a relative lock). Rows
/// `fj3_member_renumbered_member_lines`, `fj3_decode_renumbered_shape_lines`,
/// `fj3_current_renumbered_lines`.
pub fn m_ol() -> Made {
    create(&three_seats(&[
        RV_BLOCKS[0],
        "template wsh(or_d(multi(2,@0,@2),and_v(v:pkh(@1),older(52560))))\nslots none",
    ]))
}

/// `mr <verb> <m's strings> --network testnet <args> --seeds "<seed B's
/// words>" "<seed C's words>" "<seed F's words>" --height H --time T` (every
/// seat a seed); the output, unchecked. Rows
/// `fj3_member_renumbered_guard_texts`, `fj3_address_renumbered_guard_texts`,
/// `fj3_member_renumbered_member_lines`,
/// `fj3_address_renumbered_member_lines`.
pub fn m_seeded(verb: &str, m: &Made, args: &[&str]) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(m.strings.iter().cloned());
    a.extend(s(&["--network", "testnet"]));
    a.extend(s(args));
    a.push("--seeds".to_owned());
    a.push(crate::fj1_common::words('B', 0));
    a.push(crate::fj1_common::words('C', 1));
    a.push(crate::fj1_common::words('F', 2));
    a.extend(tip_args("testnet"));
    mr(&a)
}

/// `mr <verb> <m's strings> --network testnet <args>`, with the tip unless
/// `verb` is `decode` (which takes none); the output, unchecked. Rows
/// `fj3_decode_renumbered_shape_lines`, `fj3_decode_addendum_seat_lines`,
/// `fj3_current_renumbered_lines`.
pub fn m_plain(verb: &str, m: &Made, args: &[&str]) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(m.strings.iter().cloned());
    a.extend(s(&["--network", "testnet"]));
    a.extend(s(args));
    if verb != "decode" {
        a.extend(tip_args("testnet"));
    }
    mr(&a)
}

/// Fixture ADD0 (J3 plan review r1 M I-1): an addendum of N whose shape 0,
/// `wsh(or_d(multi(2,@0,@3),and_v(v:pkh(@2),after(999000))))` (stored
/// `multi(2,@0,@1)…pkh(@2)`, mapping [0, 3, 2]), has the slot table `off
/// keep` and `delta-blocks 52560`: A's command otherwise (`--word1 @3=<G>`,
/// `--keys` B0r0 F2r0 G3r0, A's roles), with `--reorder-slot
/// --lockup-slot`. Row `fj3_create_addendum_shape0_lines`.
pub fn m_add0_rows(n: &Made) -> Made {
    let f = crate::root_fixtures::write_shapes_file("off keep\n");
    let b0 = format!(
        "template wsh(or_d(multi(2,@0,@3),and_v(v:pkh(@2),after(999000))))\nslots {f}\ndelta-blocks 52560"
    );
    let mut a = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &crate::fj1_common::shapes(&[&b0]),
        "--word1",
        &format!("@3={}", crate::fj1_common::word1('G', 3)),
        "--keys",
    ]);
    a.extend([
        crate::fj1_common::key('B', 0, 0),
        crate::fj1_common::key('F', 2, 0),
        crate::fj1_common::key('G', 3, 0),
    ]);
    a.extend(crate::fj1_common::roles(&crate::fj1_common::A_ROLES));
    a.extend(s(&["--reorder-slot", "--lockup-slot"]));
    create(&a)
}

// ---- section V's helpers (plan step 1, section V) --------------------------

/// Rows `fj3_refuse_*`, `fj3_held_*`, `fj3_flag_*` (section V): asserts `o`
/// exited `code`, its stderr has the line "mr: <text>", and nothing is on
/// stdout (no triage line, no card digest).
#[track_caller]
pub fn v_refused(o: &Output, code: i32, text: &str) {
    crate::fj1_common::exit(o, code);
    crate::fj1_common::has_line(&err(o), &format!("mr: {text}"));
    assert!(out(o).is_empty(), "stdout is not empty:\n{}", all(o));
}

/// Rows `fj3_refuse_remedies_run` and `fj3_held_takes_item` (section V):
/// the text of every backtick pair of `line`, in order.
pub fn v_spans(line: &str) -> Vec<String> {
    crate::seeds_stdin::old_form(line)
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Rows `fj3_retired_seat_warning`, `fj3_retired_hot_no_line` (section V):
/// stderr's lines that hold "is retired".
pub fn v_retired_lines(o: &Output) -> Vec<String> {
    err_lines(o)
        .into_iter()
        .filter(|l| l.contains("is retired"))
        .collect()
}

/// Row `fj3_retired_seat_warning` (section V): RD, J1's room successor of
/// N that drops seat @2 (`fj1_succ_room_dropped_top_seat`'s command: R's
/// with N's block 1 alone, no F key and no carol role).
pub fn v_rd(n: &Made) -> Made {
    let mut v = crate::fj1_common::with_shapes(
        crate::fj1_common::r_args(n, &[]),
        &[crate::fj1_common::N_BLOCKS[1]],
    );
    v.retain(|x| *x != key('F', 2, 1) && x != "carol=cosigner:F");
    let at = v.iter().rposition(|x| x == "--role").expect("roles");
    v.remove(at);
    create(&v)
}

// ---- section O's helpers (plan step 1, section O) --------------------------

/// Fixture NB (row `fj3_verdict_opening_forms`, section O): NA's command
/// over NA's first block alone (member (0, 0)'s C path opens at height H +
/// 1000).
pub fn o_nb() -> Made {
    create(&two_seats(&[NA_BLOCKS[0]]))
}

/// The block of fixtures BO and NAB (row `fj3_verdict_opening_forms`,
/// section O): C's path has an absolute lock at H + 1000 and a relative
/// lock of 52560 blocks.
pub const O_BOTH_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1001000),older(52560)))))\nslots none\ndelta-blocks 52560";

/// Fixture BO (row `fj3_verdict_opening_forms`, section O): NA's command
/// over [`O_BOTH_BLOCK`] alone.
pub fn o_bo() -> Made {
    create(&two_seats(&[O_BOTH_BLOCK]))
}

/// Fixture NAB (row `fj3_verdict_opening_forms`, section O): NA's command
/// over [`O_BOTH_BLOCK`] (shape 0) and NA's second block (shape 1).
pub fn o_nab() -> Made {
    create(&two_seats(&[O_BOTH_BLOCK, NA_BLOCKS[1]]))
}

/// The block of fixture NT (row `fj3_verdict_opening_forms`, section O):
/// C's path opens at time 1,950,000,000.
pub const O_TIME_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))\nslots none\ndelta-seconds 31536000";

/// Fixture NT (row `fj3_verdict_opening_forms`, section O): NA's command
/// over [`O_TIME_BLOCK`] alone, with `--accept-set-end` (its time delta
/// ends before the tip plus the horizon).
pub fn o_nt() -> Made {
    let mut a = two_seats(&[O_TIME_BLOCK]);
    a.push("--accept-set-end".to_owned());
    create(&a)
}

/// The block of fixture NR (row `fj3_verdict_opening_forms`, section O):
/// C's path has a relative time lock of 675 units of 512 s (4 days).
pub const O_RELT_BLOCK: &str =
    "template wsh(or_d(pk(@0),and_v(v:pk(@1),older(4194979))))\nslots none";

/// Fixture NR (row `fj3_verdict_opening_forms`, section O): NA's command
/// over [`O_RELT_BLOCK`] alone, with `--role carol=cosigner:C` in place of
/// `--role bob=heir:C` (an heir's path never spends today).
pub fn o_nr() -> Made {
    let mut a = two_seats(&[O_RELT_BLOCK]);
    let at = a
        .iter()
        .position(|x| x == "bob=heir:C")
        .expect("NA's heir role");
    a[at] = "carol=cosigner:C".to_owned();
    create(&a)
}

/// Rows of section O (`fj3_verdict_*`, `fj3_out_*`): the one stdout line
/// of `o` starting with `prefix` (asserts exactly one).
pub fn o_line(o: &Output, prefix: &str) -> String {
    let v: Vec<String> = out_lines(o)
        .into_iter()
        .filter(|l| l.starts_with(prefix))
        .collect();
    assert_eq!(v.len(), 1, "one line starting {prefix:?} in:\n{}", out(o));
    v[0].clone()
}

/// Rows of section O: asserts no stdout line of `o` starts with any of
/// `prefixes`.
pub fn o_none(o: &Output, prefixes: &[&str]) {
    for p in prefixes {
        assert!(
            !out_lines(o).iter().any(|l| l.starts_with(p)),
            "a line starts {p:?} in:\n{}",
            out(o)
        );
    }
}

/// Rows of section O: the stdout line of `o` right after the line `line`.
pub fn o_after(o: &Output, line: &str) -> String {
    crate::fj1_common::line_after(&out(o), line)
}

/// Rows `fj3_out_o_order`, `fj3_verdict_at39_no_opening` (section O):
/// asserts the first stdout lines of `o` starting with each of `prefixes`
/// exist and stand in that order.
pub fn o_order(o: &Output, prefixes: &[&str]) {
    let ls = out_lines(o);
    let mut last = 0;
    for p in prefixes {
        let at = ls
            .iter()
            .position(|l| l.starts_with(p))
            .unwrap_or_else(|| panic!("no line starting {p:?} in:\n{}", out(o)));
        assert!(at >= last, "{p:?} is out of order in:\n{}", out(o));
        last = at;
    }
}

/// Rows `fj3_out_at49_at50_at51`, `fj3_out_list_joins`, `fj3_out_o_order`,
/// `fj3_out_plain_and_destroyed_words` (section O): AT51's text after "Was anything else stored with <what>? ".
pub const O_AT51_TAIL: &str = "Name it too: plain if it is missing or may have been taken, with `--destroyed` if you know it was destroyed: `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card`, `journal`. Anything you do not name is assumed safe";

/// Rows `fj3_out_at49_at50_at51`, `fj3_out_o_order` (section O): AT49's
/// text.
pub const O_AT49: &str = "Everything stored with a stolen item is suspect: name too, plain, every plate or signer that was at the same place. Never load a replacement seed on a signer that was there: set it aside, powered off, for inspection";

/// Rows `fj3_out_at42_forms`, `fj3_out_at42_item_kinds` (section O): AT42's
/// `signer@<i>` form for letter `l`, after "If you are certain no
/// one has the signer holding <l>: ".
pub fn o_signer_form(l: char) -> String {
    format!(
        "restore a new signer from {l}'s ms1 plate, or, if a root made {l} (your kit notes' line \"root <n>: … it has grown letters …\" or \"root <n> made letters …\" lists {l}), from the root plate on the offline computer: see `mr procedure restoring-from-the-root-plate`"
    )
}

// ---- section G's helpers (plan step 1, section G) --------------------------

/// Rows of section G (`fj3_destroyed_*`, `fj3_carriers_*`, `fj3_at50_*`,
/// `fj3_at46_*`, `fj3_hot_*`, `fj3_held_hot_seat_not_parent`,
/// `fj3_addendum_alone_gone_seat`): asserts `o` exited 0 and that stdout
/// has each line of `want`, exactly, in that order (each after the line
/// before it; other lines may come between).
pub fn g_in_order(o: &Output, want: &[&str]) {
    crate::fj1_common::exit(o, 0);
    let ls = out_lines(o);
    let mut at = 0usize;
    for w in want {
        match ls[at..].iter().position(|l| l == w) {
            Some(p) => at += p + 1,
            None => panic!("no line {w:?} after line {at} in:\n{}", ls.join("\n")),
        }
    }
}

/// Rows of section G: how many stdout lines of `o` are exactly `line`.
pub fn g_count(o: &Output, line: &str) -> usize {
    out_lines(o).iter().filter(|l| *l == line).count()
}

/// Rows of section G: asserts no stdout line of `o` starts with `prefix`.
pub fn g_no_line_starting(o: &Output, prefix: &str) {
    let ls = out_lines(o);
    assert!(
        !ls.iter().any(|l| l.starts_with(prefix)),
        "a line starts with {prefix:?} in:\n{}",
        ls.join("\n")
    );
}

/// Rows of section G (run what you print): asserts `o` exited 0 and
/// returns its one stdout line that starts with `prefix`.
pub fn g_line(o: &Output, prefix: &str) -> String {
    crate::fj1_common::exit(o, 0);
    let ls: Vec<String> = out_lines(o)
        .into_iter()
        .filter(|l| l.starts_with(prefix))
        .collect();
    assert_eq!(ls.len(), 1, "one line starting {prefix:?} in:\n{}", out(o));
    ls[0].clone()
}

/// Rows of section G (run what you print): the text of every backtick pair
/// of `line`, in order.
pub fn g_spans(line: &str) -> Vec<String> {
    line.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Rows of section G (run what you print): the words of the backtick pair
/// of `line` at `index` among those whose text starts with `prefix`,
/// split by `fj1_common::shell_words`.
pub fn g_words_of(line: &str, prefix: &str, index: usize) -> Vec<String> {
    let v: Vec<String> = g_spans(line)
        .into_iter()
        .filter(|x| x.starts_with(prefix))
        .collect();
    assert!(
        index < v.len(),
        "no backtick pair {index} starting {prefix:?} in {line:?}"
    );
    crate::fj1_common::shell_words(&v[index])
}

/// Rows of section G (run what you print): `args` with the run of words
/// `old` (it occurs exactly once) replaced by `new`.
pub fn g_replace(args: &[String], old: &[String], new: &[String]) -> Vec<String> {
    let at: Vec<usize> = (0..=args.len().saturating_sub(old.len()))
        .filter(|&i| args[i..].starts_with(old))
        .collect();
    assert_eq!(at.len(), 1, "{old:?} once in {args:?}");
    let mut v = args[..at[0]].to_vec();
    v.extend(new.iter().cloned());
    v.extend(args[at[0] + old.len()..].iter().cloned());
    v
}

/// Fixture GT's three blocks (rows `fj3_destroyed_at43_time_forms`): the C
/// path frozen until a time (shape 0), after a relative time lock of 60,750
/// units, 360 days (shape 1), and frozen until a height, then a relative
/// lock in blocks (shape 2).
pub const G_GT_BLOCKS: [&str; 3] = [
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))\nslots none\ndelta-seconds 31536000",
    "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4255054))))",
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1001000),older(52560)))))\nslots none\ndelta-blocks 52560",
];

/// Fixture GT (row `fj3_destroyed_at43_time_forms`): `mr create --network
/// testnet --shapes GT.shapes --seat-map B,C --keys @0=B0r0 @1=C1r0 --role
/// alice=creator:B --role bob=heir:C --accept-set-end
/// --no-other-cards-on-these-paths` with the tip, `GT.shapes`
/// [`G_GT_BLOCKS`] (`--accept-set-end`: shape 0's time delta ends before
/// the tip plus the horizon). Asserts that `create` prints "slot 0: the @1
/// path opens at time 1,950,000,000 (≈ 2031-10-17)".
pub fn g_gt() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&G_GT_BLOCKS),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    a.push("--accept-set-end".to_owned());
    let m = create(&a);
    let want = "slot 0: the @1 path opens at time 1,950,000,000 (≈ 2031-10-17)";
    assert!(
        m.lines().iter().any(|l| l.trim() == want),
        "GT: no line {want:?} in:\n{}",
        m.stdout
    );
    m
}
/// Fixture GW's four blocks (row `fj3_destroyed_at43_path_words`): an
/// `and` of two keys or F after a relative lock (shape 0), a `thresh` of
/// three keys (shape 1), a key and a `multi` (shape 2), and a `thresh` of
/// two keys and a relative lock (shape 3).
pub const G_GW_BLOCKS: [&str; 4] = [
    "wsh(or_i(and_v(v:pk(@0),pk(@1)),and_v(v:pkh(@2),older(52560))))",
    "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))",
    "wsh(and_v(v:pk(@0),multi(1,@1,@2)))",
    "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(52560)))",
];

/// Fixture GW (row `fj3_destroyed_at43_path_words`): `mr create --network
/// testnet --shapes GW.shapes --seat-map B,C,F --keys @0=B0r0 @1=C1r0
/// @2=F2r0 --role alice=creator:B --role bob=heir:C --role
/// carol=cosigner:F --no-other-cards-on-these-paths` with the tip,
/// `GW.shapes` [`G_GW_BLOCKS`].
pub fn g_gw() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&G_GW_BLOCKS),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&N3_ROLES));
    create(&a)
}

/// Fixture HB (J3 plan review r1 OG I-1): the hot seat @0 below its parent
/// B's seat @2: `--seat-map hot,D,B --hot @0 --hot-child B:24
/// --first-hot-child B`, one shape
/// `wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))`, HN's
/// roles. Row `fj3_at50_hot_seat_below_parent`.
pub fn g_hb() -> Made {
    let mut v = s(&[
        "--shapes",
        &crate::fj1_common::shapes(&[
            "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))",
        ]),
        "--seat-map",
        "hot,D,B",
        "--hot-child",
        "B:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "B",
        "--seeds",
        &crate::fj1_common::words('B', 2),
        "--keys",
    ]);
    v.extend([
        crate::fj1_common::key('D', 1, 0),
        crate::fj1_common::key('B', 2, 0),
    ]);
    v.extend(crate::fj1_common::roles(&crate::fj1_common::HN_ROLES));
    create(&v)
}

// ---- section S's helpers (plan step 1, section S) --------------------------

/// Rows `fj3_at47_*`, `fj3_recipe_hot_command` (section S): whether `l` is
/// one of AT47's lines (spec §5f *AT47*, lines 1 to 10 with line 2a, and
/// the forms of *When no command can be printed*, AT17 and AT76): the
/// "nothing else" check after an AT47 block.
pub fn s_is_at47_line(l: &str) -> bool {
    const STARTS: [&str; 11] = [
        "next:",
        "this card has no path convention: its successor is a full move",
        "these letters leave out only what the cards given to this run name",
        "the hot seat's new parent seed, which fills no seat: ",
        "load each new seed's words on a clean signer",
        "then run this",
        "Or, to give seats ",
        "if a root made any seed of this set, add `--root-letters`",
        "no letter is free for ",
        "this chain fails a chain-wide check (above)",
        "two successors of card ",
    ];
    STARTS.iter().any(|s| l.starts_with(s))
        || (l.starts_with("seat @")
            && (l.contains(": fresh letter ")
                || l.contains(": export its key at ")
                || l.contains(" is the hot seat")))
        || (l.starts_with("card ") && l.contains(" is an addendum of set "))
        || (l.starts_with("card ")
            && l.contains(" replaced card ")
            && l.contains(", which is not given: "))
}

/// Rows `fj3_at47_*` (section S): AT47's block, the lines after stdout's
/// one "next:" line (asserted once) up to, not including, the first line
/// that is not one of AT47's ([`s_is_at47_line`]): the later items (AT48,
/// the older-epoch and "E and S" lines, AT49, AT50, AT51) end it.
pub fn s_after_next(o: &Output) -> Vec<String> {
    let ls = out_lines(o);
    let at: Vec<usize> = (0..ls.len()).filter(|&k| ls[k] == "next:").collect();
    assert_eq!(at.len(), 1, "one \"next:\" line in:\n{}", out(o));
    ls[at[0] + 1..]
        .iter()
        .take_while(|l| s_is_at47_line(l))
        .cloned()
        .collect()
}

/// Rows `fj3_at47_*` (section S): asserts AT47's block ([`s_after_next`])
/// is exactly `want`, in order: no AT47 line missing, none extra.
pub fn s_block_is(o: &Output, want: &[String]) {
    assert_eq!(s_after_next(o), want, "AT47's lines in:\n{}", out(o));
}

/// Rows `fj3_at47_*` (section S): the AT47 command line of `o`'s stdout
/// (the one line beginning "then run this"), asserted once.
pub fn s_command_line(o: &Output) -> String {
    let ls: Vec<String> = out_lines(o)
        .into_iter()
        .filter(|l| l.starts_with("then run this"))
        .collect();
    assert_eq!(ls.len(), 1, "one command line in:\n{}", out(o));
    ls[0].clone()
}

/// Rows `fj3_at47_*_runs`, `fj3_at47_room_successor` (section S): the
/// words of the command AT47 printed (its backtick pair opening "`mr
/// create --supersedes "), split by `fj1_common::shell_words`, without
/// "mr" (run what you print).
pub fn s_command(o: &Output) -> Vec<String> {
    crate::fj1_common::span_args(&s_command_line(o), "mr create --supersedes ")
}

/// Rows `fj3_at47_hk_runs`, `fj3_at47_hk_runs_retire_child` (section S):
/// `words` with the consecutive pair `pair` replaced by `with` (asserted
/// once).
pub fn s_swap_pair(words: &[String], pair: [&str; 2], with: &[String]) -> Vec<String> {
    let at: Vec<usize> = (0..words.len().saturating_sub(1))
        .filter(|&k| words[k] == pair[0] && words[k + 1] == pair[1])
        .collect();
    assert_eq!(at.len(), 1, "{pair:?} once in {words:?}");
    let mut v = words[..at[0]].to_vec();
    v.extend(with.iter().cloned());
    v.extend(words[at[0] + 2..].iter().cloned());
    v
}

/// Rows `fj3_at47_*_runs` (section S): a printed command's words with
/// each `@<i>=KEY` and `@<i>=WORD1` filled from `keys` and `word1s` (seat,
/// value), `<file>` by `file` and "…" by `rest`
/// (`fj2_common::fill_composed`).
pub fn s_fill(
    words: &[String],
    keys: &[(u8, String)],
    word1s: &[(u8, String)],
    file: &str,
    rest: &[String],
) -> Vec<String> {
    let k: std::collections::BTreeMap<u8, String> = keys.iter().cloned().collect();
    let w: std::collections::BTreeMap<u8, String> = word1s.iter().cloned().collect();
    crate::fj2_common::fill_composed(words, &k, &w, file, rest)
}

/// Rows `fj3_at47_*_runs` (section S): "…" as a row writes it: `pre` (the
/// row's `--seeds`/`--keys` values, as given), the `--role` values `rs`,
/// `--no-other-cards-on-these-paths`, `post` (e.g. `--hot-cold-seed`), then
/// the tip.
pub fn s_rest(pre: &[String], rs: &[&str], post: &[&str]) -> Vec<String> {
    let mut v = pre.to_vec();
    v.extend(crate::fj1_common::roles(rs));
    v.extend(crate::fj1_common::s(post));
    v.push("--no-other-cards-on-these-paths".to_owned());
    v.extend(tip_args("testnet"));
    v
}

/// Rows `fj3_at47_*_runs` (section S): runs a filled command (first word
/// "create") with `stdin` (`fj1_common::DEVICE` unless a root is read).
pub fn s_run(words: &[String], stdin: &str) -> Output {
    crate::fj2_common::run_words(words, stdin)
}

/// Row `fj3_at47_root_line_conditions` (section S): RN with three addenda
/// whose new seats @2 … @13 take letters C, E, F, G, H, I, J, K, L, M, N and
/// O, four per addendum (`fj1_common::grow_chain`), so that the cards given
/// leave only A and P free.
pub fn s_rn_chain(rn: &Made) -> Vec<Made> {
    let free = ['C', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O'];
    let groups: Vec<(usize, Vec<(char, u8)>)> = (0..3)
        .map(|g| {
            (
                4,
                (0..4)
                    .map(|k| (free[g * 4 + k], (2 + g * 4 + k) as u8))
                    .collect(),
            )
        })
        .collect();
    crate::fj1_common::grow_chain(
        rn,
        &["alice=creator:B,D,C,E,F,G,H,I,J,K,L,M,N,O", "bob=heir:D"],
        &groups,
    )
}

/// Row `fj3_at47_letters_short_new_parent` (section S): HS with three
/// addenda whose new seats @3 … @14 take every letter HS does not name
/// (`fj2_common::hs16_new_parent_args`' chain), so no letter is free.
pub fn s_hs_chain(hs: &Made) -> Vec<Made> {
    let y0 = crate::fj1_common::hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    let free: Vec<char> = (0..16u8)
        .filter(|l| !named.contains(l))
        .map(mr_codec::header::letter_char)
        .collect();
    assert_eq!(free.len(), 12, "HS names four letters");
    let rs_text = [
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
    crate::fj1_common::grow_chain(hs, &rs, &groups)
}

/// Rows `fj3_at47_*` (section S): AT47's line 5, literal (TRACE
/// `fj3_at47_text_carry_over`).
pub const S_LOAD_LIT: &str = "load each new seed's words on a clean signer (never one that was at the scene) that is new or empty, or whose own seed is backed up; `mr` never derives a cold seat's key from words";

/// Rows `fj3_at47_*` (section S): AT47's line 8 prefix with part 4,
/// literal (TRACE `fj3_at47_text_carry_over`).
pub const S_RUN_KEYS_LIT: &str = "then run this, KEY each seat's key exported as above and WORD1 its new seed's first word (a seed you hold may also go in `--seeds`): ";

/// Rows `fj3_at47_*` (section S): AT47's consent clause, literal, with its
/// leading space (TRACE `fj3_at47_text_carry_over`).
pub const S_CONSENT_LIT: &str = " (… stands for what the run needs beside these: `--height H --time T`, the tip; `--keys @i=KEY` for each seat that stays, its mk1 plate or its exported key (with `--room`, only its key exported at the new round's path); one `--role` for each person, as the re-mint sheet of your kit notes lists them, with each replaced seat's new letter in place of its old one; `--no-other-cards-on-these-paths`, or `--sibling CARD` for each other card on these origin paths; and every consent flag, such as `--hot-cold-seed`, that a card of this set was made with, as its kit notes list them. The successor checks its shapes at its own tip, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)";

/// Rows `fj3_at47_*` (section S): AT47's line 2a, literal (spec §5f
/// *AT47*, line 2a; J3-PLAN-OPEN Q7, C+).
pub const S_SIBLING_HINT_LIT: &str = "these letters leave out only what the cards given to this run name: if you have another mr1 card on these origin paths (one the command below takes as `--sibling`), run this again with each such mr1 card as `--sibling` before you make any seed; an md1 card names no letter: give it to the command below only";

/// Fixture SB (TRACE; J3-PLAN-OPEN Q7, C+): a first card of another set on
/// N's origin paths, letters A and K (`--seat-map A,K` over J1's template,
/// keys A0r0 and K1r0, role alice=creator:A,K), made with `--sibling N`.
pub fn sb(n: &Made) -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&[crate::root_fixtures::J1_TEMPLATE]),
        "--seat-map",
        "A,K",
        "--keys",
    ]);
    v.extend([key('A', 0, 0), key('K', 1, 0)]);
    v.extend(roles(&["alice=creator:A,K"]));
    v.extend(s(&["--sibling", &n.value()]));
    create(&v)
}

/// Row `fj3_at47_room_successor` (section S): AT47's room successor
/// `<file>` clause, literal, with its leading comma (TRACE).
pub const S_FILE_LIT: &str = ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats); a room successor takes every shape from <file>, and one left out is dropped";

/// Rows `fj3_at47_*` (section S): AT47's line 3 for seat `i` and letter
/// `l` whose BIP-39 words run `first` … `last` (AT16's one-letter form,
/// literal as TRACE writes it).
pub fn s_seat_line(i: u8, l: char, first: &str, last: &str) -> String {
    format!(
        "seat @{i}: fresh letter {l}: choose word 1 from {l}'s words ({first} … {last}), and dice or pills for the rest"
    )
}

/// Rows `fj3_at47_*` (section S): AT76 for seat `i`, letter `l`, at
/// `path` (literal as TRACE writes it).
pub fn s_export(i: u8, l: char, path: &str) -> String {
    format!("seat @{i} (letter {l}): export its key at {path}")
}

/// Rows `fj3_at47_hk_text`, `fj3_recipe_hot_command` (section S): the
/// H-K hot line on HN (TRACE `fj3_at47_hk_text`), `j` the live hot
/// entry's index.
pub fn s_hk_line_hn(j: u32) -> String {
    format!(
        "seat @2 is the hot seat: the successor takes the next hot child of B, above index {j}, the stolen child's, with seed B in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34') and `--hot-parent-passphrase yes|no`, and `--hot-parent-fp <fp>`, seed B's master fingerprint; give every card of another set that holds a child of B as `--sibling`: the new child must sit above that set's children too; `--retire-child B/24/I` below names one other child of B, I its index: give it once for each other child your kit notes list on the stolen device's line and on the line of each device or backup synced with it, and leave it out when they list none"
    )
}

// ---- section H's helpers (plan step 1, section H) --------------------------

/// Rows `fj3_at48_*`, `fj3_held_hot_seat`, `fj3_held_binds_by_seed`,
/// `fj3_compute_renumbered_shape` (section H): stdout's AT48 lines (spec
/// §5f *AT48*: each starts "you cannot sweep " or "you can sweep ").
pub fn h_at48_lines(o: &Output) -> Vec<String> {
    out_lines(o)
        .into_iter()
        .filter(|l| l.starts_with("you cannot sweep ") || l.starts_with("you can sweep "))
        .collect()
}

/// Rows of section H: the index of the stdout line that is exactly `line`
/// (it must occur once).
pub fn h_at(o: &Output, line: &str) -> usize {
    let ls = out_lines(o);
    let at: Vec<usize> = (0..ls.len()).filter(|&i| ls[i] == line).collect();
    assert_eq!(
        at.len(),
        1,
        "the line {line:?} occurs {} times in:\n{}",
        at.len(),
        out(o)
    );
    at[0]
}

/// Rows of section H: the index of the one stdout line that starts with
/// `prefix` (it must occur once).
pub fn h_at_prefix(o: &Output, prefix: &str) -> usize {
    let ls = out_lines(o);
    let at: Vec<usize> = (0..ls.len())
        .filter(|&i| ls[i].starts_with(prefix))
        .collect();
    assert_eq!(
        at.len(),
        1,
        "lines starting {prefix:?}: {} in:\n{}",
        at.len(),
        out(o)
    );
    at[0]
}

/// Rows of section H: how many stdout lines start with `prefix`.
pub fn h_count(o: &Output, prefix: &str) -> usize {
    out_lines(o)
        .iter()
        .filter(|l| l.starts_with(prefix))
        .count()
}

/// Rows of section H: asserts the stdout line indices `at` are ascending
/// (the lines print in that order).
pub fn h_in_order(o: &Output, at: &[usize]) {
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "lines out of order {at:?} in:\n{}",
        out(o)
    );
}

/// Rows of section H ("run what you print"): the `mr member` command
/// inside `line`'s one backtick pair, split by `fj1_common::shell_words`,
/// `mr` dropped, filled as the rows say: `E` and `S` the epoch `e` and slot
/// `s`, `H` the height `h`, `T` the tip's time T, `THEIR_SEEDS` the values
/// `seeds` (one argument each), `KIT_PLATES` the values `plates` (one
/// argument each; `None`: `--keys` and `KIT_PLATES` left out), and
/// `KIT_SEAT_CHECKS` left out (no row of section H gives one).
pub fn h_fill(
    line: &str,
    e: u64,
    s: usize,
    h: i64,
    seeds: &[String],
    plates: Option<&[String]>,
) -> Vec<String> {
    let spans = v_spans(line);
    assert_eq!(spans.len(), 1, "one backtick pair in {line:?}");
    let w = crate::fj1_common::shell_words(&spans[0]);
    assert_eq!(w.first().map(String::as_str), Some("mr"), "{line}");
    let mut a = Vec::new();
    for x in &w[1..] {
        match x.as_str() {
            "E" => a.push(e.to_string()),
            "S" => a.push(s.to_string()),
            "H" => a.push(h.to_string()),
            "T" => a.push(T.to_string()),
            "THEIR_SEEDS" => a.extend(seeds.iter().cloned()),
            "--keys" if plates.is_none() => {}
            "KIT_PLATES" => a.extend(plates.unwrap_or_default().iter().cloned()),
            "KIT_SEAT_CHECKS" => {}
            _ => a.push(x.clone()),
        }
    }
    a
}

/// Rows of section H: [`h_fill`]'s command run (`mr` with those
/// arguments); the output, unchecked.
pub fn h_run(
    line: &str,
    e: u64,
    s: usize,
    h: i64,
    seeds: &[String],
    plates: Option<&[String]>,
) -> Output {
    mr(&h_fill(line, e, s, h, seeds, plates))
}

/// Rows of section H: asserts some line of `o` (stdout or stderr), its
/// leading spaces dropped, is exactly `line` (`member --for-spend`'s path
/// list indents its lines).
pub fn h_has_trimmed(o: &Output, line: &str) {
    let t = all(o);
    assert!(
        t.lines().any(|l| l.trim_start() == line),
        "no line {line:?} in:\n{t}"
    );
}

/// Rows of section H: asserts some line of `o`, its leading spaces
/// dropped, starts with `prefix`.
pub fn h_has_trimmed_prefix(o: &Output, prefix: &str) {
    let t = all(o);
    assert!(
        t.lines().any(|l| l.trim_start().starts_with(prefix)),
        "no line starting {prefix:?} in:\n{t}"
    );
}

/// Rows of section H: asserts no line of `o`, its leading spaces dropped,
/// starts with `prefix`.
pub fn h_no_trimmed_prefix(o: &Output, prefix: &str) {
    let t = all(o);
    assert!(
        !t.lines().any(|l| l.trim_start().starts_with(prefix)),
        "a line starts {prefix:?} in:\n{t}"
    );
}

/// Rows of section H: the destination rule's first line on stderr, as a
/// `member --for-spend --compromised` run prints it, and no "migrate on
/// spend" line (review r3 I-4).
pub fn h_compromised_member_run(o: &Output) {
    crate::fj1_common::holds(
        &err(o),
        "destination (§7a): never a member of a compromised card",
    );
    h_no_trimmed_prefix(o, "migrate on spend");
}

/// Rows of section H: a plain `member --for-spend` run's "migrate on
/// spend" line, and no destination rule (review r3 I-4; J3-OPEN-R3 Q1,
/// option B).
pub fn h_plain_member_run(o: &Output) {
    h_has_trimmed_prefix(o, "migrate on spend");
    crate::fj1_common::lacks(&all(o), "destination (§7a)");
}

/// Rows `fj3_at48_time_and_both_forms` (section H): fixture TL's two
/// blocks: shape 0 C's path a relative time lock, `older(4211179)` (the
/// time flag and 16,875 units of 512 s: 100 days); shape 1 C's path a
/// height lock and a block lock, member (0, 0)'s lock height 1,001,000.
pub const H_TL_BLOCKS: [&str; 2] = [
    "wsh(or_d(pk(@0),and_v(v:pk(@1),older(4211179))))",
    "template wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1001000),older(52560)))))\nslots none\ndelta-blocks 52560",
];

/// Fixture TL (section H; row `fj3_at48_time_and_both_forms`):
/// `--seat-map B,C`, records B0r0 and C1r0, roles alice creator B and
/// bob heir C, over [`H_TL_BLOCKS`].
pub fn h_tl() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&H_TL_BLOCKS),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    create(&a)
}

/// Row `fj3_at48_chain_cards_order` (section H): card `m` as a printed
/// flag's value (TRACE: "printed as §5d prints a flag's value (one
/// double-quoted value when the card has several strings)").
pub fn h_value(m: &Made) -> String {
    match m.strings.as_slice() {
        [one] => one.clone(),
        v => format!("\"{}\"", v.join(" ")),
    }
}

// ---- section K's helpers (plan step 1, section K) --------------------------

/// The yearly move in the creator's kit of a card of `shapes` shapes (errata
/// E181), between AT72 and AT73.
pub fn k_yearly(shapes: usize) -> String {
    mr_codec::lost_text::yearly_move(crate::fj1_common::NET, shapes)
}

/// Rows `fj3_kit_*` and the guard row (section K): AT72 as §5f *Kit notes*
/// gives it.
pub fn k_at72() -> &'static str {
    "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card"
}

/// Rows `fj3_kit_*` and the guard row (section K): AT52 as §5f *Kit notes*
/// gives it, <creator> `creator` and <heir> `heir` (`None`: the second
/// sentence left out).
pub fn k_at52(creator: &str, heir: Option<&str>) -> String {
    let first = format!(
        "If any plate or signer of yours is lost or stolen, tell {creator} the same day, even if you rarely sign."
    );
    match heir {
        Some(h) => format!("{first} If you cannot reach {creator}, tell {h}"),
        None => first,
    }
}

/// Rows `fj3_kit_*` and the guard row (section K): AT73 as §5f *Kit notes*
/// gives it, <creator> `creator`.
pub fn k_at73(creator: &str) -> String {
    format!(
        "{creator}'s journal is kept with {creator}'s kit notes and a card copy. If something is lost or stolen, read its first page"
    )
}

/// Rows `fj3_kit_*` (section K): the block table's last line, which ends
/// every kit's notes before fold J slice J3.
pub const K_BLOCK_END: &str = "P: useless … zoo";

/// Rows `fj3_kit_*` (section K): the last `n` lines of kit `name`'s notes
/// in `made`'s stdout.
pub fn k_tail(made: &Made, name: &str, n: usize) -> Vec<String> {
    // W-14 stage 2: the refuges block sits between the block table and the
    // AT lines (`without_refuges`).
    let notes = crate::fj1_common::without_refuges(&made.notes(name));
    assert!(notes.len() >= n, "kit {name}: fewer than {n} notes");
    notes[notes.len() - n..].to_vec()
}

/// Rows `fj3_kit_*` (section K): `v` as owned strings.
pub fn k_lines(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// Rows `fj3_kit_at52_heir_list`, `fj3_kit_at52_no_heir`,
/// `fj3_kit_at52_creator_named`, `fj3_kit_at73_every_kit` and the guard
/// row (section K): N's command (`fj1_common::n_args`) with its three
/// `--role` values replaced by `rs`, given in that order, then `extra`.
pub fn k_n_roles_args(rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut v = crate::fj1_common::n_args(&[]);
    for r in crate::fj1_common::N_ROLES {
        let at = v.iter().position(|x| x == r).expect("an N role");
        v.drain(at - 1..=at);
    }
    let at = v
        .iter()
        .position(|x| x == "--hot-cold-seed")
        .expect("--hot-cold-seed");
    v.splice(at..at, roles(rs));
    v.extend(s(extra));
    v
}

/// Row `fj3_kit_at73_every_kit` and the guard row (section K): a role of
/// every kind of kit, on N's seats: the creator, a sealed heir (the
/// default card mode), a co-signer, a helper, an open heir and an
/// executor-mode heir whose executor is the helper ([`K_EVERY_MODES`]).
pub const K_EVERY_ROLES: [&str; 6] = [
    "alice=creator:B",
    "bob=heir:C",
    "carol=cosigner:F",
    "dave=helper",
    "erin=heir:C",
    "zed=heir:C",
];

/// Row `fj3_kit_at73_every_kit` and the guard row (section K): the card
/// modes of [`K_EVERY_ROLES`]'s erin and zed.
pub const K_EVERY_MODES: [&str; 4] = [
    "--heir-card",
    "erin=open",
    "--heir-card",
    "zed=executor:dave",
];

/// Row `fj3_kit_at73_every_kit` and the guard row (section K): N's
/// command with [`K_EVERY_ROLES`] and [`K_EVERY_MODES`].
pub fn k_every() -> Made {
    create(&k_n_roles_args(&K_EVERY_ROLES, &K_EVERY_MODES))
}

/// Row `fj3_kit_at72_later_card_room0` and the guard row (section K): S0,
/// J1's S command (`fj1_common::s_args`) on N0, a carry-over successor of
/// a card with no room.
pub fn k_s0(n0: &Made) -> Made {
    create(&crate::fj1_common::s_args(
        n0,
        &s(&["--no-other-addenda"]),
        "bob=heir:C",
        &[],
    ))
}

/// The guard row and the J1 and J2 guards (section K): whether `t`, a kit
/// note without its indent, is a J3 kit line in its form (§5f *Kit
/// notes*): AT72, AT52 or AT73.
pub fn k_j3_text(t: &str) -> bool {
    t == k_at72()
        || t.starts_with("If any plate or signer of yours is lost or stolen, tell ")
        || (t.contains("'s journal is kept with ")
            && t.ends_with(
                "'s kit notes and a card copy. If something is lost or stolen, read its first page",
            ))
}

/// The guard row and the J1 and J2 guards (section K): whether `line`, a
/// line of `create`'s or `upgrade`'s stdout, is a J3 kit line (a kit note,
/// four spaces in).
pub fn k_j3_kit_line(line: &str) -> bool {
    line.strip_prefix("    ")
        .is_some_and(|t| !t.starts_with(' ') && k_j3_text(t))
}

/// The guard row (section K): one kit of a golden kit-notes output.
#[derive(Debug, Clone)]
pub struct KKit {
    /// The kit's name.
    pub name: String,
    /// Its role as the output writes it ("co-signer" on stdout, "cosigner"
    /// in a kit vector).
    pub role: String,
    /// Its notes without the J3 lines that end them.
    pub notes: Vec<String>,
    /// The J3 lines that end its notes, in order.
    pub tail: Vec<String>,
}

/// Whether a kit note is the yearly move (errata E181), which stands among
/// J3's lines at the end of the creator's notes and is on no base.
fn k_is_yearly(note: &str) -> bool {
    note.trim_start().starts_with("Yearly: move your coins ")
}

/// The guard row (section K): `text` (a `create` or `upgrade` stdout, or a
/// golden file holding one) with the J3 lines that end each kit's notes
/// taken out, and its kits. A J3 line anywhere else stays in the text.
pub fn k_strip_text(text: &str) -> (String, Vec<KKit>) {
    let ls: Vec<&str> = text.split('\n').collect();
    let mut keep: Vec<&str> = Vec::new();
    let mut kits = Vec::new();
    let mut i = 0;
    while i < ls.len() {
        let l = ls[i];
        keep.push(l);
        i += 1;
        let head = l
            .strip_prefix("kit ")
            .and_then(|r| r.strip_suffix("):"))
            .and_then(|r| r.split_once(" ("));
        let Some((name, role)) = head else {
            continue;
        };
        while i < ls.len() && ls[i].starts_with("  ") && ls[i] != "  notes:" {
            keep.push(ls[i]);
            i += 1;
        }
        let mut notes = Vec::new();
        if i < ls.len() && ls[i] == "  notes:" {
            keep.push(ls[i]);
            i += 1;
            while i < ls.len() && ls[i].starts_with("    ") {
                notes.push(ls[i]);
                i += 1;
            }
        }
        let mut cut = notes.len();
        while cut > 0 && (k_j3_kit_line(notes[cut - 1]) || k_is_yearly(notes[cut - 1])) {
            cut -= 1;
        }
        keep.extend(&notes[..cut]);
        kits.push(KKit {
            name: name.to_owned(),
            role: role.to_owned(),
            notes: notes[..cut].iter().map(|x| x[4..].to_owned()).collect(),
            tail: notes[cut..]
                .iter()
                .filter(|x| !k_is_yearly(x))
                .map(|x| x[4..].to_owned())
                .collect(),
        });
    }
    (keep.join("\n"), kits)
}

/// The guard row (section K): a kit vector's JSON with the J3 lines that
/// end each kit's `notes` taken out (every `kits` array the JSON holds, at
/// any depth), written compactly, and its kits.
pub fn k_strip_vector(text: &str) -> (String, Vec<KKit>) {
    fn walk(v: &mut serde_json::Value, kits: &mut Vec<KKit>) {
        match v {
            serde_json::Value::Object(m) => {
                if let Some(serde_json::Value::Array(ks)) = m.get_mut("kits") {
                    for k in ks.iter_mut().filter(|k| k.get("notes").is_some()) {
                        let notes: Vec<String> = k["notes"]
                            .as_array()
                            .expect("notes")
                            .iter()
                            .map(|x| x.as_str().expect("a note").to_owned())
                            .collect();
                        let mut cut = notes.len();
                        while cut > 0
                            && (k_j3_text(&notes[cut - 1]) || k_is_yearly(&notes[cut - 1]))
                        {
                            cut -= 1;
                        }
                        k["notes"] = serde_json::json!(notes[..cut]);
                        kits.push(KKit {
                            name: k["name"].as_str().expect("name").to_owned(),
                            role: k["role"].as_str().expect("role").to_owned(),
                            notes: notes[..cut].to_vec(),
                            tail: notes[cut..]
                                .iter()
                                .filter(|x| !k_is_yearly(x))
                                .cloned()
                                .collect(),
                        });
                    }
                }
                for (key, x) in m.iter_mut() {
                    if key != "kits" {
                        walk(x, kits);
                    }
                }
            }
            serde_json::Value::Array(a) => {
                for x in a {
                    walk(x, kits);
                }
            }
            _ => {}
        }
    }
    let mut v: serde_json::Value = serde_json::from_str(text).expect("a kit vector");
    let mut kits = Vec::new();
    walk(&mut v, &mut kits);
    (serde_json::to_string(&v).expect("json"), kits)
}

/// The guard row (section K): SHA-256 of `text`, hex.
pub fn k_sha(text: &str) -> String {
    use bitcoin::hashes::{Hash, sha256};
    sha256::Hash::hash(text.as_bytes()).to_string()
}

/// The guard row (section K): `text` with this machine's build paths
/// written as `<TMP>` and `<DIR>`.
pub fn k_norm(text: &str) -> String {
    text.replace(env!("CARGO_TARGET_TMPDIR"), "<TMP>")
        .replace(env!("CARGO_MANIFEST_DIR"), "<DIR>")
}

/// The guard row (section K): the golden files whose text holds kit notes
/// (`create`'s stdout snapshots), relative to `crates/mr-cli/`.
pub const K_GOLDEN_FILES: [&str; 12] = [
    "tests/snapshots/gs__create_height31_out.txt",
    "tests/snapshots/m13a_fold_r5__3of5_create.txt",
    "tests/snapshots/m13a_fold_r5__block_table_seeds.txt",
    "tests/snapshots/m13a_fold_r5__decaying_create.txt",
    "tests/snapshots/m13a_fold_r5__nums_create.txt",
    "tests/snapshots/m13a_fold_r5__oh_create.txt",
    "tests/snapshots/m13a_fold_r5__oh_tr_create.txt",
    "tests/snapshots/m13a_fold_r5__older12_create.txt",
    "tests/snapshots/m13a_fold_r5__role_vault.txt",
    "tests/snapshots/m13a_fold_r5__stress_create.txt",
    "tests/snapshots/m13a_fold_r5__word1_abandon.txt",
    "tests/snapshots/pe__create_height8_out.txt",
];

/// The guard row (section K): the kit vectors (the files of `mr vectors`
/// whose cases carry kit notes), relative to `crates/mr-codec/tests/vectors/`.
pub const K_GOLDEN_VECTORS: [&str; 13] = [
    "m10a_c1_vec_creator_ABH.json",
    "m10a_c1_vec_creator_only_2of3.json",
    "m10a_c1_vec_partial_keyed.json",
    "m10a_c1_vec_same_seed_multi2_not_survivable.json",
    "m10a_hot_vec_no_cold_owner_key.json",
    "m10a_hot_vec_parent_own_letter.json",
    "m10a_kit_vec_card_length.json",
    "m10a_kit_vec_heir_older2400_passes.json",
    "m10a_kit_vec_hot_branch_after1300000.json",
    "m10a_kit_vec_or_i_older5000.json",
    "m10a_kit_vec_owner_heir_hot_every_seat.json",
    "m10a_kit_vec_r21i3_hot_kit.json",
    "m10a_kit_vec_roles_basic.json",
];

/// The guard row (section K): its `create` and `upgrade` runs, by name,
/// each a TRACE fixture's stdout (J1's, J2's and this section's), written
/// by [`k_norm`]; the fixtures run in parallel.
pub fn k_guard_runs() -> Vec<(&'static str, String)> {
    use crate::fj1_common as j1;
    use crate::fj2_common as j2;
    type Make = fn() -> Made;
    let makes: Vec<(&'static str, Make)> = vec![
        ("n", j1::n),
        ("n0", j2::n0),
        ("every", k_every),
        ("two_heirs", || {
            create(&k_n_roles_args(
                &[
                    "alice=creator:B",
                    "bob=heir:C",
                    "carol=cosigner:F",
                    "erin=heir:C",
                ],
                &[],
            ))
        }),
        ("three_heirs", || {
            create(&k_n_roles_args(
                &[
                    "alice=creator:B",
                    "dave=heir:C",
                    "carol=cosigner:F",
                    "bob=heir:C",
                    "erin=heir:C",
                ],
                &[],
            ))
        }),
        ("no_heir", || {
            create(&k_n_roles_args(
                &["alice=creator:B,C", "carol=cosigner:F"],
                &[],
            ))
        }),
        ("creator_last", || {
            create(&k_n_roles_args(
                &["bob=heir:C", "carol=cosigner:F", "alice=creator:B"],
                &[],
            ))
        }),
        ("hn", j1::hn),
        ("hs", j1::hs),
        ("a", || j1::a(&j1::n())),
        ("s", || j1::s_(&j1::n())),
        ("s0", || k_s0(&j2::n0())),
        ("hn1", || j1::hn1(&j1::hn())),
        ("ah", || j1::ah(&j1::hn())),
        ("rn", j2::rn),
        ("rs", || j2::rs(&j2::rn())),
        ("uk", j1::uk),
        ("u", || j1::u().0),
    ];
    std::thread::scope(|sc| {
        let hs: Vec<_> = makes
            .iter()
            .map(|(name, f)| sc.spawn(move || (*name, k_norm(&f().stdout))))
            .collect();
        hs.into_iter()
            .map(|h| h.join().expect("a guard run"))
            .collect()
    })
}

/// The guard row (section K): its base file,
/// `crates/mr-cli/tests/fj3_base/kits.json`, written once by
/// `fj3_capture_kit_base` at the J3 build's RED step.
pub fn k_base_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fj3_base/kits.json")
}

/// The guard row (section K): every golden kit-notes output, by name
/// (`run/<name>`, `file/<path>`, `vector/<file>`), its text stripped by
/// [`k_strip_text`] or [`k_strip_vector`], and its kits.
/// Errata E92: a kit's notes with each `--seeds -` command put back as it
/// read at the base (`seeds_stdin::old_form`).
fn k_vector_base_form(text: &str) -> String {
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::String(s) => *s = crate::seeds_stdin::base_form(s),
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            serde_json::Value::Object(m) => m.iter_mut().for_each(|(_, x)| walk(x)),
            _ => {}
        }
    }
    let mut v: serde_json::Value = serde_json::from_str(text).expect("a kit vector");
    walk(&mut v);
    serde_json::to_string(&v).expect("json")
}

pub fn k_golden_outputs() -> Vec<(String, String, Vec<KKit>)> {
    let mut v = Vec::new();
    // A run's text is its kits' notes alone: the build's other steps change
    // other lines of some runs (step M an addendum's shape-0 lines).
    for (name, stdout) in k_guard_runs() {
        let (_, kits) = k_strip_text(&crate::seeds_stdin::base_form(&stdout));
        let t = kits
            .iter()
            .map(|k| format!("kit {} ({}):\n{}", k.name, k.role, k.notes.join("\n")))
            .collect::<Vec<_>>()
            .join("\n");
        v.push((format!("run/{name}"), t, kits));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in K_GOLDEN_FILES {
        let text = std::fs::read_to_string(dir.join(f))
            .unwrap_or_else(|e| panic!("{f}: {e}"))
            .replace("\r\n", "\n");
        let (t, kits) = k_strip_text(&crate::seeds_stdin::base_form(&text));
        v.push((format!("file/{f}"), t, kits));
    }
    for f in K_GOLDEN_VECTORS {
        let text = std::fs::read_to_string(dir.join("../mr-codec/tests/vectors").join(f))
            .unwrap_or_else(|e| panic!("{f}: {e}"));
        let (t, kits) = k_strip_vector(&k_vector_base_form(&text));
        v.push((format!("vector/{f}"), t, kits));
    }
    v
}

// ---- section P's helpers (plan step 1, section P) --------------------------

/// Rows `fj3_proc_list_and_help`, `fj3_proc_page_*` (section P): page
/// `title` of spec §5f *`mr procedure`: J3's pages*, read from the spec
/// (`fj2_common::spec_page_of`, never from `mr_codec`), asserted to hold
/// `n` paragraphs.
pub fn p_spec_page(title: &str, n: usize) -> Vec<String> {
    let paras = crate::fj2_common::spec_page_of("5f", title);
    assert_eq!(paras.len(), n, "page {title:?}: {n} paragraphs in §5f");
    paras
}

/// Rows `fj3_proc_page_*` (section P): `mr procedure <name>`'s stdout
/// (exit 0, empty stderr: `fj2_common::procedure_page`), asserted to be
/// exactly `title`, an empty line, then `paras` separated by an empty line.
pub fn p_page_exactly(name: &str, title: &str, paras: &[String]) -> String {
    let p = crate::fj2_common::procedure_page(name);
    assert_eq!(
        p,
        format!("{title}\n\n{}\n", paras.join("\n\n")),
        "`mr procedure {name}`"
    );
    p
}

/// Rows `fj3_proc_*` and `fj3_at66_runs_as_printed` (section P, run
/// what you print): the words of the printed command `cmd`
/// (`fj1_common::shell_words`), first each flag of `drop` removed with the
/// word after it, then each word that is a placeholder of `fill` replaced,
/// in place, by its values; asserts the first word is "mr" and returns the
/// rest (`mr`'s arguments). A flag of `drop` or a placeholder of `fill`
/// that `cmd` does not hold fails the row.
pub fn p_fill(cmd: &str, fill: &[(&str, Vec<String>)], drop: &[&str]) -> Vec<String> {
    let mut w = crate::fj1_common::shell_words(cmd);
    assert_eq!(w.first().map(String::as_str), Some("mr"), "{cmd}");
    for f in drop {
        let at = w
            .iter()
            .position(|x| x == f)
            .unwrap_or_else(|| panic!("no {f} in {cmd}"));
        w.drain(at..at + 2);
    }
    for (k, _) in fill {
        assert!(w.iter().any(|x| x == k), "no {k} in {cmd}");
    }
    let mut a = Vec::new();
    for x in w.into_iter().skip(1) {
        match fill.iter().find(|(k, _)| *k == x) {
            Some((_, v)) => a.extend(v.iter().cloned()),
            None => a.push(x),
        }
    }
    a
}

/// Rows `fj3_proc_rpi_restoring_when`, `fj3_proc_rpi_forgotten_and_later_cards`
/// (section P): the body of section `name` of spec §5c's copy of the
/// procedures, read from the spec as `fi10_pointer.rs` reads it (the block
/// from the line "  If a seat's key is in doubt" to the line before "  The
/// texts that end with <the seat-key pointer>", its two-space indent
/// removed): the lines after `name`'s heading line and the empty line
/// below it, up to the heading line `next`, trailing empty lines dropped.
pub fn p_spec_5c_body(name: &str, next: &str) -> String {
    let spec = crate::fj2_common::spec_file_text();
    let lines: Vec<&str> = spec.lines().collect();
    let s = lines
        .iter()
        .position(|l| *l == "  If a seat's key is in doubt")
        .expect("the procedures' first heading");
    let e = (s..lines.len())
        .find(|&k| lines[k].starts_with("  The texts that end with <the seat-key pointer>"))
        .expect("the procedures' end");
    let block: Vec<&str> = lines[s..e]
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l))
        .collect();
    let at = block
        .iter()
        .position(|l| *l == name)
        .unwrap_or_else(|| panic!("no heading line {name:?} in §5c"));
    let end = (at + 1..block.len())
        .find(|&k| block[k] == next)
        .unwrap_or_else(|| panic!("no heading line {next:?} after {name:?} in §5c"));
    assert_eq!(block[at + 1], "", "an empty line after {name:?}");
    let mut body: Vec<&str> = block[at + 2..end].to_vec();
    while body.last().is_some_and(|l| l.trim().is_empty()) {
        body.pop();
    }
    body.join("\n")
}

/// Rows `fj2_proc_page_replacing_a_seat`, `fj2_proc_list_and_help`,
/// `fj1_proc_help_appends_pages`' tail and
/// `fi_help_prints_the_thirteen_procedures_word_for_word` (section P): §5e's
/// page "Replacing a seat" as J3 prints it, read from the spec: its
/// paragraphs (`fj2_common::spec_page_of("5e", …)`) with the first
/// paragraph's parenthesis replaced as spec §5f *What J3 changes in §5c,
/// §5d, §5e, §7 and §7a*, item 2, says: the parenthesis from "(choose word
/// 1" to "used one)" gives way to the one item 2 quotes after "reads
/// instead", with the line breaks §5f gives it (indent removed). Asserts
/// each parenthesis, its whitespace squeezed, is TRACE
/// `fj3_proc_replacing_a_seat_clause`'s.
pub fn p_replacing_a_seat_paras() -> Vec<String> {
    const OLD: &str = "(choose word 1 from a free letter's words; `mr create` lists them when it refuses a used one)";
    const NEW: &str = "(choose word 1 from a free letter's words; `mr lost-or-stolen` prints a fresh letter for each seat it tells you to replace, and `mr create` lists the free letters when it refuses a used one)";
    let spec = crate::fj2_common::spec_file_text();
    let lines: Vec<&str> = spec.lines().collect();
    let a = lines
        .iter()
        .position(|l| {
            l.starts_with("2. §5e, page \"Replacing a seat\", first paragraph: its parenthesis")
        })
        .expect("§5f *What J3 changes*, item 2");
    let b = (a + 1..lines.len())
        .find(|&k| lines[k].starts_with("3. "))
        .expect("§5f *What J3 changes*, item 3");
    let item = lines[a..b]
        .iter()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join("\n");
    let old_at = item
        .find("its parenthesis\n\"(")
        .expect("item 2's first parenthesis")
        + "its parenthesis\n\"".len();
    let old_end = old_at + item[old_at..].find(")\" reads instead").expect("its end") + 1;
    assert_eq!(crate::fj2_common::squeezed(&item[old_at..old_end]), OLD);
    let new_at = item
        .find("reads instead \"(")
        .expect("item 2's second parenthesis")
        + "reads instead \"".len();
    let new_end = new_at
        + item[new_at..]
            .find(")\" (design note AT78")
            .expect("its end")
        + 1;
    let new = &item[new_at..new_end];
    assert_eq!(crate::fj2_common::squeezed(new), NEW);
    let mut paras = crate::fj2_common::spec_page_of("5e", "Replacing a seat");
    let p = paras[0].clone();
    assert_eq!(p.matches("(choose word 1").count(), 1, "{p}");
    let s = p.find("(choose word 1").expect("the parenthesis");
    let e = s + p[s..].find("used one)").expect("its end") + "used one)".len();
    assert_eq!(crate::fj2_common::squeezed(&p[s..e]), OLD);
    paras[0] = format!("{}{new}{}", &p[..s], &p[e..]);
    paras
}

/// Rows `fj3_proc_*` (section P): J3's seven pages (spec §5f *`mr
/// procedure`: J3's pages*), `(name, title)`, in their order.
pub const P_J3_PAGES: [(&str, &str); 7] = [
    (
        "something-is-lost-or-stolen-first-steps",
        "Something is lost or stolen: first steps",
    ),
    (
        "a-seed-plate-or-signer-is-stolen",
        "A seed plate or signer is stolen",
    ),
    ("the-root-plate-is-stolen", "The root plate is stolen"),
    (
        "a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen",
        "A card copy or an mk1 plate copy is lost or stolen",
    ),
    ("a-lost-item-kept-as-lost", "A lost item, kept as lost"),
    (
        "an-heir-finds-a-chain-in-the-kit",
        "An heir finds a chain in the kit",
    ),
    ("the-journal-first-pages", "The journal: first pages"),
];

/// Rows `fj3_proc_*` (section P, run what you print): the tip as a
/// printed command's H and T fills (TRACE: every run passes the tip).
pub fn p_tip_fill() -> Vec<(&'static str, Vec<String>)> {
    vec![("H", vec![H.to_string()]), ("T", vec![T.to_string()])]
}
