//! What an engraved card means never changes: 500 frozen cards with the
//! scripts, the ways to spend, the waits and the addresses of 2,160 of their
//! members (`fixtures/frozen_cards.jsonl`, one card a line).
//!
//! The cards come from a random generator that writes them from the published
//! specification, and every value in the file is one that `mr-codec` and a
//! reader written from the specification alone gave alike. A member's script
//! rests on the checks of the pinned miniscript library (spec §5a), so this
//! row must pass at every change of the md-codec or the miniscript revision:
//! a line that changes here is a card on steel that reads as another wallet,
//! or as none. Never write the file again to make the row pass.
//!
//! A line holds `net`, `strings`, `keys` (card seat order: chain code, then
//! public key), `set_id`, `digest` and `members`; a member holds `m` (shape,
//! epoch, slot), `script`, `ways` (each path's locks and key sets), `waits`
//! (seconds from the tip below for each set of seats by bit mask, at 9, 10 and
//! 11 minutes a block) and `addr` (receive 0, receive 7, change 0). `ways` and
//! `waits` are null where they are many.

use std::collections::BTreeSet;

use mr_codec::Network;
use mr_codec::card::{Card, CardShape};
use mr_codec::eval::Tip;
use mr_codec::header::{CardLink, SlotTable};
use mr_codec::paths::{LockKind, Quorum, Rate};
use serde_json::{Value, json};

const TIP: Tip = Tip {
    height: 900_000,
    time: 1_760_000_000,
};

fn key_of(v: &Value) -> [u8; 65] {
    let s = v.as_str().expect("a key");
    std::array::from_fn(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex"))
}

/// Every k of `g`.
fn choose(g: &[u8], k: usize) -> Vec<BTreeSet<u8>> {
    if k == 0 {
        return vec![BTreeSet::new()];
    }
    if g.len() < k {
        return Vec::new();
    }
    let mut out: Vec<BTreeSet<u8>> = choose(&g[1..], k - 1)
        .into_iter()
        .map(|mut s| {
            s.insert(g[0]);
            s
        })
        .collect();
    out.extend(choose(&g[1..], k));
    out
}

/// A quorum's key sets, sorted.
fn sets(q: &Quorum) -> BTreeSet<BTreeSet<u8>> {
    match q {
        Quorum::Sets(v) => v.iter().cloned().collect(),
        Quorum::Groups { mand, groups } => {
            let mut out = vec![mand.clone()];
            for (k, g) in groups {
                let c = choose(&g.iter().copied().collect::<Vec<_>>(), *k);
                out = out
                    .iter()
                    .flat_map(|a| c.iter().map(move |b| a | b))
                    .collect();
            }
            out.into_iter().collect()
        }
        Quorum::Over => panic!("a quorum the file has no sets for"),
    }
}

/// `ways` as a set, whatever order it stands in.
fn ways_of(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .expect("ways")
        .iter()
        .map(|p| {
            let sets: BTreeSet<BTreeSet<u8>> =
                serde_json::from_value(p["sets"].clone()).expect("sets");
            let mut locks: Vec<(String, i64)> =
                serde_json::from_value(p["locks"].clone()).expect("locks");
            locks.sort();
            format!("{locks:?} {sets:?}")
        })
        .collect()
}

/// Member `m` of `card` as the file writes it, with the fields `want` holds.
fn member(card: &Card, keys: &[[u8; 65]], network: Network, want: &Value) -> Value {
    let at = |i: usize| want["m"][i].as_u64().expect("a member");
    let (k, e, s) = (at(0) as usize, at(1), at(2) as usize);
    let shape: CardShape<'_> = card.shape(k).expect("the shape");
    let ev = shape.evaluator();
    let made = ev.member(e, s).expect("the member");
    let mut d = shape.descriptor().clone();
    d.tlv.pubkeys = Some(
        shape
            .seats()
            .iter()
            .enumerate()
            .map(|(j, seat)| {
                (
                    j as u8,
                    md_codec::AccountKey::with_unknown_parent(keys[usize::from(*seat)]),
                )
            })
            .collect(),
    );
    let addr: Vec<String> = match mr_codec::render::render_member(&d, &made, network) {
        Ok(r) => [(false, 0), (false, 7), (true, 0)]
            .into_iter()
            .map(|(change, i)| match r.address(change, i) {
                Ok(a) => a.to_string(),
                Err(e) => format!("no address: {e}"),
            })
            .collect(),
        Err(e) => vec![format!("no descriptor: {e}")],
    };
    let ways: Vec<Value> = if want["ways"].is_null() {
        Vec::new()
    } else {
        ev.member_key_sets(e, s)
            .expect("the paths")
            .iter()
            .map(|(p, q)| {
                let locks: BTreeSet<(&str, i64)> = p
                    .locks
                    .iter()
                    .map(|l| {
                        let kind = match l.kind {
                            LockKind::Height => "H",
                            LockKind::Time => "T",
                            LockKind::Blocks => "B",
                            LockKind::Seconds => "S",
                        };
                        (kind, l.value)
                    })
                    .collect();
                json!({"locks": locks, "sets": sets(q)})
            })
            .collect()
    };
    let waits: Vec<Vec<Option<i64>>> = if want["waits"].is_null() {
        Vec::new()
    } else {
        let n = shape.seats().len() as u32;
        [Rate::Fast, Rate::Nominal, Rate::Slow]
            .into_iter()
            .map(|rate| {
                let c = ev.member_count(e, s, rate, TIP).expect("the count");
                (0u32..1 << n)
                    .map(|mask| {
                        let have: BTreeSet<u8> =
                            (0..n as u8).filter(|i| (mask >> i) & 1 == 1).collect();
                        c.value(&have).map(|x| x as i64)
                    })
                    .collect()
            })
            .collect()
    };
    json!({"script": made.script, "valid": made.valid, "addr": addr, "ways": ways, "waits": waits})
}

#[test]
fn frozen_cards_keep_scripts_waits_and_addresses() {
    let text = include_str!("fixtures/frozen_cards.jsonl");
    let (mut cards, mut members, mut bad) = (0, 0, Vec::new());
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for line in text.lines() {
        let v: Value = serde_json::from_str(line).expect("a line");
        let name = format!("card {}", v["n"]);
        let network: Network = v["net"].as_str().expect("net").parse().expect("a network");
        let strings: Vec<String> =
            serde_json::from_value(v["strings"].clone()).expect("the strings");
        cards += 1;
        let card = match mr_codec::chunked::decode_strings(&strings, network) {
            Ok(c) => c,
            Err(e) => {
                bad.push(format!("{name}: no longer read: {e}"));
                continue;
            }
        };
        for (what, got) in [
            ("set_id", card.set_id().to_hex()),
            ("digest", card.digest().to_hex()),
        ] {
            if v[what] != json!(got) {
                bad.push(format!("{name}: {what} {} is now {got}", v[what]));
            }
        }
        match card.header.link {
            None => seen.insert("first card".into()),
            Some(CardLink::Successor { .. }) => seen.insert("successor".into()),
            Some(CardLink::Addendum { .. }) => seen.insert("addendum".into()),
        };
        if card.shape_count() > 1 {
            seen.insert("more shapes".into());
        }
        let keys: Vec<[u8; 65]> = v["keys"]
            .as_array()
            .expect("keys")
            .iter()
            .map(key_of)
            .collect();
        for want in v["members"].as_array().expect("members") {
            members += 1;
            let (k, s) = (
                want["m"][0].as_u64().expect("a shape") as usize,
                want["m"][2].as_u64().expect("a slot") as usize,
            );
            let table = match k {
                0 => &card.header.table,
                _ => &card.header.more_shapes[k - 1].table,
            };
            match table {
                SlotTable::Preset(id) if s > 0 => {
                    seen.insert(format!("preset {id}"));
                }
                SlotTable::Rows(rows) if s > 0 => {
                    for code in rows[s - 1].0.iter().filter_map(|op| op.opcode()) {
                        seen.insert(format!("opcode {code}"));
                    }
                }
                _ => {}
            }
            let got = member(&card, &keys, network, want);
            let mut differs = |what: &str, a: String, b: String| {
                if a != b {
                    bad.push(format!(
                        "{name}, member {}: {what} {a} is now {b}",
                        want["m"]
                    ));
                }
            };
            for what in ["script", "addr"] {
                differs(what, want[what].to_string(), got[what].to_string());
            }
            differs("valid", "true".into(), got["valid"].to_string());
            if !want["ways"].is_null() {
                let (a, b) = (ways_of(&want["ways"]), ways_of(&got["ways"]));
                differs("ways", format!("{a:?}"), format!("{b:?}"));
            }
            if !want["waits"].is_null() {
                differs("waits", want["waits"].to_string(), got["waits"].to_string());
            }
        }
    }
    assert_eq!((cards, members), (500, 2160), "the file is whole");
    // The file reaches what a card can say.
    let mut all: Vec<String> = (0..10).map(|c| format!("opcode {c}")).collect();
    all.extend(
        [
            "preset 1",
            "first card",
            "successor",
            "addendum",
            "more shapes",
        ]
        .map(String::from),
    );
    for x in all {
        assert!(seen.contains(&x), "no frozen member with {x}: {seen:?}");
    }
    assert!(
        bad.is_empty(),
        "{} differ:\n{}",
        bad.len(),
        bad[..bad.len().min(20)].join("\n")
    );
}
