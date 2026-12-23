//! FIX_xr_codec_refusals item C: the TLV hand-out refusal (spec §7
//! `--network`, "a seat from the Pubkeys TLV … on a card with the
//! path-convention flag") reads every shape's Pubkeys TLV, not shape 0's
//! alone. Signet test seeds `SeedSpec::tag(0..3, "owner")`.
use crate::m11_common::*;
use md_codec::Descriptor;
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, ShapeHeader, SlotTable};
use mr_codec::rows::Preset;
use mr_codec::{Network, card, chunked};

const N: Network = Network::Signet;
const J1: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
const WAIT: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";

fn units(d: &Descriptor) -> u8 {
    mr_codec::walk::unit_walk(d).unwrap().units.len() as u8
}

/// Signet convention card of two shapes: shape 0 on @0,@1 (no Pubkeys TLV),
/// shape 1 on @0,@2 with card seat @2 keyed by shape 1's Pubkeys TLV.
fn card_and_seeds() -> (Vec<String>, Vec<SeedSpec>) {
    let h = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(|| {
            let specs: Vec<SeedSpec> = (0u8..3).map(|l| SeedSpec::tag(l, "owner")).collect();
            let seeds: Vec<_> = specs.iter().map(|s| s.seed().unwrap()).collect();
            let fp = |s: usize| seeds[s].master_fingerprint().to_bytes();
            let shape = |local: &str, seats: &[u8], keyed: Option<u8>| -> Descriptor {
                let mut d = c6::keyless(local);
                d.tlv.fingerprints = Some(
                    seats
                        .iter()
                        .enumerate()
                        .map(|(j, &s)| (j as u8, fp(usize::from(s))))
                        .collect(),
                );
                d = card::with_convention_seat_paths(&d, seats, None, N).unwrap();
                if let Some(j) = keyed {
                    let s = seats[usize::from(j)];
                    let path =
                        mr_codec::hot::derivation_path(&card::convention_path(s, 0, N).unwrap());
                    let x = seeds[usize::from(s)].xpub_at(&path, N).unwrap();
                    let mut b = [0u8; 65];
                    b[..32].copy_from_slice(x.chain_code.as_bytes());
                    b[32..].copy_from_slice(&x.public_key.serialize());
                    d.tlv.pubkeys = Some(vec![(j, b)]);
                }
                d
            };
            let d0 = shape(J1, &[0, 1], None);
            let d1 = shape(WAIT, &[0, 2], Some(1));
            let hd = Header {
                axis: EpochAxis::none(),
                horizon: None,
                units: units(&d0),
                slots: 1,
                table: SlotTable::Preset(Preset::None.id()),
                own_wallet: None,
                seat_map: SeatMap::Identity,
                bundle: None,
                path_convention: true,
                rounds: None,
                more_shapes: vec![ShapeHeader {
                    axis: EpochAxis::none(),
                    units: units(&d1),
                    slots: 1,
                    table: SlotTable::Preset(Preset::None.id()),
                    own_wallet: None,
                    n: d1.n,
                    mapping: vec![0, 2],
                }],
                room: 0,
                link: None,
                shape0_mapping: None,
            };
            (
                chunked::encode_card_shapes(&hd, &[d0, d1], N).unwrap(),
                specs,
            )
        })
        .unwrap();
    h.join().unwrap()
}

fn addr(card: &[String], seeds: &[SeedSpec], shape: &str, rest: &[&str]) -> std::process::Output {
    let s = seeds_arg(&[&seeds[0], &seeds[1]]);
    let mut a = vec![
        "--shape",
        shape,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--index",
        "0",
        "--height",
        "900000",
        "--time",
        "1749571767",
        "--seeds",
        &s,
    ];
    a.extend_from_slice(rest);
    mr(&args("address", card, &a))
}

/// Shape 1's seat @2, keyed by shape 1's Pubkeys TLV, with no `--network`:
/// refused, exit 1, nothing on stdout.
#[test]
fn pr35_tlv_handout_later_shape_address_refused() {
    let (card, seeds) = card_and_seeds();
    let o = addr(&card, &seeds, "1", &[]);
    code(&o, 8);
    assert_eq!(out(&o), "");
    has(
        &o,
        "this card keys seats @2 by xpub, and neither the card nor its xpubs record a network: rerun with the network its kit notes name (`--network main`, `--network signet`, `--network testnet` or `--network regtest`)",
    );
}

/// Control: with `--network signet` the same card's shape 1 is handed out
/// (a `tb1` address), exit 0.
#[test]
fn pr35_tlv_handout_later_shape_signet_handed_out() {
    let (card, seeds) = card_and_seeds();
    let o = addr(&card, &seeds, "1", &["--network", "signet", "--accept-tip"]);
    code(&o, 0);
    has(&o, "tb1");
}

/// `mr <verb>` on `card` with seeds A and B, the tip, no `--network`, and
/// `rest`.
fn verb_run(
    verb: &str,
    card: &[String],
    seeds: &[SeedSpec],
    rest: &[&str],
) -> std::process::Output {
    let s = seeds_arg(&[&seeds[0], &seeds[1]]);
    let mut a = vec!["--height", "900000", "--time", "1749571767", "--seeds", &s];
    a.extend_from_slice(rest);
    mr(&args(verb, card, &a))
}

/// Asserts `mr <verb>` on the two-shape card with `rest` and no `--network`
/// is refused with the TLV hand-out text naming seat @2, exit 1, nothing on
/// stdout.
fn refused(verb: &str, rest: &[&str]) {
    let (card, seeds) = card_and_seeds();
    let o = verb_run(verb, &card, &seeds, rest);
    code(&o, 8);
    assert_eq!(out(&o), "");
    has(
        &o,
        "this card keys seats @2 by xpub, and neither the card nor its xpubs record a network: rerun with the network its kit notes name (`--network main`, `--network signet`, `--network testnet` or `--network regtest`)",
    );
}

/// The refusal is per card (spec §7 `--network`, "on a card"): `address
/// --shape 0` on the same card is refused too.
#[test]
fn pr35_tlv_handout_later_shape_shape0_refused() {
    refused(
        "address",
        &[
            "--shape", "0", "--epoch", "0", "--slot", "0", "--index", "0",
        ],
    );
}

/// `member` without `--for-spend` on the same card, no `--network`: refused.
#[test]
fn pr35_tlv_handout_later_shape_member_refused() {
    refused("member", &["--shape", "1", "--epoch", "0", "--slot", "0"]);
}

/// `member --for-spend` on the same card, no `--network`: refused.
#[test]
fn pr35_tlv_handout_later_shape_for_spend_refused() {
    refused(
        "member",
        &["--shape", "1", "--epoch", "0", "--slot", "0", "--for-spend"],
    );
}

/// `export` on the same card, no `--network`: refused.
#[test]
fn pr35_tlv_handout_later_shape_export_refused() {
    refused("export", &[]);
}
