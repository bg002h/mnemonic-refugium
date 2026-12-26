//! M11 rows for `mr member` (spec §7 `member`; §6 hand-out guardrails; §7a
//! spend recipe, destination rule and migrate-on-spend; §4 md1 and policy
//! forms).
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use mr_codec::{Network, render};
use std::process::Output;

/// The owner-heir template with a height axis anchored by its `after()`.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// A wait template, no epoch axis.
const OLDER: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// Three paths: an owner, a waiting heir and a deadline heir.
const THREE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
/// A 2-of-3.
const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// The Liana owner-heir `tr()` template.
const LIANA: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";

/// A mainnet tip consistent with this release's anchor (block 840,000 at
/// 1,713,571,767, extrapolated at 600 s a block).
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

fn net(fx: &Fx) -> String {
    fx.network.to_string()
}

/// `mr member <card> --network <fx's> --height --time <TIP> <rest>`.
fn member(fx: &Fx, rest: &[&str]) -> Output {
    let (h, t) = if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    };
    let mut a = args("member", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        net(fx),
        "--height".to_owned(),
        h.to_string(),
        "--time".to_owned(),
        t.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `--seeds` of the owners at `seats`.
fn seeds(fx: &Fx, seats: &[usize]) -> String {
    let specs: Vec<&SeedSpec> = seats.iter().map(|&i| &fx.owners[i]).collect();
    seeds_arg(&specs)
}

/// member (e, s) with the default owners' seeds of every seat.
fn member_es(fx: &Fx, e: u64, s: usize, rest: &[&str]) -> Output {
    let all: Vec<usize> = (0..fx.owners.len()).collect();
    let sd = seeds(fx, &all);
    let es = e.to_string();
    let ss = s.to_string();
    let mut a: Vec<&str> = vec!["--epoch", &es, "--slot", &ss, "--seeds", &sd];
    a.extend_from_slice(rest);
    member(fx, &a)
}

/// The owner-heir card with rows.
fn oh(rows: &[&str]) -> Fx {
    Fx::new(OH).rows(rows)
}

/// A card whose hot seat (seat @3, letter K) is the child 24/0 of seed A.
fn hot_fx() -> Fx {
    let mut fx = Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))");
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[3] = SeedSpec::child(0, "A13", 24, 0);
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

/// The hot card's seeds: A (the child's parent), B and C.
fn hot_seeds(fx: &Fx) -> String {
    seeds(fx, &[0, 1, 2])
}

/// A plate's chunk-set id as md prints it (five lowercase hex digits), from
/// its first string's mk1 header.
fn chunk_set_id(plate: &str) -> String {
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    let first = plate.split_whitespace().next().expect("a string");
    let d = decode_string(first).expect("mk1 string");
    match StringLayerHeader::from_5bit_symbols(d.data())
        .expect("header")
        .0
    {
        StringLayerHeader::Chunked { chunk_set_id, .. } => format!("{chunk_set_id:05x}"),
        h => panic!("a single-string plate: {h:?}"),
    }
}

/// The xpub text of a key-information string (after its origin).
fn xpub_text(key_info: &str) -> &str {
    key_info.rsplit(']').next().expect("xpub")
}

/// The fixture of a `seat_policy` vector's case.
fn policy_vector_fx(name: &str) -> (Fx, serde_json::Value) {
    let v = vector(name);
    let c = &v["case"]["seating"];
    let mut fx = Fx::new(c["template"].as_str().unwrap());
    fx.owners = c["owners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| SeedSpec(o.as_str().unwrap().to_owned()))
        .collect();
    fx.fingerprints = c["fingerprints"].as_bool().unwrap();
    fx.keyed = c["keyed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_u64().unwrap() as u8)
        .collect();
    fx.network = match c["network"].as_str() {
        Some(n) => n.parse().unwrap(),
        None => Network::Testnet,
    };
    let rows: Vec<String> = v["case"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_owned())
        .collect();
    fx.rows = rows;
    (fx, v)
}

/// The vector case's `--seeds`.
fn vector_seeds(v: &serde_json::Value) -> String {
    let specs: Vec<SeedSpec> = v["case"]["seating"]["seeds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| SeedSpec(o.as_str().unwrap().to_owned()))
        .collect();
    seeds_arg(&specs.iter().collect::<Vec<_>>())
}

// ---- §4: md1 and bindings ---------------------------------------------------

#[test]
fn m11_member_md1_liana_non00_refused() {
    let fx = Fx::new(LIANA).rows(&["keep shift:+1"]);
    let o = member_es(&fx, 0, 1, &["--as", "md1"]);
    code(&o, 2);
    has(
        &o,
        "md1 carries the UNSPENDABLE(liana) internal key only at <0;1>",
    );
    // (0, 0) has one; descriptors and policies work for every member.
    code(&member_es(&fx, 0, 0, &["--as", "md1"]), 0);
    code(&member_es(&fx, 0, 1, &["--as", "descriptor"]), 0);
    code(&member_es(&fx, 0, 1, &["--as", "policy"]), 0);
}

#[test]
fn m11_member_forspend_needs_bindings() {
    // Every seat at one shared origin, a card with fingerprints, and plates
    // that carry none: the recovery verbs do not trust canonical order, so
    // `member --for-spend` needs `@i=` bindings for the undecided seats.
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    let plates: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let p: Vec<&str> = plates.iter().map(String::as_str).collect();
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--keys",
            p[0],
            p[1],
            p[2],
        ],
    );
    code(&o, 2);
    has(&o, "needs an explicit `@i=` binding");
    let b: Vec<String> = (0..3).map(|i| format!("@{i}={}", p[i])).collect();
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--keys",
            &b[0],
            &b[1],
            &b[2],
        ],
    );
    code(&o, 0);
    let j: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON on stdout");
    assert_eq!(j.as_array().unwrap().len(), 2);
}

#[test]
fn m11_member_md1_00_equals_pplus() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--as", "md1"]);
    code(&o, 0);
    let want = fx.card().md1_00().unwrap().strings;
    let got: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.trim().starts_with("md1") && !l.trim().contains(' '))
        .map(|l| l.trim().to_owned())
        .collect();
    assert_eq!(got, want, "{}", all(&o));
}

#[test]
fn m11_member_print_md_seat_directives() {
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "md1",
            "--keys",
            &p0,
            &p1,
            "--seat-check",
            &fx.seat_check(0),
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    has(&o, &format!("--seat '@0={}'", chunk_set_id(&p0)));
    has(&o, &format!("--seat '@1={}'", chunk_set_id(&p1)));
}

// ---- §5c: seating -----------------------------------------------------------

#[test]
fn m11_member_vec_a0_keyed_card() {
    // Spec §5c: `member` refuses A′,B,C on the card with fingerprints (A′
    // lacks seat 0's fingerprint); `member --for-spend --seeds A,B` passes
    // on the card and on its signet twin. Errata E45 (1): seat 2 (letter C)
    // has no key on this card, so the run adds C's plate.
    for network in [Network::Testnet, Network::Signet] {
        let fx = Fx::new(MULTI).keyed(&[0]).network(network);
        let a_prime = other(0, "a-prime");
        let s = seeds_arg(&[&a_prime, &fx.owners[1], &fx.owners[2]]);
        let o = member(&fx, &["--epoch", "0", "--slot", "0", "--seeds", &s]);
        code(&o, 1);
        let c = fx.plate(2);
        let o = member(
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--seeds",
                &seeds(&fx, &[0, 1]),
                "--keys",
                &c,
            ],
        );
        code(&o, 0);
    }
}

#[test]
fn m11_member_print_accept_unconfirmed() {
    let fx = Fx::new(OH).no_fingerprints();
    let s = seeds(&fx, &[0, 1]);
    let o = member(&fx, &["--epoch", "0", "--slot", "0", "--seeds", &s]);
    code(&o, 8);
    has(&o, "--accept-unconfirmed-seeds");
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &s,
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(
        &o,
        "nothing on this card checks these seeds: a wrong passphrase gives a valid address you cannot spend from",
    );
}

#[test]
fn m11_member_all_seats_supplied() {
    // Every seat supplied: seed A alone leaves seat 1 missing.
    let fx = Fx::new(OH);
    let o = member(
        &fx,
        &["--epoch", "0", "--slot", "0", "--seeds", &seeds(&fx, &[0])],
    );
    code(&o, 2);
    has(&o, "seat @1, letter B: no seed and no plate given");
    // A plate supplies seat 1.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &seeds(&fx, &[0]),
            "--keys",
            &fx.plate(1),
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    // Without fingerprints a seed's seat is confirmed by a device record.
    let nf = Fx::new(OH).no_fingerprints();
    let o = member(
        &nf,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &seeds(&nf, &[0, 1]),
            "--keys",
            &nf.record(0),
            &nf.record(1),
        ],
    );
    code(&o, 0);
    has(&o, "seat @0: confirmed by record 1");
}

#[test]
fn m11_member_a0_keyed_seat() {
    // A seat the card keys is filled from the card; a plate for it must
    // carry the same key.
    let fx = Fx::new(OH).keyed(&[0]);
    let wrong = fx.plate_of(0, &other(0, "a-prime"), true, None);
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &seeds(&fx, &[1]),
            "--keys",
            &wrong,
        ],
    );
    code(&o, 1);
    has(
        &o,
        "seat 0: the card carries its xpub and plate 1 derives another",
    );
    // With --for-spend the plate is set aside, the card's key kept.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--seeds",
            &seeds(&fx, &[1]),
            "--keys",
            &wrong,
        ],
    );
    code(&o, 0);
    has(&o, "set aside");
    // On the card with fingerprints, a seed of its letter lacking its
    // fingerprint is refused (§5c (a0)).
    let s = seeds_arg(&[&other(0, "a-prime"), &fx.owners[1]]);
    code(
        &member(&fx, &["--epoch", "0", "--slot", "0", "--seeds", &s]),
        1,
    );
    // The card alone fills seat 0.
    let o = member(
        &fx,
        &["--epoch", "0", "--slot", "0", "--seeds", &seeds(&fx, &[1])],
    );
    code(&o, 0);
    has(&o, "seat @0: confirmed by the Pubkeys TLV");
}

// ---- §6: hand-out guardrails -------------------------------------------------

fn consented(consent: bool, rows: &[&str], template: &str) -> Fx {
    let mut fx = Fx::new(template).rows(rows);
    fx.own_wallet = Some(vec![OwnMark::Marked {
        open_consent: consent,
    }]);
    fx
}

#[test]
fn m11_member_ownwallet_consent_skip() {
    // A marked row whose open-consent bit is set skips the open test.
    let fx = consented(true, &["keep open"], OH);
    code(&member_es(&fx, 0, 1, &[]), 0);
    // Without the bit it is tested like any row.
    let fx = consented(false, &["keep open"], OH);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 8);
    has(&o, "--open-slot");
    code(&member_es(&fx, 0, 1, &["--open-slot"]), 0);
}

#[test]
fn m11_member_ownwallet_stderr_paths() {
    let fx = consented(true, &["keep open"], OH);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains("slot 1 (own wallet, open consented)") && e.contains("@1"),
        "{e}"
    );
}

#[test]
fn m11_member_ownwallet_reorder_warn() {
    // shift:-4 moves the deadline heir's path before the waiting heir's at
    // the tip: a marked row only warns.
    let fx = consented(true, &["keep keep shift:-4"], THREE);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 0);
    has(
        &o,
        "slot 1 is its own wallet: the mark consents to the new order, so this only warns",
    );
}

#[test]
fn m11_member_print_deposit_before() {
    // shift:-3: the order holds at the tip and inverts for a later deposit.
    // Spec PR 32 (owner 2026-10-04 "Refuse at hand-out"): refused without
    // `--reorder-slot`, "the order of paths inverts for a deposit after
    // <date>: give `--reorder-slot` to hand it out"; with it, "deposit
    // before <date> or the order inverts".
    let fx = Fx::new(THREE).rows(&["keep keep shift:-3"]);
    let o = member_es(&fx, 0, 1, &["--open-slot"]);
    code(&o, 8);
    has(&o, "the order of paths inverts for a deposit after ");
    has(&o, ": give `--reorder-slot` to hand it out");
    has(&o, "override: --reorder-slot");
    lacks(&o, "or the order inverts");
    let o = member_es(&fx, 0, 1, &["--open-slot", "--reorder-slot"]);
    code(&o, 0);
    has(&o, "or the order inverts");
    has(&o, "deposit before ");
}

#[test]
fn m11_member_print_slot0_whole_template() {
    let fx = consented(false, &["keep shift:+1"], OH);
    let o = member_es(&fx, 0, 0, &[]);
    code(&o, 0);
    has(
        &o,
        "slot 0 is the whole template: every path of every wallet on this card",
    );
    // Not on a card without marked rows.
    let o = member_es(&oh(&["keep shift:+1"]), 0, 0, &[]);
    lacks(&o, "slot 0 is the whole template");
}

#[test]
fn m11_member_open_refused() {
    let fx = oh(&["keep open"]);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 8);
    has(&o, "slot 1, epoch 0: open");
    has(&o, "override: --open-slot");
    code(&member_es(&fx, 0, 1, &["--open-slot"]), 0);
}

#[test]
fn m11_member_clamped_refused() {
    // shift:-24 clamps the heir's after() at its minimum.
    let fx = oh(&["keep shift:-24"]);
    let o = member_es(&fx, 0, 1, &["--open-slot", "--accept-deadline"]);
    code(&o, 8);
    has(&o, "override: --accept-clamped");
    let o = member_es(
        &fx,
        0,
        1,
        &["--open-slot", "--accept-deadline", "--accept-clamped"],
    );
    code(&o, 0);
    has(&o, "spendable immediately by @1");
}

#[test]
fn m11_member_reorder_retest() {
    let fx = Fx::new(THREE).rows(&["keep keep shift:-4"]);
    let o = member_es(&fx, 0, 1, &["--open-slot"]);
    code(&o, 8);
    has(&o, "override: --reorder-slot");
    code(&member_es(&fx, 0, 1, &["--open-slot", "--reorder-slot"]), 0);
}

#[test]
fn m11_member_lockup_retest() {
    // add-wait on the owner's path: no path spends without a lock.
    let fx = oh(&["add-wait:144 keep"]);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 8);
    has(&o, "override: --lockup-slot");
    let o = member_es(&fx, 0, 1, &["--lockup-slot"]);
    code(&o, 0);
    has(&o, "path is estimated to open between ");
    has(&o, "or the window closes");
    // A lead longer than the window: refused without --lockup-no-window.
    let o = member_es(
        &fx,
        0,
        1,
        &["--lockup-slot", "--accept-deadline", "--min-lead", "2000"],
    );
    code(&o, 8);
    has(&o, "override: --lockup-no-window");
    code(
        &member_es(
            &fx,
            0,
            1,
            &[
                "--lockup-slot",
                "--accept-deadline",
                "--min-lead",
                "2000",
                "--lockup-no-window",
            ],
        ),
        0,
    );
}

#[test]
fn m11_member_print_path_opens() {
    let o = member_es(&oh(&["keep shift:+1"]), 0, 1, &[]);
    code(&o, 0);
    has(&o, "@1 path is estimated to open between ");
    has(
        &o,
        "(block 1,312,560, 312,560 blocks (1,953 to 2,388 days))",
    );
}

#[test]
fn m11_member_requires_tip() {
    let fx = Fx::new(OH);
    let mut a = args("member", &fx.strings(), &[]);
    a.extend(testnet());
    let sd = seeds(&fx, &[0, 1]);
    a.extend(
        ["--epoch", "0", "--slot", "0", "--seeds", &sd]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    code(&mr(&a), 64);
    let mut h = a.clone();
    h.extend(["--height".to_owned(), "1000000".to_owned()]);
    code(&mr(&h), 64);
    let mut t = a.clone();
    t.extend(["--time".to_owned(), "1900000000".to_owned()]);
    code(&mr(&t), 64);
}

#[test]
fn m11_member_forspend_skips() {
    // A lock-up with a lead past its deadline: without --for-spend refused
    // twice over; with it, run, printing what each would have refused.
    let fx = oh(&["add-wait:144 keep"]);
    let o = member_es(&fx, 0, 1, &["--for-spend", "--min-lead", "2000"]);
    code(&o, 0);
    let e = err(&o);
    assert!(e.contains("--for-spend skips the lock-up guardrail"), "{e}");
    assert!(
        e.contains("--for-spend skips the deadline guardrail"),
        "{e}"
    );
    assert!(e.contains("not for receiving"), "{e}");
    // An open slot still needs --open-slot.
    let fx = oh(&["keep open"]);
    code(&member_es(&fx, 0, 1, &["--for-spend"]), 8);
    code(&member_es(&fx, 0, 1, &["--for-spend", "--open-slot"]), 0);
}

#[test]
fn m11_member_forspend_json() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    let j: serde_json::Value = serde_json::from_str(&out(&o)).expect("only JSON on stdout");
    let a = j.as_array().expect("an array");
    assert_eq!(a.len(), 2);
    // The member of the same card with every seat keyed from its owner.
    let card = fx.clone().fully_keyed().card();
    let ev = card.evaluator();
    let m = ev.member(0, 0).unwrap();
    // In `h` form, as `export` prints it (errata E51 "fix-list Minors and
    // Nits").
    let want = render::render_member(card.descriptor(), &m, Network::Testnet)
        .unwrap()
        .split_chain()
        .map(|d| mr_codec::export::h_form(&d));
    for (i, d) in a.iter().enumerate() {
        assert_eq!(d["active"], serde_json::json!(false));
        assert_eq!(d["timestamp"], serde_json::json!(0));
        assert_eq!(d["internal"], serde_json::json!(i == 1));
        assert_eq!(d["desc"].as_str().unwrap(), want[i]);
    }
}

#[test]
fn m11_member_forspend_md1_refused() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--for-spend", "--as", "md1"]);
    code(&o, 64);
    has(&o, "`--for-spend` refuses `--as md1`");
}

#[test]
fn m11_member_beyond_horizon_print() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 20, 0, &[]);
    code(&o, 8);
    has(&o, "override: --beyond-horizon");
    let o = member_es(&fx, 20, 0, &["--beyond-horizon"]);
    code(&o, 0);
    has(
        &o,
        "an heir's default scan will not find this; tell them to use `--horizon` or `--exhaustive`",
    );
}

#[test]
fn m11_member_min_deposit_override_print() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--min-deposit", "500000"]);
    code(&o, 0);
    has(
        &o,
        "minimum sensible deposit 500,000 sat (set by `--min-deposit`; the reference is ",
    );
}

#[test]
fn m11_member_print_unlocked_here() {
    let fx = oh(&["add-wait:144 keep"]);
    let o = member_es(&fx, 0, 0, &[]);
    code(&o, 0);
    has(&o, "unlocked here: @0; locked at slot 1");
    // Not at a slot other than 0.
    let o = member_es(&fx, 0, 1, &["--lockup-slot"]);
    lacks(&o, "unlocked here:");
}

// ---- §7 member: flags --------------------------------------------------------

#[test]
fn m11_member_flag_card() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 0, 0, &[]), 0);
    // A chunk set is one card.
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    code(&member_es(&big, 0, 0, &[]), 0);
    // No card is a usage error.
    let mut a = vec!["member".to_owned()];
    a.extend(testnet());
    a.extend(tip_args());
    a.extend(["--epoch", "0", "--slot", "0"].map(String::from));
    code(&mr(&a), 64);
}

#[test]
fn m11_member_flag_epoch() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 1, 0, &[]), 0);
    // Required.
    let sd = seeds(&fx, &[0, 1]);
    code(&member(&fx, &["--slot", "0", "--seeds", &sd]), 64);
    // On an epoch-less card only --epoch 0 exists.
    let nx = Fx::new(OLDER);
    code(&member_es(&nx, 0, 0, &[]), 0);
    let o = member_es(&nx, 1, 0, &[]);
    code(&o, 2);
}

#[test]
fn m11_member_flag_slot() {
    let fx = oh(&["keep shift:+1"]);
    code(&member_es(&fx, 0, 1, &[]), 0);
    let o = member_es(&fx, 0, 2, &[]);
    code(&o, 2);
    let sd = seeds(&fx, &[0, 1]);
    code(&member(&fx, &["--epoch", "0", "--seeds", &sd]), 64);
}

#[test]
fn m11_member_flag_keys() {
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    // Errata E57: every seat a plate alone fills needs its value.
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let vs = ["--seat-check", &v0, "--seat-check", &v1];
    let with = |a: &[&str]| -> Vec<String> {
        a.iter().chain(vs.iter()).map(|s| (*s).to_owned()).collect()
    };
    let run = |a: Vec<String>| {
        let v: Vec<&str> = a.iter().map(String::as_str).collect();
        member(&fx, &v)
    };
    code(
        &run(with(&["--epoch", "0", "--slot", "0", "--keys", &p0, &p1])),
        0,
    );
    // `@i=` only confirms the rule's seat.
    let ok = [format!("@0={p0}"), format!("@1={p1}")];
    code(
        &run(with(&[
            "--epoch", "0", "--slot", "0", "--keys", &ok[0], &ok[1],
        ])),
        0,
    );
    let bad = [format!("@0={p1}"), format!("@1={p0}")];
    // The swapped bindings, given the values too, so the refusal that
    // fires is the binding check's and not the untied seat's (E57 r1 M3).
    let o = run(with(&[
        "--epoch", "0", "--slot", "0", "--keys", &bad[0], &bad[1],
    ]));
    code(&o, 2);
    has(&o, "`@0=`: plate 1 is at");
    has(&o, "`@1=`: plate 2 is at");
    has(&o, "not at seat @0's path");
    lacks(&o, "nothing on this card ties");
    // Records alone seat nothing in `member`.
    code(
        &member(
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--keys",
                &fx.record(0),
                &fx.record(1),
            ],
        ),
        2,
    );
    // Neither keys nor seeds: a usage error.
    code(&member(&fx, &["--epoch", "0", "--slot", "0"]), 2);
}

#[test]
fn m11_member_flag_seeds() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 0, 0, &[]), 0);
    // Seeds with a plate for a letter no seed covers.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &seeds(&fx, &[1]),
            "--keys",
            &fx.plate(0),
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    code(&o, 0);
}

#[test]
fn m11_member_flag_seed_language() {
    let fx = Fx::new(OH);
    // An unknown language is a usage error.
    code(&member_es(&fx, 0, 0, &["--seed-language", "1=klingon"]), 2);
    // The flag reaches the seed reader: a French reading needs its consent.
    let o = member_es(&fx, 0, 0, &["--seed-language", "1=french"]);
    code(&o, 8);
    has(&o, "--accept-seed-language 1");
    // English is the default and needs none.
    code(&member_es(&fx, 0, 0, &["--seed-language", "1=english"]), 0);
    // Without --seeds: a usage error.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--seed-language",
            "1=french",
        ],
    );
    code(&o, 64);
}

#[test]
fn m11_member_flag_accept_seed_language() {
    // With consent seed 1 is read in French: another seed, whose key fills
    // seat 0 (a card without fingerprints seats by letter, and the letter
    // is the entropy's).
    let fx = Fx::new(OH).no_fingerprints();
    let french = french_seed(&fx)
        .xpub_at(&fx.path(0), fx.network)
        .expect("xpub")
        .public_key;
    let english = fx.xpub(0).public_key;
    // Seat 0's key in a run's receive descriptor.
    let seat0 = |o: &Output| {
        let r = out(o);
        let line = r
            .lines()
            .find(|l| l.starts_with("receive: "))
            .unwrap_or_else(|| panic!("no descriptor in:\n{}", all(o)))
            .to_owned();
        let at = line.find("pk(").expect("pk(") + 3;
        let key = &line[at..];
        let key = &key[key.find(']').map_or(0, |i| i + 1)..];
        let key = &key[..key.find('/').expect("/")];
        key.parse::<bitcoin::bip32::Xpub>()
            .expect("xpub")
            .public_key
    };
    let sd = seeds(&fx, &[0, 1]);
    let run = |sd: &str, rest: &[&str]| {
        let mut a = vec![
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            sd,
            "--accept-unconfirmed-seeds",
        ];
        a.extend_from_slice(rest);
        member(&fx, &a)
    };
    let o = run(
        &sd,
        &["--seed-language", "1=french", "--accept-seed-language", "1"],
    );
    code(&o, 0);
    assert_eq!(seat0(&o), french);
    has(&o, "seed 1 is a French BIP-39 phrase");
    // The same seed typed as French words: read as French, with the same
    // consent.
    let words = french_seed(&fx).words_text().to_string();
    let typed = format!("{words},{}", ms1_of(&fx.owners[1]));
    let o = run(&typed, &[]);
    code(&o, 8);
    has(&o, "--accept-seed-language 1");
    let o = run(&typed, &["--accept-seed-language", "1"]);
    code(&o, 0);
    assert_eq!(seat0(&o), french);
    has(&o, "seed 1 read as French: ");
    // English, the default, gives the English key.
    let o = run(&sd, &[]);
    code(&o, 0);
    assert_eq!(seat0(&o), english);
    assert_ne!(english, french);
    // A position that is not a number is a usage error.
    code(&member_es(&fx, 0, 0, &["--accept-seed-language", "x"]), 64);
}

/// Seat 0's owner read in French: the same entropy, another seed (public
/// test data).
fn french_seed(fx: &Fx) -> mr_codec::seeds::Seed {
    let (l, tag) = fx.owners[0].0.split_once('/').expect("spec");
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::French,
        &mr_codec::corpus_m10a::test_entropy(l.as_bytes()[0] - b'A', tag, 32),
        "",
    )
    .expect("seed")
}

/// member (0, 0) of `fx` with its seeds, the tip given as `h` and `t`.
fn with_tip(fx: &Fx, h: &str, t: &str) -> Output {
    let mut a = args("member", &fx.strings(), &[]);
    a.extend(testnet());
    let sd = seeds(fx, &[0, 1]);
    a.extend(
        [
            "--epoch", "0", "--slot", "0", "--seeds", &sd, "--height", h, "--time", t,
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    mr(&a)
}

#[test]
fn m11_member_flag_height() {
    let fx = Fx::new(OH);
    code(&with_tip(&fx, "1000000", "1900000000"), 0);
    code(&with_tip(&fx, "1,000,000", "1900000000"), 2);
    code(&with_tip(&fx, "-1", "1900000000"), 64);
}

#[test]
fn m11_member_flag_time() {
    let fx = Fx::new(OH);
    code(&with_tip(&fx, "1000000", "4294967295"), 0);
    code(&with_tip(&fx, "1000000", "4294967296"), 2);
    code(&with_tip(&fx, "1000000", "soon"), 2);
}

#[test]
fn m11_member_flag_as() {
    let fx = Fx::new(OH);
    for form in ["descriptor", "md1", "policy"] {
        code(&member_es(&fx, 0, 0, &["--as", form]), 0);
    }
    code(&member_es(&fx, 0, 0, &["--as", "psbt"]), 64);
}

#[test]
fn m11_member_flag_open_slot() {
    let fx = oh(&["keep open"]);
    code(&member_es(&fx, 0, 1, &[]), 8);
    code(&member_es(&fx, 0, 1, &["--open-slot"]), 0);
}

#[test]
fn m11_member_flag_accept_deadline() {
    // A lead past the (0, 0) deadline.
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--min-lead", "2000"]);
    code(&o, 8);
    has(&o, "closer than --min-lead to the tip");
    has(&o, "override: --accept-deadline");
    code(
        &member_es(&fx, 0, 0, &["--min-lead", "2000", "--accept-deadline"]),
        0,
    );
}

#[test]
fn m11_member_flag_beyond_horizon() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 20, 0, &[]), 8);
    code(&member_es(&fx, 20, 0, &["--beyond-horizon"]), 0);
}

#[test]
fn m11_member_flag_for_spend() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    assert!(out(&o).trim_start().starts_with('['), "{}", out(&o));
}

#[test]
fn m11_member_flag_min_lead() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 0, 0, &["--min-lead", "30"]), 0);
    code(&member_es(&fx, 0, 0, &["--min-lead", "2000"]), 8);
    code(&member_es(&fx, 0, 0, &["--min-lead", "soon"]), 64);
}

#[test]
fn m11_member_flag_accept_stub_mismatch() {
    let fx = Fx::new(OH);
    let odd = fx.plate_of(1, &fx.owners[1].clone(), true, Some([1, 2, 3, 4]));
    let s = seeds(&fx, &[0]);
    let o = member(
        &fx,
        &["--epoch", "0", "--slot", "0", "--seeds", &s, "--keys", &odd],
    );
    code(&o, 1);
    has(&o, "--accept-stub-mismatch");
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &s,
            "--keys",
            &odd,
            "--accept-stub-mismatch",
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
}

#[test]
fn m11_member_flag_accept_clamped() {
    let fx = oh(&["keep shift:-24"]);
    code(
        &member_es(&fx, 0, 1, &["--open-slot", "--accept-deadline"]),
        8,
    );
    code(
        &member_es(
            &fx,
            0,
            1,
            &["--open-slot", "--accept-deadline", "--accept-clamped"],
        ),
        0,
    );
}

#[test]
fn m11_member_flag_lockup_slot() {
    let fx = oh(&["add-wait:144 keep"]);
    code(&member_es(&fx, 0, 1, &[]), 8);
    code(&member_es(&fx, 0, 1, &["--lockup-slot"]), 0);
}

#[test]
fn m11_member_flag_lockup_no_window() {
    let fx = oh(&["add-wait:144 keep"]);
    let base = ["--lockup-slot", "--accept-deadline", "--min-lead", "2000"];
    code(&member_es(&fx, 0, 1, &base), 8);
    let mut with = base.to_vec();
    with.push("--lockup-no-window");
    code(&member_es(&fx, 0, 1, &with), 0);
}

#[test]
fn m11_member_flag_accept_unconfirmed_seeds() {
    let fx = Fx::new(OH).no_fingerprints();
    code(&member_es(&fx, 0, 0, &[]), 8);
    code(&member_es(&fx, 0, 0, &["--accept-unconfirmed-seeds"]), 0);
}

#[test]
fn m11_member_flag_reorder_slot() {
    let fx = Fx::new(THREE).rows(&["keep keep shift:-4"]);
    code(&member_es(&fx, 0, 1, &["--open-slot"]), 8);
    code(&member_es(&fx, 0, 1, &["--open-slot", "--reorder-slot"]), 0);
}

#[test]
fn m11_member_flag_accept_tip() {
    // Mainnet: a tip whose time disagrees with its height by years.
    let fx = Fx::new(OH).network(Network::Main);
    let mut a = args("member", &fx.strings(), &[]);
    let sd = seeds(&fx, &[0, 1]);
    a.extend(
        [
            "--network",
            "main",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &sd,
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    let o = mr(&a);
    code(&o, 8);
    has(&o, "override: --accept-tip");
    a.push("--accept-tip".into());
    code(&mr(&a), 0);
}

#[test]
fn m11_member_flag_min_deposit() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 0, 0, &["--min-deposit", "100000"]), 0);
    code(&member_es(&fx, 0, 0, &["--min-deposit", "lots"]), 64);
}

#[test]
fn m11_member_flag_compromised() {
    let fx = Fx::new(OH);
    code(&member_es(&fx, 0, 0, &["--compromised"]), 8);
    code(&member_es(&fx, 0, 0, &["--compromised", "--for-spend"]), 0);
}

#[test]
fn m11_member_named_flags() {
    // Epoch and slot are named: bare integers are no card and no flag.
    let fx = oh(&["keep shift:+1"]);
    let mut a = args("member", &fx.strings(), &["0", "1"]);
    a.extend(testnet());
    a.extend(tip_args());
    a.extend(["--seeds".to_owned(), seeds(&fx, &[0, 1])]);
    code(&mr(&a), 2);
}

// ---- §7 member: output -------------------------------------------------------

#[test]
fn m11_member_output_fields() {
    let fx = oh(&["keep shift:+1"]);
    let card = fx.card();
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 0);
    has(&o, &format!("set id: {}", card.set_id().to_hex()));
    has(&o, &format!("card digest: {}", card.digest().to_hex()));
    has(&o, "slot 1: keep shift:+1");
    has(&o, "unit 1 shift:+1: ");
    has(&o, "locks: after(1312560)");
    has(&o, "removes: nothing");
    has(&o, "drops: nothing");
    has(&o, "member @0 = card @0");
    has(
        &o,
        "slot 1 at epoch 0: deadline height 1,312,560 (estimated between 2035-11-08 and 2036-06-12)",
    );
    // A lowered lock is marked.
    let o = member_es(&oh(&["keep shift:-1"]), 0, 1, &["--open-slot"]);
    code(&o, 0);
    has(
        &o,
        "locks: after(1207440) (lowered: after(1260000) at slot 0)",
    );
    // Removed branches and dropped keys with the map.
    let o = member_es(
        &oh(&["off keep"]),
        0,
        1,
        &["--lockup-slot", "--reorder-slot"],
    );
    code(&o, 0);
    has(&o, "removes: unit 0");
    has(&o, "drops: @0");
    has(&o, "card @0 is dropped by this row");
}

#[test]
fn m11_member_print_cost_min_deposit() {
    let o = member_es(&Fx::new(OH), 0, 0, &[]);
    code(&o, 0);
    has(&o, "the @0 path: ");
    has(&o, " vB; fee at 5 / 20 / 100 sat/vB: ");
    has(&o, "minimum sensible deposit ≈ ");
    has(&o, "key @0 alone spends now");
}

#[test]
fn m11_member_as_descriptor_split_chain() {
    let fx = oh(&["keep shift:+1"]);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 0);
    let text = out(&o);
    let recv = text
        .lines()
        .find_map(|l| l.strip_prefix("receive: "))
        .expect("receive line");
    let chg = text
        .lines()
        .find_map(|l| l.strip_prefix("change: "))
        .expect("change line");
    assert!(recv.contains("/2/*") && recv.contains('#'), "{recv}");
    assert!(chg.contains("/3/*") && chg.contains('#'), "{chg}");
    assert!(!text.contains("<2;3>"), "{text}");
}

#[test]
fn m11_member_forspend_migrate_advice() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--for-spend"]);
    code(&o, 0);
    assert!(
        err(&o).contains("migrate on spend: when you spend from an older epoch anyway"),
        "{}",
        err(&o)
    );
}

#[test]
fn m11_member_migrate_on_spend_text() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    let reruns = crate::advice_runs::printed_members(&o, &seeds(&fx, &[0, 1]));
    assert!(reruns.iter().all(|r| out(r).contains("after(1260000)")));
    let e = err(&o);
    assert!(
        e.contains(
            "migrate on spend: when you spend from an older epoch anyway, send the change and this member's other UTXOs to the current epoch at the same slot (slot 0 when `mr address` refuses that slot as open, §7a) in the same transaction; migrate in a low-fee period after the new epoch opens, not at the deadline; a consolidating sweep links this member's UTXOs on chain and, in `wsh`, reveals the heir key and deadline"
        ),
        "{e}"
    );
    assert!(!out(&o).contains("migrate on spend"));
}

#[test]
fn m11_member_compromised_refused() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--compromised"]);
    code(&o, 8);
    has(
        &o,
        "this card is compromised: its members are sources to sweep, never wallets to register or fund; §7a",
    );
}

#[test]
fn m11_member_compromised_forspend_dest_rule() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--compromised", "--for-spend"]);
    code(&o, 0);
    has(
        &o,
        "destination (§7a): never a member of a compromised card",
    );
    lacks(&o, "migrate on spend:");
}

#[test]
fn m11_member_compromised_dest_order_text() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--compromised", "--for-spend"]);
    code(&o, 0);
    let e = err(&o);
    let a = e.find("(a) a member of another card").expect("(a)");
    let b = e
        .find("(b) a member of this card's successor")
        .expect("(b)");
    let c = e.find("(c) when neither").expect("(c)");
    assert!(a < b && b < c, "{e}");
    assert!(
        e.contains("never a member whose remaining paths are only an heir's"),
        "{e}"
    );
}

#[test]
fn m11_member_compromised_reminder() {
    let fx = hot_fx();
    let line =
        "hot child 24/0 of seed A: if its device was ever lost, rerun with `--compromised` (§7a)";
    let o = member(
        &fx,
        &["--epoch", "0", "--slot", "0", "--seeds", &hot_seeds(&fx)],
    );
    code(&o, 0);
    assert_eq!(all(&o).matches(line).count(), 1, "{}", all(&o));
    // Not with --for-spend, nor on a card with no hot seat.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--seeds",
            &hot_seeds(&fx),
        ],
    );
    lacks(&o, "hot child 24/0");
    lacks(&member_es(&Fx::new(OH), 0, 0, &[]), "hot child");
}

#[test]
fn m11_member_forspend_recipe_text() {
    let o = member_es(&oh(&["keep shift:+1"]), 0, 1, &["--for-spend"]);
    code(&o, 0);
    let e = err(&o);
    assert!(e.contains("sweep on stock Core (§7a):"), "{e}");
    assert!(e.contains("`locktime` 1312560"), "{e}");
    assert!(e.contains("`walletcreatefundedpsbt`"), "{e}");
    assert!(
        e.contains("(5) `finalizepsbt`, then `sendrawtransaction`"),
        "{e}"
    );
    let o = member_es(&Fx::new(OLDER), 0, 0, &["--for-spend"]);
    code(&o, 0);
    assert!(
        err(&o).contains("that input's `sequence` 52560"),
        "{}",
        err(&o)
    );
}

#[test]
fn m11_member_forspend_recipe_seat_check() {
    let fx = Fx::new(OH);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains("compare each seat's seat check, never the xpub text"),
        "{e}"
    );
    for i in 0..2u8 {
        assert!(e.contains(&format!("seat @{i}: {}", fx.sc(i))), "{e}");
    }
}

#[test]
fn m11_member_forspend_prints_network() {
    let o = member_es(&Fx::new(OH), 0, 0, &["--for-spend"]);
    code(&o, 0);
    has(&o, "network: testnet, coin type 1");
    let fx = Fx::new(OH).network(Network::Signet);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    has(&o, "network: signet, coin type 1");
    // No TLV-based network warning (retired, r37 M-2).
    lacks(&o, "serialisation");
}

#[test]
fn m11_member_print_migration_deadline() {
    let relative = Fx::new(OLDER);
    let o = member_es(&relative, 0, 0, &[]);
    code(&o, 0);
    has(
        &o,
        "slot 0 at epoch 0: the @1 path: deadline = each UTXO's confirmation + 52,560 blocks",
    );
    let shifted = oh(&["keep shift:+1"]);
    let o = member_es(&shifted, 0, 1, &[]);
    has(
        &o,
        "slot 1 at epoch 0: deadline height 1,312,560 (estimated between 2035-11-08 and 2036-06-12)",
    );
    // Factual per-deposit/shifted openings remain unchanged. Follow the source
    // policy commands for each member, independently retaining its lock.
    for (fx, slot, lock) in [
        (&relative, 0, "older(52560)"),
        (&shifted, 1, "after(1312560)"),
    ] {
        let source = member_es(fx, 0, slot, &["--for-spend"]);
        code(&source, 0);
        let reruns = crate::advice_runs::printed_members(&source, &seeds(fx, &[0, 1]));
        assert!(reruns.iter().all(|r| out(r).contains(lock)));
    }
}

#[test]
fn m11_member_liana_c_ge2() {
    // (2, 1) of a three-slot Liana set: chain 14.
    let fx = Fx::new(LIANA)
        .rows(&["keep shift:+1", "keep keep"])
        .fully_keyed();
    let o = member_es(&fx, 2, 1, &[]);
    code(&o, 0);
    let card = fx.card();
    let m = card.evaluator().member(2, 1).unwrap();
    assert!(m.chain >= 2);
    // In `h` form, as `export` prints it (errata E51 "fix-list Minors and
    // Nits").
    let want = render::render_member(card.descriptor(), &m, Network::Testnet)
        .unwrap()
        .split_chain()
        .map(|d| mr_codec::export::h_form(&d));
    has(&o, &format!("receive: {}", want[0]));
    has(&o, &format!("change: {}", want[1]));
}

// ---- §7 member: `--as policy` ---------------------------------------------------

#[test]
fn m11_member_policy_bare_nums_refused() {
    let fx = Fx::new("tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})");
    let o = member_es(&fx, 0, 0, &["--as", "policy"]);
    code(&o, 2);
    has(
        &o,
        "a bare NUMS internal key is not a BIP 388 key: Ledger and BitBox02 cannot register this policy; use `UNSPENDABLE(liana)`",
    );
    code(&member_es(&fx, 0, 0, &[]), 0);
}

#[test]
fn m11_member_policy_signer_exact_xpubs() {
    // Each key information string is `[fp/origin]` plus the xpub the device
    // derives there, parent fingerprint included: on a card with
    // fingerprints and on one without (the fingerprint from the seed).
    for fx in [Fx::new(OH), Fx::new(OH).no_fingerprints()] {
        let mut rest = vec!["--as", "policy"];
        if !fx.fingerprints {
            rest.push("--accept-unconfirmed-seeds");
        }
        let o = member_es(&fx, 0, 0, &rest);
        code(&o, 0);
        for i in 0..2u8 {
            has(&o, &format!("policy key @{i}: {}", fx.record(i)));
        }
        has(
            &o,
            "policy (for registration on a signer holding one of seats @0, @1):",
        );
    }
    // Plates give the same strings.
    let fx = Fx::new(OH);
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "policy",
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--seat-check",
            &fx.seat_check(0),
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    for i in 0..2u8 {
        has(&o, &format!("policy key @{i}: {}", fx.record(i)));
    }
}

#[test]
fn m11_member_policy_print_xpub_and_seat_check() {
    let fx = Fx::new(MULTI).fully_keyed();
    let o = member_es(&fx, 0, 0, &["--as", "policy"]);
    code(&o, 0);
    let e = err(&o);
    for i in 0..3u8 {
        let x = fx.xpub(i);
        assert!(
            e.contains(&format!(
                "seat @{i}: xpub text {x}; seat check {}",
                fx.sc(i)
            )),
            "{e}"
        );
    }
}

#[test]
fn m11_member_policy_card_only_line() {
    let fx = Fx::new(MULTI).fully_keyed();
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "policy",
            "--seeds",
            &seeds(&fx, &[0, 1]),
        ],
    );
    code(&o, 0);
    has(
        &o,
        &format!(
            "seat @2's xpub text is the card's master form: it will not match seat @2's mk1 plate or another participant's policy, by design; compare its seat check {}",
            fx.sc(2)
        ),
    );
}

#[test]
fn m11_member_policy_names_card_only_seats() {
    let fx = Fx::new(MULTI).fully_keyed();
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "policy",
            "--seeds",
            &seeds(&fx, &[0, 1]),
        ],
    );
    code(&o, 0);
    has(
        &o,
        "seat 2 comes from the card: a signer holding it cannot register this policy; give its seed or plate",
    );
}

/// The policy vector runs (spec §7 `member`).
fn policy_run(name: &str, extra: &[&str]) -> (Fx, serde_json::Value, Output) {
    let (fx, v) = policy_vector_fx(name);
    let slot = v["case"]["slot"].as_u64().unwrap().to_string();
    let sd = vector_seeds(&v);
    let mut rest = vec![
        "--epoch", "0", "--slot", &slot, "--as", "policy", "--seeds", &sd,
    ];
    rest.extend_from_slice(extra);
    let o = member(&fx, &rest);
    (fx, v, o)
}

#[test]
fn m11_member_policy_vec_fully_keyed_2of3() {
    let (fx, v, o) = policy_run("m10a_seat_policy_vec_fully_keyed_2of3", &[]);
    code(&o, 0);
    let keys: Vec<&str> = v["outcome"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    for (i, k) in keys.iter().enumerate() {
        has(&o, &format!("policy key @{i}: {k}"));
    }
    has(&o, "seat 2 comes from the card");
    // @2's seat check equals the one `verify --keys` prints for C's plate;
    // its xpub text does not equal the plate's.
    let c = fx.plate(2);
    let mut a = args("verify", &fx.strings(), &["--keys", &c]);
    a.extend(["--network".to_owned(), net(&fx)]);
    let vo = mr(&a);
    code(&vo, 0);
    let check = fx.sc(2);
    has(&vo, &format!("→ seat @2, {check}"));
    has(
        &o,
        &format!(
            "seat @2: xpub text {}; seat check {check}",
            xpub_text(keys[2])
        ),
    );
    assert_ne!(xpub_text(keys[2]), fx.xpub(2).to_string());
}

#[test]
fn m11_member_policy_vec_signet_tpub() {
    let (_fx, v, o) = policy_run("m10a_seat_policy_vec_signet_tpub", &[]);
    code(&o, 0);
    let keys: Vec<&str> = v["outcome"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert!(xpub_text(keys[2]).starts_with("tpub"));
    for (i, k) in keys.iter().enumerate() {
        has(&o, &format!("policy key @{i}: {k}"));
    }
}

#[test]
fn m11_member_policy_vec_dropped_seat_refused() {
    let (_fx, v, o) = policy_run(
        "m10a_seat_policy_vec_dropped_seat_refused",
        &["--for-spend"],
    );
    code(&o, 2);
    has(&o, "seat 0 (letter A): not in this member");
    has(&o, v["outcome"]["registration"].as_str().unwrap());
}

// ---- §5a: the epoch-21 vector ----------------------------------------------------

#[test]
fn m11_member_vec_epoch21_invalid_slot1() {
    let v = vector("m3_eval_vec_epoch21_member_invalid");
    let axis = mr_codec::eval::EpochAxis {
        delta_height: Some(v["axis"]["delta_blocks"].as_u64().unwrap() as u32),
        delta_time: None,
        anchor_height: None,
        anchor_time: None,
    };
    let fx = Fx::new(v["template"].as_str().unwrap())
        .axis(axis)
        .rows(&["keep shift:+30420"]);
    let o = member_es(&fx, 21, 1, &["--beyond-horizon"]);
    code(&o, 2);
    has(&o, "member (21, 1) is invalid");
    let o = member_es(&fx, 21, 0, &["--beyond-horizon"]);
    code(&o, 0);
    lacks(&o, "is invalid");
}

// ---- spec PR 24 (journeys round 3) -------------------------------------------------

/// `create`'s closing-checklist Coldcard line (spec §7 `create`, §9 Q4),
/// which `member` prints on stderr on every run (spec §7 `member`, journeys
/// r3).
const COLDCARD: &str = "a Coldcard signs as the first registered wallet with the same keys unless you start from the member's own wallet (Settings > Multisig/Miniscript > <wallet> > Sign PSBT, then load the PSBT from microSD, Virtual Disk, NFC or QR) or a host sends that wallet's name over USB; if it refuses ('spk mismatch') or shows another member's name, sign that way; one member per PSBT";

/// Asserts the Coldcard line is one whole line of stderr, once, and not on
/// stdout.
#[track_caller]
fn coldcard_on_stderr(o: &Output) {
    let e = err(o);
    assert_eq!(
        e.lines().filter(|l| *l == COLDCARD).count(),
        1,
        "the Coldcard line once on stderr:\n{e}"
    );
    assert!(
        !out(o).contains("a Coldcard signs"),
        "not on stdout:\n{}",
        out(o)
    );
}

#[test]
fn m11_member_print_coldcard_line() {
    // Spec §7 `member` (journeys r3): "On every run it prints, on stderr,
    // the Coldcard line of `create`'s closing checklist". A plain run, a
    // row other than 0, `--as descriptor`, `--as policy`, `--for-spend`
    // (stdout the JSON alone), and a refused run.
    let fx = oh(&["keep shift:+1"]);
    let o = member_es(&fx, 0, 0, &[]);
    code(&o, 0);
    coldcard_on_stderr(&o);
    let o = member_es(&fx, 0, 1, &[]);
    code(&o, 0);
    coldcard_on_stderr(&o);
    let o = member_es(&fx, 0, 0, &["--as", "descriptor"]);
    code(&o, 0);
    coldcard_on_stderr(&o);
    let o = member_es(&fx, 0, 0, &["--as", "policy"]);
    code(&o, 0);
    coldcard_on_stderr(&o);
    let o = member_es(&fx, 0, 1, &["--for-spend"]);
    code(&o, 0);
    serde_json::from_str::<serde_json::Value>(&out(&o)).expect("only JSON on stdout");
    coldcard_on_stderr(&o);
    let o = member_es(&fx, 0, 1, &["--for-spend", "--as", "descriptor"]);
    code(&o, 0);
    coldcard_on_stderr(&o);
    // A refused run (an open row) prints none (spec PR 50 item (9),
    // journeys r6 J7 N-3: on every run that prints a member, never on a
    // refusal; review PR24 r3 N-r3-2 had it before the refusal).
    let o = member_es(&oh(&["keep open"]), 0, 1, &[]);
    code(&o, 8);
    lacks(&o, "a Coldcard signs");
    // `member`'s own usage error (no keys) prints none (review PR24 r3
    // N-r3-1): exit 2, as clap's usage errors.
    let o = member(&fx, &["--epoch", "0", "--slot", "0"]);
    code(&o, 2);
    has(&o, "member needs the keys");
    lacks(&o, "a Coldcard signs");
    // Every other usage error `member` raises prints none either (review
    // PR24 r4 M-r4-1): a `--keys` binding whose `@i` is not a seat number,
    // and one with no `=`.
    for bad in ["@x=abc", "@1abc"] {
        let o = member(&fx, &["--epoch", "0", "--slot", "0", "--keys", bad]);
        code(&o, 2);
        has(&o, "mr: `--keys` value 1: ");
        lacks(&o, "a Coldcard signs");
    }
}

/// Spec §2 "mk1 binding" (journeys r3 R2-X4, §9 Q40, the owner's ruling): on a keyed
/// card, the expected stub in both forms, as the refusal and
/// `--accept-stub-mismatch` print it.
fn both_forms(fx: &Fx) -> String {
    format!(
        "{} (the `WalletPolicyId`) or {} (the template id)",
        mr_codec::plates::stub_hex(&fx.stub()),
        mr_codec::plates::stub_hex(&fx.template_stub())
    )
}

#[test]
fn m11_member_stub_keyed_template_id() {
    // A keyed card (seat 0 keyed by the Pubkeys TLV): its printed stub is
    // its `WalletPolicyId`, and a plate carrying its template id seats at
    // (0, 0) with no override and no warning (spec §2 "mk1 binding": "the
    // stub check at (0, 0) accepts a plate carrying the card's
    // `WalletPolicyId` or its template id").
    let fx = Fx::new(OH).keyed(&[0]);
    assert_ne!(fx.stub(), fx.template_stub());
    for stub in [fx.stub(), fx.template_stub()] {
        let plate = fx.plate_of(1, &fx.owners[1].clone(), true, Some(stub));
        let v = fx.seat_check(1);
        let o = member(
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--keys",
                &plate,
                "--seat-check",
                &v,
            ],
        );
        code(&o, 0);
        lacks(&o, "stub mismatch");
        lacks(&o, "not bound to this card");
    }
    // A plate carrying neither is refused, the expected stub in both forms.
    let odd = fx.plate_of(
        1,
        &fx.owners[1].clone(),
        true,
        Some([0xde, 0xad, 0xbe, 0xef]),
    );
    let o = member(&fx, &["--epoch", "0", "--slot", "0", "--keys", &odd]);
    code(&o, 1);
    has(
        &o,
        &format!(
            "mr: the mk1 plates are not bound to this card: its (0, 0) stub is {}; plate 1 carries deadbeef: pass `--accept-stub-mismatch` to `mr member` to use it",
            both_forms(&fx)
        ),
    );
    // `--accept-stub-mismatch` prints the expected stub in both forms and
    // the plate's stub.
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--keys",
            &odd,
            "--accept-stub-mismatch",
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: stub mismatch: this card's (0, 0) stub is {}; plate 1 carries deadbeef: accepted by `--accept-stub-mismatch`",
            both_forms(&fx)
        ),
    );
}

#[test]
fn m11_member_stub_keyless_one_form() {
    // A keyless card is unchanged: its stub is its template id alone, and
    // the refusal and `--accept-stub-mismatch` print that one form.
    let fx = Fx::new(OH);
    assert_eq!(fx.stub(), fx.template_stub());
    let s = seeds(&fx, &[0]);
    let odd = fx.plate_of(
        1,
        &fx.owners[1].clone(),
        true,
        Some([0xde, 0xad, 0xbe, 0xef]),
    );
    let o = member(
        &fx,
        &["--epoch", "0", "--slot", "0", "--seeds", &s, "--keys", &odd],
    );
    code(&o, 1);
    has(
        &o,
        &format!(
            "mr: the mk1 plates are not bound to this card: its (0, 0) stub is {}; plate 1 carries deadbeef: pass",
            mr_codec::plates::stub_hex(&fx.stub())
        ),
    );
    lacks(&o, "template id");
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &s,
            "--keys",
            &odd,
            "--accept-stub-mismatch",
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: stub mismatch: this card's (0, 0) stub is {}; plate 1 carries deadbeef: accepted by `--accept-stub-mismatch`",
            mr_codec::plates::stub_hex(&fx.stub())
        ),
    );
    lacks(&o, "WalletPolicyId");
}

/// The card's strings grouped in fours and upper-cased, all in one value,
/// as a user might type them in quotes.
fn grouped_one(fx: &Fx) -> String {
    fx.strings()
        .iter()
        .map(|s| {
            let up = s.to_ascii_uppercase();
            let (head, rest) = up.split_at(3);
            let groups: Vec<String> = rest
                .as_bytes()
                .chunks(4)
                .map(|c| String::from_utf8(c.to_vec()).unwrap())
                .collect();
            format!("{head}{}", groups.join(" "))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The backticked `mr member …` command of the stderr line containing
/// `lead`, with any `> file` redirection dropped.
fn printed_member_command(o: &Output, lead: &str) -> String {
    let e = err(o);
    let line = e
        .lines()
        .find(|l| l.contains(lead))
        .unwrap_or_else(|| panic!("no line with {lead:?} in:\n{e}"));
    let from = line.find(lead).unwrap() + lead.len() - "`mr member ".len();
    let rest = &line[from + 1..];
    let cmd = &rest[..rest.find('`').expect("closing backtick")];
    cmd.split(" > ").next().unwrap().to_owned()
}

/// Runs a printed `mr …` command line as a shell would, `mr` being this
/// build's binary (spec PR 25: "pasting it"). Unix only: it needs `sh`
/// (review r1 I-1; as `run_in`, jf_items.rs).
#[cfg(unix)]
fn run_pasted(cmd: &str) -> Output {
    let rest = cmd.strip_prefix("mr ").expect("an mr command");
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("exec \"$MR_BIN\" {rest}"))
        .env("MR_BIN", env!("CARGO_BIN_EXE_mr"))
        .output()
        .expect("run sh")
}

/// The recipe's two `mr member` commands (step (1)'s JSON run, step (4)'s
/// policy run) of a `--for-spend` run given the card as `card`, one value.
fn recipe_member_commands(fx: &Fx, card: &str) -> Vec<String> {
    let (h, t) = (TIP.0.to_string(), TIP.1.to_string());
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = mr(&[
        "member",
        card,
        "--network",
        "testnet",
        "--height",
        &h,
        "--time",
        &t,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--for-spend",
        "--keys",
        &p0,
        &p1,
    ]);
    code(&o, 0);
    lacks(&o, card);
    [
        "save the JSON (stdout of this run): `mr member ",
        "(4) sign on the signers that registered the member's policy: run `mr member ",
    ]
    .iter()
    .map(|lead| printed_member_command(&o, lead))
    .collect()
}

#[test]
fn m11_member_for_spend_recipe_canonical_strings() {
    // Spec PR 25, Build impact (11) (r90 M-4): the card typed as one quoted
    // value of grouped, upper-case strings; every `mr member` command the
    // spend recipe prints (step (1)'s JSON run, step (4)'s policy run)
    // names the card's canonical strings (separators dropped, lower case),
    // never the arguments as typed. Runs everywhere; the paste itself is
    // `m11_member_for_spend_recipe_canonical_strings_paste` (unix, review
    // r1 I-1).
    let fx = Fx::new(OH);
    let one = grouped_one(&fx);
    assert!(one.contains(' '));
    let head = format!(
        "`mr member {} --network testnet --epoch 0 --slot 0 --for-spend",
        fx.strings().join(" ")
    );
    let cmds = recipe_member_commands(&fx, &one);
    assert_eq!(cmds.len(), 2);
    for cmd in cmds {
        assert!(format!("`{cmd}").starts_with(&head), "{cmd}");
    }
}

#[cfg(unix)]
#[test]
fn m11_member_for_spend_recipe_canonical_strings_paste() {
    // Spec PR 25, Build impact (11): each of those commands, pasted into
    // `sh` as printed, runs: the JSON run prints the descriptors, the
    // policy run the policy. Unix only, since it needs `sh` (review r1
    // I-1).
    let fx = Fx::new(OH);
    for cmd in recipe_member_commands(&fx, &grouped_one(&fx)) {
        let p = run_pasted(&cmd);
        code(&p, 0);
        assert!(!out(&p).is_empty());
    }
}

#[test]
fn m11_member_for_spend_sendall_fee_rate() {
    // Spec PR 26, §9 Q42 (owner, 2026-10-04): every printed `sendall`
    // line's options name `"fee_rate":FEE_RATE` right after `"psbt":true`
    // (sat/vB, a capital the reader fills in), since a node with no fee
    // estimates refuses `sendall` without one; step (3)'s prose names the
    // same `"fee_rate"` for the `walletcreatefundedpsbt` route (*default*).
    let fx = Fx::new(THREE);
    let o = member_es(&fx, 0, 0, &["--for-spend"]);
    code(&o, 0);
    let e = err(&o);
    let lines: Vec<&str> = e
        .lines()
        .filter(|l| l.contains(" -named sendall "))
        .collect();
    assert_eq!(lines.len(), 3, "{e}");
    for l in lines {
        assert!(l.ends_with(",\"psbt\":true,\"fee_rate\":FEE_RATE}'"), "{l}");
    }
    assert!(
        e.contains(
            "one output with \"subtractFeeFromOutputs\": [0], so there is no change, with a \"fee_rate\" in sat/vB (a node with no fee estimates refuses the call without one), passing the chosen path's lock fields explicitly"
        ),
        "{e}"
    );
    assert!(
        e.contains(
            "so `psbt` makes it return a PSBT to sign; FEE_RATE is the fee rate in sat/vB, which `sendall` needs on a node with no fee estimates)"
        ),
        "{e}"
    );
}

#[test]
fn m11_member_for_spend_recipe_leads_with_sendall() {
    // Spec PR 27, §9 Q42 (owner, "Lead with sendall", 2026-10-04 15:04
    // UTC): the printed step (3) opens with `sendall`, the simpler
    // no-change sweep whose per-path commands it prints, then names
    // `walletcreatefundedpsbt` as the manual alternative, its details kept
    // (every UTXO an input, `add_inputs` false, `subtractFeeFromOutputs`
    // [0], a `fee_rate`, the lock fields passed explicitly).
    let o = member_es(&oh(&["keep shift:+1"]), 0, 1, &["--for-spend"]);
    code(&o, 0);
    let e = err(&o);
    let step = e
        .lines()
        .find(|l| l.starts_with("(3) "))
        .unwrap_or_else(|| panic!("no step (3) in:\n{e}"));
    assert!(
        step.starts_with(
            "(3) sweep with `sendall`, the simpler no-change sweep: one command per path below"
        ),
        "{step}"
    );
    let s = step.find("`sendall`").unwrap();
    let w = step
        .find("`walletcreatefundedpsbt`")
        .expect("the alternative");
    assert!(s < w, "{step}");
    assert!(
        step.contains(
            "Or build the spend by hand with `walletcreatefundedpsbt`, every UTXO of the member an input (\"add_inputs\": false) and one output with \"subtractFeeFromOutputs\": [0], so there is no change, with a \"fee_rate\" in sat/vB (a node with no fee estimates refuses the call without one), passing the chosen path's lock fields explicitly (Core defaults `locktime` to 0, which fails every after() path)"
        ),
        "{step}"
    );
    assert!(step.ends_with(':'), "{step}");
}

/// The line under step (3) of a mainnet recipe (spec §7a; FIX bc1z warning).
const DESTINATION_KINDS: &str = "  check DESTINATION before you fill it in: use an address that starts with bc1q or bc1p (capitals are fine), 1 or 3. Do not use any other kind, such as bc1z, unless you know that the Bitcoin upgrade for it is active. Until it is, anyone who mines a block can take the coins, and Core may accept the address without a warning.";

#[test]
fn m11_member_for_spend_mainnet_destination_kinds() {
    // Who runs it does not matter: every seed, the heir's seed and a
    // plate, plates alone, the policy form, and a compromised card's run.
    let fx = oh(&["keep shift:+1"]).network(Network::Main);
    let both = seeds(&fx, &[0, 1]);
    let heir = seeds(&fx, &[1]);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let hot = hot_fx().network(Network::Main);
    let hs = hot_seeds(&hot);
    for (fx, rest) in [
        (&fx, vec!["--seeds", both.as_str()]),
        (&fx, vec!["--seeds", heir.as_str(), "--keys", p0.as_str()]),
        (&fx, vec!["--keys", p0.as_str(), "--keys", p1.as_str()]),
        (&fx, vec!["--seeds", both.as_str(), "--as", "policy"]),
        (&hot, vec!["--seeds", hs.as_str(), "--compromised"]),
    ] {
        let mut a = vec!["--epoch", "0", "--slot", "0", "--for-spend"];
        a.extend(rest);
        let o = member(fx, &a);
        code(&o, 0);
        let e = err(&o).replace("\r\n", "\n");
        let l: Vec<&str> = e.lines().collect();
        let at = l
            .iter()
            .position(|x| x.starts_with("(3) "))
            .expect("step 3");
        assert_eq!(l[at + 1], DESTINATION_KINDS, "{e}");
        assert!(
            l[at + 2].starts_with("  the @") || l[at + 2].starts_with("  the 2 of @"),
            "{e}"
        );
        assert_eq!(e.matches("check DESTINATION before").count(), 1, "{e}");
        assert!(!out(&o).contains("check DESTINATION"), "stdout");
    }
}

#[test]
fn m11_member_for_spend_test_networks_no_destination_kinds() {
    for n in [Network::Testnet, Network::Signet, Network::Regtest] {
        let o = member_es(&oh(&["keep shift:+1"]).network(n), 0, 0, &["--for-spend"]);
        code(&o, 0);
        let e = err(&o);
        assert!(e.contains("\n(3) sweep with `sendall`"), "{e}");
        assert!(!e.contains("check DESTINATION"), "{n:?}: {e}");
    }
}
