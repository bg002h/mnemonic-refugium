//! Spec PR 39 (§9 Q46, Q47) at the CLI: every text `mr` prints spells md1's
//! constants as rust-miniscript does (`t:`, `l:`, `u:`, `and_n`); a member
//! with an added lock is written in its cheapest form in `member`,
//! `address` and `export`; `create` and `upgrade` warn on a template
//! constant that stays bare; and `export` and `member --for-spend` join the
//! TLV hand-out refusal (spec §7 `--network`). Each test is one TRACE row.
//!
//! Every card is built from public test seeds (`m11_common`); no test prints
//! or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;
use std::str::FromStr;

use m11_common::*;
use m13a_common as c13;
use m13b_common as c13b;
use miniscript::bitcoin::Address;
use miniscript::{Descriptor, DescriptorPublicKey};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// The owner-heir template of the M15 rehearsal's card shape.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// A user template with the heir idiom `sln:older(144)`.
const SLN: &str = "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))";

fn text(o: &Output) -> String {
    format!("{}\n{}", out(o), err(o)).replace("\r\n", "\n")
}

/// `mr <verb> <card> --network <fx's> --height --time <TIP> <rest>`.
fn run(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `--seeds` with every owner's seed.
fn all_seeds(fx: &Fx) -> String {
    let specs: Vec<&SeedSpec> = fx.owners.iter().collect();
    seeds_arg(&specs)
}

/// The owner-heir card with the M15 rehearsal's added-wait row.
fn addwait_fx() -> Fx {
    Fx::new(OH).rows(&["add-wait:3 keep"])
}

/// §5a "No bare `0` or `1`" L6563 (Build impact (1)): `member --as policy`
/// writes md1's constants as rust-miniscript prints them: a user
/// template's `sln:older(144)` stays `sln:older(144)` at member (0, 0)
/// (not `s:or_i(0,n:older(144))`, which Coldcard refuses), and an added
/// lock is never written `and_v(v:older(3),1)`.
#[test]
fn pr39_member_as_policy_sugared() {
    let fx = Fx::new(SLN);
    let sd = all_seeds(&fx);
    let o = run(
        "member",
        &fx,
        &[
            "--epoch", "0", "--slot", "0", "--seeds", &sd, "--as", "policy",
        ],
    );
    code(&o, 0);
    has(&o, "sln:older(144)");
    lacks(&o, "or_i(0");
    let fx = addwait_fx();
    let sd = all_seeds(&fx);
    let o = run(
        "member",
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "1",
            "--seeds",
            &sd,
            "--as",
            "policy",
            "--lockup-slot",
        ],
    );
    code(&o, 0);
    has(&o, ",older(3),and_v(v:pkh(@1/<2;3>/*),after(1260000)))");
    lacks(&o, ",1)");
    lacks(&o, "tv:older(3)");
}

/// §7 `units` (Build impact (1), "refusals, notes"): unit texts are written
/// sugared.
#[test]
fn pr39_units_text_sugared() {
    let o = mr(&["units", SLN]);
    code(&o, 0);
    has(&o, "sln:older(144)");
    lacks(&o, "or_i(0");
}

/// The member descriptor `member --as descriptor` prints for the M15 card's
/// add-wait member (0, 1) at `pk(@0)` is its written form,
/// `andor(pk(@0),older(3),and_v(v:pkh(@1),after(D)))` (§5a vector, Build
/// impact (3)).
fn addwait_descriptor() -> String {
    let fx = addwait_fx();
    let sd = all_seeds(&fx);
    let o = run(
        "member",
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "1",
            "--seeds",
            &sd,
            "--as",
            "descriptor",
            "--lockup-slot",
        ],
    );
    code(&o, 0);
    // The member's script line is its written form too.
    has(
        &o,
        "script: wsh(andor(pk(@0),older(3),and_v(v:pkh(@1),after(1260000))))",
    );
    out(&o)
        .lines()
        .find_map(|l| l.strip_prefix("receive: "))
        .unwrap_or_else(|| panic!("no descriptor in {}", out(&o)))
        .to_owned()
}

/// §5a "Cheapest form of an added lock" L6418 (Build impact (3)): `member`
/// prints the written form.
#[test]
fn pr39_member_descriptor_written_form() {
    let d = addwait_descriptor();
    assert!(d.starts_with("wsh(andor(pk(["), "{d}");
    assert!(d.contains("),older(3),and_v(v:pkh(["), "{d}");
    assert!(!d.contains("tv:older"), "{d}");
}

/// §5a L6418 (Build impact (3)): `address` hands out the written form's
/// address: the address the printed member descriptor derives at index 0.
#[test]
fn pr39_address_written_form() {
    let d = addwait_descriptor();
    let fx = addwait_fx();
    let sd = all_seeds(&fx);
    let o = run(
        "address",
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "1",
            "--index",
            "0",
            "--seeds",
            &sd,
            "--lockup-slot",
        ],
    );
    code(&o, 0);
    let desc = Descriptor::<DescriptorPublicKey>::from_str(d.split('#').next().unwrap()).unwrap();
    let receive = desc.into_single_descriptors().unwrap().remove(0);
    let want: Address = receive
        .derive_at_index(0)
        .unwrap()
        .address(miniscript::bitcoin::Network::Testnet)
        .unwrap();
    has(&o, &want.to_string());
}

/// §5a L6418 (Build impact (3)): `export` prints the written form in its
/// watch-only descriptors.
#[test]
fn pr39_export_written_form() {
    let fx = addwait_fx();
    let p = m12_common::plates(&fx);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.extend(["--epochs", "0..0", "--no-child-discovery"]);
    let o = m12_common::export(&fx, &a);
    code(&o, 0);
    let t = out(&o);
    assert!(t.contains("),older(3),and_v(v:pkh(["), "{t}");
    assert!(!t.contains("tv:older(3)"), "{t}");
    assert!(!t.contains("and_v(v:older(3),1)"), "{t}");
}

/// The bare-constant warning (spec §5a L6574, *default* wording).
fn bare_warning(unit: usize) -> String {
    format!("template has a bare 0 or 1 at unit {unit}: Coldcard's parser refuses it")
}

/// A template whose `andor`'s Y is a bare `0` (spec §5a's example
/// `andor(X,0,Z)`), in the X of an `or_d`.
const BARE: &str = "wsh(or_d(pk(@0),andor(pk(@1),0,pk(@2))))";

/// §5a L6573: "A template constant anywhere else (such as `andor(X,0,Z)`)
/// still prints bare; `create` and `upgrade` then warn … 'template has a
/// bare 0 or 1 at <unit>: Coldcard's parser refuses it'".
#[test]
fn pr39_create_warns_bare_constant() {
    let o = c13::Cr::new(BARE).run();
    let units = mr(&["units", BARE]);
    let unit = out(&units)
        .lines()
        .find(|l| l.contains("`pk(@1),0`") || l.contains("`0`"))
        .and_then(|l| l.strip_prefix("unit "))
        .and_then(|l| l.split(' ').next())
        .map(|n| n.parse::<usize>().unwrap())
        .unwrap_or_else(|| panic!("no unit with the constant in {}", out(&units)));
    has(&o, &bare_warning(unit));
    // The template line itself keeps the bare 0, as the warning says.
    has(&o, "andor(pk(@1),0,pk(@2))");
}

/// §5a L6576: `create` does "not warn on `t:`, `l:`, `u:` or `and_n`".
#[test]
fn pr39_create_no_bare_warning_on_sugar() {
    for t in [
        SLN,
        "wsh(or_d(pk(@0),and_n(pk(@1),older(144))))",
        "wsh(or_d(pk(@0),u:pk(@1)))",
        "wsh(andor(pk(@0),tv:older(144),pk(@1)))",
    ] {
        let o = c13::Cr::new(t).run();
        assert!(
            !text(&o).contains("template has a bare 0 or 1"),
            "{t}: {}",
            text(&o)
        );
    }
}

/// §5a L6574: `upgrade` warns as `create` does (*default*: "`upgrade` added
/// as it reads templates too").
#[test]
fn pr39_upgrade_warns_bare_constant() {
    let o = c13b::Up::new(BARE).run_in("");
    has(&o, "template has a bare 0 or 1 at unit ");
    has(&o, "Coldcard's parser refuses it");
}

/// The refusal of a TLV read with no `--network` (spec §7 `--network`).
fn tlv_refusal(seats: &str) -> String {
    format!(
        "this card keys seats {seats} by xpub, and neither the card nor its xpubs record a network: rerun with the network its kit notes name (`--network main`, `--network signet`, `--network testnet` or `--network regtest`)"
    )
}

/// `<verb> <card>` with no `--network`, the tip given (not to `export`,
/// which takes `--epochs` instead).
fn no_network(verb: &str, fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), &[]);
    if verb != "export" {
        a.extend(tip_args());
    }
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// §7 `--network` vector (Q47): "the fully keyed signet card, `export` with
/// no `--network`, refused", exit 1, the hand-out refusal's text; with
/// `--network signet` it is exported.
#[test]
fn pr39_export_tlv_no_network_refused() {
    let fx = Fx::new(OH).fully_keyed().network(Network::Signet);
    let o = no_network("export", &fx, &["--epochs", "0..0", "--no-child-discovery"]);
    code(&o, 8);
    has(&o, &tlv_refusal("@0, @1"));
    let o = no_network(
        "export",
        &fx,
        &[
            "--network",
            "signet",
            "--epochs",
            "0..0",
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    assert!(!text(&o).contains("neither the card nor its xpubs record a network"));
}

/// §7 `--network` vector (r147 M-2, r148 M-1): "the fully keyed signet
/// card, `member --for-spend` … with no `--network`, … refused"; with
/// `--network signet` it is printed.
#[test]
fn pr39_member_for_spend_tlv_no_network_refused() {
    let fx = Fx::new(OH).fully_keyed().network(Network::Signet);
    let o = no_network(
        "member",
        &fx,
        &["--epoch", "0", "--slot", "0", "--for-spend"],
    );
    code(&o, 8);
    has(&o, &tlv_refusal("@0, @1"));
    let o = no_network(
        "member",
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--network",
            "signet",
        ],
    );
    code(&o, 0);
}

/// §7 `--network` vector (r149 N-1): "plain `member` with no `--network`,
/// … refused".
#[test]
fn pr39_member_tlv_no_network_refused() {
    let fx = Fx::new(OH).fully_keyed().network(Network::Signet);
    let o = no_network("member", &fx, &["--epoch", "0", "--slot", "0"]);
    code(&o, 8);
    has(&o, &tlv_refusal("@0, @1"));
}
