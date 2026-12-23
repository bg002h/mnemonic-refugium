//! Spec PR 35 (owner, 2026-10-05: the purpose number 270028 on the card) at
//! the CLI: `create` and `upgrade` mint mainnet cards (the mainnet gate,
//! `MainnetUntilPr`, is retired), a card read with no `--network` is a
//! mainnet read (`NetworkNotGiven` is retired), and a hand-out from a
//! path-convention card that fills a seat from its Pubkeys TLV needs
//! `--network` given (spec §7 `--network`, its four vectors); `upgrade`
//! checks the convention written out at 270028', and keeps an md1 at
//! another purpose (BIP 84's `m/84'/0'/0'`, the build's old 499') with its
//! explicit paths.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use std::process::Output;

/// The refusal of a TLV hand-out with no `--network` (spec §7 `--network`).
fn tlv_refusal(seats: &str) -> String {
    format!(
        "this card keys seats {seats} by xpub, and neither the card nor its xpubs record a network: rerun with the network its kit notes name (`--network main`, `--network signet`, `--network testnet` or `--network regtest`)"
    )
}

fn text(o: &Output) -> String {
    format!("{}\n{}", out(o), err(o)).replace("\r\n", "\n")
}

/// `address` (or `member`) at (0, 0) with `rest`, the tip given.
fn handout(verb: &str, card: &[String], rest: &[&str]) -> Output {
    let mut a = vec![
        "--epoch",
        "0",
        "--slot",
        "0",
        "--height",
        "1000000",
        "--time",
        "1900000000",
    ];
    if verb == "address" {
        a.extend(["--index", "0"]);
    }
    a.extend_from_slice(rest);
    mr(&args(verb, card, &a))
}

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// Spec §7 `--network` vector: a fully keyed signet card on the
/// convention, `address` with no `--network`: refused, exit 1, before any
/// seat is filled; `member` without `--for-spend` too.
#[test]
fn pr35_tlv_handout_vec_fully_keyed_refused() {
    let fx = Fx::new(OH).fully_keyed().network(Network::Signet);
    for verb in ["address", "member"] {
        let o = handout(verb, &fx.strings(), &[]);
        code(&o, 8);
        has(&o, &tlv_refusal("@0, @1"));
    }
}

/// Spec §7 `--network` vector: a signet convention card with one seat keyed
/// by its TLV and one filled from a seed, `address` with no `--network`:
/// refused, naming the keyed seat.
#[test]
fn pr35_tlv_handout_vec_partly_keyed_refused() {
    let fx = Fx::new(OH).keyed(&[0]).network(Network::Signet);
    let seeds = seeds_arg(&[&fx.owners[1]]);
    let o = handout("address", &fx.strings(), &["--seeds", &seeds]);
    code(&o, 8);
    has(&o, &tlv_refusal("@0"));
}

/// Spec §7 `--network` vector: the fully keyed card with `--network signet`
/// is handed out, `member --for-spend` too (spec PR 39, r148 M-1: with no
/// `--network` it is refused, `pr39_member_for_spend_tlv_no_network_refused`).
#[test]
fn pr35_tlv_handout_vec_fully_keyed_signet_handed_out() {
    let fx = Fx::new(OH).fully_keyed().network(Network::Signet);
    let o = handout("address", &fx.strings(), &["--network", "signet"]);
    code(&o, 0);
    has(&o, "tb1");
    let o = handout("member", &fx.strings(), &["--network", "signet"]);
    code(&o, 0);
    let o = handout(
        "member",
        &fx.strings(),
        &["--for-spend", "--network", "signet"],
    );
    code(&o, 0);
    assert!(!text(&o).contains("neither the card nor its xpubs record a network"));
}

/// Spec §7 `--network` vector: the r24 M1 testnet card (the shared-letter
/// BIP 48 card A, C1, C2 at `m/48'/1'/0'/2'`, explicit paths, its `@0` and
/// `@1` keyed by the md1's Pubkeys TLV), `address` with no `--network`:
/// warned (its coin type) and handed out on mainnet.
#[test]
fn pr35_tlv_handout_vec_explicit_paths_warned() {
    let mut fx = Fx::new("wsh(multi(2,@0,@1,@2))").keyed(&[0, 1]);
    fx.owners = vec![
        SeedSpec::tag(0, c13b::TAG),
        SeedSpec::tag(2, "m13b-c1"),
        SeedSpec::tag(2, "m13b-c2"),
    ];
    fx.shared_path = true;
    let seeds = seeds_arg(&[&fx.owners[1], &fx.owners[2]]);
    let o = handout(
        "address",
        &fx.strings(),
        &["--seeds", &seeds, "--accept-tip"],
    );
    code(&o, 0);
    assert!(!text(&o).contains("neither the card nor its xpubs record a network"));
    has(&o, "coin type 1'");
    has(&o, "bc1");
}

/// Spec §7 `--network` (spec PR 35): a card read with no `--network` is a
/// mainnet read, never refused for it; the old refusal's text is gone.
#[test]
fn pr35_read_no_network_is_mainnet() {
    let fx = Fx::new(OH).network(Network::Main);
    let o = mr(&args("decode", &fx.strings(), &[]));
    code(&o, 0);
    assert!(!text(&o).contains("no --network given"));
    let fx = Fx::new(OH).network(Network::Signet);
    let o = mr(&args("decode", &fx.strings(), &[]));
    code(&o, 0);
    assert!(!text(&o).contains("no --network given"));
}

/// Spec §7 `--network` (spec PR 35): `create` mints a mainnet card, its
/// keys at `m/270028'/0'/<k>'`; a run with no `--network` is a mainnet run.
#[test]
fn pr35_create_mainnet_mints() {
    let mut cr = c13::Cr::new(OH);
    cr.network = Network::Main;
    let cr = cr.with(&["--delta-blocks", "52560", "--accept-tip"]);
    let o = cr.run();
    code(&o, 0);
    let card = c13::minted(&o, Network::Main);
    let paths: Vec<String> = mr_codec::card::resolved_paths(card.descriptor())
        .expect("paths")
        .iter()
        .map(mr_codec::card::path_text)
        .collect();
    assert_eq!(paths, ["m/270028'/0'/0'", "m/270028'/0'/1'"]);
    assert!(!text(&o).contains("no mainnet card"));
    // With `--network` left out: the same mainnet card.
    let mut a = cr.args();
    let at = a.iter().position(|x| x == "--network").expect("network");
    a.drain(at..at + 2);
    let o2 = mr(&a);
    code(&o2, 0);
    assert_eq!(c13::card_strings(&o2), c13::card_strings(&o));
}

/// Spec §7 `create` (spec PR 35 build impact (4)): the keys' example paths
/// in `create`'s texts are at 270028'.
#[test]
fn pr35_create_key_paths_270028() {
    let mut cr = c13::Cr::new(OH);
    cr.network = Network::Signet;
    let cr = cr.with(&["--delta-blocks", "52560"]);
    let mut a = cr.args();
    let at = a.iter().position(|x| x == "--keys").expect("keys");
    a.drain(at..at + 3);
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "typed @0 at m/270028'/1'/0', typed @1 at m/270028'/1'/1'",
    );
}

/// Spec §3 vector: `upgrade` of a one-key md1 at `m/84'/0'/0'` on mainnet
/// keeps its path, with the path-convention flag clear.
#[test]
fn pr35_upgrade_bip84_keeps_path() {
    let mut up = c13b::Up::new("wpkh(@0)");
    up.network = Network::Main;
    up.paths = c13b::Paths::SharedAt("m/84'/0'/0'".parse().expect("path"));
    let up = up.with(&["--accept-tip"]);
    let o = up.run();
    code(&o, 0);
    let card = c13b::minted_card(&o, Network::Main);
    assert!(!card.header.path_convention);
    assert_eq!(card.header.purpose_number(), None);
    let paths: Vec<String> = mr_codec::card::resolved_paths(card.descriptor())
        .expect("paths")
        .iter()
        .map(mr_codec::card::path_text)
        .collect();
    assert_eq!(paths, ["m/84'/0'/0'"]);
}

/// Spec §3 "Cards without the convention" (spec PR 35): `upgrade` of an md1
/// whose paths are the convention written out at 270028' writes the flag
/// and the purpose number; an md1 at the build's old 499' keeps its
/// explicit paths, flag clear.
#[test]
fn pr35_upgrade_convention_written_out_270028() {
    let mut up = c13b::Up::new("wsh(multi(2,@0,@1,@2))");
    up.paths = c13b::Paths::Convention(Default::default());
    let o = up.run();
    code(&o, 0);
    let card = c13b::minted_card(&o, Network::Testnet);
    assert!(card.header.path_convention);
    assert_eq!(card.header.purpose_number(), Some(270_028));
    has(
        &o,
        "P differs from the md1 card's payload bits: the path convention's flag, purpose number and rounds replace its origin paths (§3)",
    );

    let mut old = c13b::Up::new("wsh(multi(2,@0,@1,@2))");
    old.paths = c13b::Paths::Divergent(
        (0..3)
            .map(|i| format!("m/499'/1'/{i}'").parse().expect("path"))
            .collect(),
    );
    let o = old.run();
    code(&o, 0);
    let card = c13b::minted_card(&o, Network::Testnet);
    assert!(!card.header.path_convention);
    let paths: Vec<String> = mr_codec::card::resolved_paths(card.descriptor())
        .expect("paths")
        .iter()
        .map(mr_codec::card::path_text)
        .collect();
    assert_eq!(paths, ["m/499'/1'/0'", "m/499'/1'/1'", "m/499'/1'/2'"]);
}

/// Spec §7 `upgrade` (spec PR 35): `upgrade` mints a mainnet card.
#[test]
fn pr35_upgrade_mainnet_mints() {
    let mut up = c13b::Up::new("wsh(multi(2,@0,@1,@2))");
    up.network = Network::Main;
    up.paths = c13b::Paths::Convention(Default::default());
    let o = up.with(&["--accept-tip"]).run();
    code(&o, 0);
    let card = c13b::minted_card(&o, Network::Main);
    assert_eq!(card.header.purpose_number(), Some(270_028));
    assert!(!text(&o).contains("no mainnet card"));
}
