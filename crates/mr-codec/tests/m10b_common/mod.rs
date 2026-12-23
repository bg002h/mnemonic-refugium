//! Helpers shared by the M10b test files: the parent `A13`
//! (`m10a_common::A_C0K`), whose children letters the independent Python
//! BIP-85 oracle gives (24-word, indexes 0 … 15: K D E J L J E E J J A L A K
//! A K; 12-word: B B O K A M F L F G E L D E C N), and synthetic given cards
//! whose cold seats have letters I and P, which no child of A13 has.
#![allow(dead_code)]

// Declared once at the crate root (tests/all.rs); re-exported so the
// `m10b_common::m10a_common::*` paths of the M10b files keep working.
pub(crate) use crate::m10a_common;

use bitcoin::bip32::{DerivationPath, Fingerprint};
use m10a_common::*;
use mr_codec::Error;
use mr_codec::header::{Child, ChildLength};
use mr_codec::history::{self, ChildEntry, ChildRef, HistoryCard, HotRequest};
use mr_codec::hot::{self, HotHistory};
use mr_codec::seeds::Seed;

pub const W24: ChildLength = ChildLength::Words24;
pub const W12: ChildLength = ChildLength::Words12;
pub const A: u8 = 0;
pub const I: u8 = 8;
pub const P: u8 = 15;

pub fn parent() -> Seed {
    test_seed(A, A_C0K)
}

/// Derived children, keyed by (parent fingerprint, words, index).
type Kids = Vec<((Fingerprint, u32, u32), Seed)>;

pub fn child(p: &Seed, len: ChildLength, i: u32) -> Seed {
    thread_local! {
        static KIDS: std::cell::RefCell<Kids> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    let key = (p.master_fingerprint(), len.words(), i);
    if let Some(s) = KIDS.with(|k| {
        k.borrow()
            .iter()
            .find(|(x, _)| *x == key)
            .map(|(_, s)| s.clone())
    }) {
        return s;
    }
    let s = p.bip85_child(len, i).unwrap();
    KIDS.with(|k| k.borrow_mut().push((key, s.clone())));
    s
}

/// How a card's hot-seat fingerprint reads against the real child.
#[derive(Debug, Clone, Copy)]
pub enum Fp {
    /// The child's own master fingerprint (confirms).
    Real,
    /// Another fingerprint (disproves).
    Wrong,
    /// None (unconfirmed).
    None,
}

/// A hot seat's origin path (seat 2, the convention's shape).
pub fn hot_path() -> DerivationPath {
    "m/270028'/1'/2'".parse().unwrap()
}

/// Card `id`: seats I, P and the hot seat @2 holding child `len`/`i` of `p`.
pub fn card(id: &str, p: &Seed, len: ChildLength, i: u32, fp: Fp) -> HistoryCard {
    let c = child(p, len, i);
    let mut k = HistoryCard::new(id, &[I, P, c.letter()]);
    k.child = Some(ChildEntry {
        parent: p.letter(),
        child: Child {
            length: len,
            index: i as u8,
            child_letter: c.letter(),
        },
    });
    k.paths = vec![
        "m/270028'/1'/0'".parse().unwrap(),
        "m/270028'/1'/1'".parse().unwrap(),
        hot_path(),
    ];
    k.fingerprints[2] = match fp {
        Fp::Real => Some(c.master_fingerprint()),
        Fp::Wrong => Some(Fingerprint::from([0xde, 0xad, 0xbe, 0xef])),
        Fp::None => None,
    };
    k
}

/// A cheap-wallet-only card: its child entry names child `len`/`i` of `p`,
/// which fills no seat (seats I, P).
pub fn cheap_card(id: &str, p: &Seed, len: ChildLength, i: u32) -> HistoryCard {
    let c = child(p, len, i);
    let mut k = HistoryCard::new(id, &[I, P]);
    k.child = Some(ChildEntry {
        parent: p.letter(),
        child: Child {
            length: len,
            index: i as u8,
            child_letter: c.letter(),
        },
    });
    k
}

pub fn retire(s: &str) -> ChildRef {
    ChildRef::parse(s).unwrap()
}

pub fn history(cards: Vec<HistoryCard>) -> HotHistory {
    let mut h = HotHistory::none();
    h.cards = cards;
    h
}

pub fn req(p: &Seed, len: ChildLength) -> HotRequest<'_> {
    HotRequest {
        parent: p,
        length: len,
        taken: Vec::new(),
        hot_seat: true,
    }
}

pub fn plan(p: &Seed, len: ChildLength, h: &HotHistory) -> Result<history::HotChildPlan, Error> {
    history::plan_hot_child(&req(p, len), h)
}

pub fn search(
    p: &Seed,
    len: ChildLength,
    taken: &[u8],
    h: &HotHistory,
) -> Result<(u32, u8), Error> {
    hot::hot_child_search(p, len, &letters(taken), h).map(|(i, c)| (i, c.letter()))
}

/// A decoded `mr1` card whose hot seat @2 holds `c`, child 24/`i` of A13,
/// in `wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))`, seats I and P,
/// with its Fingerprints TLV.
pub fn decoded_card(c: &Seed, i: u8) -> HistoryCard {
    use mr_codec::corpus_m6 as c6;
    use mr_codec::header::{AccountSeed, BundleEntry, Purpose, SeatMap};
    let t = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))";
    let mut d = c6::keyless(t);
    d.tlv.fingerprints = Some(vec![(2, c.master_fingerprint().to_bytes())]);
    let mut h = c6::header(&d, c6::NO_AXIS, c6::none().0, 1, true);
    h.seat_map = SeatMap::Written(vec![I, P, c.letter()]);
    h.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: A,
            child: Some(Child {
                length: W24,
                index: i,
                child_letter: c.letter(),
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }]);
    let s = mr_codec::card::encode_card(
        &h,
        &c6::conv(&d, None, mr_codec::Network::Testnet),
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let card = mr_codec::card::decode_string(&s, mr_codec::Network::Testnet).unwrap();
    HistoryCard::from_card(&card, &[]).unwrap()
}
