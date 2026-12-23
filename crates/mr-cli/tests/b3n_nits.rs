//! Build 3 leftover Nits (phase B3N): a stray pre-release (purpose 499')
//! plate or record when every seat is already filled by a seed (review
//! `whole-diff-mr-JF5-minors-r1.md` N4; errata E55 review r1 fold, "N4 (not
//! done)"). Each test is one TRACE row; the function name is the row's name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::Network;

/// A plate of seat `i`'s owner at `path`, on the card's stub.
fn plate_at_path(fx: &Fx, i: u8, path: &str) -> String {
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(vec![fx.stub()], Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// Seat `i`'s owner's device record at `path`.
fn record_at(fx: &Fx, i: u8, path: &str) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let p: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&p, fx.network).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

/// `mr <verb> <card>` on testnet with the tip, epoch, slot (and index) the
/// read verbs take, then `tail`.
fn run(verb: &str, card: &[String], tail: &[&str]) -> std::process::Output {
    let mut v = vec!["--network".to_owned(), "testnet".to_owned()];
    if verb != "verify" {
        v.extend(tip_args());
    }
    if verb == "member" || verb == "address" {
        v.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
    }
    if verb == "address" {
        v.extend(["--index", "0"].map(str::to_owned));
    }
    v.extend(tail.iter().map(|s| (*s).to_owned()));
    let r: Vec<&str> = v.iter().map(String::as_str).collect();
    mr(&args(verb, card, &r))
}

#[test]
fn b3n_n4_stray_pre_release_plate_with_every_seat_seeded() {
    // JF5 review r1 N4: a 499' plate when every seat is filled by a seed got
    // only "plate at m/499'/1'/0': no seat of this card", where a seat it
    // could fill got the pre-release, re-mint note.
    let fx = Fx::new(OH);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let old = plate_at_path(&fx, 0, "m/499'/1'/0'");
    let sd = seeds(&fx, &[0, 1]);
    let want = format!(
        "plate at m/499'/1'/0': no seat of this card: its path is a pre-release build's (purpose 499'), and this release's path for seat @0 is m/{p}'/1'/0': to keep a plate for seat @0, re-mint it with the `mk encode` line `mr create` prints for that seat"
    );
    for verb in ["verify", "member", "address", "export"] {
        let o = run(verb, &fx.strings(), &["--seeds", &sd, "--keys", &old]);
        code(&o, 0);
        has(&o, &want);
    }
}

#[test]
fn b3n_n4_stray_pre_release_record_with_every_seat_seeded() {
    // JF5 review r1 N4, the record half: a 499' record beside every seat's
    // seed is named a pre-release one, with the path to export it at.
    let fx = Fx::new(OH);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let rec = record_at(&fx, 1, "m/499'/1'/1'");
    let sd = seeds(&fx, &[0, 1]);
    let want = format!(
        "record at m/499'/1'/1': no seat of this card: its path is a pre-release build's (purpose 499'), and this release's path for seat @1 is m/{p}'/1'/1': to keep a record for seat @1, export the key again at that path"
    );
    // `export` refuses a record as a key, naming it a pre-release one
    // (journeys r7 R7-12), so it is not run here.
    for verb in ["verify", "member", "address"] {
        let o = run(verb, &fx.strings(), &["--seeds", &sd, "--keys", &rec]);
        code(&o, 0);
        has(&o, &want);
    }
}

#[test]
fn b3n_n4_stray_pre_release_plate_at_no_seat_path() {
    // JF5 review r1 N4: a 499' plate whose path, past the purpose, is no
    // seat's is still named a pre-release one, with no seat to name.
    let fx = Fx::new(OH);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let old = plate_at_path(&fx, 0, "m/499'/1'/7'");
    let sd = seeds(&fx, &[0, 1]);
    let want = format!(
        "plate at m/499'/1'/7': no seat of this card: its path is a pre-release build's (purpose 499'), and this release's paths begin {p}'"
    );
    let o = run("verify", &fx.strings(), &["--seeds", &sd, "--keys", &old]);
    code(&o, 0);
    has(&o, &want);
    lacks(&o, "to keep a plate for seat");
}

#[test]
fn b3n_m1_pre_release_plate_on_a_card_at_another_purpose_has_no_tail() {
    // B3N review r1 M-1: on a card whose seats are not on this release's
    // paths (an `upgrade`-issued card's shared `m/48'/1'/0'/2'`), a 499'
    // plate is "no seat of this card" and nothing more: this release's
    // paths (270028') are no seat's here.
    let mut fx = Fx::new(OH);
    fx.shared_path = true;
    let old = plate_at_path(&fx, 0, "m/499'/1'/0'");
    let sd = seeds(&fx, &[0, 1]);
    let o = run("verify", &fx.strings(), &["--seeds", &sd, "--keys", &old]);
    has(&o, "plate at m/499'/1'/0': no seat of this card");
    lacks(&o, "pre-release build's");
    lacks(&o, "this release's path");
}

#[test]
fn b3n_m2_pre_release_plate_for_a_missing_seat_drops_the_set_aside_line() {
    // B3N review r1 M-2: a 499' plate for a seat that is missing is named by
    // the missing seat's own pre-release note, so the set-aside line, with
    // its pre-release tail, is dropped in `member`, `address`,
    // `member --for-spend` and `export` (journey J7 N-1).
    let fx = Fx::new(OH);
    let old = plate_at_path(&fx, 1, "m/499'/1'/1'");
    let sd = seeds(&fx, &[0]);
    let note = "plate 1 is a plate of a pre-release build (purpose 499')";
    let line = "plate at m/499'/1'/1': no seat of this card";
    for (verb, extra) in [
        ("member", &[][..]),
        ("address", &[][..]),
        ("member", &["--for-spend"][..]),
        ("export", &[][..]),
    ] {
        let mut tail = vec!["--seeds", &sd, "--keys", &old];
        tail.extend(extra);
        let o = run(verb, &fx.strings(), &tail);
        has(&o, note);
        lacks(&o, line);
    }
}
