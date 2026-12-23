//! M10a stage B: the hot seat (the structural test, the bundle child decode
//! rule, the base hot-child search), the same-seed and hot/cold guardrails
//! and the BIP-85 children rule (spec §3 L1555; §5c "Same-seed guardrail",
//! "Hot seat and hot wallet", "Hot/cold guardrail", "Hot seed from a BIP-85
//! child").
//!
//! Child letters come from the independent Python BIP-85 oracle recorded in
//! `m10a_common` (e.g. `A13`'s 24-word children 0 … 15 have letters
//! K D E J L J E E J J A L A K A K; its 12-word children
//! B B O K A M F L F G E L D E C N).

use crate::m10a_common;

use std::collections::BTreeSet;

use bitcoin::bip32::DerivationPath;
use m10a_common::*;
use mr_codec::corpus_m6::{self as c6, NO_AXIS};
use mr_codec::corpus_m10a::{HotColdDecision, SeedSpec};
use mr_codec::eval::{EpochAxis, Evaluator, Lead, Row, Tip};
use mr_codec::guard::{Ctx, Verb};
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose, SeatMap};
use mr_codec::hot::{self, HotHistory, SeatKey};
use mr_codec::seeds::{Seed, SeedLanguage, SeedSource};
use mr_codec::template::{Keys, parse_template};
use mr_codec::walk::{Walk, unit_walk};
use mr_codec::{Error, Network};

const T: Network = Network::Testnet;

fn walk(text: &str) -> Walk {
    let t = parse_template(text, Keys::Synthetic, T).unwrap_or_else(|e| panic!("{text}: {e}"));
    unit_walk(&t.descriptor).unwrap()
}

fn rule(text: &str, seat: u8) -> Option<u8> {
    match hot::hot_seat_test(&walk(text), seat) {
        Ok(()) => None,
        Err(Error::HotSeatTest { seat: s, rule }) => {
            assert_eq!(s, seat);
            Some(rule)
        }
        Err(e) => panic!("{text}: {e}"),
    }
}

/// The spec's accept vectors (template, seat).
const ACCEPT: [(&str, u8); 4] = [
    ("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))", 0),
    ("wsh(or_d(pkh(@0),and_v(v:pkh(@1),after(1260000))))", 0),
    (
        "tr(UNSPENDABLE(liana),{and_v(v:pk(@0),older(144)),and_v(v:pk(@1),after(1260000))})",
        0,
    ),
    ("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))", 1),
];

/// The spec's refuse vectors (template, seat, rule).
const REFUSE: [(&str, u8, u8); 5] = [
    (
        "wsh(and_v(v:pk(@0),or_d(pk(@1),and_v(v:pkh(@2),after(1260000)))))",
        1,
        4,
    ),
    (
        "wsh(or_i(and_v(v:pk(@0),pk(@1)),and_v(v:pkh(@2),after(1260000))))",
        0,
        3,
    ),
    ("wsh(pk(@0))", 0, 2),
    (
        "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))",
        0,
        3,
    ),
    ("tr(@0,pk(@1))", 0, 1),
];

/// A 2-of-3 with a hot seat @3 behind a short relative lock.
const HOT3: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";

fn ctx() -> Ctx {
    Ctx {
        tip: Tip {
            height: 900_000,
            time: 1_700_000_000,
        },
        lead: Lead {
            blocks: 4_320,
            seconds: 2_592_000,
        },
        verb: Verb::Create,
        horizon_years: mr_codec::guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    }
}

fn ev(text: &str, rows: &[&str]) -> Evaluator {
    let t = parse_template(text, Keys::Synthetic, T).unwrap();
    let rows: Vec<Row> = rows.iter().map(|r| r.parse().unwrap()).collect();
    // A template `after()` needs a height delta (spec §4).
    let axis = if text.contains("after(") {
        EpochAxis {
            delta_height: Some(52_560),
            ..EpochAxis::none()
        }
    } else {
        EpochAxis::none()
    };
    Evaluator::new(&t.descriptor, axis, rows).unwrap()
}

fn lettered(letters: &[u8]) -> Vec<SeatKey> {
    letters
        .iter()
        .map(|l| SeatKey {
            letter: Some(*l),
            ..SeatKey::default()
        })
        .collect()
}

fn fp(s: &str) -> bitcoin::bip32::Fingerprint {
    s.parse().unwrap()
}

fn seed_of(letter: u8, tag: &str) -> Seed {
    test_seed(letter, tag)
}

// ------------------------------------------------------------ hot-seat test

/// Spec §5c L3684: the structural test's four rules on the decoded tree.
#[test]
fn m10a_hot_test_rules() {
    // Rule 1: the internal key.
    assert_eq!(rule("tr(@0,{pk(@1),pk(@2)})", 0), Some(1));
    assert_eq!(rule("tr(@0,{pk(@1),pk(@2)})", 1), None);
    // Rule 2: the root unit (a whole script; a key outside every branch).
    assert_eq!(rule("wsh(pkh(@0))", 0), Some(2));
    assert_eq!(
        rule("wsh(andor(pk(@0),or_d(pk(@1),older(10)),pk(@2)))", 0),
        Some(2)
    );
    // Rule 3: another key, a multi, a thresh in the branch.
    assert_eq!(
        rule("wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))", 0),
        Some(3)
    );
    assert_eq!(
        rule(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:pk(@2),older(144)))))",
            1
        ),
        Some(3)
    );
    // An andor pair is a conjunction: key and lock pass.
    assert_eq!(rule("wsh(andor(pk(@0),older(144),pk(@1)))", 0), None);
    assert_eq!(rule("wsh(andor(pk(@0),older(144),pk(@1)))", 1), None);
    // Rule 4: an enclosing andor pair whose other conjunct needs a key.
    assert_eq!(
        rule("wsh(andor(pk(@0),or_d(pk(@1),older(10)),pk(@2)))", 1),
        Some(4)
    );
    assert_eq!(
        rule("wsh(andor(pk(@0),or_d(pk(@1),older(10)),pk(@2)))", 2),
        None
    );
    // Locks in an enclosing conjunction are allowed.
    assert_eq!(
        rule("wsh(and_v(v:older(144),or_d(pk(@0),pk(@1))))", 0),
        None
    );
    // Wrappers and locks inside the branch, both lock kinds.
    assert_eq!(
        rule(
            "wsh(or_d(pk(@1),and_v(v:pk(@0),and_v(v:older(144),after(1260000)))))",
            0
        ),
        None
    );
    // A tap leaf with the key alone.
    assert_eq!(rule("tr(UNSPENDABLE(liana),{pk(@0),pk(@1)})", 1), None);
    // The rule texts.
    assert_eq!(
        Error::HotSeatTest { seat: 0, rule: 2 }.to_string(),
        "seat @0 fails the hot-seat test (rule 2): the key must lie in a branch, not in the root unit"
    );
}

/// Spec §5c L3704 (V): the four accept vectors.
#[test]
fn m10a_hot_test_vec_accept() {
    for (t, s) in ACCEPT {
        assert_eq!(rule(t, s), None, "{t} @{s}");
    }
    let j = committed("m10a_hot_test_vec_accept");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for (c, (t, s)) in cases.iter().zip(ACCEPT) {
        assert_eq!(c["template"], t);
        assert_eq!(c["seat"], s);
        assert_eq!(c["passes"], true);
    }
    manifest_traces("m10a_hot_test_vec_accept", "m10a_hot_test_vec_accept");
}

/// Spec §5c L3709 (V): the five refuse vectors (rules 4, 3, 2, 3, 1).
#[test]
fn m10a_hot_test_vec_refuse() {
    for (t, s, r) in REFUSE {
        assert_eq!(rule(t, s), Some(r), "{t} @{s}");
    }
    let j = committed("m10a_hot_test_vec_refuse");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for (c, (t, s, r)) in cases.iter().zip(REFUSE) {
        assert_eq!(c["template"], t);
        assert_eq!(c["seat"], s);
        assert_eq!(c["rule"], r);
        assert_eq!(
            c["refusal"],
            Error::HotSeatTest { seat: s, rule: r }.to_string()
        );
    }
    manifest_traces("m10a_hot_test_vec_refuse", "m10a_hot_test_vec_refuse");
}

fn child_entry(parent: u8, index: u8, child_letter: u8) -> BundleEntry {
    BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: parent,
            child: Some(Child {
                length: ChildLength::Words24,
                index,
                child_letter,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }
}

fn card_with(text: &str, map: Vec<u8>, bundle: Vec<BundleEntry>) -> String {
    let d = c6::keyless(text);
    let mut h = c6::header(&d, NO_AXIS, c6::none().0, 1, true);
    h.seat_map = SeatMap::Written(map);
    h.bundle = Some(bundle);
    c6::raw_card(&h, &c6::conv(&d, None, T))
}

/// Spec §3 L1555 (D): a child entry whose child letter is the letter of a
/// seat that fails the hot-seat test is refused (the 2-of-3 whose seat B is
/// a `sortedmulti` key); encode inherits it.
#[test]
fn m10a_hot_bundle_child_seat_fails_test_refused() {
    let s = card_with(c6::SORTED3, vec![0, 1, 2], vec![child_entry(0, 0, 1)]);
    let err = mr_codec::card::decode_string(&s, T).unwrap_err();
    assert_eq!(
        err,
        Error::BundleChildSeatNotHot {
            letter: 'B',
            seat: 1,
            rule: 2
        }
    );
    // The hot seat of a 2-of-3 with a hot branch passes.
    let ok = card_with(HOT3, vec![0, 1, 2, 10], vec![child_entry(0, 0, 10)]);
    assert!(mr_codec::card::decode_string(&ok, T).is_ok());
    // A child letter no seat uses (a cheap-wallet-only entry) is not refused.
    let cheap = card_with(c6::SORTED3, vec![0, 1, 2], vec![child_entry(0, 0, 9)]);
    assert!(mr_codec::card::decode_string(&cheap, T).is_ok());
    // A seat in a branch that fails rule 3: seat A of HOT3's multi branch.
    let multi = card_with(HOT3, vec![0, 1, 2, 10], vec![child_entry(7, 0, 0)]);
    assert_eq!(
        mr_codec::card::decode_string(&multi, T).unwrap_err(),
        Error::BundleChildSeatNotHot {
            letter: 'A',
            seat: 0,
            rule: 3
        }
    );
    // The writer refuses what decode refuses.
    let d = c6::keyless(c6::SORTED3);
    let mut h = c6::header(&d, NO_AXIS, c6::none().0, 1, true);
    h.seat_map = SeatMap::Written(vec![0, 1, 2]);
    h.bundle = Some(vec![child_entry(0, 0, 1)]);
    assert!(matches!(
        mr_codec::card::encode_card(&h, &c6::conv(&d, None, T), T),
        Err(Error::BundleChildSeatNotHot { .. })
    ));
}

// ---------------------------------------------------------------- hot child

/// Spec §5c L3673: the hot seed is a BIP-85 child of a cold seed.
#[test]
fn m10a_hot_is_bip85_child() {
    let parent = seed_of(0, A_C0K);
    let (i, child) = hot::hot_child_search(
        &parent,
        ChildLength::Words24,
        &letters(&[]),
        &HotHistory::none(),
    )
    .unwrap();
    assert_eq!(i, 0);
    let want = hex("a4c3106a2742584487a25af04a49771a45d4adaa0398fdba405bf42c7cf9d5b1");
    assert_eq!(
        *child.words_text(),
        oracle_words(&want, bip39::Language::English.word_list())
    );
    assert_eq!(child.language(), SeedLanguage::English);
    assert!(matches!(
        child.sources(),
        [SeedSource::Child {
            length: ChildLength::Words24,
            index: 0,
            ..
        }]
    ));
    assert!(child.positions().is_empty(), "a derived child is no input");
}

/// Spec §5c L2945: the hot seat carries the child's own letter, which no
/// other seat has.
#[test]
fn m10a_hot_seat_child_letter() {
    assert_eq!(
        hot::with_hot_letter(&[Some(0), Some(1), Some(7), None], 3, 10).unwrap(),
        vec![0, 1, 7, 10]
    );
    assert_eq!(
        hot::with_hot_letter(&[None, Some(7)], 0, 10).unwrap(),
        vec![10, 7]
    );
    assert_eq!(
        hot::with_hot_letter(&[Some(0), Some(10), Some(7), None], 3, 10).unwrap_err(),
        Error::HotLetterOtherSeat {
            letter: 'K',
            seat: 1
        }
    );
}

/// Spec §5c L3869: the base search takes the first index 0 … 15 whose
/// child's letter is free (not the parent's, no seat, no lettered entry).
#[test]
fn m10a_hotchild_search_first_free() {
    let parent = seed_of(0, A_C0K);
    let search = |taken: &[u8], len| {
        hot::hot_child_search(&parent, len, &letters(taken), &HotHistory::none())
            .map(|(i, c)| (i, c.letter()))
    };
    // 24-word letters K D E J L J E E J J A L A K A K.
    assert_eq!(search(&[], ChildLength::Words24), Ok((0, 10)));
    assert_eq!(search(&[10], ChildLength::Words24), Ok((1, 3)));
    assert_eq!(search(&[10, 3], ChildLength::Words24), Ok((2, 4)));
    assert_eq!(search(&[10, 3, 4], ChildLength::Words24), Ok((3, 9)));
    // 12-word letters B B O K A M F L F G E L D E C N: index 4 is A, the
    // parent's own, skipped although no seat uses A.
    assert_eq!(search(&[1, 14, 10], ChildLength::Words12), Ok((5, 12)));
    // The parent's own letter is never free: A_C0A_C1K's child 24/0 is A.
    let p2 = seed_of(0, A_C0A_C1K);
    let (i, c) = hot::hot_child_search(
        &p2,
        ChildLength::Words24,
        &letters(&[]),
        &HotHistory::none(),
    )
    .unwrap();
    assert_eq!((i, c.letter()), (1, 10));
    // The entry names the parent's letter, length and index.
    assert_eq!(hot::hot_entry(0, &c).unwrap(), child_entry(0, 1, 10));
}

/// Spec §5c L3872: none of the 16 free is refused.
#[test]
fn m10a_hotchild_exhausted_refused() {
    let parent = seed_of(0, A_C0K);
    // Every letter the 24-word children have: K D E J L A.
    let r = hot::hot_child_search(
        &parent,
        ChildLength::Words24,
        &letters(&[10, 3, 4, 9, 11]),
        &HotHistory::none(),
    );
    assert_eq!(r.unwrap_err(), Error::HotChildNoFreeLetter('A'));
    // Only the 16 reserved indexes are tried: letters H, I, J, P stay free
    // on the card but no 12-word child 0 … 15 has them.
    let r = hot::hot_child_search(
        &parent,
        ChildLength::Words12,
        &letters(&[1, 14, 10, 12, 5, 11, 6, 4, 3, 2, 13]),
        &HotHistory::none(),
    );
    assert_eq!(r.unwrap_err(), Error::HotChildNoFreeLetter('A'));
    assert_eq!(
        Error::HotChildNoFreeLetter('A').to_string(),
        "no free letter among seed A's children of this length: try the other length, or give another cold seed as parent"
    );
}

/// Spec §5c L3865: the parent must be given in `--seeds`.
#[test]
fn m10a_hotchild_parent_in_seeds() {
    let b = test_words(1, "b");
    let h = test_words(7, "h");
    let set = read(&[&b, &h]);
    assert_eq!(
        hot::hot_child_parent(&set, 0, ChildLength::Words24).unwrap_err(),
        Error::HotChildParentMissing {
            letter: 'A',
            words: 24
        }
    );
    let a = test_words(0, A_C0K);
    let set = read(&[&b, &a, &h]);
    let p = hot::hot_child_parent(&set, 0, ChildLength::Words12).unwrap();
    assert_eq!(p.position(), 2);
}

/// Spec §5c L4234: the parent is a cold seed (not itself a detected BIP-85
/// child); it may fill no seat.
#[test]
fn m10a_hot_parent_cold_seed() {
    let a = test_words(0, A_C0K);
    let parent = seed_of(0, A_C0K);
    let child = parent.bip85_child(ChildLength::Words24, 0).unwrap();
    let child_words = child.words_text().to_string();
    let set = read(&[&a, &child_words]);
    // The child (letter K) named as a parent: refused.
    assert_eq!(
        hot::hot_child_parent(&set, 10, ChildLength::Words24).unwrap_err(),
        Error::HotParentIsChild {
            letter: 'K',
            words: 24,
            index: 0,
            parent: 'A'
        }
    );
    // The cold seed is a parent whether or not it fills a seat.
    assert_eq!(
        hot::hot_child_parent(&set, 0, ChildLength::Words24)
            .unwrap()
            .position(),
        1
    );
}

/// Spec §5c L4242: a parent letter that names two seeds is refused (two
/// seats of the letter with different fingerprints, a role listing `L#…`,
/// or two given seeds of the letter).
#[test]
fn m10a_hot_parent_shared_letter_refused() {
    let seats = vec![
        SeatKey {
            letter: Some(0),
            fingerprint: Some(fp("aaaaaaaa")),
            xpub: None,
        },
        SeatKey {
            letter: Some(2),
            fingerprint: Some(fp("c1c1c1c1")),
            xpub: None,
        },
        SeatKey {
            letter: Some(2),
            fingerprint: Some(fp("c2c2c2c2")),
            xpub: None,
        },
    ];
    assert_eq!(
        hot::hot_parent_letter_check(2, &seats, false).unwrap_err(),
        Error::HotParentSharedLetter('C')
    );
    assert_eq!(hot::hot_parent_letter_check(0, &seats, false), Ok(()));
    assert_eq!(
        hot::hot_parent_letter_check(0, &seats, true).unwrap_err(),
        Error::HotParentSharedLetter('A')
    );
    // Equal fingerprints: one seed on two seats.
    let mut same = seats.clone();
    same[2].fingerprint = Some(fp("c1c1c1c1"));
    assert_eq!(hot::hot_parent_letter_check(2, &same, false), Ok(()));
    // Two given seeds of the letter.
    let set = read(&[&test_words(2, "c1"), &test_words(2, "c2")]);
    assert_eq!(
        hot::hot_child_parent(&set, 2, ChildLength::Words24).unwrap_err(),
        Error::HotParentSharedLetter('C')
    );
    assert_eq!(
        Error::HotParentSharedLetter('C').to_string(),
        "seeds of letter C are told apart only by fingerprint, and the hot entry names its parent by letter: choose a parent whose letter no other seed has"
    );
}

/// Spec §5c L4278 (V, r20 I1): `--hot @3 --hot-child A:24 --seeds A,B,H`
/// where child 24/0 has letter K (i = 0, map A,B,H,K, entry A/24/0:86:0);
/// the variant where 24/0 has B (taken) and 24/1 has K (i = 1).
#[test]
fn m10a_hot_vec_r20i1_index_search() {
    for (tag, want_i) in [(A_C0K, 0u32), (A_C0B_C1K, 1)] {
        let a = test_words(0, tag);
        let b = test_words(1, "b");
        let h = test_words(7, "h");
        let set = read(&[&a, &b, &h]);
        let parent = hot::hot_child_parent(&set, 0, ChildLength::Words24).unwrap();
        let taken: BTreeSet<u8> = set.seeds.iter().map(|s| s.letter()).collect();
        let (i, child) =
            hot::hot_child_search(parent, ChildLength::Words24, &taken, &HotHistory::none())
                .unwrap();
        assert_eq!(i, want_i, "{tag}");
        assert_eq!(child.letter(), 10);
        let map =
            hot::with_hot_letter(&[Some(0), Some(1), Some(7), None], 3, child.letter()).unwrap();
        assert_eq!(map, vec![0, 1, 7, 10]);
        assert_eq!(
            hot::hot_entry(0, &child).unwrap(),
            child_entry(0, want_i as u8, 10)
        );
        assert!(hot::hot_seat_test(&walk(HOT3), 3).is_ok());
    }
    let j = committed("m10a_hot_vec_r20i1_index_search");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0]["index"], 0);
    assert_eq!(cases[0]["seat_map"], "A,B,H,K");
    assert_eq!(cases[0]["entry"], "A/24/0:86:0");
    assert_eq!(cases[1]["index"], 1);
    assert_eq!(cases[1]["entry"], "A/24/1:86:0");
    assert_eq!(cases[1]["skipped"][0]["letter"], "B");
    manifest_traces(
        "m10a_hot_vec_r20i1_index_search",
        "m10a_hot_vec_r20i1_index_search",
    );
}

/// Spec §7 `create` L5226: `--hot` needs `--hot-child`; its seat (typed,
/// translated to stored) passes the hot-seat test.
#[test]
fn m10a_hot_flag_requires_hot_child() {
    let t = parse_template(HOT3, Keys::Synthetic, T).unwrap();
    assert_eq!(
        hot::hot_flag_check(&t, Some(3), false).unwrap_err(),
        Error::HotNeedsHotChild
    );
    assert_eq!(hot::hot_flag_check(&t, Some(3), true), Ok(Some(3)));
    assert_eq!(hot::hot_flag_check(&t, None, true), Ok(None));
    assert_eq!(hot::hot_flag_check(&t, None, false), Ok(None));
    assert_eq!(
        hot::hot_flag_check(&t, Some(0), true).unwrap_err(),
        Error::HotSeatTest { seat: 0, rule: 3 }
    );
    // Typed numbering: typed @1 is stored @0 here.
    let t = parse_template(
        "wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))",
        Keys::Synthetic,
        T,
    )
    .unwrap();
    assert_eq!(hot::hot_flag_check(&t, Some(1), true), Ok(Some(0)));
    assert_eq!(hot::hot_flag_check(&t, Some(0), true), Ok(Some(1)));
    // A typed `@j` the template does not have (the M10a fold, AB N-1).
    assert_eq!(
        hot::hot_flag_check(&t, Some(9), true).unwrap_err(),
        Error::HotPlaceholderUnknown(9)
    );
}

/// Spec §5c L4064: the retired list is an input, not a card field: the hot
/// entry carries only the child's length, index and letter, and the search
/// takes its history as an input.
#[test]
fn m10a_retired_list_not_on_card() {
    let Child {
        length,
        index,
        child_letter,
    } = Child {
        length: ChildLength::Words24,
        index: 3,
        child_letter: 10,
    };
    assert_eq!((length, index, child_letter), (ChildLength::Words24, 3, 10));
    // The same search with the (empty) history gives the same child, and
    // the card built from it carries no history.
    let parent = seed_of(0, A_C0K);
    let a = hot::hot_child_search(
        &parent,
        ChildLength::Words24,
        &letters(&[]),
        &HotHistory::none(),
    )
    .unwrap();
    let b = hot::hot_child_search(
        &parent,
        ChildLength::Words24,
        &letters(&[]),
        &HotHistory::default(),
    )
    .unwrap();
    assert_eq!(a.0, b.0);
    let s1 = card_with(
        HOT3,
        vec![0, 1, 2, 10],
        vec![hot::hot_entry(0, &a.1).unwrap()],
    );
    let s2 = card_with(
        HOT3,
        vec![0, 1, 2, 10],
        vec![hot::hot_entry(0, &b.1).unwrap()],
    );
    assert_eq!(s1, s2);
}

// --------------------------------------------------------------- guardrails

/// Spec §5c L3642: two seats of one seed inside one `thresh` or multi
/// fragment or on the two sides of one conjunction are refused unless
/// `--same-seed`; separate alternatives of a split are allowed.
#[test]
fn m10a_guard_same_seed() {
    let multi = walk("wsh(multi(2,@0,@1,@2))");
    assert_eq!(
        hot::same_seed_guard(&multi, &lettered(&[0, 0, 1]), false).unwrap_err(),
        Error::SameSeed {
            a: 0,
            b: 1,
            fragment: "multi fragment",
            how: "the same letter"
        }
    );
    assert!(hot::same_seed_guard(&multi, &lettered(&[0, 1, 2]), false).is_ok());
    let thresh = walk("wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))");
    assert_eq!(
        hot::same_seed_guard(&thresh, &lettered(&[0, 1, 0]), false).unwrap_err(),
        Error::SameSeed {
            a: 0,
            b: 2,
            fragment: "`thresh`",
            how: "the same letter"
        }
    );
    let and = walk("wsh(and_v(v:pk(@0),or_d(pk(@1),pk(@2))))");
    assert_eq!(
        hot::same_seed_guard(&and, &lettered(&[0, 1, 0]), false).unwrap_err(),
        Error::SameSeed {
            a: 0,
            b: 2,
            fragment: "conjunction",
            how: "the same letter"
        }
    );
    // `andor(X, Y, Z)`: X and Y are a conjunction, Z an alternative (the
    // M10a fold, AB M-1).
    let andor = walk("wsh(andor(pk(@0),pk(@1),pk(@2)))");
    assert_eq!(
        hot::same_seed_guard(&andor, &lettered(&[0, 1, 0]), false),
        Ok(vec![])
    );
    assert_eq!(
        hot::same_seed_guard(&andor, &lettered(&[0, 0, 1]), false).unwrap_err(),
        Error::SameSeed {
            a: 0,
            b: 1,
            fragment: "conjunction",
            how: "the same letter"
        }
    );
    // Separate alternatives: allowed.
    let split = walk("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    assert_eq!(
        hot::same_seed_guard(&split, &lettered(&[0, 0]), false),
        Ok(vec![])
    );
    // `--same-seed` prints why.
    let lines = hot::same_seed_guard(&multi, &lettered(&[0, 0, 1]), true).unwrap();
    assert_eq!(
        lines,
        vec![
            "seats @0 and @1 hold one seed (the same letter) inside one multi fragment: one seed then supplies several of the signatures the path requires, so the quorum is weaker than it looks"
                .to_owned()
        ]
    );
    // Neither letters nor fingerprints: the check was not possible.
    let lines = hot::same_seed_guard(
        &multi,
        &[SeatKey::default(), SeatKey::default(), SeatKey::default()],
        false,
    )
    .unwrap();
    assert_eq!(
        lines,
        vec![
            "the same-seed check was not possible: no seat has a letter or a master fingerprint"
                .to_owned()
        ]
    );
}

/// Spec §5c L3645: same seed by fingerprint first, letters only when a
/// fingerprint is unknown.
#[test]
fn m10a_guard_same_seed_fp_first() {
    let multi = walk("wsh(multi(2,@0,@1,@2))");
    let mut s = lettered(&[2, 2, 0]);
    s[0].fingerprint = Some(fp("c1c1c1c1"));
    s[1].fingerprint = Some(fp("c2c2c2c2"));
    // The shared-letter upgrade: different fingerprints pass.
    assert!(hot::same_seed_guard(&multi, &s, false).is_ok());
    assert_eq!(hot::same_seed(&s[0], &s[1]), Some(false));
    // Equal fingerprints, different letters: one seed.
    let mut e = lettered(&[0, 1, 2]);
    e[0].fingerprint = Some(fp("c1c1c1c1"));
    e[2].fingerprint = Some(fp("c1c1c1c1"));
    assert_eq!(
        hot::same_seed_guard(&multi, &e, false).unwrap_err(),
        Error::SameSeed {
            a: 0,
            b: 2,
            fragment: "multi fragment",
            how: "equal master fingerprints"
        }
    );
    // One fingerprint unknown: the letters decide.
    let mut u = lettered(&[2, 2, 0]);
    u[0].fingerprint = Some(fp("c1c1c1c1"));
    assert_eq!(hot::same_seed(&u[0], &u[1]), Some(true));
    assert!(hot::same_seed_guard(&multi, &u, false).is_err());
    assert_eq!(hot::same_seed(&SeatKey::default(), &u[0]), None);
}

fn seat_keys(seeds: &[&Seed], text: &str) -> (Vec<SeatKey>, Vec<DerivationPath>) {
    let d = c6::conv(&c6::keyless(text), None, T);
    let paths: Vec<DerivationPath> = mr_codec::card::resolved_paths(&d)
        .unwrap()
        .iter()
        .map(hot::derivation_path)
        .collect();
    let keys = seeds
        .iter()
        .zip(&paths)
        .map(|(s, p)| SeatKey {
            letter: Some(s.letter()),
            fingerprint: Some(s.master_fingerprint()),
            xpub: Some(s.xpub_at(p, T).unwrap()),
        })
        .collect();
    (keys, paths)
}

/// Spec §1a L1232: the same-seed guardrail over BIP-85 children: given the
/// seeds, a child on a cold seat is found by its fingerprint.
#[test]
fn m10a_guard_child_on_cold_seat_refused() {
    let a = test_words(0, A_C0K);
    let set = read(&[&a]);
    let child = set.seeds[0].bip85_child(ChildLength::Words12, 5).unwrap();
    let b = seed_of(1, "b");
    let c = seed_of(2, "c");
    let (mut seats, paths) = seat_keys(&[&b, &child, &c], "wsh(multi(2,@0,@1,@2))");
    // By fingerprint alone.
    seats[1].xpub = None;
    assert_eq!(
        hot::child_on_cold_seat(Some(&set), &seats, &paths, None, T).unwrap_err(),
        Error::ChildOnColdSeat {
            seat: 1,
            words: 12,
            index: 5,
            parent: 'A'
        }
    );
    // Without seeds it cannot be detected.
    assert_eq!(
        hot::child_on_cold_seat(None, &seats, &paths, None, T).unwrap(),
        vec![hot::CHILDREN_UNDETECTABLE.to_owned()]
    );
    // No child on any seat: nothing printed.
    let (seats, paths) = seat_keys(&[&b, &c], "wsh(multi(1,@0,@1))");
    assert_eq!(
        hot::child_on_cold_seat(Some(&set), &seats, &paths, None, T),
        Ok(vec![])
    );
}

/// Spec §5c L3665: a child on a cold seat is refused with no override (by
/// fingerprint or by the xpub at the seat's origin); on the hot seat it is
/// allowed.
#[test]
fn m10a_guard_child_cold_seat_refused() {
    let a = test_words(0, A_C0K);
    let set = read(&[&a]);
    let child = set.seeds[0].bip85_child(ChildLength::Words24, 0).unwrap();
    let b = seed_of(1, "b");
    let c = seed_of(2, "c");
    let (mut seats, paths) = seat_keys(&[&child, &b, &c, &child], HOT3);
    // By the xpub alone (a record without a fingerprint).
    seats[0].fingerprint = None;
    assert_eq!(
        hot::child_on_cold_seat(Some(&set), &seats, &paths, Some(3), T).unwrap_err(),
        Error::ChildOnColdSeat {
            seat: 0,
            words: 24,
            index: 0,
            parent: 'A'
        }
    );
    assert_eq!(
        Error::ChildOnColdSeat {
            seat: 0,
            words: 24,
            index: 0,
            parent: 'A'
        }
        .to_string(),
        "seat @0 is child 24/0 of seed A: a BIP-85 child may fill only the hot seat"
    );
    // The child on the hot seat only: allowed.
    let parent = &set.seeds[0];
    let (seats, paths) = seat_keys(&[parent, &b, &c, &child], HOT3);
    assert_eq!(
        hot::child_on_cold_seat(Some(&set), &seats, &paths, Some(3), T),
        Ok(vec![])
    );
}

/// Spec §5c L3668 (V): `--hot @3 --hot-child A:24` with A in a 2-of-3
/// passes both guardrails.
#[test]
fn m10a_guard_vec_hot_child_in_2of3() {
    let set = read(&[
        &test_words(0, A_C0K),
        &test_words(1, "b"),
        &test_words(2, "c"),
    ]);
    let parent = hot::hot_child_parent(&set, 0, ChildLength::Words24).unwrap();
    let (_, child) = hot::hot_child_search(
        parent,
        ChildLength::Words24,
        &letters(&[0, 1, 2]),
        &HotHistory::none(),
    )
    .unwrap();
    let (seats, paths) = seat_keys(&[&set.seeds[0], &set.seeds[1], &set.seeds[2], &child], HOT3);
    assert_eq!(hot::same_seed_guard(&walk(HOT3), &seats, false), Ok(vec![]));
    assert_eq!(
        hot::child_on_cold_seat(Some(&set), &seats, &paths, Some(3), T),
        Ok(vec![])
    );
    assert!(hot::hot_cold_guard(&ev(HOT3, &[]), &seats, Some(3), false, &ctx()).is_ok());
    let j = committed("m10a_guard_vec_hot_child_in_2of3");
    assert_eq!(j["template"], HOT3);
    assert_eq!(j["hot_seat"], 3);
    assert_eq!(j["seat_map"], "A,B,C,K");
    assert_eq!(j["same_seed"], "pass");
    assert_eq!(j["children"], "pass");
    assert_eq!(j["hot_cold"], "pass");
    manifest_traces(
        "m10a_guard_vec_hot_child_in_2of3",
        "m10a_guard_vec_hot_child_in_2of3",
    );
}

/// Spec §5c L3750: a hot letter on any other seat is refused, no override.
#[test]
fn m10a_hotcold_hot_letter_other_seat_refused() {
    let e = ev(HOT3, &[]);
    assert_eq!(
        hot::hot_cold_guard(&e, &lettered(&[10, 1, 2, 10]), Some(3), true, &ctx()).unwrap_err(),
        Error::HotLetterOtherSeat {
            letter: 'K',
            seat: 0
        }
    );
    assert!(hot::hot_cold_guard(&e, &lettered(&[0, 1, 2, 10]), Some(3), false, &ctx()).is_ok());
}

/// Spec §5c L3752: the hot key as the `tr()` internal key is refused, no
/// override.
#[test]
fn m10a_hotcold_hot_internal_key_refused() {
    let e = ev("tr(@0,{pk(@1),pk(@2)})", &[]);
    assert_eq!(
        hot::hot_cold_guard(&e, &lettered(&[10, 1, 2]), Some(0), true, &ctx()).unwrap_err(),
        Error::HotInternalKey(0)
    );
}

/// Spec §5c L3782: one seed on a short single-key path and in a multi-key
/// quorum is refused unless `--hot-cold-seed` (its only scope). RB (spec
/// `e69c7f1`, r43 M-4, r44 I-1, r45 I-1/I-2): "under" is closed, so a wait
/// of exactly 2,016 blocks counts; the quorum is §6's (a key set each of
/// whose seats it needs), not the key set of an enumerated path.
#[test]
fn m10a_hotcold_one_template_test() {
    let t = "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1260000))))";
    let e = ev(t, &[]);
    assert_eq!(
        hot::hot_cold_guard(&e, &lettered(&[0, 0, 1]), None, false, &ctx()).unwrap_err(),
        Error::HotColdSeed {
            single: 0,
            quorum: 1,
            when: "now".into()
        }
    );
    let lines = hot::hot_cold_guard(&e, &lettered(&[0, 0, 1]), None, true, &ctx()).unwrap();
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with("`--hot-cold-seed`: seat @0's seed alone spends now"),
        "{lines:?}"
    );
    assert!(hot::hot_cold_guard(&e, &lettered(&[0, 1, 2]), None, false, &ctx()).is_ok());
    // A single-key path behind a lock under the threshold (144 blocks):
    // "after N days" at 540 s a block, rounded down, in hours under a day
    // (errata E33: 144 · 540 s = 77,760 s, 21.6 hours).
    let t2 = "wsh(or_i(and_v(v:pk(@0),older(144)),and_v(v:multi(2,@1,@2),after(1260000))))";
    assert_eq!(
        hot::hot_cold_guard(&ev(t2, &[]), &lettered(&[0, 0, 1]), None, false, &ctx()).unwrap_err(),
        Error::HotColdSeed {
            single: 0,
            quorum: 1,
            when: "after 144 blocks (21 to 27 hours)".into()
        }
    );
    // Just under the threshold: 2,015 · 540 s = 1,088,100 s, 12.6 days.
    let older = |n: u32| {
        format!("wsh(or_i(and_v(v:pk(@0),older({n})),and_v(v:multi(2,@1,@2),after(1260000))))")
    };
    let guard = |n: u32| {
        hot::hot_cold_guard(
            &ev(&older(n), &[]),
            &lettered(&[0, 0, 1]),
            None,
            false,
            &ctx(),
        )
    };
    assert_eq!(
        guard(2015).unwrap_err(),
        Error::HotColdSeed {
            single: 0,
            quorum: 1,
            when: "after 2,015 blocks (12 to 16 days)".into()
        }
    );
    // "Under" is closed (r43 M-4): 2,016 blocks, the threshold itself,
    // counts (2,016 · 540 s = 1,088,640 s, 12.6 days); 2,017 does not.
    assert_eq!(
        guard(2016).unwrap_err(),
        Error::HotColdSeed {
            single: 0,
            quorum: 1,
            when: "after 2,016 blocks (12 to 16 days)".into()
        }
    );
    assert!(guard(2017).is_ok());
    // On the time axis the path and the threshold are both at 660 s a
    // block: older(2400) is 1,584,000 s, over 2,016 · 660 s (the build
    // measured it at 540 s, 1,296,000 s, and refused).
    let t4 = "wsh(or_i(and_v(v:pk(@0),and_v(v:after(1700000000),older(2400))),and_v(v:multi(2,@1,@2),after(1260000))))";
    assert!(time_case(t4).run().is_ok());
    // The quorum is §6's: a `multi(1,…)` is single-key paths, never a
    // quorum, so one seed on @1 and on the short path @0 passes when @1's
    // only multi-key set is `multi(1,@1,@2)` (each seat alone satisfies it).
    let m1 = "wsh(or_i(and_v(v:pk(@0),older(144)),and_v(v:multi(1,@1,@2),after(1260000))))";
    assert!(hot::hot_cold_guard(&ev(m1, &[]), &lettered(&[0, 0, 1]), None, false, &ctx()).is_ok());
    // A dominated path is no quorum: {@0, @1} behind older(5000) is
    // dominated by @0 alone behind older(100), so one seed on @1 and @2
    // passes (the build refused it). Seats are stored, in order of first
    // occurrence: typed @2, @0, @1 are seats 0, 1, 2.
    let dom = "wsh(or_d(pk(@2),and_v(v:pk(@0),or_i(and_v(v:pk(@1),older(5000)),older(100)))))";
    assert!(hot::hot_cold_guard(&ev(dom, &[]), &lettered(&[1, 0, 1]), None, false, &ctx()).is_ok());
    // `--hot-cold-seed` does not cover the no-override refusals.
    assert!(
        hot::hot_cold_guard(
            &ev(HOT3, &[]),
            &lettered(&[10, 1, 2, 10]),
            Some(3),
            true,
            &ctx()
        )
        .is_err()
    );
}

/// Spec §5c L3786: the hot child is its own seed in every hot/cold test: a
/// hot child whose parent sits in a cold quorum passes.
#[test]
fn m10a_hotcold_child_own_seed() {
    let set = read(&[
        &test_words(0, A_C0K),
        &test_words(1, "b"),
        &test_words(2, "c"),
    ]);
    let child = set.seeds[0].bip85_child(ChildLength::Words24, 0).unwrap();
    // HOT3 with an unlocked hot path: the child's parent A is in the quorum.
    let t = "wsh(or_d(multi(2,@0,@1,@2),pkh(@3)))";
    let (seats, _) = seat_keys(&[&set.seeds[0], &set.seeds[1], &set.seeds[2], &child], t);
    assert!(hot::hot_cold_guard(&ev(t, &[]), &seats, Some(3), false, &ctx()).is_ok());
    // Had the parent itself been on the hot seat, the test would refuse.
    let (seats, _) = seat_keys(
        &[&set.seeds[0], &set.seeds[1], &set.seeds[2], &set.seeds[0]],
        t,
    );
    assert!(matches!(
        hot::hot_cold_guard(&ev(t, &[]), &seats, None, false, &ctx()),
        Err(Error::HotColdSeed {
            single: 3,
            quorum: 0,
            ..
        })
    ));
}

/// Spec §5c L3720: a warning for every slot at which the hot path is open.
#[test]
fn m10a_hot_open_slot_warn() {
    // Slot 0 opens after 144 blocks; slot 1 switches the hot path off;
    // slot 2 keeps it.
    // "after N days" at 540 s a block, rounded down; under a day in hours
    // (errata E33: 144 · 540 s = 77,760 s).
    let e = ev(HOT3, &["keep off", "keep keep"]);
    assert_eq!(
        hot::hot_open_slot_warnings(&e, 3, &ctx()).unwrap(),
        vec![
            "at slot 0 the hot key alone spends after 144 blocks (21 to 27 hours): a thief of the hot device can take deposits there".to_owned(),
            "at slot 2 the hot key alone spends after 144 blocks (21 to 27 hours): a thief of the hot device can take deposits there".to_owned(),
        ]
    );
    // "Within" is closed (errata E31): 2,016 blocks warns (2,016 · 540 s is
    // 12.6 days), 2,017 does not.
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(2016))))",
        &[],
    );
    assert_eq!(
        hot::hot_open_slot_warnings(&e, 3, &ctx()).unwrap(),
        vec!["at slot 0 the hot key alone spends after 2,016 blocks (12 to 16 days): a thief of the hot device can take deposits there".to_owned()]
    );
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(2017))))",
        &[],
    );
    assert!(
        hot::hot_open_slot_warnings(&e, 3, &ctx())
            .unwrap()
            .is_empty()
    );
    // A time `older` prints from its seconds: 4,000 · 512 s = 2,048,000 s
    // is over 2,016 · 660 s (no warning); 2,000 · 512 s = 1,024,000 s is
    // 11.85 days.
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(4196304))))",
        &[],
    );
    assert_eq!(
        hot::hot_open_slot_warnings(&e, 3, &ctx()).unwrap(),
        vec!["at slot 0 the hot key alone spends after 11 days: a thief of the hot device can take deposits there".to_owned()]
    );
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(4198304))))",
        &[],
    );
    assert!(
        hot::hot_open_slot_warnings(&e, 3, &ctx())
            .unwrap()
            .is_empty()
    );
    let e = ev("wsh(or_d(multi(2,@0,@1,@2),pkh(@3)))", &[]);
    assert_eq!(
        hot::hot_open_slot_warnings(&e, 3, &ctx()).unwrap(),
        vec!["at slot 0 the hot key alone spends now: a thief of the hot device can take deposits there".to_owned()]
    );
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))",
        &[],
    );
    assert!(
        hot::hot_open_slot_warnings(&e, 3, &ctx())
            .unwrap()
            .is_empty()
    );
}

/// The spec's hot/cold vector at tip time 1,787,000,000 (library level, a
/// given `Ctx`): a zero lead in seconds and a time delta of 87,000,000 s
/// put the anchored time `after()` at the tip itself at the first
/// receivable epoch (1), where it does not bind (E36, r50 I-1: at the tip,
/// not past; the anchor rule shifts a template `after()` to at least the tip
/// plus the lead).
fn time_case(template: &str) -> HotColdDecision {
    HotColdDecision {
        template: template.into(),
        letters: vec![0, 0, 1],
        hot_seat: None,
        tip_height: 900_000,
        tip_time: 1_787_000_000,
        lead_blocks: 4_320,
        lead_seconds: 0,
        delta_height: Some(52_560),
        delta_time: if template.contains("after(1700000000)") {
            Some(87_000_000)
        } else {
            None
        },
    }
}

fn replay_decisions(name: &str) -> serde_json::Value {
    let j = committed(name);
    manifest_traces(name, name);
    for c in j["cases"].as_array().unwrap() {
        let case: HotColdDecision = serde_json::from_value(c["case"].clone()).unwrap();
        assert_eq!(case.outcome(), c["outcome"], "{name}: {}", c["label"]);
    }
    j
}

/// Spec §5c L4597 (RA R0 C-1): the time-axis `older(2400)` single-key path
/// is not under 2,016 · 660 s at 660 s a block, so the hot/cold test passes
/// without `--hot-cold-seed` (the build refused it at 540 s).
#[test]
fn m10a_hotcold_vec_time_older2400_passes() {
    let t = "wsh(or_i(and_v(v:pk(@0),and_v(v:after(1700000000),older(2400))),and_v(v:multi(2,@1,@2),after(1260000))))";
    let case = time_case(t);
    let ev = case.evaluator().unwrap();
    assert_eq!(
        ev.try_first_receivable_epoch(case.ctx().tip, case.ctx().lead)
            .unwrap(),
        Some(1)
    );
    assert_eq!(case.run().unwrap(), Vec::<String>::new());
    let j = replay_decisions("m10a_hotcold_vec_time_older2400_passes");
    assert_eq!(j["cases"][0]["case"]["template"], t);
    assert_eq!(j["cases"][0]["outcome"], serde_json::json!({ "pass": [] }));
}

/// Spec §5c L4701: the seat letters of `--bundle-card`/`--sibling` cards do
/// not make a letter not free (the ruled base rule). RB (RA whole-diff m-2):
/// the search reads them and reports a chosen child whose letter one of
/// them uses ([`hot::HotChildChoice`], for M13a's warning).
#[test]
fn m10a_hotchild_sibling_letters_not_taken() {
    let parent = seed_of(0, A_C0K);
    let k = 10u8;
    let none = hot::hot_child_choice(
        &parent,
        ChildLength::Words24,
        &BTreeSet::new(),
        &HotHistory::none(),
    )
    .unwrap();
    assert_eq!((none.index, none.child.letter()), (0, k));
    assert!(!none.letter_on_other_card);
    // A sibling or bundle card whose seat uses K: child 24/0 is still
    // chosen, and the reuse is reported.
    let mut history = HotHistory::none();
    history.other_card_letters = BTreeSet::from([k, 3, 4]);
    let c =
        hot::hot_child_choice(&parent, ChildLength::Words24, &BTreeSet::new(), &history).unwrap();
    assert_eq!((c.index, c.child.letter()), (0, k));
    assert!(c.letter_on_other_card);
    // `hot_child_search` gives the same child.
    let (i2, child2) =
        hot::hot_child_search(&parent, ChildLength::Words24, &BTreeSet::new(), &history).unwrap();
    assert_eq!((i2, child2.letter()), (0, k));
    // Other cards' letters that are not the chosen child's: no reuse.
    history.other_card_letters = BTreeSet::from([3, 4]);
    let c =
        hot::hot_child_choice(&parent, ChildLength::Words24, &BTreeSet::new(), &history).unwrap();
    assert!(!c.letter_on_other_card);
    // This card's own seat letter K does make it not free.
    let (i3, _) = hot::hot_child_search(
        &parent,
        ChildLength::Words24,
        &BTreeSet::from([k]),
        &history,
    )
    .unwrap();
    assert_eq!(i3, 1);
}

/// A hot/cold decision at the default tip (900,000, 1,700,000,000) and lead
/// (4,320 blocks, 30 days), no hot seat; a template `after()` gets a
/// 52,560-block height delta.
fn decision(template: &str, letters: &[u8]) -> HotColdDecision {
    HotColdDecision {
        template: template.into(),
        letters: letters.to_vec(),
        hot_seat: None,
        tip_height: 900_000,
        tip_time: 1_700_000_000,
        lead_blocks: 4_320,
        lead_seconds: 2_592_000,
        delta_height: template.contains("after(").then_some(52_560),
        delta_time: None,
    }
}

/// Spec §5c L5313 (r44 I-1): `wsh(multi(1,@0,@1))` with seeds A on @0 and
/// B on @1 passes without `--hot-cold-seed`: each seat alone spends now,
/// and no set of two needs both.
#[test]
fn m10a_hotcold_vec_multi1_passes() {
    let case = decision("wsh(multi(1,@0,@1))", &[0, 1]);
    assert_eq!(case.run().unwrap(), Vec::<String>::new());
    let j = replay_decisions("m10a_hotcold_vec_multi1_passes");
    assert_eq!(j["cases"][0]["case"]["template"], "wsh(multi(1,@0,@1))");
    assert_eq!(j["cases"][0]["outcome"], serde_json::json!({ "pass": [] }));
}

/// Spec §5c L5317 (r44 I-1): one seed on @0 and @3 of
/// `wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))` is refused:
/// @3 alone opens within the threshold, and {@0, @1} needs both.
#[test]
fn m10a_hotcold_vec_or_d_pkh_older144_refused() {
    let t = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";
    let want = Error::HotColdSeed {
        single: 3,
        quorum: 0,
        when: "after 144 blocks (21 to 27 hours)".into(),
    };
    assert_eq!(decision(t, &[0, 1, 2, 0]).run().unwrap_err(), want);
    let j = replay_decisions("m10a_hotcold_vec_or_d_pkh_older144_refused");
    assert_eq!(j["cases"][0]["case"]["template"], t);
    assert_eq!(j["cases"][0]["outcome"]["refusal"], want.to_string());
}

/// Spec §6 L6720 (build impact (h), r44 I-1): the {@0, @1} path of
/// `wsh(or_d(pk(@2),and_v(v:pk(@0),or_i(and_v(v:pk(@1),older(5000)),older(100)))))`
/// is dominated by {@0}, so one seed on @1 and @2 passes (the build
/// refused it). Seats are stored, in order of first occurrence: typed @2,
/// @0, @1 are seats 0, 1, 2, so the letters are B, A, B.
#[test]
fn m10a_hotcold_vec_dominated_path_passes() {
    let t = "wsh(or_d(pk(@2),and_v(v:pk(@0),or_i(and_v(v:pk(@1),older(5000)),older(100)))))";
    assert_eq!(decision(t, &[1, 0, 1]).run().unwrap(), Vec::<String>::new());
    let j = replay_decisions("m10a_hotcold_vec_dominated_path_passes");
    assert_eq!(j["cases"][0]["case"]["template"], t);
    assert_eq!(j["cases"][0]["outcome"], serde_json::json!({ "pass": [] }));
}

/// Spec §5c L5739 (V, E40, r52 M-5; `9c0dc44`): σ in both roles.
/// `wsh(and_v(v:pk(@0),or_d(pk(@1),older(144))))` with seeds A on @0 and B
/// on @1: {@0} alone spends after 144 blocks (v({@0}) = 144, within the
/// threshold, below v(∅) = ∞) and {@0, @1} is a quorum (v = 0, and each
/// seat alone is slower), so seed A sits on both, and the refusal names @0
/// for both roles; "after 21 hours" is 144 · 540 s = 21.6 hours.
#[test]
fn m10a_hotcold_vec_sigma_in_both_refused() {
    let t = "wsh(and_v(v:pk(@0),or_d(pk(@1),older(144))))";
    let want = Error::HotColdSeed {
        single: 0,
        quorum: 0,
        when: "after 144 blocks (21 to 27 hours)".into(),
    };
    assert_eq!(decision(t, &[0, 1]).run().unwrap_err(), want);
    let j = replay_decisions("m10a_hotcold_vec_sigma_in_both_refused");
    assert_eq!(j["cases"][0]["case"]["template"], t);
    assert_eq!(j["cases"][0]["case"]["letters"], serde_json::json!([0, 1]));
    assert_eq!(j["cases"][0]["outcome"]["refusal"], want.to_string());
}

/// Spec §5c L5741 (V, E40, r52 M-5; `9c0dc44`):
/// `wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))` with one seed on @0 and
/// @1 (given `--same-seed`, whose guardrail runs first at `create`): v({@0})
/// = v({@1}) = 144 blocks, v({@0, @1}) = 0, v(∅) = ∞. Both seats qualify;
/// σ is the lowest, @0, and the quorum seat the lowest other seat of the
/// seed inside a quorum, @1.
#[test]
fn m10a_hotcold_vec_thresh_same_seed_refused() {
    let t = "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))";
    let want = Error::HotColdSeed {
        single: 0,
        quorum: 1,
        when: "after 144 blocks (21 to 27 hours)".into(),
    };
    assert_eq!(decision(t, &[0, 0]).run().unwrap_err(), want);
    let j = replay_decisions("m10a_hotcold_vec_thresh_same_seed_refused");
    assert_eq!(j["cases"][0]["case"]["template"], t);
    assert_eq!(j["cases"][0]["case"]["letters"], serde_json::json!([0, 0]));
    assert_eq!(j["cases"][0]["outcome"]["refusal"], want.to_string());
}

/// Spec §5c L5729 (E40, r52 M-5; `9c0dc44`): when several seats of the
/// seed qualify, σ is the lowest such seat (not the one opening first), and
/// the quorum seat is the lowest seat of the seed, other than σ, inside a
/// multi-key quorum, else σ; in the stored numbering.
#[test]
fn m10a_hotcold_sigma_lowest_seat() {
    // Seed A on @0, @3 and @4: @3 alone after 144 blocks, @4 alone after
    // 100 (sooner); both qualify, σ = @3. The quorum {@0, @1} holds @0.
    let t = "wsh(or_d(multi(2,@0,@1,@2),or_i(and_v(v:pkh(@3),older(144)),and_v(v:pkh(@4),older(100)))))";
    assert_eq!(
        decision(t, &[0, 1, 2, 0, 0]).run().unwrap_err(),
        Error::HotColdSeed {
            single: 3,
            quorum: 0,
            when: "after 144 blocks (21 to 27 hours)".into(),
        }
    );
    // Seed A on @1 and @2 as well as @3, @4: the quorum seat is the lowest
    // other seat of the seed in a quorum, @1 (not @2).
    assert_eq!(
        decision(t, &[1, 0, 0, 0, 0]).run().unwrap_err(),
        Error::HotColdSeed {
            single: 3,
            quorum: 1,
            when: "after 144 blocks (21 to 27 hours)".into(),
        }
    );
    // Stored numbering: typed out of first-appearance order, the same
    // template stores typed @4, @3 as seats 3, 4; σ is stored @3 (typed @4).
    let typed = "wsh(or_d(multi(2,@0,@1,@2),or_i(and_v(v:pkh(@4),older(144)),and_v(v:pkh(@3),older(100)))))";
    assert_eq!(
        decision(typed, &[0, 1, 2, 0, 0]).run().unwrap_err(),
        Error::HotColdSeed {
            single: 3,
            quorum: 0,
            when: "after 144 blocks (21 to 27 hours)".into(),
        }
    );
}

/// Spec §5c L5302, §6 "Within" and "under" (r43 M-4): "under" is closed,
/// so the time-axis `older(2016)` (2,016 · 660 s, the threshold itself) is
/// refused "after 12 days" (2,016 · 540 s, rounded down), `older(2017)`
/// passes, and the height-axis `older(2016)` is refused too. Replaces the
/// retired `m10a_hotcold_vec_time_older2016_tie_passes`.
#[test]
fn m10a_hotcold_vec_time_older2016_tie_refused() {
    let t = |older: u32| {
        format!(
            "wsh(or_i(and_v(v:pk(@0),and_v(v:after(1700000000),older({older}))),and_v(v:multi(2,@1,@2),after(1260000))))"
        )
    };
    let want = Error::HotColdSeed {
        single: 0,
        quorum: 1,
        when: "after 2,016 blocks (12 to 16 days)".into(),
    };
    assert_eq!(time_case(&t(2016)).run().unwrap_err(), want);
    assert!(time_case(&t(2017)).run().is_ok());
    let height = "wsh(or_i(and_v(v:pk(@0),older(2016)),and_v(v:multi(2,@1,@2),after(1260000))))";
    assert_eq!(time_case(height).run().unwrap_err(), want);
    let j = replay_decisions("m10a_hotcold_vec_time_older2016_tie_refused");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    assert_eq!(cases[0]["outcome"]["refusal"], want.to_string());
    assert_eq!(cases[1]["outcome"], serde_json::json!({ "pass": [] }));
    assert_eq!(cases[2]["outcome"]["refusal"], want.to_string());
}

/// Every M10a hot refusal vector replays through the library.
#[test]
fn m10a_hot_refusal_vectors_replay() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut seen = 0;
    let mut kinds = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.starts_with("m10a_refuse_") || !name.ends_with(".json") {
            continue;
        }
        let stem = name.trim_end_matches(".json");
        let j = committed(stem);
        let case = &j["case"];
        let err: Error = match j["kind"].as_str().unwrap() {
            "hot_seat_test" => hot::hot_seat_test(
                &walk(case["template"].as_str().unwrap()),
                case["seat"].as_u64().unwrap() as u8,
            )
            .unwrap_err(),
            "card" => mr_codec::card::decode_string(case["card"].as_str().unwrap(), T).unwrap_err(),
            "hot_child_search" => {
                let parent = seed_of(0, case["parent_tag"].as_str().unwrap());
                let taken: BTreeSet<u8> = case["taken"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as u8)
                    .collect();
                let len = if case["words"] == 12 {
                    ChildLength::Words12
                } else {
                    ChildLength::Words24
                };
                hot::hot_child_search(&parent, len, &taken, &HotHistory::none()).unwrap_err()
            }
            "same_seed" => {
                let seats = lettered(
                    &case["letters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap() as u8)
                        .collect::<Vec<_>>(),
                );
                hot::same_seed_guard(&walk(case["template"].as_str().unwrap()), &seats, false)
                    .unwrap_err()
            }
            "hot_cold" => {
                let seats = lettered(
                    &case["letters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap() as u8)
                        .collect::<Vec<_>>(),
                );
                let hs = case["hot_seat"].as_u64().map(|v| v as u8);
                hot::hot_cold_guard(
                    &ev(case["template"].as_str().unwrap(), &[]),
                    &seats,
                    hs,
                    false,
                    &ctx(),
                )
                .unwrap_err()
            }
            "hot_flag" => {
                let t =
                    parse_template(case["template"].as_str().unwrap(), Keys::Synthetic, T).unwrap();
                hot::hot_flag_check(
                    &t,
                    case["hot"].as_u64().map(|v| v as u32),
                    case["hot_child"].as_bool().unwrap(),
                )
                .unwrap_err()
            }
            "hot_child_parent" => {
                let words: Vec<String> = case["seeds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| spec_words(v.as_str().unwrap()))
                    .collect();
                let refs: Vec<&str> = words.iter().map(String::as_str).collect();
                let set = read(&refs);
                let len = if case["words"] == 12 {
                    ChildLength::Words12
                } else {
                    ChildLength::Words24
                };
                hot::hot_child_parent(&set, case["letter"].as_u64().unwrap() as u8, len)
                    .map(|_| ())
                    .unwrap_err()
            }
            "child_on_cold_seat" => {
                let words: Vec<String> = case["seeds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| spec_words(v.as_str().unwrap()))
                    .collect();
                let refs: Vec<&str> = words.iter().map(String::as_str).collect();
                let set = read(&refs);
                let seats: Vec<hot::SeatKey> = case["seats"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| {
                        let s = SeedSpec(v.as_str().unwrap().into()).seed().unwrap();
                        hot::SeatKey {
                            letter: Some(s.letter()),
                            fingerprint: Some(s.master_fingerprint()),
                            xpub: None,
                        }
                    })
                    .collect();
                hot::child_on_cold_seat(Some(&set), &seats, &[], None, T).unwrap_err()
            }
            _ => continue,
        };
        let got = err.to_string();
        kinds.insert(variant(&err));
        assert_eq!(got, j["refusal"].as_str().unwrap(), "{stem}");
        for row in j["trace_rows"].as_array().unwrap() {
            manifest_traces(stem, row.as_str().unwrap());
        }
        seen += 1;
    }
    assert!(seen >= 7, "{seen} hot refusal vectors");
    // Every stage B refusal kind has a vector (the M10a fold, AB M-5).
    let every: BTreeSet<String> = [
        "HotSeatTest",
        "BundleChildSeatNotHot",
        "HotNeedsHotChild",
        "HotPlaceholderUnknown",
        "HotChildNoFreeLetter",
        "HotChildParentMissing",
        "HotParentIsChild",
        "HotParentSharedLetter",
        "SameSeed",
        "ChildOnColdSeat",
        "HotLetterOtherSeat",
        "HotInternalKey",
        "HotColdSeed",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    assert_eq!(kinds, every, "every stage B refusal kind is vectored");
}

fn variant(e: &Error) -> String {
    format!("{e:?}")
        .split(['(', ' ', '{'])
        .next()
        .unwrap()
        .to_owned()
}

/// A seed spec's words (`"<L>/<tag>"` or `"<L>/<tag>/<words>/<index>"`).
fn spec_words(spec: &str) -> String {
    SeedSpec(spec.into()).words().unwrap().to_string()
}
