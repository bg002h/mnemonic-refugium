//! M14: the §7a recipes end to end on a regtest Bitcoin Core (plan §3 M14;
//! spec §7a "Spending and migrating without the app", §9 Q4, §10).
//!
//! Every Core test starts its own regtest node (`m14_common::Core`) and is
//! `#[ignore]`d: `scripts/regtest-spend/run.sh` runs them (nextest
//! `--run-ignored all`), so elsewhere they show as ignored, never as
//! passed; run anyway without a `bitcoind`, each prints one `skipped:`
//! line. See `m14_common` for `MR_BITCOIN_BIN` and `MR_REQUIRE_BITCOIND`. Each test
//! function carries its TRACE row's name. Keys are the public test seeds of
//! `m11_common`; a Core signer wallet stands in for each seat's device.

mod m11_common;
mod m13a_common;
mod m14_common;
mod seeds_stdin;

use std::collections::BTreeMap;
use std::process::Output;

use m11_common::*;
use m13a_common::Cr;
use m14_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use serde_json::Value;

/// The height deadline at epoch 0 (a regtest tip starts near 100).
const H0: u64 = 6000;
/// Δ in blocks.
const DELTA: u64 = 3000;

/// The height axis Δ = 3,000 blocks, anchored by the template's `after()`.
const AXIS: EpochAxis = EpochAxis {
    delta_height: Some(3000),
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// Owner-heir: owner A alone, heir B after the deadline.
fn oh_template() -> String {
    format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({H0}))))")
}

/// The owner-heir card, rows 1 … S − 1 as given.
fn oh(rows: &[&str]) -> RtCard {
    RtCard::from_fx(
        &Fx::new(&oh_template())
            .axis(AXIS)
            .rows(rows)
            .network(Network::Regtest),
    )
}

/// The deadline of epoch `e` at slot 0.
fn deadline(e: u64) -> u64 {
    H0 + e * DELTA
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_stock_core() {
    // §7a "Sweep on stock Core": one watch-only wallet, one importdescriptors
    // call for every member to be swept, listunspent on both chains,
    // walletcreatefundedpsbt (every UTXO an input, no change), sign,
    // finalize, send.
    let Some(core) = Core::start("sweep_stock_core") else {
        return;
    };
    let card = oh(&["keep shift:+1"]);
    // Receive at (0, 0) and (0, 1), on the receive and the change chains.
    let a00 = card.addr(&core, 0, 0, 0, &[]);
    let c00 = card.addr(&core, 0, 0, 3, &["--change"]);
    let a01 = card.addr(&core, 0, 1, 7, &[]);
    for a in [&a00, &c00, &a01] {
        core.fund(a, 1.0);
    }
    let (m00, o00) = card.for_spend(&core, 0, 0, &[]);
    let (m01, _) = card.for_spend(&core, 0, 1, &[]);
    // The JSON is importdescriptors' as printed: inactive, rescanning from
    // genesis, the receive chain then the change chain.
    for m in [&m00, &m01] {
        let a = m.as_array().expect("array");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["internal"], Value::Bool(false));
        assert_eq!(a[1]["internal"], Value::Bool(true));
        for d in a {
            assert_eq!(d["active"], Value::Bool(false));
            assert_eq!(d["timestamp"], serde_json::json!(0));
        }
    }
    has(&o00, "import every member to be swept in one call");
    watch(&core, "relict", &[&m00, &m01]);
    // (2) Both chains of (0, 0) are listed; (0, 1)'s UTXO is its own.
    let u00 = utxos_of(&core, "relict", &m00);
    let mut got: Vec<String> = u00
        .iter()
        .map(|u| u["address"].as_str().expect("address").to_owned())
        .collect();
    got.sort();
    let mut want = vec![a00.clone(), c00.clone()];
    want.sort();
    assert_eq!(got, want, "(0, 0)'s UTXOs on both chains");
    assert_eq!(utxos_of(&core, "relict", &m01).len(), 1);
    // (3)-(5): the owner path, no lock: the defaults work.
    signer(&core, "dev_a", &[&m00, &m01], &card.seeds[..1]);
    let dest = core.plain_address("dest");
    let txid = sweep(
        &core,
        "relict",
        &[&m00, &m01],
        &dest,
        &["dev_a"],
        Locks::default(),
    )
    .expect("the sweep is accepted");
    core.mine(1);
    let tx = core.w("relict", &["gettransaction", &txid, "true", "true"]);
    let vout = tx["decoded"]["vout"].as_array().expect("vout");
    assert_eq!(vout.len(), 1, "no change output: {tx}");
    assert_eq!(tx["decoded"]["vin"].as_array().expect("vin").len(), 3);
    assert!(core.balance_of(&dest) > 2.99);
    for a in [&a00, &c00, &a01] {
        assert_eq!(core.balance_of(a), 0.0, "{a} emptied");
    }
}

/// The value the `member --for-spend` recipe prints for `path`'s `field`
/// (`locktime` or `sequence`): its "the @i path: `<field>` <n>" line.
#[track_caller]
fn recipe_value(o: &Output, path: &str, field: &str) -> u32 {
    let head = format!("  the {path} path: ");
    let line = err(o)
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no {head:?} line in:\n{}", all(o)))
        .to_owned();
    let tag = format!("`{field}` ");
    let at = line
        .find(&tag)
        .unwrap_or_else(|| panic!("no {tag:?} in {line:?}"))
        + tag.len();
    line[at..]
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no number after {tag:?} in {line:?}"))
}

/// The `options='…'` JSON of the `sendall` line printed under `path`'s
/// path line (the line before the next "  the " line).
fn printed_sendall_options(o: &Output, path: &str) -> Value {
    let head = format!("  the {path} path: ");
    let text = err(o);
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&head));
    let _ = lines.next();
    let line = lines
        .take_while(|l| !l.starts_with("  the "))
        .find(|l| l.contains("-named sendall recipients='[\"DESTINATION\"]' options='"))
        .unwrap_or_else(|| panic!("no sendall line under {head:?} in:\n{}", all(o)))
        .to_owned();
    let at = line.find("options='").expect("options") + "options='".len();
    let end = line[at..].find('\'').expect("closing quote") + at;
    // `VOUT` and `FEE_RATE` are the reader's to fill in: any number
    // parses; the fee rate is 2 sat/vB, above regtest's relay floor (spec
    // PR 26, §9 Q42: the printed options name `"fee_rate":FEE_RATE`).
    assert!(
        line.contains("\"psbt\":true,\"fee_rate\":FEE_RATE}"),
        "{line:?}"
    );
    serde_json::from_str(&line[at..end].replace("VOUT", "0").replace("FEE_RATE", "2"))
        .unwrap_or_else(|e| panic!("{e}: {line:?}"))
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_after_locktime() {
    // §7a (3): Core defaults `locktime` to 0, which fails every after()
    // path; the heir's after(n) path needs `locktime` ≥ n of the same kind,
    // final at the next block, every sequence below 0xffffffff; one
    // nLockTime kind per transaction.
    let Some(core) = Core::start("sweep_after_locktime") else {
        return;
    };
    // Card H: heir B after a height. Card T: heir B after a time.
    let t0 = core.mtp() + 3 * 86_400;
    let ch = oh(&[]);
    let ct = RtCard::from_fx(
        &Fx::new(&format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({t0}))))"))
            .axis(EpochAxis {
                delta_height: None,
                delta_time: Some(15_778_800),
                anchor_height: None,
                anchor_time: None,
            })
            .network(Network::Regtest),
    );
    let a = ch.addr(&core, 0, 0, 0, &[]);
    let b = ct.addr(&core, 0, 0, 0, &[]);
    core.fund(&a, 1.0);
    core.fund(&b, 1.0);
    let (mh, oh_) = ch.for_spend(&core, 0, 0, &[]);
    let (mt, ot) = ct.for_spend(&core, 0, 0, &[]);
    // The recipe fills in each path's locktime, and says why.
    let lt_h = recipe_value(&oh_, "@1", "locktime");
    let lt_t = recipe_value(&ot, "@1", "locktime");
    assert_eq!(u64::from(lt_h), H0);
    assert_eq!(u64::from(lt_t), t0);
    has(
        &oh_,
        "Core defaults `locktime` to 0, which fails every after() path",
    );
    has(&oh_, "every input's `sequence` below 0xffffffff");
    watch(&core, "relict", &[&mh, &mt]);
    signer(&core, "heir_b", &[&mh, &mt], &ch.seeds[1..2]);
    let dest = core.plain_address("dest");
    let ua = utxos_of(&core, "relict", &mh);
    let ub = utxos_of(&core, "relict", &mt);
    assert_eq!((ua.len(), ub.len()), (1, 1));

    // Before the height: the recipe's locktime is not final yet.
    let p = sweep_psbt(
        &core,
        "relict",
        &ua,
        &dest,
        Locks {
            locktime: Some(lt_h),
            ..Locks::default()
        },
    );
    let early = core.sign_finalize(&p, &["heir_b"]).expect("finalizes");
    assert_eq!(core.accept(&early), Err("non-final".into()));
    // Past the height and the time.
    core.mine_to_height(H0);
    core.set_time(t0 + 3600);
    assert!(core.mtp() > t0);
    core.accept(&early)
        .expect("final once the tip's height is at least it");

    // Core's default locktime 0: the heir's path does not finalize.
    let p = sweep_psbt(&core, "relict", &ua, &dest, Locks::default());
    assert!(
        core.sign_finalize(&p, &["heir_b"]).is_err(),
        "locktime 0 fails after()"
    );
    // A final sequence with the right locktime: nLockTime is ignored, and
    // the after() fails (Core may refuse to build it at all).
    let final_seq = Locks {
        locktime: Some(lt_h),
        sequence: Some(0xffff_ffff),
        fee_rate: None,
    };
    match try_sweep_psbt(&core, "relict", &ua, &dest, final_seq) {
        Err(e) => eprintln!("Core refuses to build it: {e}"),
        Ok(p) => assert!(
            core.sign_finalize(&p, &["heir_b"]).is_err(),
            "sequence 0xffffffff fails after()"
        ),
    }
    // One nLockTime kind per transaction: a height input and a time input
    // cannot share one, whichever kind the locktime takes.
    for lt in [lt_h, lt_t] {
        let both = [ua[0].clone(), ub[0].clone()];
        let p = sweep_psbt(
            &core,
            "relict",
            &both,
            &dest,
            Locks {
                locktime: Some(lt),
                ..Locks::default()
            },
        );
        assert!(
            core.sign_finalize(&p, &["heir_b"]).is_err(),
            "a height and a time after() in one transaction (locktime {lt})"
        );
    }
    // The recipe's values, each kind in its own transaction.
    let tx = core.decode(&early);
    assert_eq!(tx["locktime"], serde_json::json!(lt_h));
    assert!(tx["vin"][0]["sequence"].as_u64().unwrap() < 0xffff_ffff);
    core.send(&early)
        .expect("the heir's height path is accepted");
    let p = sweep_psbt(
        &core,
        "relict",
        &ub,
        &dest,
        Locks {
            locktime: Some(lt_t),
            ..Locks::default()
        },
    );
    let hex = core
        .sign_finalize(&p, &["heir_b"])
        .expect("the time path finalizes");
    core.send(&hex).expect("the heir's time path is accepted");
    core.mine(1);
    assert_eq!(core.balance_of(&a) + core.balance_of(&b), 0.0);
    assert!(core.balance_of(&dest) > 1.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_older_sequence() {
    // §7a (3): an older() path needs version 2 and the input's sequence set
    // to the older() argument as written (BIP 68-encoded, bit 22 for time),
    // sent once the UTXO has n confirmations counting its own block, or once
    // median time past has advanced by the value's low 16 bits × 512 s.
    let Some(core) = Core::start("sweep_older_sequence") else {
        return;
    };
    const N: u32 = 2100;
    const TIME_UNITS: u32 = 6;
    let tv = (1 << 22) | TIME_UNITS;
    let t =
        format!("wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older({N})),and_v(v:pkh(@2),older({tv})))))");
    let card = RtCard::from_fx(&Fx::new(&t).network(Network::Regtest));
    let a = card.addr(&core, 0, 0, 0, &[]);
    let b = card.addr(&core, 0, 0, 1, &[]);
    core.fund(&a, 1.0);
    let conf_a = core.height();
    core.fund(&b, 1.0);
    let (m, o) = card.for_spend(&core, 0, 0, &[]);
    assert_eq!(recipe_value(&o, "@1", "sequence"), N);
    assert_eq!(
        recipe_value(&o, "@2", "sequence"),
        tv,
        "as written, bit 22 set once"
    );
    watch(&core, "relict", &[&m]);
    signer(&core, "heir_b", &[&m], &card.seeds[1..2]);
    signer(&core, "heir_c", &[&m], &card.seeds[2..3]);
    let dest = core.plain_address("dest");
    let utxos = utxos_of(&core, "relict", &m);
    let ua: Vec<Value> = utxos
        .iter()
        .filter(|u| u["address"] == a.as_str())
        .cloned()
        .collect();
    let ub: Vec<Value> = utxos
        .iter()
        .filter(|u| u["address"] == b.as_str())
        .cloned()
        .collect();
    let seq = |s: u32| Locks {
        sequence: Some(s),
        ..Locks::default()
    };

    // Height: n − 1 confirmations, counting the confirming block, is too
    // early; n is enough (Core's mempool tests the next block).
    core.mine_to_height(conf_a + u64::from(N) - 2);
    let p = sweep_psbt(&core, "relict", &ua, &dest, seq(N));
    let hex = core.sign_finalize(&p, &["heir_b"]).expect("finalizes");
    let tx = core.decode(&hex);
    assert_eq!(tx["version"], serde_json::json!(2));
    assert_eq!(tx["vin"][0]["sequence"], serde_json::json!(N));
    let confs = core.height() - conf_a + 1;
    assert_eq!(confs, u64::from(N) - 1);
    assert_eq!(core.accept(&hex), Err("non-BIP68-final".into()));
    core.mine(1);
    core.accept(&hex)
        .expect("n confirmations, counting the confirming block");
    // A wrong sequence: Core's default does not satisfy older().
    let p = sweep_psbt(&core, "relict", &ua, &dest, Locks::default());
    assert!(
        core.sign_finalize(&p, &["heir_b"]).is_err(),
        "default sequence fails older()"
    );
    core.send(&hex)
        .expect("the height older() path is accepted");

    // Time: bit 22 added twice turns the value into another lock, which the
    // script refuses.
    let twice = tv + (1 << 22);
    let p = sweep_psbt(&core, "relict", &ub, &dest, seq(twice));
    assert!(
        core.sign_finalize(&p, &["heir_c"]).is_err(),
        "bit 22 added twice fails"
    );
    // As written: refused until median time past has advanced by
    // 6 × 512 s past the confirming block's predecessor's.
    let p = sweep_psbt(&core, "relict", &ub, &dest, seq(tv));
    let hex = core.sign_finalize(&p, &["heir_c"]).expect("finalizes");
    assert_eq!(core.accept(&hex), Err("non-BIP68-final".into()));
    let start = core.mtp();
    core.set_time(start + u64::from(TIME_UNITS) * 512 + 600);
    core.accept(&hex)
        .expect("the time older() path after its wait");
    core.send(&hex).expect("accepted");
    core.mine(1);
    assert!(core.balance_of(&dest) > 1.99);
}

/// `printed`, the options of a printed `sendall` line, with its one `inputs`
/// placeholder (`TXID`, `VOUT`) replaced by one object per UTXO of `utxos`,
/// each with the placeholder's `sequence` when the line has one: what the
/// reader does by hand with step (2)'s `listunspent`.
#[track_caller]
fn fill_inputs(printed: &Value, utxos: &[Value]) -> Value {
    let ph = printed["inputs"].as_array().expect("the line names inputs");
    assert_eq!(ph.len(), 1, "one placeholder object: {printed}");
    assert_eq!(ph[0]["txid"], serde_json::json!("TXID"), "{printed}");
    let ins: Vec<Value> = utxos
        .iter()
        .map(|u| {
            let mut i = serde_json::json!({"txid": u["txid"], "vout": u["vout"]});
            if let Some(q) = ph[0].get("sequence") {
                i["sequence"] = q.clone();
            }
            i
        })
        .collect();
    let mut o = printed.clone();
    o["inputs"] = Value::Array(ins);
    o
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_sendall() {
    // §7a (3): `sendall`, the simpler no-change sweep, leads step (3)
    // (spec PR 27, §9 Q42). The row runs the
    // options JSON of the printed `sendall` line for the @1 path (written
    // against the printed text by reading; CI's regtest job runs it). The
    // wallet holds TWO members (step (1) imports every member in one call):
    // the printed line names `inputs`, filled in with member (0, 0)'s UTXOs
    // alone, so member (0, 1)'s coin is not swept (review r1 I-1).
    let Some(core) = Core::start("sweep_sendall") else {
        return;
    };
    let card = oh(&["keep shift:+1"]);
    let a = card.addr(&core, 0, 0, 0, &[]);
    let c = card.addr(&core, 0, 0, 0, &["--change"]);
    let a1 = card.addr(&core, 0, 1, 0, &[]);
    core.fund(&a, 1.0);
    core.fund(&c, 0.5);
    core.fund(&a1, 1.0);
    let (m, o) = card.for_spend(&core, 0, 0, &[]);
    let (m1, _) = card.for_spend(&core, 0, 1, &[]);
    has(&o, "(3) sweep with `sendall`, the simpler no-change sweep");
    let printed = printed_sendall_options(&o, "@1");
    let lt = recipe_value(&o, "@1", "locktime");
    watch(&core, "relict", &[&m, &m1]);
    signer(&core, "heir_b", &[&m, &m1], &card.seeds[1..2]);
    let dest = core.plain_address("dest");
    core.mine_to_height(u64::from(lt));
    let mine = utxos_of(&core, "relict", &m);
    assert_eq!(mine.len(), 2, "both chains");
    assert_eq!(utxos_of(&core, "relict", &m1).len(), 1);
    // The @1 path is an absolute lock: `locktime`, no `sequence` (the
    // replaceable default gives 0xfffffffd), `inputs` for the member alone.
    assert_eq!(printed["locktime"], serde_json::json!(lt));
    assert_eq!(printed["psbt"], serde_json::json!(true));
    assert_eq!(printed["fee_rate"], serde_json::json!(2));
    assert!(
        printed["inputs"][0].get("sequence").is_none(),
        "no relative lock: {printed}"
    );
    // Without `inputs`, `sendall` takes every UTXO of the wallet: the
    // over-sweep the review found.
    let mut unscoped = printed.clone();
    unscoped.as_object_mut().expect("object").remove("inputs");
    let r = core.w(
        "relict",
        &[
            "-named",
            "sendall",
            &format!("recipients={}", serde_json::json!([dest])),
            &format!("options={unscoped}"),
        ],
    );
    let wide = core.w("relict", &["decodepsbt", r["psbt"].as_str().expect("psbt")]);
    // `inputs` stands in the answer for a PSBT of version 0 and of version 2.
    assert_eq!(wide["inputs"].as_array().expect("inputs").len(), 3);
    // With the printed `inputs` filled in: member (0, 0)'s two UTXOs only.
    let options = fill_inputs(&printed, &mine);
    let r = core.w(
        "relict",
        &[
            "-named",
            "sendall",
            &format!("recipients={}", serde_json::json!([dest])),
            &format!("options={options}"),
        ],
    );
    let p = r["psbt"].as_str().expect("psbt");
    let hex = core
        .sign_finalize(p, &["heir_b"])
        .expect("the heir path finalizes");
    let tx = core.decode(&hex);
    assert_eq!(tx["vout"].as_array().expect("vout").len(), 1, "no change");
    assert_eq!(tx["locktime"], serde_json::json!(lt));
    let spent: Vec<(String, u64)> = tx["vin"]
        .as_array()
        .expect("vin")
        .iter()
        .map(|i| {
            (
                i["txid"].as_str().expect("txid").to_owned(),
                i["vout"].as_u64().expect("vout"),
            )
        })
        .collect();
    let mut want: Vec<(String, u64)> = mine
        .iter()
        .map(|u| {
            (
                u["txid"].as_str().expect("txid").to_owned(),
                u["vout"].as_u64().expect("vout"),
            )
        })
        .collect();
    let mut got = spent.clone();
    got.sort();
    want.sort();
    assert_eq!(got, want, "member (0, 0)'s UTXOs alone");
    core.send(&hex).expect("accepted");
    core.mine(1);
    assert_eq!(core.balance_of(&a) + core.balance_of(&c), 0.0);
    assert!(core.balance_of(&dest) > 1.49);
    assert!(core.balance_of(&a1) > 0.99, "member (0, 1) is not swept");
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_sendall_older() {
    // §7a (3), review r1 M-2: the printed `sendall` line of an older() path
    // names `inputs` with each input's `sequence` (the older() as written);
    // its options JSON runs against Core and the result is final once the
    // UTXO has n confirmations, counting its own block.
    let Some(core) = Core::start("sweep_sendall_older") else {
        return;
    };
    const N: u32 = 10;
    let t = format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),older({N}))))");
    let card = RtCard::from_fx(&Fx::new(&t).network(Network::Regtest));
    let a = card.addr(&core, 0, 0, 0, &[]);
    let b = card.addr(&core, 0, 0, 1, &[]);
    core.fund(&a, 1.0);
    let conf = core.height();
    core.fund(&b, 0.5);
    let (m, o) = card.for_spend(&core, 0, 0, &[]);
    assert_eq!(recipe_value(&o, "@1", "sequence"), N);
    let printed = printed_sendall_options(&o, "@1");
    assert_eq!(printed["inputs"][0]["sequence"], serde_json::json!(N));
    assert!(printed.get("locktime").is_none(), "{printed}");
    watch(&core, "relict", &[&m]);
    signer(&core, "heir_b", &[&m], &card.seeds[1..2]);
    let dest = core.plain_address("dest");
    let utxos = utxos_of(&core, "relict", &m);
    assert_eq!(utxos.len(), 2);
    // The second coin confirmed at conf + 1; mine one block more than the
    // BIP 68 minimum so the margin is not exactly N (review r2 N-2).
    core.mine_to_height(conf + u64::from(N) + 1);
    let options = fill_inputs(&printed, &utxos);
    let r = core.w(
        "relict",
        &[
            "-named",
            "sendall",
            &format!("recipients={}", serde_json::json!([dest])),
            &format!("options={options}"),
        ],
    );
    let p = r["psbt"].as_str().expect("psbt");
    let hex = core
        .sign_finalize(p, &["heir_b"])
        .expect("the older() path finalizes");
    let tx = core.decode(&hex);
    assert_eq!(tx["version"], serde_json::json!(2));
    assert_eq!(tx["vout"].as_array().expect("vout").len(), 1, "no change");
    for i in tx["vin"].as_array().expect("vin") {
        assert_eq!(i["sequence"], serde_json::json!(N));
    }
    core.send(&hex).expect("accepted");
    core.mine(1);
    assert_eq!(core.balance_of(&a) + core.balance_of(&b), 0.0);
    assert!(core.balance_of(&dest) > 1.49);
}

/// Runs the first `bitcoin-cli …` command that the recipe `o` prints after
/// `head`, on a line of its own or in backticks, in a shell with this node's
/// `bitcoin-cli`: `fill` fills in its capitals but WALLET_NAME and FEE_RATE
/// (`rate`).
#[track_caller]
fn run_printed(
    core: &Core,
    o: &Output,
    head: &str,
    rate: u32,
    fill: impl Fn(&str) -> String,
) -> Value {
    let text = err(o);
    let at = text
        .find(head)
        .unwrap_or_else(|| panic!("no {head:?} in:\n{}", all(o)));
    let line = text[at..]
        .split(['\n', '`'])
        .map(str::trim_start)
        .find(|l| l.starts_with("bitcoin-cli "))
        .unwrap_or_else(|| panic!("no command after {head:?} in:\n{}", all(o)));
    let cmd = fill(line)
        .replace("WALLET_NAME", "relict")
        .replace("FEE_RATE", &rate.to_string())
        .replacen("bitcoin-cli", &core.cli_shell_no_chain(), 1);
    let r = std::process::Command::new("sh")
        .args(["-c", &cmd])
        .output()
        .expect("sh runs");
    let e = String::from_utf8_lossy(&r.stderr);
    assert!(r.status.success(), "{cmd}: {e}");
    serde_json::from_slice(&r.stdout).expect("Core's JSON")
}

/// The two sweep commands the recipe `o` prints under the line that starts
/// with `head`.
#[track_caller]
fn two_commands(o: &Output, head: &str) -> [String; 2] {
    let text = err(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no {head:?} in:\n{}", all(o)));
    let two: Vec<String> = ls[at + 1..]
        .iter()
        .map(|l| l.trim_start())
        .take_while(|l| l.starts_with("bitcoin-cli "))
        .map(str::to_owned)
        .collect();
    two.try_into()
        .unwrap_or_else(|v| panic!("two commands under {head:?}: {v:#?}"))
}

/// The sweep command `line` for `utxos` to `dest`: its one input object
/// repeated for each of them.
fn fill_sweep(line: &str, utxos: &[Value], dest: &str) -> String {
    let at = line.find("{\"txid\"").expect("an input object");
    let object = &line[at..=at + line[at..].find('}').expect("its end")];
    let objects: Vec<String> = utxos
        .iter()
        .map(|u| {
            object
                .replace("TXID", u["txid"].as_str().expect("txid"))
                .replace("VOUT", &u["vout"].to_string())
        })
        .collect();
    let total: f64 = utxos
        .iter()
        .map(|u| u["amount"].as_f64().expect("amount"))
        .sum();
    line.replacen(object, &objects.join(","), 1)
        .replace("DESTINATION", dest)
        .replace("TOTAL", &format!("{total:.8}"))
}

/// Signs the PSBT `r` holds with the wallets `signers` and sends it: one
/// output, to `dest`, and `rate` sat/vB, never less and at most 2 % more. The
/// txid.
#[track_caller]
fn sign_send_at(core: &Core, r: &Value, signers: &[&str], dest: &str, rate: u32) -> String {
    let hex = core
        .sign_finalize(r["psbt"].as_str().expect("psbt"), signers)
        .unwrap_or_else(|e| panic!("{signers:?}: {e}"));
    let tx = core.decode(&hex);
    let vout = tx["vout"].as_array().expect("vout");
    assert_eq!(vout.len(), 1, "no change");
    assert_eq!(vout[0]["scriptPubKey"]["address"], serde_json::json!(dest));
    let txid = core.send(&hex).expect("accepted");
    let e = core.rpc(&["getmempoolentry", &txid]);
    let sats = e["fees"]["base"].as_f64().expect("fee") * 1e8;
    let got = sats / (tx["weight"].as_f64().expect("weight") / 4.0);
    let want = f64::from(rate);
    assert!(
        (want * 0.9995..want * 1.02).contains(&got),
        "{got} sat/vB for {rate}"
    );
    txid
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_script_path_pays_the_typed_rate() {
    // §7a (3), errata E167: Core takes a watched taproot input for a key
    // path's. The printed `walletcreatefundedpsbt` names each input's weight,
    // so a sweep by a script path pays the FEE_RATE typed: by a leaf of three
    // keys, two of which sign, and by an `older()` leaf. Then the fee is
    // raised twice as the text says: a script path's by the same command
    // again, the key path's by the command printed for it. The first fee is
    // over 2,000 sat: `psbtbumpfee`, which leaves it over, would ask for a
    // change address there, which the wallet does not have.
    let Some(core) = Core::start("sweep_script_path") else {
        return;
    };
    const N: u32 = 10;
    let t = format!("tr(@0,{{multi_a(2,@1,@2,@3),and_v(v:pk(@4),older({N}))}})");
    let card = RtCard::from_fx(&Fx::new(&t).network(Network::Regtest));
    let (m, o) = card.for_spend(&core, 0, 0, &[]);
    watch(&core, "relict", &[&m]);
    signer(&core, "owner", &[&m], &card.seeds[..1]);
    signer(&core, "heir_1", &[&m], &card.seeds[1..2]);
    signer(&core, "heir_2", &[&m], &card.seeds[2..3]);
    signer(&core, "heir_4", &[&m], &card.seeds[4..5]);
    let dest = core.plain_address("dest");
    let mut index = 0;
    for (path, signers) in [
        ("2 of @1, @2, @3", &["heir_1", "heir_2"][..]),
        ("@4", &["heir_4"]),
        ("@0", &["owner"]),
    ] {
        for btc in [1.0, 0.5] {
            core.fund(&card.addr(&core, 0, 0, index, &[]), btc);
            index += 1;
        }
        core.mine(u64::from(N) + 1);
        let utxos = utxos_of(&core, "relict", &m);
        assert_eq!(utxos.len(), 2, "{path}");
        let head = format!("  the {path} path: ");
        let sweep = |rate| {
            run_printed(&core, &o, &head, rate, |l| {
                let verb = if path == "@0" {
                    " -named sendall "
                } else {
                    " -named walletcreatefundedpsbt "
                };
                assert!(l.contains(verb), "{l}");
                fill_sweep(l, &utxos, &dest)
            })
        };
        let mut txid = sign_send_at(&core, &sweep(20), signers, &dest, 20);
        // The fee raised while the sweep waits, two times.
        for rate in [40, 60] {
            let r = if path == "@0" {
                let head = "To raise the fee of a sweep by the key path";
                run_printed(&core, &o, head, rate, |l| fill_sweep(l, &utxos, &dest))
            } else {
                sweep(rate)
            };
            let new = sign_send_at(&core, &r, signers, &dest, rate);
            assert_ne!(new, txid);
            txid = new;
        }
        if path == "@0" {
            // The coins' amounts while the sweep waits, for TOTAL.
            assert!(utxos_of(&core, "relict", &m).is_empty());
            for u in &utxos {
                let head = "Step (2) no longer lists those UTXOs";
                let r = run_printed(&core, &o, head, 0, |l| {
                    l.replace("TXID", u["txid"].as_str().expect("txid"))
                        .replace("VOUT", &u["vout"].to_string())
                });
                assert_eq!(r["value"], u["amount"]);
            }
        }
        core.mine(1);
        assert!(
            core.rpc(&["getrawmempool"])
                .as_array()
                .expect("txids")
                .is_empty()
        );
    }
    assert!(core.balance_of(&dest) > 4.49);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_sweep_psbt_version_0() {
    // §7a (3), errata E186: each path's second command, as printed, returns a
    // version 0 PSBT from Core 32 on; Core 31 and earlier refuse its
    // `psbt_version`, and there the first command's PSBT has version 0.
    let Some(core) = Core::start("sweep_psbt_version_0") else {
        return;
    };
    let version = core.rpc(&["getnetworkinfo"])["version"]
        .as_i64()
        .expect("a version");
    let older = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(10))))").network(Network::Regtest);
    let dest = core.plain_address("dest");
    for (n, card) in [oh(&[]), RtCard::from_fx(&older)].iter().enumerate() {
        let (wallet, heir) = (format!("relict_{n}"), format!("heir_{n}"));
        let (m, o) = card.for_spend(&core, 0, 0, &[]);
        watch(&core, &wallet, &[&m]);
        signer(&core, &heir, &[&m], &card.seeds[1..2]);
        for (i, btc) in [(0, 1.0), (1, 0.5)] {
            core.fund(&card.addr(&core, 0, 0, i, &[]), btc);
        }
        if n == 0 {
            core.mine_to_height(u64::from(recipe_value(&o, "@1", "locktime")));
        } else {
            assert_eq!(recipe_value(&o, "@1", "sequence"), 10);
            core.mine(11);
        }
        let utxos = utxos_of(&core, &wallet, &m);
        assert_eq!(utxos.len(), 2);
        let [first, second] = two_commands(&o, "  the @1 path: ");
        assert!(second.ends_with(" psbt_version=0"), "{second}");
        let go = |line: &str| {
            let cmd = fill_sweep(line, &utxos, &dest)
                .replace("WALLET_NAME", &wallet)
                .replace("FEE_RATE", "20")
                .replacen("bitcoin-cli", &core.cli_shell_no_chain(), 1);
            std::process::Command::new("sh")
                .args(["-c", &cmd])
                .output()
                .expect("sh runs")
        };
        let good = if version >= 320_000 {
            go(&second)
        } else {
            let r = go(&second);
            assert!(!r.status.success());
            let e = String::from_utf8_lossy(&r.stderr);
            assert!(e.contains("Unknown named parameter psbt_version"), "{e}");
            go(&first)
        };
        let e = String::from_utf8_lossy(&good.stderr);
        assert!(good.status.success(), "{e}");
        let r: Value = serde_json::from_slice(&good.stdout).expect("Core's JSON");
        let psbt = r["psbt"].as_str().expect("psbt");
        let d = core.w(&wallet, &["decodepsbt", psbt]);
        assert_eq!(d["psbt_version"], serde_json::json!(0));
        sign_send_at(&core, &r, &[&heir], &dest, 20);
        core.mine(1);
    }
    assert!(core.balance_of(&dest) > 2.99);
}

/// Member `m`'s receive (`false`) or change (`true`) descriptor.
fn chain_desc(m: &Value, change: bool) -> String {
    m.as_array()
        .expect("array")
        .iter()
        .find(|d| d["internal"] == Value::Bool(change))
        .expect("chain")["desc"]
        .as_str()
        .expect("desc")
        .to_owned()
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_migrate_step3_source() {
    // §7a step (3): `mr member --epoch E --slot S --for-spend --as
    // policy|descriptor` gives the relict member to spend from: the
    // descriptor derives the addresses `address` handed out, on both
    // chains; the policy names the same member for a signer's registration.
    let Some(core) = Core::start("migrate_step3_source") else {
        return;
    };
    let card = oh(&["keep shift:+1"]);
    let r2 = card.addr(&core, 0, 1, 2, &[]);
    let c0 = card.addr(&core, 0, 1, 0, &["--change"]);
    core.fund(&r2, 1.0);
    core.fund(&c0, 1.0);
    let (m, _) = card.for_spend(&core, 0, 1, &[]);
    assert_eq!(core.derive(&chain_desc(&m, false), 2, 2), vec![r2.clone()]);
    assert_eq!(core.derive(&chain_desc(&m, true), 0, 0), vec![c0.clone()]);
    // --as policy: the template on the member's chain pair, one key per
    // seat; expanded with Core it derives the same addresses.
    let o = card.run(
        &core,
        "member",
        &[
            "--epoch",
            "0",
            "--slot",
            "1",
            "--for-spend",
            "--as",
            "policy",
        ],
    );
    code(&o, 0);
    has(&o, "not for receiving");
    let tpl = line_starting_out(&o, "policy template: ");
    assert!(tpl.contains("@0/<2;3>/*"), "{tpl}");
    let keys: Vec<String> = (0..2)
        .map(|i| line_starting_out(&o, &format!("policy key @{i}: ")))
        .collect();
    for (chain, idx, want) in [(2, 2, &r2), (3, 0, &c0)] {
        let mut d = tpl.clone();
        for (i, k) in keys.iter().enumerate() {
            d = d.replace(&format!("@{i}/<2;3>/*"), &format!("{k}/{chain}/*"));
        }
        assert_eq!(
            &core.derive(&core.checksummed(&d), idx, idx)[0],
            want,
            "policy chain {chain}"
        );
    }
    // Sweep from the source on Core.
    watch(&core, "relict", &[&m]);
    signer(&core, "dev_a", &[&m], &card.seeds[..1]);
    let dest = core.plain_address("dest");
    sweep(&core, "relict", &[&m], &dest, &["dev_a"], Locks::default()).expect("swept");
    core.mine(1);
    assert_eq!(core.balance_of(&r2) + core.balance_of(&c0), 0.0);
}

/// The text after `prefix` on the stdout line that starts with it.
#[track_caller]
fn line_starting_out(o: &Output, prefix: &str) -> String {
    out(o)
        .lines()
        .find_map(|l| l.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?} in:\n{}", all(o)))
        .to_owned()
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_migrate_step5_archive() {
    // §7a step (5): after the sweep, delete or archive the relict wallet in
    // the coordinator; never reuse a relict receive address: once the tip
    // nears the relict's deadline `address` refuses it.
    let Some(core) = Core::start("migrate_step5_archive") else {
        return;
    };
    let card = oh(&[]);
    let relict = card.addr(&core, 0, 0, 0, &[]);
    core.fund(&relict, 1.0);
    // (1) A lead past epoch 0's deadline gives E' = 1.
    let o = card.current(&core, Some(0), "40d", MIN_LEAD, &[]);
    code(&o, 0);
    let e2 = epoch_of(&o, 0);
    assert_eq!(e2, 1);
    // (2)-(4)
    let dest = card.addr(&core, e2, 0, 0, &[]);
    let (m, _) = card.for_spend(&core, 0, 0, &[]);
    watch(&core, "relict", &[&m]);
    signer(&core, "dev_a", &[&m], &card.seeds[..1]);
    sweep(&core, "relict", &[&m], &dest, &["dev_a"], Locks::default()).expect("migrated");
    core.mine(1);
    // (5) Archive the relict wallet: the coordinator stops watching it.
    assert_eq!(
        core.w("relict", &["getbalances"])["mine"]["trusted"],
        serde_json::json!(0.0)
    );
    core.rpc(&["unloadwallet", "relict"]);
    let wallets = core.rpc(&["listwallets"]);
    assert!(!wallets.as_array().unwrap().iter().any(|w| w == "relict"));
    // Never reuse a relict receive address: near its deadline `address`
    // refuses epoch 0, while E' still hands out.
    core.mine_to_height(deadline(0) - 100);
    let o = card.address(&core, 0, 0, 0, &[]);
    code(&o, 8);
    has(&o, "closer than --min-lead to the tip");
    code(&card.address(&core, e2, 0, 0, &[]), 0);
    assert!(core.balance_of(&dest) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_migration_per_member() {
    // §7a: migration duty is per funded member (e, s), not per epoch:
    // migrating a member spends every UTXO on both its chains to the new
    // epoch with no change; one member's migration does not discharge
    // another's of the same epoch.
    let Some(core) = Core::start("migration_per_member") else {
        return;
    };
    let card = oh(&["keep shift:+1"]);
    let r00 = card.addr(&core, 0, 0, 0, &[]);
    let c00 = card.addr(&core, 0, 0, 1, &["--change"]);
    let r01 = card.addr(&core, 0, 1, 0, &[]);
    for a in [&r00, &c00, &r01] {
        core.fund(a, 1.0);
    }
    let (m00, _) = card.for_spend(&core, 0, 0, &[]);
    let (m01, _) = card.for_spend(&core, 0, 1, &[]);
    watch(&core, "relict", &[&m00, &m01]);
    signer(&core, "dev_a", &[&m00, &m01], &card.seeds[..1]);
    // (0, 0) migrates on its own schedule.
    let e = epoch_of(&card.current(&core, Some(0), "40d", MIN_LEAD, &[]), 0);
    assert_eq!(e, 1);
    let d00 = card.addr(&core, e, 0, 0, &[]);
    let txid = sweep(&core, "relict", &[&m00], &d00, &["dev_a"], Locks::default()).expect("(0, 0)");
    core.mine(1);
    let tx = core.w("relict", &["gettransaction", &txid, "true", "true"]);
    assert_eq!(
        tx["decoded"]["vin"].as_array().unwrap().len(),
        2,
        "both chains"
    );
    assert_eq!(
        tx["decoded"]["vout"].as_array().unwrap().len(),
        1,
        "no change"
    );
    assert_eq!(core.balance_of(&r00) + core.balance_of(&c00), 0.0);
    // (0, 1) still carries its own duty.
    assert_eq!(core.balance_of(&r01), 1.0);
    assert_eq!(utxos_of(&core, "relict", &m01).len(), 1);
    // ... discharged by its own migration, at its own slot.
    let e1 = epoch_of(&card.current(&core, Some(1), "60d", MIN_LEAD, &[]), 1);
    assert_eq!(e1, 1);
    let d01 = card.addr(&core, e1, 1, 0, &[]);
    sweep(&core, "relict", &[&m01], &d01, &["dev_a"], Locks::default()).expect("(0, 1)");
    core.mine(1);
    assert_eq!(core.balance_of(&r01), 0.0);
    assert!(core.balance_of(&d01) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_epochless_restart() {
    // §7a: an epoch-less set has no later epoch to migrate to; a relative
    // lock is restarted by spending to a fresh address of the same member.
    let Some(core) = Core::start("epochless_restart") else {
        return;
    };
    const N: u64 = 2100;
    let card = RtCard::from_fx(
        &Fx::new(&format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),older({N}))))"))
            .network(Network::Regtest),
    );
    let o = card.current(&core, None, "30d", MIN_LEAD, &[]);
    code(&o, 0);
    has(&o, "one epoch (no delta): every slot is at epoch 0");
    has(&o, "spend or refresh each UTXO before then");
    let a0 = card.addr(&core, 0, 0, 0, &[]);
    core.fund(&a0, 1.0);
    let conf0 = core.height();
    let (m, _) = card.for_spend(&core, 0, 0, &[]);
    watch(&core, "relict", &[&m]);
    signer(&core, "dev_a", &[&m], &card.seeds[..1]);
    signer(&core, "heir_b", &[&m], &card.seeds[1..2]);
    // Most of the wait has passed.
    core.mine_to_height(conf0 + N - 200);
    // Restart: the owner spends it to a fresh address of the same member.
    let a1 = card.addr(&core, 0, 0, 1, &[]);
    assert_ne!(a0, a1);
    sweep(&core, "relict", &[&m], &a1, &["dev_a"], Locks::default()).expect("restarted");
    core.mine(1);
    let conf1 = core.height();
    // The old UTXO's opening has passed; the new one's counts from its own
    // confirmation.
    core.mine_to_height(conf0 + N + 10);
    let u = utxos_of(&core, "relict", &m);
    assert_eq!(u.len(), 1);
    assert_eq!(u[0]["address"], a1.as_str());
    let seq = u32::try_from(N).unwrap();
    let heir = |dest: &str| {
        let p = sweep_psbt(
            &core,
            "relict",
            &u,
            dest,
            Locks {
                sequence: Some(seq),
                ..Locks::default()
            },
        );
        core.sign_finalize(&p, &["heir_b"]).expect("finalizes")
    };
    let dest = core.plain_address("heir");
    let hex = heir(&dest);
    assert_eq!(
        core.accept(&hex),
        Err("non-BIP68-final".into()),
        "restarted at the new confirmation"
    );
    core.mine_to_height(conf1 + N - 1);
    core.accept(&hex)
        .expect("opens N confirmations after the restart");
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_core_liana_deriveaddresses() {
    // Plan D11: `mr` takes the xpub from `liana_unspendable_xpub` and
    // derives `/c/*` and `/c+1/*` itself; one `-tr` member address with
    // c ≥ 2 matches Core's `deriveaddresses`, and the member spends on Core
    // by its owner leaf.
    let Some(core) = Core::start("liana_deriveaddresses") else {
        return;
    };
    let card = RtCard::from_fx(
        &Fx::new(&format!(
            "tr(UNSPENDABLE(liana),{{pk(@0),and_v(v:pk(@1),after({H0}))}})"
        ))
        .axis(AXIS)
        .rows(&["keep shift:+1"])
        .network(Network::Regtest),
    );
    let o = card.run(&core, "member", &["--epoch", "0", "--slot", "1"]);
    code(&o, 0);
    has(&o, "member (0, 1): chain 2,");
    let recv = line_starting_out(&o, "receive: ");
    let change = line_starting_out(&o, "change: ");
    assert!(
        recv.starts_with("tr(tpub") && recv.contains("/2/*,{"),
        "{recv}"
    );
    for i in [0, 5] {
        let a = card.addr(&core, 0, 1, i, &[]);
        assert_eq!(core.derive(&recv, i, i), vec![a.clone()], "receive {i}");
        let c = card.addr(&core, 0, 1, i, &["--change"]);
        assert_eq!(core.derive(&change, i, i), vec![c], "change {i}");
    }
    let a = card.addr(&core, 0, 1, 0, &[]);
    core.fund(&a, 1.0);
    let (m, _) = card.for_spend(&core, 0, 1, &[]);
    assert_eq!(normal(&chain_desc(&m, false)), normal(&recv));
    watch(&core, "relict", &[&m]);
    assert_eq!(signer(&core, "dev_a", &[&m], &card.seeds[..1]), 2);
    let dest = core.plain_address("dest");
    sweep(&core, "relict", &[&m], &dest, &["dev_a"], Locks::default()).expect("owner leaf");
    core.mine(1);
    assert!(core.balance_of(&dest) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_core_split_chain() {
    // §9 Q4: Core receives, spends, migrates and takes the heir path on
    // `<64;65>` and `<160;161>` in split-chain form; Core 25 refuses the
    // multipath spelling. S = 32: (1, 0) is chain 64 and (2, 16) chain 160,
    // whose row moves the heir two epochs earlier (deadline 6,000), an open
    // row handed out with `--open-slot` (the regtest run's opened branch).
    let Some(core) = Core::start_min("core_split_chain", 250_000) else {
        return;
    };
    let shifts: Vec<String> = (1..32)
        .map(|s| {
            if s == 16 {
                "keep shift:-2".into()
            } else {
                format!("keep shift:+{s}")
            }
        })
        .collect();
    let rows: Vec<&str> = shifts.iter().map(String::as_str).collect();
    let card = oh(&rows);
    let o = card.run(&core, "member", &["--epoch", "1", "--slot", "0"]);
    has(&o, "member (1, 0): chain 64,");
    let o = card.run(
        &core,
        "member",
        &["--epoch", "2", "--slot", "16", "--open-slot"],
    );
    has(&o, "member (2, 16): chain 160,");
    has(
        &o,
        &format!("deadline height {}", fmt_thousands(deadline(0))),
    );
    let a0 = card.addr(&core, 0, 0, 0, &[]);
    let a64 = card.addr(&core, 1, 0, 0, &[]);
    let a160 = card.addr(&core, 2, 16, 0, &["--open-slot"]);
    core.fund(&a0, 1.0);
    core.fund(&a64, 1.0);
    core.fund(&a160, 1.0);
    let (m0, _) = card.for_spend(&core, 0, 0, &[]);
    let (m64, _) = card.for_spend(&core, 1, 0, &[]);
    // `member --for-spend` skips the deadline and horizon guardrails, but an
    // open slot still needs `--open-slot` (§6).
    let o = card.run(
        &core,
        "member",
        &["--epoch", "2", "--slot", "16", "--for-spend"],
    );
    code(&o, 8);
    has(&o, "mr: slot 16, epoch 2: open");
    has(&o, "override: --open-slot");
    let (m160, _) = card.for_spend(&core, 2, 16, &["--open-slot"]);
    watch(&core, "relict", &[&m0, &m64, &m160]);
    signer(&core, "dev_a", &[&m0, &m64, &m160], &card.seeds[..1]);
    signer(&core, "heir_b", &[&m0, &m64, &m160], &card.seeds[1..2]);
    // Spend from <64;65>, change explicitly to chain 65.
    let u = utxos_of(&core, "relict", &m64);
    assert_eq!(u.len(), 1);
    let ch65 = card.addr(&core, 1, 0, 0, &["--change"]);
    let payee = core.plain_address("payee");
    let p = core.w(
        "relict",
        &[
            "walletcreatefundedpsbt",
            &serde_json::json!([{"txid": u[0]["txid"], "vout": u[0]["vout"]}]).to_string(),
            &serde_json::json!([{ payee.clone(): 0.4 }]).to_string(),
            "0",
            &serde_json::json!({"add_inputs": false, "changeAddress": ch65}).to_string(),
        ],
    )["psbt"]
        .as_str()
        .unwrap()
        .to_owned();
    core.send(&core.sign_finalize(&p, &["dev_a"]).expect("owner spend"))
        .expect("accepted");
    core.mine(1);
    assert!(core.balance_of(&ch65) > 0.59);
    // Migrate (0, 0) to its slot at E' = 1, chain 64.
    let e2 = epoch_of(&card.current(&core, Some(0), "40d", MIN_LEAD, &[]), 0);
    assert_eq!(e2, 1);
    let dest = card.addr(&core, e2, 0, 1, &[]);
    sweep(&core, "relict", &[&m0], &dest, &["dev_a"], Locks::default()).expect("migrated");
    core.mine(1);
    assert!(core.balance_of(&dest) > 0.99);
    // The heir's paths, each after its own deadline.
    for (m, e, s, addr) in [(&m160, 2, 16, &a160), (&m64, 1, 0, &a64)] {
        let (_, o) = card.for_spend(&core, e, s, &["--open-slot"]);
        let lt = recipe_value(&o, "@1", "locktime");
        core.mine_to_height(u64::from(lt));
        let heir = core.plain_address("heir");
        sweep(
            &core,
            "relict",
            &[m],
            &heir,
            &["heir_b"],
            Locks {
                locktime: Some(lt),
                ..Locks::default()
            },
        )
        .unwrap_or_else(|err| panic!("the heir path on ({e}, {s}): {err}"));
        core.mine(1);
        assert_eq!(core.balance_of(addr), 0.0);
    }
    assert_eq!(core.balance_of(&ch65) + core.balance_of(&dest), 0.0);
    // The multipath spelling: refused before Core 29 (md's coordinator
    // table: 24.2-28.4 refuse it); from 29 on taken by `getdescriptorinfo`
    // and `importdescriptors`, and the import derives the split chains.
    // The split-chain spelling of the same descriptor is taken by every
    // Core, so a refusal below is the multipath spelling's.
    let r = normal(&chain_desc(&m64, false));
    core.rpc(&["getdescriptorinfo", &r]);
    let multi = r.replace("/64/*", "/<64;65>/*");
    let info = core.try_rpc(&["getdescriptorinfo", &multi]);
    eprintln!(
        "Core {}: getdescriptorinfo of <64;65>: {info:?}",
        core.version
    );
    if core.version < 290_000 {
        // Core 25 says so in these words.
        let e = info.expect_err("Core before 29 takes the multipath spelling");
        assert!(e.contains("A function is needed within P2WSH"), "{e}");
        return;
    }
    assert!(
        info.is_ok(),
        "Core {} refuses the multipath spelling: {info:?}",
        core.version
    );
    core.wallet("multi", true);
    core.import(
        "multi",
        &serde_json::json!([{"desc": core.checksummed(&multi), "timestamp": 0, "active": false, "range": [0, 2]}]),
    );
    let mut have: Vec<String> = core.w("multi", &["listdescriptors"])["descriptors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| normal(d["desc"].as_str().unwrap()))
        .collect();
    have.sort();
    let mut want = vec![
        normal(&chain_desc(&m64, false)),
        normal(&chain_desc(&m64, true)),
    ];
    want.sort();
    assert_eq!(have.len(), 2, "{have:?}");
    for (h, w) in have.iter().zip(&want) {
        assert_eq!(
            core.derive(&core.checksummed(h), 0, 2),
            core.derive(&core.checksummed(w), 0, 2),
            "{h}"
        );
    }
    eprintln!(
        "Core {}: importdescriptors of <64;65> derives the split-chain addresses",
        core.version
    );
}

/// `n` with `,` thousands separators, as `mr` prints heights.
fn fmt_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// ---- §7a "Migration, step by step", steps (1) and (2) ------------------------

/// Where step (2) sends a funded member's funds.
#[derive(Debug, Clone, PartialEq)]
enum Dest {
    /// A member of the same card: epoch, slot and the address `address`
    /// handed out there.
    Member { e: u64, s: usize, addr: String },
    /// "Moving to a new set" (or another card), with what said so.
    NewSet(String),
}

/// The heir's default scan horizon, the lead step (1)'s longest-lead rerun
/// asks for.
const HORIZON: &str = "10y";

/// One owner running §7a's steps (1) and (2) with `mr` alone, reading only
/// what `mr` prints: every command it runs is logged.
struct Migration<'a> {
    core: &'a Core,
    card: &'a RtCard,
    /// Each row's hand-out consents, as the creator's kit notes list them.
    consents: BTreeMap<usize, Vec<String>>,
    /// Every `mr` command run, as its argument list (without the card).
    log: Vec<Vec<String>>,
}

impl<'a> Migration<'a> {
    fn new(core: &'a Core, card: &'a RtCard) -> Migration<'a> {
        Migration {
            core,
            card,
            consents: BTreeMap::new(),
            log: Vec::new(),
        }
    }

    fn consent(mut self, s: usize, flags: &[&str]) -> Migration<'a> {
        self.consents
            .insert(s, flags.iter().map(|f| (*f).to_owned()).collect());
        self
    }

    fn current(&mut self, s: usize, lead: &str) -> Output {
        let m = self.card.min_lead.clone();
        self.log.push(vec![
            "current".into(),
            "--slot".into(),
            s.to_string(),
            "--lead".into(),
            lead.into(),
            "--min-lead".into(),
            m.clone(),
        ]);
        self.card.current(self.core, Some(s), lead, &m, &[])
    }

    fn address(&mut self, e: u64, s: usize) -> Output {
        let c: Vec<String> = self.consents.get(&s).cloned().unwrap_or_default();
        let mut l = vec![
            "address".to_owned(),
            "--epoch".into(),
            e.to_string(),
            "--slot".into(),
            s.to_string(),
        ];
        l.extend(c.iter().cloned());
        self.log.push(l);
        let r: Vec<&str> = c.iter().map(String::as_str).collect();
        self.card.address(self.core, e, s, 0, &r)
    }

    /// Step (1): E' for slot `s` at `lead` (a lead-only refusal reruns at
    /// the longest lead it prints), with the lead used; `None` when the row
    /// has ended (`current --slot S --lead M --min-lead M` refuses too, or
    /// "this slot ends within the heir's scan").
    fn step1(&mut self, s: usize, lead: &str) -> Option<(u64, String)> {
        let mut o = self.current(s, lead);
        if o.status.success() {
            return Some((epoch_of(&o, s), lead.to_owned()));
        }
        if let Some(d) = longest_lead_days(&o) {
            let l = format!("{d}d");
            o = self.current(s, &l);
            if o.status.success() {
                return Some((epoch_of(&o, s), l));
            }
        }
        // The last refusal (the rerun's, when there was one).
        let within = all(&o).contains(mr_codec::current::ENDS_WITHIN_SCAN);
        let m = self.card.min_lead.clone();
        let ended = self.current(s, &m);
        assert!(
            within || !ended.status.success(),
            "step (1) refused, yet the row has not ended:\n{}",
            all(&o)
        );
        None
    }

    /// Steps (1) and (2) for the funds of slot `s`, with the owner's lead.
    fn run(&mut self, s: usize, lead: &str) -> Dest {
        let Some((e2, used)) = self.step1(s, lead) else {
            return Dest::NewSet(format!("slot {s} has ended"));
        };
        let o = self.address(e2, s);
        if o.status.success() {
            return Dest::Member {
                e: e2,
                s,
                addr: address_of(&o),
            };
        }
        let text = err(&o);
        let first = text
            .lines()
            .find(|l| l.starts_with("mr: "))
            .unwrap_or_default()
            .to_owned();
        if first == format!("mr: slot {s}, epoch {e2}: open") {
            // Only the open refusal makes the row an open row; read what it
            // names before moving the funds to slot 0.
            if text.contains("if you are migrating:") {
                let rows: Vec<usize> = text
                    .lines()
                    .find_map(|l| l.strip_prefix("rows that qualify: "))
                    .map(|l| l.split(", ").map(|r| r.parse().expect("row")).collect())
                    .unwrap_or_default();
                let Some(&r) = rows.first() else {
                    return Dest::NewSet("no row of this card qualifies".into());
                };
                let (er, _) = self
                    .step1(r, lead)
                    .expect("the qualifying row has an epoch");
                let o = self.address(er, r);
                code(&o, 0);
                return Dest::Member {
                    e: er,
                    s: r,
                    addr: address_of(&o),
                };
            }
            let (e0, _) = self.step1(0, lead).expect("slot 0 has an epoch");
            let o = self.address(e0, 0);
            code(&o, 0);
            return Dest::Member {
                e: e0,
                s: 0,
                addr: address_of(&o),
            };
        }
        if text.contains("override: --lockup-no-window") {
            // The short lock-up window: the longest lead `current --lead
            // <horizon>` prints (the refusal's "a lead of at most <L'>", or
            // the lead achieved when it answers e_hi, or the horizon itself
            // when it meets it), and a rerun of (1) at it when it is longer
            // than the lead used.
            let o = self.current(s, HORIZON);
            let longer = match (longest_lead_days(&o), achieved_lead_days(&o)) {
                (Some(d), _) | (None, Some(d)) => Some(format!("{d}d")),
                (None, None) if o.status.success() => Some(HORIZON.to_owned()),
                (None, None) => None,
            };
            if let Some(l) = longer.filter(|l| lead_days(l) > lead_days(&used)) {
                if let Some((e3, _)) = self.step1(s, &l) {
                    let o = self.address(e3, s);
                    if o.status.success() {
                        return Dest::Member {
                            e: e3,
                            s,
                            addr: address_of(&o),
                        };
                    }
                }
            }
            return Dest::NewSet("the lock-up window is short at every destination epoch".into());
        }
        panic!("step (2) refused, and not as an open row or a short window:\n{text}");
    }

    /// Every `address` command the run gave.
    fn addresses(&self) -> Vec<&Vec<String>> {
        self.log.iter().filter(|l| l[0] == "address").collect()
    }
}

/// The lead `current` printed when it answered e_hi ("lead 2.3 years: the
/// most the heir's default scan covers"), in whole days (365.25-day years,
/// rounded down, as `mr` rounds the years down).
fn achieved_lead_days(o: &Output) -> Option<u64> {
    let l = out(o)
        .lines()
        .find(|l| l.ends_with(" years: the most the heir's default scan covers"))?
        .to_owned();
    let y: f64 = l.strip_prefix("lead ")?.split(' ').next()?.parse().ok()?;
    Some((y * 365.25).floor() as u64)
}

/// A lead's length in days (`30d`, `10y`, `26w`; a bare number is days).
fn lead_days(l: &str) -> u64 {
    let (n, unit) = l.split_at(l.find(|c: char| !c.is_ascii_digit()).unwrap_or(l.len()));
    let n: u64 = n.parse().expect("lead");
    match unit {
        "" | "d" => n,
        "w" => n * 7,
        "y" => n * 365,
        "h" => n / 24,
        u => panic!("lead unit {u}"),
    }
}

/// Each row's hand-out consents from `create`'s kit notes ("slot N: a
/// hand-out needs `--x`, `--y`, which the card does not record", or "… no
/// consent at present; at epochs <ranges> … needs `--reorder-slot`"). The
/// line's ending when the cap of §6 "How far `create` checks" stopped the
/// row (", checked to epoch <c>; a later epoch is checked at hand-out, which
/// may then need `--reorder-slot`…", spec §7 `create`) names no consent the
/// row needs now, so it is cut before the flags are read.
fn kit_consents(o: &Output) -> BTreeMap<usize, Vec<String>> {
    let mut m = BTreeMap::new();
    for l in out(o).lines() {
        let l = l.trim();
        let Some(rest) = l.strip_prefix("slot ") else {
            continue;
        };
        let Some((n, tail)) = rest.split_once(": a hand-out needs ") else {
            continue;
        };
        let Ok(n) = n.parse::<usize>() else { continue };
        let tail = tail.split(", checked to epoch ").next().unwrap_or(tail);
        let flags: Vec<String> = if tail == "no consent" {
            Vec::new()
        } else {
            tail.split('`')
                .filter(|f| f.starts_with("--"))
                .map(str::to_owned)
                .collect()
        };
        m.insert(n, flags);
    }
    m
}

/// `mr create <template>` on regtest at the node's tip with Δ = `delta`
/// blocks, a rows file and `extra` flags, owners A, B, … (`m13a_common`'s
/// seeds); asserts it minted.
fn create(
    core: &Core,
    name: &str,
    template: &str,
    delta: u64,
    min_lead_days: u32,
    rows: &[&str],
    extra: &[&str],
) -> (Output, Cr) {
    let rows_file = scratch(
        &format!("m14_{name}_rows.txt"),
        &rows.iter().flat_map(|r| [*r, "\n"]).collect::<String>(),
    );
    let ds = delta.to_string();
    let mut table = vec!["--preset".to_owned(), "none".to_owned()];
    if !rows.is_empty() {
        table = vec!["--slots".to_owned(), rows_file];
    }
    let ml = min_lead_days.to_string();
    let mut c =
        Cr::new(template).with(&["--delta-blocks", &ds, "--small-delta", "--min-lead", &ml]);
    c.table = table;
    c.extra.extend(extra.iter().map(|s| (*s).to_owned()));
    c.network = Network::Regtest;
    c.tip = (core.height() as i64, core.mtp() as i64);
    let o = c.run_in("n\n");
    code(&o, 0);
    (o, c)
}

/// The owner-heir card with a hot seat: owner A, heir B, and A's hot child
/// (24/0) on an `older(144)` path; rows 1 … S − 1 as given. `mr` is given
/// seeds A and B (it derives the child from A).
fn hot(rows: &[&str]) -> (RtCard, SeedSpec) {
    let t =
        format!("wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after({H0})),and_v(v:pkh(@2),older(144)))))");
    let mut fx = Fx::new(&t).axis(AXIS).rows(rows).network(Network::Regtest);
    fx.owners[0] = SeedSpec::tag(0, "A14");
    fx.owners[2] = SeedSpec::child(0, "A14", 24, 0);
    let child_letter = fx.owners[2].seed().expect("child").letter();
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    let mut card = RtCard::from_fx(&fx);
    card.seeds = vec![fx.owners[0].clone(), fx.owners[1].clone()];
    (card, fx.owners[2].clone())
}

/// Moves every UTXO of member (e, s) to `dest` by the owner path (seed A),
/// `--for-spend` flags `fs`; returns the txid. A row that adds a wait to
/// the owner's path is swept once that wait has passed, with the recipe's
/// `sequence`.
fn move_owner(
    core: &Core,
    card: &RtCard,
    e: u64,
    s: usize,
    fs: &[&str],
    dest: &str,
    tag: &str,
) -> String {
    let (m, o) = card.for_spend(core, e, s, fs);
    let w = format!("relict_{tag}");
    let sg = format!("dev_a_{tag}");
    watch(core, &w, &[&m]);
    signer(core, &sg, &[&m], &card.seeds[..1]);
    let mut locks = Locks::default();
    if err(&o)
        .lines()
        .any(|l| l.starts_with("  the @0 path: ") && l.contains("`sequence` "))
    {
        let seq = recipe_value(&o, "@0", "sequence");
        let first_conf = utxos_of(core, &w, &m)
            .iter()
            .map(|u| u["confirmations"].as_u64().expect("confirmations"))
            .min()
            .expect("a UTXO");
        core.mine_fast((u64::from(seq) + 1).saturating_sub(first_conf));
        locks.sequence = Some(seq);
    }
    let txid = sweep(core, &w, &[&m], dest, &[&sg], locks).expect("the owner path sweeps");
    core.mine(1);
    txid
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_hot_off_row_same_slot() {
    // §7a I1: S' = S; a row that is not open and switches off a path open
    // at slot 0 (the hot path) is never migrated onto slot 0.
    let Some(core) = Core::start("i1_hot_off_row_same_slot") else {
        return;
    };
    let (card, _) = hot(&["keep keep off"]);
    let a = card.addr(&core, 0, 1, 0, &[]);
    core.fund(&a, 1.0);
    let mut m = Migration::new(&core, &card);
    let d = m.run(1, "40d");
    let Dest::Member { e, s, addr } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!((e, s), (1, 1), "same slot, next epoch");
    // The destination is not slot 0's member at that epoch.
    assert_ne!(addr, card.addr(&core, e, 0, 0, &[]));
    // Its member still has the hot path off.
    let o = card.run(&core, "member", &["--epoch", "1", "--slot", "1"]);
    code(&o, 0);
    lacks(&o, "key @2 alone spends");
    move_owner(&core, &card, 0, 1, &[], &addr, "m");
    assert!(core.balance_of(&addr) > 0.99);
    assert_eq!(core.balance_of(&a), 0.0);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_step1_current_slot_s() {
    // §7a step (1): `mr current --lead <your lead> --slot S --min-lead M`
    // gives E'; when it refuses only for the lead, rerun it with the longest
    // lead it prints. A time axis that ends at 2038 (Δ six months) refuses
    // a 12-year lead once the heir's default scan reaches the set's end
    // (before that, PR 49 (7) answers at e_hi with the cap line), so the
    // node's clock is pinned to 2028-04-22, not left at today's date.
    let Some(core) = Core::start("i1_step1_current_slot_s") else {
        return;
    };
    core.set_time(1_840_000_000);
    let t0 = 2_100_000_000_u64;
    let card = RtCard::from_fx(
        &Fx::new(&format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({t0}))))"))
            .axis(EpochAxis {
                delta_height: None,
                delta_time: Some(15_778_800),
                anchor_height: None,
                anchor_time: None,
            })
            .rows(&["keep shift:+1"])
            .network(Network::Regtest),
    );
    let a = card.addr(&core, 0, 1, 0, &[]);
    core.fund(&a, 1.0);
    let mut m = Migration::new(&core, &card);
    let o = m.current(1, "12y");
    code(&o, 8);
    has(&o, "no epoch of slot 1 meets lead 12y; a lead of at most ");
    let d = longest_lead_days(&o).expect("the longest lead");
    let (e, used) = m.step1(1, "12y").expect("rerun at the longest lead");
    assert_eq!(used, format!("{d}d"));
    has(&m.current(1, &used), &format!("slot 1: epoch {e}"));
    assert!(e >= 1, "a later epoch than the relict's");
    let dest = card.addr(&core, e, 1, 0, &[]);
    move_owner(&core, &card, 0, 1, &[], &dest, "m");
    assert!(core.balance_of(&dest) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_step2_open_row_slot0() {
    // §7a step (2): only the open refusal (which `address` prints first)
    // makes the row an open row: S' = 0, (1) and (2) rerun at slot 0; every
    // other refusal keeps S' = S.
    let Some(core) = Core::start("i1_step2_open_row_slot0") else {
        return;
    };
    let card = oh(&["keep open", "add-wait:1000 keep"]);
    let open = card.addr(&core, 0, 1, 0, &["--open-slot", "--accept-deadline"]);
    // Row 2's owner path waits 1,000 blocks: the heir's opens first for a
    // deposit within 1,000 blocks of the deadline, a later deposit at every
    // epoch, so each hand-out of it takes `--reorder-slot` too (§6, spec PR
    // 32 "Refuse at hand-out"; its kit note would list both).
    let lock = card.addr(&core, 0, 2, 0, &["--lockup-slot", "--reorder-slot"]);
    core.fund(&open, 1.0);
    core.fund(&lock, 1.0);
    // The open row: the open refusal comes first.
    let mut m = Migration::new(&core, &card).consent(2, &["--lockup-slot", "--reorder-slot"]);
    let (e1, _) = m.step1(1, "40d").expect("E'");
    let o = m.address(e1, 1);
    code(&o, 8);
    let first = err(&o)
        .lines()
        .find(|l| l.starts_with("mr: "))
        .unwrap()
        .to_owned();
    assert_eq!(first, format!("mr: slot 1, epoch {e1}: open"));
    let d = m.run(1, "40d");
    let Dest::Member { e, s, addr } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!(s, 0, "an open row's funds go to slot 0");
    assert_eq!(addr, card.addr(&core, e, 0, 0, &[]));
    move_owner(&core, &card, 0, 1, &["--open-slot"], &addr, "open");
    // The lock-up row: its refusal is not the open one, so S' = S.
    let mut bare = Migration::new(&core, &card);
    let (e2, _) = bare.step1(2, "40d").expect("E'");
    let o = bare.address(e2, 2);
    code(&o, 8);
    // Its lock-up refusal follows the reorder one, which `address` now
    // prints first; neither is the open refusal.
    has(&o, "slot 2 is a lock-up");
    lacks(&o, ": open");
    let d = m.run(2, "40d");
    let Dest::Member { e, s, addr } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!((e, s), (e2, 2));
    move_owner(&core, &card, 0, 2, &[], &addr, "lock");
    assert!(core.balance_of(&addr) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_destination_repeats_consents() {
    // §7a step (2): the destination repeats the row's own create-time
    // consents (`--lockup-slot`, `--lockup-no-window`, `--reorder-slot` for
    // an unmarked row), which the creator's kit notes list per row.
    let Some(core) = Core::start("i1_destination_repeats_consents") else {
        return;
    };
    // Owner A; @1 after a 20,000-block wait; heir @2 at the deadline. Row
    // 1's shift inverts the two locked paths for a deposit whose gap g to
    // slot 0's deadline lies in (W − Δ, W] = (10,000, 20,000]: at E' = 1,
    // g ≈ 15,900, so the hand-out there re-tests the order and refuses it
    // without `--reorder-slot` (§6).
    let t = format!(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(20000)),and_v(v:pkh(@2),after({H0})))))"
    );
    // Row 2's owner waits 19,900 blocks: 100 blocks before @1's 20,000 for
    // a deposit at any tip, so its window is under M at every epoch
    // (`--lockup-no-window`); row 3's owner waits 1,000 (`--lockup-slot`).
    let rows = [
        "keep keep shift:+1",
        "add-wait:19900 keep keep",
        "add-wait:1000 keep keep",
    ];
    let (o, c) = create(
        &core,
        "consents",
        &t,
        10_000,
        1,
        &rows,
        &["--reorder-slot", "--lockup-slot", "--lockup-no-window"],
    );
    let kit = kit_consents(&o);
    let has_flag = |s: usize, f: &str| kit[&s].iter().any(|x| x == f);
    assert!(has_flag(1, "--reorder-slot"), "{kit:?}");
    assert!(
        has_flag(2, "--lockup-slot") && has_flag(2, "--lockup-no-window"),
        "{kit:?}"
    );
    assert!(
        has_flag(3, "--lockup-slot") && !has_flag(3, "--lockup-no-window"),
        "{kit:?}"
    );
    let card = RtCard::minted(&o, c.owners.clone());
    let mut m = Migration::new(&core, &card);
    m.consents = kit.clone();
    // Receive at (0, s) of each row (with its consents), then migrate each.
    let mut dests = Vec::new();
    for s in 1..=3 {
        let flags: Vec<&str> = kit[&s].iter().map(String::as_str).collect();
        let a = card.addr(&core, 0, s, 0, &flags);
        core.fund(&a, 1.0);
    }
    for s in 1..=3 {
        // A lead past every row's epoch-0 deadline (row 1's is 16,000).
        let d = m.run(s, "100d");
        let Dest::Member { e, s: s2, addr } = d.clone() else {
            panic!("{d:?}")
        };
        assert_eq!(s2, s, "S' = S");
        assert!(e > 0, "a later epoch");
        // The destination with the kit's consents is the one `address`
        // hands out. Each consent the row was created with binds here:
        // without it alone, `address` refuses at E' (not as an open row),
        // naming it; every other consent the kit lists, left out alone,
        // is either refused by name or not needed at this epoch and tip.
        let flags: Vec<&str> = kit[&s].iter().map(String::as_str).collect();
        assert_eq!(card.addr(&core, e, s, 0, &flags), addr);
        let binding = ["--reorder-slot", "--lockup-no-window", "--lockup-slot"][s - 1];
        assert!(kit[&s].iter().any(|f| f == binding), "{kit:?}");
        for f in &kit[&s] {
            let without: Vec<&str> = flags.iter().copied().filter(|x| x != f).collect();
            let o = card.address(&core, e, s, 0, &without);
            if f == binding {
                code(&o, 8);
            }
            if !o.status.success() {
                lacks(&o, ": open");
                has(&o, &format!("override: {f}"));
            }
        }
        dests.push((s, addr));
    }
    for (s, addr) in dests {
        move_owner(&core, &card, 0, s, &[], &addr, &format!("s{s}"));
        assert!(core.balance_of(&addr) > 0.99);
    }
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_lockup_window_longest_lead() {
    // §7a step (2): when `address` refuses for a short lock-up window at a
    // row created without `--lockup-no-window`, take the longest lead from
    // `current --slot S --lead <horizon> --min-lead M` and rerun (1) at it.
    let Some(core) = Core::start("i1_lockup_window_longest_lead") else {
        return;
    };
    // Δ = 5,000 from 9,000; the owner's path waits 4,000 blocks at slot 1.
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(9000))))";
    let (o, c) = create(
        &core,
        "window",
        t,
        5_000,
        30,
        &["add-wait:4000 keep"],
        &["--lockup-slot"],
    );
    let kit = kit_consents(&o);
    assert_eq!(
        kit[&1],
        vec!["--lockup-slot".to_owned()],
        "created without --lockup-no-window"
    );
    let card = RtCard::minted(&o, c.owners.clone()).with_min_lead("30d");
    let a = card.addr(&core, 0, 1, 0, &["--lockup-slot"]);
    core.fund(&a, 1.0);
    // Later, at height 6,000: at lead M, E' = 1 (deadline 14,000), where the
    // owner's path opens 4,000 blocks after a deposit: under M before the
    // heir's.
    core.mine_to_height(6000);
    let mut m = Migration::new(&core, &card).consent(1, &["--lockup-slot"]);
    let (e, _) = m.step1(1, "30d").expect("E'");
    assert_eq!(e, 1);
    let o = m.address(e, 1);
    code(&o, 8);
    has(&o, "override: --lockup-no-window");
    lacks(&o, ": open");
    let d = m.run(1, "30d");
    let Dest::Member { e, s, addr } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!(s, 1);
    assert!(e > 1, "the longest lead's epoch");
    assert!(
        m.log.iter().any(|l| l[0] == "current" && l[4] == HORIZON),
        "{:?}",
        m.log
    );
    // The destination is handed out with the row's own consent only: no
    // `--lockup-no-window` (§7a: the rerun replaces it).
    assert_eq!(card.addr(&core, e, 1, 0, &["--lockup-slot"]), addr);
    move_owner(&core, &card, 0, 1, &[], &addr, "m");
    assert!(core.balance_of(&addr) > 0.99);

    // Two more rows, marked as own wallets with the open-consent bit (so
    // S' = S however early their heir opens), M = 30 days:
    // (b) the owner waits 4,000 blocks and the heir moves 150 epochs earlier:
    //     at E' the window is short, and `current --lead <horizon>` answers
    //     e_hi with the lead achieved, which the rerun takes;
    // (c) the owner waits 4,000 blocks and the heir 4,500 after each
    //     deposit: the window is 500 blocks at every epoch, so the rerun is
    //     refused again and the funds move to a new set.
    let mut fx = Fx::new(&oh_template())
        .axis(AXIS)
        .rows(&["add-wait:4000 shift:-150", "add-wait:4000 to-wait:4500"])
        .network(Network::Regtest);
    fx.own_wallet = Some(vec![
        OwnMark::Marked { open_consent: true },
        OwnMark::Marked { open_consent: true },
    ]);
    let marked = RtCard::from_fx(&fx).with_min_lead("30d");
    let mut m = Migration::new(&core, &marked)
        .consent(1, &["--lockup-slot"])
        .consent(2, &["--lockup-slot"]);
    let o = m.current(1, HORIZON);
    let achieved = achieved_lead_days(&o).expect("e_hi answered with the lead achieved");
    let d = m.run(1, "30d");
    let Dest::Member { e, s, .. } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!(s, 1);
    let rerun = format!("{achieved}d");
    assert!(
        m.log.iter().any(|l| l[0] == "current" && l[4] == rerun),
        "(1) rerun at the lead achieved: {:?}",
        m.log
    );
    has(&m.current(1, &rerun), &format!("slot 1: epoch {e}"));
    let mut m = Migration::new(&core, &marked).consent(2, &["--lockup-slot"]);
    let d = m.run(2, "30d");
    assert_eq!(
        d,
        Dest::NewSet("the lock-up window is short at every destination epoch".into())
    );
    let refused: Vec<&Vec<String>> = m.addresses();
    assert_eq!(
        refused.len(),
        2,
        "(2), then (2) after the rerun: {:?}",
        m.log
    );
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_open_row_kept_off_slot0() {
    // §7a step (2): before moving an open row's funds to slot 0, read what
    // the refusal names: an open row that switches off a path open at slot
    // 0 (a travel row with the hot path `off`) moves to a row that is not
    // open and keeps that path off, at that row's epoch.
    let Some(core) = Core::start("i1_open_row_kept_off_slot0") else {
        return;
    };
    let (card, _) = hot(&["keep keep off", "keep open off"]);
    let a = card.addr(&core, 0, 2, 0, &["--open-slot", "--accept-deadline"]);
    core.fund(&a, 1.0);
    let mut m = Migration::new(&core, &card);
    let d = m.run(2, "40d");
    let Dest::Member { e, s, addr } = d.clone() else {
        panic!("{d:?}")
    };
    assert_eq!(s, 1, "the qualifying row, not slot 0");
    assert!(
        m.log.iter().any(|l| l[0] == "current" && l[2] == "1"),
        "row 1's epoch from current --slot 1"
    );
    assert_ne!(addr, card.addr(&core, e, 0, 0, &[]));
    move_owner(&core, &card, 0, 2, &["--open-slot"], &addr, "m");
    assert!(core.balance_of(&addr) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_no_open_slot_destination() {
    // §7a step (2): the destination never takes `--open-slot`,
    // `--accept-clamped`, `--accept-deadline` or `--beyond-horizon`, and is
    // never derived with `--for-spend`.
    let Some(core) = Core::start("i1_no_open_slot_destination") else {
        return;
    };
    let card = oh(&["keep open", "keep shift:+1"]);
    let (hcard, _) = hot(&["keep keep off", "keep open off"]);
    // An open row, a sleep row and an open row with the hot path off: each
    // destination step (2) reaches is handed out by a bare `address` (only
    // the row's own create-time consents, none here), none of the four
    // flags.
    let mut runs = Vec::new();
    for (c, s) in [(&card, 1), (&card, 2), (&hcard, 2)] {
        let mut m = Migration::new(&core, c);
        let d = m.run(s, "40d");
        let Dest::Member { e, s: s2, addr } = d.clone() else {
            panic!("{d:?}")
        };
        let o = c.address(&core, e, s2, 0, &[]);
        code(&o, 0);
        assert_eq!(address_of(&o), addr);
        lacks(&o, "spendable immediately by");
        runs.push((m.log.clone(), d));
    }
    // With `--open-slot` the open row itself would have been handed out:
    // the destination the recipe refuses.
    // The control: at the open row's own E', a bare `address` is refused
    // as open, and `--open-slot --accept-deadline` would hand out that open
    // member, which is what the four flags are kept out for.
    let Dest::Member { e, .. } = &runs[0].1 else {
        unreachable!()
    };
    let e1 = epoch_of(&card.current(&core, Some(1), "40d", MIN_LEAD, &[]), 1);
    let o = card.address(&core, e1, 1, 0, &[]);
    code(&o, 8);
    has(&o, &format!("mr: slot 1, epoch {e1}: open"));
    let o = card.address(&core, e1, 1, 0, &["--open-slot", "--accept-deadline"]);
    code(&o, 0);
    has(&o, &format!("member ({e1}, 1)"));
    // `member --for-spend` prints its member as not for receiving.
    let (_, o) = card.for_spend(&core, *e, 0, &[]);
    has(
        &o,
        "not for receiving: this member is printed to spend from",
    );
    has(&o, "never derive a destination from it (§7a)");
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_ended_row_new_set() {
    // §7a step (1): a row has ended only when `current --slot S --lead M
    // --min-lead M` refuses too, or refuses with "this slot ends within the
    // heir's scan": its funds move by "Moving to a new set", not to slot 0.
    let Some(core) = Core::start("i1_ended_row_new_set") else {
        return;
    };
    // (a) A time axis that ends at 2038 (Δ six months), its tip moved to
    // 2038-01-01.
    let t0 = 2_100_000_000_u64;
    let card = RtCard::from_fx(
        &Fx::new(&format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({t0}))))"))
            .axis(EpochAxis {
                delta_height: None,
                delta_time: Some(15_778_800),
                anchor_height: None,
                anchor_time: None,
            })
            .network(Network::Regtest),
    )
    .with_min_lead("30d");
    let a = card.addr(&core, 0, 0, 0, &[]);
    core.fund(&a, 1.0);
    // 2038-01-01: the last epoch (2038-01-17) is 16 days away, under M.
    core.set_time(2_145_916_800);
    let mut m = Migration::new(&core, &card);
    let o = m.current(0, "40d");
    code(&o, 8);
    has(&o, "this slot ends at 2038-01-");
    has(&o, "move to a new set on new origin paths, §4");
    let d = m.run(0, "40d");
    assert!(matches!(d, Dest::NewSet(_)), "{d:?}");
    assert!(
        m.log
            .iter()
            .any(|l| l[0] == "current" && l[4] == card.min_lead),
        "the M-lead check"
    );
    assert!(m.addresses().is_empty(), "no destination on this card");
    // The new set: a card on new origin paths (round 1), on a height axis.
    let mut c = Cr::new(&format!(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after({}))))",
        core.height() + 6000
    ));
    c.owners = card.seeds.clone();
    for j in 0..2 {
        c.rounds.insert(j, 1);
    }
    c.network = Network::Regtest;
    c.tip = (core.height() as i64, core.mtp() as i64);
    let c = c.with(&[
        "--delta-blocks",
        "10000",
        "--small-delta",
        "--min-lead",
        "1",
    ]);
    let o = c.run_in("n\n");
    code(&o, 0);
    let new = RtCard::minted(&o, card.seeds.clone());
    let dest = new.addr(&core, 0, 0, 0, &[]);
    move_owner(&core, &card, 0, 0, &[], &dest, "m");
    assert!(core.balance_of(&dest) > 0.99);
    // (b) "this slot ends within the heir's scan": a row whose after()s
    // move earlier (a negative shift, §6: "meeting the lead may need an
    // epoch past e_hi") so far that its lead at e_hi is under an ordinary
    // M of 30 days.
    let card = oh(&["keep shift:-196"]).with_min_lead("30d");
    let mut m = Migration::new(&core, &card);
    let o = m.current(1, "30d");
    code(&o, 8);
    has(&o, mr_codec::current::ENDS_WITHIN_SCAN);
    let d = m.run(1, "30d");
    assert!(matches!(d, Dest::NewSet(_)), "{d:?}");
    assert!(m.addresses().is_empty(), "no destination on this card");
    // (c) The same refusal for an owner whose minimum lead, 11 years,
    // exceeds the scan, at slot 0.
    let card = oh(&[]).with_min_lead("11y");
    let mut m = Migration::new(&core, &card);
    let o = m.current(0, "12y");
    code(&o, 8);
    has(&o, mr_codec::current::ENDS_WITHIN_SCAN);
    assert!(matches!(m.run(0, "12y"), Dest::NewSet(_)));
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_i1_travel_row_to_slot0() {
    // §10: a travel row the open test finds open is an open row, the only
    // kind whose funds §7a's migration moves to slot 0; every other row's
    // funds stay at their slot; a travel row that switched off the hot path
    // keeps its funds off slot 0.
    let Some(core) = Core::start("i1_travel_row_to_slot0") else {
        return;
    };
    // Rows: 1 travel ("heir 1 day after the coins confirm"), 2 a long sleep.
    let card = oh(&["keep to-wait:144", "keep shift:+1"]);
    let a0 = card.addr(&core, 0, 0, 0, &[]);
    let a2 = card.addr(&core, 0, 2, 0, &[]);
    core.fund(&a0, 1.0);
    core.fund(&a2, 1.0);
    // Before leaving: the presigned move of slot 0's coins to the travel
    // row (its address needs `--open-slot` when the move is built).
    let travel = card.addr(&core, 0, 1, 0, &["--open-slot"]);
    move_owner(&core, &card, 0, 0, &[], &travel, "travel");
    assert!(core.balance_of(&travel) > 0.99);
    // Migration: the travel row goes to slot 0, the sleep row stays.
    let mut m = Migration::new(&core, &card);
    let Dest::Member { s, addr, .. } = m.run(1, "40d") else {
        panic!()
    };
    assert_eq!(s, 0);
    move_owner(&core, &card, 0, 1, &["--open-slot"], &addr, "t1");
    let Dest::Member { s, addr, .. } = m.run(2, "40d") else {
        panic!()
    };
    assert_eq!(s, 2);
    move_owner(&core, &card, 0, 2, &[], &addr, "t2");
    // A travel row that switched off the hot path: kept off slot 0.
    let (hcard, _) = hot(&["keep keep off", "keep to-wait:144 off"]);
    let a = hcard.addr(&core, 0, 2, 0, &["--open-slot"]);
    core.fund(&a, 1.0);
    let mut m = Migration::new(&core, &hcard);
    let Dest::Member { s, addr, .. } = m.run(2, "40d") else {
        panic!()
    };
    assert_eq!(s, 1, "a row that keeps the hot path off");
    move_owner(&core, &hcard, 0, 2, &["--open-slot"], &addr, "h");
    assert!(core.balance_of(&addr) > 0.99);
}

// ---- hot device lost; a compromised card; moving to a new set ---------------

/// The hot device's name, answered on `create`'s stdin.
const DEVICE: &str = "Alice's phone\n";

/// The `wsh()` template with a hot path: owner A, heir B at the deadline,
/// hot seat @2 after a day.
fn hot_template() -> String {
    format!("wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after({H0})),and_v(v:pkh(@2),older(144)))))")
}

/// A `create` run on regtest at the node's tip (Δ = 10,000 blocks, M = 1
/// day), roles alice (creator, A) and bob (heir, B).
fn cr(core: &Core, template: &str) -> Cr {
    let mut c = Cr::new(template)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&[
            "--delta-blocks",
            "10000",
            "--small-delta",
            "--min-lead",
            "1",
        ]);
    c.network = Network::Regtest;
    c.tip = (core.height() as i64, core.mtp() as i64);
    c
}

/// A card with the hot seat `@j` filled by A's hot child (`--hot @j
/// --hot-child A:24`), on round `round`.
fn cr_hot(core: &Core, template: &str, j: u32, round: u32) -> Cr {
    let mut c = cr(core, template).hot_seat(j);
    // Every owner's seed but the hot seat's, and always seed A, the hot
    // child's parent (`--hot @0` puts the child on A's own seat).
    let others: Vec<u32> = (0..c.owners.len() as u32)
        .filter(|x| *x != j || *x == 0)
        .take(2)
        .collect();
    c = c.seeds_of(&others);
    for k in 0..c.owners.len() as u32 {
        c.rounds.insert(k, round);
    }
    let hs = format!("@{j}");
    c.with(&["--hot", &hs, "--hot-child", "A:24"])
}

/// A minted card: the run, its card, its set id and its hot child's index.
struct Minted {
    out: Output,
    card: RtCard,
    id: String,
    child: Option<u32>,
}

/// Mints `c`, asserting it succeeded; `mr` is later given seeds A and B.
#[track_caller]
fn mint(c: &Cr) -> Minted {
    mint_in(c, DEVICE)
}

/// [`mint`] answering `stdin`.
#[track_caller]
fn mint_in(c: &Cr, stdin: &str) -> Minted {
    let o = c.run_in(stdin);
    code(&o, 0);
    let id = line_starting_out(&o, "set id: ");
    let child = out(&o).lines().find_map(|l| {
        l.strip_prefix("hot child: child 24/")
            .and_then(|r| r.split(' ').next())
            .and_then(|n| n.parse().ok())
    });
    let card = RtCard::minted(&o, vec![c.owners[0].clone(), c.owners[1].clone()]);
    Minted {
        out: o,
        card,
        id,
        child,
    }
}

/// A's hot child 24/`i`, re-derived from seed A by BIP 85 (on a clean
/// signer, never from the lost device's backup).
fn child_of_a(i: u32) -> SeedSpec {
    SeedSpec::child(0, m13a_common::TAG, 24, i)
}

/// `card` with `--sibling <other>` for each of `others` (in place of the
/// default attestation).
fn siblings(mut c: Cr, others: &[&Minted]) -> Cr {
    c.sibling = others
        .iter()
        .flat_map(|m| ["--sibling".to_owned(), m.card.joined()])
        .collect();
    c
}

/// A spend of `inputs` from watch-only `wallet` to `dest` signed by
/// `signers` at `fee_rate`, with every input's `sequence` `seq`; the raw
/// transaction.
fn signed(
    core: &Core,
    wallet: &str,
    inputs: &[Value],
    dest: &str,
    signers: &[&str],
    seq: Option<u32>,
    fee_rate: f64,
) -> String {
    let p = sweep_psbt(
        core,
        wallet,
        inputs,
        dest,
        Locks {
            locktime: None,
            sequence: seq,
            fee_rate: Some(fee_rate),
        },
    );
    core.sign_finalize(&p, signers).expect("finalizes")
}

/// The descriptors `mr export` printed (its quick scan's, one per line).
fn export_descs(o: &Output) -> Vec<String> {
    out(o)
        .lines()
        .map(str::trim)
        .filter(|l| {
            ["wsh(", "tr(", "wpkh(", "pkh(", "sh("]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .map(str::to_owned)
        .collect()
}

/// What `scantxoutset` finds for `descs` over indexes 0 … 20.
fn scan(core: &Core, descs: &[String]) -> f64 {
    let objs: Vec<Value> = descs
        .iter()
        .map(|d| serde_json::json!({"desc": d, "range": [0, 20]}))
        .collect();
    core.rpc(&["scantxoutset", "start", &Value::Array(objs).to_string()])["total_amount"]
        .as_f64()
        .expect("amount")
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_compromised_no_migration() {
    // §7a: never on a compromised card: its migration is forbidden, since
    // every destination is a member of the same card; `address
    // --compromised` refuses every row; its funds leave by the hot-loss
    // recipe's destination rule.
    let Some(core) = Core::start("compromised_no_migration") else {
        return;
    };
    let (card, _) = hot(&["keep shift:+1 keep", "keep keep off"]);
    let a = card.addr(&core, 0, 0, 0, &[]);
    core.fund(&a, 1.0);
    for e in 0..3 {
        for s in 0..3 {
            let o = card.address(&core, e, s, 0, &["--compromised"]);
            code(&o, 2);
            if s == 2 {
                has(&o, mr_codec::handout::RETIRED_ADDRESS);
                has(&o, "this row leaves these paths: ");
            } else {
                has(&o, mr_codec::handout::COMPROMISED_ADDRESS);
            }
            lacks(&o, "address (receive");
        }
    }
    // `member --compromised` refuses without `--for-spend`; with it, it
    // prints the destination rule.
    let o = card.run(
        &core,
        "member",
        &["--epoch", "0", "--slot", "0", "--compromised"],
    );
    code(&o, 8);
    let (m, o) = card.for_spend(&core, 0, 0, &["--compromised"]);
    for l in mr_codec::handout::destination_rule() {
        has(&o, &l);
    }
    // The funds leave by a cold path to another card's member, on which no
    // child of the lost device fills a seat (destination (a)).
    let other = RtCard::from_fx(&Fx::new(&oh_template()).axis(AXIS).network(Network::Regtest));
    let dest = other.addr(&core, 0, 0, 0, &[]);
    watch(&core, "relict", &[&m]);
    signer(&core, "dev_a", &[&m], &card.seeds[..1]);
    sweep(
        &core,
        "relict",
        &[&m],
        &dest,
        &["dev_a"],
        Locks {
            fee_rate: Some(50.0),
            ..Locks::default()
        },
    )
    .expect("a cold path to another card");
    core.mine(1);
    assert!(core.balance_of(&dest) > 0.99);
    assert_eq!(core.balance_of(&a), 0.0);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_move_new_set() {
    // §7a "Moving to a new set", in this order: (1) `create` the new card
    // on new rounds; (2) every kit gets it, `verify --digest` and `verify
    // --keys` at each kit; (3) only then sweep every funded member of the
    // old set, destinations from `address` on the new card, sources from
    // `member --for-spend` on the old; (4) keep the old card until `export`
    // on it finds nothing.
    let Some(core) = Core::start("move_new_set") else {
        return;
    };
    let (o, c) = create(
        &core,
        "old",
        &oh_template(),
        10_000,
        1,
        &["keep shift:+1"],
        &[],
    );
    let old = RtCard::minted(&o, c.owners.clone());
    let funded = [(0, 0, 0), (0, 1, 0), (0, 0, 3)];
    let mut addrs = Vec::new();
    for (e, s, i) in funded {
        let a = old.addr(&core, e, s, i, &[]);
        core.fund(&a, 1.0);
        addrs.push(a);
    }
    let ex = old.run(&core, "export", &["--no-child-discovery"]);
    code(&ex, 0);
    let old_descs = export_descs(&ex);
    assert!(
        scan(&core, &old_descs) > 2.99,
        "export finds the old set's funds"
    );
    // (1) The new card, on new rounds of the same seeds.
    let mut nc = Cr::new(&oh_template());
    for j in 0..2 {
        nc.rounds.insert(j, 1);
    }
    nc.network = Network::Regtest;
    nc.tip = (core.height() as i64, core.mtp() as i64);
    nc.table = vec![
        "--slots".into(),
        scratch("m14_move_new_rows.txt", "keep shift:+1\n"),
    ];
    let nc = nc.roles(&["alice=creator:A", "bob=heir:B"]).with(&[
        "--delta-blocks",
        "10000",
        "--small-delta",
        "--min-lead",
        "1",
    ]);
    let no = nc.run_in("n\n");
    code(&no, 0);
    let new = RtCard::minted(&no, nc.owners.clone());
    let digest = line_starting_out(&no, "card digest: ");
    // The old set (one kit holding both seeds) minted extra plates; the new
    // one, two kits, mints a kit plate for each and none extra. Where they
    // go: the old set's extra plates stay at their places until `export` on
    // the old card finds nothing.
    has(&o, "0 kit mk1 plates + 2 extra plates");
    has(&o, "extra mk1 plate for seat @0 (seed A): store it with");
    for l in [
        "kit alice (creator):",
        "kit bob (heir):",
        "2 kit mk1 plates + 0 extra plates",
        "if this set replaces another, keep the old set's extra plates, if it minted any, at their places until `mr export` on the old card finds nothing",
    ] {
        has(&no, l);
    }
    // (2) Every kit gets the new card: at each, `verify --digest` with that
    // kit's seed (`--seeds`) and the other seat's key (`--keys`).
    for (j, other) in [(0usize, 1u32), (1, 0)] {
        let kit = RtCard {
            seeds: vec![nc.owners[j].clone()],
            ..new.clone()
        };
        let k = format!("@{other}={}", nc.record(other));
        let o = kit.run(&core, "verify", &["--digest", &digest, "--keys", &k]);
        code(&o, 0);
        has(&o, "card digest: matches");
        has(&o, "verify: passed");
    }
    // (3) Sweep every funded member, each to the new card at its slot.
    for (s, src) in [(0, (0, 0)), (1, (0, 1))] {
        let e = epoch_of(&new.current(&core, Some(s), "40d", MIN_LEAD, &[]), s);
        let dest = new.addr(&core, e, s, 0, &[]);
        move_owner(&core, &old, src.0, src.1, &[], &dest, &format!("m{s}"));
        assert!(core.balance_of(&dest) > 0.99);
    }
    for a in &addrs {
        assert_eq!(core.balance_of(a), 0.0);
    }
    // (4) `export` on the old card finds nothing: only now may it go.
    assert_eq!(scan(&core, &old_descs), 0.0);
    assert!(
        scan(
            &core,
            &export_descs(&new.run(&core, "export", &["--no-child-discovery"]))
        ) > 2.99
    );
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_device_lost() {
    // §7a "Hot device lost or stolen": the recipe starts from the device:
    // every hot child whose words were on it is the thief's (each one an X);
    // every card on which an X fills any seat is compromised; a card whose
    // child entry names an X that fills no seat there (a cheap-wallet-only
    // card) keeps its members, which X cannot spend.
    let Some(core) = Core::start("hot_device_lost") else {
        return;
    };
    // S1: the hot seat filled by child 24/0 on Alice's phone; S2 shares the
    // device (`--hot-on`); S3, a cheap-wallet-only card, whose child 24/1
    // went onto the same phone.
    let s1 = mint(&cr_hot(&core, &hot_template(), 2, 0).with(&["--first-hot-child", "A"]));
    let s2 =
        mint(&siblings(cr_hot(&core, &hot_template(), 2, 1), &[&s1]).with(&["--hot-on", &s1.id]));
    let mut c3 = siblings(cr(&core, &oh_template()), &[&s1, &s2]);
    c3.seat_map_off = true;
    for j in 0..2 {
        c3.rounds.insert(j, 2);
    }
    let s3 = mint(&c3.seeds_of(&[0, 1]).with(&["--hot-child", "A:24"]));
    assert_eq!((s1.child, s2.child, s3.child), (Some(0), Some(0), Some(1)));
    // The device's lines in the kit notes name every child on it.
    let device_line = |m: &Minted| {
        out(&m.out)
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("device Alice's phone: child 24/"))
            .unwrap_or_else(|| panic!("no device line in:\n{}", all(&m.out)))
            .to_owned()
    };
    // S2 (`--hot-on`) writes no device line of its own: its note asks the
    // owner to add S2 to the line that lists child 24/0, S1's (spec PR 63
    // (10)(b); errata E58 Part B).
    let l2 = device_line(&s1);
    assert!(
        l2.starts_with("device Alice's phone: child 24/0 of seed A; sets "),
        "{l2}"
    );
    assert!(l2.contains(s1.id.as_str()), "{l2}");
    assert!(
        !out(&s2.out).contains("device Alice's phone"),
        "{}",
        all(&s2.out)
    );
    assert!(
        out(&s2.out).contains(&format!(
            "child 24/0 of seed A is already on a device: load nothing; add set {} to each device line in your kit notes that lists child 24/0 of seed A",
            s2.id
        )),
        "{}",
        all(&s2.out)
    );
    let l3 = device_line(&s3);
    assert!(
        l3.starts_with("device Alice's phone: child 24/1 of seed A; sets "),
        "{l3}"
    );
    // Each X: its index from the device lines, re-derived from seed A at
    // it (BIP 85), its fingerprint the one `create` printed for that
    // child. Every card's seat fingerprints (`decode`, E49) checked against
    // them: X0 fills a seat on S1 and S2; X1 fills none on S3.
    let index = |l: &str| -> u32 {
        l.split("child 24/")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .and_then(|n| n.parse().ok())
            .expect("child index")
    };
    let printed_fp =
        |m: &Minted| line_starting_out(&m.out, "  the hot child's master fingerprint: ");
    let xs = [child_of_a(index(&l2)), child_of_a(index(&l3))];
    let fps = [printed_fp(&s1), printed_fp(&s3)];
    for (x, fp) in xs.iter().zip(&fps) {
        assert_eq!(&x.seed().unwrap().master_fingerprint().to_string(), fp);
    }
    for (m, compromised) in [(&s1, true), (&s2, true), (&s3, false)] {
        let o = m.card.run(&core, "decode", &[]);
        code(&o, 0);
        let seats = line_starting_out(&o, "seat fingerprints (the Fingerprints TLV): ");
        let fills = fps.iter().any(|fp| seats.contains(fp.as_str()));
        assert_eq!(fills, compromised, "an X on {}: {seats}", m.id);
    }
    // On Core: X0 alone spends S1's and S2's members once the hot path
    // opens; neither X spends S3's.
    let thief = core.plain_address("thief");
    let mut ms = Vec::new();
    for (m, tag) in [(&s1, "s1"), (&s2, "s2"), (&s3, "s3")] {
        let a = m.card.addr(&core, 0, 0, 0, &[]);
        core.fund(&a, 1.0);
        let (j, _) = m.card.for_spend(&core, 0, 0, &[]);
        watch(&core, &format!("w_{tag}"), &[&j]);
        let n = signer(&core, &format!("x_{tag}"), &[&j], &xs);
        assert_eq!(n > 0, tag != "s3", "an X fills a seat on {tag}");
        ms.push((tag, j));
    }
    core.mine_fast(144);
    for (tag, j) in &ms {
        if *tag == "s3" {
            continue;
        }
        let u = utxos_of(&core, &format!("w_{tag}"), j);
        let p = sweep_psbt(
            &core,
            &format!("w_{tag}"),
            &u,
            &thief,
            Locks {
                sequence: Some(144),
                ..Locks::default()
            },
        );
        let hex = core
            .sign_finalize(&p, &[&format!("x_{tag}")])
            .expect("X alone spends");
        core.accept(&hex).unwrap_or_else(|e| panic!("{tag}: {e}"));
    }
    // The compromised cards refuse every address once declared; S3 still
    // hands out.
    for m in [&s1, &s2] {
        code(&m.card.address(&core, 0, 0, 0, &["--compromised"]), 2);
    }
    code(&s3.card.address(&core, 0, 0, 0, &[]), 0);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_lost_step1_race() {
    // §7a hot loss step (1): at once, sweep every UTXO whose hot path is
    // open, by any path open now: a cold path where the card has one, else
    // the hot path with X re-derived from its parent; high fee, RBF, ready
    // to bump, to destination (a) or the waypoint (c), prepared first.
    let Some(core) = Core::start("hot_lost_step1_race") else {
        return;
    };
    // Row 1 locks the owner's cold path for 1,000 blocks: only the hot path
    // is open there.
    let (card, x) = hot(&["add-wait:1000 keep keep"]);
    // (`x`, the thief's copy, is the lost device's child.)
    let waypoint = core.plain_address("cold_waypoint");
    let a0 = card.addr(&core, 0, 0, 0, &[]);
    let a1 = card.addr(&core, 0, 1, 0, &["--lockup-slot", "--reorder-slot"]);
    core.fund(&a0, 1.0);
    core.fund(&a1, 1.0);
    let o = card.run(&core, "member", &["--epoch", "0", "--slot", "0"]);
    has(&o, "key @2 alone spends after");
    let (m0, _) = card.for_spend(&core, 0, 0, &[]);
    let (m1, _) = card.for_spend(&core, 0, 1, &[]);
    watch(&core, "relict", &[&m0, &m1]);
    signer(&core, "thief_x", &[&m0, &m1], &[x.clone()]);
    signer(&core, "owner_a", &[&m0, &m1], &card.seeds[..1]);
    // X re-derived from seed A (this card's parent, tag A14) by BIP 85, on
    // a clean signer, at the child its entry names (`decode`'s "child
    // <len>/<i> of seed A").
    let o = card.run(&core, "decode", &[]);
    let i: u32 = out(&o)
        .split("child 24/")
        .nth(1)
        .and_then(|r| r.split(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("the child entry");
    let rederived = SeedSpec::child(0, "A14", 24, i);
    assert!(
        signer(&core, "owner_x", &[&m0, &m1], &[rederived]) > 0,
        "X fills the hot seat"
    );
    core.mine_fast(144);
    let thief = core.plain_address("thief");
    for (m, cold_open, tag) in [(&m0, true, "slot 0"), (&m1, false, "slot 1")] {
        let u = utxos_of(&core, "relict", m);
        // The thief's spend by the hot path, at a low fee.
        let t = signed(&core, "relict", &u, &thief, &["thief_x"], Some(144), 1.0);
        core.send(&t).expect("the thief's spend enters the mempool");
        // The owner's, by a cold path when one is open, else the hot path
        // with X; a high fee, replacing the thief's.
        let (signers, seq): (&[&str], Option<u32>) = if cold_open {
            (&["owner_a"], None)
        } else {
            (&["owner_x"], Some(144))
        };
        let mine = signed(&core, "relict", &u, &waypoint, signers, seq, 50.0);
        let tx = core.decode(&mine);
        assert!(
            tx["vin"][0]["sequence"].as_u64().unwrap() < 0xffff_fffe,
            "{tag}: signals RBF"
        );
        core.send(&mine)
            .unwrap_or_else(|e| panic!("{tag}: the owner's replacement: {e}"));
        core.mine(1);
        let won = core.w("relict", &["gettransaction", tx["txid"].as_str().unwrap()]);
        assert!(
            won["confirmations"].as_u64().unwrap_or(0) >= 1,
            "{tag}: the owner wins the race"
        );
    }
    assert!(core.balance_of(&waypoint) > 1.9);
    assert_eq!(core.balance_of(&thief), 0.0);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_owner_heir_hot0_race() {
    // §7a: owner-heir with `--hot @0`: the owner's only key is X, so no cold
    // path can sweep and no member is a destination; the owner races the
    // thief on the hot path with X re-derived from its parent to a cold
    // single-sig waypoint prepared before anything else, which moves into
    // the new set later.
    let Some(core) = Core::start("owner_heir_hot0_race") else {
        return;
    };
    let waypoint = core.plain_address("cold_waypoint");
    let s = mint(&cr_hot(&core, &oh_template(), 0, 0).with(&["--first-hot-child", "A"]));
    assert_eq!(s.child, Some(0));
    has(&s.out, "no cold owner key");
    let a = s.card.addr(&core, 0, 0, 0, &[]);
    core.fund(&a, 1.0);
    for e in 0..2 {
        code(&s.card.address(&core, e, 0, 0, &["--compromised"]), 2);
    }
    let (m, _) = s.card.for_spend(&core, 0, 0, &["--compromised"]);
    watch(&core, "relict", &[&m]);
    signer(&core, "thief_x", &[&m], &[child_of_a(0)]);
    signer(&core, "owner_x", &[&m], &[child_of_a(0)]);
    let u = utxos_of(&core, "relict", &m);
    let thief = core.plain_address("thief");
    core.send(&signed(
        &core,
        "relict",
        &u,
        &thief,
        &["thief_x"],
        None,
        1.0,
    ))
    .expect("the thief's spend");
    let mine = signed(&core, "relict", &u, &waypoint, &["owner_x"], None, 50.0);
    core.send(&mine).expect("the owner's replacement");
    core.mine(1);
    assert!(core.balance_of(&waypoint) > 0.99);
    assert_eq!(core.balance_of(&thief), 0.0);
    // Later the waypoint moves into the new set.
    let n = mint(
        &siblings(cr_hot(&core, &oh_template(), 0, 1), &[&s]).with(&[
            "--compromised",
            &s.id,
            "--retire-child",
            "A/24/0",
        ]),
    );
    assert!(n.child.unwrap() > 0);
    let dest = n.card.addr(&core, 0, 0, 0, &[]);
    let w = core.w(
        "cold_waypoint",
        &[
            "-named",
            "sendall",
            &format!("recipients={}", serde_json::json!([dest])),
        ],
    );
    assert_eq!(w["complete"], Value::Bool(true));
    core.mine(1);
    assert!(core.balance_of(&dest) > 0.99);
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_lost_step2_cheap() {
    // §7a hot loss step (2): sweep whatever the cheap hot wallet still holds
    // if you can race the thief, to (a) or (c), and count it as lost.
    let Some(core) = Core::start("hot_lost_step2_cheap") else {
        return;
    };
    let waypoint = core.plain_address("cold_waypoint");
    let s = mint(&cr_hot(&core, &hot_template(), 2, 0).with(&["--first-hot-child", "A"]));
    let d = out(&s.out)
        .lines()
        .find_map(|l| l.strip_prefix("cheap hot wallet A/24/0:86:0: "))
        .expect("the cheap hot wallet's descriptor")
        .to_owned();
    let addr = core.derive(&d, 0, 0)[0].clone();
    has(&s.out, &format!("{addr} (BIP 86)"));
    core.fund(&addr, 0.5);
    core.wallet("cheap", true);
    core.import(
        "cheap",
        &serde_json::json!([{"desc": d, "timestamp": 0, "active": false, "range": [0, 20]}]),
    );
    let x = child_of_a(0);
    let cheap = serde_json::json!([{"desc": d, "range": [0, 20]}]);
    signer(&core, "thief_x", &[&cheap], &[x.clone()]);
    signer(&core, "owner_x", &[&cheap], &[x]);
    let u = utxos_of(&core, "cheap", &cheap);
    assert_eq!(u.len(), 1);
    let thief = core.plain_address("thief");
    core.send(&signed(&core, "cheap", &u, &thief, &["thief_x"], None, 1.0))
        .expect("the thief's");
    core.send(&signed(
        &core,
        "cheap",
        &u,
        &waypoint,
        &["owner_x"],
        None,
        50.0,
    ))
    .expect("raced");
    core.mine(1);
    assert!(core.balance_of(&waypoint) > 0.49);
    // `export` on the card still names the cheap wallet's account.
    let o = s.card.run(&core, "export", &["--no-child-discovery"]);
    has(&o, "entry A/24/0:86:0");
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_lost_step3_new_set() {
    // §7a hot loss step (3), per shape (fold J slice J3): a successor of the
    // compromised card (`--supersedes`) replaces the hot seat with the next
    // child of the same parent (H-K: `--replace @2 --hot-child A:24`),
    // giving `--retire-child` for every other child on the lost device's
    // line and every card of another set that holds a child of the parent
    // as `--sibling`; the search takes an index strictly above each and
    // never takes X; a successor takes no `--hot-on`, and `create` refuses
    // `--hot-on` to a compromised card. (The command `mr lost-or-stolen`
    // prints for this, AT47, is run by `fj3_at47_hk_runs`; here the
    // successor's parts are §5d's, written out.)
    let Some(core) = Core::start("hot_lost_step3_new_set") else {
        return;
    };
    // The device held two children: 24/0 (S1's hot seat, X) and 24/1 (S3's
    // cheap wallet; S3, another set, is not compromised).
    let s1 = mint(&cr_hot(&core, &hot_template(), 2, 0).with(&["--first-hot-child", "A"]));
    let mut c3 = siblings(cr(&core, &oh_template()), &[&s1]);
    c3.seat_map_off = true;
    for j in 0..2 {
        c3.rounds.insert(j, 2);
    }
    let s3 = mint(&c3.seeds_of(&[0, 1]).with(&["--hot-child", "A:24"]));
    let (x0, x1) = (s1.child.unwrap(), s3.child.unwrap());
    assert_eq!((x0, x1), (0, 1));
    // The successor: S1's seats @0 and @1 carried at round 0 (their keys as
    // S1 was made with them), S1's consent flag `--small-delta`.
    let keys = cr_hot(&core, &hot_template(), 2, 0);
    let successor = |extra: &[&str]| {
        let mut a: Vec<String> = [
            "create",
            "--supersedes",
            &s1.card.joined(),
            "--no-other-addenda",
            "--replace",
            "@2",
            "--hot-child",
            "A:24",
            "--retire-child",
            &format!("A/24/{x1}"),
            "--sibling",
            &s3.card.joined(),
            "--network",
            "regtest",
        ]
        .iter()
        .map(|x| (*x).to_owned())
        .collect();
        a.extend(core.tip_args());
        a.push("--keys".into());
        a.push(format!("@0={}", keys.record(0)));
        a.push(format!("@1={}", keys.record(1)));
        a.extend(s1.card.seeds_args());
        a.extend(
            [
                "--role",
                "alice=creator:A",
                "--role",
                "bob=heir:B",
                "--small-delta",
            ]
            .iter()
            .map(|x| (*x).to_owned()),
        );
        a.extend(extra.iter().map(|x| (*x).to_owned()));
        a
    };
    // `create` asks whether S3, whose child fills no seat, is the owner's
    // own card: yes.
    let own = format!("yes\n{DEVICE}");
    let o = m13a_common::run_with_stdin(&successor(&[]), &own);
    code(&o, 0);
    let d1 = line_starting_out(&s1.out, "card digest: ");
    assert!(
        out(&o).lines().any(|l| l.starts_with("shape 0 (id ")
            && l.ends_with(&format!(": replaces shape 0 of card {d1}: sweep its funds"))),
        "AT9: the successor's shape 0 replaces S1's:\n{}",
        out(&o)
    );
    let xn: u32 = out(&o)
        .lines()
        .find_map(|l| {
            l.strip_prefix("hot child: child 24/")
                .and_then(|r| r.split(' ').next())
                .and_then(|n| n.parse().ok())
        })
        .expect("the successor's hot child");
    assert!(
        xn > x1 && xn != x0,
        "an index above every retired child, never X: {xn}"
    );
    let dn = line_starting_out(&o, "card digest: ");
    let n = RtCard::minted(&o, s1.card.seeds.clone());
    // A successor takes no `--hot-on`.
    let o = m13a_common::run_with_stdin(&successor(&["--hot-on", &s3.id]), &own);
    code(&o, 64);
    has(
        &o,
        "error: the argument '--supersedes <mr1>' cannot be used with '--hot-on <set-id>'",
    );
    lacks(&o, "card digest:");
    // `create` refuses `--hot-on` to a compromised card.
    let o = siblings(cr_hot(&core, &hot_template(), 2, 3), &[&s1, &s3])
        .with(&["--compromised", &s1.id, "--hot-on", &s1.id])
        .run_in(&own);
    code(&o, 2);
    has(
        &o,
        &format!(
            "set {} is compromised: its hot child is the thief's key",
            s1.id
        ),
    );
    // On Core the successor's hot key is neither child of the device: they
    // fill no seat there, its own child fills the hot seat.
    let a = n.addr(&core, 0, 0, 0, &["--kits-updated", &dn]);
    core.fund(&a, 1.0);
    let (m, _) = n.for_spend(&core, 0, 0, &[]);
    watch(&core, "new", &[&m]);
    assert_eq!(
        signer(&core, "x", &[&m], &[child_of_a(x0), child_of_a(x1)]),
        0,
        "no child of the device fills a seat"
    );
    assert_eq!(
        signer(&core, "xn", &[&m], &[child_of_a(xn)]),
        2,
        "X′ fills the hot seat"
    );
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_lost_multi_set() {
    // §7a hot loss step (3): when X served several sets through `--hot-on`,
    // the first new set takes X′ by the search, and each later replacement
    // is made with `--hot-on <first new set>` beside the same
    // `--compromised` inputs, so every replacement shares X′ and none
    // takes X.
    let Some(core) = Core::start("hot_lost_multi_set") else {
        return;
    };
    let s1 = mint(&cr_hot(&core, &hot_template(), 2, 0).with(&["--first-hot-child", "A"]));
    let s2 =
        mint(&siblings(cr_hot(&core, &hot_template(), 2, 1), &[&s1]).with(&["--hot-on", &s1.id]));
    let x = s1.child.unwrap();
    let comp = |c: Cr| {
        c.with(&[
            "--compromised",
            &s1.id,
            "--compromised",
            &s2.id,
            "--retire-child",
            &format!("A/24/{x}"),
        ])
    };
    let n1 = mint(&comp(siblings(
        cr_hot(&core, &hot_template(), 2, 2),
        &[&s1, &s2],
    )));
    let xp = n1.child.unwrap();
    assert_ne!(xp, x);
    let c2 = comp(siblings(
        cr_hot(&core, &hot_template(), 2, 3),
        &[&s1, &s2, &n1],
    ))
    .with(&["--hot-on", &n1.id]);
    let n2 = mint(&c2);
    assert_eq!(n2.child, Some(xp), "every replacement shares X′");
    // When a newer card of seed A's children exists, `create` refuses that
    // `--hot-on`; without it, the replacement takes its own child, neither X
    // nor X′.
    let newer = mint(&comp(siblings(
        cr_hot(&core, &hot_template(), 2, 4),
        &[&s1, &s2, &n1, &n2],
    )));
    let xq = newer.child.unwrap();
    assert!(xq > xp);
    let later = || {
        comp(siblings(
            cr_hot(&core, &hot_template(), 2, 5),
            &[&s1, &s2, &n1, &n2, &newer],
        ))
    };
    let o = later().with(&["--hot-on", &n1.id]).run_in(DEVICE);
    code(&o, 2);
    has(&o, "is newer than");
    let own = mint(&later());
    let xo = own.child.unwrap();
    assert!(xo != x && xo != xp, "its own child");
    // On Core: X′ signs both replacements' hot paths, X neither.
    for (m, tag) in [(&n1, "n1"), (&n2, "n2")] {
        let a = m.card.addr(&core, 0, 0, 0, &[]);
        core.fund(&a, 0.1);
        let (j, _) = m.card.for_spend(&core, 0, 0, &[]);
        watch(&core, &format!("w_{tag}"), &[&j]);
        assert_eq!(
            signer(&core, &format!("x_{tag}"), &[&j], &[child_of_a(x)]),
            0
        );
        assert_eq!(
            signer(&core, &format!("xp_{tag}"), &[&j], &[child_of_a(xp)]),
            2
        );
    }
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_hot_lost_step4() {
    // §7a hot loss step (4), per shape (fold J slice J3): sweep the rest of
    // each compromised shape into the successor, by the destination rule
    // (its (b) names this card's successor), taking each destination from
    // `mr address` on the successor in the shape the successor reports as
    // replacing it (AT9), and keep the old card, still labelled
    // compromised: its `export` still scans X's accounts.
    let Some(core) = Core::start("hot_lost_step4") else {
        return;
    };
    let s1 = mint(&cr_hot(&core, &hot_template(), 2, 0).with(&["--first-hot-child", "A"]));
    let x = s1.child.unwrap();
    let a = s1.card.addr(&core, 0, 0, 0, &[]);
    let b = s1.card.addr(&core, 0, 0, 1, &["--change"]);
    core.fund(&a, 1.0);
    core.fund(&b, 1.0);
    // The successor (H-K, as step (3)'s; no other child was on the device).
    let made_with = cr_hot(&core, &hot_template(), 2, 0);
    let mut c: Vec<String> = [
        "create",
        "--supersedes",
        &s1.card.joined(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--hot-child",
        "A:24",
        "--no-other-cards-on-these-paths",
        "--network",
        "regtest",
    ]
    .iter()
    .map(|x| (*x).to_owned())
    .collect();
    c.extend(core.tip_args());
    c.push("--keys".into());
    c.push(format!("@0={}", made_with.record(0)));
    c.push(format!("@1={}", made_with.record(1)));
    c.extend(s1.card.seeds_args());
    c.extend(
        [
            "--role",
            "alice=creator:A",
            "--role",
            "bob=heir:B",
            "--small-delta",
        ]
        .iter()
        .map(|x| (*x).to_owned()),
    );
    let o = m13a_common::run_with_stdin(&c, DEVICE);
    code(&o, 0);
    let d1 = line_starting_out(&s1.out, "card digest: ");
    let at9 = out(&o)
        .lines()
        .find(|l| l.starts_with("shape 0 (id "))
        .expect("AT9")
        .to_owned();
    assert!(
        at9.ends_with(&format!(": replaces shape 0 of card {d1}: sweep its funds")),
        "AT9: {at9}"
    );
    let dn = line_starting_out(&o, "card digest: ");
    let n = RtCard::minted(&o, s1.card.seeds.clone());
    // The destination: `mr address` on the successor, in its shape 0 (the
    // shape AT9 says replaces S1's), its kits updated.
    let dest = n.addr(&core, 0, 0, 0, &["--shape", "0", "--kits-updated", &dn]);
    let (m, o) = s1.card.for_spend(&core, 0, 0, &["--compromised"]);
    has(
        &o,
        "  (b) a member of this card's successor (`mr lost-or-stolen`, given every item that is lost or stolen, prints its command), once it is in every kit, in a shape that replaces a swept one or a shape it carries over, where such a path is open (take it with `mr address` on the successor)",
    );
    watch(&core, "relict", &[&m]);
    signer(&core, "owner_a", &[&m], &s1.card.seeds[..1]);
    sweep(
        &core,
        "relict",
        &[&m],
        &dest,
        &["owner_a"],
        Locks {
            fee_rate: Some(20.0),
            ..Locks::default()
        },
    )
    .expect("the rest of the compromised shape");
    core.mine(1);
    assert!(core.balance_of(&dest) > 1.9);
    // The old card is kept: its export still scans X's accounts, and finds
    // nothing.
    let ex = s1.card.run(&core, "export", &["--no-child-discovery"]);
    code(&ex, 0);
    has(&ex, &format!("entry A/24/{x}:86:0"));
    assert_eq!(scan(&core, &export_descs(&ex)), 0.0);
}

#[test]
fn m14_decode_seat_fingerprints() {
    // Errata E49: `decode` prints each seat's master fingerprint from the
    // Fingerprints TLV, the check §7a's hot-device recipe asks for ("check
    // each of your cards' seat fingerprints against the lost children's");
    // a card without the TLV says so. Needs no bitcoind.
    let fx = Fx::new(&hot_template())
        .axis(AXIS)
        .network(Network::Regtest);
    let decode = |fx: &Fx| {
        let mut a = vec!["decode".to_owned()];
        a.extend(fx.strings());
        mr_rt(&a)
    };
    let o = decode(&fx);
    code(&o, 0);
    let fps: Vec<String> = fx
        .owners
        .iter()
        .map(|s| s.seed().unwrap().master_fingerprint().to_string())
        .collect();
    assert_eq!(
        line_starting_out(&o, "seat fingerprints (the Fingerprints TLV): "),
        format!("@0 {}, @1 {}, @2 {}", fps[0], fps[1], fps[2])
    );
    let o = decode(&fx.clone().no_fingerprints());
    code(&o, 0);
    has(
        &o,
        "seat fingerprints: none (the card has no Fingerprints TLV)",
    );
    // A TLV that leaves seat @1 out (as an md1 may): "@1 none".
    let (mut d, letters) = fx.descriptor();
    if let Some(v) = d.tlv.fingerprints.as_mut() {
        v.retain(|(k, _)| *k != 1);
    }
    let h = fx.header(&d, &letters);
    let strings =
        mr_codec::chunked::encode_card_strings(&h, &d, Network::Regtest).expect("encodes");
    let mut a = vec!["decode".to_owned()];
    a.extend(strings);
    let o = mr_rt(&a);
    code(&o, 0);
    assert_eq!(
        line_starting_out(&o, "seat fingerprints (the Fingerprints TLV): "),
        format!("@0 {}, @1 none, @2 {}", fps[0], fps[2])
    );
    // A declared `00000000` is no fingerprint (errata E47): "@i none (00000000)".
    let (mut d, letters) = fx.descriptor();
    if let Some(v) = d.tlv.fingerprints.as_mut() {
        for (k, f) in v.iter_mut() {
            if *k == 2 {
                *f = [0; 4];
            }
        }
    }
    let h = fx.header(&d, &letters);
    let strings =
        mr_codec::chunked::encode_card_strings(&h, &d, Network::Regtest).expect("encodes");
    let mut a = vec!["decode".to_owned()];
    a.extend(strings);
    let o = mr_rt(&a);
    code(&o, 0);
    assert_eq!(
        line_starting_out(&o, "seat fingerprints (the Fingerprints TLV): "),
        format!("@0 {}, @1 {}, @2 none (00000000)", fps[0], fps[1])
    );
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn jf4_regtest_printed_scan_call_runs() {
    // Errata E51 item 4 (owner ruling 2026-10-01; review r3-I-1): each
    // `scantxoutset` call `export` prints is one line, `printf '%s\n'
    // '<json>' | bitcoin-cli -regtest -rpcclienttimeout=0 -stdin scantxoutset start` (errata E52
    // R2-1: the run's chain option first). Run by a POSIX shell as printed,
    // with only this node's datadir and port added (no chain option: the
    // printed `-regtest` alone finds the node's regtest cookie), Core takes
    // the stdin line as the scan objects and the main call finds the funds.
    let Some(core) = Core::start("printed_scan_call") else {
        return;
    };
    let (o, c) = create(
        &core,
        "jf4",
        &oh_template(),
        10_000,
        1,
        &["keep shift:+1"],
        &[],
    );
    let card = RtCard::minted(&o, c.owners.clone());
    let a = card.addr(&core, 0, 0, 0, &[]);
    core.fund(&a, 1.0);
    let ex = card.run(&core, "export", &["--no-child-discovery"]);
    code(&ex, 0);
    let text = out(&ex).replace("\r\n", "\n");
    let feed = "printf '%s\\n' '";
    let tail = "' | bitcoin-cli -regtest -rpcclienttimeout=0 -stdin scantxoutset start";
    let mut found = 0.0;
    let mut n = 0;
    for l in text.lines() {
        assert!(!l.starts_with("bitcoin-cli"), "no heredoc form: {l}");
        if !l.starts_with(feed) {
            continue;
        }
        assert!(l.ends_with(tail), "the scan call: {l}");
        let block = format!(
            "{}\n",
            l.replacen(
                "' | bitcoin-cli ",
                &format!("' | {} ", core.cli_shell_no_chain()),
                1
            )
        );
        // The shell reads the call from its stdin, as pasted: no part of
        // it is an `execve` argument.
        let mut child = std::process::Command::new("sh")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("sh runs");
        {
            use std::io::Write;
            let mut i = child.stdin.take().expect("stdin");
            i.write_all(block.as_bytes()).expect("write the call");
        }
        let r = child.wait_with_output().expect("sh ends");
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let v: Value = serde_json::from_slice(&r.stdout).expect("Core's JSON");
        assert_eq!(v["success"], Value::Bool(true), "{v}");
        found += v["total_amount"].as_f64().expect("amount");
        n += 1;
    }
    assert!(n >= 2, "a main and a probe call");
    assert!(found > 0.99, "the printed calls find the funds: {found}");
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn m14_regtest_input_weights() {
    // API §3.13: `api::input_weights` of random members and paths, each
    // input signed and accepted by Core. Never below the input's weight.
    // `MR_WEIGHT_CASES` sets the number of cases, `MR_WEIGHT_SEED` the seed.
    let run = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(input_weights_run)
        .expect("spawn");
    if let Err(e) = run.join() {
        std::panic::resume_unwind(e);
    }
}

fn input_weights_run() {
    use weights::{Judged, Rng, TOP, draw};
    let Some(core) = Core::start("input_weights") else {
        return;
    };
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let want = env("MR_WEIGHT_CASES").unwrap_or(330) as usize;
    let mut r = Rng(env("MR_WEIGHT_SEED").unwrap_or(1225));
    core.mine_fast(TOP);
    let mut cases = Vec::new();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    while cases.len() < want {
        let c = draw(&mut r).and_then(|mut c| c.address_from(&core).map(|()| c));
        match c {
            Ok(c) => cases.push(c),
            Err(e) => {
                let e: String = e.chars().take(70).collect();
                *refused.entry(e).or_default() += 1;
            }
        }
        assert!(
            refused.values().sum::<usize>() < 20 * want,
            "too few cards drawn: {refused:#?}"
        );
    }
    // Fund every member, then bury the funding below the deepest `older()`.
    let mut paid = Vec::new();
    for part in cases.chunks(40) {
        let mut to = serde_json::Map::new();
        for c in part {
            to.insert(c.address.clone(), serde_json::json!(0.001));
        }
        let to = Value::Object(to).to_string();
        let txid = core.w("miner", &["sendmany", "", &to]);
        let txid = txid.as_str().expect("txid").to_owned();
        core.mine(1);
        let hex = core.w("miner", &["gettransaction", &txid])["hex"]
            .as_str()
            .expect("hex")
            .to_owned();
        let tx: bitcoin::Transaction =
            bitcoin::consensus::encode::deserialize_hex(&hex).expect("tx");
        for c in part {
            let spk = c
                .address
                .parse::<bitcoin::Address<_>>()
                .expect("address")
                .assume_checked()
                .script_pubkey();
            let at = tx.output.iter().position(|o| o.script_pubkey == spk);
            paid.push((tx.clone(), at.expect("the member's output") as u32));
        }
    }
    core.mine_fast(400);
    // By kind: cases, the least and the most by which the figure is above,
    // and the most per signature.
    let mut by_kind: BTreeMap<(&str, bool), (usize, i64, i64)> = BTreeMap::new();
    let mut low = Vec::new();
    let mut other_way = 0;
    for (c, (tx, vout)) in cases.iter().zip(&paid) {
        let j: Judged = c.judge(&core, &mut r, tx, *vout);
        let over = j.given as i64 - j.real as i64;
        if j.most < j.real || (j.only && over < 0) {
            low.push(format!(
                "{} epoch {} slot {}: given {}, real {}",
                c.template, c.epoch, c.slot, j.given, j.real
            ));
        }
        if !j.only {
            other_way += 1;
            continue;
        }
        let e = by_kind
            .entry((j.kind, j.thresh))
            .or_insert((0, i64::MAX, i64::MIN));
        *e = (e.0 + 1, e.1.min(over), e.2.max(over));
        // A signature's byte weighs 4 in a scriptSig; three bytes fewer than
        // the largest signature is already rare.
        let byte = if matches!(j.kind, "pkh" | "sh(multi)") {
            4
        } else {
            1
        };
        if !j.thresh {
            assert!(
                over <= 3 * byte * (j.ecdsa + j.schnorr) as i64,
                "{}: {over} above with {} signatures",
                c.template,
                j.ecdsa + j.schnorr
            );
        }
    }
    println!("cases {want}, Core {}", core.version);
    println!("draws refused: {refused:#?}");
    println!("cases where the keys open a second way too: {other_way}");
    for ((kind, thresh), (n, min, max)) in &by_kind {
        let t = if *thresh { " with thresh" } else { "" };
        println!("{n:4} {kind}{t}: the figure is {min} to {max} WU above");
    }
    assert!(
        low.is_empty(),
        "{} below the input's weight:\n{}",
        low.len(),
        low.join("\n")
    );
}

#[test]
#[ignore = "needs bitcoind: scripts/regtest-spend/run.sh"]
fn regtest_printed_history_calls_run() {
    // `export --history` as a person runs it: the printed `createwallet`,
    // every `importdescriptors` call, `rescanblockchain` and `getwalletinfo`,
    // by a POSIX shell, with only WALLET_NAME filled in and this node's
    // datadir and port added. The wallet then holds the funds.
    let Some(core) = Core::start("printed_history_calls") else {
        return;
    };
    let (o, c) = create(
        &core,
        "hist",
        &oh_template(),
        10_000,
        1,
        &["keep shift:+1"],
        &[],
    );
    let card = RtCard::minted(&o, c.owners.clone());
    core.fund(&card.addr(&core, 0, 0, 0, &[]), 1.0);
    let ex = card.run(&core, "export", &["--no-child-discovery", "--history"]);
    code(&ex, 0);
    let text = out(&ex).replace("\r\n", "\n");
    let run = |line: &str| -> Value {
        let call = line
            .replace("WALLET_NAME", "scan")
            .replace("bitcoin-cli ", &format!("{} ", core.cli_shell_no_chain()));
        let r = std::process::Command::new("sh")
            .arg("-c")
            .arg(&call)
            .output()
            .expect("sh runs");
        assert!(
            r.status.success(),
            "{line}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        serde_json::from_slice(&r.stdout).expect("Core's JSON")
    };
    // The one command between backquotes that holds `word`.
    let quoted = |word: &str| -> String {
        text.split('`')
            .find(|q| q.starts_with("bitcoin-cli ") && q.contains(word))
            .unwrap_or_else(|| panic!("no {word} command: {text}"))
            .to_owned()
    };
    run(&quoted("createwallet"));
    let imports: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("printf '%s\\n' '") && l.ends_with(" importdescriptors"))
        .collect();
    assert!(!imports.is_empty(), "{text}");
    for l in &imports {
        assert!(l.contains(" -rpcclienttimeout=0 "), "{l}");
        let v = run(l);
        assert!(
            v.as_array()
                .expect("an answer for each descriptor")
                .iter()
                .all(|r| r["success"] == Value::Bool(true)),
            "{v}"
        );
    }
    let v = run(&quoted(" rescanblockchain"));
    assert_eq!(v["start_height"], serde_json::json!(0), "{v}");
    run(&quoted(" getwalletinfo"));
    let b = core.rpc(&["-rpcwallet=scan", "getbalances"]);
    let got = b["mine"]["trusted"].as_f64().expect("amount");
    assert!(got > 0.99, "the imports find the funds: {b}");
}
