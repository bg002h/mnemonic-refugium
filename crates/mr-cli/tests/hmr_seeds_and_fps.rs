//! `create --addendum-to` given the seed of a seat its shapes do not use, and
//! the fingerprints `upgrade`'s witness and `verify --against` compare (errata
//! E-HMA-4 to E-HMA-6). Public test seeds, testnet only.

use crate::fj1_common::{
    A_ROLES, HN_ROLES, a_args, create, err as err_, hn, key, n, out, roles, s, shapes, word1, words,
};
use crate::jf8_e_pr69::{card_fp, full, text};
use crate::jf8_f_pr70::{DEAD, fp_a};
use crate::m11_common::{code, mr, seeds_arg};
use crate::m13b_common::{self, Up, W};

#[test]
fn hmr_addendum_takes_the_hot_parents_seed() {
    // HN's hot seat @2 holds seed B's child; the addendum does not use it.
    let base = hn();
    let args = |seeds: &str| {
        let mut a = s(&[
            "--addendum-to",
            &base.value(),
            "--no-other-addenda",
            "--shapes",
            &shapes(&["wsh(multi(2,@0,@3))"]),
            "--word1",
            &format!("@3={}", word1('G', 3)),
        ]);
        if !seeds.is_empty() {
            a.extend(s(&["--seeds", seeds]));
        }
        a.push("--keys".to_owned());
        a.extend([key('B', 0, 0), key('G', 3, 0)]);
        a.extend(roles(&[HN_ROLES[0], HN_ROLES[1], "dan=cosigner:G"]));
        // Seat @0 spends alone on HN and is in this quorum (E-CMP-4).
        a.push("--hot-cold-seed".to_owned());
        a
    };
    let without = create(&args(&words('G', 3)));
    let with = create(&args(&[words('B', 0), words('G', 3)].join(",")));
    assert_eq!(with.strings, without.strings);
    // The addendum, checked by the parent's seed, as its kit prints it.
    let mut v = s(&["verify"]);
    v.extend(with.strings.iter().cloned());
    v.extend(s(&["--card", &base.value(), "--network", "testnet"]));
    v.extend(s(&["--seeds", &[words('B', 0), words('G', 3)].join(",")]));
    let o = mr(&v);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err_(&o));
}

#[test]
fn hmr_addendum_takes_the_seed_of_an_unused_seat() {
    let base = n();
    let without = create(&a_args(&base, &[]));
    // Seat @2, seed F's, is in no shape of this addendum.
    let all = [words('B', 0), words('F', 2)].join(",");
    let with = create(&a_args(&base, &["--seeds", &all]));
    assert_eq!(with.strings, without.strings);
    assert_eq!(A_ROLES.len(), 4);
}

fn witnessed(mut u: Up, d: &str) -> std::process::Output {
    u.witness = W::Raw(vec!["--witness-descriptor".into(), d.into()]);
    u.run()
}

/// Seat @0 mistyped `deadbeef` in the md1.
fn dead(mut u: Up) -> Up {
    u.fp_over.insert(0, Some(DEAD));
    u
}

fn unkeyed() -> Up {
    Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"])
}

fn unkeyed_dead() -> Up {
    let mut u = dead(unkeyed());
    let r = unkeyed().record(0);
    u.record_over.insert(0, format!("[deadbeef{}", &r[9..]));
    u
}

/// The honest descriptor with seat @0's key written one step below its path.
fn deeper(d: &str) -> String {
    let body = d.split('#').next().expect("a descriptor");
    let at = body.find("/2']").expect("the origin") + 4;
    let end = at + body[at..].find('/').expect("the key ends");
    let x: bitcoin::bip32::Xpub = body[at..end].parse().expect("an xpub");
    let step = [bitcoin::bip32::ChildNumber::from_normal_idx(0).unwrap()];
    let c = x
        .derive_pub(&bitcoin::secp256k1::Secp256k1::new(), &step)
        .unwrap();
    let out = body.replacen(&format!("/2']{x}/0/*"), &format!("/2'/0]{c}/*"), 1);
    assert_ne!(out, body);
    out
}

#[test]
fn hmr_witness_with_another_origin_is_compared() {
    let honest = full().wallet_descriptor(false);
    let other = honest
        .split('#')
        .next()
        .unwrap()
        .replacen("/48'/1'/0'/2'", "/48'/1'/7'/2'", 1);
    assert!(!honest.contains(&other));
    let seats = "seat @0: deadbeef on the card, 472e815c in the witness";
    for d in [&other, &deeper(&honest)] {
        for u in [dead(full()), unkeyed_dead()] {
            let o = witnessed(u, d);
            code(&o, 1);
            assert!(text(&o).contains(seats), "{}", text(&o));
            assert!(!text(&o).contains("card:"), "{}", text(&o));
        }
        // The right card with the same witness.
        let o = witnessed(full(), d);
        code(&o, 0);
        assert_eq!(card_fp(&o, 0), Some(fp_a()));
    }
}

#[test]
fn hmr_witness_that_shows_no_fingerprint_is_said() {
    let line = |i: u8, f: &str, flag: &str| {
        format!(
            "seat @{i}: master fingerprint {f} was not checked: the witness ({flag}) shows none for this key, so only the check by the seat's holder can find a wrong one"
        )
    };
    let has = |o: &std::process::Output, l: &str| text(o).lines().any(|x| x == l);
    let d = unkeyed().wallet_multipath();
    let bare = d.replace(&format!("[{}/48'/1'/0'/2']", fp_a()), "");
    let (a, b) = (fp_a().to_string(), "bb5fc9ca");
    let o = witnessed(unkeyed(), &bare);
    code(&o, 0);
    assert!(
        has(&o, &line(0, &a, "`--witness-descriptor`")),
        "{}",
        text(&o)
    );
    assert!(
        !has(&o, &line(1, b, "`--witness-descriptor`")),
        "{}",
        text(&o)
    );
    // A funded address shows none at all.
    let funded = "`--funded-address` at index 0 of the receive chain";
    let mut u = unkeyed();
    u.witness = W::Funded {
        index: 0,
        change: false,
    };
    let o = u.run();
    code(&o, 0);
    assert!(has(&o, &line(0, &a, funded)), "{}", text(&o));
    assert!(has(&o, &line(1, b, funded)), "{}", text(&o));
    // Compared, or proven by a seed: nothing to say.
    let u = unkeyed();
    let seed_a = seeds_arg(&[&u.owners[0]]);
    for o in [
        witnessed(unkeyed(), &d),
        witnessed(unkeyed().with(&["--seeds", &seed_a]), &bare),
        witnessed(full(), &bare),
    ] {
        code(&o, 0);
        assert!(
            !text(&o).contains("was not checked: the witness"),
            "{}",
            text(&o)
        );
    }
}

#[test]
fn hmr_witness_a_seed_disproves_is_said() {
    let d = full()
        .wallet_multipath()
        .replace(&fp_a().to_string(), "deadbeef");
    let u = full();
    let a = seeds_arg(&[&u.owners[0]]);
    let want = "warning: seat @0: the witness (`--witness-descriptor`) gives master fingerprint deadbeef for its key, but the seeds given here show that it is 472e815c, as this card declares: the wallet that gave the witness holds a wrong one, and a signer finds its key by it; correct it there";
    let o = witnessed(u.clone().with(&["--seeds", &a]), &d);
    code(&o, 0);
    assert!(
        crate::m11_common::err(&o).lines().any(|l| l == want),
        "{}",
        text(&o)
    );
    // The honest witness: no such line.
    let o = witnessed(u.with(&["--seeds", &a]), &full().wallet_multipath());
    code(&o, 0);
    assert!(
        !text(&o).contains("the wallet that gave the witness"),
        "{}",
        text(&o)
    );
}

#[test]
fn hmr_against_compares_both_fingerprints_of_one_key() {
    let against = |card: &[String], md1: Vec<String>| {
        let mut a = s(&["verify"]);
        a.extend(card.iter().cloned());
        a.extend(s(&["--network", "testnet", "--against", &md1.join(" ")]));
        mr(&a)
    };
    let refused = |o: &std::process::Output| {
        code(o, 1);
        let want = "member (0, 0) does not match the md1 card at seat @0: its fingerprint is deadbeef, the md1 card's 472e815c";
        assert!(text(o).contains(want), "{}", text(o));
        assert!(!text(o).contains("verify: passed"), "{}", text(o));
    };
    let partly = |mut u: Up| {
        u.keyed = vec![0];
        u.witness = W::Funded {
            index: 0,
            change: false,
        };
        u
    };
    // The card keys seat @0 only, the md1 both; then the other way round.
    let card = m13b_common::card_of(&partly(dead(full())).run());
    refused(&against(&card, full().md1()));
    let card = m13b_common::card_of(&dead(full()).run());
    refused(&against(&card, partly(full()).md1()));
    // The right card, partly keyed.
    let card = m13b_common::card_of(&partly(full()).run());
    let o = against(&card, full().md1());
    code(&o, 0);
}
