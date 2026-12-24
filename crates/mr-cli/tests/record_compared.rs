//! `mr address` and `mr member`: a record given for a seat is compared with
//! what fills the seat, also on a card that declares no fingerprint. A record
//! that disproves a seed is refused, `--accept-unconfirmed-seeds` or not.
//!
//! Every card is built from public test seeds; no test prints seed words.

use crate::m11_address::{hot, hot_at};
use crate::m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use std::process::Output;

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const CONSENT: &str = "--accept-unconfirmed-seeds";

/// `mr <verb>` of `fx` at member (0, 0) with `specs` as its seeds.
fn run(verb: &str, fx: &Fx, specs: &[&SeedSpec], rest: &[&str]) -> Output {
    let seeds = seeds_arg(specs);
    let mut a = args(verb, &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(["--epoch", "0", "--slot", "0", "--seeds", &seeds].map(str::to_owned));
    if verb == "address" {
        a.extend(["--index", "0"].map(str::to_owned));
    }
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `record` with its fingerprint changed to `fp`.
fn with_fp(record: &str, fp: &str) -> String {
    format!("[{fp}{}", &record[9..])
}

/// Refused, exit 1, with `text`; no address and no descriptor is printed.
#[track_caller]
fn refused(o: &Output, text: &str) {
    code(o, 1);
    has(o, text);
    for given_out in ["address (", "tb1", "wsh("] {
        assert!(!out(o).contains(given_out), "{}", all(o));
    }
}

const WRONG_SEED: &str = "seat 1: seed 2 and record 2 give different keys: a wrong record, a wrong seed or a wrong passphrase, so nothing is given out; check the seed words and its passphrase (no passphrase was given), or, if record 2 is not of this wallet, leave it out";

#[test]
fn record_disproves_seed_on_a_card_without_fingerprints() {
    let fx = Fx::new(OH).no_fingerprints();
    let (r0, r1) = (fx.record(0), fx.record(1));
    let wrong = other(1, "W");
    for verb in ["address", "member"] {
        for consent in [&[][..], &[CONSENT]] {
            let mut rest = vec!["--keys", &r0, &r1];
            rest.extend_from_slice(consent);
            let o = run(verb, &fx, &[&fx.owners[0], &wrong], &rest);
            refused(&o, WRONG_SEED);
            // The right seeds pass, with the consent or without it.
            let o = run(verb, &fx, &[&fx.owners[0], &fx.owners[1]], &rest);
            code(&o, 0);
        }
    }
}

#[test]
fn record_disproves_passphrase_on_a_card_without_fingerprints() {
    let fx = Fx::new(OH).no_fingerprints();
    let r1 = fx.record(1);
    let file = ScratchFile::new("record-compared-pw", "wrong\n");
    let value = format!("2={}", file.path());
    let o = run(
        "address",
        &fx,
        &[&fx.owners[0], &fx.owners[1]],
        &["--passphrase-file", &value, "--keys", &r1, CONSENT],
    );
    refused(
        &o,
        "seat 1: seed 2 and record 1 give different keys: a wrong record, a wrong seed or a wrong passphrase, so nothing is given out; check the seed words and its passphrase (a passphrase was given), or, if record 1 is not of this wallet, leave it out",
    );
}

#[test]
fn record_with_another_fingerprint_than_the_seed_refused() {
    let fx = Fx::new(OH).no_fingerprints();
    let r1 = with_fp(&fx.record(1), "deadbeef");
    let o = run(
        "address",
        &fx,
        &[&fx.owners[0], &fx.owners[1]],
        &["--keys", &r1, CONSENT],
    );
    refused(
        &o,
        "seat @1: seed 2 derives its key, but its master fingerprint is ",
    );
    has(&o, "not the deadbeef declared for it");
    has(&o, "give record 1 with master fingerprint ");
    // `00000000` stands for a missing fingerprint: nothing to compare.
    let r1 = with_fp(&fx.record(1), "00000000");
    let o = run(
        "address",
        &fx,
        &[&fx.owners[0], &fx.owners[1]],
        &["--keys", &r1, CONSENT],
    );
    code(&o, 0);
}

#[test]
fn record_compared_with_the_plate_that_fills_the_seat() {
    let fx = Fx::new(OH).no_fingerprints();
    let (p1, sc) = (fx.plate(1), fx.seat_check(1));
    let go = |record: &str| {
        run(
            "address",
            &fx,
            &[&fx.owners[0]],
            &["--keys", &p1, record, "--seat-check", &sc, CONSENT],
        )
    };
    code(&go(&fx.record(1)), 0);
    let mut foreign = fx.clone();
    foreign.owners[1] = other(1, "W");
    refused(
        &go(&foreign.record(1)),
        "seat 1: plate 1 and record 2 give different keys: a wrong plate or a wrong record, so nothing is given out; if record 2 is not of this wallet, leave it out",
    );
    refused(
        &go(&with_fp(&fx.record(1), "deadbeef")),
        "seat 1: plate 1 and record 2 give one key with different master fingerprints",
    );
}

#[test]
fn record_disproves_the_hot_child() {
    let mut fx = hot(&[]);
    fx.fingerprints = false;
    code(&hot_at(&fx, 0, &["--keys", &fx.record(2), CONSENT]), 0);
    let mut foreign = fx.clone();
    foreign.owners[2] = SeedSpec::child(0, "A13", 24, 1);
    let o = hot_at(&fx, 0, &["--keys", &foreign.record(2), CONSENT]);
    refused(
        &o,
        "seat 2: child 24/0 of seed 1 and record 1 give different keys",
    );
}

#[test]
fn record_of_another_key_beside_a_declared_fingerprint_refused() {
    let fx = Fx::new(OH);
    let mut foreign = fx.clone();
    foreign.owners[1] = other(1, "W");
    let o = run(
        "address",
        &fx,
        &[&fx.owners[0], &fx.owners[1]],
        &["--keys", &foreign.record(1)],
    );
    refused(&o, "seat 1: seed 2 and record 1 give different keys");
}

#[test]
fn record_on_a_shared_path_compared_with_every_seat_there() {
    let mut fx = Fx::new(OH).no_fingerprints();
    fx.shared_path = true;
    let seeds = [&fx.owners[0], &fx.owners[1]];
    let (r0, r1) = (fx.record(0), fx.record(1));
    let o = run("address", &fx, &seeds, &["--keys", &r1, &r0, CONSENT]);
    code(&o, 0);
    let wrong = other(1, "W");
    let o = run(
        "address",
        &fx,
        &[&fx.owners[0], &wrong],
        &["--keys", &r0, &r1, CONSENT],
    );
    refused(
        &o,
        "record 2 is the key of none of the seats @0, @1 at its path: a wrong record, a wrong seed or a wrong passphrase, so nothing is given out",
    );
}
