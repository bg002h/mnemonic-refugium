//! Spec PR 51 ("Build readings of PRs 45 and 47, Q1 to Q19", §4 status
//! entry, its Build impact (2) to (18)) in the library: the build texts
//! the spec adopted, pinned (review r206 I-1), and the typed seat numbers
//! of the record run's texts (item 18). Each test is one TRACE row (its
//! name is the row's).

use std::collections::BTreeSet;

use bitcoin::bip32::{DerivationPath, Fingerprint};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{Child, ChildLength};
use mr_codec::history::{ChildEntry, ChildRef, HistoryCard};
use mr_codec::hot::HotHistory;
use mr_codec::hotrecord::{self as hr, HotRecord, KnownSeat, PathNeed};
use mr_codec::plates::parse_record;
use mr_codec::seeds::Seed;

const TAG: &str = "m13a";

fn seed(letter: u8) -> Seed {
    SeedSpec::tag(letter, TAG).seed().expect("seed")
}

fn path(p: &str) -> DerivationPath {
    p.parse().expect("path")
}

/// `seed`'s record at `p` (testnet).
fn record(s: &Seed, p: &str) -> String {
    let xpub = s.xpub_at(&path(p), Network::Testnet).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        s.master_fingerprint(),
        p.trim_start_matches("m/")
    )
}

fn child_ref(parent: u8, index: u32) -> ChildRef {
    ChildRef {
        parent,
        length: ChildLength::Words24,
        index,
    }
}

/// Child A/24/`i` and its record at the four accounts.
fn hot_record(i: u32) -> (Seed, HotRecord) {
    let c = seed(0).bip85_child(ChildLength::Words24, i).expect("child");
    let keys = hr::account_paths(Network::Testnet)
        .into_iter()
        .map(|p| {
            let x = c.xpub_at(&p, Network::Testnet).expect("xpub");
            (p, x)
        })
        .collect();
    let rec = HotRecord {
        child: child_ref(0, i),
        child_letter: c.letter(),
        fingerprint: c.master_fingerprint(),
        keys,
        tried: Vec::new(),
        parent_passphrase: false,
        parent_fp: None,
    };
    (c, rec)
}

#[test]
fn pr51_check_d_two_records_one_path_refused() {
    // Spec §5c check (d), the build's text adopted (build readings of PRs
    // 45 and 47, item 17): two records at one path.
    let c = seed(2);
    let recs = [
        parse_record(1, &record(&c, "m/86'/1'/0'")).expect("record"),
        parse_record(2, &record(&c, "m/86'/1'/0'")).expect("record"),
    ];
    let required: Vec<(DerivationPath, PathNeed)> = hr::account_paths(Network::Testnet)
        .into_iter()
        .map(|p| (p, PathNeed::Account))
        .collect();
    let e = hr::check_paths(&recs, &required, false).unwrap_err();
    assert_eq!(
        e.to_string(),
        "`--hot-key` records 1 and 2 are both at m/86'/1'/0': give one record per path"
    );
}

#[test]
fn pr51_tried_child_of_another_seed_refused() {
    // Spec §5c *Tried children*, item 17: a tried child of another seed.
    let e = hr::check_tried(
        &child_ref(0, 3),
        &[(child_ref(1, 1), 5)],
        None,
        &BTreeSet::new(),
        false,
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "tried child B/24/1 is not seed A's: a tried child is one of seed A, the hot child's parent; give only seed A's children as tried"
    );
}

#[test]
fn pr51_tried_child_equal_to_hot_child_refused() {
    // Spec §5c *Tried children*, item 17: a tried child equal to the hot
    // child.
    let e = hr::check_tried(
        &child_ref(0, 3),
        &[(child_ref(0, 3), 5)],
        None,
        &BTreeSet::new(),
        false,
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "tried child 24/3 of seed A is the hot child 24/3: give each child once"
    );
}

#[test]
fn pr51_tried_child_free_letter_refused() {
    // Spec §5c *Tried children*: one at the hot child's length, above the
    // online floor, whose letter is free on this card is refused; one whose
    // letter is taken, or at or below the floor, is listed.
    let tried = [(child_ref(0, 2), 7)];
    let e = hr::check_tried(&child_ref(0, 3), &tried, None, &BTreeSet::new(), false).unwrap_err();
    assert_eq!(
        e.to_string(),
        "tried child 24/2 of seed A has letter H, free on this card, so its letter did not pass it over: check its word 1 as the signer shows it"
    );
    assert!(
        hr::check_tried(
            &child_ref(0, 3),
            &tried,
            None,
            &BTreeSet::from([7u8]),
            false
        )
        .is_ok()
    );
    assert!(hr::check_tried(&child_ref(0, 3), &tried, Some(2), &BTreeSet::new(), false).is_ok());
}

#[test]
fn pr51_check_g_by_key_refused() {
    // Spec §5c check (g), item 17 (the build's review r1 M-1): a given
    // card with a hot seat and no Fingerprints TLV entry there matches the
    // record by its key at that path, and names the match "by key".
    let (c, mut rec) = hot_record(1);
    let p = path("m/48'/1'/0'/2'");
    let at = c.xpub_at(&p, Network::Testnet).expect("xpub");
    rec.keys.push((p.clone(), at));
    // Set X: a seat of another letter and one of the child's letter, its
    // hot seat @1 keyed by the record's child, its entry naming child
    // A/24/0.
    let mut x = HistoryCard::new("00112233aabbccdd", &[(c.letter() + 1) % 16, c.letter()]);
    x.fingerprints = vec![None, None];
    x.xpubs = vec![None, Some(at)];
    x.paths = vec![p.clone(), p];
    x.child = Some(ChildEntry {
        parent: 0,
        child: Child {
            length: ChildLength::Words24,
            index: 0,
            child_letter: c.letter(),
        },
    });
    assert_eq!(x.hot_seat(), Some(1));
    let mut hist = HotHistory::none();
    hist.cards.push(x);
    let e = hr::cross_check(&rec, &hist, false).unwrap_err();
    assert_eq!(
        e.to_string(),
        "the record of hot child 24/1 is set 00112233aabbccdd's hot child 24/0 by key: these are that child's words, not child 24/1: give the words of child 24/1"
    );
}

/// This card's seat stored @0, typed @1, of letter `letter`, fingerprint
/// `fp`.
fn typed_seat(letter: u8, fp: Option<Fingerprint>) -> KnownSeat {
    KnownSeat {
        card: None,
        seat: 0,
        typed: Some(1),
        letter: Some(letter),
        fingerprint: fp,
        md1: None,
    }
}

#[test]
fn pr51_record_texts_name_typed_seat() {
    // Item 18: in `create`, the record run's texts name this card's seat
    // with its typed number when it differs, §7's E47 form.
    let fa = seed(0).master_fingerprint();
    let fb = seed(1).master_fingerprint();
    // Spec PR 47's refusal: a seat of letter L and no field.
    let e = hr::parent_fp_check(0, None, &[typed_seat(0, None)], &[], false).unwrap_err();
    assert!(
        e.to_string()
            .starts_with("this card has seat @0 (typed @1) of letter A, the hot child's parent's letter: give `--hot-parent-fp <fp>`"),
        "{e}"
    );
    // Its warning: a seat of letter L, no fingerprint known.
    let w = hr::parent_fp_check(0, Some(fa), &[typed_seat(0, None)], &[], false).expect("warns");
    assert!(
        w[0].starts_with("seat @0 (typed @1) has letter A, the hot child's parent's, but no fingerprint known here"),
        "{w:?}"
    );
    // Its refusal: a seat of letter L with another fingerprint.
    let e = hr::parent_fp_check(0, Some(fa), &[typed_seat(0, Some(fb))], &[], false).unwrap_err();
    assert!(
        e.to_string().starts_with(&format!(
            "seat @0 (typed @1) has letter A but fingerprint {fb}, not seed A's {fa}"
        )),
        "{e}"
    );
    // A seat of another letter with the field's fingerprint.
    let e = hr::parent_fp_check(0, Some(fa), &[typed_seat(1, Some(fa))], &[], false).unwrap_err();
    assert_eq!(
        e.to_string(),
        format!(
            "seat @0 (typed @1) has letter B but seed A's fingerprint {fa} (`--hot-parent-fp`): one seed has one letter: check seat @0 (typed @1)'s letter (`--seat-map` or `--word1`) and `--hot-parent-fp`"
        )
    );
    // Check (f): the record's fingerprint is this card's seat's.
    let (_, rec) = hot_record(0);
    let e = hr::check_not_other_keys(
        &rec,
        &[typed_seat(1, Some(rec.fingerprint))],
        &[],
        &[],
        false,
        false,
    )
    .unwrap_err();
    assert!(
        e.to_string().starts_with(&format!(
            "the record's fingerprint {} is seat @0 (typed @1)'s (seed B)",
            rec.fingerprint
        )),
        "{e}"
    );
    // A seat that keeps its number, or `upgrade`'s (no typed number), is
    // named as before.
    let mut same = typed_seat(0, None);
    same.typed = Some(0);
    let e = hr::parent_fp_check(0, None, &[same], &[], false).unwrap_err();
    assert!(
        e.to_string()
            .starts_with("this card has seat @0 of letter A"),
        "{e}"
    );
    let mut up = typed_seat(0, None);
    up.typed = None;
    let e = hr::parent_fp_check(0, None, &[up], &[], true).unwrap_err();
    assert!(
        e.to_string()
            .starts_with("this card has seat @0 of letter A"),
        "{e}"
    );
}
