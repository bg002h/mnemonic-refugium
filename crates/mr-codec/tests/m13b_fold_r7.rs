//! The M13b whole-diff review r7 fold, the library half
//! (`agent-reports/whole-diff-mr-M13b-r7.md`):
//!
//! - I-1: a given card's Pubkeys TLV key is its seat's identified key in
//!   the history readers, as a `--sibling-keys` key identified with the
//!   seat is: the hot/cold guardrail (both orders) and parent
//!   confirmation read it ([`HistoryCard::from_card`]).
//! - m-1: a seat a fingerprint decides keeps its answer when its filled
//!   group is decided (the r6 follow-up `f47ad59`).
//! - m-2: the reverse order reads a recorded `00000000` as no fingerprint
//!   (E29's record rule governs what a card declares; reading it as none
//!   here is the build's reading, for the spec thread).
//! - n-1: `--hot-on` does not decide a filled group for a hot seat whose
//!   fingerprint says the child is not there.
//! - n-2: the text for a filled group holding the hot seat and a cold
//!   seat.
//!
//! Parent `A13`: 24-word children K D E J L J E E J J A L A K A K.

use crate::m10b_common;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m10b_common::m10a_common::*;
use m10b_common::*;
use mr_codec::Network;
use mr_codec::header::Child;
use mr_codec::history::{self, ChildEntry, HistoryCard, Standing};
use mr_codec::hot::SeatKey;
use mr_codec::seeds::Seed;

const D: u8 = 3;
const J: u8 = 9;
const K: u8 = 10;

/// A decoded `mr1` card on `wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),
/// older(144))))` with seat letters `letters`, whose child entry names
/// child 24/`i` of A13 (`hot`), with no Fingerprints TLV and a Pubkeys TLV
/// keying each seat of `keys` with that seed's key at the seat's path.
fn keyed_card(letters: [u8; 3], hot: &Seed, i: u8, keys: &[(u8, &Seed)]) -> HistoryCard {
    use mr_codec::corpus_m6 as c6;
    use mr_codec::header::{AccountSeed, BundleEntry, Purpose, SeatMap};
    let t = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))";
    let d = c6::keyless(t);
    let mut p = c6::conv(&d, None, Network::Testnet);
    let paths: Vec<DerivationPath> = mr_codec::card::resolved_paths(&p)
        .unwrap()
        .iter()
        .map(mr_codec::hot::derivation_path)
        .collect();
    let mut pks = Vec::new();
    for &(j, s) in keys {
        let x = s.xpub_at(&paths[usize::from(j)], Network::Testnet).unwrap();
        let mut b = [0u8; 65];
        b[..32].copy_from_slice(x.chain_code.as_bytes());
        b[32..].copy_from_slice(&x.public_key.serialize());
        pks.push((j, b));
    }
    p.tlv.pubkeys = Some(pks);
    let mut h = c6::header(&d, c6::NO_AXIS, c6::none().0, 1, true);
    h.seat_map = SeatMap::Written(letters.to_vec());
    h.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: A,
            child: Some(Child {
                length: W24,
                index: i,
                child_letter: hot.letter(),
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }]);
    let s = mr_codec::chunked::encode_card_strings(&h, &p, Network::Testnet).unwrap();
    let card = mr_codec::chunked::decode_strings(&s, Network::Testnet).unwrap();
    let k = HistoryCard::from_card(&card, &[]).unwrap();
    assert!(
        k.fingerprints.iter().all(Option::is_none),
        "no Fingerprints TLV"
    );
    k
}

fn text<T: std::fmt::Debug>(r: Result<T, mr_codec::Error>) -> String {
    match r {
        Ok(v) => panic!("not refused: {v:?}"),
        Err(e) => e.to_string(),
    }
}

/// This card: seats of letters B and C and the hot seat @2 (letter K).
fn this_card() -> Vec<SeatKey> {
    [1u8, 2, K]
        .iter()
        .map(|&l| SeatKey {
            letter: Some(l),
            ..SeatKey::default()
        })
        .collect()
}

// ------------------------------------------------------------------- I-1

#[test]
fn m13b_fold_r7_confirm_tlv_keyed_hot_seat() {
    // Review r7 I-1 (`confirm`): a card without fingerprints whose Pubkeys
    // TLV keys its hot seat @2 confirms the parent whose child derives
    // that key, and disproves another parent's.
    let p = parent();
    let c3 = child(&p, W24, 3);
    assert_eq!(c3.letter(), J);
    let k = keyed_card([I, P, J], &c3, 3, &[(2, &c3)]);
    assert_eq!(k.hot_seat(), Some(2));
    assert!(k.xpubs[2].is_some(), "the TLV key is the hot seat's key");
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Confirmed));
    let k = keyed_card([I, P, J], &c3, 3, &[(2, &test_seed(J, "j"))]);
    assert_eq!(history::confirm(&p, &k), Ok(Standing::Disproved));
}

#[test]
fn m13b_fold_r7_hot_on_tlv_keyed_hot_seat() {
    // Review r7 I-1 (`--hot-on`): that card, named by `--hot-on`, is
    // confirmed by its TLV key, and the plan takes its child, no search.
    let p = parent();
    let c3 = child(&p, W24, 3);
    let k = keyed_card([I, P, J], &c3, 3, &[(2, &c3)]);
    let id = k.set_id.clone();
    let mut h = history(vec![k]);
    h.hot_on = vec![id.clone()];
    let pl = plan(&p, W24, &h).unwrap();
    assert!(!pl.from_search);
    assert_eq!(pl.child, retire("A/24/3"));
    assert_eq!(pl.hot_on, vec![id]);
    assert!(pl.seed.as_ref().unwrap().same_seed(&c3));
}

#[test]
fn m13b_fold_r7_guard_forward_tlv_keyed_cold_seat() {
    // Review r7 I-1, the forward order: the hot child 24/0 (letter K)
    // derives the Pubkeys TLV key of the given card's cold seat @0 (letter
    // K): refused on that seat, not the letter-only print. A TLV key that
    // is another seed's decides "no", with no print.
    let p = parent();
    let x = child(&p, W24, 0);
    assert_eq!(x.letter(), K);
    let c = retire("A/24/0");
    let c3 = child(&p, W24, 3);
    let k = keyed_card([K, P, J], &c3, 3, &[(0, &x), (2, &c3)]);
    let id = k.set_id.clone();
    assert_eq!(
        text(history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &history(vec![k])
        )),
        format!(
            "hot child 24/0 of seed A fills set {id}'s seat @0: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`"
        )
    );
    let k = keyed_card([K, P, J], &c3, 3, &[(0, &test_seed(K, "k")), (2, &c3)]);
    assert_eq!(
        history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &history(vec![k])
        ),
        Ok(Vec::new())
    );
}

#[test]
fn m13b_fold_r7_guard_reverse_tlv_keyed_hot_seat() {
    // Review r7 I-1, the reverse order: a given card whose hot seat @2 is
    // keyed by its Pubkeys TLV (child 24/3 of A, letter J), no
    // fingerprints. A seed of this card that is that child is refused; a
    // seed of letter J that is not is "no", with no letter-only print.
    let p = parent();
    let c3 = child(&p, W24, 3);
    let k = keyed_card([I, P, J], &c3, 3, &[(2, &c3)]);
    let id = k.set_id.clone();
    let h = history(vec![k]);
    let seats = vec![SeatKey {
        letter: Some(J),
        ..SeatKey::default()
    }];
    assert_eq!(
        text(history::cross_card_guard(
            &seats,
            &[Some(&c3)],
            None,
            None,
            &h
        )),
        format!("seed J is set {id}'s hot child 24/3: a BIP-85 child may fill only the hot seat")
    );
    let j = test_seed(J, "j");
    assert_eq!(
        history::cross_card_guard(&seats, &[Some(&j)], None, None, &h),
        Ok(Vec::new())
    );
}

// ------------------------------------------------------------------- m-1

/// A given card `G` with seats of letters K and P at one path, whose child
/// entry names child 24/0 of `p` (`x`, letter K): its hot seat is @0.
fn g0(p: &Seed, x: &Seed) -> HistoryCard {
    let mut g = HistoryCard::new("G", &[K, P]);
    g.child = Some(ChildEntry {
        parent: p.letter(),
        child: Child {
            length: W24,
            index: 0,
            child_letter: x.letter(),
        },
    });
    g.paths = vec![hot_path(), hot_path()];
    g
}

fn key(s: &Seed) -> Xpub {
    s.xpub_at(&hot_path(), Network::Testnet).unwrap()
}

#[test]
fn m13b_fold_r7_f47_fp_both_named() {
    // Review r7 m-1 (the r6 follow-up `f47ad59`): the card's hot seat @0
    // and cold seat @1 both declare the hot child's fingerprint, both are
    // filled undistinguished (or not), and `--hot-on` names the card. The
    // fingerprint puts the child on the cold seat too, and that answer
    // stands when `--hot-on` decides the group: refused on seat @1.
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let other = test_seed(P, "p");
    for filled in [false, true] {
        let mut g = g0(&p, &x);
        assert_eq!(g.hot_seat(), Some(0));
        g.fingerprints = vec![Some(x.master_fingerprint()); 2];
        if filled {
            g.candidates = vec![vec![key(&x), key(&other)]; 2];
        }
        let mut h = history(vec![g]);
        h.hot_on = vec!["G".into()];
        assert_eq!(
            text(history::cross_card_guard(
                &this_card(),
                &[],
                Some(2),
                Some((&x, &c)),
                &h
            )),
            "hot child 24/0 of seed A fills set G's seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`",
            "filled: {filled}"
        );
    }
}

// ------------------------------------------------------------------- m-2

#[test]
fn m13b_fold_r7_reverse_zero_record_only_seat() {
    // Review r7 m-2 (Z4): a seat of this card of the given card's hot
    // child's letter D, known by a record only whose origin fingerprint is
    // `00000000`, no seed: nothing decides it, so the letter-only print
    // stands (the given card's hot seat declares the child's real
    // fingerprint).
    let p = parent();
    let g = card("G", &p, W24, 1, Fp::Real);
    let seats = vec![SeatKey {
        letter: Some(D),
        fingerprint: Some(Fingerprint::default()),
        ..SeatKey::default()
    }];
    assert_eq!(
        history::cross_card_guard(&seats, &[None], None, None, &history(vec![g])),
        Ok(vec![
            "seed D has the letter of set G's hot child 24/1: if these are that child's words, stop, since its hot device's loss would compromise this set"
                .to_owned()
        ])
    );
}

// ------------------------------------------------------------------- n-1

#[test]
fn m13b_fold_r7_named_hot_fp_false() {
    // Review r7 n-1: `--hot-on` names the card, the child derives one of
    // the keys that filled its seats @0 (hot) and @1, and the hot seat's
    // fingerprint is another seed's: `--hot-on` does not put the child on
    // the hot seat, so it fills the cold seat @1, refused.
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let other = test_seed(P, "p");
    let mut g = g0(&p, &x);
    g.fingerprints = vec![Some(other.master_fingerprint()), None];
    g.candidates = vec![vec![key(&x), key(&other)]; 2];
    let mut h = history(vec![g]);
    h.hot_on = vec!["G".into()];
    assert_eq!(
        text(history::cross_card_guard(
            &this_card(),
            &[],
            Some(2),
            Some((&x, &c)),
            &h
        )),
        "hot child 24/0 of seed A fills set G's seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`"
    );
}

// ------------------------------------------------------------------- n-2

#[test]
fn m13b_fold_r7_filled_hot_and_cold_seat_text() {
    // Review r7 n-2: seats @0 (the card's hot seat, its child 24/3's
    // letter J) and @1 filled undistinguished, the run's hot child 24/0
    // (letter K) deriving one of their keys. The hot seat's letter is not
    // the child's, so the child fills the cold seat: refused on seat @1,
    // whether seat @1 has the child's letter or another.
    let p = parent();
    let x = child(&p, W24, 0);
    let c = retire("A/24/0");
    let c3 = child(&p, W24, 3);
    for cold in [K, P] {
        let mut g = HistoryCard::new("G", &[J, cold, I]);
        g.child = Some(ChildEntry {
            parent: p.letter(),
            child: Child {
                length: W24,
                index: 3,
                child_letter: c3.letter(),
            },
        });
        g.paths = vec![hot_path(); 3];
        g.candidates[0] = vec![key(&c3), key(&x)];
        g.candidates[1] = vec![key(&c3), key(&x)];
        assert_eq!(g.hot_seat(), Some(0));
        assert_eq!(
            text(history::cross_card_guard(
                &this_card(),
                &[],
                Some(2),
                Some((&x, &c)),
                &history(vec![g])
            )),
            "hot child 24/0 of seed A fills set G's seat @1: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child A/24/0`",
            "cold seat letter {cold}"
        );
    }
}
