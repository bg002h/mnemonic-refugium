//! Journeys fix log, item 1 (Critical): a given seed that derives no seat's
//! key passes seating when a plate fills that seed's seat (spec §5c
//! precedence (a): "a given seed of the seat's letter must agree with the
//! plate"; errata E50). Library rows; the verbs' rows are in
//! `crates/mr-cli/tests/jf_wrong_seed.rs`.
//!
//! Cards are built by [`SeatCase`] from the synthetic M10a seeds (public
//! test data). A "wrong passphrase" is the seat owner's entropy with a
//! BIP-39 passphrase on the card and the seed given without it.

use mr_codec::corpus_m10a::{KeySpec, LettersCase, SeatCase, SeedSpec};
use mr_codec::plates::SeatVerb;

const M3: &str = "wsh(multi(2,@0,@1,@2))";

fn a() -> SeedSpec {
    SeedSpec::tag(0, "a")
}
fn b() -> SeedSpec {
    SeedSpec::tag(1, "b")
}
fn c() -> SeedSpec {
    SeedSpec::tag(2, "c")
}
/// A seed of letter B that is not B.
fn b2() -> SeedSpec {
    SeedSpec::tag(1, "b-prime")
}
/// A seed of letter D, which the card's seat map does not use.
fn d() -> SeedSpec {
    SeedSpec::tag(3, "d")
}

/// The 2-of-3 of A, B, C, with every seat's plate given.
fn plated(verb: SeatVerb, fingerprints: bool) -> SeatCase {
    let mut s = SeatCase::new(M3, vec![a(), b(), c()], verb);
    s.fingerprints = fingerprints;
    s.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    s
}

fn fp(spec: &SeedSpec) -> String {
    spec.seed().unwrap().master_fingerprint().to_string()
}

const HANDS_OUT: [SeatVerb; 3] = [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address];

/// A wrong seed of a plate-filled seat's letter: refused outside the
/// recovery verbs on a card with fingerprints as on one without (errata
/// L1313: "A seed/plate disagreement is refused outside the recovery
/// verbs"); a loud warning in `export` and `member --for-spend`.
#[test]
fn jf_seat_plate_seat_wrong_seed_refused() {
    for fps in [true, false] {
        for verb in HANDS_OUT {
            let mut case = plated(verb, fps);
            case.seeds = vec![b2()];
            let e = case.run().unwrap_err();
            // On a card with fingerprints the refusal names the seed's and
            // the card's (journeys r8 R8-20).
            let clause = if fps {
                format!(
                    " (seed 1 has fingerprint {}, not the card's {} for seat @1; plate 2 carries {})",
                    fp(&b2()),
                    fp(&b()),
                    fp(&b())
                )
            } else {
                String::new()
            };
            assert_eq!(
                e.to_string(),
                format!(
                    "seat 1: seed 1 and plate 2 give different keys: a wrong plate, a wrong seed or a wrong passphrase; drop one or fix it{clause}; check the seed words and its passphrase (no passphrase was given), or leave seed 1 out: plate 2 fills the seat"
                ),
                "{verb:?} fingerprints {fps}"
            );
        }
        for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
            let mut case = plated(verb, fps);
            case.seeds = vec![b2()];
            let s = case.run().unwrap();
            assert!(
                s.warnings.iter().any(|w| w.starts_with(
                    "seat 1: seed 1 and plate 2 give different keys: the plate fills the seat"
                )),
                "{verb:?} fingerprints {fps}: {:?}",
                s.warnings
            );
        }
    }
}

/// A seed of a letter the card's seat map does not use, beside plates that
/// fill every seat, and no other seed: no given seed fills or agrees with a
/// seat, so `verify`, `member` and `address` refuse the run (errata E50,
/// option A); the seed itself is warned of in every verb, `export` and
/// `member --for-spend` included, and `export` keeps it for `held`
/// accounts.
#[test]
fn jf_seat_unrelated_seed_refused() {
    let warn = format!(
        "seed 1 (letter D, fp {}) fills no seat of this card: not checked here; verify it with its own card",
        fp(&d())
    );
    for fps in [true, false] {
        for verb in HANDS_OUT {
            let mut case = plated(verb, fps);
            case.seeds = vec![d()];
            let e = case.run().unwrap_err();
            assert_eq!(
                e.to_string(),
                NO_SEED_CHECKED,
                "{verb:?} fingerprints {fps}"
            );
        }
        for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
            let mut case = plated(verb, fps);
            case.seeds = vec![d()];
            let s = case.run().unwrap();
            assert!(s.extra_seeds.contains(&1));
            assert!(
                s.warnings.iter().any(|w| w == &warn),
                "{verb:?} fingerprints {fps}: {:?}",
                s.warnings
            );
            assert!(
                !s.warnings
                    .iter()
                    .any(|w| w.contains("derives no seat's key")),
                "{verb:?}: {:?}",
                s.warnings
            );
        }
    }
}

const NO_SEED_CHECKED: &str = "no given seed fills a seat of this card or agrees with what fills it: a wrong seed, a wrong passphrase, or another card's seed? verify each card with the seeds of its own seats";

/// The seat's own seed given without the passphrase the card was made with
/// (another master fingerprint, other keys): refused beside its plate.
#[test]
fn jf_seat_wrong_passphrase_refused() {
    for fps in [true, false] {
        for verb in HANDS_OUT {
            let mut case = plated(verb, fps);
            case.owners[1] = SeedSpec::with_passphrase(1, "b", "jf-pass");
            case.seeds = vec![b()];
            let e = case.run().unwrap_err();
            let clause = if fps {
                format!(
                    " (seed 1 has fingerprint {}, not the card's {} for seat @1; plate 2 carries {})",
                    fp(&b()),
                    fp(&case.owners[1]),
                    fp(&case.owners[1])
                )
            } else {
                String::new()
            };
            assert_eq!(
                e.to_string(),
                format!(
                    "seat 1: seed 1 and plate 2 give different keys: a wrong plate, a wrong seed or a wrong passphrase; drop one or fix it{clause}; check the seed words and its passphrase (no passphrase was given), or leave seed 1 out: plate 2 fills the seat"
                ),
                "{verb:?} fingerprints {fps}"
            );
            // With its passphrase it agrees.
            case.seeds = vec![SeedSpec::with_passphrase(1, "b", "jf-pass")];
            assert!(case.run().is_ok(), "{verb:?} fingerprints {fps}");
        }
    }
}

/// A seat map that swaps two letters, every seat plate-filled, both seeds
/// given: on a card with fingerprints seed A has seat 0's fingerprint
/// under letter B (precedence (e)'s refusal); without fingerprints seed B
/// disagrees with seat 0's plate.
#[test]
fn jf_seat_swapped_letters_refused() {
    for verb in HANDS_OUT {
        let mut case = plated(verb, true);
        case.letters = Some(vec![1, 0, 2]);
        case.seeds = vec![a(), b()];
        assert_eq!(
            case.run().unwrap_err().to_string(),
            "card letter B for seat 0, seed 1 has letter A and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit",
            "{verb:?}"
        );
        let mut case = plated(verb, false);
        case.letters = Some(vec![1, 0, 2]);
        case.seeds = vec![a(), b()];
        assert_eq!(
            case.run().unwrap_err().to_string(),
            "seat 0: seed 2 and plate 1 give different keys: a wrong plate, a wrong seed or a wrong passphrase; drop one or fix it; check the seed words and its passphrase (no passphrase was given), or leave seed 2 out: plate 1 fills the seat",
            "{verb:?}"
        );
        // A seat map that gives seat 0 a letter no seed has: seed A fills
        // no seat but derives seat 0's key.
        for fps in [true, false] {
            let mut case = plated(verb, fps);
            case.letters = Some(vec![3, 1, 2]);
            case.seeds = vec![a()];
            let want = if fps {
                "card letter D for seat 0, seed 1 has letter A and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit".to_owned()
            } else {
                format!(
                    "seed 1 (letter A, fp {}) derives seat 0's key, but the card gives seat 0 letter D: the card's seat map is wrong for this seat; re-engrave the card before any deposit",
                    fp(&a())
                )
            };
            assert_eq!(
                case.run().unwrap_err().to_string(),
                want,
                "{verb:?} fingerprints {fps}"
            );
        }
    }
}

/// `create` and `upgrade`: a given seed whose letter a seat takes (by
/// `--seat-map`) but which derives no seat's key is refused; a seed whose
/// letter no seat takes (a Lightning seed, a hot child's parent) is not.
#[test]
fn jf_create_letters_seed_fills_no_seat_refused() {
    for upgrade in [false, true] {
        let pass = SeedSpec::with_passphrase(0, "a", "jf-pass");
        let case = LettersCase {
            owners: vec![pass, b()],
            key_fingerprints: true,
            seeds: vec![a()],
            seat_map: Some(vec![0, 1]),
            word1: Vec::new(),
            accept_typed: Vec::new(),
            fingerprints: true,
            upgrade,
        };
        assert_eq!(
            case.run().unwrap_err().to_string(),
            format!(
                "seed 1 (letter A, fp {}) derives no seat's key: a wrong seed or a wrong passphrase? drop it or fix it",
                fp(&a())
            ),
            "upgrade {upgrade}"
        );
        // The same seed with its passphrase fills seat 0.
        let ok = LettersCase {
            seeds: vec![SeedSpec::with_passphrase(0, "a", "jf-pass")],
            ..case.clone()
        };
        assert!(ok.run().is_ok(), "upgrade {upgrade}");
        // A seed whose letter no seat takes is not refused (it checks no
        // letter, so `upgrade` needs the consents, errata E139).
        let lightning = LettersCase {
            seeds: vec![d()],
            accept_typed: vec![0, 1],
            ..case
        };
        assert!(lightning.run().is_ok(), "upgrade {upgrade}");
    }
}

/// Errata E50 option A: a seed whose letter no seat of this card uses (a
/// sibling card's seed, a seed for `held`), beside a seed this card checks,
/// is not refused; every verb warns of it, naming only public values.
#[test]
fn jf_seat_other_card_seed_warns() {
    let warn = format!(
        "seed 2 (letter D, fp {}) fills no seat of this card: not checked here; verify it with its own card",
        fp(&d())
    );
    for fps in [true, false] {
        for verb in [
            SeatVerb::Verify,
            SeatVerb::Member,
            SeatVerb::Address,
            SeatVerb::Export,
            SeatVerb::ForSpend,
        ] {
            let mut case = plated(verb, fps);
            case.seeds = vec![b(), d()];
            let s = case
                .run()
                .unwrap_or_else(|e| panic!("{verb:?} fingerprints {fps}: {e}"));
            assert!(
                s.warnings.iter().any(|w| w == &warn),
                "{verb:?} fingerprints {fps}: {:?}",
                s.warnings
            );
            assert!(s.extra_seeds.contains(&2), "{verb:?}");
        }
    }
}

/// The hot owner-heir shape of review I1: seat 2 is the hot child 24/0 of
/// a seed of letter A (letter K), and no seat has letter A. A seed of
/// letter A whose child is not the hot seat's is a wrong parent (spec §5c
/// L7355: "The parent's letter must name one seed on the card"): never
/// exempt as a seed of a letter no seat uses.
fn hot_no_seat_parent(verb: SeatVerb) -> SeatCase {
    let mut s = SeatCase::new(
        "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))",
        vec![b(), c(), SeedSpec::child(0, "A13", 24, 0)],
        verb,
    );
    s.hot = Some(mr_codec::seating::HotEntry {
        parent: 0,
        length: mr_codec::header::ChildLength::Words24,
        index: 0,
        child_letter: 10,
    });
    s.keys = vec![KeySpec::plate(2)];
    s
}

#[test]
fn jf_seat_hot_parent_letter_not_exempt() {
    let wrong = SeedSpec::tag(0, "jf-wrong-parent");
    for verb in HANDS_OUT {
        let mut case = hot_no_seat_parent(verb);
        case.seeds = vec![wrong.clone(), b(), c()];
        assert_eq!(
            case.run().unwrap_err().to_string(),
            format!(
                "seed 1 (letter A, fp {}) has the hot entry's parent letter, but its child 24/0 gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; check the seed words and its passphrase (no passphrase was given), or give the hot child's own words in its place; for a card minted from another child's record, or when the child's words are refused too, run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again",
                fp(&wrong)
            ),
            "{verb:?}"
        );
        // The right parent agrees with the hot seat's plate through its
        // child.
        case.seeds = vec![SeedSpec::tag(0, "A13"), b(), c()];
        let s = case.run().unwrap_or_else(|e| panic!("{verb:?}: {e}"));
        assert!(
            s.seed_seats
                .iter()
                .any(|x| x.line() == "seed 1 → seat @2 (its child 24/0 agrees with plate 1)"),
            "{verb:?}: {:?}",
            s.seed_seats
        );
    }
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        let mut case = hot_no_seat_parent(verb);
        case.seeds = vec![wrong.clone(), b(), c()];
        let s = case.run().unwrap_or_else(|e| panic!("{verb:?}: {e}"));
        // The one diagnosis of the wrong parent, the warning that names the
        // child's letter (errata E52 R2-48): the "gives no seat's key" text
        // is not repeated beside it.
        assert_eq!(
            s.warnings
                .iter()
                .filter(|w| w.starts_with("seed 1 has letter A but its child 24/0 has letter "))
                .count(),
            1,
            "{verb:?}: {:?}",
            s.warnings
        );
        assert!(
            !s.warnings.iter().any(|w| w.contains("gives no seat's key")),
            "{verb:?}: {:?}",
            s.warnings
        );
    }
}

/// Review I2: a seat the Pubkeys TLV keys, on a card with fingerprints,
/// whose fingerprint a given seed of another letter has and whose key it
/// derives: the card's seat map is wrong for that seat (spec §7 `verify`
/// L9913, (a0) L6181 "(b), (c), (d) or (e) would seat there"). Refused in
/// `verify`, `member` and `address` with (e)'s text; warned of in `export`
/// and `member --for-spend`. A fully keyed card, and a card with one keyed
/// seat swapped with a plated one.
#[test]
fn jf_seat_a0_keyed_swapped_refused() {
    let refusal = "card letter B for seat 0, seed 1 has letter A and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit";
    let warning = "card letter B for seat 0, seed 1 has letter A and this seat's fingerprint: the card's seat map is wrong for this seat; the seed is used";
    let full = |verb| {
        let mut s = SeatCase::new(M3, vec![a(), b(), c()], verb);
        s.letters = Some(vec![1, 0, 2]);
        s.keyed = vec![0, 1, 2];
        s.seeds = vec![a(), b(), c()];
        s
    };
    let one = |verb| {
        let mut s = SeatCase::new(M3, vec![a(), b(), c()], verb);
        s.letters = Some(vec![1, 0, 2]);
        s.keyed = vec![0];
        s.seeds = vec![a()];
        s.keys = vec![KeySpec::plate(1), KeySpec::plate(2)];
        s
    };
    for verb in HANDS_OUT {
        for (what, case) in [("full", full(verb)), ("one", one(verb))] {
            assert_eq!(
                case.run().unwrap_err().to_string(),
                refusal,
                "{what} {verb:?}"
            );
        }
    }
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        for (what, case) in [("full", full(verb)), ("one", one(verb))] {
            let s = case
                .run()
                .unwrap_or_else(|e| panic!("{what} {verb:?}: {e}"));
            assert!(
                s.warnings.iter().any(|w| w == warning),
                "{what} {verb:?}: {:?}",
                s.warnings
            );
        }
    }
}

/// Review r2 n3 (probe P1c): seat 0 keyed and swapped with plated seat 1,
/// and only seat 0's seed of the card's letter given (seed B, whose
/// fingerprint is seat 1's). `verify`, `member` and `address` name the
/// swapped seat map with (e)'s text at seat 1 rather than "no given seed has
/// its fingerprint" at seat 0 (it fails closed either way).
#[test]
fn jf_seat_a0_keyed_swap_other_seed_names_map() {
    let case = |verb| {
        let mut s = SeatCase::new(M3, vec![a(), b(), c()], verb);
        s.letters = Some(vec![1, 0, 2]);
        s.keyed = vec![0];
        s.seeds = vec![b()];
        s.keys = vec![KeySpec::plate(1), KeySpec::plate(2)];
        s
    };
    for verb in HANDS_OUT {
        assert_eq!(
            case(verb).run().unwrap_err().to_string(),
            "card letter A for seat 1, seed 1 has letter B and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit",
            "{verb:?}"
        );
    }
}

/// Review M3: `member --for-spend` names a disagreeing seed's seating
/// (`@<i>=seed <n>`) only for a seed (b) or (c) would seat there, never for
/// one whose fingerprint is no seat's.
#[test]
fn jf_seat_forspend_no_hint_unmatched() {
    for fps in [true, false] {
        let mut case = plated(SeatVerb::ForSpend, fps);
        case.seeds = vec![b2()];
        let s = case.run().unwrap();
        let hinted = s
            .warnings
            .iter()
            .any(|w| w.starts_with("seat 1: the seed's seating is `@1=seed 1`"));
        // Without fingerprints (c) seats a seed of the letter there.
        assert_eq!(hinted, !fps, "fingerprints {fps}: {:?}", s.warnings);
    }
}

/// Review N1: the per-seed lines sort by seed, then seat, not in the order
/// seating found them (a seat a plate fills is found before one the seed
/// fills itself).
#[test]
fn jf_seat_seed_lines_sorted() {
    let mut case = SeatCase::new(M3, vec![a(), a(), c()], SeatVerb::Verify);
    case.keys = vec![KeySpec::plate(1)];
    case.seeds = vec![a(), c()];
    let s = case.run().unwrap();
    let lines: Vec<String> = s.seed_seats.iter().map(|x| x.line()).collect();
    assert_eq!(
        lines,
        vec![
            "seed 1 → seat @0".to_owned(),
            "seed 1 → seat @1 (agrees with plate 1)".to_owned(),
            "seed 2 → seat @2".to_owned(),
        ]
    );
}

/// Review N3: a seed that disagrees with the device record filling its
/// seat is named against that record, not a "plate".
#[test]
fn jf_seat_record_disagree_names_record() {
    for fps in [true, false] {
        let mut case = plated(SeatVerb::Verify, fps);
        case.keys = vec![KeySpec::plate(0), KeySpec::record(1), KeySpec::plate(2)];
        case.seeds = vec![b2()];
        let clause = if fps {
            format!(
                " (seed 1 has fingerprint {}, not the card's {} for seat @1; record 2 carries {})",
                fp(&b2()),
                fp(&b()),
                fp(&b())
            )
        } else {
            String::new()
        };
        assert_eq!(
            case.run().unwrap_err().to_string(),
            format!(
                "seat 1: seed 1 and record 2 give different keys: a wrong record, a wrong seed or a wrong passphrase; drop one or fix it{clause}; check the seed words and its passphrase (no passphrase was given), or leave seed 1 out: record 2 fills the seat"
            ),
            "fingerprints {fps}"
        );
    }
}

/// Review M2: `upgrade` given a second seed of a seat's letter that fills
/// no seat but whose BIP-85 child is the hot seat's (the hot parent sharing
/// a seat's letter): refused with the hot parent's text (spec §5c L7355),
/// not as a wrong seed.
#[test]
fn jf_create_letters_hot_parent_shared_letter() {
    use mr_codec::corpus_m10a::test_words;
    use mr_codec::seating::{CreateSeat, LetterInputs, create_letters};
    use mr_codec::seeds::{SeedOptions, read_seeds};
    let t = mr_codec::Network::Testnet;
    let (w0, w1) = (test_words(0, "a"), test_words(0, "A13"));
    let mut set = read_seeds(&[w0.as_str(), w1.as_str()], &SeedOptions::default()).unwrap();
    let child = set.seeds[1]
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .unwrap();
    let p0: bitcoin::bip32::DerivationPath = "m/48'/1'/0'/2'".parse().unwrap();
    let p1: bitcoin::bip32::DerivationPath = "m/48'/1'/1'/2'".parse().unwrap();
    let seats = vec![
        CreateSeat {
            path: p0.clone(),
            xpub: set.seeds[0].xpub_at(&p0, t).unwrap(),
            fingerprint: Some(set.seeds[0].master_fingerprint()),
            typed: 0,
        },
        CreateSeat {
            path: p1.clone(),
            xpub: child.xpub_at(&p1, t).unwrap(),
            fingerprint: Some(child.master_fingerprint()),
            typed: 1,
        },
    ];
    set.seeds.push(child);
    let li = LetterInputs {
        seeds: Some(&set),
        fingerprints: true,
        upgrade: true,
        network: t,
        ..LetterInputs::default()
    };
    assert_eq!(
        create_letters(&seats, &li).unwrap_err().to_string(),
        "seeds of letter A are told apart only by fingerprint, and the hot entry names its parent by letter: choose a parent whose letter no other seed has"
    );
}
