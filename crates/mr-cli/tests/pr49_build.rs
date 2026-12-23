//! Spec PR 49 ("Journeys round 5 spec items, errata E55", §2, §5c, §6, §7)
//! at the CLI: the R5-7 warning and §5c's no-passphrase line without
//! "stop" (item (6)); and the Nits the build left to the spec (item (7)):
//! the far-lock refusal's order, the stub remedy's plate count, the
//! `--accept-typed-letter` texts, the unneeded row consents and `current`'s
//! cap past the scan. Each test is one TRACE row (its name is the row's).
//!
//! Every seed is a public test seed (see `m11_common`, `m13a_common`); no
//! test prints or snapshots their words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, read from stdin.
const DEV: &str = "Alice's phone\n";

// ---- (6) R5-7: the forgotten hot-parent passphrase -------------------------

/// §7 `create` (spec PR 49 (6), journeys r5 R5-7, reviews r193 I-3, r194
/// M-4): with seed A given without the passphrase a sibling card's seat
/// disproves by an identified key (`--sibling-keys`, the card carrying no
/// fingerprint), the warning reads "… has letter A and a key seed 1 does
/// not derive: if that is seed 1, its passphrase is missing, and this child
/// is the child of seed 1 with no passphrase, …; rerunning with
/// `--passphrase 1=…` gives the child of seed 1 with its passphrase, a
/// child the passphrase guards", never "stop", and the run exits 0.
#[test]
fn pr49_hot_parent_passphrase_identified_key_warning() {
    let mut cold = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, c13::TAG, "pr49-pass");
    cold.rounds.insert(0, 1);
    cold.rounds.insert(1, 1);
    let cold = cold.with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    let o = cold.run();
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let sibling = c13::card_strings(&o).join(" ");
    let mut hot = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    hot.sibling = vec![
        "--sibling".into(),
        sibling,
        "--sibling-keys".into(),
        format!("@0={}", cold.record(0)),
    ];
    let o = hot.run_in(DEV);
    c13::ok(&o);
    let w = c13::err_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("warning: hot child 24/"))
        .unwrap_or_else(|| panic!("no hot-child warning:\n{}", all(&o)));
    assert!(
        w.contains(&format!(
            " is derived from seed 1 with no passphrase, but set {id}'s seat @0 has letter A and a key seed 1 does not derive: if that is seed 1, its passphrase is missing, and this child is the child of seed 1 with no passphrase, which its words, as printed, spend: anyone holding seed 1's words or plate can now derive this child without the passphrase; rerunning with `--passphrase 1=-` gives the child of seed 1 with its passphrase, a child the passphrase guards"
        )),
        "{w}"
    );
    assert!(!w.contains("stop"), "{w}");
}

// ---- (7) J2: the far-lock refusal leads with the far path ----------------------

/// A rows file, one per call.
fn rows(name: &str, text: &str) -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("pr49-{name}-{}-{k}.rows", std::process::id()),
        text,
    )
}

/// The OH `create` with Δ = 52,560 blocks.
fn oh() -> c13::Cr {
    c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"])
}

/// The OH `upgrade` with Δ = 52,560 blocks.
fn oh_up() -> c13b::Up {
    let mut u = c13b::Up::new(c13b::OH);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    u
}

/// The refusal's first line ("mr: …").
fn first_refusal_line(o: &std::process::Output) -> String {
    c13::err_lines(o)
        .into_iter()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_else(|| panic!("no refusal:\n{}", all(o)))
}

/// §6 *Far locks* (spec PR 49 (7), journeys r5 J2): the far-lock refusal
/// leads with each far path's line, "the <keys> path opens <N> years later
/// than at slot 0 (≈ <date>), epoch <e>", before the row's opening dates.
#[test]
fn pr49_far_lock_refusal_leads_with_far_path() {
    let f = rows("shift6", "keep shift:6\n");
    let o = oh().table(&["--slots", &f]).run();
    code(&o, 8);
    let first = first_refusal_line(&o);
    assert!(
        first.contains("the @1 path opens 5.4 years later than at slot 0, estimated between 2040-08-07 and 2041-09-11 (block 1,575,360), epoch 0"),
        "{first}"
    );
    // The opening dates follow it.
    has(
        &o,
        "the @1 path is estimated to open between 2040-08-07 and 2041-09-11 (block 1,575,360)",
    );
}

// ---- (7) J4 N2: the stub remedy counts its plates ------------------------------

/// §2 (spec PR 49 (7), journeys r5 J4 N2): `member`'s stub-mismatch
/// refusal naming one plate ends "to use it".
#[test]
fn pr49_member_stub_remedy_one_plate() {
    let fx = Fx::new(c13::OH);
    let odd = fx.plate_of(
        1,
        &fx.owners[1].clone(),
        true,
        Some([0xde, 0xad, 0xbe, 0xef]),
    );
    let mut a = args("member", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(
        ["--epoch", "0", "--slot", "0", "--keys", &odd]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    let o = mr(&a);
    code(&o, 1);
    has(
        &o,
        "plate 1 carries deadbeef: pass `--accept-stub-mismatch` to `mr member` to use it",
    );
    lacks(&o, "to use them");
}

// ---- (7) J4 N7: `--accept-typed-letter` ----------------------------------------

/// §7 `create` (spec PR 49 (7), journeys r5 J4 N7): an unneeded
/// `--accept-typed-letter @0` whose seat a given seed checks names that
/// seed: "seat @0's letter is checked by given seed 1; the flag changes
/// nothing".
#[test]
fn pr49_typed_letter_warning_names_seed() {
    let o = c13::Cr::preset("owner-heir")
        .seeds_of(&[0, 1])
        .with(&["--accept-typed-letter", "@0"])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @0`: seat @0's letter is checked by given seed 1; the flag changes nothing",
    );
    lacks(&o, "or the card carries fingerprints");
}

/// §7 `create` (spec PR 49 (7), journeys r5 J4 N7): with no seed to check
/// it, the card's fingerprints are the reason: "this card carries
/// fingerprints, so a wrong letter of seat @0 can be corrected at
/// recovery; the flag changes nothing".
#[test]
fn pr49_typed_letter_warning_names_fingerprints() {
    let o = c13::Cr::preset("owner-heir")
        .with(&["--accept-typed-letter", "@0"])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @0`: this card carries fingerprints, so a wrong letter of seat @0 can be corrected at recovery; the flag changes nothing",
    );
}

/// §7 `create` (spec PR 49 (7), review r1 M-4): a consent `--word1` makes
/// unneeded (seat @0's letter is given by `--word1 @0=…`, on a card with
/// no fingerprints, where it would else be needed) is warned of, never
/// taken in silence, in the spec thread's *default* text: "`--accept-typed-letter @0`:
/// seat @0's letter is given by `--word1 @0`; the flag changes nothing"; seat
/// @1, given by `--word1` and not named by the flag, has none; exit 0.
#[test]
fn pr49_typed_letter_unneeded_by_word1_warned() {
    let mut c = c13::Cr::preset("owner-heir");
    c.seat_map_off = true;
    let o = c
        .with(&[
            "--no-fingerprints",
            "--word1",
            "@0=abandon",
            "--word1",
            "@1=bacon",
            "--accept-typed-letter",
            "@0",
        ])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @0`: seat @0's letter is given by `--word1 @0`; the flag changes nothing",
    );
    lacks(&o, "is checked by given seed");
    lacks(&o, "this card carries fingerprints");
    // No warning for seat @1 (its flag was not given). Since journeys r7 J1
    // N-5 (errata E58 Part C) the re-mint note names the consent for it, the
    // seat `--word1` confirmed, glossed.
    lacks(&o, "warning: `--accept-typed-letter @1`");
    has(
        &o,
        "`--accept-typed-letter @1` (this run checked seat @1's letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again)",
    );
}

/// §7 `create` (spec PR 49 (7), journeys r5 J4 N7): a needed consent
/// written bare, `--accept-typed-letter 1`, is read as `@1` and noted, "note:
/// `--accept-typed-letter 1` read as @1: seat @1, not seed 1"; one written
/// `@0` is not.
#[test]
fn pr49_typed_letter_bare_noted_create() {
    let o = c13::Cr::preset("owner-heir")
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "1",
        ])
        .run();
    code(&o, 0);
    has(
        &o,
        "note: `--accept-typed-letter 1` read as @1: seat @1, not seed 1",
    );
    lacks(&o, "read as @0");
}

/// §7 `upgrade` (spec PR 49 (7), journeys r5 J4 N7): the same note in
/// `upgrade`.
#[test]
fn pr49_typed_letter_bare_noted_upgrade() {
    let mut u = oh_up();
    u.md1_fps = false;
    let o = u
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "1",
        ])
        .run();
    code(&o, 0);
    has(
        &o,
        "note: `--accept-typed-letter 1` read as @1: seat @1, not seed 1",
    );
    lacks(&o, "read as @0");
}

// ---- (7) J4 N7: unneeded row consents --------------------------------------------

/// §7 `create` (spec PR 49 (7), journeys r5 J4 N7): `--reorder-slot`,
/// `--far-slot` and `--open-slot` that no row needs are each warned
/// "<flag>: no row of this card needs it at `create`; the flag changes
/// nothing", never refused, exit 0.
#[test]
fn pr49_unneeded_row_consents_warned_create() {
    let f = rows("shift1", "keep shift:1\n");
    for flag in ["--reorder-slot", "--far-slot", "--open-slot"] {
        let o = oh().table(&["--slots", &f]).with(&[flag]).run();
        code(&o, 0);
        has(
            &o,
            &format!(
                "warning: `{flag}`: no row of this card needs it at `create`; the flag changes nothing"
            ),
        );
    }
}

/// §7 `create` (spec PR 49 (7)): each of the three flags, needed, is not
/// warned.
#[test]
fn pr49_needed_row_consents_not_warned() {
    let far = rows("shift6", "keep shift:6\n");
    let o = oh().table(&["--slots", &far]).with(&["--far-slot"]).run();
    code(&o, 0);
    lacks(&o, "`--far-slot`: no row");
    let reorder = c13::Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--lockup-slot",
            "--lockup-no-window",
            "--reorder-slot",
        ])
        .table(&["--slots", &rows("aw2", "add-wait:7000 keep\n")]);
    let o = reorder.run();
    code(&o, 0);
    lacks(&o, "`--reorder-slot`: no row");
    let open = rows("open", "keep open\n");
    let o = oh()
        .table(&["--slots", &open])
        .with(&["--own-wallet", "1", "--open-slot"])
        .run();
    code(&o, 0);
    lacks(&o, "`--open-slot`: no row");
}

/// §7 `upgrade` (spec PR 49 (7)): the warning reads "at `upgrade`" there.
#[test]
fn pr49_unneeded_row_consent_upgrade_text() {
    let f = rows("up-shift1", "keep shift:1\n");
    let o = oh_up().table(&["--slots", &f]).with(&["--far-slot"]).run();
    code(&o, 0);
    has(
        &o,
        "warning: `--far-slot`: no row of this card needs it at `upgrade`; the flag changes nothing",
    );
}

/// §6, §7 `upgrade` (spec thread Q7, reversed by spec PR 54, build
/// readings of PRs 51 and 52, item 6): `upgrade` takes `create`'s E47
/// exception, its deadline test at the first receivable epoch leaving out
/// every lock that `open` set, so an unmarked `open` row's lock, already
/// past there, is never a row the run would refuse: the run passes without
/// `--open-slot`, and with it the flag is warned as unneeded, as at
/// `create`. (The row's name is kept from spec PR 49; its expectation
/// flipped.)
#[test]
fn pr49_upgrade_open_slot_needed_for_open_lock_deadline() {
    let open = rows("up-open", "keep open\n");
    let o = oh_up().table(&["--slots", &open]).run();
    code(&o, 0);
    lacks(&o, "override: --open-slot");
    lacks(&o, "`--open-slot` lifts this");
    let o = oh_up()
        .table(&["--slots", &open])
        .with(&["--open-slot"])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--open-slot`: no row of this card needs it at `upgrade`; the flag changes nothing",
    );
    // A row with no open lock: the flag is unneeded at `upgrade` too.
    let shift = rows("up-shift1", "keep shift:1\n");
    let o = oh_up()
        .table(&["--slots", &shift])
        .with(&["--open-slot"])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--open-slot`: no row of this card needs it at `upgrade`; the flag changes nothing",
    );
    // `create`: the open lock is left to the open test; the flag is unneeded.
    let o = oh().table(&["--slots", &open]).run();
    code(&o, 0);
    let o = oh().table(&["--slots", &open]).with(&["--open-slot"]).run();
    code(&o, 0);
    has(
        &o,
        "warning: `--open-slot`: no row of this card needs it at `create`; the flag changes nothing",
    );
}

// ---- (7) J5 N3: `current` past the scan -------------------------------------------

/// `mr current` of `fx` at the common tip with `rest`.
fn current(fx: &Fx, rest: &[&str]) -> std::process::Output {
    let mut a = args("current", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// §7 `current` (spec PR 49 (7), journeys r5 J5 N3, review r193 I-1): on a
/// slot still valid at e_hi, a lead no epoch meets (`--lead 9999y`) is
/// answered at e_hi with the cap line, exit 0, as `--lead 12y` is; under
/// `--beyond-horizon` the "no epoch of slot 0 meets lead" refusal stands.
#[test]
fn pr49_current_lead_past_scan_capped() {
    let fx = Fx::new(c13::OH);
    let o = current(&fx, &["--lead", "12y"]);
    code(&o, 0);
    let capped = out(&o);
    let o = current(&fx, &["--lead", "9999y"]);
    code(&o, 0);
    assert_eq!(out(&o), capped, "{}", err(&o));
    has(&o, "the most the heir's default scan covers");
    let o = current(&fx, &["--lead", "9999y", "--beyond-horizon"]);
    code(&o, 8);
    has(&o, "no epoch of slot 0 meets lead 9999y");
}

/// §7 `current` (spec PR 49 (7), review r1 M-1): on a slot that ends AT
/// e_hi (E_s = e_hi, the boundary), the refusal stands, no cap line (a time
/// card whose slot 0 ends at epoch 12, where e_hi, capped at the set's last
/// valid epoch, stops; a build reading: the slot is not valid past e_hi,
/// the spec thread having confirmed that a slot ending at e_hi refuses).
#[test]
fn pr49_current_slot_ending_at_ehi_refuses() {
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))").axis(
        mr_codec::eval::EpochAxis {
            delta_height: None,
            delta_time: Some(15_778_800),
            anchor_height: None,
            anchor_time: None,
        },
    );
    let o = current(&fx, &["--lead", "9999y"]);
    code(&o, 8);
    has(&o, "no epoch of slot 0 meets lead 9999y");
    lacks(&o, "the most the heir's default scan covers");
}

/// §7 `current` (spec PR 49 (7), review r1 M-1): on a slot that ends
/// strictly BEFORE e_hi (E_s < e_hi), the refusal stands too, no cap line
/// (a time card whose slot 1, shifted 3 epochs later, ends at epoch 9
/// while the set, so e_hi, ends at 12; `--slot 1`).
#[test]
fn pr49_current_slot_ending_strictly_before_ehi_refuses() {
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))")
        .axis(mr_codec::eval::EpochAxis {
            delta_height: None,
            delta_time: Some(15_778_800),
            anchor_height: None,
            anchor_time: None,
        })
        .rows(&["keep shift:+3"]);
    let o = current(&fx, &["--lead", "9999y", "--slot", "1"]);
    code(&o, 8);
    has(&o, "no epoch of slot 1 meets lead 9999y");
    lacks(&o, "the most the heir's default scan covers");
    // Slot 0 of the same card ends at e_hi, the boundary: it refuses too.
    let o = current(&fx, &["--lead", "9999y"]);
    code(&o, 8);
    has(&o, "no epoch of slot 0 meets lead 9999y");
}
