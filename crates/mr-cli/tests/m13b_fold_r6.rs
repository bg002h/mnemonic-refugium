//! The M13b whole-diff review r6 fold (`agent-reports/whole-diff-mr-M13b-r6.md`):
//!
//! - I-1 (r6): the hot/cold guardrail reads the keys that fill a path's
//!   undistinguished seats of a given `mr1` card: the hot child that
//!   derives one of them is refused on those seats (as undecidable when
//!   the card's hot seat is among them), and parent confirmation names
//!   `@i=` rather than `--sibling-keys` when the hot seat's key is among
//!   them.
//! - I-2 (r6): a declared `00000000` is an unknown fingerprint wherever a
//!   seat's key is unknown: the (seed letter, origin path) test, else the
//!   undecidable refusal, runs on it; an equal `00000000` pair is no
//!   longer "the same master fingerprint"; the history readers and the
//!   letter-reuse warnings read it the same way.
//! - m-1: the keys at a path fill only the seats they may be; a set of
//!   keys that cannot each take a seat of its own gets its own text.
//! - n-1: rule D's pass-1 branch.
//! - The `create` forms are M13a rows added by this fold.
//!
//! Every seed is a public test seed (see `m13b_common`); the hot child's
//! words go to stderr's seed-print channel only, and no test prints or
//! snapshots any words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{Cr, line_starting, ok, record_of};
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// `flag <card> --sibling-keys <keys…>`.
fn given(flag: &str, card: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), card.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// Runs `upgrade` `u` with `sibling` in place of its sibling answer.
fn run_with(u: &Up, sibling: Vec<String>) -> std::process::Output {
    let mut u = u.clone();
    u.sibling = sibling;
    u.run()
}

/// Runs `create` `c` with `sibling` in place of its sibling answer.
fn create_with(c: &Cr, sibling: Vec<String>, stdin: &str) -> std::process::Output {
    let mut run = c.clone();
    run.sibling = sibling;
    run.run_in(stdin)
}

/// Refused (exit 2, errata E105), nothing issued nor listed, and the keys' text not
/// echoed.
#[track_caller]
fn refused(o: &std::process::Output, keys: &[String]) {
    code(o, 2);
    lacks(o, "card:");
    lacks(o, "bundle list");
    for k in keys {
        if let Some(x) = k.split(']').nth(1) {
            lacks(o, x);
        }
    }
}

/// The minted card's strings and set id.
#[track_caller]
fn mint(u: &Up) -> (Vec<String>, String) {
    let o = u.run_in(DEV);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (card_of(&o), id)
}

/// `record` with its origin fingerprint written `fp`.
fn with_fp(record: &str, fp: &str) -> String {
    let end = record.find('/').unwrap();
    format!("[{fp}{}", &record[end..])
}

/// The owner-heir preset with `--hot @0 --hot-child A:24 --first-hot-child
/// A` (seed A fills no seat), every seat at round 1: its hot child is
/// child 24/0 of seed A (`m13a_common::TAG`), letter C.
fn oh_hot_first() -> Cr {
    let mut c = Cr::preset("owner-heir")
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
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// An `mr1` card without fingerprints, a 2-of-3 with every seat at `at`,
/// minted by `upgrade`: its seats hold `owners` (some order of them that
/// mints), their letters typed.
fn shared_no_fps(owners: &[SeedSpec; 3], at: Paths) -> Up {
    let perms = [
        [0usize, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for p in perms {
        let mut u = Up::new(MULTI);
        u.paths = at.clone();
        u.md1_fps = false;
        u.owners = p.iter().map(|&k| owners[k].clone()).collect();
        let u = u.with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
        if u.run().status.code() == Some(0) {
            return u;
        }
    }
    panic!("no order of the owners mints");
}

// ------------------------------------------------------------------- I-1

#[test]
fn m13a_create_hot_child_on_filled_seat_refused() {
    // Review r6 I-1, the probe: a given `mr1` card without fingerprints,
    // a 2-of-3 on `m/48'/1'/0'/2'`, one of whose cold seats holds child
    // 24/0 of seed A, the hot child `create` takes. Its three keys given
    // unbound fill the path's undistinguished seats; the child derives one
    // of them, and none of those seats is the card's hot seat (it has
    // none): refused, in either order, as with the keys bound. Without
    // keys, the letter-only print.
    let u = shared_no_fps(
        &[
            SeedSpec::tag(0, "other"),
            SeedSpec::tag(1, "other"),
            SeedSpec::child(0, m13a_common::TAG, 24, 0),
        ],
        Paths::Shared,
    );
    let (card, id) = mint(&u);
    let seat = (0..3u8)
        .find(|&i| u.owners[usize::from(i)].seed().unwrap().letter() == 2)
        .expect("the child's seat");
    let text = format!(
        "hot child 24/0 of seed A fills set {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat; let the search take another child"
    );
    let c = oh_hot_first();
    for keys in [
        vec![u.record(0), u.record(1), u.record(2)],
        vec![u.record(2), u.record(0), u.record(1)],
        (0..3u8).map(|i| format!("@{i}={}", u.record(i))).collect(),
    ] {
        let o = create_with(&c, given("--sibling", &card, &keys), DEV);
        refused(&o, &keys);
        has(&o, &text);
    }
    let o = create_with(&c, given("--sibling", &card, &[]), DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "warning: the hot child's letter C fills set {id}'s seat @{seat}: if that seat's seed is this child's words, stop"
        ),
    );
}

#[test]
fn m13b_fold_r6_hot_child_on_filled_seat_refused() {
    // Review r6 I-1, the `upgrade` form: the owner-heir md1 whose seat @0
    // is the hot child of seed A, and a given `mr1` card without
    // fingerprints on another shared path, one of whose cold seats holds
    // that child; its keys given unbound, in either order: refused.
    let u = Up::new(OH)
        .hot(0, SeedSpec::tag(0, m13b_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    let i = u.hot.as_ref().unwrap().index;
    let s = shared_no_fps(
        &[
            SeedSpec::tag(3, "other"),
            SeedSpec::tag(4, "other"),
            SeedSpec::child(0, m13b_common::TAG, 24, i),
        ],
        Paths::SharedAt("m/48'/1'/5'/2'".parse().unwrap()),
    );
    let (card, id) = mint(&s);
    let child_letter = u.seed(0).letter();
    let seat = (0..3u8)
        .find(|&k| s.seed(k).letter() == child_letter)
        .expect("the child's seat");
    for keys in [
        vec![s.record(0), s.record(1), s.record(2)],
        vec![s.record(1), s.record(2), s.record(0)],
    ] {
        let mut run = u.clone();
        run.sibling = given("--bundle-card", &card, &keys);
        let o = run.run_in(DEV);
        refused(&o, &keys);
        has(
            &o,
            &format!(
                "hot child 24/{i} of seed A fills set {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat"
            ),
        );
    }
}

/// A 2-of-2 with a hot branch.
const HOT_BRANCH: &str = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))";

/// A [`HOT_BRANCH`] `mr1` card on `m/48'/1'/0'/2'` without fingerprints
/// whose hot seat @2 holds a child of seed A (`m13a_common::TAG`) and whose
/// cold seats hold seeds B and C, in the order that the heir's
/// canonical-order seating rule accepts.
fn shared_hot_sibling() -> Up {
    let hot = 2u8;
    for n in 0..8 {
        for swap in [false, true] {
            let mut u = Up::new(HOT_BRANCH);
            let cold: Vec<usize> = (0..3).filter(|&k| k != usize::from(hot)).collect();
            let (b, c) = if swap {
                (cold[1], cold[0])
            } else {
                (cold[0], cold[1])
            };
            u.owners[b] = SeedSpec::tag(1, &format!("m13b-r6-b{n}"));
            u.owners[c] = SeedSpec::tag(2, &format!("m13b-r6-c{n}"));
            let mut u = u
                .hot(hot, SeedSpec::tag(0, m13a_common::TAG))
                .roles(&["alice=creator:A,B,C"])
                .with(&[
                    "--no-fingerprints",
                    "--accept-typed-letter",
                    &format!("@{b}"),
                    "--accept-typed-letter",
                    &format!("@{c}"),
                ]);
            u.paths = Paths::Shared;
            u.md1_fps = false;
            if u.run_in(DEV).status.code() == Some(0) {
                return u;
            }
        }
    }
    panic!("no seat order mints");
}

#[test]
fn m13a_create_unconfirmed_filled_hot_seat_text() {
    // Review r6 I-1 (`confirm`): a given card whose hot seat's key is one
    // of the keys given unbound for its path is not confirmed by them;
    // the own-card question's "no" prints that they must be bound, not
    // that they must be passed; `--hot-on` of it is refused with the same
    // remedy.
    let u = shared_hot_sibling();
    let i = u.hot.as_ref().unwrap().index;
    let (card, id) = mint(&u);
    let keys = vec![u.record(1), u.record(2), u.record(0)];
    let c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    let first = c.clone().with(&["--first-hot-child", "A"]);
    let o = create_with(
        &first,
        given("--sibling", &card, &keys),
        "no\nAlice's phone\n",
    );
    ok(&o);
    has(
        &o,
        &format!(
            "set {id}'s hot parent A is unconfirmed as this seed: its index {i} is used as a floor; its `--sibling-keys` fill its hot seat's origin path without telling which seat each is: {POINTER}"
        ),
    );
    lacks(&o, "pass its `--sibling-keys` to confirm");
    let o = create_with(
        &c.with(&["--hot-on", &id]),
        given("--sibling", &card, &keys),
        "yes\nAlice's phone\n",
    );
    refused(&o, &keys);
    has(
        &o,
        &format!(
            "cannot confirm the hot child of set {id}: its `--sibling-keys` fill its hot seat's origin path without telling which seat each is: {POINTER}"
        ),
    );
}

// ------------------------------------------------------------------- I-2

/// Another wallet on `u`'s template and paths sharing its @0 seed, its
/// md1 declaring `00000000` for seat @0.
fn zero_declared_other(u: &Up) -> (Up, Vec<String>) {
    let mut other = u.clone();
    other.owners[1] = SeedSpec::tag(1, "m13b-r6-other");
    let mut d = other.descriptor();
    let fps = d.tlv.fingerprints.clone().unwrap();
    d.tlv.fingerprints = Some(
        fps.iter()
            .map(|(i, f)| (*i, if *i == 0 { [0u8; 4] } else { *f }))
            .collect(),
    );
    let s = md1_strings(&d);
    (other, s)
}

/// The undecidable refusal of a given md1's seat @0.
fn cannot_tell(o: &std::process::Output, flag: &str, path: &str) {
    has(
        o,
        &format!(
            "'s seat @0 ({flag}) and this card's seat @0 are both at {path}: cannot tell whether these share keys; pass the sibling's keys with `--sibling-keys`"
        ),
    );
}

#[test]
fn m13b_fold_r6_zero_declared_md1_collision_tested() {
    // Review r6 I-2, the probe table (`upgrade`): another wallet's md1
    // sharing this card's seat @0 seed and origin path, declaring
    // `00000000` for its @0, no key of @0 given: the declared fingerprint
    // decides nothing, and an md1 has no seat letters, so the seat is
    // refused as undecidable; per-seat and shared paths, as `--sibling`
    // and as `--bundle-card`, and with its @1 key given (identified by
    // its fingerprint). Never issued nor listed.
    for shared in [false, true] {
        let mut u0 = Up::new(OH);
        if shared {
            u0.paths = Paths::Shared;
            // Letters typed at one path (errata E-LTR-1).
            u0 = u0.accept_letters();
        }
        let path = format!("m/{}", u0.path(0));
        let (other, s) = zero_declared_other(&u0);
        for flag in ["--sibling", "--bundle-card"] {
            let o = run_with(&u0, given(flag, &s, &[]));
            refused(&o, &[]);
            cannot_tell(&o, flag, &path);
        }
        let keys = vec![other.record(1)];
        let o = run_with(&u0, given("--sibling", &s, &keys));
        refused(&o, &keys);
        cannot_tell(&o, "--sibling", &path);
    }
}

#[test]
fn m13a_create_zero_declared_md1_collision_tested() {
    // Review r6 I-2, the probe table (`create`, an M13a row added by the
    // M13b r6 fold): the same md1 on the new card's seat @0 path, as
    // `--sibling` and as `--bundle-card`: refused as undecidable.
    let c = Cr::new(m13a_common::MULTI);
    let at: bitcoin::bip32::DerivationPath = c.path(0).parse().expect("path");
    let mut sib = Up::new(OH);
    sib.paths = Paths::SharedAt(at);
    sib.network = c.network;
    sib.owners[0] = c.owners[0].clone();
    let (_, s) = zero_declared_other(&sib);
    for flag in ["--sibling", "--bundle-card"] {
        let o = create_with(&c, given(flag, &s, &[]), "");
        refused(&o, &[]);
        cannot_tell(&o, flag, &c.path(0));
    }
}

#[test]
fn m13b_fold_r6_zero_declared_mr1_same_letter_collides() {
    // Review r6 I-2, the `mr1` case: a sibling minted from a `[00000000/…]`
    // record for its @0, whose @0 is this card's @0 seed with letter A at
    // the same path: the (seed letter, origin path) test applies, a
    // collision, as `--sibling` and as `--bundle-card`.
    let mut u0 = Up::new(OH);
    u0.md1_fps = false;
    u0.record_over.insert(0, with_fp(&u0.record(0), "00000000"));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes): a typed
    // letter at a seat the card declares `00000000` for and does not key
    // needs `--accept-typed-letter`.
    u0.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let (card, _) = mint(&u0);
    let mut u1 = Up::new(OH);
    u1.owners[1] = SeedSpec::tag(1, "m13b-r6-other");
    for flag in ["--sibling", "--bundle-card"] {
        let o = run_with(&u1, given(flag, &card, &[]));
        refused(&o, &[]);
        has(
            &o,
            "'s seat @0 (the same seed letter at the same origin path): one key on two cards",
        );
    }
}

#[test]
fn m13b_fold_r6_zero_pair_not_same_fingerprint() {
    // Review r6 I-2: this card's seat @0 and a given `mr1` card's seat @0,
    // at one path, both declaring `00000000`, are not "the same master
    // fingerprint": their seeds (letters A and C) differ, and nothing
    // collides.
    let mut s = Up::new(OH);
    s.owners = vec![SeedSpec::tag(2, "m13b-r6-z"), SeedSpec::tag(3, "m13b-r6-z")];
    s.md1_fps = false;
    s.record_over.insert(0, with_fp(&s.record(0), "00000000"));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes): a typed
    // letter at a seat the card declares `00000000` for and does not key
    // needs `--accept-typed-letter`.
    s.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let (card, _) = mint(&s);
    let mut u = Up::new(OH);
    u.md1_fps = false;
    u.record_over.insert(0, with_fp(&u.record(0), "00000000"));
    u.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = run_with(&u, given("--sibling", &card, &[]));
    ok(&o);
    lacks(&o, "the same master fingerprint");
    lacks(&o, "collides");
}

#[test]
fn m13a_create_letter_reuse_zero_fingerprint() {
    // Review r6 I-2, the letter-reuse sweep (an M13a row added by the M13b
    // r6 fold): a given `mr1` card whose seat @1 (letter B) declares
    // `00000000`: the new card's seat of letter B gets the letter-only
    // warning, not "another seed".
    let mut s = Up::new(OH);
    s.md1_fps = false;
    s.record_over.insert(1, with_fp(&s.record(1), "00000000"));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes): a typed
    // letter at a seat the card declares `00000000` for and does not key
    // needs `--accept-typed-letter`.
    s.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let (card, id) = mint(&s);
    let c = Cr::new(m13a_common::OH).with(&["--delta-blocks", "52560"]);
    let o = create_with(&c, given("--sibling", &card, &[]), "");
    ok(&o);
    has(
        &o,
        &format!(
            "has letter B, as set {id}'s seat @1: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter B"
        ),
    );
    lacks(&o, &format!("as set {id}'s seat @1, which is another seed"));
}

#[test]
fn m13a_create_hot_child_zero_fingerprint_seat() {
    // Review r6 I-2, the history readers (an M13a row added by the M13b r6
    // fold): a given `mr1` card whose seat @2, of the hot child's letter
    // C, declares `00000000`: nothing decides that seat, so the guard's
    // letter-only print stands, and the "another seed" warning is not
    // given.
    let mut s = Up::new(MULTI);
    s.owners = vec![
        SeedSpec::tag(0, "m13b-r6-z"),
        SeedSpec::tag(1, "m13b-r6-z"),
        SeedSpec::tag(2, "m13b-r6-z"),
    ];
    s.md1_fps = false;
    s.record_over.insert(2, with_fp(&s.record(2), "00000000"));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes): a typed
    // letter at a seat the card declares `00000000` for and does not key
    // needs `--accept-typed-letter`.
    s.extra
        .extend(["--accept-typed-letter".to_owned(), "@2".to_owned()]);
    let (card, id) = mint(&s);
    let o = create_with(&oh_hot_first(), given("--sibling", &card, &[]), DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "warning: the hot child's letter C fills set {id}'s seat @2: if that seat's seed is this child's words, stop"
        ),
    );
    lacks(
        &o,
        &format!("which set {id} uses for seat @2 with another seed"),
    );
}

#[test]
fn m13a_create_crosscard_impossible_zero_fingerprints() {
    // Review r6 I-2, `crosscard_impossible` (an M13a row added by the M13b
    // r6 fold; trigger and text changed by §9 Q39): a given md1 on other
    // paths declaring `00000000` for every seat, no `--sibling-keys`, on a
    // run given `--hot-child`: `00000000` decides nothing, so every seat
    // is listed.
    let u = Up::new(OH);
    let mut d = u.descriptor();
    let fps = d.tlv.fingerprints.clone().unwrap();
    d.tlv.fingerprints = Some(fps.iter().map(|(i, _)| (*i, [0u8; 4])).collect());
    let o = create_with(
        &oh_hot_first(),
        given("--sibling", &md1_strings(&d), &[]),
        DEV,
    );
    ok(&o);
    let id = if d.is_wallet_policy() {
        policy_id(&d)
    } else {
        template_id(&d)
    };
    assert!(
        has_line(
            &o,
            &format!(
                "the cross-card hot/cold check was not possible for md1 {}'s seats @0 and @1: no fingerprints and no `--sibling-keys` tie them to the hot child (§5c)",
                &id[..8]
            )
        ),
        "in:\n{}",
        all(&o)
    );
}

// ------------------------------------------------------------------- m-1

/// Another wallet on `u0`'s shared 2-of-3, whose md1 declares only seat
/// @2's fingerprint.
fn partial_tlv(u0: &Up) -> (Up, Vec<String>) {
    let mut other = u0.clone();
    other.owners = vec![
        SeedSpec::tag(3, "m13b-r6-x"),
        SeedSpec::tag(4, "m13b-r6-x"),
        SeedSpec::tag(5, "m13b-r6-x"),
    ];
    let mut d = other.descriptor();
    let fps = d.tlv.fingerprints.clone().unwrap();
    d.tlv.fingerprints = Some(fps.into_iter().filter(|(i, _)| *i == 2).collect());
    let s = md1_strings(&d);
    (other, s)
}

#[test]
fn m13b_fold_r6_partial_tlv_fill_open_seats() {
    // Review r6 m-1: the md1 declares only seat @2's fingerprint; the keys
    // of @0 and @1, unbound, may be only those two seats, and fill them:
    // seat @2 is decided by its fingerprint. Nothing collides.
    let mut u0 = Up::new(MULTI);
    u0.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    u0 = u0.accept_letters();
    let (other, s) = partial_tlv(&u0);
    let o = run_with(
        &u0,
        given("--sibling", &s, &[other.record(0), other.record(1)]),
    );
    ok(&o);
    lacks(&o, "may be the key of seat");
}

#[test]
fn m13b_fold_r6_partial_tlv_no_matching_text() {
    // Review r6 m-1: three keys where seat @2's declared fingerprint is
    // none of theirs: they may be only seats @0 and @1, so one of them is
    // not that card's key, and the refusal says so.
    let mut u0 = Up::new(MULTI);
    u0.paths = Paths::Shared;
    let (other, s) = partial_tlv(&u0);
    let path = u0.path(0).to_string();
    let x = SeedSpec::tag(6, "m13b-r6-y").seed().unwrap();
    let keys = vec![
        other.record(0),
        record_of(&x, &path, u0.network),
        other.record(1),
    ];
    let o = run_with(&u0, given("--sibling", &s, &keys));
    refused(&o, &keys);
    lacks(&o, "may be the key of seat");
    has(
        &o,
        "`--sibling-keys`: record 1, record 2 and record 3 at m/48'/1'/0'/2' cannot each be the key of a seat of their own on `--sibling` value 1: they may be the keys of seat @0 or @1 only (a seat that declares a master fingerprint takes only a key that carries it); one of them is not that card's key",
    );
}

// ------------------------------------------------------------------- n-1

#[test]
fn m13b_fold_r6_fingerprint_seat_tlv_keyed_refused() {
    // Review r6 n-1, rule D's pass-1 branch: an unbound key carrying the
    // master fingerprint the md1 declares for seat @1, which its Pubkeys
    // TLV keys with another key, is refused with the TLV text, not taken
    // for a collision.
    let mut u0 = Up::new(OH);
    u0.paths = Paths::Shared;
    u0.keyed = vec![1];
    let fp = u0.seed(1).master_fingerprint().to_string();
    let third = record_of(
        &SeedSpec::tag(1, "m13b-r6-third").seed().unwrap(),
        &u0.path(1).to_string(),
        u0.network,
    );
    let keys = vec![with_fp(&third, &fp)];
    let o = run_with(&u0, given("--sibling", &u0.md1(), &keys));
    refused(&o, &keys);
    lacks(&o, "collides");
    has(
        &o,
        "`--sibling-keys`: record 1 carries the master fingerprint `--sibling` value 1 declares for seat @1, which `--sibling` value 1 keys in its Pubkeys TLV with another key: a `--sibling-keys` key must be the card's own key for its seat",
    );
}
