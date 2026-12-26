//! M12 stage 2: `mr export --history` (spec §7 `export`): the gap-20
//! address-index output and the Core rescan (`importdescriptors` over
//! [0, 999] with `timestamp: 0`), its rescan rule and prerequisites, and
//! `--exhaustive`'s import count.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;

#[test]
fn m12_export_flag_history() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    let t = out(&o);
    assert!(calls(&t, "scantxoutset").is_empty(), "{t}");
    assert_eq!(calls(&t, "importdescriptors").len(), 1, "{t}");
}

#[test]
fn m12_export_history_gap20() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    has(
        &o,
        "address-index window 0: indexes 0 … 19 of each descriptor",
    );
    has(&o, "mr export SAME_ARGUMENTS --history --next 1");
    // The addresses are the member's own: index 0 of (0, 0)'s receive chain
    // is what `mr address` derives.
    let p = plates(&fx);
    let addr = |i: &str| {
        let mut a = args("address", &fx.strings(), &[]);
        a.extend(
            [
                "--network",
                "testnet",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--index",
                i,
                "--keys",
                &p[0],
                &p[1],
                "--height",
                "1000000",
                "--time",
                "1900000000",
                // Errata E57: the plates' kit-note values.
                "--seat-check",
                &fx.seat_check(0),
                "--seat-check",
                &fx.seat_check(1),
            ]
            .map(str::to_owned),
        );
        let o = mr(&a);
        code(&o, 0);
        out(&o)
            .lines()
            .find_map(|l| l.split_once("): ").filter(|_| l.starts_with("address (")))
            .expect("an address line")
            .1
            .to_owned()
    };
    let a0 = addr("0");
    let t = out(&o);
    let line = t
        .lines()
        .find(|l| l.trim_start().starts_with("receive, indexes 0 … 19:"))
        .expect("a receive address line");
    assert!(line.contains(&a0), "{line}");
    // --next 2 with --history: indexes 40 … 59.
    let o = export_plates(&fx, &["--history", "--next", "2"]);
    code(&o, 0);
    has(
        &o,
        "address-index window 2: indexes 40 … 59 of each descriptor",
    );
    let a40 = addr("40");
    assert!(
        out(&o)
            .lines()
            .any(|l| l.trim_start().starts_with("receive, indexes 40 … 59: ") && l.contains(&a40)),
        "{}",
        out(&o)
    );
}

#[test]
fn m12_export_history_core_import() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--history"]);
    let t = out(&o);
    let imports = calls(&t, "importdescriptors");
    let objs = imports[0].as_array().unwrap();
    assert!(!objs.is_empty());
    for obj in objs {
        assert_eq!(obj["range"], serde_json::json!([0, 999]), "{obj}");
        assert_eq!(obj["active"], serde_json::json!(false));
        assert_eq!(obj["timestamp"], serde_json::json!(0));
        assert!(
            obj.get("label").is_none(),
            "no label on a ranged descriptor"
        );
    }
    // Every descriptor of the run.
    let n = t.lines().filter(|l| l.starts_with("  wsh(")).count();
    assert_eq!(objs.len(), n);
    // It needs no --next: a later window has no import.
    let o = export_plates(&fx, &["--history", "--next", "1"]);
    assert!(calls(&out(&o), "importdescriptors").is_empty());
}

#[test]
fn m12_export_history_rescan_rule_print() {
    let o = export_plates(&Fx::new(OH), &["--history"]);
    has(
        &o,
        "rerun `bitcoin-cli -testnet -rpcclienttimeout=0 -rpcwallet=WALLET_NAME rescanblockchain` while `bitcoin-cli -testnet -rpcwallet=WALLET_NAME getwalletinfo`'s `txcount` rose during the last pass",
    );
    has(
        &o,
        "any pass that finds something needs another, the first included",
    );
    has(
        &o,
        "bitcoin-cli -testnet -named createwallet wallet_name=WALLET_NAME disable_private_keys=true blank=true descriptors=true",
    );
    has(&o, "an unpruned node");
    has(&o, "`-keypool` left at 1000 or more");
    has(&o, "v25 or later");
    has(&o, "`-blockfilterindex=1`");
    has(&o, "then `listunspent` and `getbalances` on that wallet");
}

#[test]
fn m12_export_exhaustive_history_print() {
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(499800000))))");
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--exhaustive", "--history"]);
    code(&o, 0);
    has(&o, "the Core rescan here is 1 import");
    has(&o, "use a fresh watch-only wallet per import");
    has(
        &o,
        "for an `--exhaustive` run prefer the quick scan (passes over the UTXO set), or a Core rescan of a small `--epochs a..b`",
    );
    // Without --exhaustive it is not printed.
    let o = export_plates(&Fx::new(OH), &["--history"]);
    lacks(&o, "use a fresh watch-only wallet per import");
}

#[test]
fn m12_export_gap20_note() {
    let o = export_plates(&Fx::new(OH), &["--history"]);
    has(
        &o,
        "for a wallet known to keep a gap of at most 20; otherwise use the Core rescan below",
    );
}
