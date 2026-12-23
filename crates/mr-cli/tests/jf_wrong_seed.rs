//! Journeys fix log, item 1 (Critical; journeys J4 F1, J2 F1, J7 F8, J6
//! F1/F3): a wrong seed passed `verify` (and `member`, `address`, `export`)
//! when a plate or record also filled that seed's seat, byte-identical to
//! the right seed's run. Spec §5c precedence (a) ("a given seed of the
//! seat's letter must agree with the plate"), §5c "Checking the letters at
//! `create`" (a swapped seat map fails `verify --seeds … --keys …`), §7
//! `verify` ("It fails when a seed does not derive the plate's or record's
//! xpub"); errata E50.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words. A "wrong passphrase" is the seat owner's
//! entropy with a BIP-39 passphrase on the card and the seed given without
//! it (the read verbs take no passphrase).

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::{Cr, card_strings, line_starting, ok};
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
use std::process::Output;

const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// The hot owner-heir: seat 0 the hot child 24/0 of seed A (letter K),
/// seat 1 the heir B at a deadline; seed A fills no seat.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// A seed of letter B that is not seat 1's.
fn b2() -> SeedSpec {
    other(1, "jf-wrong")
}

/// A seed of letter D, which the card's seat map does not use.
fn d() -> SeedSpec {
    other(3, "jf-d")
}

fn fp(spec: &SeedSpec) -> String {
    spec.seed().unwrap().master_fingerprint().to_string()
}

fn multi(fingerprints: bool) -> Fx {
    let fx = Fx::new(MULTI);
    if fingerprints {
        fx
    } else {
        fx.no_fingerprints()
    }
}

/// `mr <verb> <card> --network testnet [--height --time] <rest>`.
fn run(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), &[]);
    a.extend(testnet());
    if verb != "verify" {
        a.extend(tip_args());
    }
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `rest`, then `--seeds <seeds> --keys <every seat's plate>`.
fn with_plates(fx: &Fx, seeds: &[&SeedSpec], rest: &[&str]) -> Vec<String> {
    let mut a: Vec<String> = rest.iter().map(|s| (*s).to_owned()).collect();
    if !seeds.is_empty() {
        a.extend(["--seeds".to_owned(), seeds_arg(seeds)]);
    }
    a.push("--keys".to_owned());
    a.extend((0..fx.owners.len() as u8).map(|i| fx.plate(i)));
    a
}

fn plated(verb: &str, fx: &Fx, seeds: &[&SeedSpec], rest: &[&str]) -> Output {
    let a = with_plates(fx, seeds, rest);
    let v: Vec<&str> = a.iter().map(String::as_str).collect();
    run(verb, fx, &v)
}

/// The `--seat-check` values of seats @0 and @2, which plates alone fill,
/// on a card without fingerprints (spec PR 50); none with fingerprints.
fn untied_checks(fx: &Fx, _fps: bool) -> Vec<String> {
    // Errata E57: on a card with fingerprints too (a fingerprint confirms
    // a seed, never a plate).
    [0u8, 2]
        .iter()
        .flat_map(|&i| ["--seat-check".to_owned(), format!("@{i}={}", fx.sc(i))])
        .collect()
}

const MEMBER: [&str; 4] = ["--epoch", "0", "--slot", "0"];
const ADDRESS: [&str; 6] = ["--epoch", "0", "--slot", "0", "--index", "0"];

/// Each verb that hands out keys, with its arguments.
fn hands_out() -> [(&'static str, &'static [&'static str]); 3] {
    [("verify", &[]), ("member", &MEMBER), ("address", &ADDRESS)]
}

/// The run-level refusal of errata E50 option A: seeds were given and none
/// fills or agrees with a seat.
const NO_SEED_CHECKED: &str = "no given seed fills a seat of this card or agrees with what fills it: a wrong seed, a wrong passphrase, or another card's seed? verify each card with the seeds of its own seats";

const DISAGREE_1_HEAD: &str = "seat 1: seed 1 and plate 2 give different keys: a wrong plate, a wrong seed or a wrong passphrase";

/// The refusal of a seed and a plate that disagree at seat 1: the spec's
/// text, and on a card with fingerprints the parenthesis that names the
/// seed's and the card's (journeys r8 R8-20).
#[track_caller]
fn disagrees(o: &std::process::Output, fps: bool) {
    has(o, &format!("mr: {DISAGREE_1_HEAD}"));
    has(o, "; drop one or fix it");
    if fps {
        has(o, "(seed 1 has fingerprint ");
        has(o, " for seat @1; plate 2 carries ");
    } else {
        lacks(o, "has fingerprint");
    }
}

#[test]
fn jf_verify_wrong_seed_same_letter_refused() {
    for fps in [true, false] {
        let fx = multi(fps);
        let o = plated("verify", &fx, &[&b2()], &[]);
        code(&o, 1);
        disagrees(&o, fps);
        lacks(&o, "verify: passed");
        // The co-signer's check (journey J4 F1): seat 1 from its device
        // record rather than its plate.
        let r1 = fx.record(1);
        let (p0, p2) = (fx.plate(0), fx.plate(2));
        let s = seeds_arg(&[&b2()]);
        let o = run("verify", &fx, &["--seeds", &s, "--keys", &p0, &p2, &r1]);
        code(&o, 1);
        has(&o, "seat 1: seed 1 and ");
        has(&o, " give different keys");
        // The creator's closing checklist and the extra-plate rehearsal
        // shape: every seed, one of them wrong, and every plate.
        let (a, c) = (fx.owners[0].clone(), fx.owners[2].clone());
        let o = plated("verify", &fx, &[&a, &b2(), &c], &[]);
        code(&o, 1);
        has(&o, "seat 1: seed 2 and plate 2 give different keys");
    }
}

#[test]
fn jf_verify_unrelated_seed_refused() {
    for fps in [true, false] {
        let fx = multi(fps);
        let o = plated("verify", &fx, &[&d()], &[]);
        code(&o, 1);
        has(
            &o,
            &format!(
                "warning: seed 1 (letter D, fp {}) fills no seat of this card: not checked here; verify it with its own card",
                fp(&d())
            ),
        );
        has(&o, &format!("mr: {NO_SEED_CHECKED}"));
        lacks(&o, "verify: passed");
    }
}

#[test]
fn jf_verify_wrong_passphrase_refused() {
    for fps in [true, false] {
        let mut fx = multi(fps);
        fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf-pass");
        // The seat's own words, without the passphrase the card was made
        // with: another master fingerprint and other keys.
        let o = plated("verify", &fx, &[&fx.owners[1].clone()], &[]);
        code(&o, 1);
        disagrees(&o, fps);
        // Every seed, as the closing checklist runs it.
        let all: Vec<SeedSpec> = fx.owners.clone();
        let refs: Vec<&SeedSpec> = all.iter().collect();
        let o = plated("verify", &fx, &refs, &[]);
        code(&o, 1);
        has(&o, "seat 1: seed 2 and plate 2 give different keys");
    }
}

#[test]
fn jf_verify_swapped_seat_map_refused() {
    for fps in [true, false] {
        let mut fx = multi(fps);
        fx.letters = Some(vec![1, 0, 2]);
        let all: Vec<SeedSpec> = fx.owners.clone();
        let refs: Vec<&SeedSpec> = all.iter().collect();
        let id = fx.card().set_id().to_hex();
        let o = plated("verify", &fx, &refs, &["--set-id", &id]);
        code(&o, 1);
        if fps {
            has(
                &o,
                "mr: card letter B for seat 0 is wrong: seed 1, letter A, has its fingerprint; re-engrave the card before any deposit",
            );
        } else {
            has(
                &o,
                "mr: seat 0: seed 2 and plate 1 give different keys: a wrong plate, a wrong seed or a wrong passphrase; drop one or fix it",
            );
        }
    }
}

#[test]
fn jf_verify_right_seed_agreement_line() {
    for fps in [true, false] {
        let fx = multi(fps);
        let o = plated("verify", &fx, &[&fx.owners[1].clone()], &[]);
        code(&o, 0);
        has(&o, "\nseed 1 → seat @1 (agrees with plate 2), sc:");
        if fps {
            has(&o, "verify: passed");
        } else {
            // Seats @0 and @2 are filled by plates nothing on the card ties
            // to this wallet (errata E56 R6-1; spec PR 50's closing line).
            has(&o, "verify: passed, but seats @0, @2 are only filled");
        }
        // Against a device record.
        let s = seeds_arg(&[&fx.owners[1]]);
        let (p0, p2, r1) = (fx.plate(0), fx.plate(2), fx.record(1));
        let o = run("verify", &fx, &["--seeds", &s, "--keys", &p0, &p2, &r1]);
        code(&o, 0);
        has(&o, "\nseed 1 → seat @1 (agrees with record 3), sc:");
    }
    // A seat a seed fills: confirmed by the card's fingerprints.
    let fx = multi(true);
    let all: Vec<SeedSpec> = fx.owners.clone();
    let refs: Vec<&SeedSpec> = all.iter().collect();
    let s = seeds_arg(&refs);
    let o = run("verify", &fx, &["--seeds", &s]);
    code(&o, 0);
    for i in 0..3 {
        has(&o, &format!("\nseed {} → seat @{i}, sc:", i + 1));
    }
}

/// The hot owner-heir card: seat 0 is the hot child 24/0 of seed A13
/// (letter K), seat 1 the heir B.
fn hot() -> Fx {
    let mut fx = Fx::new(OH);
    fx.owners[0] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    fx
}

#[test]
fn jf_verify_warnings_before_error() {
    let fx = hot();
    // The right parent fills the hot seat through its child.
    let parent = SeedSpec::tag(0, "A13");
    let s = seeds_arg(&[&parent, &fx.owners[1]]);
    let o = run("verify", &fx, &["--seeds", &s]);
    code(&o, 0);
    has(&o, "\nseed 1 → seat @0 (its child 24/0), sc:");
    // Another seed of letter A (as a wrong passphrase gives): its child is
    // not the card's, which seating warns of; the warning is printed, and
    // before the refusal.
    let wrong = other(0, "jf-wrong-parent");
    let s = seeds_arg(&[&wrong, &fx.owners[1]]);
    for (verb, rest) in hands_out() {
        let mut a: Vec<&str> = rest.to_vec();
        a.extend(["--seeds", &s]);
        let o = run(verb, &fx, &a);
        code(&o, 1);
        let lines: Vec<String> = err(&o).lines().map(str::to_owned).collect();
        let warn = lines
            .iter()
            .position(|l| {
                l.starts_with("warning: seed 1 has letter A but its child 24/0 has letter ")
                    && l.contains(
                        ", not K: seed 1 is not this card's parent, or its passphrase is wrong",
                    )
            })
            .unwrap_or_else(|| panic!("{verb}: no child warning in:\n{}", err(&o)));
        let refusal = lines
            .iter()
            .position(|l| {
                l == &format!(
                    "mr: seed 1 (letter A, fp {}) has the hot entry's parent letter, but its child 24/0 gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; check the seed words and its passphrase (no passphrase was given), or give the hot child's own words in its place; for a card minted from another child's record, or when the child's words are refused too, run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again",
                    fp(&wrong)
                )
            })
            .unwrap_or_else(|| panic!("{verb}: no refusal in:\n{}", err(&o)));
        assert!(warn < refusal, "{verb}:\n{}", err(&o));
    }
}

#[test]
fn jf_verify_bundle_named_seed_not_refused() {
    let mut fx = multi(true);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 3,
            child: None,
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    let o = plated("verify", &fx, &[&d()], &[]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: seed 1 (letter D, fp {}) fills no seat: the bundle list names letter D; no seat of this card checks this seed",
            fp(&d())
        ),
    );
    // A seed of a letter neither the seat map nor the bundle list names.
    let e = other(4, "jf-e");
    let o = plated("verify", &fx, &[&e], &[]);
    code(&o, 1);
    has(&o, &format!("mr: {NO_SEED_CHECKED}"));
}

#[test]
fn jf_member_wrong_seed_refused() {
    for fps in [true, false] {
        let mut fx = multi(fps);
        let o = plated("member", &fx, &[&b2()], &MEMBER);
        code(&o, 1);
        disagrees(&o, fps);
        let o = plated("member", &fx, &[&d()], &MEMBER);
        code(&o, 1);
        has(&o, &format!("mr: {NO_SEED_CHECKED}"));
        // Spec PR 50, errata E57: the seats plates alone fill are untied
        // and need their `--seat-check` values.
        let checks = untied_checks(&fx, fps);
        let mut rest: Vec<&str> = MEMBER.to_vec();
        rest.extend(checks.iter().map(String::as_str));
        let o = plated("member", &fx, &[&fx.owners[1].clone()], &rest);
        code(&o, 0);
        fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf-pass");
        let o = plated("member", &fx, &[&other(1, TAG)], &MEMBER);
        code(&o, 1);
        disagrees(&o, fps);
    }
}

#[test]
fn jf_address_wrong_seed_refused() {
    for fps in [true, false] {
        let mut fx = multi(fps);
        let o = plated("address", &fx, &[&b2()], &ADDRESS);
        code(&o, 1);
        disagrees(&o, fps);
        lacks(&o, "address (receive");
        let o = plated("address", &fx, &[&d()], &ADDRESS);
        code(&o, 1);
        has(&o, &format!("mr: {NO_SEED_CHECKED}"));
        // Spec PR 50, errata E57: the seats plates alone fill are untied
        // and need their `--seat-check` values.
        let checks = untied_checks(&fx, fps);
        let mut rest: Vec<&str> = ADDRESS.to_vec();
        rest.extend(checks.iter().map(String::as_str));
        let o = plated("address", &fx, &[&fx.owners[1].clone()], &rest);
        code(&o, 0);
        fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf-pass");
        let o = plated("address", &fx, &[&other(1, TAG)], &ADDRESS);
        code(&o, 1);
        disagrees(&o, fps);
    }
}

#[test]
fn jf_export_wrong_seed_warns() {
    for fps in [true, false] {
        let fx = multi(fps);
        let o = plated("export", &fx, &[&b2()], &["--accept-unconfirmed-seeds"]);
        code(&o, 0);
        has(
            &o,
            "warning: seat 1: seed 1 and plate 2 give different keys: the plate fills the seat",
        );
        // Without fingerprints seed 1 is also tried at seat 1 as a stray
        // fill that nothing checks (spec section 18 item 6).
        assert_eq!(all(&o).contains(W6), !fps, "{}", all(&o));
        // The right seed: no such warning.
        let o = plated("export", &fx, &[&fx.owners[1].clone()], &[]);
        code(&o, 0);
        lacks(&o, "give different keys");
        lacks(&o, "derives no seat's key");
    }
    // A second seed of a seat's letter, beside the seed that fills the seat:
    // it fills nothing, said loudly; `export` goes on.
    let fx = multi(true);
    let s = seeds_arg(&[&fx.owners[1], &b2()]);
    let (p0, p2) = (fx.plate(0), fx.plate(2));
    let o = run("export", &fx, &["--seeds", &s, "--keys", &p0, &p2]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: seed 2 (letter B, fp {}) derives no seat's key: a wrong seed or a wrong passphrase?\n",
            fp(&b2())
        ),
    );
}

#[test]
fn jf_forspend_wrong_seed_warns() {
    let mut rest: Vec<&str> = MEMBER.to_vec();
    rest.push("--for-spend");
    for fps in [true, false] {
        let fx = multi(fps);
        let o = plated("member", &fx, &[&b2()], &rest);
        code(&o, 0);
        has(
            &o,
            "warning: seat 1: seed 1 and plate 2 give different keys: the plate fills the seat",
        );
        let o = plated("member", &fx, &[&d()], &rest);
        code(&o, 0);
        has(
            &o,
            &format!(
                "warning: seed 1 (letter D, fp {}) fills no seat of this card: not checked here; verify it with its own card",
                fp(&d())
            ),
        );
    }
}

#[test]
fn jf_create_seat_map_seed_fills_no_seat_refused() {
    // Seat @0's record is seed A's with a passphrase; seed A is given
    // without it, under `--seat-map` (journey J7 F8).
    let mut c = Cr::new(MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf-pass");
    let plain = SeedSpec::tag(0, "m13a");
    let o = c.clone().with(&["--seeds", &seeds_arg(&[&plain])]).run();
    code(&o, 1);
    has(
        &o,
        &format!(
            "seed 1 (letter A, fp {}) derives no seat's key: a wrong seed or a wrong passphrase? drop it or fix it",
            fp(&plain)
        ),
    );
    // With its passphrase it fills seat @0.
    let o = c
        .with(&["--seeds", &seeds_arg(&[&plain]), "--passphrase", "1=-"])
        .run_in("jf-pass\njf-pass\n");
    ok(&o);
}

#[test]
fn jf_create_letter_reuse_hot_parent_no_passphrase() {
    // The cold card: seed A with a passphrase at seat @0, on round 1.
    let mut cold = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf-pass");
    cold.rounds.insert(0, 1);
    cold.rounds.insert(1, 1);
    let o = cold.run();
    ok(&o);
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let sibling = card_strings(&o).join(" ");
    // The hot card: seed A, the hot child's parent, fills no seat, given
    // without the passphrase.
    let mut hot = Cr::preset("owner-heir")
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
    hot.sibling = vec!["--sibling".into(), sibling];
    let o = hot.run_in("Alice's phone\n");
    ok(&o);
    has(
        &o,
        &format!(
            "warning: seed 1 has letter A, as set {id}'s seat @0, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter A; choose another letter unless the old seed's plates are gone"
        ),
    );
    has(
        &o,
        "seed 1 fills no seat of this card: if it is that seat's seed, its passphrase is missing or wrong (give `--passphrase 1=-`)",
    );
}

/// Errata E50 option A (review I3, probe P4): the creator's closing
/// checklist given every seed of the set, one of them a sibling card's
/// (letter D, which no seat of this card uses): not refused; warned of,
/// naming only public values; the seeds of this card's seats are checked.
#[test]
fn jf_verify_other_card_seed_warns() {
    for fps in [true, false] {
        let fx = multi(fps);
        let mut all: Vec<SeedSpec> = fx.owners.clone();
        all.push(d());
        let refs: Vec<&SeedSpec> = all.iter().collect();
        for (verb, rest) in hands_out() {
            let o = plated(verb, &fx, &refs, rest);
            code(&o, 0);
            has(
                &o,
                &format!(
                    "warning: seed 4 (letter D, fp {}) fills no seat of this card: not checked here; verify it with its own card",
                    fp(&d())
                ),
            );
        }
        let o = plated("verify", &fx, &refs, &[]);
        has(&o, "seed 2 → seat @1 (agrees with plate 2)");
        has(&o, "verify: passed");
    }
}

/// Review I1 (probe Q1): the hot owner-heir card whose bundle list also
/// names the parent's letter by a letter entry (`A:84:0`). A seed of
/// letter A whose child is not the hot seat's is a wrong parent: refused by
/// `verify`, `member` and `address` beside the hot seat's plate or device
/// record, warned of by `member --for-spend`.
#[test]
fn jf_verify_hot_parent_named_letter_refused() {
    let mut fx = hot();
    fx.bundle.as_mut().unwrap().insert(
        0,
        BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: 0,
                child: None,
            },
            purpose: Purpose::Bip84,
            account: 0,
        },
    );
    let wrong = other(0, "jf-wrong-parent");
    let s = seeds_arg(&[&wrong, &fx.owners[1]]);
    let f = fp(&wrong);
    let refusal = format!(
        "seed 1 (letter A, fp {f}) has the hot entry's parent letter, but its child 24/0 gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; check the seed words and its passphrase (no passphrase was given), or give the hot child's own words in its place; for a card minted from another child's record, or when the child's words are refused too, run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again"
    );
    // One diagnosis of the wrong parent, the one that names the child's
    // letter (errata E52 R2-48).
    let warning = "seed 1 has letter A but its child 24/0 has letter ";
    for key in [fx.plate(0), fx.record(0)] {
        for (verb, rest) in hands_out() {
            let mut a: Vec<&str> = rest.to_vec();
            a.extend(["--seeds", &s, "--keys", &key]);
            let o = run(verb, &fx, &a);
            code(&o, 1);
            has(&o, &format!("mr: {refusal}\n"));
            lacks(&o, "verify: passed");
        }
    }
    let mut a: Vec<&str> = MEMBER.to_vec();
    let p0 = fx.plate(0);
    a.extend(["--for-spend", "--seeds", &s, "--keys", &p0]);
    let o = run("member", &fx, &a);
    code(&o, 0);
    has(&o, &format!("warning: {warning}"));
    lacks(&o, "gives no seat's key");
    // The right parent passes.
    let parent = SeedSpec::tag(0, "A13");
    let s = seeds_arg(&[&parent, &fx.owners[1]]);
    let o = run("verify", &fx, &["--seeds", &s, "--keys", &p0]);
    code(&o, 0);
}

/// Review I2 (probe P1): a fully keyed card whose seat map swaps two
/// letters, every seed given: `verify` fails with (e)'s text.
#[test]
fn jf_verify_keyed_swapped_seat_map_refused() {
    let mut fx = Fx::new(MULTI).keyed(&[0, 1, 2]);
    fx.letters = Some(vec![1, 0, 2]);
    let all: Vec<SeedSpec> = fx.owners.clone();
    let refs: Vec<&SeedSpec> = all.iter().collect();
    let s = seeds_arg(&refs);
    let id = fx.card().set_id().to_hex();
    let o = run("verify", &fx, &["--set-id", &id, "--seeds", &s]);
    code(&o, 1);
    has(
        &o,
        "mr: card letter B for seat 0 is wrong: seed 1, letter A, has its fingerprint; re-engrave the card before any deposit",
    );
    lacks(&o, "verify: passed");
}

/// Review M1 (probe Q3): `create` given a seed that fills no seat, whose
/// letter no seat takes and that no bundle entry or role names, is
/// refused, not passed in silence; named by `--bundle-account` it mints.
#[test]
fn jf_create_unnamed_seed_refused() {
    let c = Cr::new(MULTI);
    let mut all: Vec<SeedSpec> = c.owners.clone();
    all.push(d());
    let refs: Vec<&SeedSpec> = all.iter().collect();
    let s = seeds_arg(&refs);
    let o = c.clone().with(&["--seeds", &s]).run();
    code(&o, 1);
    has(
        &o,
        &format!(
            "seed 4 (letter D, fp {}) fills no seat of this card, and no bundle entry or role names letter D: a wrong seed, a wrong passphrase, or another card's seed? drop it, or name it with `--bundle-account`",
            fp(&d())
        ),
    );
    lacks(&o, "card:");
    let o = c.with(&["--seeds", &s, "--bundle-account", "D:84:0"]).run();
    ok(&o);
}

/// Review r2 m1 (probes P4x, H2): a sibling card's seed that shares one of
/// this card's letters looks exactly like a wrong seed of that letter, so
/// `verify`, `member` and `address` still refuse it (fail closed), but the
/// text names that cause too and the remedy, verifying each card with the
/// seeds of its own seats. `export` keeps its warning.
#[test]
fn jf_verify_sibling_same_letter_seed_text() {
    // P4x: every seed of this card, and a sibling card's seed of letter B.
    let fx = multi(true);
    let mut all: Vec<SeedSpec> = fx.owners.clone();
    all.push(b2());
    let refs: Vec<&SeedSpec> = all.iter().collect();
    let f = fp(&b2());
    for (verb, rest) in hands_out() {
        let o = plated(verb, &fx, &refs, rest);
        code(&o, 1);
        has(
            &o,
            &format!(
                "mr: seed 4 (letter B, fp {f}) derives no seat's key: a wrong seed, a wrong passphrase, or another card's seed of letter B? drop it or fix it, and verify each card with the seeds of its own seats; check the seed words and its passphrase (no passphrase was given), or give its seat's mk1 plate with `--keys`\n"
            ),
        );
    }
    let o = plated("export", &fx, &refs, &[]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: seed 4 (letter B, fp {f}) derives no seat's key: a wrong seed or a wrong passphrase?\n"
        ),
    );
    // H2: the hot owner-heir card, the right parent, the heir, and a
    // sibling card's seed of the parent's letter A (spec §5c L6239: "the
    // heir may hold another seed of that letter, for another card").
    let fx = hot();
    let sibling = other(0, "jf-sibling-a");
    let parent = SeedSpec::tag(0, "A13");
    let s = seeds_arg(&[&parent, &fx.owners[1], &sibling]);
    for (verb, rest) in hands_out() {
        let mut a: Vec<&str> = rest.to_vec();
        a.extend(["--seeds", &s]);
        let o = run(verb, &fx, &a);
        code(&o, 1);
        has(
            &o,
            &format!(
                "mr: seed 3 (letter A, fp {}) has the hot entry's parent letter, but its child 24/0 gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; check the seed words and its passphrase (no passphrase was given), or give the hot child's own words in its place; for a card minted from another child's record, or when the child's words are refused too, run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again\n",
                fp(&sibling)
            ),
        );
    }
}

/// Review r2 n1 (probe C6): `create` refuses a seed nothing names before it
/// asks any question on stdin (here the hot device's name).
#[test]
fn jf_create_unnamed_seed_refused_before_questions() {
    let hot = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0);
    let all = [hot.owners[0].clone(), hot.owners[1].clone(), d()];
    let refs: Vec<&SeedSpec> = all.iter().collect();
    let s = seeds_arg(&refs);
    let hot = hot.with(&[
        "--seeds",
        &s,
        "--hot",
        "@0",
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
    ]);
    let refusal = format!(
        "seed 3 (letter D, fp {}) fills no seat of this card, and no bundle entry or role names letter D: a wrong seed, a wrong passphrase, or another card's seed? drop it, or name it with `--bundle-account`",
        fp(&d())
    );
    for stdin in ["", "Alice's phone\n"] {
        let o = hot.run_in(stdin);
        code(&o, 1);
        has(&o, &refusal);
        lacks(&o, "name of the device");
        lacks(&o, "card:");
    }
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
