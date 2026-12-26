//! Journeys round 8 Part D (phase JF8, errata E58 "Part D: ..."): the
//! code-only items of the journeys round 8 fix list
//! (`design/agent-reports/journeys-r8/FIXLIST-r8.md`) that spec PR 64's
//! Build impact does not cover: R8-3, R8-8, R8-9, R8-10, R8-16, R8-17,
//! R8-18, R8-20 to R8-27 and R8-29. Each test is one TRACE row; the
//! function name is the row's name, `jf8_d_r8_<n>_...`.
//!
//! Every seed is a public test seed (`m11_common`, `m13a_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// A three-seat template (every seat a key of one multi).
const MULTI: &str = "wsh(multi(2,@0,@1,@2))";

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

/// stdout and stderr, CRLF-normalised.
fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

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

/// A fixture card's set id.
fn set_id(fx: &Fx) -> String {
    fx.card().set_id().to_hex()
}

/// The kit-note value of seat `i`: `SETID:@i=sc:...`.
fn value(fx: &Fx, i: u8) -> String {
    format!("{}:@{i}={}", set_id(fx), fx.sc(i))
}

/// `--seeds`' value for the owners of `seats`.
fn seeds_of(fx: &Fx, seats: &[usize]) -> String {
    let specs: Vec<_> = seats.iter().map(|&i| &fx.owners[i]).collect();
    seeds_arg(&specs)
}

// ---- R8-3: `member --for-spend`'s recipe keeps the run's values ------------

#[test]
fn jf8_d_r8_3_for_spend_recipe_steps_keep_the_seat_check_values() {
    // R8-3 (J3 F2, J4 N1, J6 N1): the recipe's `mr member` commands, steps
    // (1) and (4), dropped the run's `--seat-check` values, so a seat the
    // spend run called "tied by `--seat-check`" was untied again at the
    // import and signer-registration steps; `export`'s spend line kept them.
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let plate = fx.plate(1);
    let v1 = value(&fx, 1);
    let o = mr(&hand(
        "member",
        &fx,
        &[
            "--seeds",
            &seeds,
            "--keys",
            &plate,
            "--seat-check",
            &v1,
            "--for-spend",
        ],
    ));
    code(&o, 0);
    let t = text(&o);
    assert!(
        t.contains("tied by `--seat-check`"),
        "the run itself ties the seat: {t}"
    );
    let cmds: Vec<&str> = t
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| c.starts_with("mr member "))
        .collect();
    assert!(cmds.len() >= 2, "the recipe's mr member commands: {t}");
    for c in &cmds {
        assert!(
            c.contains(&format!("--seat-check {v1}")),
            "a recipe command without the run's value: {c}\n{t}"
        );
    }
}

// ---- R8-20: a same-letter wrong seed beside a good plate -------------------

#[test]
fn jf8_d_r8_20_wrong_seed_beside_a_good_plate_leads_with_the_fingerprint() {
    // R8-20 (J1 N-1): with the plate given, "seed 1 and plate 2 give different
    // keys: a wrong plate, a wrong seed or a wrong passphrase" (generic); the
    // run knows the seed's fingerprint differs from the card's.
    let fx = Fx::new(OH);
    let wrong = m11_common::other(1, "jf8d-wrong-family");
    let seeds = seeds_arg(&[&fx.owners[0], &wrong]);
    let plates = [fx.plate(0), fx.plate(1)];
    let o = mr(&verify(
        &fx,
        &["--seeds", &seeds, "--keys", &plates[0], &plates[1]],
    ));
    code(&o, 1);
    let t = text(&o);
    let fp = wrong.seed().expect("seed").master_fingerprint();
    let card_fp = fx.owners[1].seed().expect("seed").master_fingerprint();
    assert!(
        t.contains(&format!(
            "seed 2 has fingerprint {fp}, not the card's {card_fp} for seat @1"
        )),
        "{t}"
    );
    // The spec's generic text stays.
    assert!(
        t.contains("give different keys: a wrong plate, a wrong seed or a wrong passphrase"),
        "{t}"
    );
}

// ---- R8-21: a seat a seed confirms, with a plate there too ------------------

#[test]
fn jf8_d_r8_21_seed_and_plate_on_a_seat_read_confirmed_by_the_seed() {
    // R8-21 (J3 F5): since R7-1 a plate never confirms; the seed does. The
    // seat read "confirmed by plate 2".
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0, 1]);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = mr(&verify(&fx, &["--seeds", &seeds, "--keys", &p0, &p1]));
    code(&o, 0);
    let t = text(&o);
    assert!(
        t.contains("seat @1: confirmed by seed 2 (plate 2 agrees)"),
        "{t}"
    );
    assert!(!t.contains("confirmed by plate"), "{t}");
}

// ---- R8-22: an exact duplicate plate on a keyed card ------------------------

#[test]
fn jf8_d_r8_22_duplicate_plate_is_refused_on_a_keyed_card_too() {
    // R8-22 (J8 N4): the same key given twice is refused on the cards that
    // do not key the seat ("plate 1 and plate 2 carry the same key"), and
    // was accepted on a fully keyed card.
    let fx = Fx::new(MULTI).fully_keyed();
    let p2 = fx.plate(2);
    let o = mr(&verify(&fx, &["--keys", &p2, &p2]));
    code(&o, 2);
    assert!(
        text(&o).contains("plate 1 and plate 2 carry the same key"),
        "{}",
        text(&o)
    );
    // The unkeyed card's refusal is the same text.
    let fx = Fx::new(MULTI);
    let p2 = fx.plate(2);
    let o = mr(&verify(&fx, &["--keys", &p2, &p2]));
    code(&o, 2);
    assert!(
        text(&o).contains("plate 1 and plate 2 carry the same key"),
        "{}",
        text(&o)
    );
}

// ---- R8-26: the re-mint sheet's typed-numbering clause -----------------------

/// The out-of-order template (typed @1 = stored @0 ...).
const OUT_OF_ORDER: &str = "wsh(or_d(multi(2,@1,@2,@0),or_i(and_v(v:pkh(@4),older(52560)),and_v(v:pkh(@3),after(1300000)))))";

#[test]
fn jf8_d_r8_26_remint_clause_names_seat_key_records_by_typed_number() {
    // R8-26 (J2 N3): the clause names only mk1 plates for the typed
    // numbering, so a seat-key record bound by its line's leading (stored)
    // number is refused; and the sheet gives no 00000000 for a
    // no-fingerprints line.
    // The 00000000 half is built (spec PR 63 (3), JF8 Part B: the sheet's
    // records carry it); the typed clause is this row's.
    let c = c13::Cr::new(OUT_OF_ORDER).with(&["--delta-blocks", "65536"]);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(
        t.contains("give each mk1 plate or seat-key record `@j=` by its seat's typed number, the `(typed @j)` of its kit line, not the number the line leads with (a line without `(typed @j)` has the same number in both)"),
        "{t}"
    );
    assert!(!t.contains("give each mk1 plate `@j=`"), "{t}");
    // The advice followed: each record bound by its typed number (what the
    // run's default does) mints the card again; bound by the stored number
    // the line leads with, it is refused.
    let again = c.run();
    code(&again, 0);
    assert_eq!(c13::card_strings(&again), c13::card_strings(&o));
    let t2s = c.typed_to_stored();
    let mut a = c.args();
    let at = a.iter().position(|x| x == "--keys").expect("keys");
    for (k, (j, i)) in t2s.iter().enumerate() {
        a[at + 1 + usize::from(*j as u8)] = format!("@{i}={}", c.record(*j));
        let _ = k;
    }
    let o = mr(&a);
    assert_ne!(o.status.code(), Some(0), "{}", text(&o));
}

// ---- R8-27: placeholders pasted unchanged ------------------------------------

#[test]
fn jf8_d_r8_27_seat_lines_and_keys_file_placeholders_are_named() {
    // R8-27 (J3 F4): `THEIR_KIT_SEAT_LINES` and `KEYS_FILE`, printed by `mr`
    // and pasted unchanged, were refused as a file that does not exist.
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let o = mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        &seeds,
        "--seat-lines",
        "THEIR_KIT_SEAT_LINES",
    ]);
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text: put the name of a file holding your kit's \"seat key:\" lines there"),
        "{}",
        text(&o)
    );
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &seeds, "--keys-file", "KEYS_FILE"],
    ));
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text: put the name of a file holding the mk1 plates or records there"),
        "{}",
        text(&o)
    );
    // The advice followed: a file named in its place reads.
    let file = scratch("jf8d_r8_27.keys", &format!("{}\n", fx.plate(1)));
    let o = mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file]));
    code(&o, 0);
    // A real file name that does not exist keeps the old refusal.
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &seeds, "--keys-file", "no_such_keys_file.txt"],
    ));
    code(&o, 32);
    assert!(text(&o).contains("cannot read the file"), "{}", text(&o));
}

// ---- R8-23: the policy map's run on a -tr card --------------------------------

/// The -tr owner-heir template.
const LIANA: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";

#[test]
fn jf8_d_r8_23_for_spend_names_its_own_policy_map_run() {
    // R8-23 (J1 N-3): in a `--for-spend` run the single-key line pointed to
    // "`mr member --as policy` prints the map", a run that at a spend-time
    // tip refuses the deadline; `member --for-spend ... --as policy` prints
    // it.
    let fx = Fx::new(LIANA);
    let seeds = seeds_of(&fx, &[0, 1]);
    let o = mr(&hand("member", &fx, &["--seeds", &seeds, "--for-spend"]));
    code(&o, 0);
    let t = text(&o);
    assert!(t.contains("key @0 alone spends now"), "{t}");
    assert!(
        t.contains("this run with `--as policy` prints the map of policy keys"),
        "{t}"
    );
    assert!(!t.contains("`mr member --as policy` prints the map"), "{t}");
    // The pointer followed: this run with `--as policy` prints the map.
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &seeds, "--for-spend", "--as", "policy"],
    ));
    code(&o, 0);
    assert!(text(&o).contains("policy key @"), "{}", text(&o));
    // The hand-out run keeps the old pointer: there `--as policy` is the
    // hand-out's own run.
    let o = mr(&hand("member", &fx, &["--seeds", &seeds]));
    code(&o, 0);
    assert!(
        text(&o).contains("`mr member --as policy` prints the map of policy keys"),
        "{}",
        text(&o)
    );
}

// ---- R8-24: a spend from an open slot ------------------------------------------

#[test]
fn jf8_d_r8_24_for_spend_on_an_open_slot_says_to_add_open_slot() {
    // R8-24 (J4 N4): the heir's spend line, run for a member found on an
    // open slot, was refused with a hand-out reason ("in an open member some
    // key can spend sooner than the template allows"); nothing said that
    // `--open-slot` is the consent for a spend too.
    let fx = Fx::new(OH).rows(&["keep open"]);
    let seeds = seeds_of(&fx, &[0, 1]);
    let mut a = args("member", &fx.strings(), &HAND);
    let slot = a.iter().position(|x| x == "--slot").expect("slot");
    a[slot + 1] = "1".to_owned();
    a.extend(["--seeds".to_owned(), seeds, "--for-spend".to_owned()]);
    let o = mr(&a);
    code(&o, 8);
    let t = text(&o);
    assert!(
        t.contains("to spend this member's funds, add `--open-slot` (its consent covers a spend)"),
        "{t}"
    );
    // The advice runs: with the flag the spend run goes through.
    a.push("--open-slot".to_owned());
    code(&mr(&a), 0);
    // A hand-out run keeps the reason without the spend line.
    let mut h = args("member", &fx.strings(), &HAND);
    h[slot + 1] = "1".to_owned();
    h.extend(["--seeds".to_owned(), seeds_of(&fx, &[0, 1])]);
    let o = mr(&h);
    code(&o, 8);
    assert!(
        !text(&o).contains("to spend this member's funds"),
        "{}",
        text(&o)
    );
}

// ---- R8-25: the pre-release note names the seat and the path --------------------

#[test]
fn jf8_d_r8_25_export_pre_release_record_names_the_seat_and_path() {
    // R8-25 (J4 N3): `export`'s pre-release (499') note pointed to "(§3)", a
    // section a kit holder does not have; `member` and `address` name the
    // seat and path.
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let p: bitcoin::bip32::DerivationPath = "m/499'/1'/1'".parse().expect("path");
    let seed = fx.owners[1].seed().expect("seed");
    let rec = format!(
        "[{}/499'/1'/1']{}",
        seed.master_fingerprint(),
        seed.xpub_at(&p, fx.network).expect("xpub")
    );
    let o = export_with(&fx, &["--seeds", &seeds, "--keys", &rec]);
    code(&o, 2);
    let t = text(&o);
    let n = mr_codec::layout::PURPOSE_NUMBER;
    assert!(
        t.contains(&format!(
            "its path m/499'/1'/1' is a pre-release build's (purpose 499'), and this release's path for seat @1 is m/{n}'/1'/1': export seat @1's key again at that path and mint its plate from that"
        )),
        "{t}"
    );
    assert!(!t.contains("(§3)"), "{t}");
}

/// `mr export <card> --network testnet --height H --time T <rest>`.
fn export_with(fx: &Fx, rest: &[&str]) -> Output {
    let mut r: Vec<String> = vec!["--network".into(), "testnet".into()];
    r.extend(tip_args());
    r.extend(rest.iter().map(|s| (*s).to_owned()));
    let v: Vec<&str> = r.iter().map(String::as_str).collect();
    mr(&args("export", &fx.strings(), &v))
}

// ---- R8-8: the record refusal in `export` and `member --for-spend` -----------------

#[test]
fn jf8_d_r8_8_record_refusal_names_every_verb_and_the_compare_clause() {
    // R8-8 (J8 N2, J4 N2): the refusal said a record is a key "only in
    // `create`, `upgrade` and `verify`" (`member` and `address` take it to
    // confirm a seed), and its `mk encode` offer had no compare clause.
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let rec = fx.record(1);
    let o = export_with(&fx, &["--seeds", &seeds, "--keys", &rec]);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("a `[fingerprint/path]xpub` record is a key only in `create`, `upgrade` and `verify`, and confirms a seed in `member` and `address`"),
        "{t}"
    );
    assert!(
        t.contains("once its seat check matches the seat holder's"),
        "{t}"
    );
    assert!(t.contains("mk encode --xpub"), "{t}");
}

#[test]
fn jf8_d_r8_8_record_offer_on_a_no_fingerprints_card_mints_privacy_preserving() {
    // R8-8 (J8 N2): the offer stamped the record's fingerprint on a
    // `--no-fingerprints` card's plate, whose plates carry none.
    let fx = Fx::new(OH).no_fingerprints();
    let seeds = seeds_of(&fx, &[0]);
    let rec = fx.record(1);
    let o = export_with(&fx, &["--seeds", &seeds, "--keys", &rec]);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("--privacy-preserving"), "{t}");
    assert!(!t.contains("--origin-fingerprint"), "{t}");
    // A card with fingerprints keeps the fingerprint.
    let fx = Fx::new(OH);
    let o = export_with(
        &fx,
        &["--seeds", &seeds_of(&fx, &[0]), "--keys", &fx.record(1)],
    );
    assert!(text(&o).contains("--origin-fingerprint"), "{}", text(&o));
}

#[test]
fn jf8_d_r8_8_record_of_a_given_seeds_own_key_says_to_drop_it() {
    // R8-8 (J8 N2): a device record that equals the given seed's key was
    // refused with an offer to mint a plate of it, though the seed already
    // fills the seat.
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0, 1]);
    let rec = fx.record(1);
    let o = export_with(&fx, &["--seeds", &seeds, "--keys", &rec]);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("record 1 is seat @1's key, which seed 2 already fills: drop record 1"),
        "{t}"
    );
    assert!(!t.contains("mk encode"), "{t}");
    // The advice runs: without the record the run goes through.
    let o = export_with(&fx, &["--seeds", &seeds]);
    code(&o, 0);
}

// ---- R8-9: `verify --seat-lines` with a wrong letter ---------------------------------

#[test]
fn jf8_d_r8_9_seat_lines_wrong_letter_names_the_seed_with_its_fingerprint() {
    // R8-9 (J3 F3): a kit's seat-key line whose letter is wrong (the card's
    // seat map gave the seat another letter than the seed's) was answered
    // "give this kit's own seed for this letter", a loop: the seed given is
    // the kit's own. Card `verify` names the wrong letter.
    let c = c13::Cr::new(MULTI).roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"]);
    let o = c.run();
    code(&o, 0);
    let ls = lines_of(&o, "bob");
    let line = ls
        .iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("line");
    assert!(line.contains("letter C"), "{line}");
    let wrong = line.replace("letter C", "letter D");
    let seeds = seeds_arg(&[&mr_codec::corpus_m10a::SeedSpec::tag(2, c13::TAG)]);
    let v = mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        &seeds,
        "--seat-lines",
        &wrong,
    ]);
    code(&v, 1);
    let t = text(&v);
    assert!(t.contains(&wrong_letter_text('D')), "{t}");
    assert!(
        !t.contains("give this kit's own seed for this letter"),
        "{t}"
    );
    // The advice is followed, both ways (a mis-copied line, a card minted
    // with a wrong letter), in `jf8_d_r1_m1_...` (review JF8-D r1 M-1: this
    // fixture is a mis-copied line, which no re-mint changes).
    // A letter no given seed has, and no seed with the line's fingerprint,
    // keeps the old text.
    let other_seed = seeds_arg(&[&m11_common::other(2, "jf8d-unrelated")]);
    let v = mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        &other_seed,
        "--seat-lines",
        &wrong,
    ]);
    code(&v, 2);
    assert!(
        text(&v).contains("give this kit's own seed for this letter"),
        "{}",
        text(&v)
    );
}

/// The notes of kit `name` in a `create` print (the indented lines).
fn lines_of(o: &Output, name: &str) -> Vec<String> {
    let ls: Vec<String> = out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  "))
        .map(|l| l.trim().to_owned())
        .collect()
}

// ---- R8-10: the hot parent given, its child not the card's ---------------------------

/// The hot device's name, `create`'s question.
const DEVICE: &str = "Alice's phone\n";

/// The answers of `--passphrase 1=-` (twice), the parent's passphrase
/// question (twice) and the device's name.
const PP_PROMPTED: &str = "jf8d-pw\njf8d-pw\njf8d-pw\njf8d-pw\nAlice's phone\n";

/// The owner-heir hot card's builder: hot seat @0 (child A/24), seat @1
/// the heir's (letter B) at round 1.
fn oh_hot() -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    c
}

/// Child 24/`i` of `parent`.
fn child_of(parent: &mr_codec::seeds::Seed, i: u32) -> mr_codec::seeds::Seed {
    parent
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .expect("child")
}

#[test]
fn jf8_d_r8_10_parent_given_with_another_child_is_named_not_missing() {
    // R8-10 (J8 N3): a hot card whose child is not the one the creator's
    // parent seed derives (a passphrase on the parent, another child index,
    // a card minted from another child's record): the parent seed was
    // given, and was refused as "no seed and no plate given".
    let c = oh_hot().seeds_of(&[0, 1]).with(&["--first-hot-child", "A"]);
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    let real = c.owners[0].seed().expect("seed");
    let want = child_of(&real, 0);
    // Another seed of letter A whose child 24/0 has the card's letter: the
    // card's own hot seat letter, so the seat's seeding reads it as a
    // candidate parent.
    let (wrong_spec, wrong_child) = (0..400)
        .map(|n| m11_common::other(0, &format!("jf8d-parent-{n}")))
        .map(|s| {
            let k = child_of(&s.seed().expect("seed"), 0);
            (s, k)
        })
        .find(|(_, k)| {
            k.letter() == want.letter() && k.master_fingerprint() != want.master_fingerprint()
        })
        .expect("a wrong parent with the card's child letter");
    let seeds = seeds_arg(&[&wrong_spec, &c.owners[1]]);
    let mut a = args(
        "member",
        &card,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
        ],
    );
    a.extend(tip_args());
    a.extend(["--seeds".to_owned(), seeds]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains(&format!(
            "seed 1 (letter A) was given, but its child 24/0 has fingerprint {}, not the card's {}",
            wrong_child.master_fingerprint(),
            want.master_fingerprint()
        )),
        "{t}"
    );
    assert!(
        t.contains("a passphrase on seed 1, another child index, or a card minted from another child's record"),
        "{t}"
    );
    assert!(!t.contains("no seed and no plate given"), "{t}");
    // The advice followed: the hot child's own words, `--seeds`, fill the
    // seat (the child of the creator's seed A, no passphrase).
    let words = want.words_text().to_string();
    let seeds = format!("{words},{}", seeds_arg(&[&c.owners[1]]));
    let mut f = a.clone();
    let i = f.iter().position(|x| x == "--seeds").expect("seeds");
    f[i + 1] = seeds;
    let o = mr(&f);
    code(&o, 0);
    // No parent given: the old refusal.
    let seeds = seeds_arg(&[&c.owners[1]]);
    let mut b = a.clone();
    let i = b.iter().position(|x| x == "--seeds").expect("seeds");
    b[i + 1] = seeds;
    let o = mr(&b);
    code(&o, 2);
    assert!(
        text(&o).contains("no seed and no plate given"),
        "{}",
        text(&o)
    );
}

// ---- R8-16: `--hot-on` refusals before the passphrase prompt --------------------------

#[test]
fn jf8_d_r8_16_hot_on_a_card_with_no_hot_seat_is_refused_before_the_prompt() {
    // R8-16 (J6 M3): `--hot-on` naming a cold card (no hot seat) was refused
    // only after the parent's passphrase prompt, and without other history
    // the history refusal came first and steered to `--first-hot-child`.
    let cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    let o = cold.run();
    code(&o, 0);
    let cold_strings = c13::card_strings(&o);
    let cold_id = card_set_id(&cold_strings);
    let mut c = oh_hot()
        .seeds_of(&[0, 1])
        .with(&["--passphrase", "1=-", "--hot-on", &cold_id]);
    c.sibling = vec!["--sibling".into(), cold_strings.join(" ")];
    let o = c.run_in(PP_PROMPTED);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains(&format!("set {cold_id} has no hot seat")), "{t}");
    assert!(!t.contains("type it again"), "asked before refusing: {t}");
    assert!(!t.contains("--first-hot-child"), "{t}");
}

#[test]
fn jf8_d_r8_16_hot_on_a_compromised_card_is_refused_before_the_prompt() {
    // R8-16 (J6 M3): a card also given as `--compromised` is a fact about
    // the given cards alone.
    let hot1 = oh_hot().seeds_of(&[0, 1]).with(&["--first-hot-child", "A"]);
    let o = hot1.run_in(DEVICE);
    code(&o, 0);
    let hot_strings = c13::card_strings(&o);
    let id = card_set_id(&hot_strings);
    let mut c = oh_hot().seeds_of(&[0, 1]).with(&[
        "--passphrase",
        "1=-",
        "--hot-on",
        &id,
        "--compromised",
        &id,
    ]);
    c.sibling = vec!["--sibling".into(), hot_strings.join(" ")];
    let o = c.run_in(PP_PROMPTED);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains(&format!("set {id} is compromised")), "{t}");
    assert!(!t.contains("type it again"), "asked before refusing: {t}");
}

// ---- R8-17: `--keys-file` with display groups of 1 or 2 per line ---------------------------

/// The lines of `plate`'s strings, each cut into groups of `g` characters,
/// one group per line.
fn group_lines(plate: &str, g: usize) -> String {
    let mut s = String::new();
    for string in plate.split_whitespace() {
        let cs: Vec<char> = string.chars().collect();
        for ch in cs.chunks(g) {
            s.push_str(&ch.iter().collect::<String>());
            s.push('\n');
        }
    }
    s
}

#[test]
fn jf8_d_r8_17_keys_file_reads_groups_of_one_and_two_per_line() {
    // R8-17 (J7 F2): a keys file with one display group of 1 or 2 characters
    // per line was refused at line 1 as "seed words (1 word)", though the
    // same groups read as `--keys` values.
    let fx = Fx::new(MULTI);
    let seeds = seeds_of(&fx, &[0]);
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    for g in [1usize, 2, 3] {
        let file = scratch(
            &format!("jf8d_r8_17_g{g}.keys"),
            &format!("{}{}", group_lines(&p1, g), group_lines(&p2, g)),
        );
        let o = mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file]));
        let t = text(&o);
        assert!(!t.contains("looks like seed words"), "groups of {g}: {t}");
        code(&o, 0);
        // The same plates as quoted values read the same.
        let q = mr(&verify(&fx, &["--seeds", &seeds, "--keys", &p1, &p2]));
        assert_eq!(
            out(&o),
            out(&q),
            "groups of {g}: the file reads as the values do"
        );
    }
}

#[test]
fn jf8_d_r8_17_keys_file_groups_with_one_substitution_read_as_values_do() {
    // R8-17: damaged, the file and the values give the same refusal or pass.
    let fx = Fx::new(MULTI);
    let seeds = seeds_of(&fx, &[0]);
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    // Substitute one data character of plate 1's first string.
    let damaged = {
        let mut cs: Vec<char> = p1.chars().collect();
        let at = 20;
        cs[at] = if cs[at] == 'q' { 'p' } else { 'q' };
        cs.into_iter().collect::<String>()
    };
    for g in [1usize, 2] {
        let file = scratch(
            &format!("jf8d_r8_17_dmg_g{g}.keys"),
            &format!("{}{}", group_lines(&damaged, g), group_lines(&p2, g)),
        );
        let f = mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file]));
        let v = mr(&verify(&fx, &["--seeds", &seeds, "--keys", &damaged, &p2]));
        assert!(
            !text(&f).contains("looks like seed words"),
            "groups of {g}: {}",
            text(&f)
        );
        assert_eq!(
            f.status.code(),
            v.status.code(),
            "groups of {g}: file {}\nvalues {}",
            text(&f),
            text(&v)
        );
    }
}

// ---- R8-18: a repeatable one-value flag given several values ----------------------------------

#[test]
fn jf8_d_r8_18_seat_check_given_several_values_names_the_flag() {
    // R8-18 (J7 F3): `--seat-check A B C` read B and C as card strings
    // ("string 2 ... does not start with the prefix mr1"; "epoch and slot are
    // named flags"). The kit notes print three values for a co-signer.
    let fx = Fx::new(MULTI);
    let seeds = seeds_of(&fx, &[0]);
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    let (v1, v2) = (value(&fx, 1), value(&fx, 2));
    for o in [
        mr(&verify(
            &fx,
            &[
                "--seeds",
                &seeds,
                "--keys",
                &p1,
                &p2,
                "--seat-check",
                &v1,
                &v2,
            ],
        )),
        mr(&hand(
            "address",
            &fx,
            &[
                "--seeds",
                &seeds,
                "--keys",
                &p1,
                &p2,
                "--seat-check",
                &v1,
                &v2,
            ],
        )),
        mr(&hand(
            "member",
            &fx,
            &[
                "--seeds",
                &seeds,
                "--keys",
                &p1,
                &p2,
                "--seat-check",
                &v1,
                &v2,
            ],
        )),
    ] {
        let t = text(&o);
        assert!(
            t.contains("a card argument is a `--seat-check` value, not a card string: `--seat-check` takes one value; write the flag before each (`--seat-check VALUE_1 --seat-check VALUE_2`)"),
            "{t}"
        );
        assert!(!t.contains("does not start with the prefix"), "{t}");
        assert!(!t.contains("epoch and slot are named flags"), "{t}");
    }
    // The advice runs: the flag before each value.
    let o = mr(&verify(
        &fx,
        &[
            "--seeds",
            &seeds,
            "--keys",
            &p1,
            &p2,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 0);
}

#[test]
fn jf8_d_r8_18_bundle_account_given_several_values_names_the_flag() {
    // R8-18 (J6 N3): `--bundle-account A B` gave "unexpected argument at
    // position 28".
    let c = c13::Cr::new(OH).with(&["--bundle-account", "A:84:0", "B:84:0"]);
    let o = c.run();
    code(&o, 64);
    let t = text(&o);
    assert!(
        t.contains("`--bundle-account` takes one value: repeat the flag for each (`--bundle-account VALUE_1 --bundle-account VALUE_2`)"),
        "{t}"
    );
}

// ---- R8-29: a chunk's typed length --------------------------------------------------------------

#[test]
fn jf8_d_r8_29_chunk_length_refusal_names_the_chunk_and_the_list_entry() {
    // R8-29 (J7 N2): a chunk's typed length could match the wrong entry of
    // the kit's card-length list ("1 of 65 and 1 of 64"): string 0 with a
    // character left out is "64 characters", which a user compares with
    // the list's last entry.
    let fx = Fx::new(MULTI).fully_keyed();
    let strings = fx.strings();
    assert!(strings.len() > 1, "a chunked card");
    let mut cut = strings.clone();
    let at = cut[0].len() - 5;
    cut[0].remove(at);
    let o = mr(&args("verify", &cut, &["--network", "testnet"]));
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("string 0 is the first string given, and `mr` takes a card's strings in any order: compare its length with its own chunk's entry in the kit's `card length` line (the chunks in the card's order, `2 of 64` being two chunks of 64), where the kit gives one; it is chunk 0 when the strings are typed in the card's order"),
        "{t}"
    );
    // A one-string card has no such clause.
    let fx = Fx::new(OH);
    let one = fx.strings();
    assert_eq!(one.len(), 1);
    let mut cut = one.clone();
    let at = cut[0].len() - 5;
    cut[0].remove(at);
    let o = mr(&args("verify", &cut, &["--network", "testnet"]));
    code(&o, 2);
    assert!(!text(&o).contains("chunk 0's length"), "{}", text(&o));
}

// ---- review r1 (`whole-diff-mr-JF8-D-r1.md`) ------------------------------------------------------

/// The hot child's `--hot-key` records: its four accounts and the seat
/// `path`.
fn hot_keys(child: &mr_codec::seeds::Seed, path: &str) -> Vec<String> {
    let coin = mr_codec::Network::Testnet.coin_type();
    [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([path.to_owned()])
        .map(|p| c13::record_of(child, &p, mr_codec::Network::Testnet))
        .collect()
}

/// J8 N3's HOTR_wrong: the owner-heir hot card minted from its public
/// record, `--hot-record A/24/0=<child 24/0's word 1>` with child 24/1's
/// `--hot-key` records. Returns the builder, `create`'s output, the card
/// and the record's `--hot-key` values.
fn hotr_wrong() -> (c13::Cr, Output, Vec<String>, Vec<String>) {
    let mut c = oh_hot();
    let parent = c.owners[0].seed().expect("seed");
    let (c0, c1) = (child_of(&parent, 0), child_of(&parent, 1));
    c.seat_map_off = false;
    c.letter_over.insert(0, (b'A' + c0.letter()) as char);
    let w1 = c0
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let keys = hot_keys(&c1, &c.path(0));
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/0={w1}"),
        "--hot-key".into(),
    ];
    a.extend(keys.iter().cloned());
    a.extend([
        "--hot-parent-passphrase".to_owned(),
        "no".to_owned(),
        "--hot-parent-fp".to_owned(),
        parent.master_fingerprint().to_string(),
    ]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let c = c.seeds_of(&[1]).with(&refs);
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    (c, o, card, keys)
}

/// The given hot child's parentage check of `create`'s closing checklist
/// (spec §7 *closing checklist*), its backquoted command as words, each
/// double-quoted value one word.
fn parentage_step(o: &Output) -> Vec<String> {
    let t = text(o);
    let line = t
        .lines()
        .find(|l| l.contains("'s parentage with seed "))
        .unwrap_or_else(|| panic!("no parentage step:\n{t}"));
    let line = crate::seeds_stdin::old_form(line);
    let cmd = line.split('`').nth(1).expect("the command");
    let mut words = Vec::new();
    let (mut w, mut quoted) = (String::new(), false);
    for ch in cmd.chars() {
        match ch {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !w.is_empty() {
                    words.push(std::mem::take(&mut w));
                }
            }
            _ => w.push(ch),
        }
    }
    if !w.is_empty() {
        words.push(w);
    }
    words
}

#[test]
fn jf8_d_r1_i2_hot_parent_lead_sends_a_record_card_to_the_parentage_check() {
    // Review r1 I-2 (R8-10's third cause, J8 N3's HOTR_wrong): the lead's
    // only way out was "give the hot child's own words", which a card
    // minted from another child's record refuses too, pointing to a hot
    // seat mk1 plate: a loop. FIXLIST R8-10: "for the last, send the user to
    // the checklist comparison".
    let (c, created, card, _) = hotr_wrong();
    let mut a = args(
        "member",
        &card,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
        ],
    );
    a.extend(tip_args());
    a.extend([
        "--seeds".to_owned(),
        seeds_arg(&[&c.owners[0], &c.owners[1]]),
    ]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("which the given parent does not derive: give the hot child's own words with `--seeds`; for a card minted from the hot child's public record, or when the child's words are refused too, run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again"),
        "{t}"
    );
    assert!(!t.contains("no kit holds an mk1 plate for it"), "{t}");
    // The advice followed literally: the checklist's command, its
    // placeholders filled for the creator (MR1_CARD this card,
    // SEEDS_YOU_HOLD seed A, KEY_1 the plate or record of seat @1, the one
    // seat alice's kit holds a key for).
    let step = parentage_step(&created);
    assert_eq!(step[..2], ["mr", "verify"], "{step:?}");
    let mut v: Vec<String> = Vec::new();
    for w in &step[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            // `--seeds -` (errata E92): the placeholder is named after
            // the command, in its gloss.
            "-" if v.last().map(String::as_str) == Some("--seeds") => {
                v.push(seeds_arg(&[&c.owners[0]]));
            }
            "KEY_1" => v.push(c.record(1)),
            "KEY_2" => {}
            _ => v.push(w.clone()),
        }
    }
    let o = mr(&v);
    code(&o, 1);
    let t = text(&o);
    assert!(
        t.contains("hot child 24/0 of seed A does not match this card and its record"),
        "{t}"
    );
    assert!(t.contains("mint again and engrave again"), "{t}");
}

#[test]
fn jf8_d_r1_n3_hot_parent_causes_name_another_seed_of_the_letter() {
    // Review r1 N-3: the cause list left out a wrong parent, another seed
    // of letter A, which `verify`'s and `address`'s `SeedNotHotParent`
    // names.
    let (c, _, card, _) = hotr_wrong();
    let mut a = args(
        "member",
        &card,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
        ],
    );
    a.extend(tip_args());
    a.extend([
        "--seeds".to_owned(),
        seeds_arg(&[&c.owners[0], &c.owners[1]]),
    ]);
    let o = mr(&a);
    code(&o, 2);
    assert!(
        text(&o).contains(": another seed of letter A in seed 1's place, a passphrase on seed 1, another child index, or a card minted from another child's record"),
        "{}",
        text(&o)
    );
}

#[test]
fn jf8_d_r1_i1_mistyped_parent_passphrase_warns_the_hot_child() {
    // Review r1 I-1 (R8-15(a), J6 M2 repro (a)): seed-mode `create` with a
    // mistyped parent passphrase, which a given card's seat of the parent's
    // letter disproves by its fingerprint, minted the typo's child as the
    // hot seat (exit 0) with only the generic letter-collision line; the
    // R5-7 hot-child lead fired only with no passphrase.
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, "jf8d-true");
    let o = cold.run();
    code(&o, 0);
    let cold_strings = c13::card_strings(&o);
    let cold_id = card_set_id(&cold_strings);
    let true_fp = cold.owners[0].seed().expect("seed").master_fingerprint();
    let typo = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, "jf8d-typo");
    let typo_fp = typo.seed().expect("seed").master_fingerprint();
    let hot = |pass: &str| {
        let mut c =
            oh_hot()
                .seeds_of(&[0, 1])
                .with(&["--first-hot-child", "A", "--passphrase", "1=-"]);
        c.sibling = vec!["--sibling".into(), cold_strings.join(" ")];
        c.run_in(&format!("{pass}\n{pass}\n{pass}\nAlice's phone\n"))
    };
    let o = hot("jf8d-typo");
    code(&o, 0);
    let t = err(&o);
    let lead = format!(
        "warning: hot child 24/0 is derived from seed 1 with the passphrase given here (master fingerprint {typo_fp}), but set {cold_id}'s seat @0 has letter A with fingerprint {true_fp}: if that is seed 1, the passphrase given is wrong, and this child is another seed's: rerun with the right passphrase"
    );
    let at = t.find(&lead).unwrap_or_else(|| panic!("{t}"));
    // Beside the R5-7 lead: before the spec's line for that seed.
    let line = t
        .find("warning: seed 1 has letter A, as set ")
        .unwrap_or_else(|| panic!("{t}"));
    assert!(at < line, "{t}");
    assert!(!all(&o).contains("jf8d-typo"), "the passphrase is echoed");
    // The advice followed: the right passphrase, no warning.
    let o = hot("jf8d-true");
    code(&o, 0);
    let t = err(&o);
    assert!(!t.contains("the passphrase given is wrong"), "{t}");
    assert!(!t.contains("warning: seed 1 has letter A"), "{t}");
}

/// The letter `mr decode` gives seat `i` (its seat map line).
fn decoded_letter(o: &Output, i: u8) -> char {
    let t = text(o);
    let line = t
        .lines()
        .find(|l| l.starts_with("seat map"))
        .unwrap_or_else(|| panic!("{t}"));
    let at = format!("`@{i}`");
    for part in line.split(": ").last().expect("map").split(", ") {
        if let Some(l) = part.strip_suffix(&format!(" = {at}")) {
            return l.chars().next().expect("letter");
        }
        if let Some(l) = part.strip_prefix(&format!("{at} = ")) {
            return l.chars().next().expect("letter");
        }
    }
    panic!("no seat @{i}: {line}");
}

/// The `verify --seat-lines` text a wrong letter `wrong` on seat @2's
/// line gives, seed 1 being letter C.
fn wrong_letter_text(wrong: char) -> String {
    format!(
        "seat @2, letter {wrong}: no given seed has this letter; seed 1 (letter C) has the line's fingerprint and derives its xpub: the card, or this copy of its line, gives seat @2 the wrong letter {wrong}, and that seed's letter is C: `mr decode MR1_CARD` with this run's `--network` prints the card's seat map (MR1_CARD the card's strings; a sealed heir's card stays in its bag: ask the creator); if the card gives seat @2 letter {wrong}, the creator mints the card again with `--seat-map` giving that seat letter C (and that seat holder's `--role` with letter C), and replaces it in every kit before any deposit; if it gives C, this copy of the line is mistyped: give the line as the kit prints it"
    )
}

#[test]
fn jf8_d_r1_m1_seat_line_wrong_letter_says_card_or_copy_and_both_followed() {
    // Review r1 M-1: R8-9 asserted the card was wrong from a line alone; a
    // line whose letter was mis-copied (the card right) got "the creator
    // mints the card again", which re-mints the same card.
    let seed_c = mr_codec::corpus_m10a::SeedSpec::tag(2, c13::TAG);
    let seeds = seeds_arg(&[&seed_c]);
    let seat_lines = |line: &str| {
        mr(&[
            "verify",
            "--network",
            "testnet",
            "--seeds",
            &seeds,
            "--seat-lines",
            line,
        ])
    };
    // A mis-copied line: the card gives seat @2 letter C.
    let c = c13::Cr::new(MULTI).roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let line = lines_of(&o, "bob")
        .into_iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("line");
    let v = seat_lines(&line.replace("letter C", "letter D"));
    code(&v, 1);
    assert!(text(&v).contains(&wrong_letter_text('D')), "{}", text(&v));
    // Followed: `mr decode` gives C, so the copy is mistyped; the line as
    // the kit prints it passes.
    let d = mr(&args("decode", &card, &["--network", "testnet"]));
    code(&d, 0);
    assert_eq!(decoded_letter(&d, 2), 'C');
    code(&seat_lines(&line), 0);
    // A card that does give seat @2 a wrong letter (J3's shape: seed C
    // seated as D).
    let mut w = c13::Cr::new(MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:D", "carol=helper"])
        .with(&["--accept-typed-letter", "@2"]);
    w.letter_over.insert(2, 'D');
    let o = w.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let line = lines_of(&o, "bob")
        .into_iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("line");
    let v = seat_lines(&line);
    code(&v, 1);
    assert!(text(&v).contains(&wrong_letter_text('D')), "{}", text(&v));
    // Followed: `mr decode` gives D, so the creator mints again with
    // `--seat-map` and the holder's `--role` giving C; the new kit's line
    // passes.
    let d = mr(&args("decode", &card, &["--network", "testnet"]));
    code(&d, 0);
    assert_eq!(decoded_letter(&d, 2), 'D');
    let r = c13::Cr::new(MULTI).roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"]);
    let o = r.run();
    code(&o, 0);
    let line = lines_of(&o, "bob")
        .into_iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("line");
    code(&seat_lines(&line), 0);
}

#[test]
fn jf8_d_r1_m2_record_of_another_letters_seed_is_not_said_to_fill_a_seat() {
    // Review r1 M-2: `RecordSeedFills` named the first seat at the record's
    // path and any given seed deriving the record's key there, whatever its
    // letter: a letter-C seed's record at seat @1's path (letter B) read
    // "record 2 is seat @1's key, which seed 1 already fills".
    let fx = Fx::new(OH);
    let c_seed = m11_common::other(2, "jf8d-letter-c");
    let s = c_seed.seed().expect("seed");
    let path = fx.path(1);
    let rec = format!(
        "[{}/{}]{}",
        s.master_fingerprint(),
        path.to_string().trim_start_matches("m/"),
        s.xpub_at(&path, fx.network).expect("xpub")
    );
    let seeds = seeds_arg(&[&c_seed]);
    let o = export_with(&fx, &["--seeds", &seeds, "--keys", &fx.plate(0), &rec]);
    code(&o, 2);
    let t = text(&o);
    assert!(!t.contains("already fills"), "{t}");
    assert!(t.contains("record 2"), "{t}");
    // The seed of the seat's letter keeps "drop record k".
    let o = export_with(
        &fx,
        &["--seeds", &seeds_of(&fx, &[0, 1]), "--keys", &fx.record(1)],
    );
    code(&o, 2);
    assert!(
        text(&o).contains("record 1 is seat @1's key, which seed 2 already fills: drop record 1"),
        "{}",
        text(&o)
    );
}

#[test]
fn jf8_d_r1_m3_chunk_clause_holds_for_strings_in_any_order() {
    // Review r1 M-3: `mr` takes a card's strings in any order, so "string
    // i ... compare it with chunk i's length" named the wrong entry for
    // strings typed out of order.
    let fx = Fx::new(MULTI).fully_keyed();
    let mut s = fx.strings();
    assert!(s.len() > 1, "a chunked card");
    s.swap(0, 1);
    let at = s[0].len() - 5;
    s[0].remove(at);
    let o = mr(&args("verify", &s, &["--network", "testnet"]));
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("string 0 is the first string given, and `mr` takes a card's strings in any order: compare its length with its own chunk's entry in the kit's `card length` line (the chunks in the card's order, `2 of 64` being two chunks of 64), where the kit gives one; it is chunk 0 when the strings are typed in the card's order"),
        "{t}"
    );
    assert!(!t.contains("compare it with chunk 0's length"), "{t}");
}

#[test]
fn jf8_d_r1_m4_a_real_file_with_a_placeholder_like_name_is_read() {
    // Review r1 M-4: `--keys-file BOB_PLATES` and `--seat-lines MY_LINES`,
    // real files in the working directory, were refused as `mr`'s
    // placeholders.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let file = scratch("JF8D_BOB_PLATES", &format!("{}\n", fx.plate(1)));
    assert!(std::path::Path::new(&file).exists());
    let run = |a: &[String]| crate::seeds_stdin::run_in_dir(a, "", dir);
    let o = run(&verify(
        &fx,
        &["--seeds", &seeds, "--keys-file", "JF8D_BOB_PLATES"],
    ));
    assert!(!text(&o).contains("placeholder"), "{}", text(&o));
    code(&o, 0);
    let c = c13::Cr::new(MULTI).roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"]);
    let o = c.run();
    code(&o, 0);
    let line = lines_of(&o, "bob")
        .into_iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("line");
    scratch("JF8D_MY_LINES", &format!("{line}\n"));
    let seed_c = seeds_arg(&[&mr_codec::corpus_m10a::SeedSpec::tag(2, c13::TAG)]);
    let a: Vec<String> = [
        "verify",
        "--network",
        "testnet",
        "--seeds",
        &seed_c,
        "--seat-lines",
        "JF8D_MY_LINES",
    ]
    .map(str::to_owned)
    .to_vec();
    let o = run(&a);
    assert!(!text(&o).contains("placeholder"), "{}", text(&o));
    code(&o, 0);
}

#[test]
fn jf8_d_r1_m5_seed_plate_refusal_keeps_the_pinned_text_whole() {
    // Review r1 M-5: R8-20's parenthesis broke the refusal spec §5c pins
    // verbatim; it follows the pinned text now.
    let fx = Fx::new(OH);
    let wrong = m11_common::other(1, "jf8d-wrong-family");
    let seeds = seeds_arg(&[&fx.owners[0], &wrong]);
    let o = mr(&verify(
        &fx,
        &["--seeds", &seeds, "--keys", &fx.plate(0), &fx.plate(1)],
    ));
    code(&o, 1);
    let t = text(&o);
    let fp = wrong.seed().expect("seed").master_fingerprint();
    assert!(
        t.contains(&format!(
            "seat 1: seed 2 and plate 2 give different keys: a wrong plate, a wrong seed or a wrong passphrase; drop one or fix it (seed 2 has fingerprint {fp}, not the card's "
        )),
        "{t}"
    );
}

#[test]
fn jf8_d_r1_n1_keys_file_stray_group_and_short_plate_read_as_values_do() {
    // Review r1 N-1: a file line read as a stray group was told "give the
    // whole plate, in quotes" (a file has no quotes); a file whose plate
    // lacks its second string read "its strings belong to 2 plates", where
    // the values say which string is given alone.
    let fx = Fx::new(MULTI);
    let seeds = seeds_of(&fx, &[0]);
    let file = scratch("jf8d_r1_n1_stray.keys", "dave\n");
    let o = mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file]));
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("if it is a stray group of an mk1 plate, give the whole plate, its groups joined on one line"),
        "{t}"
    );
    assert!(!t.contains("in quotes"), "{t}");
    // Followed: the whole plates, each joined on one line.
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    let joined = |p: &str| p.split_whitespace().collect::<Vec<_>>().join(" ");
    let file = scratch(
        "jf8d_r1_n1_joined.keys",
        &format!("{}\n{}\n", joined(&p1), joined(&p2)),
    );
    code(
        &mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file])),
        0,
    );
    // Plate 1's first string alone, then plate 2, two characters a line.
    let first: String = p1.split_whitespace().next().expect("string").to_owned();
    assert!(p1.split_whitespace().count() > 1, "a 2-string plate: {p1}");
    let file = scratch(
        "jf8d_r1_n1_short.keys",
        &format!("{}{}", group_lines(&first, 2), group_lines(&p2, 2)),
    );
    let f = mr(&verify(&fx, &["--seeds", &seeds, "--keys-file", &file]));
    let v = mr(&verify(&fx, &["--seeds", &seeds, "--keys", &first, &p2]));
    code(&f, 2);
    code(&v, 2);
    let want = "string 1 of a 2-string mk1 plate, given without the plate's other strings";
    assert!(text(&v).contains(want), "{}", text(&v));
    assert!(text(&f).contains(want), "{}", text(&f));
    assert!(!text(&f).contains("belong to 2 plates"), "{}", text(&f));
}

// ---- review r2 (`whole-diff-mr-JF8-D-r2.md`) ------------------------------------------------------

/// The parentage check's own text, as every hot-parent refusal says it
/// (`hot_parent_check`): the records the user holds, not the mint's.
/// Re-pinned by JF8 Part E (spec PR 69 (16), `mr-jf8-d-r3-nits` N-2): the
/// checklist line's flags named in words.
const PARENTAGE_WAY: &str = "run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again";

/// The advice of [`PARENTAGE_WAY`] followed literally on HOTR_wrong: `verify
/// --hot-record A/24/0` with child 24/0's five records as seed A's signer
/// derives them, with seed A and no transcript of the mint.
fn follow_parentage_way(c: &c13::Cr, card: &[String]) {
    let parent = c.owners[0].seed().expect("seed");
    let c0 = child_of(&parent, 0);
    let mut v = args(
        "verify",
        card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &seeds_arg(&[&c.owners[0]]),
            "--hot-record",
            "A/24/0",
            "--hot-parent-passphrase",
            "no",
            "--hot-key",
        ],
    );
    v.extend(hot_keys(&c0, &c.path(0)));
    let o = mr(&v);
    code(&o, 1);
    let t = text(&o);
    assert!(
        t.contains("hot child 24/0 of seed A does not match this card and its record"),
        "{t}"
    );
    assert!(t.contains("mint again and engrave again"), "{t}");
}

#[test]
fn jf8_d_r2_m1_parentage_way_names_records_a_kit_holds() {
    // Review r2 M-1: the way out said "with the mint's records, as `mr
    // create` printed it", a transcript no kit holds; `--hot-key` with the
    // hot seat's one plate is refused as partial.
    let (c, _, card, _) = hotr_wrong();
    let mut a = args(
        "member",
        &card,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
        ],
    );
    a.extend(tip_args());
    a.extend([
        "--seeds".to_owned(),
        seeds_arg(&[&c.owners[0], &c.owners[1]]),
    ]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains(PARENTAGE_WAY), "{t}");
    assert!(!t.contains("as `mr create` printed it"), "{t}");
    follow_parentage_way(&c, &card);
}

#[test]
fn jf8_d_r2_m2_seed_not_hot_parent_names_the_record_card_cause_and_check() {
    // Review r2 M-2: `verify`'s and `address`'s `SeedNotHotParent` listed
    // no "card minted from another child's record" cause and named no
    // parentage check; its "give the hot child's own words" fails on
    // HOTR_wrong (R8-10's third cause).
    let (c, _, card, _) = hotr_wrong();
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let v = args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds],
    );
    let mut ad = args(
        "address",
        &card,
        &[
            "--network",
            "testnet",
            "--index",
            "0",
            "--epoch",
            "0",
            "--slot",
            "0",
        ],
    );
    ad.extend(tip_args());
    ad.extend(["--seeds".to_owned(), seeds.clone()]);
    for (verb, a) in [("verify", v), ("address", ad)] {
        let o = mr(&a);
        code(&o, 1);
        let t = text(&o);
        assert!(
            t.contains("a wrong parent, a wrong passphrase, another card's seed of letter A, or a card minted from another child's record?"),
            "{verb}: {t}"
        );
        assert!(t.contains(PARENTAGE_WAY), "{verb}: {t}");
    }
    follow_parentage_way(&c, &card);
}

#[test]
fn jf8_d_parentage_seeds_you_hold_names_its_separator() {
    // FIX xr create shapes item 7 (the same class as s11 I-2): the hot
    // run's parentage check glosses SEEDS_YOU_HOLD "seed A and every other
    // seed your role lists that has no passphrase of its own", one pair of
    // quotes. Alice's role lists A and B, so it is two seeds. Filled as the
    // line says (commas only if the gloss names them, else the words, a
    // space between the seeds) the printed command must pass.
    let mut c = oh_hot().roles(&["alice=creator:A,B", "bob=heir:B"]);
    c.seat_map_off = false;
    let parent = c.owners[0].seed().expect("seed");
    let c0 = child_of(&parent, 0);
    c.letter_over.insert(0, (b'A' + c0.letter()) as char);
    let w1 = c0
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let keys = hot_keys(&c0, &c.path(0));
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/0={w1}"),
        "--hot-key".into(),
    ];
    a.extend(keys.iter().cloned());
    a.extend([
        "--hot-parent-passphrase".to_owned(),
        "no".to_owned(),
        "--hot-parent-fp".to_owned(),
        parent.master_fingerprint().to_string(),
    ]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let c = c.seeds_of(&[1]).with(&refs);
    let created = c.run_in(DEVICE);
    code(&created, 0);
    let card = c13::card_strings(&created);
    let line = text(&created)
        .lines()
        .find(|l| l.contains("'s parentage with seed "))
        .expect("the parentage step")
        .to_owned();
    let sep = if line.contains("one seed per line") {
        ","
    } else {
        " "
    };
    let words: Vec<String> = [0usize, 1]
        .iter()
        .map(|i| c.owners[*i].seed().expect("seed").words_text().to_string())
        .collect();
    let step = parentage_step(&created);
    assert_eq!(step[..2], ["mr", "verify"], "{step:?}");
    let mut v: Vec<String> = Vec::new();
    for w in &step[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            "-" if v.last().map(String::as_str) == Some("--seeds") => v.push(words.join(sep)),
            "KEY_1" => v.push(c.record(1)),
            "KEY_2" => {}
            _ => v.push(w.clone()),
        }
    }
    let o = mr(&v);
    assert_eq!(
        o.status.code(),
        Some(0),
        "the parentage check, filled as its line says (SEEDS_YOU_HOLD in one pair of quotes, separator {sep:?}), is refused:\nline: {line}\nstderr: {}",
        err(&o)
    );
    assert!(
        text(&o).contains("verify: passed for hot child 24/0's parentage"),
        "{}",
        text(&o)
    );
}

#[test]
fn api_record_plates_no_fingerprints_card_mints_privacy_preserving() {
    let fx = Fx::new(OH).no_fingerprints();
    let rec = fx.record(1);
    let strings = fx.strings();
    let got = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            mr_codec::api::record_plates(
                strings,
                vec![rec],
                mr_codec::api::Network::Testnet,
                mr_codec::api::PlateUse::Cut,
            )
        })
        .unwrap()
        .join()
        .unwrap()
        .unwrap();
    let plate: Vec<&str> = got[0].split(' ').collect();
    assert_eq!(mk_codec::decode(&plate).unwrap().origin_fingerprint, None);
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R2; mr-placeholder-text-echoes-a-seed-word,
/// mr-placeholder-echo-seedword): a pasted placeholder is named by the
/// place it was given in, never quoted: a bare listed word (`DEVICE`,
/// `ADDRESS`, `FILE`, `PATH`, `TIME`) is also a BIP-39 word, so a seed word
/// typed in capitals is never printed.
#[test]
fn secmn_placeholder_refusals_do_not_echo_the_value() {
    let fx = Fx::new(OH);
    let seeds = seeds_of(&fx, &[0]);
    let ph = "this value is a placeholder from `mr`'s printed text: ";
    let mut cases: Vec<(&str, Vec<String>, String)> = Vec::new();
    // The card position (a bare word there that is a BIP-39 word is read
    // as seed words first, not echoed; a `_` word reaches this text).
    cases.push((
        "MR1_CARD",
        s(&["verify", "MR1_CARD", "--network", "testnet"]),
        format!("mr: a card argument: {ph}put the card's mr1 strings (a chunked card's strings in one pair of quotes) there"),
    ));
    // A key.
    cases.push((
        "DEVICE",
        verify(&fx, &["--keys", "DEVICE"]),
        format!("key 1: {ph}put the mk1 plates or `[fingerprint/path]xpub` records, each in quotes there"),
    ));
    // `--seeds`' lone value.
    let mut a = verify(&fx, &["--seeds", "DEVICE"]);
    a.extend(["--keys".to_owned(), fx.plate(0), fx.plate(1)]);
    cases.push((
        "DEVICE",
        a,
        format!("mr: `--seeds` value 1: {ph}put your seed's words or its ms1 plate, one seed per line, there"),
    ));
    // A number flag (clap's value parser).
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--time",
            "1900000000",
        ],
    );
    a.extend(s(&["--height", "TIME"]));
    cases.push(("TIME", a, format!("(not echoed): {ph}put the number there")));
    // A free-text flag.
    cases.push((
        "ADDRESS",
        s(&["upgrade", "--funded-address", "ADDRESS", "x"]),
        format!("(not echoed): {ph}put the funded address, in quotes there"),
    ));
    // A duration.
    cases.push((
        "TIME",
        s(&[
            "current",
            "--network",
            "testnet",
            "--height",
            "1",
            "--time",
            "1",
            "--lead",
            "TIME",
            "x",
        ]),
        format!("(not echoed): {ph}put the duration there"),
    ));
    // The file names.
    cases.push((
        "PATH",
        s(&["verify", "--network", "testnet", "--seeds", &seeds, "--seat-lines", "PATH"]),
        format!("mr: `--seat-lines`: {ph}put the name of a file holding your kit's \"seat key:\" lines there"),
    ));
    cases.push((
        "FILE",
        hand("member", &fx, &["--seeds", &seeds, "--keys-file", "FILE"]),
        format!(
            "mr: `--keys-file`: {ph}put the name of a file holding the mk1 plates or records there"
        ),
    ));
    let mut bad = Vec::new();
    for (word, a, want) in &cases {
        let o = mr(a);
        let t = text(&o);
        // `current`'s value errors exit 64, as on master; the rest 2.
        let want_code = if a[0] == "current" { 64 } else { 2 };
        if o.status.code() != Some(want_code)
            || t.contains(&format!("`{word}`"))
            || !t.contains(want.as_str())
        {
            bad.push(format!(
                "{a:?}\n  want {want:?}\n  got {:?} {t}",
                o.status.code()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[test]
fn secmn_seat_check_placeholder_refusal_does_not_echo_the_value() {
    let fx = Fx::new(OH);
    for ph in ["THEIR_KIT_SEAT_CHECKS", "EXECUTOR_KIT_SEAT_CHECKS"] {
        let o = mr(&verify(&fx, &["--keys", ph]));
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(
            t.contains("this value is a placeholder from `mr`'s printed text: in its place put the `--seat-check` arguments the kit notes or bag sheet give, each with its flag, or nothing when they give none"),
            "{t}"
        );
        assert!(!t.contains(ph), "the placeholder is printed: {t}");
    }
}
