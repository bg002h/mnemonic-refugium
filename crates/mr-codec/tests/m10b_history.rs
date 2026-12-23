//! M10b stage A: the hot-child floor and history (spec §5c "Hot seed from a
//! BIP-85 child": "One floor per parent, across both lengths", the history
//! floor, "The history input is mandatory", `--first-hot-child`,
//! `--retire-child`, `--compromised`, "Parent confirmation for (i)", the
//! floor prints, "When the 16 indexes run out").
//!
//! The parent is `A13` (`m10a_common::A_C0K`), whose children letters come
//! from the independent Python BIP-85 oracle: 24-word, indexes 0 … 15,
//! K D E J L J E E J J A L A K A K; 12-word B B O K A M F L F G E L D E C N.
//! The given cards' cold seats have letters I and P, which no child of A13
//! at either length has, so each card's hot seat is its child's letter.

use crate::m10b_common;

use m10b_common::m10a_common::*;
use m10b_common::*;
use mr_codec::Error;
use mr_codec::Network;
use mr_codec::history::{self, ChildRef, HistoryCard, HotRequest, RetiredBy, Standing};
use mr_codec::hot::{self, HotHistory};
use mr_codec::seeds::Seed;

// ---------------------------------------------------------------- the floor

/// Spec §5c "One floor per parent, across both lengths": the floor of L is
/// the highest index a given card's child entry names for L at either
/// length, or a `--retire-child` names; child 12/i and 24/i use up one
/// index; another parent's entries change nothing.
#[test]
fn m10b_floor_one_per_parent() {
    let p = parent();
    let b = test_seed(1, "b");
    let mut h = history(vec![
        card("S1", &p, W24, 2, Fp::Real),
        card("S2", &p, W12, 4, Fp::Real),
        // Child 24/9 of seed B: another parent.
        card("S3", &b, W24, 9, Fp::Real),
    ]);
    h.retire = vec![retire("A/24/3")];
    let f = history::floors(&p, &h).unwrap();
    assert_eq!((f.floor, f.history_floor), (Some(4), Some(4)));
    assert_eq!(f.cards.len(), 2, "S3 names seed B");
    // A retirement at the other length above both cards.
    h.retire.push(retire("A/12/6"));
    let f = history::floors(&p, &h).unwrap();
    assert_eq!((f.floor, f.history_floor), (Some(6), Some(6)));
    // Either length searches above the shared floor: 24/7 is E, 12/7 is L.
    assert_eq!(search(&p, W24, &[], &h), Ok((7, 4)));
    assert_eq!(search(&p, W12, &[], &h), Ok((7, 11)));
    // Seed B's own floor is its card's 9 alone.
    let fb = history::floors(&b, &h).unwrap();
    assert_eq!(fb.floor, Some(9));
}

/// Spec §5c "The **history floor** of L": the same highest index over
/// history inputs only (confirmed or owner's-own cards, `--compromised`
/// cards, `--retire-child`); an unconfirmed card the owner does not claim
/// raises the floor but never the history floor.
#[test]
fn m10b_floor_history() {
    let p = parent();
    let mut h = history(vec![
        card("S", &p, W24, 2, Fp::Real),
        card("U", &p, W24, 7, Fp::None),
    ]);
    let f = history::floors(&p, &h).unwrap();
    assert_eq!((f.floor, f.history_floor), (Some(7), Some(2)));
    assert_eq!(f.cards[1].standing, Standing::Unconfirmed);
    assert!(!f.cards[1].history_input);
    // The owner's "yes" makes U history.
    h.cards[1].owner_own = true;
    let f = history::floors(&p, &h).unwrap();
    assert_eq!(f.history_floor, Some(7));
    assert!(f.cards[1].history_input);
    // So does `--compromised U`, with no question asked.
    h.cards[1].owner_own = false;
    h.compromised = vec!["U".into()];
    let f = history::floors(&p, &h).unwrap();
    assert_eq!(f.history_floor, Some(7));
    // A `--retire-child` alone is history.
    let mut r = HotHistory::none();
    r.retire = vec![retire("A/12/5")];
    let f = history::floors(&p, &r).unwrap();
    assert_eq!((f.floor, f.history_floor), (Some(5), Some(5)));
}

/// Spec §5c: "The search takes the **first index above the floor** whose
/// child … has a free letter, and passes over every index at or below the
/// floor."
#[test]
fn m10b_floor_search_above() {
    let p = parent();
    let mut h = HotHistory::none();
    h.retire = vec![retire("A/24/3")];
    // 24/4 is L, 24/5 J; indexes 0 … 3 (K D E J) are passed over although
    // their letters are free.
    assert_eq!(search(&p, W24, &[], &h), Ok((4, 11)));
    assert_eq!(search(&p, W24, &[11], &h), Ok((5, 9)));
    // A card at index 0 is a floor of 0: index 0 is never taken.
    let h = history(vec![card("S", &p, W24, 0, Fp::Real)]);
    assert_eq!(search(&p, W24, &[], &h), Ok((1, 3)));
    // No floor: from index 0.
    assert_eq!(search(&p, W24, &[], &HotHistory::none()), Ok((0, 10)));
    // `search_above` itself.
    let (i, c) = history::search_above(&p, W12, &letters(&[]), Some(2)).unwrap();
    assert_eq!((i, c.letter()), (3, 10));
}

/// Spec §5c: "A `--retire-child` of another parent changes nothing in this
/// search and is printed as such; one without `--hot-child` is refused."
#[test]
fn m10b_retire_child_rules() {
    let p = parent();
    // Without `--hot-child`.
    let mut h = HotHistory::none();
    h.retire = vec![retire("A/24/3")];
    assert_eq!(
        history::check_history_flags(None, &h),
        Err(Error::RetireChildNeedsHotChild("A/24/3".into()))
    );
    assert_eq!(
        Error::RetireChildNeedsHotChild("A/24/3".into()).to_string(),
        "`--retire-child A/24/3` needs `--hot-child`: it raises the floor of a hot-child search, and this run has none"
    );
    // Another parent's: printed, and no floor for A.
    let mut h = history(vec![card("S", &p, W24, 1, Fp::Real)]);
    h.retire = vec![retire("B/24/9")];
    let line = "`--retire-child B/24/9` names a child of seed B, not of seed A, the hot child's parent: it changes nothing in this search";
    assert_eq!(
        history::check_history_flags(Some(A), &h),
        Ok(vec![line.to_owned()])
    );
    assert_eq!(history::floors(&p, &h).unwrap().floor, Some(1));
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!(pl.child.index, 2);
    assert!(pl.prints.iter().any(|l| l == line), "{:?}", pl.prints);
    // It is no history input for A.
    let mut only = HotHistory::none();
    only.retire = vec![retire("B/24/9")];
    assert_eq!(
        plan(&p, W24, &only).unwrap_err(),
        Error::HotChildHistoryMissing('A')
    );
    // The value's form.
    assert_eq!(
        retire("P/12/15"),
        ChildRef {
            parent: 15,
            length: W12,
            index: 15
        }
    );
    assert_eq!(retire("A/24/0").text(), "A/24/0");
    assert_eq!(retire("A/24/0").child_text(), "24/0");
    for bad in [
        "A/24/16", "Q/24/1", "A/18/1", "A/24", "A/24/1/2", "a/24/1", "A/24/01", "A/24/-1", "A/24/",
    ] {
        assert_eq!(
            ChildRef::parse(bad),
            Err(Error::RetireChildSyntax(bad.into())),
            "{bad}"
        );
    }
}

/// Spec §5c `--compromised <set-id>` in `create`: the card must be given,
/// the flag needs `--hot-child`; the card is a history input (whether or not
/// its parent is confirmed), retires its child, and suppresses the
/// `--hot-on` hint for itself; one whose child entry names another parent,
/// or that has none, changes nothing in the search.
#[test]
fn m10b_compromised_create_rules() {
    let p = parent();
    // Not given.
    let mut h = history(vec![card("S", &p, W24, 0, Fp::Real)]);
    h.compromised = vec!["T".into()];
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::CompromisedCardNotGiven("T".into())
    );
    assert_eq!(
        Error::CompromisedCardNotGiven("T".into()).to_string(),
        "`--compromised T` names a card that is not given: give set T as `--sibling` too (§7a step (3); `--bundle-card` would also list it on this card's bundle for good, §3)"
    );
    // Without `--hot-child`.
    h.compromised = vec!["S".into()];
    assert_eq!(
        history::check_history_flags(None, &h),
        Err(Error::CompromisedNeedsHotChild("S".into()))
    );
    // An unconfirmed card given with `--compromised` is history, and its
    // child is retired: the search takes an index strictly above it.
    let mut h = history(vec![card("S", &p, W24, 0, Fp::None)]);
    h.compromised = vec!["S".into()];
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!(pl.child.index, 1);
    assert_eq!(pl.floors.history_floor, Some(0));
    assert_eq!(
        pl.floors.retired,
        vec![history::Retired {
            child: retire("A/24/0"),
            by: RetiredBy::Compromised("S".into()),
        }]
    );
    assert_eq!(pl.compromised, vec!["S".to_owned()]);
    // No `--hot-on` hint for it; the same card not compromised gets one.
    assert!(
        !pl.prints.iter().any(|l| l.contains("--hot-on")),
        "{:?}",
        pl.prints
    );
    let h2 = history(vec![card("S", &p, W24, 0, Fp::Real)]);
    let pl2 = plan(&p, W24, &h2).unwrap();
    assert!(pl2.prints.iter().any(|l| l.contains("pass `--hot-on S`")));
    // A compromised card of another parent, or with no child entry, changes
    // nothing: no floor, and no history input for A.
    let b = test_seed(1, "b");
    let mut h = history(vec![
        card("SB", &b, W24, 3, Fp::Real),
        HistoryCard::new("SN", &[I, P]),
    ]);
    h.compromised = vec!["SB".into(), "SN".into()];
    assert_eq!(history::floors(&p, &h).unwrap().floor, None);
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::HotChildHistoryMissing('A')
    );
    h.first_hot_child = Some(A);
    assert_eq!(plan(&p, W24, &h).unwrap().child.index, 0);
}

// -------------------------------------------------------------- history input

/// Spec §5c "**The history input is mandatory**": every `--hot-child`
/// run refuses without one for its parent.
#[test]
fn m10b_history_input_mandatory() {
    let p = parent();
    for hot_seat in [true, false] {
        let r = HotRequest {
            hot_seat,
            ..req(&p, W24)
        };
        assert_eq!(
            history::plan_hot_child(&r, &HotHistory::none()).unwrap_err(),
            Error::HotChildHistoryMissing('A')
        );
    }
    // An unconfirmed card the owner does not claim, or a disproved one, is
    // no history input; the disproved card is named in the refusal (errata
    // E53 R3-5).
    let h = history(vec![card("U", &p, W24, 3, Fp::None)]);
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::HotChildHistoryMissing('A')
    );
    let h = history(vec![card("U", &p, W24, 3, Fp::Wrong)]);
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::HotChildHistoryDisproved {
            letter: 'A',
            id: "U".into(),
            entry: "A/24/3".into(),
            seed: 0,
            passphrase: false,
        }
    );
    // Each history input suffices.
    let confirmed = history(vec![card("S", &p, W24, 3, Fp::Real)]);
    assert_eq!(plan(&p, W24, &confirmed).unwrap().child.index, 4);
    let cheap = history(vec![cheap_card("S", &p, W24, 3)]);
    assert!(
        plan(&p, W24, &cheap).is_err(),
        "a cheap-wallet card is unconfirmed"
    );
    let mut own = history(vec![cheap_card("S", &p, W24, 3)]);
    own.cards[0].owner_own = true;
    assert_eq!(plan(&p, W24, &own).unwrap().child.index, 4);
    let mut retired = HotHistory::none();
    retired.retire = vec![retire("A/12/3")];
    assert_eq!(plan(&p, W24, &retired).unwrap().child.index, 4);
    let mut first = HotHistory::none();
    first.first_hot_child = Some(A);
    let pl = plan(&p, W24, &first).unwrap();
    assert_eq!(pl.child.index, 0);
    assert!(pl.first_hot_child);
}

/// Spec §5c: the newest hot card of L is the one with the **highest
/// index**, not the one made or given last.
#[test]
fn m10b_history_newest_highest_index() {
    let p = parent();
    let s = card("S", &p, W24, 5, Fp::Real);
    let t = card("T", &p, W24, 2, Fp::Real);
    for cards in [vec![s.clone(), t.clone()], vec![t.clone(), s.clone()]] {
        let h = history(cards);
        let f = history::floors(&p, &h).unwrap();
        assert_eq!(f.history_floor, Some(5));
        assert_eq!(plan(&p, W24, &h).unwrap().child.index, 6);
    }
    // The other length counts the same.
    let h = history(vec![t, card("R", &p, W12, 6, Fp::Real), s]);
    assert_eq!(plan(&p, W24, &h).unwrap().child.index, 7);
}

/// Spec §5c: `--first-hot-child <L>` is refused beside any other history
/// input for L (a given card whose child entry names L, confirmed or the
/// owner's own, or a `--retire-child` of L); an unconfirmed card that is
/// not the owner's own does not contradict it and still raises the floor.
#[test]
fn m10b_first_hot_child_exclusive() {
    let p = parent();
    let mut h = history(vec![card("S", &p, W24, 1, Fp::Real)]);
    h.first_hot_child = Some(A);
    let e = plan(&p, W24, &h).unwrap_err();
    assert_eq!(
        e,
        Error::FirstHotChildContradicted {
            letter: 'A',
            by: "set S's child entry names A/24/1".into()
        }
    );
    assert_eq!(
        e.to_string(),
        "`--first-hot-child A` attests that seed A never issued a hot child, but set S's child entry names A/24/1: drop `--first-hot-child A`"
    );
    let mut h = HotHistory::none();
    h.first_hot_child = Some(A);
    h.retire = vec![retire("A/24/1")];
    assert_eq!(
        plan(&p, W24, &h).unwrap_err().to_string(),
        "`--first-hot-child A` attests that seed A never issued a hot child, but `--retire-child A/24/1` names one: drop `--first-hot-child A`"
    );
    let mut h = history(vec![card("U", &p, W24, 1, Fp::None)]);
    h.cards[0].owner_own = true;
    h.first_hot_child = Some(A);
    assert!(matches!(
        plan(&p, W24, &h),
        Err(Error::FirstHotChildContradicted { .. })
    ));
    // Unconfirmed and not claimed: allowed, the floor raised to 1.
    h.cards[0].owner_own = false;
    let pl = plan(&p, W24, &h).unwrap();
    assert_eq!((pl.child.index, pl.first_hot_child), (2, true));
    // A disproved card neither contradicts nor raises.
    let mut h = history(vec![card("X", &p, W24, 1, Fp::Wrong)]);
    h.first_hot_child = Some(A);
    assert_eq!(plan(&p, W24, &h).unwrap().child.index, 0);
    // Another seed's letter.
    let mut h = HotHistory::none();
    h.first_hot_child = Some(1);
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::FirstHotChildOtherParent {
            letter: 'B',
            parent: 'A'
        }
    );
}

/// Spec §5c: "A card whose child entry is disproved by parent confirmation
/// … is no history input" (nor a floor).
#[test]
fn m10b_history_disproved_not_input() {
    let p = parent();
    // By fingerprint.
    let h = history(vec![card("X", &p, W24, 4, Fp::Wrong)]);
    let f = history::floors(&p, &h).unwrap();
    assert_eq!(f.cards[0].standing, Standing::Disproved);
    assert!(!f.cards[0].history_input);
    assert_eq!((f.floor, f.history_floor), (None, None));
    assert_eq!(
        plan(&p, W24, &h).unwrap_err(),
        Error::HotChildHistoryDisproved {
            letter: 'A',
            id: "X".into(),
            entry: "A/24/4".into(),
            seed: 0,
            passphrase: false,
        }
    );
    // By the child letter the entry carries (a cheap-wallet card too).
    let mut k = cheap_card("Y", &p, W24, 4);
    k.child.as_mut().unwrap().child.child_letter = 0;
    let mut h = history(vec![k]);
    h.first_hot_child = Some(A);
    let f = history::floors(&p, &h).unwrap();
    assert_eq!(f.cards[0].standing, Standing::Disproved);
    assert_eq!(plan(&p, W24, &h).unwrap().child.index, 0);
}

/// Spec §5c: the history-missing refusal's text.
#[test]
fn m10b_history_missing_refused_text() {
    assert_eq!(
        Error::HotChildHistoryMissing('A').to_string(),
        "seed A's hot-child history is missing: give your newest card with a hot child of seed A (`--sibling` or `--bundle-card`), or, if that card is lost, `--retire-child` with the newest child of seed A your kit notes list; if seed A has never issued a hot child, pass `--first-hot-child A`"
    );
    let p = parent();
    assert_eq!(
        plan(&p, W12, &HotHistory::none()).unwrap_err().to_string(),
        Error::HotChildHistoryMissing('A').to_string()
    );
}

// ------------------------------------------------------- parent confirmation

/// Spec §5c "**Parent confirmation for (i)**": confirmed by the xpub at the
/// hot seat (`--sibling-keys`) or by that seat's master fingerprint (TLV),
/// each compared with the child the parent derives there; the child's
/// letter can only disprove; a mismatch of any disproves.
#[test]
fn m10b_parent_confirmation() {
    let p = parent();
    let c3 = child(&p, W24, 3);
    let st = |k: &HistoryCard| history::confirm(&p, k).unwrap();
    assert_eq!(st(&card("S", &p, W24, 3, Fp::Real)), Standing::Confirmed);
    assert_eq!(st(&card("S", &p, W24, 3, Fp::Wrong)), Standing::Disproved);
    // A letter match alone (no fingerprint, no xpub; or no hot seat).
    assert_eq!(st(&card("S", &p, W24, 3, Fp::None)), Standing::Unconfirmed);
    assert_eq!(st(&cheap_card("S", &p, W24, 3)), Standing::Unconfirmed);
    // By xpub at the hot seat's path.
    let mut k = card("S", &p, W24, 3, Fp::None);
    k.xpubs[2] = Some(c3.xpub_at(&hot_path(), Network::Testnet).unwrap());
    assert_eq!(st(&k), Standing::Confirmed);
    // The network of the given xpub does not matter; its key does.
    k.xpubs[2] = Some(c3.xpub_at(&hot_path(), Network::Main).unwrap());
    assert_eq!(st(&k), Standing::Confirmed);
    k.xpubs[2] = Some(
        c3.xpub_at(&"m/270028'/1'/1'".parse().unwrap(), Network::Testnet)
            .unwrap(),
    );
    assert_eq!(st(&k), Standing::Disproved);
    // A good xpub with a wrong fingerprint: any mismatch disproves.
    let mut k = card("S", &p, W24, 3, Fp::Wrong);
    k.xpubs[2] = Some(c3.xpub_at(&hot_path(), Network::Testnet).unwrap());
    assert_eq!(st(&k), Standing::Disproved);
    // The same entropy with another passphrase is another parent.
    let other = Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &test_entropy(A, A_C0K, 32),
        "x",
    )
    .unwrap();
    assert_eq!(
        history::confirm(&other, &card("S", &p, W24, 3, Fp::Real)).unwrap(),
        Standing::Disproved
    );
    // From a decoded card: its Fingerprints TLV names the hot seat's key.
    let k = decoded_card(&c3, 3);
    assert_eq!(k.hot_seat(), Some(2));
    assert_eq!(k.fingerprints[2], Some(c3.master_fingerprint()));
    assert_eq!(k.hot_seat_rule, None);
    assert_eq!(st(&k), Standing::Confirmed);
}

/// Spec §5c: the disproof print.
#[test]
fn m10b_parent_disproved_print() {
    let p = parent();
    let mut h = history(vec![card("X", &p, W24, 4, Fp::Wrong)]);
    let line = "set X's child entry A/24/4 is not this seed's child: it sets no floor";
    assert_eq!(
        history::floors(&p, &h).unwrap().prints,
        vec![line.to_owned()]
    );
    assert_eq!(
        history::disproof_text("X", &retire("A/24/4")),
        line.to_owned()
    );
    h.first_hot_child = Some(A);
    let pl = plan(&p, W24, &h).unwrap();
    assert!(pl.prints.iter().any(|l| l == line));
    // A confirmed card prints nothing of the kind.
    let h = history(vec![card("S", &p, W24, 4, Fp::Real)]);
    assert!(history::floors(&p, &h).unwrap().prints.is_empty());
}

/// Spec §5c: the floor skip print, in its three forms (a card, a
/// `--retire-child`, a compromised card), printed only when the floor
/// passes over indexes.
#[test]
fn m10b_floor_skip_print() {
    let p = parent();
    let skip = |h: &HotHistory| -> Vec<String> {
        plan(&p, W24, h)
            .unwrap()
            .prints
            .into_iter()
            .filter(|l| l.starts_with("indexes ≤"))
            .collect()
    };
    let h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
    assert_eq!(
        skip(&h),
        vec![
            "indexes ≤ 2 of seed A's children, both lengths, skipped: at or below set S's hot child 24/2"
        ]
    );
    let mut h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
    h.retire = vec![retire("A/12/5")];
    assert_eq!(
        skip(&h),
        vec![
            "indexes ≤ 5 of seed A's children, both lengths, skipped: at or below child 12/5 named by `--retire-child`"
        ]
    );
    let mut h = history(vec![card("C", &p, W24, 3, Fp::Real)]);
    h.compromised = vec!["C".into()];
    assert_eq!(
        skip(&h),
        vec![
            "indexes ≤ 3 of seed A's children, both lengths, skipped: at or below the hot child 24/3 of compromised set C (if the lost child filled only a cold seat there, this one may be live)"
        ]
    );
    // An unconfirmed card's floor is a card's.
    let mut h = history(vec![card("U", &p, W24, 1, Fp::None)]);
    h.first_hot_child = Some(A);
    assert_eq!(
        skip(&h),
        vec![
            "indexes ≤ 1 of seed A's children, both lengths, skipped: at or below set U's hot child 24/1"
        ]
    );
    // No floor, no print.
    let mut h = HotHistory::none();
    h.first_hot_child = Some(A);
    assert!(skip(&h).is_empty());
}

/// Spec §5c: "to keep set <id>'s live hot device on this set, pass
/// `--hot-on <id>`", printed when that set's child is at the history floor
/// and no retired child sits at or above its index.
#[test]
fn m10b_hoton_hint_print() {
    let p = parent();
    let hints = |h: &HotHistory, hot_seat: bool| -> Vec<String> {
        let r = HotRequest {
            hot_seat,
            ..req(&p, W24)
        };
        history::plan_hot_child(&r, h)
            .unwrap()
            .prints
            .into_iter()
            .filter(|l| l.contains("--hot-on"))
            .collect()
    };
    let h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
    assert_eq!(
        hints(&h, true),
        vec!["to keep set S's live hot device on this set, pass `--hot-on S`"]
    );
    // No hot seat on the new card: the sharing form's hint (spec PR 45,
    // §5c *Sharing the cheap wallet*).
    assert_eq!(
        hints(&h, false),
        vec![
            "to name set S's cheap hot wallet on this card in place of a new child, pass `--hot-on S` (the sharing form)"
        ]
    );
    // A retired child at or above its index suppresses it.
    for r in ["A/24/2", "A/12/2", "A/24/4"] {
        let mut h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
        h.retire = vec![retire(r)];
        assert!(hints(&h, true).is_empty(), "{r}");
    }
    // A retirement below it does not.
    let mut h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
    h.retire = vec![retire("A/24/1")];
    assert_eq!(hints(&h, true).len(), 1);
    // Review M10b m-1: two history inputs at the history floor naming
    // different children (T 24/2, V 12/2): neither is "the one" at the
    // floor, and `--hot-on` of either is refused (shares index), so no hint.
    let h = history(vec![
        card("T", &p, W24, 2, Fp::Real),
        card("V", &p, W12, 2, Fp::Real),
    ]);
    assert!(hints(&h, true).is_empty());
    // A compromised card gets none.
    let mut h = history(vec![card("S", &p, W24, 2, Fp::Real)]);
    h.compromised = vec!["S".into()];
    assert!(hints(&h, true).is_empty());
    // An older card below the history floor gets none; an unconfirmed card
    // above it does not move the history floor.
    let h = history(vec![
        card("S", &p, W24, 2, Fp::Real),
        card("T", &p, W24, 1, Fp::Real),
        card("U", &p, W24, 6, Fp::None),
    ]);
    assert_eq!(
        hints(&h, true),
        vec!["to keep set S's live hot device on this set, pass `--hot-on S`"]
    );
    // A cheap-wallet-only card has no hot device on a seat to keep.
    let mut h = history(vec![cheap_card("S", &p, W24, 2)]);
    h.cards[0].owner_own = true;
    assert!(hints(&h, true).is_empty());
}

/// Spec §5c "When the 16 indexes run out": the refusal names the cause
/// with the floor ("the plain "no free letter" text only when the floor is
/// empty, and only "give another cold seed as parent" when the floor is
/// 15"); no index of 16 or higher is ever taken.
#[test]
fn m10b_hotchild_exhausted_floor_refused() {
    let p = parent();
    // Floor 12: 13 K, 14 A (the parent's own), 15 K.
    let mut h = HotHistory::none();
    h.retire = vec![retire("A/24/12")];
    let e = hot::hot_child_search(&p, W24, &letters(&[10]), &h).unwrap_err();
    assert_eq!(
        e,
        Error::HotChildExhaustedFloor {
            parent: 'A',
            words: 24,
            floor: 12
        }
    );
    assert_eq!(
        e.to_string(),
        "no free hot child of seed A at 24 words: indexes 0 … 12 are used by earlier or retired children of either length, and the rest have letters taken on this card: try the other length, whose children above the floor have other letters, or give another cold seed as parent"
    );
    // The other length above 12: 12/13 is E, free.
    assert_eq!(search(&p, W12, &[10], &h), Ok((13, 4)));
    // Floor 15: nothing is left at either length.
    h.retire = vec![retire("A/12/15")];
    for len in [W24, W12] {
        let e = hot::hot_child_search(&p, len, &letters(&[]), &h).unwrap_err();
        assert_eq!(
            e,
            Error::HotChildExhaustedAll {
                parent: 'A',
                words: len.words()
            }
        );
    }
    assert_eq!(
        Error::HotChildExhaustedAll {
            parent: 'A',
            words: 24
        }
        .to_string(),
        "no free hot child of seed A at 24 words: indexes 0 … 15 are used by earlier or retired children of either length: give another cold seed as parent"
    );
    // The plan refuses the same way (floor 13, 14 is A, 15 K taken): never
    // index 16.
    h.retire = vec![retire("A/24/13")];
    let r = HotRequest {
        taken: vec![(10, history::TakenBy::Seat(0))],
        ..req(&p, W24)
    };
    assert!(matches!(
        history::plan_hot_child(&r, &h),
        Err(Error::HotChildExhaustedFloor { floor: 13, .. })
    ));
    // No floor: the plain text.
    assert_eq!(
        hot::hot_child_search(&p, W24, &letters(&[10, 3, 4, 9, 11]), &HotHistory::none())
            .unwrap_err(),
        Error::HotChildNoFreeLetter('A')
    );
    // Whatever the floor and the taken letters, an index found is below 16.
    for f in 0..16u32 {
        let mut h = HotHistory::none();
        h.retire = vec![ChildRef {
            parent: A,
            length: W12,
            index: f,
        }];
        if let Ok((i, _)) = search(&p, W24, &[], &h) {
            assert!(i > f && i < 16, "floor {f}: index {i}");
        }
    }
}
