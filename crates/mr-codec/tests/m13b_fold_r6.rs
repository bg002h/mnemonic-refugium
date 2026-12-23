//! The M13b whole-diff review r6 fold, the library half
//! (`agent-reports/whole-diff-mr-M13b-r6.md`):
//!
//! - I-1: a given card whose `--sibling-keys` filled a path's
//!   undistinguished seats carries each such seat's candidate keys; the
//!   hot/cold guardrail (both orders) and parent confirmation read them.
//! - I-2: a declared `00000000` is no fingerprint in the history readers
//!   (the guardrail, both orders, and confirmation): the build's reading
//!   beside E29, for the spec thread (errata E47).
//!
//! Parent `A13`: 24-word children K D E J L J E E J J A L A K A K.

use crate::m10b_common;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m10b_common::m10a_common::*;
use m10b_common::*;
use mr_codec::Network;
use mr_codec::history::{self, HistoryCard, Standing};
use mr_codec::hot::SeatKey;
use mr_codec::seeds::Seed;

/// <the seat-key pointer> (spec §5c *If a seat's key is in doubt*).
const POINTER: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

const D: u8 = 3;
const K: u8 = 10;

/// Every seat's origin path on the given cards here.
fn at() -> DerivationPath {
    hot_path()
}

/// `s`'s xpub at [`at`].
fn key(s: &Seed) -> Xpub {
    s.xpub_at(&at(), Network::Testnet).unwrap()
}

/// `g` with every seat at [`at`] and seats `seats` filled, undistinguished,
/// by the keys of `by`.
fn filled(mut g: HistoryCard, seats: &[usize], by: &[&Seed]) -> HistoryCard {
    g.paths = vec![at(); g.seat_letters.len()];
    let keys: Vec<Xpub> = by.iter().map(|s| key(s)).collect();
    for &j in seats {
        g.candidates[j] = keys.clone();
    }
    g
}

/// This card: seats of letters B and C (cold, their fingerprints given)
/// and the hot seat @2.
fn this_card() -> Vec<SeatKey> {
    [1u8, 2, K]
        .iter()
        .map(|&l| SeatKey {
            letter: Some(l),
            ..SeatKey::default()
        })
        .collect()
}

fn text<T: std::fmt::Debug>(r: Result<T, mr_codec::Error>) -> String {
    match r {
        Ok(v) => panic!("not refused: {v:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn m13b_fold_r6_guard_filled_cold_seats_refused() {
    // Review r6 I-1: the hot child derives one of the keys that filled
    // seats @0 and @1, neither the card's hot seat (it has none): refused.
    // The seat is named when the letters leave one (seat @0 has the
    // child's letter), else every seat it may be.
    let p = parent();
    let x = child(&p, W24, 0);
    assert_eq!(x.letter(), K);
    let c = retire("A/24/0");
    let other = test_seed(P, "p");
    let g = filled(HistoryCard::new("G", &[K, P, D]), &[0, 1], &[&other, &x]);
    let h = history(vec![g]);
    assert_eq!(
        text(history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &h
        )),
        "hot child 24/0 of seed A fills set G's seat @0: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`"
    );
    let g = filled(HistoryCard::new("G", &[I, P, D]), &[0, 1], &[&x, &other]);
    let h = history(vec![g]);
    assert_eq!(
        text(history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &h
        )),
        "hot child 24/0 of seed A fills one of set G's seats @0 or @1, none of them its hot seat: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`"
    );
    // Keys that are not the child's decide "no": no letter-only print.
    let g = filled(
        HistoryCard::new("G", &[K, P, D]),
        &[0, 1],
        &[&other, &test_seed(K, "k")],
    );
    assert_eq!(
        history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &history(vec![g])
        ),
        Ok(Vec::new())
    );
}

#[test]
fn m13b_fold_r6_guard_filled_hot_seat_undecidable() {
    // Review r6 I-1: the keys that filled seats @1 and @2 include the hot
    // child's, and seat @2 is the card's hot seat: nothing tells which the
    // child fills, so it is refused as undecidable (ending with the seat-key pointer),
    // unless `--hot-on` names the card.
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let other = test_seed(P, "p");
    let g = filled(card("G", &p, W24, 0, Fp::None), &[1, 2], &[&other, &x]);
    assert_eq!(g.hot_seat(), Some(2));
    let h = history(vec![g.clone()]);
    assert_eq!(
        text(history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &h
        )),
        format!(
            "hot child 24/0 of seed A fills one of set G's seats @1 or @2 at one origin path, its hot seat @2 among them, and its `--sibling-keys` do not tell which: {}",
            POINTER
        )
    );
    let mut h = history(vec![g]);
    h.hot_on = vec!["G".into()];
    assert_eq!(
        history::cross_card_guard(&this_card(), &[], Some(2), Some((&x, &c)), &h),
        Ok(Vec::new())
    );
}

#[test]
fn m13b_fold_r6_guard_reverse_filled_hot_seat() {
    // Review r6 I-1, the reverse order: a given card whose hot seat @2
    // (child 24/1 of A, letter D) and seat @1 were filled undistinguished.
    // A seed of this card of letter D deriving one of those keys may be
    // that hot child: refused as undecidable. A seed of letter D deriving
    // neither, or a seed of another letter, is decided "no", with no
    // letter-only print.
    let p = parent();
    let kid = child(&p, W24, 1);
    assert_eq!(kid.letter(), D);
    let other = test_seed(P, "p");
    let g = filled(card("G", &p, W24, 1, Fp::None), &[1, 2], &[&other, &kid]);
    let h = history(vec![g]);
    let seats = |l: u8| {
        vec![SeatKey {
            letter: Some(l),
            ..SeatKey::default()
        }]
    };
    assert_eq!(
        text(history::cross_card_guard(
            &seats(D),
            &[Some(&kid)],
            None,
            None,
            &h
        )),
        format!(
            "seed D fills one of set G's seats @1 or @2 at one origin path, among them the seat of its hot child 24/1, and its `--sibling-keys` do not tell which: {}",
            POINTER
        )
    );
    let d = test_seed(D, "d");
    assert_eq!(
        history::cross_card_guard(&seats(D), &[Some(&d)], None, None, &h),
        Ok(Vec::new())
    );
    assert_eq!(
        history::cross_card_guard(&seats(P), &[Some(&other)], None, None, &h),
        Ok(Vec::new())
    );
}

#[test]
fn m13b_fold_r6_confirm_filled_hot_seat() {
    // Review r6 I-1 (`confirm`): the hot seat's key is one of the keys that
    // filled its path: the child among them leaves it unconfirmed; the
    // child among none of them disproves it.
    let p = parent();
    let kid = child(&p, W24, 1);
    let other = test_seed(P, "p");
    let g = filled(card("G", &p, W24, 1, Fp::None), &[1, 2], &[&other, &kid]);
    assert_eq!(history::confirm(&p, &g), Ok(Standing::Unconfirmed));
    let g = filled(
        card("G", &p, W24, 1, Fp::None),
        &[1, 2],
        &[&other, &test_seed(D, "d")],
    );
    assert_eq!(history::confirm(&p, &g), Ok(Standing::Disproved));
}

#[test]
fn m13b_fold_r6_zero_fingerprint_unknown_in_history() {
    // Review r6 I-2: a declared `00000000` decides nothing in the history
    // readers. Forward: a seat of the child's letter declaring it gets the
    // letter-only print. Confirmation: a hot seat declaring it is
    // unconfirmed, not disproved. Reverse: a hot seat declaring it leaves
    // a seat of the child's letter to the letter-only print.
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let mut g = HistoryCard::new("G", &[I, K, P]);
    g.fingerprints[1] = Some(Fingerprint::default());
    assert_eq!(
        history::cross_card_guard(&this_card(), &[], Some(2), Some((&x, &c)), &history(vec![g])),
        Ok(vec![
            "the hot child's letter K fills set G's seat @1: if that seat's seed is this child's words, stop, since the hot device's loss would compromise set G (§7a)"
                .to_owned()
        ])
    );
    let mut g = card("G", &p, W24, 1, Fp::None);
    g.fingerprints[2] = Some(Fingerprint::default());
    assert_eq!(history::confirm(&p, &g), Ok(Standing::Unconfirmed));
    let seat = vec![SeatKey {
        letter: Some(D),
        fingerprint: Some(test_seed(D, "d").master_fingerprint()),
        ..SeatKey::default()
    }];
    assert_eq!(
        history::cross_card_guard(&seat, &[], None, None, &history(vec![g])),
        Ok(vec![
            "seed D has the letter of set G's hot child 24/1: if these are that child's words, stop, since its hot device's loss would compromise this set"
                .to_owned()
        ])
    );
}
