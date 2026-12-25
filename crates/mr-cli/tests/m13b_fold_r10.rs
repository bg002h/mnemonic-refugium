//! The M13b whole-diff review r10 fold (`agent-reports/whole-diff-mr-M13b-r10.md`),
//! I-1: `upgrade` does not set aside a given md1 as "the md1 card being
//! upgraded" when its `--sibling-keys` fill, unbound, seats at one origin
//! path that its payload does not tell apart (no declared fingerprint, or
//! equal ones). Such a card is byte for byte another wallet's with those
//! keys in other seats (the mirror wallet, or two cold seats swapped), so
//! setting it aside would be a guess (spec §7 `upgrade`: "refuses
//! otherwise … never a guess"): refused until the keys are bound with
//! `@i=`. An md1 that declares distinct fingerprints for those seats is
//! still set aside: a mirror of it declares other fingerprints, another
//! payload.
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

const FLAGS: [&str; 2] = ["--sibling", "--bundle-card"];

/// Both seats' shared origin path.
fn at() -> DerivationPath {
    "m/48'/1'/7'/2'".parse().unwrap()
}

/// The `upgrade` run: the owner-heir md1 with both seats at [`at`], with
/// its Fingerprints TLV when `fps`, seat `hot` the hot child 24/0 of seed
/// A (seat @1 with `--heir-holds-hot-path`, the hot branch handed to the
/// heir).
fn up(hot: u8, fps: bool) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::SharedAt(at());
    u.md1_fps = fps;
    if hot == 1 {
        // The parent's letter names one seed on the card (spec §5c): with
        // the hot seat at @1 the parent is seat @0's seed, not another seed
        // of letter A that fills no seat, which `upgrade` refuses (errata
        // E50).
        u.owners[0] = SeedSpec::tag(0, m13a_common::TAG);
    }
    let u = u.hot(hot, SeedSpec::tag(0, m13a_common::TAG));
    assert_eq!(u.hot.as_ref().unwrap().index, 0, "the upgrade's hot child");
    if hot == 0 {
        u.roles(&["alice=creator:A", "bob=heir:B"])
    } else {
        u.roles(&["alice=creator:A,hot"])
            .with(&["--heir-holds-hot-path"])
    }
}

/// The mirror wallet of `up` (hot seat `hot`): the same template and path,
/// its hot seat holding `up`'s cold seat's key and its cold seat the hot
/// child, keyless and without fingerprints: its md1 is `up`'s byte for
/// byte.
fn mirror(up: &Up, hot: u8) -> Up {
    let cold = 1 - hot;
    let mut m = Up::new(OH);
    m.paths = Paths::SharedAt(at());
    m.md1_fps = false;
    m.owners = vec![up.owners[usize::from(cold)].clone(); 2];
    let mut m = m.hot(cold, SeedSpec::tag(0, m13a_common::TAG));
    m.owners[usize::from(hot)] = up.owners[usize::from(cold)].clone();
    assert_eq!(m.xpub(hot), up.xpub(cold), "the mirror's hot seat");
    assert_eq!(m.xpub(cold), up.xpub(hot), "the mirror's cold seat");
    assert_eq!(m.md1(), up.md1(), "the mirror's md1 is the md1");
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

fn run(u: &Up, sibling: Vec<String>) -> Output {
    let mut u = u.clone();
    u.sibling = sibling;
    u.run_in(DEV)
}

/// Refused as a card nothing tells from another wallet: exit 2 (errata E105), nothing
/// issued, not set aside, the r10 text.
#[track_caller]
fn undecided(o: &Output, flag: &str, name: &str, seats: &str, path: &str) {
    code(o, 2);
    lacks(o, "card:");
    lacks(o, "set aside");
    has(
        o,
        &format!(
            "`{flag}` {name} has the payload of the md1 being upgraded, but its `--sibling-keys` fill its seats {seats} at {path} unbound, so nothing tells it from another wallet with those keys in other seats: leave the card out, or {POINTER}"
        ),
    );
}

/// Set aside as the md1 card being upgraded, the card issued.
#[track_caller]
fn set_aside(o: &Output, flag: &str) {
    code(o, 0);
    lacks(o, "collides");
    let tail = if flag == "--sibling" {
        "not its own sibling (§7): set aside"
    } else {
        "not its own sibling nor a bundle entry (§7): set aside"
    };
    has(o, &format!(": it is the md1 card being upgraded, {tail}"));
}

#[test]
fn m13b_fold_r10_keyless_md1_unbound_refused() {
    // Review r10 I-1: the keyless md1 without fingerprints, given back with
    // its keys unbound at its shared path, is byte for byte the mirror
    // wallet's card whose cold seat holds the hot child. Hot seat @0 and
    // @1, `--sibling` and `--bundle-card`, its own keys or the mirror's, in
    // either order: refused, not set aside. Bound `@i=` to their own seats,
    // it is the md1: set aside.
    for hot in [0u8, 1] {
        let u = up(hot, false);
        let m = mirror(&u, hot);
        let name = format!("md1 {}", prefix(&u.descriptor()));
        for flag in FLAGS {
            for keys in [
                [u.record(0), u.record(1)],
                [u.record(1), u.record(0)],
                [m.record(0), m.record(1)],
            ] {
                let o = run(&u, given(flag, &m.md1(), &keys));
                undecided(&o, flag, &name, "@0 and @1", "m/48'/1'/7'/2'");
            }
            let bound = [format!("@0={}", u.record(0)), format!("@1={}", u.record(1))];
            set_aside(&run(&u, given(flag, &u.md1(), &bound)), flag);
        }
    }
}

#[test]
fn m13b_fold_r10_cold_seats_shared_unbound_refused() {
    // Review r10 I-1, the collision-only variant: a 2-of-3 with no hot seat,
    // every seat at one path, keyless and without fingerprints, given back
    // with its keys unbound: byte for byte another wallet's with two cold
    // seats swapped, so refused. Bound, it is the md1: set aside.
    let mut u = Up::new(MULTI);
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    u.md1_fps = false;
    let name = format!("md1 {}", prefix(&u.descriptor()));
    let (k0, k1, k2) = (u.record(0), u.record(1), u.record(2));
    for flag in FLAGS {
        for keys in [
            [k0.clone(), k1.clone(), k2.clone()],
            [k2.clone(), k0.clone(), k1.clone()],
        ] {
            let o = run(&u, given(flag, &u.md1(), &keys));
            undecided(&o, flag, &name, "@0, @1 and @2", "m/48'/1'/0'/2'");
        }
        let bound = [format!("@0={k0}"), format!("@1={k1}"), format!("@2={k2}")];
        set_aside(&run(&u, given(flag, &u.md1(), &bound)), flag);
    }
}

#[test]
fn m13b_fold_r10_partial_keys_same_payload_refused() {
    // Review r10 I-1: the same with a seat left without a key (seats @0 and
    // @1 at one path, given unbound; seat @2 at its own path, not given):
    // the card has the md1's payload, set aside before on its payload
    // alone; refused now, naming the undecided seats.
    let p: Vec<DerivationPath> = ["m/48'/1'/7'/2'", "m/48'/1'/7'/2'", "m/48'/1'/8'/2'"]
        .iter()
        .map(|s| s.parse().unwrap())
        .collect();
    let mut u = Up::new(MULTI);
    u.paths = Paths::Divergent(p);
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    u.md1_fps = false;
    let name = format!("md1 {}", prefix(&u.descriptor()));
    for flag in FLAGS {
        let o = run(&u, given(flag, &u.md1(), &[u.record(1), u.record(0)]));
        undecided(&o, flag, &name, "@0 and @1", "m/48'/1'/7'/2'");
    }
    // Seat @2's key alone, the only seat at its path: nothing undecided,
    // set aside on its payload.
    let o = run(&u, given("--sibling", &u.md1(), &[u.record(2)]));
    code(&o, 0);
    has(
        &o,
        ": it has the same payload as the md1 being upgraded and no key known for it differs, so it is not its own sibling (§7): set aside",
    );
}

#[test]
fn m13b_fold_r10_declared_fingerprints_set_aside() {
    // Review r10 I-1: an md1 that declares distinct fingerprints for the
    // seats its unbound keys fill is still set aside, at hot seat @0 and
    // @1, with both flags, its records carrying their fingerprints or
    // `00000000`: a mirror of it declares other fingerprints, another
    // payload (read by the collision test, review r9).
    for hot in [0u8, 1] {
        let u = up(hot, true);
        let zero = |i: u8| zero(&u, i);
        for flag in FLAGS {
            for keys in [
                [u.record(1), u.record(0)],
                [zero(0), zero(1)],
                [zero(1), zero(0)],
            ] {
                let o = run(&u, given(flag, &u.md1(), &keys));
                set_aside(&o, flag);
                lacks(&o, "nothing tells it from another wallet");
            }
        }
    }
}

/// `u`'s seat `i` record with `00000000` for its fingerprint.
fn zero(u: &Up, i: u8) -> String {
    let r = u.record(i);
    format!("[00000000{}", &r[r.find('/').unwrap()..])
}

#[test]
fn m13b_fold_r10_declared_fingerprints_partial_refused() {
    // Review r10 I-1: a 2-of-3 at one path whose Fingerprints TLV declares
    // seats @0 and @2 but not @1, given back with its keys unbound and
    // carrying `00000000`: the keys filled every seat, and a seat without a
    // declared fingerprint was among them, so refused; bound, it was the
    // md1: set aside. Re-pinned by JF8 Part E (spec PR 67 (10), ruled
    // "Refuse mixed md1"): `upgrade` refuses such an md1 at its admission,
    // naming seat @1, before any sibling is read, with the sibling flags or
    // without them; the sibling cases cannot arise.
    let mut u = Up::new(MULTI);
    u.paths = Paths::Shared;
    u.fp_over = [(1u8, None)].into_iter().collect();
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "the md1's Fingerprints TLV declares no fingerprint for seat @1: ",
    );
    let z: Vec<String> = (0..3).map(|i| zero(&u, i)).collect();
    for flag in FLAGS {
        let keys = [z[1].clone(), z[0].clone(), z[2].clone()];
        let o = run(&u, given(flag, &u.md1(), &keys));
        code(&o, 2);
        has(
            &o,
            "the md1's Fingerprints TLV declares no fingerprint for seat @1: ",
        );
        lacks(&o, "unbound, so nothing tells it from another wallet");
    }
}

#[test]
fn m13b_fold_r10_declared_fingerprints_equal_refused() {
    // Review r10 I-1: seats @0 and @1 at one path declaring the same
    // fingerprint (`00000000`) do not tell those seats apart: the md1 given
    // back with its keys unbound is refused as undecided, before any later
    // guardrail of the run reads it.
    let mut u = Up::new(MULTI);
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    u.owners[1] = SeedSpec::tag(0, "m13b-r10-other");
    u.fp_over = [(0u8, Some([0u8; 4])), (1, Some([0u8; 4]))]
        .into_iter()
        .collect();
    let z: Vec<String> = (0..3).map(|i| zero(&u, i)).collect();
    u.record_over.insert(0, z[0].clone());
    u.record_over.insert(1, z[1].clone());
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes): typed
    // letters at seats the md1 declares `00000000` for and does not key
    // need the consent before the sibling check is reached.
    u.extra
        .extend(["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"].map(str::to_owned));
    let name = format!("md1 {}", prefix(&u.descriptor()));
    for flag in FLAGS {
        let keys = [z[1].clone(), z[0].clone(), z[2].clone()];
        let o = run(&u, given(flag, &u.md1(), &keys));
        undecided(&o, flag, &name, "@0, @1 and @2", "m/48'/1'/0'/2'");
        lacks(&o, "--same-seed");
    }
}
