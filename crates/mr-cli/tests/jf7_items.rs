//! Journeys round 7 fix log (phase JF7, errata E57): the Minors R7-6 to
//! R7-22 of the journeys round 7 fix list
//! (`design/agent-reports/journeys-r7/FIXLIST-r7.md`). Each test is one
//! TRACE row; the function name is the row's name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words. The journeys' fixtures are rebuilt here
//! from the reports' text.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common as c13;
use mr_codec::Network;

/// J2's template: keys first appear in the order @1, @2, @0, @4, @3, so the
/// stored numbering is typed @1 = stored @0, typed @2 = stored @1, typed @0
/// = stored @2, typed @4 = stored @3, typed @3 = stored @4.
const OUT_OF_ORDER: &str = "wsh(or_d(multi(2,@1,@2,@0),or_i(and_v(v:pkh(@4),older(52560)),and_v(v:pkh(@3),after(1300000)))))";

/// The two-seat owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// `s` with its stderr and stdout, CRLF-normalised.
fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// An mk1 plate of `c`'s typed `@j` owner at `path`, on `card`'s stub, with
/// its fingerprint when `fp`.
fn plate_at(card: &[String], c: &c13::Cr, j: u32, path: &str, fp: bool) -> String {
    let cd = mr_codec::chunked::decode_strings(card, Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = c.owners[j as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let fp = fp.then(|| seed.master_fingerprint());
    let kc = mk_codec::KeyCard::new(vec![stub], fp, path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

// ---- R7-17, R7-18: the typed numbering ---------------------------------------

#[test]
fn jf7_r7_17_units_labels_each_key_in_both_numberings() {
    // R7-17 (J2 N1): `units` labelled every unit in the stored numbering
    // only, under one header map; read as typed numbers it led back into the
    // R6-2 swap.
    let o = mr(&["units", OUT_OF_ORDER, "--network", "testnet"]);
    code(&o, 0);
    let t = text(&o);
    assert!(
        t.contains(
            "`and_v(v:pkh(@3),older(52560))` (typed `and_v(v:pkh(@4),older(52560))`); keys @3 (typed @4); locks older(52560)"
        ),
        "{t}"
    );
    assert!(
        t.contains("`multi(2,@0,@1,@2)` (typed `multi(2,@1,@2,@0)`); keys @0 (typed @1), @1 (typed @2), @2 (typed @0)"),
        "{t}"
    );
    // A template typed in order is printed as before, one numbering.
    let o = mr(&["units", OH, "--network", "testnet"]);
    code(&o, 0);
    assert!(!text(&o).contains("(typed"), "{}", text(&o));
}

#[test]
fn jf7_r7_17_create_lead_names_the_typed_label() {
    // R7-17: the text that sends the user to `mr units` says what it shows.
    // Spec fold "Seat advice simplified" (§4): the refusal ends, once, "the
    // template is typed out of order, so typed and stored numbers differ
    // (`mr units` prints both); <the seat-key pointer>".
    let mut c = c13::Cr::new(OUT_OF_ORDER).with(&["--delta-blocks", "65536"]);
    for j in 0..5u32 {
        let p = mr_codec::card::convention_path(j as u8, 0, Network::Testnet).expect("path");
        c.key_path.insert(j, mr_codec::card::path_text(&p));
    }
    let o = c.run();
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains(&format!("the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")),
        "{t}"
    );
    assert!(!t.contains("`mr units` labels each key"), "{t}");
}

/// The out-of-order card minted from records at the stored seats' paths,
/// its builder, and each stored seat's mk1 plate as `create`'s kit lines
/// name it ("kit mk1 plate for seat @i (typed @j)").
fn out_of_order_plates() -> (Vec<String>, c13::Cr, Vec<String>) {
    let c = c13::Cr::new(OUT_OF_ORDER).with(&["--delta-blocks", "65536"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let t2s = c.typed_to_stored();
    let mut plates = vec![String::new(); 5];
    for (j, i) in &t2s {
        plates[usize::from(*i)] = plate_at(&card, &c, *j, &c.path(*j), true);
    }
    (card, c, plates)
}

#[test]
fn jf7_r7_18_plates_bound_by_their_stored_seat_lead_with_the_rebind() {
    // R7-18 (J2 N2): `mr`'s own plates, minted at their stored seats' paths
    // and bound by the stored number their kit line leads with. Spec fold
    // "Seat advice simplified" (§4, ruled "Simplify first", in place of
    // R7-18's and R8-1's leads): each line names the plate and the two
    // paths, and the refusal ends with the typed-order note and the
    // seat-key pointer, naming no rebind and no re-mint; the procedure's
    // step 3 ("a kit plate `mr` printed is bound by the typed number its kit
    // line names"), followed, mints the same card.
    let (_, mut c, plates) = out_of_order_plates();
    c.no_key = (0..5).collect();
    let mut keys = vec!["--keys".to_owned()];
    keys.extend(plates.iter().enumerate().map(|(i, p)| format!("@{i}={p}")));
    let mut a = c.args();
    a.extend(keys);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains(&format!("typed @4 (stored @3): plate 5 is at m/270028'/1'/4', not at this seat's path m/270028'/1'/3'; typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4'; the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")),
        "{t}"
    );
    for gone in [
        "re-mint",
        "bind it",
        "bind each",
        "export each key",
        "kit line reading",
    ] {
        assert!(!t.contains(gone), "{gone}: {t}");
    }
    // The procedure's step 3, followed: each kit plate bound by the typed
    // number its kit line names mints the same card.
    let (card, mut c, plates) = out_of_order_plates();
    c.no_key = (0..5).collect();
    let mut a = c.args();
    a.push("--keys".to_owned());
    for (j, i) in c.typed_to_stored() {
        a.push(format!("@{j}={}", plates[usize::from(i)]));
    }
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf7_r7_18_remint_note_says_plates_bind_by_typed_number() {
    // R7-18: on an out-of-order template the re-mint note says how its
    // plates are bound.
    let c = c13::Cr::new(OUT_OF_ORDER).with(&["--delta-blocks", "65536"]);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(
        t.contains("on this template the typed numbering is not the stored one: give each mk1 plate or seat-key record `@j=` by its seat's typed number, the `(typed @j)` of its kit line, not the number the line leads with (a line without `(typed @j)` has the same number in both)"),
        "{t}"
    );
    // In order, no clause.
    let o = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]).run();
    code(&o, 0);
    assert!(!text(&o).contains("typed numbering is not the stored one"));
}

// ---- R7-22: `address --index` -------------------------------------------------

#[test]
fn jf7_r7_22_address_index_past_unhardened_is_a_usage_error() {
    // R7-22 (J1 M-1): an index from 2^31 passed the parser and failed with
    // a rust-miniscript internal text, exit 1.
    let fx = Fx::new(OH);
    let mut a = args("address", &fx.strings(), &["--network", "testnet"]);
    a.extend(["--epoch", "0", "--slot", "0", "--index", "2147483648"].map(str::to_owned));
    a.extend(tip_args());
    a.push("--keys".into());
    a.extend([fx.plate(0), fx.plate(1)]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("2,147,483,647"), "{t}");
    assert!(!t.contains("DerivedDescriptorKey"), "{t}");
    // The highest unhardened index is handed out.
    let mut a = args("address", &fx.strings(), &["--network", "testnet"]);
    a.extend(["--epoch", "0", "--slot", "0", "--index", "2147483647"].map(str::to_owned));
    a.extend(tip_args());
    a.push("--keys".into());
    a.extend([fx.plate(0), fx.plate(1)]);
    // Plates alone fill a fingerprinted card's seats untied (errata E57
    // R7-1): each needs its `--seat-check` value.
    for i in [0, 1] {
        a.extend(["--seat-check".to_owned(), fx.seat_check(i)]);
    }
    code(&mr(&a), 0);
}

// ---- R7-6 to R7-11: `--keys` parsing --------------------------------------------

/// `verify` of `fx`'s card on testnet with `keys` given as `--keys` values.
fn verify_keys(fx: &Fx, keys: &[String]) -> std::process::Output {
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.extend(keys.iter().cloned());
    mr(&a)
}

/// Seat `i`'s seat-key line as a kit prints it, with its fingerprint when
/// `fp`.
fn seat_line(fx: &Fx, i: u8, fp: bool) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let path = fx.path(i);
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let letter = (b'A' + seed.letter()) as char;
    mr_codec::seatkey::line_text(
        i,
        &format!("letter {letter}"),
        &path.to_string(),
        &xpub,
        fp.then(|| seed.master_fingerprint()),
    )
}

#[test]
fn jf7_r7_6_a_word_after_a_complete_plate_is_its_own_value() {
    // R7-6 (J7 M-1): an all-alphabet word after a complete plate was merged
    // into the plate's last string, which then failed "cannot be corrected".
    let fx = Fx::new(OH);
    for word in ["dave", "seat"] {
        let o = verify_keys(&fx, &[fx.plate(0), fx.plate(1), word.to_owned()]);
        code(&o, 2);
        let t = text(&o);
        assert!(!t.contains("cannot be corrected"), "{word}: {t}");
        assert!(t.contains("`--keys` value 3"), "{word}: {t}");
    }
    // `dave`, a lone word that is no mk1 string, gets the seed-words wording
    // (re-check r1 I-2: it said "neither an mk1 plate nor a record").
    let o = verify_keys(&fx, &[fx.plate(0), fx.plate(1), "dave".to_owned()]);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("looks like seed words"), "dave: {t}");
    // An unquoted seat-key line after the plates is refused as its own
    // value, never as plate 2's damage.
    let mut keys = vec![fx.plate(0), fx.plate(1)];
    keys.extend(seat_line(&fx, 1, true).split(' ').map(str::to_owned));
    let o = verify_keys(&fx, &keys);
    code(&o, 2);
    let t = text(&o);
    assert!(!t.contains("cannot be corrected"), "{t}");
    assert!(!t.contains("key 2, string"), "{t}");
    // It is named a seat-key line, and the user is told to quote it
    // (re-check r1 I-2; FIXLIST R7-6 "Expected").
    assert!(t.contains("seat-key line"), "{t}");
    assert!(t.contains("quote it"), "{t}");
    assert!(!t.contains("seed words"), "{t}");
}

#[test]
fn jf7_r7_7_a_seat_key_line_without_its_label_is_named() {
    // R7-7 (J7 M-2): the line copied from "seat @1" on was "seed words".
    let fx = Fx::new(OH);
    let line = seat_line(&fx, 1, true);
    let bare = line.strip_prefix("seat key: ").expect("prefix").to_owned();
    let o = verify_keys(&fx, &[fx.plate(0), bare]);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("this is a seat-key line from a kit's notes, not a key: give it as the record"),
        "{t}"
    );
    assert!(!t.contains("looks like seed words"), "{t}");
}

#[test]
fn jf7_r7_8_a_line_cut_before_its_fingerprint_never_invents_one() {
    // R7-8 (J7 M-3): a line cut before ", fingerprint …" became a record
    // with fingerprint 00000000, which minted a different card.
    // Seat @1 keyed by the card's Pubkeys TLV (re-check r1 I-1: the card's
    // fingerprint is taken only where the line's xpub can be checked).
    let fx = Fx::new(OH).keyed(&[1]);
    let cut = seat_line(&fx, 1, false);
    let fp = fx.owners[1].seed().expect("seed").master_fingerprint();
    // A run with the card at a keyed seat (fingerprint declared): the card's
    // own.
    let o = verify_keys(&fx, &[fx.plate(0), format!("@1={cut}")]);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains(&format!("give it as the record \"@1=[{fp}/")),
        "{t}"
    );
    assert!(!t.contains("[00000000/"), "{t}");
    // `create` has no card: the line is refused as cut.
    let c = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--keys").expect("--keys");
    a[k + 2] = format!("@1={cut}");
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("this line has no fingerprint: copy the whole line, which ends"),
        "{t}"
    );
    assert!(!t.contains("[00000000/"), "{t}");
}

#[test]
fn jf7_r7_9_no_fingerprint_records_are_named() {
    // R7-9 (J4 M4): on a `--no-fingerprints` card the heir's line has no
    // fingerprint, and no text named the record form that reads; a path in
    // the fingerprint's place was "the fingerprint is not 8 hex digits".
    let fx = Fx::new(OH).no_fingerprints();
    let seed = fx.owners[1].seed().expect("seed");
    let x = seed.xpub_at(&fx.path(1), Network::Testnet).expect("xpub");
    for bad in [
        format!("@1=[m/270028'/1'/1']{x}"),
        format!("@1=[270028'/1'/1']{x}"),
    ] {
        let o = verify_keys(&fx, &[fx.plate(0), bad.clone()]);
        code(&o, 2);
        let t = text(&o);
        assert!(
            !t.contains("the fingerprint is not 8 hex digits"),
            "{bad}: {t}"
        );
        assert!(t.contains("[00000000/270028'/1'/1']"), "{bad}: {t}");
    }
    // The untied-seat fallback names the form.
    let o = verify_keys(&fx, &[fx.plate(0), fx.plate(1)]);
    let t = text(&o);
    assert!(
        t.contains("00000000 standing for the missing fingerprint"),
        "{t}"
    );
}

#[test]
fn jf7_r7_10_a_bad_character_names_its_string_and_place() {
    // R7-10 (J7 M-5): "invalid character at position 5", counted from 0
    // after the `mk1` of a string it did not name.
    let fx = Fx::new(OH);
    let p = fx.plate(0);
    let (s1, s2) = p.split_once(' ').expect("two strings");
    let mut v: Vec<char> = s2.chars().collect();
    v[8] = 'b';
    let bad = format!("{s1} {}", v.into_iter().collect::<String>());
    let o = verify_keys(&fx, &[bad, fx.plate(1)]);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains(
            "key 1, string 2 of 2: character 9 (counting `mk1`, not counting spaces or hyphens) is not in the codex32 alphabet"
        ),
        "{t}"
    );
    assert!(!t.contains("at position"), "{t}");
}

#[test]
fn jf7_r7_11_a_pasted_placeholder_is_named() {
    // R7-11 (J3 N2): `mr`'s own placeholders, pasted unchanged, got
    // unrelated refusals.
    let fx = Fx::new(OH);
    let o = mr(&["verify", "MR1_CARD", "--network", "testnet"]);
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text"),
        "{}",
        text(&o)
    );
    let o = verify_keys(&fx, &["THEIR_KIT_MK1_PLATES".to_owned()]);
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text"),
        "{}",
        text(&o)
    );
    let mut a = args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", "THEIR_OWN_SEED"],
    );
    a.extend(["--keys".to_owned(), fx.plate(0), fx.plate(1)]);
    let o = mr(&a);
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text"),
        "{}",
        text(&o)
    );
    let mut a = args(
        "member",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(["--height", "HEIGHT", "--time", "1900000000"].map(str::to_owned));
    let o = mr(&a);
    code(&o, 2);
    assert!(
        text(&o).contains("this value is a placeholder from `mr`'s printed text"),
        "{}",
        text(&o)
    );
}

// ---- R7-12 to R7-16: seating refusals and remedies ------------------------------

/// The 2-of-3 template.
const MULTI3: &str = m12_common::MULTI;

/// Seat `i`'s record at `path`, with its fingerprint.
fn record_at(fx: &Fx, i: u8, path: &str) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let p: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let x = seed.xpub_at(&p, Network::Testnet).expect("xpub");
    format!(
        "[{}/{}]{x}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

#[test]
fn jf7_r7_12_a_record_off_every_seat_path_gets_no_mint_line() {
    // R7-12 (J4 M1): `--for-spend` and `export` printed a ready `mk encode`
    // line for a pre-release (499') or later-set record, which minted a
    // plate at the wrong path: a loop.
    let fx = Fx::new(OH);
    let r499 = record_at(&fx, 1, "m/499'/1'/1'");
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
            "--for-spend",
        ],
    );
    a.extend(tip_args());
    a.extend(["--keys".to_owned(), fx.plate(0), r499]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(!t.contains("--origin-path \"m/499'"), "{t}");
    assert!(t.contains("pre-release"), "{t}");
    let r97 = record_at(&fx, 1, "m/270028'/1'/97'");
    let o = m12_common::export_tip(&fx, &["--keys", &fx.plate(0), &r97]);
    code(&o, 2);
    let t = text(&o);
    assert!(!t.contains("--origin-path \"m/270028'/1'/97'"), "{t}");
    assert!(t.contains("later set"), "{t}");
}

#[test]
fn jf7_r7_13_an_off_path_binding_is_named_before_a_missing_seat() {
    // R7-13 (J4 M2): plate 2 (seat @1's) bound `@2=` was reported in
    // `verify`, `member` and `address` as "no seed and no plate given".
    let fx = Fx::new(MULTI3);
    let keys = [fx.plate(0), format!("@2={}", fx.plate(1))];
    for verb in ["verify", "member", "address"] {
        let mut a = args(verb, &fx.strings(), &["--network", "testnet"]);
        if verb != "verify" {
            a.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
            a.extend(tip_args());
        }
        if verb == "address" {
            a.extend(["--index", "0"].map(str::to_owned));
        }
        a.push("--keys".into());
        a.extend(keys.iter().cloned());
        let o = mr(&a);
        code(&o, 2);
        let t = text(&o);
        assert!(t.contains("not at seat @2's path"), "{verb}: {t}");
        assert!(t.contains("bind it `@1=`"), "{verb}: {t}");
    }
}

#[test]
fn jf7_r7_14_a_plate_of_a_seed_filled_seat_is_named() {
    // R7-14 (J7 M-4): the extra plate of seat @1, where seat @0's was
    // needed, beside the seeds of seats @1 and @2: "no seed and no plate
    // given".
    let fx = Fx::new(MULTI3);
    let seeds = m12_common::seeds(&fx, &[1, 2]);
    let mut a = args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &seeds],
    );
    a.extend(["--keys".to_owned(), fx.plate(1)]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("no plate of seat @0 given"), "{t}");
    assert!(
        t.contains("plate 1 is seat @1's, which seed 1 fills too"),
        "{t}"
    );
}

#[test]
fn jf7_r7_15_export_stdout_keeps_the_other_network_note() {
    // R7-15 (J3 N1): `export`'s stdout missing-seat line lost the
    // other-network note (it said "ask for a copy"), which stayed on stderr
    // only.
    let fx = Fx::new(OH);
    let seeds = m12_common::seeds(&fx, &[1]);
    let mut a = args(
        "export",
        &fx.strings(),
        &["--seeds", &seeds, "--keys", &fx.plate(0)],
    );
    a.extend(tip_args());
    let o = mr(&a);
    let so = out(&o).replace("\r\n", "\n");
    let line = so
        .lines()
        .find(|l| l.starts_with("card 1: seat @0"))
        .unwrap_or_else(|| panic!("{}", text(&o)))
        .to_owned();
    assert!(
        line.contains("is this seat's path on a test network"),
        "{line}"
    );
}

#[test]
fn jf7_r7_16_no_fingerprint_cosigner_kit_names_the_device_record() {
    // R7-16 (J4 M3): on a `--no-fingerprints` card a co-signer's own kit
    // check always failed, and his kit never said it needs his device
    // record.
    let c = c13::Cr::new(MULTI3)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"])
        .seeds_of(&[0, 1, 2])
        .with(&["--no-fingerprints"]);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    let bob: String = t
        .lines()
        .skip_while(|l| !l.starts_with("kit bob ("))
        .take_while(|l| l.starts_with("kit bob (") || l.starts_with("  "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        bob.contains("your own seat is confirmed only by your device record: export it from your signer at m/270028'/1'/1'"),
        "{bob}"
    );
    // The kit carries the check line (re-check r1 M-5; FIXLIST R7-16).
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, review r258
    // M-6): it ends in THEIR_KIT_SEAT_CHECKS, and the record is printed
    // only where the kit's notes give no value (bob's give values).
    assert!(
        bob.contains("mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED)"),
        "{bob}"
    );
    // The refusal names the seat's path.
    let fx = Fx::new(MULTI3).no_fingerprints();
    let seeds = m12_common::seeds(&fx, &[1]);
    let mut a = args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &seeds],
    );
    a.extend(["--keys".to_owned(), fx.plate(0), fx.plate(2)]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("seat @1 is not confirmed: give its device record, exported at m/270028'/1'/1', or mk1 plate with `--keys`"),
        "{t}"
    );
}

// ---- R7-19, R7-20: the hot family -------------------------------------------------

/// The hot device's name, `create`'s question.
const DEVICE: &str = "Alice's phone\n";

/// Seed A's test passphrase (R7-19).
const PW: &str = "jf7-pass";

/// Seed A without and with [`PW`].
fn seed_a(pw: bool) -> mr_codec::seeds::Seed {
    let spec = if pw {
        mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, PW)
    } else {
        mr_codec::corpus_m10a::SeedSpec::tag(0, c13::TAG)
    };
    spec.seed().expect("seed")
}

/// Child 24/`i` of `parent`.
fn child_of(parent: &mr_codec::seeds::Seed, i: u32) -> mr_codec::seeds::Seed {
    parent
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .expect("child")
}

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

#[test]
fn jf7_r7_19_hot_record_warns_of_a_missing_parent_passphrase() {
    // R7-19 (J6 M1): the given cold card's seat of letter A carries seed
    // A's fingerprint with its passphrase; the child was made without it.
    // Seed-mode `create` warns "its passphrase is missing"; the record route
    // (`create --hot-record --hot-parent-fp`) did not.
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, PW);
    let o = cold.run();
    code(&o, 0);
    let cold_card = c13::card_strings(&o).join(" ");
    let bare = seed_a(false);
    let i = (0..16)
        .find(|&i| ![0u8, 1].contains(&child_of(&bare, i).letter()))
        .expect("index");
    let child = child_of(&bare, i);
    let w1 = child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let c = oh_hot().seeds_of(&[1]);
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/{i}={w1}"),
        "--hot-key".into(),
    ];
    let coin = c.network.coin_type();
    for p in [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([c.path(0)])
    {
        a.push(c13::record_of(&child, &p, c.network));
    }
    a.extend([
        "--hot-parent-passphrase".into(),
        "no".into(),
        "--hot-parent-fp".into(),
        bare.master_fingerprint().to_string(),
    ]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let mut c = c.with(&refs);
    c.sibling = vec!["--sibling".into(), cold_card];
    let o = c.run_in(DEVICE);
    let t = text(&o);
    assert!(t.contains("its passphrase is missing"), "{t}");
}

#[test]
fn jf7_r7_19_parentage_form_warns_of_a_missing_parent_passphrase() {
    // R7-19 (J6 M1 (c)): `verify`'s parentage form with seed A given without
    // its passphrase passed, and printed seed A's passphrase-less
    // fingerprint to keep, though a given card's seat of letter A carries
    // another.
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, PW);
    let o = cold.run();
    code(&o, 0);
    let cold_card = c13::card_strings(&o).join(" ");
    let bare = seed_a(false);
    let i = (0..16)
        .find(|&i| ![0u8, 1].contains(&child_of(&bare, i).letter()))
        .expect("index");
    let child = child_of(&bare, i);
    let w1 = child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let c = oh_hot().seeds_of(&[1]);
    let coin = c.network.coin_type();
    let records: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([c.path(0)])
        .map(|p| c13::record_of(&child, &p, c.network))
        .collect();
    // The hot card, minted from the record (no cold card given).
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/{i}={w1}"),
        "--hot-key".into(),
    ];
    a.extend(records.iter().cloned());
    a.extend(["--hot-parent-passphrase".into(), "no".into()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.clone().with(&refs).run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    // The sitting, the cold card given.
    let seeds = m11_common::seeds_arg(&[
        &mr_codec::corpus_m10a::SeedSpec::tag(0, c13::TAG),
        &c.owners[1],
    ]);
    let mut v = args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds],
    );
    v.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    v.extend(records);
    v.extend(
        [
            "--hot-parent-passphrase",
            "no",
            "--first-hot-child",
            "A",
            "--sibling",
        ]
        .map(str::to_owned),
    );
    v.push(cold_card);
    let o = mr(&v);
    let t = text(&o);
    assert!(t.contains("its passphrase is missing"), "{t}");
}

#[test]
fn tv2_hot_record_seat_check_is_refused() {
    // FIX_mra1205_verify ver-2 (errata E110): the parentage form's sitting
    // (the R7-19 setup, seed A without its passphrase answered `no`) with a
    // `--seat-check` beside `--hot-record` was run and the check dropped,
    // exit 0; it is now clap's conflict, exit 64, as `--digest` and `--set-id`.
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, PW);
    let o = cold.run();
    code(&o, 0);
    let cold_card = c13::card_strings(&o).join(" ");
    let bare = seed_a(false);
    let i = (0..16)
        .find(|&i| ![0u8, 1].contains(&child_of(&bare, i).letter()))
        .expect("index");
    let child = child_of(&bare, i);
    let w1 = child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let c = oh_hot().seeds_of(&[1]);
    let coin = c.network.coin_type();
    let records: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([c.path(0)])
        .map(|p| c13::record_of(&child, &p, c.network))
        .collect();
    // The hot card, minted from the record (no cold card given).
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/{i}={w1}"),
        "--hot-key".into(),
    ];
    a.extend(records.iter().cloned());
    a.extend(["--hot-parent-passphrase".into(), "no".into()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.clone().with(&refs).run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    // The sitting, the cold card given.
    let seeds = m11_common::seeds_arg(&[
        &mr_codec::corpus_m10a::SeedSpec::tag(0, c13::TAG),
        &c.owners[1],
    ]);
    let mut v = args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds],
    );
    v.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    v.extend(records);
    v.extend(
        [
            "--hot-parent-passphrase",
            "no",
            "--first-hot-child",
            "A",
            "--sibling",
        ]
        .map(str::to_owned),
    );
    v.push(cold_card);
    let o = mr(&v);
    let mut v2 = v.clone();
    v2.extend([
        "--seat-check".to_owned(),
        "@1=sc:0000-0000-0000-0000-0000-0000-0000-0000".to_owned(),
    ]);
    let o2 = mr(&v2);
    eprintln!(
        "plain {:?} | bogus seat-check {:?}\n{}",
        o.status.code(),
        o2.status.code(),
        text(&o2)
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_ne!(
        o2.status.code(),
        Some(0),
        "bogus --seat-check accepted with exit 0"
    );
    let t2 = text(&o2);
    eprintln!(
        "hot-record+seat-check: code {:?} text<<{t2}>>",
        o2.status.code()
    );
    assert_eq!(o2.status.code(), Some(64), "usage (E105)");
    assert_eq!(
        err(&o2).lines().next().unwrap_or(""),
        "error: the argument '--hot-record <letter/12|24/i[=child]>' cannot be used with '--seat-check <[SET_ID:]@I=sc:HEX>'",
        "{t2}"
    );
    assert_eq!(out(&o2), "", "refused before any output");
}

#[test]
fn jf7_r7_20_missing_hot_seat_names_the_re_derive_and_the_passphrase() {
    // R7-20 (J6 M2): the missing-hot-seat refusal in `member` offered "or
    // its parent seed", which `member` cannot use for a parent with a
    // passphrase, and had no re-derive hint.
    let c = oh_hot().seeds_of(&[0, 1]).with(&["--first-hot-child", "A"]);
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    let seeds = m11_common::seeds_arg(&[&c.owners[1]]);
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
        t.contains("or its parent seed (with `--passphrase-stdin N` if it has a passphrase)"),
        "{t}"
    );
    assert!(t.contains("re-derive child 24/0 from seed A with its passphrase, if it has one, at m/83696968'/39'/0'/24'/0'"), "{t}");
}

// ---- R7-21: the `upgrade` bag step -----------------------------------------------

#[test]
fn jf7_r7_21_bag_step_offers_from_md1_only_for_keyed_seats() {
    // R7-21 (J5 M1): the creator's bag step offered "`mk encode
    // --from-md1`" on a keyless (0, 0) md1, which holds no xpub to mint
    // from.
    let roles = ["alice=creator:A", "bob=heir:B"];
    let o = m13b_common::Up::new(m13b_common::OH).roles(&roles).run();
    code(&o, 0);
    let t = text(&o);
    let bag = t
        .lines()
        .find(|l| l.contains("heir bob's bag:"))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(!bag.contains("--from-md1"), "{bag}");
    let o = m13b_common::Up::new(m13b_common::OH)
        .roles(&roles)
        .fully_keyed()
        .run();
    code(&o, 0);
    let t = text(&o);
    let bag = t
        .lines()
        .find(|l| l.contains("heir bob's bag:"))
        .unwrap_or_else(|| panic!("{t}"));
    // Re-pinned by the JF8 B advice fold (spec PR 64 (9)): the command is
    // filled in for each keyed seat; and by JF8 Part E (spec PR 67 (14)):
    // with the (0, 0) stub filled in, no STUB.
    let stub = crate::jf8_e_pr67::stub_of(&m13b_common::card_of(&o));
    assert!(
        bag.contains(&format!(
            "--policy-id-stub {stub}` for seat @0 and `mk encode --xpub "
        )),
        "{bag}"
    );
    assert!(!bag.contains("STUB"), "{bag}");
    assert!(!bag.contains("--from-md1"), "{bag}");
}

// ---- Re-check r1 fold (`agent-reports/recheck-mr-JF7-minors-r1.md`) -----------------

/// Every record `verify` offers in `t` ("give it as the record "…"").
fn offered_records(t: &str) -> Vec<String> {
    let key = "give it as the record \"";
    t.match_indices(key)
        .filter_map(|(i, _)| {
            t[i + key.len()..]
                .split_once('"')
                .map(|(r, _)| r.to_owned())
        })
        .collect()
}

#[test]
fn jf7_r7_r1_8_an_offered_record_is_never_confirmed_by_fingerprint_alone() {
    // Re-check r1 I-1: a cut line for seat @1 took the card's declared
    // fingerprint for it, and the record offered back, whatever xpub it
    // held, was "confirmed" by that fingerprint (R7-1's hole). The card's
    // fingerprint is taken only at a keyed seat, where the line's xpub is
    // checked against the card's; anywhere else the line is refused.
    let wrong = other(1, "jf7-wrong-kit");
    let wrong_seed = wrong.seed().expect("seed");
    let plain = Fx::new(OH);
    let wrong_xpub = wrong_seed
        .xpub_at(&plain.path(1), Network::Testnet)
        .expect("xpub");
    let wrong_cut =
        mr_codec::seatkey::line_text(1, "letter B", &plain.path(1).to_string(), &wrong_xpub, None);
    let right_cut = seat_line(&plain, 1, false);
    let refused = "this line has no fingerprint: copy the whole line, which ends";
    // (card, line, whether it is refused)
    let cases: Vec<(&str, Fx, &String, bool)> = vec![
        (
            "fingerprints, no xpubs, wrong kit",
            Fx::new(OH),
            &wrong_cut,
            true,
        ),
        (
            "fingerprints, no xpubs, right line",
            Fx::new(OH),
            &right_cut,
            true,
        ),
        (
            "keyed seat, wrong kit",
            Fx::new(OH).keyed(&[1]),
            &wrong_cut,
            true,
        ),
    ];
    for (what, fx, cut, must_refuse) in cases {
        let o = verify_keys(&fx, &[fx.plate(0), format!("@1={cut}")]);
        code(&o, 2);
        let t = text(&o);
        assert_eq!(must_refuse, t.contains(refused), "{what}: {t}");
        for rec in offered_records(&t) {
            let o = verify_keys(&fx, &[fx.plate(0), rec.clone()]);
            let t = text(&o);
            assert!(!t.contains("confirmed by record"), "{what}: {rec}: {t}");
            assert!(!t.contains("verify: passed"), "{what}: {rec}: {t}");
        }
        assert!(offered_records(&t).is_empty(), "{what}: {t}");
    }
    // A keyed seat's own cut line is offered with the card's fingerprint; the
    // xpub, not the fingerprint, confirms it.
    let fx = Fx::new(OH).keyed(&[1]);
    let o = verify_keys(&fx, &[fx.plate(0), format!("@1={right_cut}")]);
    code(&o, 2);
    let recs = offered_records(&text(&o));
    assert_eq!(recs.len(), 1, "{}", text(&o));
    let o = verify_keys(&fx, &[fx.plate(0), recs[0].clone()]);
    code(&o, 0);
    // A `--no-fingerprints` card prints no fingerprint: its record form is
    // 00000000, which confirms nothing by itself.
    let fx = Fx::new(OH).no_fingerprints();
    let o = verify_keys(&fx, &[fx.plate(0), format!("@1={wrong_cut}")]);
    code(&o, 2);
    let recs = offered_records(&text(&o));
    assert_eq!(recs.len(), 1, "{}", text(&o));
    assert!(recs[0].starts_with("@1=[00000000/"), "{}", recs[0]);
    let o = verify_keys(&fx, &[fx.plate(0), recs[0].clone()]);
    assert!(!text(&o).contains("confirmed by record"), "{}", text(&o));
}

#[test]
fn jf7_r7_r1_14_verify_prints_plate_lines_before_a_refusal_and_right_plates_get_no_note() {
    // Re-check r1 M-1: `verify` printed no "plate k → seat @j" lines before
    // a refusal, and the extra-plate note fired on right plates that merely
    // agree with a seed.
    let fx = Fx::new(MULTI3);
    let seeds = m12_common::seeds(&fx, &[0, 1]);
    let run = |keys: &[String]| {
        let mut a = args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", &seeds, "--keys"],
        );
        a.extend(keys.iter().cloned());
        text(&mr(&a))
    };
    // Both seeds' plates given, seat @2 missing: the right plates are listed
    // and not accused.
    // Seat @2 has no key in the run, so the lines carry no seat check
    // (journeys r7 R7-2).
    let t = run(&[fx.plate(0), fx.plate(1)]);
    assert!(t.contains("plate 1 → seat @0\n"), "{t}");
    assert!(t.contains("plate 2 → seat @1\n"), "{t}");
    assert!(
        t.contains("no seat check printed: seat @2 has no key in this run"),
        "{t}"
    );
    assert!(t.contains("seat @2"), "{t}");
    assert!(!t.contains("fills too"), "{t}");
    // One plate for two seed seats, seat @2 missing: the odd plate is named.
    let t = run(&[fx.plate(1)]);
    assert!(t.contains("plate 1 → seat @1\n"), "{t}");
    assert!(
        t.contains("plate 1 is seat @1's, which seed 2 fills too"),
        "{t}"
    );
}

#[test]
fn jf7_r7_r1_11_every_printed_placeholder_is_named() {
    // Re-check r1 M-3: the bare letters and words `mr` prints in command
    // lines (`--height H --time T`, `--epoch E --slot S`, `--index I`,
    // ADDRESS, LEAD, DESCRIPTOR) got unrelated refusals, and a second
    // MR1_CARD was not caught.
    let fx = Fx::new(OH);
    let member = |epoch: &str, slot: &str, h: &str, t: &str| {
        let a = args(
            "member",
            &fx.strings(),
            &[
                "--network",
                "testnet",
                "--epoch",
                epoch,
                "--slot",
                slot,
                "--height",
                h,
                "--time",
                t,
            ],
        );
        text(&mr(&a))
    };
    for (t, what) in [
        (member("E", "0", "1000000", "1900000000"), "`E`"),
        (member("0", "S", "1000000", "1900000000"), "`S`"),
        (member("0", "0", "H", "1900000000"), "`H`"),
        (member("0", "0", "1000000", "T"), "`T`"),
    ] {
        assert!(
            t.contains("this value is a placeholder from `mr`'s printed text"),
            "{what}: {t}"
        );
    }
    // A letter is a placeholder only in the flag it is printed for.
    let t = member("0", "0", "E", "1900000000");
    assert!(!t.contains("placeholder"), "{t}");
    assert!(t.contains("invalid digit"), "{t}");
    let mut a = args(
        "address",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(["--index", "I"].map(str::to_owned));
    a.extend(tip_args());
    let t = text(&mr(&a));
    assert!(
        t.contains("this value is a placeholder from `mr`'s printed text"),
        "{t}"
    );
    // The words.
    for (flag, word) in [
        ("--funded-address", "ADDRESS"),
        ("--witness-descriptor", "DESCRIPTOR"),
    ] {
        let t = text(&mr(&["upgrade", flag, word, "x"]));
        assert!(
            t.contains("this value is a placeholder from `mr`'s printed text"),
            "{word}: {t}"
        );
    }
    let t = text(&mr(&[
        "current",
        "--network",
        "testnet",
        "--height",
        "1",
        "--time",
        "1",
        "--lead",
        "LEAD",
        "x",
    ]));
    assert!(
        t.contains("this value is a placeholder from `mr`'s printed text"),
        "{t}"
    );
    // MR1_CARD given more than once.
    let t = text(&mr(&[
        "verify",
        "MR1_CARD",
        "MR1_CARD",
        "--network",
        "testnet",
    ]));
    assert!(
        t.contains("this value is a placeholder from `mr`'s printed text"),
        "{t}"
    );
    // No real value is refused: an upper-case card, ms1 plate and mk1 plate
    // (the codex32 alphabet is case-insensitive), numbers.
    let upper_card: Vec<String> = fx.strings().iter().map(|s| s.to_uppercase()).collect();
    let mut a = args(
        "verify",
        &upper_card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &fx.ms1(0).to_uppercase(),
            "--keys",
        ],
    );
    a.extend([fx.plate(0).to_uppercase(), fx.plate(1).to_uppercase()]);
    let t = text(&mr(&a));
    assert!(!t.contains("placeholder"), "{t}");
    let t = member("0", "0", "1000000", "1900000000");
    assert!(!t.contains("placeholder"), "{t}");
}

#[test]
fn jf7_r7_r1_22_number_range_text_and_padded_numbers() {
    // Re-check r1 M-4: `--index 4294967296` said "not in 0 … 4,294,967,295"
    // (a value `--index` refuses a step later), and a whitespace-padded
    // number was called out of range: clap said "invalid digit".
    let fx = Fx::new(OH);
    let idx = |v: &str| {
        let mut a = args(
            "address",
            &fx.strings(),
            &["--network", "testnet", "--epoch", "0", "--slot", "0"],
        );
        a.extend(["--index", v].map(str::to_owned));
        a.extend(tip_args());
        text(&mr(&a))
    };
    let t = idx("4294967296");
    assert!(t.contains("not in 0 … 2,147,483,647"), "{t}");
    assert!(!t.contains("4,294,967,295"), "{t}");
    for v in ["5 ", " 5"] {
        let t = idx(v);
        assert!(t.contains("invalid digit"), "{v:?}: {t}");
        assert!(!t.contains("not in 0"), "{v:?}: {t}");
    }
    let mut a = args(
        "member",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(["--height", " 1000000", "--time", "1900000000"].map(str::to_owned));
    let t = text(&mr(&a));
    assert!(t.contains("invalid digit"), "{t}");
    assert!(!t.contains("not in 0"), "{t}");
    // A height past u32 keeps the u32 range.
    let mut a = args(
        "member",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(["--height", "4294967296", "--time", "1900000000"].map(str::to_owned));
    let t = text(&mr(&a));
    assert!(t.contains("not in 0 … 4,294,967,295"), "{t}");
}

#[test]
fn jf7_r7_r1_9_a_bare_m_origin_is_named_accurately() {
    // Re-check r1 N-2: `[m/]xpub` and `[m]xpub` were told to write
    // `[FINGERPRINT/]`, which is no form that reads.
    let fx = Fx::new(OH).no_fingerprints();
    let seed = fx.owners[1].seed().expect("seed");
    let x = seed.xpub_at(&fx.path(1), Network::Testnet).expect("xpub");
    for bad in [format!("@1=[m/]{x}"), format!("@1=[m]{x}")] {
        let o = verify_keys(&fx, &[fx.plate(0), bad.clone()]);
        code(&o, 2);
        let t = text(&o);
        assert!(!t.contains("[FINGERPRINT/]"), "{bad}: {t}");
        assert!(!t.contains("[00000000/]"), "{bad}: {t}");
        assert!(t.contains("write `[FINGERPRINT]`"), "{bad}: {t}");
    }
}

// ---- Re-check r2 -----------------------------------------------------------------

#[test]
fn jf7_r7_r2_2_extra_plate_note_counts_a_repeated_seed() {
    // Re-check r2 M-2: the extra-plate note counted only a plate or a record
    // as covering a seed-filled seat, so a seat covered by a repeated seed
    // or by the card's own xpub still let the note accuse right plates.
    let fx = Fx::new(MULTI3);
    let run = |fx: &Fx, seeds: &str, keys: &[String]| {
        let mut a = args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", seeds, "--keys"],
        );
        a.extend(keys.iter().cloned());
        text(&mr(&a))
    };
    // P5d: seeds 0, 1, 0 (seed A twice), the plates of seats 0 and 1, seat
    // @2 missing: every seat has its right plate.
    let seeds = m12_common::seeds(&fx, &[0, 1, 0]);
    let t = run(&fx, &seeds, &[fx.plate(0), fx.plate(1)]);
    assert!(t.contains("plate 1 → seat @0\n"), "{t}");
    assert!(t.contains("seat @2"), "{t}");
    assert!(!t.contains("fills too"), "{t}");
}

#[test]
fn jf7_r7_r2_2_extra_plate_note_counts_the_cards_xpub() {
    // Re-check r2 M-2, P5f: keyed at @0 (the card's xpub covers it), seeds 0
    // and 1, plate 1 only: seat @0 needs no plate, so plate 1 is not an
    // extra one.
    let run = |fx: &Fx, seeds: &str, keys: &[String]| {
        let mut a = args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", seeds, "--keys"],
        );
        a.extend(keys.iter().cloned());
        text(&mr(&a))
    };
    let keyed = Fx::new(MULTI3).keyed(&[0]);
    let seeds = m12_common::seeds(&keyed, &[0, 1]);
    let t = run(&keyed, &seeds, &[keyed.plate(1)]);
    assert!(t.contains("seat @2"), "{t}");
    assert!(!t.contains("fills too"), "{t}");
}

#[test]
fn jf7_r7_r2_3_capital_seed_words_are_split_words_not_a_placeholder() {
    // Re-check r2 M-3: seed words typed in capitals and without quotes were
    // refused as a "placeholder" when one was a listed word, and the word
    // was echoed. They get the split-words text, as in lower case.
    let fx = Fx::new(OH);
    let phrase = "address card time index network file path plate device height slot address";
    // Errata E92: seeds on the command line are refused, whatever they
    // look like, and never echoed.
    let run = |words: &[&str]| {
        let mut rest = vec!["--network", "testnet", "--seeds"];
        rest.extend(words.iter().copied());
        let o = crate::seeds_stdin::run_raw(&args("verify", &fx.strings(), &rest), "");
        assert_eq!(o.status.code(), Some(8), "{}", text(&o));
        let t = text(&o);
        for w in words {
            assert!(!t.split_whitespace().any(|x| x == *w), "{w} echoed: {t}");
        }
        t
    };
    let refusal = "type the seeds at their prompt, never on the command line";
    let lower = run(&phrase.split(' ').collect::<Vec<_>>());
    assert!(lower.contains(refusal), "{lower}");
    let upper_phrase = phrase.to_uppercase();
    let upper = run(&upper_phrase.split(' ').collect::<Vec<_>>());
    assert!(upper.contains(refusal), "{upper}");
    // A lone listed word, with nothing beside it, is still a placeholder;
    // so is a placeholder holding a `_` among other values.
    for (what, vals) in [
        ("lone", vec!["ADDRESS"]),
        ("underscore", vec!["THEIR_OWN_SEED", "ADDRESS"]),
    ] {
        let t = run(&vals);
        assert!(t.contains(refusal), "{what}: {t}");
    }
}

#[test]
fn jf7_r7_r2_4_an_unquoted_seat_at_line_is_named_a_seat_key_line() {
    // Re-check r2 M-4: the line copied from "seat @1" on, typed without
    // quotes, was called seed words (the labelled form was fixed at r1).
    let fx = Fx::new(OH);
    let line = seat_line(&fx, 1, true);
    let bare = line.strip_prefix("seat key: ").expect("prefix");
    let mut keys = vec![fx.plate(0)];
    keys.extend(bare.split(' ').map(str::to_owned));
    let o = verify_keys(&fx, &keys);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("seat-key line"), "{t}");
    assert!(t.contains("quote it"), "{t}");
    assert!(!t.contains("seed words"), "{t}");
}

#[test]
fn jf7_r7_r2_5_a_sibling_card_word_is_named_as_seed_words() {
    // Re-check r2 N-1: `--sibling CARD` is refused by the card parser, not
    // the placeholder guard.
    let t = text(&mr(&[
        "verify",
        "--network",
        "testnet",
        "--sibling",
        "CARD",
        "x",
    ]));
    assert!(t.contains("a card argument looks like seed words"), "{t}");
}

#[test]
fn jf7_r7_r2_6_a_lone_fingerprint_or_group_gets_accurate_wording() {
    // Re-check r2 N-2: a bare fingerprint, or a stray codex32 group, after a
    // complete plate was told "seeds go in --seeds".
    let fx = Fx::new(OH);
    for fp in ["deadbeef", "59ead534"] {
        let o = verify_keys(&fx, &[fx.plate(0), fp.to_owned()]);
        code(&o, 2);
        let t = text(&o);
        assert!(
            t.contains("8 hex digits, a fingerprint on its own"),
            "{fp}: {t}"
        );
        assert!(!t.contains("seeds go in"), "{fp}: {t}");
    }
    let o = verify_keys(&fx, &[fx.plate(0), "qpzr".to_owned()]);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("stray group of an mk1 plate"), "{t}");
}

#[test]
fn jf7_r7_r2_7_the_heirs_kit_carries_the_device_record_check() {
    // Re-check r2 N-3: the check line is in the heir's kit as well as the
    // co-signer's: an open heir's, whose kit holds the card and plates
    // (whole-round review r1 B I1: a sealed or executor-mode heir's kit
    // names the cardless `--seat-lines` run instead, rows `jf7_rr_b_i1_…`).
    let c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .with(&["--no-fingerprints", "--heir-card", "bob=open"]);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    let bob: String = t
        .lines()
        .skip_while(|l| !l.starts_with("kit bob ("))
        .take_while(|l| l.starts_with("kit bob (") || l.starts_with("  "))
        .collect::<Vec<_>>()
        .join("\n");
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, review r258
    // M-6): the line ends in THEIR_KIT_SEAT_CHECKS; bob's kit gives values,
    // so no record.
    assert!(
        bob.contains("--keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS`"),
        "{bob}"
    );
}
