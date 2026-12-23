//! M11 rows every verb shares (spec §3 verify-only reading, §5 invalid
//! members, §5a row checks, §7 `--keys`, `--network`, the tip line and
//! `--time`, §4 hash fragments, §7a presigned moves).
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::{EpochAxis, Tip};
use mr_codec::{Network, tip};
use std::process::Output;

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

fn tip_of(fx: &Fx) -> (i64, i64) {
    if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    }
}

/// `mr <verb> <card> --network <fx's> <rest>`.
fn run(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), rest);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    mr(&a)
}

/// `mr <verb> <card> --network … --height --time <tip> <rest>`.
fn at_tip(verb: &str, fx: &Fx, t: (i64, i64), rest: &[&str]) -> Output {
    let (h, s) = (t.0.to_string(), t.1.to_string());
    let mut r: Vec<&str> = vec!["--height", &h, "--time", &s];
    r.extend_from_slice(rest);
    run(verb, fx, &r)
}

fn seeds(fx: &Fx) -> String {
    let specs: Vec<&SeedSpec> = fx.owners.iter().collect();
    seeds_arg(&specs)
}

/// `member` or `address` of (e, s) with every owner's seed.
fn handout(verb: &str, fx: &Fx, e: u64, s: usize, rest: &[&str]) -> Output {
    let sd = seeds(fx);
    let (es, ss) = (e.to_string(), s.to_string());
    let mut r: Vec<&str> = vec!["--epoch", &es, "--slot", &ss, "--seeds", &sd];
    if verb == "address" {
        r.extend(["--index", "0"]);
    }
    r.extend_from_slice(rest);
    at_tip(verb, fx, tip_of(fx), &r)
}

// ---- §3: every reading verb verifies only ----------------------------------------

#[test]
fn m11_cli_verbs_verify_only() {
    let fx = Fx::new(OH);
    let good = fx.strings();
    assert_eq!(good.len(), 1);
    let mut c: Vec<char> = good[0].chars().collect();
    c[8] = if c[8] == 'q' { 'p' } else { 'q' };
    let broken: String = c.iter().collect();
    let sd = seeds(&fx);
    let tip = ["--height", "1000000", "--time", "1900000000"];
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("decode", vec![]),
        ("units", vec![]),
        ("verify", vec!["--seeds", &sd]),
        (
            "member",
            [
                &["--epoch", "0", "--slot", "0", "--seeds", &sd][..],
                &tip[..],
            ]
            .concat(),
        ),
        (
            "address",
            [
                &[
                    "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &sd,
                ][..],
                &tip[..],
            ]
            .concat(),
        ),
        ("current", [&["--lead", "1y"][..], &tip[..]].concat()),
    ];
    for (verb, rest) in cases {
        let mut a = vec![verb.to_owned(), broken.clone()];
        a.extend(rest.iter().map(|s| (*s).to_owned()));
        a.extend(testnet());
        let o = mr(&a);
        assert_ne!(o.status.code(), Some(0), "{verb}: {}", all(&o));
        has(&o, "the mr1 checksum does not verify");
        assert!(!all(&o).contains(&good[0]), "{verb} corrected silently");
    }
}

// ---- §5 and §5a: recovery skips and names, hand-out refuses ---------------------------

/// The epoch-21 vector's card: slot 1's member leaves its range at epoch 21.
fn epoch21() -> Fx {
    let v = vector("m3_eval_vec_epoch21_member_invalid");
    let axis = EpochAxis {
        delta_height: Some(v["axis"]["delta_blocks"].as_u64().unwrap() as u32),
        delta_time: None,
        anchor_height: None,
        anchor_time: None,
    };
    Fx::new(v["template"].as_str().unwrap())
        .axis(axis)
        .rows(&["keep shift:+30420"])
}

#[test]
fn m11_cli_invalid_member_skip_or_refuse() {
    let fx = epoch21();
    let invalid = "member (21, 1) is invalid";
    // Hand-out verbs refuse it.
    for verb in ["member", "address"] {
        let o = handout(verb, &fx, 21, 1, &["--beyond-horizon"]);
        code(&o, 2);
        has(&o, invalid);
    }
    // The recovery route names it, and derives the other members.
    let o = handout("member", &fx, 21, 1, &["--for-spend"]);
    code(&o, 2);
    has(&o, invalid);
    code(&handout("member", &fx, 21, 0, &["--for-spend"]), 0);
    code(&handout("member", &fx, 20, 1, &["--for-spend"]), 0);
    // Reading the card is unaffected.
    code(&run("decode", &fx, &[]), 0);
}

#[test]
fn m11_cli_rowcheck_fail_skip_named() {
    // Slot 1 turns @1's block wait into a height deadline beside its time
    // deadline: a path with both kinds of after() (a row `create` refuses,
    // possible only across releases).
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))")
        .axis(EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: Some(900_000),
            anchor_time: None,
        })
        .rows(&["keep to-deadline:0"]);
    let o = handout("member", &fx, 0, 1, &["--for-spend"]);
    code(&o, 2);
    has(&o, "slot 1, epoch 0: the row creates timelock mixing");
    // Every recovery verb names the row in §4's warning (spec PR 44 (2):
    // recovery skips the row's members that fail the row check).
    let named = "slot 1, epoch 0: the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379): owner policy, which `create` refuses; recovery skips this row's members that fail it and derives the rest";
    let o = handout("member", &fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    has(&o, named);
    let o = run("decode", &fx, &[]);
    code(&o, 0);
    has(&o, named);
    let sd = seeds(&fx);
    has(&run("verify", &fx, &["--seeds", &sd]), named);
    // A hand-out verb refuses the member instead of warning.
    lacks(&handout("member", &fx, 0, 0, &[]), named);
}

// ---- §7: --keys, --keys-file bindings, --network ---------------------------------------

#[test]
fn m11_cli_keys_forms() {
    let fx = Fx::new(OH);
    let (r0, r1) = (fx.record(0), fx.record(1));
    // verify: records are keys.
    code(&run("verify", &fx, &["--keys", &r0, &r1]), 0);
    // member --for-spend: a record is refused.
    let o = handout("member", &fx, 0, 0, &["--for-spend", "--keys", &r0]);
    code(&o, 2);
    has(&o, "record 1");
    // decode takes no --keys (E45).
    code(&run("decode", &fx, &["--keys", &r0]), 64);
    // mk1 plates everywhere keys are taken.
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    code(&run("verify", &fx, &["--keys", &p0, &p1]), 0);
    let t = tip_of(&fx);
    let (h, s) = (t.0.to_string(), t.1.to_string());
    // Errata E57: every seat a plate alone fills needs its value.
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let o = run(
        "address",
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--height",
            &h,
            "--time",
            &s,
            "--keys",
            &p0,
            &p1,
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
        ],
    );
    code(&o, 0);
}

#[test]
fn m11_cli_keys_binding_numbering() {
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let (b0, b1) = (format!("@0={p0}"), format!("@1={p1}"));
    let (s0, s1) = (format!("@0={p1}"), format!("@1={p0}"));
    let t = tip_of(&fx);
    let (h, s) = (t.0.to_string(), t.1.to_string());
    // Errata E57: every seat a plate alone fills needs its value.
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let addr = |k0: &str, k1: &str| {
        run(
            "address",
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--index",
                "0",
                "--height",
                &h,
                "--time",
                &s,
                "--keys",
                k0,
                k1,
                "--seat-check",
                &v0,
                "--seat-check",
                &v1,
            ],
        )
    };
    // The stored numbering (member's): each plate bound to its own seat.
    code(&addr(&b0, &b1), 0);
    code(&addr(&s0, &s1), 2);
    code(&run("verify", &fx, &["--keys", &b0, &b1]), 0);
    code(&run("verify", &fx, &["--keys", &s0, &s1]), 2);
}

#[test]
fn m11_cli_network() {
    // Address format per network.
    for (net, prefix) in [
        (Network::Main, "bc1q"),
        (Network::Testnet, "tb1q"),
        (Network::Signet, "tb1q"),
        (Network::Regtest, "bcrt1q"),
    ] {
        let fx = Fx::new(OH).network(net);
        let o = handout("address", &fx, 0, 0, &[]);
        code(&o, 0);
        crate::m11_common::has_address(&o, "receive", 0, prefix);
    }
    // xpub or tpub in a policy.
    let o = handout(
        "member",
        &Fx::new(OH).network(Network::Main),
        0,
        0,
        &["--as", "policy"],
    );
    code(&o, 0);
    has(&o, "]xpub");
    let o = handout(
        "member",
        &Fx::new(OH).network(Network::Signet),
        0,
        0,
        &["--as", "policy"],
    );
    code(&o, 0);
    has(&o, "]tpub");
    // The coin type it used.
    let o = handout(
        "member",
        &Fx::new(OH).network(Network::Main),
        0,
        0,
        &["--for-spend"],
    );
    code(&o, 0);
    has(&o, "coin type 0");
    // The anchor: mainnet refuses a tip far off it, testnet only warns.
    let off = (MAIN_TIP.0 + 50_000, MAIN_TIP.1);
    let main = Fx::new(OH).network(Network::Main);
    code(&at_tip("current", &main, off, &["--lead", "1y"]), 8);
    let test = Fx::new(OH);
    code(&at_tip("current", &test, off, &["--lead", "1y"]), 0);
    // `mainnet` is the same network; a bad name is a usage error.
    let mut a = args(
        "current",
        &main.strings(),
        &["--lead", "1y", "--network", "mainnet"],
    );
    a.extend(["--height", "900000", "--time", "1749571767"].map(String::from));
    code(&mr(&a), 0);
    code(&run("decode", &Fx::new(OH), &["--network", "moon"]), 64);
}

// ---- §6/§7: the tip line --------------------------------------------------------------

fn tip_line(t: (i64, i64)) -> String {
    tip::tip_line(Tip {
        height: t.0,
        time: t.1,
    })
}

#[test]
fn m11_cli_print_tip_line() {
    // "tip = …; this must be the current tip", before any verdict: the
    // first line on stdout.
    let fx = Fx::new(OH);
    let want = tip_line(TIP);
    assert!(want.starts_with("tip = 1,000,000, ≈ "), "{want}");
    for o in [
        handout("member", &fx, 0, 0, &[]),
        handout("address", &fx, 0, 0, &[]),
        at_tip("current", &fx, TIP, &["--lead", "1y"]),
    ] {
        code(&o, 0);
        assert_eq!(out(&o).lines().next(), Some(want.as_str()), "{}", all(&o));
    }
    // A refused run still printed the tip first.
    let o = handout("address", &Fx::new(OH).rows(&["keep open"]), 0, 1, &[]);
    code(&o, 8);
    has(&o, &want);
}

#[test]
fn m11_cli_print_tip_used() {
    // Every tip-taking verb prints the tip it used, with its date.
    let fx = Fx::new(OH);
    for t in [TIP, (1_100_000, 1_960_000_000)] {
        let want = tip_line(t);
        has(&at_tip("current", &fx, t, &["--lead", "1y"]), &want);
        let sd = seeds(&fx);
        for (verb, extra) in [("member", vec![]), ("address", vec!["--index", "0"])] {
            let mut r = vec!["--epoch", "0", "--slot", "0", "--seeds", &sd];
            r.extend(extra);
            has(&at_tip(verb, &fx, t, &r), &want);
        }
        has(
            &at_tip(
                "member",
                &fx,
                t,
                &["--epoch", "0", "--slot", "0", "--seeds", &sd, "--for-spend"],
            ),
            &want,
        );
    }
}

#[test]
fn m11_common_time_u32() {
    // --time takes any u32 on every verb that takes a tip, and refuses
    // above.
    let fx = Fx::new(OH);
    let sd = seeds(&fx);
    let max = "4294967295";
    let over = "4294967296";
    for t in [max, over] {
        let want_usage = t == over;
        let runs = [
            run(
                "current",
                &fx,
                &["--lead", "1y", "--height", "1000000", "--time", t],
            ),
            run(
                "member",
                &fx,
                &[
                    "--epoch", "0", "--slot", "0", "--seeds", &sd, "--height", "1000000", "--time",
                    t,
                ],
            ),
            run(
                "address",
                &fx,
                &[
                    "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &sd, "--height",
                    "1000000", "--time", t,
                ],
            ),
        ];
        for o in runs {
            assert_eq!(
                o.status.code() == Some(2),
                want_usage,
                "--time {t}: {}",
                all(&o)
            );
        }
    }
    code(
        &run(
            "current",
            &fx,
            &["--lead", "1y", "--height", "1000000", "--time", max],
        ),
        0,
    );
}

// ---- §4: the hash-fragment warning in the recovery verbs --------------------------------

#[test]
fn m11_recovery_hash_fragment_warn() {
    // The library vector's card (a raw writer past mr's lexer): `decode`,
    // `verify` and `member --for-spend` print the warning.
    let text = "this card's template has a hash fragment: a path through it needs a preimage no kit holds, and mr's tests count it as never spendable";
    let card = vector("m6_pay_vec_hash_fragment_warn")["card"]
        .as_str()
        .unwrap()
        .to_owned();
    let sd = seeds_arg(&[&SeedSpec::tag(0, TAG)]);
    let go = |verb: &str, rest: &[&str]| {
        let mut a = args(verb, std::slice::from_ref(&card), rest);
        a.extend(testnet());
        mr(&a)
    };
    has(&go("decode", &[]), text);
    has(&go("verify", &["--seeds", &sd]), text);
    has(
        &go(
            "member",
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--seeds",
                &sd,
                "--for-spend",
                "--height",
                "1000000",
                "--time",
                "1900000000",
            ],
        ),
        text,
    );
    // M12: `export`, the scan path, prints it too.
    has(
        &go(
            "export",
            &[
                "--seeds",
                &sd,
                "--height",
                "1000000",
                "--time",
                "1900000000",
                "--no-child-discovery",
            ],
        ),
        text,
    );
    // Not a recovery verb.
    lacks(&go("units", &[]), text);
}

// ---- §7a: presigned moves ---------------------------------------------------------

#[test]
fn m11_doc_presigned_moves() {
    let o = mr(&["address", "--help"]);
    code(&o, 0);
    let help = out(&o).replace("\r\n", "\n");
    let flat = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(
            "Presigned moves (§10) stay broadcastable until their inputs are spent and do not \
             protect coins past the epoch deadline: migrate to a fresh epoch before leaving, and \
             on return treat the transaction as live until its coins are moved"
        ),
        "{help}"
    );
}
