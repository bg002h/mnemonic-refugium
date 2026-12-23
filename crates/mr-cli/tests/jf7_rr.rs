//! Journeys round 7 (phase JF7, errata E57): the whole-round review r1
//! fold (`design/agent-reports/whole-diff-mr-JF7-round-r1-A.md` and
//! `-B.md`). Each test is one TRACE row; the function name is the row's
//! name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use bitcoin::bip32::Fingerprint;
use m11_common::*;
use m12_common::{MULTI, seeds};
use m13a_common as c13;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// Another wallet's seeds' tag.
const OTHER: &str = "jf7-other-family";

/// `s` with its stderr and stdout, CRLF-normalised.
fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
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

/// `mr verify <fx's card> --network testnet <rest>`.
fn verify(fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    args("verify", &fx.strings(), &v)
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

/// `mr <verb> <card> <HAND> [--index 0] <rest>`.
fn hand_on(verb: &str, card: &[String], rest: &[&str]) -> Vec<String> {
    let mut v: Vec<&str> = HAND.to_vec();
    if verb == "address" {
        v.extend(["--index", "0"]);
    }
    v.extend_from_slice(rest);
    args(verb, card, &v)
}

// ---- A I-1: `--against` on a partly keyed card -------------------------

/// The qualified ending at seats @1 and @2 (A I-1).
const FP_ONLY_12: &str = "verify: passed, but the md1 card was compared at seats @1 and @2 by fingerprint only: the md1 card's xpubs there are not checked, since this card carries none; compare those seats' seat checks with their holders'";

/// A fully keyed md1 of `keys`' owners, stamped with `fx`'s fingerprints.
fn md1_stamped(fx: &Fx, keys: &Fx) -> String {
    let (mut d, _) = keys.clone().fully_keyed().descriptor();
    d.tlv.fingerprints = fx.descriptor().0.tlv.fingerprints.clone();
    mr_codec::card::md1_card(&d).expect("md1").strings.join(" ")
}

#[test]
fn jf7_rr_a_i1_against_forged_md1_on_partly_keyed_card_is_qualified() {
    // A I-1 (J8 `AG.UFP.forge` on a partly keyed card): a forged md1 with
    // the right xpub at @0, another wallet's at @1 and @2, stamped with the
    // card's fingerprints, ended the bare "verify: passed": the seat compared
    // by xpub hid the two compared by fingerprint alone.
    let fx = Fx::new(MULTI).keyed(&[0]);
    let mut o = fx.clone();
    o.owners = (0..3u8)
        .map(|i| {
            if i == 0 {
                fx.owners[0].clone()
            } else {
                other(i, OTHER)
            }
        })
        .collect();
    let md1 = md1_stamped(&fx, &o);
    let r = mr(&verify(&fx, &["--against", &md1]));
    code(&r, 0);
    assert_eq!(last_line(&r), FP_ONLY_12, "{}", all(&r));
}

#[test]
fn jf7_rr_a_i1_against_honest_md1_on_partly_keyed_card_is_qualified() {
    // A I-1: the honest md1 gets the same qualification, since its xpubs at
    // @1 and @2 are not checked either: the run cannot tell it from the
    // forged one.
    let fx = Fx::new(MULTI).keyed(&[0]);
    let md1 = md1_stamped(&fx, &fx);
    let r = mr(&verify(&fx, &["--against", &md1]));
    code(&r, 0);
    assert_eq!(last_line(&r), FP_ONLY_12, "{}", all(&r));
}

// ---- A N-3: the parentage form keeps `--against`'s qualification -------

/// The hot device's name, `create`'s question.
const DEVICE: &str = "Alice's phone\n";

/// Child 24/`i` of `parent`.
fn child_of(parent: &mr_codec::seeds::Seed, i: u32) -> mr_codec::seeds::Seed {
    parent
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .expect("child")
}

/// A hot card whose hot seat @0 is a child of seed A and whose cold seat
/// @1 seed A fills too (seat @2: letter C), minted in seed mode.
const T3: &str = "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1260000))))";

/// The `create` of [`T3`]: hot seat @0, seed A at @1.
fn t3() -> c13::Cr {
    let mut c = c13::Cr::new(T3);
    c.owners[1] = SeedSpec::tag(0, c13::TAG);
    c.hot_seat(0)
}

/// The hot child's index, read from `create`'s output.
fn child_index(o: &std::process::Output) -> u32 {
    let t = all(o);
    let at = t.find("child 24/").expect("child") + "child 24/".len();
    t[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("index")
}

/// The hot child's `--hot-key` records: its four accounts and seat `path`.
fn hot_keys(child: &mr_codec::seeds::Seed, path: &str) -> Vec<String> {
    let coin = Network::Testnet.coin_type();
    [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([path.to_owned()])
        .map(|p| c13::record_of(child, &p, Network::Testnet))
        .collect()
}

/// [`t3`] minted in seed mode: the card, the child index and the child.
fn t3_card() -> (c13::Cr, Vec<String>, u32, mr_codec::seeds::Seed) {
    let c = t3().seeds_of(&[1, 2]).with(&[
        "--delta-blocks",
        "52560",
        "--hot",
        "@0",
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
    ]);
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let i = child_index(&o);
    let bare = SeedSpec::tag(0, c13::TAG).seed().expect("seed");
    (c.clone(), c13::card_strings(&o), i, child_of(&bare, i))
}

/// `verify`'s parentage form on [`t3_card`], seeds A and C given, `rest`
/// after.
fn t3_parentage(rest: &[String]) -> std::process::Output {
    let (c, card, i, child) = t3_card();
    let s = seeds_arg(&[&c.owners[1], &c.owners[2]]);
    let mut v = args("verify", &card, &["--network", "testnet", "--seeds", &s]);
    v.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    v.extend(hot_keys(&child, &c.path(0)));
    v.extend(["--hot-parent-passphrase", "no", "--first-hot-child", "A"].map(str::to_owned));
    v.extend(rest.iter().cloned());
    mr(&v)
}

#[test]
fn jf7_rr_a_n3_parentage_form_warns_the_against_qualification() {
    // A N-3: the parentage form kept only `check_against(..)?.0`, so an md1
    // compared by template and origin paths alone passed its (0, 0) check
    // with no word of it. The qualification is a warning there: the run's
    // last line is the parentage pass.
    let (_, card, _, _) = t3_card();
    let cd = mr_codec::chunked::decode_strings(&card, Network::Testnet).expect("card");
    let mut d = cd.descriptor().clone();
    d.tlv.fingerprints = None;
    d.tlv.pubkeys = None;
    let md1 = mr_codec::card::md1_card(&d).expect("md1").strings.join(" ");
    let o = t3_parentage(&["--against".to_owned(), md1]);
    code(&o, 0);
    assert!(
        err(&o).contains("warning: the md1 card was compared by template and origin paths only: no seat has a fingerprint or xpub on both sides, so any wallet of this template matches"),
        "{}",
        all(&o)
    );
    assert!(
        last_line(&o).starts_with("verify: passed for hot child 24/"),
        "{}",
        all(&o)
    );
}

// ---- B I1: closed heirs' kits on a `--no-fingerprints` card ------------

/// The notes of kit `name` (its indented lines).
fn kit_lines(o: &std::process::Output, name: &str) -> String {
    text(o)
        .lines()
        .skip_while(|l| !l.starts_with(&format!("kit {name} (")))
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The owner-heir `--no-fingerprints` set with heir bob's card mode `mode`.
fn nofp_heir(mode: &str, extra_roles: &[&str]) -> std::process::Output {
    let mut roles = vec!["alice=creator:A", "bob=heir:B"];
    roles.extend_from_slice(extra_roles);
    let hc = format!("bob={mode}");
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&roles)
        .seeds_of(&[0, 1])
        .with(&["--no-fingerprints", "--heir-card", &hc])
        .run();
    code(&o, 0);
    o
}

/// The cardless seat-key check (spec §5c *Heir card modes*).
const SEAT_LINES_CHECK: &str = "`mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED)";

#[test]
fn jf7_rr_b_i1_sealed_heir_kit_never_sends_the_heir_into_the_bag() {
    // B I1: a sealed heir's kit, outside the bag, told the heir to run `mr
    // verify MR1_CARD … --keys THEIR_KIT_MK1_PLATES "THEIR_DEVICE_RECORD"`,
    // which needs the card and plates sealed in the bag. Spec §7 `verify`:
    // a sealed or executor-mode heir's kit names the cardless
    // `--seat-lines` run instead.
    let o = nofp_heir("sealed", &[]);
    let bob = kit_lines(&o, "bob");
    let notes: String = bob
        .lines()
        .filter(|l| l.starts_with("    "))
        .collect::<Vec<_>>()
        .join("\n");
    for bad in [
        "MR1_CARD",
        "THEIR_KIT_MK1_PLATES",
        "THEIR_DEVICE_RECORD",
        "this kit's mk1 plates",
    ] {
        assert!(!notes.contains(bad), "{bad}:\n{bob}");
    }
    assert!(notes.contains(SEAT_LINES_CHECK), "{bob}");
    assert!(notes.contains("without opening the bag"), "{bob}");
}

#[test]
fn jf7_rr_b_i1_executor_heir_kit_names_no_plates_it_lacks() {
    // B I1: an executor-mode heir's kit ("mk1 plates: none", "card: none")
    // referred to "this kit's mk1 plates" and a check on the card.
    let o = nofp_heir("executor:carol", &["carol=helper"]);
    let bob = kit_lines(&o, "bob");
    assert!(bob.contains("mk1 plates: none"), "{bob}");
    for bad in [
        "THEIR_KIT_MK1_PLATES",
        "THEIR_DEVICE_RECORD",
        "this kit's mk1 plates",
    ] {
        assert!(!bob.contains(bad), "{bad}:\n{bob}");
    }
    assert!(bob.contains(SEAT_LINES_CHECK), "{bob}");
    assert!(!bob.contains("without opening the bag"), "{bob}");
}

// ---- B M1: the swapped id is this card's other id -----------------------

#[test]
fn jf7_rr_b_m1_swapped_ids_never_say_not_that_card() {
    // B M1: the swapped-id branch kept "this card is not that set" (and
    // "this is not that engraving") of the user's own card.
    let fx = Fx::new(MULTI);
    let (set_id, digest) = (fx.card().set_id().to_hex(), fx.card().digest().to_hex());
    let o = mr(&verify(&fx, &["--set-id", &digest]));
    code(&o, 1);
    let t = text(&o);
    assert!(
        t.contains(&format!(
            "the set id is {set_id}, not {digest}: {digest} is this card's digest, not its set id: give it with `--digest`"
        )),
        "{t}"
    );
    assert!(!t.contains("this card is not that set"), "{t}");
    let o = mr(&verify(&fx, &["--digest", &set_id]));
    code(&o, 1);
    let t = text(&o);
    assert!(
        t.contains(&format!(
            "the card digest is {digest}, not {set_id}: {set_id} is this card's set id, not its digest: give it with `--set-id`"
        )),
        "{t}"
    );
    assert!(!t.contains("this is not that engraving"), "{t}");
}

// ---- B M2: R7-19 when this card proves the parent ----------------------

/// A cold owner-heir card whose seat @0 (letter A) is seed A with a
/// passphrase: another seed of letter A, by fingerprint.
fn cold_with_passphrase() -> String {
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, c13::TAG, "jf7-pass");
    let o = cold.run();
    code(&o, 0);
    c13::card_strings(&o).join(" ")
}

#[test]
fn jf7_rr_b_m2_parentage_form_no_passphrase_warning_when_this_card_proves_the_parent() {
    // B M2: seed A, given with no passphrase, fills this card's seat @1 of
    // letter A, so this card proves it is seed A as given; a given card's
    // seat of letter A with another fingerprint is another seed. The R7-19
    // warning told the user to add a passphrase.
    let o = t3_parentage(&["--sibling".to_owned(), cold_with_passphrase()]);
    code(&o, 0);
    let t = text(&o);
    assert!(!t.contains("its passphrase is missing"), "{t}");
    assert!(t.contains("verify: passed for hot child"), "{t}");
}

#[test]
fn jf7_rr_b_m2_hot_record_no_passphrase_warning_when_this_card_proves_the_parent() {
    // B M2, the record route: this card's seat @1 has letter A and the
    // fingerprint `--hot-parent-fp` gives (seed A with no passphrase), so a
    // given card's seat of letter A with another fingerprint is another
    // seed, as the run's own "which is another seed" warning says.
    let bare = SeedSpec::tag(0, c13::TAG).seed().expect("seed");
    let i = 1;
    let child = child_of(&bare, i);
    let mut c = t3().roles(&["alice=creator:A,C,hot"]);
    c.seat_map_off = false;
    c.letter_over.insert(0, (b'A' + child.letter()) as char);
    let w1 = child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let mut a: Vec<String> = [
        "--delta-blocks",
        "52560",
        "--hot",
        "@0",
        "--hot-child",
        "A:24",
        "--first-hot-child",
        "A",
        "--hot-record",
    ]
    .map(str::to_owned)
    .to_vec();
    a.push(format!("A/24/{i}={w1}"));
    a.push("--hot-key".to_owned());
    a.extend(hot_keys(&child, &c.path(0)));
    a.extend([
        "--hot-parent-passphrase".to_owned(),
        "no".to_owned(),
        "--hot-parent-fp".to_owned(),
        bare.master_fingerprint().to_string(),
    ]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let mut c = c.with(&refs);
    c.sibling = vec!["--sibling".into(), cold_with_passphrase()];
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let t = text(&o);
    assert!(!t.contains("its passphrase is missing"), "{t}");
    assert!(t.contains("which is another seed"), "{t}");
}

// ---- B M5: a whole line of a `--no-fingerprints` card ------------------

#[test]
fn jf7_rr_b_m5_cut_line_text_names_no_fingerprints_cards() {
    // B M5: a `--no-fingerprints` card's seat-key line is whole without a
    // fingerprint; given where no card supplies `00000000`, it was refused
    // as cut, "copy the whole line, which ends `, fingerprint` …", sending
    // the user after characters that do not exist.
    let fx = Fx::new(MULTI);
    let seed = fx.owners[1].seed().expect("seed");
    let path = fx.path(1);
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let line = mr_codec::seatkey::line_text(
        1,
        &format!("letter {}", (b'A' + seed.letter()) as char),
        &path.to_string(),
        &xpub,
        None,
    );
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.extend([fx.plate(0), format!("@1={line}")]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("this line has no fingerprint"), "{t}");
    assert!(
        t.contains("a card made with `--no-fingerprints` prints its seat-key lines without one"),
        "{t}"
    );
}

// ---- A M-1: the missing-seat refusal's ready `mk encode` line ----------

#[test]
fn jf7_rr_a_m1_missing_seat_mint_line_says_compare_first() {
    // A M-1: the missing-seat refusal offered "or mint it from the record:
    // `mk encode … --origin-fingerprint <the card's>`" for a record nothing
    // ties to this wallet (R7-1(c): no remedy stamps the card's fingerprint
    // on an unverified xpub without the comparison first).
    let c = c13::Cr::preset("owner-heir")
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
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    let cd = mr_codec::chunked::decode_strings(&card, Network::Testnet).expect("card");
    let fp0 = cd
        .descriptor()
        .tlv
        .fingerprints
        .as_ref()
        .and_then(|v| v.iter().find(|(j, _)| *j == 0).map(|(_, f)| *f))
        .expect("fp");
    let fp0 = Fingerprint::from(fp0);
    let path = c.path(0);
    let attacker = other(0, OTHER)
        .seed()
        .expect("seed")
        .xpub_at(&path.parse().expect("path"), Network::Testnet)
        .expect("xpub");
    let rec = format!("[{fp0}/{}]{attacker}", path.trim_start_matches("m/"));
    let s = seeds_arg(&[&c.owners[1]]);
    let o = mr(&hand_on("address", &card, &["--seeds", &s, "--keys", &rec]));
    code(&o, 2);
    let t = text(&o);
    assert!(t.contains("no seed and no plate"), "{t}");
    assert!(!t.contains("or mint it from the record: `mk encode"), "{t}");
    assert!(
        t.contains("or, once its seat check matches the seat holder's (a plate minted from a record is only filled: nothing on this card ties its key to this wallet), mint it from the record: `mk encode"),
        "{t}"
    );
}

// ---- round r2 M-1: the wrong-seed refusal's mint line ------------------

#[test]
fn jf7_rr2_m1_wrong_seed_refusal_offers_the_mint_line_only_after_the_comparison() {
    // Round r2 M-1 (the twin of round r1 A M-1): seat @1's given seed has
    // the letter but not the card's fingerprint, and a record at seat @1's
    // path carries the card's fingerprint and an attacker's xpub. The
    // refusal offered "or mint it: `mk encode … --origin-fingerprint <the
    // card's>`" for that unchecked xpub, with no word that a plate minted
    // from a record is only filled. Both refusals now say the comparison
    // comes first (R7-1(c)).
    let fx = Fx::new(MULTI);
    let wrong = other(1, OTHER);
    let s = seeds_arg(&[&fx.owners[0], &wrong]);
    let fp1 = fx.owners[1].seed().expect("seed").master_fingerprint();
    let path = fx.path(1);
    let attacker = other(2, OTHER)
        .seed()
        .expect("seed")
        .xpub_at(&path, Network::Testnet)
        .expect("xpub");
    let rec = format!(
        "[{fp1}/{}]{attacker}",
        path.to_string().trim_start_matches("m/")
    );
    let (p2, sc2) = (fx.plate(2), fx.seat_check(2));
    for verb in ["member", "address"] {
        let o = mr(&hand_on(
            verb,
            &fx.strings(),
            &["--seeds", &s, "--keys", &rec, &p2, "--seat-check", &sc2],
        ));
        code(&o, 1);
        let t = text(&o);
        assert!(
            t.contains("seat @1, letter B: no given seed has its fingerprint"),
            "{verb}: {t}"
        );
        assert!(!t.contains(", or mint it: `mk encode"), "{verb}: {t}");
        assert!(
            t.contains(", or, once its seat check matches the seat holder's (a plate minted from a record is only filled: nothing on this card ties its key to this wallet), mint it: `mk encode"),
            "{verb}: {t}"
        );
    }
}

// ---- A N-4: a record with a seed's fingerprint and another key ---------

#[test]
fn jf7_rr_a_n4_member_address_refuse_a_record_with_the_seeds_fingerprint_and_another_key() {
    // A N-4: at a seat a seed fills, a record with that seed's fingerprint
    // and another xpub was ignored by `member` and `address` and refused by
    // `verify` ("have the same master fingerprint but give different keys").
    // They refuse it as `verify` does.
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0, 1]);
    let fp1 = fx.owners[1].seed().expect("seed").master_fingerprint();
    let path = fx.path(1);
    let stranger = other(1, OTHER)
        .seed()
        .expect("seed")
        .xpub_at(&path, Network::Testnet)
        .expect("xpub");
    let rec = format!(
        "[{fp1}/{}]{stranger}",
        path.to_string().trim_start_matches("m/")
    );
    let (p2, sc2) = (fx.plate(2), fx.seat_check(2));
    for verb in ["member", "address"] {
        let o = mr(&hand_on(
            verb,
            &fx.strings(),
            &["--seeds", &s, "--keys", &rec, &p2, "--seat-check", &sc2],
        ));
        code(&o, 1);
        let t = text(&o);
        assert!(
            t.contains(&format!(
                "seed 2 and record 1 have the same master fingerprint {fp1} but give different keys"
            )),
            "{verb}: {t}"
        );
    }
    // The seat's own record: confirmed, no refusal.
    let o = mr(&hand_on(
        "member",
        &fx.strings(),
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.record(1),
            &p2,
            "--seat-check",
            &sc2,
        ],
    ));
    code(&o, 0);
}

// ---- B Nits ------------------------------------------------------------

#[test]
fn jf7_rr_b_n1_missing_hot_seat_names_no_other_verb() {
    // B N1: the missing-hot-seat refusal said "(`member` takes none)" in
    // `address` and `verify` too.
    let c = c13::Cr::preset("owner-heir")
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
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = seeds_arg(&[&c.owners[1]]);
    let o = mr(&hand_on("address", &card, &["--seeds", &s]));
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("or its parent seed (with `--passphrase-stdin N` if it has a passphrase)"),
        "{t}"
    );
    assert!(!t.contains("`member` takes none"), "{t}");
}

#[test]
fn jf7_rr_b_n4_bad_character_place_says_separators_are_not_counted() {
    // B N4: the place is counted with the plate's spaces and hyphens
    // dropped, and the text did not say so.
    let fx = Fx::new(MULTI);
    let p = fx.plate(0);
    let (s1, s2) = p.split_once(' ').expect("two strings");
    let mut v: Vec<char> = s2.chars().collect();
    v[8] = 'b';
    let bad = format!("{s1} {}", v.into_iter().collect::<String>());
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.extend([bad, fx.plate(1)]);
    let o = mr(&a);
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("character 9 (counting `mk1`, not counting spaces or hyphens) is not in the codex32 alphabet"),
        "{t}"
    );
}
