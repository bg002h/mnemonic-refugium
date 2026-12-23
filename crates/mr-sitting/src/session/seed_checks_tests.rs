//! mr#272 s2 I1: `seed_checks_complete` decides "ALL SEEDS CHECKED" on the hand-back screen.

use super::*;
use mr_codec::sitting::handback::{Hot, Key, Root};

fn key(verified: bool) -> Key {
    Key {
        letter: 'C',
        person: "bob".into(),
        role: "cosigner".into(),
        fingerprint: "00000000".into(),
        records: Vec::new(),
        verified,
    }
}

fn root(verified: bool) -> Root {
    Root {
        number: 1,
        letters: vec!['B'],
        children: Vec::new(),
        verified,
    }
}

fn hot(verified: Option<bool>) -> Hot {
    Hot {
        letter: 'B',
        words: 12,
        index: 0,
        word1: "B".into(),
        parent_passphrase: false,
        seat: None,
        keys: Vec::new(),
        verified,
    }
}

fn hand_back(roots: Vec<Root>, keys: Vec<Key>, hot: Option<Hot>) -> HandBack {
    HandBack {
        network: "signet".into(),
        plan_id: "00000000".into(),
        plan_sha256: "0".repeat(64),
        made_by_version: "0".into(),
        made_by_commit: "0".repeat(8),
        networked: false,
        roots,
        keys,
        hot,
        practice: false,
    }
}

#[test]
fn seed_checks_complete_needs_every_check_true() {
    // Nothing to check: not complete.
    assert!(!seed_checks_complete(&hand_back(vec![], vec![], None)));
    // Every seed checked.
    assert!(seed_checks_complete(&hand_back(
        vec![root(true)],
        vec![key(true), key(true)],
        Some(hot(Some(true)))
    )));
    // One pending key; one pending root; one pending phone wallet seed.
    assert!(!seed_checks_complete(&hand_back(
        vec![root(true)],
        vec![key(true), key(false)],
        Some(hot(Some(true)))
    )));
    assert!(!seed_checks_complete(&hand_back(
        vec![root(false)],
        vec![key(true)],
        None
    )));
    assert!(!seed_checks_complete(&hand_back(
        vec![],
        vec![key(true)],
        Some(hot(Some(false)))
    )));
    // A phone wallet seed with no `verified` line is not counted.
    assert!(seed_checks_complete(&hand_back(
        vec![],
        vec![key(true)],
        Some(hot(None))
    )));
}
