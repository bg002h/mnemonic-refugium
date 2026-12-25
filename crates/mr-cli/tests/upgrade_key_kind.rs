//! `upgrade` refuses a key of the other network's kind, as `create` does
//! (errata E116). Published or synthetic test seeds only; the mainnet run
//! moves no coins and keeps nothing. Each test is one TRACE row (its name is
//! the row's).

use std::process::Output;

use mr_codec::Network;

use crate::m13b_common::{self, Up};

/// An owner with an heir on a height lock.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// The remedy names the `--network` to rerun with first: `upgrade` works on
/// a wallet that exists, and its default is mainnet.
const TO_TEST: &str = ", but `--network` is testnet: if this wallet is on mainnet, first check that every key and descriptor is for that network. If any is for another network, export it again on the correct network at the same paths. Then rerun with `--network main` and a mainnet tip in `--height` and `--time`. Only if the wallet is on testnet: export each key named again with its signer set to a test network (a tpub, at the same path), then rerun";
const TO_MAIN: &str = ", but `--network` is main: if this wallet is on signet, testnet or regtest, first check that every key and descriptor is for that network. If any is for another network, export it again on the correct network at the same paths. Then rerun with `--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`. Only if the wallet is on mainnet: export each key named again with its signer set to mainnet (an xpub, at the same path), then rerun";

/// The remedy `to` when a key of `--witness-descriptor` is named.
fn witnessed(to: &str, network: &str) -> String {
    to.replace(
        ", then rerun",
        &format!(", and give this wallet's descriptor for {network}, then rerun"),
    )
}

/// `record` (`[fp/path]xpub`) with its key at the other version: the same
/// key.
fn other_kind(record: &str) -> String {
    let (origin, key) = record.split_once(']').expect("record");
    let mut x: bitcoin::bip32::Xpub = key.parse().expect("xpub");
    x.network = match x.network {
        bitcoin::NetworkKind::Main => bitcoin::NetworkKind::Test,
        bitcoin::NetworkKind::Test => bitcoin::NetworkKind::Main,
    };
    format!("{origin}]{x}")
}

/// `up` with the records of `seats` at the other version.
fn turned(up: &Up, seats: &[u8]) -> Up {
    let mut u = up.clone();
    for &i in seats {
        let r = other_kind(&up.record(i));
        u.record_over.insert(i, r);
    }
    u
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).expect("utf-8")
}

fn minted(o: &Output) {
    assert_eq!(o.status.code(), Some(0), "{}", err(o));
    assert!(!m13b_common::card_of(o).is_empty());
    assert!(!err(o).contains("xpub is for"), "{}", err(o));
}

/// Exit 8, `want` the last line of stderr, and [`echo_only`].
fn refused(o: &Output, want: &str) {
    assert_eq!(o.status.code(), Some(8), "{}", err(o));
    assert_eq!(err(o).trim_end().lines().last().unwrap_or(""), want);
    echo_only(o);
}

/// Stdout holds the two lines every `upgrade` echoes before it reads its
/// keys, the template and the tip, and nothing of a card or a kit.
pub(crate) fn echo_only(o: &Output) {
    let s = String::from_utf8(o.stdout.clone()).expect("utf-8");
    let l: Vec<&str> = s.lines().collect();
    assert_eq!(l.len(), 2, "{s}");
    assert!(
        l[0].starts_with("md1 card, in the stored numbering: "),
        "{s}"
    );
    assert!(l[1].starts_with("tip = "), "{s}");
}

/// The descriptor `d` with its key number `n` (from 1, as written) at the
/// other version.
pub(crate) fn witness_turned(d: &str, n: usize) -> String {
    let key = d
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.starts_with("tpub") || t.starts_with("xpub"))
        .nth(n - 1)
        .expect("the key");
    let turned = other_kind(&format!("[]{key}"));
    d.replace(key, turned.trim_start_matches("[]"))
}

/// TRACE `upkk_keys_other_kind_refused`.
#[test]
fn upkk_keys_other_kind_refused() {
    let up = Up::new(OH);
    minted(&up.run());
    refused(
        &turned(&up, &[1]).run(),
        &format!("mr: seat @1: record 2's xpub is for mainnet{TO_TEST}"),
    );
    refused(
        &turned(&up, &[0, 1]).run(),
        &format!(
            "mr: seat @0: record 1's xpub is for mainnet; seat @1: record 2's xpub is for mainnet{TO_TEST}"
        ),
    );
}

/// TRACE `upkk_tpub_on_main_refused`: the funds case, test keys on a mainnet
/// run. The md1 stands at a mainnet path.
#[test]
fn upkk_tpub_on_main_refused() {
    let mut up = Up::new(OH);
    up.network = Network::Main;
    up.paths = m13b_common::Paths::Divergent(
        ["m/48'/0'/0'/2'", "m/48'/0'/1'/2'"]
            .iter()
            .map(|p| p.parse().expect("path"))
            .collect(),
    );
    up.tip = (900_000, 1_760_000_000);
    minted(&up.run());
    refused(
        &turned(&up, &[0, 1]).run(),
        &format!(
            "mr: seat @0: record 1's xpub is for signet, testnet and regtest; seat @1: record 2's xpub is for signet, testnet and regtest{TO_MAIN}"
        ),
    );
}

/// TRACE `upkk_plate_other_kind_refused`: an mk1 plate is named as a plate.
#[test]
fn upkk_plate_other_kind_refused() {
    let up = Up::new(OH);
    let plate = |other: bool| {
        let mut x = up.xpub(1);
        if other {
            x.network = bitcoin::NetworkKind::Main;
        }
        let stub = mr_codec::plates::card_stub(&up.descriptor()).expect("stub");
        let fp = Some(up.seed(1).master_fingerprint());
        let kc = mk_codec::KeyCard::new(vec![stub], fp, up.path(1), x);
        mk_codec::encode(&kc).expect("mk1").join(" ")
    };
    let mut u = up.clone();
    u.record_over.insert(1, plate(false));
    minted(&u.run());
    u.record_over.insert(1, plate(true));
    refused(
        &u.run(),
        &format!("mr: seat @1: plate 2's xpub is for mainnet{TO_TEST}"),
    );
}

/// TRACE `upkk_keyed_seat`: a seat the md1 keys carries no version of its
/// own, so it is never refused; a key given for it as well is checked.
#[test]
fn upkk_keyed_seat() {
    let mut up = Up::new(OH).fully_keyed();
    minted(&up.run());
    up.keys_for_keyed = vec![1];
    minted(&up.run());
    refused(
        &turned(&up, &[1]).run(),
        &format!("mr: seat @1: record 1's xpub is for mainnet{TO_TEST}"),
    );
}

/// TRACE `upkk_witness_descriptor_other_kind_refused`: the witness compares
/// keys without their version, so a test wallet's descriptor would vouch for
/// the card; each key is named by its place in the text given.
#[test]
fn upkk_witness_descriptor_other_kind_refused() {
    let up = Up::new(OH);
    let with = |keys: &[usize]| {
        let d = keys
            .iter()
            .fold(up.wallet_multipath(), |d, &n| witness_turned(&d, n));
        let mut u = up.clone();
        u.witness = m13b_common::W::Raw(vec!["--witness-descriptor".into(), d]);
        u.run()
    };
    minted(&with(&[]));
    let tail = witnessed(TO_TEST, "testnet");
    refused(
        &with(&[2]),
        &format!("mr: the --witness-descriptor's key 2's xpub is for mainnet{tail}"),
    );
    refused(
        &with(&[1, 2]),
        &format!(
            "mr: the --witness-descriptor's key 1's xpub is for mainnet; the --witness-descriptor's key 2's xpub is for mainnet{tail}"
        ),
    );
}

/// TRACE `upkk_no_network_flag_names_the_rerun`: a signet wallet's tpub keys
/// and tpub descriptor with `--network` left out (mainnet) are refused in one
/// text whose first remedy, `--network signet`, runs.
#[test]
fn upkk_no_network_flag_names_the_rerun() {
    let mut up = Up::new(OH);
    up.network = Network::Signet;
    up.tip = (900_000, 1_760_000_000); // a tip both networks take
    up.witness = m13b_common::W::Multipath;
    let a = up.args();
    let at = a.iter().position(|s| s == "--network").expect("--network");
    minted(&crate::m11_common::mr(&a));
    let mut bare = a.clone();
    bare.drain(at..at + 2);
    refused(
        &crate::m11_common::mr(&bare),
        &format!(
            "mr: seat @0: record 1's xpub is for signet, testnet and regtest; seat @1: record 2's xpub is for signet, testnet and regtest; the --witness-descriptor's key 1's xpub is for signet, testnet and regtest; the --witness-descriptor's key 2's xpub is for signet, testnet and regtest{}",
            witnessed(TO_MAIN, "main")
        ),
    );
}

/// TRACE `upkk_binding_before_kind`: a key that is not the seat's keeps the
/// binding check's refusal.
#[test]
fn upkk_binding_before_kind() {
    let up = Up::new(OH);
    let mut u = up.clone();
    u.record_over.insert(1, other_kind(&up.record(0)));
    let o = u.run();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(!err(&o).contains("xpub is for"), "{}", err(&o));
}
