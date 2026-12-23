//! M10b stage B: `--hot-on` (spec §5c "One hot device on several sets") and
//! the hot/cold guardrail across the given cards (spec §5c "Hot/cold
//! guardrail", both orders), the unconfirmed card's floor, `--retire-child`
//! blocking `--hot-on`, and the at-or-above invariant ("The latest card
//! carries the whole history").
//!
//! Parent `A13`: 24-word children K D E J L J E E J J A L A K A K.

use crate::m10b_common;

use m10b_common::m10a_common::*;
use m10b_common::*;
use mr_codec::Error;
use mr_codec::header::{AccountSeed, BundleEntry, Purpose};
use mr_codec::history::{self, ChildRef, HistoryCard, HotRequest, TakenBy};
use mr_codec::hot::{self, HotHistory, SeatKey};
use mr_codec::seeds::Seed;
use proptest::prelude::*;

const K: u8 = 10;

/// `--hot-on` each of `ids` beside `cards`.
fn hot_on(cards: Vec<HistoryCard>, ids: &[&str]) -> HotHistory {
    let mut h = history(cards);
    h.hot_on = ids.iter().map(|s| (*s).to_owned()).collect();
    h
}

/// This card's seats: B and C cold, the hot seat @2 holding `x`.
fn seats(x: &Seed) -> Vec<SeatKey> {
    let b = test_seed(1, "b");
    let c = test_seed(2, "c");
    [&b, &c, x]
        .iter()
        .map(|s| SeatKey {
            letter: Some(s.letter()),
            fingerprint: Some(s.master_fingerprint()),
            ..SeatKey::default()
        })
        .collect()
}

// ------------------------------------------------------------------ --hot-on

/// Spec §5c: `--hot-on <set-id>` "must also be given as `--sibling` or
/// `--bundle-card`", and `create` checks on that card that the seat the
/// child fills there passes the hot-seat test; with it there is no search.
#[test]
fn m10b_hoton_card_given_and_test() {
    let p = parent();
    let e = plan(
        &p,
        W24,
        &hot_on(vec![card("S", &p, W24, 1, Fp::Real)], &["T"]),
    )
    .unwrap_err();
    assert_eq!(e, Error::HotOnCardNotGiven("T".into()));
    assert_eq!(
        e.to_string(),
        "`--hot-on T` names a card that is not given: give set T as `--sibling` or `--bundle-card` too"
    );
    // Its hot seat fails the test on its template.
    let mut s = card("S", &p, W24, 1, Fp::Real);
    s.hot_seat_rule = Some(3);
    let e = plan(&p, W24, &hot_on(vec![s], &["S"])).unwrap_err();
    assert_eq!(
        e,
        Error::HotOnSeatFailsTest {
            id: "S".into(),
            seat: 2,
            rule: 3
        }
    );
    assert_eq!(
        e.to_string(),
        format!(
            "set S's seat @2, which its hot child fills, fails the hot-seat test (rule 3): {}",
            hot::rule_text(3)
        )
    );
    // A card with no hot seat.
    let mut c = cheap_card("S", &p, W24, 1);
    c.owner_own = true;
    let e = plan(&p, W24, &hot_on(vec![c], &["S"])).unwrap_err();
    assert_eq!(e, Error::HotOnNoHotSeat("S".into()));
    assert_eq!(
        e.to_string(),
        "set S has no hot seat (no child entry whose child letter is a seat's letter there): `--hot-on` names a card whose hot seat this device's child fills"
    );
    // A decoded card passes: the child it names, no search.
    let c3 = child(&p, W24, 3);
    let k = decoded_card(&c3, 3);
    let id = k.set_id.clone();
    let pl = plan(&p, W24, &hot_on(vec![k], &[&id])).unwrap();
    assert!(!pl.from_search);
    assert_eq!(pl.child, retire("A/24/3"));
    assert_eq!(pl.hot_on, vec![id]);
    assert!(pl.seed.as_ref().unwrap().same_seed(&c3));
    // No floor print and no hint beside `--hot-on`.
    assert!(pl.prints.is_empty(), "{:?}", pl.prints);
}

/// Spec §5c: "refuses, with no override, when that child's letter is not
/// free on this card", naming what takes it.
#[test]
fn m10b_hoton_letter_not_free_refused() {
    let p = parent();
    let h = hot_on(vec![card("S", &p, W24, 1, Fp::Real)], &["S"]);
    // 24/1 is D (3).
    let r = HotRequest {
        taken: vec![(3, TakenBy::Seat(1))],
        ..req(&p, W24)
    };
    let e = history::plan_hot_child(&r, &h).unwrap_err();
    assert_eq!(
        e.to_string(),
        "hot child 24/1's letter D is seat @1's on this card: choose a cold seed of another letter for that seat, or drop `--hot-on`"
    );
    let entry = BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 3,
            child: None,
        },
        purpose: Purpose::Bip84,
        account: 0,
    };
    let r = HotRequest {
        taken: vec![(3, TakenBy::Entry(entry))],
        ..req(&p, W24)
    };
    assert_eq!(
        history::plan_hot_child(&r, &h).unwrap_err(),
        Error::HotOnLetterNotFree {
            words: 24,
            index: 1,
            letter: 'D',
            what: "lettered entry D:84:0's".into()
        }
    );
    // Another letter taken: no refusal.
    let r = HotRequest {
        taken: vec![(4, TakenBy::Seat(1))],
        ..req(&p, W24)
    };
    assert_eq!(history::plan_hot_child(&r, &h).unwrap().child.index, 1);
}

/// Spec §5c: `--hot-on` refuses when its child "is **not the child at the
/// floor**": its index must equal the history floor of its parent.
#[test]
fn m10b_hoton_not_at_floor_refused() {
    let p = parent();
    let s = card("S", &p, W24, 1, Fp::Real);
    // At the history floor: passes.
    assert_eq!(
        plan(&p, W24, &hot_on(vec![s.clone()], &["S"]))
            .unwrap()
            .child
            .index,
        1
    );
    // Below it, by a newer card.
    let h = hot_on(vec![s.clone(), card("T", &p, W24, 3, Fp::Real)], &["S"]);
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnNewerChild { .. })
    ));
    // Below it, by a `--retire-child`.
    let mut h = hot_on(vec![s.clone()], &["S"]);
    h.retire = vec![retire("A/24/2")];
    assert!(matches!(plan(&p, W24, &h), Err(Error::HotOnRetired { .. })));
    // An older card below it changes nothing.
    let h = hot_on(vec![card("R", &p, W24, 0, Fp::Real), s], &["S"]);
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!(pl.floors.history_floor, Some(1));
}

/// Spec §5c: the newer-child refusal, and its "shares index" form for the
/// other length at the same index.
#[test]
fn m10b_hoton_newer_child_refused() {
    let p = parent();
    let s = card("S", &p, W24, 1, Fp::Real);
    let h = hot_on(vec![s.clone(), card("T", &p, W12, 4, Fp::Real)], &["S"]);
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e.to_string(),
        "set T's hot child 12/4 is newer than set S's hot child 24/1: set S's device is not seed A's newest hot device and cannot serve a new set; let the search take a new child"
    );
    // The owner's own card counts as confirmed.
    let mut t = cheap_card("T", &p, W24, 2);
    t.owner_own = true;
    let h = hot_on(vec![s.clone(), t], &["S"]);
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnNewerChild { .. })
    ));
    // The same index at the other length.
    let h = hot_on(vec![s.clone(), card("T", &p, W12, 1, Fp::Real)], &["S"]);
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e.to_string(),
        "set T's hot child 12/1 shares index 1 with set S's hot child 24/1: set S's device is not seed A's newest hot device and cannot serve a new set; let the search take a new child"
    );
    // The newest is named when several are newer.
    let h = hot_on(
        vec![
            s,
            card("T", &p, W24, 3, Fp::Real),
            card("U", &p, W24, 5, Fp::Real),
            card("V", &p, W12, 5, Fp::Real),
        ],
        &["S"],
    );
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnNewerChild { newer, .. }) if newer == "U"
    ));
}

/// Spec §5c: a retired child at or above the `--hot-on` card's index
/// refuses it ("… is at or below child <len′>/<i′> named by
/// `--retire-child`"); a compromised card's child there too.
#[test]
fn m10b_hoton_retired_refused() {
    let p = parent();
    let s = card("S", &p, W24, 1, Fp::Real);
    for r in ["A/24/3", "A/12/3", "A/12/1"] {
        let mut h = hot_on(vec![s.clone()], &["S"]);
        h.retire = vec![retire(r)];
        assert!(
            matches!(plan(&p, W24, &h), Err(Error::HotOnRetired { .. })),
            "{r}"
        );
    }
    let mut h = hot_on(vec![s.clone()], &["S"]);
    h.retire = vec![retire("A/24/3")];
    assert_eq!(
        plan(&p, W24, &h).unwrap_err().to_string(),
        "set S's hot child 24/1 is at or below child 24/3 named by `--retire-child`: if set S's hot device was ever lost or stolen, this is the thief's key"
    );
    // A retirement below it does not refuse.
    let mut h = hot_on(vec![s.clone()], &["S"]);
    h.retire = vec![retire("A/24/0")];
    assert!(plan(&p, W24, &h).is_ok());
    // Another card with the same child, compromised: retired at its index.
    let mut h = hot_on(vec![s, card("C", &p, W24, 1, Fp::Real)], &["S"]);
    h.compromised = vec!["C".into()];
    assert_eq!(
        plan(&p, W24, &h).unwrap_err().to_string(),
        "set S's hot child 24/1 is at or below the hot child 24/1 of compromised set C: if set S's hot device was ever lost or stolen, this is the thief's key"
    );
}

/// Spec §5c: `--hot-on` naming a card given with `--compromised` is
/// refused with no override.
#[test]
fn m10b_hoton_compromised_refused() {
    let p = parent();
    let mut h = hot_on(vec![card("S", &p, W24, 1, Fp::Real)], &["S"]);
    h.compromised = vec!["S".into()];
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(e, Error::HotOnCompromised("S".into()));
    assert_eq!(
        e.to_string(),
        "set S is compromised: its hot child is the thief's key; never pass `--hot-on S`"
    );
}

/// Spec §5c: "An unconfirmed card that is not the owner's own raises only
/// the search's floor, not the history floor, so it blocks no `--hot-on`."
#[test]
fn m10b_floor_unconfirmed_search_only() {
    let p = parent();
    let s = card("S", &p, W24, 1, Fp::Real);
    let u = card("U", &p, W24, 5, Fp::None);
    let pl = plan(&p, W24, &hot_on(vec![s.clone(), u.clone()], &["S"])).unwrap();
    assert_eq!(pl.child.index, 1);
    assert_eq!(
        (pl.floors.floor, pl.floors.history_floor),
        (Some(5), Some(1))
    );
    // The search still takes its floor: 24/6.
    assert_eq!(
        plan(&p, W24, &history(vec![s.clone(), u.clone()]))
            .unwrap()
            .child
            .index,
        6
    );
    // Claimed as the owner's own, it blocks `--hot-on S`.
    let mut u = u;
    u.owner_own = true;
    assert!(matches!(
        plan(&p, W24, &hot_on(vec![s, u], &["S"])),
        Err(Error::HotOnNewerChild { .. })
    ));
}

/// Spec §5c: "A given card whose child entry names **the same child** …
/// refuses nothing here; when that child fills its hot seat, the hot/cold
/// guardrail above refuses until that card is named as well".
#[test]
fn m10b_hoton_same_child_name_too() {
    let p = parent();
    let x = child(&p, W24, 1);
    let s = card("S", &p, W24, 1, Fp::Real);
    let t = card("T", &p, W24, 1, Fp::Real);
    let h = hot_on(vec![s.clone(), t.clone()], &["S"]);
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!(pl.child.index, 1, "T is at the floor too");
    let e =
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &pl.child)), &h).unwrap_err();
    assert_eq!(e, Error::HotOnSameChildNameToo("T".into()));
    assert_eq!(
        e.to_string(),
        "set T's hot seat is this same child: name it with `--hot-on T` too"
    );
    let h = hot_on(vec![s, t], &["S", "T"]);
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!(pl.hot_on, vec!["S".to_owned(), "T".to_owned()]);
    assert_eq!(
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &pl.child)), &h),
        Ok(Vec::new())
    );
}

/// Spec §5c (r22 M6): `--hot-child`'s letter or length differing from the
/// `--hot-on` card's hot entry is refused.
#[test]
fn m10b_hoton_letter_length_mismatch_refused() {
    let p = parent();
    let h = hot_on(vec![card("S", &p, W12, 1, Fp::Real)], &["S"]);
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e.to_string(),
        "set S's hot child is A/12/1, but `--hot-child A:24` names seed A's 24-word children: `--hot-on` takes that card's child as it is"
    );
    // Another parent's child: seed B's card named under `--hot-child A`.
    let b = test_seed(1, "b");
    let mut h = hot_on(vec![card("S", &b, W24, 1, Fp::Real)], &["S"]);
    h.first_hot_child = Some(A);
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnLetterLengthMismatch { entry, letter: 'A', .. }) if entry == "B/24/1"
    ));
}

/// Spec §5c (r22 M6): a derived child whose key at the other card's hot
/// seat is not that card's key is refused: "seed <L> is not the parent of
/// set <id>'s hot child".
#[test]
fn m10b_hoton_parent_mismatch_refused() {
    let p = parent();
    let mut h = hot_on(vec![card("S", &p, W24, 1, Fp::Wrong)], &["S"]);
    h.first_hot_child = Some(A);
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e,
        Error::HotOnParentMismatch {
            letter: 'A',
            id: "S".into()
        }
    );
    assert_eq!(
        e.to_string(),
        "seed A is not the parent of set S's hot child: give that card's parent seed"
    );
    // By xpub.
    let mut s = card("S", &p, W24, 1, Fp::None);
    s.xpubs[2] = Some(
        child(&p, W24, 2)
            .xpub_at(&hot_path(), mr_codec::Network::Testnet)
            .unwrap(),
    );
    let mut h = hot_on(vec![s], &["S"]);
    h.first_hot_child = Some(A);
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnParentMismatch { .. })
    ));
    // Confirmed by xpub: passes.
    let mut s = card("S", &p, W24, 1, Fp::None);
    s.xpubs[2] = Some(
        child(&p, W24, 1)
            .xpub_at(&hot_path(), mr_codec::Network::Testnet)
            .unwrap(),
    );
    assert!(plan(&p, W24, &hot_on(vec![s], &["S"])).is_ok());
}

/// Spec §5c (r22 M6): with neither `--sibling-keys` nor a TLV fingerprint,
/// "cannot confirm the hot child of set <id>: pass its `--sibling-keys`";
/// an owner's-own answer never admits one.
#[test]
fn m10b_hoton_cannot_confirm_refused() {
    let p = parent();
    let mut s = card("S", &p, W24, 1, Fp::None);
    s.owner_own = true;
    let e = plan(&p, W24, &hot_on(vec![s], &["S"])).unwrap_err();
    assert_eq!(e, Error::HotOnCannotConfirm("S".into()));
    assert_eq!(
        e.to_string(),
        "cannot confirm the hot child of set S: pass its `--sibling-keys`"
    );
}

/// Spec §5c (r22 M6): two `--hot-on` cards whose hot entries name
/// different children are refused.
#[test]
fn m10b_hoton_conflicting_cards_refused() {
    let p = parent();
    let h = hot_on(
        vec![
            card("S", &p, W24, 1, Fp::Real),
            card("T", &p, W24, 2, Fp::Real),
        ],
        &["S", "T"],
    );
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e,
        Error::HotOnConflicting {
            a: "S".into(),
            a_child: "A/24/1".into(),
            b: "T".into(),
            b_child: "A/24/2".into()
        }
    );
    assert_eq!(
        e.to_string(),
        "`--hot-on S` and `--hot-on T` name different hot children, A/24/1 and A/24/2: a device holds one child, so name only the cards that share it"
    );
}

/// Spec §5c: `--retire-child` "has one effect a card lacks, on purpose: a
/// child it names is retired, so a `--hot-on` card whose child is **at**
/// that index is refused, where a card at that index would leave it at the
/// floor".
#[test]
fn m10b_retire_child_blocks_hoton_at_index() {
    let p = parent();
    let s = card("S", &p, W24, 2, Fp::Real);
    let mut h = hot_on(vec![s.clone()], &["S"]);
    h.retire = vec![retire("A/24/2")];
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::HotOnRetired {
            id: "S".into(),
            child: "24/2".into(),
            retired: "24/2".into()
        }
    );
    // A card at that index (the same child) leaves it at the floor.
    let h = hot_on(vec![s.clone(), card("T", &p, W24, 2, Fp::Real)], &["S"]);
    assert_eq!(plan(&p, W24, &h).unwrap().child.index, 2);
    // The floor is the same either way.
    let mut r = history(vec![s]);
    r.retire = vec![retire("A/24/2")];
    assert_eq!(history::floors(&p, &r).unwrap().history_floor, Some(2));
}

// ---------------------------------------------------- the cross-card guardrail

/// Spec §5c: a hot seed that is the seed of a cold seat of a given card,
/// by master fingerprint or `--sibling-keys`, is refused with no override,
/// `--hot-on` included.
#[test]
fn m10b_hotcold_cross_card_refused() {
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let mut g = HistoryCard::new("G", &[I, K, P]);
    g.fingerprints[1] = Some(x.master_fingerprint());
    let h = history(vec![g.clone()]);
    let e = history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &h).unwrap_err();
    assert_eq!(
        e,
        Error::HotChildOnSiblingSeat {
            words: 24,
            index: 0,
            parent: 'A',
            id: "G".into(),
            seat: 1
        }
    );
    assert_eq!(
        e.to_string(),
        "hot child 24/0 of seed A fills set G's seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`"
    );
    // By `--sibling-keys` xpub at the seat's origin path.
    let mut g2 = HistoryCard::new("G", &[I, K, P]);
    let path: bitcoin::bip32::DerivationPath = "m/270028'/1'/1'".parse().unwrap();
    g2.paths = vec![
        "m/270028'/1'/0'".parse().unwrap(),
        path.clone(),
        "m/270028'/1'/2'".parse().unwrap(),
    ];
    g2.xpubs[1] = Some(x.xpub_at(&path, mr_codec::Network::Testnet).unwrap());
    assert!(matches!(
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &history(vec![g2])),
        Err(Error::HotChildOnSiblingSeat { seat: 1, .. })
    ));
    // `--hot-on G` does not cover a cold seat.
    let mut h = history(vec![g]);
    h.hot_on = vec!["G".into()];
    assert!(history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &h).is_err());
    // Another seed on that seat: nothing.
    let mut g3 = HistoryCard::new("G", &[I, K, P]);
    g3.fingerprints[1] = Some(test_seed(K, "k").master_fingerprint());
    assert_eq!(
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &history(vec![g3])),
        Ok(Vec::new())
    );
}

/// Spec §5c: when only the letter matches and no fingerprint decides, the
/// forward order prints.
#[test]
fn m10b_hotcold_cross_card_letter_warn() {
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let g = HistoryCard::new("G", &[I, K, P]);
    assert_eq!(
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &history(vec![g])),
        Ok(vec![
            "the hot child's letter K fills set G's seat @1: if that seat's seed is this child's words, stop, since the hot device's loss would compromise set G (§7a)"
                .to_owned()
        ])
    );
}

/// Spec §5c "or, with `--seeds`, as the same seed" (FOLLOWUPS
/// `mr-m13a-forward-seeds-route`, errata E47): where no fingerprint or
/// `--sibling-keys` xpub decides a given card's seat of the hot child's
/// letter, a given seed of that letter decides it: the child's own words
/// are refused as on a decided seat, another seed silences the letter-only
/// print, and a derived child in the list is no given seed.
#[test]
fn m10b_hotcold_cross_card_forward_seeds_route() {
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let g = HistoryCard::new("G", &[I, K, P]);
    let h = history(vec![g]);
    let words = x.words_text();
    let opts = mr_codec::seeds::SeedOptions::default();
    let same = mr_codec::seeds::read_seeds(&[words.as_str()], &opts).unwrap();
    let same = &same.seeds[0];
    assert!(same.child_of().is_none() && same.same_seed(&x));
    assert!(matches!(
        history::cross_card_guard_given(
            &seats(&x),
            &[],
            &[same],
            Some(2),
            Some((mr_codec::history::HotKeys::Seed(&x), &c)),
            &h
        ),
        Err(Error::HotChildOnSiblingSeat { seat: 1, .. })
    ));
    let other = test_seed(K, "k");
    assert_eq!(other.letter(), K);
    assert_eq!(
        history::cross_card_guard_given(
            &seats(&x),
            &[],
            &[&other],
            Some(2),
            Some((mr_codec::history::HotKeys::Seed(&x), &c)),
            &h
        ),
        Ok(Vec::new())
    );
    // The derived child itself is not a given seed: the print stands.
    assert_eq!(
        history::cross_card_guard_given(
            &seats(&x),
            &[],
            &[&x],
            Some(2),
            Some((mr_codec::history::HotKeys::Seed(&x), &c)),
            &h
        )
        .unwrap()
        .len(),
        1
    );
    // With no given seed, `cross_card_guard` is the same call.
    assert_eq!(
        history::cross_card_guard_given(
            &seats(&x),
            &[],
            &[],
            Some(2),
            Some((mr_codec::history::HotKeys::Seed(&x), &c)),
            &h
        ),
        history::cross_card_guard(&seats(&x), &[], Some(2), Some((&x, &c)), &h)
    );
}

/// Spec §5c (r29 M-2, r30 M-3): a seed of this card whose master
/// fingerprint matches the hot child a given card's child entry names is
/// refused with no override.
#[test]
fn m10b_hotcold_reverse_refused() {
    let p = parent();
    let x = child(&p, W24, 0);
    let s = card("S", &p, W24, 0, Fp::Real);
    // This card: seed K (the child's words) cold at @0, no hot seat.
    let mut mine = seats(&test_seed(3, "d"));
    mine[0].letter = Some(x.letter());
    mine[0].fingerprint = Some(x.master_fingerprint());
    let e = history::cross_card_guard(&mine, &[], None, None, &history(vec![s])).unwrap_err();
    assert_eq!(
        e,
        Error::SeedIsSiblingHotChild {
            letter: 'K',
            id: "S".into(),
            words: 24,
            index: 0
        }
    );
    assert_eq!(
        e.to_string(),
        "seed K is set S's hot child 24/0: a BIP-85 child may fill only the hot seat"
    );
}

/// Spec §5c (r29 M-2, r30 M-3; review M10b I-1): the reverse order is
/// refused, with no override, when the child's key comes from the given
/// card's `--sibling-keys` rather than its Fingerprints TLV: this card's
/// cold seed, derived at that card's hot-seat path, is the child's xpub.
#[test]
fn m10b_hotcold_reverse_sibling_keys_refused() {
    let p = parent();
    let x = child(&p, W24, 0);
    // S: no Fingerprints TLV; its `--sibling-keys` give the hot seat's xpub.
    let mut s = card("S", &p, W24, 0, Fp::None);
    s.xpubs[2] = Some(x.xpub_at(&hot_path(), mr_codec::Network::Testnet).unwrap());
    // This card: seed K (the child's words) cold at @0, no hot seat.
    let mut mine = seats(&test_seed(3, "d"));
    mine[0].letter = Some(x.letter());
    mine[0].fingerprint = Some(x.master_fingerprint());
    let e = history::cross_card_guard(
        &mine,
        &[Some(&x), None, None],
        None,
        None,
        &history(vec![s.clone()]),
    )
    .unwrap_err();
    assert_eq!(
        e,
        Error::SeedIsSiblingHotChild {
            letter: 'K',
            id: "S".into(),
            words: 24,
            index: 0
        }
    );
    // Another seed of letter K at @0: the xpub decides it is not the
    // child, so neither a refusal nor the letter-only print.
    let other = test_seed(K, "k");
    mine[0].fingerprint = Some(other.master_fingerprint());
    assert_eq!(
        history::cross_card_guard(
            &mine,
            &[Some(&other), None, None],
            None,
            None,
            &history(vec![s.clone()])
        ),
        Ok(Vec::new())
    );
    // No seed for @0 (a plate): nothing to derive, the letter-only print.
    assert_eq!(
        history::cross_card_guard(&mine, &[None, None, None], None, None, &history(vec![s]))
            .unwrap()
            .len(),
        1
    );
}

/// Spec §5c: the reverse order's letter-only print.
#[test]
fn m10b_hotcold_reverse_letter_warn() {
    let p = parent();
    let x = child(&p, W24, 0);
    let mut mine = seats(&test_seed(3, "d"));
    mine[0].letter = Some(x.letter());
    mine[0].fingerprint = Some(test_seed(K, "k").master_fingerprint());
    // No fingerprint for the child on S.
    let mut s = card("S", &p, W24, 0, Fp::None);
    let line = |dev: &str| {
        format!(
            "seed K has the letter of set S's hot child 24/0: if these are that child's words, stop, since {dev}'s loss would compromise this set"
        )
    };
    assert_eq!(
        history::cross_card_guard(&mine, &[], None, None, &history(vec![s.clone()])),
        Ok(vec![line("its hot device")])
    );
    s.device = Some("phone P".into());
    assert_eq!(
        history::cross_card_guard(&mine, &[], None, None, &history(vec![s])),
        Ok(vec![line("device phone P")])
    );
    // This seat's fingerprint unknown, the child's known: the letter only.
    mine[0].fingerprint = None;
    assert_eq!(
        history::cross_card_guard(
            &mine,
            &[],
            None,
            None,
            &history(vec![card("S", &p, W24, 0, Fp::Real)])
        ),
        Ok(vec![line("its hot device")])
    );
    // Both known and different: nothing.
    mine[0].fingerprint = Some(test_seed(K, "k").master_fingerprint());
    assert_eq!(
        history::cross_card_guard(
            &mine,
            &[],
            None,
            None,
            &history(vec![card("S", &p, W24, 0, Fp::Real)])
        ),
        Ok(Vec::new())
    );
}

// ------------------------------------------------------------- the invariant

/// One generated given card: (length 24?, index, fingerprint kind, owner's
/// own, compromised, cheap-wallet only).
type GenCard = (bool, u32, u8, bool, bool, bool);

fn gen_card() -> impl Strategy<Value = GenCard> {
    (
        any::<bool>(),
        0u32..16,
        0u8..3,
        any::<bool>(),
        prop::bool::weighted(0.2),
        prop::bool::weighted(0.2),
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    /// Spec §5c "**The latest card carries the whole history**": every
    /// child `create` issues is at or above the history floor of its
    /// inputs, strictly above the floor when the search takes it, and
    /// never a retired child; `--hot-on` takes only the child at the
    /// history floor.
    #[test]
    fn m10b_floor_invariant_at_or_above(
        cards in prop::collection::vec(gen_card(), 0..4),
        retired in prop::collection::vec((any::<bool>(), 0u32..16), 0..2),
        first in any::<bool>(),
        hot_on_pick in prop::option::of(0usize..4),
        taken in prop::collection::btree_set(0u8..16, 0..6),
        want24 in any::<bool>(),
    ) {
        let p = parent();
        let len = |b: bool| if b { W24 } else { W12 };
        let mut h = HotHistory::none();
        for (n, (l24, i, fp, own, comp, cheap)) in cards.iter().enumerate() {
            let id = format!("S{n}");
            let mut k = if *cheap {
                cheap_card(&id, &p, len(*l24), *i)
            } else {
                card(&id, &p, len(*l24), *i, [Fp::Real, Fp::None, Fp::Wrong][usize::from(*fp)])
            };
            k.owner_own = *own;
            if *comp {
                h.compromised.push(id.clone());
            }
            h.cards.push(k);
        }
        h.retire = retired
            .iter()
            .map(|(l24, i)| ChildRef { parent: A, length: len(*l24), index: *i })
            .collect();
        if first {
            h.first_hot_child = Some(A);
        }
        if let Some(n) = hot_on_pick.filter(|n| *n < h.cards.len()) {
            h.hot_on = vec![format!("S{n}")];
        }
        let r = HotRequest {
            taken: taken.iter().map(|l| (*l, TakenBy::Seat(0))).collect(),
            ..req(&p, len(want24))
        };
        if let Ok(pl) = history::plan_hot_child(&r, &h) {
            let f = history::floors(&p, &h).unwrap();
            prop_assert!(pl.child.index < 16);
            if let Some(hf) = f.history_floor {
                prop_assert!(pl.child.index >= hf, "{} below the history floor {hf}", pl.child.index);
            }
            if pl.from_search {
                if let Some(fl) = f.floor {
                    prop_assert!(pl.child.index > fl);
                }
            } else {
                prop_assert_eq!(Some(pl.child.index), f.history_floor);
            }
            for ret in &f.retired {
                prop_assert!(pl.child.index > ret.child.index, "a retired child is never issued");
            }
        }
    }
}

/// Spec §5c as folded by E44 (master `6b0e7d1`; M11 review fold check
/// (b)): "A child at or below the child of a card given with
/// `--compromised` is refused too: when that card's child is newer or
/// shares the index, by the \"is newer than\" or \"shares index\" text
/// above, since such a card is a history input; when it is this same
/// child … with \"set <id>'s hot child … of compromised set <id′> …\"".
#[test]
fn m10b_hoton_compromised_newer_or_shared_index_texts() {
    let p = parent();
    let s = card("S", &p, W24, 1, Fp::Real);
    // Newer: the newer-child text, not the compromised one.
    let mut h = hot_on(vec![s.clone(), card("C", &p, W24, 3, Fp::Real)], &["S"]);
    h.compromised = vec!["C".into()];
    let e = plan(&p, W24, &h).unwrap_err();
    assert!(
        matches!(e, Error::HotOnNewerChild { ref newer, .. } if newer == "C"),
        "{e:?}"
    );
    assert!(e.to_string().contains("is newer than"), "{e}");
    // The same index at the other length: the shares-index text.
    let mut h = hot_on(vec![s.clone(), card("C", &p, W12, 1, Fp::Real)], &["S"]);
    h.compromised = vec!["C".into()];
    let e = plan(&p, W24, &h).unwrap_err();
    assert!(
        matches!(e, Error::HotOnSharesIndex { ref other, .. } if other == "C"),
        "{e:?}"
    );
    // The same child: the compromised text alone.
    let mut h = hot_on(vec![s, card("C", &p, W24, 1, Fp::Real)], &["S"]);
    h.compromised = vec!["C".into()];
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::HotOnRetiredCompromised { .. })
    ));
}

/// Spec §5c as folded by E44 (M11 review fold check (a)): "A mismatch the
/// Fingerprints TLV or `--sibling-keys` route decides prints nothing;
/// derivation from the parent refuses a match but silences no print". The
/// guard takes no parent: with the parent seed seated elsewhere on this
/// card and neither route available for the child, a seat of the child's
/// letter still gets the letter-only print.
#[test]
fn m10b_hotcold_reverse_parent_silences_no_print() {
    let p = parent();
    let x = child(&p, W24, 0);
    let mut mine = seats(&test_seed(3, "d"));
    mine[0].letter = Some(x.letter());
    mine[0].fingerprint = None;
    mine[1].letter = Some(p.letter());
    mine[1].fingerprint = Some(p.master_fingerprint());
    // S: no Fingerprints TLV and no `--sibling-keys`.
    let s = card("S", &p, W24, 0, Fp::None);
    let lines = history::cross_card_guard(
        &mine,
        &[None, Some(&p), None],
        None,
        None,
        &history(vec![s]),
    )
    .unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("seed K has the letter of set S's hot child 24/0"));
}

/// Spec §5c as folded by E44: "When only the letter matches, on a seat
/// other than the hot seat of a card `--hot-on` names, and neither a
/// fingerprint nor a `--sibling-keys` xpub decides, it prints …": the
/// named card's hot seat is exempt from the letter-only print.
#[test]
fn m10b_hotcold_forward_letter_print_hot_on_exempt() {
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let s = card("S", &p, W24, 0, Fp::None);
    let hot = s.hot_seat().expect("a hot seat");
    assert_eq!(s.seat_letters[usize::from(hot)], x.letter());
    // Not named: the letter-only print for its hot seat.
    let lines = history::cross_card_guard(
        &seats(&x),
        &[],
        Some(2),
        Some((&x, &c)),
        &history(vec![s.clone()]),
    )
    .unwrap();
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&format!("fills set S's seat @{hot}"))),
        "{lines:?}"
    );
    // Named by `--hot-on`: no print for that seat.
    let lines = history::cross_card_guard(
        &seats(&x),
        &[],
        Some(2),
        Some((&x, &c)),
        &hot_on(vec![s], &["S"]),
    )
    .unwrap();
    assert!(
        !lines
            .iter()
            .any(|l| l.contains(&format!("fills set S's seat @{hot}"))),
        "{lines:?}"
    );
}
