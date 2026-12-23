//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;
#[allow(unused_imports)]
use crate::jf8_pr64::{md_line, run_md, sh_words};

/// TRACE `fj3_member_renumbered_shape_paths` (review r4 I-2; J3 plan
/// must-decide `mr-fold-j3-r4-member-renumbered-paths`, option A+; plan step
/// M). Mutations it kills: `spend_path_lines` printing the evaluator's own
/// path (B: "path @0, @1"); `share_text` over the shape's own sets (B: "the
/// rest: @1"); `path_verdict` comparing own sets with card signers (C: "give
/// 1 of the 2"); `single_key_lines_of` filtering or printing by the shape's
/// own seat (C: no key line; F: "key @2 alone spends now"); `heir_shape`
/// comparing own sets with card seeds (C: `mr address`'s destination; F:
/// the heir's).
#[test]
fn fj3_member_renumbered_shape_paths() {
    let rv = rv();
    let b = m_rv_spend(&rv, true, &words('B', 0), &[rv.plate(1), rv.plate(2)]);
    exit(&b, 0);
    let t = err(&b);
    has_line(
        &t,
        "  path @0, @2: your seeds give 1 of the 2 signatures it needs; the rest: @2; open now",
    );
    has_line(
        &t,
        "  path @1: nothing you gave signs it: it needs @1; open now",
    );
    lacks(&t, "the rest: @1");
    let c = m_rv_spend(&rv, true, &words('C', 1), &[rv.plate(0), rv.plate(2)]);
    exit(&c, 0);
    let t = err(&c);
    has_line(
        &t,
        "  path @0, @2: nothing you gave signs it: it needs @0, @2; open now",
    );
    has_line(&t, "  path @1: your seeds sign it; open now");
    has_line(&t, "warning: key @1 alone spends now");
    lacks(&t, "the rest: @1");
    let f = m_rv_spend(&rv, true, &words('F', 2), &[rv.plate(0), rv.plate(1)]);
    exit(&f, 0);
    let t = err(&f);
    lacks(&t, "your seeds sign it");
    lacks(&t, "alone spends");
    lacks(&t, "the rest: @1");
    // The heir test, on plain `--for-spend` runs (the `--compromised` runs
    // skip it).
    let c = m_rv_spend(&rv, false, &words('C', 1), &[rv.plate(0), rv.plate(2)]);
    exit(&c, 0);
    let t = err(&c);
    holds(
        &t,
        "DESTINATION is an address of a wallet of your own, never this card's",
    );
    assert!(
        t.lines()
            .any(|l| l.starts_with("if you are an heir spending after the owner")),
        "no heir line in:\n{t}"
    );
    let f = m_rv_spend(&rv, false, &words('F', 2), &[rv.plate(0), rv.plate(1)]);
    exit(&f, 0);
    let reruns = crate::advice_runs::printed_members(&f, &words('F', 2));
    assert!(reruns.iter().all(|o| out(o).contains("after(999000)")));
    assert!(err(&reruns[1]).contains("member @1 = card @2"));
    assert!(err(&reruns[1]).contains("member @2 = card @1"));
    let t = err(&f);
    holds(&t, "DESTINATION is the address `mr address` gave");
    assert!(
        !t.lines().any(|l| l.starts_with("if you are an heir")),
        "an heir line in:\n{t}"
    );
}

/// TRACE `fj3_member_renumbered_recipe_lines` (Build impact (13), the spend
/// recipe's per-path lines; plan step M). Mutations it kills:
/// `spend_recipe` printing the evaluator's own path (B: "the @0, @1
/// path"); its `path_verdict` over the shape's own sets (C: the @1 path not
/// listed first, and "give 1 of the 2" on it).
#[test]
fn fj3_member_renumbered_recipe_lines() {
    let rv = rv();
    let b = m_rv_spend(&rv, true, &words('B', 0), &[rv.plate(1), rv.plate(2)]);
    exit(&b, 0);
    let t = err(&b);
    in_order(
        &t,
        &[
            "  the @0, @2 path: no lock: the defaults work (your seeds give 1 of the 2 signatures it needs; the rest: @2; build its PSBT here and have the other signers sign it in step (4))".to_owned(),
            "  the @1 path: `locktime` 999000 (final at the next block once the tip's height is at least it), every input's `sequence` below 0xffffffff (nothing you gave signs it: it needs @1; skip it, or add the keys it needs)".to_owned(),
        ],
    );
    let c = m_rv_spend(&rv, true, &words('C', 1), &[rv.plate(0), rv.plate(2)]);
    exit(&c, 0);
    let t = err(&c);
    in_order(
        &t,
        &[
            "  the @1 path: `locktime` 999000 (final at the next block once the tip's height is at least it), every input's `sequence` below 0xffffffff (your seeds sign it)".to_owned(),
            "  the @0, @2 path: no lock: the defaults work (nothing you gave signs it: it needs @0, @2; skip it, or add the keys it needs)".to_owned(),
        ],
    );
}

/// TRACE `fj3_member_renumbered_cost_lines` (Build impact (14), `member`'s
/// cost lines; plan step M). Mutation it kills: `member` printing
/// `cost::cost_lines` of the evaluator's own paths ("the @0, @1 path" and
/// "the @2 path").
#[test]
fn fj3_member_renumbered_cost_lines() {
    let rv = rv();
    let o = m_alice_run("member", &rv);
    exit(&o, 0);
    let t = out(&o);
    has_line(
        &t,
        "shape 1: the @0, @2 path: 104.25 vB; fee at 5 / 20 / 100 sat/vB: 522 / 2,085 / 10,425 sat; sweep of 1 / 5 / 20 UTXOs: 157.75 / 574.75 / 2,138.5 vB",
    );
    has_line(
        &t,
        "shape 1: the @1 path: 95.0 vB; fee at 5 / 20 / 100 sat/vB: 475 / 1,900 / 9,500 sat; sweep of 1 / 5 / 20 UTXOs: 148.5 / 528.5 / 1,953.5 vB",
    );
    lacks(&t, "the @0, @1 path");
}

/// TRACE `fj3_member_renumbered_single_key_line` (Build impact (13),
/// `single_key_lines_of` with no `--for-spend`; plan step M). Mutation it
/// kills: `single_key_lines_of` printing the shape's own seat ("key @0
/// alone spends now").
#[test]
fn fj3_member_renumbered_single_key_line() {
    let sk = m_sk();
    let o = m_alice_run("member", &sk);
    exit(&o, 0);
    let t = err(&o);
    has_line(&t, "warning: key @2 alone spends now");
    lacks(&t, "key @0 alone spends");
}

/// TRACE `fj3_address_renumbered_single_key_line` (Build impact (14),
/// `address`'s single-key line; plan step M). Mutation it kills: `address`
/// calling `single_key_lines` without the shape's mapping ("key @0 alone
/// spends now").
#[test]
fn fj3_address_renumbered_single_key_line() {
    let sk = m_sk();
    let o = m_alice_run("address", &sk);
    exit(&o, 0);
    let t = err(&o);
    has_line(&t, "warning: key @2 alone spends now");
    lacks(&t, "key @0 alone spends");
}

/// TRACE `fj3_export_renumbered_member_labels` (Build impact (14),
/// `export::member_unlocks`; FOLLOWUPS
/// `mr-fold-j3-cross-verb-local-seat-audit`; plan step M). Mutation it
/// kills: `member_unlocks` labelling the evaluator's own paths ("@0, @1 any
/// time; @2 from height …").
#[test]
fn fj3_export_renumbered_member_labels() {
    let rv = rv();
    let mut a = vec!["export".to_owned()];
    a.extend(rv.strings.iter().cloned());
    a.extend(s(&["--network", "testnet", "--seeds"]));
    a.push(words('C', 1));
    a.push("--keys".to_owned());
    a.push(rv.plate(0));
    a.push(rv.plate(2));
    a.extend(crate::root_fixtures::tip_args("testnet"));
    let o = mr(&a);
    exit(&o, 0);
    let t = out(&o);
    let d8 = &rv.digest[..8];
    let id1 = &ids(&rv)[1];
    has_line(
        &t,
        &format!(
            "member (0, 0) [card {d8}]: chain 2, change chain 3; @0, @2 any time; @1 from height 999,000 (reached); shape 1 (id {id1})"
        ),
    );
    lacks(&t, "@0, @1 any time");
}

/// TRACE `fj3_member_renumbered_guard_texts` (Build impact (14), `member`'s
/// hand-out guardrail texts; plan step M). Mutations it kills: `member`
/// printing `handout::checks`' refusal (legs 1, 3, 4, 5) or warnings (legs
/// 2, 6) of the evaluator's own paths.
#[test]
fn fj3_member_renumbered_guard_texts() {
    let at = ["--shape", "1", "--epoch", "1", "--slot", "1"];
    // (1) The reorder refusal and the lock-up's opening lines.
    let ok = m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    let o = m_seeded("member", &ok, &at);
    exit(&o, 8);
    let t = err(&o);
    holds(
        &t,
        "the row removes every path opening before the @1 path at slot 0 (the @0, @2 path): epoch 1, deposit-to-deadline gaps 4,320 to 51,560 blocks",
    );
    holds(
        &t,
        "the @1 path is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560)",
    );
    lacks(&t, "the @0, @1 path");
    // (2) The same with the consents: the warnings.
    let mut consented = at.to_vec();
    consented.extend(["--lockup-slot", "--reorder-slot"]);
    let o = m_seeded("member", &ok, &consented);
    exit(&o, 0);
    let t = err(&o);
    has_line(
        &t,
        "warning: the order of paths is already inverted for a deposit now: the @1 path opens before the @0, @2 path",
    );
    has_line(
        &t,
        "warning: the @1 path is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560)",
    );
    // (3) The clamped refusal.
    let sm = m_rvr("keep shift:-30", "", &["--accept-deadline"]);
    let o = m_seeded("member", &sm, &at);
    exit(&o, 8);
    holds(
        &err(&o),
        "slot 1, epoch 1: the @1 path has a lock clamped at its minimum",
    );
    // (4) The lock-up window refusal.
    let a0 = m_rvr(
        "add-deadline-height:0 keep",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    let o = m_seeded("member", &a0, &at);
    exit(&o, 8);
    let t = err(&o);
    holds(
        &t,
        "slot 1, epoch 1: the @0, @2 path does not open --min-lead before the @1 path for a deposit at the tip",
    );
    holds(
        &t,
        "the @0, @2 path is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560)",
    );
    // (5) The open refusal.
    let op = m_rvr("keep open", "", &[]);
    let o = m_seeded("member", &op, &at);
    exit(&o, 8);
    holds(
        &err(&o),
        "the @1 path opens within the short-delay threshold of the deposit, ≈ 2030-03-17: epoch 1",
    );
    // (6) The open warning on a marked row with its consent.
    let ow = m_rvr("keep open", "own-wallet 1\n", &["--open-slot"]);
    let o = m_seeded("member", &ow, &at);
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: the @1 path opens within the short-delay threshold of the deposit, ≈ 2030-03-17: epoch 1",
    );
}

/// TRACE `fj3_address_renumbered_guard_texts` (Build impact (14),
/// `address`'s hand-out guardrail texts and its migrating lines; plan step
/// M). Mutations it kills: `address` printing a refusal (leg 1), the
/// migrating lines (leg 1) or a warning (leg 2) of the evaluator's own
/// paths.
#[test]
fn fj3_address_renumbered_guard_texts() {
    let at = [
        "--shape", "1", "--epoch", "1", "--slot", "1", "--index", "0",
    ];
    let ao = m_rvr(
        "add-deadline-height:0 open",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    let o = m_seeded("address", &ao, &at);
    exit(&o, 8);
    let t = err(&o);
    holds(
        &t,
        "the @1 path opens before the @0, @2 path, which opens first at slot 0: epoch 1, deposit-to-deadline gaps 4,320 to 51,560 blocks",
    );
    holds(
        &t,
        "if you are migrating: this row locked or switched off the path of @0, @2; at slot 0 that path spends: keep these funds off slot 0 by moving them to a row that is not open and keeps the path of @0, @2 locked or `off`",
    );
    lacks(&t, "path of @0, @1");
    let ow = m_rvr("keep open", "own-wallet 1\n", &["--open-slot"]);
    let o = m_seeded("address", &ow, &at);
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: the @1 path opens within the short-delay threshold of the deposit, ≈ 2030-03-17: epoch 1",
    );
}

/// TRACE `fj3_member_renumbered_member_lines` (Build impact (14), `member`'s
/// member lines, deadline lines, far-lock lines and unlocked-here line, the
/// `script:` line in card seats too (J3-PLAN-OPEN Q3, B); plan step M).
/// Mutations it kills: `member` printing `describe::member_lines`' `drops:`
/// (leg 1), leaving its `script:` line unmapped (leg 1: "pkh(@2)"), and printing
/// `describe::deadline_lines` (leg 2), `handout::path_opens_lines` (leg 3)
/// or `guard::unlocked_here_lines` (leg 4) of the evaluator's own seats.
#[test]
fn fj3_member_renumbered_member_lines() {
    let ok = m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    let o = m_seeded(
        "member",
        &ok,
        &[
            "--shape",
            "1",
            "--epoch",
            "1",
            "--slot",
            "1",
            "--lockup-slot",
            "--reorder-slot",
        ],
    );
    exit(&o, 0);
    let t = out(&o);
    has_line(&t, "shape 1: drops: @0, @2");
    has_line(&t, "shape 1: script: wsh(and_v(v:pkh(@1),after(1051560)))");
    let ol = m_ol();
    let o = m_seeded(
        "member",
        &ol,
        &["--shape", "1", "--epoch", "0", "--slot", "0"],
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 1: slot 0 at epoch 0: the @1 path: deadline = each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
    );
    let s1 = m_rvr("keep shift:+1", "", &[]);
    let o = m_seeded(
        "member",
        &s1,
        &["--shape", "1", "--epoch", "1", "--slot", "1"],
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 1: @1 path is estimated to open between 2032-02-02 and 2032-04-14 (block 1,104,120, 104,120 blocks (650 to 796 days))",
    );
    let a0 = m_rvr(
        "add-deadline-height:0 keep",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    let o = m_seeded(
        "member",
        &a0,
        &["--shape", "1", "--epoch", "1", "--slot", "0"],
    );
    exit(&o, 0);
    has_line(&out(&o), "shape 1: unlocked here: @0, @2; locked at slot 1");
}

/// TRACE `fj3_address_renumbered_member_lines` (Build impact (14),
/// `address`'s far-lock lines and unlocked-here line; plan step M).
/// Mutations it kills: `address` printing `handout::path_opens_lines` (leg
/// 1) or `guard::unlocked_here_lines` (leg 2) of the evaluator's own seats.
#[test]
fn fj3_address_renumbered_member_lines() {
    let s1 = m_rvr("keep shift:+1", "", &[]);
    let o = m_seeded(
        "address",
        &s1,
        &[
            "--shape", "1", "--epoch", "1", "--slot", "1", "--index", "0",
        ],
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 1: @1 path is estimated to open between 2032-02-02 and 2032-04-14 (block 1,104,120, 104,120 blocks (650 to 796 days))",
    );
    let a0 = m_rvr(
        "add-deadline-height:0 keep",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    let o = m_seeded(
        "address",
        &a0,
        &[
            "--shape", "1", "--epoch", "1", "--slot", "0", "--index", "0",
        ],
    );
    exit(&o, 0);
    has_line(&out(&o), "shape 1: unlocked here: @0, @2; locked at slot 1");
}

/// TRACE `fj3_decode_renumbered_shape_lines` (Build impact (14), `decode`'s
/// slot table and deadline lines; plan step M). Mutations it kills:
/// `decode` printing `describe::slot_lines` (leg 1) or
/// `describe::deadline_lines` (leg 2) of the evaluator's own seats.
#[test]
fn fj3_decode_renumbered_shape_lines() {
    let ok = m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    let o = m_plain("decode", &ok, &[]);
    exit(&o, 0);
    let t = out(&o);
    has_line(&t, "    drops: @0, @2");
    lacks(&t, "drops: @0, @1");
    let ol = m_ol();
    let o = m_plain("decode", &ol, &[]);
    exit(&o, 0);
    let t = out(&o);
    has_line(
        &t,
        "  slot 0 at epoch 0: the @1 path: deadline = each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
    );
    lacks(&t, "the @2 path: deadline");
}

/// TRACE `fj3_decode_addendum_seat_lines` (Build impact (14), `decode` of an
/// addendum, whose shape 0 writes its mapping; plan step M). Mutations it
/// kills: `decode` reading an addendum's TLVs by its shape 0's own `@j`
/// (G's fingerprint at @1, and G's origin path at @1), and `decode`'s
/// one-shape origin-path branch still taken on an addendum (M37 reverted;
/// J3 plan review r1 M I-2).
#[test]
fn fj3_decode_addendum_seat_lines() {
    let n = n();
    let a = a(&n);
    let o = m_plain("decode", &a, &["--card", &n.value()]);
    exit(&o, 0);
    let t = out(&o);
    let fb = fp(&seed('B', 0));
    let fg = fp(&seed('G', 3));
    has_line(
        &t,
        &format!("seat fingerprints (the Fingerprints TLV): @0 {fb}, @1 none, @2 none, @3 {fg}"),
    );
    has_line(
        &t,
        "seat origin paths: @0 m/270028'/1'/0', @1 m/270028'/1'/1', @2 m/270028'/1'/2', @3 m/270028'/1'/3'",
    );
    assert_eq!(
        t.lines()
            .filter(|l| l.starts_with("seat origin paths: "))
            .count(),
        1,
        "one origin-path line in:\n{t}"
    );
    lacks(&t, "@1 m/270028'/1'/3'");
    lacks(&t, &format!("@1 {fg}"));
}

/// TRACE `fj3_current_renumbered_lines` (Build impact (14), `current`'s
/// path lines, its lead warning and its migrating lines; plan step M).
/// Mutations it kills: `current` printing its answer's lines (leg 1), its
/// warnings (leg 2) or `handout::migrating_lines` (leg 3) of the
/// evaluator's own seats.
#[test]
fn fj3_current_renumbered_lines() {
    let ol = m_ol();
    let o = m_plain("current", &ol, &["--shape", "1", "--lead", "30"]);
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 1: path @1 opens 52,560 blocks (328 to 402 days) after each deposit confirms: spend or refresh each UTXO before then (§7a)",
    );
    let o = m_plain("current", &ol, &["--shape", "1", "--lead", "400"]);
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: if this is an heir's path: at slot 0, path @1 opens 52,560 blocks (328 to 402 days) after each deposit, before your lead of 400 days: use a to-deadline row (§10) or refresh each UTXO within 52,560 blocks (328 to 402 days)",
    );
    let ao = m_rvr(
        "add-deadline-height:0 open",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    );
    let o = m_plain(
        "current",
        &ao,
        &["--shape", "1", "--lead", "30", "--slot", "1"],
    );
    exit(&o, 0);
    let t = out(&o);
    holds(
        &t,
        "shape 1: if you are migrating: this row locked or switched off the path of @0, @2; at slot 0 that path spends:",
    );
    lacks(&t, "path of @0, @1");
}

/// TRACE `fj3_create_addendum_shape0_lines` (Build impact (14), `create` of
/// an addendum, whose shape 0 writes its mapping: its guardrail lines, role
/// table and cost lines; plan step M; and its slot table and row echo, J3
/// plan review r1 M I-1). Mutations it kills: `create` printing shape 0's
/// `policy::guards` lines (leg 1), its role table (leg 2), its cost lines
/// (leg 3) or its slot table and row echo (leg 4, fixture ADD0) in shape 0's
/// own `@j`.
#[test]
fn fj3_create_addendum_shape0_lines() {
    let n = n();
    let a = a(&n);
    let t = &a.stdout;
    has_line(
        t,
        "slot 0: the @0, @3 path opens at height 1,000,000 (≈ 2030-03-17)",
    );
    let row = |i: u8, l: char| -> String {
        a.lines()
            .into_iter()
            .find(|x| x.starts_with(&format!("  @{i} (typed @{i}): letter {l}, ")))
            .unwrap_or_else(|| panic!("no role-table line for @{i} in:\n{t}"))
    };
    assert!(
        row(1, 'C').ends_with(": on no spending path"),
        "{}",
        row(1, 'C')
    );
    assert!(row(3, 'G').ends_with(": with @0"), "{}", row(3, 'G'));
    assert!(row(0, 'B').ends_with(": with @3"), "{}", row(0, 'B'));
    has_line(
        t,
        "  the @0, @3 path: 96.0 vB; fee at 5 / 20 / 100 sat/vB: 480 / 1,920 / 9,600 sat; sweep of 1 / 5 / 20 UTXOs: 149.5 / 533.5 / 1,973.5 vB",
    );
    // Leg 4: the slot table and the row echo of an addendum's shape 0.
    let add0 = m_add0_rows(&n);
    let t = &add0.stdout;
    has_line(t, "  drops: @0, @3");
    has_line(t, "slot 1: off: unit 0 = `multi(2,@0,@3)`");
    lacks(t, "drops: @0, @1");
}

/// `member --shape 1 --as md1` of the card `m` with its `plates` and
/// `values`.
fn later_shape_md1(m: &Made, plates: &[String], values: &[String]) -> std::process::Output {
    let c = Cmd::new("member")
        .with(&["--shape", "1"])
        .card(m)
        .net()
        .with(&["--epoch", "0", "--slot", "0", "--as", "md1"])
        .keys(plates)
        .checks(values)
        .tip();
    run(&c.0)
}

/// `member --for-spend` on card `a` of the chain run after card `n`.
fn chain_for_spend(n: &Made, a: &Made, values: &[String]) -> std::process::Output {
    let c = Cmd::new("member")
        .card(a)
        .net()
        .flag_card(n)
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .keys(&[n.plate(0), a.plate(3)])
        .checks(values)
        .tip();
    run(&c.0)
}

#[test]
fn fj3_member_md1_command_of_a_later_shape_seats_its_own_card_seats() {
    // Shape 1 skips card seat @1: its `@1` is card seat @2 (spec §3
    // *Shapes*: a shape's `@j` sits at card seat `seats[j]`).
    let blocks = [
        "wsh(multi(2,@0,@1,@2))",
        "wsh(or_d(pk(@0),and_v(v:pk(@2),older(52560))))",
    ];
    let mut args = s(&[
        "--shapes",
        &shapes(&blocks),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    args.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    args.extend(roles(&N_ROLES));
    args.push("--hot-cold-seed".to_owned());
    let m = create(&args);
    let plates = [m.plate(0), m.plate(1), m.plate(2)];
    let values = [sheet_value(&m, 0), sheet_value(&m, 1), sheet_value(&m, 2)];
    let o = later_shape_md1(&m, &plates, &values);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let cmd = md_line(&o).unwrap_or_else(|| panic!("no command: {}", all(&o)));
    let id = |p: &str| {
        let first = p.split(' ').next().expect("a string");
        format!(
            "{:05x}",
            mr_codec::plates::chunk_set_id(first).expect("an id")
        )
    };
    assert!(
        cmd.contains(&format!("--seat '@1={}'", id(&plates[2]))),
        "{cmd}"
    );
    let (rc, t) = run_md(&cmd);
    assert_eq!(rc, 0, "{cmd}: {t}");
}

#[test]
fn fj3_member_forspend_recipe_command_runs_as_printed_on_a_chain_run() {
    let n = n();
    let a = a(&n);
    let values = [sheet_value(&n, 0), sheet_value(&a, 0), sheet_value(&a, 3)];
    let o = chain_for_spend(&n, &a, &values);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(0), "{e}");
    let line = e
        .lines()
        .find(|l| l.contains("save the JSON (stdout of this run): `mr member "))
        .unwrap_or_else(|| panic!("no recipe command:\n{e}"));
    let cmd = line.split('`').nth(1).expect("a command");
    // The JSON goes to a file: the command is the part before `>`.
    let cmd = cmd.split(" > ").next().expect("a command");
    let mut w = sh_words(cmd).expect("plain words");
    assert_eq!(w.remove(0), "mr");
    let back = run(&w);
    assert_eq!(back.status.code(), Some(0), "{cmd}\n{}", all(&back));
    assert_eq!(out(&back), out(&o), "{cmd}");
}
