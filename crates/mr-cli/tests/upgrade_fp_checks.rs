//! `mr upgrade` refuses a master fingerprint that the seats' own keys and
//! paths disprove, and says the one it could not check (errata E135);
//! `mr verify` takes a right seed beside the plate of a keyed seat that the
//! card declares `00000000` for (errata E136), and the records of two such
//! seats at one path (E137). Public test seeds, testnet only.

use mr_codec::corpus_m10a::SeedSpec;

use crate::jf8_e_pr69::{card_fp, full, text};
use crate::jf8_f_pr70::{DEAD, ZERO, fp_a, fp_b};
use crate::m11_common::{code, has, lacks, mr, seeds_arg};
use crate::m13b_common::{self, Paths, Up};

/// Asserts a refusal with `want`, exit 2, before any card or kit line.
#[track_caller]
fn refused(o: &std::process::Output, want: &str) {
    code(o, 2);
    let t = text(o);
    assert!(t.contains(want), "{t}");
    assert!(!t.contains("card:"), "no card: {t}");
    assert!(!t.contains("kit "), "no kit: {t}");
}

const DOUBT: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

/// `wsh(sortedmulti(2,@0,@1))` at one path, both seats keyed.
fn one_path() -> Up {
    let mut u = Up::new("wsh(sortedmulti(2,@0,@1))")
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E139).
    u.accept_letters()
}

/// `u` with seat `i`'s record written with fingerprint `f`.
fn record_says(u: &mut Up, i: u8, f: &str) {
    let r = u.record(i);
    u.record_over.insert(i, format!("[{f}{}", &r[9..]));
}

#[test]
fn ufp_xpubs_own_fingerprint_refused() {
    let own = full().xpub(0).fingerprint();
    let want = format!(
        "mr: seat @0: this card would declare master fingerprint {own}, but that is the fingerprint of the seat's own xpub, which is not the master key: its path is m/48'/1'/0'/2'. A signer finds its key by the master fingerprint; {DOUBT}"
    );
    // The md1 keys the seat.
    let mut u = full();
    u.fp_over.insert(0, Some(own.to_bytes()));
    refused(&u.run(), &want);
    // It does not, and the seat's record says the same.
    let mut k = u.clone();
    k.keyed = vec![1];
    record_says(&mut k, 0, &own.to_string());
    k.witness = m13b_common::W::Funded {
        index: 0,
        change: false,
    };
    refused(&k.run(), &want);
    // A card that declares no fingerprint declares no wrong one.
    let mut n = full();
    n.md1_fps = false;
    n.keys_for_keyed = vec![0];
    record_says(&mut n, 0, &own.to_string());
    let consent = ["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"];
    let o = n.with(&["--no-fingerprints"]).with(&consent).run();
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), None);
}

#[test]
fn ufp_one_fingerprint_two_keys_refused() {
    // Seat @1's fingerprint copied to seat @0, and one letter for both.
    let mut u = one_path().roles(&["alice=creator", "bob=cosigner:B"]);
    u.fp_over.insert(0, Some(fp_b().to_bytes()));
    u.seat_map_off = true;
    refused(
        &u.with(&["--seat-map", "B,B"]).run(),
        &format!(
            "mr: seats @0 and @1: this card would declare master fingerprint {} for both, at one path, m/48'/1'/0'/2', but their keys differ, and one seed has one key at one path: the fingerprint is wrong for at least one of them; {DOUBT}",
            fp_b()
        ),
    );
    // Control: the honest md1.
    let o = one_path().run();
    code(&o, 0);
    assert_eq!(
        (card_fp(&o, 0), card_fp(&o, 1)),
        (Some(fp_a()), Some(fp_b()))
    );
    // Two paths: one seed may hold both seats, and nothing disproves it.
    let mut u = one_path()
        .roles(&["alice=creator:A"])
        .with(&["--same-seed"]);
    u.paths = Paths::PerSeat;
    u.owners[1] = u.owners[0].clone();
    code(&u.run(), 0);
}

#[test]
fn ufp_unchecked_record_at_keyed_seat_is_said() {
    // The md1 keys seat @0 and declares no fingerprints: the card takes the
    // one the seat's record says.
    let mut u = full();
    u.md1_fps = false;
    u.keys_for_keyed = vec![0, 1];
    record_says(&mut u, 0, "deadbeef");
    let line = "seat 0: the md1 declares no fingerprint here, the key given for it says deadbeef, and nothing in this run checks that: its holder's check below is the only check";
    let o = u.run();
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), Some(DEAD.into()));
    has(&o, line);
    // The seat's seed given: the card takes the seed's, and no such line.
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u.with(&["--seeds", &a]).run();
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), Some(fp_a()));
    lacks(&o, "seat 0: the md1 declares no fingerprint here");
}

/// `mr verify` of the card in `o` with `rest`.
fn verify(o: &std::process::Output, rest: &[&str]) -> std::process::Output {
    let mut a = vec!["verify".to_owned()];
    a.extend(m13b_common::card_of(o));
    a.extend(["--network", "testnet"].map(str::to_owned));
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

#[test]
fn ufp_zero_keyed_seat_takes_its_seed_beside_its_plate() {
    let mut u = full();
    u.fp_over.insert(0, Some(ZERO));
    let seeds = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let record = format!("[00000000/{}]{}", u.path(0), u.xpub(0));
    let o = u.run();
    code(&o, 0);
    // The seeds alone: `00000000` seats none, and the refusal asks for the
    // seat's plate.
    let v = verify(&o, &["--seeds", &seeds]);
    code(&v, 2);
    has(&v, "give the seat's mk1 plate");
    // Given it, the right card passes.
    let v = verify(&o, &["--seeds", &seeds, "--keys", &record]);
    code(&v, 0);
    lacks(&v, "the card's seat map is wrong");
    // A card with another letter there is still refused.
    let mut w = u.roles(&["alice=creator:C", "bob=cosigner:B"]);
    w.seat_map_off = true;
    let o = w.with(&["--seat-map", "C,B"]).run();
    code(&o, 0);
    let v = verify(&o, &["--seeds", &seeds, "--keys", &record]);
    code(&v, 1);
    has(
        &v,
        "derives seat 0's key, but the card gives seat 0 letter C: the card's seat map is wrong for this seat",
    );
}

#[test]
fn ufp_zero_keyed_seat_takes_its_seed_in_recovery() {
    // The recovery verbs refuse no seed here (`verify` asks for the plate):
    // the seed whose letter the card gives the seat agrees with the card's
    // xpub, and the card is right.
    let mut u = full();
    u.fp_over.insert(0, Some(ZERO));
    let run = |o: &std::process::Output, verb: &str, seeds: &str| {
        let mut a = vec![verb.to_owned()];
        a.extend(m13b_common::card_of(o));
        a.extend(["--network", "testnet", "--seeds", seeds].map(str::to_owned));
        if verb == "member" {
            a.extend(["--epoch", "0", "--slot", "0", "--for-spend"].map(str::to_owned));
        }
        a.extend(crate::m11_common::tip_args());
        mr(&a)
    };
    let (a, both) = (
        seeds_arg(&[&u.owners[0]]),
        seeds_arg(&[&u.owners[0], &u.owners[1]]),
    );
    let o = u.run();
    code(&o, 0);
    for (verb, s) in [("member", &a), ("member", &both), ("export", &both)] {
        let v = run(&o, verb, s);
        code(&v, 0);
        lacks(&v, "the card's seat map is wrong");
    }
    // The control: another letter there is said, and the seat still filled.
    let mut w = u.roles(&["alice=creator:C", "bob=cosigner:B"]);
    w.seat_map_off = true;
    let o = w.with(&["--seat-map", "C,B"]).run();
    code(&o, 0);
    for (verb, s) in [("member", &a), ("member", &both), ("export", &both)] {
        let v = run(&o, verb, s);
        code(&v, 0);
        has(
            &v,
            "derives seat 0's key, but the card gives seat 0 letter C: the card's seat map is wrong for this seat",
        );
    }
}

#[test]
fn ufp_zero_records_on_one_path_seat_by_their_keys() {
    let mut u = Up::new("wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))")
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E139).
    u = u.accept_letters();
    u.fp_over.insert(0, Some(ZERO));
    u.fp_over.insert(1, Some(ZERO));
    let seeds = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let r = |i: u8| format!("[00000000/{}]{}", u.path(i), u.xpub(i));
    let at = |i: u8, k: u8| format!("@{i}={}", r(k));
    let o = u.run();
    code(&o, 0);
    // The records `upgrade` prints for `mr verify`, run as printed.
    let t = text(&o);
    let line = t
        .lines()
        .find(|l| l.starts_with("from now on, in the stored numbering, for `mr verify`"))
        .unwrap();
    let mut printed = line.split_once("--keys ").unwrap().1.split('"');
    let mut next = || printed.nth(1).unwrap().to_owned();
    let printed = [next(), next()];
    assert!(printed[1].starts_with("@1=[00000000/"), "{line}");
    // Then the holders' own records, bound, in order and out of order.
    for keys in [printed, [at(0, 0), at(1, 1)], [r(0), r(1)], [r(1), r(0)]] {
        let v = verify(&o, &["--seeds", &seeds, "--keys", &keys[0], &keys[1]]);
        code(&v, 0);
        let v = verify(&o, &["--keys", &keys[0], &keys[1]]);
        lacks(&v, "is not it");
    }
    // A record bound to the other seat is refused as before.
    let v = verify(&o, &["--seeds", &seeds, "--keys", &at(0, 1), &at(1, 0)]);
    code(&v, 1);
    has(
        &v,
        "seat 0: the card carries its xpub, and record 1 is not it: record 1 is exactly seat @1's key",
    );
    // So is a key that is no seat's.
    let other = Up::new("wsh(sortedmulti(2,@0,@1,@2))").xpub(2);
    let wrong = format!("[00000000/{}]{other}", u.path(0));
    let v = verify(&o, &["--seeds", &seeds, "--keys", &wrong, &r(1)]);
    code(&v, 1);
    has(
        &v,
        "seat 0: the card carries its xpub and record 1 derives another",
    );
}

/// A card of three seats at one path that keys seat 1 alone and declares
/// `00000000` for seats 1 and 2: `upgrade`'s output, the seats' records with
/// that value, and the inputs.
fn zero_keyed_beside_unkeyed() -> (std::process::Output, [String; 3], Up) {
    let mut u = Up::new("wsh(sortedmulti(2,@0,@1,@2))");
    u.paths = Paths::Shared;
    u.keyed = vec![1];
    u.fp_over.insert(1, Some(ZERO));
    u.fp_over.insert(2, Some(ZERO));
    u.no_key = vec![2];
    let r = [0, 1, 2].map(|i| format!("[00000000/{}]{}", u.path(i), u.xpub(i)));
    let at2 = format!("@2={}", r[2]);
    u.extra.extend(
        [
            "--same-seed",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
            "--keys",
            at2.as_str(),
        ]
        .map(str::to_owned),
    );
    let o = u.run();
    code(&o, 0);
    (o, r, u)
}

#[test]
fn ufp_zero_record_of_an_unkeyed_seat_beside_a_keyed_one() {
    let (o, r, u) = zero_keyed_beside_unkeyed();
    let at = |i: usize, k: usize| format!("@{i}={}", r[k]);
    // The records `upgrade` prints for `mr verify`, run as printed.
    let t = text(&o);
    let line = t
        .lines()
        .find(|l| l.starts_with("from now on, in the stored numbering, for `mr verify`"))
        .unwrap();
    let mut printed = line.split_once("--keys ").unwrap().1.split('"');
    let mut next = || printed.nth(1).unwrap().to_owned();
    let printed = [next(), next(), next()];
    assert!(printed[2].starts_with("@2=[00000000/"), "{line}");
    let seeds = seeds_arg(&[&u.owners[0], &u.owners[1], &u.owners[2]]);
    let keys = ["--keys", &printed[0], &printed[1], &printed[2]];
    code(&verify(&o, &keys), 0);
    code(&verify(&o, &[&["--seeds", &seeds][..], &keys].concat()), 0);
    // The holder of seat 2 alone, with their seed and the record that the
    // letter line asks for, which no `@2=` binds.
    let mine = seeds_arg(&[&u.owners[2]]);
    let v = verify(&o, &["--seeds", &mine, "--keys", &r[2]]);
    lacks(&v, "deposit nothing");
    has(&v, "record 1 → seat @2");
    // A key that is not seat 1's is refused there as before: bound to it,
    // or with nothing that shows whose it is.
    for keys in [at(1, 2), at(1, 0), r[2].clone(), r[0].clone()] {
        let v = verify(&o, &["--keys", &keys]);
        code(&v, 1);
        has(&v, "seat 1: the card carries its xpub");
    }
    let v = verify(&o, &["--seeds", &mine, "--keys", &r[0]]);
    code(&v, 1);
}

/// A card of `u` with the letters `typed`, all of them consented to.
fn typed_card(mut u: Up, typed: &str) -> std::process::Output {
    let mut roles: Vec<&str> = typed.split(',').collect();
    roles.sort_unstable();
    roles.dedup();
    u.roles = Some(vec![format!("alice=creator:{}", roles.join(","))]);
    u.seat_map_off = true;
    let n = u.n();
    let mut u = u.with(&["--seat-map", typed, "--same-seed"]);
    for i in 0..n {
        u = u.with(&["--accept-typed-letter", &format!("@{i}")]);
    }
    let o = u.run();
    code(&o, 0);
    o
}

#[test]
fn ufp_seed_that_fits_a_seat_of_another_letter_is_refused() {
    // One seed (letter B) at seats 0 and 1, whose fingerprints are 0: the
    // seed fills or confirms the seat of its letter, and derives the key of
    // the other one too, whose letter was typed wrong.
    for keyed in [vec![], vec![0], vec![0, 1]] {
        let mut u = Up::new("wsh(multi(2,@0,@1,@2))");
        u.owners[0] = u.owners[1].clone();
        u.keyed = keyed;
        for i in [0, 1] {
            u.fp_over.insert(i, Some(ZERO));
            let r = format!("[00000000/{}]{}", u.path(i), u.xpub(i));
            u.record_over.insert(i, r);
        }
        let mine = seeds_arg(&[&u.owners[0]]);
        let keys: Vec<String> = (0..3).map(|i| format!("@{i}={}", u.record(i))).collect();
        let args = ["--seeds", &mine, "--keys", &keys[0], &keys[1], &keys[2]];
        for (typed, seat) in [("E,B,C", 0), ("B,E,C", 1)] {
            let v = verify(&typed_card(u.clone(), typed), &args);
            code(&v, 1);
            has(&v, "seed 1 (letter B, fp ");
            has(
                &v,
                &format!(
                    "derives seat {seat}'s key, but the card gives seat {seat} letter E: the card's seat map is wrong for this seat; re-engrave the card before any deposit"
                ),
            );
        }
        code(&verify(&typed_card(u, "B,B,C"), &args), 0);
    }
    // Two seeds of letter B, no fingerprints: the seed that the card's key
    // sets aside is the one of the seat with the wrong letter.
    let mut u = Up::new("wsh(multi(2,@0,@1))").fully_keyed();
    u.md1_fps = false;
    u.owners[0] = SeedSpec::tag(1, "second");
    let u = u.with(&["--no-fingerprints"]);
    let both = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let v = verify(&typed_card(u, "B,E"), &["--seeds", &both]);
    code(&v, 1);
    has(
        &v,
        "derives seat 1's key, but the card gives seat 1 letter E",
    );
}

#[test]
fn ufp_record_of_another_seat_at_the_path_is_not_blamed_on_the_card() {
    // A right card, two unkeyed seats at one path: seat 0's record given for
    // seat 1 by mistake, beside seat 0's seed.
    let mut u = Up::new("wsh(sortedmulti(2,@0,@1))");
    u.paths = Paths::Shared;
    let mine = seeds_arg(&[&u.owners[0]]);
    let right = format!("@1={}", u.record(1));
    let wrong = format!("{}{}", &right[..12], &u.record(0)[9..]);
    let o = typed_card(u, "A,B");
    let v = verify(&o, &["--seeds", &mine, "--keys", &wrong]);
    code(&v, 1);
    has(
        &v,
        "derives seat 1's key, but the card gives seat 1 letter B: the plate or record given for seat 1 is seat 0's, or the card's seat map is wrong for seat 1; run this again with seat 1's own plate or record, given as `@1=`, and if it says the same, re-engrave the card before any deposit",
    );
    // What the text says to do, with the right record.
    code(&verify(&o, &["--seeds", &mine, "--keys", &right]), 0);
}

#[test]
fn ufp_accept_typed_letter_help_says_the_risk() {
    for verb in ["create", "upgrade"] {
        let o = mr(&[verb.to_owned(), "--help".to_owned()]);
        code(&o, 0);
        let t = text(&o).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            t.contains(
                "Admit a typed letter nothing confirms where a wrong one cannot be corrected at recovery: on a card without fingerprints, or at a seat the card declares `00000000` for and does not key"
            ),
            "{t}"
        );
    }
}
