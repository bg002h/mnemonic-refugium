//! M12 confirmation review r2 fold (`agent-reports/whole-diff-mr-M12-r2.md`):
//! r2-I-1 (a seed that disagrees with a plate fills its letter's seats as a
//! whole, the spec thread's default recorded in E46), the minors m-r2-1 …
//! m-r2-5 and the nits.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::plates::{KeyInput, SeatVerb, read_key};
use mr_codec::seating::{Factor, SeatingCard, SeatingInputs, seat};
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

/// A card whose seat map repeats letters (`letters[i]` is seat i's), each
/// repeated letter's seats owned by one seed.
fn lettered(tpl: &str, letters: &[u8], fingerprints: bool) -> Fx {
    let mut fx = Fx::new(tpl);
    for (i, &li) in letters.iter().enumerate() {
        if let Some(j) = letters[..i].iter().position(|&x| x == li) {
            fx.owners[i] = fx.owners[j].clone();
        }
    }
    fx.letters = Some(letters.to_vec());
    fx.fingerprints = fingerprints;
    fx
}

/// The "seatings: N: D descriptors" line's D.
fn count_descs(text: &str) -> u128 {
    text.lines()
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
fn m12_export_vec_seed_fills_letter_beside_plate() {
    // r2-I-1, the reviewer's card: HOT, no Fingerprints TLV, letters
    // A, B, C, A; plates at three seats and a seed A that disagrees with
    // the plate at the other seat of A. The seed's own seating (A at both
    // seats) is emitted: its descriptors are those of the run without the
    // disagreeing plate.
    let stranger = SeedSpec::tag(0, "r2-i1-stranger");
    let s = seeds_of(&[&stranger]);
    let fx = lettered(HOT, &[0, 1, 2, 0], false);
    let p = plates(&fx);
    for (given, without) in [(vec![0, 1, 2], vec![1, 2]), (vec![1, 2, 3], vec![1, 2])] {
        let keys: Vec<String> = given.iter().map(|&i| p[i].clone()).collect();
        let alone: Vec<String> = without.iter().map(|&i| p[i].clone()).collect();
        let seed_only = run(&fx, Some(&s), &alone, &["--accept-unconfirmed-seeds"]);
        code(&seed_only, 0);
        has(&seed_only, W6);
        let want = member_descs(&seed_only);
        assert_eq!(want.len(), 2, "{}", all(&seed_only));
        let o = run(&fx, Some(&s), &keys, &["--accept-unconfirmed-seeds"]);
        code(&o, 0);
        let got = member_descs(&o);
        assert!(
            want.is_subset(&got),
            "plates {given:?}: the seed's seating is missing\n{}",
            all(&o)
        );
        assert_eq!(got.len() as u128, count_descs(&out(&o)), "{}", all(&o));
    }
    // A three-seat letter with one plate.
    let fx = lettered("wsh(multi(2,@0,@1,@2))", &[0, 0, 0], false);
    let p = plates(&fx);
    let seed_only = run(&fx, Some(&s), &[], &["--accept-unconfirmed-seeds"]);
    code(&seed_only, 0);
    let want = member_descs(&seed_only);
    let o = run(&fx, Some(&s), &p[..1], &["--accept-unconfirmed-seeds"]);
    code(&o, 0);
    assert!(want.is_subset(&member_descs(&o)), "{}", all(&o));
}

#[test]
fn m12_export_stray_seed_whole_fill_count() {
    // The spec thread's default (E46): a stray seed is one whole-letter
    // candidate, never mixed seat by seat with the plates. Four plated
    // seats and two stray seeds of letter A: 3 seatings, not the 9 a
    // per-seat reading gives.
    let fx = lettered(HOT, &[0, 1, 2, 0], false);
    let p = plates(&fx);
    let s1 = SeedSpec::tag(0, "r2-stray-1");
    let s2 = SeedSpec::tag(0, "r2-stray-2");
    let o = run(
        &fx,
        Some(&seeds_of(&[&s1, &s2])),
        &p,
        &["--accept-unconfirmed-seeds"],
    );
    code(&o, 0);
    has(&o, W6);
    assert_eq!(seating_count(&out(&o)), vec![3], "{}", all(&o));
    let t = out(&o);
    let labels: Vec<&str> = t
        .lines()
        .filter(|l| l.starts_with("seating ") && !l.contains(": the key plates "))
        .collect();
    assert_eq!(labels.len(), 3, "{t}");
    for l in labels {
        let at = |i: usize| {
            let key = format!("@{i}=");
            let rest = &l[l.find(&key).unwrap() + key.len()..];
            rest.split([',', ';'])
                .next()
                .unwrap()
                .split(' ')
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        };
        // @0 and @3 take one fill: both plates, or one seed.
        assert_eq!(
            at(0).starts_with("plate"),
            at(3).starts_with("plate"),
            "{l}"
        );
        if !at(0).starts_with("plate") {
            assert_eq!(at(0), at(3), "{l}");
        }
    }
    // With the correct seed too: still one candidate per stray.
    let o = run(
        &fx,
        Some(&seeds_of(&[&fx.owners[0], &s1, &s2])),
        &p,
        &["--accept-unconfirmed-seeds"],
    );
    code(&o, 0);
    has(&o, W6);
    assert_eq!(seating_count(&out(&o)), vec![3], "{}", all(&o));
}

#[test]
fn m12_export_count_line_emittable_descriptors() {
    // m-r2-1: the descriptor figure counts only the seatings that emit: the
    // plates' seating leaves seat 3 missing.
    let fx = lettered(HOT, &[0, 1, 2, 0], false);
    let p = plates(&fx);
    let s = seeds_of(&[&SeedSpec::tag(0, "r2-m1-stranger")]);
    let o = run(&fx, Some(&s), &p[..3], &["--accept-unconfirmed-seeds"]);
    code(&o, 0);
    has(&o, W6);
    has(
        &o,
        "seatings: 2: 2 descriptors (1 of the 2 seatings leaves a seat missing and emits nothing), ",
    );
    assert_eq!(member_descs(&o).len(), 2);
}

#[test]
fn m12_export_next_repeat_same_k_refused() {
    // m-r2-2: a repeat without targets gives E46's text.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    for next in [
        vec!["--next", "1", "--next", "1"],
        vec!["--next", "1:0/0", "--next", "1"],
        vec!["--next", "1:0/0", "--next", "2:0/0"],
    ] {
        let mut a: Vec<&str> = vec!["--keys", &p[0], &p[1]];
        a.extend(next);
        let o = export_tip(&fx, &a);
        code(&o, 64);
        has(
            &o,
            "--next may be repeated only with one k, each value naming a target",
        );
    }
}

#[test]
fn m12_export_last_window_no_next() {
    // m-r2-3: the last window prints no continuation the parser refuses.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    for extra in [vec![], vec!["--history"]] {
        let mut a: Vec<&str> = vec!["--keys", &p[0], &p[1], "--next", "2147482:0/0"];
        a.extend(extra);
        let o = export_tip(&fx, &a);
        code(&o, 0);
        lacks(&o, "--next 2147483");
        has(&o, mr_codec::export::LAST_WINDOW);
    }
}

#[test]
fn m12_export_enumerate_mismatch_refused() {
    // m-r2-4: a count that does not match the enumeration is the clean
    // refusal, never a panic, in every build.
    let fx = lettered(HOT, &[0, 1, 2, 0], false);
    let card = fx.card();
    let sc = SeatingCard::of(&card, fx.network);
    let keys: Vec<KeyInput> = plates(&fx)
        .iter()
        .enumerate()
        .map(|(i, s)| read_key(i + 1, &s.split_whitespace().collect::<Vec<_>>()).unwrap())
        .collect();
    let mut inputs = SeatingInputs::new(SeatVerb::Export);
    inputs.keys = &keys;
    let mut s = seat(&sc, &inputs).unwrap();
    s.factors.push(Factor {
        what: "a test's stray factor".to_owned(),
        count: 2,
    });
    let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.enumerate(&sc, &keys, false)
    }))
    .expect("no panic")
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("nothing is emitted rather than a partial set"),
        "{e}"
    );
}

#[test]
fn m12_export_seatings_property_seed_fill_kept() {
    // r2-I-1, n-r2-6: whatever plates are given (all, or some), every seed
    // of a letter given has its whole fill of that letter emitted whenever
    // that fill is consistent (the run with that seed alone for the letter
    // emits), and the printed descriptor figure is what is emitted.
    // r3-I-1, m-r3-2: with and without a Fingerprints TLV, and with the
    // first seat of A's plate replaced by a wrong one (another seed's key,
    // no fingerprint). Under the TLV only a seed whose fingerprint is a
    // seat's has a fill to keep: one whose fingerprint is no seat's is a
    // candidate only for seats no given seed matches.
    let mut refused = 0;
    let cases: [(&str, &[u8]); 3] = [
        (HOT, &[0, 1, 2, 0]),
        ("wsh(multi(2,@0,@1,@2))", &[0, 0, 1]),
        ("wsh(multi(2,@0,@1,@2))", &[0, 0, 0]),
    ];
    for ((tpl, letters), fps, wrong) in cases.into_iter().flat_map(|c| {
        [
            (c, false, false),
            (c, true, false),
            (c, false, true),
            (c, true, true),
        ]
    }) {
        let fx = lettered(tpl, letters, fps);
        let mut p = plates(&fx);
        let a_seats: Vec<usize> = (0..letters.len()).filter(|&i| letters[i] == 0).collect();
        let others: Vec<usize> = (0..letters.len()).filter(|&i| letters[i] != 0).collect();
        let odd1 = SeedSpec::tag(0, "prop-r2-odd-1");
        let odd2 = SeedSpec::tag(0, "prop-r2-odd-2");
        if wrong {
            let w = SeedSpec::tag(0, "prop-r3-wrong");
            p[a_seats[0]] = fx.plate_of(a_seats[0] as u8, &w, false, None);
        }
        let seat_fps: BTreeSet<String> = fx
            .owners
            .iter()
            .map(|o| o.seed().unwrap().master_fingerprint().to_string())
            .collect();
        // Plate subsets of letter A: all, all but one, only the first.
        let mut subsets: Vec<Vec<usize>> = vec![a_seats.clone(), a_seats[1..].to_vec()];
        subsets.push(a_seats[..1].to_vec());
        for a_plates in subsets {
            let mut keys_i: Vec<usize> = a_plates.clone();
            keys_i.extend(&others);
            keys_i.sort_unstable();
            let keys: Vec<String> = keys_i.iter().map(|&i| p[i].clone()).collect();
            let other_keys: Vec<String> = others.iter().map(|&i| p[i].clone()).collect();
            for mix in [
                vec![&odd1],
                vec![&odd1, &odd2],
                vec![&fx.owners[a_seats[0]], &odd1],
            ] {
                let o = run(
                    &fx,
                    Some(&seeds_of(&mix)),
                    &keys,
                    &["--try-seatings", "6", "--accept-unconfirmed-seeds"],
                );
                // Spec section 18 item 5 (architect P3 ruling): under the
                // TLV a seed whose fingerprint is no seat's, beside a seat
                // of its letter no given seed matches, is refused (item 4's
                // text), not a candidate.
                let odd = mix.iter().any(|s| {
                    !seat_fps.contains(&s.seed().unwrap().master_fingerprint().to_string())
                });
                let unmatched = a_seats
                    .iter()
                    .any(|&i| !a_plates.contains(&i) && !mix.iter().any(|s| s.0 == fx.owners[i].0));
                if fps && odd && unmatched {
                    code(&o, 1);
                    has(&o, "no given seed has its fingerprint; seed ");
                    refused += 1;
                    continue;
                }
                code(&o, 0);
                let got = member_descs(&o);
                assert_eq!(
                    got.len() as u128,
                    count_descs(&out(&o)),
                    "{tpl} fps {fps} wrong {wrong} {a_plates:?}\n{}",
                    all(&o)
                );
                for s in &mix {
                    let fp = s.seed().unwrap().master_fingerprint().to_string();
                    if fps && !seat_fps.contains(&fp) {
                        continue;
                    }
                    let alone = run(
                        &fx,
                        Some(&seeds_of(&[s])),
                        &other_keys,
                        &["--accept-unconfirmed-seeds"],
                    );
                    if alone.status.code() != Some(0) {
                        continue;
                    }
                    let want = member_descs(&alone);
                    assert!(
                        want.is_subset(&got),
                        "{tpl} fps {fps} wrong {wrong} plates {a_plates:?}: a seed's whole fill is missing\n{}",
                        all(&o)
                    );
                }
            }
        }
    }
    assert!(refused > 0, "item 5's refusal was never reached");
}

#[test]
fn m12_export_heir_file_rule_bound_and_discovery() {
    // n-r2-3: with `@i=` bindings the heir file carries both the rule and
    // the bound lines; n-r2-4: under --history it carries the discovery
    // count line and each account's hit text, never its `mr` command.
    let mut fx = Fx::new(MULTI);
    fx.bundle = Some(vec![held_entry(mr_codec::header::Purpose::Bip84, 0)]);
    let p = plates(&fx);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-fold-r2");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rule-bound.txt");
    let _ = std::fs::remove_file(&path);
    let ps = path.to_string_lossy().into_owned();
    let b0 = format!("@0={}", p[0]);
    let s = seeds(&fx, &[0]);
    let o = export(
        &fx,
        &[
            "--keys",
            &b0,
            &p[1],
            &p[2],
            "--seeds",
            &s,
            "--history",
            "--heir-file",
            &ps,
        ],
    );
    code(&o, 0);
    let t = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    std::fs::remove_file(&path).unwrap();
    assert!(t.lines().any(|l| l.starts_with("rule: ")), "{t}");
    assert!(t.lines().any(|l| l.starts_with("bound: ")), "{t}");
    assert!(t.lines().any(|l| l.starts_with("child discovery: ")), "{t}");
    assert!(t.contains("  on a hit: "), "{t}");
    assert!(!t.contains("its history alone"), "{t}");
    assert!(!t.contains("mr export SAME_ARGUMENTS"), "{t}");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
