//! FIX_xr_codec_refusals item B: a declared `00000000` decides nothing
//! (owner ruling 2026-10-01, spec §5f *Seats and seeds of an ITEM*): in
//! `lost-or-stolen`'s seat test and in `create`'s hot/cold guardrail it is
//! read as no fingerprint.

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

/// One card, seed B (seat @0's seed) filling seats @0 and @3: shape 0
/// `wsh(multi(2,@0,@1,@2))`, shape 1 `wsh(or_d(pk(@3),and_v(v:pk(@1),
/// older(52560))))`, seat map B,C,F,B. Seat @3's record is seed B's key at
/// seat @3's path, its fingerprint written `fp3` (seed B's real one, or
/// `00000000`, which create warns about and carries, §9 Q38).
fn two_seat_args(zero_at3: bool, extra: &[&str]) -> Vec<String> {
    let b = seed('B', 0);
    let r3 = record_at(&b, 3, 0);
    let r3 = if zero_at3 { zero_fp(&r3) } else { r3 };
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(multi(2,@0,@1,@2))",
            "wsh(or_d(pk(@3),and_v(v:pk(@1),older(52560))))",
        ]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    // With `00000000` at @3, create reads @0 and @3 as a shared letter and
    // asks for `B#FINGERPRINT` ("role alice lists letter B, which seats @0,
    // @3 share with different fingerprints"): alice's role writes it so.
    let alice = if zero_at3 {
        format!("alice=creator:B#{},B#00000000", fp(&b))
    } else {
        "alice=creator:B".to_owned()
    };
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.push("--hot-cold-seed".to_owned());
    a.extend(s(extra));
    a
}

/// Control: seat @3 with seed B's real fingerprint. `@0` (seed B) stolen:
/// shape 1's `pk(@3)` spends with B alone, so the verdict is AT38.
#[test]
fn fj3_zero_fp_lost_control_real_fp() {
    let c = create(&two_seat_args(false, &[]));
    let o = los_on(&[&c], "@0 --held @1");
    exit(&o, 0);
    holds(
        &out(&o),
        "EMERGENCY. Whoever holds seed B can spend shape 1 now",
    );
}

/// Seat @3 declares `00000000`. `00000000` decides nothing (owner ruling
/// 2026-10-01: "it identifies no seat and is not compared in `mr`'s
/// cross-card and history tests"; §5f *Seats and seeds of an ITEM*), so
/// seed B still fills seat @3 and the verdict is still AT38. Before the
/// fix `SeedKey::fills` compared `00000000` with seat @0's real
/// fingerprint, dropped seat @3 from `T_c`, and printed AT39 ("Not an
/// emergency today. Whoever holds seed B cannot spend any shape alone.").
#[test]
fn fj3_zero_fp_lost_not_compared() {
    // Seat @3's letter is typed (its record carries no fingerprint to check
    // it by): create asks for `--accept-typed-letter @3`.
    let c = create(&two_seat_args(true, &["--accept-typed-letter", "@3"]));
    let o = los_on(&[&c], "@0 --held @1");
    exit(&o, 0);
    let t = out(&o);
    lacks(&t, "Not an emergency today.");
    holds(&t, "EMERGENCY. Whoever holds seed B can spend shape 1 now");
}

/// The hot/cold guardrail (`create`, spec §5c; owner ruling 2026-10-01
/// names "the hot/cold guardrail" among the tests that read `00000000` as
/// no fingerprint): with seat @3's record written `00000000`, seats @0 and
/// @3 are still read as one seed (seed B), so the run without
/// `--hot-cold-seed` is refused as the control (seed B's real fingerprint)
/// is, exit 1, no card.
#[test]
fn fj3_zero_fp_hot_cold_guard() {
    let strip = |a: Vec<String>| -> Vec<String> {
        a.into_iter().filter(|w| w != "--hot-cold-seed").collect()
    };
    for o in [
        create_output(&strip(two_seat_args(false, &[]))),
        create_output(&strip(two_seat_args(
            true,
            &["--accept-typed-letter", "@3"],
        ))),
    ] {
        exit(&o, 8);
        has_line(
            &err(&o),
            "mr: seat @3's seed alone spends now, and the same seed sits in a multi-key quorum at seat @0: whoever holds its device holds that quorum key too; pass `--hot-cold-seed` to accept",
        );
        lacks(&out(&o), "card digest:");
    }
}

/// Fixture N's command with seat @2's key replaced by child 24/0 of seed B
/// (seat @0's seed) at seat @2's path, its record's fingerprint written
/// `00000000` when `zero`, and seed B given by `--seeds`.
fn child_at2_args(zero: bool) -> Vec<String> {
    let b = seed('B', 0);
    let child = b
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child 24/0");
    let r2 = record_at(&child, 2, 0);
    let r2 = if zero { zero_fp(&r2) } else { r2 };
    let k2 = key('F', 2, 0);
    let mut a: Vec<String> = n_args(&[])
        .into_iter()
        .map(|w| if w == k2 { format!("@2={r2}") } else { w })
        .collect();
    a.extend(s(&["--seeds", &words('B', 0)]));
    if zero {
        a.extend(s(&["--accept-typed-letter", "@2"]));
    }
    a
}

/// The BIP-85 children rule (`hot::child_on_cold_seat`) with seat @2's
/// record declaring `00000000`: refused as with the child's real
/// fingerprint (the key is compared, the `00000000` matches no child).
#[test]
fn fj3_zero_fp_child_on_cold_seat() {
    for zero in [false, true] {
        let o = create_output(&child_at2_args(zero));
        exit(&o, 2);
        holds(
            &err(&o),
            "seat @2 is child 24/0 of seed B: a BIP-85 child may fill only the hot seat",
        );
        lacks(&out(&o), "card digest:");
    }
}

/// `m13b_upgrade_vec_shared_letter_bip48`'s card (spec §7 `upgrade`, "a
/// funded wallet whose seeds share a letter"): `wsh(multi(2,@0,@1,@2))`,
/// seat map A, C, C, seed C1 at seat @1 and seed C2 at seat @2, told apart
/// by the card's fingerprints.
fn two_c_card() -> Vec<String> {
    let mut u = crate::m13b_common::Up::new(crate::m13b_common::MULTI);
    u.owners = vec![
        mr_codec::corpus_m10a::SeedSpec::tag(0, crate::m13b_common::TAG),
        mr_codec::corpus_m10a::SeedSpec::tag(2, "m13b-c1"),
        mr_codec::corpus_m10a::SeedSpec::tag(2, "m13b-c2"),
    ];
    u.paths = crate::m13b_common::Paths::Shared;
    let fp = |i: u8| u.seed(i).master_fingerprint();
    u.roles = Some(vec![
        format!("alice=creator:A,C#{}", fp(1)),
        format!("bob=cosigner:C#{}", fp(2)),
    ]);
    // Letters typed at one path (errata E-LTR-1).
    let o = u.accept_letters().run();
    exit(&o, 0);
    crate::m13a_common::card_strings(&o)
}

/// Spec §5f *Seats and seeds of an ITEM*: "where both that card and the
/// positional card give the two seats fingerprints, the same fingerprint".
/// Seat @1 (seed C1) stolen: C1 does not fill seat @2 (seed C2), so seat @2
/// is no compromised seat and the thief holds one seat of a 2-of-3.
#[test]
fn fj3_zero_fp_lost_two_seeds_one_letter() {
    let mut a = two_c_card();
    a.extend(s(&["@1", "--held", "@0"]));
    let o = los(&a);
    exit(&o, 0);
    let t = out(&o);
    has_line(
        &t,
        "Not an emergency today. Whoever holds seed C cannot spend any shape alone.",
    );
    holds(&t, "COMPROMISED SEAT @1 (letter C) ");
    lacks(&t, "COMPROMISED SEAT @2");
    holds(&t, "then make a successor replacing seats @1\n");
    has_line(
        &t,
        "seat @2 (letter C): assumed safe, since you did not name it",
    );
}

/// Review r1 C-1: seat @3 is a different seed of letter B whose record
/// declares `00000000`; `--held @0` never holds it, so with its plate and
/// signer destroyed shape 1 (`multi(2,@1,@3)`) is reported lost.
#[test]
fn fj3_zero_fp_lost_destroyed_other_seed_not_held() {
    let b0 = seed('B', 0);
    let r3 = zero_fp(&record_at(&seed('B', 3), 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))", "wsh(multi(2,@1,@3))"]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    let alice = format!("alice=creator:B#{},B#00000000", fp(&b0));
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.extend(s(&["--accept-typed-letter", "@3"]));
    let c = create(&a);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    lacks(&t, "every shape spends as before");
    holds(&t, "shape 1: never spendable again: its funds are lost");
    holds(&t, "then make a successor replacing seats @3\n");
}

/// Architect C-1 (ii): `two_seat_args`'s shapes with seat @3 a DIFFERENT
/// seed of letter B (seed('B', 3)) whose record declares `00000000`.
/// `--held @0` does not hold @3, so with @3's plate and signer destroyed
/// shape 1 (`pk(@3)` or C after 52560) is left to its C path.
#[test]
fn fj3_zero_fp_lost_destroyed_other_seed_keep_path() {
    let b0 = seed('B', 0);
    let r3 = zero_fp(&record_at(&seed('B', 3), 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(multi(2,@0,@1,@2))",
            "wsh(or_d(pk(@3),and_v(v:pk(@1),older(52560))))",
        ]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    let alice = format!("alice=creator:B#{},B#00000000", fp(&b0));
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.extend(s(&["--hot-cold-seed", "--accept-typed-letter", "@3"]));
    let c = create(&a);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    lacks(&t, "every shape spends as before");
    holds(&t, "seat @3 (letter B): counted as gone: ");
    holds(&t, "then make a successor replacing seats @3\n");
}

/// Architect C-1, the opposite case: ONE seed B at @0 and @3, @3's record
/// declaring `00000000` (fixture ZB). `--held @0` alone does not hold @3
/// (a declared `00000000` decides nothing, so it never counts a seat held):
/// @3 is counted as gone and its line tells the holder to add `--held @3`;
/// run so, nothing is gone.
#[test]
fn fj3_zero_fp_lost_destroyed_same_seed_rerun() {
    let c = create(&two_seat_args(true, &["--accept-typed-letter", "@3"]));
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    lacks(&t, "every shape spends as before");
    holds(
        &t,
        "seat @3 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed",
    );
    holds(
        &t,
        "runs this again adding `--held @3`, and seat @3 is not gone (seat @0 also has letter B but may hold another seed: holding that one does not count)\n",
    );
    holds(&t, "you hold seats @0\n");
    holds(&t, "then make a successor replacing seats @3\n");
    lacks(&t, "seat @0 (letter B): counted as gone");
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0,@3");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "every shape spends as before");
    lacks(&t, "counted as gone");
}

/// Architect C-1 (iii): the C-1 card with `--held none`: the undecided
/// seed of @3 may be @0's, so both B seats are counted gone (worst case),
/// each with its rerun line.
#[test]
fn fj3_zero_fp_lost_destroyed_other_seed_held_none() {
    let b0 = seed('B', 0);
    let r3 = zero_fp(&record_at(&seed('B', 3), 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))", "wsh(multi(2,@1,@3))"]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    let alice = format!("alice=creator:B#{},B#00000000", fp(&b0));
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.extend(s(&["--accept-typed-letter", "@3"]));
    let c = create(&a);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held none");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "then make a successor replacing seats @0 and @3\n");
    holds(&t, "seat @0 (letter B): counted as gone: ");
    holds(&t, "seat @3 (letter B): counted as gone: ");
}

/// Architect c3 Q1 (whole-diff s1 C-1): seats @0 and @3 of letter B, both
/// records declaring `00000000`; `b3` is seat @3's seed (`seed('B', 3)`, a
/// different seed, or `seed('B', 0)`, the same one). Shapes
/// `wsh(multi(2,@0,@1,@2))` and `wsh(multi(2,@1,@3))`.
fn both_zero_card(same: bool) -> Made {
    let b0 = seed('B', 0);
    let b3 = if same { seed('B', 0) } else { seed('B', 3) };
    let r0 = zero_fp(&record_at(&b0, 0, 0));
    let r3 = zero_fp(&record_at(&b3, 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))", "wsh(multi(2,@1,@3))"]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        format!("@0={r0}"),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    a.extend(s(&[
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@3",
    ]));
    create(&a)
}

/// Whole-diff s1 C-1: two different seeds of letter B, both records
/// `00000000`. `--held @0` never holds seat @3 through a `00000000`
/// (architect c1 (ii), c3 Q1): @3's seed has no carrier left, so shape 1
/// (`multi(2,@1,@3)`) is lost and @3 is replaced.
#[test]
fn fj3_zero_fp_lost_both_zero_other_seed_not_held() {
    let c = both_zero_card(false);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @0\n");
    holds(&t, "shape 1: never spendable again: its funds are lost");
    holds(&t, "then make a successor replacing seats @3\n");
    lacks(&t, "every shape spends as before");
}

/// Architect c3 Q1, the other direction: the same card, seat @0's plate and
/// signer destroyed, `--held @3`: @3 does not hold @0, so @0 is gone and
/// shape 0 is left to C and F.
#[test]
fn fj3_zero_fp_lost_both_zero_other_seed_not_held_rev() {
    let c = both_zero_card(false);
    let o = los_on(&[&c], "--destroyed ms1@0 --destroyed signer@0 --held @3");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @3\n");
    holds(&t, "then make a successor replacing seats @0\n");
    lacks(&t, "every shape spends as before");
}

/// Architect c3 Q1: ONE seed B at @0 and @3, both records `00000000` (the
/// card cannot tell it from the card above). `--held @0` counts @3 gone
/// with its rerun line; run so with `--held @0,@3`, nothing is gone.
#[test]
fn fj3_zero_fp_lost_both_zero_same_seed_rerun() {
    let c = both_zero_card(true);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "seat @3 (letter B): counted as gone: ");
    holds(&t, "then make a successor replacing seats @3\n");
    lacks(&t, "every shape spends as before");
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0,@3");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @0 and @3\n");
    holds(&t, "every shape spends as before");
    lacks(&t, "counted as gone");
}

/// Architect c3 Q3 (whole-diff s1 I-2): seat @0 seed B with its real
/// fingerprint, seat @3 a different seed of letter B declaring `00000000`.
/// @3 is gone; its counted-as-gone line names seat @3's own seed, not
/// letter B, and says seat @0's seed of letter B does not count.
#[test]
fn fj3_zero_fp_lost_gone_line_names_seat() {
    let b0 = seed('B', 0);
    let r3 = zero_fp(&record_at(&seed('B', 3), 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))", "wsh(multi(2,@1,@3))"]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    let alice = format!("alice=creator:B#{},B#00000000", fp(&b0));
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.extend(s(&["--accept-typed-letter", "@3"]));
    let c = create(&a);
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    holds(
        &t,
        "seat @3 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds seat @3's own seed, on a signer or its own ms1 plate, runs this again adding `--held @3`, and seat @3 is not gone (seat @0 also has letter B but may hold another seed: holding that one does not count)\n",
    );
    lacks(&t, "whoever still holds B,");
}

/// Architect c3 Q3, control: one seed B at @0 and @3 with its real
/// fingerprint at both: `--held @0` holds @3, and with `--held none` the
/// counted-as-gone lines keep the letter form.
#[test]
fn fj3_zero_fp_lost_gone_line_letter_form() {
    let c = create(&two_seat_args(false, &[]));
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held none");
    exit(&o, 0);
    let t = out(&o);
    holds(
        &t,
        "whoever still holds B, on a signer or its own ms1 plate, runs this again with `--held @3` in place of `--held none`, and B is not gone\n",
    );
    lacks(&t, "own seed");
}

/// One-shape card: a quorum seat @3 of seed B (record real, or `00000000`)
/// and the solo seat @0 of the same seed.
fn one_shape_args(zero_at3: bool) -> Vec<String> {
    let b = seed('B', 0);
    let r3 = record_at(&b, 3, 0);
    let r3 = if zero_at3 { zero_fp(&r3) } else { r3 };
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),multi(2,@1,@2,@3)))"]),
        "--seat-map",
        "B,C,F,B",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    let alice = if zero_at3 {
        format!("alice=creator:B#{},B#00000000", fp(&b))
    } else {
        "alice=creator:B".to_owned()
    };
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    if zero_at3 {
        a.extend(s(&["--accept-typed-letter", "@3"]));
    }
    a
}

/// Whole-diff s2 I-1: the single-shape `hot_cold_guard` call reads a
/// `00000000` as no fingerprint too: a one-shape card whose solo seat @0
/// and quorum seat @3 are one seed is refused, the record real or
/// `00000000`.
#[test]
fn fj3_zero_fp_hot_cold_guard_one_shape() {
    for zero in [false, true] {
        let o = create_output(&one_shape_args(zero));
        exit(&o, 8);
        holds(&err(&o), "pass `--hot-cold-seed` to accept");
        lacks(&out(&o), "card digest:");
    }
}

/// Whole-diff s2 I-2: two seats of two letters, both records `00000000`,
/// are two seeds (the letters decide): the guardrail does not refuse.
#[test]
fn fj3_zero_fp_two_zeros_two_letters() {
    let r1 = zero_fp(&record_at(&seed('C', 1), 1, 0));
    let r3 = zero_fp(&record_at(&seed('D', 3), 3, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(multi(2,@0,@1,@2))",
            "wsh(or_d(pk(@3),and_v(v:pk(@1),older(52560))))",
        ]),
        "--seat-map",
        "B,C,F,D",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        format!("@1={r1}"),
        key('F', 2, 0),
        format!("@3={r3}"),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
        "dave=cosigner:D",
    ]));
    a.extend(s(&[
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@3",
    ]));
    let o = create_output(&a);
    exit(&o, 0);
    holds(&out(&o), "card digest:");
}

/// Architect c5 Q2 (scoped fold review I-2), c3 Q1 "holds no other seat on
/// any card given": with an addendum of the both-zero card whose seat @0 also
/// declares `00000000`, `--held @0` does not hold the addendum's seat @0, so
/// the destroyed seed of @3 (letter B) counts it gone too.
#[test]
fn fj3_zero_fp_lost_both_zero_other_card_not_held() {
    let c = both_zero_card(false);
    let b0 = seed('B', 0);
    let mut v = s(&[
        "--addendum-to",
        &c.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@4))"]),
        "--word1",
        &format!("@4={}", word1('G', 4)),
        "--keys",
    ]);
    v.extend([
        format!("@0={}", zero_fp(&record_at(&b0, 0, 0))),
        key('G', 4, 0),
    ]);
    v.extend(roles(&[
        "alice=creator:B,G",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    v.extend(s(&["--accept-typed-letter", "@0"]));
    let a = create(&v);
    let o = los_on(
        &[&c, &a],
        "--destroyed ms1@3 --destroyed signer@3 --held @0",
    );
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @0\n");
    holds(&t, "then make a successor replacing seats @0 and @3\n");
}

/// Hot seat @0 (child 24/0 of seed B, parent B at cold seat @1 with its real
/// fingerprint), seat @2 of letter C declaring `00000000`; one shape
/// `wsh(or_d(pk(@0),multi(2,@1,@2)))`.
fn hot_zero_card() -> Made {
    let c2 = seed('C', 2);
    let r2 = zero_fp(&record_at(&c2, 2, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),multi(2,@1,@2)))"]),
        "--seat-map",
        "hot,B,C",
        "--hot-child",
        "B:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "B",
        "--seeds",
        &words('B', 1),
        "--keys",
    ]);
    a.extend([key('B', 1, 0), format!("@2={r2}")]);
    a.extend(roles(&["alice=creator:B,C", "bob=heir:C"]));
    a.extend(s(&["--accept-typed-letter", "@2"]));
    create(&a)
}

/// Spec §5f *Seats and seeds of an ITEM*: a seed read from a `00000000` seat
/// "holds that seat on the positional card and no other seat, but for the hot
/// seat whose entry names its letter as the parent". Seat @2 (letter C)
/// declares `00000000` and the hot child's parent is B: `--held @2` does not
/// hold the hot seat @0, so with B's plates, signer and the hot device
/// destroyed the hot seat is counted as gone.
#[test]
fn fj3_zero_fp_lost_hot_not_held_by_other_letter() {
    let c = hot_zero_card();
    let o = los_on(
        &[&c],
        "--destroyed ms1@1 --destroyed signer@1 --destroyed hot --held @2",
    );
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @2\n");
    holds(&t, "seat @0 (hot): counted as gone: ");
    holds(&t, "then make a successor replacing seats @0 and @1\n");
}

/// Spec §5f *Seats and seeds of an ITEM*: a seed read from a `00000000` seat
/// holds that seat on the positional card. `--held @2` (seat @2 declares
/// `00000000`) makes the seed of C held: with its ms1 plate destroyed the
/// line is the "only on your signer" form, not the other holder's.
#[test]
fn fj3_zero_fp_lost_held_zero_seat_signer_line() {
    let c = hot_zero_card();
    let o = los_on(&[&c], "--destroyed ms1@2 --held @2");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @2\n");
    holds(
        &t,
        "C now exists only on your signer, unless you hold its own ms1 plate: ",
    );
    lacks(&t, "only on its holder's signer");
}

/// Seat map B,C,F,B,B: seats @0, @3 and @4 are three seeds of letter B,
/// every record declaring `00000000`; shapes `wsh(multi(2,@0,@1,@2))`,
/// `wsh(multi(2,@1,@3))` and `wsh(multi(2,@1,@4))`.
fn three_zero_card() -> Made {
    let r0 = zero_fp(&record_at(&seed('B', 0), 0, 0));
    let r3 = zero_fp(&record_at(&seed('B', 3), 3, 0));
    let r4 = zero_fp(&record_at(&seed('B', 4), 4, 0));
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(multi(2,@0,@1,@2))",
            "wsh(multi(2,@1,@3))",
            "wsh(multi(2,@1,@4))",
        ]),
        "--seat-map",
        "B,C,F,B,B",
        "--keys",
    ]);
    a.extend([
        format!("@0={r0}"),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={r3}"),
        format!("@4={r4}"),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    a.extend(s(&[
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@3",
        "--accept-typed-letter",
        "@4",
    ]));
    create(&a)
}

/// Spec §5f *Seats and seeds of an ITEM* and item 5, the counted-as-gone
/// line's seat form: three seats of letter B, every record `00000000` (three
/// seeds); `--held @0` with seat @3's plates destroyed: the line for seat @3
/// names the two other seats in the plural, "seats @0 and @4 also have
/// letter B", and seat @4's names "seats @0 and @3".
#[test]
fn fj3_zero_fp_lost_gone_line_names_several_seats() {
    let c = three_zero_card();
    let o = los_on(&[&c], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "you hold seats @0\n");
    holds(
        &t,
        "and seat @3 is not gone (seats @0 and @4 also have letter B but may hold another seed: holding that one does not count)\n",
    );
    holds(
        &t,
        "and seat @4 is not gone (seats @0 and @3 also have letter B but may hold another seed: holding that one does not count)\n",
    );
    lacks(&t, "(seat @0 also has letter B");
}
