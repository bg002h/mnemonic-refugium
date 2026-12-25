//! FIX_xr_codec_refusals item A: a role letter written `L#<8 hex>` for an
//! unshared letter lists that seed (spec §5c *Kits by role*, the role
//! grammar), so the heir refusals read it. Fixture N (TRACE fixture N,
//! `fj1_common`).

#[allow(unused_imports)]
use crate::fj1_common::*;

/// N's command with bob's role `bob=heir:C` replaced by `bob_role`.
fn n_with_bob(bob_role: &str) -> std::process::Output {
    let args: Vec<String> = n_args(&[])
        .into_iter()
        .map(|w| {
            if w == "bob=heir:C" {
                bob_role.to_owned()
            } else {
                w
            }
        })
        .collect();
    assert!(args.iter().any(|w| w == bob_role), "bob's role replaced");
    create_output(&args)
}

/// Control: heir bob listing seeds C and B, which fill every seat of
/// shape 1 (`or_d(pk(@0),and_v(v:pk(@1),older(52560)))`), is refused
/// (owner ruling 2026-10-08, "Per shape"), exit 1, no card.
#[test]
fn fj1_kits_fp_spelling_control_bare() {
    let o = n_with_bob("bob=heir:C,B");
    exit(&o, 2);
    holds(
        &err(&o),
        "heir bob's kit would hold every seat: the heir never holds every seed",
    );
    lacks(&out(&o), "card digest:");
}

/// The same heir with seed B written `B#<fingerprint>` (seat @0's own
/// fingerprint; B is no shared letter on N) is refused the same way.
#[test]
fn fj1_kits_fp_spelling_heir_refused() {
    let fp_b = fp(&seed('B', 0));
    let o = n_with_bob(&format!("bob=heir:C,B#{fp_b}"));
    exit(&o, 2);
    holds(
        &err(&o),
        "heir bob's kit would hold every seat: the heir never holds every seed",
    );
    lacks(&out(&o), "card digest:");
}

/// Review r1 I-2: on addendum AH (HN's hot child is child 24/0 of B, B
/// filling seat @0), the creator's `B#deadbeef` is refused, no card.
#[test]
fn fj1_kits_fp_spelling_addendum_wrong_fp_refused() {
    let hn = hn();
    let v: Vec<String> = ah_args(&hn, &[])
        .into_iter()
        .map(|w| {
            if w == "alice=creator:B,D" {
                "alice=creator:B#deadbeef,D".to_owned()
            } else {
                w
            }
        })
        .collect();
    let o = create_output(&v);
    exit(&o, 2);
    holds(
        &err(&o),
        "role alice lists seed B#deadbeef, which no seat of this card uses",
    );
    lacks(&out(&o), "card digest:");
}

/// N's command with alice's role `alice=creator:B` replaced by `alice_role`
/// and `extra` appended.
fn n_with_alice(alice_role: &str, extra: &[&str]) -> std::process::Output {
    let args: Vec<String> = n_args(extra)
        .into_iter()
        .map(|w| {
            if w == "alice=creator:B" {
                alice_role.to_owned()
            } else {
                w
            }
        })
        .collect();
    assert!(
        args.iter().any(|w| w == alice_role),
        "alice's role replaced"
    );
    create_output(&args)
}

/// AH's command on fixture HS (whose hot parent E fills no seat; HS's hot
/// child takes letter G, so the new seat @3 is seed H), alice's role
/// `alice_role`.
fn ahs_output(hs: &Made, alice_role: &str) -> std::process::Output {
    ahs_output_with(hs, alice_role, &[])
}

/// [`ahs_output`] with `extra` roles after the three it gives.
fn ahs_output_with(hs: &Made, alice_role: &str, extra: &[&str]) -> std::process::Output {
    let mut v = s(&[
        "--addendum-to",
        &hs.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('H', 3)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('H', 3, 0)]);
    let mut all = vec![alice_role, "bob=heir:D", "dan=cosigner:H"];
    all.extend_from_slice(extra);
    v.extend(roles(&all));
    // @0 spends alone on HS and sits in a quorum here.
    v.push("--hot-cold-seed".to_owned());
    create_output(&v)
}

/// Secret M/N B4, `sw1122-addendum-cosigner-hot-parent-warning`: on HS's
/// addendum (the chain's hot parent E fills no seat) a co-signer listing E
/// gets the same warning the base card prints.
#[test]
fn sw1122_addendum_cosigner_hot_parent_warning() {
    let hs = hs();
    let o = ahs_output_with(&hs, "alice=creator:B,D,E", &["carol=cosigner:E"]);
    exit(&o, 0);
    lacks(&err(&o), "is a single-sig cold key");
    holds(
        &err(&o),
        "co-signer carol holds seed E, the hot child's parent, and so the hot path and the cheap hot wallet",
    );
}

/// Architect c3 Q2 (whole-diff s1 I-1), control: on HS's addendum the
/// creator lists the hot parent E bare: minted.
#[test]
fn fj1_kits_fp_spelling_addendum_hot_parent_bare() {
    let hs = hs();
    let o = ahs_output(&hs, "alice=creator:B,D,E");
    exit(&o, 0);
    holds(&out(&o), "card digest:");
}

/// Architect c3 Q2: on HS's addendum, the hot parent E (no seat) written
/// `E#deadbeef` is refused, no card.
#[test]
fn fj1_kits_fp_spelling_addendum_hot_parent_wrong_fp_refused() {
    let hs = hs();
    let o = ahs_output(&hs, "alice=creator:B,D,E#deadbeef");
    exit(&o, 2);
    holds(
        &err(&o),
        "role alice lists seed E#deadbeef, but seed E fills no seat of this card, so no seat's fingerprint can confirm it: write `E`, the letter alone",
    );
    lacks(&out(&o), "card digest:");
}

/// Architect c3 Q2: E's own fingerprint is refused the same way (a letter
/// that fills no cold seat is written bare, as on the hot-child card).
#[test]
fn fj1_kits_fp_spelling_addendum_hot_parent_right_fp_refused() {
    let hs = hs();
    let e = fp(&seed('E', NO_SEAT));
    let o = ahs_output(&hs, &format!("alice=creator:B,D,E#{e}"));
    exit(&o, 2);
    holds(
        &err(&o),
        &format!(
            "role alice lists seed E#{e}, but seed E fills no seat of this card, so no seat's fingerprint can confirm it: write `E`, the letter alone"
        ),
    );
    lacks(&out(&o), "card digest:");
}

/// Architect c3 Q2: N with a bundle entry of letter E (no seat), the
/// creator listing `E#deadbeef`: refused, no card.
#[test]
fn fj1_kits_fp_spelling_bundle_letter_fp_refused() {
    let o = n_with_alice(
        "alice=creator:B,E#deadbeef",
        &["--bundle-account", "E:84:0"],
    );
    exit(&o, 2);
    holds(
        &err(&o),
        "role alice lists seed E#deadbeef, but seed E fills no seat of this card, so no seat's fingerprint can confirm it: write `E`, the letter alone",
    );
    lacks(&out(&o), "card digest:");
}

/// Architect c3 Q2: N with a `held` entry, the creator listing `K#deadbeef`
/// (K fills no seat): refused, no card.
#[test]
fn fj1_kits_fp_spelling_held_letter_fp_refused() {
    let o = n_with_alice(
        "alice=creator:B,K#deadbeef",
        &["--bundle-account", "held:84:0"],
    );
    exit(&o, 2);
    holds(
        &err(&o),
        "role alice lists seed K#deadbeef, but seed K fills no seat of this card, so no seat's fingerprint can confirm it: write `K`, the letter alone",
    );
    lacks(&out(&o), "card digest:");
}

/// Architect c5 Q1 (scoped fold review I-1): N with the creator listing
/// `D#deadbeef`, a letter nothing on the card names (no seat, no hot entry,
/// no bundle entry, no `held` entry): refused as unused, with the letters the
/// seats use, and never told to write `D` alone; no card.
#[test]
fn fj1_kits_fp_spelling_unused_letter_fp_refused_as_unused() {
    let o = n_with_alice("alice=creator:B,D#deadbeef", &[]);
    exit(&o, 2);
    holds(
        &err(&o),
        "role alice lists seed D#deadbeef, which no seat of this card uses and no bundle entry names; the seats of this card use letters B, C, F",
    );
    lacks(&err(&o), "write `D`, the letter alone");
    lacks(&out(&o), "card digest:");
}

#[test]
fn create_duplicate_seed_in_one_role_refuses_without_a_card() {
    let o = n_with_bob("bob=heir:C,C");
    exit(&o, 2);
    holds(&err(&o), "listed twice");
    lacks(&out(&o), "card digest:");
}
