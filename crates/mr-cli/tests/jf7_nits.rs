//! Journeys round 7 fix log (phase JF7, errata E57 "Nits"): the Nits of
//! `design/agent-reports/journeys-r7/FIXLIST-r7.md` that earn a change, and
//! the Nits the whole-diff reviews carried (whole-diff-mr-JF7-importants-r1-
//! fold-r2 N1; whole-diff-mr-JF7-r7-1-2-r2 N-1). Each test is one TRACE row;
//! the function name is the row's name. Every Nit's disposition, changed or
//! not, is in errata E57 "Nits".
//!
//! Every seat check here is computed from the fixtures' keys by
//! `m11_common::sc_at`, apart from mr-codec. No test prints or snapshots
//! seed words.

use crate::m11_common;
use crate::m12_common;

use bitcoin::bip32::Fingerprint;
use m11_common::*;
use m12_common::{LIANA, MULTI, export_tip, seeds};
use mr_codec::corpus_m10a::SeedSpec;

// ---- fixtures ------------------------------------------------------------

/// The other family's tag.
const OTHER: &str = "jf7-other-family";

/// The same card as `fx` held by another family.
fn family_o(fx: &Fx) -> Fx {
    let mut o = fx.clone();
    o.owners = (0..fx.owners.len() as u8)
        .map(|i| other(i, OTHER))
        .collect();
    o
}

/// `id:@i=x`.
fn val(fx: &Fx, i: u8, x: &str) -> String {
    format!("{}:@{i}={x}", fx.card().set_id().to_hex())
}

/// A plate of `owner`'s key at seat `i`, without a fingerprint.
fn bare(fx: &Fx, i: u8, owner: &SeedSpec) -> String {
    fx.plate_of(i, owner, false, None)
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

/// The stdout line that starts `start`.
fn line_starting(o: &std::process::Output, start: &str) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("no line starts {start:?}:\n{}", all(o)))
        .to_owned()
}

// ---- J1 N-1: export's spend line keeps the seat checks -------------------

#[test]
fn jf7_n_j1n1_export_spend_line_carries_the_seat_check_values() {
    // J1 N-1 (spec §7 `--seat-check`: a value "ties the seat on every run,
    // catches a plate swapped later"): `export` was given a value for a seat
    // a plate fills and said "tied by `--seat-check`", but its spend line
    // gave the plate alone, and the spend run saw the seat only "filled". The
    // line carries each value of a seat it binds a key to, as `create`'s
    // lines do (`--seat-check SETID:@i=sc:…`), after `--keys`; a seat no
    // value was given for adds none.
    let fx = Fx::new(MULTI).no_fingerprints();
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let (v0, v2) = (val(&fx, 0, &fx.sc(0)), val(&fx, 2, &fx.sc(2)));
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &v0,
            "--seat-check",
            &v2,
        ],
    );
    code(&o, 0);
    let cmd = line_starting(&o, "mr member ");
    assert!(
        cmd.ends_with(&format!(" --seat-check {v0} --seat-check {v2}")),
        "{cmd}"
    );
    assert!(cmd.contains(" --keys \"@0="), "{cmd}");
    assert_eq!(cmd.matches("--seat-check").count(), 2, "{cmd}");
    // No value, no flag.
    let o = export_tip(&fx, &["--keys", &p0, &p1, &p2]);
    code(&o, 0);
    // Re-pinned for journeys r8 R8-2 (errata E58 Part C): the untied line
    // names "the `--seat-check` value", so the flag as a command word, with
    // its trailing space, is what no value leaves out.
    lacks(&o, "--seat-check ");
}

// ---- J1 N-3: the set id and the card digest, swapped ----------------------

#[test]
fn jf7_n_j1n3_swapped_set_id_and_digest_are_named() {
    // J1 N-3: `--set-id` given the card digest said "this card is not that
    // set", and `--digest` given the set id "not that engraving", though the
    // value was the card's own other id. The refusal says which id it is.
    let fx = Fx::new(MULTI);
    let (set_id, digest) = (fx.card().set_id().to_hex(), fx.card().digest().to_hex());
    assert_ne!(set_id, digest);
    let o = mr(&verify(&fx, &["--set-id", &digest]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "the set id is {set_id}, not {digest}: {digest} is this card's digest, not its set id: give it with `--digest`"
        ),
    );
    let o = mr(&verify(&fx, &["--digest", &set_id]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "the card digest is {digest}, not {set_id}: {set_id} is this card's set id, not its digest: give it with `--set-id`"
        ),
    );
    // A value that is neither id keeps the plain text.
    let o = mr(&verify(&fx, &["--set-id", "0000000000000000"]));
    code(&o, 1);
    has(&o, "this card is not that set");
    lacks(&o, "is this card's digest");
}

// ---- J1 N-6: the map of policy keys, where it is printed -----------------

#[test]
fn jf7_n_j1n6_tr_single_key_line_names_where_the_map_is() {
    // J1 N-6: on a `tr` card `member`, `address` and `--for-spend` said
    // "see the map of policy keys" and print none; only `member --as policy`
    // does. The line names that route.
    let fx = Fx::new(LIANA);
    let s = seeds(&fx, &[0, 1]);
    let o = mr(&hand("member", &fx, &["--seeds", &s]));
    code(&o, 0);
    has(
        &o,
        "key @0 alone spends now (seat @0 of the card; the policy's key numbers differ: `mr member --as policy` prints the map of policy keys)",
    );
    lacks(&o, "see the map of policy keys");
}

// ---- J7 N-1: `--passphrase` on verify's card form ------------------------

#[test]
fn jf7_n_j7n1_verify_card_form_passphrase_gets_the_note() {
    // J7 N-1: `verify CARD --seeds … --passphrase 2=…` exited 2 with clap's
    // list of the parentage form's required flags, though `member`,
    // `address` and `export` print the note that the card form takes no
    // passphrase. The list stays (it is clap's, and a user of the parentage
    // form needs it); the note follows it.
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1]);
    let o = mr(&verify(&fx, &["--seeds", &s, "--passphrase", "2=hunter2"]));
    code(&o, 64);
    has(&o, "--hot-record");
    has(
        &o,
        "note: `verify` takes a seed's passphrase with `--passphrase-stdin N` or `--passphrase-file N=PATH` (N the seed's position in `--seeds`, from 1, or its letter), never on the command line; its parentage form (`--hot-record`) takes seed L's only, and asks for it on stdin, twice, when `--hot-parent-passphrase yes` is given without either flag",
    );
    lacks(&o, "hunter2");
    // The parentage form's own missing-flag error carries no such note.
    let o = mr(&verify(&fx, &["--hot-record", "A/24/0"]));
    code(&o, 64);
    lacks(&o, "a seed's passphrase with");
}

#[test]
fn jf7_n_r1_upgrade_passphrase_gets_no_verify_note() {
    // Nits re-check r1 M2: `upgrade` requires `--hot-record` beside its
    // hot flags too, and takes `--passphrase`; the note is `verify`'s only.
    let o = mr(&[
        "upgrade",
        "md1qqqq",
        "--hot-parent-passphrase",
        "yes",
        "--passphrase",
        "1=hunter2",
    ]);
    code(&o, 64);
    has(&o, "--hot-record");
    lacks(&o, "a seed's passphrase with");
    lacks(&o, "hunter2");
    // `--network` before the verb still finds `verify`.
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1]);
    let mut a: Vec<String> = vec!["--network".into(), "testnet".into()];
    a.extend(args(
        "verify",
        &fx.strings(),
        &["--seeds", &s, "--passphrase", "2=hunter2"],
    ));
    let o = mr(&a);
    code(&o, 64);
    has(
        &o,
        "note: `verify` takes a seed's passphrase with `--passphrase-stdin N` or `--passphrase-file N=PATH`",
    );
}

// ---- J7 N-2: a mixed-case mk1 plate -------------------------------------

#[test]
fn jf7_n_j7n2_mixed_case_mk1_plate_has_a_next_step() {
    // J7 N-2: the mk1 twin of round 6 N-5: "key 1: not a valid mk1 plate:
    // mixed case in input string" with no next step.
    let fx = Fx::new(MULTI);
    let plate = fx.plate(0);
    let at = plate
        .char_indices()
        .skip(8)
        .find(|(_, c)| c.is_ascii_lowercase())
        .map(|(i, _)| i)
        .expect("a letter");
    let mixed = format!(
        "{}{}{}",
        &plate[..at],
        plate[at..=at].to_ascii_uppercase(),
        &plate[at + 1..]
    );
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    let s = seeds(&fx, &[0]);
    let o = mr(&verify(&fx, &["--seeds", &s, "--keys", &mixed, &p1, &p2]));
    code(&o, 2);
    has(
        &o,
        "key 1: not a valid mk1 plate: mixed case in input string: type it again in one case (all lower case, as `mk encode` prints it)",
    );
}

// ---- carried: a record of a plate-filled seat, a foreign fingerprint ------

#[test]
fn jf7_n_c_a_record_of_a_plate_filled_seat_with_a_foreign_fingerprint_is_disputed() {
    // whole-diff-mr-JF7-importants-r1-fold-r2 N1: a record with a
    // plate-filled seat's key and a fingerprint foreign to that seat drew
    // neither "no seat of this card" nor a fingerprint-dispute line in
    // `member` and `address`, where a keyed seat's `fingerprint_differs`
    // acts on the same record. Spec §4: every verb but the recovery verbs
    // finds that a plate or record with the card's key and another
    // fingerprint than the card declares does not satisfy the slot, so the
    // rule fails ("conflicting fingerprint"); `member` and `address`, the
    // only verbs that read a record as a confirmer, are not recovery verbs
    // (`member --for-spend` takes no record). They refuse it as they do for
    // a keyed seat. (The RED row of this test, `..._warns`, expected a
    // warning there.)
    let mut fx = Fx::new(MULTI).keyed(&[0]);
    fx.shared_path = true;
    let s = seeds(&fx, &[2]);
    let foreign: Fingerprint = other(1, OTHER).seed().expect("seed").master_fingerprint();
    let card_fp = fx.owners[1].seed().expect("seed").master_fingerprint();
    assert_ne!(foreign, card_fp);
    let path = fx.path(1);
    let rec = format!(
        "[{foreign}/{}]{}",
        path.to_string().trim_start_matches("m/"),
        fx.xpub(1)
    );
    let (plate, sc) = (fx.plate(1), fx.seat_check(1));
    for verb in ["member", "address"] {
        let o = mr(&hand(
            verb,
            &fx,
            &["--seeds", &s, "--keys", &plate, &rec, "--seat-check", &sc],
        ));
        code(&o, 1);
        has(
            &o,
            &format!(
                "the seating rule fails: record 2 at seat @1's path m/{}: carries fingerprint {foreign}, but the card declares {card_fp}: conflicting fingerprint",
                path.to_string().trim_start_matches("m/")
            ),
        );
        lacks(&o, "no seat of this card");
    }
    // The record the card's own fingerprint stamps draws neither.
    let own = fx.record(1);
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &s, "--keys", &plate, &own, "--seat-check", &sc],
    ));
    code(&o, 0);
    lacks(&o, "carries fingerprint");
    lacks(&o, "no seat of this card");
}

#[test]
fn jf7_n_c_a_record_of_a_seed_filled_seat_with_a_foreign_fingerprint_is_refused() {
    // The seed-confirmation loop of the same Nit: a record with the key a
    // seed fills a seat with, and another fingerprint than the card declares
    // for the seat, confirmed the seed silently; it is refused as a keyed
    // seat's record is (spec §4, "conflicting fingerprint").
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1]);
    let foreign: Fingerprint = other(0, OTHER).seed().expect("seed").master_fingerprint();
    let card_fp = fx.owners[0].seed().expect("seed").master_fingerprint();
    let path = fx.path(0);
    let rec = format!(
        "[{foreign}/{}]{}",
        path.to_string().trim_start_matches("m/"),
        fx.xpub(0)
    );
    let (p2, sc2) = (fx.plate(2), fx.seat_check(2));
    for verb in ["member", "address"] {
        let o = mr(&hand(
            verb,
            &fx,
            &["--seeds", &s, "--keys", &p2, &rec, "--seat-check", &sc2],
        ));
        code(&o, 1);
        has(
            &o,
            &format!(
                "record 2 at seat @0's path m/{}: carries fingerprint {foreign}, but the card declares {card_fp}: conflicting fingerprint",
                path.to_string().trim_start_matches("m/")
            ),
        );
    }
    // The card's own fingerprint on the record: confirmed, no line.
    let own = fx.record(0);
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &s, "--keys", &p2, &own, "--seat-check", &sc2],
    ));
    code(&o, 0);
    lacks(&o, "carries fingerprint");
}

// ---- carried: export's single-candidate arm -----------------------------

#[test]
fn jf7_n_c_b_export_single_candidate_arm_refuses_by_half() {
    // whole-diff-mr-JF7-r7-1-2-r2 N-1: `wsh(sortedmulti(2,@0,@1,@2))`, a
    // `--no-fingerprints` card of one shared origin path, all three plates
    // and `--try-seatings`: the sorted group dedupes to one seating, so
    // `export` reaches its single-candidate arm (`n_all == 1`, with an
    // undecided group, which the rule path skips). A value that differs in
    // its key half is refused with the half's text and "or leave the value
    // out"; one that differs in its wallet half, with the wallet half's.
    // This row reaches the arm: a `panic!` there fails it.
    let mut fx = Fx::new("wsh(sortedmulti(2,@0,@1,@2))").no_fingerprints();
    fx.shared_path = true;
    let fo = family_o(&fx);
    let (p0, p1, p2) = (
        bare(&fx, 0, &fx.owners[0]),
        bare(&fx, 1, &fo.owners[1]),
        bare(&fx, 2, &fx.owners[2]),
    );
    let have1 = fx.sc_with(1, &[(1, fo.xpub(1))]);
    let have0 = fx.sc_with(0, &[(1, fo.xpub(1))]);
    let v1 = val(&fx, 1, &fx.sc(1));
    let v0 = val(&fx, 0, &fx.sc(0));
    let a = ["--keys", &p0, &p1, &p2, "--try-seatings"];
    let run = |v: &str| {
        let mut r = a.to_vec();
        r.extend(["--seat-check", v]);
        export_tip(&fx, &r)
    };
    // Without a value the run exports one seating.
    let o = export_tip(&fx, &a);
    code(&o, 0);
    lacks(&o, "seating 2 of");
    // A value differing in the key half.
    let o = run(&v1);
    code(&o, 2);
    has(
        &o,
        &format!(
            "seat @1: plate 2 has {have1}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the plate against its label); or leave the value out: this verb runs without it"
        ),
    );
    lacks(&o, "candidate seatings dropped");
    // A value differing in the wallet half.
    let o = run(&v0);
    code(&o, 2);
    has(
        &o,
        &format!(
            "seat @0: this run's keys give {have0}, not `--seat-check` value 1: the key half matches, but a key differs at another seat, or the value was made for another wallet of this template, or it was copied wrong"
        ),
    );
    has(
        &o,
        "; compare each seat's value with its holder's, and look for the seat whose key half differs; if none does, do not deposit until each holder's full value matches",
    );
    lacks(&o, "or leave the value out");
    lacks(&o, "candidate seatings dropped");
}
