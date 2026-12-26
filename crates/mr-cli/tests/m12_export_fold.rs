//! M12 whole-diff review fold (`agent-reports/whole-diff-mr-M12.md`): the
//! rows for C-1 (every counted seating is emitted, the plates' among them),
//! I-1 … I-4 and the minors.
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

/// The member descriptors of a run (every scan object of window 0; the
/// runs here have no bundle list and no discovery).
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

/// The review's C-1 card: `HOT` with seed A at @0 and @3 (letters
/// A, B, C, A).
fn two_seat_letter(fingerprints: bool) -> Fx {
    let mut fx = Fx::new(HOT);
    fx.owners[3] = fx.owners[0].clone();
    fx.letters = Some(vec![0, 1, 2, 0]);
    fx.fingerprints = fingerprints;
    fx
}

#[test]
fn m12_export_vec_two_seat_letter_plate_vs_seed() {
    for fps in [false, true] {
        let fx = two_seat_letter(fps);
        let p = plates(&fx);
        let plates_only = run(&fx, None, &p, &[]);
        code(&plates_only, 0);
        let want = member_descs(&plates_only);
        assert_eq!(want.len(), 2);
        let stranger = SeedSpec::tag(0, "c1-stranger");
        for s in [
            seeds_of(&[&fx.owners[0], &stranger]),
            seeds_of(&[&stranger]),
        ] {
            let o = run(&fx, Some(&s), &p, &["--accept-unconfirmed-seeds"]);
            code(&o, 0);
            // The stranger's whole fill: nothing checks it without
            // fingerprints (spec section 18 item 6).
            assert_eq!(all(&o).contains(W6), !fps, "{}", all(&o));
            let got = member_descs(&o);
            assert!(
                want.is_subset(&got),
                "fps {fps}: plates' seating dropped\n{}",
                all(&o)
            );
            let n = seating_count(&out(&o));
            assert_eq!(got.len() as u128, 2 * n.iter().sum::<u128>(), "{}", all(&o));
        }
    }
}

/// Every mix of plates and seeds here: the seatings `enumerate` emits are
/// the seatings `count_with` counts.
fn library_case(fx: &Fx, keys: &[String], seeds: &[&SeedSpec], plates_too: bool) {
    let card = fx.card();
    let sc = SeatingCard::of(&card, fx.network);
    let inputs_k: Vec<KeyInput> = keys
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let parts: Vec<&str> = s.split_whitespace().collect();
            read_key(i + 1, &parts).unwrap()
        })
        .collect();
    let items: Vec<String> = seeds.iter().map(|s| seed_item(s)).collect();
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    let set = if refs.is_empty() {
        None
    } else {
        Some(mr_codec::seeds::read_seeds(&refs, &Default::default()).unwrap())
    };
    let mut inputs = SeatingInputs::new(SeatVerb::Export);
    inputs.keys = &inputs_k;
    inputs.seeds = set.as_ref();
    let Ok(s) = seat(&sc, &inputs) else { return };
    let all = s.enumerate(&sc, &inputs_k, plates_too).unwrap();
    assert_eq!(all.len() as u128, s.count_with(plates_too), "{fx:?}");
}

#[test]
fn m12_export_seatings_emitted_equal_count() {
    let stranger = |l: u8| SeedSpec::tag(l, "count-stranger");
    for fps in [false, true] {
        let fx = two_seat_letter(fps);
        let p = plates(&fx);
        library_case(&fx, &p, &[&fx.owners[0], &stranger(0)], false);
        library_case(&fx, &p, &[&stranger(0)], false);
        library_case(&fx, &p[..2], &[&fx.owners[0], &stranger(0)], false);
        library_case(&fx, &p[1..3], &[&fx.owners[0], &stranger(0)], false);
        let mut m = Fx::new(MULTI);
        m.fingerprints = fps;
        let mp = plates(&m);
        library_case(&m, &mp, &[&m.owners[2], &stranger(2)], false);
        library_case(&m, &mp[..2], &[&m.owners[2], &stranger(2)], false);
        library_case(&m, &mp, &[&stranger(0), &stranger(1), &stranger(2)], false);
    }
    // Shared-path plate groups under --try-seatings.
    let mut fx = Fx::new(MULTI).no_fingerprints();
    fx.shared_path = true;
    let mut p = plates(&fx);
    library_case(&fx, &p, &[], true);
    p.push(fx.plate_of(0, &SeedSpec::tag(3, "k4"), true, None));
    library_case(&fx, &p, &[], true);
    library_case(&fx, &p, &[&stranger(2)], true);
}

#[test]
fn m12_export_seatings_property_plates_kept() {
    // Every correct plate given: whatever seeds come with them, the
    // plates-only seating is among those emitted, and the emitted count is
    // the printed one.
    let templates: [(&str, Option<Vec<u8>>); 4] = [
        (HOT, Some(vec![0, 1, 2, 0])),
        (HOT, None),
        (MULTI, None),
        ("wsh(multi(2,@0,@1,@2))", Some(vec![0, 0, 1])),
    ];
    for (tpl, letters) in templates {
        for fps in [false, true] {
            let mut fx = Fx::new(tpl);
            if let Some(l) = &letters {
                for (i, &li) in l.iter().enumerate() {
                    if let Some(j) = l[..i].iter().position(|&x| x == li) {
                        fx.owners[i] = fx.owners[j].clone();
                    }
                }
                fx.letters = Some(l.clone());
            }
            fx.fingerprints = fps;
            let p = plates(&fx);
            let base = run(&fx, None, &p, &[]);
            code(&base, 0);
            let want = member_descs(&base);
            let used: BTreeSet<u8> = fx
                .letters
                .clone()
                .unwrap_or(vec![0, 1, 2, 3])
                .into_iter()
                .collect();
            for l in used.iter().take(3) {
                let own = fx.owners[fx
                    .letters
                    .as_ref()
                    .map_or(usize::from(*l), |v| v.iter().position(|x| x == l).unwrap())]
                .clone();
                let odd = SeedSpec::tag(*l, "prop-odd");
                for mix in [vec![&own], vec![&odd], vec![&own, &odd]] {
                    let s = seeds_of(&mix);
                    let o = run(
                        &fx,
                        Some(&s),
                        &p,
                        &["--try-seatings", "6", "--accept-unconfirmed-seeds"],
                    );
                    code(&o, 0);
                    let got = member_descs(&o);
                    assert!(
                        want.is_subset(&got),
                        "{tpl} fps {fps} letter {l}\n{}",
                        all(&o)
                    );
                    let n: u128 = seating_count(&out(&o)).iter().sum();
                    assert_eq!(
                        got.len() as u128,
                        2 * n,
                        "{tpl} fps {fps} letter {l}\n{}",
                        all(&o)
                    );
                }
            }
        }
    }
}

// ---- I-1 … I-4, minors -----------------------------------------------------------

/// A fresh heir-file path under the test target dir (review n-2).
fn heir_path(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-fold");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p
}

fn read_heir(p: &std::path::Path) -> String {
    let t = std::fs::read_to_string(p)
        .expect("heir file")
        .replace("\r\n", "\n");
    let _ = std::fs::remove_file(p);
    t
}

/// OH with a `held:84:0` entry.
fn held_fx() -> Fx {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![held_entry(mr_codec::header::Purpose::Bip84, 0)]);
    fx
}

#[test]
fn m12_export_heir_file_history_quick_calls() {
    // I-1: with --history the heir file still holds window 0's main and
    // probe calls, discovery accounts included, and both history outputs.
    let fx = held_fx();
    let path = heir_path("i1.txt");
    let ps = path.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &seeds(&fx, &[0, 1]),
            "--history",
            "--heir-file",
            &ps,
        ],
    );
    code(&o, 0);
    let t = read_heir(&path);
    assert!(ranges(&t).contains(&[0, 999]), "no main call");
    assert!(ranges(&t).contains(&[900, 999]), "no probe call");
    assert_eq!(
        t.lines().filter(|l| l.starts_with("discovery: ")).count(),
        256
    );
    assert!(t.contains("address-index window 0: indexes 0 … 19"));
    assert_eq!(calls(&t, "importdescriptors").len(), 1);
    // The rescan imports no discovery account.
    // 8 members and 2 `held` accounts, each two chains: 20, no discovery.
    let imported = calls(&t, "importdescriptors")[0].as_array().unwrap().len();
    assert_eq!(imported, 20);
    assert!(t.contains(&mr_codec::export::window_rule(true)));
}

#[test]
fn m12_export_history_next_keeps_target() {
    // I-2: the printed gap-rule continuation keeps the run's target, and
    // running it emits that account's indexes 20 … 39.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let p1 = fx.plate(1);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &p1,
            "--history",
            "--next",
            "0:A/12/3:84:0",
        ],
    );
    code(&o, 0);
    has(
        &o,
        "mr export SAME_ARGUMENTS --history --next 1:A/12/3:84:0",
    );
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &p1,
            "--history",
            "--next",
            "1:A/12/3:84:0",
        ],
    );
    code(&o, 0);
    has(&o, "discovery: child 12/3 of seed A, BIP 84 account 0");
    assert_eq!(
        lines_with(&out(&o), "  receive, indexes 20 … 39: ").len(),
        1,
        "{}",
        out(&o)
    );
    // A member target too.
    let o = export_plates(&fx, &["--history", "--next", "0:0/0"]);
    has(&o, "--history --next 1:0/0");
}

#[test]
fn m12_export_heir_file_target_refused() {
    // I-3: a narrowed run cannot write the heir file, whose header claims
    // the whole run.
    let fx = Fx::new(OH);
    let path = heir_path("i3.txt");
    let _ = std::fs::remove_file(&path);
    let ps = path.to_string_lossy().into_owned();
    let o = export_plates(&fx, &["--heir-file", &ps, "--next", "3:0/0"]);
    code(&o, 64);
    has(
        &o,
        "the heir file covers the whole run: give --heir-file without a --next target",
    );
    assert!(!path.exists());
    // An untargeted --next is fine: the file holds window 0.
    let o = export_plates(&fx, &["--heir-file", &ps, "--next", "3"]);
    code(&o, 0);
    let _ = read_heir(&path);
}

#[test]
fn m12_export_next_repeated_one_k() {
    // I-4: --next may be repeated with one k: the union of the targets.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--next", "1:0/0", "--next", "1:1/0"]);
    code(&o, 0);
    let t = out(&o);
    assert!(
        t.contains("member (0, 0) [card") && t.contains("member (1, 0) [card"),
        "{t}"
    );
    assert_eq!(descs_at(&t, [1000, 1999]).len(), 4);
    has(&o, "mr export SAME_ARGUMENTS --next 2:0/0 --next 2:1/0");
    // Two k: refused.
    let o = export_plates(&fx, &["--next", "1:0/0", "--next", "2:1/0"]);
    code(&o, 64);
    has(&o, "--next may be repeated only with one k");
}

#[test]
fn m12_export_next_k_bound() {
    // m-1: no window past index 2³¹ − 1; refused at parse, never a panic.
    let fx = Fx::new(OH);
    for k in ["18446744073709551615", "2147483"] {
        let o = export_plates(&fx, &["--next", k]);
        code(&o, 64);
        has(&o, "k is at most 2,147,482");
    }
    let o = export_plates(&fx, &["--next", "2147482"]);
    code(&o, 0);
    assert!(ranges(&out(&o)).contains(&[2_147_482_000, 2_147_482_999]));
}

#[test]
fn m12_export_member_target_off_card_refused() {
    // m-2: a member target outside the card is refused, naming its bounds.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--next", "1:0/99"]);
    code(&o, 2);
    has(&o, "member (0, 99) is not on card 1: slots 0 … 0");
    let o = export_plates(&fx, &["--next", "1:99999/0"]);
    code(&o, 2);
    has(&o, "member (99999, 0) is not on card 1");
}

#[test]
fn m12_export_discovery_skip_exact_account() {
    // m-3 (spec-thread default): discovery skips only the accounts a child
    // entry already scans (account 0 at its purposes); an entry at account
    // 5 leaves the child's account 0 to discovery.
    let mut fx = r21_fx(false);
    fx.bundle = Some(vec![mr_codec::header::BundleEntry::Account {
        seed: mr_codec::header::AccountSeed::Letter {
            letter: 0,
            child: Some(mr_codec::header::Child {
                length: mr_codec::header::ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: mr_codec::header::Purpose::Bip86,
        account: 5,
    }]);
    let s = seeds_of(&[&fx.owners[0]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(2),
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let t = out(&o);
    assert_eq!(lines_with(&t, "discovery: ").len(), 128, "{t}");
    has(&o, "discovery: child 24/0 of seed A, BIP 86 account 0");
    // At account 0 the entry scans them: skipped.
    let fx = r21_fx(false);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(2),
            "--accept-unconfirmed-seeds",
        ],
    );
    assert_eq!(lines_with(&out(&o), "discovery: ").len(), 124);
}

#[test]
fn m12_export_vec_time_axis_card() {
    // m-4: a time-lock card: the default range from the tip, deadlines as
    // dates, each member's unlock a date.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))").axis(
        mr_codec::eval::EpochAxis {
            delta_height: None,
            delta_time: Some(15_778_800),
            anchor_height: None,
            anchor_time: None,
        },
    );
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let t = out(&o);
    let epochs = t
        .lines()
        .find(|l| l.starts_with("epochs 0 … "))
        .expect("epochs line");
    assert!(
        epochs.contains("(the default scan") && epochs.contains("deadlines from 2031-"),
        "{epochs}"
    );
    let label = t
        .lines()
        .find(|l| l.starts_with("member (1, 0) [card"))
        .expect("label");
    assert!(label.contains("@1 from 2032-"), "{label}");
    assert!(!descs_at(&t, [0, 999]).is_empty());
}

#[test]
fn m12_export_entry_target_no_bound() {
    // m-5: an entry target emits no member, so the card's seatings are not
    // bounded: plates past K! do not refuse it.
    let mut fx = Fx::new(MULTI).no_fingerprints();
    fx.shared_path = true;
    fx.bundle = Some(vec![held_entry(mr_codec::header::Purpose::Bip84, 0)]);
    let mut p = plates(&fx);
    for i in 3..6u8 {
        p.push(fx.plate_of(0, &SeedSpec::tag(i, "surplus"), true, None));
    }
    let s = seeds(&fx, &[0]);
    let mut a: Vec<&str> = vec![
        "--epochs",
        "0..0",
        "--try-seatings",
        "--seeds",
        &s,
        "--keys",
    ];
    a.extend(p.iter().map(String::as_str));
    let o = export(&fx, &a);
    code(&o, 8);
    a.extend(["--next", "0:held:84:0"]);
    let o = export(&fx, &a);
    code(&o, 0);
    assert_eq!(calls(&out(&o), "scantxoutset").len(), 2);
}

#[test]
fn m12_export_heir_file_undecided_reason() {
    // m-6: the heir file says why a card has no member descriptors.
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    fx.bundle = Some(vec![held_entry(mr_codec::header::Purpose::Bip84, 0)]);
    let p = plates(&fx);
    let path = heir_path("m6.txt");
    let ps = path.to_string_lossy().into_owned();
    let s = seeds(&fx, &[0]);
    let o = export(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            "--seeds",
            &s,
            "--no-child-discovery",
            "--heir-file",
            &ps,
        ],
    );
    // A card that emits no member is refused even beside a bundle account
    // (errata E51 item 3, review r1-I-2): the reason is printed, and no
    // heir file is written.
    code(&o, 8);
    has(&o, "seats @0, @1 are undecided");
    assert!(!path.exists(), "no heir file is written");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
