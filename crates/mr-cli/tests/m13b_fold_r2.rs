//! The M13b whole-diff review r2 fold (`agent-reports/whole-diff-mr-M13b-r2.md`)
//! and the spec thread's answers to errata E48's questions (a)-(d):
//!
//! - I-1: §4's rule in `upgrade` runs with the fingerprints the minted card
//!   declares, not the md1's.
//! - I-2: the md1 given back is set aside only when every seat's key is
//!   known and equal, or its payload is the md1's.
//! - m-1: a set-aside md1 is not counted in the bundle list.
//! - m-2: a correct refusal names its remedy.
//! - (a): a height deadline at the tip triggers the sweep; a time deadline
//!   only before it.
//! - (b): a fully keyed card needs neither `--keys` nor `--seeds` for
//!   `member`, `address` and `export`.
//! - (c): step (3) of the sweep prints `--as descriptor`.
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots its words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13a_common::{card_strings, lines, ok};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The sweep message's head.
const SWEEP: &str = "every coin at (0, 0) is spendable by the heir path";

/// `mr <verb> <card> --network <net>` with `rest`.
fn on_card(verb: &str, card: &[String], network: Network, rest: &[&str]) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(["--network".to_owned(), network.to_string()]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

// ---- I-1: the rule on the card's fingerprints ------------------------------------

/// Review r1's I-1 md1 (owner-heir, both seats at `m/48'/1'/0'/2'`, no
/// Fingerprints TLV, keyless), `@0` the hot child of parent `zzp<t>` and
/// `@1` seed `zzq0`, in the default mode: the card adds the Fingerprints
/// TLV.
fn i1_hot(t: u32) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    u.hot(0, SeedSpec::tag(0, &format!("zzp{t}")))
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// The same keys, the child's key given as a plain `--keys @0=` record.
fn i1_control(t: u32) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    let mut u = u.hot(0, SeedSpec::tag(0, &format!("zzp{t}")));
    u.hot.as_mut().unwrap().flags = false;
    u.no_key.retain(|i| *i != 0);
    let child = u.letter(0);
    // Letters typed at one path (errata E-LTR-1).
    u.roles(&[&format!("alice=creator:{child}"), "bob=heir:B"])
        .accept_letters()
}

#[test]
fn m13b_fold_r2_rule_card_fingerprints() {
    // Without `--no-fingerprints` the card declares each seat's
    // fingerprint, so the heir's rule seats each plate by it (step (1)):
    // every parent seed's upgrade is issued, the hot run and the plain
    // `--keys` run alike, and `verify` with the fingerprinted plates seats
    // @0 and @1 in order.
    for t in 0..10 {
        for (what, u, o) in [
            ("hot", i1_hot(t), i1_hot(t).run_in(DEV)),
            ("plain", i1_control(t), i1_control(t).run()),
        ] {
            assert_eq!(
                o.status.code(),
                Some(0),
                "parent zzp{t}, {what} run:\n{}",
                all(&o)
            );
            lacks(&o, "the heir's seating rule seats");
            let c = minted_card(&o, Network::Testnet);
            assert!(
                c.descriptor().tlv.fingerprints.is_some(),
                "the card carries the Fingerprints TLV"
            );
            let v = on_card(
                "verify",
                &card_strings(&o),
                Network::Testnet,
                &["--keys", &u.plate(0, true), &u.plate(1, true)],
            );
            ok(&v);
            has(&v, "plate 1 → seat @0");
            has(&v, "plate 2 → seat @1");
        }
    }
}

#[test]
fn m13b_fold_r2_no_fingerprints_refusal_remedy() {
    // With `--no-fingerprints` the refusal is correct (the card declares no
    // fingerprint, and step (3) seats by canonical order); it names the
    // way out: drop `--no-fingerprints`, or `create` on a new account.
    let mut refused = 0;
    for t in 0..10 {
        let flags = [
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ];
        let hot = i1_hot(t).with(&["--no-fingerprints", "--accept-typed-letter", "@1"]);
        let hot = hot.run_in(DEV);
        let control = i1_control(t).with(&flags).run();
        // The rule's refusal is 2 (ruling 4, errata E105).
        if control.status.code() != Some(2) {
            continue;
        }
        refused += 1;
        for o in [&hot, &control] {
            code(o, 2);
            has(
                o,
                "an heir would seat it wrong and scan scripts that never held funds; this card carries no fingerprints, so the rule seats by canonical order: drop `--no-fingerprints` so each plate is seated by its fingerprint, or `create` a card on a new account",
            );
        }
    }
    assert!(refused > 0, "the swap case is hit");
}

// ---- I-2: the md1 given back ----------------------------------------------------

/// The owner-heir md1 without fingerprints, keyless.
fn oh_nofp() -> Up {
    let mut u = Up::new(OH);
    u.md1_fps = false;
    u
}

/// Another wallet on the same template and paths, keyed at @0 only with
/// `u`'s @0 key (the owner reused the account for a second heir); its @1
/// is another seed's.
fn reused_at_0(u: &Up) -> Up {
    let mut other = u.clone();
    other.owners[1] = SeedSpec::tag(1, "m13b-second-heir");
    other.keyed = vec![0];
    other
}

#[test]
fn m13b_fold_r2_sibling_known_key_agrees_other_unknown_collides() {
    // Review r2 case B2: the given md1's known key (@0) is the upgraded
    // md1's, its @1 unknown: not set aside (it may be another wallet), so
    // the collision test refuses one key on two cards, as before the fold.
    let u0 = oh_nofp();
    let other = reused_at_0(&u0);
    let mut u = u0.clone();
    u.sibling = vec!["--sibling".into(), other.md1().join(" ")];
    let o = u.run();
    code(&o, 2);
    lacks(&o, "being upgraded");
    has(&o, "this card's seat @0 collides with md1 ");
    has(
        &o,
        "'s seat @0 (the same xpub): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)",
    );
}

#[test]
fn m13b_fold_r2_sibling_keyless_other_cannot_tell() {
    // Review r2 case A: the md1 being upgraded declares fingerprints; the
    // given md1 is a keyless md1 without fingerprints on the same template
    // and paths (another wallet's, or not: nothing tells): not set aside,
    // and refused as undecidable, as before the fold.
    let u0 = Up::new(OH);
    let mut other = u0.clone();
    other.md1_fps = false;
    let mut u = u0.clone();
    u.sibling = vec!["--sibling".into(), other.md1().join(" ")];
    let o = u.run();
    code(&o, 2);
    lacks(&o, "being upgraded");
    has(
        &o,
        "cannot tell whether these share keys; pass the sibling's keys with `--sibling-keys`",
    );
}

#[test]
fn m13b_fold_r2_sibling_keys_given_collides() {
    // Review r2 case B3: B2 with the given md1's @1 key passed as
    // `--sibling-keys`: every key is known and @1's differs, so it is
    // another wallet, and @0 collides.
    let u0 = oh_nofp();
    let other = reused_at_0(&u0);
    let mut u = u0.clone();
    u.sibling = vec![
        "--sibling".into(),
        other.md1().join(" "),
        "--sibling-keys".into(),
        other.record(1),
    ];
    let o = u.run();
    code(&o, 2);
    lacks(&o, "being upgraded");
    has(&o, "'s seat @0 (the same xpub): one key on two cards");
    // The payload-identical keyless md1 is still set aside (the pre-fold
    // rule; named by its payload since review r3 n-2), and so is a keyed
    // copy with every key known and equal.
    for (given, note) in [
        (
            u0.md1().join(" "),
            "has the same payload as the md1 being upgraded",
        ),
        (
            md1_strings(&u0.keyed_descriptor()).join(" "),
            "is the md1 card being upgraded",
        ),
    ] {
        let mut u = u0.clone();
        u.sibling = vec!["--sibling".into(), given];
        let o = u.run();
        ok(&o);
        has(&o, note);
    }
}

// ---- m-1: the set-aside md1 is not counted ----------------------------------------

/// 16 distinct `--bundle-account` entries.
fn sixteen() -> Vec<String> {
    let mut v = Vec::new();
    for n in 0..16 {
        v.push("--bundle-account".to_owned());
        v.push(format!("A:84:{n}"));
    }
    v
}

#[test]
fn m13b_fold_r2_set_aside_md1_not_counted() {
    // 16 entries beside the md1 given back as `--bundle-card` (the keyed
    // md1 itself, and a keyed copy of a keyless one): the md1 is set aside,
    // so the bundle list holds 16, not 17, and the card is issued.
    let keyed = Up::new(OH).fully_keyed();
    let base = Up::new(OH);
    for (u, given) in [
        (keyed.clone(), keyed.md1().join(" ")),
        (
            base.clone(),
            md1_strings(&base.keyed_descriptor()).join(" "),
        ),
    ] {
        let mut u = u;
        u.sibling = vec!["--bundle-card".into(), given];
        u.extra.extend(sixteen());
        let o = u.run();
        ok(&o);
        has(&o, "is the md1 card being upgraded");
        has(&o, "bundle list: 16 entries");
        lacks(&o, "at most 16 entries");
        let c = minted_card(&o, Network::Testnet);
        assert_eq!(c.header.bundle.as_ref().map(Vec::len), Some(16));
    }
    // Another wallet's md1 on the same template and paths (its keys
    // differ) is kept, and counts: 17 are refused.
    let u0 = oh_nofp();
    let mut other = oh_nofp();
    other.owners = (0..2).map(|i| SeedSpec::tag(i, "m13b-sib")).collect();
    let mut u = u0;
    u.sibling = vec![
        "--bundle-card".into(),
        md1_strings(&other.keyed_descriptor()).join(" "),
    ];
    u.extra.extend(sixteen());
    let o = u.run();
    code(&o, 2);
    has(&o, "the bundle list holds at most 16 entries: 17 given");
}

// ---- E48 (a): the sweep trigger at the tip ------------------------------------------

/// The owner-heir md1 at `after(<deadline>)`.
fn oh_at(deadline: u32) -> Up {
    Up::new(&OH.replace("1260000", &deadline.to_string()))
}

#[test]
fn m13b_fold_r2_sweep_height_at_tip() {
    // A height deadline at the tip is past for the sweep (Core's
    // IsFinalTx: nLockTime at most the tip's height is final in the next
    // block): "now", under `--min-lead 0` and under the default lead.
    let (h, _) = TIP;
    let at = u32::try_from(h).unwrap();
    for extra in [&["--min-lead", "0"][..], &[][..]] {
        let o = oh_at(at).with(extra).run();
        ok(&o);
        has(&o, &format!("{SWEEP} now,"));
        lacks(&o, &format!("{SWEEP} from "));
    }
    // One block after the tip under `--min-lead 0`: no sweep.
    let o = oh_at(at + 1).with(&["--min-lead", "0"]).run();
    ok(&o);
    lacks(&o, SWEEP);
}

#[test]
fn m13b_fold_r2_sweep_time_before_tip_only() {
    // A time deadline keeps §6's strict "before the tip" (BIP 113: a time
    // lock is final once the median time past exceeds it): at the tip's
    // time under `--min-lead 0`, no sweep; one second before it, "now".
    // The tip is before 2028-01-19, so a time delta covers the horizon.
    let t: u32 = 1_790_000_000;
    let time_oh = |v: u32| {
        let mut u = Up::new(&OH.replace("1260000", &v.to_string()));
        u.tip = (1_000_000, i64::from(t));
        u.axis = vec!["--delta-seconds".into(), "31536000".into()];
        u.with(&["--min-lead", "0"])
    };
    let o = time_oh(t).run();
    ok(&o);
    lacks(&o, SWEEP);
    let o = time_oh(t - 1).run();
    ok(&o);
    has(&o, &format!("{SWEEP} now,"));
}

// ---- E48 (b), (c): the sweep's keys and form ------------------------------------------

/// The sweep's command in step `n`: the text between its backticks.
fn step(o: &Output, n: u8) -> String {
    let prefix = format!("  ({n}) `");
    let l = lines(o)
        .into_iter()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no step {n}:\n{}", out(o)));
    l[prefix.len()..].split('`').next().unwrap().to_owned()
}

/// A command line's arguments after `mr`.
fn words(cmd: &str) -> Vec<String> {
    cmd.split(' ').skip(1).map(str::to_owned).collect()
}

/// The sweep's `--seat-check` flags of an unkeyed `upgrade` card (errata
/// E57: every unkeyed seat the run's seeds do not fill), as printed after
/// `--keys MK1_PLATES`.
fn sweep_checks(u: &Up, o: &std::process::Output) -> String {
    let id = m13a_common::line_starting(o, "set id: ")["set id: ".len()..].to_owned();
    let mut s = String::new();
    // Each value over every seat's key (journeys r7 R7-2).
    let all: Vec<bitcoin::bip32::Xpub> = (0..u.n()).map(|j| u.xpub(j)).collect();
    for i in 0..u.n() {
        s.push_str(&format!(" --seat-check {id}:@{i}={}", sc_at(&id, i, &all)));
    }
    s
}

#[test]
fn m13b_fold_r2_sweep_keys_for_unkeyed_only() {
    // Step (3) reads `--as descriptor` (§7a); `--keys MK1_PLATES` is printed
    // only when the card has a seat it does not key. On a fully keyed card
    // steps (2) and (3) run as printed, `E` from step (1) and `I` = 0.
    let (h, t) = TIP;
    let u = oh_at(900_000);
    let o = u.run();
    ok(&o);
    let card = card_strings(&o).join(" ");
    let checks = sweep_checks(&u, &o);
    assert_eq!(
        step(&o, 2),
        format!(
            "mr address {card} --network testnet --epoch E --slot 0 --index I --height {h} --time {t} --keys MK1_PLATES{checks}"
        )
    );
    assert_eq!(
        step(&o, 3),
        format!(
            "mr member {card} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor --height {h} --time {t} --keys MK1_PLATES{checks}"
        )
    );
    let o = oh_at(900_000).fully_keyed().run();
    ok(&o);
    let card = card_strings(&o).join(" ");
    let two = step(&o, 2);
    let three = step(&o, 3);
    assert_eq!(
        two,
        format!(
            "mr address {card} --network testnet --epoch E --slot 0 --index I --height {h} --time {t}"
        )
    );
    assert_eq!(
        three,
        format!(
            "mr member {card} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor --height {h} --time {t}"
        )
    );
    // Step (1) gives E.
    let c = mr(&words(&step(&o, 1)));
    ok(&c);
    let e = lines(&c)
        .into_iter()
        .find_map(|l| l.strip_prefix("slot 0: epoch ").map(str::to_owned))
        .unwrap_or_else(|| panic!("no epoch:\n{}", out(&c)));
    let e = e
        .split(|ch: char| !ch.is_ascii_digit())
        .next()
        .unwrap()
        .to_owned();
    let a = mr(&words(
        &two.replace("--epoch E", &format!("--epoch {e}"))
            .replace("--index I", "--index 0"),
    ));
    ok(&a);
    crate::m11_common::has_address(&a, "receive", 0, "");
    let m = mr(&words(&three));
    ok(&m);
    has(&m, "wsh(");
}

// ---- E48 (b): a fully keyed card needs no keys --------------------------------------

/// `mr <verb> <fx's card> --network <fx's> --epoch 0 --slot 0 <tip> <rest>`.
fn read_verb(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), &["--epoch", "0", "--slot", "0"]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// Each stdout line that starts with `prefix`.
fn with_prefix(o: &Output, prefix: &str) -> Vec<String> {
    lines(o)
        .into_iter()
        .filter(|l| l.starts_with(prefix))
        .collect()
}

#[test]
fn m11_fold_member_fully_keyed_no_keys() {
    // A card whose Pubkeys TLV keys every seat: `member` needs neither
    // `--keys` nor `--seeds`, and prints what it prints with the plates.
    let fx = Fx::new(OH).fully_keyed();
    let bare = read_verb("member", &fx, &[]);
    ok(&bare);
    let p0 = fx.plate(0);
    let p1 = fx.plate(1);
    let with = read_verb("member", &fx, &["--keys", &p0, &p1]);
    ok(&with);
    for chain in ["receive: wsh(", "change: wsh("] {
        let want = with_prefix(&with, chain);
        assert_eq!(want.len(), 1, "{}", out(&with));
        assert_eq!(with_prefix(&bare, chain), want);
    }
    // `--for-spend` too.
    ok(&read_verb("member", &fx, &["--for-spend"]));
    // `--as policy` still needs a seeded or plated seat (r35 I-1).
    let o = read_verb("member", &fx, &["--as", "policy"]);
    code(&o, 2);
    has(&o, "this policy cannot be registered on a signer");
    // A card with a seat it does not key: the usage error, exit 2.
    let fx = Fx::new(OH).keyed(&[0]);
    let o = read_verb("member", &fx, &[]);
    code(&o, 2);
    has(&o, "member needs the keys: --keys MK1_PLATES or --seeds -");
}

#[test]
fn m11_fold_address_fully_keyed_no_keys() {
    // `address` on a fully keyed card needs neither flag, and derives the
    // address the plates give.
    let fx = Fx::new(OH).fully_keyed();
    let bare = read_verb("address", &fx, &["--index", "0"]);
    ok(&bare);
    let p0 = fx.plate(0);
    let p1 = fx.plate(1);
    let with = read_verb("address", &fx, &["--index", "0", "--keys", &p0, &p1]);
    ok(&with);
    let want = with_prefix(&with, "address (receive, index 0, shape 0 (id ");
    assert_eq!(want.len(), 1, "{}", out(&with));
    assert_eq!(
        with_prefix(&bare, "address (receive, index 0, shape 0 (id "),
        want
    );
    // A card with a seat it does not key: the usage error, exit 2.
    let fx = Fx::new(OH).keyed(&[1]);
    let o = read_verb("address", &fx, &["--index", "0"]);
    code(&o, 2);
    has(&o, "address needs the keys: --keys MK1_PLATES or --seeds -");
}

#[test]
fn m12_fold_export_fully_keyed_no_keys() {
    // `export` on a fully keyed card needs neither flag, and scans what it
    // scans with the plates.
    let fx = Fx::new(OH).fully_keyed();
    let bare = m12_common::export_tip(&fx, &[]);
    ok(&bare);
    let p = m12_common::plates(&fx);
    let with = m12_common::export_tip(&fx, &["--keys", &p[0], &p[1]]);
    ok(&with);
    let scans = |o: &Output| -> Vec<String> {
        lines(o)
            .into_iter()
            .filter(|l| l.contains("scantxoutset"))
            .collect()
    };
    assert!(!scans(&bare).is_empty(), "{}", out(&bare));
    assert_eq!(scans(&bare), scans(&with));
    // A card with a seat it does not key keeps the exit-1 refusal, also as
    // the second card of the run.
    let part = Fx::new(OH).keyed(&[0]);
    let o = m12_common::export_tip(&part, &[]);
    code(&o, 2);
    has(&o, "export needs the keys: --keys MK1_PLATES or --seeds -");
    let more = part.strings().join(" ");
    let o = m12_common::export_tip(&fx, &["--card", &more]);
    code(&o, 2);
    has(&o, "export needs the keys: --keys MK1_PLATES or --seeds -");
}
