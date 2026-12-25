//! M12 stage 5: `mr export` on keyed cards and the remaining vectors (spec
//! §7 `export`, §5c (a0), §2, §5a): a keyed seat filled from the card with
//! a mismatching input set aside, never refused; a letter with a keyed
//! seat never collides; the tie-mismatch warning; the keyed-card, epoch-21
//! and r21 I3 child-seating vectors.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;

#[test]
fn m12_export_a0_set_aside_warn() {
    // Seat 0 keyed; a plate at its path that derives another key is set
    // aside with a loud warning, and the run goes on.
    let fx = Fx::new(OH).keyed(&[0]);
    let other = fx.plate_of(0, &SeedSpec::tag(0, "a-other"), true, None);
    let o = export_tip(&fx, &["--keys", &other, &fx.plate(1)]);
    code(&o, 0);
    has(
        &o,
        "seat 0: the card carries its xpub and plate 1 derives another: set aside, not seated",
    );
    has(&o, "rule: @0=the card's xpub, @1=plate 2");
    assert!(!lines_with(&out(&o), "member (0, 0)").is_empty());
    // A seed that derives another key at that seat: set aside too.
    let fx = Fx::new(OH).keyed(&[0]).no_fingerprints();
    let a2 = SeedSpec::tag(0, "a-other");
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &seeds_of(&[&a2]),
            "--keys",
            &fx.plate(1),
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    has(
        &o,
        "seat 0: the card carries its xpub and seed 1 derives another: set aside, not seated",
    );
    has(&o, "rule: @0=the card's xpub, @1=plate 1");
}

#[test]
fn m12_export_keyed_letter_no_collision() {
    // No fingerprints, seat 2 (letter C) keyed: two seeds of letter C are
    // no candidates; (a0) seats the one that derives the card's key and
    // sets the other aside.
    let fx = Fx::new(MULTI).no_fingerprints().keyed(&[2]);
    let c2 = SeedSpec::tag(2, "c2");
    let p = plates(&fx);
    let s = seeds_of(&[&c2, &fx.owners[2]]);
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
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    assert_eq!(seating_count(&out(&o)), vec![1]);
    has(
        &o,
        "seed 1: seed 2 derives seat 2's xpub and is letter C's seed: set aside",
    );
    has(&o, "rule: @0=plate 1, @1=plate 2, @2=the card's xpub");
    lacks(&o, "seating 1 of");
}

#[test]
fn m12_export_vec_a0_keyed_card() {
    // `wsh(multi(2,@0,@1,@2))` with @0 keyed: --seeds B,C passes, @0 from
    // the card.
    let fx = Fx::new(MULTI).keyed(&[0]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &seeds(&fx, &[1, 2]),
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    has(&o, "rule: @0=the card's xpub, @1=seed 1, @2=seed 2");
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 2);
    // The no-fingerprints twin with A′,B,C: A′ is set aside as an extra
    // seed, @0 is seated from the Pubkeys TLV.
    let fx = Fx::new(MULTI).no_fingerprints().keyed(&[0]);
    let a2 = SeedSpec::tag(0, "a-prime");
    let s = seeds_of(&[&a2, &fx.owners[1], &fx.owners[2]]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    has(
        &o,
        "seat 0: the card carries its xpub and seed 1 derives another: set aside, not seated",
    );
    has(&o, "rule: @0=the card's xpub, @1=seed 2, @2=seed 3");
    assert_eq!(seating_count(&out(&o)), vec![1]);
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 2);
}

/// The epoch-21 vector's card (spec §5a): slot 1's member leaves its range
/// at epoch 21.
fn epoch21() -> Fx {
    let v = vector("m3_eval_vec_epoch21_member_invalid");
    let axis = EpochAxis {
        delta_height: Some(v["axis"]["delta_blocks"].as_u64().unwrap() as u32),
        delta_time: None,
        anchor_height: None,
        anchor_time: None,
    };
    Fx::new(v["template"].as_str().unwrap())
        .axis(axis)
        .rows(&["keep shift:+30420"])
}

#[test]
fn m12_export_vec_epoch21_slot0_only() {
    let fx = epoch21();
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "20..21"]);
    code(&o, 0);
    let t = out(&o);
    assert!(t.contains("member (21, 0) [card"), "{t}");
    assert!(!t.contains("member (21, 1) [card"), "{t}");
    assert!(t.contains("member (20, 1) [card"), "{t}");
    has(&o, "skipped: slot 1 at epochs 21 (invalid members)");
    // Three members, six descriptors.
    assert_eq!(descs_at(&t, [0, 999]).len(), 6);
}

#[test]
fn m12_export_vec_r21i3_child_seating() {
    // Spec §5c r21 I3: `export --seeds H,<child> --child 2=A/24/0 --keys
    // <A plate>` seats the hot seat from the given child and prints the
    // entry `A/24/0:86:0`; on the card with fingerprints the TLV confirms
    // the child.
    let fx = r21_fx(true);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--child",
            "2=A/24/0",
            "--keys",
            &fx.plate(0),
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    has(&o, "rule: @0=plate 1, @1=seed 2, @2=seed 1");
    has(&o, "entry A/24/0:86:0 [card");
    lacks(&o, "on your word");
    let t = out(&o);
    let entries = lines_with(&t, "  entry A/24/0:86:0");
    assert!(!entries.is_empty(), "{t}");
    assert!(
        entries
            .iter()
            .all(|l| l.contains("seed 2 (declared child 24/0 of seed A, ")),
        "{t}"
    );
    // The hot seat's key is the child's: the same members as with the
    // child's own plate at seat 1.
    let o2 = export_tip(
        &fx,
        &[
            "--seeds",
            &seeds_of(&[&fx.owners[2]]),
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--no-child-discovery",
        ],
    );
    code(&o2, 0);
    let members = |t: &str| -> Vec<String> {
        scan_objects(t)
            .iter()
            .map(|o| o["desc"].as_str().unwrap().to_owned())
            // The members' tap trees; the entry's account is a key path.
            .filter(|d| d.contains(",{pk("))
            .collect()
    };
    let (a, b) = (members(&t), members(&out(&o2)));
    assert!(!a.is_empty());
    assert_eq!(a, b);
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";

// ---- key plates that name another wallet ----------------------------------------

/// `export`'s warning on plates none of which names the wallet `t`.
fn wrong(t: &str, plates: &str) -> String {
    format!(
        "warning: key plates of another wallet may be among these: the keys make {t}, and no plate names it: {plates}. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed."
    )
}

#[test]
fn m12_export_tie_mismatch_warn() {
    // Plates that name another wallet: `export` warns and goes on.
    let fx = Fx::new(OH);
    let odd = |i: u8| {
        let owner = fx.owners[usize::from(i)].clone();
        fx.plate_of(i, &owner, true, Some([1, 2, 3, 4]))
    };
    let o = export_tip(&fx, &["--keys", &odd(0), &odd(1)]);
    code(&o, 0);
    let t = mr_codec::ties::tie_hex(&fx.tie());
    has(
        &o,
        &wrong(&t, "plate 1 names 01020304; plate 2 names 01020304"),
    );
    lacks(&o, "--accept-tie-mismatch");
    assert!(!lines_with(&out(&o), "member (0, 0)").is_empty());
}

#[test]
fn m12_export_tie_keyed_card() {
    // A keyed card (seat 0 keyed): the plate at seat @1 names the wallet of
    // both keys and draws no warning; one that names another draws it.
    let fx = Fx::new(OH).keyed(&[0]);
    let o = export_tip(&fx, &["--keys", &fx.plate(1)]);
    code(&o, 0);
    lacks(&o, "plates of another wallet");
    assert!(!lines_with(&out(&o), "member (0, 0)").is_empty());
    let odd = fx.plate_of(1, &fx.owners[1].clone(), true, Some([1, 2, 3, 4]));
    let o = export_tip(&fx, &["--keys", &odd]);
    code(&o, 0);
    let t = mr_codec::ties::tie_hex(&fx.tie());
    has(&o, &wrong(&t, "plate 1 names 01020304"));
}
