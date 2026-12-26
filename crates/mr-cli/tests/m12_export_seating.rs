//! M12 stage 3a: `mr export`'s seatings (spec §7 `export`, §5c, §4): the
//! rule's binding list, `--try-seatings [K]` and its K! bound, the seating
//! count (sorted groups once, keyed seats out), labels and stems, explicit
//! bindings, and the seating vectors.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::SeatRound;

/// `tpl` with every seat at one shared origin path and no Fingerprints
/// TLV: the plates there carry nothing that seats them.
fn shared(tpl: &str) -> Fx {
    let mut fx = Fx::new(tpl).no_fingerprints();
    fx.shared_path = true;
    fx
}

/// `export --epochs 0..0 --keys <keys> <rest>` (no tip needed).
fn at0(fx: &Fx, keys: &[String], rest: &[&str]) -> std::process::Output {
    let mut a: Vec<&str> = vec!["--epochs", "0..0", "--keys"];
    a.extend(keys.iter().map(String::as_str));
    a.extend_from_slice(rest);
    export(fx, &a)
}

#[test]
fn m12_export_flag_try_seatings() {
    let fx = shared(OLDER);
    let p = plates(&fx);
    // Without the flag the undecided seats are named and nothing emitted.
    let o = export(&fx, &["--keys", &p[0], &p[1]]);
    // Nothing to export: a refusal (errata E51 item 3), of a choice that
    // `--try-seatings` makes, so 8.
    code(&o, 8);
    has(&o, "seats @0, @1 are undecided");
    has(&o, "rerun with `--try-seatings`");
    assert!(descs_at(&out(&o), [0, 999]).is_empty());
    // With it (K = 4 by default): both seatings.
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![2]);
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 4);
    // An explicit K.
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings", "5"]);
    code(&o, 0);
    code(
        &export(&fx, &["--keys", &p[0], &p[1], "--try-seatings", "x"]),
        64,
    );
}

/// The undecided seats are a refusal (8) only while `--try-seatings` alone
/// lifts it: with too few plates for their seats, or another seat nothing
/// fills, the given keys do not suffice whatever the flags (2).
#[test]
fn m12_export_undecided_and_missing_seats_exit_2() {
    let three = "wsh(or_i(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))";
    let mut fx = Fx::new(three).no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let all = export(&fx, &["--keys", &p[0], &p[1], &p[2], &p[3]]);
    code(&all, 8);
    has(&all, "are undecided");
    code(
        &export(
            &fx,
            &["--keys", &p[0], &p[1], &p[2], &p[3], "--try-seatings"],
        ),
        0,
    );
    let few = export(&fx, &["--keys", &p[0], &p[1]]);
    code(&few, 2);
    has(&few, "are undecided");
    code(&export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]), 2);
}

#[test]
fn m12_export_try_seatings() {
    let fx = shared(OLDER);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]);
    code(&o, 0);
    has(&o, "seating 1 of 2: @0=plate 1, @1=plate 2");
    has(&o, "seating 2 of 2: @0=plate 2, @1=plate 1");
    has(&o, "member (0, 0) [card");
}

#[test]
fn m12_export_try_seatings_bound_first() {
    // 2 seatings above 1! = 1: refused before any seating is enumerated.
    let fx = shared(OLDER);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings", "1"]);
    code(&o, 8);
    has(&o, "2 seatings exceed the bound 1! = 1");
    lacks(&o, "seating 1 of");
    // The library gate itself.
    let card = fx.card();
    let sc = mr_codec::seating::SeatingCard::of(&card, fx.network);
    let keys: Vec<mr_codec::plates::KeyInput> = p
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let parts: Vec<&str> = s.split_whitespace().collect();
            mr_codec::plates::read_key(i + 1, &parts).unwrap()
        })
        .collect();
    let mut inputs = mr_codec::seating::SeatingInputs::new(mr_codec::plates::SeatVerb::Export);
    inputs.keys = &keys;
    let s = mr_codec::seating::seat(&sc, &inputs).unwrap();
    assert!(s.check_try_seatings(1).is_err());
    assert_eq!(s.check_try_seatings(4).unwrap(), 2);
}

#[test]
fn m12_export_kfact_bound_refused() {
    // Three seats at one path, four plates: 4!/1! = 24 ≤ 4! passes; five
    // plates: 5!/2! = 60 > 24, refused with the count and the scan time.
    let tpl = "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))";
    let fx = shared(tpl);
    let mut keys = plates(&fx);
    keys.push(fx.plate_of(0, &SeedSpec::tag(3, "k4"), true, None));
    let o = at0(&fx, &keys, &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![24]);
    keys.push(fx.plate_of(0, &SeedSpec::tag(4, "k5"), true, None));
    let o = at0(&fx, &keys, &["--try-seatings"]);
    code(&o, 8);
    has(
        &o,
        "60 seatings exceed the bound 4! = 24: raise K with `--try-seatings K`",
    );
    has(&o, "the scan would take about");
    lacks(&o, "seating 1 of");
    // Raised K: emitted, never truncated.
    let o = at0(&fx, &keys, &["--try-seatings", "5"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![60]);
    has(&o, "seating 60 of 60:");
}

#[test]
fn m12_export_seating_count_formula() {
    let tpl = "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))";
    let fx = shared(tpl);
    // g = k = 3: 3! = 6.
    let o = at0(&fx, &plates(&fx), &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![6]);
    // g = 2 < k = 3: 3!/1! = 6, each with one seat missing.
    let two: Vec<String> = plates(&fx).into_iter().take(2).collect();
    let o = at0(&fx, &two, &["--try-seatings"]);
    // No seating emits: a refusal (errata E51 item 3).
    code(&o, 2);
    assert_eq!(seating_count(&out(&o)), vec![6]);
    has(&o, "missing: no descriptor is emitted for it");
    // The library formula.
    use mr_codec::plates::OriginGroup;
    use std::collections::BTreeSet;
    let g = |keys: usize, seats: &[u8]| OriginGroup {
        path: "m/48'/1'/0'/2'".parse().unwrap(),
        seats: seats.to_vec(),
        keys: (1..=keys).collect(),
    };
    assert_eq!(g(4, &[0, 1, 2]).count(), 24);
    assert_eq!(g(2, &[0, 1, 2]).count(), 6);
    let sorted = vec![BTreeSet::from([0u8, 1, 2])];
    assert_eq!(g(3, &[0, 1, 2]).count_sorted(&sorted), 1);
    assert_eq!(g(4, &[0, 1, 2]).count_sorted(&sorted), 4);
    assert_eq!(g(4, &[0, 1, 2]).count_sorted(&[]), 24);
}

#[test]
fn m12_export_sorted_group_dedupe() {
    // A sorted group inside one origin group: every order is one script.
    let fx = shared("wsh(sortedmulti(2,@0,@1,@2))");
    let o = at0(&fx, &plates(&fx), &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![1]);
    // Four plates: which three, C(4, 3) = 4.
    let mut keys = plates(&fx);
    keys.push(fx.plate_of(0, &SeedSpec::tag(3, "k4"), true, None));
    let o = at0(&fx, &keys, &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![4]);
    // A sorted group spanning two origin groups (each seat its own path):
    // two plates per path, 2 × 2 × 2 = 8 distinct.
    let fx = Fx::new("wsh(sortedmulti(2,@0,@1,@2))").no_fingerprints();
    let mut keys = plates(&fx);
    for i in 0..3u8 {
        keys.push(fx.plate_of(i, &SeedSpec::tag(i, "twin"), true, None));
    }
    let o = at0(&fx, &keys, &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![8]);
}

#[test]
fn m12_export_seating_count_keyed_seat_excluded() {
    // Seat 0 keyed: filled from the card, so only @1 and @2 are undecided.
    let tpl = "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))";
    let fx = shared(tpl).keyed(&[0]);
    let p = plates(&fx);
    let o = at0(&fx, &p[1..], &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![2]);
    has(&o, "@0=the card's xpub");
}

#[test]
fn m12_export_seating_labels() {
    let fx = shared(OLDER);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--try-seatings"]);
    code(&o, 0);
    let t = out(&o);
    has(
        &o,
        "stem: mr member MR1_CARD --network testnet --for-spend --epoch EPOCH --slot SLOT --keys @0=PLATE_1 @1=PLATE_2",
    );
    // The count and scan time come before the first seating.
    let count = t.find("seatings: 2").expect("count line");
    let first = t.find("seating 1 of 2").expect("first seating");
    assert!(count < first, "{t}");
    let line = t.lines().find(|l| l.starts_with("seatings: 2")).unwrap();
    assert!(
        line.contains("descriptors") && line.contains("about"),
        "{line}"
    );
}

#[test]
fn m12_export_print_binding_list() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    code(&o, 0);
    let t = out(&o);
    let lines: Vec<&str> = t.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("card 1: set id"))
        .expect("the card line");
    assert_eq!(lines[at + 1], "rule: @0=seed 1, @1=seed 2", "{t}");
}

#[test]
fn m12_export_explicit_bindings_accepted() {
    // A binding that differs from the rule is accepted, the rule printed
    // beside it.
    let fx = shared(OLDER);
    let p = plates(&fx);
    let b0 = format!("@0={}", p[1]);
    let b1 = format!("@1={}", p[0]);
    let o = export(&fx, &["--keys", &b0, &b1]);
    code(&o, 0);
    has(&o, "rule: @0=undecided, @1=undecided");
    has(&o, "bound: @0=plate 1, @1=plate 2");
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 2);
    // On a decided seat too, with the rule's list beside it.
    let fx = Fx::new(OH);
    let other = fx.plate_of(1, &SeedSpec::tag(1, "other"), false, None);
    let b = format!("@1={other}");
    let o = export_tip(&fx, &["--keys", &fx.plate(0), &fx.plate(1), &b]);
    code(&o, 0);
    has(&o, "rule: @0=plate 1, @1=plate 2");
    has(&o, "bound: @0=plate 1, @1=plate 3");
    // A key at another seat's path is still refused.
    let b = format!("@0={}", fx.plate(1));
    code(&export_tip(&fx, &["--keys", &b, &fx.plate(0)]), 2);
}

// ---- vectors -----------------------------------------------------------------

#[test]
fn m12_export_vec_two_keysets_8() {
    // No fingerprints, plates only, two per path: 2³ = 8 seatings, both key
    // sets among them, each labelled by the keys it leaves out.
    let fx = Fx::new(MULTI).no_fingerprints();
    let mut keys = plates(&fx);
    for i in 0..3u8 {
        keys.push(fx.plate_of(i, &SeedSpec::tag(i, "set2"), true, None));
    }
    let o = at0(&fx, &keys, &["--try-seatings"]);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![8]);
    has(
        &o,
        "@0=plate 1, @1=plate 2, @2=plate 3; leaves out plate 4, plate 5, plate 6",
    );
    has(
        &o,
        "@0=plate 4, @1=plate 5, @2=plate 6; leaves out plate 1, plate 2, plate 3",
    );
}

#[test]
fn m12_export_vec_stranger_seed() {
    let fx = r21_fx(false);
    let child = &fx.owners[1];
    let h = &fx.owners[2];
    let a_plate = fx.plate(0);
    for (want_k, count) in [(false, 2u128), (true, 4)] {
        let a2 = stranger(0, "stranger", want_k);
        let s = seeds_of(&[h, child, &a2]);
        let o = export_tip(
            &fx,
            &[
                "--seeds",
                &s,
                "--keys",
                &a_plate,
                "--accept-unconfirmed-seeds",
            ],
        );
        code(&o, 0);
        has(&o, W6);
        assert_eq!(seating_count(&out(&o)), vec![count], "{}", all(&o));
        has(
            &o,
            "seat 0: seed 3 and plate 1 give different keys: the plate fills the seat",
        );
        if !want_k {
            has(&o, "seed 3 has letter A but its child 24/0 has letter");
        }
        // With --child 2=A/24/0: 2 seatings whatever A′'s child's letter.
        let o = export_tip(
            &fx,
            &[
                "--seeds",
                &s,
                "--keys",
                &a_plate,
                "--child",
                "2=A/24/0",
                "--accept-unconfirmed-seeds",
            ],
        );
        code(&o, 0);
        has(&o, W6);
        assert_eq!(seating_count(&out(&o)), vec![2], "{}", all(&o));
        if want_k {
            has(
                &o,
                "seed 3 has letter A but its child 24/0 is not seed 2: seed 2 is used, as you declared; if seed 3 is the parent, drop `--child`",
            );
        } else {
            has(&o, "seed 3 has letter A but its child 24/0 has letter");
        }
    }
}

#[test]
fn m12_export_vec_two_parent() {
    let fx = r21_fx(false);
    let a = &fx.owners[0];
    let h_plate = fx.plate(2);
    for (want_k, count) in [(false, 2u128), (true, 4)] {
        let a2 = stranger(0, "parent", want_k);
        let s = seeds_of(&[a, &a2]);
        let o = export_tip(
            &fx,
            &[
                "--seeds",
                &s,
                "--keys",
                &h_plate,
                "--accept-unconfirmed-seeds",
            ],
        );
        code(&o, 0);
        has(&o, W6);
        assert_eq!(seating_count(&out(&o)), vec![count], "{}", all(&o));
    }
}

#[test]
fn m12_export_vec_r26m1_seat4_missing() {
    // Seats A, B, C, I (typed M) and I′ (letter I): `--seeds I` fills seat 3
    // by (e), is no candidate at seat 4, and seat 4 is missing: one seating,
    // no descriptor.
    let mut fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))");
    fx.owners[3] = SeedSpec::tag(8, TAG);
    fx.owners[4] = SeedSpec::tag(8, "i-prime");
    fx.letters = Some(vec![0, 1, 2, 12, 8]);
    let i = &fx.owners[3].clone();
    let p = plates(&fx);
    // The child discovery scan's accounts are not this card's: left out.
    let mut a: Vec<&str> = vec!["--epochs", "0..0", "--no-child-discovery", "--seeds"];
    let s = seeds_of(&[i]);
    a.push(&s);
    a.push("--keys");
    a.extend(p[..3].iter().map(String::as_str));
    let o = export(&fx, &a);
    // No descriptor: a refusal, the report unchanged (errata E51 item 3).
    code(&o, 2);
    assert_eq!(seating_count(&out(&o)), vec![1]);
    has(
        &o,
        "card letter M for seat 3, seed 1 has letter I and this seat's fingerprint",
    );
    has(&o, "seat 4 missing: no descriptor is emitted for it");
    assert!(descs_at(&out(&o), [0, 999]).is_empty());
    // With M′ too: an extra seed, still one seating.
    let m2 = SeedSpec::tag(12, "m-prime");
    let s = seeds_of(&[i, &m2]);
    a[4] = &s;
    let o = export(&fx, &a);
    // No descriptor: a refusal, the report unchanged (errata E51 item 3).
    code(&o, 2);
    assert_eq!(seating_count(&out(&o)), vec![1]);
}

#[test]
fn m12_export_vec_r21i1_no_child_tried() {
    // A 2-of-3 of A, B, C plus heir H, no fingerprints, no hot seat.
    let fx =
        Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))").no_fingerprints();
    let p = plates(&fx);
    let s = seeds(&fx, &[3]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    assert_eq!(seating_count(&out(&o)), vec![1]);
    has(&o, "rule: @0=plate 1, @1=plate 2, @2=plate 3, @3=seed 1");
    lacks(&o, "child 24/");
}

#[test]
fn m12_export_fp_unmatched_candidates() {
    // Seat 2 (letter C) on a card with fingerprints: two seeds of letter C,
    // neither with its fingerprint, each tried as a labelled candidate.
    let fx = Fx::new(MULTI);
    let p = plates(&fx);
    let c1 = SeedSpec::tag(2, "c1");
    let c2 = SeedSpec::tag(2, "c2");
    let s = seeds_of(&[&c1, &c2]);
    let o = export(
        &fx,
        &["--epochs", "0..0", "--seeds", &s, "--keys", &p[0], &p[1]],
    );
    // Spec section 18 item 5 (architect P3 ruling): the card declares seat
    // @2's fingerprint and no seed has it, so `export` refuses with item 4's
    // text; no candidate, no seating count, no descriptor.
    code(&o, 1);
    has(
        &o,
        "mr: seat @2, letter C: no given seed has its fingerprint; seed 1 has this letter but fp ",
    );
    lacks(&o, "tried there as candidates");
    assert!(seating_count(&out(&o)).is_empty(), "{}", out(&o));
}

/// Seats 3 and 4 of letter C (different fingerprints unless `equal`),
/// plates for seats 0 … 2, and `n` seeds of letter C that are no seat's.
fn tlv_case(equal: bool, n: usize) -> std::process::Output {
    let mut fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))");
    fx.owners[3] = SeedSpec::tag(2, "c-seat3");
    fx.owners[4] = if equal {
        SeedSpec::tag(2, "c-seat3")
    } else {
        SeedSpec::tag(2, "c-seat4")
    };
    fx.letters = Some(vec![0, 1, 2, 2, 2]);
    // Seat 2 is letter C too: give its plate.
    let p = plates(&fx);
    let specs: Vec<SeedSpec> = (0..n)
        .map(|i| SeedSpec::tag(2, &format!("cand{i}")))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    let s = seeds_of(&refs);
    let mut a: Vec<&str> = vec!["--epochs", "0..0", "--seeds", &s, "--keys"];
    a.extend(p[..3].iter().map(String::as_str));
    export(&fx, &a)
}

/// A `tlv_case` run is refused at seat @3 (item 5): exit 1, item 4's text,
/// no seating count, no descriptor.
fn assert_refused_c(o: &std::process::Output) {
    code(o, 1);
    has(
        o,
        "mr: seat @3, letter C: no given seed has its fingerprint; seed 1 has this letter but fp ",
    );
    assert!(seating_count(&out(o)).is_empty(), "{}", out(o));
    lacks(o, "descriptor");
}

#[test]
fn m12_export_tlv_seating_factor() {
    // n!/(n − k)! with n ≥ k; k!/(k − n)! with n < k.
    // One candidate for two seats: each seating leaves a seat missing, so
    // the card emits no member and the run is refused, its count line
    // printed (errata E51 item 3, review r1-I-2).
    // Spec section 18 item 5 (architect P3 ruling): the card declares seats
    // @3 and @4's fingerprints and no seed has them, so each run is refused
    // at seat @3 with item 4's text, and no seating count is printed.
    for (equal, n) in [(false, 1), (false, 2), (true, 2)] {
        assert_refused_c(&tlv_case(equal, n));
    }
}

#[test]
fn m12_export_vec_tlv_factor_6_12_20_30() {
    // Spec section 18 item 5 (architect P3 ruling): the factor is gone; each
    // run is refused at seat @3 with item 4's text (no count, no bound).
    for (equal, n) in [
        (false, 3),
        (false, 4),
        (false, 5),
        (false, 6),
        (true, 3),
        (true, 4),
        (true, 5),
    ] {
        assert_refused_c(&tlv_case(equal, n));
    }
}

#[test]
fn m12_export_letter_candidates_scan() {
    // No fingerprints: two seeds of seat 2's letter are two labelled
    // seatings, each with its stem.
    let fx = Fx::new(MULTI).no_fingerprints();
    let p = plates(&fx);
    let c1 = &fx.owners[2];
    let c2 = SeedSpec::tag(2, "c2");
    let s = seeds_of(&[c1, &c2]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    assert_eq!(seating_count(&out(&o)), vec![2]);
    let fp1 = c1.seed().unwrap().master_fingerprint();
    let fp2 = c2.seed().unwrap().master_fingerprint();
    has(&o, &format!("@2=seed 1 ({fp1})"));
    has(&o, &format!("@2=seed 2 ({fp2})"));
    has(&o, "--seeds -");
    has(&o, "--seeds -");
    let t = out(&o);
    assert!(t.find("seatings: 2").unwrap() < t.find("seating 1 of 2").unwrap());
}

#[test]
fn m12_export_vec_r18m3_old_new_rounds() {
    // An old card (round 0) and a new one (round 1) on the same seeds, with
    // all six plates: each card sets aside the three at paths it does not
    // use, and each is seated without --try-seatings.
    let old = Fx::new(MULTI);
    let mut new = Fx::new(MULTI);
    new.rounds = Some((0..3).map(|seat| SeatRound { seat, round: 1 }).collect());
    let mut keys = plates(&old);
    keys.extend(plates(&new));
    let mut a: Vec<String> = vec!["--epochs".into(), "0..0".into(), "--card".into()];
    a.push(new.strings().join(" "));
    a.push("--keys".into());
    a.extend(keys);
    let v: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = export(&old, &v);
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![1, 1]);
    has(&o, "no seat of this card");
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 4);
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
