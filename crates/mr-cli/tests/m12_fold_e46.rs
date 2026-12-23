//! The E46 spec fold's build impact (spec PR 15, master `96f7e8a`;
//! `agent-reports/FOLD-e46.md`): item (6), a given seed offered inside an
//! undecided plate group under `--try-seatings` (spec §5c "A given seed in
//! an undecided plate group", §7's seating product), and a single decided
//! seating left unlabelled under `--try-seatings` (§7).
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::plates::{KeyInput, SeatVerb, read_key};
use mr_codec::seating::{Enumerated, Seating, SeatingCard, SeatingInputs, seat};
use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{DerivationPath, Xpub};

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

fn member_descs(o: &std::process::Output) -> BTreeSet<String> {
    descs_at(&out(o).replace("\r\n", "\n"), [0, 999])
        .into_iter()
        .collect()
}

/// A descriptor's scripts: its text less key origins and checksum (a seat
/// a seed fills carries its origin, one an unfingerprinted plate fills
/// does not).
fn scripts(desc: &str) -> String {
    let body = desc.split('#').next().unwrap();
    let mut s = String::new();
    let mut skip = false;
    for ch in body.chars() {
        match ch {
            '[' => skip = true,
            ']' => skip = false,
            c if !skip => s.push(c),
            _ => {}
        }
    }
    s
}

/// The "seatings: N: D descriptors" lines: (N, D).
fn count_line(text: &str) -> Vec<(u128, u128)> {
    let num = |s: &str| -> u128 {
        s.split(' ')
            .next()
            .unwrap()
            .replace(',', "")
            .parse()
            .expect("a number")
    };
    text.replace("\r\n", "\n")
        .split('\n')
        .filter_map(|l| l.strip_prefix("seatings: "))
        .map(|r| {
            let mut it = r.split(": ");
            let n = num(it.next().unwrap());
            let d = num(it.next().unwrap());
            (n, d)
        })
        .collect()
}

/// The "seating i of n: …" label lines.
fn labels(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split('\n')
        .filter(|l| l.starts_with("seating "))
        .map(str::to_owned)
        .collect()
}

/// `spec`'s mk1 plate (no fingerprint) at `path` for the card `sc`, as one
/// `--keys` value.
fn plate_at(spec: &SeedSpec, path: &DerivationPath, sc: &SeatingCard) -> String {
    let seed = spec.seed().expect("seed");
    let xpub = seed.xpub_at(path, sc.network).expect("xpub");
    let stub = mr_codec::plates::card_stub(&sc.descriptor).expect("stub");
    let kc = mk_codec::KeyCard::new(vec![stub], None, path.clone(), xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The run's keys, by position from 1.
fn read_keys(strings: &[String]) -> Vec<KeyInput> {
    strings
        .iter()
        .enumerate()
        .map(|(i, s)| read_key(i + 1, &s.split_whitespace().collect::<Vec<_>>()).unwrap())
        .collect()
}

/// A three-seat card of `letters` (each letter's seats owned by that
/// letter's default seed) whose seats 1 and 2 share one origin path, seat 0 on its own:
/// the M12 r3/r4 reviews' card. Returns the fixture and its seating view.
fn shared_card(template: &str, letters: &[u8; 3], fingerprints: bool) -> (Fx, SeatingCard) {
    let mut fx = Fx::new(template);
    // Each seat's owner is the default seed of its letter.
    for (i, &li) in letters.iter().enumerate() {
        fx.owners[i] = SeedSpec::tag(li, TAG);
    }
    fx.letters = Some(letters.to_vec());
    fx.fingerprints = fingerprints;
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
    assert_ne!(paths[0], paths[1]);
    (fx, sc)
}

/// Each seat's real key: its owner's xpub at the seat's path.
fn wallet(fx: &Fx, sc: &SeatingCard) -> Vec<Xpub> {
    let paths = sc.paths().unwrap();
    (0..3)
        .map(|i| {
            fx.owners[i]
                .seed()
                .unwrap()
                .xpub_at(&paths[i], fx.network)
                .unwrap()
        })
        .collect()
}

fn is_wallet(e: &Enumerated, want: &[Xpub]) -> bool {
    e.seats.iter().zip(want).all(|(f, w)| {
        f.as_ref()
            .is_some_and(|f| f.xpub.public_key == w.public_key && f.xpub.chain_code == w.chain_code)
    })
}

fn seat_export(sc: &SeatingCard, keys: &[KeyInput], seeds: &[&SeedSpec]) -> Seating {
    try_seat_export(sc, keys, seeds).unwrap()
}

fn try_seat_export(
    sc: &SeatingCard,
    keys: &[KeyInput],
    seeds: &[&SeedSpec],
) -> Result<Seating, mr_codec::Error> {
    let items: Vec<String> = seeds.iter().map(|s| seed_item(s)).collect();
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    let set = mr_codec::seeds::read_seeds(&refs, &Default::default()).unwrap();
    let mut inputs = SeatingInputs::new(SeatVerb::Export);
    inputs.keys = keys;
    inputs.seeds = Some(&set);
    seat(sc, &inputs)
}

#[test]
fn m12_export_vec_seed_in_plate_group() {
    // Spec §5c's vector (E46, review r63 I-1 and M12 r4 m-r4-1): a `multi`
    // card of letters A, B, A, seats 1 and 2 on one path; a wrong plate at
    // seat 0, B's plate and a foreign plate at the shared path, seed A.
    // 2 × (2 + 2) = 8 seatings: seat 0 is the rule's plate or A's whole
    // fill (2); the group is its 2 plate seatings plus seed A at seat 2
    // with each of the 2 plates at seat 1. The wallet is among them. With
    // and without a Fingerprints TLV.
    for fps in [false, true] {
        let (fx, sc) = shared_card(MULTI, &[0, 1, 0], fps);
        let paths = sc.paths().unwrap();
        let wrong = plate_at(&SeedSpec::tag(0, "e46-wrong"), &paths[0], &sc);
        let b1 = plate_at(&fx.owners[1], &paths[1], &sc);
        let c2 = plate_at(&SeedSpec::tag(2, "e46-foreign"), &paths[1], &sc);
        let keys = read_keys(&[wrong, b1, c2]);
        let s = seat_export(&sc, &keys, &[&fx.owners[0]]);
        assert!(
            s.undecided.iter().any(|g| g.seats == vec![1, 2]),
            "fps {fps}: {:?}",
            s.factors
        );
        assert_eq!(s.count_with(true), 8, "fps {fps}: {:?}", s.factors);
        assert_eq!(s.count(), 8, "fps {fps}: {:?}", s.factors);
        // Without `--try-seatings` the group is not enumerated: the stray.
        assert_eq!(s.count_with(false), 2, "fps {fps}: {:?}", s.factors);
        assert_eq!(s.check_try_seatings(4).unwrap(), 8);
        let all = s.enumerate(&sc, &keys, true).unwrap();
        assert_eq!(all.len(), 8, "fps {fps}");
        let want = wallet(&fx, &sc);
        assert!(
            all.iter().any(|e| is_wallet(e, &want)),
            "fps {fps}: the wallet is not among the 8 seatings: {:?}",
            all.iter().map(|e| e.picks.join(", ")).collect::<Vec<_>>()
        );
        // Seed A fills only its own seat of the group: seat 1 always takes
        // a plate, and no two seatings are the same.
        let picks: BTreeSet<String> = all.iter().map(|e| e.picks.join(", ")).collect();
        assert_eq!(picks.len(), 8, "{picks:?}");
        for e in &all {
            assert!(
                e.picks.iter().any(|p| p.starts_with("@1=plate")),
                "{:?}",
                e.picks
            );
        }
    }
}

#[test]
fn m12_export_seatings_property_seed_in_group() {
    // E46 (spec §5c, §7): on cards with an undecided plate group and given
    // seeds of its letters, the seatings enumerated are the count, with and
    // without `--try-seatings` and after an `@i=` binding into the group;
    // and a wallet whose seed is given is emitted whenever the group's
    // other seats' keys are among its plates (the seeds of one group are
    // offered one at a time).
    let sorted = "wsh(sortedmulti(2,@0,@1,@2))";
    let mut cases = 0;
    let mut refused = 0;
    for template in [MULTI, sorted] {
        for letters in [[0u8, 1, 0], [1, 0, 0]] {
            for fps in [false, true] {
                let (fx, sc) = shared_card(template, &letters, fps);
                let paths = sc.paths().unwrap();
                let owner_a = fx.owners[letters.iter().position(|&l| l == 0).unwrap()].clone();
                let owner_b = fx.owners[letters.iter().position(|&l| l == 1).unwrap()].clone();
                let stranger_a = SeedSpec::tag(0, "e46-stranger");
                // The group's plates: the real keys at the shared path and
                // foreign ones.
                let real: Vec<(u8, String)> = [1u8, 2]
                    .iter()
                    .map(|&j| (j, plate_at(&fx.owners[usize::from(j)], &paths[1], &sc)))
                    .collect();
                let c = plate_at(&SeedSpec::tag(2, "e46-c"), &paths[1], &sc);
                let d = plate_at(&SeedSpec::tag(3, "e46-d"), &paths[1], &sc);
                let (r1, r2) = (real[0].1.clone(), real[1].1.clone());
                let shared_sets: Vec<Vec<String>> = vec![
                    vec![r1.clone(), c.clone()],
                    vec![r2.clone(), c.clone()],
                    vec![r1.clone(), r2.clone()],
                    vec![r1.clone(), r2.clone(), c.clone()],
                    vec![c.clone(), d.clone()],
                    vec![r1.clone(), c.clone(), d.clone()],
                ];
                let seat0 = [
                    Some(plate_at(
                        &SeedSpec::tag(letters[0], "e46-wrong"),
                        &paths[0],
                        &sc,
                    )),
                    Some(plate_at(&fx.owners[0], &paths[0], &sc)),
                    None,
                ];
                let seed_sets: Vec<Vec<&SeedSpec>> = vec![
                    vec![&owner_a],
                    vec![&owner_a, &stranger_a],
                    vec![&owner_a, &owner_b],
                    vec![&owner_b],
                    vec![&stranger_a],
                ];
                for shared in &shared_sets {
                    // Seats 1 and 2 of one letter have one real plate: a
                    // set naming it twice is refused before seating.
                    if shared.iter().collect::<BTreeSet<_>>().len() < shared.len() {
                        continue;
                    }
                    for s0 in &seat0 {
                        for seeds in &seed_sets {
                            let mut strings: Vec<String> = s0.iter().cloned().collect();
                            strings.extend(shared.iter().cloned());
                            let keys = read_keys(&strings);
                            let s = match try_seat_export(&sc, &keys, seeds) {
                                Ok(s) => s,
                                Err(e) => {
                                    // Spec section 18 item 5 (architect P3
                                    // ruling): a card that declares the
                                    // seat's fingerprint refuses a seed of
                                    // its letter that has no seat's.
                                    assert!(
                                        fps && seeds.iter().any(|x| x.0 == stranger_a.0)
                                            && matches!(
                                                e,
                                                mr_codec::Error::SeatNoFingerprintSeed { .. }
                                            ),
                                        "fps {fps}: {e:?}"
                                    );
                                    refused += 1;
                                    continue;
                                }
                            };
                            if s.undecided.is_empty() {
                                continue;
                            }
                            cases += 1;
                            let what = format!(
                                "{template} {letters:?} fps {fps} seat0 {} shared {} seeds {}: {:?}",
                                s0.is_some(),
                                shared.len(),
                                seeds.len(),
                                s.factors
                            );
                            for plates in [false, true] {
                                let all = s.enumerate(&sc, &keys, plates).unwrap();
                                assert_eq!(all.len() as u128, s.count_with(plates), "{what}");
                            }
                            assert_eq!(s.count(), s.count_with(true), "{what}");
                            // The wallet: seed A given; every group seat
                            // not of A's letter has its real plate; seat 0
                            // has its real plate, or its owner's seed.
                            let a_given = seeds.iter().any(|x| x.0 == owner_a.0);
                            let others_plated = [1u8, 2].iter().all(|&j| {
                                letters[usize::from(j)] == 0
                                    || shared.contains(&real[usize::from(j) - 1].1)
                            });
                            let seat0_ok = s0
                                .as_ref()
                                .is_some_and(|p| *p == plate_at(&fx.owners[0], &paths[0], &sc))
                                || seeds.iter().any(|x| x.0 == fx.owners[0].0);
                            if a_given && others_plated && seat0_ok {
                                let all = s.enumerate(&sc, &keys, true).unwrap();
                                let want = wallet(&fx, &sc);
                                assert!(
                                    all.iter().any(|e| is_wallet(e, &want)),
                                    "the wallet is not emitted: {what}"
                                );
                            }
                            // A binding into the group keeps the count.
                            if let Some(pos) = strings.iter().position(|x| *x == r1) {
                                let mut b = s.clone();
                                let bind = BTreeMap::from([(1u8, pos + 1)]);
                                b.apply_bindings(&sc, &bind, &keys).unwrap();
                                let all = b.enumerate(&sc, &keys, true).unwrap();
                                assert_eq!(all.len() as u128, b.count_with(true), "bound: {what}");
                                assert_eq!(b.count(), b.count_with(true), "bound: {what}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(cases >= 100, "{cases} cases with an undecided group");
    assert!(refused > 0, "no fingerprint refusal was reached");
}

#[test]
fn m12_export_try_seatings_seed_in_group_emitted() {
    // E46 through `mr export`: a `multi` card whose two seats (letters A
    // and B) share one origin path, B's plate and a foreign plate there,
    // seed A. `--try-seatings` counts 2 plate seatings plus seed A at seat
    // 0 with each plate at seat 1: 4, each labelled, the count line's
    // descriptors are the ones emitted, and the wallet's are among them.
    let mut fx = Fx::new("wsh(multi(1,@0,@1))").no_fingerprints();
    fx.shared_path = true;
    let owner_a = fx.owners[0].clone();
    let owner_b = fx.owners[1].clone();
    let b = fx.plate_of(1, &owner_b, false, None);
    let c = fx.plate_of(1, &other(2, "e46-foreign"), false, None);
    let whole = run(
        &fx,
        Some(&seeds_of(&[&owner_a, &owner_b])),
        &[],
        &["--accept-unconfirmed-seeds"],
    );
    code(&whole, 0);
    let want: BTreeSet<String> = member_descs(&whole).iter().map(|d| scripts(d)).collect();
    assert!(!want.is_empty(), "{}", all(&whole));
    let o = run(
        &fx,
        Some(&seeds_of(&[&owner_a])),
        &[b, c],
        &["--try-seatings", "--accept-unconfirmed-seeds"],
    );
    code(&o, 0);
    has(&o, W6);
    let text = out(&o);
    let counts = count_line(&text);
    assert_eq!(counts.len(), 1, "{text}");
    assert_eq!(counts[0].0, 4, "{text}");
    let got = member_descs(&o);
    assert_eq!(counts[0].1, got.len() as u128, "{text}");
    let got: BTreeSet<String> = got.iter().map(|d| scripts(d)).collect();
    assert!(
        want.is_subset(&got),
        "the wallet is not emitted:\n{}",
        all(&o)
    );
    let ls = labels(&text);
    assert_eq!(ls.len(), 4, "{text}");
    assert_eq!(
        ls.iter().filter(|l| l.contains("@0=seed 1 (")).count(),
        2,
        "{text}"
    );
}

#[test]
fn m12_export_try_seatings_decided_unlabelled() {
    // §7 (E46 (d)): a single decided seating is not labelled, with
    // `--try-seatings` too (nothing undecided, one seating).
    let fx = Fx::new(MULTI);
    let o = run(&fx, None, &plates(&fx), &["--try-seatings"]);
    code(&o, 0);
    let text = out(&o);
    assert_eq!(
        count_line(&text).iter().map(|c| c.0).collect::<Vec<_>>(),
        vec![1],
        "{text}"
    );
    assert!(labels(&text).is_empty(), "{text}");
    assert!(!text.contains("  stem: "), "{text}");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
