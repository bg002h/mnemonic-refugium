//! Fold I, phase FI-1: the card layout, identity and room default as the
//! verbs see them (spec §3 *Shapes*; plan
//! `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3 FI-1): `create` writes room
//! 16 and `upgrade` none, the chain of a `create` card's member at e ≥ 1
//! moves by the room and nothing at e = 0 moves, and `verify`, `create
//! --sibling` and the hot child's history read every card seat of a card of
//! several shapes (plan D3, O5).
//!
//! Every seed is a public test seed (`corpus_m10a::SeedSpec`, the M15
//! partition words); no test prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;
use crate::m15_offline;

use m11_common::*;
use m13a_common::{Cr, OLDER, card_strings, line_starting, minted, ok, record_of};
use m13b_common::{Up, card_of, minted_card};
use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, SeatRound, ShapeHeader, SlotTable};
use mr_codec::layout::PURPOSE_NUMBER;
use mr_codec::rows::Preset;
use std::process::Output;

const T: Network = Network::Testnet;
/// A second shape's template, in its own `@j`.
const WAIT: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";
/// A third shape's template, in its own `@j`.
const LONG: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(8640))))";
/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The identity vectors `scripts/fold-i-identity.py` writes (plan D4).
fn identity_card(name: &str) -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mr-codec/tests/vectors/fold_i_identity.json"
    );
    let text = std::fs::read_to_string(path).expect("fold_i_identity.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    v["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no card {name}"))
        .clone()
}

/// The first data symbols of a card's first string, as bits.
fn card_bits(strings: &[String]) -> Vec<bool> {
    let symbols = mr_codec::codex32::unwrap(&strings[0]).expect("a string");
    let skip = if strings.len() > 1 { 8 } else { 0 };
    let run = mr_codec::card::BitRun::from_symbols(&symbols).expect("symbols");
    let bits = run.to_bits();
    if skip == 0 {
        bits
    } else {
        // A chunk: its 37-bit chunk header, then the content.
        bits[37..].to_vec()
    }
}

#[test]
fn fi_card_upgrade_room_0_writes_no_shape_table() {
    // Spec L10092–10094 and L10035 (`upgrade` 0): `upgrade` writes no
    // room and no shape table; the card flags are followed by shape block
    // 0's six shape flags.
    let u = Up::new(m13b_common::OH);
    let o = u.run();
    ok(&o);
    let card = minted_card(&o, T);
    assert_eq!(card.header.room, 0);
    assert!(card.header.more_shapes.is_empty());
    assert_eq!(card.header.s_total(), u16::from(card.header.slots));
    let bits = card_bits(&card_of(&o));
    let flags = &bits[6..14];
    assert_eq!(
        flags,
        &card.header.card_flags()[..],
        "the card flags follow the version"
    );
    assert!(!flags[3], "no shape table");
    assert!(!flags[0], "no horizon");
    let ax = card.header.axis;
    assert_eq!(
        &bits[14..20],
        &[
            ax.delta_height.is_some(),
            ax.delta_time.is_some(),
            ax.anchor_height.is_some(),
            ax.anchor_time.is_some(),
            matches!(card.header.table, SlotTable::Preset(_)),
            card.header.own_wallet.is_some(),
        ][..],
        "shape block 0's flags right after the card flags"
    );
    // The BIP 48 card is the script's card 2.
    let want = identity_card("upgrade-bip48");
    assert_eq!(card.set_id().to_hex(), want["out"]["set_id"]);
}

/// J1's card: `create` of J1's template, seeds B and D (plan §6 `j1`, no
/// root: FI-1 precedes the root verbs).
fn j1() -> Cr {
    let mut c = Cr::new(OLDER);
    c.owners = vec![SeedSpec::tag(1, "fi1"), SeedSpec::tag(3, "fi1")];
    c.roles = Some(vec!["alice=creator:B,D".into(), "bob=heir:D".into()]);
    c
}

#[test]
fn fi_card_create_k1_writes_shape_table_with_room_16() {
    // Spec L10034–10035, L10092: `create` reserves 16 slots of room by
    // default, so a one-shape card writes the shape table: K − 1 = 0 and
    // S_total − 1 = S + 15.
    let o = j1().run();
    ok(&o);
    let card = minted(&o, T);
    assert_eq!(card.header.room, 16);
    assert!(card.header.more_shapes.is_empty());
    assert_eq!(card.header.s_total(), u16::from(card.header.slots) + 16);
    let bits = card_bits(&card_strings(&o));
    let flags = &bits[6..14];
    assert!(flags[3], "the shape-table flag");
    assert!(!flags[0], "no horizon on J1's card");
    let field = |at: usize, n: usize| {
        bits[at..at + n]
            .iter()
            .fold(0u32, |a, &b| (a << 1) | u32::from(b))
    };
    assert_eq!(field(14, 3), 0, "K − 1");
    assert_eq!(
        field(17, 8),
        u32::from(card.header.slots) + 15,
        "S_total − 1"
    );
    // The script's card 3 is this card.
    let want = identity_card("j1");
    assert_eq!(card.set_id().to_hex(), want["out"]["set_id"]);
    assert_eq!(card.digest().to_hex(), want["out"]["digest"]);
}

/// The values HEAD printed for every member at e = 0 that FI-1's files pin
/// (copied from `m15_offline.rs` `GOLDEN` and the three address snapshots
/// at `9e4a9387`).
const E0_GOLDEN: &[(&str, &str, &str, &str)] = &[
    (
        "owner-heir",
        "0:0",
        "tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n",
        "tb1q5nr3sedf2y56hzvylf9kcrgdnyg0hzgtgeqel2nl3ttvn4qxa77saxhleq",
    ),
    (
        "owner-heir-tr",
        "0:0",
        "tb1pwckdgdt5agnv4cvydrl9m6zuzqwntv923p64ejxxp4wjjy260lwqaykkjk",
        "tb1pghpvg78y0zphvqeeccmukmv7dsgyww5udntmcpz7juxzgkfn3p4ss32jns",
    ),
    (
        "2of3-heir",
        "0:0",
        "tb1q0ydxqjrc4zmzmk50cqu3z9038auy3l3wkfhvghqdn0cvu3p45a5s6f2gj6",
        "tb1q06vq603w6254m4vuhe78rkt9suwvmnwvf46w0fsx37gldzmcpt3q5neq68",
    ),
    (
        "3of5-2heirs",
        "0:0",
        "tb1qp6eeawmaz2y6ke7pfqp4ft2wwr5pplu2hgt35vz99xer8l099sasjjqkfj",
        "tb1qddq4qnxgcl84y45vdz0072mcwlf95afu4ce8l3fav48m40afdpdqg9r5t7",
    ),
    (
        "q13-pruned",
        "0:1",
        "tb1qcfa0tkq9re5puqnjnlfqwwngtqquvaahn980h782wgvfcxumeh9sn6hd2w",
        "tb1qyc0y08t22uzu5efrkyqnwepkuccck5hpxu6fnlavpp667j42d06qzm2k64",
    ),
    (
        "q13-addwait",
        "0:1",
        "tb1q5yg3d8hns2x6ch0qpfe73hkusg2tyrc807gg75kwlxkl84husguq46xl85",
        "tb1qmf9hr5m24cmpdt6pu3kayaqfhc7nefqnjs2n7z0eeafgnar30tjsz8ylue",
    ),
    (
        "q13-twoseat",
        "0:1",
        "tb1qg6wfe9ewhepkwcr34ypm22lxksy48ml0fx4ctmktewpafgv3nmmqam4qsx",
        "tb1qd6zchr5uwm7e6uucsumjv9m8dyxgfkew3h99m4d7w29y3yrfrz0sc2p9va",
    ),
    (
        "heir",
        "0:0",
        "tb1qlrs8ewx0vfnxxmf99gynfg000jnhq2ax9d6m9am87y6kkzvzp5kq6sun6v",
        "tb1q9a7p2m8pjsthfjgal4efzmksx8hz5p35ezanmdmhsrk8d55kdnyqdv9gmf",
    ),
];

/// The address and chain values of the three address snapshots' runs at
/// HEAD (`9e4a9387`): (run, line kind, value).
const SNAPSHOT_E0: &[(&str, &str, &str)] = &[
    (
        "address_oh",
        "address (receive, index 0)",
        "tb1qlnxz96qm43kkvvztpvpdw8ghl63ypedrx0vjhrnnleppsq7z46lsnee6ef",
    ),
    ("address_oh", "member (0, 0)", "chain 0, receive chain"),
    (
        "export_oh_history",
        "member (0, 0) receive 0",
        "tb1qlnxz96qm43kkvvztpvpdw8ghl63ypedrx0vjhrnnleppsq7z46lsnee6ef",
    ),
    (
        "export_oh_history",
        "member (0, 0) change 0",
        "tb1qs5ck3rggaelxcln90yl5gd6nl54vuafqe6dp84zaszuhynwawv4q9gyawk",
    ),
    (
        "export_oh_history",
        "member (0, 0)",
        "chain 0, change chain 1",
    ),
    (
        "export_oh_history",
        "member (1, 0)",
        "chain 2, change chain 3",
    ),
];

/// `address (receive, index 0): <addr>` → its last token, and `member (e,
/// s)…: chain …;` → the chain text, from a run's stdout.
fn values_of(text: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for l in text.lines() {
        if l.starts_with("address (") {
            // FI-4 (plan D9 (c), RB4-M3): the display id inside the
            // parenthesis is left out of the kind.
            let kind = l.split(", shape ").next().unwrap_or("").to_owned();
            let kind = kind.split(')').next().unwrap_or("").to_owned() + ")";
            let addr = l.split_whitespace().last().unwrap_or("").to_owned();
            v.push((kind, addr));
        }
        if let Some(rest) = l.strip_prefix("member (") {
            let head = format!("member ({}", rest.split(')').next().unwrap_or(""));
            if let Some(c) = l.split(": ").nth(1) {
                let chain = c.split(';').next().unwrap_or("").to_owned();
                v.push((head.clone() + ")", chain));
            }
        }
    }
    v
}

#[test]
fn fi_card_epoch0_addresses_unchanged() {
    // Spec L10140–10142 (guard): the payload per shape, the seat path
    // formula and chunking are unchanged, and base₀ = 0, so no member at
    // e = 0 moves: every `GOLDEN` row at e = 0 and the values of the runs
    // behind the three address snapshots, parsed from the outputs and
    // compared with HEAD's values (never the snapshot files).
    let got = m15_offline::presets_and_q13();
    for want in E0_GOLDEN {
        let g = got
            .iter()
            .find(|g| g.0 == want.0 && g.1 == want.1)
            .unwrap_or_else(|| panic!("no run for {} {}", want.0, want.1));
        assert_eq!(
            (g.2.as_str(), g.3.as_str()),
            (want.2, want.3),
            "{} {}",
            want.0,
            want.1
        );
    }
    // `address` (the `address_oh` snapshot's run).
    let fx = Fx::new(m13a_common::OH);
    let specs: Vec<&SeedSpec> = fx.owners.iter().collect();
    let sd = seeds_arg(&specs);
    let (h, t) = (TIP.0.to_string(), TIP.1.to_string());
    let mut a = args(
        "address",
        &fx.strings(),
        &[
            "--epoch", "0", "--slot", "0", "--seeds", &sd, "--index", "0", "--height", &h,
            "--time", &t,
        ],
    );
    a.extend(testnet());
    let o = mr(&a);
    code(&o, 0);
    let vals = values_of(&out(&o));
    for (run, kind, value) in SNAPSHOT_E0.iter().filter(|s| s.0 == "address_oh") {
        assert!(
            vals.iter().any(|(k, v)| k == kind && v == value),
            "{run}: {kind} {value} in {vals:?}"
        );
    }
    // `export --history` (`export_oh_history`) and the r21 seeds export.
    let o = m12_common::export_plates(&Fx::new(m13a_common::OH), &["--history"]);
    code(&o, 0);
    let text = out(&o);
    let vals = values_of(&text);
    for (run, kind, value) in SNAPSHOT_E0.iter().filter(|s| s.0 == "export_oh_history") {
        if let Some(head) = kind
            .strip_suffix(" receive 0")
            .or(kind.strip_suffix(" change 0"))
        {
            let which = if kind.ends_with("receive 0") {
                "  receive,"
            } else {
                "  change,"
            };
            let at = text
                .lines()
                .position(|l| l.starts_with(head) && l.contains("[card "))
                .unwrap_or_else(|| panic!("{run}: no {head}"));
            let line = text
                .lines()
                .skip(at)
                .find(|l| l.starts_with(which))
                .unwrap_or_else(|| panic!("{run}: no {which}"));
            let first = line
                .split(": ")
                .nth(1)
                .and_then(|l| l.split(' ').next())
                .unwrap_or("");
            assert_eq!(first, *value, "{run}: {kind}");
        } else {
            assert!(
                vals.iter().any(|(k, v)| k == kind && v == value),
                "{run}: {kind} {value} in {vals:?}"
            );
        }
    }
    let fx = m12_common::r21_fx(true);
    let s = m12_common::seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = m12_common::export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    let text = all(&o);
    for addr in R21_E0 {
        assert!(text.contains(addr), "export_r21_seeds: {addr}");
    }
}

/// Addresses the `export_r21_seeds` run printed at HEAD (`9e4a9387`).
const R21_E0: &[&str] = &[
    "first receive address tb1purwrz8nzpwrcwlmz3tx36c5zufy0qt4se9jfwa3qyg0ycjjjxj8s4z0469",
    "first receive address my9RWtq9Hw9xhjXC7iCVNdT6wVifuseBK7",
    "first receive address 2NAhavd3EHzkm3Lv8J9frPQKPu1dwBBNv3h",
    "first receive address tb1q09nk58gges7t6p5n0ptpu2jp03cjxtnm96vjn2",
    "]: chain 0, change chain 1; @0 any time; @1 any time; @2 from height 1,260,000 (estimated between 2034-11-27 and 2035-05-26)",
    "]: chain 2, change chain 3; @0 any time; @1 any time; @2 from height 1,312,560 (estimated between 2035-11-08 and 2036-06-12)",
];

#[test]
fn fi_card_create_epoch1_chain_moves_by_room() {
    // Spec L10034, L12251: a `create` card's member (1, 0) is at
    // c = 2·((S + 16)·1 + 0), the script's chain index; its address is
    // derived here with miniscript from a descriptor the test writes with
    // `/<c;c+1>/*`, and is `mr`'s.
    for (case, name, words, template, roles, extra) in m15_offline::MOVED {
        let want = identity_card(name);
        let c: u64 = want["out"]["chains"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x[0] == 0 && x[1] == 1 && x[2] == 0)
            .expect("the (0, 1, 0) chain")[3]
            .as_u64()
            .unwrap();
        let card = m15_offline::Card::create(case, words, template, roles, extra);
        assert_eq!(card_set_id(&card.strings), want["out"]["set_id"], "{case}");
        let hand = ["--beyond-horizon"];
        let (t, keys) = card.policy(1, 0, &hand);
        let pair = format!("/<{c};{}>/*", c + 1);
        assert!(t.contains(&pair), "{case}: {t} at {pair}");
        for change in [false, true] {
            let addr = m15_offline::derive(&t, &keys, c as u32, change);
            assert_eq!(card.address(1, 0, 0, change, &hand), addr, "{case}");
            let g = m15_offline::GOLDEN
                .iter()
                .find(|g| g.0 == name_of(case) && g.1 == "1:0")
                .expect("a GOLDEN row");
            assert_eq!(if change { g.3 } else { g.2 }, addr, "{case}: GOLDEN");
        }
    }
}

fn name_of(case: &str) -> &'static str {
    match case {
        "oh" => "owner-heir",
        _ => "3of5-2heirs",
    }
}

// ---- a card of three shapes (O5) -------------------------------------------

/// Card seat `i`'s convention path at round 1 (`m/Pr'/1'/(32 + i)'`).
fn seat_path(i: u8) -> String {
    format!("m/{PURPOSE_NUMBER}'/1'/{}'", 32 + u32::from(i))
}

/// A card of three shapes over four card seats, every seat at round 1:
/// shape 0 J1's template on seats @0, @1; shape 1 [`WAIT`] on @0 and @2;
/// shape 2 [`LONG`] on @0 and @3. So seat @2 is shape 1's alone and @3
/// shape 2's alone. `owners[i]` holds card seat i.
struct K3 {
    owners: Vec<SeedSpec>,
    strings: Vec<String>,
    set_id: String,
}

fn shape_d(local: &str, seats: &[u8], owners: &[SeedSpec], rounds: &[SeatRound]) -> Descriptor {
    let mut d = mr_codec::corpus_m6::keyless(local);
    d.tlv.fingerprints = Some(
        seats
            .iter()
            .enumerate()
            .map(|(j, &s)| {
                let seed = owners[usize::from(s)].seed().expect("seed");
                (j as u8, seed.master_fingerprint().to_bytes())
            })
            .collect(),
    );
    mr_codec::card::with_convention_seat_paths(&d, seats, Some(rounds), T).expect("paths")
}

fn units(d: &Descriptor) -> u8 {
    mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8
}

fn k3(owners: Vec<SeedSpec>) -> K3 {
    let rounds: Vec<SeatRound> = (0..4).map(|seat| SeatRound { seat, round: 1 }).collect();
    let d0 = shape_d(OLDER, &[0, 1], &owners, &rounds);
    let d1 = shape_d(WAIT, &[0, 2], &owners, &rounds);
    let d2 = shape_d(LONG, &[0, 3], &owners, &rounds);
    let none = SlotTable::Preset(Preset::None.id());
    let shape = |d: &Descriptor, mapping: &[u8]| ShapeHeader {
        axis: EpochAxis::none(),
        units: units(d),
        slots: 1,
        table: none.clone(),
        own_wallet: None,
        n: d.n,
        mapping: mapping.to_vec(),
    };
    let letters: Vec<u8> = owners
        .iter()
        .map(|o| o.seed().expect("seed").letter())
        .collect();
    let h = Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: units(&d0),
        slots: 1,
        table: none.clone(),
        own_wallet: None,
        seat_map: SeatMap::from_letters(letters),
        bundle: None,
        path_convention: true,
        rounds: Some(rounds),
        more_shapes: vec![shape(&d1, &[0, 2]), shape(&d2, &[0, 3])],
        room: 0,
        link: None,
        shape0_mapping: None,
    };
    let strings = mr_codec::chunked::encode_card_shapes(&h, &[d0, d1, d2], T).expect("K = 3 card");
    let set_id = card_set_id(&strings);
    K3 {
        owners,
        strings,
        set_id,
    }
}

impl K3 {
    /// Card seat i's record `[fp/path]xpub`.
    fn record(&self, i: u8) -> String {
        let seed = self.owners[usize::from(i)].seed().expect("seed");
        record_of(&seed, &seat_path(i), T)
    }
}

/// Seats E, F, G, H of the `fi1` tag (no letter of the runs' own seeds).
fn fi1(letter: u8) -> SeedSpec {
    SeedSpec::tag(letter, "fi1")
}

#[test]
fn fi_card_verify_checks_seats_only_shapes_1_and_2_use() {
    // Spec L10026 (O5): `verify --keys` seats every card seat, @2 and @3
    // included, which shapes 1 and 2 alone use.
    let k = k3(vec![fi1(4), fi1(5), fi1(6), fi1(7)]);
    let verify = |keys: &[String]| {
        let mut a = args("verify", &k.strings, &["--keys"]);
        a.extend(keys.iter().cloned());
        a.extend(testnet());
        mr(&a)
    };
    let all_keys: Vec<String> = (0..4).map(|i| k.record(i)).collect();
    let o = verify(&all_keys);
    code(&o, 0);
    let text = out(&o);
    let ls: Vec<&str> = text.lines().map(str::trim_start).collect();
    for (r, s) in [(3, 2), (4, 3)] {
        let p = format!("record {r} → seat @{s}");
        assert!(
            text.lines().any(|l| l.trim_start().starts_with(&p)),
            "{p} in {ls:?}"
        );
    }
    // A record of other words at seat @2's (then @3's) path: refused,
    // naming that seat.
    for s in [2u8, 3] {
        let mut keys = all_keys.clone();
        let other = SeedSpec::tag(9, "fi1-other").seed().unwrap();
        keys[usize::from(s)] = record_of(&other, &seat_path(s), T);
        let o = verify(&keys);
        code(&o, 1);
        has(&o, &format!("@{s}"));
    }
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

const NO_SEAT: &str = "which is no seat's origin path";

/// `create --sibling <K3> --sibling-keys <key at card seat s's path>`.
fn sibling_case(s: u8) {
    let k = k3(vec![fi1(4), fi1(5), fi1(6), fi1(7)]);
    let mut c = Cr::new(OLDER);
    c.sibling = given("--sibling", &k.strings, &[k.record(s)]);
    let o = c.run();
    code(&o, 0);
    lacks(&o, NO_SEAT);
    // A key at a path no card seat has (seat 8's).
    let other = fi1(8).seed().unwrap();
    c.sibling = given(
        "--sibling",
        &k.strings,
        &[record_of(&other, &seat_path(8), T)],
    );
    let o = c.run();
    code(&o, 2);
    has(&o, NO_SEAT);
}

#[test]
fn fi_card_sibling_card_seat_only_shape_1_uses() {
    // Spec L10026 (O5): `create --sibling`'s key reading runs over every
    // card seat: a key at seat @2's path (shape 1's alone) is a seat's.
    sibling_case(2);
}

#[test]
fn fi_card_sibling_card_seat_only_shape_2_uses() {
    // The same at seat @3 (shape 2's alone).
    sibling_case(3);
}

/// The owner-heir preset with `--hot @0 --hot-child A:24 --first-hot-child
/// A` (as `m13b_fold_r6`): its hot child is child 24/0 of seed A
/// (`m13a_common::TAG`), letter C.
fn oh_hot_first() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// The K3 card with card seat `s` holding the hot child `oh_hot_first`
/// takes, given as `--bundle-card`: the run is refused on that seat, which
/// only the history's every-card-seat reading sees.
fn hot_case(s: u8) {
    let child = SeedSpec::child(0, m13a_common::TAG, 24, 0);
    let mut owners = vec![fi1(4), fi1(5), fi1(6), fi1(7)];
    owners[usize::from(s)] = child;
    let k = k3(owners);
    let mut c = oh_hot_first();
    c.sibling = given("--bundle-card", &k.strings, &[]);
    let o = c.run_in(DEV);
    code(&o, 2);
    has(
        &o,
        &format!(
            "hot child 24/0 of seed A fills set {}'s seat @{s}: a BIP-85 child may fill only the hot seat",
            k.set_id
        ),
    );
    lacks(&o, "the hot child's letter C fills set");
}

#[test]
fn fi_card_hot_history_seat_only_shape_1_uses() {
    // Spec L10026 (O5): the card as `--bundle-card` to a `--hot-child` run:
    // its history card holds every card seat's path and fingerprint, so the
    // hot child on seat @2 (shape 1's alone) is seen.
    hot_case(2);
}

#[test]
fn fi_card_hot_history_seat_only_shape_2_uses() {
    // The same for seat @3 (shape 2's alone).
    hot_case(3);
}

/// Every 16-hex id and `mr1` string of `text` masked (they move in FI-1):
/// each maximal run of ASCII letters and digits that is 16 lower-case hex
/// digits, or that begins `mr1` and is longer than 20.
fn masked(text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let hex16 = run.len() == 16
            && run
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if hex16 {
            out.push_str("<id>");
        } else if run.starts_with("mr1") && run.len() > 20 {
            out.push_str("<mr1>");
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// A one-shape convention card whose seat @1 holds the hot child of
/// `oh_hot_first` (seat @0 seed E), as `Fx` writes it.
fn conv_card() -> Vec<String> {
    let mut fx = Fx::new(OLDER);
    fx.owners = vec![fi1(4), SeedSpec::child(0, m13a_common::TAG, 24, 0)];
    fx.strings()
}

/// The BIP 48 card `upgrade` writes from the owner-heir md1 whose seat @1
/// holds that child.
fn bip48_card() -> Vec<String> {
    let mut u = Up::new(m13b_common::OH);
    u.owners = vec![fi1(4), SeedSpec::child(0, m13a_common::TAG, 24, 0)];
    let o = u.run_in(DEV);
    ok(&o);
    card_of(&o)
}

/// The runs the one-shape guard compares: each card as `--sibling` with a
/// key at no seat's path, and as `--bundle-card` to the hot-child run.
fn one_shape_runs() -> Vec<(String, Output)> {
    let mut v = Vec::new();
    for (name, card) in [("conv", conv_card()), ("bip48", bip48_card())] {
        let other = fi1(8).seed().unwrap();
        let mut c = Cr::new(OLDER);
        c.sibling = given("--sibling", &card, &[record_of(&other, &seat_path(8), T)]);
        v.push((format!("{name} --sibling"), c.run()));
        let mut c = oh_hot_first();
        c.sibling = given("--bundle-card", &card, &[]);
        v.push((format!("{name} --bundle-card"), c.run_in(DEV)));
    }
    v
}

/// HEAD's output of [`one_shape_runs`] (`9e4a9387` plus FI-1a, masked):
/// (run, exit code, stdout, stderr).
const ONE_SHAPE_HEAD: &[(&str, i32, &str, &str)] = &[
    (
        "conv --sibling",
        2,
        "template, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))\n",
        "mr: `--sibling-keys`: record 1 is at m/270028'/1'/40', which is no seat's origin path on `--sibling` value 1\n",
    ),
    (
        "conv --bundle-card",
        2,
        "template preset owner-heir, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nprivacy: every preset's lock is `after(1260000)` plus a multiple of Δ (52,560 blocks unless `--delta-blocks` is given), and heir 1's lock `older(65535)`, so a spend that reveals the script marks the wallet as a Refugium preset and gives its epoch; for no shared mark, write the same template with another deadline in place of the preset\ntip = 1,000,000, ≈ 2030-03-17; this must be the current tip\n",
        "mr: hot child 24/0 of seed A fills set <id>'s seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0` in place of `--first-hot-child A`\n",
    ),
    (
        "bip48 --sibling",
        2,
        "template, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))\n",
        "mr: `--sibling-keys`: record 1 is at m/270028'/1'/40', which is no seat's origin path on `--sibling` value 1\n",
    ),
    (
        "bip48 --bundle-card",
        2,
        "template preset owner-heir, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nprivacy: every preset's lock is `after(1260000)` plus a multiple of Δ (52,560 blocks unless `--delta-blocks` is given), and heir 1's lock `older(65535)`, so a spend that reveals the script marks the wallet as a Refugium preset and gives its epoch; for no shared mark, write the same template with another deadline in place of the preset\ntip = 1,000,000, ≈ 2030-03-17; this must be the current tip\n",
        "mr: hot child 24/0 of seed A fills set <id>'s seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0` in place of `--first-hot-child A`\n",
    ),
];

#[test]
fn fi_card_sibling_and_history_one_shape_output_unchanged() {
    // O5 (guard): reading a one-shape card's seats through `CardSeats`
    // changes nothing: a convention card and the BIP 48 `upgrade` card,
    // each as `--sibling` and as `--bundle-card`, print exactly what HEAD
    // printed (ids masked).
    let runs = one_shape_runs();
    if std::env::var_os("FI1_PRINT_HEAD").is_some() {
        for (name, o) in &runs {
            eprintln!(
                "    ({name:?}, {}, {:?}, {:?}),",
                o.status.code().unwrap_or(-1),
                masked(&out(o)),
                masked(&err(o))
            );
        }
    }
    assert_eq!(runs.len(), ONE_SHAPE_HEAD.len());
    for ((name, o), want) in runs.iter().zip(ONE_SHAPE_HEAD) {
        assert_eq!(name, want.0);
        assert_eq!(o.status.code(), Some(want.1), "{name}");
        assert_eq!(masked(&out(o)), want.2, "{name}: stdout");
        assert_eq!(masked(&err(o)), want.3, "{name}: stderr");
    }
    let _ = line_starting;
}
