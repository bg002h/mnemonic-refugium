//! Spec PR 34 (journeys round 4, R4-17) in the library: the passphrase
//! texts of a hot child's parent (spec §5c, §7 `create`, `export`'s
//! discovery hit, the closing checklist's child entry).

use mr_codec::export::discovery_hit;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
use mr_codec::kits::{Ms1Plate, checklist_item, parent_passphrase_text};

/// Spec §5c (R4-17, review r121 M8): "with its passphrase" reads "(with no
/// passphrase, as it was given when this card was made)" when the run was
/// given none for the parent.
#[test]
fn pr34_passphrase_parent_text() {
    assert_eq!(parent_passphrase_text(true), "with its passphrase");
    assert_eq!(
        parent_passphrase_text(false),
        "(with no passphrase, as it was given when this card was made)"
    );
}

/// Spec §5c (stress-2 I6, R4-17): the hot child's ms1 plate label.
#[test]
fn pr34_passphrase_hot_child_label() {
    let plate = |given: bool| Ms1Plate::HotChild {
        parent: 0,
        length: ChildLength::Words24,
        index: 3,
        child_letter: 10,
        parent_passphrase: given,
    };
    assert_eq!(
        plate(false).label().as_deref(),
        Some(
            "hot child 24/3 of seed A: also restorable from seed A (with no passphrase, as it was given when this card was made) at that index; the child has no passphrase of its own"
        )
    );
    assert_eq!(
        plate(true).label().as_deref(),
        Some(
            "hot child 24/3 of seed A: also restorable from seed A with its passphrase at that index; the child has no passphrase of its own"
        )
    );
}

/// Spec §5c bundle list (R4-17): the closing checklist's child entry reads
/// "(with seed A's passphrase, if any; the child has none of its own)".
#[test]
fn pr34_passphrase_checklist_if_any() {
    let e = BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    };
    let t = checklist_item(&e);
    assert!(
        t.ends_with(
            "at `m/83696968'/39'/0'/24'/0'` of seed A (with seed A's passphrase, if any; the child has none of its own)"
        ),
        "{t}"
    );
    assert!(
        !t.contains("with its passphrase, with no passphrase"),
        "{t}"
    );
}

/// Spec §7 `export` (R4-17): the discovery hit reads "with its passphrase,
/// if any, at that child".
#[test]
fn pr34_passphrase_discovery_hit_if_any() {
    let t = discovery_hit(ChildLength::Words24, 2, 0, Purpose::Bip84);
    assert_eq!(
        t,
        "funds on child 24/2 of seed A, which no bundle entry names: restore it from seed A with its passphrase, if any, at that child, in any BIP 84 wallet"
    );
}
