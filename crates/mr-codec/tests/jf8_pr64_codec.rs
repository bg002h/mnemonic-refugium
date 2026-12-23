//! Journeys round 8 Part C (phase JF8, errata E58 "Part C: spec PR 64 build
//! …"), the library rows of the Build impact of spec PR 64: the extra
//! plate's placement ending (item 5), parent confirmation by a seat of the
//! parent's letter (item 12 (b)) and the `--hot-key` record at the other
//! coin type's path (item 14). Each test is one TRACE row; the function name
//! is the row's name.

use crate::m10a_common;
use crate::m10b_common;

use bitcoin::bip32::Fingerprint;
use m10a_common::*;
use m10b_common::*;
use mr_codec::corpus_m10a::{KIT_OWNER_HEIR, KIT3, KitCase};
use mr_codec::history::{self, Standing};
use mr_codec::hotrecord::{PathNeed, check_paths};
use mr_codec::plates::{self, parse_record};
use mr_codec::{Error, Network};

// ---- (5) the placement line's ending -------------------------------------------

/// The placement lines of a run (`extra mk1 plate for seat …`).
fn placements(case: &KitCase) -> Vec<String> {
    case.run()
        .unwrap_or_else(|e| panic!("{:?}: {e}", case.roles))
        .prints
        .into_iter()
        .filter(|l| l.starts_with("extra mk1 plate for seat "))
        .collect()
}

/// The ending, for seed `m`.
fn ending(m: &str) -> String {
    format!(
        "; this plate's seat check, with seed {m}, tests seed {m}'s passphrase offline: use a strong passphrase"
    )
}

#[test]
fn jf8_pr64_5_ending_where_a_places_seats_and_extras_are_every_seat() {
    // Spec §5c *Extra plates* (spec PR 64 (5), journeys r8 R8-6, review r251
    // M-2): two seats, two seeds. Seed B's place holds B's seat @1 and the
    // extra plate of seat @0, so that place holds every seat's key and the
    // label's value tests seed B's passphrase there; the same of seed A's.
    let case = KitCase::new(KIT_OWNER_HEIR, "A,B", &["alice=creator:A,B"]);
    let p = placements(&case);
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(p[0].ends_with(&ending("B")), "{}", p[0]);
    assert!(p[1].ends_with(&ending("A")), "{}", p[1]);
    // The line is the old one with the ending appended.
    assert!(
        p[0].starts_with("extra mk1 plate for seat @0 (seed A): store it with the creator's copy of seed B's ms1 plate, never with seed A's; if seed A's ms1 plate or its passphrase is lost, the other seeds find every address only with this plate; this plate's seat check"),
        "{}",
        p[0]
    );
}

#[test]
fn jf8_pr64_5_no_ending_where_a_place_misses_a_seat() {
    // Three seats, three seeds: seed B's place holds seat @1 and the extra of
    // seat @0 but not seat @2's key, so the label's value gives no offline
    // test there, and no placement line has an ending.
    let case = KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H"]);
    let p = placements(&case);
    assert_eq!(p.len(), 3, "{p:?}");
    for l in &p {
        assert!(!l.contains("tests seed"), "{l}");
        assert!(l.ends_with("only with this plate"), "{l}");
    }
}

#[test]
fn jf8_pr64_5_no_ending_on_a_one_seed_card() {
    // Review r251 M-2: a one-seed card (the hot seat's seed counting as its
    // parent's) has no seed <M>: each extra plate goes to a place of its own,
    // and the line has no ending.
    let case = KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))",
        "A,K",
        &["alice=creator:A"],
    )
    .hot(Some(1), "A", 0, "K");
    let p = placements(&case);
    assert_eq!(p.len(), 2, "{p:?}");
    for l in &p {
        assert!(
            l.contains("store it at a place of its own, away from seed A's ms1 plate"),
            "{l}"
        );
        assert!(!l.contains("tests seed"), "{l}");
    }
}

#[test]
fn jf8_pr64_5_the_labels_value_is_the_seats_seat_check() {
    // The label's `sc:<x>` after the seed letter; given none the label is the
    // set id's alone.
    let case = KitCase::new(KIT_OWNER_HEIR, "A,B", &["alice=creator:A,B"]);
    let k = case.run().expect("kits");
    let x = &k.extras[0];
    assert_eq!(
        x.label(
            "a1b2c3d4e5f60718",
            Some("sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef")
        ),
        "extra plate, set a1b2c3d4e5f60718, seat @0, seed A, sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef: keep away from seed A"
    );
    assert_eq!(
        x.label("a1b2c3d4e5f60718", None),
        "extra plate, set a1b2c3d4e5f60718, seat @0, seed A: keep away from seed A"
    );
}

// ---- (12) (b) parent confirmation by a seat of the parent's letter -------------

/// A cheap-wallet-only card whose seat @0 has the parent's letter: its
/// declared fingerprint `fp`.
fn card_with_seat_of(p: &mr_codec::seeds::Seed, fp: Option<Fingerprint>) -> history::HistoryCard {
    let mut k = cheap_card("S", p, W24, 3);
    k.seat_letters = vec![p.letter(), P];
    k.fingerprints = vec![fp, None];
    k.paths = vec![
        "m/270028'/1'/0'".parse().expect("path"),
        "m/270028'/1'/1'".parse().expect("path"),
    ];
    k
}

#[test]
fn jf8_pr64_12_a_seat_of_the_parents_letter_with_its_fingerprint_confirms_it() {
    // Spec §5c *Parent confirmation for (i)* (spec PR 64 (12)(b), journeys r8
    // J6 §4): "on any card, a seat of the entry's parent letter … whose
    // declared master fingerprint is the given parent's, confirms it too".
    let p = parent();
    let k = card_with_seat_of(&p, Some(p.master_fingerprint()));
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Confirmed));
    // Another fingerprint, none and `00000000` confirm nothing.
    for fp in [
        Some(Fingerprint::from([0xde, 0xad, 0xbe, 0xef])),
        None,
        Some(Fingerprint::default()),
    ] {
        let k = card_with_seat_of(&p, fp);
        assert_eq!(
            history::confirm(&p, &k),
            Ok(Standing::Unconfirmed),
            "{fp:?}"
        );
    }
    // No seat of the parent's letter: unchanged.
    assert_eq!(
        history::confirm(&p, &cheap_card("S", &p, W24, 3)),
        Ok(Standing::Unconfirmed)
    );
}

#[test]
fn jf8_pr64_12_a_seat_whose_xpub_the_parent_derives_confirms_it() {
    // The xpub route: the seat's identified key (from `--sibling-keys`) is the
    // key the given parent derives at that seat's path.
    let p = parent();
    let mut k = card_with_seat_of(&p, None);
    k.xpubs[0] = Some(p.xpub_at(&k.paths[0], Network::Testnet).expect("xpub"));
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Confirmed));
    // Another key there confirms nothing.
    let other = test_seed(5, "jf8-pr64-12");
    k.xpubs[0] = Some(other.xpub_at(&k.paths[0], Network::Testnet).expect("xpub"));
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Unconfirmed));
}

#[test]
fn jf8_pr64_12_two_fingerprints_among_the_letters_seats_confirm_nothing() {
    // "Unless that card's seats of that letter carry two fingerprints (an
    // `upgrade` card whose seeds share a letter)": a letter then names two
    // seeds, and one seat's fingerprint proves nothing about the entry's.
    let p = parent();
    let mut k = card_with_seat_of(&p, Some(p.master_fingerprint()));
    k.seat_letters = vec![p.letter(), p.letter()];
    k.fingerprints = vec![
        Some(p.master_fingerprint()),
        Some(Fingerprint::from([0xde, 0xad, 0xbe, 0xef])),
    ];
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Unconfirmed));
    // The same fingerprint at both seats is one seed.
    k.fingerprints = vec![Some(p.master_fingerprint()), Some(p.master_fingerprint())];
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Confirmed));
}

#[test]
fn jf8_pr64_12_a_hot_seat_card_is_confirmed_by_the_cold_seat_too_and_disproof_wins() {
    // A card with a hot seat whose hot seat carries no fingerprint was
    // unconfirmed; a cold seat of the parent's letter that carries the
    // parent's fingerprint confirms it. A hot seat's fingerprint that is not
    // the child's still disproves it, whatever the cold seat says.
    let p = parent();
    let c = child(&p, W24, 3);
    let mut k = card("S", &p, W24, 3, Fp::None);
    k.seat_letters = vec![p.letter(), P, c.letter()];
    k.fingerprints = vec![Some(p.master_fingerprint()), None, None];
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Confirmed));
    k.fingerprints[2] = Some(Fingerprint::from([0xde, 0xad, 0xbe, 0xef]));
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Disproved));
}

// ---- (14) a `--hot-key` record at the other coin type's path -------------------

/// A record of `seed` at `path`, as the signer exports it.
fn record(
    position: usize,
    seed: &mr_codec::seeds::Seed,
    path: &str,
    network: Network,
) -> mr_codec::plates::KeyInput {
    let p: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let x = seed.xpub_at(&p, network).expect("xpub");
    parse_record(
        position,
        &format!(
            "[{}/{}]{x}",
            seed.master_fingerprint(),
            path.trim_start_matches("m/")
        ),
    )
    .expect("record")
}

/// The four account paths of coin type `coin` as required, as the CLI asks.
fn required(coin: u32) -> Vec<(bitcoin::bip32::DerivationPath, PathNeed)> {
    [86u32, 84, 49, 44]
        .iter()
        .map(|p| {
            (
                format!("m/{p}'/{coin}'/0'").parse().expect("path"),
                PathNeed::Account,
            )
        })
        .collect()
}

#[test]
fn jf8_pr64_14_a_testnet_record_on_a_mainnet_run_is_named_so() {
    // Spec §5c (d) (spec PR 64 (14), journeys r7 J6 N3): "or, when <path> with
    // the other coin type is one of <paths>, '… only: <path> is this
    // record's path on <a test network | mainnet>: rerun with `--network
    // …`'". A testnet record where a mainnet run needs the four mainnet
    // accounts.
    let s = parent();
    let recs = [
        record(1, &s, "m/86'/1'/0'", Network::Testnet),
        record(2, &s, "m/84'/0'/0'", Network::Main),
    ];
    let e = check_paths(&recs, &required(0), false).unwrap_err();
    assert_eq!(
        e,
        Error::HotRecord(
            "`--hot-key` record 1 is at m/86'/1'/0', a path the record does not use: give the hot child's records at m/86'/0'/0', m/84'/0'/0', m/49'/0'/0', m/44'/0'/0' only: m/86'/1'/0' is this record's path on a test network: export the hot child's records again at the paths this line names for them; if this card is for a test network instead, export every `--hot-key` record again on it and rerun with `--network signet`, `--network testnet` or `--network regtest`".to_owned()
        )
    );
}

#[test]
fn jf8_pr64_14_a_mainnet_record_on_a_test_network_run_names_mainnet() {
    let s = parent();
    let recs = [record(1, &s, "m/86'/0'/0'", Network::Main)];
    let e = check_paths(&recs, &required(1), false)
        .unwrap_err()
        .to_string();
    assert!(
        e.ends_with(
            "only: m/86'/0'/0' is this record's path on mainnet: export the hot child's records again at the paths this line names for them; if this card is for mainnet instead, export every `--hot-key` record again on mainnet and rerun with `--network main`"
        ),
        "{e}"
    );
}

#[test]
fn jf8_pr64_14_a_path_no_network_uses_keeps_the_plain_text() {
    // A record at a path that is no required path under either coin type
    // keeps the text with no cause.
    let s = parent();
    let recs = [record(1, &s, "m/48'/1'/0'/2'", Network::Testnet)];
    let e = check_paths(&recs, &required(1), false)
        .unwrap_err()
        .to_string();
    assert!(e.ends_with("m/44'/1'/0' only"), "{e}");
    assert!(!e.contains("is this record's path"), "{e}");
    let _ = plates::coin_of;
}
