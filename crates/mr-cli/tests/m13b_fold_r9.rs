//! The M13b whole-diff review r9 fold (`agent-reports/whole-diff-mr-M13b-r9.md`),
//! I-1: `upgrade` sets aside a given md1 as "the md1 card being upgraded"
//! (spec §7: "The md1 being upgraded is not its own sibling") only when
//! every key identified with a seat (bound `@i=`, its Pubkeys TLV, or
//! placed by its declared fingerprint) is that seat's key; the keys that
//! filled a path's undistinguished seats, whose seat cannot be told, are
//! compared as a multiset per path, and only on a card whose payload is
//! the md1's. A mirror wallet (the same template and path, its keys in
//! other seats) is another wallet: it is not set aside, so the collision
//! test (§7, no override) and the hot/cold guardrail (§5c, "any card
//! given", no override) read it.
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots any words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use bitcoin::bip32::DerivationPath;
use m11_common::*;
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// Both seats' shared origin path.
fn at() -> DerivationPath {
    "m/48'/1'/7'/2'".parse().unwrap()
}

/// The `upgrade` run: the owner-heir md1 with both seats at [`at`], its
/// Fingerprints TLV, seat @0 the hot child 24/0 of seed A.
fn up() -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::SharedAt(at());
    let u = u
        .hot(0, SeedSpec::tag(0, m13a_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    assert_eq!(u.hot.as_ref().unwrap().index, 0, "the upgrade's hot child");
    u
}

/// The mirror wallet of [`up`]: the same template and path, its seat @0
/// the heir's key and its seat @1 the hot child, keyed by its Pubkeys TLV
/// only (no Fingerprints TLV). Another script, another wallet.
fn mirror(up: &Up) -> Up {
    let mut m = Up::new(OH);
    m.paths = Paths::SharedAt(at());
    m.md1_fps = false;
    m.owners = vec![up.owners[1].clone(), up.owners[1].clone()];
    let mut m = m.hot(1, SeedSpec::tag(0, m13a_common::TAG));
    m.owners[0] = up.owners[1].clone();
    let m = m.fully_keyed();
    assert_eq!(m.xpub(0), up.xpub(1), "the mirror's @0 is the heir's key");
    assert_eq!(m.xpub(1), up.xpub(0), "the mirror's @1 is the hot child");
    m
}

/// An md1's 32-bit id prefix as `mr` names it.
fn prefix(d: &md_codec::Descriptor) -> String {
    let id = if d.is_wallet_policy() {
        policy_id(d)
    } else {
        template_id(d)
    };
    id[..8].to_owned()
}

/// `flag <card> --sibling-keys <keys…>`.
fn given(flag: &str, card: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), card.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// `u`'s seat `i` record with `00000000` for its fingerprint.
fn zero(u: &Up, i: u8) -> String {
    let r = u.record(i);
    format!("[00000000{}", &r[r.find('/').unwrap()..])
}

fn run(u: &Up, sibling: Vec<String>) -> Output {
    let mut u = u.clone();
    u.sibling = sibling;
    u.run_in(DEV)
}

/// Refused as one key on two cards, the given md1 not set aside.
#[track_caller]
fn collides(o: &Output, name: &str, theirs: &str) {
    code(o, 2); // errata E105: an invalid input
    lacks(o, "card:");
    lacks(o, "set aside");
    has(
        o,
        &format!(
            "this card's seat @0 collides with {name}'s seat {theirs} (the same xpub): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)"
        ),
    );
}

#[test]
fn m13b_fold_r9_mirror_md1_tlv_refused() {
    // Review r9 I-1, P7: the mirror wallet's md1, its Pubkeys TLV keying
    // @0 with the heir's key and @1 with the hot child, as `--sibling` and
    // as `--bundle-card`: its TLV keys are identified with their seats and
    // differ from the md1's per seat, so it is not the md1 being upgraded;
    // refused, not set aside.
    let u = up();
    let m = mirror(&u);
    let name = format!("md1 {}", prefix(&m.descriptor()));
    for flag in ["--sibling", "--bundle-card"] {
        let o = run(&u, given(flag, &m.md1(), &[]));
        collides(&o, &name, "@1");
    }
}

#[test]
fn m13b_fold_r9_mirror_md1_bound_refused() {
    // Review r9 I-1, P8: the md1 given back (its own payload) with its two
    // keys bound to the swapped seats, the records carrying `00000000`:
    // bound keys are identified, and they are not the seats' own, so
    // refused. Bound to their own seats, it is the md1: set aside.
    let u = up();
    let name = format!("md1 {}", prefix(&u.descriptor()));
    for flag in ["--sibling", "--bundle-card"] {
        let swapped = [format!("@0={}", zero(&u, 1)), format!("@1={}", zero(&u, 0))];
        let o = run(&u, given(flag, &u.md1(), &swapped));
        collides(&o, &name, "@1");
        let straight = [format!("@0={}", zero(&u, 0)), format!("@1={}", zero(&u, 1))];
        let o = run(&u, given(flag, &u.md1(), &straight));
        code(&o, 0);
        has(
            &o,
            ": it is the md1 card being upgraded, not its own sibling",
        );
        lacks(&o, "collides");
    }
}

#[test]
fn m13b_fold_r9_bare_md1_unbound_not_set_aside() {
    // Review r9 I-1, the same-wallet audit: an md1 of the same template and
    // path with no Fingerprints TLV and no Pubkeys TLV is another card than
    // the md1 being upgraded (which declares fingerprints), and the mirror
    // wallet's md1 is this very card. Its keys given unbound fill the
    // path's undistinguished seats, whose seat cannot be told: not set
    // aside as the md1, so refused as one key on two cards. Bound to their
    // own seats, it is the md1 keyed per seat: set aside.
    let u = up();
    let mut bare = u.clone();
    bare.md1_fps = false;
    let name = format!("md1 {}", prefix(&bare.descriptor()));
    for flag in ["--sibling", "--bundle-card"] {
        // Errata E55 R5-15 (a): the md1's own keys, unbound, in a copy with no
        // fingerprints: bind them, not "create on a new account".
        let o = run(&u, given(flag, &bare.md1(), &[u.record(1), u.record(0)]));
        code(&o, 2);
        has(
            &o,
            &format!(
                "`{flag}` {name} has the md1 being upgraded's template and origin paths and declares no fingerprints, and its `--sibling-keys` fill its seats @0 and @1 at m/48'/1'/7'/2' unbound"
            ),
        );
        lacks(&o, "create` on a new account");
        let bound = [format!("@0={}", u.record(0)), format!("@1={}", u.record(1))];
        let o = run(&u, given(flag, &bare.md1(), &bound));
        code(&o, 0);
        has(
            &o,
            ": it is the md1 card being upgraded, not its own sibling",
        );
        lacks(&o, "collides");
    }
}

#[test]
fn m13b_fold_r9_same_payload_unbound_refused() {
    // Review r9 I-1, inverted by review r10 I-1: the md1 without
    // fingerprints given back with its keys unbound, in either order, has
    // the md1's payload, but nothing tells it from the mirror wallet's
    // identical card, so it is not set aside: refused until the keys are
    // bound with `@i=` (bound, `m13b_fold_r10_keyless_md1_unbound_refused`
    // sets it aside).
    let mut u = up();
    u.md1_fps = false;
    let name = format!("md1 {}", prefix(&u.descriptor()));
    for keys in [[u.record(0), u.record(1)], [u.record(1), u.record(0)]] {
        let o = run(&u, given("--sibling", &u.md1(), &keys));
        code(&o, 2);
        lacks(&o, "card:");
        lacks(&o, "set aside");
        lacks(&o, "collides");
        has(
            &o,
            &format!(
                "`--sibling` {name} has the payload of the md1 being upgraded, but its `--sibling-keys` fill its seats @0 and @1 at m/48'/1'/7'/2' unbound, so nothing tells it from another wallet with those keys in other seats: leave the card out, or {POINTER}"
            ),
        );
    }
}
