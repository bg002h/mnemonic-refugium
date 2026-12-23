//! Fold J, slice J1, the chain in mr-codec (TRACE section "Fold J, slice
//! J1", rows `fj1_chain_*` of the codec; spec §5d *Reading a chain*).

use crate::fj1_codec as f;
use mr_codec::card::Card;
use mr_codec::chain::{Chain, ChainError};

fn cards(names: &[&str]) -> Vec<Card> {
    names.iter().map(|n| f::card(n)).collect()
}

#[test]
fn fj1_chain_links_and_groups() {
    // [A, N, SA]: A links to N by set id; [A, SA]: A to SA through
    // `pred_set_id`; [SA, A, N]: one group, live base SA, N and A retired.
    for (names, sa, retired) in [
        (&["A", "N", "SA"][..], 2, &[0usize, 1][..]),
        (&["A", "SA"][..], 1, &[0][..]),
        (&["SA", "A", "N"][..], 0, &[1, 2][..]),
    ] {
        let c = Chain::read(&cards(names)).expect("one group");
        assert_eq!(
            c.groups(),
            vec![(0..names.len()).collect::<Vec<_>>()],
            "{names:?}"
        );
        assert_eq!(c.live_bases(), vec![sa], "{names:?}");
        for &i in retired {
            assert!(c.is_retired(i), "{names:?}: {}", names[i]);
        }
        assert!(!c.is_retired(sa));
    }
    // A's link to SA is through SA's `pred_set_id`.
    let c = Chain::read(&cards(&["A", "SA"])).unwrap();
    assert_eq!(c.link_of(0), Some(1));
    // A card given twice is read once (J1 plan review r2 s1-3 I-1, owner
    // ruling 2026-10-15 R6): one group, no finding, the copy unlinked.
    let c = Chain::read(&cards(&["A", "N", "A"])).expect("one group");
    assert_eq!(c.groups(), vec![vec![0, 1, 2]]);
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
    assert_eq!(c.dup_of(2), Some(0));
    assert_eq!(c.link_of(2), None);
    assert_eq!(c.live_bases(), vec![1]);
    assert_eq!(c.live_base_of(2), Some(1));
    assert!(!c.is_retired(2));
    assert_eq!(c.room(), 15);
    assert_eq!(c.next_free_slot(), 3);
    let c = Chain::read(&cards(&["N", "N"])).expect("one group");
    assert_eq!(c.groups(), vec![vec![0, 1]]);
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
    assert_eq!(c.live_bases(), vec![0]);
    assert_eq!(c.dup_of(1), Some(0));
    let c = Chain::read(&cards(&["S", "N", "S"])).expect("one group");
    assert_eq!(c.groups(), vec![vec![0, 1, 2]]);
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
    assert_eq!(c.live_bases(), vec![0]);
    assert!(c.is_retired(1) && !c.is_retired(2));
    assert_eq!(c.dup_of(2), Some(0));
}

#[test]
fn fj1_chain_live_and_retired() {
    let c = Chain::read(&cards(&["N", "S"])).unwrap();
    assert_eq!(c.live_bases(), vec![1]);
    assert!(c.is_retired(0) && !c.is_retired(1));
    let c = Chain::read(&cards(&["N", "A"])).unwrap();
    assert_eq!(c.live_bases(), vec![0]);
    assert!(!c.is_retired(0) && !c.is_retired(1), "A is a live addendum");
    let c = Chain::read(&cards(&["N"])).unwrap();
    assert_eq!(c.live_bases(), vec![0]);
    let c = Chain::read(&cards(&["S", "N", "A"])).unwrap();
    assert_eq!(c.live_bases(), vec![0]);
    assert!(c.is_retired(1) && c.is_retired(2));
    assert_eq!(c.live_base_of(2), Some(0));
}

#[test]
fn fj1_chain_wide_checks_texts() {
    // Spec §5d *Chain-wide checks* 1 to 7, each the exact text, the first
    // failing pair only, on hand-built chains over N.
    let cases = f::wide_check_cases(&f::card("N"));
    assert_eq!(cases.len(), 11);
    for (cards, want) in cases {
        let c = Chain::read(&cards).expect("one linked group");
        assert_eq!(
            c.warnings().first().map(ChainError::to_string).as_deref(),
            Some(want.as_str())
        );
    }
    // The purpose number's form, which no version-0 card reaches.
    assert_eq!(
        mr_codec::chain_text::repeats("aa", "the purpose number", "1", "bb", "270028"),
        "card aa repeats the purpose number differently: 1 where card bb has 270028"
    );
}
