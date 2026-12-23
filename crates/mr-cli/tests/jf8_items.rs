//! Journeys round 8 fix log (phase JF8, errata E58), Part A: R8-1 (the
//! plate lead) and R8-11 (the slot-0 comparisons past slot 0's last valid
//! epoch) of `design/agent-reports/journeys-r8/FIXLIST-r8.md`. Each test is
//! one TRACE row; the function name is the row's name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words. J2's fixtures
//! (`journeys-r8/work-r8/J2-r8/`) are rebuilt here from the test owners.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common as c13;
use mr_codec::Network;

/// `s`'s stderr and stdout, CRLF-normalised.
fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
}

// ---- R8-1: the plate lead ------------------------------------------------------

/// J2's template: keys first appear in the order @1, @2, @0, @4, @3, so the
/// stored numbering is typed @1 = stored @0, typed @2 = stored @1, typed @0
/// = stored @2, typed @4 = stored @3, typed @3 = stored @4. Typed @3 holds
/// `after(1300000)`, typed @4 `older(52560)`.
const OUT_OF_ORDER: &str = "wsh(or_d(multi(2,@1,@2,@0),or_i(and_v(v:pkh(@4),older(52560)),and_v(v:pkh(@3),after(1300000)))))";

/// The participants' names by typed `@j`, as in J2.
const NAMES: [&str; 5] = ["carol", "alice", "bob", "heidi", "victor"];

/// J2's builder: the out-of-order template, Δ 65,536, a role per owner
/// (heidi typed @3, victor typed @4).
pub fn j2() -> c13::Cr {
    let c = c13::Cr::new(OUT_OF_ORDER).with(&["--delta-blocks", "65536"]);
    let roles: Vec<String> = (0..5u32)
        .map(|j| {
            let role = match j {
                1 => "creator",
                3 | 4 => "heir",
                _ => "cosigner",
            };
            format!("{}={role}:{}", NAMES[j as usize], c.letter(j))
        })
        .collect();
    let refs: Vec<&str> = roles.iter().map(String::as_str).collect();
    c.roles(&refs)
}

/// The convention path of stored seat `i` (round 0, testnet).
fn stored_path(i: u8) -> String {
    let p = mr_codec::card::convention_path(i, 0, Network::Testnet).expect("path");
    mr_codec::card::path_text(&p)
}

/// An mk1 plate of `c`'s typed `@j` owner at `path`, on `card`'s stub, with
/// its fingerprint.
pub fn plate_at(card: &[String], c: &c13::Cr, j: u32, path: &str) -> String {
    let cd = mr_codec::chunked::decode_strings(card, Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = c.owners[j as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(vec![stub], Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// J2's card minted from records at the stored seats' paths, and two plate
/// sets by typed `@j`: each holder's own plate minted at their TYPED
/// number's path (J2 N1), and `mr`'s kit plate of each seat, at its stored
/// seat's path.
pub fn j2_plates(c: &c13::Cr) -> (Vec<String>, Vec<String>, Vec<String>) {
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let typed: Vec<String> = (0..5u32)
        .map(|j| plate_at(&card, c, j, &stored_path(j as u8)))
        .collect();
    let kit: Vec<String> = (0..5u32)
        .map(|j| plate_at(&card, c, j, &c.path(j)))
        .collect();
    (card, typed, kit)
}

/// `c`'s arguments with `--keys` from `bind`: typed `@j` → plate.
pub fn with_keys(c: &c13::Cr, bind: &[(u32, &String)]) -> Vec<String> {
    let mut c = c.clone();
    c.no_key = (0..5).collect();
    let mut a = c.args();
    a.push("--keys".to_owned());
    for (j, p) in bind {
        a.push(format!("@{j}={p}"));
    }
    a
}

#[test]
fn jf8_r8_1_holder_plates_lead_offers_the_remint_first() {
    // R8-1 (J2 N1): plates the holders minted at their typed numbers'
    // paths, bound by those numbers, no seeds.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let c = j2();
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    assert_eq!(
        line_of(&t, 3),
        "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4'"
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_r8_1_seed_named_holder_plates_without_seat_map_name_both_readings() {
    // R8-1 (r248, r249): J2's own run, every holder's seed, no
    // `--seat-map`: a seed proves whose key a plate is, never whose seat.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let (d, e) = (c.letter(3), c.letter(4));
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 4's key, letter {d})"
        )
    );
    assert_eq!(
        line_of(&t, 4),
        format!(
            "typed @4 (stored @3): plate 5 is at m/270028'/1'/4', not at this seat's path m/270028'/1'/3' (seed 5's key, letter {e})"
        )
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_r8_1_seed_named_plates_without_seat_map_name_no_rebind_as_wrong() {
    // R8-1 (b): no line names a rebind, right or wrong, or says where the
    // binding seats a holder (spec fold "Seat advice simplified").
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (_, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    assert!(!t.contains("the seat bound to the plate of"), "{t}");
    assert!(!t.contains("; not `@"), "{t}");
}

#[test]
fn jf8_r8_1_seat_map_marks_the_kit_reading_of_seed_named_kit_plates() {
    // R8-1 (r248, r249): `mr`'s own kit plates bound by their stored
    // number, the seeds and `--seat-map` given: the map decides nothing,
    // and its tie is no longer shown.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, _, kit) = j2_plates(&c);
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let e = c.letter(4);
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 5's key, letter {e})"
        )
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_r8_1_seat_map_marks_the_holder_reading_where_bound() {
    // R8-1 (r248, r249): holder-minted plates, the seeds and `--seat-map`
    // given: no tie marks, no reading.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let d = c.letter(3);
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 4's key, letter {d})"
        )
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_r8_1_rebind_run_with_seat_map_is_refused_naming_both_letters() {
    // R8-1 (b), the rebind run itself: R7-18's rebind of the holders' own
    // plates (heidi's `@4=`, …) seats every key on its path; with
    // `--seat-map` and the seeds the tie refusal names the seat and both
    // letters and ends with the seat-key pointer, naming neither cause
    // (spec §4; spec fold "Seat advice simplified").
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (_, typed, _) = j2_plates(&c);
    let t2s = c.typed_to_stored();
    let s2t: std::collections::BTreeMap<u8, u32> = t2s.iter().map(|(j, i)| (*i, *j)).collect();
    // Each holder's plate at /j' bound by the typed number of stored seat j.
    let bind: Vec<(u32, &String)> = (0..5u32)
        .map(|j| (s2t[&(j as u8)], &typed[j as usize]))
        .collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("`--seat-map` says letter"), "{t}");
    assert!(
        t.contains(&format!(
            "which derives its key, has letter {}; {POINTER}",
            c.letter(1)
        )) || t.contains(&format!("; {POINTER}")),
        "{t}"
    );
    for gone in ["either", "bind it there", "whichever", "counts the seats"] {
        assert!(!t.contains(gone), "{gone}: {t}");
    }
}

// ---- R8-11: slot 0 past its last valid epoch ------------------------------------

/// The r811 time card (stored numbering as typed): two heirs on time locks.
const TIME_CARD: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1900000000)),and_v(v:pkh(@2),after(1950000000)))))";

/// J2's N2 height card.
const HEIGHT_CARD: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1000000)),and_v(v:pkh(@2),after(1100000)))))";

/// `t` with the row `keep keep off` (slot 1 drops the latest heir), at J2's
/// tip.
fn r811(t: &str, delta: &[&str]) -> c13::Cr {
    let f = scratch("jf8_r811_rows", "keep keep off\n");
    let mut c = c13::Cr::new(t).table(&["--slots", &f]).with(delta);
    c.tip = (916_000, 1_759_300_000);
    c
}

#[test]
fn jf8_r8_11_time_card_with_a_row_outliving_slot_0_mints() {
    // R8-11 case 1: on a time-only card the cap never binds, so a plain
    // create swept past slot 0's last valid epoch (7) and stopped with
    // "member (7, 0) is invalid", exit 1, no remedy.
    let o = r811(TIME_CARD, &["--delta-seconds", "31536000"]).run();
    code(&o, 0);
    let t = text(&o);
    assert!(!t.contains("is invalid"), "{t}");
    // Both slots' open test decides: neither opens a path early.
    assert_eq!(t.matches("\n  open: no\n").count(), 2, "{t}");
}

#[test]
fn jf8_r8_11_height_card_open_is_decided_past_slot_0() {
    // R8-11 case 2: J2's height card minted, but its slot table printed
    // "open: not decided (member (7613, 0) is invalid …)" for slot 1, and
    // `--check-all-epochs` exited 1 with that line.
    let c = r811(HEIGHT_CARD, &["--delta-blocks", "65536"]);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(!t.contains("not decided"), "{t}");
    assert!(!t.contains("is invalid"), "{t}");
    assert_eq!(t.matches("\n  open: no\n").count(), 2, "{t}");
    let o = c.with(&["--check-all-epochs"]).run();
    code(&o, 0);
    assert!(!text(&o).contains("is invalid"), "{}", text(&o));
}

#[test]
fn jf8_r8_11_address_past_slot_0_hands_out_and_slot_0_stays_invalid() {
    // R8-11: `address --epoch 7613 --slot 1`, a valid member past slot 0's
    // last epoch 7,612, was refused with slot 0's "member (7613, 0) is
    // invalid". Member (7613, 0) itself stays invalid (§5, Q15).
    let c = r811(HEIGHT_CARD, &["--delta-blocks", "65536"]).seeds_of(&[0, 1, 2]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let seeds = seeds_arg(&c.owners.iter().collect::<Vec<_>>());
    let at = |slot: &str| {
        let mut a = args("address", &card, &["--network", "testnet"]);
        a.extend(
            [
                "--epoch",
                "7613",
                "--slot",
                slot,
                "--index",
                "0",
                "--height",
                "916000",
                "--time",
                "1759300000",
                "--beyond-horizon",
                "--seeds",
                &seeds,
            ]
            .map(str::to_owned),
        );
        mr(&a)
    };
    let o = at("1");
    code(&o, 0);
    assert!(!text(&o).contains("is invalid"), "{}", text(&o));
    let o = at("0");
    assert_ne!(o.status.code(), Some(0), "{}", text(&o));
    assert!(
        text(&o).contains("member (7613, 0) is invalid"),
        "{}",
        text(&o)
    );
}

/// A time card with an `older()` heir a row can open: units 0 (`pk(@0)`),
/// 1 (`older(4320)`), 2 (`after(1900000000)`), 3 (`after(1950000000)`).
const OPEN_TIME_CARD: &str = "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4320)),or_i(and_v(v:pkh(@2),after(1900000000)),and_v(v:pkh(@3),after(1950000000))))))";

/// `OPEN_TIME_CARD` with row `keep open keep off` (it opens unit 1 and
/// drops the latest lock, so it outlives slot 0), minted with `extra`, and
/// `address --epoch E_0 + 1 --slot 1` on it.
fn open_row_past_slot_0(extra: &[&str]) -> std::process::Output {
    let f = scratch("jf8_r811_open_row", "keep open keep off\n");
    let mut c = c13::Cr::new(OPEN_TIME_CARD)
        .table(&["--slots", &f])
        .with(&["--delta-seconds", "31536000", "--open-slot"])
        .with(extra)
        .seeds_of(&[0, 1, 2, 3]);
    c.tip = (916_000, 1_759_300_000);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(t.contains("slot 0 ends at epoch 6"), "{t}");
    assert!(t.contains("slot 1 ends at epoch 7"), "{t}");
    let card = c13::card_strings(&o);
    let seeds = seeds_arg(&c.owners.iter().collect::<Vec<_>>());
    let mut a = args("address", &card, &["--network", "testnet"]);
    a.extend(
        [
            "--epoch",
            "7",
            "--slot",
            "1",
            "--index",
            "0",
            "--height",
            "916000",
            "--time",
            "1759300000",
            "--beyond-horizon",
            "--seeds",
            &seeds,
        ]
        .map(str::to_owned),
    );
    mr(&a)
}

#[test]
fn jf8_r8_11_open_handout_past_slot_0_is_refused_as_open() {
    // R8-11 at hand-out: an open row's member past slot 0's last epoch is
    // refused for the open test, whose refusal also compares the member
    // with slot 0 for the migration lines (`handout::locked_here`; none
    // here, since the row locks no slot-0 path): never slot 0's invalid
    // member.
    let o = open_row_past_slot_0(&[]);
    assert_ne!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("slot 1, epoch 7: open"), "{t}");
    assert!(t.contains("override: --open-slot"), "{t}");
    assert!(!t.contains("is invalid"), "{t}");
}

#[test]
fn jf8_r8_11_consented_own_wallet_handout_past_slot_0_prints_its_early_paths() {
    // R8-11 at hand-out: a marked own-wallet row with open consent prints
    // each path that opens early or before slot 0's (`guard::early_lines`)
    // past slot 0's last epoch too, and hands out.
    let o = open_row_past_slot_0(&["--own-wallet", "1"]);
    code(&o, 0);
    let t = text(&o);
    assert!(t.contains("(own wallet, open consented)"), "{t}");
    assert!(!t.contains("is invalid"), "{t}");
}

// ---- Part A review r1 fold (agent-reports/whole-diff-mr-JF8-A-r1.md) -----------
//
// C-1, as amended by spec thread 4 r248 and r249: a seed proves whose key a
// plate is, never whose seat, and no numbered input (`--seat-map`, stored;
// `--word1`, typed) decides it. Every seed-named line names both readings,
// the re-mint first; following either reading as printed gives the right
// card, a refusal, or a card `mr verify --digest` refuses against the
// honest card's digest: never a swapped card that passes.

/// `mr`'s kit plates (`kit`, by typed `@j`) bound by their stored number:
/// the plate of stored seat i bound `@i=` (R7-18's input, J2 r7 N2).
pub fn kit_by_stored(c: &c13::Cr, kit: &[String]) -> Vec<String> {
    let mut by_stored = vec![String::new(); kit.len()];
    for (j, i) in c.typed_to_stored() {
        by_stored[usize::from(i)] = kit[j as usize].clone();
    }
    by_stored
}

/// The typed seat of the holder of the kit plate bound `@i=` by
/// [`kit_by_stored`]: stored seat i's typed number.
pub fn kit_seat(c: &c13::Cr, i: u32) -> u32 {
    c.typed_to_stored()
        .iter()
        .find(|(_, s)| u32::from(**s) == i)
        .map(|(j, _)| *j)
        .expect("seat")
}

/// The end of `create`'s off-path refusal on J2's template, typed out of
/// order (spec §4; spec fold "Seat advice simplified"): the typed-order note
/// and the seat-key pointer, once.
pub fn tail() -> String {
    format!(
        "; the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}"
    )
}

/// What the refusal no longer prints (spec fold "Seat advice simplified",
/// ruled "Simplify first"): a lead, a reading, a rebind, a re-mint, an
/// export, a tie's marks or causes, the closing check; and it ends with
/// [`tail`].
pub fn assert_plain(t: &str) {
    for gone in [
        "re-mint",
        "bind it",
        "bind each",
        "export it at",
        "export each",
        "if they are the kit plates",
        "kit line reading",
        "is typed @",
        "if that holder",
        "the tie",
        "the seat map puts",
        "`--word1` ties",
        "whichever",
        "these keys are mk1 plates",
        "this key is an mk1 plate",
        "each of these keys",
        "`mr units` labels",
        "belongs at",
        "counts the seats in the other order",
    ] {
        assert!(!t.contains(gone), "prints {gone:?}: {t}");
    }
    assert!(t.contains(&tail()), "no tail: {t}");
}

/// The refusal's line for the key bound at typed `@j`: from "typed @j
/// (stored @" to the next "; ".
pub fn line_of(t: &str, j: u32) -> String {
    let from = t
        .find(&format!("typed @{j} (stored @"))
        .unwrap_or_else(|| panic!("no line for typed @{j}: {t}"));
    let rest = &t[from..];
    rest[..rest.find("; ").unwrap_or(rest.len())].to_owned()
}

/// The honest card's digest (hex).
pub fn digest_of(card: &[String]) -> String {
    mr_codec::chunked::decode_strings(card, Network::Testnet)
        .expect("card")
        .digest()
        .to_hex()
}

#[test]
fn jf8_a_r1_seeded_kit_plates_without_seat_map_never_prescribe_the_swap() {
    // Case 1 (review r1 C-1): `mr`'s kit plates bound by their stored
    // number, every holder's seed, no `--seat-map`.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, kit) = j2_plates(&c);
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let d = c.letter(3);
    assert_eq!(
        line_of(&t, 4),
        format!(
            "typed @4 (stored @3): plate 5 is at m/270028'/1'/4', not at this seat's path m/270028'/1'/3' (seed 4's key, letter {d})"
        )
    );
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

/// J2's honest card (records at the stored paths, `--seat-map`) and its
/// kit plates; and the builder with only the owners `js`'s seeds and no
/// `--seat-map`.
fn j2_partial(js: &[u32]) -> (c13::Cr, Vec<String>, Vec<String>, c13::Cr) {
    let c = j2().seeds_of(js);
    let (card, _, kit) = j2_plates(&c);
    let mut off = c.clone();
    off.seat_map_off = true;
    (c, card, kit, off)
}

/// Cases 2 and 3 (review r1 C-1): `mr`'s kit plates bound by their stored
/// number, the seeds of typed `js` only, no `--seat-map`: plain, and the
/// procedure followed mints the honest card (the run then with
/// `--seat-map`, as the kit notes give it). The refusal's text.
fn partial_seeds_kit(js: &[u32]) -> String {
    let (c, card, kit, off) = j2_partial(js);
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let o = mr(&with_keys(&off, &bind));
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
    t
}

#[test]
fn jf8_a_r1_heirs_seeds_only_kit_plates_never_prescribe_the_swap() {
    // Case 2: the heirs' seeds only: each heir's line names the seed that
    // derives its key, and no reading.
    let t = partial_seeds_kit(&[3, 4]);
    let c = j2();
    let (d, e) = (c.letter(3), c.letter(4));
    assert!(
        line_of(&t, 4).ends_with(&format!("(seed 1's key, letter {d})")),
        "{t}"
    );
    assert!(
        line_of(&t, 3).ends_with(&format!("(seed 2's key, letter {e})")),
        "{t}"
    );
}

#[test]
fn jf8_a_r1_heidis_seed_only_kit_plate_never_prescribes_the_swap() {
    // Case 3: heidi's seed only: her line names it; victor's names none.
    let t = partial_seeds_kit(&[3]);
    let d = j2().letter(3);
    assert!(
        line_of(&t, 4).ends_with(&format!("(seed 1's key, letter {d})")),
        "{t}"
    );
    assert!(!line_of(&t, 3).contains("'s key, letter"), "{t}");
}

#[test]
fn jf8_a_r1_seat_map_tie_shows_both_numberings_and_keeps_both_readings() {
    // Case 4: holder plates, the seeds and the kit notes' `--seat-map`: no
    // tie is shown; the procedure followed mints the honest card, and the
    // swap (each holder's plate bound by the typed number of the stored seat
    // whose path it is at) meets the tie refusal, which names the seat and
    // both letters and ends with the seat-key pointer, naming no cause.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
    let t2s = c.typed_to_stored();
    let s2t: std::collections::BTreeMap<u8, u32> = t2s.iter().map(|(j, i)| (*i, *j)).collect();
    let swap: Vec<(u32, &String)> = (0..5u32)
        .map(|j| (s2t[&(j as u8)], &typed[j as usize]))
        .collect();
    let o = mr(&with_keys(&c, &swap));
    code(&o, 2);
    let r = text(&o);
    assert!(r.contains("`--seat-map` says letter"), "{r}");
    assert!(r.contains(&format!("; {POINTER}")), "{r}");
    assert!(!r.contains("either"), "{r}");
    assert!(!r.contains("belongs at typed @"), "{r}");
}

// ---- Review r1 fold, addition: no numbered input decides (spec thread 4 r248, r249) ----

/// `--seat-map` with `c`'s owners' letters in the TYPED order (the mistake
/// r248 names: the map is in the stored numbering).
fn typed_order_map(c: &c13::Cr) -> String {
    (0..5u32)
        .map(|j| c.letter(j).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn jf8_a_r1_typed_order_seat_map_never_prescribes_the_swap() {
    // Case 5: holder plates, the seeds and a seat map written in the typed
    // order (wrong). The off-path refusal shows no tie; the procedure
    // followed with the wrong map meets the tie refusal (seat, both
    // letters, the pointer), and with the kit notes' map mints the honest
    // card.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, typed, _) = j2_plates(&c);
    let mut off = c.clone();
    off.seat_map_off = true;
    let wrong = typed_order_map(&c);
    let with_map = |bind: &[(u32, &String)], map: &str| {
        let mut a = with_keys(&off, bind);
        a.extend(["--seat-map".to_owned(), map.to_owned()]);
        mr(&a)
    };
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = with_map(&bind, &wrong);
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let d = c.letter(3);
    assert!(
        line_of(&t, 3).ends_with(&format!("(seed 4's key, letter {d})")),
        "{t}"
    );
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = with_map(&b, &wrong);
    code(&o, 2);
    let r = text(&o);
    assert!(r.contains("`--seat-map` says letter"), "{r}");
    assert!(r.contains(&format!("; {POINTER}")), "{r}");
    assert!(!r.contains("either the map"), "{r}");
    let o = with_map(&b, &c.seat_map());
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

/// `--word1 @j=WORD` for each owner of `c`, numbered by `number(j)`.
fn word1_args(c: &c13::Cr, number: &dyn Fn(u32) -> u32) -> Vec<String> {
    let mut a = Vec::new();
    for j in 0..5u32 {
        let w = c.owners[j as usize].seed().expect("seed").word1();
        a.extend(["--word1".to_owned(), format!("@{}={w}", number(j))]);
    }
    a
}

#[test]
fn jf8_a_r1_word1_in_stored_numbering_never_prescribes_the_swap() {
    // Case 6: kit plates bound by their stored number, the seeds and
    // `--word1` written in the stored numbering. The off-path refusal shows
    // no tie; the procedure followed with those words meets the `--word1`
    // tie refusal (seat, both letters, the pointer), and with the words in
    // the typed numbering mints the honest card.
    // Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37
    // UTC, "Simplify first", in place of the R8-1 leads and readings): each
    // line names the key and the two paths, a seed that derives the key
    // adding "(seed n's key, letter L)", and the refusal ends with the
    // typed-order note and the seat-key pointer; the procedure's step 3,
    // followed (each holder's export at the path the refusal names, bound
    // by the typed number), mints the honest card.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, kit) = j2_plates(&c);
    let t2s = c.typed_to_stored();
    let stored_words = word1_args(&c, &|j| u32::from(t2s[&j]));
    let typed_words = word1_args(&c, &|j| j);
    let run = |bind: &[(u32, &String)], words: &[String]| {
        let mut a = with_keys(&c, bind);
        a.extend(words.iter().cloned());
        mr(&a)
    };
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let o = run(&bind, &stored_words);
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let d = c.letter(3);
    assert!(
        line_of(&t, 4).ends_with(&format!("(seed 4's key, letter {d})")),
        "{t}"
    );
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = run(&b, &stored_words);
    code(&o, 2);
    let r = text(&o);
    assert!(r.contains("`--word1 @"), "{r}");
    assert!(r.contains(&format!("; {POINTER}")), "{r}");
    assert!(!r.contains("counts the seats in the other order"), "{r}");
    let o = run(&b, &typed_words);
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

// ---- Part A review r2 fold and spec PR 64 items (1), (7) ------------------------
//
// `agent-reports/whole-diff-mr-JF8-A-r2.md` (C=0 I=1 M=1 N=4) and spec PR 64
// (`design/SPEC_refugium_mr1.md` §4, the round-8 entry's items (1) R8-1 and
// (7) R8-11): every text below is the spec's wording. Every reading a plate
// refusal prints carries the digest check (I-1); the tie refusals offer no
// ready-made map and carry it too (M-1).

/// "this seat's path" on typed `@j`'s line: the path the procedure's step 1
/// has the holder export at (spec §5c *If a seat's key is in doubt*).
pub fn follow(t: &str, j: u32) -> String {
    let l = line_of(t, j);
    let at =
        l.find("not at this seat's path ").expect("seat path") + "not at this seat's path ".len();
    l[at..].split(' ').next().expect("path").to_owned()
}

/// The procedure followed (spec §5c *If a seat's key is in doubt*, step 3's
/// `create` bullet): each seat's holder is the one the template, as typed,
/// puts there; typed `@j`'s holder exports their key at the path the
/// refusal names as that seat's path and it is bound by the typed number
/// `@j=` (a key on no line kept as bound).
pub fn followed(
    t: &str,
    card: &[String],
    c: &c13::Cr,
    bound: &[(u32, &String)],
) -> Vec<(u32, String)> {
    bound
        .iter()
        .map(|(j, p)| {
            if t.contains(&format!("typed @{j} (stored @")) {
                (*j, plate_at(card, c, *j, &follow(t, *j)))
            } else {
                (*j, (*p).clone())
            }
        })
        .collect()
}

#[test]
fn jf8_a_r2_plate_lead_reads_the_spec_text() {
    // Spec §4 (spec fold "Seat advice simplified"): the whole refusal,
    // holder plates and no seeds: one line per key in stored order, each
    // naming the plate and the two paths, then the typed-order note and the
    // seat-key pointer.
    let c = j2();
    let (_, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let t2s = c.typed_to_stored();
    let s2t: std::collections::BTreeMap<u8, u32> = t2s.iter().map(|(j, i)| (*i, *j)).collect();
    let lines: Vec<String> = (0..5u8)
        .map(|i| {
            let j = s2t[&i];
            format!(
                "typed @{j} (stored @{i}): plate {} is at {}, not at this seat's path {}",
                j + 1,
                stored_path(j as u8),
                stored_path(i)
            )
        })
        .collect();
    assert!(
        t.contains(&format!("mr: {}{}\n", lines.join("; "), tail())),
        "{t}"
    );
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_one_plate_lead_reads_in_the_singular() {
    // One plate at its typed number's path, the others records at their
    // seats' paths, heidi's seed: its one line, naming the seed, then the
    // typed-order note and the pointer (spec fold "Seat advice simplified").
    let c = j2().seeds_of(&[3]);
    let (card, _, _) = j2_plates(&c);
    let recs: Vec<String> = (0..5u32).map(|j| c.record(j)).collect();
    let plate = plate_at(&card, &c, 3, &stored_path(3));
    let bind: Vec<(u32, &String)> = (0..5u32)
        .map(|j| (j, if j == 3 { &plate } else { &recs[j as usize] }))
        .collect();
    let mut off = c.clone();
    off.seat_map_off = true;
    let o = mr(&with_keys(&off, &bind));
    code(&o, 2);
    let t = text(&o);
    let d = c.letter(3);
    assert!(
        t.contains(&format!("mr: typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 1's key, letter {d}){}\n", tail())),
        "{t}"
    );
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_seed_named_lines_name_the_seed_and_both_readings() {
    // Seeds, no map: each line names the seed that derives its key and no
    // reading (spec fold "Seat advice simplified"); the procedure followed
    // mints the honest card.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let (d, e) = (c.letter(3), c.letter(4));
    assert!(
        line_of(&t, 3).ends_with(&format!("(seed 4's key, letter {d})")),
        "{t}"
    );
    assert!(
        line_of(&t, 4).ends_with(&format!("(seed 5's key, letter {e})")),
        "{t}"
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_a_r2_seat_map_tie_marks_the_reading_it_gives() {
    // Seeds and the kit notes' map: no tie shown, no reading marked (spec
    // fold "Seat advice simplified"); the procedure followed mints the
    // honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, typed, _) = j2_plates(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let d = c.letter(3);
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 4's key, letter {d})"
        )
    );
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_a_r2_word1_tie_marks_the_reading_it_gives() {
    // `--word1` in the stored numbering: no tie shown (spec fold "Seat
    // advice simplified").
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (_, _, kit) = j2_plates(&c);
    let t2s = c.typed_to_stored();
    let stored_words = word1_args(&c, &|j| u32::from(t2s[&j]));
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let mut a = with_keys(&c, &bind);
    a.extend(stored_words.iter().cloned());
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    let d = c.letter(3);
    assert_eq!(
        line_of(&t, 4),
        format!(
            "typed @4 (stored @3): plate 5 is at m/270028'/1'/4', not at this seat's path m/270028'/1'/3' (seed 4's key, letter {d})"
        )
    );
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_holder_without_a_role_reads_as_the_seeds_holder() {
    // A seed no role lists: its line names the seed and its letter, no
    // holder (spec fold "Seat advice simplified": no line names a holder).
    let c = j2().seeds_of(&[3]);
    let (_, typed, _) = j2_plates(&c);
    let mut off = c.clone();
    off.seat_map_off = true;
    let d = c.letter(3);
    let others: String = (0..5u32)
        .filter(|j| *j != 3)
        .map(|j| c.letter(j).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let off = off.roles(&[&format!("alice=creator:{others}")]);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&off, &bind));
    code(&o, 2);
    let t = text(&o);
    assert!(
        line_of(&t, 3).ends_with(&format!("(seed 1's key, letter {d})")),
        "{t}"
    );
    assert!(!t.contains("'s holder"), "{t}");
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_swapped_role_pair_names_the_role_beside_the_seeds_letter() {
    // Roles swapped between the heirs: no line names a role, so none
    // carries the swap (spec fold "Seat advice simplified"); each names its
    // seed and letter.
    let c = j2().seeds_of(&[3, 4]);
    let (_, typed, _) = j2_plates(&c);
    let (d, e) = (c.letter(3), c.letter(4));
    let mut off = c.clone();
    off.seat_map_off = true;
    let roles: Vec<String> = (0..5u32)
        .map(|j| {
            let (role, l) = match j {
                1 => ("creator", c.letter(1)),
                3 => ("heir", e),
                4 => ("heir", d),
                _ => ("cosigner", c.letter(j)),
            };
            format!("{}={role}:{l}", NAMES[j as usize])
        })
        .collect();
    let refs: Vec<&str> = roles.iter().map(String::as_str).collect();
    let off = off.roles(&refs);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = mr(&with_keys(&off, &bind));
    code(&o, 2);
    let t = text(&o);
    assert!(
        line_of(&t, 3).ends_with(&format!("(seed 1's key, letter {d})")),
        "{t}"
    );
    assert!(
        line_of(&t, 4).ends_with(&format!("(seed 2's key, letter {e})")),
        "{t}"
    );
    assert!(!t.contains("victor") && !t.contains("heidi"), "{t}");
    assert_plain(&t);
}

/// A record of `c`'s typed `@j` owner at `path`.
fn record_at(c: &c13::Cr, j: u32, path: &str) -> String {
    let seed = c.owners[j as usize].seed().expect("seed");
    c13::record_of(&seed, path, Network::Testnet)
}

#[test]
fn jf8_a_r2_record_lead_lines_name_their_seed_and_both_readings() {
    // Records at their typed numbers' paths, the seeds: the same plain form
    // as plates (spec fold "Seat advice simplified", in place of E56 R6-2's
    // record lead).
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let recs: Vec<String> = (0..5u32)
        .map(|j| record_at(&c, j, &stored_path(j as u8)))
        .collect();
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &recs[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let d = c.letter(3);
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): record 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 4's key, letter {d})"
        )
    );
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_mixed_set_lines_name_their_seed_and_both_readings() {
    // Plates and records mixed: each line in the same plain form (spec fold
    // "Seat advice simplified").
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (_, typed, _) = j2_plates(&c);
    let keys: Vec<String> = (0..5u32)
        .map(|j| {
            if j >= 3 {
                typed[j as usize].clone()
            } else {
                record_at(&c, j, &stored_path(j as u8))
            }
        })
        .collect();
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &keys[j as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    let (a, d) = (c.letter(0), c.letter(3));
    assert_eq!(
        line_of(&t, 3),
        format!(
            "typed @3 (stored @4): plate 4 is at m/270028'/1'/3', not at this seat's path m/270028'/1'/4' (seed 4's key, letter {d})"
        )
    );
    assert_eq!(
        line_of(&t, 0),
        format!(
            "typed @0 (stored @2): record 1 is at m/270028'/1'/0', not at this seat's path m/270028'/1'/2' (seed 1's key, letter {a})"
        )
    );
    assert_plain(&t);
}

#[test]
fn jf8_a_r2_seat_map_refusal_names_both_numberings_and_both_causes() {
    // The map tie refusal on a template typed out of order (spec §4; spec
    // fold "Seat advice simplified"): the seat in both numberings, both
    // letters and the seat-key pointer, neither cause. The kit notes' map
    // then mints the honest card.
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, typed, _) = j2_plates(&c);
    let mut off = c.clone();
    off.seat_map_off = true;
    let wrong = typed_order_map(&c);
    let with_map = |bind: &[(u32, &String)], map: &str| {
        let mut a = with_keys(&off, bind);
        a.extend(["--seat-map".to_owned(), map.to_owned()]);
        mr(&a)
    };
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &typed[j as usize])).collect();
    let o = with_map(&bind, &wrong);
    code(&o, 2);
    let t = text(&o);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = with_map(&b, &wrong);
    code(&o, 2);
    let r = text(&o);
    let (a, bb) = (c.letter(0), c.letter(1));
    assert!(
        r.contains(&format!("mr: seat 0 (typed @1): `--seat-map` says letter {a}, but seed 2, which derives its key, has letter {bb}; {POINTER}\n")),
        "{r}"
    );
    let o = with_map(&b, &c.seat_map());
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_a_r2_word1_refusal_reads_in_its_own_form() {
    // The `--word1` tie refusal on a template typed out of order (spec §4;
    // spec fold "Seat advice simplified"): the seat in both numberings, both
    // letters and the seat-key pointer, neither cause.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, kit) = j2_plates(&c);
    let t2s = c.typed_to_stored();
    let stored_words = word1_args(&c, &|j| u32::from(t2s[&j]));
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let run = |bind: &[(u32, &String)]| {
        let mut a = with_keys(&c, bind);
        a.extend(stored_words.iter().cloned());
        mr(&a)
    };
    let o = run(&bind);
    code(&o, 2);
    let t = text(&o);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = run(&b);
    code(&o, 2);
    let r = text(&o);
    let (bb, cc) = (c.letter(1), c.letter(2));
    assert!(
        r.contains(&format!("mr: seat 0 (typed @1): `--word1 @1` gives letter {cc}, but seed 2, which derives its key, has letter {bb}; {POINTER}\n")),
        "{r}"
    );
}

#[test]
fn jf8_a_r2_remint_note_names_the_digest_check() {
    // PR 64 (1), §7 kit notes, review r249 M-2, r250 M-1: the re-mint note
    // tells the user to check the re-minted card with `mr verify --digest`,
    // the kit's digest filled in.
    let c = j2();
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    let card = c13::card_strings(&o);
    let (id, dg) = (
        c13::line_starting(&o, "set id: ")["set id: ".len()..].to_owned(),
        digest_of(&card),
    );
    assert!(
        t.contains(&format!("to re-mint this card if it is lost (`mr create` is deterministic: the same inputs give the same card, set id {id}; check the re-minted card with `mr verify MR1_CARD --network testnet --digest {dg}` before you use it: {dg} is this kit's digest, never the one the re-mint itself prints): ")),
        "{t}"
    );
}

#[test]
fn jf8_a_r2_moved_kit_remint_note_names_the_current_digest() {
    // PR 64 (1), review r250 M-1: on a moved kit the note names the current
    // set's digest, never the old set's.
    let old = {
        let mut c = c13::Cr::new("wsh(multi(2,@0,@1,@2))");
        c.owners = (0..3)
            .map(|j| mr_codec::corpus_m10a::SeedSpec::tag(j, "jf8r2old"))
            .collect();
        c
    };
    let o = old.run();
    code(&o, 0);
    let old_card = c13::card_strings(&o);
    let mut c = c13::Cr::new("wsh(multi(2,@0,@1,@2))");
    c.sibling = vec!["--sibling".into(), old_card.join(" ")];
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(t.contains("the order of a move from set "), "{t}");
    let card = c13::card_strings(&o);
    let (new, was) = (digest_of(&card), digest_of(&old_card));
    assert!(
        t.contains(&format!(
            "--digest {new}` before you use it: {new} is this kit's digest"
        )),
        "{t}"
    );
    assert!(
        !t.contains(&format!("--digest {was}` before you use it")),
        "{t}"
    );
}

#[test]
fn jf8_a_r2_kit_plates_with_typed_order_map_carry_the_digest_check() {
    // Kit plates bound by their stored number, the seeds and a map written
    // in the typed order: the off-path refusal is plain; the procedure
    // followed meets the map's tie refusal, plain too; with the kit notes'
    // map it mints the honest card (spec fold "Seat advice simplified").
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, kit) = j2_plates(&c);
    let by_stored = kit_by_stored(&c, &kit);
    let map = typed_order_map(&c);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let run = |bind: &[(u32, &String)], map: &str| {
        let mut a = with_keys(&c, bind);
        a.extend(["--seat-map".to_owned(), map.to_owned()]);
        mr(&a)
    };
    let o = run(&bind, &map);
    code(&o, 2);
    let t = text(&o);
    assert_plain(&t);
    let f = followed(&t, &card, &c, &bind);
    let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
    let o = run(&b, &map);
    code(&o, 2);
    let r = text(&o);
    assert!(r.contains("`--seat-map` says letter"), "{r}");
    assert!(r.contains(&format!("; {POINTER}")), "{r}");
    assert!(!r.contains("whichever"), "{r}");
    let o = run(&b, &c.seat_map());
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
}

#[test]
fn jf8_a_r2_right_map_after_a_wrong_remint_offers_no_ready_map() {
    // Kit plates re-minted at their stored number's path by the wrong
    // holder (each kit plate's holder exporting at the path of the number
    // it was bound by), the kit notes' map: the map's tie refusal offers no
    // map and no cause, only the seat, both letters and the pointer (spec
    // fold "Seat advice simplified").
    let c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    let (card, _, kit) = j2_plates(&c);
    let by_stored = kit_by_stored(&c, &kit);
    let bind: Vec<(u32, &String)> = (0..5u32).map(|i| (i, &by_stored[i as usize])).collect();
    let o = mr(&with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    // The wrong holder: the one whose kit plate was bound there.
    let b: Vec<(u32, String)> = (0..5u32)
        .map(|i| (i, plate_at(&card, &c, kit_seat(&c, i), &follow(&t, i))))
        .collect();
    let b: Vec<(u32, &String)> = b.iter().map(|(j, p)| (*j, p)).collect();
    let o = mr(&with_keys(&c, &b));
    code(&o, 2);
    let r = text(&o);
    assert!(r.contains("`--seat-map` says letter"), "{r}");
    assert!(r.contains(&format!("; {POINTER}")), "{r}");
    for gone in [
        "a map from your kit notes",
        "whichever",
        "either",
        "bind it there",
    ] {
        assert!(!r.contains(gone), "{gone}: {r}");
    }
}

// ---- PR 64 (7): R8-11's printed texts past slot 0's last epoch ---------------

/// A time card whose slot 0 has a path that spends within the short-delay
/// threshold (`older(1000)`, unit 1): units 0 (`pk(@0)`), 1, 2
/// (`after(1900000000)`), 3 (`after(1950000000)`).
const SOON_TIME_CARD: &str = "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(1000)),or_i(and_v(v:pkh(@2),after(1900000000)),and_v(v:pkh(@3),after(1950000000))))))";

/// `SOON_TIME_CARD` with row `keep off open off`: it switches off unit 1's
/// path, which spends soon at slot 0, opens unit 2 (an open row) and drops
/// the latest lock, so it outlives slot 0 (E_0 = 6, E_1 = 7).
fn soon_card() -> (c13::Cr, Vec<String>) {
    let f = scratch("jf8_r2_soon_rows", "keep off open off\n");
    let mut c = c13::Cr::new(SOON_TIME_CARD).table(&["--slots", &f]).with(&[
        "--delta-seconds",
        "31536000",
        "--open-slot",
    ]);
    c.tip = (916_000, 1_759_300_000);
    let o = c.run();
    code(&o, 0);
    let t = text(&o);
    assert!(t.contains("slot 0 ends at epoch 6"), "{t}");
    assert!(t.contains("slot 1 ends at epoch 7"), "{t}");
    (c.clone(), c13::card_strings(&o))
}

#[test]
fn jf8_a_r2_open_refusal_past_slot_0_prints_no_migrating_lines() {
    // PR 64 (7), §7 `address` (review r246 M-3): the open refusal's
    // migrating lines stop at slot 0's last valid epoch: past it slot 0 has
    // no member, so "at slot 0 that path spends" would be false.
    let (c, card) = soon_card();
    let keys: Vec<String> = (0..4u32).map(|j| format!("@{j}={}", c.record(j))).collect();
    let at = |e: &str| {
        let mut a = args("address", &card, &["--network", "testnet"]);
        a.extend(
            [
                "--epoch",
                e,
                "--slot",
                "1",
                "--index",
                "0",
                "--height",
                "916000",
                "--time",
                "1759300000",
                "--beyond-horizon",
                "--keys",
            ]
            .map(str::to_owned),
        );
        a.extend(keys.iter().cloned());
        text(&mr(&a))
    };
    let t = at("6");
    assert!(t.contains("slot 1, epoch 6: open"), "{t}");
    assert!(
        t.contains("if you are migrating: this row locked or switched off the path of @1"),
        "{t}"
    );
    let t = at("7");
    assert!(t.contains("slot 1, epoch 7: open"), "{t}");
    assert!(!t.contains("if you are migrating"), "{t}");
    assert!(!t.contains("rows that qualify"), "{t}");
}

#[test]
fn jf8_a_r2_current_open_row_past_slot_0_moves_to_a_new_set() {
    // PR 64 (7), §7 `current` (review r247 M-2, r248 N-1): an open row at an
    // epoch past slot 0's last valid epoch sends its funds to a new set, not
    // to slot 0, and prints no migrating lines.
    let (_, card) = soon_card();
    let run = |time: &str| {
        let mut a = args("current", &card, &["--network", "testnet"]);
        a.extend(
            [
                "--height",
                "916000",
                "--time",
                time,
                "--lead",
                "30d",
                "--slot",
                "1",
                "--beyond-horizon",
                "--accept-tip",
            ]
            .map(str::to_owned),
        );
        let o = mr(&a);
        code(&o, 0);
        text(&o)
    };
    let t = run("2050000000");
    assert!(
        t.contains("slot 1 is an open row at epoch 5: its funds migrate to slot 0 (§7a)"),
        "{t}"
    );
    let t = run("2100000000");
    assert!(
        t.contains("slot 1 is an open row at epoch 7, and slot 0 has no member here: move this row's funds to a new set (§7a 'Moving to a new set')"),
        "{t}"
    );
    assert!(!t.contains("migrate to slot 0"), "{t}");
    assert!(!t.contains("if you are migrating"), "{t}");
}

// ---- review r3 fold (E58 "Part A: re-check r3 fold") -------------------------

#[test]
fn jf8_a_r3_generic_off_path_refusal_on_a_template_out_of_order_carries_the_check() {
    // Review r3 M-2: the generic off-path refusal on a template typed out of
    // order (two keys moved off their typed paths, so not every off-path key
    // is at its typed number's path). Spec fold "Seat advice simplified":
    // it ends with the typed-order note and the seat-key pointer, like the
    // deferred one, naming no rebind.
    let mut c = j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, kit) = j2_plates(&c);
    let t2s = c.typed_to_stored();
    let typed_words = word1_args(&c, &|j| j);
    let mut moved: Vec<(u32, String)> = (0..5u32)
        .map(|j| (j, plate_at(&card, &c, j, &stored_path(t2s[&j]))))
        .collect();
    let (k0, k1) = (moved[0].1.clone(), moved[1].1.clone());
    moved[0].1 = k1;
    moved[1].1 = k0;
    let _ = kit;
    let b: Vec<(u32, &String)> = moved.iter().map(|(j, p)| (*j, p)).collect();
    let mut a = with_keys(&c, &b);
    a.extend(typed_words.iter().cloned());
    let o = mr(&a);
    code(&o, 2);
    let g = text(&o);
    assert!(g.contains("is at m/270028'/1'/"), "{g}");
    assert!(g.ends_with(&format!("{}\n", tail())), "{g}");
    assert!(!g.contains("bind it"), "{g}");
}
