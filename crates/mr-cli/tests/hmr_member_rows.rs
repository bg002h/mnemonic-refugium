//! The member row check on slot 0 (spec §5a *Rows must yield valid members*):
//! a template whose own member is malleable is refused by `create` and
//! `upgrade`, in every shape, and `export` leaves such a member of an existing
//! card out of its calls and names it. And a useless lock beside an `or_c` or
//! an `andor` does not stop `create` (spec §7 *Spending cost*).

use crate::fj1_common::{
    create, create_output, err, fp, key, mr, out, roles, s, seed, shapes, words,
};
use crate::m13b_common::Up;
use crate::root_fixtures::{tip_args, write_shapes_file};

use mr_codec::Network;
use mr_codec::card;
use mr_codec::chunked;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, ShapeHeader};

/// Malleable miniscript: Bitcoin Core refuses it ("is not sane: malleable
/// witnesses exist").
const BAD: &str =
    "wsh(or_d(pk(@0),or_b(thresh(2,pk(@1),s:pk(@2),s:pk(@3),sln:after(1260000)),s:pk(@4))))";
const GOOD: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const CAUSE: &str = "slot 0, epoch 0: the member is not valid miniscript policy: not sane miniscript: Miniscript is malleable";
const SEATS: [char; 5] = ['B', 'C', 'F', 'G', 'H'];
const NET: Network = Network::Testnet;

fn five(mut a: Vec<String>) -> Vec<String> {
    a.extend(s(&["--seat-map", "B,C,F,G,H", "--hot-cold-seed", "--keys"]));
    a.extend((0u8..).zip(SEATS).map(|(i, l)| key(l, i, 0)));
    a.extend(roles(&["alice=creator:B,C,F,G,H"]));
    a
}

#[test]
fn hmr_create_refuses_a_malleable_template() {
    let delta = "delta-blocks 52560";
    for a in [
        five(s(&[BAD, "--preset", "none", "--delta-blocks", "52560"])),
        five(s(&[
            "--shapes",
            &shapes(&[&format!("{GOOD}\n{delta}"), &format!("{BAD}\n{delta}")]),
        ])),
    ] {
        let o = create_output(&a);
        assert_eq!(o.status.code(), Some(2), "{}", err(&o));
        assert!(err(&o).contains(CAUSE), "{}", err(&o));
        assert!(!out(&o).contains("mr1"), "{}", out(&o));
    }
}

#[test]
fn hmr_upgrade_refuses_a_malleable_template() {
    let o = Up::new(BAD).fully_keyed().run();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains(CAUSE), "{}", err(&o));
    assert!(!out(&o).contains("mr1"), "{}", out(&o));
}

/// A card with the shapes `ts`, as an earlier release made it.
fn old_card(ts: &[&str]) -> Vec<String> {
    let ds: Vec<_> = ts
        .iter()
        .map(|t| {
            let mut d = mr_codec::corpus_m6::keyless(t);
            let n = d.n;
            d.tlv.fingerprints = Some(
                (0u8..n)
                    .zip(SEATS)
                    .map(|(j, l)| {
                        let h = fp(&seed(l, usize::from(j)));
                        let b: Vec<u8> = (0..4)
                            .map(|k| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).unwrap())
                            .collect();
                        (j, [b[0], b[1], b[2], b[3]])
                    })
                    .collect(),
            );
            let seats: Vec<u8> = (0..n).collect();
            card::with_convention_seat_paths(&d, &seats, None, NET).expect("seat paths")
        })
        .collect();
    let units = |k: usize| mr_codec::walk::unit_walk(&ds[k]).expect("walk").units.len() as u8;
    let axis = EpochAxis {
        delta_height: Some(52_560),
        ..EpochAxis::none()
    };
    let (table, slots) = mr_codec::corpus_m6::none();
    let h = Header {
        axis,
        horizon: None,
        units: units(0),
        slots,
        table: table.clone(),
        own_wallet: None,
        seat_map: SeatMap::Written(vec![1, 2, 5, 6, 7]),
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: (1..ds.len())
            .map(|k| ShapeHeader {
                axis,
                units: units(k),
                slots,
                table: table.clone(),
                own_wallet: None,
                n: ds[k].n,
                mapping: (0..ds[k].n).collect(),
            })
            .collect(),
        room: 16,
        link: None,
        shape0_mapping: None,
    };
    chunked::encode_card_shapes(&h, &ds, NET).expect("writes")
}

fn export(card: &[String], extra: &[&str]) -> std::process::Output {
    let mut a = s(&["export"]);
    a.extend(card.iter().cloned());
    a.extend(s(&["--network", "testnet", "--seeds"]));
    let ws: Vec<String> = SEATS
        .iter()
        .enumerate()
        .map(|(i, l)| words(*l, i))
        .collect();
    a.push(ws.join(","));
    if !extra.contains(&"--epochs") {
        a.extend(tip_args("testnet"));
    }
    a.extend(s(extra));
    mr(&a)
}

#[test]
fn hmr_export_leaves_a_malleable_slot_0_out_and_names_it() {
    let card = old_card(&[GOOD, BAD]);
    let c = chunked::decode_strings(&card, NET).expect("decodes");
    let d8 = &c.digest().to_hex()[..8];
    let o = export(&card, &["--epochs", "0..1"]);
    let t = out(&o);
    assert_eq!(o.status.code(), Some(0), "{t}{}", err(&o));
    let skipped = format!(
        "skipped: slot 0 of card {d8}, {}, at epochs 0 … 1 (owner policy, which `create` refuses: the member is not valid miniscript policy: not sane miniscript: Miniscript is malleable): no call here takes them; keep this card",
        c.shape(1).expect("shape 1").label()
    );
    for x in [&t, &err(&o)] {
        assert!(
            x.lines().any(|l| l.contains(&skipped)),
            "{skipped}\nin:\n{x}"
        );
    }
    // No call holds a descriptor of the bad shape; the good one's are there.
    let calls: Vec<&str> = t.lines().filter(|l| l.contains("scantxoutset")).collect();
    assert!(!calls.is_empty(), "{t}");
    assert!(!t.contains("or_b(thresh(2,"), "{t}");
    assert!(calls.iter().any(|l| l.contains("or_d(pk(")), "{t}");
    // The named rerun gives its descriptors apart.
    let o = export(&card, &["--next", &format!("0:{d8}:0/0")]);
    let t = out(&o);
    assert_eq!(o.status.code(), Some(0), "{t}{}", err(&o));
    let calls: Vec<&str> = t.lines().filter(|l| l.contains("scantxoutset")).collect();
    assert!(!calls.iter().any(|l| l.contains("or_b(thresh(2,")), "{t}");
    assert!(
        t.lines()
            .any(|l| l.starts_with("  receive: wsh(or_d(pk(") && l.contains("or_b(thresh(2,")),
        "{t}"
    );
}

#[test]
fn hmr_readers_name_a_malleable_slot_0() {
    let card = old_card(&[BAD]);
    for verb in ["decode", "verify"] {
        let mut a = s(&[verb]);
        a.extend(card.iter().cloned());
        a.extend(s(&["--network", "testnet"]));
        let o = mr(&a);
        assert!(err(&o).contains(CAUSE), "{verb}: {}", err(&o));
    }
    // Alone on the card, nothing is left to scan, and `export` says so.
    let o = export(&card, &["--epochs", "0..1", "--no-child-discovery"]);
    let t = out(&o);
    assert!(
        t.contains("no member in epochs 0 … 1 is scanned: each valid one is skipped"),
        "{t}"
    );
    assert!(!t.contains("or_b(thresh(2,"), "{t}");
}

#[test]
fn hmr_a_useless_lock_does_not_stop_create() {
    // The other branch opens no later and needs fewer keys, so @0's way
    // through the split is never the cheaper one.
    let cases = [
        (
            "wsh(and_v(or_c(pk(@0),v:after(1260000)),and_v(v:pk(@1),after(1260000))))",
            "",
        ),
        (
            "wsh(and_v(andor(pk(@0),v:after(1260000),v:after(1260000)),pk(@1)))",
            "",
        ),
        (
            "wsh(and_v(or_c(pk(@0),v:older(4320)),pk(@1)))",
            "add-wait:4320 keep",
        ),
        (
            "wsh(and_v(or_c(pk(@0),v:older(4320)),pk(@1)))",
            "add-wait:9000 keep",
        ),
        (
            "wsh(and_v(or_c(pk(@0),v:after(1260000)),pk(@1)))",
            "add-deadline-height:0 keep",
        ),
    ];
    for (t, row) in cases {
        let mut a = s(&[t]);
        if row.is_empty() {
            a.extend(s(&["--preset", "none"]));
        } else {
            a.extend(s(&["--slots", &write_shapes_file(&format!("{row}\n"))]));
        }
        if t.contains("after(") {
            a.extend(s(&["--delta-blocks", "52560"]));
        }
        a.extend(s(&[
            "--far-slot",
            "--reorder-slot",
            "--open-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--accept-late-unlock",
            "--seat-map",
            "B,C",
            "--keys",
        ]));
        a.extend([key('B', 0, 0), key('C', 1, 0)]);
        a.extend(roles(&["alice=creator:B,C"]));
        create(&a);
    }
}
