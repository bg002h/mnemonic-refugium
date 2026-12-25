//! M13b stage 2: `mr upgrade`'s seating (spec §4, §7 `upgrade`): the
//! witness of a keyless md1's funded seating (its three forms and their
//! chains), the heir's rule over the `@i=` bindings, a shared origin path,
//! a seat with no known fingerprint, and the sibling question (the md1
//! being upgraded is not its own sibling).
//!
//! Every key is a record or plate of a public test seed (see
//! `m13b_common`); no test prints or snapshots seed words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{lines, ok};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// The owner-heir md1 at a BIP 48 account per seat, with fingerprints.
fn oh() -> Up {
    Up::new(OH)
}

/// The first line starting with `prefix`, or panic.
fn at(o: &std::process::Output, prefix: &str) -> usize {
    lines(o)
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?}:\n{}", out(o)))
}

#[test]
fn m13b_upgrade_keyless_needs_witness() {
    // Spec §4: a keyless md1 needs a witness of the funded seating, and
    // `upgrade` prints the final `@i` → fingerprint / pubkey-prefix table
    // before issuing.
    let u = oh();
    let o = u.run();
    ok(&o);
    has(
        &o,
        "witness: `--witness-descriptor` shows member (0, 0) under the seating rule's bindings",
    );
    for i in 0..2u8 {
        let pk = u.xpub(i).public_key.serialize();
        let pk = bitcoin::hex::DisplayHex::to_lower_hex_string(&pk[..6]);
        has(
            &o,
            &format!(
                "  @{i}: letter {}, fingerprint {}, pubkey {pk}…, path m/{}:",
                u.letter(i),
                u.seed(i).master_fingerprint(),
                u.path(i)
            ),
        );
    }
    assert!(at(&o, "role table (@i, letter, fingerprint, pubkey") < at(&o, "card:"));
    // Without a witness: refused, and nothing is printed.
    let mut u = oh();
    u.witness = W::Off;
    let o = u.run();
    code(&o, 2);
    assert_eq!(out(&o), "");
}

#[test]
fn m13b_upgrade_witness_chain() {
    // `--funded-address` is on the receive chain unless `--change`.
    let mut u = oh();
    u.witness = W::Funded {
        index: 3,
        change: false,
    };
    ok(&u.run());
    u.witness = W::Funded {
        index: 3,
        change: true,
    };
    ok(&u.run());
    // A receive address given as the change chain's: no seating derives it.
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
    a.drain(k..k + 2);
    let receive = oh().address(3, false);
    a.extend(["--funded-address", &receive, "--index", "3", "--change"].map(str::to_owned));
    let o = mr(&a);
    code(&o, 1);
    has(
        &o,
        "the witness (`--funded-address` at index 3 of the change chain) is not member (0, 0) under the heir's seating rule: witnessed seating no seating of the given keys;",
    );
    // `--witness-descriptor` takes either chain of a split-chain pair, or
    // the `<0;1>` pair.
    for w in [
        W::Descriptor { change: false },
        W::Descriptor { change: true },
        W::Multipath,
    ] {
        let mut u = oh();
        u.witness = w.clone();
        ok(&u.run());
    }
}

#[test]
fn m13b_upgrade_witness_seating_refused() {
    // The witness shows the two keys the other way round: refused, the
    // witnessed seating beside the rule's.
    let mut u = oh();
    u.witness_perm = vec![1, 0];
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "the witness (`--witness-descriptor`) is not member (0, 0) under the heir's seating rule: witnessed seating @0=record 2 @1=record 1; the rule's seating @0=record 1 @1=record 2; `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
    );
    lacks(&o, "card:");
    // The same with a funded address.
    let mut u = oh();
    u.witness_perm = vec![1, 0];
    u.witness = W::Funded {
        index: 0,
        change: false,
    };
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "witnessed seating @0=record 2 @1=record 1; the rule's seating @0=record 1 @1=record 2",
    );
}

#[test]
fn m13b_upgrade_bindings_differ_refused() {
    // Both keys at one origin path and no fingerprints on the md1 or the
    // card (`--no-fingerprints`): the rule seats them in canonical order.
    // Of the two seatings (each with its own witness), the one that is not
    // the rule's is refused. In the default mode the card declares each
    // seat's fingerprint, the rule seats each plate by it, and both are
    // issued (review M13b r2 I-1).
    let base = || {
        let mut u = oh();
        u.paths = Paths::Shared;
        u.md1_fps = false;
        u
    };
    let straight = base();
    let mut swapped = base();
    swapped.record_over.insert(0, straight.record(1));
    swapped.record_over.insert(1, straight.record(0));
    swapped.witness_perm = vec![1, 0];
    // The letters are typed at one path (errata E-LTR-1).
    ok(&straight.accept_letters().run());
    ok(&swapped.accept_letters().run());
    let base = || {
        base().with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
    };
    let straight = base();
    let mut swapped = base();
    swapped.record_over.insert(0, straight.record(1));
    swapped.record_over.insert(1, straight.record(0));
    swapped.witness_perm = vec![1, 0];
    let (a, b) = (straight.run(), swapped.run());
    let (good, bad) = match (a.status.code(), b.status.code()) {
        // The rule's refusal is 2 (ruling 4, errata E105).
        (Some(0), Some(2)) => (a, b),
        (Some(2), Some(0)) => (b, a),
        _ => panic!("one seating is the rule's:\n{}\n{}", all(&a), all(&b)),
    };
    ok(&good);
    has(
        &bad,
        "the heir's seating rule seats record 2 at @0, not record 1: an heir would seat it wrong and scan scripts that never held funds",
    );
    lacks(&bad, "card:");
}

#[test]
fn m13b_upgrade_flag_witness_md1() {
    let mut u = oh();
    u.witness = W::Md1;
    let o = u.run();
    ok(&o);
    has(
        &o,
        "witness: `--witness-md1` shows member (0, 0) under the seating rule's bindings",
    );
    // A keyed md1 that keys only one seat is no witness.
    let mut part = oh();
    part.keyed = vec![0];
    let mut a = oh().args();
    a.extend(["--witness-md1".to_owned(), part.md1().join(" ")]);
    // (The default witness is dropped for the explicit one.)
    let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "`--witness-md1` (it must key every seat) is not a witness `upgrade` can read (not echoed)",
    );
    // Not an md1 string: refused by the parser, unechoed.
    let mut a = oh().args();
    a.drain(k..k + 2);
    a.extend(["--witness-md1".to_owned(), "zzzzqq".to_owned()]);
    let o = mr(&a);
    code(&o, 2);
    assert!(!all(&o).contains("zzzzqq"), "{}", all(&o));
    // One witness at a time.
    let mut u = oh();
    u.witness = W::Md1;
    let o = u.with(&["--witness-descriptor", "x"]).run();
    code(&o, 64);
}

#[test]
fn m13b_upgrade_flag_witness_descriptor() {
    let u = oh();
    let o = u.run();
    ok(&o);
    has(&o, "witness: `--witness-descriptor` shows member (0, 0)");
    // Not a descriptor: named by its flag, never quoted.
    let mut u = oh();
    u.witness = W::Off;
    let o = u.with(&["--witness-descriptor", "wsh(pk(zzzzqq))"]).run();
    code(&o, 2);
    has(
        &o,
        "`--witness-descriptor` is not a witness `upgrade` can read (not echoed): give the wallet's descriptor, a keyed md1 card of it, or a funded address with its index",
    );
    assert!(!all(&o).contains("zzzzqq"), "{}", all(&o));
}

#[test]
fn m13b_upgrade_flag_funded_address() {
    let mut u = oh();
    u.witness = W::Funded {
        index: 0,
        change: false,
    };
    let o = u.run();
    ok(&o);
    has(
        &o,
        "witness: `--funded-address` at index 0 of the receive chain shows member (0, 0)",
    );
    // Another network's address, or no address: named by the flag.
    let mut main = oh();
    main.network = Network::Testnet;
    let addr = main.address(0, false);
    let mainnet: String = {
        // The same script on mainnet.
        let a: bitcoin::Address<bitcoin::address::NetworkUnchecked> = addr.parse().unwrap();
        let a = a.assume_checked();
        bitcoin::Address::from_script(&a.script_pubkey(), bitcoin::Network::Bitcoin)
            .unwrap()
            .to_string()
    };
    // A mainnet address says its network (errata E51 "fix-list Minors and
    // Nits", journey J5 F15); neither is echoed.
    for (bad, why) in [
        (
            mainnet.as_str(),
            "an address of main, not of testnet: check `--network`",
        ),
        ("zzzzqq", "not an address of testnet"),
    ] {
        let mut u = oh();
        u.witness = W::Off;
        let o = u.with(&["--funded-address", bad, "--index", "0"]).run();
        code(&o, if bad == mainnet { 8 } else { 2 });
        has(
            &o,
            &format!("`--funded-address` ({why}) is not a witness `upgrade` can read (not echoed)"),
        );
        assert!(!all(&o).contains(bad), "{}", all(&o));
    }
    // `--funded-address` needs `--index`.
    let mut u = oh();
    u.witness = W::Off;
    let o = u.with(&["--funded-address", &addr]).run();
    code(&o, 64);
}

#[test]
fn m13b_upgrade_flag_index() {
    let mut u = oh();
    u.witness = W::Funded {
        index: 7,
        change: false,
    };
    ok(&u.run());
    // The address at 7 given as index 6: refused, naming the index.
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
    a.drain(k..k + 2);
    let addr = oh().address(7, false);
    a.extend(["--funded-address", &addr, "--index", "6"].map(str::to_owned));
    let o = mr(&a);
    code(&o, 1);
    has(
        &o,
        "the witness (`--funded-address` at index 6 of the receive chain) is not member (0, 0)",
    );
    // `--index` alone: a usage error.
    let o = oh().with(&["--index", "6"]).run();
    code(&o, 64);
}

#[test]
fn m13b_upgrade_flag_change() {
    let mut u = oh();
    u.witness = W::Funded {
        index: 2,
        change: true,
    };
    let o = u.run();
    ok(&o);
    has(
        &o,
        "`--funded-address` at index 2 of the change chain shows",
    );
    // `--change` alone: a usage error.
    let o = oh().with(&["--change"]).run();
    code(&o, 64);
}

#[test]
fn m13b_upgrade_flag_keys() {
    // `--keys @i=`, in the md1 card's own numbering.
    ok(&oh().run());
    // An unbound key.
    let u = oh();
    let mut a = u.args();
    let k = a.iter().position(|x| x == "--keys").unwrap();
    a[k + 1] = u.record(0);
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "record 1: upgrade takes every key as `@i=KEY`, in the md1 card's numbering",
    );
    // A seat the md1 does not have.
    let mut a = u.args();
    a[k + 1] = format!("@5={}", u.record(0));
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "`--keys @5=`: the md1 card has no placeholder `@5` (its seats are @0 … @1)",
    );
    // A seat left without a key.
    let mut u = oh();
    u.no_key = vec![1];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        // Re-pinned by JF8 Part E (spec PR 67 (13), review r257 M-4).
        "@1 has no key: the md1 card carries no xpub for it, so give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/48'/1'/1'/2'; `mr` never generates a seed",
    );
    // A key at another path than the md1's.
    let mut u = oh();
    let other = oh();
    let r = record_of_at(&other, 0, 1);
    u.record_over.insert(0, r);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "`@0=record 1`: its key does not satisfy seat @0 (its path is m/48'/1'/1'/2', the seat's m/48'/1'/0'/2')",
    );
}

/// Seat `i`'s owner's record at seat `j`'s path.
fn record_of_at(u: &Up, i: u8, j: u8) -> String {
    m13a_common::record_of(&u.seed(i), &u.path(j).to_string(), u.network)
}

#[test]
fn m13b_upgrade_shared_origin_warn() {
    // Two seats at one origin path: `upgrade` seats by the full rule (the
    // md1's fingerprints tell the keys apart), and, the card declaring the
    // seats different fingerprints, prints no shared-path warning (spec PR
    // 50 item (11), journeys r6 J5 N4; it warned before).
    let mut u = oh();
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    let o = u.run();
    ok(&o);
    lacks(
        &o,
        "@0 and @1 share the origin path m/48'/1'/0'/2': mk1 plates cannot be told apart by path, so seating needs fingerprints or seeds (spec §4)",
    );
    assert!(!all(&o).contains("share the origin path"), "{}", all(&o));
}

#[test]
fn m13b_upgrade_vec_unknown_fp() {
    // Spec §5c (r21 I4) vector: a keyless md1 with no Fingerprints TLV,
    // its co-signer's plate carrying no origin fingerprint and no seed or
    // record for that seat: refused. The same with that seat's record:
    // issued with a full TLV.
    let mut u = oh();
    u.md1_fps = false;
    let plate = u.plate(1, false);
    u.record_over.insert(1, plate);
    let o = u.run();
    code(&o, 8);
    has(
        &o,
        "seat 1: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`",
    );
    let mut u = oh();
    u.md1_fps = false;
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    let fps = c.descriptor().tlv.fingerprints.clone().expect("the TLV");
    assert_eq!(
        fps,
        (0..2u8)
            .map(|i| (i, u.seed(i).master_fingerprint().to_bytes()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn m13b_upgrade_not_own_sibling() {
    // The md1 being upgraded, given as `--sibling`, is set aside: no
    // collision, no order of a move from it. It is keyless and no key is
    // given for it, so the note names it by its payload (review M13b r3
    // n-2).
    let mut u = oh();
    u.sibling = vec!["--sibling".into(), u.md1().join(" ")];
    let o = u.run();
    ok(&o);
    let name = line_with(&o, "the same payload as the md1 being upgraded");
    assert!(
        name.starts_with("`--sibling` md1 ")
            && name.ends_with(
                ": it has the same payload as the md1 being upgraded and no key known for it differs, so it is not its own sibling (§7): set aside"
            ),
        "{name}"
    );
    lacks(&o, "the order of a move from md1");
    lacks(&o, "collides");
}

/// The first stdout line containing `needle`.
fn line_with(o: &std::process::Output, needle: &str) -> String {
    lines(o)
        .into_iter()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?}:\n{}", out(o)))
}

#[test]
fn m13b_upgrade_flag_sibling() {
    // Another wallet's md1 at the same origin paths (other seeds): issued,
    // with the order of a move from it.
    let mut other = oh();
    other.owners = (0..2).map(|i| SeedSpec::tag(i, "m13b-sib")).collect();
    let mut u = oh();
    u.sibling = vec!["--sibling".into(), other.md1().join(" ")];
    let o = u.run();
    ok(&o);
    has(&o, "the order of a move from md1 ");
    // A card of the same keys at the same paths: one key on two cards,
    // refused; `upgrade` keeps the md1's keys, so no round moves it.
    let mut same = Up::new("wsh(multi(1,@0,@1))");
    same.owners = oh().owners;
    let mut u = oh();
    u.sibling = vec!["--sibling".into(), same.md1().join(" ")];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "(the same master fingerprint at the same origin path): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)",
    );
    lacks(&o, "--round");
}

#[test]
fn m13b_upgrade_flag_no_other_cards_on_these_paths() {
    ok(&oh().run());
    let mut u = oh();
    u.sibling = Vec::new();
    let o = u.run();
    code(&o, 64);
    has(
        &o,
        "the sibling question is mandatory: pass every existing mr1 or md1 card of yours on these origin paths with --sibling CARD, or attest there is none with --no-other-cards-on-these-paths",
    );
}
