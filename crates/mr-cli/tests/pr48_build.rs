//! Spec PR 48 ("Build readings of PR 44, Q1 to Q12, the r1 N-4 reading and
//! two texts as built", §4, §5a, §7) at the CLI: a bare `sh()` body over
//! 520 bytes named by its size (reading (2)); the row-check marks of `mr
//! units` and `decode` (12); the no-seating head naming undecided seats
//! (9); a card whose valid members are all skipped (10); and §4's warning
//! tagged per card in an `export` of several cards (11). Each test is one
//! TRACE row (its name is the row's). The rows that need a faulty lowering
//! (a written-form failure) run in-process, in `src/main.rs`.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m12_common::{export, export_tip, plates};
use m13a_common::Cr;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;

/// A bare `sh()` body (spec PR 48 (2); `mr-codec`'s `pr48_build` derives
/// its sizes): 519 bytes at slot 0, 520 at slot 1 (`scale:1` makes
/// `older(16)` a two-byte push); slot 1 passes 520 bytes from epoch 3, where
/// `after(8,250,000 + 52,560·e)` becomes a four-byte push.
const SH: &str = "sh(or_d(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13),and_v(v:pkh(@14),and_v(v:older(16),and_v(v:older(17),after(8250000))))))";

/// The P2SH size cause.
const P2SH_CAUSE: &str = "its P2SH script is over 520 bytes, the most a spend may push";

/// The bare-`sh()` rule's cause (spec PR 52, §5a), which pre-empts the
/// P2SH size on [`SH`], whose body is miniscript (erratum to spec PR 48's
/// Build impact (2)).
const BARE_CAUSE: &str = "its bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it";

/// The mixing template of `pr44_build` (a height and a time lock on a path
/// once a row turns the wait into a deadline or the deadline into a wait).
const MIX: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))";

/// Its cause.
const MIX_CAUSE: &str = "the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)";

/// Both deltas, the height anchored at 900,000: the time deadline
/// 1,950,000,000 + 15,778,800·e ends slot 0 at epoch 12 (2³¹ − 1), while
/// a row with no time lock lives on to the height axis's end.
const MIX_AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(15_778_800),
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// The Q10 head with no seat missing (spec §7 `export`, PR 48 (10)).
const Q10_HEAD: &str =
    "nothing to export: no member of the given cards is scanned (each card's cause is named above)";

/// The empty-run head with a seat missing.
const MIXED_HEAD: &str = "nothing to export: no descriptor of the given cards, their seatings or bundle entries derives from the keys and seeds given (each card's missing seats or cause are named above)";

/// The [`SH`] card (S = 2, Δ = 52,560 blocks).
fn sh() -> Fx {
    Fx::new(SH).rows(&["keep scale:1"])
}

/// A card whose slot 0 ends at epoch 12 and whose slot 1 (`to-wait:1` on
/// the deadline, beside the template's block wait: a time `older()` beside
/// a block one) lives on, every member of it refused by the row check.
fn q10_rowcheck() -> Fx {
    Fx::new(MIX).axis(MIX_AXIS).rows(&["keep to-wait:1"])
}

/// The card digest's first 8 hex digits.
fn d8(fx: &Fx) -> String {
    fx.card().digest().to_hex()[..8].to_owned()
}

/// Stdout's lines.
fn out_lines(o: &Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Stderr's lines.
fn err_lines(o: &Output) -> Vec<String> {
    err(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `export` of `fx` with `rest`, and the tip unless `rest` has `--epochs`
/// (the two are one group's alternatives).
fn export_run(fx: &Fx, rest: &[&str]) -> Output {
    if rest.contains(&"--epochs") {
        export(fx, rest)
    } else {
        export_tip(fx, rest)
    }
}

/// `export` with every seat's plate and `rest`.
fn export_plates(fx: &Fx, rest: &[&str]) -> Output {
    let p = plates(fx);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.extend_from_slice(rest);
    export_run(fx, &a)
}

/// `export` of `fx` with the plate of seat 0 only and `rest`.
fn export_seat0(fx: &Fx, rest: &[&str]) -> Output {
    let p = fx.plate(0);
    let mut a: Vec<&str> = vec!["--keys", &p];
    a.extend_from_slice(rest);
    export_run(fx, &a)
}

/// `export` of `a` with `--card b`, `a`'s plates and `rest`.
fn export_two(a: &Fx, b: &Fx, keys: &[String], rest: &[&str]) -> Output {
    let mut v: Vec<String> = vec!["--card".into(), b.strings().join(" ")];
    if !keys.is_empty() {
        v.push("--keys".into());
        v.extend(keys.iter().cloned());
    }
    v.extend(rest.iter().map(|s| (*s).to_owned()));
    let r: Vec<&str> = v.iter().map(String::as_str).collect();
    export_run(a, &r)
}

// ---- (2) a bare `sh()` body over 520 bytes --------------------------------------

/// §4, §5a, §7 `export` (spec PR 48 (2), review r188 N-2; re-pinned by
/// spec PR 52, the bare-`sh()` rule, an erratum to PR 48's Build impact
/// (2)): the `sh()` card's body is miniscript, so the bare-`sh()` cause,
/// the slot's own refusal, pre-empts the P2SH size: §4 warns of slots 0
/// and 1, every member of both is skipped from epoch 0, and a `--next`
/// target's no-descriptor <reason> past the size threshold is still the
/// P2SH size; never "not well-typed".
#[test]
fn pr48_export_p2sh_skip_line_and_heads() {
    let fx = sh();
    let d = d8(&fx);
    let ending = ": owner policy, which `create` refuses; recovery skips every member of this slot and derives the rest";
    let o = export_plates(
        &fx,
        &["--epochs", "0..5", "--next", "0:4/1", "--next", "0:2/1"],
    );
    code(&o, 0);
    for s in [0, 1] {
        let w = format!("warning: slot {s}: {BARE_CAUSE}{ending}");
        assert!(err_lines(&o).contains(&w), "{}", err(&o));
    }
    let line = format!(
        "skipped: slot 1 of card {d} at epochs 2, 4 (owner policy, which `create` refuses: {BARE_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds"
    );
    assert!(out_lines(&o).contains(&line), "{}", out(&o));
    let head = format!(
        "member (4, 1) [card {d}] is skipped (owner policy, which `create` refuses: {BARE_CAUSE}); no descriptor can be written for it ({P2SH_CAUSE})"
    );
    assert!(out_lines(&o).contains(&head), "{}", out(&o));
    // Member (2, 1) is within the size limit: skipped all the same, its
    // descriptors printed for a recovery by hand.
    let head = format!(
        "member (2, 1) [card {d}] is skipped (owner policy, which `create` refuses: {BARE_CAUSE}); its descriptors, for a recovery by hand with other tools:"
    );
    assert!(out_lines(&o).contains(&head), "{}", out(&o));
    lacks(&o, "well-typed");
    // A whole range: both slots skipped from epoch 0; nothing is scanned.
    let o = export_plates(&fx, &["--epochs", "0..5"]);
    code(&o, 2);
    for s in [0, 1] {
        let line = format!(
            "skipped: slot {s} of card {d} at epochs 0 … 5 (owner policy, which `create` refuses: {BARE_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:{d}:EPOCH/{s}`, EPOCH one of those epochs"
        );
        assert!(out_lines(&o).contains(&line), "{}", out(&o));
    }
    has(&o, Q10_HEAD);
    lacks(&o, "well-typed");
}

/// §5a (spec PR 48 (2), review r189 N-1; re-pinned by spec PR 52):
/// `member`, with or without `--for-spend`, and `address` refuse a member
/// of the `sh()` card with the slot's own refusal, the bare-`sh()` cause,
/// exit 1, past the size threshold and before it.
#[test]
fn pr48_member_address_p2sh_refusal() {
    let fx = sh();
    let p = plates(&fx);
    let mut tip = tip_args();
    tip.extend(["--network".to_owned(), "testnet".to_owned()]);
    for (verb, extra) in [
        ("member", vec![]),
        ("member", vec!["--for-spend"]),
        ("address", vec!["--index", "0"]),
    ] {
        let mut rest: Vec<&str> = vec!["--epoch", "3", "--slot", "1"];
        rest.extend(extra.iter().copied());
        rest.extend(tip.iter().map(String::as_str));
        rest.push("--keys");
        rest.extend(p.iter().map(String::as_str));
        let o = mr(&args(verb, &fx.strings(), &rest));
        code(&o, 2);
        assert!(
            err(&o).contains(&format!("mr: slot 1: {BARE_CAUSE}")),
            "{verb} {extra:?}: {}",
            err(&o)
        );
        lacks(&o, P2SH_CAUSE);
        lacks(&o, "well-typed");
    }
    // Epoch 2, before the size threshold: the same refusal (the failure is
    // the slot's, the same at every epoch).
    let mut rest: Vec<&str> = vec![
        "--epoch",
        "2",
        "--slot",
        "1",
        "--index",
        "0",
        "--beyond-horizon",
    ];
    rest.extend(tip.iter().map(String::as_str));
    rest.push("--keys");
    rest.extend(p.iter().map(String::as_str));
    let o = mr(&args("address", &fx.strings(), &rest));
    code(&o, 2);
    has(&o, &format!("mr: slot 1: {BARE_CAUSE}"));
}

/// §5a (spec PR 48 (2), review r189 N-1; re-pinned by spec PR 52):
/// `create` refuses the `sh()` template itself, its body miniscript, before
/// any row, never "not well-typed".
#[test]
fn pr48_create_p2sh_refusal() {
    let rows = scratch("pr48_sh.slots", "keep scale:1\n");
    let o = Cr::new(SH)
        .table(&["--slots", &rows])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("mr: slot 0: the template's bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it: write the template in `wsh()`"),
        "{e}"
    );
    assert!(!e.contains(P2SH_CAUSE), "{e}");
    assert!(!e.contains("well-typed"), "{e}");
}

// ---- (12) the row-check marks ---------------------------------------------------

/// A P2WSH template of `n` `or_i` branches, each `pk(@b)` then `m`
/// `older()`s, the first `p` of all olders `older(17)` (a byte longer than
/// `older(1)`), branch 0 ending with `after(1260000)` (as `mr-codec`'s
/// `pr44_build`).
fn long_template(n: usize, m: usize, p: usize) -> String {
    let mut count = 0usize;
    let mut branches = Vec::new();
    for b in 0..n {
        let mut locks: Vec<String> = Vec::new();
        for _ in 0..m {
            locks.push(format!("older({})", if count < p { 17 } else { 1 }));
            count += 1;
        }
        if b == 0 {
            locks.push("after(1260000)".to_owned());
        }
        let mut inner = locks.pop().expect("a lock");
        for l in locks.into_iter().rev() {
            inner = format!("and_v(v:{l},{inner})");
        }
        branches.push(format!("and_v(v:pk(@{b}),{inner})"));
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("or_i({},{})", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("wsh({})", tree(&branches))
}

/// A [`long_template`] whose script is exactly 3,600 bytes (counted by
/// rust-miniscript, keys as 34 bytes).
fn p2wsh_3600() -> String {
    for p in 0..=960 {
        let t = long_template(12, 80, p);
        let body = t
            .strip_prefix("wsh(")
            .and_then(|b| b.strip_suffix(')'))
            .expect("wsh")
            .replace('@', "K");
        let size = miniscript::Miniscript::<String, miniscript::Segwitv0>::from_str_insane(&body)
            .expect("miniscript")
            .script_size();
        if size == 3_600 {
            return t;
        }
    }
    panic!("no padding gives a 3,600-byte script");
}

/// §5a (spec PR 48 (12)): `mr units` and `decode` mark an operation whose
/// member would pass the size limit by the size: on the `sh()` template,
/// add-wait on its `multi` unit is now marked by the bare-`sh()` cause
/// (spec PR 52, which pre-empts the P2SH size: a lock on a bare `sh()` is
/// miniscript there; re-pinned); on a 3,600-byte P2WSH
/// template (`mr units` alone: no card holds it), add-deadline-height on a
/// branch with no `after()`, "its P2WSH script would be over 3,600 bytes,
/// which is not standard"; never "not well-typed".
#[test]
fn pr48_units_decode_size_marks() {
    let p2sh = "  add-wait: refused by the member row check (its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it)";
    let p2wsh = "  add-deadline-height: refused by the member row check (its P2WSH script would be over 3,600 bytes, which is not standard)";
    let o = mr(&["units", SH, "--network", "testnet"]);
    code(&o, 0);
    assert!(out_lines(&o).iter().any(|l| l == p2sh), "{}", out(&o));
    lacks(&o, "well-typed");
    // `decode` indents its unit lines under its own head.
    let o = mr(&args("decode", &sh().strings(), &["--network", "testnet"]));
    code(&o, 0);
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.trim_start() == p2sh.trim_start()),
        "{}",
        out(&o)
    );
    lacks(&o, "well-typed");
    let long = p2wsh_3600();
    let o = mr(&["units", &long, "--network", "testnet"]);
    code(&o, 0);
    assert!(out_lines(&o).iter().any(|l| l == p2wsh), "{}", out(&o));
    lacks(&o, "well-typed");
    // No card holds this template (its 6,101 bytes need 136 chunks, over
    // 64): `decode`'s P2WSH mark is `mr units`' text, as built.
}

// ---- (9) undecided seats in the no-seating head -----------------------------------

/// §7 `export` (spec PR 48 (9), review r187 N-1): with undecided seats and
/// no `--try-seatings`, a skipped `--next` target no seating fills names
/// them as undecided, "no seating fills it (seats @0, @1, @2 undecided)",
/// never as missing.
#[test]
fn pr48_export_no_seating_head_undecided() {
    let mut fx = Fx::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:pk(@2),and_v(v:after(1950000000),older(144))))))",
    )
    .axis(MIX_AXIS)
    .rows(&["keep to-deadline:0"])
    .no_fingerprints();
    fx.shared_path = true;
    let d = d8(&fx);
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--epochs", "0..2", "--keys", &p[0], &p[1], "--next", "0:1/1",
        ],
    );
    let head = format!(
        "member (1, 1) [card {d}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); no descriptor can be written for it: no seating fills it (seats @0, @1, @2 undecided)"
    );
    assert!(out_lines(&o).contains(&head), "{}", out(&o));
    lacks(&o, "missing)");
}

// ---- PR 52 Build impact (4): Q9's singular form through §4's E42 construction (review whole-diff-mr-pr51 r1 M-2)

#[test]
fn pr52_export_no_seating_head_one_undecided_seat() {
    // §4's E42 construction: seats on one shared origin path, the card's
    // fingerprints declared, plates 1 and 3 confirming seats @0 and @2 by
    // fingerprint, and a plate for seat @1 whose fingerprint is disputed
    // left as the one key for the one remaining seat: the plate is not
    // seated by elimination, so seat @1 is undecided. A `--next` target
    // the row check skips, with no `--try-seatings`, then gets the
    // singular head "(seat @1 undecided)", not "missing". A confirm row:
    // it passes at RED, as built.
    let mut fx = Fx::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:pk(@2),and_v(v:after(1950000000),older(144))))))",
    )
    .axis(EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: Some(900_000),
        anchor_time: None,
    })
    .rows(&["keep to-deadline:0"]);
    fx.shared_path = true;
    let d = d8(&fx);
    let disputed = fx.plate_of(1, &SeedSpec::tag(1, "pr52-disputed"), true, None);
    let (p0, p2) = (fx.plate(0), fx.plate(2));
    let o = export(
        &fx,
        &[
            "--epochs", "0..2", "--keys", &p0, &disputed, &p2, "--next", "0:1/1",
        ],
    );
    let head = format!(
        "member (1, 1) [card {d}] is skipped (owner policy, which `create` refuses: the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)); no descriptor can be written for it: no seating fills it (seat @1 undecided)"
    );
    assert!(out_lines(&o).contains(&head), "{}", out(&o));
    lacks(&o, "missing)");
    lacks(&o, "seats @");
}

// ---- (10) a card whose valid members are all skipped ------------------------------

/// The Q10 line of card `c` over `lo … hi`, with or without the keep
/// clause.
fn q10_line(c: usize, lo: u64, hi: u64, keep: bool) -> String {
    let mut l = format!(
        "card {c}: no member in epochs {lo} … {hi} is scanned: each valid one is skipped (`mr decode` on the card names each slot's cause)"
    );
    if keep {
        l.push_str("; keep this card: its skipped members may hold funds");
    }
    l
}

/// §7 `export` (spec PR 48 (10), review r187 M-3, M-5): an `--epochs` run
/// whose valid members the row check skips all names the card "card 1: no
/// member in epochs 13 … 14 is scanned: …; keep this card: …" (never "no
/// member is valid"), prints the "skipped: …" line with its `--next`
/// command, and refuses, exit 1, "nothing to export: no member of the given
/// cards is scanned (each card's cause is named above)", the keys and seeds
/// not blamed.
#[test]
fn pr48_export_q10_range_rowcheck_refused() {
    let fx = q10_rowcheck();
    let d = d8(&fx);
    let o = export_plates(&fx, &["--epochs", "13..14"]);
    code(&o, 2);
    let lines = out_lines(&o);
    assert!(lines.contains(&q10_line(1, 13, 14, true)), "{}", out(&o));
    assert!(
        lines.contains(&format!(
            "skipped: slot 1 of card {d} at epochs 13 … 14 (owner policy, which `create` refuses: {MIX_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:{d}:EPOCH/1`, EPOCH one of those epochs"
        )),
        "{}",
        out(&o)
    );
    assert!(
        err_lines(&o).contains(&format!("mr: {Q10_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "no member is valid");
    lacks(&o, "derives from the keys and seeds given");
}

/// §7 `export` (spec PR 48 (10), review r187 M-3, r188 M-5): beside a card
/// with descriptors, the Q10 card is named, not refused: the line on
/// stdout, as a warning and at the heir file's head; the run exits 0.
#[test]
fn pr48_export_q10_range_beside_other_card_named() {
    let a = q10_rowcheck();
    let b = Fx::new(m12_common::OH);
    let path = scratch("pr48_q10_heir.txt", "");
    std::fs::remove_file(&path).expect("fresh path");
    let o = export_two(
        &a,
        &b,
        &plates(&a),
        &["--epochs", "13..14", "--heir-file", &path],
    );
    code(&o, 0);
    let line = q10_line(1, 13, 14, true);
    assert!(out_lines(&o).contains(&line), "{}", out(&o));
    assert!(
        err_lines(&o).contains(&format!("warning: {line}")),
        "{}",
        err(&o)
    );
    let text = std::fs::read_to_string(&path)
        .expect("heir file")
        .replace("\r\n", "\n");
    assert!(text.lines().any(|l| l == line), "{text}");
    lacks(&o, "no member is valid");
}

/// §7 `export` (spec PR 48 (10), review r187 I-1): a range whose only
/// skipped members are a no-path row's (a key-path-only `tr()` with an
/// unspendable internal key, §5a) names the card with the line ending at
/// "cause)", a member with no spending path holding nothing; the members
/// are in no call.
#[test]
fn pr48_export_q10_range_no_path_ends_at_cause() {
    let fx = Fx::new(
        "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1950000000))})"
            .replace("NUMS", mr_codec::tree::NUMS_X_ONLY_HEX)
            .as_str(),
    )
    .axis(MIX_AXIS)
    .rows(&["off off"]);
    let o = export_plates(&fx, &["--epochs", "13..14"]);
    code(&o, 2);
    assert!(
        out_lines(&o).contains(&q10_line(1, 13, 14, false)),
        "{}",
        out(&o)
    );
    lacks(&o, "keep this card");
    assert!(
        err_lines(&o).contains(&format!("mr: {Q10_HEAD}")),
        "{}",
        err(&o)
    );
    assert!(!out(&o).contains(m12_common::CALL_FEED), "{}", out(&o));
}

/// §7 `export` (spec PR 48 (10), review r187 M-4, r189 I-1, M-1): the Q10
/// card with a seat missing gets its missing-seat lines, never the
/// want-of-seat refusal, and the head "… (each card's missing seats or
/// cause are named above)".
#[test]
fn pr48_export_q10_seat_missing_alone() {
    let fx = q10_rowcheck();
    let o = export_seat0(&fx, &["--epochs", "13..14"]);
    code(&o, 2);
    assert!(
        out_lines(&o).contains(&q10_line(1, 13, 14, true)),
        "{}",
        out(&o)
    );
    has(&o, "card 1: seat @1 (letter B");
    assert!(
        err_lines(&o).contains(&format!("mr: {MIXED_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "nothing to export for card");
}

/// §7 `export` (spec PR 48 (10), review r188 M-3, r189 I-1): the same
/// beside a want-of-seat card: each card's missing-seat lines, and the
/// mixed head, not the want-of-seat refusal.
#[test]
fn pr48_export_q10_seat_missing_beside_want_of_seat() {
    let a = q10_rowcheck();
    let b = Fx::new(m12_common::OH);
    let o = export_two(&a, &b, &[a.plate(0)], &["--epochs", "13..14"]);
    code(&o, 2);
    assert!(
        out_lines(&o).contains(&q10_line(1, 13, 14, true)),
        "{}",
        out(&o)
    );
    has(&o, "card 1: seat @1 (letter B");
    has(&o, "card 2: seat @1 (letter B");
    assert!(
        err_lines(&o).contains(&format!("mr: {MIXED_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "nothing to export for card");
}

/// §7 `export` (spec PR 48 (10), review r188 M-6, r189 M-1): a card of
/// `--next` targets all skipped takes the Q10 heads: with no seat missing
/// (a target md-codec does not write, the `sh()` card's (4, 1)), "nothing to
/// export: no member of the given cards is scanned (each card's cause is
/// named above)"; with a seat missing (the mixing card's (13, 1) with seat
/// 0's plate alone, alone and beside a want-of-seat card), its missing-seat
/// lines and the mixed head; never the want-of-seat refusal.
#[test]
fn pr48_export_q10_next_targets_heads() {
    let fx = sh();
    let o = export_plates(&fx, &["--next", "0:4/1"]);
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (4, 1) the row check refuses it (owner policy; no descriptor can be written for it)",
    );
    assert!(
        err_lines(&o).contains(&format!("mr: {Q10_HEAD}")),
        "{}",
        err(&o)
    );
    let fx = q10_rowcheck();
    let o = export_seat0(&fx, &["--next", "0:13/1"]);
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (13, 1) the row check refuses it (owner policy; no descriptor can be written for it)",
    );
    has(&o, "card 1: seat @1 (letter B");
    assert!(
        err_lines(&o).contains(&format!("mr: {MIXED_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "nothing to export for card");
    let b = Fx::new(m12_common::OH);
    let (da, db) = (d8(&fx), d8(&b));
    let ta = format!("0:{da}:13/1");
    let tb = format!("0:{db}:0/0");
    let o = export_two(&fx, &b, &[fx.plate(0)], &["--next", &ta, "--next", &tb]);
    code(&o, 2);
    has(&o, "card 1: seat @1 (letter B");
    has(&o, "card 2: seat @1 (letter B");
    assert!(
        err_lines(&o).contains(&format!("mr: {MIXED_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "nothing to export for card");
}

/// §7 `export` (spec PR 48 (10), review r190 M-2, r191 M-2): an empty run
/// of a card whose `--next` targets name no valid member beside a card of
/// `--next` targets all skipped, no seat missing, takes the Q10 head,
/// neither card's cause being the keys. (A range card always holds a valid
/// member, an `--epochs` start past its last valid epoch being refused, so
/// the invalid card is the targets' form, and so, the run being narrowed,
/// is the Q10 card.)
#[test]
fn pr48_export_q10_head_over_invalid_target() {
    let a = sh();
    // Slot 1 of `b` ends 30 epochs before slot 0 (9,488): (9,470, 1) exists
    // and is invalid.
    let b = Fx::new(m12_common::OH).rows(&["keep shift:+30"]);
    let (da, db) = (d8(&a), d8(&b));
    let ta = format!("0:{da}:4/1");
    let tb = format!("0:{db}:9470/1");
    let o = export_two(&a, &b, &plates(&a), &["--next", &ta, "--next", &tb]);
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (4, 1) the row check refuses it (owner policy; no descriptor can be written for it)",
    );
    has(&o, "card 2: no member the `--next` targets name is valid");
    assert!(
        err_lines(&o).contains(&format!("mr: {Q10_HEAD}")),
        "{}",
        err(&o)
    );
    lacks(&o, "derives from the keys and seeds given");
}

// ---- (11) §4's warning per card ---------------------------------------------------

/// §4, §5a (spec PR 48 (11), review r190 I-2, M-3, r191 M-1): in an `export`
/// of two cards with the same refused row, §4's warning prints once per
/// card, each starting "card <c> [<d8>]: ", where the build printed it once
/// naming no card.
#[test]
fn pr48_export_policy_warning_tagged_per_card() {
    let a = m12_mix();
    let mut b = m12_mix();
    b.horizon = Some(20);
    assert_ne!(d8(&a), d8(&b));
    let o = export_two(&a, &b, &plates(&a), &[]);
    code(&o, 0);
    let tail = format!(
        "slot 1, epoch 0: {MIX_CAUSE}: owner policy, which `create` refuses; recovery skips this row's members that fail it and derives the rest"
    );
    let lines = err_lines(&o);
    for (c, fx) in [(1, &a), (2, &b)] {
        let want = format!("warning: card {c} [{}]: {tail}", d8(fx));
        assert_eq!(
            lines.iter().filter(|l| **l == want).count(),
            1,
            "{}",
            err(&o)
        );
    }
    assert!(!lines.contains(&format!("warning: {tail}")), "{}", err(&o));
}

/// §4 (spec PR 48 (11), review r1 M-2): the card's own §4 warnings (seats
/// sharing an origin path; a hash fragment) take the card tag too in an
/// `export` of several cards, so the same text for two cards prints once per
/// card, each starting "card <c> [<d8>]: ", and a one-card run prints it
/// untagged.
#[test]
fn pr48_export_card_warnings_tagged_per_card() {
    // Without fingerprints: spec PR 50 (11) drops the shared-path warning
    // where the seats declare different fingerprints.
    let mut a = Fx::new(m12_common::MULTI);
    a.shared_path = true;
    a.fingerprints = false;
    // A second card of another template (the same keys), so a second digest.
    let mut b = Fx::new("wsh(multi(1,@0,@1,@2))");
    b.shared_path = true;
    b.fingerprints = false;
    assert_ne!(d8(&a), d8(&b));
    let text = "@0 and @1 share the origin path ";
    let o = export_two(&a, &b, &plates(&a), &["--epochs", "0..0"]);
    let lines = err_lines(&o);
    let mut tails: Vec<String> = Vec::new();
    for (c, fx) in [(1, &a), (2, &b)] {
        let head = format!("warning: card {c} [{}]: ", d8(fx));
        let found: Vec<&String> = lines
            .iter()
            .filter(|l| l.starts_with(&head) && l.contains(text))
            .collect();
        assert_eq!(found.len(), 1, "{}", err(&o));
        tails.push(found[0][head.len()..].to_owned());
    }
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("warning: @0 and @1 share")),
        "{}",
        err(&o)
    );
    // The two texts differ only by the tag.
    assert_eq!(tails[0], tails[1]);
    // A one-card run: untagged.
    let p = plates(&a);
    let mut rest: Vec<&str> = vec!["--epochs", "0..0", "--keys"];
    rest.extend(p.iter().map(String::as_str));
    let o = export(&a, &rest);
    assert!(
        err_lines(&o)
            .iter()
            .any(|l| l.starts_with("warning: @0 and @1 share")),
        "{}",
        err(&o)
    );
    lacks(&o, "warning: card 1 [");
}

/// §4 (spec PR 48 (11), review r1 M-2): a hash-fragment card beside another
/// card in one `export` names its card in the warning, "card 1 [<d8>]: this
/// card's template has a hash fragment: ..."; read alone it is untagged.
#[test]
fn pr48_export_hash_fragment_warning_tagged() {
    let text = "this card's template has a hash fragment: a path through it needs a preimage no kit holds, and mr's tests count it as never spendable";
    let hash = vector("m6_pay_vec_hash_fragment_warn")["card"]
        .as_str()
        .unwrap()
        .to_owned();
    let other = sh();
    let sd = seeds_arg(&[&SeedSpec::tag(0, TAG), &SeedSpec::tag(1, TAG)]);
    let mut a = args("export", &[hash.clone()], &["--network", "testnet"]);
    a.extend(["--card".to_owned(), other.strings().join(" ")]);
    a.extend(["--epochs".to_owned(), "0..0".to_owned()]);
    a.extend(["--seeds".to_owned(), sd.clone()]);
    let o = mr(&a);
    let tagged = err_lines(&o)
        .into_iter()
        .find(|l| l.contains(text))
        .unwrap_or_else(|| panic!("no warning:\n{}", err(&o)));
    assert!(
        tagged.starts_with("warning: card 1 [") && tagged.contains("]: this card's template"),
        "{tagged}"
    );
    assert!(
        !err_lines(&o).contains(&format!("warning: {text}")),
        "{}",
        err(&o)
    );
    // Alone: untagged.
    let mut a = args("export", &[hash], &["--network", "testnet"]);
    a.extend(["--epochs".to_owned(), "0..0".to_owned()]);
    a.extend(["--seeds".to_owned(), sd]);
    let o = mr(&a);
    assert!(
        err_lines(&o).contains(&format!("warning: {text}")),
        "{}",
        err(&o)
    );
}

/// §4 (spec PR 48 (11), *default*): a one-card `export`, `decode` and
/// `verify` print §4's warning untagged, as built (`member --for-spend`,
/// which reads one card too, is not run here; review r1 N-1).
#[test]
fn pr48_policy_warning_untagged_one_card() {
    let fx = m12_mix();
    let tail = format!(
        "warning: slot 1, epoch 0: {MIX_CAUSE}: owner policy, which `create` refuses; recovery skips this row's members that fail it and derives the rest"
    );
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    assert!(err_lines(&o).contains(&tail), "{}", err(&o));
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    assert!(err_lines(&o).contains(&tail), "{}", err(&o));
    let p = plates(&fx);
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--keys"];
    rest.extend(p.iter().map(String::as_str));
    let o = mr(&args("verify", &fx.strings(), &rest));
    assert!(err_lines(&o).contains(&tail), "{}", err(&o));
    lacks(&o, "warning: card 1 [");
}

/// `pr44_build`'s mixing card (S = 2; slot 1's members fail the row check
/// at every epoch).
fn m12_mix() -> Fx {
    Fx::new(MIX)
        .axis(EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: Some(900_000),
            anchor_time: None,
        })
        .rows(&["keep to-deadline:0"])
}
