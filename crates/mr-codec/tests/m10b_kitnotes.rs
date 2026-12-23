//! M10b stage C: the hot-child history lines of the creator's kit notes
//! (spec §5c "One device, one child", `--first-hot-child`, "The retired
//! list is an input, not a card field", `--hot-on`'s "shares child" line,
//! `--compromised`) and §7a's COMPROMISED label.

use crate::m10b_common;

use m10b_common::m10a_common::test_seed;
use m10b_common::*;
use mr_codec::corpus_m10a::{KIT_R21I3, KitCase};
use mr_codec::header::ChildLength;
use mr_codec::history::{self, HistoryCard, HotChildPlan};
use mr_codec::hot::HotHistory;
use mr_codec::kits::{self, KitCard, KitHot};

fn first_plan() -> HotChildPlan {
    let p = parent();
    let mut h = HotHistory::none();
    h.first_hot_child = Some(A);
    plan(&p, W24, &h).unwrap()
}

fn hot_on_plan(ids: &[&str], cards: Vec<HistoryCard>) -> HotChildPlan {
    let p = parent();
    let mut h = history(cards);
    h.hot_on = ids.iter().map(|s| (*s).to_owned()).collect();
    plan(&p, W24, &h).unwrap()
}

const NEWEST: &str = "newest hot child of seed A known to this create";
const SHARES: &str = "shares child";

/// Spec §5c: one line per device, "device <name>: child <len>/<i> of seed
/// <L>; sets <id>, …", and the on-screen merge print; the lines go into
/// the creator's kit notes only, before the every-kit run.
#[test]
fn m10b_kitnote_device_line() {
    let pl = first_plan();
    let notes = pl.creator_notes("S", "Alice's phone");
    assert_eq!(
        notes[0],
        "device Alice's phone: child 24/0 of seed A; sets S"
    );
    assert_eq!(
        history::device_line("P", &retire("A/12/3"), &["S", "T"]),
        "device P: child 12/3 of seed A; sets S, T"
    );
    assert_eq!(
        pl.screen_prints("S", "Alice's phone"),
        vec![
            "device Alice's phone: if an earlier line names this device, copy its children and sets into this one"
        ]
    );
    assert_eq!(
        history::device_merge_print("Alice's phone"),
        "device Alice's phone: if an earlier line names this device, copy its children and sets into this one"
    );
    // Into the creator's kit, after the hot-child lines and before the
    // privacy line; no other kit has them.
    let case = KitCase::new(KIT_R21I3, "A,K,H", &["alice=creator:A", "bob=heir:H"]);
    let ev = case.evaluator().unwrap();
    let mut card = KitCard::new(
        &ev,
        case.ctx().unwrap(),
        &[0, 10, 7],
        mr_codec::Network::Testnet,
    );
    card.hot = Some(KitHot {
        seat: Some(1),
        parent: 0,
        length: ChildLength::Words24,
        index: 0,
        child_letter: 10,
        parent_fingerprint: None,
        parent_passphrase: false,
    });
    card.history_notes = notes.clone();
    let kits = kits::build_kits(&card, &case.role_decls().unwrap()).unwrap();
    let alice = &kits.kit("alice").unwrap().notes;
    let at = |line: &str| alice.iter().position(|l| l == line);
    let privacy = alice
        .iter()
        .position(|l| l.starts_with("whoever holds this kit can see"))
        .unwrap();
    for n in &notes {
        assert!(at(n).unwrap() < privacy, "{n}");
    }
    assert_eq!(at(&notes[1]), at(&notes[0]).map(|i| i + 1), "in order");
    let bob = &kits.kit("bob").unwrap().notes;
    assert!(!bob.iter().any(|l| notes.contains(l)));
    // Without history lines the creator's kit is as before.
    card.history_notes = Vec::new();
    let plain = kits::build_kits(&card, &case.role_decls().unwrap()).unwrap();
    assert_eq!(
        plain.kit("alice").unwrap().notes.len() + notes.len(),
        alice.len()
    );
}

/// Spec §5c: a `--hot-on` run writes no device line of its own: its note
/// asks the owner to add the new set to the device line that lists the
/// child (spec PR 63 (10)(b); it was "the `--hot-on` cards join the line").
#[test]
fn m10b_kitnote_device_sets() {
    let p = parent();
    let pl = hot_on_plan(
        &["S", "T"],
        vec![
            card("S", &p, W24, 1, Fp::Real),
            card("T", &p, W24, 1, Fp::Real),
        ],
    );
    assert_eq!(
        pl.creator_notes("V", "phone P")[0],
        "child 24/1 of seed A is already on a device: load nothing; add set V to each device line in your kit notes that lists child 24/1 of seed A"
    );
    assert!(
        !pl.creator_notes("V", "phone P")
            .iter()
            .any(|l| l.starts_with("device ")),
        "no device line"
    );
}

/// Spec §5c: the `--first-hot-child` kit note.
#[test]
fn m10b_kitnote_first_hot_child() {
    let pl = first_plan();
    let line = "seed A's first hot child, 24/0, went to set S: from now on give set S, or your newest card with a child of seed A, to every `create` with `--hot-child A`; never pass `--first-hot-child A` again, except to re-mint set S from its re-mint note";
    assert!(pl.creator_notes("S", "P").iter().any(|l| l == line));
    // Only with the attestation.
    let p = parent();
    let other = plan(&p, W24, &history(vec![card("S", &p, W24, 0, Fp::Real)])).unwrap();
    assert!(
        !other
            .creator_notes("T", "P")
            .iter()
            .any(|l| l.contains("first hot child"))
    );
}

/// Spec §5c: a `create` whose child comes from the search writes the
/// "newest hot child" line.
#[test]
fn m10b_kitnote_newest_hot_child() {
    let p = parent();
    let pl = plan(&p, W24, &history(vec![card("S", &p, W24, 0, Fp::Real)])).unwrap();
    assert_eq!(pl.child.index, 1);
    assert!(pl.creator_notes("T", "P").iter().any(|l| l
        == "newest hot child of seed A known to this create: 24/1, set T: give set T to every later `create` with `--hot-child A`, or, if that card is lost, `--retire-child A/24/1`; seed A's newest hot child is the one with the highest index among these lines, not the line written last"));
    // A `--hot-on` create writes none.
    let hp = hot_on_plan(&["S"], vec![card("S", &p, W24, 0, Fp::Real)]);
    assert!(
        !hp.creator_notes("V", "P")
            .iter()
            .any(|l| l.starts_with(NEWEST))
    );
}

/// Spec §5c (r30 M-1): a `--hot-on` create prints, on screen and into the
/// kit notes, "set <id> shares child <len>/<i> with set <id′>; it is not a
/// history record: …".
#[test]
fn m10b_kitnote_hoton_shares_child() {
    let p = parent();
    let hp = hot_on_plan(&["S"], vec![card("S", &p, W24, 0, Fp::Real)]);
    let line = "set V shares child 24/0 with set S; it is not a history record: for later creates keep using the card, or the `--retire-child`, of the highest-index 'newest hot child' line in your kit notes";
    assert!(hp.creator_notes("V", "P").iter().any(|l| l == line));
    assert!(hp.screen_prints("V", "P").iter().any(|l| l == line));
    // A search create has none.
    let pl = first_plan();
    assert!(
        !pl.creator_notes("S", "P")
            .iter()
            .any(|l| l.contains(SHARES))
    );
    assert!(
        !pl.screen_prints("S", "P")
            .iter()
            .any(|l| l.contains(SHARES))
    );
}

/// Spec §5c: `create` prints into the creator's kit notes "set <id> is
/// compromised: never pass `--hot-on <id>`" for each card given with
/// `--compromised`.
#[test]
fn m10b_kitnote_compromised_never_hoton() {
    let p = parent();
    let b = test_seed(1, "b");
    let mut h = history(vec![
        card("S1", &p, W24, 0, Fp::Real),
        card("SB", &b, W24, 2, Fp::Real),
    ]);
    h.compromised = vec!["S1".into(), "SB".into()];
    let pl = plan(&p, W24, &h).unwrap();
    let notes = pl.creator_notes("S2", "P");
    assert!(
        notes
            .iter()
            .any(|l| l == "set S1 is compromised: never pass `--hot-on S1`")
    );
    assert!(
        notes
            .iter()
            .any(|l| l == "set SB is compromised: never pass `--hot-on SB`")
    );
    assert!(
        !first_plan()
            .creator_notes("S", "P")
            .iter()
            .any(|l| l.contains("compromised"))
    );
}

/// Spec §7a: the COMPROMISED label, which the owner writes on the card,
/// every copy of it and the kit notes.
#[test]
fn m10b_kitnote_compromised_label() {
    assert_eq!(
        history::compromised_label("Alice's phone", &retire("A/24/1"), "2026-09-29", "5e7a1d0c"),
        "COMPROMISED: device Alice's phone with hot child 24/1 of seed A lost 2026-09-29; take no address from it; pass `--compromised` to every `mr member` and `mr address` on it, and `--compromised 5e7a1d0c` to every `mr create` or `mr upgrade` with `--hot-child` given it (as `--sibling`); never pass `--hot-on 5e7a1d0c` for a compromised card"
    );
}
