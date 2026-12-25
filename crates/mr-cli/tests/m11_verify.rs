//! M11 rows for `mr verify` (spec §7 `verify`, §2, §4, §5c) and
//! `--keys-file` (spec §7).
//!
//! Seeds are given as ms1 plates of the public M10a test seeds, never as
//! words, so no output here carries seed words.

use crate::m11_common;

use m11_common::*;
use mr_codec::Network;
use mr_codec::header::OwnMark;

const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

fn verify(fx: &Fx, rest: &[&str]) -> std::process::Output {
    let mut a = args("verify", &fx.strings(), rest);
    a.extend(testnet());
    mr(&a)
}

fn owner(fx: &Fx, i: usize) -> &mr_codec::corpus_m10a::SeedSpec {
    &fx.owners[i]
}

fn seeds(fx: &Fx, seats: &[usize]) -> String {
    let v: Vec<_> = seats.iter().map(|&i| owner(fx, i)).collect();
    seeds_arg(&v)
}

#[test]
fn m11_verify_flag_card() {
    let fx = Fx::new(MULTI);
    let card = fx.card();
    let o = verify(&fx, &[]);
    code(&o, 0);
    has(&o, &format!("set id: {}", card.set_id().to_hex()));
    has(&o, &format!("card digest: {}", card.digest().to_hex()));
    has(&o, "(0, 0) policy id: ");
    // A chunk set is one card.
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    code(&verify(&big, &[]), 0);
    // No card is a usage error; a corrupted one a refusal, never corrected.
    code(&mr(&["verify"]), 64);
}

#[test]
fn m11_verify_print_setid_digest() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let card = fx.card();
    let o = verify(&fx, &[]);
    let text = out(&o);
    assert!(text.contains(&card.set_id().to_hex()), "{text}");
    assert!(text.contains(&card.digest().to_hex()), "{text}");
}

#[test]
fn m11_verify_flag_set_id() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let id = fx.card().set_id().to_hex();
    code(&verify(&fx, &["--set-id", &id]), 0);
    // Case does not matter.
    code(&verify(&fx, &["--set-id", &id.to_uppercase()]), 0);
    // Another set (other deltas) fails.
    let other = Fx::new(OWNER_HEIR).rows(&["keep shift:+2"]);
    let o = verify(&other, &["--set-id", &id]);
    code(&o, 1);
    has(&o, "set id");
    // It does not cover the horizon or the own-wallet field, which verify
    // prints.
    let mut fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    fx.horizon = Some(25);
    fx.own_wallet = Some(vec![OwnMark::Marked {
        open_consent: false,
    }]);
    let o = verify(&fx, &[]);
    code(&o, 0);
    has(&o, "horizon: 25 years");
    has(&o, "own wallet: row 1 (open-consent bit clear)");
    // A malformed id is a usage error.
    code(&verify(&fx, &["--set-id", "xyz"]), 2);
}

#[test]
fn m11_verify_flag_digest() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let d = fx.card().digest().to_hex();
    code(&verify(&fx, &["--digest", &d]), 0);
    // Another engraving of another card fails.
    let other = Fx::new(OWNER_HEIR);
    let o = verify(&other, &["--digest", &d]);
    code(&o, 1);
    has(&o, "card digest");
}

#[test]
fn m11_verify_flag_against() {
    // (0, 0) matches the md1 card, for any deltas.
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let md1 = fx.card().md1_00().unwrap().strings.join(" ");
    code(&verify(&fx, &["--against", &md1]), 0);
    let plain = Fx::new(OWNER_HEIR);
    code(&verify(&plain, &["--against", &md1]), 0);
    // Another wallet's md1 fails.
    let other = Fx::new(MULTI).card().md1_00().unwrap().strings.join(" ");
    let o = verify(&fx, &["--against", &other]);
    code(&o, 1);
    has(&o, "(0, 0)");
    // Not an md1 card: a refusal.
    code(&verify(&fx, &["--against", "md1qqqq"]), 2);
}

#[test]
fn m11_verify_flag_keys() {
    // Every plate: the rule seats them, each seat printed with its check.
    let fx = Fx::new(MULTI);
    let o = verify(&fx, &["--keys", &fx.plate(0), &fx.plate(1), &fx.plate(2)]);
    code(&o, 0);
    for i in 0..3u8 {
        has(&o, &format!("plate {} → seat @{i}, {}", i + 1, fx.sc(i)));
    }
    // Records are keys in verify.
    let o = verify(
        &fx,
        &["--keys", &fx.record(0), &fx.record(1), &fx.record(2)],
    );
    code(&o, 0);
    has(&o, &format!("record 1 → seat @0, {}", fx.sc(0)));
    // A plate for no seat of this card: the rule fails, naming the gap.
    let o = verify(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 2);
    // `@i=` bindings are checked in member's (stored) numbering.
    let b0 = format!("@0={}", fx.plate(0));
    let b1 = format!("@1={}", fx.plate(1));
    let b2 = format!("@2={}", fx.plate(2));
    code(&verify(&fx, &["--keys", &b0, &b1, &b2]), 0);
    let wrong = format!("@2={}", fx.plate(1));
    let wrong1 = format!("@1={}", fx.plate(2));
    let o = verify(&fx, &["--keys", &b0, &wrong1, &wrong]);
    code(&o, 2);
    // A key bound at another seat's path: the path is the reason (errata
    // E51 "fix-list Minors and Nits").
    has(
        &o,
        "plate 2 is at m/270028'/1'/2', not at seat @1's path m/270028'/1'/1'",
    );
    // Not a key at all: a refusal naming the input.
    let o = verify(&fx, &["--keys", "frob"]);
    code(&o, 2);
    has(&o, "key 1");
}

#[test]
fn m11_verify_stub_mismatch_fails() {
    let fx = Fx::new(MULTI);
    let bad = fx.plate_of(0, &owner(&fx, 0).clone(), true, Some([1, 2, 3, 4]));
    let o = verify(&fx, &["--keys", &bad, &fx.plate(1), &fx.plate(2)]);
    code(&o, 1);
    has(&o, "plate 1 carries 01020304");
    has(
        &o,
        &format!(
            "stub is {}",
            bitcoin::hex::DisplayHex::to_lower_hex_string(&fx.stub()[..])
        ),
    );
    has(&o, "re-mint that plate");
    // A surplus plate at a seat's path, beside the plate that carries the
    // card's stub, is set aside and fails nothing.
    let surplus = fx.plate_of(0, &other(0, "surplus"), true, Some([1, 2, 3, 4]));
    let o = verify(
        &fx,
        &["--keys", &fx.plate(0), &surplus, &fx.plate(1), &fx.plate(2)],
    );
    code(&o, 0);
    has(
        &o,
        "plate 2: its stub 01020304 is not this card's (0, 0) stub",
    );
    has(&o, "set aside");
}

#[test]
fn m11_verify_keys_plate_lacks_fp() {
    // A card with fingerprints: a plate without its origin fingerprint
    // fails, at an unkeyed seat…
    let fx = Fx::new(MULTI);
    let bare = fx.plate_of(1, &owner(&fx, 1).clone(), false, None);
    let o = verify(&fx, &["--keys", &fx.plate(0), &bare, &fx.plate(2)]);
    code(&o, 1);
    has(&o, "plate 2 carries no origin fingerprint");
    // …and at a keyed one.
    let keyed = Fx::new(MULTI).keyed(&[1]);
    let bare = keyed.plate_of(1, &owner(&keyed, 1).clone(), false, None);
    let o = verify(&keyed, &["--keys", &keyed.plate(0), &bare, &keyed.plate(2)]);
    code(&o, 1);
    has(&o, "plate 2 carries no origin fingerprint");
    // On a card without fingerprints such a plate is fine.
    let nofp = Fx::new(MULTI).no_fingerprints();
    let plates: Vec<String> = (0..3u8)
        .map(|i| nofp.plate_of(i, &owner(&nofp, usize::from(i)).clone(), false, None))
        .collect();
    let o = verify(&nofp, &["--keys", &plates[0], &plates[1], &plates[2]]);
    code(&o, 0);
}

#[test]
fn m11_verify_shared_origin_path() {
    // Two seats at one origin path (a card `upgrade` issued): the plates
    // are told apart by fingerprint, and the card declaring the seats
    // different fingerprints, no warning (spec PR 50 item (11), journeys r6
    // J5 N4; it was a warning before).
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    let o = verify(&fx, &["--keys", &fx.plate(0), &fx.plate(1), &fx.plate(2)]);
    code(&o, 0);
    lacks(&o, "share the origin path");
}

#[test]
fn m11_verify_flag_seeds() {
    // Seeds seated by §5c precedence; the kit check.
    let fx = Fx::new(MULTI);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2])]);
    code(&o, 0);
    has(&o, "seat @0: confirmed by the Fingerprints TLV");
    // Seeds and plates together: a plate fills first.
    let o = verify(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--keys", &fx.plate(2)],
    );
    code(&o, 0);
    has(&o, &format!("plate 1 → seat @2, {}", fx.sc(2)));
}

#[test]
fn m11_verify_flag_seed_language() {
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1, 2]);
    // An unknown language is a usage error.
    code(
        &verify(&fx, &["--seeds", &s, "--seed-language", "1=klingon"]),
        2,
    );
    // A non-English reading needs its consent.
    let o = verify(&fx, &["--seeds", &s, "--seed-language", "1=french"]);
    code(&o, 8);
    has(&o, "--accept-seed-language 1");
    // English is the default and needs none.
    code(
        &verify(&fx, &["--seeds", &s, "--seed-language", "1=english"]),
        0,
    );
}

#[test]
fn m11_verify_flag_accept_seed_language() {
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1, 2]);
    // With consent the seed is read in French: another seed, which no longer
    // has seat 0's fingerprint.
    let o = verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--seed-language",
            "1=french",
            "--accept-seed-language",
            "1",
        ],
    );
    code(&o, 1);
    lacks(&o, "--accept-seed-language 1");
    has(&o, "seat @0, letter A: no given seed has its fingerprint");
    // A position outside the seeds given is refused.
    let o = verify(&fx, &["--seeds", &s, "--accept-seed-language", "4"]);
    assert_ne!(o.status.code(), Some(0));
}

#[test]
fn m11_verify_vec_a0_keyed_card() {
    // The §5c keyed-card vector (m10a_seat_vec_a0_keyed_card) through the
    // CLI: `--seeds B,C` passes, the card's xpub fills @0.
    let fx = Fx::new(MULTI).keyed(&[0]);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[1, 2])]);
    code(&o, 0);
    has(&o, "seat @0: confirmed by the Pubkeys TLV");
    lacks(&o, "no seed and no plate given");
    // No-fingerprints twin, A′,B,C: refused.
    let a_prime = other(0, "a-prime");
    let nofp = Fx::new(MULTI).keyed(&[0]).no_fingerprints();
    let s = seeds_arg(&[&a_prime, owner(&nofp, 1), owner(&nofp, 2)]);
    let o = verify(&nofp, &["--seeds", &s]);
    code(&o, 1);
    has(
        &o,
        "seat 0: the card carries its xpub and seed 1 derives another",
    );
    // Fingerprint card, A′,B,C: no given seed has seat 0's fingerprint.
    let o = verify(&fx, &["--seeds", &s]);
    code(&o, 1);
    has(&o, "seat @0, letter A: no given seed has its fingerprint");
    // A,B,C passes on the card and on its signet twin.
    code(&verify(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2])]), 0);
    let signet = Fx::new(MULTI).keyed(&[0]).network(Network::Signet);
    let mut a = args(
        "verify",
        &signet.strings(),
        &["--seeds", &seeds(&signet, &[0, 1, 2])],
    );
    a.extend(["--network".to_owned(), "signet".to_owned()]);
    code(&mr(&a), 0);
}

#[test]
fn m11_verify_vec_extra_plate_rehearsal() {
    // Minting's rehearsal for seed L = C: `verify --seeds A,B --keys <every
    // extra plate>` passes, on a card with and without fingerprints (spec
    // §5c, r33 M-1: every extra plate in each run, so each seat of another
    // seed is confirmed by its own plate).
    for fx in [Fx::new(MULTI), Fx::new(MULTI).no_fingerprints()] {
        let plate = |i: u8| {
            fx.plate_of(
                i,
                &owner(&fx, usize::from(i)).clone(),
                fx.fingerprints,
                None,
            )
        };
        let o = verify(
            &fx,
            &[
                "--seeds",
                &seeds(&fx, &[0, 1]),
                "--keys",
                &plate(0),
                &plate(1),
                &plate(2),
            ],
        );
        code(&o, 0);
        has(&o, "plate 3 → seat @2");
        // A plate for C's seat engraved from another seat's line (B's)
        // leaves C's seat empty.
        let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1]), "--keys", &plate(1)]);
        code(&o, 2);
        has(
            &o,
            "seat @2, letter C: no seed and no plate of seat @2 given",
        );
        // R7-14 (errata E57): the given plate is named as another seat's.
        has(&o, "plate 1 is seat @1's, which seed 2 fills too");
    }
}

#[test]
fn m11_verify_vec_swapped_map() {
    // A seat map that swaps A and B, on a card without fingerprints: the
    // letter check alone (`--seeds` without `--keys`) does not see it…
    let mut fx = Fx::new(MULTI).no_fingerprints();
    fx.letters = Some(vec![1, 0, 2]);
    let s = seeds(&fx, &[0, 1, 2]);
    let o = verify(&fx, &["--seeds", &s]);
    lacks(&o, "give different keys");
    let text = all(&o);
    let rest: Vec<&str> = text
        .lines()
        .filter(|l| !l.contains("): sits in "))
        .collect();
    assert!(
        !rest.join("\n").contains("letter"),
        "unexpected \"letter\" in:\n{}",
        rest.join("\n")
    );
    // …while the records (or plates) catch it.
    let o = verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.record(0),
            &fx.record(1),
            &fx.record(2),
        ],
    );
    code(&o, 1);
    has(&o, "give different keys");
}

#[test]
fn m11_verify_candidate_seat_fails() {
    // The hot seat (letter K, the child 24/0 of A) on a card without
    // fingerprints, with its parent and another seed of letter K given:
    // verify fails naming both (the M10a `hot3` case through the CLI).
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
    let mut fx =
        Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))").no_fingerprints();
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
    let k_other = other(10, "k-other");
    let s = seeds_arg(&[owner(&fx, 0), owner(&fx, 1), owner(&fx, 2), &k_other]);
    let o = verify(&fx, &["--seeds", &s]);
    code(&o, 2);
    has(
        &o,
        "seat @3, letter K: child 24/0 of seed 1 and seed 4 both have this letter",
    );
}

#[test]
fn m11_verify_no_seed_no_plate() {
    let fx = Fx::new(MULTI);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    code(&o, 2);
    has(&o, "seat @2, letter C: no seed and no plate given");
    // A seat the card keys is never reported so.
    let keyed = Fx::new(MULTI).keyed(&[2]);
    let o = verify(&keyed, &["--seeds", &seeds(&keyed, &[0, 1])]);
    code(&o, 0);
    lacks(&o, "no seed and no plate given");
}

#[test]
fn m11_verify_a0_mismatch_fails() {
    let fx = Fx::new(MULTI).keyed(&[0]);
    let wrong = fx.plate_of(0, &other(0, "a-prime"), true, None);
    let o = verify(&fx, &["--keys", &wrong, &fx.plate(1), &fx.plate(2)]);
    code(&o, 1);
    has(
        &o,
        "seat 0: the card carries its xpub and plate 1 derives another",
    );
}

#[test]
fn m11_verify_two_seeds_one_letter_no_tlv() {
    let fx = Fx::new(MULTI).no_fingerprints();
    let a_prime = other(0, "a-prime");
    let s = seeds_arg(&[owner(&fx, 0), &a_prime, owner(&fx, 1), owner(&fx, 2)]);
    let o = verify(&fx, &["--seeds", &s]);
    code(&o, 2);
    has(&o, "both carry letter A");
}

#[test]
fn m11_verify_fp_unmatched_no_plate() {
    let fx = Fx::new(MULTI);
    let a_prime = other(0, "a-prime");
    let s = seeds_arg(&[&a_prime, owner(&fx, 1), owner(&fx, 2)]);
    let o = verify(&fx, &["--seeds", &s]);
    code(&o, 1);
    has(&o, "seat @0, letter A: no given seed has its fingerprint");
    // Left to a plate: the plate fills it, and seed A' of its letter must
    // agree with it (spec §5c (a); errata E50, journey J4 F1: it passed).
    let o = verify(&fx, &["--seeds", &s, "--keys", &fx.plate(0)]);
    code(&o, 1);
    has(&o, "seat 0: seed 1 and plate 1 give different keys");
    let bc = seeds_arg(&[owner(&fx, 1), owner(&fx, 2)]);
    let o = verify(&fx, &["--seeds", &bc, "--keys", &fx.plate(0)]);
    code(&o, 0);
    // A seat the Pubkeys TLV keys is included: the card's xpub is no plate.
    let keyed = Fx::new(MULTI).keyed(&[0]);
    let o = verify(&keyed, &["--seeds", &s]);
    code(&o, 1);
    has(&o, "seat @0, letter A: no given seed has its fingerprint");
}

#[test]
fn m11_verify_prec_e_text() {
    // Precedence (e): seed A has the fingerprint of the seat the card
    // letters B.
    let mut fx = Fx::new(MULTI);
    fx.letters = Some(vec![1, 0, 2]);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2])]);
    code(&o, 1);
    has(
        &o,
        "card letter B for seat 0 is wrong: seed 1, letter A, has its fingerprint; re-engrave the card before any deposit",
    );
}

#[test]
fn m11_verify_seed_vs_key() {
    // A seed that does not derive the plate's or record's xpub for a seat it
    // fills fails.
    let fx = Fx::new(MULTI).no_fingerprints();
    let b_prime = other(1, "b-prime");
    let plate = fx.plate_of(1, &b_prime, false, None);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2]), "--keys", &plate]);
    code(&o, 1);
    has(&o, "seat 1: seed 2 and plate 1 give different keys");
}

#[test]
fn m11_verify_unconfirmed_seats() {
    let fx = Fx::new(MULTI).no_fingerprints();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = verify(&fx, &["--seeds", &s]);
    code(&o, 2);
    has(
        &o,
        "seats @0, @1, @2 are not confirmed: give their device records, exported at m/270028'/1'/0', m/270028'/1'/1' and m/270028'/1'/2', or mk1 plates with `--keys`",
    );
    // Device records confirm them.
    let o = verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.record(0),
            &fx.record(1),
            &fx.record(2),
        ],
    );
    code(&o, 0);
    // A keyed seat is confirmed by the Pubkeys TLV.
    let keyed = Fx::new(MULTI).no_fingerprints().keyed(&[0]);
    let o = verify(&keyed, &["--seeds", &seeds(&keyed, &[0, 1, 2])]);
    code(&o, 2);
    has(&o, "seats @1, @2 are not confirmed");
}

#[test]
fn m11_verify_seeds_alone_print() {
    let hint = "seeds not confirmed against any key: add `--keys RECORDS_OR_PLATES`";
    let fx = Fx::new(MULTI).no_fingerprints();
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2])]);
    has(&o, hint);
    // On a card whose fingerprints confirm every seed's seat: passes, silent.
    let fp = Fx::new(MULTI);
    let o = verify(&fp, &["--seeds", &seeds(&fp, &[0, 1, 2])]);
    code(&o, 0);
    lacks(&o, hint);
}

#[test]
fn m11_verify_print_plate_seat() {
    let fx = Fx::new(MULTI);
    // Plates given out of seat order: each printed with the seat it filled.
    let o = verify(&fx, &["--keys", &fx.plate(2), &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    has(&o, &format!("plate 1 → seat @2, {}", fx.sc(2)));
    has(&o, &format!("plate 2 → seat @0, {}", fx.sc(0)));
    has(&o, &format!("plate 3 → seat @1, {}", fx.sc(1)));
    // The seat check is 32 hex digits in eight groups of four (journeys r7
    // R7-2).
    let s = fx.sc(0);
    assert_eq!(s.len(), 3 + 32 + 7, "{s}");
}

#[test]
fn m11_verify_print_tlv_seat_checks() {
    // Spec §7 `member` (journeys r7 R7-2, review r233 M-1): a seat check
    // covers every seat's key, so `verify` of a partly keyed card alone
    // prints none, says so once, and still lists the keyed seats; given
    // the unkeyed seat's plate, every keyed seat's seat check.
    let fx = Fx::new(MULTI).keyed(&[0, 2]);
    let o = verify(&fx, &[]);
    code(&o, 0);
    has(&o, "seat @0 (keyed by the card)\n");
    has(&o, "seat @2 (keyed by the card)\n");
    has(
        &o,
        "no seat check printed: seat @1 has no key in this run, and a seat check covers every seat's key",
    );
    lacks(&o, "seat @1 (keyed by the card)");
    let o = verify(
        &fx,
        &["--keys", &fx.plate(1), "--seat-check", &fx.seat_check(1)],
    );
    code(&o, 0);
    has(&o, &format!("seat @0 (keyed by the card): {}", fx.sc(0)));
    has(&o, &format!("seat @2 (keyed by the card): {}", fx.sc(2)));
    lacks(&o, "no seat check printed");
}

#[test]
fn m11_verify_vec_heir_kit_passes() {
    // The heir's kit of an owner/heir card: its own seed (B) and the owner's
    // plate. With fingerprints the own seat is confirmed by its fingerprint.
    let fx = Fx::new(OWNER_HEIR);
    let o = verify(&fx, &["--seeds", &seeds(&fx, &[1]), "--keys", &fx.plate(0)]);
    code(&o, 0);
    // Without fingerprints it passes when the device record is given too.
    let nofp = Fx::new(OWNER_HEIR).no_fingerprints();
    let plate = nofp.plate_of(0, &owner(&nofp, 0).clone(), false, None);
    let o = verify(
        &nofp,
        &[
            "--seeds",
            &seeds(&nofp, &[1]),
            "--keys",
            &plate,
            &nofp.record(1),
        ],
    );
    code(&o, 0);
    let o = verify(&nofp, &["--seeds", &seeds(&nofp, &[1]), "--keys", &plate]);
    code(&o, 2);
    has(&o, "seat @1 is not confirmed");
}

#[test]
fn m11_verify_consent_bit_warn() {
    let mut fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    fx.own_wallet = Some(vec![OwnMark::Marked { open_consent: true }]);
    let o = verify(&fx, &[]);
    code(&o, 0);
    has(
        &o,
        "consent bit set on row 1, which this release finds never open",
    );
}

#[test]
fn m11_verify_wrong_network_hint() {
    // Plates for a test network given with `--network main`: set aside, and
    // the note names the network.
    let fx = Fx::new(MULTI);
    let mut a = args(
        "verify",
        &fx.strings(),
        &["--keys", &fx.plate(0), &fx.plate(1), &fx.plate(2)],
    );
    a.extend(["--network".to_owned(), "main".to_owned()]);
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "these plates are for a test network; rerun with `--network signet`, `--network testnet` or `--network regtest`",
    );
}

#[test]
fn m11_cli_keys_file() {
    // One `@i=<card>` per line, a chunked plate as consecutive strings; CRLF
    // line ends and blank lines are fine.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))");
    let mut text = String::new();
    for i in 0..5u8 {
        let plate = fx.plate(i);
        let mut parts = plate.split(' ');
        text.push_str(&format!("@{i}={}\r\n", parts.next().unwrap()));
        for p in parts {
            text.push_str(&format!("{p}\r\n"));
        }
        text.push_str("\r\n");
    }
    assert!(fx.plate(0).contains(' '), "the plates are chunked");
    let path = scratch("m11_keys_file.txt", &text);
    let o = verify(&fx, &["--keys-file", &path]);
    code(&o, 0);
    for i in 0..5u8 {
        has(&o, &format!("plate {} → seat @{i}", i + 1));
    }
    // Unbound lines work too.
    let bare: String = text
        .lines()
        .map(|l| l.split_once('=').map_or(l, |(_, r)| r))
        .collect::<Vec<_>>()
        .join("\n");
    let path = scratch("m11_keys_file_bare.txt", &bare);
    code(&verify(&fx, &["--keys-file", &path]), 0);
    // A missing file is a refusal naming the flag, not the path (review
    // M13a r5, errata E47: a path is no public typed value).
    let o = verify(&fx, &["--keys-file", "/nonexistent/keys.txt"]);
    code(&o, 32);
    has(&o, "`--keys-file`: cannot read the file");
}

// ---- spec PR 24 (journeys r3 R2-X4, §9 Q40, owner: "Accept both") ----------------------

#[test]
fn m11_verify_stub_keyed_template_id() {
    // A keyed card (seat 1 keyed): plates carrying its template id pass
    // `verify` as plates carrying its `WalletPolicyId` do (spec §2 "mk1
    // binding": "either form matches on a keyed card").
    let fx = Fx::new(MULTI).keyed(&[1]);
    assert_ne!(fx.stub(), fx.template_stub());
    let hex = mr_codec::plates::stub_hex;
    let both = format!(
        "{} (the `WalletPolicyId`) or {} (the template id)",
        hex(&fx.stub()),
        hex(&fx.template_stub())
    );
    for stub in [fx.stub(), fx.template_stub()] {
        let p0 = fx.plate_of(0, &owner(&fx, 0).clone(), true, Some(stub));
        let p2 = fx.plate_of(2, &owner(&fx, 2).clone(), true, Some(stub));
        let o = verify(&fx, &["--keys", &p0, &p2]);
        code(&o, 0);
        lacks(&o, "not bound to this card");
        lacks(&o, "set aside");
    }
    // One of each form passes too.
    let p0 = fx.plate_of(0, &owner(&fx, 0).clone(), true, Some(fx.template_stub()));
    let p2 = fx.plate_of(2, &owner(&fx, 2).clone(), true, Some(fx.stub()));
    code(&verify(&fx, &["--keys", &p0, &p2]), 0);
    // A plate carrying neither still fails, the expected stub in both forms.
    let bad = fx.plate_of(0, &owner(&fx, 0).clone(), true, Some([1, 2, 3, 4]));
    let o = verify(&fx, &["--keys", &bad, &p2]);
    code(&o, 1);
    has(
        &o,
        &format!(
            "its (0, 0) stub is {both}; plate 1 carries 01020304: for a kept seat, retry with --card PREDECESSOR first. Otherwise re-mint that plate before engraving"
        ),
    );
    // The surplus-plate set-aside: a plate carrying the template id at a
    // seat's path sets aside one carrying neither form.
    let surplus = fx.plate_of(0, &other(0, "surplus"), true, Some([1, 2, 3, 4]));
    let o = verify(&fx, &["--keys", &p0, &surplus, &p2]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "plate 2: its stub 01020304 is not this card's (0, 0) stub {both}: set aside before seating"
        ),
    );
}

#[test]
fn m11_verify_plates_for_mainnet_network_main() {
    // Spec PR 25, Build impact (2): mainnet plates read on a test network
    // are set aside, and the note names `--network main`, as every other
    // text does, never the alias `--network mainnet`; the rerun it names
    // verifies the card.
    let fx = Fx::new(MULTI);
    let main = Fx::new(MULTI).network(Network::Main);
    let plates: Vec<String> = (0..3).map(|i| main.plate(i)).collect();
    let mut rest: Vec<&str> = vec!["--keys"];
    rest.extend(plates.iter().map(String::as_str));
    let o = verify(&fx, &rest);
    has(
        &o,
        "warning: these plates are for mainnet; rerun with `--network main`",
    );
    lacks(&o, "--network mainnet");
    let mut a = args("verify", &fx.strings(), &rest);
    a.extend(["--network".to_owned(), "main".to_owned()]);
    let o = mr(&a);
    code(&o, 0);
    lacks(&o, "these plates are for");
}

#[test]
fn invalid_seed_does_not_publish_partial_verification() {
    let fx = Fx::new(MULTI);
    let o = verify(&fx, &["--seeds", "ms1invalid"]);
    assert!(!o.status.success());
    assert!(out(&o).is_empty(), "{}", out(&o));
}
