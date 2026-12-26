//! W-14 stage 2's CLI rows (TRACE section "W-14, stage 2: roles, refuges
//! and timelocks (spec)"; plan `design/PLAN_build_w14-stage2.md`). Each test
//! is named as its TRACE row (or plan row); fixtures are TRACE's, built with
//! `fj1_common`, `fj2_common`, `root_fixtures`, `m13a_common`, `m13b_common`
//! and `p13s_items`' helpers. The codec rows are in
//! `crates/mr-codec/tests/w14s2_codec.rs`.

#![allow(unused_imports, dead_code)]

use crate::fj1_common::{exit, has_line, holds, lacks, run, s};
use crate::m11_common::{all, err, out};

// ---- fixtures: TRACE fixture Q and QOH ----

/// Seed A of fixture Q (fp 73c5da0a).
const Q_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// Seed H of fixture Q (fp b8688df1).
const Q_H: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
/// Fixture Q's key K0.
const Q_K0: &str = "@0=[73c5da0a/270028'/1'/0']tpubDCmd3DF5NCwVU66Y91PuGZPQTX2syRoWJ7uKava8bwmUEQii1FbxG3A15or8SqKqRL46RRd2jdy95CkoUNXFZ5e7bqHh4nMQvefXGQ8hC39";
/// Fixture Q's key K1.
const Q_K1: &str = "@1=[b8688df1/270028'/1'/1']tpubDDBaBg1mkcLSAHWW7W3VH5hHaXpugFPDdvbYM1hXFgsyxsw8HJsuDWaTGkk8JthcLHojk6CZwxoMWq2KfNRcgsctVFjXeh4BoVv4h3YveNa";

/// Fixture Q's tip and its fixed flags, on `network` (TRACE: `--network
/// regtest --height 973352 --time 1793000000 --preset none
/// --no-other-cards-on-these-paths`).
fn q_flags(network: &str) -> Vec<String> {
    s(&[
        "--network",
        network,
        "--height",
        "973352",
        "--time",
        "1793000000",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
    ])
}

/// Fixture Q's seeds and keys: `--seeds "<A>,<H>"`, `--accept-12-word 1`
/// and `2` (both are 12-word seeds), `--keys` K0 K1.
fn q_inputs() -> Vec<String> {
    let mut v = s(&["--accept-12-word", "1", "--accept-12-word", "2"]);
    v.extend(s(&["--keys", Q_K0, Q_K1]));
    v.extend(s(&["--seeds", &format!("{Q_A},{Q_H}")]));
    v
}

/// QOH's command (`create --scheme owner-heir`, Q, K0 K1,
/// `--seeds "<A>,<H>"`, `--role alice=creator:A --role bob=cosigner:H`, no
/// `--delta-blocks`) on `network`, then `extra`.
fn qoh_args(network: &str, extra: &[&str]) -> Vec<String> {
    qoh_roles_args(network, &["alice=creator:A", "bob=heir:H"], extra)
}

/// QOH's command with exactly the roles `rs`, then `extra`.
fn qoh_roles_args(network: &str, rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut a = s(&["create", "--scheme", "owner-heir"]);
    a.extend(q_flags(network));
    a.extend(q_inputs());
    for r in rs {
        a.extend(s(&["--role", r]));
    }
    a.extend(s(extra));
    a
}

/// QOH's run on regtest (exit 0).
fn qoh(extra: &[&str]) -> std::process::Output {
    let o = run(&qoh_args("regtest", extra));
    exit(&o, 0);
    o
}

/// stdout's lines.
fn out_lines(o: &std::process::Output) -> Vec<String> {
    out(o).lines().map(str::to_owned).collect()
}

/// The line of `o`'s stdout that begins `head`.
fn line_beginning(o: &std::process::Output, head: &str) -> String {
    out_lines(o)
        .into_iter()
        .find(|l| l.trim_start().starts_with(head))
        .unwrap_or_else(|| panic!("no line beginning {head:?} in:\n{}", out(o)))
}

// ---- step 1: the default Δ and the date band ----

#[test]
fn w14s2_delta_band() {
    // TRACE: `create` with `--delta-blocks 16384` (X's command with the
    // template `wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),after(400000))))`,
    // signet, its tip 323,000): "1 epoch ≈ 108 … 119 days" (16,384 blocks x
    // 570 s = 108.1 days, x 630 s = 119.5 days, rounded half up: spec §6
    // *Δ as a duration*); QOH's command with `--delta-seconds 31536000
    // --epochs --anchor-time 1956389360` added: "1 epoch ≈ 347 … 383 days
    // (heights), ≈ 365.0 days (times)".
    let mut a = s(&[
        "create",
        "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),after(400000))))",
        "--network",
        "signet",
    ]);
    a.extend(crate::p13s_items::S1_TIP.map(str::to_owned));
    a.extend(s(&["--preset", "none", "--seeds"]));
    a.extend(['A', 'H', 'I'].map(crate::p13s_items::s1_ms1));
    a.extend(crate::p13s_items::s1_keys(&['A', 'H', 'I']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(crate::p13s_items::s1_roles(&[
        "alice=creator:A",
        "bob=cosigner:H",
        "carol=heir:I",
    ]));
    a.extend(s(&["--heir-card", "carol=open", "--delta-blocks", "16384"]));
    let o = run(&a);
    exit(&o, 0);
    has_line(&out(&o), "1 epoch ≈ 108 … 119 days");
    lacks(&out(&o), "102.4 days");
    let o = qoh(&[
        "--delta-seconds",
        "31536000",
        "--epochs",
        "--anchor-time",
        "1956389360",
    ]);
    has_line(
        &out(&o),
        "1 epoch ≈ 347 … 383 days (heights), ≈ 365.0 days (times)",
    );
}

#[test]
fn w14s2_band_create() {
    // TRACE: QOH's stdout: "slot 0: the @1 path is estimated to open
    // between 2031-12-30 and 2032-07-16 (block 1,260,000)" and "slot 0,
    // epoch 0: deadline: height 1,260,000 (estimated between 2031-12-30 and
    // 2032-07-16)"; "slot 0: the @0 path opens at height 973,352 (≈
    // 2026-10-26)" unchanged (a height the tip has reached); every kit's
    // "member (0, 0), the first receivable at this run's tip: @0 any time;
    // @1 from height 1,260,000 (estimated between 2031-12-30 and
    // 2032-07-16)"; the slot-end warning's date part reads "estimated after
    // the year 9999".
    let o = qoh(&[]);
    let t = out(&o);
    has_line(
        &t,
        "slot 0: the @1 path is estimated to open between 2031-12-30 and 2032-07-16 (block 1,260,000)",
    );
    has_line(
        &t,
        "slot 0, epoch 0: deadline: height 1,260,000 (estimated between 2031-12-30 and 2032-07-16)",
    );
    has_line(
        &t,
        "slot 0: the @0 path opens at height 973,352 (≈ 2026-10-26)",
    );
    let kit_lines: Vec<&str> = t
        .lines()
        .filter(|l| l.contains("member (0, 0), the first receivable at this run's tip"))
        .collect();
    assert_eq!(kit_lines.len(), 2, "alice's and bob's kits:\n{t}");
    for l in kit_lines {
        assert!(
            l.ends_with(
                "@0 any time; @1 from height 1,260,000 (estimated between 2031-12-30 and 2032-07-16)"
            ),
            "{l}"
        );
    }
    let e = err(&o);
    let w = e
        .lines()
        .find(|l| l.starts_with("warning: slot 0 ends at epoch "))
        .unwrap_or_else(|| panic!("no slot-end warning in:\n{e}"));
    assert!(w.contains(", estimated after the year 9999)"), "{w}");
    lacks(&t, "≈ 2031-09-21");
}

#[test]
fn w14s2_band_readers() {
    // TRACE: `mr current <QOH> --network regtest --height 973352 --time
    // 1793000000 --lead 30d`: exit 0, its answer line "slot 0 at epoch 0:
    // deadline height 1,260,000 (estimated between 2031-12-30 and
    // 2032-07-16); lead achieved <N> days" (<N> as today's line prints it);
    // `mr decode` of a signet card with QOH's template and Δ (`--network
    // signet`): "… deadline height 1,260,000 (estimated between 2043-06-05
    // and 2045-10-27)" (the band from the signet anchor, 0 at
    // 1,598,918,400); QOH's own decode on regtest prints no date.
    let card = crate::m13a_common::card_strings(&qoh(&[]));
    let mut a = s(&["current"]);
    a.extend(card.iter().cloned());
    a.extend(s(&[
        "--network",
        "regtest",
        "--height",
        "973352",
        "--time",
        "1793000000",
        "--lead",
        "30d",
    ]));
    let o = run(&a);
    exit(&o, 0);
    let l = line_beginning(&o, "slot 0 at epoch 0: deadline height ");
    let head = "slot 0 at epoch 0: deadline height 1,260,000 (estimated between 2031-12-30 and 2032-07-16); lead achieved ";
    assert!(l.starts_with(head) && l.ends_with(" days"), "{l}");
    assert!(
        l[head.len()..l.len() - 5]
            .chars()
            .all(|c| c.is_ascii_digit() || c == ','),
        "<N> is a number: {l}"
    );
    // The signet decode.
    let o = run(&qoh_args("signet", &[]));
    exit(&o, 0);
    let mut a = s(&["decode"]);
    a.extend(crate::m13a_common::card_strings(&o));
    a.extend(s(&["--network", "signet"]));
    let d = run(&a);
    exit(&d, 0);
    let l = line_beginning(&d, "slot 0 at epoch 0: deadline height ");
    assert!(
        l.ends_with("deadline height 1,260,000 (estimated between 2043-06-05 and 2045-10-27)"),
        "{l}"
    );
    // QOH's regtest decode prints no date.
    let mut a = s(&["decode"]);
    a.extend(card);
    a.extend(s(&["--network", "regtest"]));
    let d = run(&a);
    exit(&d, 0);
    lacks(&out(&d), "estimated between");
    lacks(&out(&d), "deadline height 1,260,000 (");
}

#[test]
fn w14s2_band_other_sites() {
    // TRACE: `m11_address_compromised_row_paths`' run (tip 1,000,000 at
    // 1,900,000,000): its row-paths line reads "this row leaves these
    // paths: path 1: A alone; path 2: B after block 1,260,000 (estimated
    // between 2034-11-27 and 2035-05-26); funds here pass to whoever can
    // satisfy one of them" (today "path 2: B after 2034-08-28"); codec:
    // `mr_codec::upgrade::sweep_00` on a member whose heir lock is a height
    // above the tip and within the lead gives "from block <H> (estimated
    // between <e> and <l>)", <e> and <l> `tip::height_band`'s.
    let fx = crate::m11_address::hot(&["keep keep off"]);
    let o = crate::m11_address::hot_at(&fx, 1, &["--compromised"]);
    crate::m11_common::code(&o, 2);
    crate::m11_common::has(
        &o,
        "this row leaves these paths: path 1: A alone; path 2: B after block 1,260,000 (estimated between 2034-11-27 and 2035-05-26); funds here pass to whoever can satisfy one of them",
    );
    // QOH's heir lock, after(1260000), at a tip 1,000 blocks before it and
    // a 4,320-block (30 day) lead: the band of that height from that tip
    // (1,000 blocks x 570 s and x 630 s after 1,964,388,800: computed
    // outside the code).
    let card = crate::m13a_common::minted(&qoh(&[]), mr_codec::Network::Regtest);
    let tip = mr_codec::eval::Tip {
        height: 1_259_000,
        time: 1_964_388_800,
    };
    let lead = mr_codec::eval::Lead {
        blocks: 4_320,
        seconds: 30 * 86_400,
    };
    assert_eq!(
        mr_codec::upgrade::sweep_00(card.evaluator(), tip, lead).unwrap(),
        Some("from block 1,260,000 (estimated between 2032-04-07 and 2032-04-08)".to_owned())
    );
}

#[test]
fn w14s2_root_letters_none_reason_first() {
    // TRACE: the parser's `none` reason comes before a bad <n> (stage 1 plan
    // r2 S3 M1): `create 'wsh(pk(@0/**))' --network testnet --addendum-to
    // mr1qqq --root-letters <v>`, <v> each of `0:none`, `:none`, `x:None`,
    // `1 :none` and `none`: exit 2, stderr "error: invalid value for
    // '--root-letters <[N:]L,…>' at position 8 (not echoed): a root that
    // made no seat is not taken: every root makes at least one seat on its
    // first card, and its value lists its letters, as the line \"later
    // cards …\" in the kit notes of this set's newest card prints them"
    // (measured: a pin of today's behaviour, passing at RED).
    for v in ["0:none", ":none", "x:None", "1 :none", "none"] {
        let o = run(&s(&[
            "create",
            "wsh(pk(@0/**))",
            "--network",
            "testnet",
            "--addendum-to",
            "mr1qqq",
            "--root-letters",
            v,
        ]));
        exit(&o, 2);
        let e = err(&o);
        let first = e.lines().next().unwrap_or("");
        assert_eq!(
            first,
            "error: invalid value for '--root-letters <[N:]L,…>' at position 8 (not echoed): a root that made no seat is not taken: every root makes at least one seat on its first card, and its value lists its letters, as the line \"later cards …\" in the kit notes of this set's newest card prints them",
            "--root-letters {v:?}"
        );
    }
}

// ---- step 1b: late unlocks (owner ruling 2026-10-29; errata E62 item 12;
// TRACE section "W-14, stage 2: late unlocks (owner ruling)") ----

/// QL(<n>)'s command on regtest (TRACE: `mr create
/// 'wsh(or_d(pk(@0),and_v(v:pk(@1),after(<n>))))' --delta-blocks <delta>`
/// with Q, K0 K1, `--seeds "<A>,<H>"`, `--accept-12-word 1 --accept-12-word
/// 2`, `--role alice=creator:A --role bob=cosigner:H`), then `extra`.
fn ql_args(n: u64, delta: &str, extra: &[&str]) -> Vec<String> {
    let template = format!("wsh(or_d(pk(@0),and_v(v:pk(@1),after({n}))))");
    let mut a = s(&["create", &template, "--delta-blocks", delta]);
    a.extend(q_flags("regtest"));
    a.extend(q_inputs());
    a.extend(s(&["--role", "alice=creator:A", "--role", "bob=heir:H"]));
    a.extend(s(extra));
    a
}

/// QL(<n>) with Δ 52,560 and `extra`.
fn ql(n: u64, extra: &[&str]) -> std::process::Output {
    run(&ql_args(n, "52560", extra))
}

/// QLE(<delta>) (TRACE): QL with `after(900000)` in place of `after(<n>)`,
/// whose first receivable epoch is 1 (D(0) = 900,000 is below the tip plus
/// the 30-day lead), with Δ `delta` and `extra`.
fn qle(delta: &str, extra: &[&str]) -> std::process::Output {
    run(&ql_args(900_000, delta, extra))
}

/// QS25 (TRACE): QOH with `--slots` a file of the one row `keep shift:25` in
/// place of `--preset none`, plus `--far-slot`, then `extra`.
fn qs25(extra: &[&str]) -> std::process::Output {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("w14s2-late-unlock");
    std::fs::create_dir_all(&dir).unwrap();
    let rows = dir.join(format!("qs25-{}.rows", std::process::id()));
    std::fs::write(&rows, "keep shift:25\n").unwrap();
    // Q's tip and flags, but `--slots` in place of `--preset none`.
    let mut a = s(&[
        "create",
        "--scheme",
        "owner-heir",
        "--network",
        "regtest",
        "--height",
        "973352",
        "--time",
        "1793000000",
        "--no-other-cards-on-these-paths",
    ]);
    a.extend(q_inputs());
    a.extend(s(&["--role", "alice=creator:A", "--role", "bob=heir:H"]));
    a.extend(s(&["--slots", rows.to_str().unwrap(), "--far-slot"]));
    a.extend(s(extra));
    run(&a)
}

const LATE_SOFT_HEAD: &str = "mr: paths that open in 2046 or later, by the earliest estimate:";
const LATE_SOFT_WHY: &str = "why: a path that opens that late locks its coins for decades, which is more often a mistyped lock, anchor, delta or shift than a plan";
const LATE_SOFT_OVERRIDE: &str = "override: --accept-late-unlock";
const LATE_HARD_HEAD: &str =
    "mr: paths that open after the year 2140, by the earliest estimate (no flag accepts these):";
const LATE_HARD_WHY: &str = "why: nobody can plan for keys, signers and heirs to spend coins locked past 2140, so this refusal has no override";
const QL_2035418_LINE: &str =
    "slot 0: the @1 path is estimated to open between 2046-01-01 and 2048-01-08 (block 2,035,418)";
const QL_2035417_LINE: &str =
    "slot 0: the @1 path is estimated to open between 2045-12-31 and 2048-01-08 (block 2,035,417)";
const QL_7294905_LINE: &str =
    "slot 0: the @1 path is estimated to open between 2141-01-01 and 2153-01-07 (block 7,294,905)";

/// Asserts that stderr's last lines are exactly `want`.
fn stderr_ends_with(o: &std::process::Output, want: &[&str]) {
    let e = err(o);
    let lines: Vec<&str> = e.lines().collect();
    assert!(
        lines.len() >= want.len() && lines[lines.len() - want.len()..] == *want,
        "stderr does not end with {want:#?}:\n{e}"
    );
}

/// Row 1's refusal (QL(2035418), the soft tier).
fn soft_refusal(o: &std::process::Output) {
    exit(o, 8);
    stderr_ends_with(
        o,
        &[
            LATE_SOFT_HEAD,
            QL_2035418_LINE,
            LATE_SOFT_WHY,
            LATE_SOFT_OVERRIDE,
        ],
    );
}

/// Row 3's refusal (QL(7294905), the hard tier).
fn hard_refusal(o: &std::process::Output) {
    exit(o, 2);
    stderr_ends_with(o, &[LATE_HARD_HEAD, QL_7294905_LINE, LATE_HARD_WHY]);
    lacks(&err(o), "override:");
}

#[test]
fn w14s2_late_unlock_refused() {
    // TRACE: QL(2035418): exit 1; stderr ends with exactly the soft tier's
    // four lines. QL(2035417), one block earlier: exit 0, its slot 0 line on
    // stdout, no "2046 or later" on stderr.
    soft_refusal(&ql(2_035_418, &[]));
    let o = ql(2_035_417, &[]);
    exit(&o, 0);
    has_line(&out(&o), QL_2035417_LINE);
    lacks(&err(&o), "2046 or later");
    // QLE(1135418): the shape's first receivable epoch is 1, and the rule
    // measures at it (whole-diff r1 S2 I-1).
    soft_refusal(&qle("1135418", &[]));
    let o = qle("1135418", &["--accept-late-unlock"]);
    exit(&o, 0);
    has_line(&out(&o), "set id: 6c3ddfa8defefdf2");
    has_line(&out(&o), "card digest: a980e4cda635910a");
}

#[test]
fn w14s2_late_unlock_accepted() {
    // TRACE: QL(2035418) plus `--accept-late-unlock`: exit 0, its set id and
    // digest, row 1's slot 0 line on stdout, nothing about the flag on
    // stderr; QL(7294904) plus the flag: exit 0, its set id and digest;
    // QL(2035417) plus the flag: exit 0, no "--accept-late-unlock" on stderr.
    let o = ql(2_035_418, &["--accept-late-unlock"]);
    exit(&o, 0);
    has_line(&out(&o), "set id: 011e42b3f0bc61f5");
    has_line(&out(&o), "card digest: 74429e2a2e386aac");
    has_line(&out(&o), QL_2035418_LINE);
    lacks(&err(&o), "2046 or later");
    lacks(&err(&o), "--accept-late-unlock");
    let o = ql(7_294_904, &["--accept-late-unlock"]);
    exit(&o, 0);
    has_line(&out(&o), "set id: 48e89dc34860cde7");
    has_line(&out(&o), "card digest: da383e60aa736198");
    let o = ql(2_035_417, &["--accept-late-unlock"]);
    exit(&o, 0);
    lacks(&err(&o), "--accept-late-unlock");
}

#[test]
fn w14s2_late_unlock_after_2140_refused() {
    // TRACE: QL(7294905), with and without the flag: exit 1, stderr ends
    // with exactly the hard tier's three lines and holds no "override:";
    // QL(450000000) plus the flag: exit 1, the refusal's second line the
    // path "estimated to open after the year 9999".
    hard_refusal(&ql(7_294_905, &[]));
    hard_refusal(&ql(7_294_905, &["--accept-late-unlock"]));
    let o = ql(450_000_000, &["--accept-late-unlock"]);
    exit(&o, 2);
    let e = err(&o);
    let lines: Vec<&str> = e.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == LATE_HARD_HEAD)
        .unwrap_or_else(|| panic!("no hard-tier refusal in:\n{e}"));
    assert_eq!(
        lines.get(at + 1),
        Some(&"slot 0: the @1 path is estimated to open after the year 9999 (block 450,000,000)"),
        "{e}"
    );
    // QLE(20000000), with and without the flag: the first receivable epoch
    // is 1 (whole-diff r1 S2 I-1).
    for flags in [&[][..], &["--accept-late-unlock"][..]] {
        let o = qle("20000000", flags);
        exit(&o, 2);
        stderr_ends_with(
            &o,
            &[
                LATE_HARD_HEAD,
                "slot 0: the @1 path is estimated to open between 2386-09-29 and 2424-08-18 (block 20,900,000)",
                LATE_HARD_WHY,
            ],
        );
        lacks(&err(&o), "override:");
    }
}

#[test]
fn w14s2_late_unlock_order() {
    // TRACE: QL(7294905) with `--delta-blocks 1`: the hard tier first, so
    // stderr ends with its three lines and holds no "override:
    // --small-delta"; QL(2035418) with `--delta-blocks 1`: the soft tier
    // last, so stderr ends with "override: --small-delta" and holds no "2046
    // or later".
    let o = run(&ql_args(7_294_905, "1", &[]));
    hard_refusal(&o);
    lacks(&err(&o), "override: --small-delta");
    let o = run(&ql_args(2_035_418, "1", &[]));
    exit(&o, 8);
    stderr_ends_with(&o, &["override: --small-delta"]);
    lacks(&err(&o), "2046 or later");
}

#[test]
fn w14s2_late_unlock_rows() {
    // TRACE: QS25: exit 1, stderr ends with the soft tier's head, slot 1's
    // line (named by its `--slots` file line), the why line and the
    // override line; slot 0's @1 path (2031-12-30) is not listed. QS25 plus
    // the flag: exit 0, its set id and digest.
    let o = qs25(&[]);
    exit(&o, 8);
    stderr_ends_with(
        &o,
        &[
            LATE_SOFT_HEAD,
            "`--slots` line 1 (slot 1): the @1 path is estimated to open between 2055-09-24 and 2058-10-09 (block 2,574,000)",
            LATE_SOFT_WHY,
            LATE_SOFT_OVERRIDE,
        ],
    );
    lacks(&err(&o), "slot 0: the @1 path");
    let o = qs25(&["--accept-late-unlock"]);
    exit(&o, 0);
    has_line(&out(&o), "set id: b84e9a20ec70f63d");
    has_line(&out(&o), "card digest: c53523e1ea4da2d2");
}

/// `upgrade` of `after(<n>)` on regtest at Q's tip (TRACE: `m13b_common::Up`).
fn up_late(n: u64) -> crate::m13b_common::Up {
    let mut u =
        crate::m13b_common::Up::new(&format!("wsh(or_d(pk(@0),and_v(v:pk(@1),after({n}))))"));
    u.network = mr_codec::Network::Regtest;
    u.tip = (973_352, 1_793_000_000);
    u
}

#[test]
fn w14s2_late_unlock_upgrade() {
    // TRACE: `upgrade` of `after(2035418)` on regtest at Q's tip: exit 1,
    // stderr ends with row 1's four lines; plus the flag: exit 0; the same
    // fixture with `after(7294905)`: exit 1, stderr ends with row 3's three
    // lines (slot 0, block 7,294,905), and with the flag still exit 1.
    let o = up_late(2_035_418).run();
    soft_refusal(&o);
    exit(&up_late(2_035_418).with(&["--accept-late-unlock"]).run(), 0);
    hard_refusal(&up_late(7_294_905).run());
    hard_refusal(&up_late(7_294_905).with(&["--accept-late-unlock"]).run());
}

#[test]
fn w14s2_late_unlock_help() {
    // TRACE: `mr create --help` and `mr upgrade --help` each hold the text
    // once, on `--accept-late-unlock`'s entry, listed right after
    // `--accept-anchor`'s.
    const TEXT: &str = "Accept a path that opens in 2046 to 2140 by the earliest estimate";
    for verb in ["create", "upgrade"] {
        let o = run(&s(&[verb, "--help"]));
        exit(&o, 0);
        let t = out(&o);
        assert_eq!(t.matches(TEXT).count(), 1, "{verb}:\n{t}");
        let lines: Vec<&str> = t.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.trim() == "--accept-anchor")
            .unwrap_or_else(|| panic!("no --accept-anchor in {verb} --help"));
        // The entry is the flag's line then its text line, the next entry
        // right after.
        assert_eq!(lines[at + 2].trim(), "--accept-late-unlock", "{verb}");
        assert_eq!(lines[at + 3].trim(), TEXT, "{verb}");
    }
}

#[test]
fn w14s2_late_unlock_remint() {
    // TRACE: QL(2035418) plus `--accept-late-unlock`: alice's kit notes'
    // re-mint item names `--accept-late-unlock` among the consent flags the
    // run was given. Run what the item prints: its inputs (the verb, the
    // template, each valued flag, `--no-other-cards-on-these-paths` and the
    // consent flags, all taken from the item's backticked spans; the network,
    // the keys and the seeds are the holder's, typed) give exit 0 with row
    // 2's set id and digest, and without the consent flags exit 1 with row
    // 1's refusal.
    let o = ql(2_035_418, &["--accept-late-unlock"]);
    exit(&o, 0);
    let made = crate::fj1_common::Made {
        args: Vec::new(),
        stdout: out(&o),
        stderr: err(&o),
        strings: Vec::new(),
        digest: String::new(),
        set_id: String::new(),
    };
    let notes = made.notes("alice");
    let item = notes
        .iter()
        .find(|l| l.starts_with("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint item in alice's notes:\n{}", notes.join("\n")));
    let head = "the consent flags (";
    let at = item
        .find(head)
        .unwrap_or_else(|| panic!("no consent flags in the item:\n{item}"))
        + head.len();
    let list = &item[at..at + item[at..].find(')').expect("a closed consent list")];
    let consents: Vec<String> = list
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    assert!(
        consents.iter().any(|f| f == "--accept-late-unlock"),
        "the item's consent flags are {consents:?}"
    );
    let printed: Vec<String> = item
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    for with in [true, false] {
        let mut a: Vec<String> = Vec::new();
        for call in printed.iter().filter(|x| x.starts_with("mr create")) {
            a.extend(call.split_whitespace().skip(1).map(str::to_owned));
        }
        a.extend(printed.iter().filter(|x| x.starts_with("wsh(")).cloned());
        for flag in printed
            .iter()
            .filter(|x| x.starts_with("--") && x.contains(' ') && !consents.contains(x))
        {
            a.extend(flag.split_whitespace().map(str::to_owned));
        }
        a.extend(
            printed
                .iter()
                .filter(|x| *x == "--no-other-cards-on-these-paths")
                .cloned(),
        );
        if with {
            for flag in &consents {
                a.extend(flag.split_whitespace().map(str::to_owned));
            }
        }
        a.extend(s(&["--network", "regtest"]));
        a.extend(q_inputs());
        let o = run(&a);
        if with {
            exit(&o, 0);
            has_line(&out(&o), "set id: 011e42b3f0bc61f5");
            has_line(&out(&o), "card digest: 74429e2a2e386aac");
        } else {
            soft_refusal(&o);
        }
    }
}

// ---- step 2: the token `executor`, one person in several roles ----

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// stderr's last non-empty line.
fn last_err(o: &std::process::Output) -> String {
    err(o).trim_end().lines().last().unwrap_or("").to_owned()
}

/// TRACE fixture X (signet; seeds A, H, I; the mr-batch-2 block's), with the
/// roles `rs` and then `extra` in place of its `--heir-card carol=open`.
fn x_run(rs: &[&str], extra: &[&str]) -> std::process::Output {
    let mut a = vec!["--seeds".to_owned()];
    a.extend(['A', 'H', 'I'].map(crate::p13s_items::s1_ms1));
    a.extend(crate::p13s_items::s1_keys(&['A', 'H', 'I']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(crate::p13s_items::s1_roles(rs));
    a.extend(s(extra));
    crate::p13s_items::s1_create(&a)
}

/// X's own roles.
const X_ROLES: [&str; 3] = ["alice=creator:A", "bob=cosigner:H", "carol=heir:I"];

/// X's own `--heir-card`.
const X_HEIR_CARD: [&str; 2] = ["--heir-card", "carol=open"];

/// TRACE fixture TS: X's command with the roles `alice=creator:A`,
/// `bob=heir:H` and `bob=cosigner:I`, no `--heir-card`, then `extra` roles.
fn ts_run(extra: &[&str]) -> std::process::Output {
    let mut rs = vec!["alice=creator:A", "bob=heir:H", "bob=cosigner:I"];
    rs.extend_from_slice(extra);
    x_run(&rs, &[])
}

/// A `create` run's stdout read as a [`crate::fj1_common::Made`] for its
/// kit blocks (no card is decoded).
fn kits_of(o: &std::process::Output) -> crate::fj1_common::Made {
    crate::fj1_common::Made {
        args: Vec::new(),
        stdout: out(o),
        stderr: err(o),
        strings: Vec::new(),
        digest: String::new(),
        set_id: String::new(),
    }
}

#[test]
fn w14s2_role_unknown_text() {
    // TRACE: X's command with `--role carol=boss:I` in place of carol's:
    // exit 1, stderr's last line exactly the five-token text.
    let o = x_run(
        &["alice=creator:A", "bob=cosigner:H", "carol=boss:I"],
        &X_HEIR_CARD,
    );
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--role` value 3: unknown role (creator, heir, cosigner, executor or helper); write `--role NAME=ROLE[:LETTERS]`"
    );
}

#[test]
fn w14s2_role_no_role_refusal() {
    // TRACE: X's command with no `--role`: exit 1, stderr's last line
    // exactly the new list; U1's `upgrade` with no `--role`: the same with
    // "upgrade needs".
    let o = x_run(&[], &X_HEIR_CARD);
    exit(&o, 64);
    assert_eq!(
        last_err(&o),
        "mr: create needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper"
    );
    let o = u1_upgrade(&[]);
    exit(&o, 64);
    assert_eq!(
        last_err(&o),
        "mr: upgrade needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper"
    );
}

/// TRACE fixture U1 (signet md1): `md encode
/// "wsh(and_v(v:pk(@0/48'/1'/0'/2'/<0;1>/*),after(1260000)))" --key @0=<H's
/// tpub at m/48'/1'/0'/2'> --fingerprint @0=0d9250da --network signet`,
/// built in process as the mr-batch-2 block's U is.
fn u1_md1() -> Vec<String> {
    let h = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &[0x7f; 32],
        "",
    )
    .expect("seed H");
    let xpub = h
        .xpub_at(
            &"m/48'/1'/0'/2'".parse().expect("path"),
            mr_codec::Network::Signet,
        )
        .expect("xpub");
    let cmd = format!(
        "md encode \"wsh(and_v(v:pk(@0/48'/1'/0'/2'/<0;1>/*),after(1260000)))\" --key @0={xpub} --fingerprint @0=0d9250da --network signet"
    );
    crate::fh_items::md_encode_in_process(&cmd).expect("md encode")
}

/// U1's `upgrade`: `mr upgrade <U1> --network signet <tip>
/// --no-other-cards-on-these-paths --preset none --delta-blocks 52560
/// --seat-map H` and `rs` as its `--role` values.
fn u1_upgrade(rs: &[&str]) -> std::process::Output {
    u1_upgrade_extra(rs, &[])
}

/// [`u1_upgrade`] with `extra` after the roles.
fn u1_upgrade_extra(rs: &[&str], extra: &[&str]) -> std::process::Output {
    let mut a = vec!["upgrade".to_owned()];
    a.extend(u1_md1());
    a.extend(s(&["--network", "signet"]));
    a.extend(crate::p13s_items::S1_TIP.map(str::to_owned));
    a.extend(s(&[
        "--no-other-cards-on-these-paths",
        "--preset",
        "none",
        "--delta-blocks",
        "52560",
        "--seat-map",
        "H",
    ]));
    a.extend(crate::p13s_items::s1_roles(rs));
    a.extend(s(extra));
    run(&a)
}

/// The cheap hot wallet line a kit without an heir path prints (QOH plus
/// `--hot-child A:24 --first-hot-child A`).
const HOT_WALLET_NOTE: &str = "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0";

/// QOH's command with the roles `rs` plus `--hot-child A:24
/// --first-hot-child A`, the device's name on stdin.
fn qoh_hot(rs: &[&str]) -> std::process::Output {
    crate::m13a_common::run_with_stdin(
        &qoh_roles_args(
            "regtest",
            rs,
            &["--hot-child", "A:24", "--first-hot-child", "A"],
        ),
        DEV,
    )
}

#[test]
fn w14s2_role_multi_duplicate() {
    // TRACE: TS plus `--role bob=heir:H`: exit 1, stderr's last line exactly
    // the duplicate's text per (name, role); today's "two `--role` values
    // for bob: one per participant" is gone.
    let o = ts_run(&["bob=heir:H"]);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: two `--role` values for bob as heir: list every letter in one value"
    );
    lacks(&err(&o), "one per participant");
}

#[test]
fn w14s2_role_multi_duplicate_cosigner_token() {
    // Plan row (spec §5c *One person, several roles*, MD-P2): X plus
    // `--role bob=cosigner:H`, and plus `--role bob=co-signer:H`: exit 1,
    // stderr's last line exactly "mr: two `--role` values for bob as
    // cosigner: list every letter in one value" (the token, whatever
    // spelling was typed).
    for second in ["bob=cosigner:H", "bob=co-signer:H"] {
        let mut rs = X_ROLES.to_vec();
        rs.push(second);
        let o = x_run(&rs, &X_HEIR_CARD);
        exit(&o, 2);
        assert_eq!(
            last_err(&o),
            "mr: two `--role` values for bob as cosigner: list every letter in one value",
            "{second}"
        );
    }
}

#[test]
fn w14s2_executor_no_heir_checks() {
    // Plan row (spec §5c *Kits by role*, "It takes none of the heir's
    // checks."): QOH with `--role bob=executor:A,H` in place of
    // `bob=heir:H`: exit 0, set id 3a2f6bbf0a43175a (roles are not on the
    // card), stdout holding the line "kit bob (executor):"; control, `--role
    // bob=heir:A,H`: exit 1, the every-seat refusal.
    let o = run(&qoh_roles_args(
        "regtest",
        &["alice=creator:A", "bob=executor:A,H"],
        &[],
    ));
    exit(&o, 0);
    has_line(&out(&o), "set id: 3a2f6bbf0a43175a");
    has_line(&out(&o), "kit bob (executor):");
    let o = run(&qoh_roles_args(
        "regtest",
        &["alice=creator:A", "bob=heir:A,H"],
        &[],
    ));
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: heir bob's kit would hold every seat: the heir never holds every seed"
    );
}

#[test]
fn w14s2_executor_hot_child_note() {
    // Plan row (spec §7 `create`, "and so does the note of an executor
    // without letters"; stage 2 spec r3 S1 M-2's fix): QOH plus
    // `--hot-child A:24 --first-hot-child A` and `--role dave=executor`:
    // exit 0; dave's kit notes hold the cheap hot wallet line without the
    // "list the hot child" clause and no line holding
    // "`dave=executor:hot`".
    let o = qoh_hot(&["alice=creator:A", "bob=heir:H", "dave=executor"]);
    exit(&o, 0);
    let notes = kits_of(&o).notes("dave");
    assert!(notes.iter().any(|n| n == HOT_WALLET_NOTE), "{notes:#?}");
    assert!(
        !notes.iter().any(|n| n.contains("`dave=executor:hot`")),
        "{notes:#?}"
    );
}

#[test]
fn w14s2_move_step2_executor_runs() {
    // TRACE: YE (Y's command with `--role bob=executor:G` in place of
    // `bob=cosigner:G`): the order of a move's step (2) is Y's, which
    // `p13s_move_step2_text` pins, with "(a helper's, or an executor's
    // without letters)". Run what you print: at bob's YE kit (an executor
    // with letters, seed G; his plates for @0 and @2 and his values) the
    // closing checklist's line beginning "each co-signer, each executor with
    // letters," filled: exit 0, "verify: passed"; at dave's YDE kit (an
    // executor without letters) the step's seedless command filled as
    // `p13s_move_step2_helper_runs` fills it: exit 0.
    use crate::p13s_items::{s1_checklist_line, s1_last, s1_ms1, s1_printed, s1_run, s1_step2};
    let x = crate::p13s_items::s1_x();
    let y = crate::p13s_items::s1_y(&x, &[]);
    let ye =
        crate::p13s_items::s1_y_roles(&x, &["alice=creator:P", "bob=executor:G", "carol=heir:J"]);
    let step = s1_step2(&ye);
    assert_eq!(step, s1_step2(&y), "YE's step (2) is Y's");
    holds(
        &step,
        "or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network signet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only",
    );
    let card = crate::m13a_common::card_strings(&ye);
    let plates = crate::jf8_runprint::kit_plates(&ye, "bob");
    let values = crate::jf8_runprint::kit_values(&ye, "bob");
    assert_eq!(
        (plates.len(), values.len()),
        (2, 2),
        "{plates:?} {values:?}"
    );
    let line = s1_checklist_line(&ye, "each co-signer, each executor with letters, ");
    let v = s1_run(&s1_printed(
        &line,
        &[
            ("MR1_CARD", card),
            ("THEIR_OWN_SEED", vec![s1_ms1('G')]),
            ("THEIR_KIT_MK1_PLATES", plates),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ));
    exit(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
    // Dave, an executor without letters: a helper's kit.
    let yde = crate::p13s_items::s1_y_roles(
        &x,
        &[
            "alice=creator:P",
            "bob=cosigner:G",
            "carol=heir:J",
            "dave=executor",
        ],
    );
    let step = s1_step2(&yde);
    let at = step
        .find("or, at a kit that holds none (a helper's, or an executor's without letters), ")
        .expect("the seedless form");
    let plates = crate::jf8_runprint::kit_plates(&yde, "dave");
    let values = crate::jf8_runprint::kit_values(&yde, "dave");
    assert_eq!(
        (plates.len(), values.len()),
        (3, 3),
        "{plates:?} {values:?}"
    );
    let v = s1_run(&s1_printed(
        &step[at..],
        &[
            ("MR1_CARD", crate::m13a_common::card_strings(&yde)),
            ("THEIR_KIT_PLATES", plates),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ));
    exit(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
}

// ---- step 3: the refuges block and tables ----

/// Kit `header`'s notes ("kit bob (co-signer):" and so on), each with its four-space
/// indent removed.
fn notes_at(o: &std::process::Output, header: &str) -> Vec<String> {
    let t = out(o);
    let ls: Vec<&str> = t.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == header)
        .unwrap_or_else(|| panic!("no {header:?} in:\n{t}"));
    let block: Vec<&str> = ls[at + 1..]
        .iter()
        .copied()
        .take_while(|l| l.starts_with("  "))
        .collect();
    let n = block
        .iter()
        .position(|l| *l == "  notes:")
        .unwrap_or_else(|| panic!("{header} has no notes"));
    block[n + 1..]
        .iter()
        .map(|l| l.strip_prefix("    ").unwrap_or(l).to_owned())
        .collect()
}

/// TRACE fixture RG2: `root_fixtures::j3b()`'s run (roots FX3, root 1, and
/// FX4, root 2; seat map B,C,E,D,F,H,G) with the roles `alice=creator:B,C,E`,
/// `bob=heir:D`, `carol=heir:G`, `dana=heir:F` and `erin=heir:H`.
pub(crate) fn rg2() -> crate::fj1_common::Made {
    let mut j = crate::root_fixtures::j3b();
    j.roles = [
        "alice=creator:B,C,E",
        "bob=heir:D",
        "carol=heir:G",
        "dana=heir:F",
        "erin=heir:H",
    ]
    .map(str::to_owned)
    .to_vec();
    let stdin = j.stdin(&[]);
    crate::fj2_common::create_in(&crate::fj2_common::journey_args(j), &stdin)
}

/// A [`crate::fj1_common::Made`]'s printed streams as a process output.
fn as_output(m: &crate::fj1_common::Made) -> std::process::Output {
    std::process::Output {
        status: std::process::ExitStatus::default(),
        stdout: m.stdout.clone().into_bytes(),
        stderr: m.stderr.clone().into_bytes(),
    }
}

/// The headers of every kit of `o` ("kit alice (creator):").
fn kit_headers(o: &std::process::Output) -> Vec<String> {
    out(o)
        .lines()
        .filter(|l| l.starts_with("kit ") && l.ends_with("):") && !l.contains(", ms1 plate"))
        .map(str::to_owned)
        .collect()
}

/// The refuges block of a kit's notes: from "this card holds " to the line
/// before the first of AT72, AT52 and AT73 (which the block must be right
/// before).
fn block_of(notes: &[String]) -> Vec<String> {
    let at = notes
        .iter()
        .position(|l| l.starts_with("this card holds "))
        .unwrap_or_else(|| panic!("no refuges block in:\n{}", notes.join("\n")));
    let end = notes[at..]
        .iter()
        .position(|l| {
            l == mr_codec::lost_text::AT72
                || l.starts_with("If any plate or signer of yours is lost or stolen")
                || l.contains("'s journal is kept with ")
        })
        .unwrap_or_else(|| {
            panic!(
                "no AT72, AT52 or AT73 after the block in:\n{}",
                notes.join("\n")
            )
        });
    notes[at..at + end].to_vec()
}

/// Asserts that every kit of `o` has a refuges block holding `line`.
fn every_block_holds(o: &std::process::Output, line: &str) {
    for h in kit_headers(o) {
        let b = block_of(&notes_at(o, &h));
        assert!(
            b.iter().any(|l| l == line),
            "{h}: no {line:?} in:\n{}",
            b.join("\n")
        );
    }
}

/// X's shape 0 display id.
fn display_id(o: &std::process::Output, network: mr_codec::Network) -> String {
    crate::m13a_common::minted(o, network)
        .shape(0)
        .expect("shape 0")
        .display_hex()
}

/// X's tables, in the order a kit's block prints them.
const X_IAT: [&str; 5] = [
    "  who holds each key of refuge 0:",
    "    person | role | seed | @i | spending paths it signs",
    "    alice | creator | A (own) | @0 | 1",
    "    bob | cosigner | H (own) | @1 | 1",
    "    carol | heir | I (own) | @2 | 1",
];

const X_ALONE_HEAD: &str = "  who can spend refuge 0 alone, counting every seed a person holds or can regrow from a plate they hold (epoch 0):";

#[test]
fn w14s2_refuges_block_text() {
    // TRACE: X: every kit's notes hold, in this order and right before the
    // first of AT72, AT52 and AT73 the kit prints, the opening line, the
    // refuge line, the path line, then the @i table and the alone-spend
    // table.
    let o = x_run(&X_ROLES, &X_HEIR_CARD);
    exit(&o, 0);
    let id = display_id(&o, mr_codec::Network::Signet);
    let headers = kit_headers(&o);
    assert_eq!(headers.len(), 3, "{headers:?}");
    for h in &headers {
        let b = block_of(&notes_at(&o, h));
        assert_eq!(
            b[..3],
            [
                "this card holds 1 refuge: each refuge is a separate wallet with its own addresses; the spending paths listed under a refuge are alternatives inside that one wallet".to_owned(),
                format!("refuge 0 (shape 0, id {id}): 1 spending path"),
                "  spending path 1: 2 of @0 (alice), @1 (bob) and @2 (carol), any time".to_owned(),
            ],
            "{h}"
        );
        assert_eq!(b[3..3 + X_IAT.len()], X_IAT, "{h}: the @i table follows");
        assert_eq!(
            b[3 + X_IAT.len()],
            X_ALONE_HEAD,
            "{h}: then the alone-spend table"
        );
    }
    // Where it sits: AT72 follows it in alice's kit, AT52 in bob's, AT73 in
    // carol's.
    let n = notes_at(&o, "kit alice (creator):");
    let at = n
        .iter()
        .position(|l| l == mr_codec::lost_text::AT72)
        .expect("AT72");
    assert!(n[..at].iter().any(|l| l.starts_with("this card holds ")));
    let n = notes_at(&o, "kit bob (co-signer):");
    assert!(
        n.iter()
            .any(|l| l.starts_with("If any plate or signer of yours is lost or stolen"))
    );
    let n = notes_at(&o, "kit carol (heir):");
    let last = n.last().expect("notes");
    assert!(last.contains("'s journal is kept with "), "{last}");
}

/// Signet's `create` of `template` with the fixed signet tip, no preset, and
/// `rest`, nothing on stdin (`p13s_items::s1_create` with another template).
fn signet_create(template: &str, rest: &[String]) -> std::process::Output {
    let mut a = s(&["create", template, "--network", "signet"]);
    a.extend(crate::p13s_items::S1_TIP.map(str::to_owned));
    a.extend(s(&["--preset", "none"]));
    a.extend(rest.iter().cloned());
    crate::m13a_common::run_with_stdin(&a, "")
}

/// XQ and XG: X's command with seeds A, H, I, P (four seats), the roles
/// alice (creator), bob, carol and dave (co-signers), no `--heir-card`.
fn xq_run(template: &str) -> std::process::Output {
    let mut a = vec!["--seeds".to_owned()];
    a.extend(['A', 'H', 'I', 'P'].map(crate::p13s_items::s1_ms1));
    a.extend(crate::p13s_items::s1_keys(&['A', 'H', 'I', 'P']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(crate::p13s_items::s1_roles(&[
        "alice=creator:A",
        "bob=cosigner:H",
        "carol=cosigner:I",
        "dave=cosigner:P",
    ]));
    signet_create(template, &a)
}

#[test]
fn w14s2_refuges_block_who_forms() {
    // TRACE: XQ (`wsh(and_v(v:pk(@0),multi(2,@1,@2,@3)))`): set id
    // 745886b686eba9c4; every kit's block holds "@0 (alice) with 2 of @1
    // (bob), @2 (carol) and @3 (dave)" and no line holding "3 of @0". XG
    // (`wsh(and_v(v:multi(1,@0,@1),multi(1,@2,@3)))`): set id
    // 240282bd0ba47688; the "at least 2 of them" form. RA: "@0 (alice) and
    // @2 (gina) together".
    let o = xq_run("wsh(and_v(v:pk(@0),multi(2,@1,@2,@3)))");
    exit(&o, 0);
    has_line(&out(&o), "set id: 745886b686eba9c4");
    every_block_holds(
        &o,
        "  spending path 1: @0 (alice) with 2 of @1 (bob), @2 (carol) and @3 (dave), any time",
    );
    for h in kit_headers(&o) {
        for l in block_of(&notes_at(&o, &h)) {
            lacks(&l, "3 of @0");
        }
    }
    let o = xq_run("wsh(and_v(v:multi(1,@0,@1),multi(1,@2,@3)))");
    exit(&o, 0);
    has_line(&out(&o), "set id: 240282bd0ba47688");
    every_block_holds(
        &o,
        "  spending path 1: @0 (alice), @1 (bob), @2 (carol) and @3 (dave), at least 2 of them as its script requires (the alone-spend table below gives who signs it with whom), any time",
    );
    let rn = crate::fj2_common::rn();
    let ra = crate::fj2_common::ra(&rn);
    let o = as_output(&ra);
    every_block_holds(
        &o,
        "  spending path 1: @0 (alice) and @2 (gina) together, any time",
    );
}

#[test]
fn w14s2_iat_table() {
    // TRACE: X's @i table; RN's (grown from root 1, with the index); RA's
    // (grown from root 1 on an earlier card; no row for @1, which its shape
    // does not use).
    let o = x_run(&X_ROLES, &X_HEIR_CARD);
    exit(&o, 0);
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        let at = b.iter().position(|l| l == X_IAT[0]).expect("the @i table");
        assert_eq!(b[at..at + X_IAT.len()], X_IAT, "{h}");
    }
    let rn = crate::fj2_common::rn();
    let o = as_output(&rn);
    for l in [
        "    alice | creator | B (grown from root 1, index 274,147) | @0 | 1",
        "    alice | creator | D (grown from root 1, index 274,131) | @1 | 2",
        "    bob | heir | D (grown from root 1, index 274,131) | @1 | 2",
    ] {
        every_block_holds(&o, l);
    }
    let ra = crate::fj2_common::ra(&rn);
    let o = as_output(&ra);
    for l in [
        "    alice | creator | B (grown from root 1 on an earlier card) | @0 | 1",
        "    gina | cosigner | G (own) | @2 | 1",
    ] {
        every_block_holds(&o, l);
    }
    for h in kit_headers(&o) {
        for l in block_of(&notes_at(&o, &h)) {
            assert!(!l.contains("| @1 |"), "{h}: a row for @1: {l}");
        }
    }
}

#[test]
fn w14s2_alone_spend_table() {
    // TRACE: X's alone-spend table; QOH's; RN's; X plus `--role dave=helper`:
    // "dave | signs nothing".
    let o = x_run(&X_ROLES, &X_HEIR_CARD);
    exit(&o, 0);
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        let at = b
            .iter()
            .position(|l| l == X_ALONE_HEAD)
            .expect("the alone-spend table");
        assert_eq!(
            b[at + 1..at + 5],
            [
                "    person | spending path 1",
                "    alice | with bob, any time",
                "    bob | with alice, any time",
                "    carol | with alice, any time",
            ],
            "{h}"
        );
    }
    let o = qoh(&[]);
    every_block_holds(&o, "    alice | alone, any time | never");
    every_block_holds(
        &o,
        "    bob | never | alone, estimated to open between 2031-12-30 and 2032-07-16 (block 1,260,000)",
    );
    let rn = crate::fj2_common::rn();
    let o = as_output(&rn);
    every_block_holds(
        &o,
        "    alice | alone, any time | alone, 52,560 blocks (328 to 402 days) after each deposit",
    );
    every_block_holds(
        &o,
        "    bob | never | alone, 52,560 blocks (328 to 402 days) after each deposit",
    );
    let mut rs = X_ROLES.to_vec();
    rs.push("dave=helper");
    let o = x_run(&rs, &X_HEIR_CARD);
    exit(&o, 0);
    every_block_holds(&o, "    dave | signs nothing");
}

#[test]
fn w14s2_alone_spend_needs_line() {
    // TRACE: TS: every kit's block holds, after refuge 0's alone-spend table
    // (whose bob row reads "bob | alone, any time"), "spending path 1 of
    // refuge 0 needs 2 keys, yet bob alone can spend it: bob holds seeds H
    // and I"; RG2's block, under refuge 0, the creator's root-plate reason.
    let o = ts_run(&[]);
    exit(&o, 0);
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        let at = b
            .iter()
            .position(|l| l == X_ALONE_HEAD)
            .expect("the alone-spend table");
        assert!(
            b[at..].iter().any(|l| l == "    bob | alone, any time"),
            "{h}"
        );
        assert!(
            b[at..].iter().any(|l| l
                == "  spending path 1 of refuge 0 needs 2 keys, yet bob alone can spend it: bob holds seeds H and I"),
            "{h}: {b:#?}"
        );
    }
    let o = as_output(&rg2());
    every_block_holds(
        &o,
        "  spending path 1 of refuge 0 needs 2 keys, yet alice alone can spend it: alice holds root 1's plate, which regrows seed C; alice holds root 2's plate, which regrows seed E",
    );
}

/// OC (TRACE): the 16-seat card of whole-diff r1 S1 I-1, a template past the
/// signing-set cap: an 8-of-15 council in a `thresh` with the holder of
/// `@15` and a relative lock. Seeds A to P (24 words, seed `l` at seat
/// `l - A`), Q's tip and flags on regtest, `--hot-cold-seed`, the roles
/// `alice=creator:A,B,C,D,E,F,G,H,P`, `ivan=heir:I` and the co-signers
/// judy (J), ken (K), lee (L), mia (M), ned (N) and olga (O).
fn oc_run() -> std::process::Output {
    let template = format!(
        "wsh(thresh(2,multi(8,{}),a:pk(@15),sln:older(1000)))",
        (0..15)
            .map(|i| format!("@{i}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let letters: Vec<char> = ('A'..='P').collect();
    let mut a = s(&["create", &template]);
    a.extend(q_flags("regtest"));
    let seeds: Vec<String> = letters
        .iter()
        .enumerate()
        .map(|(i, l)| crate::fj1_common::words(*l, i))
        .collect();
    a.extend(s(&["--seeds", &seeds.join(",")]));
    a.push("--keys".to_owned());
    for (i, l) in letters.iter().enumerate() {
        a.push(crate::fj1_common::key(*l, i as u8, 0));
    }
    a.extend(crate::fj1_common::roles(&[
        "alice=creator:A,B,C,D,E,F,G,H,P",
        "ivan=heir:I",
        "judy=cosigner:J",
        "ken=cosigner:K",
        "lee=cosigner:L",
        "mia=cosigner:M",
        "ned=cosigner:N",
        "olga=cosigner:O",
    ]));
    a.push("--hot-cold-seed".to_owned());
    run(&a)
}

#[test]
fn w14s2_alone_spend_over_cap() {
    // TRACE: OC (the signing sets of path 1 are past the cap, so the tree
    // answers): exit 0; every kit's refuges block, after refuge 0's
    // alone-spend table, holds alice's row "    alice | alone, any time |
    // alone, 6 days after each deposit" (she holds 9 of path 1's 16 keys and
    // path 2's @15), ivan's row beginning "    ivan | with alice, any time |
    // ", path 1's "at least 9 of them" and path 2's "at least 1 of them", and
    // the line "  spending path 1 of refuge 0 needs 9 keys, yet alice alone
    // can spend it: alice holds seeds A, B, C, D, E, F, G, H and P".
    let o = oc_run();
    exit(&o, 0);
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        let at = b
            .iter()
            .position(|l| l.starts_with("  who can spend refuge 0 alone"))
            .unwrap_or_else(|| panic!("{h}: no alone-spend table in:\n{}", b.join("\n")));
        let t = &b[at..];
        assert!(
            t.iter()
                .any(|l| l == "    alice | alone, any time | alone, 1,000 blocks (6 to 8 days) after each deposit"),
            "{h}: alice's row in:\n{}",
            b.join("\n")
        );
        assert!(
            t.iter()
                .any(|l| l.starts_with("    ivan | with alice, any time | ")),
            "{h}: ivan's row in:\n{}",
            b.join("\n")
        );
        assert!(
            t.iter().any(|l| l
                == "  spending path 1 of refuge 0 needs 9 keys, yet alice alone can spend it: alice holds seeds A, B, C, D, E, F, G, H and P"),
            "{h}: the needs line in:\n{}",
            b.join("\n")
        );
        let path = |n: usize| {
            b[..at]
                .iter()
                .find(|l| l.starts_with(&format!("  spending path {n}: ")))
                .unwrap_or_else(|| panic!("{h}: no path {n} in:\n{}", b.join("\n")))
        };
        holds(path(1), ", at least 9 of them as its script requires (");
        holds(path(2), ", at least 1 of them as its script requires (");
    }
}

#[test]
fn w14s2_role_multi_kits() {
    // TRACE: TS: exit 0; two kits for bob, headed "kit bob (heir):" (ms1
    // plates seed H, sealed with its bag) and "kit bob (co-signer):" (ms1
    // plates seed I); the plate lines read "kit bob (heir), ms1 plate of
    // seed H: ..." and "kit bob (co-signer), ms1 plate of seed I: ..."; the
    // mk1 plate lines' tails read "(kits bob (heir), bob (co-signer): one
    // plate each)", "(kits alice, bob (co-signer): one plate each)" and
    // "(kits alice, bob (heir): one plate each)"; alice's lines keep "kit
    // alice"; the alone-spend table has one row for bob.
    let o = ts_run(&[]);
    exit(&o, 0);
    let t = out(&o);
    let ls: Vec<&str> = t.lines().collect();
    let heir = ls
        .iter()
        .position(|l| *l == "kit bob (heir):")
        .expect("bob's heir kit");
    assert_eq!(ls[heir + 1], "  ms1 plates: seed H");
    let cosigner = ls
        .iter()
        .position(|l| *l == "kit bob (co-signer):")
        .expect("bob's co-signer kit");
    assert_eq!(ls[cosigner + 1], "  ms1 plates: seed I");
    assert!(
        ls[heir + 1..]
            .iter()
            .take_while(|l| l.starts_with("  "))
            .any(|l| l.starts_with("  bag label: ")),
        "a bag for the heir kit at line {heir}"
    );
    has_line(&t, "kit alice (creator):");
    holds(&t, "kit bob (heir), ms1 plate of seed H: ");
    holds(&t, "kit bob (co-signer), ms1 plate of seed I: ");
    let mut named = 0;
    for l in ls
        .iter()
        .filter(|l| l.starts_with("kit mk1 plate for seat "))
    {
        let holders = l.rsplit_once(" (kit").expect("holders").1;
        for part in holders.trim_start_matches('s').split(", ") {
            let part = part.trim_start();
            if part.starts_with("bob") {
                named += 1;
                assert!(
                    part.starts_with("bob (heir)") || part.starts_with("bob (co-signer)"),
                    "{l}"
                );
            }
        }
    }
    assert!(named >= 2, "bob's kits are named on the mk1 plate lines");
    let b = block_of(&notes_at(&o, "kit alice (creator):"));
    let at = b
        .iter()
        .position(|l| l == X_ALONE_HEAD)
        .expect("the alone-spend table");
    assert_eq!(
        b[at..]
            .iter()
            .filter(|l| l.starts_with("    bob | "))
            .count(),
        1,
        "one row for bob"
    );
}

#[test]
fn w14s2_refuges_block_time_lock() {
    // Plan row (spec §5c *The refuges in the kit notes*, "its latest time lock
    // above the tip's time"): QT: exit 0, set id 802ecf6653fef511; every kit's
    // block holds the lockless first path and the time-locked second one.
    let template = "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(1900000000))))";
    let mut a = s(&["create", template, "--delta-seconds", "31536000"]);
    a.extend(q_flags("regtest"));
    a.extend(q_inputs());
    a.extend(s(&["--role", "alice=creator:A", "--role", "bob=heir:H"]));
    let o = run(&a);
    exit(&o, 0);
    has_line(&out(&o), "set id: 802ecf6653fef511");
    every_block_holds(&o, "  spending path 1: @0 (alice) alone, any time");
    every_block_holds(
        &o,
        "  spending path 2: @1 (bob) alone, from 2030-03-17 (time lock)",
    );
}

// ---- step 4: a refuge the creator holds no seat of ----

/// The removed consent flag, given to the parser in the flag rows.
const C2: &str = "--accept-creator-cannot-spend";

/// A flag row: exit 2, stderr's first line exactly "error: unexpected
/// argument at position `p` (not echoed)", no card on stdout.
fn flag_refused(o: &std::process::Output, p: usize) {
    exit(o, 64);
    assert_eq!(
        err(o).lines().next().unwrap_or(""),
        format!("error: unexpected argument at position {p} (not echoed)"),
        "{}",
        err(o)
    );
    assert!(!out(o).contains("card:"), "{}", out(o));
}

/// W-LOUD's text for alice, refuge `refuge` (`<k><q>`, e.g. `1 "Bob's"`).
fn w_loud_text(refuge: &str) -> String {
    format!(
        "refuge {refuge} has no seat of creator alice's, and no spending path of it has only seeds alice can regrow from a plate in alice's kit: once it is funded, alice can never spend it or take it back"
    )
}

/// W-LOUD's warning for `refuge` is on stderr once (behind "warning: ") and
/// in alice's kit notes on stdout once (without it).
fn warned_once(o: &std::process::Output, refuge: &str) {
    let t = w_loud_text(refuge);
    let e = err(o);
    let w = format!("warning: {t}");
    assert_eq!(e.lines().filter(|l| *l == w).count(), 1, "stderr:\n{e}");
    let n = format!("    {t}");
    let so = out(o);
    assert_eq!(so.lines().filter(|l| *l == n).count(), 1, "stdout:\n{so}");
}

/// No refusal remnants on stderr: no "why:" line, no "mr: refuge" line, no
/// "too)" bracket.
fn no_refusal_lines(o: &std::process::Output) {
    let e = err(o);
    assert!(
        !e.lines()
            .any(|l| l.starts_with("why:") || l.starts_with("mr: refuge") || l.contains("too)")),
        "{e}"
    );
}

#[test]
fn w14s2_role_trailing_colons() {
    // TRACE: X's command plus `--role dave=executor:`: the executor's trailing-colon text; X with
    // `alice=creator:`: the creator's own words; controls unchanged:
    // `bob=cosigner:` the letters-mandatory text, X plus `--role
    // dave=helper:` the helper's text.
    let mut rs = X_ROLES.to_vec();
    rs.push("dave=executor:");
    let o = x_run(&rs, &X_HEIR_CARD);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--role` value 4: a trailing `:` with no letters (an executor without letters lists none: write `dave=executor`); write `--role NAME=ROLE[:LETTERS]`"
    );
    let o = x_run(
        &["alice=creator:", "bob=cosigner:H", "carol=heir:I"],
        &X_HEIR_CARD,
    );
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: role alice=creator: a trailing `:` with no letters: write `alice=creator:LETTERS` for the seeds alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`"
    );
    let o = x_run(
        &["alice=creator:A", "bob=cosigner:", "carol=heir:I"],
        &X_HEIR_CARD,
    );
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: role bob=cosigner lists no seed: its letters are mandatory (`bob=cosigner:LETTERS`)"
    );
    let mut rs = X_ROLES.to_vec();
    rs.push("dave=helper:");
    let o = x_run(&rs, &X_HEIR_CARD);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--role` value 4: a trailing `:` with no letters (a helper lists none: write `dave=helper`); write `--role NAME=ROLE[:LETTERS]`"
    );
}

#[test]
fn w14s2_role_no_creator_text() {
    // TRACE: X's command with `alice=cosigner:A` in place of alice's role:
    // exit 1, stderr's last line exactly the remedy with the bare form.
    let o = x_run(
        &["alice=cosigner:A", "bob=cosigner:H", "carol=heir:I"],
        &X_HEIR_CARD,
    );
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: no role is the creator: add `--role NAME=creator:LETTERS`, or, when `--root` or `--root-letters` lets the creator regrow a spending path of every refuge, `--role NAME=creator`"
    );
}

/// RG3's `create` arguments on RN: an addendum of RN with `blocks`
/// (`--shapes`), `--keys` fxkey(FX1, D, 1, 0) and `extra_keys`, the roles
/// `alice=creator:B` and `bob=cosigner:D` and `more_roles`, `--root-letters B,D`.
fn rg3_args(
    rn: &crate::fj1_common::Made,
    blocks: &[&str],
    extra_keys: &[String],
    more_roles: &[&str],
    extra: &[&str],
) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rn.value(),
        "--no-other-addenda",
        "--shapes",
        &crate::fj1_common::shapes(blocks),
        "--keys",
    ]);
    a.push(crate::fj2_common::fxkey(
        &crate::root_fixtures::FX1,
        'D',
        1,
        0,
    ));
    a.extend(extra_keys.iter().cloned());
    let mut rs = vec!["alice=creator:B", "bob=cosigner:D"];
    rs.extend_from_slice(more_roles);
    a.extend(crate::fj1_common::roles(&rs));
    a.extend(s(&[
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(extra));
    a
}

const RG3_BLOCK: &str =
    "template wsh(and_v(v:pk(@1),after(1260000)))\nslots none\ndelta-blocks 52560";

/// RG3B's block (0).
const RG3B_BLOCK0: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1312560))))\nslots none\ndelta-blocks 52560";

/// RG3B's `create` arguments on RN: RG3's command with blocks (0)
/// [`RG3B_BLOCK0`] and (1) [`RG3_BLOCK`] and `--keys` fxkey(FX1, B, 0, 0)
/// then fxkey(FX1, D, 1, 0).
fn rg3b_args(rn: &crate::fj1_common::Made) -> Vec<String> {
    let mut a = rg3_args(rn, &[RG3B_BLOCK0, RG3_BLOCK], &[], &[], &[]);
    let at = a.iter().position(|x| x == "--keys").expect("--keys");
    a.insert(
        at + 1,
        crate::fj2_common::fxkey(&crate::root_fixtures::FX1, 'B', 0, 0),
    );
    a
}

/// RG3B (exit 0) on RN as a [`crate::fj1_common::Made`].
fn rg3b() -> crate::fj1_common::Made {
    let a = rg3b_args(&crate::fj2_common::rn());
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    made_of(a, &o)
}

/// The `mr child` command of a W-REGROW text `line`, MR1_CARD filled with
/// `card`'s strings (`span_args` of the line's `mr child` span number `n`).
fn regrow_command(line: &str, n: usize, card: &crate::fj1_common::Made) -> Vec<String> {
    let spans: Vec<&str> = line.split('`').skip(1).step_by(2).collect();
    let cmds: Vec<&str> = spans
        .iter()
        .copied()
        .filter(|x| x.starts_with("mr child "))
        .collect();
    assert!(cmds.len() > n, "no `mr child` command {n} in: {line}");
    let mut w = crate::fj1_common::shell_words(cmds[n]);
    assert_eq!(w.remove(0), "mr");
    crate::fj1_common::fill(&w, &[("MR1_CARD", card.strings.clone())])
}

/// The printed W-REGROW line of refuge `k` in `stderr` (the commands a test
/// runs are taken from it, never retyped).
fn printed_regrow(stderr: &str, k: usize) -> String {
    let head = format!("warning: refuge {k} has no seat of creator alice's: ");
    stderr
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no W-REGROW line for refuge {k} in:\n{stderr}"))
        .to_owned()
}

const RG2_WREGROW: &str = "warning: refuge 2 has no seat of creator alice's: alice cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path 1 (F,H) on the offline computer: `mr child --network testnet --letters H MR1_CARD`, typing root 1's plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase; and `mr child --network testnet --letters F MR1_CARD` with root 2's plate; see \"The offline computer\" in `mr --help`";

#[test]
fn w14s2_wregrow_two_roots() {
    // TRACE: RG2: exit 0; stderr holds once W-REGROW for refuge 2 with two
    // commands (root 1's, then root 2's); refuges 0 and 1 print neither
    // W-REGROW nor W-LOUD (alice holds a seat of each).
    let m = rg2();
    let e = m.stderr.lines().filter(|l| *l == RG2_WREGROW).count();
    assert_eq!(e, 1, "W-REGROW once in:\n{}", m.stderr);
    assert!(!m.stderr.contains("refuge 0 has no seat"), "{}", m.stderr);
    assert!(!m.stderr.contains("refuge 1 has no seat"), "{}", m.stderr);
    lacks(&m.stderr, "can never spend it");
    // The same text, without "warning: ", in alice's kit notes, right after
    // refuge 2's alone-spend table and "needs" lines.
    let notes = crate::fj1_common::without_refuges(&m.notes("alice"));
    let block = block_of(&m.notes("alice"));
    let text = RG2_WREGROW.strip_prefix("warning: ").expect("a warning");
    let at = block
        .iter()
        .position(|l| l == text)
        .unwrap_or_else(|| panic!("no W-REGROW text in alice's block:\n{}", block.join("\n")));
    assert!(
        block[..at]
            .iter()
            .any(|l| l.starts_with("refuge 2 (shape 2, id "))
    );
    assert!(!notes.iter().any(|l| l == text), "only in the block");
    for kit in ["bob", "carol", "dana", "erin"] {
        assert!(
            !m.notes(kit).iter().any(|l| l == text),
            "{kit}'s notes hold no W-REGROW"
        );
    }
    // The text row follows both printed commands too (plan §9): root 1's
    // plate with the first, root 2's with the second.
    let printed = printed_regrow(&m.stderr, 2);
    let first = regrow_command(&printed, 0, &m);
    let second = regrow_command(&printed, 1, &m);
    let o = crate::fj2_common::mr_with(
        &first,
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX3),
    );
    exit(&o, 0);
    let o = crate::fj2_common::mr_with(
        &second,
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX4),
    );
    exit(&o, 0);
}

#[test]
fn w14s2_wregrow_two_roots_runs() {
    // TRACE: run what you print, MR1_CARD RG2's strings: the first command
    // with FX3's words: exit 0, "seat @5 letter H: child of this root at
    // index 274125: matches"; the second with FX4's: exit 0, "seat @4 letter
    // F: child of this root at index 274152: matches"; each with passphrase
    // "oops": exit 1, no words. A wrong plate refuses and prints no words:
    // the first command with FX4's words: exit 1, "letter H (seat @5): not a
    // child of this root as read: no words printed"; the second with FX3's:
    // exit 1, the same for letter F (seat @4); the first with FX2's: exit 1, "seat @5 letter H: not a child of
    // this root"; in none of these three runs does stderr hold "these words
    // carry no passphrase".
    use crate::fj2_common::{fx_stdin, mr_with};
    use crate::root_fixtures::{FX2, FX3, FX4};
    let m = rg2();
    let printed = printed_regrow(&m.stderr, 2);
    let first = regrow_command(&printed, 0, &m);
    let second = regrow_command(&printed, 1, &m);
    let o = mr_with(&first, &fx_stdin(&FX3));
    exit(&o, 0);
    holds(
        &out(&o),
        "seat @5 letter H: child of this root at index 274125: matches",
    );
    let o = mr_with(&second, &fx_stdin(&FX4));
    exit(&o, 0);
    holds(
        &out(&o),
        "seat @4 letter F: child of this root at index 274152: matches",
    );
    for (cmd, root) in [(&first, &FX3), (&second, &FX4)] {
        let stdin = format!("{}\n\noops\noops\n", root.words);
        let o = mr_with(cmd, &stdin);
        exit(&o, 1);
        lacks(&out(&o), "abandon");
    }
    let o = mr_with(&first, &fx_stdin(&FX4));
    exit(&o, 1);
    holds(
        &out(&o),
        "letter H (seat @5): not a child of this root as read: no words printed",
    );
    lacks(&err(&o), "these words carry no passphrase");
    lacks(&err(&o), "load these words with the pass");
    let o = mr_with(&second, &fx_stdin(&FX3));
    exit(&o, 1);
    holds(
        &out(&o),
        "letter F (seat @4): not a child of this root as read: no words printed",
    );
    lacks(&err(&o), "these words carry no passphrase");
    lacks(&err(&o), "load these words with the pass");
    let o = mr_with(&first, &fx_stdin(&FX2));
    exit(&o, 1);
    holds(&out(&o), "seat @5 letter H: not a child of this root");
    lacks(&err(&o), "these words carry no passphrase");
    lacks(&err(&o), "load these words with the pass");
}

#[test]
fn w14s2_wregrow_addendum() {
    // TRACE: RG3: exit 0; stderr holds once W-REGROW for refuge 0 with
    // "spending path 1 (D)" and "`mr child --network testnet --letters D
    // MR1_CARD`", and alice's kit notes hold its text. Run what you print,
    // MR1_CARD RG3's strings (an addendum: no `--card`), FX1's words: exit
    // 0, "seat @1 letter D: child of this root at index 274131: matches";
    // RG3 without `--root-letters`: exit 0, W-LOUD's warning.
    let rn = crate::fj2_common::rn();
    let a = rg3_args(&rn, &[RG3_BLOCK], &[], &[], &[]);
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    let m = crate::fj1_common::Made {
        args: a.clone(),
        stdout: out(&o),
        stderr: err(&o),
        strings: crate::m13a_common::card_strings(&o),
        digest: String::new(),
        set_id: String::new(),
    };
    let line = err(&o)
        .lines()
        .find(|l| l.starts_with("warning: refuge 0 has no seat of creator alice's: "))
        .unwrap_or_else(|| panic!("no W-REGROW in:\n{}", err(&o)))
        .to_owned();
    assert_eq!(
        err(&o).lines().filter(|l| *l == line).count(),
        1,
        "W-REGROW once"
    );
    holds(&line, "its spending path 1 (D) on the offline computer: ");
    holds(&line, "`mr child --network testnet --letters D MR1_CARD`");
    let text = line
        .strip_prefix("warning: ")
        .expect("a warning")
        .to_owned();
    assert!(
        m.notes("alice").iter().any(|l| *l == text),
        "alice's notes hold the text"
    );
    let cmd = regrow_command(&line, 0, &m);
    let o = crate::fj2_common::mr_with(
        &cmd,
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX1),
    );
    exit(&o, 0);
    holds(
        &out(&o),
        "seat @1 letter D: child of this root at index 274131: matches",
    );
    // Without `--root-letters` no seat of it is root-made as the run reads it.
    let mut a = rg3_args(&rn, &[RG3_BLOCK], &[], &[], &[]);
    let at = a
        .iter()
        .position(|x| x == "--root-letters")
        .expect("the flag");
    a.drain(at..at + 2);
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    warned_once(&o, "0");
    no_refusal_lines(&o);
    // A path with a root-made seat (@1, letter D) and a seat of gina's own
    // (@2, letter G): W-REGROW needs EVERY seat of a path in S(creator), so
    // this refuge is W-LOUD, never W-REGROW (whole-diff r1 S2 I-2).
    let g_key = crate::fj1_common::key('G', 2, 0);
    let g_word1 = format!("@2={}", crate::fj1_common::word1('G', 2));
    let mut a = rg3_args(
        &rn,
        &[
            "template wsh(and_v(v:pk(@1),and_v(v:pk(@2),after(1260000))))\nslots none\ndelta-blocks 52560",
        ],
        &[g_key],
        &["gina=cosigner:G"],
        &[],
    );
    a.extend(s(&["--word1", &g_word1]));
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    warned_once(&o, "0");
    no_refusal_lines(&o);
    lacks(&err(&o), "alice cannot spend it with a seed of their own");
}

#[test]
fn w14s2_wloud_order() {
    // TRACE: `create "wsh(pk(@0/**))"` with Q, K0, `--seeds "<A>"`,
    // `--accept-12-word 1`, `--role alice=creator --role dana=heir:A`: exit
    // 2 (errata E105), stderr's last line the G12 text, no W-LOUD line (the role refusal
    // comes first).
    let mut a = s(&["create", "wsh(pk(@0/**))"]);
    a.extend(q_flags("regtest"));
    a.extend(s(&[
        "--accept-12-word",
        "1",
        "--keys",
        Q_K0,
        "--seeds",
        Q_A,
    ]));
    a.extend(s(&["--role", "alice=creator", "--role", "dana=heir:A"]));
    let o = run(&a);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: heir dana's kit would hold every seat: the heir never holds every seed"
    );
    lacks(&err(&o), "can never spend it");
}

#[test]
fn w14s2_at4_creator_other_refuge_runs() {
    // TRACE: run what you print: RG3B's AT4 line (shape 1), KIT_SEEDS seed
    // B's words (`--seeds` kept), KIT_PLATES her plate of seat @1; exit 0,
    // one address line; with `--seeds` left out: exit 1, "seat @0, letter B:
    // no seed and no plate given".
    let m = rg3b();
    let line = crate::fj1_common::at4_line(&m, Some(1));
    let words = crate::fj1_common::span_args(&line, "mr address ");
    let plates = vec![crate::fj1_common::mk_plate(
        &crate::fj1_common::mk_cmd_of(&crate::fj1_common::line_with_prefix(
            &m,
            "if new to this set, mk1 plate for seat @1 ",
        )),
        None,
    )];
    let values = m.seat_checks("alice");
    let b_words = crate::fj2_common::fxwords(&crate::root_fixtures::FX1, 'B');
    let o = run(&crate::fj1_common::fill(
        &words,
        &crate::fj1_common::kit_fills(std::slice::from_ref(&b_words), &plates, &values),
    ));
    exit(&o, 0);
    assert_eq!(crate::fj1_common::address_lines(&o), 1, "{}", all(&o));
    let o = run(&crate::fj1_common::fill(
        &words,
        &crate::fj1_common::kit_fills(&[], &plates, &values),
    ));
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: seat @0, letter B: no seed and no plate given",
    );
}

#[test]
fn w14s2_wloud_upgrade() {
    // TRACE: U1's `upgrade`: exit 0, stderr holds once the W-LOUD warning,
    // alice's kit notes hold it once without the prefix, no "why:" line;
    // plus `--accept-creator-cannot-spend`: exit 2, the parser's line at
    // position 22, no card.
    let roles = ["alice=creator", "dana=cosigner:H"];
    let o = u1_upgrade(&roles);
    exit(&o, 0);
    warned_once(&o, "0");
    no_refusal_lines(&o);
    let o = u1_upgrade_extra(&roles, &[C2]);
    flag_refused(&o, 22);
}

#[test]
fn w14s2_upgrade_flag_accept_creator_cannot_spend() {
    // TRACE flag row: U1's `upgrade` plus `--accept-creator-cannot-spend`:
    // exit 2, stderr's first line exactly "error: unexpected argument at
    // position 22 (not echoed)", no card.
    let o = u1_upgrade_extra(&["alice=creator", "dana=cosigner:H"], &[C2]);
    flag_refused(&o, 22);
}

#[test]
fn w14s2_stdout_tables() {
    // TRACE: QOH's stdout: the @i table and the alone-spend table of refuge
    // 0 right after the role table's last row ("  @1 (typed @1): ..."),
    // before "from now on, in the stored numbering, ..."; U1's `upgrade`
    // plus the flag the same after its role table.
    for o in [
        qoh(&[]),
        u1_upgrade(&["alice=creator:H", "dana=cosigner:H"]),
    ] {
        exit(&o, 0);
        let t = out(&o);
        let ls: Vec<&str> = t.lines().collect();
        let head = ls
            .iter()
            .position(|l| l.starts_with("role table ("))
            .expect("the role table");
        let from = ls
            .iter()
            .position(|l| l.starts_with("from now on, in the stored numbering, "))
            .expect("the stored --keys line");
        let iat = ls
            .iter()
            .position(|l| *l == "  who holds each key of refuge 0:")
            .expect("the @i table on stdout");
        let alone = ls
            .iter()
            .position(|l| l.starts_with("  who can spend refuge 0 alone, counting "))
            .expect("the alone-spend table on stdout");
        assert!(
            head < iat && iat < alone && alone < from,
            "{head} {iat} {alone} {from}"
        );
        // The role table's last row ends right before the @i table.
        assert!(ls[iat - 1].starts_with("  @"), "{}", ls[iat - 1]);
        assert!(ls[iat - 1].contains(": letter "), "{}", ls[iat - 1]);
    }
}

#[test]
fn w14s2_wloud_wregrow_mixed_order() {
    // Plan row (spec §5c *A refuge the creator holds no seat of*, "Exactly
    // one of two texts then prints for that refuge, never neither"; MD-P1):
    // RGM, RG3's command (roles alice=creator:B, bob=cosigner:D; --root-letters
    // B,D) with three blocks (0) wsh(and_v(v:pk(@2),after(1260000))), (1)
    // RG3's, (2) wsh(and_v(v:pk(@2),after(1312560))), RA's new seat @2
    // (gina's G): refuges 0 and 2 are W-LOUD, refuge 1 is W-REGROW.
    let rn = crate::fj2_common::rn();
    let blocks = [
        "template wsh(and_v(v:pk(@2),after(1260000)))\nslots none\ndelta-blocks 52560",
        RG3_BLOCK,
        "template wsh(and_v(v:pk(@2),after(1312560)))\nslots none\ndelta-blocks 52560",
    ];
    let g_key = crate::fj1_common::key('G', 2, 0);
    let g_word1 = format!("@2={}", crate::fj1_common::word1('G', 2));
    let mk = |extra: &[&str]| {
        let mut a = rg3_args(&rn, &blocks, &[g_key.clone()], &["gina=cosigner:G"], extra);
        a.extend(s(&["--word1", &g_word1]));
        a
    };
    let regrow = "warning: refuge 1 has no seat of creator alice's: alice cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path 1 (D) on the offline computer: `mr child --network testnet --letters D MR1_CARD`, typing root 1's plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase; see \"The offline computer\" in `mr --help`";
    // No flag: exit 0, a card on stdout, three consecutive stderr lines in
    // refuge order: W-LOUD for refuge 0, the W-REGROW line, W-LOUD for refuge 2.
    let o = crate::fj2_common::run_create(&mk(&[]), "");
    exit(&o, 0);
    assert!(out(&o).contains("card"), "{}", out(&o));
    let e = err(&o);
    let ls: Vec<&str> = e.lines().collect();
    let w0 = format!("warning: {}", w_loud_text("0"));
    let w2 = format!("warning: {}", w_loud_text("2"));
    let at = ls
        .iter()
        .position(|l| *l == w0)
        .unwrap_or_else(|| panic!("no W-LOUD for refuge 0:\n{e}"));
    assert_eq!(ls[at..at + 3], [w0.as_str(), regrow, w2.as_str()], "{e}");
    no_refusal_lines(&o);
    // Run what is printed (w14s2_wregrow_addendum's helper): the W-REGROW
    // command with MR1_CARD the strings of RG3B's card (it has the same
    // refuge 1), FX1's words: exit 0.
    let m = rg3b();
    let cmd = regrow_command(&printed_regrow(&e, 1), 0, &m);
    let o = crate::fj2_common::mr_with(
        &cmd,
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX1),
    );
    exit(&o, 0);
    holds(
        &out(&o),
        "seat @1 letter D: child of this root at index 274131: matches",
    );
    // With the flag: the parser's line at the flag's position, no card.
    let a = mk(&[C2]);
    // run_create puts "create" first, so clap's position is the index + 2.
    let p = a.iter().position(|x| x == C2).expect("the flag") + 2;
    let o = crate::fj2_common::run_create(&a, "");
    flag_refused(&o, p);
}

// ---- step 5: the privacy note and the Q/QGF/QSG/RG1 runs ----

/// §7 *Privacy*'s text since W-14 stage 2 (before it "… plus a multiple of
/// 65,536 (and heir 1's `older(65535)`), so …").
const PRIVACY: &str = "privacy: every preset's lock is `after(1260000)` plus a multiple of Δ (52,560 blocks unless `--delta-blocks` is given), and heir 1's lock `older(65535)`, so a spend that reveals the script marks the wallet as a Refugium preset and gives its epoch; for no shared mark, write the same template with another deadline in place of the preset";

/// `create <template> --delta-blocks 52560` with fixture Q (regtest), `keys`
/// and `seeds` (each seed `--accept-12-word`), then `roles` and `extra`.
fn template_run_args(
    template: &str,
    keys: &[&str],
    seeds: &[&str],
    roles: &[&str],
    extra: &[&str],
) -> Vec<String> {
    let mut a = s(&["create", template, "--delta-blocks", "52560"]);
    a.extend(q_flags("regtest"));
    for i in 1..=seeds.len() {
        a.extend(s(&["--accept-12-word", &i.to_string()]));
    }
    a.push("--keys".to_owned());
    a.extend(keys.iter().map(|k| (*k).to_owned()));
    a.extend(s(&["--seeds", &seeds.join(",")]));
    for r in roles {
        a.extend(s(&["--role", r]));
    }
    a.extend(s(extra));
    a
}

/// QGF's roles.
const QGF_ROLES: [&str; 3] = ["alice=creator:H", "dana=heir:A", "erin=executor:H"];

/// QGF's template.
const QGF_TEMPLATE: &str =
    "wsh(or_i(and_v(v:pk(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))";

/// QSG's template.
const QSG_TEMPLATE: &str = "wsh(and_v(v:pk(@0),after(1260000)))";

/// QGF's `create` arguments with the roles `rs` and `extra` (TRACE: QGF's
/// template, Q, K0 K1, `--seeds "<A>,<H>"`).
fn qgf_roles_args(rs: &[&str], extra: &[&str]) -> Vec<String> {
    template_run_args(QGF_TEMPLATE, &[Q_K0, Q_K1], &[Q_A, Q_H], rs, extra)
}

/// QGF's run (exit 0), then `extra`.
fn qgf(extra: &[&str]) -> std::process::Output {
    let o = run(&qgf_roles_args(&QGF_ROLES, extra));
    exit(&o, 0);
    o
}

/// QGFH: QGF plus `--role frank=executor` (exit 0).
fn qgfh() -> std::process::Output {
    let mut rs = QGF_ROLES.to_vec();
    rs.push("frank=executor");
    let o = run(&qgf_roles_args(&rs, &[]));
    exit(&o, 0);
    o
}

/// QSG's `create` arguments: QSG's template, Q, K0,
/// `--seeds "<A>"`, the roles `rs` and `extra` (QSG itself has no
/// `--accept-creator-cannot-spend`).
fn qsg_args(rs: &[&str], extra: &[&str]) -> Vec<String> {
    template_run_args(QSG_TEMPLATE, &[Q_K0], &[Q_A], rs, extra)
}

/// QSG's roles.
const QSG_ROLES: [&str; 2] = ["alice=creator", "dana=cosigner:A"];

/// A run's output read as a [`crate::fj1_common::Made`] (no digest or set id
/// decoded).
fn made_of(args: Vec<String>, o: &std::process::Output) -> crate::fj1_common::Made {
    crate::fj1_common::Made {
        args,
        stdout: out(o),
        stderr: err(o),
        strings: crate::m13a_common::card_strings(o),
        digest: String::new(),
        set_id: String::new(),
    }
}

/// RG1's `create` arguments (the run adds testnet, the fj1 tip and the
/// sibling answer): QGF's template, `--delta-blocks 52560 --preset none --root
/// - --root-first-card --keys <FX5.B0r0> <FX1.D1r0> --seat-map B,D`, the roles
/// `rs`, `extra`.
fn rg1_args(rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut a = s(&[QGF_TEMPLATE, "--delta-blocks", "52560"]);
    a.extend(s(&[
        "--preset",
        "none",
        "--root",
        "-",
        "--root-first-card",
        "--keys",
    ]));
    a.push(crate::fj2_common::fxkey(
        &crate::root_fixtures::FX5,
        'B',
        0,
        0,
    ));
    a.push(crate::fj2_common::fxkey(
        &crate::root_fixtures::FX1,
        'D',
        1,
        0,
    ));
    a.extend(s(&["--seat-map", "B,D"]));
    for r in rs {
        a.extend(s(&["--role", r]));
    }
    a.extend(s(extra));
    a
}

/// RG1's run, FX5 on stdin (unchecked).
fn rg1_run(rs: &[&str], extra: &[&str]) -> std::process::Output {
    crate::fj2_common::run_create(
        &rg1_args(rs, extra),
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX5),
    )
}

/// RG1's roles.
const RG1_ROLES: [&str; 3] = ["alice=creator", "bob=cosigner:D", "dana=heir:B"];

/// RG1 (exit 0) as a [`crate::fj1_common::Made`].
pub(crate) fn rg1() -> crate::fj1_common::Made {
    let o = rg1_run(&RG1_ROLES, &[]);
    exit(&o, 0);
    made_of(rg1_args(&RG1_ROLES, &[]), &o)
}

/// RG1A's block.
const RG1A_BLOCK: &str = "template wsh(or_i(and_v(v:pk(@0),after(1270000)),and_v(v:pkh(@1),after(1312560))))\nslots none\ndelta-blocks 52560";

/// RG1A's `create` arguments: an addendum of `rg1` with [`RG1A_BLOCK`],
/// `--keys` fxkey(FX5, B, 0, 0) and fxkey(FX1, D, 1, 0), the roles
/// `alice=creator`, `bob=cosigner:D`, `dana=heir:B`, `--root-letters B`.
fn rg1a_args(rg1: &crate::fj1_common::Made) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rg1.value(),
        "--no-other-addenda",
        "--shapes",
        &crate::fj1_common::shapes(&[RG1A_BLOCK]),
        "--keys",
    ]);
    a.push(crate::fj2_common::fxkey(
        &crate::root_fixtures::FX5,
        'B',
        0,
        0,
    ));
    a.push(crate::fj2_common::fxkey(
        &crate::root_fixtures::FX1,
        'D',
        1,
        0,
    ));
    a.extend(crate::fj1_common::roles(&RG1_ROLES));
    a.extend(s(&[
        "--root-letters",
        "B",
        "--no-other-cards-on-these-paths",
    ]));
    a
}

/// RG1A (exit 0) on `rg1`.
fn rg1a(rg1: &crate::fj1_common::Made) -> crate::fj1_common::Made {
    let a = rg1a_args(rg1);
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    made_of(a, &o)
}

/// RG1's W-REGROW text.
const RG1_WREGROW: &str = "refuge 0 has no seat of creator alice's: alice cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path 1 (B) on the offline computer: `mr child --network testnet --letters B MR1_CARD`, typing root 1's plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase; see \"The offline computer\" in `mr --help`";

/// Kit `header`'s whole block: the lines after the header up to the next line
/// that does not start with two spaces.
fn kit_block(o: &std::process::Output, header: &str) -> Vec<String> {
    let t = out(o);
    let ls: Vec<&str> = t.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == header)
        .unwrap_or_else(|| panic!("no {header:?} in:\n{t}"));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  "))
        .map(|l| (*l).to_owned())
        .collect()
}

/// The lines of the closing checklist of `o` (each with its "  - ").
fn checklist(o: &std::process::Output) -> Vec<String> {
    let ls = crate::m13a_common::lines(o);
    let at = ls
        .iter()
        .position(|l| l == "closing checklist:")
        .unwrap_or_else(|| panic!("no closing checklist in:\n{}", all(o)));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .cloned()
        .collect()
}

#[test]
fn w14s2_preset_menu() {
    // TRACE: `mr create --scheme nope` with Q, K0 and K1: exit 1,
    // stderr's last line exactly the six presets, their descriptions and the
    // privacy note.
    let mut a = s(&["create", "--scheme", "nope"]);
    a.extend(q_flags("regtest"));
    a.extend(s(&["--keys", Q_K0, Q_K1]));
    let o = run(&a);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        format!(
            "mr: `--scheme`: the presets are owner-heir, owner-heir-tr, 2of3-heir, 2of3-heir-tr, 3of5-2heirs, 3of5-2heirs-tr: owner-heir (the owner spends any time, the heir after the epoch deadline); owner-heir-tr (the owner spends any time, the heir after the epoch deadline); 2of3-heir (2-of-3, or the heir after the deadline); 2of3-heir-tr (2-of-3, or the heir after the deadline); 3of5-2heirs (3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline); 3of5-2heirs-tr (3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline); {PRIVACY}"
        )
    );
}

#[test]
fn w14s2_delta_default() {
    // TRACE: QOH: exit 0, set id 3a2f6bbf0a43175a, digest 87d8dcf247c45ab6;
    // stdout holds "delta: 52,560 blocks", "1 epoch ≈ 347 … 383 days" and the
    // preset's Δ line, and no line beginning "the suggested delta is";
    // QOH's command with `--delta-blocks 65536`: stdout holds the suggestion;
    // every kit's re-mint item names "`--delta-blocks 52560`"; stdout's
    // second line is exactly the privacy text, and QOH's command with
    // `--delta-blocks 26280` prints the same line.
    let o = qoh(&[]);
    let t = out(&o);
    has_line(&t, "set id: 3a2f6bbf0a43175a");
    has_line(&t, "card digest: 87d8dcf247c45ab6");
    has_line(&t, "delta: 52,560 blocks");
    has_line(&t, "1 epoch ≈ 347 … 383 days");
    has_line(
        &t,
        "Δ = 52,560 blocks ≈ 347 … 383 days at 9.5 to 10.5 minutes per block, from the preset",
    );
    assert!(
        !all(&o)
            .lines()
            .any(|l| l.starts_with("the suggested delta is")),
        "{}",
        all(&o)
    );
    assert_eq!(out_lines(&o)[1], PRIVACY, "stdout's second line");
    for h in kit_headers(&o) {
        let items: Vec<String> = kit_block(&o, &h)
            .into_iter()
            .filter(|l| l.contains("to re-mint this card if it is lost"))
            .collect();
        assert!(!items.is_empty(), "{h}: no re-mint item");
        for i in items {
            holds(&i, "`--delta-blocks 52560`");
        }
    }
    let o = qoh(&["--delta-blocks", "65536"]);
    holds(
        &out(&o),
        "the suggested delta is 52,560 blocks (or 31,536,000 s)",
    );
    let o = qoh(&["--delta-blocks", "26280"]);
    assert_eq!(out_lines(&o)[1], PRIVACY, "QOH's second line");
}

#[test]
fn w14s2_role_executor_kits() {
    // TRACE: QGFH: exit 0; kit erin's header "kit erin (executor):", its ms1
    // plates seed H, its mk1 plates seat @0; kit frank's header "kit frank
    // (executor):", no ms1 plate, mk1 plates seats @0 and @1, as a helper's
    // kit lists them; kit alice (creator) ms1 plates seed H, mk1 plates
    // seat @0; kit dana (heir) ms1 seed A, sealed.
    let o = qgfh();
    let has_all = |h: &str, want: &[&str]| {
        let b = kit_block(&o, h);
        for w in want {
            assert!(
                b.iter().any(|l| l == w),
                "{h}: no {w:?} in:\n{}",
                b.join("\n")
            );
        }
    };
    has_all(
        "kit erin (executor):",
        &["  ms1 plates: seed H", "  mk1 plates: seat @0"],
    );
    has_all(
        "kit frank (executor):",
        &["  ms1 plates: none", "  mk1 plates: seats @0, @1"],
    );
    has_all(
        "kit alice (creator):",
        &["  ms1 plates: seed H", "  mk1 plates: seat @0"],
    );
    has_all("kit dana (heir):", &["  ms1 plates: seed A"]);
    assert!(
        kit_block(&o, "kit dana (heir):")
            .iter()
            .any(|l| l.starts_with("  sealed in a tamper-evident bag")),
        "dana's kit is sealed"
    );
}

#[test]
fn w14s2_at52_executor() {
    // TRACE: QGFH: erin's kit notes hold AT52 exactly once, "If any plate or
    // signer of yours is lost or stolen, tell alice the same day, even if you
    // rarely sign. If you cannot reach alice, tell dana", before AT73; frank's
    // and dana's notes hold no AT52.
    let o = qgfh();
    let at52 = "If any plate or signer of yours is lost or stolen, tell alice the same day, even if you rarely sign. If you cannot reach alice, tell dana";
    let n = notes_at(&o, "kit erin (executor):");
    assert_eq!(n.iter().filter(|l| *l == at52).count(), 1, "{n:#?}");
    let at73 = n
        .iter()
        .position(|l| l.contains("'s journal is kept with "))
        .expect("AT73");
    assert!(n.iter().position(|l| l == at52).unwrap() < at73);
    for h in ["kit frank (executor):", "kit dana (heir):"] {
        let n = notes_at(&o, h);
        assert!(
            !n.iter()
                .any(|l| l.starts_with("If any plate or signer of yours is lost or stolen")),
            "{h}: {n:#?}"
        );
    }
}

#[test]
fn w14s2_role_creator_other_token() {
    // TRACE: X's command with `alice=cosigner:H` in place of `bob=cosigner:H`:
    // exit 1, stderr's last line exactly the creator-and-another-token text;
    // QSG's command plus `--role alice=executor`: exit 1, the same text for
    // alice=executor.
    let o = x_run(
        &["alice=creator:A", "alice=cosigner:H", "carol=heir:I"],
        &X_HEIR_CARD,
    );
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: role alice=cosigner: alice is the creator, and the creator holds no other role: give alice one `--role` value, `alice=creator:LETTERS` with every seed alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`"
    );
    let o = run(&qsg_args(
        &["alice=creator", "dana=heir:A", "alice=executor"],
        &[],
    ));
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: role alice=executor: alice is the creator, and the creator holds no other role: give alice one `--role` value, `alice=creator:LETTERS` with every seed alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`"
    );
}

#[test]
fn w14s2_closing_checklist_new_roles() {
    // TRACE: QGF's closing checklist holds the open line with "each
    // executor with letters, and each heir whose card is
    // open", the sealed line, and "heir dana's cardless
    // `--seat-lines` run prints no seat check: …"; X's lines are today's.
    let o = qgf(&[]);
    let c = checklist(&o);
    assert!(
        c.iter().any(|l| l.starts_with("  - each co-signer, each executor with letters, and each heir whose card is open, runs `mr verify MR1_CARD --network regtest --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, ")),
        "{c:#?}"
    );
    assert!(
        c.iter().any(|l| l == "  - each heir whose card is sealed or with an executor runs `mr verify --network regtest --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED) at their kit, without opening the bag; seal each heir's bag only after your own run above passes with that bag's mk1 plates in `--keys`"),
        "{c:#?}"
    );
    assert!(
        c.iter()
            .any(|l| l
                .starts_with("  - heir dana's cardless `--seat-lines` run prints no seat check: ")),
        "{c:#?}"
    );
    let x = x_run(&X_ROLES, &X_HEIR_CARD);
    exit(&x, 0);
    let c = checklist(&x);
    assert!(
        c.iter()
            .any(|l| l.starts_with("  - each co-signer, and each heir whose card is open, runs ")),
        "{c:#?}"
    );
    assert!(
        !c.iter().any(|l| l.contains("each executor with letters")),
        "{c:#?}"
    );
    // The text row's test also runs both lines (plan §9).
    let o = qgf(&[]);
    let (open, sealed) = run_qgf_checklist_lines(&o);
    exit(&open, 0);
    exit(&sealed, 0);
}

/// Runs the two closing-checklist lines of QGF's output `o` as printed: the
/// open line filled at erin's (THEIR_OWN_SEED H, THEIR_KIT_MK1_PLATES her
/// plate for @0, THEIR_KIT_SEAT_CHECKS her values, MR1_CARD QGF's strings)
/// and the sealed line filled at dana's (THEIR_OWN_SEED A,
/// THEIR_KIT_SEAT_LINES her seat-key lines in a file). Returns both runs.
fn run_qgf_checklist_lines(
    o: &std::process::Output,
) -> (std::process::Output, std::process::Output) {
    use crate::p13s_items::{s1_checklist_line, s1_printed, s1_run};
    let card = crate::m13a_common::card_strings(o);
    let plates = crate::jf8_runprint::kit_plates(o, "erin");
    let values = crate::jf8_runprint::kit_values(o, "erin");
    assert_eq!(
        (plates.len(), values.len()),
        (1, 1),
        "{plates:?} {values:?}"
    );
    let line = s1_checklist_line(o, "each co-signer, each executor with letters, ");
    let open = s1_run(&s1_printed(
        &line,
        &[
            ("MR1_CARD", card),
            ("THEIR_OWN_SEED", s(&[Q_H])),
            ("THEIR_KIT_MK1_PLATES", plates),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ));
    // Dana's sealed kit: her seat-key lines, in a file.
    let lines: Vec<String> = crate::fj1_common::kit_notes(&out(o), "dana")
        .into_iter()
        .filter(|l| l.starts_with("seat key: "))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    // nextest isolates processes. A sequence also isolates threads under cargo test.
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(root).unwrap();
    let dir = loop {
        let candidate = root.join(format!(
            "w14s2_closing_checklist_runs-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match std::fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("scratch dir: {e}"),
        }
    };
    let file = dir.join("dana.txt");
    std::fs::write(&file, lines.join("\n") + "\n").expect("seat lines");
    let line = s1_checklist_line(
        o,
        "each heir whose card is sealed or with an executor runs ",
    );
    let sealed = s1_run(&s1_printed(
        &line,
        &[
            ("THEIR_OWN_SEED", s(&[Q_A])),
            ("THEIR_KIT_SEAT_LINES", vec![file.display().to_string()]),
        ],
    ));
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
    (open, sealed)
}

#[test]
fn w14s2_closing_checklist_runs() {
    // TRACE: run what you print at QGF's kits: the open line filled at
    // erin's (THEIR_OWN_SEED H, THEIR_KIT_MK1_PLATES her plate for @0,
    // THEIR_KIT_SEAT_CHECKS her values, MR1_CARD QGF's strings): exit 0,
    // "verify: passed"; the sealed line filled at dana's (THEIR_OWN_SEED A,
    // THEIR_KIT_SEAT_LINES her seat-key lines): exit 0.
    let o = qgf(&[]);
    let (open, sealed) = run_qgf_checklist_lines(&o);
    exit(&open, 0);
    assert_eq!(
        crate::p13s_items::s1_last(&open),
        "verify: passed",
        "{}",
        all(&open)
    );
    exit(&sealed, 0);
}

#[test]
fn w14s2_t6_new_tokens() {
    // TRACE: RG1E (RG1 with `erin=executor:B` in place of dana's): W-14
    // stage 3: exit 0, stderr's line exactly "warning: executor erin's seat
    // @0 (letter B) is grown from root 1: whoever holds root 1's plate can
    // sign as the executor too" (G6) and no refusal; RG1: no such line; the
    // no-role form (RG1 with no role listing B): exit 1, the warning "root
    // 1's plate names B, which seat @0 has, and no role lists it" and master's
    // "no kit holds seed B" refusal (it comes before the no-seat refusal).
    let o = rg1_run(&["alice=creator", "bob=cosigner:D", "erin=executor:B"], &[]);
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: executor erin's seat @0 (letter B) is grown from root 1: whoever holds root 1's plate can sign as the executor too",
    );
    let o = rg1_run(&RG1_ROLES, &[]);
    exit(&o, 0);
    lacks(&err(&o), "is grown from root 1: whoever holds");
    let o = rg1_run(&["alice=creator", "bob=cosigner:D"], &[]);
    exit(&o, 2);
    has_line(
        &err(&o),
        "warning: root 1's plate names B, which seat @0 has, and no role lists it",
    );
    has_line(
        &err(&o),
        "mr: no kit holds seed B: add it to the role that keeps it, as `--role NAME=heir:B` for an heir's seed, `--role NAME=cosigner:B` for a co-signer's, or `creator:B` for the creator's kit",
    );
}

#[test]
fn w14s2_create_flag_accept_creator_cannot_spend() {
    // TRACE flag row: QSG's command plus `--accept-creator-cannot-spend`:
    // exit 2, stderr's first line exactly "error: unexpected argument at
    // position 24 (not echoed)" (the flag after `--role dana=cosigner:A`;
    // <p> counts `mr` as 0), no card.
    let o = run(&qsg_args(&QSG_ROLES, &[C2]));
    flag_refused(&o, 24);
}

#[test]
fn w14s2_wregrow_one_root() {
    // TRACE: RG1: exit 0; stderr holds once W-REGROW (spending path 1 (B)
    // with `mr child --network testnet --letters B MR1_CARD`); alice's kit
    // notes hold the same text without "warning: " once, the line right
    // after refuge 0's alone-spend table; no other kit holds it.
    let m = rg1();
    let want = format!("warning: {RG1_WREGROW}");
    let e: Vec<&str> = m.stderr.lines().collect();
    assert_eq!(
        e.iter().filter(|l| **l == want).count(),
        1,
        "W-REGROW once in:\n{}",
        m.stderr
    );
    let block = block_of(&m.notes("alice"));
    let at = block
        .iter()
        .position(|l| l == RG1_WREGROW)
        .unwrap_or_else(|| panic!("no W-REGROW text in alice's block:\n{}", block.join("\n")));
    assert_eq!(block.iter().filter(|l| *l == RG1_WREGROW).count(), 1);
    let head = block
        .iter()
        .position(|l| l.starts_with("  who can spend refuge 0 alone, counting "))
        .expect("the alone-spend table");
    assert!(head < at, "{block:#?}");
    assert!(
        block[head + 1..at].iter().all(|l| l.starts_with("    ")),
        "W-REGROW right after the alone-spend table's last row:\n{}",
        block.join("\n")
    );
    assert!(
        !m.notes("dana").iter().any(|l| l == RG1_WREGROW),
        "dana's notes hold no W-REGROW"
    );
    // The text row's test also follows the command (plan §9).
    let cmd = regrow_command(&printed_regrow(&m.stderr, 0), 0, &m);
    let o = crate::fj2_common::mr_with(
        &cmd,
        &crate::fj2_common::fx_stdin(&crate::root_fixtures::FX5),
    );
    exit(&o, 0);
}

#[test]
fn w14s2_alone_table_counts_creators_regrowable_seat() {
    // Spec §5c *The alone-spend table*: S(p) for the creator holds "every
    // root-made seat but the hot seat". RG1: alice=creator lists no letter
    // but holds root 1, which makes B (seat @0); refuge 0's spending path 1
    // is B alone, so alice's row reads "alone, ..." there.
    let m = rg1();
    let block = block_of(&m.notes("alice"));
    let head = block
        .iter()
        .position(|l| l.starts_with("  who can spend refuge 0 alone, counting "))
        .expect("the alone-spend table");
    let row = block[head..]
        .iter()
        .find(|l| l.starts_with("    alice | "))
        .unwrap_or_else(|| panic!("no alice row:\n{}", block.join("\n")));
    assert_eq!(
        row,
        "    alice | alone, estimated to open between 2034-11-27 and 2035-05-26 (block 1,260,000) | never",
        "{}",
        block.join("\n")
    );
}

#[test]
fn w14s2_wregrow_one_root_runs() {
    // TRACE: run what you print: RG1's command, MR1_CARD RG1's strings,
    // FX5's words on stdin and an empty passphrase: exit 0, stdout's line
    // "seat @0 letter B: child of this root at index <i>: matches" and B's
    // words on stderr; RED leg, passphrase "oops": exit 1, "letter B (seat
    // @0): not a child of this root as read: no words printed", no words.
    use crate::fj2_common::{fx_stdin, mr_with};
    use crate::root_fixtures::FX5;
    let m = rg1();
    let printed = printed_regrow(&m.stderr, 0);
    let cmd = regrow_command(&printed, 0, &m);
    let o = mr_with(&cmd, &fx_stdin(&FX5));
    exit(&o, 0);
    let i = crate::w14s1_cli::a_testnet_index(FX5.words, 'B');
    has_line(
        &out(&o),
        &format!("seat @0 letter B: child of this root at index {i}: matches"),
    );
    let words = crate::fj2_common::fxwords(&FX5, 'B');
    holds(&err(&o), &words);
    let stdin = format!("{}\n\noops\noops\n", FX5.words);
    let o = mr_with(&cmd, &stdin);
    exit(&o, 1);
    holds(
        &all(&o),
        "letter B (seat @0): not a child of this root as read: no words printed",
    );
    lacks(&all(&o), &words);
}

#[test]
fn w14s2_wloud_flag_unneeded() {
    // TRACE: X plus `--accept-creator-cannot-spend`: exit 2, stderr's first
    // line exactly "error: unexpected argument at position 24 (not echoed)"
    // (the flag after X's roles), no card; RG1 plus the flag: the same with
    // position 21.
    let mut flag_first = vec![C2];
    flag_first.extend(X_HEIR_CARD);
    let o = x_run(&X_ROLES, &flag_first);
    flag_refused(&o, 24);
    let o = rg1_run(&RG1_ROLES, &[C2]);
    flag_refused(&o, 21);
}

#[test]
fn w14s2_bare_creator_kit() {
    // TRACE: RG1: kit alice holds root 1's plate (the root plate lines of a
    // root run) and the mk1 plates of seats @0 and @1, and no ms1 plate.
    let r = rg1();
    let k = r.kit("alice");
    assert!(k.iter().any(|l| l == "  ms1 plates: none"), "{k:#?}");
    assert!(
        k.iter().any(|l| l == "  mk1 plates: seats @0, @1"),
        "{k:#?}"
    );
    assert!(
        k.iter().any(|l| l.contains("root 1's plate")),
        "alice's kit holds root 1's plate:\n{}",
        k.join("\n")
    );
}

/// The four seat-check values of RG1's and RG1A's kit notes (TRACE row
/// `w14s2_at4_bare_creator_runs`).
const RG1_KIT_CHECKS: [&str; 4] = [
    "3367d1e71332e449:@0=sc:39f4-9680-e988-e026-2e4d-682f-4a3d-479a",
    "3367d1e71332e449:@1=sc:a634-898f-8347-e58b-6e47-10b6-7658-d048",
    "ec848a1187240e70:@0=sc:af5e-9d48-6cef-8d2a-2e4b-57d2-ea41-782e",
    "ec848a1187240e70:@1=sc:4668-ec29-528b-76db-efa0-aa75-e18c-540c",
];

#[test]
fn w14s2_at4_bare_creator_runs() {
    // TRACE: run what you print (pre-1013 row 4): RG1A's AT4 line for
    // alice's kit (shape 0), taken from RG1A's stdout, with `--seeds
    // "KIT_SEEDS"` left out as its seedless clause says, KIT_PLATES her mk1
    // plates of seats @0 and @1 (RG1's kit; RG1A adds no seat) and
    // KIT_SEAT_CHECKS her values in RG1's and RG1A's kit notes, `kit_fills`'
    // tip: exit 0, one address line.
    let r = rg1();
    let m = rg1a(&r);
    let line = crate::fj1_common::at4_line(&m, None);
    holds(
        &line,
        "leaving `--seeds -` out when KIT_SEEDS is empty (this kit holds no seed)",
    );
    let words = crate::fj1_common::span_args(&line, "mr address ");
    let plates = crate::jf8_runprint::kit_plates(&as_output(&r), "alice");
    assert_eq!(plates.len(), 2, "{plates:#?}");
    let mut values = r.seat_checks("alice");
    values.extend(m.seat_checks("alice"));
    assert_eq!(values, RG1_KIT_CHECKS.map(str::to_owned).to_vec());
    let o = run(&crate::fj1_common::fill(
        &words,
        &crate::fj1_common::kit_fills(&[], &plates, &values),
    ));
    exit(&o, 0);
    assert_eq!(crate::fj1_common::address_lines(&o), 1, "{}", all(&o));
}

#[test]
fn w14s2_at53_bare_creator_runs() {
    // TRACE: RG1: alice's kit notes hold AT53 in its helper form, beginning
    // "When a newer card for this set reaches you: 1. Run `mr verify
    // NEW_CARD --card MR1_CARD --network testnet --keys THEIR_KIT_MK1_PLATES
    // THEIR_KIT_SEAT_CHECKS`," and holding no "THEIR_SEEDS". Run what you
    // print: NEW_CARD RG1A's strings, `--card` RG1's strings,
    // THEIR_KIT_MK1_PLATES her mk1 plates of seats @0 and @1 (RG1's kit),
    // THEIR_KIT_SEAT_CHECKS the four values of row
    // `w14s2_at4_bare_creator_runs`: exit 0, stdout's last line "verify:
    // passed".
    let f = rg1();
    let notes = f.notes("alice");
    let at53 = notes
        .iter()
        .find(|l| l.starts_with("When a newer card for this set reaches you:"))
        .unwrap_or_else(|| panic!("no AT53 in alice's notes:\n{}", notes.join("\n")));
    assert!(
        at53.starts_with("When a newer card for this set reaches you: 1. Run `mr verify NEW_CARD --card MR1_CARD --network testnet --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS`,"),
        "{at53}"
    );
    lacks(at53, "THEIR_SEEDS");
    let a = rg1a(&f);
    let plates = crate::jf8_runprint::kit_plates(&as_output(&f), "alice");
    assert_eq!(plates.len(), 2, "{plates:#?}");
    let values = RG1_KIT_CHECKS.map(str::to_owned).to_vec();
    let o = crate::fj1_kits::at53_run(&f, "alice", &a, &[&f], Vec::new(), plates, &values);
    exit(&o, 0);
    assert_eq!(
        crate::p13s_items::s1_last(&o),
        "verify: passed",
        "{}",
        all(&o)
    );
}

#[test]
fn w14s2_closing_first_line_bare_creator_runs() {
    // TRACE: RG1A's closing checklist's first line reads exactly "this set is
    // unrecoverable until this card is engraved and `mr verify MR1_CARD
    // --network testnet --set-id ec848a1187240e70 --keys \"KEY_1\"
    // \"KEY_2\"` passes, …", and its seat-check step's command begins "`mr
    // verify MR1_CARD --network testnet --keys \"KEY_1\" \"KEY_2\" --card`"
    // (RG1's strings follow, as <chain cards>). Run what you print: each
    // filled with RG1A's strings, KEY_1 `fxrec(&FX5, 'B', 0, 0)` and KEY_2
    // `fxrec(&FX1, 'D', 1, 0)`: exit 0, stdout's last line beginning
    // "verify: passed, but seats @0, @1 are only filled"; QOH's first line
    // keeps `--seeds \"SEEDS_YOU_HOLD\"`.
    let r = rg1();
    let m = rg1a(&r);
    let c = checklist(&as_output(&m));
    let first = "  - this set is unrecoverable until this card is engraved and `mr verify MR1_CARD --network testnet --set-id ec848a1187240e70 --keys \"KEY_1\" \"KEY_2\" --card CHAIN_CARD` passes, MR1_CARD being this card's strings and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each, CHAIN_CARD each other card of this set (one `--card CHAIN_CARD` each, its strings together as one quoted value). Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card";
    assert_eq!(c[0], first);
    let step = c
        .iter()
        .find(|l| {
            l.starts_with(
                "  - before the first deposit, compare the seat check of every seat a plate fills",
            )
        })
        .unwrap_or_else(|| panic!("no seat-check step in:\n{c:#?}"));
    holds(
        step,
        "(`mr verify MR1_CARD --network testnet --keys \"KEY_1\" \"KEY_2\" --card ",
    );
    let fills = [
        ("MR1_CARD", m.strings.clone()),
        ("CHAIN_CARD", vec![r.value()]),
        (
            "KEY_1",
            s(&[&crate::fj2_common::fxrec(
                &crate::root_fixtures::FX5,
                'B',
                0,
                0,
            )]),
        ),
        (
            "KEY_2",
            s(&[&crate::fj2_common::fxrec(
                &crate::root_fixtures::FX1,
                'D',
                1,
                0,
            )]),
        ),
    ];
    for l in [first, step.as_str()] {
        let w = crate::p13s_items::s1_printed(l, &fills);
        let v = crate::fj1_common::run(&w);
        exit(&v, 0);
        assert!(
            crate::p13s_items::s1_last(&v)
                .starts_with("verify: passed, but seats @0, @1 are only filled"),
            "{}",
            all(&v)
        );
    }
    let q = qoh(&[]);
    let c = checklist(&q);
    holds(&c[0], "--seeds -");
}

// ---- step 6: --heir-card for an heir role, a kit with no mk1 plate ----

/// TS's roles (X's command with `bob=heir:H` and `bob=cosigner:I`).
const TS_ROLES: [&str; 3] = ["alice=creator:A", "bob=heir:H", "bob=cosigner:I"];

/// The bag label of kit `header` in `o`'s stdout, without the `  bag label: "`
/// prefix.
fn bag_label(o: &std::process::Output, header: &str) -> String {
    let b = kit_block(o, header);
    let l = b
        .iter()
        .find(|l| l.starts_with("  bag label: "))
        .unwrap_or_else(|| panic!("{header} has no bag label in:\n{}", b.join("\n")));
    l.strip_prefix("  bag label: \"")
        .unwrap_or_else(|| panic!("{l}"))
        .to_owned()
}

/// Whether kit `header` of `o` holds a bag (its "sealed in a tamper-evident
/// bag" line or a bag label).
fn has_bag(o: &std::process::Output, header: &str) -> bool {
    kit_block(o, header).iter().any(|l| {
        l.starts_with("  sealed in a tamper-evident bag") || l.starts_with("  bag label: ")
    })
}

/// Every re-mint item of the kit `header` of `o` (the notes' line, or the
/// bag sheet's).
fn remint_items_of(o: &std::process::Output, header: &str) -> Vec<String> {
    kit_block(o, header)
        .into_iter()
        .filter(|l| l.contains("to re-mint this card if it is lost"))
        .collect()
}

#[test]
fn w14s2_role_multi_bag_lines() {
    // Plan row (spec §5c *One person, several roles*, "the bag lines of
    // *Heir card modes*"): TS: exit 0; its two bag labels begin "sealed: the
    // mr1 card of set d11092616b86d819 (digest b9879cffd5ae2398) and 2 mk1
    // plates, for heir bob (heir): open it only to recover this set's
    // funds"; every kit's re-mint
    // item holds "an heir role not named is sealed".
    let o = x_run(&TS_ROLES, &[]);
    exit(&o, 0);
    assert!(
        bag_label(&o, "kit bob (heir):").starts_with(
            "sealed: the mr1 card of set d11092616b86d819 (digest b9879cffd5ae2398) and 2 mk1 plates, for heir bob (heir): open it only to recover this set's funds"
        ),
        "{}",
        bag_label(&o, "kit bob (heir):")
    );
    assert!(
        bag_label(&o, "kit bob (heir):").starts_with(
            "sealed: the mr1 card of set d11092616b86d819 (digest b9879cffd5ae2398) and 2 mk1 plates, for heir bob (heir): open it only to recover this set's funds"
        ),
        "{}",
        bag_label(&o, "kit bob (heir):")
    );
    for h in kit_headers(&o) {
        let items = remint_items_of(&o, &h);
        assert!(!items.is_empty(), "{h}: no re-mint item");
        for i in items {
            holds(&i, "an heir role not named is sealed");
        }
    }
}

#[test]
fn w14s2_heir_card_executor_target() {
    // TRACE: QGFH plus `--heir-card dana=executor:frank`: exit 0, frank's kit
    // notes hold "executor for heir dana, whose kit holds seeds and
    // no card: their recovery starts with this kit: …"; QGFH plus `--heir-card
    // dana=executor:erin` (an executor with letters): exit 1, "mr:
    // `--heir-card` value 1: the executor names no helper role and no
    // executor role without letters (helper roles and executor roles without
    // letters: frank)"; QGF plus `--heir-card dana=executor:erin`: exit 1,
    // "… (the run declares no helper role and no executor role without
    // letters)".
    let mut rs = QGF_ROLES.to_vec();
    rs.push("frank=executor");
    let o = run(&qgf_roles_args(
        &rs,
        &["--heir-card", "dana=executor:frank"],
    ));
    exit(&o, 0);
    let n = notes_at(&o, "kit frank (executor):");
    assert!(
        n.iter().any(|l| l.starts_with(
            "executor for heir dana, whose kit holds seeds and no card: their recovery starts with this kit: "
        )),
        "{n:#?}"
    );
    let o = run(&qgf_roles_args(&rs, &["--heir-card", "dana=executor:erin"]));
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--heir-card` value 1: the executor names no helper role and no executor role without letters (helper roles and executor roles without letters: frank)"
    );
    let o = run(&qgf_roles_args(
        &QGF_ROLES,
        &["--heir-card", "dana=executor:erin"],
    ));
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--heir-card` value 1: the executor names no helper role and no executor role without letters (the run declares no helper role and no executor role without letters)"
    );
}

/// The two commands of a bag label or a recovery note `line`, `mr verify`
/// and `mr export`, filled as the TRACE row fills them: MR1_CARD `card`,
/// THEIR_OWN_SEED seed A, THEIR_KIT_SEAT_CHECKS and THEIR_KIT_MK1_PLATES
/// empty, `--height 973352 --time 1793000000`. Returns their outputs.
fn run_recovery_commands(
    line: &str,
    card: &[String],
) -> (std::process::Output, std::process::Output) {
    let fills = [
        ("MR1_CARD", card.to_vec()),
        ("THEIR_OWN_SEED", s(&[Q_A])),
        ("THEIR_KIT_SEAT_CHECKS", Vec::new()),
        ("THEIR_KIT_MK1_PLATES", Vec::new()),
        ("HEIGHT", s(&["973352"])),
        ("TIME", s(&["1793000000"])),
    ];
    let verify = run(&crate::fj1_common::fill(
        &crate::fj1_common::span_args(line, "mr verify "),
        &fills,
    ));
    let export = run(&crate::fj1_common::fill(
        &crate::fj1_common::span_args(line, "mr export "),
        &fills,
    ));
    (verify, export)
}

/// The passphrase clause's bracketed tail of a no-mk1-plate label that names
/// seat @0 (spec §5c *Heir card modes*), its closing parenthesis included;
/// `holder` is `bag` (a bag label) or `kit` (the open mode's recovery line).
fn passphrase_tail(holder: &str) -> String {
    format!(
        "; this {holder} holds no mk1 plate of seat @0: for each such seat a seed with a passphrase fills, give that seat's mk1 plate in `--keys`, the creator's extra plate of it if the creator kept one, with the value on its label, or the mk1 plate of it in a helper's, a co-signer's or another kit that holds one, with that kit's `--seat-check` value for the seat, returned to where you took it afterwards; without it `export` cannot find that seat's funds until `mr` takes passphrases)"
    )
}

/// The distinct `"desc": "wsh(...` descriptors of an `export` run's stdout,
/// each read from after `"desc": "` up to the next `"`, sorted.
fn distinct_wsh_descriptors(stdout: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut rest = stdout;
    while let Some(at) = rest.find("\"desc\": \"") {
        let tail = &rest[at + "\"desc\": \"".len()..];
        let end = tail.find('"').expect("a closed desc");
        if tail[..end].starts_with("wsh(") {
            v.push(tail[..end].to_owned());
        }
        rest = &tail[end..];
    }
    v.sort();
    v.dedup();
    v
}

// ---- step 7: item 5, `name` and `fixed` ----

/// QMS's file, as blocks of lines (TRACE): (0) `name Family`, a template,
/// `slots none`, `delta-blocks 52560`; (1) `name Bob's`, `fixed`, a
/// template, `slots none`, `delta-blocks 52560`.
fn qms_blocks() -> Vec<Vec<String>> {
    vec![
        s(&[
            "name Family",
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
            "slots none",
            "delta-blocks 52560",
        ]),
        s(&[
            "name Bob's",
            "template wsh(and_v(v:pk(@1),after(1260000)))",
            "slots none",
            "delta-blocks 52560",
        ]),
    ]
}

/// QMS3's blocks: QMS's plus a block (2) (TRACE).
fn qms3_blocks() -> Vec<Vec<String>> {
    let mut b = qms_blocks();
    b.push(s(&[
        "template wsh(and_v(v:pk(@1),after(1312560)))",
        "slots none",
        "delta-blocks 52560",
    ]));
    b
}

/// The blocks as a `--shapes` file's text (a blank line between blocks, every
/// line kept as written, trailing spaces included); returns its path.
fn blocks_file(blocks: &[Vec<String>]) -> String {
    let text = blocks
        .iter()
        .map(|b| b.join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n";
    crate::root_fixtures::write_shapes_file(&text)
}

/// QMS's `create` arguments (TRACE): `create --shapes <file>`, Q less
/// `--preset none`, K0 K1, `--seeds "<A>,<H>"`, `--role alice=creator:A
/// --role bob=cosigner:H`, then `extra`.
fn qms_args(blocks: &[Vec<String>], extra: &[&str]) -> Vec<String> {
    qms_args_roles(blocks, "alice=creator:A", extra)
}

/// `qms_args` with alice's `--role` value given.
fn qms_args_roles(blocks: &[Vec<String>], alice: &str, extra: &[&str]) -> Vec<String> {
    let mut a = s(&["create", "--shapes"]);
    a.push(blocks_file(blocks));
    let mut flags = q_flags("regtest");
    let at = flags
        .iter()
        .position(|x| x == "--preset")
        .expect("--preset");
    flags.drain(at..at + 2);
    a.extend(flags);
    a.extend(q_inputs());
    a.extend(s(&["--role", alice, "--role", "bob=cosigner:H"]));
    a.extend(s(extra));
    a
}

/// QMSF: QMS with alice `creator:A,H` (she holds a seat of refuge 1), on
/// `blocks` (exit 0).
fn qmsf_of(blocks: &[Vec<String>]) -> (Vec<String>, std::process::Output) {
    let a = qms_args_roles(blocks, "alice=creator:A,H", &[]);
    let o = run(&a);
    exit(&o, 0);
    (a, o)
}

/// QMSF itself.
fn qmsf() -> (Vec<String>, std::process::Output) {
    qmsf_of(&qms_blocks())
}

/// `blocks` run as QMS (no flag): exit 1, stderr's last line exactly `want`.
fn shapes_refused(blocks: &[Vec<String>], want: &str) {
    let o = run(&qms_args(blocks, &[]));
    exit(&o, 2);
    assert_eq!(last_err(&o), want, "{}", all(&o));
}

/// The value after `prefix` on the line of stdout that begins it.
fn stdout_value(o: &std::process::Output, prefix: &str) -> String {
    out(o)
        .lines()
        .find_map(|l| l.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("no line beginning {prefix:?} in:\n{}", out(o)))
        .to_owned()
}

const BLOCK_KEYS: &str = "template, preset, slots, epochs, delta-blocks, delta-seconds, anchor-height, anchor-time, own-wallet, name";

#[test]
fn w14s2_shapes_fixed() {
    // Unknown words, including the first word of a pasted phrase, are never echoed.
    for line in ["fixed", "fixed yes", "colour red", "abandon ability able"] {
        let mut b = qms_blocks();
        b[1].insert(1, line.to_owned());
        shapes_refused(
            &b,
            &format!(
                "mr: `--shapes` line 7 (block 1): the line does not begin with a block key: {BLOCK_KEYS}"
            ),
        );
    }
}

#[test]
fn w14s2_shapes_name_refusals() {
    // TRACE: QMS's file with block 0's name line replaced, one run each:
    // `name` and 41 × "x": exit 1, "mr: `--shapes` line 1 (block 0): refuge
    // name has 41 characters: a name has 1 … 40"; `name` alone: "… refuge
    // name has 0 characters: a name has 1 … 40"; `name Fam<TAB>ily`: "…
    // refuge name holds a control character: use letters, digits, spaces
    // and punctuation"; `name  Family` (two spaces) and `name Family ` (a
    // trailing space): "… refuge name begins or ends with a space" (twice);
    // block 1's name `Family`: "mr: `--shapes` line 6 (block 1): refuge
    // name is also block 0's" (no refusal quotes the name); a second `name`
    // line in block 0: "… `name` is given twice in the block"; QMSF's command with
    // block 0's name line `name` and 40 × "x": exit 0, every kit's block
    // holds "refuge 0 \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\" (shape 0,
    // id db05a220): 2 spending paths"; QMSF as given (block 1's name `Bob's`,
    // an apostrophe) exits 0 (row `w14s2_refuges_block_multi`).
    let at0 = "mr: `--shapes` line 1 (block 0): ";
    let with_name0 = |line: &str| {
        let mut b = qms_blocks();
        b[0][0] = line.to_owned();
        b
    };
    let x41 = "x".repeat(41);
    shapes_refused(
        &with_name0(&format!("name {x41}")),
        &format!("{at0}refuge name has 41 characters: a name has 1 … 40"),
    );
    shapes_refused(
        &with_name0("name"),
        &format!("{at0}refuge name has 0 characters: a name has 1 … 40"),
    );
    shapes_refused(
        &with_name0("name Fam\tily"),
        &format!(
            "{at0}refuge name holds a control character: use letters, digits, spaces and punctuation"
        ),
    );
    shapes_refused(
        &with_name0("name  Family"),
        &format!("{at0}refuge name begins or ends with a space"),
    );
    shapes_refused(
        &with_name0("name Family "),
        &format!("{at0}refuge name begins or ends with a space"),
    );
    let mut b = qms_blocks();
    b[1][0] = "name Family".to_owned();
    shapes_refused(
        &b,
        "mr: `--shapes` line 6 (block 1): refuge name is also block 0's",
    );
    let mut b = qms_blocks();
    b[0].insert(1, "name Other".to_owned());
    shapes_refused(
        &b,
        "mr: `--shapes` line 2 (block 0): `name` is given twice in the block",
    );
    // The bound itself: 40 characters are a name.
    let x40 = "x".repeat(40);
    let (_, o) = qmsf_of(&with_name0(&format!("name {x40}")));
    every_block_holds(
        &o,
        &format!("refuge 0 \"{x40}\" (shape 0, id db05a220): 2 spending paths"),
    );
    // QMSF as given: an apostrophe in a name is a name.
    let (_, o) = qmsf();
    has_line(&out(&o), "set id: 817d10caebfe9901");
}

#[test]
fn w14s2_shapes_name_unicode_length() {
    // Plan row (spec §7 `create` *Refuge names*, "(Unicode scalar
    // values)"): QMSF's command with block 0's name line `name` and 40 × "é":
    // exit 0, every kit's block holding the line 'refuge 0 "é…é" (shape 0, id
    // db05a220): 2 spending paths' (40 × "é"); with 41 × "é": exit 1, "mr:
    // `--shapes` line 1 (block 0): refuge name has 41 characters: a name
    // has 1 … 40" (41 × "é").
    let name_of = |n: usize| {
        let mut b = qms_blocks();
        b[0][0] = format!("name {}", "é".repeat(n));
        b
    };
    let (_, o) = qmsf_of(&name_of(40));
    every_block_holds(
        &o,
        &format!(
            "refuge 0 \"{}\" (shape 0, id db05a220): 2 spending paths",
            "é".repeat(40)
        ),
    );
    shapes_refused(
        &name_of(41),
        "mr: `--shapes` line 1 (block 0): refuge name has 41 characters: a name has 1 … 40",
    );
}

/// QMS's blocks with every `name` line and the `fixed` line removed.
fn qms_blocks_plain() -> Vec<Vec<String>> {
    qms_blocks()
        .into_iter()
        .map(|b| b.into_iter().filter(|l| !l.starts_with("name ")).collect())
        .collect()
}

#[test]
fn w14s2_shapes_name_not_on_card() {
    // TRACE: QMSF's card strings, set id and digest equal those of the same
    // run with both `name` lines removed
    // (817d10caebfe9901, 582039fa0815ba45); `mr decode` of the card prints
    // neither name; T14 (`mr member <QMSF> --network regtest --height 973352
    // --time 1793000000 --epoch 0 --slot 0 --seeds "<A>,<H>" --shape 2`, a
    // shape the card lacks): exit 2, stdout empty, stderr's last three lines
    // exactly "mr: this card has 2 shapes: give `--shape` 0 … 1", "shape 0
    // (id db05a220): seats @0, @1" and "shape 1 (id 26e5ab07): seats @1", and
    // no line of its output holds "Family" or "Bob's"; without
    // `--shape` the run takes shape 0, exit 0, and prints no T14.
    let (_, named) = qmsf();
    let plain = run(&qms_args_roles(
        &qms_blocks_plain(),
        "alice=creator:A,H",
        &[],
    ));
    exit(&plain, 0);
    let strings = crate::m13a_common::card_strings(&named);
    assert_eq!(strings, crate::m13a_common::card_strings(&plain));
    for o in [&named, &plain] {
        assert_eq!(stdout_value(o, "set id: "), "817d10caebfe9901");
        assert_eq!(stdout_value(o, "card digest: "), "582039fa0815ba45");
    }
    let mut d = vec!["decode".to_owned()];
    d.extend(strings.iter().cloned());
    d.extend(s(&["--network", "regtest"]));
    let o = run(&d);
    exit(&o, 0);
    lacks(&all(&o), "Family");
    lacks(&all(&o), "Bob's");
    let member = |extra: &[&str]| {
        let mut m = vec!["member".to_owned()];
        m.extend(strings.iter().cloned());
        m.extend(s(&[
            "--network",
            "regtest",
            "--height",
            "973352",
            "--time",
            "1793000000",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &format!("{Q_A},{Q_H}"),
        ]));
        m.extend(s(extra));
        run(&m)
    };
    let o = member(&["--shape", "2"]);
    exit(&o, 2);
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
    let e = err(&o);
    let ls: Vec<&str> = e.trim_end().lines().collect();
    assert!(ls.len() >= 3, "{e}");
    assert_eq!(
        ls[ls.len() - 3..],
        [
            "mr: this card has 2 shapes: give `--shape` 0 … 1",
            "shape 0 (id db05a220): seats @0, @1",
            "shape 1 (id 26e5ab07): seats @1",
        ],
        "{e}"
    );
    lacks(&all(&o), "Family");
    lacks(&all(&o), "Bob's");
    let o = member(&[]);
    exit(&o, 0);
    lacks(&all(&o), "this card has 2 shapes");
}

#[test]
// Named before errata E69: W-LOUD now warns (exit 0); the name stays as its TRACE id.
fn w14s2_wloud_refused() {
    // TRACE: QMS: exit 0, stderr holds once the W-LOUD warning for refuge 1,
    // alice's kit notes hold the same text without "warning: " once, stdout
    // holds the card, no stderr line starts "why:" or "mr: refuge"; QMS3:
    // exit 0, that line, then once the line for refuge 2 (no name), and no
    // "(refuges 2 too)"; QSG: exit 0, the line for refuge 0 once.
    let o = run(&qms_args(&qms_blocks(), &[]));
    exit(&o, 0);
    warned_once(&o, "1 \"Bob's\"");
    no_refusal_lines(&o);
    assert!(out(&o).contains("card (2 chunks):"), "{}", out(&o));
    let o = run(&qms_args(&qms3_blocks(), &[]));
    exit(&o, 0);
    warned_once(&o, "1 \"Bob's\"");
    warned_once(&o, "2");
    no_refusal_lines(&o);
    let o = run(&qsg_args(&QSG_ROLES, &[]));
    exit(&o, 0);
    warned_once(&o, "0");
    no_refusal_lines(&o);
}

#[test]
fn w14s2_wloud_flag() {
    // TRACE: QMS plus `--accept-creator-cannot-spend`: exit 2, stderr's first
    // line exactly "error: unexpected argument at position 24 (not echoed)"
    // (the flag after QMS's roles), no card; QMS: exit 0, W-LOUD's warning,
    // and no stderr line holds "override".
    let o = run(&qms_args(&qms_blocks(), &[C2]));
    flag_refused(&o, 24);
    let o = run(&qms_args(&qms_blocks(), &[]));
    exit(&o, 0);
    warned_once(&o, "1 \"Bob's\"");
    lacks(&err(&o), "override");
    lacks(&err(&o), C2);
}

#[test]
fn w14s2_wloud_flag_two_refuges() {
    // Plan row (spec §5c *A refuge the creator holds no seat of*, "No flag
    // admits such a refuge"): QMS3: exit 0, stderr holds once each the
    // warning for refuge 1 then the one for refuge 2, the first before the
    // second, no "(refuges 2 too)" and no "why:" line; plus
    // `--accept-creator-cannot-spend`: exit 2, the parser's line, no card.
    let o = run(&qms_args(&qms3_blocks(), &[]));
    exit(&o, 0);
    warned_once(&o, "1 \"Bob's\"");
    warned_once(&o, "2");
    no_refusal_lines(&o);
    let e = err(&o);
    let at = |t: String| e.find(&format!("warning: {t}\n")).expect("the warning");
    assert!(at(w_loud_text("1 \"Bob's\"")) < at(w_loud_text("2")), "{e}");
    let a = qms_args(&qms3_blocks(), &[C2]);
    let p = a.iter().position(|x| x == C2).expect("the flag") + 1;
    flag_refused(&run(&a), p);
}

#[test]
fn w14s2_refuges_block_multi() {
    // TRACE: QMSF: every kit's block reads "this card holds 2 refuges: …",
    // "refuge 0 \"Family\" (shape 0, id db05a220): 2 spending paths", "
    // spending path 1: @0 (alice) alone, any time", "  spending path 2: @1
    // (alice and bob) alone, estimated to open between 2031-12-30 and 2032-07-16
    // (block 1,260,000)", refuge 0's tables,
    // "refuge 1 \"Bob's\" (shape 1, id 26e5ab07): 1 spending path", "
    // spending path 1: @1 (alice and bob) alone, estimated to open between
    // 2031-12-30 and 2032-07-16 (block 1,260,000)", refuge 1's tables; no line of the
    // block has a "shape <k>: " tag.
    let (_, o) = qmsf();
    let alone =
        "counting every seed a person holds or can regrow from a plate they hold (epoch 0):";
    let wants: Vec<String> = [
        "this card holds 2 refuges: each refuge is a separate wallet with its own addresses; the spending paths listed under a refuge are alternatives inside that one wallet".to_owned(),
        "refuge 0 \"Family\" (shape 0, id db05a220): 2 spending paths".to_owned(),
        "  spending path 1: @0 (alice) alone, any time".to_owned(),
        "  spending path 2: @1 (alice and bob) alone, estimated to open between 2031-12-30 and 2032-07-16 (block 1,260,000)".to_owned(),
        "  who holds each key of refuge 0 \"Family\":".to_owned(),
        format!("  who can spend refuge 0 \"Family\" alone, {alone}"),
        "refuge 1 \"Bob's\" (shape 1, id 26e5ab07): 1 spending path".to_owned(),
        "  spending path 1: @1 (alice and bob) alone, estimated to open between 2031-12-30 and 2032-07-16 (block 1,260,000)".to_owned(),
        "  who holds each key of refuge 1 \"Bob's\":".to_owned(),
        format!("  who can spend refuge 1 \"Bob's\" alone, {alone}"),
    ]
    .to_vec();
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        crate::fj1_common::in_order(&b.join("\n"), &wants);
        for l in &b {
            assert!(
                !l.contains("shape 0: ") && !l.contains("shape 1: "),
                "{h}: a shape tag in {l:?}"
            );
        }
    }
    // stdout's tables carry the names too.
    let t = out(&o);
    has_line(&t, "  who holds each key of refuge 0 \"Family\":");
    has_line(&t, "  who holds each key of refuge 1 \"Bob's\":");
}

#[test]
fn w14s2_carry_over_no_names() {
    // TRACE: a carry-over successor of QMSF (`--supersedes <QMSF> --replace
    // @1`, bob's new seed by `--word1 @1=<word 1 of a seed of a fresh
    // letter>` and its key, `--role alice=creator:A,<L′> --role bob=cosigner:<L′>`):
    // its kits' block reads "refuge 0 (shape 0, id …)" and "refuge 1 (shape
    // 1, id …)", with no name. The command also takes Q's network and tip,
    // `--no-other-addenda`, `--no-other-cards-on-these-paths`, `--keys` K0 and
    // the new seat's key at its computed round (round 1: r2 S2 M-2's fix).
    let (_, o) = qmsf();
    let f = made_of(Vec::new(), &o);
    let letter = 'B';
    let mut a = s(&["create", "--supersedes"]);
    a.push(f.value());
    a.extend(s(&["--no-other-addenda", "--replace", "@1", "--word1"]));
    a.push(format!("@1={}", crate::fj1_common::word1(letter, 1)));
    a.extend(s(&["--keys", Q_K0]));
    a.push(crate::fj1_common::key(letter, 1, 1));
    a.extend(s(&[
        "--role",
        &format!("alice=creator:A,{letter}"),
        "--role",
        &format!("bob=cosigner:{letter}"),
        "--no-other-cards-on-these-paths",
        "--network",
        "regtest",
        "--height",
        "973352",
        "--time",
        "1793000000",
    ]));
    let o = run(&a);
    exit(&o, 0);
    for h in kit_headers(&o) {
        let b = block_of(&notes_at(&o, &h));
        for (k, head) in [(0, "refuge 0 (shape 0, id "), (1, "refuge 1 (shape 1, id ")] {
            assert_eq!(
                b.iter().filter(|l| l.starts_with(head)).count(),
                1,
                "{h}: refuge {k}:\n{}",
                b.join("\n")
            );
        }
        for l in &b {
            assert!(!l.contains("Family") && !l.contains("Bob's"), "{h}: {l:?}");
            assert!(
                !l.contains("refuge 0 \"") && !l.contains("refuge 1 \""),
                "{l:?}"
            );
        }
    }
}

const JADE_TAP: &str =
    "warning: Jade cannot sign this set's tap leaves: use Jade only with a `wsh()` set";

#[test]
fn w14s2_help_lines() {
    // TRACE: `mr create --help` holds each of §11.2's help lines (`--role`,
    // `--heir-card`, `--scheme`, `--shapes`, `--delta-blocks`) once,
    // exactly; `mr upgrade --help` holds the `--role` line with `upgrade`'s
    // tail and the `--heir-card` line; neither help holds
    // "accept-creator-cannot-spend".
    let role = "A participant: `<name>=creator|heir|cosigner|executor:<seeds>`, `<name>=creator`, `<name>=executor` or `<name>=helper`; one per participant and role";
    let heir_card = "An heir role's card mode, one per name: `<name>=sealed|executor:<helper>|open` (default `sealed`: the card and the kit's mk1 plates in a tamper-evident bag in the kit)";
    let preset = "A named wallet scheme instead of a template: owner-heir, 2of3-heir, 3of5-2heirs, or any of them with `-tr` (taproot under `UNSPENDABLE(liana)`)";
    let shapes = "The card's shapes, one block per shape (`template` in card seats or `preset`, `slots`, `epochs`, `delta-*`, `anchor-*`, `own-wallet`, `name`; blocks separated by an empty line), in place of the template and its table flags. `-` reads stdin; a file named `-` is `./-`";
    let delta = "The height delta Δ in blocks (a preset's default: 52,560)";
    let once_line = |verb: &str, text: &str| {
        let o = run(&s(&[verb, "--help"]));
        exit(&o, 0);
        let n = out(&o).lines().filter(|l| l.trim() == text).count();
        assert_eq!(
            n,
            1,
            "{verb} --help: {text:?} as a whole line {n} times:\n{}",
            out(&o)
        );
    };
    for t in [role, heir_card, preset, shapes, delta] {
        once_line("create", t);
    }
    for verb in ["create", "upgrade"] {
        let o = run(&s(&[verb, "--help"]));
        exit(&o, 0);
        lacks(&out(&o), "accept-creator-cannot-spend");
    }
    let upgrade_role = format!("{role} (a shared letter's seeds as `<letter>#<fingerprint>`)");
    for t in [upgrade_role.as_str(), heir_card] {
        once_line("upgrade", t);
    }
}

// ---- step 8: item 15, review r3's two fixes ----

/// The extra-plate check item of a card whose only seed is A (QSG's card
/// typed: the creator lists A, so one extra plate), as the closing checklist
/// and the creator's notes print it.
const ONE_SEED_CHECK: &str = "run `mr verify MR1_CARD --network regtest --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label";

/// What follows `--keys` in an extra-plate check item.
const KEYS_HEAD: &str = "--keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"`";
const KEYS_TAIL: &str = " before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label";

/// `mr create "wsh(and_v(v:pk(@0),after(1260000)))"` with Q, K0, `--seeds
/// "<A>"`, `--accept-12-word 1`, `--role alice=creator:A` and `--delta-blocks
/// 52560` (TRACE: QSG's card, set id ec07ef52df0020fe), run (exit 0).
fn qsg_typed() -> crate::fj1_common::Made {
    let mut a = s(&["create", "wsh(and_v(v:pk(@0),after(1260000)))"]);
    a.extend(q_flags("regtest"));
    a.extend(s(&[
        "--accept-12-word",
        "1",
        "--keys",
        Q_K0,
        "--seeds",
        Q_A,
        "--role",
        "alice=creator:A",
        "--delta-blocks",
        "52560",
    ]));
    let o = run(&a);
    exit(&o, 0);
    made_of(a, &o)
}

/// The addendum of `qsg` (TRACE `w14s2_extra_plate_check_addendum_keeps_seeds_runs`):
/// `create --addendum-to <qsg> --shapes <block: template
/// wsh(or_d(pk(@0),and_v(v:pk(@1),after(1260000)))), slots none, delta-blocks
/// 52560>` with Q less `--preset none`, `--keys "<K0>" "<K1>"`, `--seeds
/// "<H>"`, `--accept-12-word 1`, `--role alice=creator:A,H` and
/// `--no-other-addenda` (exit 0).
fn qsg_addendum(qsg: &crate::fj1_common::Made) -> crate::fj1_common::Made {
    let mut ad = s(&["create", "--addendum-to"]);
    ad.push(qsg.value());
    ad.push("--shapes".to_owned());
    ad.push(crate::fj1_common::shapes(&[
        "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1260000))))\nslots none\ndelta-blocks 52560",
    ]));
    let mut flags = q_flags("regtest");
    let at = flags
        .iter()
        .position(|x| x == "--preset")
        .expect("--preset");
    flags.drain(at..at + 2);
    ad.extend(flags);
    ad.extend(s(&[
        "--keys",
        Q_K0,
        Q_K1,
        "--seeds",
        Q_H,
        "--accept-12-word",
        "1",
        "--role",
        "alice=creator:A,H",
        "--no-other-addenda",
    ]));
    let o = run(&ad);
    exit(&o, 0);
    made_of(ad, &o)
}

/// The plate the line "extra plate for seat @<seat>: `mk encode …`" of `m`
/// mints (computed in process).
fn extra_plate(m: &crate::fj1_common::Made, seat: u8) -> String {
    crate::fj1_common::plate_of(&m.mk_line(&format!("extra plate for seat @{seat}:")))
}

/// stdout's last non-empty line.
fn last_out(o: &std::process::Output) -> String {
    out(o).trim_end().lines().last().unwrap_or("").to_owned()
}

#[test]
fn w14s2_extra_plate_check_one_seed_runs() {
    // TRACE: `mr create "wsh(and_v(v:pk(@0),after(1260000)))"` with Q, K0,
    // `--seeds "<A>"`, `--accept-12-word 1`, `--role alice=creator:A` and
    // `--delta-blocks 52560` (QSG's card, set id ec07ef52df0020fe: one seed,
    // which the creator lists, so one extra plate): exit 0; stdout holds "for
    // seed A: run `mr verify MR1_CARD --network regtest --keys
    // \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` before storing them (…), and check
    // each seat it prints against the plate's label" and the closing
    // checklist item "  - run `mr verify MR1_CARD --network regtest --keys …`
    // …", and no line holds `--seeds \"\"` or "EVERY_SEED_BUT_A". Run what you
    // print: each filled, MR1_CARD the card's strings, EXTRA_PLATE_1 the plate
    // the line "extra plate for seat @0: `mk encode …`" mints, EXTRA_PLATE_2
    // left out: exit 0, stdout holds "plate 1 → seat @0,
    // sc:65b2-42cc-df21-99a8-b166-8f74-26cc-7698" and its last line begins
    // "verify: passed, but seat @0 is only filled".
    let m = qsg_typed();
    has_line(&m.stdout, "set id: ec07ef52df0020fe");
    // The two printed commands, taken from the output: the creator's notes
    // line and the closing checklist's item.
    let printed_for = crate::fj1_common::line_with_prefix(&m, "for seed A: ");
    assert_eq!(printed_for, format!("for seed A: {ONE_SEED_CHECK}"));
    let printed_item = crate::fj1_common::line_with_prefix(&m, "  - run `mr verify ");
    assert_eq!(printed_item, format!("  - {ONE_SEED_CHECK}"));
    lacks(&m.stdout, "--seeds \"\"");
    lacks(&m.stdout, "EVERY_SEED_BUT_A");
    let plate = extra_plate(&m, 0);
    for printed in [printed_for, printed_item] {
        let cmd = crate::fj1_common::fill(
            &crate::fj1_common::span_args(&printed, "mr verify "),
            &[
                ("MR1_CARD", m.strings.clone()),
                ("EXTRA_PLATE_1", vec![plate.clone()]),
                ("EXTRA_PLATE_2", Vec::new()),
            ],
        );
        let v = run(&cmd);
        exit(&v, 0);
        has_line(
            &out(&v),
            "plate 1 → seat @0, sc:65b2-42cc-df21-99a8-b166-8f74-26cc-7698",
        );
        assert!(
            last_out(&v).starts_with("verify: passed, but seat @0 is only filled"),
            "{}",
            out(&v)
        );
    }
}

#[test]
fn w14s2_extra_plate_check_addendum_keeps_seeds_runs() {
    // TRACE: `create --addendum-to <QSG's card, made by row
    // w14s2_extra_plate_check_one_seed_runs' command> --shapes <block:
    // template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1260000)))), slots none,
    // delta-blocks 52560>` with Q less `--preset none`, `--keys "<K0>"
    // "<K1>"`, `--seeds "<H>"`, `--accept-12-word 1`, `--role
    // alice=creator:A,H` and `--no-other-addenda` (an addendum: its one extra
    // plate is seat @1's, seed H, on a card of seeds A and H): exit 0, set id
    // 750980be5a6687cd, digest f036100327728a87; stdout holds "for seed H: run
    // `mr verify MR1_CARD --network regtest --seeds - --keys …` (at its seeds prompt, SEED_A)
    // before storing them (…), and check each seat it prints against the
    // plate's label" and the closing checklist item "  - run `mr verify
    // MR1_CARD --network regtest --seeds \"EVERY_SEED_BUT_H\" --keys …` …"
    // (both as today: the card's seeds are A and H, so neither leaves `--seeds`
    // out). Run what you print: the item filled, MR1_CARD the addendum's
    // strings, EVERY_SEED_BUT_H seed A's words, EXTRA_PLATE_1 the plate the
    // line "extra plate for seat @1: `mk encode …`" mints, EXTRA_PLATE_2 left
    // out: exit 0, stdout holds "plate 1 → seat @1,
    // sc:e475-16f9-afaa-f7fd-4f76-b2a9-c35a-a49c" and its last line begins
    // "verify: passed, but seat @1 is only filled"; the same with `--seeds`
    // and its value left out exits 1, stderr's last line beginning "mr: seat
    // @0, letter A: no seed and no plate given".
    let qsg = qsg_typed();
    let m = qsg_addendum(&qsg);
    has_line(&m.stdout, "set id: 750980be5a6687cd");
    has_line(&m.stdout, "card digest: f036100327728a87");
    let printed_for = crate::fj1_common::line_with_prefix(&m, "for seed H: ");
    assert_eq!(
        printed_for,
        format!(
            "for seed H: run `mr verify MR1_CARD --network regtest --seeds - {KEYS_HEAD} (at its seeds prompt, SEED_A){KEYS_TAIL}"
        )
    );
    // The closing checklist's item, taken from the output.
    let printed_item = crate::fj1_common::line_with_prefix(&m, "  - run `mr verify ");
    assert_eq!(
        printed_item,
        format!(
            "  - run `mr verify MR1_CARD --network regtest --seeds - {KEYS_HEAD} (at its seeds prompt, EVERY_SEED_BUT_H){KEYS_TAIL}"
        )
    );
    let plate = extra_plate(&m, 1);
    let fills = |seeds: Vec<String>| {
        [
            ("MR1_CARD", m.strings.clone()),
            ("EVERY_SEED_BUT_H", seeds),
            ("EXTRA_PLATE_1", vec![plate.clone()]),
            ("EXTRA_PLATE_2", Vec::new()),
        ]
    };
    let words = crate::fj1_common::span_args(&printed_item, "mr verify ");
    let v = run(&crate::fj1_common::fill(&words, &fills(s(&[Q_A]))));
    exit(&v, 0);
    has_line(
        &out(&v),
        "plate 1 → seat @1, sc:e475-16f9-afaa-f7fd-4f76-b2a9-c35a-a49c",
    );
    assert!(
        last_out(&v).starts_with("verify: passed, but seat @1 is only filled"),
        "{}",
        out(&v)
    );
    let v = run(&crate::fj1_common::fill(&words, &fills(Vec::new())));
    exit(&v, 2);
    assert!(
        last_err(&v).starts_with("mr: seat @0, letter A: no seed and no plate given"),
        "{}",
        err(&v)
    );
}

/// `create --shapes <file>` of the one block `lines`, with Q less `--preset
/// none`, K0 K1, `--seeds "<A>,<H>"`, `--accept-12-word 1 --accept-12-word 2`
/// and `--role alice=creator:A --role bob=cosigner:H` (exit 0).
fn preset_block_run(lines: &[&str]) -> std::process::Output {
    let mut a = s(&["create", "--shapes"]);
    a.push(blocks_file(&[s(lines)]));
    let mut flags = q_flags("regtest");
    let at = flags
        .iter()
        .position(|x| x == "--preset")
        .expect("--preset");
    flags.drain(at..at + 2);
    a.extend(flags);
    a.extend(q_inputs());
    a.extend(s(&["--role", "alice=creator:A", "--role", "bob=heir:H"]));
    let o = run(&a);
    exit(&o, 0);
    o
}

#[test]
fn w14s2_preset_delta_line_shapes_block() {
    // TRACE: `create --shapes <file>` with Q less `--preset none`, K0 K1,
    // `--seeds "<A>,<H>"`, `--accept-12-word 1 --accept-12-word 2`, `--role
    // alice=creator:A --role bob=heir:H`, the file's one block `preset
    // owner-heir`, `slots none`, `delta-blocks 26280`: exit 0, set id
    // 9e4c5062598fb775; stdout holds "delta: 26,280 blocks" and no line
    // beginning "Δ = "; QOH, whose preset writes Δ, keeps its line (row
    // `w14s2_delta_default`). The same block without its `delta-blocks`
    // line: the preset wrote the Δ, so the line prints.
    let o = preset_block_run(&["preset owner-heir", "slots none", "delta-blocks 26280"]);
    has_line(&out(&o), "set id: 9e4c5062598fb775");
    has_line(&out(&o), "delta: 26,280 blocks");
    assert!(
        !out(&o).lines().any(|l| l.starts_with("Δ = ")),
        "{}",
        out(&o)
    );
    let o = preset_block_run(&["preset owner-heir", "slots none"]);
    has_line(&out(&o), "delta: 52,560 blocks");
    has_line(
        &out(&o),
        "Δ = 52,560 blocks ≈ 347 … 383 days at 9.5 to 10.5 minutes per block, from the preset",
    );
}

// ---- W23: the removed role and preset ----

#[test]
fn w23_role_value_refused() {
    // TRACE: X's command (fixture `x_run`) with roles `alice=creator:A` and
    // `bob=gift:B`: exit 1; stderr's last line exactly the unknown-role text.
    let o = x_run(&["alice=creator:A", "bob=gift:B"], &[]);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        "mr: `--role` value 2: unknown role (creator, heir, cosigner, executor or helper); write `--role NAME=ROLE[:LETTERS]`"
    );
}

#[test]
fn w23_preset_value_refused() {
    // TRACE: `mr create --scheme gift` with the fixture keys Q, K0
    // and K1 (as `w14s2_preset_menu`): exit 1; the unknown-preset refusal
    // with the six-preset menu.
    let mut a = s(&["create", "--scheme", "gift"]);
    a.extend(q_flags("regtest"));
    a.extend(s(&["--keys", Q_K0, Q_K1]));
    let o = run(&a);
    exit(&o, 2);
    assert_eq!(
        last_err(&o),
        format!(
            "mr: `--scheme`: the presets are owner-heir, owner-heir-tr, 2of3-heir, 2of3-heir-tr, 3of5-2heirs, 3of5-2heirs-tr: owner-heir (the owner spends any time, the heir after the epoch deadline); owner-heir-tr (the owner spends any time, the heir after the epoch deadline); 2of3-heir (2-of-3, or the heir after the deadline); 2of3-heir-tr (2-of-3, or the heir after the deadline); 3of5-2heirs (3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline); 3of5-2heirs-tr (3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline); {PRIVACY}"
        )
    );
}

#[test]
fn w23_help_text_clean() {
    // TRACE: `mr --help`, `mr create --help` and `mr upgrade --help`: exit 0
    // each; none of the three outputs contains "gift".
    for a in [
        vec!["--help"],
        vec!["create", "--help"],
        vec!["upgrade", "--help"],
    ] {
        let o = run(&s(&a));
        exit(&o, 0);
        assert!(
            !out(&o).to_lowercase().contains("gift") && !err(&o).to_lowercase().contains("gift"),
            "{a:?}"
        );
    }
}

// ---- P7 (spec section 18, item 10 (g) and (h)): a card with fingerprints ----

#[test]
fn pp_rv_at14_fp_card_no_nofp_sentence() {
    let line = crate::fj1_common::at4_line(&rg1a(&rg1()), None);
    holds(
        &line,
        "leaving `--seeds -` out when KIT_SEEDS is empty (this kit holds no seed) and",
    );
    holds(
        &line,
        "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds; H and T are the tip's block height",
    );
    lacks(&line, "this card carries no fingerprints");
    lacks(&line, "takes no passphrase yet");
}

#[test]
fn pp_rv_at5_fp_card_no_nofp_sentence() {
    let line = crate::fj1_common::at5_line(&rg1a(&rg1()), 0, 0);
    holds(
        &line,
        "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds; for another member, ask the creator for its `--epoch` and `--slot`",
    );
    lacks(&line, "this card carries no fingerprints");
    lacks(&line, "takes no passphrase yet");
    lacks(&line, "until `mr` takes passphrases");
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R1; b017-secret-refusal-quotes-name,
/// b5-02): the name refusals name the line and block only, never the
/// rejected text, which may be a pasted secret.
#[test]
fn secmn_shapes_name_refusals_not_echoed() {
    let at0 = "mr: `--shapes` line 1 (block 0): ";
    let with_name0 = |line: &str| {
        let mut b = qms_blocks();
        b[0][0] = line.to_owned();
        b
    };
    let long = "abandon ability able about above absent absorb";
    shapes_refused(
        &with_name0(&format!("name {long}")),
        &format!("{at0}refuge name has 46 characters: a name has 1 … 40"),
    );
    shapes_refused(
        &with_name0("name  zoo"),
        &format!("{at0}refuge name begins or ends with a space"),
    );
    let mut b = qms_blocks();
    b[1][0] = "name Family".to_owned();
    shapes_refused(
        &b,
        "mr: `--shapes` line 6 (block 1): refuge name is also block 0's",
    );
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R5; b5-03): on a later card
/// (`--root-letters`, no `--root`) W-REGROW prints a seed's words through
/// `mr child`; the creator's notes give the history-off line before their
/// first `mr child` line (spec §5c *Root mode*), and the text ends with
/// the procedure pointer that carries the wipe.
#[test]
fn secmn_wregrow_history_off_and_pointer() {
    let rn = crate::fj2_common::rn();
    let a = rg3_args(&rn, &[RG3_BLOCK], &[], &[], &[]);
    let o = crate::fj2_common::run_create(&a, "");
    exit(&o, 0);
    let m = crate::fj1_common::Made {
        args: a.clone(),
        stdout: out(&o),
        stderr: err(&o),
        strings: crate::m13a_common::card_strings(&o),
        digest: String::new(),
        set_id: String::new(),
    };
    let tail = "; see \"The offline computer\" in `mr --help`";
    let line = printed_regrow(&err(&o), 0);
    assert!(line.ends_with(tail), "W-REGROW lacks the pointer: {line}");
    let notes = m.notes("alice");
    let child = notes
        .iter()
        .position(|l| l.contains("`mr child "))
        .unwrap_or_else(|| panic!("no `mr child` line in alice's notes: {notes:#?}"));
    let off = notes
        .iter()
        .position(|l| l == mr_codec::error::HISTORY_OFF_LINE)
        .unwrap_or_else(|| panic!("no history-off line in alice's notes: {notes:#?}"));
    assert!(
        off < child,
        "history-off after the first `mr child` line: {notes:#?}"
    );
    assert_eq!(
        notes
            .iter()
            .filter(|l| *l == mr_codec::error::HISTORY_OFF_LINE)
            .count(),
        1,
        "{notes:#?}"
    );
}
