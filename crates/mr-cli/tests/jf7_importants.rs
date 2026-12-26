//! Journeys round 7 fix log (phase JF7, errata E57), Importants: R7-1 (a
//! declared fingerprint confirms a seed, never a plate's or record's xpub),
//! R7-3 (the recovery verbs' fingerprint-disputed seat line), R7-4 (an
//! unbound record that contradicts a keyed card's xpub) and R7-5 (`verify
//! --against` with nothing identifying compared), from the journeys round 7
//! fix list (`design/agent-reports/journeys-r7/FIXLIST-r7.md`) and its J8
//! report (§F1, F1b, F2F3, F4F5). Each test is one TRACE row; the function
//! name is the row's name.
//!
//! The journeys' scripts are not reachable here, so every fixture is
//! rebuilt from the report text with public test seeds (see `m11_common`);
//! no test prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m11_common::*;
use m12_common::{MULTI, export_tip};
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

// ---- fixtures ------------------------------------------------------------

/// The passphrase of seat @1's seed in [`pp_card`] (journey J8 `PP`).
const PP: &str = "jf7-bob-passphrase";

/// A 2-of-3 with fingerprints and no xpubs whose seat @1 seed has a
/// passphrase (J8 card kind `PP`): the card declares the fingerprint of
/// the seed with its passphrase.
fn pp_card() -> Fx {
    let mut fx = Fx::new(MULTI).untied();
    fx.owners[1] = SeedSpec::with_passphrase(1, TAG, PP);
    fx
}

/// An mk1 plate of `xpub` at seat `i`'s path, carrying `fp`, and naming the
/// card's wallet unless `fx` is untied.
fn plate_with(fx: &Fx, i: u8, xpub: Xpub, fp: Option<Fingerprint>) -> String {
    let ties = (!fx.untied).then(|| fx.tie()).into_iter().collect();
    let kc = mk_codec::KeyCard::new(ties, fp, fx.path(i), xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The fingerprint the card declares for seat `i`: its owner's.
fn card_fp(fx: &Fx, i: u8) -> Fingerprint {
    fx.owners[usize::from(i)]
        .seed()
        .expect("seed")
        .master_fingerprint()
}

/// Seat @1's seed without its passphrase, at seat @1's path: the key the
/// re-export without the passphrase gives (J8 repro 1).
fn bare_x(fx: &Fx) -> Xpub {
    SeedSpec::tag(1, TAG)
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(1), fx.network)
        .expect("xpub")
}

/// The remedy-laundered plate (J8 repro 1, `PP.B3`): seat @1's seed
/// re-exported without its passphrase, re-minted with `mk encode
/// --origin-fingerprint <the card's fingerprint>` as the old remedy said.
fn laundered(fx: &Fx) -> String {
    plate_with(fx, 1, bare_x(fx), Some(card_fp(fx, 1)))
}

/// Another family's key at seat `i`'s path.
fn stranger_x(fx: &Fx, i: u8) -> Xpub {
    other(i, "jf7-other-family")
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(i), fx.network)
        .expect("xpub")
}

/// Another family's plate at seat `i`, stamped with the card's
/// fingerprint for that seat (J8 `W6`).
fn stamped(fx: &Fx, i: u8) -> String {
    plate_with(fx, i, stranger_x(fx, i), Some(card_fp(fx, i)))
}

/// Another family's plate at seat `i`, with its own fingerprint (J8 `W5`).
fn foreign(fx: &Fx, i: u8) -> String {
    let s = other(i, "jf7-other-family").seed().expect("seed");
    plate_with(fx, i, stranger_x(fx, i), Some(s.master_fingerprint()))
}

/// Another family's plate at seat `i`, with no fingerprint (J8 `W5n`).
fn foreign_bare(fx: &Fx, i: u8) -> String {
    plate_with(fx, i, stranger_x(fx, i), None)
}

/// A record with the card's fingerprint for seat `i` and another family's
/// xpub (J8 `W10`).
fn forged_record(fx: &Fx, i: u8) -> String {
    format!(
        "[{}/{}]{}",
        card_fp(fx, i),
        fx.path(i).to_string().trim_start_matches("m/"),
        stranger_x(fx, i)
    )
}

/// A fixture card's set id.
fn set_id(fx: &Fx) -> String {
    fx.card().set_id().to_hex()
}

/// Spec §5c: an untied seat's report line.
/// Re-pinned for journeys r8 R8-2 (errata E58 Part C): the line now names the
/// kit notes or bag sheet value and the set id; this helper gives its text up
/// to the id, which `jf8_pr64_2_untied_report_line_names_the_value` pins whole.
fn filled(i: u8, by: &str, sc: &str) -> String {
    format!(
        "seat @{i}: filled by {by}, {sc} (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set "
    )
}

/// Seat `i`'s seat check in a run whose seat @1 holds `x` and every other
/// seat its owner's key (journeys r7 R7-2: a seat check covers every
/// seat's key).
fn at1(fx: &Fx, i: u8, x: Xpub) -> String {
    fx.sc_with(i, &[(1, x)])
}

/// Spec §5c: a seat a `--seat-check` ties.
fn tied(i: u8, by: &str) -> String {
    format!("seat @{i}: filled by {by}, tied by `--seat-check`")
}

/// The fingerprint-disputed seat's line in the recovery verbs (R7-3).
fn disputed(i: u8, by: &str, sc: &str) -> String {
    format!(
        "seat @{i}: filled by {by}, {sc} (fingerprint-disputed: compare this seat check with the seat holder's)"
    )
}

/// Spec §5c: the untied refusal of `member` and `address`.
fn untied_refusal(i: u8, k: usize, id: &str, sc: &str) -> String {
    format!(
        "seat @{i}: filled by plate {k}, but nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes give for set {id}, seat @{i} (for an extra plate, the value on its label); if seat @{i} is your own seed's, give the seed with `--seeds`, which ties it; otherwise, if the kit notes give no seat check for seat @{i} nor for any other seat of set {id}, they predate seat checks: re-print them from the kit's re-mint note (`create` or `upgrade` again, which gives the same card); if they give none for this seat only, compare this plate's seat check, {sc}, with the seat holder's"
    )
}

/// The heir clause of `verify`'s closing line.
const HEIR_FALLBACK: &str = "for a sealed or executor-mode heir's seat, the seat check printed by `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS; HEIR_RECORD the record form of the xpub on the heir's seat-key line, brought from the heir's kit, and KIT_SEEDS and KIT_PLATES this kit's seeds and plates), or re-minted kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)";

/// Spec §7 `verify`: one untied seat.
fn closing_one(i: u8) -> String {
    format!(
        "verify: passed, but seat @{i} is only filled: nothing on this card ties its key to this wallet; compare its seat check with its holder's, and give your kit notes' `--seat-check` value for it, or, for an extra plate, the value on its label (if they give none, the value `mr verify` with that seat's seed prints on its seed line, or on its device record's line (where this card declares no master fingerprint for that seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); {HEIR_FALLBACK}"
    )
}

/// No bare "verify: passed" line.
fn no_bare_pass(o: &std::process::Output) {
    assert!(
        !out(o)
            .replace("\r\n", "\n")
            .lines()
            .any(|l| l == "verify: passed"),
        "{}",
        all(o)
    );
}

/// The last stdout line.
fn last_line(o: &std::process::Output) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned()
}

/// The hand-out tip and member (0, 0).
const HAND: [&str; 10] = [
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
];

/// `mr <verb> <fx's card> <HAND> [--index 0] <rest>`.
fn hand(verb: &str, fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v: Vec<&str> = HAND.to_vec();
    if verb == "address" {
        v.extend(["--index", "0"]);
    }
    v.extend_from_slice(rest);
    args(verb, &fx.strings(), &v)
}

/// `mr verify <fx's card> --network testnet <rest>`.
fn verify(fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    args("verify", &fx.strings(), &v)
}

/// `{id}:@i=sc:…`, the kit-note value of seat `i` with seat check `sc`.
fn value(id: &str, i: u8, sc: &str) -> String {
    format!("{id}:@{i}={sc}")
}

// ---- R7-1 (a): a declared fingerprint confirms a seed, never a plate ------

#[test]
fn jf7_i_1_laundered_plate_is_filled_not_confirmed_by_verify() {
    // J8 repro 1 (`PP.B3`): seat @1's seed re-exported without its
    // passphrase and re-minted with the card's fingerprint was "confirmed
    // by plate 2", "verify: passed".
    let fx = pp_card();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let o = mr(&verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &laundered(&fx),
            &fx.plate(2),
        ],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    has(&o, &filled(1, "plate 2", &at1(&fx, 1, bare_x(&fx))));
    no_bare_pass(&o);
    assert_eq!(last_line(&o), closing_one(1), "{}", all(&o));
    // The seats the given seeds check stay confirmed.
    has(&o, "seat @0: confirmed by seed 1 (plate 1 agrees)");
}

#[test]
fn jf7_i_1_laundered_plate_refused_by_member_address_policy_md1() {
    // J8 F1: `member` (descriptor, `--as policy`, `--as md1`) and `address`
    // handed out another wallet from the laundered plate.
    let fx = pp_card();
    let id = set_id(&fx);
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let (p0, p1, p2) = (fx.plate(0), laundered(&fx), fx.plate(2));
    let base = ["--seeds", &s, "--keys", &p0, &p1, &p2];
    for (verb, extra) in [
        ("address", None),
        ("member", None),
        ("member", Some("policy")),
        ("member", Some("md1")),
    ] {
        let mut rest: Vec<&str> = base.to_vec();
        if let Some(form) = extra {
            rest.extend(["--as", form]);
        }
        let o = mr(&hand(verb, &fx, &rest));
        code(&o, 2);
        has(&o, &untied_refusal(1, 2, &id, &at1(&fx, 1, bare_x(&fx))));
        lacks(&o, "address (receive");
        lacks(&o, "receive: ");
    }
}

#[test]
fn jf7_i_1_other_family_plate_with_card_fingerprint_is_untied() {
    // J8 `W6`/`W6p` and J1 §4: another wallet's xpub carrying the card's
    // fingerprint was "confirmed", and `address` printed another wallet.
    let fx = Fx::new(MULTI).untied();
    let id = set_id(&fx);
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let (p0, p1, p2) = (fx.plate(0), stamped(&fx, 1), fx.plate(2));
    let o = mr(&verify(&fx, &["--seeds", &s, "--keys", &p0, &p1, &p2]));
    code(&o, 0);
    has(&o, &filled(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1))));
    assert_eq!(last_line(&o), closing_one(1), "{}", all(&o));
    // Plates alone (`W6p`): every seat is only filled.
    let o = mr(&verify(&fx, &["--keys", &p0, &p1, &p2]));
    code(&o, 0);
    lacks(&o, "confirmed by plate");
    no_bare_pass(&o);
    let o = mr(&hand("address", &fx, &["--keys", &p0, &p1, &p2]));
    code(&o, 2);
    has(
        &o,
        &untied_refusal(1, 2, &id, &at1(&fx, 1, stranger_x(&fx, 1))),
    );
}

#[test]
fn jf7_i_1_record_with_card_fingerprint_wrong_xpub_is_untied_in_verify() {
    // J8 `W10.v`: a record with the right fingerprint and the wrong xpub
    // gave "seat @1: confirmed by record 2 … verify: passed".
    let fx = Fx::new(MULTI).untied();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let o = mr(&verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &forged_record(&fx, 1),
            &fx.plate(2),
        ],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    has(&o, &filled(1, "record 2", &at1(&fx, 1, stranger_x(&fx, 1))));
    assert_eq!(last_line(&o), closing_one(1), "{}", all(&o));
}

#[test]
fn jf7_i_1_holder_seat_check_refuses_laundered_plate() {
    // With the seat holder's kit-note value, the laundered plate is
    // refused (a guard: a differing value refused before too).
    let fx = pp_card();
    let id = set_id(&fx);
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let v = value(&id, 1, &fx.sc(1));
    let o = mr(&hand(
        "address",
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &laundered(&fx),
            &fx.plate(2),
            "--seat-check",
            &v,
        ],
    ));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: plate 2 has {}, not `--seat-check` value",
            at1(&fx, 1, bare_x(&fx))
        ),
    );
    lacks(&o, "address (receive");
}

#[test]
fn jf7_i_1_right_plates_with_kit_values_are_tied() {
    // "Seat checks for all": on a card with fingerprints, the right plates
    // with the kit notes' values tie their seats, "tied by `--seat-check`",
    // never "confirmed" by the fingerprint alone.
    let fx = Fx::new(MULTI).untied();
    let id = set_id(&fx);
    let s = seeds_arg(&[&fx.owners[0]]);
    let (v1, v2) = (value(&id, 1, &fx.sc(1)), value(&id, 2, &fx.sc(2)));
    let o = mr(&hand(
        "member",
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            &fx.plate(2),
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    has(&o, &tied(2, "plate 3"));
    has(&o, "seat @0: confirmed by seed 1 (plate 1 agrees)");
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf7_i_1_fingerprinted_seeds_agreeing_with_plates_stay_confirmed() {
    // Guard: a given seed that derives its seat's plate confirms it; with
    // every seat's seed the run ends the bare "verify: passed".
    let fx = Fx::new(MULTI).untied();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[1], &fx.owners[2]]);
    let o = mr(&verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            &fx.plate(2),
        ],
    ));
    code(&o, 0);
    has(&o, "seat @1: confirmed by seed 2 (plate 2 agrees)");
    assert_eq!(last_line(&o), "verify: passed", "{}", all(&o));
}

// ---- R7-1 (b): seat-check values for every unkeyed seat ------------------

/// The closing checklist's seat-check step's start (spec §5c).
const SEAT_CHECK_STEP: &str = "before the first deposit, compare the seat check of every seat a plate fills with that seat's holder's";

/// A kit note's `--seat-check` line for seat `i` of set `id`.
fn kit_value_line(id: &str, i: u8, sc: &str) -> String {
    format!("set {id}, seat @{i}'s seat check: `--seat-check {id}:@{i}={sc}`")
}

/// The lines of kit `name`'s block in a `create` print, its head included.
fn kit_block(o: &std::process::Output, name: &str) -> Vec<String> {
    let text = out(o).replace("\r\n", "\n");
    let head = format!("kit {name} (");
    let mut v = Vec::new();
    let mut inside = false;
    for l in text.lines() {
        if l.starts_with(&head) {
            inside = true;
        } else if inside && !l.starts_with(' ') {
            break;
        }
        if inside {
            v.push(l.to_owned());
        }
    }
    assert!(!v.is_empty(), "no kit {name}: {text}");
    v
}

/// The stdout line `set id: …`'s id.
fn printed_id(o: &std::process::Output) -> String {
    c13::line_starting(o, "set id: ")["set id: ".len()..].to_owned()
}

#[test]
fn jf7_i_1_create_fingerprinted_kit_notes_give_seat_check_values() {
    // J8 F1: "On these cards the kit notes give no `--seat-check` value,
    // and the checklist asks for no comparison."
    let cr =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = cr.run();
    c13::ok(&o);
    let id = printed_id(&o);
    let x = |j: u32| -> Xpub {
        let seed = cr.owners[j as usize].seed().expect("seed");
        let p: DerivationPath = cr.path(j).parse().expect("path");
        seed.xpub_at(&p, Network::Testnet).expect("xpub")
    };
    // alice holds seed A: her notes give @1's and @2's values, not @0's
    // (owner choice 1: a kit never holds its own seat's value); @0's value
    // is in the other kits.
    let all = [x(0), x(1), x(2)];
    let k = |i: u8| kit_value_line(&id, i, &sc_at(&id, i, &all));
    let alice = kit_block(&o, "alice").join("\n");
    assert!(alice.contains(&k(1)), "{alice}");
    assert!(alice.contains(&k(2)), "{alice}");
    assert!(
        !alice.contains(&k(0)),
        "alice's block holds her own seat's value: {alice}"
    );
    has(&o, &k(0));
    has(&o, SEAT_CHECK_STEP);
}

#[test]
fn jf7_i_1_upgrade_fingerprinted_keyless_prints_seat_check_values() {
    // J8 `UFP`: `upgrade` of a keyless md1 with fingerprints.
    let up = c13b::Up::new(c13b::MULTI).roles(&[
        "alice=creator:A",
        "bob=cosigner:B",
        "carol=cosigner:C",
    ]);
    let o = up.run();
    code(&o, 0);
    let id = printed_id(&o);
    for i in 0..3u8 {
        has(
            &o,
            &kit_value_line(
                &id,
                i,
                &sc_at(&id, i, &[up.xpub(0), up.xpub(1), up.xpub(2)]),
            ),
        );
    }
    has(&o, SEAT_CHECK_STEP);
}

/// J8 repro 2 (`CHXO`): `create` of the 2-of-3-heir preset with an open
/// heir dave at @3, given one record with dave's fingerprint and another
/// seed's xpub. Returns the run, the forged and the true @3 key.
fn forged_heir_create() -> (c13::Cr, std::process::Output, Xpub, Xpub) {
    let mut cr =
        c13::Cr::preset("2of3-heir").with(&["--delta-blocks", "52560", "--heir-card", "dave=open"]);
    let p: DerivationPath = cr.path(3).parse().expect("path");
    let forged = other(3, "jf7-other-family")
        .seed()
        .expect("seed")
        .xpub_at(&p, Network::Testnet)
        .expect("xpub");
    let dave = cr.owners[3].seed().expect("seed");
    let truth = dave.xpub_at(&p, Network::Testnet).expect("xpub");
    cr.record_over.insert(
        3,
        format!(
            "[{}/{}]{forged}",
            dave.master_fingerprint(),
            cr.path(3).trim_start_matches("m/")
        ),
    );
    let cr = cr.roles(&[
        "alice=creator:A",
        "bob=cosigner:B",
        "carol=cosigner:C",
        "dave=heir:D",
    ]);
    let o = cr.run();
    (cr, o, forged, truth)
}

#[test]
fn jf7_i_1_create_forged_heir_record_caught_by_checklist() {
    // J8 repro 2: `create` exits 0 (it trusts the given keys, by design),
    // and every checklist run passed while alice's addresses locked the
    // heir path to a key dave does not hold. Now the other kits' notes give
    // @3's value (the forged key's), dave's own run prints his true seat
    // check on his seed line, and the checklist's comparison step tells
    // them apart; given that value, dave's runs refuse, never silently
    // disagreeing; and alice's `address` from the forged plate refuses
    // without the value.
    let (cr, o, forged, truth) = forged_heir_create();
    c13::ok(&o);
    let id = printed_id(&o);
    let card = c13::card_strings(&o);
    // Each seat's key in stored order, with @3's forged or true.
    let key = |j: u32| -> Xpub {
        let p: DerivationPath = cr.path(j).parse().expect("path");
        cr.owners[j as usize]
            .seed()
            .expect("seed")
            .xpub_at(&p, Network::Testnet)
            .expect("xpub")
    };
    let t2s = cr.typed_to_stored();
    let mut seats = vec![truth; 4];
    for j in 0..3u32 {
        seats[usize::from(t2s[&j])] = key(j);
    }
    let i3 = t2s[&3];
    assert_eq!(i3, 3);
    let mut forged_keys = seats.clone();
    forged_keys[3] = forged;
    let (sc_forged, sc_truth) = (sc_at(&id, 3, &forged_keys), sc_at(&id, 3, &seats));
    assert_ne!(sc_forged, sc_truth);
    has(&o, &kit_value_line(&id, 3, &sc_forged));
    has(&o, SEAT_CHECK_STEP);
    c13::minted(&o, Network::Testnet);
    let plate = |j: u32, x: Xpub| -> String {
        let fp = cr.owners[j as usize]
            .seed()
            .expect("seed")
            .master_fingerprint();
        let p: DerivationPath = cr.path(j).parse().expect("path");
        mk_codec::encode(&mk_codec::KeyCard::new(Vec::new(), Some(fp), p, x))
            .expect("mk1")
            .join(" ")
    };
    let x = |j: u32| -> Xpub {
        let p: DerivationPath = cr.path(j).parse().expect("path");
        cr.owners[j as usize]
            .seed()
            .expect("seed")
            .xpub_at(&p, Network::Testnet)
            .expect("xpub")
    };
    let (p0, p1, p2, p3) = (
        plate(0, x(0)),
        plate(1, x(1)),
        plate(2, x(2)),
        plate(3, forged),
    );
    // dave's checklist run prints his seat's true seat check.
    let dave = seeds_arg(&[&cr.owners[3]]);
    let mut a = args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &dave,
            "--keys",
            &p0,
            &p1,
            &p2,
        ],
    );
    let v = mr(&a);
    code(&v, 0);
    has(&v, &format!("seed 1 → seat @3, {sc_truth}"));
    // The comparison, made: dave given the other kits' @3 value refuses.
    let forged_value = value(&id, 3, &sc_forged);
    a.extend(["--seat-check".to_owned(), forged_value.clone()]);
    let v = mr(&a);
    code(&v, 1);
    has(
        &v,
        &format!("seat @3: seed 1 has {sc_truth}, not `--seat-check` value"),
    );
    // dave's `export` given it refuses too.
    let e = mr(&args(
        "export",
        &card,
        &[
            "--network",
            "testnet",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--seeds",
            &dave,
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &forged_value,
        ],
    ));
    code(&e, 1);
    has(
        &e,
        &format!("seat @3: seed 1 has {sc_truth}, not `--seat-check` value"),
    );
    // alice's `address` from her kit's plates (the forged @3 plate among
    // them) no longer hands out the wallet without the values.
    let alice = seeds_arg(&[&cr.owners[0]]);
    let o = mr(&args(
        "address",
        &card,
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
            "--index",
            "0",
            "--seeds",
            &alice,
            "--keys",
            &p1,
            &p2,
            &p3,
        ],
    ));
    code(&o, 2);
    lacks(&o, "address (receive");
    has(
        &o,
        "seat @3: filled by plate 3, but nothing on this card ties",
    );
}

// ---- R7-1 (c): the fingerprint-mismatch remedy ---------------------------

/// The likely causes the remedy names first (spec PR 59, §4).
const CAUSES: &str =
    "most likely another wallet's plate, or the seat's seed exported without its passphrase";

#[test]
fn jf7_i_1_fingerprint_mismatch_remedy_names_causes_and_comparison() {
    // J8 repro 1 step 1: "… re-mint it with `mk encode --origin-fingerprint
    // 78f89ae1` if it is this seat's", which laundered the key. Re-pinned
    // to spec PR 59 (§4, journeys r7 R7-1, review r233 M-2), then to the
    // spec fold "Seat advice simplified" (review r275 I-2): the causes, the
    // plate's seat check at the seat as data, and the seat-key pointer; no
    // re-mint and no comparison of its own.
    let fx = pp_card();
    let wrong = plate_with(
        &fx,
        1,
        bare_x(&fx),
        Some(
            SeedSpec::tag(1, TAG)
                .seed()
                .expect("seed")
                .master_fingerprint(),
        ),
    );
    for o in [
        mr(&verify(
            &fx,
            &["--keys", &fx.plate(0), &wrong, &fx.plate(2)],
        )),
        mr(&hand(
            "address",
            &fx,
            &["--keys", &fx.plate(0), &wrong, &fx.plate(2)],
        )),
    ] {
        code(&o, 1);
        has(
            &o,
            &format!(
                "{CAUSES}; its seat check at seat @1 is {}; {POINTER}",
                at1(&fx, 1, bare_x(&fx))
            ),
        );
        lacks(&o, "re-mint it");
        lacks(&o, "if it is this seat's");
        lacks(&o, "with the seat holder's");
    }
}

#[test]
fn jf7_i_1_fingerprintless_plate_remedy_compares_first() {
    // J8 `W5n`: "re-mint it with its origin fingerprint" (`verify`) and
    // "re-mint it with `mk encode --origin-fingerprint <card's>`" (the
    // other verbs), the card's being the only fingerprint the user sees.
    // Re-pinned to spec PR 59 (§4), then to the spec fold "Seat advice
    // simplified" (review r275 I-2): the plate's seat check as data and the
    // seat-key pointer, never the card's fingerprint.
    let fx = Fx::new(MULTI).untied();
    let bare = foreign_bare(&fx, 1);
    let v = mr(&verify(&fx, &["--keys", &fx.plate(0), &bare, &fx.plate(2)]));
    let a = mr(&hand(
        "address",
        &fx,
        &["--keys", &fx.plate(0), &bare, &fx.plate(2)],
    ));
    for o in [v, a] {
        code(&o, 1);
        has(
            &o,
            &format!(
                "md cannot seat it, and it may be another wallet's plate; its seat check at seat @1 is {}; {POINTER}",
                at1(&fx, 1, stranger_x(&fx, 1))
            ),
        );
        lacks(&o, "re-mint it with its origin fingerprint");
        lacks(
            &o,
            &format!(
                "re-mint it with `mk encode --origin-fingerprint {}`",
                card_fp(&fx, 1)
            ),
        );
        lacks(&o, "never copy this card's fingerprint");
    }
}

#[test]
fn jf7_i_1_recovery_verbs_never_say_confirmed_for_a_fingerprint_tie() {
    // R7-1 (c): `export` and `member --for-spend` keep going, but a seat a
    // plate fills is "filled by", never "confirmed" by the fingerprint.
    let fx = Fx::new(MULTI).untied();
    let (p0, p1, p2) = (fx.plate(0), stamped(&fx, 1), fx.plate(2));
    let e = export_tip(&fx, &["--keys", &p0, &p1, &p2]);
    code(&e, 0);
    assert!(
        out(&e).contains(&filled(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1)))),
        "{}",
        all(&e)
    );
    lacks(&e, "confirmed by plate");
    let m = mr(&hand(
        "member",
        &fx,
        &["--keys", &p0, &p1, &p2, "--for-spend"],
    ));
    code(&m, 0);
    has(&m, &filled(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1))));
    lacks(&m, "confirmed by plate");
}

// ---- R7-3: the fingerprint-disputed seat line ---------------------------

#[test]
fn jf7_i_3_export_and_for_spend_disputed_seat_line() {
    // J8 F2: "seat @1: confirmed by plate 2" beside "plate 2 carries
    // fingerprint …, but the card declares …".
    let fx = Fx::new(MULTI).untied();
    let (p0, p1, p2) = (fx.plate(0), foreign(&fx, 1), fx.plate(2));
    let e = export_tip(&fx, &["--keys", &p0, &p1, &p2]);
    code(&e, 0);
    assert!(
        out(&e).contains(&disputed(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1)))),
        "{}",
        all(&e)
    );
    lacks(&e, "seat @1: confirmed by");
    let m = mr(&hand(
        "member",
        &fx,
        &["--keys", &p0, &p1, &p2, "--for-spend"],
    ));
    code(&m, 0);
    has(
        &m,
        &disputed(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1))),
    );
    lacks(&m, "seat @1: confirmed by");
}

#[test]
fn jf7_i_3_fingerprintless_plate_on_fingerprinted_card_line() {
    // J8 F2: a fingerprint-less plate is "seated by origin path only" and
    // still "confirmed by plate 2".
    let fx = Fx::new(MULTI).untied();
    let (p0, p1, p2) = (fx.plate(0), foreign_bare(&fx, 1), fx.plate(2));
    let e = export_tip(&fx, &["--keys", &p0, &p1, &p2]);
    code(&e, 0);
    assert!(
        out(&e).contains(&disputed(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1)))),
        "{}",
        all(&e)
    );
    lacks(&e, "seat @1: confirmed by");
    let m = mr(&hand(
        "member",
        &fx,
        &["--keys", &p0, &p1, &p2, "--for-spend"],
    ));
    code(&m, 0);
    has(
        &m,
        &disputed(1, "plate 2", &at1(&fx, 1, stranger_x(&fx, 1))),
    );
}

// ---- R7-4: an unbound record against a keyed card's xpub -----------------

#[test]
fn jf7_i_4_keyed_card_unbound_wrong_record_refused_in_member_and_address() {
    // J8 F3 (`UK.W10`): `member`/`address` ignored an unbound record that
    // contradicts the card's xpub; bound `@1=`, or in `verify`, it is
    // refused.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let rec = forged_record(&fx, 1);
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &rec]));
        code(&o, 1);
        has(
            &o,
            "seat 1: the card carries its xpub and record 1 derives another",
        );
    }
}

#[test]
fn jf7_i_4_keyed_card_unbound_right_record_still_passes() {
    // Guard: the seat's own record at a keyed seat is no mismatch.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let rec = fx.record(1);
    let o = mr(&hand("address", &fx, &["--keys", &rec]));
    code(&o, 0);
    crate::m11_common::has_address(&o, "receive", 0, "");
}

// ---- R7-5: `verify --against` with nothing identifying compared ----------

/// The qualified last line (R7-5).
const AGAINST_TEMPLATE_ONLY: &str = "verify: passed, but the md1 card was compared by template and origin paths only: no seat has a fingerprint or xpub on both sides, so any wallet of this template matches";

#[test]
fn jf7_i_5_against_nothing_identifying_compared_qualifies_the_pass() {
    // J8 F5 (`AG.NF.ofam`): a no-fingerprints card against another
    // family's fingerprinted md1 ended the bare "verify: passed".
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let mut theirs = Fx::new(MULTI).untied();
    theirs.owners = (0..3).map(|i| other(i, "jf7-other-family")).collect();
    let md1 = theirs.card().md1_00().expect("md1").strings.join(" ");
    let o = mr(&verify(&fx, &["--against", &md1]));
    code(&o, 0);
    no_bare_pass(&o);
    assert_eq!(last_line(&o), AGAINST_TEMPLATE_ONLY, "{}", all(&o));
}

#[test]
fn jf7_i_5_against_with_fingerprints_on_both_sides_keeps_the_bare_pass() {
    // Guard: fingerprints compared at every seat: `--against` does not
    // qualify the pass. With a seed at every seat it is the bare one; the
    // md1 card alone compares no plate, record or seed.
    let fx = Fx::new(MULTI).untied();
    let md1 = fx.card().md1_00().expect("md1").strings.join(" ");
    let seeds = crate::m11_common::seeds_arg(&[&fx.owners[0], &fx.owners[1], &fx.owners[2]]);
    let o = mr(&verify(&fx, &["--against", &md1, "--seeds", &seeds]));
    code(&o, 0);
    assert_eq!(last_line(&o), "verify: passed", "{}", all(&o));
    let o = mr(&verify(&fx, &["--against", &md1]));
    code(&o, 0);
    let want = format!("{} seats @0, @1, @2: ", crate::fj1_common::NO_KEY_AT);
    assert!(last_line(&o).starts_with(&want), "{}", all(&o));
}

// ---- Review r1 fold (agent-reports/whole-diff-mr-JF7-importants-r1.md) ----

/// A record at seat `i`'s path with another family's fingerprint and xpub
/// (the unbound foreign record of review r1 M1).
fn foreign_record(fx: &Fx, i: u8) -> String {
    let fp = other(i, "jf7-other-family")
        .seed()
        .expect("seed")
        .master_fingerprint();
    format!(
        "[{fp}/{}]{}",
        fx.path(i).to_string().trim_start_matches("m/"),
        stranger_x(fx, i)
    )
}

/// A fully keyed card whose seats share one origin path (every `upgrade`
/// of a keyed md1).
fn keyed_shared() -> Fx {
    let mut fx = Fx::new(MULTI).untied().fully_keyed();
    fx.shared_path = true;
    fx
}

/// `api::record_plates` on the fixture's card (testnet), on a stack the codec accepts.
fn rp_call(fx: &Fx, keys: Vec<String>) -> Result<Vec<String>, (u8, String)> {
    let card = fx.strings();
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            mr_codec::api::record_plates(card, keys, Network::Testnet, mr_codec::api::PlateUse::Cut)
        })
        .unwrap()
        .join()
        .unwrap()
        .map_err(|f| (f.code, f.message))
}

#[test]
fn api_record_plates_refuse_foreign_fingerprint_shared_path() {
    let fx = keyed_shared();
    let rec = foreign_record(&fx, 1);
    assert_eq!(
        rp_call(&fx, vec![rec]),
        Err((1, "record 1: it carries fingerprint ce2c74e7, which no seat at m/48'/1'/0'/2' declares (@0 5bd0c5f2, @1 59ead534, @2 55b5e34b): most likely another wallet's record, or the seat's seed exported without its passphrase".to_owned()))
    );
}

#[test]
fn api_record_plates_refuse_misbound_shared_path() {
    let fx = keyed_shared();
    let rec = format!("@0={}", fx.record(1));
    assert_eq!(
        rp_call(&fx, vec![rec]),
        Err((1, "record 1: it is bound to seat @0, but it does not satisfy seat @0 (the card declares fingerprint 5bd0c5f2 for it; record 1 carries fingerprint 59ead534, which the card declares for seat @1)".to_owned()))
    );
}

#[test]
fn api_record_plates_shared_path_own_record_mints() {
    let fx = keyed_shared();
    let got = rp_call(&fx, vec![fx.record(1)]).expect("mints");
    assert_eq!(got.len(), 1);
}

/// The device-record route (review r1 M2), now in the procedure `mr --help`
/// prints, step 2 (spec §5c *If a seat's key is in doubt*; spec fold "Seat
/// advice simplified", review r275: the refusals print the value and the
/// seat-key pointer, no comparison of their own): `verify --keys` prints
/// "record K → seat @I, sc:…" for a record.
const DEVICE_RECORD_ROUTE: &str = "with the one `mr verify --keys` prints for the export";

#[test]
fn jf7_i_r1_m1_keyed_shared_path_foreign_record_named_in_member_and_address() {
    // Review r1 M1: on a keyed card whose seats share a path, an unbound
    // record at that path that is neither the card's key nor the seat's
    // fingerprint was ignored in silence by `member` and `address`, which
    // now name it; `verify` refuses it, as it does a plate there.
    let fx = keyed_shared();
    let rec = foreign_record(&fx, 1);
    let want = format!("record at m/{}: no seat of this card", fx.path(1));
    let o = mr(&verify(&fx, &["--keys", &rec]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "record 1 at m/{}: not the key of any seat there (the card carries the keys of seats @0, @1 and @2 for this path)",
            fx.path(1)
        ),
    );
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &rec]));
        code(&o, 0);
        has(&o, &want);
    }
}

#[test]
fn jf7_i_r1_m1_keyed_shared_path_right_record_has_no_warning() {
    // Guard: the seat's own record at the shared path is no stray.
    let fx = keyed_shared();
    let rec = fx.record(1);
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &rec]));
        code(&o, 0);
        lacks(&o, "no seat of this card");
    }
}

#[test]
fn jf7_i_r1_m1_partly_keyed_shared_path_record_confirming_a_seed_has_no_warning() {
    // Guard: on a partly keyed card with a shared path, a record that
    // confirms an unkeyed seat's seed is not "no seat of this card", though
    // it sits at a keyed seat's path and is neither that seat's key nor
    // fingerprint.
    let mut fx = Fx::new(MULTI).untied().keyed(&[0]);
    fx.shared_path = true;
    let s = seeds_arg(&[&fx.owners[1], &fx.owners[2]]);
    let rec = fx.record(1);
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--seeds", &s, "--keys", &rec]));
        code(&o, 0);
        lacks(&o, "no seat of this card");
    }
}

#[test]
fn jf7_i_r1f_m1_record_of_a_plate_filled_seat_has_no_warning() {
    // Re-check r1 M1: on a partly keyed card with a shared path, a record
    // that is the key a plate fills an unkeyed seat with sits at the keyed
    // seat's path too; it is that seat's key, not "no seat of this card".
    let mut fx = Fx::new(MULTI).untied().keyed(&[0]);
    fx.shared_path = true;
    let s = seeds_arg(&[&fx.owners[2]]);
    let (plate, rec, sc) = (fx.plate(1), fx.record(1), fx.seat_check(1));
    for verb in ["member", "address"] {
        let o = mr(&hand(
            verb,
            &fx,
            &["--seeds", &s, "--keys", &plate, &rec, "--seat-check", &sc],
        ));
        code(&o, 0);
        lacks(&o, "no seat of this card");
    }
}

#[test]
fn jf7_i_r1_m2_untied_refusal_names_device_record_route() {
    // Review r1 M2: a passphrase seat has no seed line in `verify`, and the
    // refusal sent its holder there; the device record's line is the route.
    // Re-pinned to spec PR 59 (§5c, review r236 M-2): the untied refusal
    // names the holder's own seed first, then the re-print, then the
    // comparison with the holder's value; the device-record route is in the
    // closing checklist and the fingerprint-mismatch refusal.
    let fx = pp_card();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let (p0, p1, p2) = (fx.plate(0), laundered(&fx), fx.plate(2));
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--seeds", &s, "--keys", &p0, &p1, &p2]));
        code(&o, 2);
        has(
            &o,
            "if seat @1 is your own seed's, give the seed with `--seeds`, which ties it; otherwise",
        );
    }
}

#[test]
fn jf7_i_r1_m2_fingerprint_remedies_name_device_record_route() {
    // Review r1 M2: the comparison every fingerprint remedy sends the user
    // to names the device-record route too (spec PR 59 §4: "given a key for
    // every seat, for a seed with a passphrase").
    let fx = pp_card();
    let wrong = plate_with(
        &fx,
        1,
        bare_x(&fx),
        Some(
            SeedSpec::tag(1, TAG)
                .seed()
                .expect("seed")
                .master_fingerprint(),
        ),
    );
    let keys = ["--keys", &fx.plate(0), &wrong, &fx.plate(2)];
    for o in [mr(&verify(&fx, &keys)), mr(&hand("address", &fx, &keys))] {
        code(&o, 1);
        has(&o, POINTER);
        lacks(&o, "with the seat holder's");
    }
    // The pointer's procedure names the route.
    let h = mr(&["--help"]);
    code(&h, 0);
    let flat = out(&h).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains(DEVICE_RECORD_ROUTE), "{flat}");
}

#[test]
fn jf7_i_r1_m2_device_record_line_is_what_verify_prints_for_a_passphrase_seat() {
    // Guard: the route the texts name exists. `verify --keys` given the
    // passphrase seat's device record prints "record 2 → seat @1, sc:…".
    let fx = pp_card();
    let o = mr(&verify(
        &fx,
        &["--keys", &fx.plate(0), &fx.record(1), &fx.plate(2)],
    ));
    code(&o, 0);
    has(&o, &format!("record 2 → seat @1, {}", fx.sc(1)));
}

#[test]
fn jf7_i_r1_n5_record_conflicting_fingerprint_refusal_has_no_try_seatings() {
    // Review r1 N5: `export` refuses records, so "`mr export --try-seatings`
    // tries every seating" cannot help a record whose fingerprint
    // conflicts; R7-4 reached the suffix from `member` and `address`.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let fp = other(1, "jf7-other-family")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let rec = format!(
        "[{fp}/{}]{}",
        fx.path(1).to_string().trim_start_matches("m/"),
        fx.xpub(1)
    );
    let mut runs = vec![mr(&verify(&fx, &["--keys", &rec]))];
    for verb in ["member", "address"] {
        runs.push(mr(&hand(verb, &fx, &["--keys", &rec])));
    }
    for o in runs {
        code(&o, 1);
        has(&o, "conflicting fingerprint");
        lacks(&o, "--try-seatings");
    }
}

/// `MULTI` with every seat at one shared path, unkeyed, the seats in
/// `zero` declaring `00000000` in the Fingerprints TLV: the card's strings.
fn zero_seats_shared(zero: &[u8]) -> (Fx, Vec<String>) {
    let mut fx = Fx::new(MULTI).untied();
    fx.shared_path = true;
    let (mut d, letters) = fx.descriptor();
    for e in d
        .tlv
        .fingerprints
        .as_mut()
        .expect("fingerprints")
        .iter_mut()
    {
        if zero.contains(&e.0) {
            e.1 = [0u8; 4];
        }
    }
    let h = fx.header(&d, &letters);
    let card = mr_codec::chunked::encode_card_strings(&h, &d, fx.network).expect("encodes");
    (fx, card)
}

#[test]
fn api_record_plates_zero_text_names_lowest_zero_seat() {
    let (fx, card) = zero_seats_shared(&[1, 2]);
    let k = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            mr_codec::api::record_plates(
                card,
                vec![foreign_record(&fx, 0)],
                Network::Testnet,
                mr_codec::api::PlateUse::Cut,
            )
        })
        .unwrap()
        .join()
        .unwrap()
        .map_err(|f| (f.code, f.message));
    assert_eq!(
        k,
        Err((1, "record 1: at seat @1's path m/48'/1'/0'/2' it carries fingerprint 9de14dd1, and the card declares master fingerprint 00000000 for seat @1: give it as `[00000000/48'/1'/0'/2']XPUB`, the record its signer exports at m/48'/1'/0'/2' with 00000000 in place of its fingerprint".to_owned()))
    );
}

#[test]
fn api_record_plates_first_refused_record_decides() {
    let mut fx = Fx::new(MULTI).untied();
    fx.shared_path = true;
    assert_eq!(
        rp_call(&fx, vec![fx.record(0), foreign_record(&fx, 1)]),
        Err((1, "record 2: it carries fingerprint ce2c74e7, which no seat at m/48'/1'/0'/2' declares (@0 5bd0c5f2, @1 59ead534, @2 55b5e34b): most likely another wallet's record, or the seat's seed exported without its passphrase".to_owned()))
    );
    assert_eq!(
        rp_call(&fx, vec![format!("@0={}", fx.record(1)), foreign_record(&fx, 2)]),
        Err((1, "record 1: it is bound to seat @0, but it does not satisfy seat @0 (the card declares fingerprint 5bd0c5f2 for it; record 1 carries fingerprint 59ead534, which the card declares for seat @1)".to_owned()))
    );
}
