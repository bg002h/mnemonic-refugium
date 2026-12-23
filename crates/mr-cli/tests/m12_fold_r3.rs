//! M12 confirmation review r3 fold (`agent-reports/whole-diff-mr-M12-r3.md`):
//! r3-I-1 (under a Fingerprints TLV a stray seed's whole fill keeps every
//! seat of its fingerprint, never pre-empted by another seed of the letter
//! tried as a candidate) and m-r3-1 (a seat an undecided plate group holds
//! is left to that group, never half-claimed by a stray's fill).
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::plates::{KeyInput, SeatVerb, read_key};
use mr_codec::seating::{SeatingCard, SeatingInputs, seat};
use std::collections::BTreeSet;

fn member_descs(o: &std::process::Output) -> BTreeSet<String> {
    descs_at(&out(o), [0, 999]).into_iter().collect()
}

/// `export --epochs 0..0 --no-child-discovery [--seeds s] --keys p… rest`.
fn run(fx: &Fx, seeds: Option<&str>, keys: &[String], rest: &[&str]) -> std::process::Output {
    let mut a: Vec<&str> = vec!["--epochs", "0..0", "--no-child-discovery"];
    if let Some(s) = seeds {
        a.extend(["--seeds", s]);
    }
    if !keys.is_empty() {
        a.push("--keys");
        a.extend(keys.iter().map(String::as_str));
    }
    a.extend_from_slice(rest);
    export(fx, &a)
}

/// The "seatings: N: D descriptors" line's D.
fn count_descs(text: &str) -> u128 {
    text.replace("\r\n", "\n")
        .lines()
        .filter_map(|l| l.strip_prefix("seatings: "))
        .map(|r| {
            let d = r.split(": ").nth(1).unwrap();
            d.split(' ')
                .next()
                .unwrap()
                .replace(',', "")
                .parse::<u128>()
                .unwrap()
        })
        .sum()
}

#[test]
fn m12_export_vec_tlv_stray_fill_beside_fp_candidate() {
    // r3-I-1, the reviewer's probe: HOT with letters A, B, C, A and a
    // Fingerprints TLV (seats 0 and 3 declare seed A's fingerprint); a
    // wrong plate at seat 0 (another seed's key, no fingerprint), the
    // correct plates 1 and 2, and `--seeds <owner A>,<stranger A>`. The
    // owner's whole fill (@0 and @3) is emitted, the stranger never takes
    // seat 3 from it, and no "no given seed has its fingerprint" warning is
    // printed for a seat whose fingerprint a given seed has.
    let mut fx = Fx::new(HOT);
    fx.owners[3] = fx.owners[0].clone();
    fx.letters = Some(vec![0, 1, 2, 0]);
    let p = plates(&fx);
    let wrong = fx.plate_of(0, &SeedSpec::tag(0, "r3-i1-wrong"), false, None);
    let stranger = SeedSpec::tag(0, "r3-i1-stranger");
    let owner = fx.owners[0].clone();
    let alone = run(&fx, Some(&seeds_of(&[&owner])), &p[1..3], &[]);
    code(&alone, 0);
    let want = member_descs(&alone);
    assert_eq!(want.len(), 2, "{}", all(&alone));
    let keys = vec![wrong, p[1].clone(), p[2].clone()];
    let o = run(&fx, Some(&seeds_of(&[&owner, &stranger])), &keys, &[]);
    code(&o, 0);
    let got = member_descs(&o);
    assert!(
        want.is_subset(&got),
        "the owner's whole fill is missing\n{}",
        all(&o)
    );
    assert_eq!(got.len() as u128, count_descs(&out(&o)), "{}", all(&o));
    lacks(&o, "no given seed has its fingerprint");
    // No emitted seating mixes two seeds over the seats of one fingerprint.
    let t = out(&o).replace("\r\n", "\n");
    for l in t.lines().filter(|l| l.starts_with("seating ")) {
        assert!(
            !(l.contains("@0=seed 1") && l.contains("@3=seed 2")),
            "a mixed fill: {l}"
        );
    }
}

/// `spec`'s mk1 plate (no fingerprint) at `path` for the card `sc`, as one
/// `--keys` value.
fn plate_at(spec: &SeedSpec, path: &bitcoin::bip32::DerivationPath, sc: &SeatingCard) -> String {
    let seed = spec.seed().expect("seed");
    let xpub = seed.xpub_at(path, sc.network).expect("xpub");
    let stub = mr_codec::plates::card_stub(&sc.descriptor).expect("stub");
    let kc = mk_codec::KeyCard::new(vec![stub], None, path.clone(), xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn m12_export_stray_fill_leaves_undecided_seat() {
    // m-r3-1: letters A, B, A, no Fingerprints TLV; seat 0 on its own
    // path, seats 1 and 2 on one shared path. A wrong plate at seat 0's
    // path seats there, seed A disagrees with it (a stray); the plates at
    // the shared path are an undecided plate group. The stray's fill never
    // claims seat 2 (the plate group's under `--try-seatings`), so no
    // enumerated stray seating is overwritten seat by seat, and the count
    // is what is enumerated.
    let mut fx = Fx::new(MULTI).no_fingerprints();
    fx.owners[2] = fx.owners[0].clone();
    fx.letters = Some(vec![0, 1, 0]);
    let card = fx.card();
    let mut sc = SeatingCard::of(&card, fx.network);
    match &mut sc.descriptor.path_decl.paths {
        md_codec::PathDeclPaths::Divergent(ps) => ps[2] = ps[1].clone(),
        md_codec::PathDeclPaths::Shared(_) => panic!("divergent paths expected"),
    }
    // The seating view's card seats follow the edited payload (plan fold I
    // D3: seating reads its seats from `seats`).
    sc.seats = mr_codec::card::CardSeats::of_descriptor(&sc.descriptor).unwrap();
    let paths = sc.paths().unwrap();
    assert_eq!(paths[1], paths[2]);
    let wrong = plate_at(&SeedSpec::tag(0, "r3-m1-wrong"), &paths[0], &sc);
    let owner_a = fx.owners[0].clone();
    let owner_b = fx.owners[1].clone();
    let seed_a = seed_item(&owner_a);
    let set = mr_codec::seeds::read_seeds(&[seed_a.as_str()], &Default::default()).unwrap();
    let b1 = plate_at(&owner_b, &paths[1], &sc);
    let a2 = plate_at(&owner_a, &paths[2], &sc);
    let c2 = plate_at(&SeedSpec::tag(2, "r3-m1-surplus"), &paths[2], &sc);
    for shared in [vec![b1.clone(), a2.clone()], vec![b1, a2, c2]] {
        let mut strings = vec![wrong.clone()];
        strings.extend(shared);
        let keys: Vec<KeyInput> = strings
            .iter()
            .enumerate()
            .map(|(i, s)| read_key(i + 1, &s.split_whitespace().collect::<Vec<_>>()).unwrap())
            .collect();
        let mut inputs = SeatingInputs::new(SeatVerb::Export);
        inputs.keys = &keys;
        inputs.seeds = Some(&set);
        let s = seat(&sc, &inputs).unwrap();
        assert!(
            s.undecided.iter().any(|g| g.seats == vec![1, 2]),
            "{:?}",
            s.factors
        );
        assert!(s.candidates.contains_key(&0), "{:?}", s.factors);
        assert!(
            !s.candidates.contains_key(&2),
            "a stray's fill claims a seat an undecided plate group holds: {:?}",
            s.factors
        );
        let all = s.enumerate(&sc, &keys, true).unwrap();
        assert_eq!(all.len() as u128, s.count_with(true));
        // Seat 0 is the rule's plate or seed A, in every plate pick.
        let seed_x0 = owner_a
            .seed()
            .unwrap()
            .xpub_at(&paths[0], fx.network)
            .unwrap();
        let seeded = all
            .iter()
            .filter(|e| e.seats[0].as_ref().is_some_and(|f| f.xpub == seed_x0))
            .count();
        assert_eq!(seeded * 2, all.len());
    }
}
