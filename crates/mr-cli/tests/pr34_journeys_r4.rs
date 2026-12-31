//! Spec PR 34 (journeys round 4 spec items, reviewed r121-r131) at the CLI:
//! the kits' re-mint note in its two variants with its new inputs (R4-2,
//! §7 kit notes), the heir's shape of a run given the hot child's own
//! words (R4-14, §7 `member`), the hot child's passphrase texts (R4-17),
//! a `00000000` record or plate a given seed replaces (J7, §2), and the
//! deadline guardrail on rows of a card whose epoch 0 is not receivable
//! (J5, §5: no code change, tests only). Spec PR 34's item (6), the
//! mainnet hand-out warning and the keyed-card refusal, is superseded by
//! spec PR 35 and is built as its end state (`pr35_purpose_number.rs`).
//!
//! Every seed is a public test seed.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
use std::process::Output;

/// A fingerprint's four bytes as lower-case hex.
fn hex4(b: [u8; 4]) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", b[0], b[1], b[2], b[3])
}

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// The re-mint note's line in `o`.
#[track_caller]
fn remint_line(o: &Output) -> String {
    let text = all(o).replace("\r\n", "\n");
    text.lines()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint note in:\n{text}"))
        .trim()
        .to_owned()
}

/// The keys clause of `create`'s note (spec §7 kit notes, R4-2).
const CREATE_KEYS: &str = "): the card does not record its inputs, so keep with this kit the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat (`--keys`: its mk1 plate where one was minted, else its key record; a seed never supplies a cold seat's key, and the hot seat's comes from the hot child; a seat whose declared fingerprint came from its seed, by its mk1 plate minted with that fingerprint, else by its record with that seed given in `--seeds` from the kit that holds it, never stored with this one) and these: ";

/// The keys clause of `upgrade`'s note (spec §7 kit notes, R4-2).
/// Spec PR 43 (journeys r5 R5-8(c)): the md1 kept is marked with the set id
/// (`UPGRADE_KEYS_HEAD`, the id, then `UPGRADE_KEYS`).
const UPGRADE_KEYS_HEAD: &str =
    "): the card does not record its inputs, so keep with this kit, marked '(0, 0) md1 of set ";
const UPGRADE_KEYS: &str = ": a re-mint input for the mr1 card, not a backup of this set on its own', the (0, 0) md1 card printed with it (or an engraving that differs from it only in its bits, never an old md1 that lacks the fingerprints the printed one declares), the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat that md1 does not key (`--keys`: its mk1 plate where one was minted, else its key record; a seat whose declared fingerprint came from its seed, by its mk1 plate minted with that fingerprint, else by its record with that seed given in `--seeds` from the kit that holds it, never stored with this one), a witness of the wallet when the md1 leaves any seat unkeyed (`--witness-md1`, `--witness-descriptor` or `--funded-address`) and these: ";

/// The sibling flag, the note's last item.
const SIBLING: &str = ", and `--sibling` with the cards on these paths (with `--sibling-keys` for a keyless md1), or `--no-other-cards-on-these-paths`";

// ---- R4-2: the re-mint note ----------------------------------------------------

/// Spec §7 kit notes (R4-2): `create`'s note names `mr create`, the keys
/// of the cold seats, the preset name, the roles, the seat map, the
/// consent flags the run was given (each in the spec's order), and the
/// sibling flag; the seats' letter-and-round list it printed before is
/// gone.
#[test]
fn pr34_remint_note_create_inputs() {
    let o = c13::Cr::preset("owner-heir")
        .table(&["--preset", "classic"])
        .with(&[
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--far-slot",
            "--accept-deadline",
            "--accept-set-end",
        ])
        .run();
    code(&o, 0);
    let note = remint_line(&o);
    assert!(
        note.starts_with(
            "to re-mint this card if it is lost (`mr create` is deterministic: the same inputs give the same card, set id "
        ),
        "{note}"
    );
    for want in [
        CREATE_KEYS,
        "`--scheme owner-heir`",
        "`--preset classic`",
        "the roles (`--role alice=creator:A,B`)",
        "the seat map (`--seat-map A,B`)",
        "the consent flags (`--accept-deadline`, `--lockup-slot`, `--lockup-no-window`, `--reorder-slot`, `--far-slot`, `--accept-set-end`)",
    ] {
        assert!(note.contains(want), "{want:?} not in {note}");
    }
    assert!(note.ends_with(SIBLING), "{note}");
    for gone in [
        "the seats (@0 letter",
        "the `--slots` rows",
        "`--check-all-epochs`",
    ] {
        assert!(!note.contains(gone), "{gone:?} in {note}");
    }
}

/// Spec §7 kit notes (R4-2; the kit knows the seat map, spec PR 34): a run
/// whose letters came from `--seeds`, with no `--seat-map` typed, still
/// names the seat map in its re-mint note, and a `create` from exactly the
/// note's inputs (no seeds) gives the same card, so the same set id.
#[test]
fn pr3435m_remint_note_seat_map_from_seeds() {
    let cr = c13::Cr::new(OH)
        .with(&["--delta-blocks", "52560"])
        .seeds_of(&[0, 1]);
    let mut first = cr.clone();
    first.seat_map_off = true;
    let o = first.run();
    code(&o, 0);
    let note = remint_line(&o);
    assert!(
        note.contains("the seat map (`--seat-map A,B`)"),
        "no seat map in {note}"
    );
    // Re-run from the note's inputs alone: the seeds are gone, the seat map
    // is the note's.
    let mut again = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    again.seat_map_off = true;
    let mut a = again.args();
    a.extend(["--seat-map".to_owned(), "A,B".to_owned()]);
    let o2 = mr(&a);
    code(&o2, 0);
    assert_eq!(c13::card_strings(&o), c13::card_strings(&o2));
}

/// Spec §7 kit notes (R4-2): `--check-all-epochs` when given; the seats'
/// rounds (`--round`, typed numbering) on a `create` run, only where a
/// round is not 0; a consent flag with values, each value its own flag.
#[test]
fn pr34_remint_note_create_rounds_and_check_all() {
    let mut cr = c13::Cr::new(OH).with(&[
        "--delta-blocks",
        "52560",
        "--check-all-epochs",
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    cr.rounds.insert(1, 2);
    let o = cr.run();
    code(&o, 0);
    let note = remint_line(&o);
    for want in [
        "`--delta-blocks 52560`",
        "a card of slot 0 alone (`create` takes `--preset none`; it has no default slot table)",
        "the seats' rounds (`--round @1=2`)",
        "`--no-fingerprints`",
        "the consent flags (`--accept-typed-letter @0`, `--accept-typed-letter @1`)",
        "`--check-all-epochs`",
    ] {
        assert!(note.contains(want), "{want:?} not in {note}");
    }
    // No round is written for a seat at round 0.
    assert!(!note.contains("--round @0"), "{note}");
    let o = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]).run();
    code(&o, 0);
    let note = remint_line(&o);
    assert!(!note.contains("--round"), "{note}");
    assert!(!note.contains("the consent flags"), "{note}");
}

/// Spec §7 kit notes (R4-2, r126 N-1): `upgrade`'s note names `mr
/// upgrade`, the (0, 0) md1 card, the cold seats the md1 does not key and
/// the witness, with `create` reading `upgrade` in its quoted texts.
#[test]
fn pr34_remint_note_upgrade_variant() {
    let up = c13b::Up::new(OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--accept-tip"]);
    let o = up.run();
    code(&o, 0);
    let note = remint_line(&o);
    assert!(
        note.starts_with(
            "to re-mint this card if it is lost (`mr upgrade` is deterministic: the same inputs give the same card, set id "
        ),
        "{note}"
    );
    let head = note
        .find(UPGRADE_KEYS_HEAD)
        .unwrap_or_else(|| panic!("no marked md1 in {note}"));
    let id = &note[head + UPGRADE_KEYS_HEAD.len()..][..16];
    assert!(
        note.contains(&format!(
            "set id {id}; check the re-minted card with `mr verify MR1_CARD --network testnet --digest "
        )),
        "{note}"
    );
    for want in [
        UPGRADE_KEYS,
        "the heir card modes (no `--heir-card`: an heir role not named is sealed)",
        "`--delta-blocks 65536`",
        "a card of slot 0 alone (`upgrade` takes `--preset none`; it has no default slot table)",
        "the roles (`--role alice=creator:A`, `--role bob=heir:B`)",
        "the seat map (`--seat-map A,B`)",
        "the consent flags (`--accept-tip`, `--accept-typed-letter @0`, `--accept-typed-letter @1`)",
    ] {
        assert!(note.contains(want), "{want:?} not in {note}");
    }
    assert!(note.ends_with(SIBLING), "{note}");
    assert!(!note.contains("`mr create`"), "{note}");
    assert!(!note.contains("--round"), "{note}");
}

// ---- R4-14: the heir's shape with the hot child set aside -----------------------

/// The hot-seat card: `@0` the hot child K (24/0 of seed A, tag `A13`),
/// `@1` the heir B; the child entry `A/24/0:86:0`.
fn hot_heir_fx() -> Fx {
    let mut fx = Fx::new(OH);
    fx.owners[0] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: fx.owners[0].seed().expect("child").letter(),
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }]);
    fx
}

/// `--seeds` of these specs: a parent's ms1 plate, a child's own words.
fn seeds_with_child(specs: &[&SeedSpec]) -> String {
    specs
        .iter()
        .map(|s| {
            if s.0.matches('/').count() == 3 {
                s.words().expect("words").to_string()
            } else {
                seeds_arg(&[s])
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// `member --for-spend` at (0, 0) of `fx` with `--seeds seeds`.
fn for_spend(fx: &Fx, seeds: &str) -> Output {
    mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--seeds",
            seeds,
        ],
    ))
}

/// The heir's line with the hot child set aside (spec §7 `member`, R4-14).
const HEIR_SET_ASIDE: &str = "if you are an heir spending after the owner (the seeds given, the hot child set aside, sign no path of slot 0 that is open today, only a later one): sweep every UTXO with no change to a wallet of your own, as step (3) above builds it, not to the current epoch (§7a)";

/// Step (3)'s destination for a run that cannot be told.
const EITHER_DEST: &str = "(DESTINATION is the address `mr address` gave, or, if you are an heir spending after the owner, an address of a wallet of your own, never this card's (§7a)";

/// Step (3)'s destination for the owner's or a co-signer's run.
const OWNER_DEST: &str = "(DESTINATION is the address `mr address` gave;";

/// Spec §7 `member` (R4-14): a run given the hot child's own words and the
/// heir's seed is tested with the child counted (the hot path is open
/// today: not the heir's shape) and set aside (the heir's shape): only the
/// set-aside test finds it, so the run cannot be told: both destinations
/// and the heir's line with its set-aside parenthetical.
#[test]
fn pr34_heir_shape_hot_child_words_set_aside() {
    let fx = hot_heir_fx();
    let s = seeds_with_child(&[&fx.owners[0], &fx.owners[1]]);
    let o = for_spend(&fx, &s);
    code(&o, 0);
    has(&o, EITHER_DEST);
    has(&o, HEIR_SET_ASIDE);
    lacks(&o, mr_codec::handout::HEIR_SWEEP);
}

/// Spec §7 `member` (R4-14): a run whose hot seat is filled from a given
/// parent seed counts the child: the owner's run, one destination, no
/// heir line.
#[test]
fn pr34_heir_shape_parent_counts_child() {
    let fx = hot_heir_fx();
    let parent = SeedSpec::tag(0, "A13");
    let s = seeds_arg(&[&parent, &fx.owners[1]]);
    let o = for_spend(&fx, &s);
    code(&o, 0);
    has(&o, OWNER_DEST);
    lacks(&o, EITHER_DEST);
    lacks(&o, "if you are an heir spending after the owner");
}

/// Spec §7 `member` (R4-14): a run given the hot child's parent seed counts
/// the hot child, "its own words given or not": the parent, the child's own
/// words and the heir's seed, in either order, are the owner's run (one
/// destination, no heir line), as the parent and the heir alone are.
#[test]
fn pr3435m_heir_shape_parent_and_child_words_counts_child() {
    let fx = hot_heir_fx();
    let parent = SeedSpec::tag(0, "A13");
    let plate = |s: &SeedSpec| seeds_arg(&[s]);
    let words = fx.owners[0].words().expect("words").to_string();
    for order in [
        vec![plate(&parent), words.clone(), plate(&fx.owners[1])],
        vec![words.clone(), plate(&parent), plate(&fx.owners[1])],
    ] {
        let o = for_spend(&fx, &order.join(","));
        code(&o, 0);
        has(&o, OWNER_DEST);
        lacks(&o, EITHER_DEST);
        lacks(&o, "if you are an heir spending after the owner");
    }
}

/// Spec §7 `member` (R4-14): the hot child's words alone (the owner's hot
/// device): the child counted signs the open path, and set aside no seed
/// is left: never the heir's shape, so the owner's destination.
#[test]
fn pr34_heir_shape_hot_child_alone_not_heir() {
    let fx = hot_heir_fx();
    let s = seeds_with_child(&[&fx.owners[0]]);
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--seeds",
            &s,
            "--keys",
        ],
    );
    a.push(fx.plate(1));
    let o = mr(&a);
    code(&o, 0);
    has(&o, OWNER_DEST);
    lacks(&o, "if you are an heir spending after the owner");
}

// ---- R4-17: the hot child's passphrase texts -------------------------------------

/// Spec §5c, §7 `create` (R4-17): a run given no passphrase for the hot
/// child's parent: the cheap hot wallet's kit note reads "(with no
/// passphrase, as it was given when this card was made)".
#[test]
fn pr34_passphrase_cheap_hot_wallet_note() {
    let mut cr = c13::Cr::preset("owner-heir")
        .with(&[
            "--delta-blocks",
            "52560",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    cr.seat_map_off = true;
    let cr = cr.seeds_of(&[0, 1]);
    let o = cr.run_in("Alice's phone\n");
    code(&o, 0);
    has(
        &o,
        "the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/",
    );
    lacks(
        &o,
        "the creator restores it from seed A with its passphrase",
    );
}

// ---- J7: a `00000000` record a given seed replaces -------------------------------

/// The replaced print for stored seat `seat` (typed numbering as printed).
fn replaced(seat: &str, n: usize, fp: &str) -> String {
    format!(
        "seat {seat}: the key's fingerprint 00000000 is replaced by seed {n}'s {fp}; mint any mk1 plate of this seat with `mk encode --origin-fingerprint {fp}`, as the `mk encode` lines printed here do, never from the record"
    )
}

/// The `00000000` warning (spec §2, E29) for seat `i`.
fn zero_warning(i: u8) -> String {
    format!(
        "seat @{i}'s key record gives master fingerprint 00000000, the usual mark of an unknown fingerprint"
    )
}

/// Spec §2 (J7): `create` given a `00000000` record for a seat whose seed
/// is given declares the seed's fingerprint, prints the replaced line and
/// gives no `00000000` warning for that seat.
#[test]
fn pr34_j7_zero_record_replaced_by_seed() {
    let mut cr = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let rec = cr.record(0);
    let zero = format!("[00000000/{}", rec.split_once('/').expect("record").1);
    cr.record_over.insert(0, zero);
    let cr = cr.seeds_of(&[0]);
    let o = cr.run();
    code(&o, 0);
    let fp = cr.owners[0]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    has(&o, &replaced("@0", 1, &fp));
    lacks(&o, &zero_warning(0));
    let card = c13::minted(&o, Network::Testnet);
    let fps = card
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("fingerprints");
    assert_eq!(hex4(fps[0].1), fp);
}

/// Spec §2 (J7): with no seed given the record's `00000000` is declared
/// and warned, never "replaced"; with `--no-fingerprints` neither prints.
#[test]
fn pr34_j7_zero_record_without_seed_warned() {
    let mut cr = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let rec = cr.record(0);
    let zero = format!("[00000000/{}", rec.split_once('/').expect("record").1);
    cr.record_over.insert(0, zero.clone());
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    cr.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = cr.run();
    code(&o, 0);
    has(&o, &zero_warning(0));
    lacks(&o, "is replaced by seed");
    let mut cr = c13::Cr::new(OH).with(&[
        "--delta-blocks",
        "52560",
        "--no-fingerprints",
        "--accept-typed-letter",
        "@1",
    ]);
    cr.record_over.insert(0, zero);
    let cr = cr.seeds_of(&[0]);
    let o = cr.run();
    code(&o, 0);
    lacks(&o, "is replaced by seed");
    lacks(&o, &zero_warning(0));
}

/// Spec §2 (J7): never an md1's declared `00000000`, which `upgrade` keeps
/// as declared; a record's `00000000` at `upgrade` is replaced as at
/// `create`.
#[test]
fn pr34_j7_md1_declared_zero_kept() {
    let mut up = c13b::Up::new(OH).with(&["--accept-tip"]);
    up.fp_over.insert(0, Some([0; 4]));
    // The seat's key record carries the md1's declared `00000000` too.
    let rec = up.record(0);
    up.record_over.insert(
        0,
        format!("[00000000/{}", rec.split_once('/').expect("record").1),
    );
    let s = seeds_arg(&[&up.owners[0]]);
    let up = up.with(&["--seeds", &s]);
    let o = up.run();
    code(&o, 0);
    lacks(&o, "is replaced by seed");
    let card = c13b::minted_card(&o, Network::Testnet);
    let fps = card
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("fingerprints");
    assert_eq!(hex4(fps[0].1), "00000000");

    let mut up = c13b::Up::new(OH).with(&["--accept-tip"]);
    up.md1_fps = false;
    let rec = up.record(0);
    up.record_over.insert(
        0,
        format!("[00000000/{}", rec.split_once('/').expect("record").1),
    );
    let s = seeds_arg(&[&up.owners[0]]);
    let up = up.with(&["--seeds", &s]);
    let o = up.run();
    code(&o, 0);
    let fp = up.owners[0]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    has(&o, &replaced("@0", 1, &fp));
}

/// Spec §1a (r113 M-4; review PR 34/35 r2 M-5): the card counts toward the
/// passphrase note only when it carries a fingerprint, or a Pubkeys xpub,
/// of a seat the kit's seeds fill. An `upgrade` keeps an md1's declared
/// `00000000` for the heir's seat though its seed is given, so the card
/// carries none for it: the sealed heir's kit gets "this kit's seat-key
/// lines let a thief ..." alone, never the card-and-seat-key text.
#[test]
fn pr3435m_sealed_heir_zero_declared_seat_key_note_only() {
    let mut up = c13b::Up::new(OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--accept-tip"]);
    up.fp_over.insert(1, Some([0; 4]));
    let rec = up.record(1);
    up.record_over.insert(
        1,
        format!("[00000000/{}", rec.split_once('/').expect("record").1),
    );
    let s = seeds_arg(&[&up.owners[0], &up.owners[1]]);
    let o = up.with(&["--seeds", &s]).run();
    code(&o, 0);
    let card = c13b::minted_card(&o, Network::Testnet);
    let fps = card
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("fingerprints");
    assert_eq!(
        hex4(fps.iter().find(|f| f.0 == 1).expect("@1").1),
        "00000000"
    );
    has(
        &o,
        "this kit's seat-key lines let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit",
    );
    lacks(
        &o,
        "this kit's card (in the bag) and seat-key lines let a thief",
    );
}

/// Seat `i`'s printed `mk encode` line in `o`, minted with mk-codec as
/// `mk encode` would: (its `--origin-fingerprint` as printed, the plate).
#[track_caller]
fn plate_as_printed(o: &Output, i: u8) -> (String, String) {
    let text = all(o).replace("\r\n", "\n");
    let line = text
        .lines()
        .find(|l| l.contains(&format!("plate for seat @{i}: `mk encode ")))
        .unwrap_or_else(|| panic!("no `mk encode` line for seat @{i} in:\n{text}"));
    let arg = |flag: &str| -> String {
        let rest = line
            .split(&format!("{flag} "))
            .nth(1)
            .unwrap_or_else(|| panic!("no {flag} in {line}"));
        let v = if let Some(q) = rest.strip_prefix('"') {
            q.split('"').next()
        } else {
            rest.split([' ', '`']).next()
        };
        v.expect("value").to_owned()
    };
    let fp = arg("--origin-fingerprint");
    let x: bitcoin::bip32::Xpub = arg("--xpub").parse().expect("xpub");
    let path: bitcoin::bip32::DerivationPath = arg("--origin-path").parse().expect("path");
    let f: bitcoin::bip32::Fingerprint = fp.parse().expect("fingerprint");
    let tie_hex = arg("--tie");
    let tie: [u8; 4] = (0..4)
        .map(|k| u8::from_str_radix(&tie_hex[2 * k..2 * k + 2], 16).expect("hex"))
        .collect::<Vec<_>>()
        .try_into()
        .expect("4 bytes");
    let kc = mk_codec::KeyCard::new(vec![tie], Some(f), path, x);
    (fp, mk_codec::encode(&kc).expect("mk1").join(" "))
}

/// Spec §2 (J7) and §4 (review PR 34/35 r1 I-1): `upgrade` keeps an md1's
/// declared `00000000` though the seat's seed is given, so the role table,
/// its `--keys` records and the seat's `mk encode` line carry `00000000`,
/// the fingerprint the card declares ("a slot that declares `00000000` is
/// satisfied only by a plate that carries `00000000`"); a plate minted as
/// printed fills the seat in `verify` and `member`.
#[test]
fn pr34_j7_md1_declared_zero_plate_as_printed() {
    let mut up = c13b::Up::new(OH).with(&["--accept-tip"]);
    up.fp_over.insert(0, Some([0; 4]));
    let rec = up.record(0);
    up.record_over.insert(
        0,
        format!("[00000000/{}", rec.split_once('/').expect("record").1),
    );
    let s = seeds_arg(&[&up.owners[0]]);
    let up = up.with(&["--seeds", &s]);
    let o = up.run();
    code(&o, 0);
    let seed_fp = up.seed(0).master_fingerprint().to_string();
    assert_ne!(seed_fp, "00000000");
    has(&o, "  @0: letter A, fingerprint 00000000, ");
    has(&o, "\"@0=[00000000/");
    lacks(&o, &format!("fingerprint {seed_fp}"));
    let (fp0, plate0) = plate_as_printed(&o, 0);
    assert_eq!(fp0, "00000000");
    let (fp1, plate1) = plate_as_printed(&o, 1);
    assert_eq!(fp1, up.seed(1).master_fingerprint().to_string());
    let card = c13::card_strings(&o);
    let on_card = |verb: &str, rest: &[String]| -> Output {
        let mut a = vec![verb.to_owned()];
        a.extend(card.iter().cloned());
        a.extend(["--network".to_owned(), "testnet".to_owned()]);
        a.extend(rest.iter().cloned());
        mr(&a)
    };
    let keys = vec!["--keys".to_owned(), plate0, plate1];
    let v = on_card("verify", &keys);
    code(&v, 0);
    // Spec PR 50 (§5c, journeys r6 R6-1): a seat declaring 00000000 is
    // untied, so `member` takes its `--seat-check` value.
    let sc0 = out(&v)
        .replace("\r\n", "\n")
        .lines()
        .find_map(|l| l.strip_prefix("plate 1 → seat @0, ").map(str::to_owned))
        .expect("plate 1's seat check");
    let mut m = keys.clone();
    m.extend(["--epoch".into(), "0".into(), "--slot".into(), "0".into()]);
    m.extend(tip_args());
    let v = on_card("member", &m);
    code(&v, 2);
    has(
        &v,
        "seat @0: filled by plate 1, but nothing on this card ties this key to this wallet",
    );
    m.extend(["--seat-check".into(), format!("@0={sc0}")]);
    // Errata E57: seat @1's fingerprinted plate is untied too.
    // Its value from the fixture's xpub, not from the binary's own output.
    let all = [up.xpub(0), up.xpub(1)];
    let id = card_set_id(&card);
    assert_eq!(sc0, sc_at(&id, 0, &all));
    let sc1 = sc_at(&id, 1, &all);
    m.extend(["--seat-check".into(), format!("@1={sc1}")]);
    let v = on_card("member", &m);
    code(&v, 0);
    lacks(&v, "the seating rule fails");
}

// ---- J5: the deadline guardrail on a non-receivable epoch 0 ----------------------

/// Spec §5 (J5): on a card whose epoch 0 is not receivable (its `after()`
/// 990,000 is past at tip 1,000,000), a row of slot 1 that leaves its
/// deadline unshifted and halves an `older()` (`scale:-1`) upgrades
/// without `--accept-deadline`, though its epoch-0 deadline has passed.
#[test]
fn pr34_j5_unshifted_row_upgrades_without_accept_deadline() {
    let t = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(990000)),and_v(v:pk(@2),older(1000)))))";
    let rows = scratch("pr34-j5-scale.txt", "keep keep scale:-1\n");
    let o = c13b::Up::new(t)
        .table(&["--slots", &rows])
        .with(&["--accept-tip"])
        .run();
    code(&o, 0);
    // No refusal of slot 1's row: the card is minted; the (0, 0) deadline
    // report of `upgrade` is not the guardrail.
    has(&o, "card (");
    lacks(&o, "--accept-deadline");
}

/// Spec §5 (J5): on a card with one lock kind whose only `after()` is
/// shifted `shift:-1`, the row is refused at the first receivable epoch
/// e ≥ 1, where its lock is D(e − 1), past; `--accept-deadline` admits it.
#[test]
fn pr34_j5_shift_minus_one_refused_at_first_receivable_epoch() {
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(990000))))";
    let rows = scratch("pr34-j5-shift.txt", "keep shift:-1\n");
    let o = c13b::Up::new(t)
        .table(&["--slots", &rows])
        .with(&["--accept-tip"])
        .run();
    code(&o, 8);
    has(&o, "deadline: height 990,000");
    has(&o, "already past");
    has(&o, "--accept-deadline");
    let o = c13b::Up::new(t)
        .table(&["--slots", &rows])
        .with(&["--accept-tip", "--accept-deadline"])
        .run();
    code(&o, 0);
}

/// Every backticked "`<flag> <value>`" of the note, as printed.
fn printed_words(note: &str, flag: &str) -> Vec<String> {
    note.split('`')
        .filter(|w| w.starts_with(flag) && w[flag.len()..].starts_with(' '))
        .map(str::to_owned)
        .collect()
}

/// What `sh` and `bash` read back from a pasted `<flag> <value>`: the flag
/// and then the value, one line each.
#[cfg(unix)]
fn read_back(printed: &str, flag: &str, value: &str) {
    for shell in ["sh", "bash"] {
        let back = std::process::Command::new(shell)
            .args(["-c", &format!("printf '%s\\n' {printed}")])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&back.stdout),
            format!("{flag}\n{value}\n"),
            "{shell}: {printed}"
        );
    }
}

/// The values of the re-mint note are one shell word each: a name with a
/// space, and a seat map typed with one, come back whole from a pasted line;
/// a plain value prints as it is.
#[test]
#[cfg(unix)]
fn remint_note_roles_are_shell_words() {
    let roles = [
        "Mary Jane=creator:A",
        "Uncle-Bob 2=heir:B",
        "Aunt Sue=helper",
    ];
    let heir_card = "Uncle-Bob 2=executor:Aunt Sue";
    let o = c13::Cr::preset("owner-heir")
        .roles(&roles)
        .with(&["--heir-card", heir_card])
        .run();
    code(&o, 0);
    let note = remint_line(&o);
    for (flag, values) in [("--role", &roles[..]), ("--heir-card", &[heir_card][..])] {
        let printed = printed_words(&note, flag);
        assert_eq!(printed.len(), values.len(), "{flag}: {note}");
        for (p, v) in printed.iter().zip(values) {
            read_back(p, flag, v);
        }
    }
    assert!(
        note.contains("`--role 'Mary Jane=creator:A'`"),
        "quoted: {note}"
    );

    let mut cr = c13::Cr::preset("owner-heir");
    cr.seat_map_off = true;
    let o = cr.with(&["--seat-map", "A, B"]).run();
    code(&o, 0);
    let note = remint_line(&o);
    let printed = printed_words(&note, "--seat-map");
    assert_eq!(printed.len(), 1, "{note}");
    read_back(&printed[0], "--seat-map", "A, B");
    assert!(note.contains("`--role alice=creator:A,B`"), "plain: {note}");
}

/// A name typed for a new card begins with a letter or a digit and holds only
/// ASCII letters, digits, spaces, hyphens, underscores and periods (no space
/// last, nor two in a row): anything else is refused, exit 2, naming the
/// first such character and the rule.
#[test]
fn a_new_name_holds_letters_digits_spaces_and_three_marks() {
    const SET: &str = "a name begins with a letter or a digit and holds only the letters A to Z and a to z, the digits 0 to 9, spaces, hyphens, underscores and periods, with no space last and no two in a row";
    for (name, why) in [
        ("O'Brien", "the name holds `'`"),
        ("Zoë", "the name holds U+00EB"),
        ("Olga;id", "the name holds `;`"),
        ("a$HOME", "the name holds `$`"),
        ("-bob", "the name starts with a hyphen"),
        (".bob", "the name starts with a period"),
        ("Bob\u{1b}[2K", "the name holds U+001B"),
        ("Bob\u{202e}x", "the name holds U+202E"),
        ("Bob\u{200c}x", "the name holds U+200C"),
        ("a\tb", "the name holds U+0009"),
        (" Bob", "the name starts with a space"),
        ("_bob", "the name starts with an underscore"),
        ("-", "the name starts with a hyphen"),
        ("Bob ", "the name ends with a space"),
        ("Mary  Jane", "the name holds two spaces in a row"),
    ] {
        // The `=` form: `--role -bob=…` is read as an option.
        let role = format!("--role={name}=creator:A,B");
        let mut cr = c13::Cr::preset("owner-heir").with(&[&role]);
        cr.roles = Some(Vec::new());
        let o = cr.run();
        code(&o, 2);
        let text = all(&o);
        assert!(text.contains(&format!("{why}; {SET}")), "{name:?}: {text}");
        if !name.is_ascii() || name.contains(|c: char| c.is_ascii_control()) {
            assert!(!text.contains(name), "{name:?} is printed raw");
        }
    }
    for name in [
        "Mary Jane 2",
        "Bob-Jr",
        "Anne-Marie Smith-2",
        "Bob-",
        "J. Smith",
        "family_vault",
        "7 b._",
    ] {
        let o = c13::Cr::preset("owner-heir")
            .roles(&[&format!("{name}=creator:A,B")])
            .run();
        code(&o, 0);
    }
}

/// The heir plate check names each of its placeholders in one word when the
/// heir's name holds a space, a hyphen or a period, and the printed command
/// runs once they are filled.
#[test]
fn a_spaced_heir_name_gives_one_word_plate_placeholders() {
    use crate::fj1_common::{NET, made_from, s};
    use crate::fj2_common::{checklist_of, heir_check_command};
    let mut j = crate::root_fixtures::j3();
    j.roles = s(&["alice=creator:B,C,D,E,F,G,H", "Mary Jane=heir:D,G"]);
    j.keys_from_children(NET, "");
    let args = j.create_args("testnet", true);
    let o = c13::run_with_stdin(&args, &j.stdin(&[""]));
    let m = made_from(&args, &o);
    let line = format!(
        "before sealing Mary Jane's bag: `mr verify MR1_CARD --network testnet --set-id {} --seeds - --keys \"MARY_JANE_BAG_MK1_PLATE_1\" \"MARY_JANE_BAG_MK1_PLATE_2\"`, MARY_JANE_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and MARY_JANE_BAG_MK1_PLATE_1, MARY_JANE_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each",
        m.set_id
    );
    let close = checklist_of(&m.stdout);
    assert!(close.contains(&line), "{}", close.join("\n"));
    let seeds: Vec<String> = ['D', 'G']
        .iter()
        .map(|l| {
            let head = format!("kit Mary Jane, ms1 plate of {l}: engrave this ms1 string:");
            m.stderr
                .lines()
                .find_map(|x| x.split_once(head.as_str()))
                .map(|(_, p)| p.trim().to_owned())
                .unwrap_or_else(|| panic!("no {head:?} in:\n{}", m.stderr))
        })
        .collect();
    let mk1: Vec<String> = [0u8, 1, 2, 4, 5].iter().map(|i| m.plate(*i)).collect();
    let o = crate::fj1_common::run(&heir_check_command(
        &line,
        &[
            ("MR1_CARD", m.strings.clone()),
            ("MARY_JANE_PLATES", seeds),
            ("MARY_JANE_BAG_MK1_PLATE_1", mk1[..1].to_vec()),
            ("MARY_JANE_BAG_MK1_PLATE_2", mk1[1..].to_vec()),
        ],
    ));
    code(&o, 0);

    // A hyphen and a period are written `_` too.
    let other = mr_codec::error::heir_plate_check("Anne-Marie J.", "testnet", "0");
    for want in [
        "\"ANNE_MARIE_J__BAG_MK1_PLATE_1\"",
        "`, ANNE_MARIE_J__PLATES,",
    ] {
        assert!(other.contains(want), "{want}: {other}");
    }
}

/// The advice to write a value that holds a name prints it as a shell word.
#[test]
fn advice_to_write_a_name_is_a_shell_word() {
    let o = c13::Cr::preset("owner-heir")
        .roles(&["alice=creator:A,B", "Aunt Sue=helper:"])
        .run();
    code(&o, 2);
    assert!(all(&o).contains("write `'Aunt Sue=helper'`"), "{}", all(&o));
}

/// A kit made before this rule, whose holder was named `O'Brien`, is still
/// read: the strings below are the card of a `create --role
/// "O'Brien=creator:A,B"` run of 0.1.0-alpha.8 (refugium 23d06caf). Only the
/// making of a new one refuses the name.
#[test]
fn a_card_made_with_a_name_now_refused_is_still_read() {
    const CARD: &str = "mr1pp2qs30yd2rzq840veqpqggqpsfs2ye5hdsqyeeuq9uy7s3tt099hnktfwrr8jrvxfcjtr";
    let keys = [
        "--keys",
        "@0=[f422b5bc/270028'/1'/0']tpubDCDUUaCzmJGyctuK4uyBnXxisFq32rYLtwnuGFekBSQAzfBk5C8KtvjctpLTKWr4o8yGXRb5cbcdN6LGrH5eftHezZGjGB9bA3A45CpBgrm",
        "@1=[4b79d969/270028'/1'/1']tpubDCMLKeDRw9ZHEdtWZU5LmBbqM3BeBcndjqrhbXkepvygEhjtsMBeTge65woiXGLVfLCkviFrB8sruz7puaUmNkSNzwA9fndwufx5L35kNo1",
    ];
    // The plates of the same two seats, which `address` needs, with the seat
    // checks that alpha.8 printed for them.
    let cr = c13::Cr::preset("owner-heir");
    let plates: Vec<String> = (0..2)
        .map(|j| {
            let seed = cr.owners[j as usize].seed().expect("seed");
            let path: bitcoin::bip32::DerivationPath = cr.path(j).parse().expect("path");
            let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
            let kc =
                mk_codec::KeyCard::new(Vec::new(), Some(seed.master_fingerprint()), path, xpub);
            mk_codec::encode(&kc).expect("mk1").join(" ")
        })
        .collect();
    let verify = [&["verify", CARD, "--network", "testnet"][..], &keys].concat();
    let address = [
        &["address", CARD, "--network", "testnet"][..],
        &["--keys", &plates[0], &plates[1]],
        &[
            "--seat-check",
            "@0=sc:d66f-88d7-a6c4-04da-719b-ab0f-2aa3-32d9",
        ],
        &[
            "--seat-check",
            "@1=sc:565a-8a4c-5413-8169-1b9d-14b2-9b84-7e8e",
        ],
        &["--epoch", "0", "--slot", "0", "--index", "0"],
        &["--height", "1000000", "--time", "1900000000"],
    ]
    .concat();
    for args in [verify, address] {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let o = mr(&args);
        code(&o, 0);
    }
}
