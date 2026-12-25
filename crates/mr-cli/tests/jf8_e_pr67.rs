//! JF8 Part E, spec PR 67's build (errata E58 "Part E: spec PR 67 build"):
//! the Build impact of §4 "Journeys round 8 build: the build's spec items"
//! (spec PR 67; the build-impact note at `fd6194f7`,
//! `design/agent-reports/journeys-r8/spec-pr67-build-impact.md`), as spec
//! PR 69 amends its texts: items (4), (10) and the changes it keeps, (12),
//! (13), (14) and (15). Items (8) and (11), and the rest of (10) and (14),
//! are re-pinned rows of the files that pinned them (the Build impact names
//! each). Each test is one TRACE row; the function name is the row's name.
//!
//! Every printed command a row's advice gives is run (`mk encode` through
//! [`jf8_b_advice::follow`], `mr` as printed). Every seed is a public test
//! seed; no test prints a seed word.

use crate::jf8_b_advice;
use crate::jf8_pr63;
use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use bitcoin::bip32::Fingerprint;
use m11_common::*;
use m13a_common as c13;
use m13b_common::Up;
use mr_codec::Network;

/// stdout and stderr, CRLF-normalised.
fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The (0, 0) stub `mr decode` prints for a testnet card (the kit-plate
/// lines' S).
pub fn stub_of(card: &[String]) -> String {
    jf8_b_advice::decode_stub(card)
}

/// The creator `creator`'s bag step for heir `heir` (the line that starts
/// "heir <heir>'s bag:").
fn bag_step(o: &Output, heir: &str) -> String {
    let head = format!("heir {heir}'s bag:");
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no bag step: {}", text(o)))
        .to_owned()
}

/// The kit mk1 plate of seat `i`, minted by running its printed line.
fn kit_plate(o: &Output, i: u8) -> String {
    let l = c13::line_starting(o, &format!("kit mk1 plate for seat @{i}: "));
    let at = l.find("`mk encode ").expect("mk encode") + 1;
    let cmd = &l[at..at + l[at..].find('`').expect("`")];
    jf8_b_advice::follow(cmd, "")
}

// ---- (4) the rerun tail in `member` and `address` ---------------------------

/// The wrong-network run of `verb` ([`jf8_pr63::slip`]): its stderr names
/// the rerun once, on the run's own line.
fn names_the_rerun_once(verb: &str, extra: &[&str]) {
    let o = jf8_pr63::slip(verb, extra);
    code(&o, 2);
    let e = err(&o);
    assert_eq!(e.matches(jf8_pr63::RERUN_TEST).count(), 1, "{verb}: {e}");
    assert!(
        e.contains(&format!(
            "warning: these plates are for a test network; {}",
            jf8_pr63::RERUN_TEST
        )),
        "{verb}: {e}"
    );
    assert!(
        e.contains("plate 1 at m/270028'/1'/0' is this seat's path on a test network"),
        "{verb}: {e}"
    );
}

#[test]
fn jf8_e_pr67_4_member_for_spend_names_the_rerun_once() {
    // Spec §7 `--network` (spec PR 67 (4), ST-B2): `member --for-spend`
    // prints the rerun line, so its seats' refusal drops the tail.
    names_the_rerun_once("member", &["--epoch", "1", "--slot", "0", "--for-spend"]);
}

#[test]
fn jf8_e_pr67_4_plain_member_names_the_rerun_once() {
    // The fixture's tip is a test chain's, which mainnet's tip check
    // refuses: `--accept-tip` takes it, so the run reaches the seats.
    names_the_rerun_once("member", &["--epoch", "1", "--slot", "0", "--accept-tip"]);
}

#[test]
fn jf8_e_pr67_4_address_names_the_rerun_once() {
    names_the_rerun_once(
        "address",
        &[
            "--epoch",
            "1",
            "--slot",
            "0",
            "--index",
            "0",
            "--accept-tip",
        ],
    );
}

#[test]
fn jf8_e_pr67_4_the_rerun_followed_hands_out() {
    // The one rerun line, followed (`--network testnet`): `member
    // --for-spend` hands out.
    let o = jf8_pr63::slip(
        "member",
        &[
            "--epoch",
            "1",
            "--slot",
            "0",
            "--for-spend",
            "--network",
            "testnet",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    lacks(&o, jf8_pr63::RERUN_TEST);
}

// ---- (10) the mixed md1 refused; the changes it keeps ----------------------

#[test]
fn jf8_e_pr67_10_mixed_md1_refused_naming_its_seats_before_any_line() {
    // Spec §5c *Fingerprints on every card*, §7 `upgrade`'s order of
    // admission (spec PR 67 (10), ruled "Refuse mixed md1"): an md1 whose
    // Fingerprints TLV declares a fingerprint for seat @1 only is refused,
    // naming seats @0 and @2, before any line is printed.
    let mut u = Up::new(m13b_common::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"])
        .fully_keyed();
    u.fp_over.insert(0, None);
    u.fp_over.insert(2, None);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "mr: the md1's Fingerprints TLV declares no fingerprint for seats @0 and @2: `upgrade` keeps an md1's fingerprints, so it takes an md1 that declares one for every seat or one without the TLV (it declares one for seat @1): {POINTER}"
        ),
    );
    // Re-pinned by JF8 Part F's A2 fold (review A2 I-1, owner ruling
    // "Simplify first"): a plain refusal, no md route and no `FP_i`.
    lacks(&o, "md encode");
    lacks(&o, "--fingerprint @");
    lacks(&o, "FP_");
    assert!(out(&o).trim().is_empty(), "{}", out(&o));
}

#[test]
fn jf8_e_pr67_10_full_and_tlv_free_md1_issued() {
    // An md1 that declares every seat's fingerprint, and one without the
    // TLV (`upgrade` adds it from the given keys), each issue.
    let u = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    code(&u.run(), 0);
    let mut v = u.clone();
    v.md1_fps = false;
    v.keys_for_keyed = vec![0, 1];
    code(&v.run(), 0);
}

/// `u` with seat @0's seed given: seat @1's letter is the only one typed.
fn seat0_seeded(u: Up) -> Up {
    let s = seeds_arg(&[&u.owners[0]]);
    u.with(&["--seeds", &s])
}

/// Z1: the md1 keys seat @0 only, declares `00000000` for seat @1, whose
/// record is written with `00000000`.
fn z1() -> Up {
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.keyed = vec![0];
    u.fp_over.insert(1, Some([0; 4]));
    let r = format!("[00000000/{}]{}", u.path(1), u.xpub(1));
    u.record_over.insert(1, r);
    u
}

#[test]
fn jf8_e_pr67_10_zero_seat_typed_letter_refused_with_or_without_word1() {
    // Spec §5c (spec PR 67 (10)'s kept changes, PR 69 (1)): on a card with
    // the TLV, at a seat it declares `00000000` for and does not key, a
    // typed letter no given seed checks is refused without
    // `--accept-typed-letter`, `--word1 @1` given or not.
    let tail = "): on this card a wrong letter cannot be corrected at recovery; give its seed, or pass `--accept-typed-letter @1`";
    let o = seat0_seeded(z1()).run();
    code(&o, 8);
    assert!(text(&o).contains(tail), "{}", text(&o));
    let w = mr_codec::seeds::block_bounds(1).0;
    let o = seat0_seeded(z1())
        .with(&["--word1", &format!("@1={w}")])
        .run();
    code(&o, 8);
    assert!(text(&o).contains(tail), "{}", text(&o));
    // Followed: the consent issues, the line saying why it is needed.
    let o = seat0_seeded(z1())
        .with(&["--accept-typed-letter", "@1"])
        .run();
    code(&o, 0);
    has(
        &o,
        "; on this card a wrong letter cannot be corrected at recovery",
    );
    // A seat declaring a real fingerprint still needs no consent.
    let mut f = z1();
    f.fp_over.clear();
    f.record_over.clear();
    code(&seat0_seeded(f).run(), 0);
}

#[test]
fn jf8_e_pr67_10_zero_seat_checked_by_its_seed_remint_note_names_the_consent() {
    // Sibling of the kept change (JF8 Part E sweep): a `00000000` seat whose
    // letter a given seed checked needs the consent in a re-mint without
    // that seed, so the re-mint note names it, as on a card without
    // fingerprints; followed (the run without the seed, with the consent),
    // the card is the same.
    let s = seeds_arg(&[&z1().owners[1]]);
    let o = z1().with(&["--seeds", &s]).run();
    code(&o, 0);
    has(
        &o,
        "`--accept-typed-letter @1` (this run checked seat @1's letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again)",
    );
    // Seat @0's letter is typed there too (errata E139).
    let again = z1().accept_letters().run();
    code(&again, 0);
    assert_eq!(
        c13::line_starting(&again, "card digest: "),
        c13::line_starting(&o, "card digest: ")
    );
    // Without it, refused.
    code(&z1().no_consent().run(), 8);
}

#[test]
fn jf8_e_pr67_10_zero_seat_consent_is_not_said_to_change_nothing() {
    // Spec §7 `create` (review r258 M-5): "this card carries fingerprints,
    // …" is not printed at a seat declaring `00000000`: there the consent
    // is needed, and taken.
    let o = seat0_seeded(z1())
        .with(&["--accept-typed-letter", "@1"])
        .run();
    code(&o, 0);
    lacks(
        &o,
        "this card carries fingerprints, so a wrong letter of seat @1",
    );
    lacks(&o, "`--accept-typed-letter @1`: ");
}

#[test]
fn jf8_e_pr67_10_keyed_zero_seat_consent_says_the_card_carries_its_xpub() {
    // Spec §7 `create` (review r258 M-2): a seat the card keys and declares
    // `00000000` for, on a card with the TLV, is seated by its xpub, so the
    // consent changes nothing, and says so.
    let mut u = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    u.fp_over.insert(1, Some([0; 4]));
    let o = seat0_seeded(u).with(&["--accept-typed-letter", "@1"]).run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @1`: the card carries seat @1's xpub, which seats its seed whatever its letter; the flag changes nothing",
    );
    lacks(
        &o,
        "this card carries fingerprints, so a wrong letter of seat @1",
    );
}

#[test]
fn jf8_e_pr67_10_nofp_keyed_seat_consent_is_taken() {
    // Review r259 M-2: on a `--no-fingerprints` card the consent is needed
    // at a keyed seat too, and taken with no "changes nothing".
    let mut u = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed()
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ]);
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    lacks(&o, "the flag changes nothing");
    // Without it, refused.
    let mut v = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed()
        .with(&["--no-fingerprints", "--accept-typed-letter", "@0"]);
    v.md1_fps = false;
    let o = v.run();
    code(&o, 8);
    has(&o, "or pass `--accept-typed-letter @1`");
}

#[test]
fn jf8_e_pr67_10_nofp_cosigner_check_line_ends_in_seat_checks_and_followed_passes() {
    // Spec §5c (review r258 M-6, r260 M-7): on a `--no-fingerprints` card a
    // co-signer's own-seat check line ends in THEIR_KIT_SEAT_CHECKS, the
    // record printed only where the kit gives no value; followed, it passes.
    let c = c13::Cr::new(c13::MULTI)
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let t = out(&o).replace("\r\n", "\n");
    let bob: Vec<&str> = {
        let mut inside = false;
        let mut v = Vec::new();
        for l in t.lines() {
            if l.starts_with("kit bob (") {
                inside = true;
                continue;
            }
            if inside && !l.starts_with(' ') {
                break;
            }
            if inside {
                v.push(l.trim());
            }
        }
        v
    };
    let line = bob
        .iter()
        .find(|l| l.starts_with("your check: "))
        .unwrap_or_else(|| panic!("{bob:?}"));
    assert_eq!(
        *line,
        "your check: `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD being this card's strings, THEIR_OWN_SEED your seed's words or its ms1 plate, THEIR_KIT_MK1_PLATES this kit's mk1 plates (one quoted value each) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag"
    );
    let values: Vec<String> = bob
        .iter()
        .filter_map(|l| {
            let at = l.find("`--seat-check ")? + "`--seat-check ".len();
            Some(l[at..at + l[at..].find('`')?].to_owned())
        })
        .collect();
    assert!(!values.is_empty(), "{bob:?}");
    let cmd = &line[line.find('`').expect("`") + 1..];
    let cmd = &cmd[..cmd.find('`').expect("`")];
    let mut v: Vec<String> = Vec::new();
    for w in crate::jf8_pr64::sh_words(cmd)
        .expect("words")
        .iter()
        .skip(1)
    {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            "-" if v.last().map(String::as_str) == Some("--seeds") => {
                v.push(seeds_arg(&[&c.owners[1]]));
            }
            "THEIR_KIT_MK1_PLATES" => v.extend([kit_plate(&o, 0), kit_plate(&o, 2)]),
            "THEIR_KIT_SEAT_CHECKS" => {
                for x in &values {
                    v.extend(["--seat-check".to_owned(), x.clone()]);
                }
            }
            other => v.push(other.to_owned()),
        }
    }
    let r = mr(&v);
    assert_eq!(r.status.code(), Some(0), "{}", text(&r));
    has(&r, "verify: passed");
}

// ---- (12) the smaller unit -------------------------------------------------------

/// `current` on `fx` at `tip` (testnet).
fn current_at(fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let mut a = args("current", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        "testnet".to_owned(),
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

#[test]
fn jf8_e_pr67_12_years_min_lead_under_a_tenth_reads_days_and_given_back_answers() {
    // Spec §7 `current` (spec PR 67 (12), ST-B10): `--min-lead 1y` where
    // e_hi's lead is 25 days, under 0.1 years: <N> is printed in whole days,
    // not "less than 0.1 years", and given back it answers.
    let fx = Fx::new(c13::OH).rows(&["keep shift:-12"]);
    let tip = (1_256_000, TIP.1 + (1_256_000 - TIP.0) * 600);
    let o = current_at(
        &fx,
        tip,
        &["--lead", "1d", "--slot", "1", "--min-lead", "1y"],
    );
    code(&o, 8);
    has(
        &o,
        "mr: within the heir's scan this slot gives no lead of `--min-lead` 1.0y (the longest is 25d): move to a new set, or give the `--min-lead` you meant",
    );
    lacks(&o, "less than 0.1 years");
    let back = current_at(
        &fx,
        tip,
        &["--lead", "1d", "--slot", "1", "--min-lead", "25d"],
    );
    assert_eq!(back.status.code(), Some(0), "{}", text(&back));
}

// ---- (13) `upgrade`'s "has no key" -------------------------------------------------

#[test]
fn jf8_e_pr67_13_has_no_key_names_plate_or_record_and_followed_issues() {
    // Spec §7 `upgrade` (spec PR 67 (13), review r1 N-5): KEY is an mk1
    // plate or the `[fingerprint/path]xpub` record its signer exports at the
    // seat's path, with and without `--seeds`; a bare xpub is refused as
    // before; the record the text names, followed, issues.
    let mut u = Up::new(m13b_common::OH);
    u.no_key = vec![1];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "mr: @1 has no key: the md1 card carries no xpub for it, so give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/48'/1'/1'/2'; `mr` never generates a seed",
    );
    let s = seeds_arg(&[&u.owners[1]]);
    let w = u.clone().with(&["--seeds", &s]);
    let o = w.run();
    code(&o, 2);
    has(
        &o,
        "mr: @1 has no key: the md1 card carries no xpub for it, so give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/48'/1'/1'/2'; a seed given in `--seeds` checks a key's letter and supplies no key: `upgrade` keeps the md1's keys\n",
    );
    // A bare xpub, as the old text asked: refused for want of its origin.
    let mut b = Up::new(m13b_common::OH);
    b.record_over.insert(1, b.xpub(1).to_string());
    let o = b.run();
    code(&o, 2);
    // The text followed: the signer's record, and the mk1 plate.
    let mut r = Up::new(m13b_common::OH);
    r.record_over.insert(1, r.record(1));
    code(&r.run(), 0);
    let mut p = Up::new(m13b_common::OH);
    p.record_over.insert(1, p.plate(1, true));
    code(&p.run(), 0);
}

// ---- (14) and (15) the bag step's stub and FP -------------------------------

#[test]
fn jf8_e_pr67_14_bag_step_carries_the_stub_on_create_and_upgrade_cards() {
    // Spec §5c bag step (spec PR 67 (14)): the route's and the `upgrade`
    // clause's commands carry the (0, 0) stub filled in, as the kit-plate
    // lines' S; "STUB" and "STUB the (0, 0) stub `mr decode` prints" go.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
        .run();
    code(&o, 0);
    let stub = stub_of(&c13::card_strings(&o));
    let bag = bag_step(&o, "carol");
    assert!(bag.contains(&format!("--policy-id-stub {stub}`")), "{bag}");
    assert!(!bag.contains("STUB"), "{bag}");
    let kit = c13::line_starting(&o, "kit mk1 plate for seat @2: ");
    assert!(kit.contains(&format!("--policy-id-stub {stub}")), "{kit}");
    let o = Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .fully_keyed()
        .run();
    code(&o, 0);
    let stub = stub_of(&c13::card_strings(&o));
    let bag = bag_step(&o, "bob");
    assert_eq!(
        bag.matches(&format!("--policy-id-stub {stub}`")).count(),
        3,
        "{bag}"
    );
    assert!(!bag.contains("STUB"), "{bag}");
}

/// The route's `mk encode` command (the first backticked span of the bag
/// step) filled in from a seed's signer record `[fp/path]xpub` and `fp`,
/// as the gloss says: XPUB and PATH from the record, FP the filled-in value.
fn follow_route(bag: &str, record: &str, fp: Fingerprint) -> String {
    let at = bag.find("`mk encode --xpub XPUB").expect("route") + 1;
    let cmd = &bag[at..at + bag[at..].find('`').expect("`")];
    let close = record.find(']').expect("]");
    let path = &record[record.find('/').expect("/") + 1..close];
    let xpub = &record[close + 1..];
    let filled = cmd
        .replace("XPUB", xpub)
        .replace("FP", &fp.to_string())
        .replace("PATH", path);
    jf8_b_advice::follow(&filled, "")
}

#[test]
fn jf8_e_pr67_15_route_fp_is_the_cards_zero_and_followed_passes_verify() {
    // Spec §5c bag step (spec PR 67 (15), FOLLOWUPS
    // `mr-bag-own-seed-zero-fingerprint`): an `upgrade` card whose md1
    // declares `00000000` at the seat the creator's seed fills prints FP
    // `00000000` there; followed with that seed's record, the plate passes
    // `mr verify`.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=heir:B"]);
    u.fp_over.insert(0, Some([0; 4]));
    u.record_over
        .insert(0, format!("[00000000/{}]{}", u.path(0), u.xpub(0)));
    let s = seeds_arg(&[&u.owners[0]]);
    let u = u.with(&["--seeds", &s]);
    let o = u.run();
    code(&o, 0);
    let bag = bag_step(&o, "bob");
    assert!(
        bag.contains("as `--hot-key` takes it), FP 00000000 for seat @0; or the plates copied from a helper's or co-signer's kit or an extra plate"),
        "{bag}"
    );
    let card = c13::card_strings(&o);
    // The signer exports its real record; FP is the card's.
    let plate0 = follow_route(&bag, &u.record(0), Fingerprint::from([0; 4]));
    let v = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &plate0, &kit_plate(&o, 1)],
    ));
    assert_eq!(v.status.code(), Some(0), "{}", text(&v));
    has(&v, "verify: passed");
    // The record's real fingerprint there fails, as the reason says.
    let real = follow_route(&bag, &u.record(0), u.seed(0).master_fingerprint());
    let v = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &real, &kit_plate(&o, 1)],
    ));
    code(&v, 1);
}

#[test]
fn jf8_e_pr67_15_route_prints_each_seats_own_fp_and_followed_passes_verify() {
    // A card with fingerprints whose creator's seeds fill seats @0 and @1:
    // FP filled in per seat, each its own; each plate followed passes.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,B", "carol=heir:C"]);
    let o = c.run();
    code(&o, 0);
    let fp = |j: usize| c.owners[j].seed().expect("seed").master_fingerprint();
    let bag = bag_step(&o, "carol");
    assert!(
        bag.contains(&format!(
            "as `--hot-key` takes it), FP {} for seat @0 and {} for seat @1; or the plates copied",
            fp(0),
            fp(1)
        )),
        "{bag}"
    );
    let card = c13::card_strings(&o);
    let p0 = follow_route(&bag, &c.record(0), fp(0));
    let p1 = follow_route(&bag, &c.record(1), fp(1));
    let v = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--keys",
            &p0,
            &p1,
            &kit_plate(&o, 2),
        ],
    ));
    assert_eq!(v.status.code(), Some(0), "{}", text(&v));
}

#[test]
fn jf8_e_pr67_15_route_fp_of_the_hot_seat_is_the_hot_childs() {
    // The hot seat's FP is the hot child's, which the card carries for it.
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    let c = c.seeds_of(&[0, 1]).with(&["--first-hot-child", "A"]);
    let o = c.run_in("Alice's phone\n");
    code(&o, 0);
    let child = c.owners[0]
        .seed()
        .expect("seed")
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child");
    let bag = bag_step(&o, "bob");
    assert!(
        bag.contains(&format!(
            "as `--hot-key` takes it), FP {} for seat @0; or the plates copied",
            child.master_fingerprint()
        )),
        "{bag}"
    );
    let _ = Network::Testnet;
}
