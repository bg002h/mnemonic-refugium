//! `mr upgrade` refuses a master fingerprint that the seats' own keys and
//! paths disprove, and says the one it could not check (errata E-UFP-1);
//! `mr verify` takes a right seed beside the plate of a keyed seat that the
//! card declares `00000000` for (errata E-UFP-2), and the records of two such
//! seats at one path (E-UFP-3). Public test seeds, testnet only.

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
    // Letters typed at one path (errata E-LTR-1).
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
fn ufp_zero_records_on_one_path_seat_by_their_keys() {
    let mut u = Up::new("wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))")
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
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
