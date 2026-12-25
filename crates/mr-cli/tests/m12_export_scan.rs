//! M12 stage 1: `mr export`'s range forms, the quick scan's windows and
//! probe calls, `--next`, and the texts every quick run prints (spec §7
//! `export`, "Recovery").
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::Network;
use mr_codec::eval::{EpochAxis, Tip};
use mr_codec::header::{BundleEntry, ChildLength, Purpose};

/// The e_hi of `fx`'s card at [`TIP`] with a `years` horizon.
fn e_hi(fx: &Fx, years: u32) -> u64 {
    let card = fx.card();
    mr_codec::guard::e_hi(
        card.evaluator(),
        Tip {
            height: TIP.0,
            time: TIP.1,
        },
        years,
    )
}

// ---- flags ------------------------------------------------------------------

#[test]
fn m12_export_flag_card() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let card = fx.card();
    has(
        &o,
        &format!(
            "card 1: set id {}, card digest {}",
            card.set_id().to_hex(),
            card.digest().to_hex()
        ),
    );
    // A value that is not an mr1 string is refused unechoed.
    let o = mr(&["export", "notacard", "--network", "testnet"]);
    code(&o, 2);
    lacks(&o, "notacard");
}

#[test]
fn m12_export_flag_card_extra() {
    let a = Fx::new(OH);
    let b = Fx::new(OH).rows(&["keep shift:+1"]);
    // One set of plates: both cards sit on the same origin paths, so b's
    // wallet differs from the one they name, which `export` only warns of.
    let p = plates(&a);
    let mut rest: Vec<String> = vec!["--card".into()];
    rest.push(b.strings().join(" "));
    rest.push("--keys".into());
    rest.extend(p);
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&a, &v);
    code(&o, 0);
    has(
        &o,
        &format!("card 1: set id {}", a.card().set_id().to_hex()),
    );
    has(
        &o,
        &format!("card 2: set id {}", b.card().set_id().to_hex()),
    );
}

#[test]
fn m12_export_flag_keys() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "rule: @0=plate 1, @1=plate 2");
    // Device records are refused in `export` (spec §2).
    let o = export_tip(&fx, &["--keys", &fx.record(0), &fx.record(1)]);
    code(&o, 2);
    // Neither keys nor seeds: a refusal, not on spec §7's closed list of
    // usage errors (E45 (6)).
    code(&export_tip(&fx, &[]), 2);
}

#[test]
fn m12_export_flag_seeds() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    code(&o, 0);
    has(&o, "rule: @0=seed 1, @1=seed 2");
}

#[test]
fn m12_export_flag_seed_language() {
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    code(
        &export_tip(&fx, &["--seeds", &s, "--seed-language", "1=english"]),
        0,
    );
    // A position no seed has is refused.
    let o = export_tip(&fx, &["--seeds", &s, "--seed-language", "3=english"]);
    code(&o, 2);
    has(&o, "`--seed-language 3`: there is no seed 3 (2 given)");
}

#[test]
fn m12_export_flag_accept_seed_language() {
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    code(
        &export_tip(&fx, &["--seeds", &s, "--accept-seed-language", "1"]),
        0,
    );
    // Without --seeds it is a usage error.
    let p = fx.plate(0);
    let o = export_tip(&fx, &["--keys", &p, "--accept-seed-language", "1"]);
    code(&o, 64);
}

#[test]
fn m12_export_flag_height() {
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--height", "1000000"]);
    code(&o, 64);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "tip = 1,000,000");
}

#[test]
fn m12_export_flag_time() {
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--time", "1900000000"]);
    code(&o, 64);
}

#[test]
fn m12_export_flag_horizon() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--horizon", "1"]);
    code(&o, 0);
    has(&o, "horizon: 1 year (--horizon)");
    has(&o, &format!("epochs 0 … {}", e_hi(&fx, 1)));
    code(&export_plates(&fx, &["--horizon", "x"]), 64);
}

#[test]
fn m12_export_flag_epochs() {
    let fx = Fx::new(OH);
    let p = plates(&fx);
    // No tip needed with --epochs.
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "2..3"]);
    code(&o, 0);
    has(&o, "epochs 2 … 3 (--epochs)");
    has(&o, "member (2, 0)");
    has(&o, "member (3, 0)");
    lacks(&o, "member (0, 0) [card");
    code(
        &export(&fx, &["--keys", &p[0], &p[1], "--epochs", "3..2"]),
        64,
    );
    // The tip group is one of three forms.
    code(&export_plates(&fx, &["--epochs", "2..3"]), 64);
}

#[test]
fn m12_export_flag_exhaustive() {
    // A card whose last valid epoch is 3.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(499800000))))");
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--exhaustive"]);
    code(&o, 0);
    has(&o, "epochs 0 … 3 (--exhaustive: every valid epoch)");
    has(&o, "member (3, 0)");
}

#[test]
fn m12_export_flag_next() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--next", "1"]);
    code(&o, 0);
    let r = ranges(&out(&o));
    assert!(r.contains(&[1000, 1999]), "{r:?}");
    assert!(r.contains(&[1900, 1999]), "{r:?}");
    assert!(!r.contains(&[0, 999]), "{r:?}");
    has(&o, "mr export SAME_ARGUMENTS --next 2");
}

// ---- windows, calls, ranges ---------------------------------------------------

#[test]
fn m12_export_frozen_windows() {
    use mr_codec::export;
    assert_eq!(export::quick_range(0), [0, 999]);
    assert_eq!(export::quick_range(3), [3000, 3999]);
    assert_eq!(export::probe_range(0), [900, 999]);
    assert_eq!(export::probe_range(3), [3900, 3999]);
    assert_eq!(export::history_range(0), [0, 19]);
    assert_eq!(export::history_range(2), [40, 59]);
    assert_eq!(export::CORE_RANGE, [0, 999]);
    assert_eq!(export::MAX_BATCH_SCRIPTS, 1_000_000);
}

#[test]
fn m12_export_quick_windows() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "scan window 0: indexes 0 … 999 (probe 900 … 999)");
    let o = export_plates(&fx, &["--next", "2"]);
    has(&o, "scan window 2: indexes 2000 … 2999 (probe 2900 … 2999)");
}

#[test]
fn m12_export_main_calls() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let t = out(&o);
    let main = descs_at(&t, [0, 999]);
    // Every member of epochs 0 … e_hi, receive and change.
    let epochs = e_hi(&fx, 10) + 1;
    assert_eq!(main.len() as u64, epochs * 2, "{t}");
    // Every descriptor is split-chain and checksummed.
    assert!(main.iter().all(|d| d.contains('#')));
    has(&o, "main call 1 of 1:");
}

#[test]
fn m12_export_probe_calls() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    let t = out(&o);
    let mut main = descs_at(&t, [0, 999]);
    let mut probe = descs_at(&t, [900, 999]);
    main.sort();
    probe.sort();
    assert_eq!(main, probe, "the probe carries the same descriptors");
    has(&o, "probe call 1 of 1:");
}

#[test]
fn m12_export_explicit_range() {
    let fx = Fx::new(OH);
    for rest in [&[][..], &["--next", "3"][..]] {
        let o = export_plates(&fx, rest);
        let objs = scan_objects(&out(&o));
        assert!(!objs.is_empty());
        for obj in objs {
            let r = obj["range"].as_array().expect("an explicit range");
            assert_eq!(r.len(), 2, "{obj}");
            assert!(r[0].as_u64().unwrap() <= r[1].as_u64().unwrap());
        }
    }
}

#[test]
fn m12_export_next_command_print() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    let t = out(&o);
    let probes = lines_with(&t, "probe call ").len();
    let next = lines_with(
        &t,
        "if any unspent output: mr export SAME_ARGUMENTS --next 1",
    )
    .len();
    assert!(probes >= 1);
    assert_eq!(probes, next, "{t}");
}

#[test]
fn m12_empty_window_continuation() {
    let fx = Fx::new(OH);
    for (args, next) in [
        (vec![], "--next 1"),
        (vec!["--next", "1:0/0"], "--next 2:0/0"),
    ] {
        let o = export_plates(&fx, &args);
        code(&o, 0);
        has(
            &o,
            &format!("To search the next index window: mr export SAME_ARGUMENTS {next}"),
        );
    }
    let last = export_plates(&fx, &["--next", "2147482"]);
    code(&last, 0);
    lacks(&last, "To search the next index window");
}

#[test]
fn m12_export_success_false_text() {
    let o = export_plates(&Fx::new(OH), &[]);
    has(
        &o,
        "a call with \"success\": false, or one that returns an error (such as a scan already in progress), did not complete: rerun it, and never read it as empty",
    );
}

#[test]
fn m12_export_funds_found_not_all() {
    let o = export_plates(&Fx::new(OH), &[]);
    has(
        &o,
        "a quick scan cannot see spent outputs: funds past index 999 of a member whose outputs at 900 … 999 are all spent are missed; run `--history` for every member this scan finds funded",
    );
}

#[test]
fn m12_export_next_target() {
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    // A member: that member alone, under the seating.
    let o = export_plates(&fx, &["--next", "1:0/1"]);
    code(&o, 0);
    let t = out(&o);
    assert_eq!(descs_at(&t, [1000, 1999]).len(), 2, "{t}");
    has(&o, "mr export SAME_ARGUMENTS --next 2:0/1");
    // A bundle entry: its accounts for every seed it covers.
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![held_entry(Purpose::Bip84, 0)]);
    let o = export_tip(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--next", "1:held:84:0"],
    );
    code(&o, 0);
    let t = out(&o);
    assert_eq!(descs_at(&t, [1000, 1999]).len(), 4, "{t}");
}

#[test]
fn m12_export_next_grammar() {
    use mr_codec::export::{EntrySeed, Target, parse_next, resolve_prefix};
    // An entry first.
    let n = parse_next("2:A:84:0").unwrap();
    assert_eq!(n.k, 2);
    assert!(matches!(n.target, Some(Target::Entry(e)) if e.seed == EntrySeed::Letter(0)));
    let n = parse_next("1:A/24/3:86:0").unwrap();
    assert!(matches!(
        n.target,
        Some(Target::Entry(e)) if e.seed == EntrySeed::Child(0, ChildLength::Words24, 3)
    ));
    assert!(matches!(
        parse_next("1:held:44:2").unwrap().target,
        Some(Target::Entry(e)) if e.seed == EntrySeed::Held && e.account == 2
    ));
    // Then a member, with a digest prefix of 8 or more lower-case hex digits.
    assert!(matches!(
        parse_next("1:3/4").unwrap().target,
        Some(Target::Member {
            prefix: None,
            epoch: 3,
            slot: 4
        })
    ));
    assert!(matches!(
        parse_next("1:deadbeef:3/4").unwrap().target,
        Some(Target::Member {
            prefix: Some(_),
            ..
        })
    ));
    for bad in [
        "0",
        "x",
        "1:deadbee:3/4",
        "1:DEADBEEF:3/4",
        "1:A:85:0",
        "1:Q:84:0",
        "1:A/18/0:84:0",
    ] {
        assert!(parse_next(bad).is_err(), "{bad}");
    }
    // A prefix that matches two cards is refused, naming both.
    let digests = ["deadbeef01".to_owned(), "deadbeef02".to_owned()];
    let e = resolve_prefix(Some("deadbeef"), &digests)
        .unwrap_err()
        .to_string();
    assert!(e.contains("deadbeef01") && e.contains("deadbeef02"), "{e}");
    assert_eq!(resolve_prefix(Some("deadbeef0"), &digests[..1]).unwrap(), 0);
    assert_eq!(resolve_prefix(None, &digests[..1]).unwrap(), 0);
    // Required with more than one card.
    assert!(resolve_prefix(None, &digests).is_err());
    // Through the CLI: the grammar is a usage error.
    let fx = Fx::new(OH);
    code(&export_plates(&fx, &["--next", "1:deadbee:0/0"]), 64);
    code(&export_plates(&fx, &["--next", "0"]), 64);
    // A member of no card: refused.
    let o = export_plates(&fx, &["--next", "1:00000000:0/0"]);
    code(&o, 2);
}

// ---- labels and the header ----------------------------------------------------

#[test]
fn m12_export_descriptor_labels() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let card = fx.card();
    let d8 = &card.digest().to_hex()[..8];
    has(&o, &format!("set id {}", card.set_id().to_hex()));
    has(&o, &format!("card digest {}", card.digest().to_hex()));
    has(&o, "tip = 1,000,000");
    has(&o, "horizon: 10 years (the default)");
    has(&o, "epochs 0 … ");
    has(&o, "deadlines from height 1,260,000");
    // Each descriptor: (e, s), per-path unlock heights.
    has(
        &o,
        &format!(
            "member (0, 0) [card {d8}]: chain 0, change chain 1; @0 any time; @1 from height 1,260,000"
        ),
    );
    has(
        &o,
        &format!(
            "member (1, 0) [card {d8}]: chain 2, change chain 3; @0 any time; @1 from height 1,312,560"
        ),
    );
    // A shifted slot says what its row changes.
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    let o = export_plates(&fx, &[]);
    has(&o, "row: keep shift:+1");
}

#[test]
fn m12_export_horizon_default() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    has(&o, "horizon: 10 years (the default)");
    has(&o, &format!("epochs 0 … {} (", e_hi(&fx, 10)));
    let mut f20 = Fx::new(OH);
    f20.horizon = Some(20);
    let o = export_plates(&f20, &[]);
    has(&o, "horizon: 20 years (the card's horizon field)");
    has(&o, &format!("epochs 0 … {} (", e_hi(&f20, 20)));
    let o = export_plates(&f20, &["--horizon", "12"]);
    has(&o, "horizon: 12 years (--horizon)");
    has(&o, &format!("epochs 0 … {} (", e_hi(&f20, 12)));
}

#[test]
fn m12_export_tip_group_rule() {
    // Required with an epoch axis.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1]]);
    code(&o, 2);
    has(
        &o,
        "this card has an epoch axis: give the tip (--height H --time T: `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`), --epochs a..b or --exhaustive",
    );
    // Optional on an epoch-less card, where it defaults to --epochs 0..0.
    let fx = Fx::new(MULTI);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    code(&o, 0);
    has(&o, "epochs 0 … 0 (this card has no epoch axis)");
    // A tip given is still checked (and printed).
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "tip = 1,000,000");
}

#[test]
fn m12_export_epochless_range_refused() {
    let fx = Fx::new(MULTI);
    let p = plates(&fx);
    let base = ["--keys", &p[0], &p[1], &p[2]];
    let with = |extra: &[&str]| {
        let mut a: Vec<&str> = base.to_vec();
        a.extend_from_slice(extra);
        export(&fx, &a)
    };
    let o = with(&["--epochs", "0..1"]);
    code(&o, 2);
    has(
        &o,
        "this card has no epoch axis: its only epoch is 0; use --epochs 0..0",
    );
    code(&with(&["--epochs", "0..0"]), 0);
    let o = with(&["--exhaustive"]);
    code(&o, 0);
    has(&o, "epochs 0 … 0");
}

#[test]
fn m12_export_skip_invalid_named() {
    // Slot 1's last valid epoch is 20 (spec §5a's epoch-21 vector).
    let fx = Fx::new(OH)
        .axis(EpochAxis {
            delta_height: Some(16_384),
            ..HEIGHT
        })
        .rows(&["keep shift:+30420"]);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "20..22"]);
    code(&o, 0);
    has(&o, "skipped: slot 1 at epochs 21 … 22 (invalid members)");
    has(&o, "member (20, 1)");
    lacks(&o, "member (21, 1)");
    has(&o, "member (21, 0)");
}

#[test]
fn m12_export_tip_check_warn_only() {
    // A mainnet tip far from the anchor: `member` refuses it, `export` warns.
    let fx = Fx::new(OH).network(Network::Main);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "tip = 1,000,000");
    assert!(err(&o).contains("warning:"), "{}", err(&o));
}

#[test]
fn m12_export_marks_not_for_receiving() {
    let fx = Fx::new(OH).rows(&["keep open"]);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let t = out(&o);
    let slot1: Vec<String> = t
        .lines()
        .filter(|l| l.starts_with("member (0, 1)"))
        .map(str::to_owned)
        .collect();
    assert!(!slot1.is_empty(), "{t}");
    assert!(
        slot1.iter().all(|l| l.contains("open: not for receiving")),
        "{slot1:?}"
    );
    let slot0: Vec<String> = t
        .lines()
        .filter(|l| l.starts_with("member (0, 0)"))
        .map(str::to_owned)
        .collect();
    assert!(
        slot0.iter().all(|l| !l.contains("not for receiving")),
        "{slot0:?}"
    );
}

// ---- the checklist and card labels ----------------------------------------

/// OH with a bundle list naming a card and `held:84:0`.
fn bundled() -> Fx {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![
        BundleEntry::Card {
            set_id_prefix: 0x3f2a_0000,
        },
        held_entry(Purpose::Bip84, 0),
    ]);
    fx
}

#[test]
fn m12_export_checklist_first() {
    let o = export_plates(&bundled(), &[]);
    code(&o, 0);
    let t = out(&o);
    assert!(t.starts_with("also scan: "), "{t}");
}

#[test]
fn m12_export_print_bundle_checklist() {
    let o = export_plates(&bundled(), &[]);
    has(
        &o,
        "also scan: `mr1` set 3f2a0000…; BIP 84 account 0 of every seed you hold (at most 16)",
    );
}

#[test]
fn m12_export_checklist_without_seeds() {
    let fx = hot_fx();
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let t = out(&o);
    let first: Vec<&str> = t.lines().take(2).collect();
    assert!(
        first[0].contains("`m/83696968'/39'/0'/24'/0'` of seed A"),
        "{t}"
    );
    assert!(
        first[1].starts_with("cards made after this one cannot appear in this list"),
        "{t}"
    );
}

#[test]
fn m12_export_card_label_digest() {
    let a = Fx::new(OH);
    let b = Fx::new(OH).rows(&["keep shift:+1"]);
    let mut rest: Vec<String> = vec!["--card".into()];
    rest.push(b.strings().join(" "));
    rest.push("--keys".into());
    rest.extend(plates(&a));
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&a, &v);
    code(&o, 0);
    for fx in [&a, &b] {
        let d8 = fx.card().digest().to_hex()[..8].to_owned();
        has(&o, &format!("member (0, 0) [card {d8}]"));
    }
}

#[test]
fn m12_export_no_setid_dedupe() {
    // Same set id, another digest (the horizon field is outside the set id).
    let a = Fx::new(OH);
    let mut b = Fx::new(OH);
    b.horizon = Some(20);
    assert_eq!(a.card().set_id(), b.card().set_id());
    assert_ne!(a.card().digest(), b.card().digest());
    let mut rest: Vec<String> = vec!["--card".into()];
    rest.push(b.strings().join(" "));
    rest.push("--keys".into());
    rest.extend(plates(&a));
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&a, &v);
    code(&o, 0);
    has(&o, "card 1: set id");
    has(&o, "card 2: set id");
    // The same digest twice is one engraving, scanned once.
    let mut rest: Vec<String> = vec!["--card".into()];
    rest.push(a.strings().join(" "));
    rest.push("--keys".into());
    rest.extend(plates(&a));
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&a, &v);
    code(&o, 0);
    has(&o, "card 2 is card 1 (the same digest): scanned once");
    let t = out(&o);
    assert_eq!(
        descs_at(&t, [0, 999]).len() as u64,
        (e_hi(&a, 10) + 1) * 2,
        "{t}"
    );
}

// ---- advice and "nothing found" ----------------------------------------------

#[test]
fn m12_export_history_advice() {
    let o = export_plates(&Fx::new(OH), &[]);
    has(
        &o,
        "run `--history` as well for: slot 0 and every marked row",
    );
    has(
        &o,
        "every bundle-list account, the cheap hot wallet included",
    );
    let fx = Fx::new(MULTI);
    let o = export_plates(&fx, &[]);
    has(&o, "every member of this epoch-less card");
}

#[test]
fn m12_export_nothing_found_text() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    has(&o, "a scan that finds nothing is not proof of absence");
    let last = fx
        .card()
        .evaluator()
        .set_last_valid_epoch()
        .expect("a last epoch");
    has(
        &o,
        &format!("the exhaustive range is epochs 0 … {last} (`--exhaustive`)"),
    );
    has(
        &o,
        &format!(
            "if this kit's recorded card digest differs from this card's ({}), this is not the engraving the owner last recorded",
            fx.card().digest().to_hex()
        ),
    );
    has(
        &o,
        "an empty or shrinking result can mean the owner moved these funds to a new set on new origin paths (§4): look for a newer card",
    );
}

#[test]
fn m12_export_nothing_found_horizon_cause() {
    let o = export_plates(&Fx::new(OH), &[]);
    has(
        &o,
        "a card whose horizon field is shorter than the one the owner funded under",
    );
}

#[test]
fn m12_export_nothing_found_causes() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    has(
        &o,
        "a BIP-39 passphrase, a wrong seed with the right letter, the wrong network, or an ms1 card that holds an account-level key which cannot derive the declared origin",
    );
    has(&o, "plates, if held, can still be tried with `--keys`");
}

#[test]
fn m12_export_nothing_found_parent_cause() {
    let fx = hot_fx();
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1, 2])]);
    code(&o, 0);
    has(
        &o,
        "a seed of the parent's letter that is not the parent, or the parent with a wrong passphrase",
    );
    // A card without a child entry does not name it.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &[]);
    lacks(&o, "a seed of the parent's letter");
}

// ---- vectors -------------------------------------------------------------------

#[test]
fn m12_export_vec_epochless_cards() {
    // Lockless 2-of-3, S = 1: one wallet, epoch 0.
    let fx = Fx::new(MULTI);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "epochs 0 … 0 (this card has no epoch axis)");
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 2);
    // With add-wait rows: S = 3, epoch 0.
    let fx = Fx::new(MULTI).rows(&["add-wait:144", "add-wait:4320"]);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    assert_eq!(descs_at(&out(&o), [0, 999]).len(), 6);
    // older()-only, no delta: epoch 0.
    let fx = Fx::new(OLDER);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "epochs 0 … 0 (this card has no epoch axis)");
    // Anchor-only on the lockless template: e_hi from the anchor.
    let fx = Fx::new(MULTI).axis(HEIGHT_ANCHORED);
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let hi = e_hi(&fx, 10);
    assert!(hi > 0);
    has(&o, &format!("epochs 0 … {hi} ("));
    assert_eq!(descs_at(&out(&o), [0, 999]).len() as u64, (hi + 1) * 2);
}

#[test]
fn m12_export_liana_c_ge2() {
    // Member (0, 1) of a `-tr` card has chain 2: its export objects equal
    // `render_member`'s descriptors (plan D11), in the h form.
    let fx = Fx::new(LIANA).rows(&["keep shift:+1"]);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "0..0"]);
    code(&o, 0);
    let main = descs_at(&out(&o), [0, 999]);
    let m = mr(&{
        let mut a = args("member", &fx.strings(), &[]);
        a.extend(
            [
                "--network",
                "testnet",
                "--epoch",
                "0",
                "--slot",
                "1",
                "--keys",
                &p[0],
                &p[1],
                "--height",
                "1000000",
                "--time",
                "1900000000",
                // Errata E57: the plates' kit-note values.
                "--seat-check",
                &fx.seat_check(0),
                "--seat-check",
                &fx.seat_check(1),
            ]
            .map(str::to_owned),
        );
        a
    });
    code(&m, 0);
    let t = out(&m);
    for l in t.lines() {
        for pre in ["receive: ", "change: "] {
            if let Some(d) = l.strip_prefix(pre) {
                let h = mr_codec::export::h_form(d);
                assert!(main.contains(&h), "{h} not in {main:?}");
            }
        }
    }
    assert!(main.iter().any(|d| d.contains("/2/*")), "{main:?}");
}

#[test]
fn m12_export_vec_scan_cost_min_delta() {
    // Spec §4: at Δ = 16,384 with epoch 0's deadline at 952,560 and the tip
    // at 900,000, a 10-year horizon is 36 epochs: at S = 32, 2,304
    // descriptors, about 7 minutes.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))").axis(EpochAxis {
        delta_height: Some(16_384),
        ..HEIGHT
    });
    let card = fx.card();
    let hi = mr_codec::guard::e_hi(
        card.evaluator(),
        Tip {
            height: 900_000,
            time: TIP.1,
        },
        10,
    );
    assert_eq!(hi + 1, 36);
    let c = mr_codec::guard::scan_cost(hi + 1, 32);
    assert_eq!(c.descriptors, 2_304);
    assert_eq!(
        mr_codec::export::duration_text(c.seconds),
        "about 7 minutes"
    );
    // And through the CLI at S = 1: 72 descriptors.
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            "--height",
            "900000",
            "--time",
            "1900000000",
        ],
    );
    code(&o, 0);
    has(&o, "epochs 0 … 35 (");
    has(&o, "72 descriptors");
}
