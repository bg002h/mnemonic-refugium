//! M10a stage C: keys from mk1 plates and records, the (0, 0) stub, the §4
//! seating rule, the seating precedence (a0), (a), (d), (b) or (c), (e),
//! confirmations, and the letters at `create` (spec §2 "mk1 binding",
//! "Records and surplus plates"; §4; §5c).
//!
//! Cards are built by [`SeatCase`]: a template under the path convention,
//! each seat's key a synthetic seed's at its path, with or without the
//! Fingerprints TLV and with the seats the Pubkeys TLV keys. Plates are
//! minted through mk-codec 0.5 and read back through `plates::read_key`.

use crate::m10a_common;

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{ChainCode, DerivationPath, Fingerprint};
use m10a_common::*;
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m10a::{KeySpec, LettersCase, RuleCase, SeatCase, SeedSpec};
use mr_codec::eval::{EpochAxis, Evaluator};
use mr_codec::header::ChildLength;
use mr_codec::plates::{
    self, DEFAULT_K, KeyInput, KeySource, OriginGroup, SeatVerb, Slot, check_bound, check_stubs,
};
use mr_codec::seating::{
    self, Confirmation, CreateSeat, Filler, HotEntry, LetterInputs, Seating, SeatingInputs,
};
use mr_codec::{Error, Network};

const T: Network = Network::Testnet;
const M3: &str = "wsh(multi(2,@0,@1,@2))";
const M4: &str = "wsh(multi(2,@0,@1,@2,@3))";
const M5: &str = "wsh(multi(2,@0,@1,@2,@3,@4))";
const HOT3: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";

fn a() -> SeedSpec {
    SeedSpec::tag(0, "a")
}
fn b() -> SeedSpec {
    SeedSpec::tag(1, "b")
}
fn c() -> SeedSpec {
    SeedSpec::tag(2, "c")
}
/// A seed of letter A that is not A.
fn a2() -> SeedSpec {
    SeedSpec::tag(0, "a-prime")
}
/// The hot child of `A13` (24/0, letter K).
fn hot_child() -> SeedSpec {
    SeedSpec::child(0, A_C0K, 24, 0)
}
fn parent() -> SeedSpec {
    SeedSpec::tag(0, A_C0K)
}
const HOT_ENTRY: HotEntry = HotEntry {
    parent: 0,
    length: ChildLength::Words24,
    index: 0,
    child_letter: 10,
};

fn m3(verb: SeatVerb) -> SeatCase {
    SeatCase::new(M3, vec![a(), b(), c()], verb)
}

fn hot3(verb: SeatVerb, fingerprints: bool) -> SeatCase {
    let mut s = SeatCase::new(HOT3, vec![parent(), b(), c(), hot_child()], verb);
    s.hot = Some(HOT_ENTRY);
    s.fingerprints = fingerprints;
    s
}

fn fill(s: &Seating, i: u8) -> &seating::SeatFill {
    s.seats[usize::from(i)]
        .as_ref()
        .unwrap_or_else(|| panic!("seat {i} empty: {s:#?}"))
}

fn has(lines: &[String], needle: &str) -> bool {
    lines.iter().any(|l| l.contains(needle))
}

fn path(s: &str) -> DerivationPath {
    s.parse().unwrap()
}

fn fp(s: &str) -> Fingerprint {
    s.parse().unwrap()
}

/// Slots and plates for the §4 rule tests: seat i at `paths[i]`, keys of
/// synthetic seeds at those paths.
fn key_at(position: usize, owner: &SeedSpec, p: &DerivationPath, with_fp: bool) -> KeyInput {
    let seed = owner.seed().unwrap();
    KeyInput {
        position,
        source: KeySource::Plate {
            stubs: vec![[0; 4]],
        },
        fingerprint: with_fp.then(|| seed.master_fingerprint()),
        path: p.clone(),
        xpub: seed.xpub_at(p, T).unwrap(),
    }
}

fn slot(seat: u8, p: &DerivationPath, f: Option<Fingerprint>) -> Slot {
    Slot {
        seat,
        path: p.clone(),
        fingerprint: f,
    }
}

// ------------------------------------------------------------------ stubs

/// Spec §2 L1257: the plates' stub is the (0, 0) md1 card's form-aware
/// identity: its template id when keyless, its `WalletPolicyId` when keyed.
#[test]
fn m10a_stub_from_member_00() {
    let keyless = m3(SeatVerb::Verify).card().unwrap();
    let want =
        md_codec::identity::compute_wallet_descriptor_template_id(&keyless.descriptor).unwrap();
    assert_eq!(
        plates::card_stub(&keyless.descriptor).unwrap(),
        want.as_bytes()[..4]
    );
    let mut keyed = m3(SeatVerb::Verify);
    keyed.keyed = vec![0, 1, 2];
    let keyed = keyed.card().unwrap();
    let want = md_codec::identity::compute_wallet_policy_id(&keyed.descriptor).unwrap();
    assert_eq!(
        plates::card_stub(&keyed.descriptor).unwrap(),
        want.as_bytes()[..4]
    );
    // A real card: the stub of its (0, 0) md1 string, as `mk encode
    // --from-md1` reads it, is the card's stub.
    let d = c6::keyless(c6::SORTED3);
    let h = c6::header(&d, c6::NO_AXIS, c6::none().0, 1, true);
    let card = mr_codec::card::decode_string(&c6::raw_card(&h, &c6::conv(&d, None, T)), T).unwrap();
    let md1 = card.md1_00().unwrap();
    let from_md1 = md_codec::decode_md1_string(&md1.strings[0]).unwrap();
    assert_eq!(
        plates::card_stub(&from_md1).unwrap(),
        plates::card_stub(card.descriptor()).unwrap()
    );
    let view = seating::SeatingCard::of(&card, T);
    assert_eq!(&view.descriptor, card.descriptor());
    assert_eq!(view.letters, vec![0, 1, 2]);
}

/// Spec §2 L1265: seat against (0, 0) and check stubs there only; member
/// (1, 0)'s md1 has another identity, and the plates still pass.
#[test]
fn m10a_stub_checked_only_at_00() {
    let text = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
    let d = c6::conv(&c6::keyless(text), None, T);
    let axis = EpochAxis {
        delta_height: Some(52_560),
        ..EpochAxis::none()
    };
    let ev = Evaluator::new(&d, axis, Vec::new()).unwrap();
    let m1 = ev.member(1, 0).unwrap();
    let (d1, _) = mr_codec::render::member_md1(&d, &m1).unwrap();
    let stub = plates::card_stub(&d).unwrap();
    assert_ne!(plates::card_stub(&d1).unwrap(), stub);
    let mut case = SeatCase::new(text, vec![a(), b()], SeatVerb::Member);
    case.keys = vec![KeySpec::plate(0), KeySpec::plate(1)];
    let keys = case.key_inputs().unwrap();
    let card = case.card().unwrap();
    let stub = plates::card_stub(&card.descriptor).unwrap();
    assert_eq!(
        check_stubs(stub, &keys, SeatVerb::Member, false, false),
        Ok(vec![])
    );
}

fn mismatch_keys() -> (Vec<KeyInput>, [u8; 4]) {
    let mut case = m3(SeatVerb::Member);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec {
            stub: Some([1, 2, 3, 4]),
            ..KeySpec::plate(1)
        },
    ];
    let card = case.card().unwrap();
    (
        case.key_inputs().unwrap(),
        plates::card_stub(&card.descriptor).unwrap(),
    )
}

/// Spec §2 L1267: a stub mismatch at (0, 0) is refused in every verb that
/// emits a member or address; `--accept-stub-mismatch` prints the expected
/// stub and each card's; `export` warns.
#[test]
fn m10a_stub_mismatch_refused() {
    let (keys, stub) = mismatch_keys();
    let want = |verb: SeatVerb| Error::StubMismatch {
        expected: plates::stub_hex(&stub),
        plates: "plate 2 carries 01020304".into(),
        advice: plates::stub_advice(verb, 1),
        foreign: String::new(),
    };
    for verb in [
        SeatVerb::Create,
        SeatVerb::Upgrade,
        SeatVerb::Member,
        SeatVerb::Address,
        SeatVerb::ForSpend,
    ] {
        assert_eq!(
            check_stubs(stub, &keys, verb, false, false).unwrap_err(),
            want(verb),
            "{verb:?}"
        );
    }
    // Each verb's advice names only its own flags (review M11 m-6): only
    // `upgrade` takes `--funded-address`.
    assert_eq!(
        want(SeatVerb::Upgrade).to_string(),
        format!(
            "the mk1 plates are not bound to this card: its (0, 0) stub is {}; plate 2 carries 01020304: pass `--accept-stub-mismatch` to `mr upgrade` to use it, or confirm the keys with `--funded-address ADDRESS --index I`",
            plates::stub_hex(&stub)
        )
    );
    assert_eq!(
        want(SeatVerb::Member).to_string(),
        format!(
            "the mk1 plates are not bound to this card: its (0, 0) stub is {}; plate 2 carries 01020304: pass `--accept-stub-mismatch` to `mr member` to use it",
            plates::stub_hex(&stub)
        )
    );
    let lines = check_stubs(stub, &keys, SeatVerb::Member, true, false).unwrap();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(&plates::stub_hex(&stub)), "{lines:?}");
    assert!(lines[0].contains("plate 2 carries 01020304"), "{lines:?}");
    let lines = check_stubs(stub, &keys, SeatVerb::Export, false, false).unwrap();
    assert!(lines[0].contains("plate 2 carries 01020304"), "{lines:?}");
    // Records carry no stub.
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![KeySpec::record(0)];
    let records = case.key_inputs().unwrap();
    assert_eq!(
        check_stubs([9; 4], &records, SeatVerb::Create, false, false),
        Ok(vec![])
    );
}

/// Spec §2 L2185 (r43 I-3, r44 M-3, RB R0 r1 m-1): `verify` fails on a
/// stub mismatch, with no override (`--accept-stub-mismatch` and a funded
/// witness are not `verify`'s), in its own text naming the plate, both
/// stubs and the remedy; a surplus plate set aside fails nothing.
#[test]
fn m10a_stub_mismatch_verify_fails() {
    let (keys, stub) = mismatch_keys();
    let want = Error::StubMismatchVerify {
        expected: plates::stub_hex(&stub),
        plates: "plate 2 carries 01020304".into(),
        foreign: String::new(),
    };
    for (accept, witness) in [(false, false), (true, false), (false, true), (true, true)] {
        assert_eq!(
            check_stubs(stub, &keys, SeatVerb::Verify, accept, witness).unwrap_err(),
            want,
            "accept {accept} witness {witness}"
        );
    }
    let text = want.to_string();
    assert_eq!(
        text,
        format!(
            "verify fails: the mk1 plates are not bound to this card: its (0, 0) stub is {}; plate 2 carries 01020304: for a kept seat, retry with --card PREDECESSOR first. Otherwise re-mint that plate before engraving",
            plates::stub_hex(&stub)
        )
    );
    assert!(!text.contains("--accept-stub-mismatch"));
    assert!(!text.contains("--funded-address"));
    // Through a `verify` seating too.
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec {
            stub: Some([1, 2, 3, 4]),
            ..KeySpec::plate(1)
        },
        KeySpec::plate(2),
    ];
    assert!(matches!(
        case.run().unwrap_err(),
        Error::StubMismatchVerify { .. }
    ));
    // A surplus plate set aside (another plate at its path carries the
    // card's stub) is reported as set aside and fails nothing.
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec::plate(1),
        KeySpec::plate(2),
        KeySpec {
            stub: Some([1, 2, 3, 4]),
            ..KeySpec::plate_of(1, SeedSpec::tag(1, "old-b"))
        },
    ];
    let s = case.run().unwrap();
    assert!(has(&s.set_aside, "plate 4"), "{:?}", s.set_aside);
    // `export` still only warns.
    assert!(check_stubs(stub, &keys, SeatVerb::Export, false, false).is_ok());
}

/// Spec §2 L1271: a funded witness downgrades the refusal to a loud warning
/// that prints the same stubs.
#[test]
fn m10a_stub_mismatch_downgrade_funded_witness() {
    let (keys, stub) = mismatch_keys();
    let lines = check_stubs(stub, &keys, SeatVerb::Address, false, true).unwrap();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains(&plates::stub_hex(&stub)));
    assert!(lines[0].contains("plate 2 carries 01020304"));
    assert!(check_stubs(stub, &keys, SeatVerb::Address, false, false).is_err());
}

/// Spec §2 L1292: a surplus plate whose stub is not the card's is set aside
/// before seating; with the card's stub it is a surplus plate and the rule
/// fails.
#[test]
fn m10a_plate_stub_mismatch_set_aside() {
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec::plate(1),
        KeySpec::plate(2),
        KeySpec {
            stub: Some([1, 2, 3, 4]),
            ..KeySpec::plate_of(1, SeedSpec::tag(1, "old-b"))
        },
    ];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 1).filler, Filler::Key(2));
    assert!(has(&s.set_aside, "plate 4"), "{:?}", s.set_aside);
    assert!(has(&s.set_aside, "stub"), "{:?}", s.set_aside);
    case.keys[3].stub = None;
    // (Errata E53 batch N1, M-f: a plate whose fingerprint no seat declares
    // is named by `SeatingRulePlate`.)
    assert!(matches!(
        case.run().unwrap_err(),
        Error::SeatingRule { .. } | Error::SeatingRulePlate { .. }
    ));
}

/// Spec §2 L1297: the template-id stub, printed as `mk encode
/// --policy-id-stub` takes it (8 lower-case hex digits).
#[test]
fn m10a_stub_template_id_form() {
    let card = m3(SeatVerb::Create).card().unwrap();
    let stub = plates::card_stub(&card.descriptor).unwrap();
    let h = plates::stub_hex(&stub);
    assert_eq!(h.len(), 8);
    assert!(
        h.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    let id = md_codec::identity::compute_wallet_descriptor_template_id(&card.descriptor).unwrap();
    let want = bitcoin::hex::DisplayHex::to_lower_hex_string(&id.as_bytes()[..4]);
    assert_eq!(h, want);
    // The template id does not depend on the keys or fingerprints.
    let mut other = SeatCase::new(M3, vec![a2(), b(), c()], SeatVerb::Create);
    other.fingerprints = false;
    assert_eq!(
        plates::card_stub(&other.card().unwrap().descriptor).unwrap(),
        stub
    );
}

/// Spec §2 L1308: keys derived from seeds get no stub check.
#[test]
fn m10a_stub_not_applied_to_seed_keys() {
    let mut case = m3(SeatVerb::Member);
    case.seeds = vec![a(), b(), c()];
    let s = case.run().unwrap();
    assert!(!has(&s.warnings, "stub"), "{:?}", s.warnings);
    // A plate with a wrong stub is still refused beside the seeds.
    case.seeds = vec![a(), b()];
    case.keys = vec![KeySpec {
        stub: Some([1, 2, 3, 4]),
        ..KeySpec::plate(2)
    }];
    assert!(matches!(
        case.run().unwrap_err(),
        Error::StubMismatch { .. }
    ));
}

/// Spec §2 "mk1 binding" (spec PR 24, journeys r3 R2-X4, §9 Q40
/// ruled by the owner): on a keyed card the stub check at (0, 0) accepts a plate
/// carrying the card's `WalletPolicyId` or its template id, in every verb;
/// a plate carrying neither is refused (`verify` fails, `export` warns),
/// the expected stub printed in both forms; a keyless card accepts its
/// template id alone.
#[test]
fn m10a_stub_keyed_template_id() {
    let mut keyed = m3(SeatVerb::Member);
    keyed.keyed = vec![0];
    let card = keyed.card().unwrap();
    let pid = plates::card_stub(&card.descriptor).unwrap();
    let tid = md_codec::identity::compute_wallet_descriptor_template_id(&card.descriptor).unwrap();
    let tid = [
        tid.as_bytes()[0],
        tid.as_bytes()[1],
        tid.as_bytes()[2],
        tid.as_bytes()[3],
    ];
    assert_ne!(pid, tid);
    for verb in [
        SeatVerb::Member,
        SeatVerb::Address,
        SeatVerb::ForSpend,
        SeatVerb::Verify,
        SeatVerb::Export,
        SeatVerb::Create,
        SeatVerb::Upgrade,
    ] {
        for stub in [pid, tid] {
            let mut case = keyed.clone();
            case.verb = verb;
            case.keys = vec![
                KeySpec {
                    stub: Some(stub),
                    ..KeySpec::plate(1)
                },
                KeySpec {
                    stub: Some(stub),
                    ..KeySpec::plate(2)
                },
            ];
            let s = case.run().unwrap_or_else(|e| panic!("{verb:?}: {e}"));
            assert!(!has(&s.warnings, "stub"), "{verb:?}: {:?}", s.warnings);
        }
    }
    let both = format!(
        "{} (the `WalletPolicyId`) or {} (the template id)",
        plates::stub_hex(&pid),
        plates::stub_hex(&tid)
    );
    let mut case = keyed.clone();
    case.keys = vec![
        KeySpec {
            stub: Some(tid),
            ..KeySpec::plate(1)
        },
        KeySpec {
            stub: Some([1, 2, 3, 4]),
            ..KeySpec::plate(2)
        },
    ];
    match case.run().unwrap_err() {
        Error::StubMismatch { expected, .. } => assert_eq!(expected, both),
        e => panic!("{e}"),
    }
    case.verb = SeatVerb::Verify;
    match case.run().unwrap_err() {
        Error::StubMismatchVerify { expected, .. } => assert_eq!(expected, both),
        e => panic!("{e}"),
    }
    case.verb = SeatVerb::Export;
    let s = case.run().unwrap();
    assert!(
        has(
            &s.warnings,
            &format!("stub mismatch: this card's (0, 0) stub is {both}; plate 2 carries 01020304")
        ),
        "{:?}",
        s.warnings
    );
    // A keyless card: its template id alone, printed in one form.
    let mut keyless = m3(SeatVerb::Member);
    keyless.keys = vec![KeySpec {
        stub: Some([1, 2, 3, 4]),
        ..KeySpec::plate(2)
    }];
    keyless.seeds = vec![a(), b()];
    let stub = plates::card_stub(&keyless.card().unwrap().descriptor).unwrap();
    match keyless.run().unwrap_err() {
        Error::StubMismatch { expected, .. } => assert_eq!(expected, plates::stub_hex(&stub)),
        e => panic!("{e}"),
    }
}

// ---------------------------------------------------------------- records

/// Spec §2 L1281: records are keys only in `create`, `upgrade`, `decode` and
/// `verify`.
#[test]
fn m10a_record_keys_only_create_upgrade_decode_verify() {
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![KeySpec::plate(0), KeySpec::record(1)];
    let keys = case.key_inputs().unwrap();
    assert_eq!(keys[1].source, KeySource::Record);
    assert_eq!(keys[1].label(), "record 2");
    assert_eq!(keys[0].label(), "plate 1");
    for verb in [
        SeatVerb::Create,
        SeatVerb::Upgrade,
        SeatVerb::Decode,
        SeatVerb::Verify,
    ] {
        let (seat, confirm) = plates::keys_for(&keys, verb).unwrap();
        assert_eq!(seat.len(), 2, "{verb:?}");
        assert!(confirm.is_empty());
    }
    for verb in [SeatVerb::Member, SeatVerb::Address] {
        let (seat, confirm) = plates::keys_for(&keys, verb).unwrap();
        assert_eq!(seat.len(), 1);
        assert_eq!(confirm.len(), 1);
    }
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        let e = plates::keys_for(&keys, verb).unwrap_err();
        assert_eq!(
            e,
            Error::RecordNotAKey {
                position: 2,
                verb: verb.name(),
                mint: String::new(),
            }
        );
    }
    assert_eq!(
        Error::RecordNotAKey {
            position: 2,
            verb: "export",
            mint: String::new(),
        }
        .to_string(),
        "record 2: `export` takes mk1 plates as keys; a `[fingerprint/path]xpub` record is a key only in `create`, `upgrade` and `verify`, and confirms a seed in `member` and `address`: give the seat's mk1 plate (`mk encode` mints it from the record)"
    );
    // A record parses with `'` or `h`, and names its fingerprint and path.
    let r = &keys[1];
    let text = format!(
        "[{}/{}]{}",
        r.fingerprint.unwrap(),
        r.path.to_string().replace('\'', "h"),
        r.xpub
    );
    assert_eq!(plates::parse_record(2, &text).unwrap(), *r);
    assert!(matches!(
        plates::parse_record(1, "tpubnothing"),
        Err(Error::KeyInput { position: 1, .. })
    ));
    assert!(matches!(
        plates::read_key(3, &["mk1notaplate"]),
        // A character outside the alphabet (the `o`, character 5 counting
        // `mk1`) is named by its string and place (journeys r7 R7-10).
        Err(Error::PlateCharacter {
            position: 3,
            string: 1,
            of: 1,
            character: 5,
        })
    ));
}

/// Spec §2 L1288: in `member` and `address` a record only confirms a seat a
/// seed supplies; it never supplies a key.
#[test]
fn m10a_record_confirms_only_in_member_address() {
    let mut case = m3(SeatVerb::Member);
    case.fingerprints = false;
    case.seeds = vec![a(), b()];
    case.keys = vec![KeySpec::record(2)];
    // A record at the seat's path confirms and never supplies: the seat
    // stays missing, and the ready `mk encode` command that mints its plate
    // from the record is given (errata E53 batch N1, M-j).
    let e = case.run().unwrap_err();
    let Error::SeatMissing {
        seat: 2,
        letter: 'C',
        record: Some(1),
        also,
        notes,
        mint,
        ..
    } = &e
    else {
        panic!("{e}");
    };
    assert!(also.is_empty() && notes.is_empty(), "{e}");
    assert!(mint.starts_with("`mk encode --xpub "), "{mint}");
    case.seeds = vec![a(), b(), c()];
    case.keys = vec![KeySpec::record(2)];
    // `verify`: the record is a key, and the seed agrees with it.
    let s = SeatCase {
        verb: SeatVerb::Verify,
        ..case.clone()
    }
    .run()
    .unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Key(1));
    // `member`/`address`: the seed fills, the record confirms.
    let card = case.card().unwrap();
    let set = case.seed_set().unwrap();
    let keys = case.key_inputs().unwrap();
    let mut inputs = SeatingInputs::new(SeatVerb::Address);
    inputs.seeds = set.as_ref();
    inputs.keys = &keys;
    inputs.accept_unconfirmed = true;
    let s = seating::seat(&card, &inputs).unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Seed(3));
    assert_eq!(fill(&s, 2).confirmations, vec![Confirmation::Record(1)]);
    assert!(!fill(&s, 0).confirmed());
}

// -------------------------------------------------------------- §4 rule

/// Spec §4 L2129: a key satisfies a slot when its path equals the slot's
/// and, if the slot declares a fingerprint, the key carries it.
#[test]
fn m10a_seat_satisfies() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let k = key_at(1, &a(), &p, true);
    let f = a().seed().unwrap().master_fingerprint();
    assert!(plates::satisfies(&k, &slot(0, &p, Some(f))));
    assert!(plates::satisfies(&k, &slot(0, &p, None)));
    assert!(!plates::satisfies(&k, &slot(0, &q, None)));
    assert!(!plates::satisfies(&k, &slot(0, &p, Some(fp("01020304")))));
    let bare = key_at(1, &a(), &p, false);
    assert!(!plates::satisfies(&bare, &slot(0, &p, Some(f))));
    assert!(plates::satisfies(&bare, &slot(0, &p, None)));
}

/// Spec §4 L2133: a key at no slot's path is set aside and printed.
#[test]
fn m10a_seat_set_aside_print() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/9'/2'");
    let k0 = key_at(1, &a(), &p, true);
    let k1 = key_at(2, &b(), &q, true);
    let r = plates::seat_keys(&[slot(0, &p, None)], &[&k0, &k1], T, false).unwrap();
    assert_eq!(r.filled, BTreeMap::from([(0, 0)]));
    assert_eq!(
        r.set_aside,
        vec![(
            1,
            "input 2: plate at m/48'/1'/9'/2': no seat of this card".to_string()
        )]
    );
    assert!(r.check(&[&k0, &k1], &[slot(0, &p, None)], &NO_KEYS).is_ok());
    // Every set-aside plate at a slot's path under the other coin type.
    let main = path("m/48'/0'/0'/2'");
    let km = key_at(1, &a(), &main, true);
    let r = plates::seat_keys(&[slot(0, &p, None)], &[&km], T, false).unwrap();
    assert_eq!(r.set_aside.len(), 1);
    assert_eq!(
        plates::network_note(
            &[slot(0, &p, None)],
            &[&km],
            0,
            T,
            true,
            plates::Rerun::Bare
        ),
        Some("these plates are for mainnet; rerun with `--network main`".into())
    );
    assert_eq!(
        plates::network_note(
            &[slot(0, &p, None)],
            &[&k1],
            0,
            T,
            true,
            plates::Rerun::Bare
        ),
        None
    );
}

/// Spec §4 L2136: steps (1) fingerprint, (2) the one satisfying key, (3)
/// canonical order by the 33-byte key within an origin.
#[test]
fn m10a_seat_rule_steps() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let fa = a().seed().unwrap().master_fingerprint();
    // Three slots on one path; slot 0 declares A's fingerprint.
    let ka = key_at(1, &a(), &p, true);
    let kb = key_at(2, &b(), &p, false);
    let kc = key_at(3, &c(), &p, false);
    let slots = [slot(0, &p, Some(fa)), slot(1, &p, None), slot(2, &p, None)];
    let keys = [&ka, &kb, &kc];
    let r = plates::seat_keys(&slots, &keys, T, false).unwrap();
    assert_eq!(r.filled[&0], 0, "(1) by fingerprint");
    let (lo, hi) = if kb.key_bytes() < kc.key_bytes() {
        (1, 2)
    } else {
        (2, 1)
    };
    assert_eq!(r.filled[&1], lo, "(3) lowest key to the lowest @i");
    assert_eq!(r.filled[&2], hi);
    assert!(r.check(&keys, &slots, &NO_KEYS).is_ok());
    // (2): a slot one remaining key satisfies.
    let kq = key_at(4, &b(), &q, false);
    let slots = [slot(0, &p, None), slot(1, &q, None)];
    let r = plates::seat_keys(&slots, &[&ka, &kq], T, false).unwrap();
    assert_eq!(r.filled, BTreeMap::from([(0, 0), (1, 1)]));
}

/// Spec §4 L2146: the rule fails unless every slot is filled, every key used
/// once and no key satisfied two slots in (1); the failure names the gap.
#[test]
fn m10a_seat_rule_failure_named() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let ka = key_at(1, &a(), &p, true);
    let kb = key_at(2, &b(), &q, true);
    let kb2 = key_at(3, &c(), &q, true);
    // Missing.
    let slots = [slot(0, &p, None), slot(1, &q, None)];
    let r = plates::seat_keys(&slots, &[&ka], T, false).unwrap();
    assert_eq!(
        r.check(&[&ka], &slots, &NO_KEYS).unwrap_err(),
        Error::SeatingRule {
            gap: "seat @1 (m/48'/1'/1'/2'): missing plate".into()
        }
    );
    // Surplus.
    let keys = [&ka, &kb, &kb2];
    let r = plates::seat_keys(&slots, &keys, T, false).unwrap();
    let e = r.check(&keys, &slots, &NO_KEYS).unwrap_err();
    assert!(
        matches!(&e, Error::SeatingRule { gap } if gap.contains("surplus plate") && gap.contains("seat @1's path m/48'/1'/1'/2'")),
        "{e}"
    );
    // Conflicting fingerprint: one key satisfies two slots in (1).
    let fa = a().seed().unwrap().master_fingerprint();
    let slots = [slot(0, &p, Some(fa)), slot(1, &p, Some(fa))];
    let r = plates::seat_keys(&slots, &[&ka], T, false).unwrap();
    assert_eq!(
        r.check(&[&ka], &slots, &NO_KEYS).unwrap_err(),
        Error::SeatingRule {
            gap: "plate 1 satisfies the fingerprints of seats @0 and @1: conflicting fingerprint"
                .into()
        }
    );
    assert_eq!(
        Error::SeatingRule { gap: "x".into() }.to_string(),
        "the seating rule fails: x; `mr export --try-seatings` tries every seating"
    );
}

/// Spec §4 L2150: duplicate keys are refused (BIP 388).
#[test]
fn m10a_seat_duplicate_keys_refused() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let k1 = key_at(1, &a(), &p, true);
    let mut k2 = k1.clone();
    k2.position = 2;
    k2.path = q.clone();
    let e = plates::seat_keys(
        &[slot(0, &p, None), slot(1, &q, None)],
        &[&k1, &k2],
        T,
        false,
    )
    .unwrap_err();
    assert_eq!(
        e,
        Error::DuplicatePlateKey {
            a: "plate 1".into(),
            b: "plate 2".into()
        }
    );
    assert_eq!(
        e.to_string(),
        "plate 1 and plate 2 carry the same key: the same key is given twice; drop one"
    );
}

/// Spec §4 L2158: the recovery verbs warn on a missing or different declared
/// fingerprint and try every undecided seating under the K! bound.
#[test]
fn m10a_seat_recovery_fp_mismatch_warn() {
    let p = path("m/48'/1'/0'/2'");
    let fa = a().seed().unwrap().master_fingerprint();
    let fb = b().seed().unwrap().master_fingerprint();
    let ka = key_at(1, &a(), &p, false);
    let kb = key_at(2, &b(), &p, false);
    let slots = [slot(0, &p, Some(fa)), slot(1, &p, Some(fb))];
    let keys = [&ka, &kb];
    // Not a recovery verb: the fingerprints decide nothing, the rule fails.
    let r = plates::seat_keys(&slots, &keys, T, false).unwrap();
    assert!(r.check(&keys, &slots, &NO_KEYS).is_err());
    // Recovery: warned, and one origin group of two seatings.
    let r = plates::seat_keys(&slots, &keys, T, true).unwrap();
    assert!(r.filled.is_empty());
    assert_eq!(r.undecided.len(), 1);
    assert_eq!(r.undecided[0].path, p);
    assert_eq!(r.undecided[0].seats, vec![0, 1]);
    assert_eq!(
        r.undecided[0].keys.iter().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([0, 1])
    );
    assert_eq!(r.count(), 2);
    assert!(
        has(&r.warnings, "plate 1 carries no fingerprint"),
        "{:?}",
        r.warnings
    );
    assert!(r.check(&keys, &slots, &NO_KEYS).is_ok());
    // r18 I1: two key sets at one set of paths, no fingerprints: 2³ = 8.
    let paths: Vec<DerivationPath> = (0..3).map(|i| path(&format!("m/48'/1'/{i}'/2'"))).collect();
    let slots: Vec<Slot> = (0..3).map(|i| slot(i as u8, &paths[i], None)).collect();
    let owners = [
        a(),
        b(),
        c(),
        a2(),
        SeedSpec::tag(1, "b2"),
        SeedSpec::tag(2, "c2"),
    ];
    let keys: Vec<KeyInput> = owners
        .iter()
        .enumerate()
        .map(|(k, o)| key_at(k + 1, o, &paths[k % 3], false))
        .collect();
    let refs: Vec<&KeyInput> = keys.iter().collect();
    let r = plates::seat_keys(&slots, &refs, T, true).unwrap();
    assert_eq!(r.count(), 8);
    // The bound K! (K = 4: 24).
    assert_eq!(DEFAULT_K, 4);
    assert_eq!(check_bound(24, DEFAULT_K), Ok(()));
    assert_eq!(
        check_bound(30, DEFAULT_K).unwrap_err(),
        Error::TooManySeatings {
            count: 30,
            k: 4,
            bound: 24
        }
    );
    assert_eq!(check_bound(30, 5), Ok(()));
    assert_eq!(
        OriginGroup {
            path: p,
            seats: vec![0, 1],
            keys: vec![0, 1, 2]
        }
        .count(),
        6
    );
}

fn shared_path_case() -> (Vec<Slot>, Vec<KeyInput>, usize, usize) {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let k0 = key_at(1, &a(), &p, false);
    let k1 = key_at(2, &b(), &q, false);
    let k2 = key_at(3, &c(), &q, false);
    let (lo, hi) = if k1.key_bytes() < k2.key_bytes() {
        (1, 2)
    } else {
        (2, 1)
    };
    (
        vec![slot(0, &p, None), slot(1, &q, None), slot(2, &q, None)],
        vec![k0, k1, k2],
        lo,
        hi,
    )
}

/// Spec §4 L2124: `member` and `address` refuse a binding that differs from
/// the rule (permutation in one sorted group aside) or does not satisfy its
/// slot; `export` accepts it and prints the rule's list.
#[test]
fn m10a_seat_binding_differs_refused() {
    let (slots, keys, lo, hi) = shared_path_case();
    let refs: Vec<&KeyInput> = keys.iter().collect();
    let swapped = BTreeMap::from([(0, 0), (1, hi), (2, lo)]);
    let rule = BTreeMap::from([(0, 0), (1, lo), (2, hi)]);
    for verb in [SeatVerb::Member, SeatVerb::Address] {
        assert_eq!(
            plates::check_bindings(&slots, &refs, &rule, &[], T, verb),
            Ok(vec![])
        );
        assert_eq!(
            plates::check_bindings(&slots, &refs, &swapped, &[], T, verb).unwrap_err(),
            Error::BindingDiffers {
                seat: 1,
                bound: format!("plate {}", hi + 1),
                rule: format!("plate {}", lo + 1)
            }
        );
    }
    // In one sorted group the permutation changes no script.
    let group = [BTreeSet::from([1u8, 2])];
    assert!(plates::check_bindings(&slots, &refs, &swapped, &group, T, SeatVerb::Member).is_ok());
    // A binding whose key does not satisfy its slot.
    let wrong = BTreeMap::from([(0, 1), (1, 0), (2, 2)]);
    assert!(matches!(
        plates::check_bindings(&slots, &refs, &wrong, &[], T, SeatVerb::Member).unwrap_err(),
        Error::BindingNotSatisfying { seat: 0, .. }
    ));
    // `export`: accepted, with the rule's list.
    let lines = plates::check_bindings(&slots, &refs, &swapped, &[], T, SeatVerb::Export).unwrap();
    assert_eq!(
        lines,
        vec![format!(
            "the seating rule's bindings: @0=plate 1 @1=plate {} @2=plate {}",
            lo + 1,
            hi + 1
        )]
    );
    // The sorted groups of a template: a whole `sortedmulti`, one in a tap
    // leaf, none in a `multi`.
    let d = c6::keyless(c6::SORTED3);
    assert_eq!(
        plates::sorted_groups(&d).unwrap(),
        vec![BTreeSet::from([0u8, 1, 2])]
    );
    let d = c6::keyless("tr(@0,{sortedmulti_a(2,@1,@2),pk(@3)})");
    assert_eq!(
        plates::sorted_groups(&d).unwrap(),
        vec![BTreeSet::from([1u8, 2])]
    );
    assert!(plates::sorted_groups(&c6::keyless(M3)).unwrap().is_empty());
}

/// Spec §4 L2167: `create` and `upgrade` refuse bindings the heir's rule
/// seats differently.
#[test]
fn m10a_seat_create_rule_differs_refused() {
    let (slots, keys, lo, hi) = shared_path_case();
    let refs: Vec<&KeyInput> = keys.iter().collect();
    let swapped = BTreeMap::from([(0, 0), (1, hi), (2, lo)]);
    for verb in [SeatVerb::Create, SeatVerb::Upgrade] {
        let e = plates::check_bindings(&slots, &refs, &swapped, &[], T, verb).unwrap_err();
        assert_eq!(
            e,
            Error::RuleSeatsDifferently {
                seat: 1,
                bound: format!("plate {}", hi + 1),
                rule: format!("plate {}", lo + 1)
            }
        );
    }
    assert_eq!(
        Error::RuleSeatsDifferently {
            seat: 1,
            bound: "plate 3".into(),
            rule: "plate 2".into()
        }
        .to_string(),
        "the heir's seating rule seats plate 2 at @1, not plate 3: an heir would seat it wrong and scan scripts that never held funds"
    );
}

// ----------------------------------------------------------- precedence

/// Spec §5a L2613: seating is done on the card as written: every seat, and
/// a seat a row drops still needs its key.
#[test]
fn m10a_seat_on_card_as_written() {
    let text = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560))))";
    let mut case = SeatCase::new(text, vec![a(), b(), c()], SeatVerb::Verify);
    case.seeds = vec![a(), b()];
    let e = case.run().unwrap_err();
    assert_eq!(
        e,
        Error::SeatMissing {
            seat: 2,
            letter: 'C',
            record: None,
            also: Vec::new(),
            notes: Vec::new(),
            also_notes: Box::default(),
            mint: Box::default(),
            hot: Box::default(),
            lead: Box::default(),
        }
    );
    assert_eq!(
        e.to_string(),
        "seat @2, letter C: no seed and no plate given: give seat @2's seed with `--seeds` or its mk1 plate with `--keys`; kits that do not hold seat @2's seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @2, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does)"
    );
    case.seeds = vec![a(), b(), c()];
    assert_eq!(case.run().unwrap().seats.len(), 3);
}

/// Spec §5c L3350: each seat takes the seed of its letter at its path; an
/// extra seed fills none.
#[test]
fn m10a_seat_by_letter_no_search() {
    // An extra seed of a letter no seat uses is not refused (errata E50
    // reading 2, option A, the review JF r1 fold): every verb warns of it;
    // `export` keeps it for `held` accounts.
    let mut case = m3(SeatVerb::Verify);
    case.seeds = vec![c(), SeedSpec::tag(3, "d"), a(), b()];
    let s = case.run().unwrap();
    assert!(
        s.warnings
            .iter()
            .any(|w| w.starts_with("seed 2 (letter D, fp ")
                && w.ends_with(
                    ") fills no seat of this card: not checked here; verify it with its own card"
                )),
        "{:?}",
        s.warnings
    );
    case.verb = SeatVerb::Export;
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::Seed(3));
    assert_eq!(fill(&s, 1).filler, Filler::Seed(4));
    assert_eq!(fill(&s, 2).filler, Filler::Seed(1));
    assert_eq!(s.extra_seeds, BTreeSet::from([2]));
    let card = case.card().unwrap();
    let paths = card.paths().unwrap();
    assert_eq!(
        fill(&s, 0).xpub,
        a().seed().unwrap().xpub_at(&paths[0], T).unwrap()
    );
    assert_eq!(s.count(), 1);
}

fn keyed0(verb: SeatVerb, fingerprints: bool) -> SeatCase {
    let mut s = m3(verb);
    s.keyed = vec![0];
    s.fingerprints = fingerprints;
    s
}

/// Spec §5c L3356: (a0) fills a keyed seat from the Pubkeys TLV; a matching
/// plate or seed is that seat's key, confirmed by the card.
#[test]
fn m10a_seat_prec_a0_keyed_seat() {
    let mut case = keyed0(SeatVerb::Verify, true);
    case.seeds = vec![b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert_eq!(fill(&s, 0).confirmations, vec![Confirmation::PubkeysTlv]);
    assert_eq!(
        fill(&s, 0).master_fingerprint,
        case.card().unwrap().fingerprint(0)
    );
    let card = case.card().unwrap();
    let paths = card.paths().unwrap();
    let full = a().seed().unwrap().xpub_at(&paths[0], T).unwrap();
    // A matching seed supplies the full xpub.
    case.seeds = vec![a(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert_eq!(fill(&s, 0).xpub, full);
    assert!(
        fill(&s, 0)
            .confirmations
            .contains(&Confirmation::PubkeysTlv)
    );
    // A matching plate too, and is no plate the §4 rule seats elsewhere.
    case.seeds = vec![b(), c()];
    case.keys = vec![KeySpec::plate(0)];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert_eq!(fill(&s, 0).xpub, full);
    // Without anything, the card's own xpub: depth and child number from
    // the path, parent fingerprint 0.
    let tlv = card.keyed_xpub(0).unwrap();
    assert_eq!(tlv.public_key, full.public_key);
    assert_eq!(tlv.chain_code, full.chain_code);
    assert_eq!(tlv.depth, full.depth);
    assert_eq!(tlv.child_number, full.child_number);
    assert_eq!(tlv.parent_fingerprint, Fingerprint::default());
}

/// Spec §5c L3362: "same key" is the 33-byte key and the chain code only.
#[test]
fn m10a_seat_a0_same_key_compare() {
    let case = keyed0(SeatVerb::Verify, false);
    let card = case.card().unwrap();
    let paths = card.paths().unwrap();
    let mut x = a().seed().unwrap().xpub_at(&paths[0], T).unwrap();
    // The parent fingerprint of a depth-4 key is not checked (render's
    // rule); another network or depth is (the M10a fold, CD m-5).
    x.parent_fingerprint = fp("deadbeef");
    let plate = KeyInput {
        position: 1,
        source: KeySource::Plate {
            stubs: vec![plates::card_stub(&card.descriptor).unwrap()],
        },
        fingerprint: None,
        path: paths[0].clone(),
        xpub: x,
    };
    let set = SeatCase {
        seeds: vec![b(), c()],
        ..case.clone()
    }
    .seed_set()
    .unwrap();
    let keys = vec![plate.clone()];
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.seeds = set.as_ref();
    inputs.keys = &keys;
    let s = seating::seat(&card, &inputs).unwrap();
    assert_eq!(fill(&s, 0).xpub, x, "the plate's own xpub is kept");
    // The same key with another network and depth: not a mismatch, but
    // set aside (CD m-5); the card's xpub is kept.
    let mut meta = plate.clone();
    meta.xpub.network = bitcoin::NetworkKind::Main;
    meta.xpub.depth = 1;
    let keys = vec![meta];
    inputs.keys = &keys;
    let s = seating::seat(&card, &inputs).unwrap();
    assert_eq!(fill(&s, 0).xpub, card.keyed_xpub(0).unwrap());
    assert_eq!(s.set_aside.len(), 1, "{:?}", s.set_aside);
    let mut bad = plate;
    bad.xpub.chain_code = ChainCode::from([7u8; 32]);
    let keys = vec![bad];
    inputs.keys = &keys;
    assert_eq!(
        seating::seat(&card, &inputs).unwrap_err(),
        Error::KeyedSeatMismatch {
            seat: 0,
            input: "plate 1".into()
        }
    );
}

/// Spec §5c L3367: an (a0) mismatch is refused in `verify`, `member`,
/// `address`, `create` and `upgrade`.
#[test]
fn m10a_seat_a0_mismatch_refused() {
    for verb in [
        SeatVerb::Verify,
        SeatVerb::Member,
        SeatVerb::Address,
        SeatVerb::Create,
        SeatVerb::Upgrade,
    ] {
        let mut case = keyed0(verb, false);
        case.seeds = vec![b(), c()];
        case.keys = vec![KeySpec::plate_of(0, a2())];
        assert_eq!(
            case.run().unwrap_err(),
            Error::KeyedSeatMismatch {
                seat: 0,
                input: "plate 1".into()
            },
            "{verb:?}"
        );
        case.keys = vec![];
        case.seeds = vec![a2(), b(), c()];
        assert_eq!(
            case.run().unwrap_err(),
            Error::KeyedSeatMismatch {
                seat: 0,
                input: "seed 1".into()
            },
            "{verb:?}"
        );
    }
    assert_eq!(
        Error::KeyedSeatMismatch {
            seat: 0,
            input: "seed 1".into()
        }
        .to_string(),
        "seat 0: the card carries its xpub and seed 1 derives another: a wrong plate, a wrong seed or a wrong passphrase (drop it or fix it), or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)"
    );
}

/// Spec §5c L3373: `export` sets a mismatching input aside with a loud
/// warning (a seed becomes an extra seed, a plate a surplus plate).
#[test]
fn m10a_seat_a0_export_set_aside() {
    let mut case = keyed0(SeatVerb::Export, false);
    case.seeds = vec![a2(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert!(s.extra_seeds.contains(&1));
    assert_eq!(
        s.set_aside,
        vec!["seat 0: the card carries its xpub and seed 1 derives another: set aside, not seated"]
    );
    assert!(s.candidates.is_empty());
    case.seeds = vec![b(), c()];
    case.keys = vec![KeySpec::plate_of(0, a2())];
    let s = case.run().unwrap();
    assert_eq!(
        s.set_aside,
        vec![
            "seat 0: the card carries its xpub and plate 1 derives another: set aside, not seated"
        ]
    );
}

/// Spec §5c L3376: on a card without fingerprints the seed that derives the
/// keyed seat's key is its letter's seed for the unkeyed seats too; every
/// other seed of that letter is set aside.
#[test]
fn m10a_seat_a0_no_fp_letter_seed() {
    let mut case = SeatCase::new(M3, vec![a(), b(), a()], SeatVerb::Export);
    case.keyed = vec![0];
    case.fingerprints = false;
    case.seeds = vec![a2(), a(), b()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Seed(2));
    assert!(s.extra_seeds.contains(&1));
    assert!(s.candidates.is_empty(), "letter A does not collide");
    assert_eq!(s.count(), 1);
    case.verb = SeatVerb::Verify;
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Seed(2));
}

/// Spec §5c L3380: on a card with fingerprints a keyed seat still needs its
/// fingerprint: refused by `verify`, `member` and `address` when a seed of
/// its letter is given, none has its fingerprint and no plate fills it.
#[test]
fn m10a_seat_a0_keyed_needs_fingerprint() {
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address] {
        let mut case = keyed0(verb, true);
        case.seeds = vec![a2(), b(), c()];
        // The seed of its letter is named (errata E52 R2-6, R2-7).
        assert!(
            matches!(
                case.run().unwrap_err(),
                Error::SeatNoFingerprintSeed {
                    seat: 0,
                    letter: 'A',
                    seed: 1,
                    no_passphrase: true,
                    ..
                }
            ),
            "{verb:?}"
        );
        // A plate for the seat fills it; seed A' then fills no seat and
        // agrees with nothing: refused (errata E50, was passed).
        case.keys = vec![KeySpec::plate(0)];
        assert!(
            matches!(
                case.run().unwrap_err(),
                Error::SeedFillsNoSeat {
                    seed: 1,
                    letter: 'A',
                    ..
                }
            ),
            "{verb:?}"
        );
        // Without seed A' the plate fills the seat and the run passes.
        case.seeds = vec![b(), c()];
        assert!(case.run().is_ok(), "{verb:?}");
    }
    let mut case = keyed0(SeatVerb::Export, true);
    case.seeds = vec![a2(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert!(s.extra_seeds.contains(&1));
}

/// Spec §5c L3391: every `@N` is keyed before md-codec derives: unkeyed ones
/// from their seats, keyed ones from the Pubkeys TLV.
#[test]
fn m10a_seat_a0_fill_every_placeholder() {
    let mut case = keyed0(SeatVerb::Verify, true);
    case.seeds = vec![b(), c()];
    let card = case.card().unwrap();
    let s = case.run().unwrap();
    let full = s.filled_descriptor(&card.descriptor).unwrap();
    let pks = full.tlv.pubkeys.as_ref().unwrap();
    assert_eq!(
        pks.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert_eq!(pks[0], card.descriptor.tlv.pubkeys.as_ref().unwrap()[0]);
    let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
    let m = ev.member(0, 0).unwrap();
    assert!(mr_codec::render::render_member(&full, &m, T).is_ok());
    assert!(mr_codec::render::render_member(&card.descriptor, &m, T).is_err());
    // A seat left empty is refused.
    let empty = Seating {
        seats: vec![None, None, None],
        ..s.clone()
    };
    assert!(empty.filled_descriptor(&card.descriptor).is_err());
}

/// Spec §5c L3392: a seed that fills a keyed seat still fills its unkeyed
/// seats.
#[test]
fn m10a_seat_a0_seed_fills_unkeyed() {
    let mut case = SeatCase::new(M3, vec![a(), b(), a()], SeatVerb::Verify);
    case.keyed = vec![0];
    case.seeds = vec![a(), b()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert_eq!(fill(&s, 2).filler, Filler::Seed(1));
}

/// Spec §5c L3393: (a) a plate fills its seat; a disagreeing bundle child
/// is warned and not used.
#[test]
fn m10a_seat_prec_a_plate() {
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    let s = case.run().unwrap();
    for i in 0..3 {
        assert_eq!(fill(&s, i).filler, Filler::Key(usize::from(i) + 1));
    }
    // The hot seat: a plate beside the parent whose child disagrees.
    let mut case = hot3(SeatVerb::Export, true);
    case.seeds = vec![parent(), b(), c()];
    case.keys = vec![KeySpec::plate_of(3, SeedSpec::tag(10, "k-other"))];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 3).filler, Filler::Key(1));
    assert!(
        has(
            &s.warnings,
            "seat 3: child 24/0 of seed 1 gives another key than plate 1: the plate fills the seat; the child is not used"
        ),
        "{:?}",
        s.warnings
    );
}

/// Spec §5c L3399: (b) with a Fingerprints TLV, the seed of the seat's
/// letter whose fingerprint is the seat's; another is an extra seed.
#[test]
fn m10a_seat_prec_b_fp() {
    // `export`, which keeps an extra seed for `held` accounts.
    let mut case = m3(SeatVerb::Export);
    case.seeds = vec![a2(), a(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::Seed(2));
    assert_eq!(
        fill(&s, 0).confirmations,
        vec![Confirmation::FingerprintsTlv]
    );
    assert_eq!(s.extra_seeds, BTreeSet::from([1]));
    // `verify` refuses the extra seed, which derives no seat's key (errata
    // E50: an extra seed no plate or fingerprint checks is never passed
    // silently by a verb that hands out keys).
    case.verb = SeatVerb::Verify;
    assert!(matches!(
        case.run().unwrap_err(),
        Error::SeedFillsNoSeat {
            seed: 1,
            letter: 'A',
            ..
        }
    ));
}

/// Spec §5c L3402: (c) without a Fingerprints TLV, the seed of its letter.
#[test]
fn m10a_seat_prec_c_letter() {
    let mut case = m3(SeatVerb::Verify);
    case.fingerprints = false;
    case.seeds = vec![a(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::Seed(1));
    assert!(!fill(&s, 0).confirmed());
    assert_eq!(
        fill(&s, 0).master_fingerprint,
        Some(a().seed().unwrap().master_fingerprint())
    );
}

/// Spec §5c L3404: (d) the hot seat takes only the child the bundle entry
/// names, derived from the given seeds of the parent's letter.
#[test]
fn m10a_seat_prec_d_hot_child() {
    let mut case = hot3(SeatVerb::Verify, true);
    case.seeds = vec![parent(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(
        fill(&s, 3).filler,
        Filler::Child {
            parent: 1,
            length: ChildLength::Words24,
            index: 0
        }
    );
    assert_eq!(
        fill(&s, 3).confirmations,
        vec![Confirmation::FingerprintsTlv]
    );
    assert_eq!(fill(&s, 0).filler, Filler::Seed(1));
    assert_eq!(
        fill(&s, 3).master_fingerprint,
        Some(hot_child().seed().unwrap().master_fingerprint())
    );
}

/// Spec §5c L3409: a derived child whose letter is not the entry's is
/// dropped with the warning.
#[test]
fn m10a_seat_prec_d_drop_warning() {
    let stranger = a2();
    let x = stranger
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap()
        .letter();
    assert_ne!(x, 10, "the test's stranger must not have a K child");
    // Spec §18 item 5: with the TLV, `export` refuses the stranger as a seed
    // of seat 0's letter no seat's fingerprint matches.
    let mut case = hot3(SeatVerb::Export, true);
    case.seeds = vec![stranger.clone(), b(), c()];
    assert!(matches!(
        case.run().unwrap_err(),
        Error::SeatNoFingerprintSeed {
            seat: 0,
            letter: 'A',
            seed: 1,
            no_passphrase: true,
            ..
        }
    ));
    // `member` keeps the drop warning's own row; here, without the TLV.
    let mut case = hot3(SeatVerb::Export, false);
    case.seeds = vec![stranger, b(), c()];
    let s = case.run().unwrap();
    let want = format!(
        "seed 1 has letter A but its child 24/0 has letter {}, not K: seed 1 is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase)",
        mr_codec::header::letter_char(x)
    );
    assert!(has(&s.warnings, &want), "{:?}", s.warnings);
    assert!(s.seats[3].is_none());
}

/// Spec §5c L3419: without a Fingerprints TLV, (d) fills only when exactly
/// one child is kept and no other given seed has the child letter; a seed
/// identical to the child is that child.
#[test]
fn m10a_seat_prec_d_candidates_no_tlv() {
    let mut case = hot3(SeatVerb::Export, false);
    case.seeds = vec![parent(), b(), c()];
    let s = case.run().unwrap();
    assert!(matches!(
        fill(&s, 3).filler,
        Filler::Child { parent: 1, .. }
    ));
    // The child's own words: merged with the derived child.
    case.seeds = vec![parent(), b(), c(), hot_child()];
    let s = case.run().unwrap();
    assert!(matches!(
        fill(&s, 3).filler,
        Filler::Child { parent: 1, .. }
    ));
    assert!(s.candidates.is_empty());
    // Another seed of letter K: two candidates, one factor.
    case.seeds = vec![parent(), b(), c(), SeedSpec::tag(10, "k-other")];
    let s = case.run().unwrap();
    assert!(s.seats[3].is_none());
    let labels: Vec<&str> = s.candidates[&3].iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(labels[0].starts_with("child 24/0 of seed 1"), "{labels:?}");
    assert!(labels[1].starts_with("seed 4"), "{labels:?}");
    assert_eq!(s.count(), 2);
}

/// Spec §5c L3429: `member`, `address` and `verify` refuse the candidates.
#[test]
fn m10a_seat_candidates_refused_text() {
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address] {
        let mut case = hot3(verb, false);
        case.seeds = vec![parent(), b(), c(), SeedSpec::tag(10, "k-other")];
        assert_eq!(
            case.run().unwrap_err(),
            Error::SeatCandidates {
                seat: 3,
                letter: 'K',
                first: "child 24/0 of seed 1".into(),
                second: "seed 4".into()
            },
            "{verb:?}"
        );
    }
    assert_eq!(
        Error::SeatCandidates {
            seat: 3,
            letter: 'K',
            first: "child 24/0 of seed 1".into(),
            second: "seed 4".into()
        }
        .to_string(),
        "seat @3, letter K: child 24/0 of seed 1 and seed 4 both have this letter: rerun without the one that is not this card's"
    );
}

/// Spec §5c L3433: the order (a0), (a), (d), (b)/(c), (e); nothing refills
/// an (a0) seat, and (b) never fills a seat (d) filled.
#[test]
fn m10a_seat_prec_order() {
    // (a0) beats (a) and (d): a keyed hot seat.
    let mut case = hot3(SeatVerb::Verify, true);
    case.keyed = vec![3];
    case.seeds = vec![parent(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 3).filler, Filler::PubkeysTlv);
    // (a) beats (d).
    let mut case = hot3(SeatVerb::Verify, true);
    case.seeds = vec![parent(), b(), c()];
    case.keys = vec![KeySpec::plate(3)];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 3).filler, Filler::Key(1));
    // (d) before (b): the child's own seed is also given and matches the
    // seat's fingerprint; the child fills.
    let mut case = hot3(SeatVerb::Verify, true);
    case.seeds = vec![hot_child(), parent(), b(), c()];
    let s = case.run().unwrap();
    assert!(matches!(
        fill(&s, 3).filler,
        Filler::Child { parent: 2, .. }
    ));
}

fn r26() -> SeatCase {
    // Seats A, B, C, I (typed M), I'.
    let i = SeedSpec::tag(8, "i");
    let i2 = SeedSpec::tag(8, "i2");
    let mut case = SeatCase::new(M5, vec![a(), b(), c(), i.clone(), i2], SeatVerb::Export);
    case.letters = Some(vec![0, 1, 2, 12, 8]);
    case.seeds = vec![i];
    case.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    case
}

/// Spec §5c L3439 (r26 M1 vector): (e) fills a seat by fingerprint in
/// `export`; exactly one seating, seat 4 missing.
#[test]
fn m10a_seat_prec_e_fp_over_letter() {
    let case = r26();
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 3).filler, Filler::Seed(1));
    assert!(s.seats[4].is_none());
    assert_eq!(s.missing(), vec![4]);
    assert_eq!(s.count(), 1);
    // With M' (letter M, fingerprint no seat's): an extra seed, still one.
    let mut case = case;
    case.seeds.push(SeedSpec::tag(12, "m-prime"));
    let s = case.run().unwrap();
    assert!(s.extra_seeds.contains(&2));
    assert_eq!(s.count(), 1);
    assert!(s.candidates.is_empty());
    let mut fs = case;
    fs.verb = SeatVerb::ForSpend;
    assert_eq!(fill(&fs.run().unwrap(), 3).filler, Filler::Seed(1));
}

/// Spec §5c L3444: (e)'s warning.
#[test]
fn m10a_seat_prec_e_warning() {
    let s = r26().run().unwrap();
    assert!(
        has(
            &s.warnings,
            "card letter M for seat 3, seed 1 has letter I and this seat's fingerprint: the card's seat map is wrong for this seat; the seed is used"
        ),
        "{:?}",
        s.warnings
    );
}

/// Spec §5c L3450: a seed whose fingerprint is some seat's is a candidate
/// for no other seat.
#[test]
fn m10a_seat_fp_seed_no_other_candidate() {
    let s = r26().run().unwrap();
    assert!(!s.candidates.contains_key(&4), "{:?}", s.candidates);
    assert_eq!(s.missing(), vec![4]);
}

/// Spec §5c L3455: `verify`, `member` and `address` refuse the (e) case.
#[test]
fn m10a_seat_prec_e_refused_hand_out() {
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address] {
        let mut case = r26();
        case.verb = verb;
        assert_eq!(
            case.run().unwrap_err(),
            Error::FingerprintOverLetter {
                seat: 3,
                card_letter: 'M',
                seed: 1,
                seed_letter: 'I'
            },
            "{verb:?}"
        );
    }
    assert_eq!(
        Error::FingerprintOverLetter {
            seat: 3,
            card_letter: 'M',
            seed: 1,
            seed_letter: 'I'
        }
        .to_string(),
        "card letter M for seat 3, seed 1 has letter I and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit"
    );
}

/// Spec §5c L3473: on a card with fingerprints, another seed of the child
/// letter is an extra seed, with a warning.
#[test]
fn m10a_seat_child_letter_extra_seed_warn() {
    let mut case = hot3(SeatVerb::Export, true);
    case.seeds = vec![parent(), b(), c(), SeedSpec::tag(10, "k-other")];
    let s = case.run().unwrap();
    assert!(matches!(fill(&s, 3).filler, Filler::Child { .. }));
    assert!(s.extra_seeds.contains(&4));
    assert!(
        has(
            &s.warnings,
            "seed 4 has letter K, the hot seat's, but is not child 24/0 of seed 1"
        ),
        "{:?}",
        s.warnings
    );
}

/// Spec §5c L3475: `export --child` pins the hot child; no child is derived
/// from the parent-letter seeds.
#[test]
fn m10a_seat_child_declared_pins() {
    // Entry A/24/1 → K. The right parent is `A139`; the stranger `A214`
    // (letter A) also has a 24/1 child of letter K.
    let entry = HotEntry {
        parent: 0,
        length: ChildLength::Words24,
        index: 1,
        child_letter: 10,
    };
    let child = SeedSpec::child(0, A_C0B_C1K, 24, 1);
    let mut case = SeatCase::new(
        HOT3,
        vec![SeedSpec::tag(0, A_C0B_C1K), b(), c(), child.clone()],
        SeatVerb::Export,
    );
    case.hot = Some(entry);
    case.fingerprints = false;
    case.seeds = vec![child, SeedSpec::tag(0, A_C0A_C1K), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(s.candidates[&3].len(), 2, "without --child: two candidates");
    case.child = Some(1);
    let s = case.run().unwrap();
    assert_eq!(
        fill(&s, 3).filler,
        Filler::Child {
            parent: 1,
            length: ChildLength::Words24,
            index: 1
        }
    );
    assert!(s.candidates.is_empty());
    assert_eq!(s.count(), 1);
}

/// Spec §5c L3479: with no seed of the parent's letter, (d) fills nothing
/// and the hot seat is an ordinary lettered seat.
#[test]
fn m10a_seat_hot_no_parent_lettered() {
    for fingerprints in [true, false] {
        let mut case = hot3(SeatVerb::Verify, fingerprints);
        case.seeds = vec![hot_child(), b(), c()];
        case.keys = vec![KeySpec::plate(0)];
        let s = case.run().unwrap();
        assert_eq!(fill(&s, 3).filler, Filler::Seed(1), "{fingerprints}");
    }
}

/// Spec §5c L3491: a child seated by (d) is labelled by its parent's
/// letter, length and index.
#[test]
fn m10a_seat_child_label() {
    let mut case = hot3(SeatVerb::Verify, true);
    case.seeds = vec![parent(), b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 3).label, "seat 3: child 24/0 of seed A");
}

/// Spec §5c L3499: an unconfirmed child that (d) seats alone on a card
/// without fingerprints is labelled so, in every verb.
#[test]
fn m10a_seat_unconfirmed_child_label() {
    for verb in [SeatVerb::Verify, SeatVerb::Export, SeatVerb::ForSpend] {
        let mut case = hot3(verb, false);
        case.seeds = vec![parent(), b(), c()];
        let s = case.run().unwrap();
        assert!(!fill(&s, 3).confirmed());
        assert!(
            has(
                &s.warnings,
                "unconfirmed: if seed 1 is not the parent, or its passphrase is wrong, this seat is missing"
            ),
            "{verb:?}: {:?}",
            s.warnings
        );
    }
}

/// Spec §5c L3513: a key a seed and a plate both supply is used once; they
/// agree and the plate confirms the seed.
#[test]
fn m10a_seat_seed_plate_once() {
    let mut case = m3(SeatVerb::Verify);
    case.fingerprints = false;
    case.seeds = vec![a(), b(), c()];
    case.keys = vec![KeySpec::plate(2)];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Key(1));
    assert_eq!(fill(&s, 2).confirmations, vec![Confirmation::Plate(1)]);
    assert!(!s.extra_seeds.contains(&3), "the seed is used, not extra");
    // Disagreeing, outside `export` and `member --for-spend`: refused.
    case.seeds = vec![a(), b(), SeedSpec::tag(2, "c-prime")];
    assert_eq!(
        case.run().unwrap_err(),
        Error::SeedPlateDisagree {
            given: false,
            seat: 2,
            seed: 3,
            kind: "plate",
            plate: 1,
            no_passphrase: true,
            same_fp: None,
            fp_differs: None,
        }
    );
}

/// Spec §5c L3619: in `export` a seed and a plate that disagree are a loud
/// warning: the plate fills, the seed's seating is a candidate.
#[test]
fn m10a_seat_seed_plate_disagree_warn() {
    let mut case = m3(SeatVerb::Export);
    case.fingerprints = false;
    case.seeds = vec![a(), b(), SeedSpec::tag(2, "c-prime")];
    case.keys = vec![KeySpec::plate(2)];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Key(1));
    let want = "seat 2: seed 3 and plate 1 give different keys: the plate fills the seat";
    assert!(has(&s.warnings, want), "{:?}", s.warnings);
    assert_eq!(s.candidates[&2].len(), 1);
    assert!(s.candidates[&2][0].label.starts_with("seed 3"));
    assert_eq!(s.count(), 2);
    case.verb = SeatVerb::ForSpend;
    let s = case.run().unwrap();
    assert!(has(&s.warnings, want));
    assert!(has(&s.warnings, "@2=seed 3"), "{:?}", s.warnings);
}

fn shared_c(n_seeds: usize, equal: bool) -> SeatCase {
    // Seats 3 and 4 of letter C, fingerprints no given seed has.
    let c1 = SeedSpec::tag(2, "c1");
    let c2 = if equal {
        c1.clone()
    } else {
        SeedSpec::tag(2, "c2")
    };
    let mut case = SeatCase::new(
        M5,
        vec![a(), b(), SeedSpec::tag(3, "d"), c1, c2],
        SeatVerb::Export,
    );
    case.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    case.seeds = (0..n_seeds)
        .map(|k| SeedSpec::tag(2, &format!("c-other-{k}")))
        .collect();
    case
}

/// Spec §5c L3517: with a Fingerprints TLV two seeds of one letter are
/// seated by fingerprint; spec §18 item 5: `export` counts no factor for a
/// seat no given seed matches, it refuses.
#[test]
fn m10a_seat_shared_letter_tlv() {
    let c1 = SeedSpec::tag(2, "c1");
    let c2 = SeedSpec::tag(2, "c2");
    let mut case = SeatCase::new(M4, vec![a(), b(), c1.clone(), c2.clone()], SeatVerb::Verify);
    case.seeds = vec![a(), b(), c2, c1];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 2).filler, Filler::Seed(4));
    assert_eq!(fill(&s, 3).filler, Filler::Seed(3));
    // Spec §18 item 5: `export` counts no factor for such a seat; it refuses
    // (item 4's error) at seat 3, the first seat of letter C that no given
    // seed has the fingerprint of.
    for (n, equal) in [
        (3, false),
        (4, false),
        (5, false),
        (6, false),
        (3, true),
        (4, true),
        (5, true),
        (1, false),
    ] {
        assert!(
            matches!(
                shared_c(n, equal).run().unwrap_err(),
                Error::SeatNoFingerprintSeed {
                    seat: 3,
                    letter: 'C',
                    seed: 1,
                    no_passphrase: true,
                    ..
                }
            ),
            "{n} seeds, equal {equal}"
        );
    }
}

/// Spec §5c L3523: `member`, `address` and `verify` refuse a seat no given
/// seed of its letter matches by fingerprint; spec §18 item 5: `export` too.
#[test]
fn m10a_seat_no_fp_match_refused() {
    for verb in [
        SeatVerb::Verify,
        SeatVerb::Member,
        SeatVerb::Address,
        SeatVerb::Export,
    ] {
        let mut case = m3(verb);
        case.seeds = vec![a(), b(), SeedSpec::tag(2, "c-prime")];
        // The seed of its letter is named (errata E52 R2-6, R2-7).
        assert!(
            matches!(
                case.run().unwrap_err(),
                Error::SeatNoFingerprintSeed {
                    seat: 2,
                    letter: 'C',
                    seed: 3,
                    no_passphrase: true,
                    ..
                }
            ),
            "{verb:?}"
        );
    }
}

/// Spec §5c L3550: without a Fingerprints TLV, two given seeds of a letter
/// the seat map uses are refused by `member`, `address` and `verify`;
/// `export` scans each.
#[test]
fn m10a_seat_shared_letter_no_tlv_refused() {
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address] {
        let mut case = m3(verb);
        case.fingerprints = false;
        case.seeds = vec![a(), b(), c(), SeedSpec::tag(2, "c-prime")];
        assert_eq!(
            case.run().unwrap_err(),
            Error::SharedLetterNoFingerprints {
                a: 3,
                b: 4,
                letter: 'C'
            },
            "{verb:?}"
        );
    }
    assert_eq!(
        Error::SharedLetterNoFingerprints {
            a: 2,
            b: 5,
            letter: 'C'
        }
        .to_string(),
        "seeds 2 and 5 both carry letter C (word 1 in C's block of 128); on this card the seats of letter C are filled by one seed. The owner made two seeds with one letter, or one of these belongs to another card or wallet. Run again with one of them"
    );
    let mut case = m3(SeatVerb::Export);
    case.fingerprints = false;
    case.seeds = vec![a(), b(), c(), SeedSpec::tag(2, "c-prime")];
    let s = case.run().unwrap();
    assert_eq!(s.candidates[&2].len(), 2);
    assert_eq!(s.count(), 2);
}

/// Spec §5c L3570: two extra seeds sharing a letter the map does not use
/// are not refused.
#[test]
fn m10a_seat_extra_seeds_shared_letter_ok() {
    let mut case = m3(SeatVerb::Export);
    case.fingerprints = false;
    case.seeds = vec![
        a(),
        b(),
        c(),
        SeedSpec::tag(3, "d1"),
        SeedSpec::tag(3, "d2"),
    ];
    let s = case.run().unwrap();
    assert_eq!(s.extra_seeds, BTreeSet::from([4, 5]));
    // `verify` refuses neither, for sharing a letter (no
    // `SharedLetterNoFingerprints`) or as unchecked: a letter no seat uses
    // is warned of (errata E50 reading 2, option A, the review JF r1 fold;
    // the GREEN of E50 had refused them).
    case.verb = SeatVerb::Verify;
    let s = case.run().unwrap();
    assert_eq!(s.extra_seeds, BTreeSet::from([4, 5]));
    for n in [4, 5] {
        assert!(
            s.warnings
                .iter()
                .any(|w| w.starts_with(&format!("seed {n} (letter D, fp "))
                    && w.ends_with(
                        "fills no seat of this card: not checked here; verify it with its own card"
                    )),
            "{:?}",
            s.warnings
        );
    }
}

/// Spec §5c L3583: each seat reported confirmed or unconfirmed, by source.
#[test]
fn m10a_seat_confirmation_report() {
    let mut case = keyed0(SeatVerb::Verify, true);
    case.seeds = vec![b(), c()];
    let s = case.run().unwrap();
    assert_eq!(
        s.confirmation_report(),
        vec![
            "seat @0: confirmed by the Pubkeys TLV",
            "seat @1: confirmed by the Fingerprints TLV",
            "seat @2: confirmed by the Fingerprints TLV",
        ]
    );
    let mut case = m3(SeatVerb::Verify);
    case.fingerprints = false;
    case.seeds = vec![a(), b(), c()];
    case.keys = vec![KeySpec::plate(1), KeySpec::record(2)];
    let s = case.run().unwrap();
    assert_eq!(
        s.confirmation_report(),
        vec![
            "seat @0: unconfirmed",
            "seat @1: confirmed by seed 2 (plate 1 agrees)",
            "seat @2: confirmed by seed 3 (record 2 agrees)",
        ]
    );
    // A funded witness confirms every seat.
    let card = case.card().unwrap();
    let set = case.seed_set().unwrap();
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.seeds = set.as_ref();
    inputs.witness = true;
    let s = seating::seat(&card, &inputs).unwrap();
    assert_eq!(
        s.confirmation_report()[0],
        "seat @0: confirmed by the funded witness"
    );
}

/// Spec §5c L3625: `member` and `address` need every seat supplied and
/// every seed-supplied seat confirmed.
#[test]
fn m10a_seat_member_address_all_confirmed() {
    for verb in [SeatVerb::Member, SeatVerb::Address] {
        let mut case = m3(verb);
        case.fingerprints = false;
        case.seeds = vec![a(), b(), c()];
        assert_eq!(
            case.run().unwrap_err(),
            Error::SeatsUnconfirmed {
                seats: "@0, @1, @2".into()
            }
        );
        let card = case.card().unwrap();
        let set = case.seed_set().unwrap();
        let mut inputs = SeatingInputs::new(verb);
        inputs.seeds = set.as_ref();
        inputs.accept_unconfirmed = true;
        let s = seating::seat(&card, &inputs).unwrap();
        assert!(has(
            &s.warnings,
            "nothing on this card checks these seeds: a wrong passphrase gives a valid address you cannot spend from; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each"
        ));
        let mut fp_card = m3(verb);
        fp_card.seeds = vec![a(), b(), c()];
        assert!(fp_card.run().is_ok());
        fp_card.seeds = vec![a(), b()];
        assert!(matches!(
            fp_card.run().unwrap_err(),
            Error::SeatMissing { seat: 2, .. }
        ));
    }
}

/// Seated xpubs reach `bip388_policy` (FOLLOWUPS `mr-bip388-seated-xpubs`):
/// every seat's full xpub and master fingerprint, and the policy is
/// registrable.
#[test]
fn m10a_seat_render_seats_full_xpubs() {
    let mut case = m3(SeatVerb::Member);
    case.seeds = vec![a(), b()];
    case.keys = vec![KeySpec::plate(2)];
    let card = case.card().unwrap();
    let paths = card.paths().unwrap();
    let s = case.run().unwrap();
    let seats = s.render_seats();
    let x0 = a().seed().unwrap().xpub_at(&paths[0], T).unwrap();
    let got = seats[0].as_ref().unwrap();
    assert_eq!(got.xpub, x0);
    assert_eq!(
        got.master_fingerprint,
        Some(a().seed().unwrap().master_fingerprint())
    );
    let x2 = c().seed().unwrap().xpub_at(&paths[2], T).unwrap();
    assert_eq!(seats[2].as_ref().unwrap().xpub, x2);
    let full = s.filled_descriptor(&card.descriptor).unwrap();
    let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
    let m = ev.member(0, 0).unwrap();
    let policy = mr_codec::render::bip388_policy(&full, &m, T, &seats).unwrap();
    assert!(policy.registrable(), "{policy:?}");
}

// ------------------------------------------------------------ at create

fn create_seats(owners: &[SeedSpec], with_fp: bool) -> Vec<CreateSeat> {
    let card = SeatCase::new(
        &format!(
            "wsh(multi(2,{}))",
            (0..owners.len())
                .map(|i| format!("@{i}"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        owners.to_vec(),
        SeatVerb::Create,
    )
    .card()
    .unwrap();
    let paths = card.paths().unwrap();
    owners
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let seed = o.seed().unwrap();
            CreateSeat {
                path: paths[i].clone(),
                xpub: seed.xpub_at(&paths[i], T).unwrap(),
                fingerprint: with_fp.then(|| seed.master_fingerprint()),
                typed: i as u32,
            }
        })
        .collect()
}

fn seed_set(specs: &[SeedSpec]) -> mr_codec::seeds::SeedSet {
    let words: Vec<_> = specs.iter().map(|s| s.words().unwrap()).collect();
    let refs: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    read(&refs)
}

fn letter_inputs(seeds: Option<&mr_codec::seeds::SeedSet>) -> LetterInputs<'_> {
    LetterInputs {
        seeds,
        fingerprints: true,
        network: T,
        ..LetterInputs::default()
    }
}

/// Spec §5c L2972: with `--seeds` each seat takes the letter of the seed
/// that derives its key at its origin path.
#[test]
fn m10a_letter_from_seeds_at_path() {
    let seats = create_seats(&[a(), b(), c()], false);
    let set = seed_set(&[c(), a(), b()]);
    let r = seating::create_letters(&seats, &letter_inputs(Some(&set))).unwrap();
    assert_eq!(r.letters, vec![0, 1, 2]);
    assert_eq!(
        r.fingerprints,
        vec![
            Some(a().seed().unwrap().master_fingerprint()),
            Some(b().seed().unwrap().master_fingerprint()),
            Some(c().seed().unwrap().master_fingerprint())
        ]
    );
    // A key no seed derives at its path needs `--seat-map` or `--word1`.
    let set = seed_set(&[a(), b()]);
    let mut inp = letter_inputs(Some(&set));
    let mut seats_fp = create_seats(&[a(), b(), c()], true);
    assert_eq!(
        seating::create_letters(&seats_fp, &inp).unwrap_err(),
        Error::SeatNoLetter(2)
    );
    inp.seat_map = Some(vec![0, 1, 2]);
    assert_eq!(
        seating::create_letters(&seats_fp, &inp).unwrap().letters,
        vec![0, 1, 2]
    );
    // The seed's key at another path does not count. The seat carries
    // that seed's fingerprint, so the key is named (errata E52 R2-3,
    // journey J4 N3); without fingerprints the seat has no letter, and
    // seed 1, which derives no seat, is named as possibly its seed (errata
    // E52 R2-6).
    seats_fp[0].path = seats_fp[1].path.clone();
    inp.seat_map = None;
    assert_eq!(
        seating::create_letters(&seats_fp, &inp).unwrap_err(),
        Error::SeedKeyOtherPath {
            seed: 1,
            letter: 'A',
            fingerprint: a().seed().unwrap().master_fingerprint().to_string(),
            seat: 0,
            path: format!("m/{}", seats_fp[1].path),
            md1_key: false,
            derives: None,
        }
    );
    seats_fp[0].fingerprint = None;
    assert_eq!(
        seating::create_letters(&seats_fp, &inp).unwrap_err(),
        Error::SeedFillsNoSeat {
            given: false,
            seed: 1,
            letter: 'A',
            fingerprint: a().seed().unwrap().master_fingerprint().to_string(),
            sibling: false,
            seat: Some(seats_fp[0].typed),
        }
    );
}

/// Spec §5c L2986: two different seeds with the same letter are refused,
/// naming both.
#[test]
fn m10a_letter_two_seeds_refused() {
    let seats = create_seats(&[a(), b(), c()], true);
    let set = seed_set(&[a(), b(), c(), a2()]);
    let e = seating::create_letters(&seats, &letter_inputs(Some(&set))).unwrap_err();
    assert_eq!(
        e,
        Error::LetterTwoSeeds {
            a: "seed 1".into(),
            b: "seed 4".into(),
            letter: 'A'
        }
    );
    assert_eq!(
        e.to_string(),
        "seed 1 and seed 4 are two different seeds with letter A: make a new seed for one of them with a free letter; an heir holding both could not tell them apart"
    );
    // Seats whose keys have different origin fingerprints and one letter.
    let seats = create_seats(&[a(), a2(), c()], true);
    let mut inp = letter_inputs(None);
    inp.seat_map = Some(vec![0, 0, 2]);
    assert_eq!(
        seating::create_letters(&seats, &inp).unwrap_err(),
        Error::LetterTwoSeeds {
            a: "seat @0".into(),
            b: "seat @1".into(),
            letter: 'A'
        }
    );
}

/// Spec §5c L2996: equal fingerprints need equal letters.
#[test]
fn m10a_letter_fp_disagree_refused() {
    let seats = create_seats(&[a(), a(), c()], true);
    let mut inp = letter_inputs(None);
    inp.seat_map = Some(vec![0, 1, 2]);
    assert_eq!(
        seating::create_letters(&seats, &inp).unwrap_err(),
        Error::LetterFingerprintDisagree {
            a: 0,
            b: 1,
            why: "equal master fingerprints need one letter, not A and B".into()
        }
    );
    inp.seat_map = Some(vec![0, 0, 2]);
    assert!(seating::create_letters(&seats, &inp).is_ok());
}

/// Spec §5c L3037: without the Fingerprints TLV a typed letter no seed and
/// no `--word1` confirms is refused unless `--accept-typed-letter`.
#[test]
fn m10a_letter_typed_nofp_refused() {
    let seats = create_seats(&[a(), b()], false);
    let mut inp = letter_inputs(None);
    inp.fingerprints = false;
    inp.seat_map = Some(vec![0, 1]);
    // Both seats unconfirmed: named in one refusal (errata E51 "fix-list
    // Minors and Nits", journey J4 F9).
    let e = seating::create_letters(&seats, &inp).unwrap_err();
    assert_eq!(
        e,
        Error::LettersTypedUnconfirmed {
            seats: "@0 (letter A) and @1 (letter B)".into(),
            flags: "--accept-typed-letter @0 --accept-typed-letter @1".into(),
            word1: true,
        }
    );
    // One seat unconfirmed: its own refusal.
    inp.accept_typed = BTreeSet::from([1]);
    let e = seating::create_letters(&seats, &inp).unwrap_err();
    assert_eq!(
        e,
        Error::LetterTypedUnconfirmed {
            seat: 0,
            typed: 0,
            letter: 'A',
            first: "abandon",
            last: "avocado",
            word1: true,
        }
    );
    assert_eq!(
        e.to_string(),
        "seat 0: letter A typed, not checked against a seed (block `abandon` … `avocado`): on this card a wrong letter cannot be corrected at recovery; give its seed or `--word1`, or pass `--accept-typed-letter @0`"
    );
    inp.accept_typed = BTreeSet::from([0, 1]);
    let r = seating::create_letters(&seats, &inp).unwrap();
    assert!(has(&r.prints, "seat map unverified"));
    assert!(has(
        &r.prints,
        "seat 0: letter A typed, not checked against a seed (block `abandon` … `avocado`): the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit before the first deposit; on this card a wrong letter cannot be corrected at recovery"
    ));
    // `--word1` confirms a seat.
    inp.accept_typed = BTreeSet::from([1]);
    inp.word1 = BTreeMap::from([(0, a().seed().unwrap().word1().to_string())]);
    assert!(seating::create_letters(&seats, &inp).is_ok());
    // With fingerprints: printed, not refused.
    let seats = create_seats(&[a(), b()], true);
    let mut inp = letter_inputs(None);
    inp.seat_map = Some(vec![0, 1]);
    let r = seating::create_letters(&seats, &inp).unwrap();
    assert!(
        has(
            &r.prints,
            "seat 1: letter B typed, not checked against a seed (block `avoid` … `cable`): the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit before the first deposit"
        ),
        "{:?}",
        r.prints
    );
}

/// Spec §5c L3002: `upgrade` admits two seeds of one letter only with the
/// Fingerprints TLV, seated by fingerprint.
#[test]
fn m10a_upgrade_shared_letter_by_fp() {
    let c1 = SeedSpec::tag(2, "c1");
    let c2 = SeedSpec::tag(2, "c2");
    let seats = create_seats(&[a(), c1.clone(), c2.clone()], true);
    let set = seed_set(&[a(), c1, c2]);
    let mut inp = letter_inputs(Some(&set));
    inp.upgrade = true;
    let r = seating::create_letters(&seats, &inp).unwrap();
    assert_eq!(r.letters, vec![0, 2, 2]);
    assert!(has(
        &r.prints,
        "seats @1, @2 share letter C and are told apart only by this card's fingerprints: an heir must give every seed of letter C"
    ));
    inp.fingerprints = false;
    assert_eq!(
        seating::create_letters(&seats, &inp).unwrap_err(),
        Error::UpgradeSharedLetterNoFingerprints {
            seats: "@1, @2".into(),
            letter: 'C'
        }
    );
    inp.fingerprints = true;
    inp.upgrade = false;
    assert!(matches!(
        seating::create_letters(&seats, &inp).unwrap_err(),
        Error::LetterTwoSeeds { letter: 'C', .. }
    ));
}

/// Spec §5c L3592: `create` and `upgrade` refuse a seat whose master
/// fingerprint nothing gives, unless `--no-fingerprints`.
#[test]
fn m10a_seat_unknown_fp_refused() {
    let seats = create_seats(&[a(), b()], false);
    let set = seed_set(&[a()]);
    let mut inp = letter_inputs(Some(&set));
    inp.seat_map = Some(vec![0, 1]);
    let e = seating::create_letters(&seats, &inp).unwrap_err();
    assert_eq!(e, Error::SeatNoFingerprintKnown(1));
    assert_eq!(
        e.to_string(),
        "seat 1: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`"
    );
    inp.fingerprints = false;
    inp.accept_typed = BTreeSet::from([1]);
    assert!(seating::create_letters(&seats, &inp).is_ok());
    let seats = create_seats(&[a(), b()], true);
    let mut inp = letter_inputs(Some(&set));
    inp.seat_map = Some(vec![0, 1]);
    assert!(seating::create_letters(&seats, &inp).is_ok());
}

// ---------------------------------------------------------------- vectors

/// Spec §5c L3191 (V): the keyed-card family: a 2-of-3 keyed for `@0` only,
/// ms1 A lost.
#[test]
fn m10a_seat_vec_a0_keyed_card() {
    // Fingerprints: B, C fill @1, @2; @0 from the Pubkeys TLV.
    let mut case = keyed0(SeatVerb::Verify, true);
    case.seeds = vec![b(), c()];
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert_eq!(fill(&s, 1).filler, Filler::Seed(1));
    // No fingerprints, A' given: refused by verify, set aside by export.
    let mut nofp = keyed0(SeatVerb::Verify, false);
    nofp.seeds = vec![a2(), b(), c()];
    assert_eq!(
        nofp.run().unwrap_err().to_string(),
        "seat 0: the card carries its xpub and seed 1 derives another: a wrong plate, a wrong seed or a wrong passphrase (drop it or fix it), or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)"
    );
    nofp.verb = SeatVerb::Export;
    let s = nofp.run().unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
    assert!(s.extra_seeds.contains(&1));
    // Fingerprints, A' given: "no given seed has its fingerprint".
    let mut fpc = keyed0(SeatVerb::Verify, true);
    fpc.seeds = vec![a2(), b(), c()];
    // Seed A' is named, with both fingerprints (errata E52 R2-6, R2-7).
    // (Errata E53 batch N1, M-j: the kit sentence and the ready `mk encode`.)
    let got = fpc.run().unwrap_err().to_string();
    let want = format!(
        "seat @0, letter A: no given seed has its fingerprint; seed 1 has this letter but fp {}, not the card's {}: a wrong seed or a wrong passphrase? check the seed words and its passphrase (no passphrase was given), or give seat @0's mk1 plate with `--keys` (kits that do not hold seat @0's seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @0, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does)), or, once its seat check matches the seat holder's (a plate minted from a record is only filled: nothing on this card ties its key to this wallet), mint it: `mk encode --xpub ",
        a2().seed().unwrap().master_fingerprint(),
        a().seed().unwrap().master_fingerprint()
    );
    assert!(got.starts_with(&want), "{got}");
    assert!(got.contains("--origin-fingerprint "), "{got}");
    // The right A: passes, @0 confirmed by the Pubkeys TLV; `member
    // --for-spend --seeds A,B` too.
    fpc.seeds = vec![a(), b(), c()];
    let s = fpc.run().unwrap();
    assert!(
        fill(&s, 0)
            .confirmations
            .contains(&Confirmation::PubkeysTlv)
    );
    fpc.verb = SeatVerb::ForSpend;
    fpc.seeds = vec![a(), b()];
    let s = fpc.run().unwrap();
    assert_eq!(s.missing(), vec![2]);
    let j = committed("m10a_seat_vec_a0_keyed_card");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 6);
    for c in cases {
        let case = SeatCase::from_json(&c["case"]).unwrap();
        match case.run() {
            Ok(s) => {
                assert_eq!(c["outcome"], "pass", "{}", c["label"]);
                let fillers: Vec<String> = s
                    .seats
                    .iter()
                    .map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into()))
                    .collect();
                assert_eq!(c["fillers"], serde_json::json!(fillers), "{}", c["label"]);
            }
            Err(e) => {
                assert_eq!(c["outcome"], "refused", "{}", c["label"]);
                assert_eq!(c["refusal"], e.to_string(), "{}", c["label"]);
            }
        }
    }
    manifest_traces("m10a_seat_vec_a0_keyed_card", "m10a_seat_vec_a0_keyed_card");
}

/// Every M10a seating refusal vector replays through the library.
#[test]
fn m10a_seating_refusal_vectors_replay() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.starts_with("m10a_refuse_") || !name.ends_with(".json") {
            continue;
        }
        let stem = name.trim_end_matches(".json");
        let j = committed(stem);
        let case = &j["case"];
        let got = match j["kind"].as_str().unwrap() {
            "seating" => SeatCase::from_json(case).unwrap().run().unwrap_err(),
            "letters" => LettersCase::from_json(case).unwrap().run().unwrap_err(),
            "rule" => RuleCase::from_json(case).unwrap().run().unwrap_err(),
            "bound" => check_bound(
                case["count"].as_u64().unwrap().into(),
                case["k"].as_u64().unwrap() as u32,
            )
            .unwrap_err(),
            "read_key" => {
                let strings: Vec<&str> = case["strings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                plates::read_key(1, &strings).unwrap_err()
            }
            _ => continue,
        }
        .to_string();
        assert_eq!(got, j["refusal"].as_str().unwrap(), "{stem}");
        for row in j["trace_rows"].as_array().unwrap() {
            manifest_traces(stem, row.as_str().unwrap());
        }
        seen += 1;
    }
    assert!(seen >= 25, "{seen} seating refusal vectors");
}

// ---- M10a whole-diff fold (CD I-3, m-1, m-2, m-3, m-5, n-3) -------------------

/// `wsh(multi(2,@0,@1,@2))` keyed for `@0`, every seat at the shared path
/// `m/48'/1'/0'/2'`, with the whole kit's plates.
fn shared_keyed(verb: SeatVerb, fingerprints: bool) -> SeatCase {
    let mut s = keyed0(verb, fingerprints);
    s.shared_path = true;
    s.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    s
}

/// CD I-3: on a keyed card whose seats share one origin path, (a0) takes
/// the plate the §4 rule places at the keyed seat (its key, or its
/// fingerprint) and compares it with the card's: `verify`, `member` and
/// `export` accept the whole kit.
#[test]
fn m10a_seat_a0_shared_path_plates() {
    let shared = path("m/48'/1'/0'/2'");
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Export] {
        let case = shared_keyed(verb, true);
        let card = case.card().unwrap();
        assert_eq!(card.paths().unwrap(), vec![shared.clone(); 3]);
        let s = case
            .run()
            .unwrap_or_else(|e| panic!("{}: {e}", verb.name()));
        assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv, "{}", verb.name());
        assert_eq!(
            fill(&s, 0).xpub,
            a().seed().unwrap().xpub_at(&shared, T).unwrap()
        );
        assert_eq!(fill(&s, 1).filler, Filler::Key(2), "{}", verb.name());
        assert_eq!(fill(&s, 2).filler, Filler::Key(3), "{}", verb.name());
        assert!(s.set_aside.is_empty(), "{}: {:?}", verb.name(), s.set_aside);
        assert_eq!(s.count(), 1);
    }
    // In any order.
    let mut case = shared_keyed(SeatVerb::Verify, true);
    case.keys.reverse();
    let s = case.run().unwrap();
    assert_eq!(fill(&s, 1).filler, Filler::Key(2));
    assert_eq!(fill(&s, 2).filler, Filler::Key(1));
    // The vector replays.
    let j = committed("m10a_seat_vec_a0_shared_path");
    for c in j["cases"].as_array().unwrap() {
        let case = SeatCase::from_json(&c["case"]).unwrap();
        assert!(case.shared_path);
        let s = case.run().unwrap();
        let fillers: Vec<String> = s
            .seats
            .iter()
            .map(|f| f.as_ref().unwrap().filler.text())
            .collect();
        assert_eq!(serde_json::json!(fillers), c["fillers"]);
        assert_eq!(c["set_aside"], serde_json::json!([]));
        assert_eq!(c["count"], "1");
    }
    manifest_traces(
        "m10a_seat_vec_a0_shared_path",
        "m10a_seat_a0_shared_path_plates",
    );
}

/// CD I-3: the plate the §4 rule places at a keyed seat on a shared path
/// (by its fingerprint) that derives another key is compared before it is
/// set aside in `export`, and refused in `verify`.
#[test]
fn m10a_seat_a0_shared_path_mismatch() {
    let run = |verb: SeatVerb| {
        let case = shared_keyed(verb, true);
        let card = case.card().unwrap();
        let mut keys = case.key_inputs().unwrap();
        // Plate 1 carries A's fingerprint but another key.
        keys[0].xpub = a2().seed().unwrap().xpub_at(&keys[0].path, T).unwrap();
        let mut inputs = SeatingInputs::new(verb);
        inputs.keys = &keys;
        seating::seat(&card, &inputs)
    };
    let s = run(SeatVerb::Export).unwrap();
    assert_eq!(
        s.set_aside,
        vec![
            "seat 0: the card carries its xpub and plate 1 derives another: set aside, not seated"
        ]
    );
    assert_eq!(fill(&s, 1).filler, Filler::Key(2));
    assert_eq!(fill(&s, 2).filler, Filler::Key(3));
    assert_eq!(
        run(SeatVerb::Verify).unwrap_err(),
        Error::KeyedSeatMismatch {
            seat: 0,
            input: "plate 1".into()
        }
    );
}

/// CD I-3: without fingerprints the keyed seat's own plate (the same key)
/// is taken at (a0), so `export` counts 2 seatings of the two other plates,
/// not 6.
#[test]
fn m10a_seat_a0_shared_path_no_fp_count() {
    let s = shared_keyed(SeatVerb::Export, false).run().unwrap();
    assert_eq!(s.count(), 2);
    assert_eq!(s.undecided.len(), 1);
    assert_eq!(s.undecided[0].seats, vec![1, 2]);
    assert_eq!(s.undecided[0].keys.len(), 2);
    assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
}

/// CD m-5: a plate whose xpub's network, depth or child number disagrees
/// with its seat is set aside at seating with the reason, not seated to be
/// refused at registration; at a keyed seat the card's xpub is kept.
#[test]
fn m10a_seat_plate_metadata_set_aside() {
    // (a0): the same key, another network.
    let case = keyed0(SeatVerb::Verify, true);
    let card = case.card().unwrap();
    let paths = card.paths().unwrap();
    let mut main = case.clone();
    main.keys = vec![KeySpec::plate(0)];
    main.seeds = vec![b(), c()];
    let set = main.seed_set().unwrap();
    let mut keys = main.key_inputs().unwrap();
    keys[0].xpub.network = bitcoin::NetworkKind::Main;
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.seeds = set.as_ref();
    inputs.keys = &keys;
    let s = seating::seat(&card, &inputs).unwrap();
    assert_eq!(fill(&s, 0).xpub, card.keyed_xpub(0).unwrap());
    assert_eq!(
        s.set_aside,
        vec![
            "seat 0: plate 1 is the card's key, but an xpub of another network than Testnet: set aside, not seated"
        ]
    );
    // (a): a plate at seat 2's path with another network, and one at seat
    // 1's path with another depth; the seeds fill both seats.
    let mut case = m3(SeatVerb::Verify);
    case.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    case.seeds = vec![b(), c()];
    let set = case.seed_set().unwrap();
    let mut keys = case.key_inputs().unwrap();
    keys[2].xpub.network = bitcoin::NetworkKind::Main;
    keys[1].xpub.depth = 4;
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.seeds = set.as_ref();
    inputs.keys = &keys;
    let s = seating::seat(&card_of(&case), &inputs).unwrap();
    assert_eq!(fill(&s, 0).filler, Filler::Key(1));
    assert_eq!(fill(&s, 1).filler, Filler::Seed(1));
    assert_eq!(fill(&s, 2).filler, Filler::Seed(2));
    assert_eq!(
        s.set_aside,
        vec![
            format!(
                "plate 2 at {}: depth 4, but its origin path has 3 components: set aside, not seated",
                plates::show_path(&paths[1])
            ),
            format!(
                "plate 3 at {}: an xpub of another network than Testnet: set aside, not seated",
                plates::show_path(&paths[2])
            ),
        ]
    );
}

fn card_of(case: &SeatCase) -> seating::SeatingCard {
    case.card().unwrap()
}

/// CD m-5, r2-I-1 (errata E29 §3): spec §4 L2159 "treat a missing or
/// different declared fingerprint as a loud warning"; §5c "recovery never
/// blocks on a fingerprint". A plate seated by origin path whose fingerprint
/// differs from the card's is seated in `member --for-spend` and in `export`,
/// with the card's fingerprint and a loud warning naming both.
#[test]
fn m10a_seat_plate_fingerprint_differs() {
    let other = SeedSpec::tag(2, "c-other");
    let mk = |verb: SeatVerb| {
        let mut case = m3(verb);
        case.keys = vec![
            KeySpec::plate(0),
            KeySpec::plate(1),
            KeySpec::plate_of(2, other.clone()),
        ];
        case
    };
    let card_fp = c().seed().unwrap().master_fingerprint();
    let plate_fp = other.seed().unwrap().master_fingerprint();
    for verb in [SeatVerb::ForSpend, SeatVerb::Export] {
        let s = mk(verb)
            .run()
            .unwrap_or_else(|e| panic!("{}: {e}", verb.name()));
        assert_eq!(fill(&s, 2).filler, Filler::Key(3), "{}", verb.name());
        assert_eq!(fill(&s, 2).master_fingerprint, Some(card_fp));
        assert!(
            s.warnings.contains(&format!(
                "seat 2: plate 3 carries fingerprint {plate_fp}, but the card declares {card_fp}: the card's fingerprint is used"
            )),
            "{}: {:?}",
            verb.name(),
            s.warnings
        );
        assert_eq!(
            s.fingerprint_disputed,
            BTreeSet::from([2]),
            "{}",
            verb.name()
        );
        assert!(s.missing().is_empty());
    }
}

/// r2-I-1: in `member --for-spend` the seat whose plate's fingerprint
/// differs from the card's is not registrable: the policy is offered
/// display-only for it, and the warning says so. No text claims the plate
/// is not the seat's key.
#[test]
fn m10a_seat_for_spend_fingerprint_differs_display_only() {
    let other = SeedSpec::tag(2, "c-other");
    let mut case = m3(SeatVerb::ForSpend);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec::plate(1),
        KeySpec::plate_of(2, other.clone()),
    ];
    let card = case.card().unwrap();
    let s = case.run().unwrap();
    // RB (spec `e69c7f1`, r44 N-3): the whole policy, not the seat.
    assert!(
        s.warnings.contains(
            &"seat 2 is fingerprint-disputed: the policy is offered for display only".to_string()
        ),
        "{:?}",
        s.warnings
    );
    assert!(
        !s.warnings.iter().any(|w| w.contains("not registrable")),
        "{:?}",
        s.warnings
    );
    assert!(
        !s.warnings.iter().any(|w| w.contains("not this seat's key")),
        "{:?}",
        s.warnings
    );
    let full = s.filled_descriptor(&card.descriptor).unwrap();
    let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
    let m = ev.member(0, 0).unwrap();
    let policy = s.bip388_policy(&full, &m, T).unwrap();
    assert!(!policy.registrable(), "{policy:?}");
    assert_eq!(policy.disputed(), &[2]);
    assert!(policy.card_only().is_empty());
    assert_eq!(
        policy.for_registration().unwrap_err(),
        Error::NotRegistrableFingerprint { seats: vec![2] }
    );
    let (template, keys) = policy.display_only();
    assert!(!template.is_empty());
    assert_eq!(keys.len(), 3);
    // With the right plate the same seating is registrable.
    let mut good = m3(SeatVerb::ForSpend);
    good.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
    let g = good.run().unwrap();
    assert!(g.fingerprint_disputed.is_empty());
    let full = g.filled_descriptor(&card.descriptor).unwrap();
    let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
    let m = ev.member(0, 0).unwrap();
    assert!(g.bip388_policy(&full, &m, T).unwrap().registrable());
}

/// r2-I-1: the fingerprint-differs seating replays from its vector (the
/// former refusal vector is now a seating vector).
#[test]
fn m10a_seat_vec_plate_fingerprint_differs_replay() {
    let j = committed("m10a_seat_vec_plate_fingerprint_differs");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for c in cases {
        let case = SeatCase::from_json(&c["case"]).unwrap();
        let s = case.run().unwrap();
        let fillers: Vec<String> = s
            .seats
            .iter()
            .map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into()))
            .collect();
        assert_eq!(c["fillers"], serde_json::json!(fillers));
        assert_eq!(c["warnings"], serde_json::json!(s.warnings));
        assert_eq!(
            c["fingerprint_disputed"],
            serde_json::json!(s.fingerprint_disputed)
        );
    }
    manifest_traces(
        "m10a_seat_vec_plate_fingerprint_differs",
        "m10a_seat_vec_plate_fingerprint_differs_replay",
    );
    assert!(
        !std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/vectors/m10a_refuse_plate_fingerprint_differs.json")
            .exists()
    );
}

/// r2-m-1 (spec §5c "a seat left to candidates is filled by none of them"):
/// on a no-fingerprints card whose seats share one origin path, with a hot
/// seat, (d) does not fill the hot seat when an undecided plate group holds
/// it, so `export` does not both count it as open and fill it.
#[test]
fn m10a_seat_hot_in_undecided_group_not_filled() {
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        let mut case = hot3(verb, false);
        case.shared_path = true;
        case.keyed = vec![0];
        case.seeds = vec![parent()];
        case.keys = vec![KeySpec::plate(1), KeySpec::plate(2), KeySpec::plate(3)];
        let s = case.run().unwrap();
        assert_eq!(fill(&s, 0).filler, Filler::PubkeysTlv);
        assert_eq!(s.undecided.len(), 1, "{}", verb.name());
        assert_eq!(s.undecided[0].seats, vec![1, 2, 3], "{}", verb.name());
        assert!(s.seats[3].is_none(), "{}: {:?}", verb.name(), s.seats[3]);
        assert!(!s.candidates.contains_key(&3));
        assert_eq!(s.count(), 6, "{}", verb.name());
        assert!(s.extra_seeds.is_empty(), "{:?}", s.extra_seeds);
        assert!(s.missing().is_empty());
        // Every seat is filled, or undecided, never both.
        for i in 0..4u8 {
            let grouped = s.undecided.iter().any(|g| g.seats.contains(&i));
            assert!(
                s.seats[usize::from(i)].is_some() != grouped,
                "{}: seat {i}",
                verb.name()
            );
        }
    }
    // With fingerprints (a) decides every plate, and (d) has nothing to fill.
    let mut case = hot3(SeatVerb::Export, true);
    case.shared_path = true;
    case.keyed = vec![0];
    case.seeds = vec![parent()];
    case.keys = vec![KeySpec::plate(1), KeySpec::plate(2), KeySpec::plate(3)];
    let s = case.run().unwrap();
    assert!(s.undecided.is_empty());
    assert_eq!(fill(&s, 3).filler, Filler::Key(3));
    assert_eq!(s.count(), 1);
}

/// CD m-1, m-2: `--try-seatings` checks the count against K! before any
/// enumeration, and the check is bounded for any K.
#[test]
fn m10a_try_seatings_bound_checked() {
    // Spec §18 item 5: `export` counts no factor for seeds no seat's
    // fingerprint matches (the 30 seatings of 6 such seeds): it refuses.
    assert!(matches!(
        shared_c(6, false).run().unwrap_err(),
        Error::SeatNoFingerprintSeed { .. }
    ));
    assert_eq!(
        check_bound(30, DEFAULT_K).unwrap_err(),
        Error::TooManySeatings {
            count: 30,
            k: 4,
            bound: 24
        }
    );
    assert_eq!(check_bound(30, 5), Ok(()));
    let start = std::time::Instant::now();
    assert_eq!(check_bound(u128::MAX, u32::MAX), Ok(()));
    assert_eq!(check_bound(25, u32::MAX), Ok(()));
    assert!(start.elapsed() < std::time::Duration::from_secs(1));
    // 34! < 2^128 − 1 ≤ 35!, which saturates.
    let f34 = (1..=34u128).product::<u128>();
    assert_eq!(
        check_bound(u128::MAX, 34).unwrap_err(),
        Error::TooManySeatings {
            count: u128::MAX,
            k: 34,
            bound: f34
        }
    );
    assert_eq!(check_bound(u128::MAX, 35), Ok(()));
    assert_eq!(check_bound(f34, 34), Ok(()));
}

/// CD m-3: a binding naming no given key, no slot, or a key bound to two
/// seats is refused, never a panic.
#[test]
fn m10a_bindings_invalid_refused() {
    let (slots, keys, lo, hi) = shared_path_case();
    let refs: Vec<&KeyInput> = keys.iter().collect();
    for verb in [SeatVerb::Member, SeatVerb::Export, SeatVerb::ForSpend] {
        assert_eq!(
            plates::check_bindings(&slots, &refs, &BTreeMap::from([(0, 5)]), &[], T, verb)
                .unwrap_err(),
            Error::BindingRefused {
                seat: 0,
                reason: "no key 6 was given (3 keys)".into()
            }
        );
        assert_eq!(
            plates::check_bindings(&slots, &refs, &BTreeMap::from([(9, 0)]), &[], T, verb)
                .unwrap_err(),
            Error::BindingRefused {
                seat: 9,
                reason: "the seating rule has no seat @9 (its seats are @0, @1, @2)".into()
            }
        );
        assert_eq!(
            plates::check_bindings(
                &slots,
                &refs,
                &BTreeMap::from([(1, lo), (2, lo), (0, 0)]),
                &[],
                T,
                verb
            )
            .unwrap_err(),
            Error::BindingRefused {
                seat: 2,
                reason: format!("plate {} is bound to @1 too: a key fills one seat", lo + 1)
            }
        );
    }
    let _ = hi;
}

/// Spec §2 L2209 (RB R0 r1 m-5; E29 folded): a record whose origin
/// fingerprint is `00000000` carries that fingerprint, not none.
#[test]
fn m10a_plate_record_fp_00000000_carried() {
    let p = path("m/48'/1'/0'/2'");
    let k = key_at(1, &a(), &p, false);
    let text = format!("[00000000/{}]{}", p.to_string().replace('\'', "h"), k.xpub);
    let r = plates::parse_record(2, &text).unwrap();
    assert_eq!(r.fingerprint, Some(Fingerprint::from([0u8; 4])));
    assert_eq!(r.source, KeySource::Record);
    assert_eq!(r.path, p);
    // The same with the empty origin: `[00000000]xpub`, a master key (its
    // xpub at depth 0: errata E52 R2-3).
    let m = a()
        .seed()
        .unwrap()
        .xpub_at(&DerivationPath::master(), T)
        .unwrap();
    let r = plates::parse_record(3, &format!("[00000000]{m}")).unwrap();
    assert_eq!(r.fingerprint, Some(Fingerprint::from([0u8; 4])));
}

/// Spec §4 L3346 (r43 I-4, r44 M-7): on an origin path several seats share,
/// a plate whose fingerprint differs from the one the card declares decides
/// no seat (it is left to the candidate seatings); a candidate seating or an
/// `@i=` binding (`member --for-spend`) that places it at such a seat marks
/// that seat fingerprint-disputed, with the "the card's fingerprint is used"
/// warning.
#[test]
fn m10a_seat_candidate_binding_disputed() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let fa = a().seed().unwrap().master_fingerprint();
    let fb = b().seed().unwrap().master_fingerprint();
    let fc = c().seed().unwrap().master_fingerprint();
    let other = fp("0badf00d");
    let k0 = key_at(1, &a(), &p, true);
    let k1 = key_at(2, &b(), &q, true);
    let mut k2 = key_at(3, &c(), &q, true);
    k2.fingerprint = Some(other);
    let slots = vec![
        slot(0, &p, Some(fa)),
        slot(1, &q, Some(fb)),
        slot(2, &q, Some(fc)),
    ];
    let keys = vec![k0, k1, k2];
    let refs: Vec<&KeyInput> = keys.iter().collect();
    // The rule in a recovery verb: plate 3 decides no seat on the shared
    // path q; seat @2 is left to the candidate seatings.
    let rule = plates::seat_keys(&slots, &refs, T, true).unwrap();
    assert_eq!(rule.filled, BTreeMap::from([(0, 0), (1, 1)]));
    assert_eq!(
        rule.undecided,
        vec![OriginGroup {
            path: q.clone(),
            seats: vec![2],
            keys: vec![2],
        }]
    );
    let warning = format!(
        "seat 2: plate 3 carries fingerprint {other}, but the card declares {fc}: the card's fingerprint is used"
    );
    // A candidate seating that places it at @2: disputed.
    let seating = BTreeMap::from([(0, 0), (1, 1), (2, 2)]);
    assert_eq!(
        plates::fingerprint_disputes(&slots, &refs, &seating),
        vec![(2, warning.clone())]
    );
    // The rule's own seats are not disputed.
    assert!(
        plates::fingerprint_disputes(&slots, &refs, &BTreeMap::from([(0, 0), (1, 1)])).is_empty()
    );
    // An `@i=` binding in `member --for-spend`: accepted, with the warning.
    let lines =
        plates::check_bindings(&slots, &refs, &seating, &[], T, SeatVerb::ForSpend).unwrap();
    assert!(lines.contains(&warning), "{lines:?}");
    // In `member` the plate does not satisfy the slot.
    assert!(matches!(
        plates::check_bindings(&slots, &refs, &seating, &[], T, SeatVerb::Member).unwrap_err(),
        Error::BindingNotSatisfying { seat: 2, .. }
    ));
}

/// Spec §4 L3667 (E42, r52 M-6; `9c0dc44`): an `@i=` binding that places a
/// fingerprint-differing plate on a shared origin path is accepted,
/// disputed, in `export` as in `member --for-spend` (the verbs whose
/// bindings may differ from the rule); every other verb refuses it. In
/// step (2) the plate is not seated by elimination, even as the one key
/// left for a remaining seat of that path once step (1) fills the others.
#[test]
fn m10a_seat_export_binding_disputed() {
    let p = path("m/48'/1'/0'/2'");
    let q = path("m/48'/1'/1'/2'");
    let fa = a().seed().unwrap().master_fingerprint();
    let fb = b().seed().unwrap().master_fingerprint();
    let fc = c().seed().unwrap().master_fingerprint();
    let other = fp("0badf00d");
    let k0 = key_at(1, &a(), &p, true);
    let k1 = key_at(2, &b(), &q, true);
    let mut k2 = key_at(3, &c(), &q, true);
    k2.fingerprint = Some(other);
    let slots = vec![
        slot(0, &p, Some(fa)),
        slot(1, &q, Some(fb)),
        slot(2, &q, Some(fc)),
    ];
    let keys = vec![k0, k1, k2];
    let refs: Vec<&KeyInput> = keys.iter().collect();
    // Step (1) fills seat 1 of the shared path q by its fingerprint; plate 3
    // is then the one key left for seat 2 of q, and still is not seated by
    // elimination: seat 2 is left undecided.
    let rule = plates::seat_keys(&slots, &refs, T, true).unwrap();
    assert_eq!(rule.filled.get(&1), Some(&1));
    assert_eq!(rule.filled.get(&2), None);
    assert!(
        rule.undecided
            .iter()
            .any(|g| g.seats == [2] && g.keys == [2])
    );
    let warning = format!(
        "seat 2: plate 3 carries fingerprint {other}, but the card declares {fc}: the card's fingerprint is used"
    );
    let seating = BTreeMap::from([(0, 0), (1, 1), (2, 2)]);
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        let lines = plates::check_bindings(&slots, &refs, &seating, &[], T, verb)
            .unwrap_or_else(|e| panic!("{verb:?}: {e}"));
        assert!(lines.contains(&warning), "{verb:?}: {lines:?}");
    }
    for verb in [
        SeatVerb::Create,
        SeatVerb::Upgrade,
        SeatVerb::Decode,
        SeatVerb::Verify,
        SeatVerb::Member,
        SeatVerb::Address,
    ] {
        assert!(
            matches!(
                plates::check_bindings(&slots, &refs, &seating, &[], T, verb),
                Err(Error::BindingNotSatisfying { seat: 2, .. })
            ),
            "{verb:?}"
        );
    }
}

/// CD n-3: `LetterInputs`'s `Debug` shows which seats have a `--word1`, not
/// the words.
#[test]
fn m10a_letter_inputs_debug_redacted() {
    let inputs = LetterInputs {
        word1: BTreeMap::from([(0u8, "abandon".to_owned())]),
        ..LetterInputs::default()
    };
    let d = format!("{inputs:?}");
    assert!(!d.contains("abandon"), "{d}");
    assert!(d.contains("word1"), "{d}");
}

// ---- M10a confirmation review r3 fold (r3-I-1, r3-m-1, r3-m-2) --------------

/// r3-I-1: the hot card with `@0` (the parent's own cold seat) at its own
/// origin and `@1`, `@2`, `@3` sharing `m/48'/1'/0'/2'`, given `--seeds
/// A13` and the plates of `@1`, `@2` and `@3`.
fn hot_divergent(verb: SeatVerb, fingerprints: bool) -> (SeatCase, seating::SeatingCard) {
    let mut case = hot3(verb, fingerprints);
    case.seeds = vec![parent()];
    case.keys = vec![KeySpec::plate(1), KeySpec::plate(2), KeySpec::plate(3)];
    let mut card = case.card().unwrap();
    let h = |value: u32| md_codec::PathComponent {
        hardened: true,
        value,
    };
    let own = md_codec::OriginPath {
        components: vec![h(48), h(1), h(0), h(1)],
    };
    let shared = md_codec::OriginPath {
        components: vec![h(48), h(1), h(0), h(2)],
    };
    card.descriptor.path_decl.paths =
        md_codec::PathDeclPaths::Divergent(vec![own, shared.clone(), shared.clone(), shared]);
    // The seating view's card seats follow the edited payload (plan fold I
    // D3: seating reads its seats from `seats`).
    card.seats = mr_codec::card::CardSeats::of_descriptor(&card.descriptor).unwrap();
    (case, card)
}

/// r3-I-1 (spec §5c L3351 "each seat `@i` takes the seed of its letter"):
/// when (d) leaves the hot seat to an undecided plate group, the hot
/// parent still fills its own cold seat by (c), with or without
/// fingerprints, in `export` and `member --for-spend`.
#[test]
fn m10a_seat_hot_parent_fills_own_seat_divergent() {
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        for fingerprints in [false, true] {
            let (case, card) = hot_divergent(verb, fingerprints);
            let paths = card.paths().unwrap();
            assert_eq!(paths[0], path("m/48'/1'/0'/1'"));
            assert_eq!(paths[1], path("m/48'/1'/0'/2'"));
            let s = case.run_on(&card).unwrap();
            let what = format!("{} fingerprints={fingerprints}", verb.name());
            assert_eq!(fill(&s, 0).filler, Filler::Seed(1), "{what}");
            assert_eq!(
                fill(&s, 0).xpub,
                parent().seed().unwrap().xpub_at(&paths[0], T).unwrap(),
                "{what}"
            );
            assert!(s.missing().is_empty(), "{what}: {:?}", s.missing());
            assert!(s.extra_seeds.is_empty(), "{what}: {:?}", s.extra_seeds);
            if fingerprints {
                assert_eq!(fill(&s, 3).filler, Filler::Key(3), "{what}");
                assert_eq!(s.count(), 1, "{what}");
            } else {
                assert!(s.seats[3].is_none(), "{what}");
                assert_eq!(s.undecided.len(), 1, "{what}");
                assert_eq!(s.undecided[0].seats, vec![1, 2, 3], "{what}");
                assert_eq!(s.count(), 6, "{what}");
            }
        }
    }
}

/// r3-m-1: the dispute travels in `render::Seat`, so the plain
/// `render::bip388_policy` over `Seating::render_seats` cannot register a
/// disputed seat either.
#[test]
fn m10a_seat_render_seats_carry_dispute() {
    let mut case = m3(SeatVerb::ForSpend);
    case.keys = vec![
        KeySpec::plate(0),
        KeySpec::plate(1),
        KeySpec::plate_of(2, SeedSpec::tag(2, "c-other")),
    ];
    let card = case.card().unwrap();
    let s = case.run().unwrap();
    let seats = s.render_seats();
    assert!(seats[2].unwrap().disputed);
    assert!(!seats[0].unwrap().disputed);
    assert!(!seats[1].unwrap().disputed);
    let full = s.filled_descriptor(&card.descriptor).unwrap();
    let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
    let m = ev.member(0, 0).unwrap();
    // Under the seating's set id, as the seating's own policy (journeys r7
    // R7-2: the seat checks are computed under it).
    let policy = mr_codec::render::bip388_policy_in(&full, &m, T, &seats, Some(&s.set_id)).unwrap();
    assert!(!policy.registrable());
    assert_eq!(policy.disputed(), &[2]);
    assert_eq!(
        policy.for_registration().unwrap_err(),
        Error::NotRegistrableFingerprint { seats: vec![2] }
    );
    // RB stage A: the seating's policy also carries the seat letters, which
    // name a dropped seat in the registration note.
    assert_eq!(
        policy.with_letters(&s.letters),
        s.bip388_policy(&full, &m, T).unwrap()
    );
}

/// r3-m-2 (spec §4 L2131 "the key's plate carries that same fingerprint",
/// L2146 "the rule **fails** unless every slot is filled by a key that
/// satisfies it", L2159 "a loud warning"): at a keyed seat, a plate with
/// the card's key but another origin fingerprint never takes over the
/// seat's fingerprint. The recovery verbs warn, keep the card's
/// fingerprint and mark the seat disputed; `verify`, `member` and
/// `address` fail the rule (conflicting fingerprint).
#[test]
fn m10a_seat_a0_plate_fingerprint_differs() {
    let base = keyed0(SeatVerb::Verify, true);
    let card = base.card().unwrap();
    let paths = card.paths().unwrap();
    let card_fp = card.fingerprint(0).unwrap();
    let run = |verb: SeatVerb| {
        let mut c2 = keyed0(verb, true);
        c2.keys = vec![KeySpec::plate(0)];
        c2.seeds = vec![b(), c()];
        let set = c2.seed_set().unwrap();
        let mut keys = c2.key_inputs().unwrap();
        keys[0].fingerprint = Some(fp("deadbeef"));
        let mut inputs = SeatingInputs::new(verb);
        inputs.seeds = set.as_ref();
        inputs.keys = &keys;
        inputs.accept_unconfirmed = true;
        seating::seat(&card, &inputs)
    };
    let warn = format!(
        "seat 0: plate 1 carries fingerprint deadbeef, but the card declares {card_fp}: the card's fingerprint is used"
    );
    for verb in [SeatVerb::Export, SeatVerb::ForSpend] {
        let s = run(verb).unwrap_or_else(|e| panic!("{}: {e}", verb.name()));
        assert_eq!(
            fill(&s, 0).master_fingerprint,
            Some(card_fp),
            "{}",
            verb.name()
        );
        assert!(
            s.warnings.contains(&warn),
            "{}: {:?}",
            verb.name(),
            s.warnings
        );
        assert_eq!(
            s.fingerprint_disputed,
            BTreeSet::from([0]),
            "{}",
            verb.name()
        );
        // RB (spec `e69c7f1`, r44 N-3): the whole policy, not the seat.
        let registrable_warn =
            "seat 0 is fingerprint-disputed: the policy is offered for display only".to_string();
        assert_eq!(
            s.warnings.contains(&registrable_warn),
            verb == SeatVerb::ForSpend,
            "{}",
            verb.name()
        );
        let full = s.filled_descriptor(&card.descriptor).unwrap();
        let ev = Evaluator::new(&full, c6::NO_AXIS, Vec::new()).unwrap();
        let m = ev.member(0, 0).unwrap();
        let policy = s.bip388_policy(&full, &m, T).unwrap();
        assert_eq!(policy.disputed(), &[0], "{}", verb.name());
        assert!(policy.display_only().1.len() == 3);
    }
    for verb in [SeatVerb::Verify, SeatVerb::Member, SeatVerb::Address] {
        assert_eq!(
            run(verb).unwrap_err(),
            Error::SeatingRule {
                gap: format!(
                    "plate 1 at seat @0's path {}: carries fingerprint deadbeef, but the card declares {card_fp}: conflicting fingerprint",
                    plates::show_path(&paths[0])
                )
            },
            "{}",
            verb.name()
        );
    }
}

// ------------------------------------------------ RA stage D: the policy seats

/// Spec §7 `member` L6841's fully keyed `wsh(multi(2,@0,@1,@2))`, seeds
/// `seeds`, on `network`.
fn keyed_policy(network: Network, seeds: Vec<SeedSpec>) -> mr_codec::corpus_m10a::SeatPolicyCase {
    let mut s = SeatCase::new(M3, vec![a(), b(), c()], SeatVerb::Member);
    s.keyed = vec![0, 1, 2];
    s.seeds = seeds;
    s.network = network;
    mr_codec::corpus_m10a::SeatPolicyCase {
        seating: s,
        rows: Vec::new(),
        slot: 0,
    }
}

fn replay_policy(name: &str) -> serde_json::Value {
    let j = committed(name);
    manifest_traces(name, name);
    let case = mr_codec::corpus_m10a::SeatPolicyCase::from_json(&j["case"]).unwrap();
    assert_eq!(case.outcome(), j["outcome"], "{name}");
    j
}

/// C's plate at seat @2's path: its xpub text and its seat check.
fn c_plate(network: Network) -> (String, String) {
    let case = keyed_policy(network, Vec::new());
    let card = case.seating.card().unwrap();
    let path = &card.paths().unwrap()[2];
    let paths = card.paths().unwrap();
    let x = c().seed().unwrap().xpub_at(path, network).unwrap();
    let xa = a().seed().unwrap().xpub_at(&paths[0], network).unwrap();
    let xb = b().seed().unwrap().xpub_at(&paths[1], network).unwrap();
    // Over every seat's key, under the corpus's all-zero set id (journeys
    // r7 R7-2).
    (
        x.to_string(),
        mr_codec::render::seat_check_xpubs(&[0; 8], 2, &[xa, xb, x]),
    )
}

/// Spec §7 `member` L6841 (r36 M-2): the fully keyed 2-of-3 with seeds A and
/// B is offered for registration, `@2` card-only; its seat check equals C's
/// plate's, its xpub text does not.
#[test]
fn m10a_seat_policy_vec_fully_keyed_2of3() {
    let case = keyed_policy(Network::Main, vec![a(), b()]);
    let (_, p) = case.policy().unwrap();
    assert!(p.registrable(), "{p:?}");
    assert_eq!(p.card_only(), &[2]);
    let seat2 = &p.seats()[2];
    let (plate_xpub, plate_check) = c_plate(Network::Main);
    assert_eq!(seat2.seat_check, plate_check);
    let info = seat2.key_info.as_ref().unwrap();
    assert!(info.contains("xpub"), "{info}");
    assert!(!info.contains(&plate_xpub), "{info}");
    let j = replay_policy("m10a_seat_policy_vec_fully_keyed_2of3");
    assert_eq!(j["outcome"]["registration"], "registrable");
    assert_eq!(j["outcome"]["card_only"], serde_json::json!([2]));
    assert_eq!(j["outcome"]["seats"][2]["source"], "card-only");
    assert_eq!(j["outcome"]["seats"][2]["seat_check"], plate_check);
}

/// Spec §7 `member` L6846 (r36 M-2): the same on signet carries `@2` as a
/// `tpub`.
#[test]
fn m10a_seat_policy_vec_signet_tpub() {
    let case = keyed_policy(Network::Signet, vec![a(), b()]);
    let (_, p) = case.policy().unwrap();
    assert!(p.registrable(), "{p:?}");
    assert_eq!(p.card_only(), &[2]);
    let info = p.seats()[2].key_info.clone().unwrap();
    assert!(info.contains("tpub"), "{info}");
    let (plate_xpub, plate_check) = c_plate(Network::Signet);
    assert_eq!(p.seats()[2].seat_check, plate_check);
    assert!(!info.contains(&plate_xpub), "{info}");
    let j = replay_policy("m10a_seat_policy_vec_signet_tpub");
    assert_eq!(j["case"]["seating"]["network"], "signet");
    assert!(
        j["outcome"]["seats"][2]["key_info"]
            .as_str()
            .unwrap()
            .contains("tpub")
    );
}

/// Spec §7 `member` L6850 (r36 M-1, r37 N-2): `@0` and `@1` dropped by the
/// row, seed A alone, `--for-spend`: refused, `@0` named "seat 0 (letter
/// A): not in this member", as `Seating` formats it from `Bip388Policy`'s
/// dropped seats and the seat map.
#[test]
fn m10a_seat_policy_vec_dropped_seat_refused() {
    let mut s = SeatCase::new(
        "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
        vec![a(), b(), c()],
        SeatVerb::ForSpend,
    );
    s.keyed = vec![0, 1, 2];
    s.seeds = vec![a()];
    let case = mr_codec::corpus_m10a::SeatPolicyCase {
        seating: s,
        rows: vec!["off keep".into()],
        slot: 1,
    };
    let (seating, p) = case.policy().unwrap();
    assert_eq!(p.dropped(), vec![0, 1]);
    assert_eq!(
        p.for_registration().unwrap_err(),
        Error::NotRegistrable {
            card_only: vec![2],
            no_origin: vec![],
            dropped: vec![0],
            lines: vec![
                "seat 2 comes from the card: a signer holding it cannot register this policy; give its seed or plate".into(),
                "seat 0 (letter A): not in this member".into(),
            ],
        }
    );
    assert_eq!(
        seating.not_in_member(&p),
        ["seat 0 (letter A): not in this member"]
    );
    let j = replay_policy("m10a_seat_policy_vec_dropped_seat_refused");
    assert_eq!(
        j["outcome"]["not_in_member"],
        serde_json::json!(["seat 0 (letter A): not in this member"])
    );
    assert_eq!(
        j["outcome"]["registration"],
        Error::NotRegistrable {
            card_only: vec![2],
            no_origin: vec![],
            dropped: vec![0],
            lines: vec![
                "seat 2 comes from the card: a signer holding it cannot register this policy; give its seed or plate".into(),
                "seat 0 (letter A): not in this member".into(),
            ],
        }
        .to_string()
    );
}

// ---- spec PR 41 (3) and spec PR 42 (2): placeholders -----------------------

/// §5c (spec PR 41 (3)): on a card without fingerprints the typed-letter
/// line's placeholder is `THEIR_KIT_MK1_PLATES "THEIR_DEVICE_RECORD"`, the
/// device record double-quoted (an unquoted `'` in its path opens a shell
/// quote) and the kit's plates bare.
#[test]
fn pr41_placeholder_typed_letter_device_record() {
    let seats = create_seats(&[a(), b()], false);
    let mut inp = letter_inputs(None);
    inp.fingerprints = false;
    inp.seat_map = Some(vec![0, 1]);
    inp.accept_typed = BTreeSet::from([0, 1]);
    let r = seating::create_letters(&seats, &inp).unwrap();
    assert!(
        has(
            &r.prints,
            "seat 0: letter A typed, not checked against a seed (block `abandon` … `avocado`): the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit before the first deposit; on this card a wrong letter cannot be corrected at recovery"
        ),
        "{:?}",
        r.prints
    );
}

/// §5c, §7 (spec PR 42 (2)): `THEIR_KIT_PLATES` stays bare: "the holder
/// of that seed must run `mr verify MR1_CARD --network <net> --seeds
/// \"THEIR_SEED\" --keys THEIR_KIT_PLATES` at their kit before the first
/// deposit".
#[test]
fn pr42_their_kit_plates_bare() {
    let seats = create_seats(&[a(), b()], true);
    let mut inp = letter_inputs(None);
    inp.seat_map = Some(vec![0, 1]);
    let r = seating::create_letters(&seats, &inp).unwrap();
    assert!(
        has(
            &r.prints,
            "seat 1: letter B typed, not checked against a seed (block `avoid` … `cable`): the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit before the first deposit"
        ),
        "{:?}",
        r.prints
    );
    assert!(
        !r.prints.iter().any(|p| p.contains("\"THEIR_KIT_PLATES\"")),
        "{:?}",
        r.prints
    );
}

/// §5c (spec PR 42 (2)): `--accept-unconfirmed-seeds` warns "nothing on
/// this card checks these seeds: a wrong passphrase gives a valid address
/// you cannot spend from; check with `mr verify MR1_CARD --network <net>
/// --seeds THESE_SEEDS --keys \"KEY_1\" \"KEY_2\"`, KEY_1, KEY_2 and so on a
/// record or plate for each seat those seeds fill, one quoted value each",
/// the `--seeds` placeholder double-quoted (§7).
#[test]
fn pr42_accept_unconfirmed_warning_text() {
    for verb in [SeatVerb::Member, SeatVerb::Address] {
        let mut case = m3(verb);
        case.fingerprints = false;
        case.seeds = vec![a(), b(), c()];
        let card = case.card().unwrap();
        let set = case.seed_set().unwrap();
        let mut inputs = SeatingInputs::new(verb);
        inputs.seeds = set.as_ref();
        inputs.accept_unconfirmed = true;
        let s = seating::seat(&card, &inputs).unwrap();
        assert!(
            has(
                &s.warnings,
                "nothing on this card checks these seeds: a wrong passphrase gives a valid address you cannot spend from; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each"
            ),
            "{:?}",
            s.warnings
        );
    }
}

/// No other seat's key, for [`mr_codec::plates::PlateSeating::check`]'s
/// fingerprint-mismatch comparison (journeys r7 R7-2).
const NO_KEYS: fn(u8, &bitcoin::bip32::Xpub) -> Result<String, Vec<u8>> = |_, _| Err(Vec::new());
