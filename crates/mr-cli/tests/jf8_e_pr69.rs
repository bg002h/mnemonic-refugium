//! JF8 Part E, spec PR 69's build (errata E58 "Part E: spec PR 69 build"):
//! the Build impact of §4 "Journeys round 8 build: Parts C and D", items
//! (1) to (6), (16) and (17) (spec PR 69, merge `9e0f0f87`; the build-impact
//! note `design/agent-reports/journeys-r8/spec-pr69-build-impact.md`). Each
//! test is one TRACE row; the function name is the row's name.
//!
//! Every printed command a row's advice gives is run. The md route the
//! keyed seat's binding refusal and the mixed-md1 refusal printed, and the
//! rows that ran it through md-cli and in-process, are gone since JF8 Part
//! F's A2 fold (review A2 I-1, owner ruling "Simplify first"): both are
//! plain refusals. Every seed is a public test seed; no test prints a seed
//! word.

use crate::jf8_b_advice;
use crate::jf8_pr64;
use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;
use std::str::FromStr;

use bitcoin::bip32::{Fingerprint, Xpub};
use m11_common::*;
use m13a_common as c13;
use m13b_common::Up;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// stdout and stderr, CRLF-normalised.
pub fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// `00000000`.
const ZERO: [u8; 4] = [0; 4];

/// `u`'s argument list with its md1 replaced by `md1`.
pub fn args_with_md1(u: &Up, md1: &[String]) -> Vec<String> {
    let mut a = u.args();
    let old = u.md1();
    a.splice(1..1 + old.len(), md1.iter().cloned());
    a
}

/// The minted card's declared fingerprint of seat `i`.
pub fn card_fp(o: &Output, i: u8) -> Option<Fingerprint> {
    let c = m13b_common::minted_card(o, Network::Testnet);
    c.descriptor().tlv.fingerprints.as_ref().and_then(|v| {
        v.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, f)| Fingerprint::from(*f))
    })
}

/// The owner-heir upgrade fixture of the prescription checks: both seats
/// keyed, the md1's Fingerprints TLV full (FULL).
pub fn full() -> Up {
    Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed()
}

/// Z1: the md1 keys seat @0 only and declares `00000000` for seat @1.
fn z1() -> Up {
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.keyed = vec![0];
    u.fp_over.insert(1, Some(ZERO));
    u
}

/// Seat `i`'s record written with `00000000` in place of its fingerprint.
fn zero_record(u: &Up, i: u8) -> String {
    format!("[00000000/{}]{}", u.path(i), u.xpub(i))
}

// ---- (1) the typed-letter remedy at a `00000000` seat ------------------------

/// `create` of the owner-heir template whose seat @1 is given only the
/// record `[00000000/…]` (no seed): a card with the Fingerprints TLV that
/// declares `00000000` for seat @1, which it does not key.
fn create_zero() -> c13::Cr {
    let mut c = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=cosigner:B"]);
    let r = c.record(1);
    let at = r.find('/').expect("/");
    c.record_over.insert(1, format!("[00000000{}", &r[at..]));
    c.seeds_of(&[0])
}

#[test]
fn jf8_e_pr69_1_zero_seat_refusal_names_no_word1_and_its_consent_mints() {
    // Spec §5c (spec PR 69 (1), prescription check of PR 67 I-1): at a seat
    // the card declares `00000000` for and does not key, `--word1` lifts
    // nothing, so the remedy reads "give its seed, or pass
    // `--accept-typed-letter @<j>`".
    let want = "seat 1: letter B typed, not checked against a seed (block `";
    let tail = "`): on this card a wrong letter cannot be corrected at recovery; give its seed, or pass `--accept-typed-letter @1`";
    let o = create_zero().run();
    code(&o, 8);
    let t = text(&o);
    assert!(t.contains(want) && t.contains(tail), "{t}");
    assert!(!t.contains("or `--word1`"), "{t}");
    // `--word1 @1` given: refused the same (it lifts nothing there).
    let (first, _) = mr_codec::seeds::block_bounds(1);
    let o = create_zero()
        .with(&["--word1", &format!("@1={first}")])
        .run();
    code(&o, 8);
    let t = text(&o);
    assert!(t.contains(tail), "{t}");
    // The remedy followed: the consent mints.
    let o = create_zero().with(&["--accept-typed-letter", "@1"]).run();
    code(&o, 0);
    has(
        &o,
        "; on this card a wrong letter cannot be corrected at recovery",
    );
}

#[test]
fn jf8_e_pr69_1_zero_seat_given_seed_remedy_mints() {
    // The remedy's other branch followed: seat @1's seed given.
    let o = create_zero().seeds_of(&[0, 1]).run();
    code(&o, 0);
    lacks(&o, "letter B typed, not checked against a seed");
}

#[test]
fn jf8_e_pr69_1_nofp_card_keeps_word1_in_the_remedy() {
    // On a `--no-fingerprints` card `--word1` still lifts the refusal (as
    // built, FOLLOWUPS `mr-word1-lifts-typed-letter-consent`): its remedy
    // keeps "or `--word1`", and followed, `--word1` mints.
    let c = c13::Cr::new(c13::OH)
        .with(&[
            "--delta-blocks",
            "52560",
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
        ])
        .roles(&["alice=creator:A", "bob=cosigner:B"]);
    let o = c.run();
    code(&o, 8);
    has(
        &o,
        "give its seed or `--word1`, or pass `--accept-typed-letter @1`",
    );
    let w = mr_codec::seeds::block_bounds(1).0;
    let o = c.with(&["--word1", &format!("@1={w}")]).run();
    code(&o, 0);
}

// ---- (2) the check command at a `00000000` seat -----------------------------

/// The "seat map unverified" line of seat `i`.
fn unverified_line(o: &Output, i: u8) -> String {
    let head = format!("seat {i}: letter ");
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(&head) && l.contains("typed, not checked against a seed"))
        .unwrap_or_else(|| panic!("no line for seat {i}: {}", text(o)))
        .to_owned()
}

/// The backticked `mr verify` command of a line, split as `sh` splits it.
fn verify_words(line: &str) -> Vec<String> {
    let at = line.find("`mr verify ").expect("command") + 1;
    let cmd = &line[at..at + line[at..].find('`').expect("`")];
    jf8_pr64::sh_words(cmd).expect("words")
}

/// Kit `name`'s `--seat-check` values, each as one argument after its flag.
fn kit_values(o: &Output, name: &str) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let head = format!("kit {name} (");
    let mut inside = false;
    let mut v = Vec::new();
    for l in t.lines() {
        if l.starts_with(&head) {
            inside = true;
            continue;
        }
        if inside && !l.starts_with(' ') {
            break;
        }
        if inside {
            if let Some(at) = l.find("`--seat-check ") {
                let s = &l[at + "`--seat-check ".len()..];
                v.push(s[..s.find('`').expect("`")].to_owned());
            }
        }
    }
    v
}

/// The kit mk1 plate of seat `i`, minted by running the printed `mk
/// encode` line ([`jf8_b_advice::follow`]).
fn kit_plate(o: &Output, i: u8) -> String {
    let l = c13::line_starting(o, &format!("kit mk1 plate for seat @{i}: "));
    let at = l.find("`mk encode ").expect("mk encode") + 1;
    let cmd = &l[at..at + l[at..].find('`').expect("`")];
    jf8_b_advice::follow(cmd)
}

/// A printed `mr verify` line followed literally: MR1_CARD the card,
/// THEIR_SEED / THEIR_OWN_SEED `seed`, THEIR_KIT_PLATES and
/// THEIR_KIT_MK1_PLATES `plates`, THEIR_KIT_SEAT_CHECKS `values` (each with
/// its flag), and the record `[00000000/<path>]XPUB` with XPUB `xpub`.
fn follow_verify_args(
    words: &[String],
    card: &[String],
    seed: &str,
    plates: &[String],
    values: &[String],
    xpub: &Xpub,
) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for w in &words[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            // `--seeds -` (errata E92): the seed is typed at the prompt.
            "-" if v.last().map(String::as_str) == Some("--seeds") => v.push(seed.to_owned()),
            "THEIR_SEED" | "THEIR_OWN_SEED" => v.push(seed.to_owned()),
            "THEIR_KIT_PLATES" | "THEIR_KIT_MK1_PLATES" => v.extend(plates.iter().cloned()),
            "THEIR_KIT_SEAT_CHECKS" => {
                for x in values {
                    v.push("--seat-check".into());
                    v.push(x.clone());
                }
            }
            r if r.starts_with("[00000000/") && r.ends_with("]XPUB") => {
                v.push(r.replace("XPUB", &xpub.to_string()));
            }
            other => {
                // A placeholder is all capitals and `_`; a record or a flag
                // is not one.
                assert!(
                    !other
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
                    "a placeholder not filled: {other}"
                );
                v.push(other.to_owned());
            }
        }
    }
    v
}

/// [`follow_verify_args`], run.
fn follow_verify(
    words: &[String],
    card: &[String],
    seed: &str,
    plates: &[String],
    values: &[String],
    xpub: &Xpub,
) -> Output {
    mr(&follow_verify_args(words, card, seed, plates, values, xpub))
}

#[test]
fn jf8_e_pr69_2_zero_seat_line_names_the_record_the_card_declares() {
    // Spec §5c (spec PR 69 (2), prescription check of PR 67 I-2, review
    // r262 I-1): at a seat the card declares `00000000` for and does not
    // key, the check command names the record in the card's form, with
    // `--keys`, whatever the kit's values, and the line glosses XPUB.
    let o = create_zero().with(&["--accept-typed-letter", "@1"]).run();
    code(&o, 0);
    let line = unverified_line(&o, 1);
    assert!(
        line.contains("the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_PLATES \"[00000000/270028'/1'/1']XPUB\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), XPUB the xpub their signer exports at 270028'/1'/1', the record written with 00000000 in place of its fingerprint, as the card declares, at their kit before the first deposit; on this card a wrong letter cannot be corrected at recovery"),
        "{line}"
    );
    assert!(!line.contains("THEIR_DEVICE_RECORD"), "{line}");
}

#[test]
fn jf8_e_pr69_2_zero_seat_line_followed_by_the_holder_with_values_passes() {
    // The line followed by bob, seed B's holder, from his kit: the plate of
    // seat @0, his kit's `--seat-check` values, and his signer's xpub in
    // the record written with `00000000` (the kit gives values and the line
    // still names the record: no value fills a `00000000` seat).
    let c = create_zero().with(&["--accept-typed-letter", "@1"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let words = verify_words(&unverified_line(&o, 1));
    let values = kit_values(&o, "bob");
    assert!(!values.is_empty(), "bob's kit gives values: {}", text(&o));
    let seed_b = seeds_arg(&[&c.owners[1]]);
    let xpub = c.owners[1]
        .seed()
        .expect("seed")
        .xpub_at(&"m/270028'/1'/1'".parse().expect("path"), Network::Testnet)
        .expect("xpub");
    let v = follow_verify(&words, &card, &seed_b, &[kit_plate(&o, 0)], &values, &xpub);
    assert_eq!(v.status.code(), Some(0), "{}", text(&v));
    has(&v, "verify: passed");
}

#[test]
fn jf8_e_pr69_2_zero_seat_line_followed_at_a_kit_with_no_values_passes() {
    // An `upgrade` card whose md1 keys seat @0 (no value is given for a
    // keyed seat) and declares `00000000` for unkeyed seat @1 (Z1): bob's
    // kit gives no value; his line, followed with his seed, the plate of
    // seat @0 and the record written with `00000000`, passes.
    let mut u = z1();
    u.record_over.insert(1, zero_record(&u, 1));
    let u = u.accept_letters();
    let o = u.run();
    code(&o, 0);
    assert!(kit_values(&o, "bob").is_empty(), "{}", text(&o));
    let card = c13::card_strings(&o);
    let line = unverified_line(&o, 1);
    assert!(
        line.contains(&format!(
            "\"[00000000/{}]XPUB\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), XPUB the xpub their signer exports at {},",
            u.path(1),
            u.path(1)
        )),
        "{line}"
    );
    let words = verify_words(&line);
    let seed_b = seeds_arg(&[&u.owners[1]]);
    let v = follow_verify(&words, &card, &seed_b, &[kit_plate(&o, 0)], &[], &u.xpub(1));
    assert_eq!(v.status.code(), Some(0), "{}", text(&v));
    has(&v, "verify: passed");
    // The device record with its real fingerprint is refused there, as the
    // check found: the line's form is the one that passes.
    let device = c13::record_of(&u.seed(1), &u.path(1).to_string(), Network::Testnet);
    let mut real = words.clone();
    for w in real.iter_mut() {
        if w.starts_with("[00000000/") {
            *w = device.clone();
        }
    }
    let v = follow_verify(&real, &card, &seed_b, &[kit_plate(&o, 0)], &[], &u.xpub(1));
    code(&v, 1);
}

/// The 2-of-3 of alice (creator, A), bob (co-signer, B, seat @1 with its
/// real fingerprint) and carol (co-signer, C, seat @2 given only the record
/// `[00000000/…]`, so the card declares `00000000` there).
fn mixed_cosigners() -> c13::Cr {
    let mut c =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let r = c.record(2);
    let at = r.find('/').expect("/");
    c.record_over.insert(2, format!("[00000000{}", &r[at..]));
    c.with(&["--accept-typed-letter", "@1", "--accept-typed-letter", "@2"])
}

/// §6's closing checklist line that starts with `head`.
fn checklist_line(o: &Output, head: &str) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(|l| l.trim_start_matches(['-', ' ']))
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no line {head}: {}", text(o)))
        .to_owned()
}

#[test]
fn jf8_e_pr69_2_checklist_gives_the_zero_seat_its_own_line_and_each_holder_passes() {
    // Spec §6 (spec PR 69 (2), review r263 I-3): after the shared co-signer
    // line, a line of its own for each seat the card declares `00000000`
    // for that a co-signer's or open heir's seed fills; each holder follows
    // their own line, exit 0.
    let c = mixed_cosigners();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let shared = checklist_line(
        &o,
        "each co-signer, and each heir whose card is open, runs ",
    );
    let own = checklist_line(&o, "the holder of seat @2's seed gives");
    assert_eq!(
        own,
        "the holder of seat @2's seed gives, in place of THEIR_DEVICE_RECORD and whatever their kit's values, `\"[00000000/270028'/1'/2']XPUB\"`, XPUB the xpub their signer exports at 270028'/1'/2', the record written with 00000000 in place of its fingerprint, as the card declares"
    );
    let words = verify_words(&shared);
    let plates =
        |seats: &[u8]| -> Vec<String> { seats.iter().map(|i| kit_plate(&o, *i)).collect() };
    let xpub = |j: u32| {
        c.owners[j as usize]
            .seed()
            .expect("seed")
            .xpub_at(&c.path(j).parse().expect("path"), Network::Testnet)
            .expect("xpub")
    };
    // bob: the shared line as printed, his record left out where the line
    // prints none ("THEIR_DEVICE_RECORD" only where needed).
    let bob: Vec<String> = words
        .iter()
        .filter(|w| *w != "THEIR_DEVICE_RECORD")
        .cloned()
        .collect();
    let v = follow_verify(
        &bob,
        &card,
        &seeds_arg(&[&c.owners[1]]),
        &plates(&[0, 2]),
        &kit_values(&o, "bob"),
        &xpub(1),
    );
    assert_eq!(v.status.code(), Some(0), "bob: {}", text(&v));
    // carol: the shared line with her own line's record in place of
    // THEIR_DEVICE_RECORD (or added after the plates), whatever her values.
    let mut carol: Vec<String> = Vec::new();
    let mut put = false;
    for w in &words {
        if w == "THEIR_DEVICE_RECORD" {
            carol.push("[00000000/270028'/1'/2']XPUB".into());
            put = true;
        } else if w == "THEIR_KIT_SEAT_CHECKS" && !put {
            carol.push("[00000000/270028'/1'/2']XPUB".into());
            carol.push(w.clone());
            put = true;
        } else {
            carol.push(w.clone());
        }
    }
    let v = follow_verify(
        &carol,
        &card,
        &seeds_arg(&[&c.owners[2]]),
        &plates(&[0, 1]),
        &kit_values(&o, "carol"),
        &xpub(2),
    );
    assert_eq!(v.status.code(), Some(0), "carol: {}", text(&v));
}

#[test]
fn jf8_e_pr69_2_passphrase_step_names_the_zero_record_and_followed_passes() {
    // Spec section 18 item 10 (c) (pp-mr-read-verbs P7), replacing spec PR
    // 69 (2)'s clause: the passphrase step names no record ("a `00000000`
    // seat keeps §6's own line for every seed"); that line names the record
    // in the form the card declares, and the holder's run (bob's co-signer
    // line), followed with that record and seed B typed with
    // `--passphrase-stdin 1`, passes; with a wrong passphrase it fails.
    let mut u = z1();
    u.owners[1] = SeedSpec::with_passphrase(1, m13b_common::TAG, "jf8e-pw");
    u.record_over.insert(1, zero_record(&u, 1));
    let s = seeds_arg(&[&u.owners[1]]);
    let u = u.with(&["--seeds", &s, "--passphrase", "1=-"]);
    let o = u.run_in("jf8e-pw\njf8e-pw\n");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let line = checklist_line(&o, "seed 1 (letter B) has a passphrase");
    assert_eq!(
        line,
        "seed 1 (letter B) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds"
    );
    let p = u.path(1);
    let zero = checklist_line(&o, "the holder of seat @1's seed gives");
    assert!(
        zero.ends_with(&format!(
            "`\"[00000000/{p}]XPUB\"`, XPUB the xpub their signer exports at {p}, the record written with 00000000 in place of its fingerprint, as the card declares"
        )),
        "{zero}"
    );
    let cosigner = checklist_line(&o, "each co-signer, and each heir whose card is open, runs");
    let words = verify_words(&cosigner);
    let mut v: Vec<String> = words
        .iter()
        .map(|w| {
            if w == "THEIR_DEVICE_RECORD" {
                format!("[00000000/{p}]XPUB")
            } else {
                w.clone()
            }
        })
        .collect();
    v.retain(|w| w != "THEIR_KIT_SEAT_CHECKS" || !kit_values(&o, "bob").is_empty());
    let card = c13::card_strings(&o);
    let mut args = follow_verify_args(
        &v,
        &card,
        &s,
        &[kit_plate(&o, 0)],
        &kit_values(&o, "bob"),
        &u.xpub(1),
    );
    args.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
    let r = c13::run_with_stdin(&args, "jf8e-pw\n");
    assert_eq!(r.status.code(), Some(0), "{}", text(&r));
    has(&r, "verify: passed");
    let r = c13::run_with_stdin(&args, "jf8e-pv\n");
    assert_eq!(r.status.code(), Some(1), "{}", text(&r));
}

// ---- (3) `upgrade` at a seat the md1 declares `00000000` for ----------------

#[test]
fn jf8_e_pr69_3_has_no_key_names_the_zero_record_and_followed_issues() {
    // Spec §7 `upgrade` (spec PR 69 (3), prescription check of PR 67 I-3):
    // the "has no key" remedy names the record written
    // `[00000000/<path>]XPUB`; the record the remedy names, followed, issues
    // with no `00000000` warning. Re-pinned by mr-batch-2 item (7): the
    // plate minted with `--origin-fingerprint 00000000` named first.
    let mut u = z1().accept_letters();
    u.no_key.push(1);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "mr: @1 has no key: the md1 card carries no xpub for it, so give it as `--keys @1=KEY`, KEY its mk1 plate minted with `--origin-fingerprint 00000000`, or the record `[00000000/{p}]XPUB`, XPUB the xpub its signer exports at m/{p} or its mk1 plate carries, written with 00000000 in place of its fingerprint, as the md1 declares; `mr` never generates a seed",
            p = u.path(1)
        ),
    );
    u.no_key.clear();
    u.record_over.insert(1, zero_record(&u, 1));
    let o = u.run();
    code(&o, 0);
    lacks(&o, "the usual mark of an unknown fingerprint");
    assert_eq!(card_fp(&o, 1), Some(Fingerprint::from(ZERO)));
}

#[test]
fn jf8_e_pr69_3_real_record_at_a_zero_seat_names_the_remedy_and_followed_issues() {
    // The binding refusal "… (the card declares fingerprint 00000000 for
    // it)" names the record that passes; followed, it issues.
    let u = z1().accept_letters();
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "mr: `@1=record 1`: its key does not satisfy seat @1 (the card declares fingerprint 00000000 for it): give it as `[00000000/{p}]XPUB`, the record its signer exports at m/{p} with 00000000 in place of its fingerprint",
            p = u.path(1)
        ),
    );
    let mut u = u;
    u.record_over.insert(1, zero_record(&u, 1));
    let o = u.run();
    code(&o, 0);
    lacks(&o, "the usual mark of an unknown fingerprint");
}

// ---- (4) a keyed seat's binding against the md1's fingerprint ---------------

/// DEAD: FULL re-encoded with `--fingerprint @0=deadbeef`, seat @0 given
/// its true record.
pub fn dead() -> Up {
    let mut u = full();
    u.fp_over.insert(0, Some([0xde, 0xad, 0xbe, 0xef]));
    u.keys_for_keyed.push(0);
    u
}

#[test]
fn jf8_e_pr69_4_keyed_seat_wrong_md1_fingerprint_refused_plainly() {
    // Spec §7 `upgrade` (spec PR 69 (4), prescription check of PR 67 I-4):
    // a binding at a keyed seat that carries 472e815c, where the md1
    // declares deadbeef, is refused, naming the seat and both
    // fingerprints. Re-pinned by JF8 Part F's A2 fold (review A2 I-1, owner
    // ruling "Simplify first", spec fold H to come): a plain refusal, exit
    // 1; md's route and the two branches are gone. Renamed from
    // `jf8_e_pr69_4_keyed_seat_wrong_md1_fingerprint_refused_with_the_md_route`.
    let u = dead();
    let o = u.run();
    code(&o, 2);
    let t = text(&o);
    assert!(
        t.contains("mr: `@0=record 1`: its key does not satisfy seat @0 (the md1 card declares fingerprint deadbeef for it, and this key carries 472e815c)"),
        "{t}"
    );
    for r in [
        "md encode",
        "md inspect",
        "--fingerprint @",
        "re-encod",
        "if 472e815c is",
    ] {
        assert!(!t.contains(r), "{r}: {t}");
    }
    assert!(!t.contains("set id"), "{t}");
}

#[test]
fn jf8_e_pr69_4_keyed_seat_refusal_prints_no_route_and_the_right_md1_issues() {
    // The md1 that declares the seat's true fingerprint (FULL), with the
    // same binding, issues, the card declaring 472e815c. Re-pinned by JF8
    // Part F's A2 fold: the refusal prints no route to run (review A2 I-1);
    // renamed from
    // `jf8_e_pr69_4_md_route_run_gives_the_md1_upgrade_issues_with_the_same_binding`.
    let u = dead();
    let o = u.run();
    code(&o, 2);
    assert!(!text(&o).contains("md encode"), "{}", text(&o));
    let mut f = full();
    f.keys_for_keyed.push(0);
    let o = f.run();
    code(&o, 0);
    assert_eq!(
        card_fp(&o, 0),
        Some(Fingerprint::from_str("472e815c").unwrap())
    );
}

#[test]
fn jf8_e_pr69_4_keyed_seat_without_a_fingerprint_or_zero_is_checked_by_xpub() {
    // The carve-out (review r262 I-3, r263 I-2): a plate with no origin
    // fingerprint, and a record written `[00000000/…]`, each bound at a
    // keyed seat, issue.
    let mut u = full();
    u.keys_for_keyed.push(0);
    u.record_over.insert(0, u.plate(0, false));
    let o = u.run();
    code(&o, 0);
    let mut u = full();
    u.keys_for_keyed.push(0);
    u.record_over.insert(0, zero_record(&u, 0));
    let o = u.run();
    code(&o, 0);
    assert_eq!(
        card_fp(&o, 0),
        Some(Fingerprint::from_str("472e815c").unwrap())
    );
}

#[test]
fn jf8_e_pr69_4_keyed_zero_seat_takes_the_cosigners_real_plate_and_keeps_zero() {
    // A keyed seat the md1 declares `00000000` for, bound to the
    // co-signer's plate with its real origin fingerprint: issued, the card
    // keeping `00000000`.
    let mut u = full();
    u.fp_over.insert(1, Some(ZERO));
    u.keys_for_keyed.push(1);
    u.record_over.insert(1, u.plate(1, true));
    let o = u.run();
    code(&o, 0);
    assert_eq!(card_fp(&o, 1), Some(Fingerprint::from(ZERO)));
}

#[test]
fn jf8_e_pr69_4_mistyped_record_refused_and_followed_as_exported_issues() {
    // A record with a mistyped fingerprint at a keyed seat whose md1 is
    // right: refused, and its copied-wrong branch followed (the record as
    // the signer exports it) issues.
    let mut u = full();
    u.keys_for_keyed.push(0);
    let r = u.record(0);
    u.record_over.insert(0, format!("[472e815d{}", &r[9..]));
    let o = u.run();
    code(&o, 2);
    // Re-pinned by JF8 Part F's A2 fold (review A2 I-1): the refusal is
    // plain, naming both fingerprints, with no branch and no route.
    has(
        &o,
        "(the md1 card declares fingerprint 472e815c for it, and this key carries 472e815d)",
    );
    lacks(&o, "if 472e815d is");
    lacks(&o, "md encode");
    u.record_over.clear();
    let o = u.run();
    code(&o, 0);
}

// ---- (5) the mixed-md1 refusal ----------------------------------------------

/// MIXED: FULL with seat @0's fingerprint left out of the TLV. On mainnet
/// the fixture's test-chain tip takes `--accept-tip`.
fn mixed(network: Network) -> Up {
    let mut u = full();
    u.network = network;
    u.fp_over.insert(0, None);
    if network == Network::Main {
        u.extra.push("--accept-tip".into());
    }
    u
}

/// MIXED's plain refusal, as printed: seat @0 left out, seat @1 declared.
const MIXED_HEAD: &str = "mr: the md1's Fingerprints TLV declares no fingerprint for seat @0: `upgrade` keeps an md1's fingerprints, so it takes an md1 that declares one for every seat or one without the TLV (it declares one for seat @1): see \"If a seat's key is in doubt\" in `mr --help`";

/// Asserts the plain mixed refusal of seat @0: exit 1, its seats and
/// reason, no md route and no `FP_i`, before any line.
fn mixed_refused(o: &Output) {
    code(o, 2);
    let t = text(o);
    assert!(t.contains(MIXED_HEAD), "{t}");
    for r in [
        "md encode",
        "md inspect",
        "--fingerprint @",
        "FP_",
        "--key @",
        "re-encod",
    ] {
        assert!(!t.contains(r), "{r}: {t}");
    }
    assert!(out(o).trim().is_empty(), "{}", out(o));
}

#[test]
fn jf8_e_pr69_5_mixed_refusal_names_its_seats_and_no_route() {
    // Spec §5c (spec PR 69 (4), (5)): MIXED is refused before any line.
    // Re-pinned by JF8 Part F's A2 fold (review A2 I-1, owner ruling
    // "Simplify first", spec fold H to come): a plain refusal naming the
    // seat left out and the one declared, and the reason, exit 1; md's
    // route, each `FP_i` and its source are gone. Renamed from
    // `jf8_e_pr69_5_mixed_refusal_names_the_source_and_the_route`.
    mixed_refused(&mixed(Network::Testnet).run());
}

/// MIXED refused plainly on `network`, and the md1s `upgrade` takes there
/// issued: FULL's, which declares every seat's fingerprint, and the one
/// without the TLV, whose fingerprints `upgrade` adds from the given keys.
fn mixed_and_its_takers(network: Network) {
    let u = mixed(network);
    mixed_refused(&u.run());
    let mut f = u.clone();
    f.fp_over.clear();
    let o = f.run();
    assert_eq!(o.status.code(), Some(0), "{network}: {}", text(&o));
    let mut v = u.clone();
    v.fp_over.clear();
    v.md1_fps = false;
    v.keys_for_keyed = vec![0, 1];
    let o = v.run();
    assert_eq!(o.status.code(), Some(0), "{network}: {}", text(&o));
}

#[test]
fn jf8_e_pr69_5_mixed_refused_plainly_on_testnet_and_full_or_none_md1_issues() {
    // Re-pinned by JF8 Part F's A2 fold (review A2 I-1): no route is
    // printed to run; the md1s `upgrade` takes issue. Renamed from
    // `jf8_e_pr69_5_mixed_route_run_on_testnet_gives_an_md1_upgrade_takes`.
    mixed_and_its_takers(Network::Testnet);
}

#[test]
fn jf8_e_pr69_5_mixed_refused_plainly_on_mainnet_and_full_or_none_md1_issues() {
    // The same on mainnet. Renamed from
    // `jf8_e_pr69_5_mixed_route_run_on_mainnet_gives_an_md1_upgrade_takes`.
    mixed_and_its_takers(Network::Main);
}

#[test]
fn jf8_e_pr69_5_keyless_mixed_md1_refused_plainly() {
    // Prescription check of PR 69 M-2: a keyless mixed md1. Re-pinned by
    // JF8 Part F's A2 fold (review A2 I-1): refused plainly, no `--key` and
    // no route; the full-TLV md1 issues. Renamed from
    // `jf8_e_pr69_5_keyless_mixed_md1_route_prints_no_key`.
    let mut u = Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.fp_over.insert(0, None);
    mixed_refused(&u.run());
    u.fp_over.clear();
    let o = u.run();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
}

// ---- (6) the parentage form with a passphrase --------------------------------

/// The cold owner-heir card whose seat @0 is seed A with passphrase
/// `jf8e-true`, and the hot card minted in seed mode from seed A with
/// `pass` (its child 24/0 at hot seat @0), the cold card given as
/// `--sibling`: (cold strings, hot `create` output).
fn hot_from(pass: &str) -> (Vec<String>, Output) {
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-true");
    let o = cold.run();
    code(&o, 0);
    let cold_strings = c13::card_strings(&o);
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    let c = c
        .seeds_of(&[0, 1])
        .with(&["--first-hot-child", "A", "--passphrase", "1=-"]);
    let mut c = c;
    c.sibling = vec!["--sibling".into(), cold_strings.join(" ")];
    let o = c.run_in(&format!("{pass}\n{pass}\n{pass}\nAlice's phone\n"));
    code(&o, 0);
    (cold_strings, o)
}

/// The parentage form on `hot` with seed A given `pass`, the child's records
/// derived from seed A with `child_pass`, and the cold card as `--sibling`.
fn parentage(cold: &[String], hot: &[String], pass: &str, child_pass: &str) -> Output {
    // `verify` takes no `--passphrase` (errata E91): its prompt asks twice.
    parentage_typed(cold, hot, &format!("{pass}\n{pass}\n"), &[], child_pass)
}

/// [`parentage`] with the prompt's two answers as the lines `typed`, and the
/// flags `extra`.
fn parentage_typed(
    cold: &[String],
    hot: &[String],
    typed: &str,
    extra: &[&str],
    child_pass: &str,
) -> Output {
    let parent = SeedSpec::with_passphrase(0, c13::TAG, child_pass)
        .seed()
        .expect("seed");
    let child = parent
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child");
    let coin = Network::Testnet.coin_type();
    let records: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain(["m/270028'/1'/0'".to_owned()])
        .map(|p| c13::record_of(&child, &p, Network::Testnet))
        .collect();
    let seeds = seeds_arg(&[&SeedSpec::tag(0, c13::TAG), &SeedSpec::tag(1, c13::TAG)]);
    let mut v = args("verify", hot, &["--network", "testnet", "--seeds", &seeds]);
    v.extend([
        "--hot-record".to_owned(),
        "A/24/0".to_owned(),
        "--hot-key".to_owned(),
    ]);
    v.extend(records);
    v.extend(["--hot-parent-passphrase", "yes", "--first-hot-child", "A"].map(str::to_owned));
    v.extend(["--sibling".to_owned(), cold.join(" ")]);
    v.extend(extra.iter().map(|s| (*s).to_owned()));
    c13::run_with_stdin(&v, typed)
}

/// Errata E196: the parentage prompt's two entries lose the characters at
/// their ends before they are compared, unless `--passphrase-exact` is given;
/// an entry that holds nothing else is refused.
#[test]
fn edge_space_parentage_prompt_strips() {
    let p = "jf8e-edge";
    let (cold, hot) = hot_from(p);
    let hot = c13::card_strings(&hot);
    let note = "mr: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";
    let plain = parentage(&cold, &hot, p, p);
    code(&plain, 0);
    lacks(&plain, "began or ended with");
    let o = parentage_typed(&cold, &hot, &format!("{p} \n{p}\n"), &[], p);
    code(&o, 0);
    assert_eq!(out(&o), out(&plain));
    assert_eq!(all(&o).matches(note).count(), 1, "{}", all(&o));
    assert!(!all(&o).contains(p), "the passphrase is echoed");
    let o = parentage_typed(&cold, &hot, "  \n  \n", &[], p);
    code(&o, 8);
    has(
        &o,
        "mr: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, give `--hot-parent-passphrase no`.",
    );
    let o = parentage_typed(
        &cold,
        &hot,
        &format!("{p} \n{p} \n"),
        &["--passphrase-exact"],
        p,
    );
    code(&o, 1);
    has(
        &o,
        "hot child 24/0 of seed A does not match this card and its record",
    );
    lacks(&o, "began or ended with");
}

#[test]
fn jf8_e_pr69_6_typo_passphrase_parent_is_compared_with_the_given_card() {
    // Spec §7 `verify` parentage form (spec PR 69 (6), whole-round review
    // JF8 r1 A I-1): J2's hot child minted from seed A with a typo
    // passphrase, checked with that typo beside the cold sibling: the run
    // warns and its pass line reads "do not add it …", exit 0.
    let (cold, hot) = hot_from("jf8e-typo");
    let hot = c13::card_strings(&hot);
    let o = parentage(&cold, &hot, "jf8e-typo", "jf8e-typo");
    code(&o, 0);
    let typo = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-typo")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let right = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-true")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let cold_id = card_set_id(&cold);
    has(
        &o,
        &format!(
            "warning: seed A as given here, with the passphrase given, has master fingerprint {typo}, but set {cold_id}'s seat @0 has letter A with fingerprint {right}: if that is seed A, the passphrase typed here is wrong, and the fingerprint this run prints for seed A is not the one to keep; run this check again and type seed A's passphrase again"
        ),
    );
    has(
        &o,
        &format!(
            "seed A, with its passphrase, has master fingerprint {typo}: do not add it to the creator's kit notes until the warning above is resolved"
        ),
    );
    lacks(&o, "add this line to the creator's kit notes");
    assert!(!all(&o).contains("jf8e-typo"), "the passphrase is echoed");
    // The warning followed: the check run again with seed A's right
    // passphrase refuses this card, whose child is the typo's.
    let o = parentage(&cold, &hot, "jf8e-true", "jf8e-typo");
    code(&o, 1);
    has(
        &o,
        "hot child 24/0 of seed A does not match this card and its record",
    );
}

/// [`parentage`] with seed A's passphrase given by `--passphrase-stdin A`
/// (spec section 18 item 11), its line the one stdin line after the seeds.
fn parentage_given(cold: &[String], hot: &[String], pass: &str) -> Output {
    let parent = SeedSpec::with_passphrase(0, c13::TAG, pass)
        .seed()
        .expect("seed");
    let child = parent
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child");
    let coin = Network::Testnet.coin_type();
    let records: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain(["m/270028'/1'/0'".to_owned()])
        .map(|p| c13::record_of(&child, &p, Network::Testnet))
        .collect();
    let seeds = seeds_arg(&[&SeedSpec::tag(0, c13::TAG), &SeedSpec::tag(1, c13::TAG)]);
    let mut v = args("verify", hot, &["--network", "testnet", "--seeds", &seeds]);
    v.extend([
        "--hot-record".to_owned(),
        "A/24/0".to_owned(),
        "--hot-key".to_owned(),
    ]);
    v.extend(records);
    v.extend(["--hot-parent-passphrase", "yes", "--first-hot-child", "A"].map(str::to_owned));
    v.extend(["--passphrase-stdin", "A"].map(str::to_owned));
    v.extend(["--sibling".to_owned(), cold.join(" ")]);
    c13::run_with_stdin(&v, &format!("{pass}\n"))
}

#[test]
fn pp_rv_parentage_given_wrong_warning() {
    // Spec section 18 item 11 (e): the run of
    // `jf8_e_pr69_6_typo_passphrase_parent_is_compared_with_the_given_card`
    // with the passphrase given by `--passphrase-stdin A`: the warning reads
    // "given here" and ends "run this check again with seed A's right
    // passphrase"; the prompt's words are not printed.
    let (cold, hot) = hot_from("jf8e-typo");
    let hot = c13::card_strings(&hot);
    let o = parentage_given(&cold, &hot, "jf8e-typo");
    code(&o, 0);
    let typo = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-typo")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let right = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-true")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let cold_id = card_set_id(&cold);
    has(
        &o,
        &format!(
            "warning: seed A as given here, with the passphrase given, has master fingerprint {typo}, but set {cold_id}'s seat @0 has letter A with fingerprint {right}: if that is seed A, the passphrase given here is wrong, and the fingerprint this run prints for seed A is not the one to keep; run this check again with seed A's right passphrase"
        ),
    );
    for no in [
        "typed here is wrong",
        "type seed A's passphrase again",
        "typed a second time",
    ] {
        lacks(&o, no);
    }
}

#[test]
fn jf8_e_pr69_6_right_passphrase_parent_passes_with_add_this_line() {
    let (cold, hot) = hot_from("jf8e-true");
    let hot = c13::card_strings(&hot);
    let o = parentage(&cold, &hot, "jf8e-true", "jf8e-true");
    code(&o, 0);
    let right = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-true")
        .seed()
        .expect("seed")
        .master_fingerprint();
    has(
        &o,
        &format!(
            "seed A, with its passphrase, has master fingerprint {right}: add this line to the creator's kit notes"
        ),
    );
    lacks(&o, "the passphrase typed here is wrong");
}

#[test]
fn jf8_e_pr69_6_kit_note_leaves_the_parent_line_out_after_the_hot_child_warning() {
    // Spec §5c, the creator's kit note (spec PR 69 (6)): after `create`'s
    // R8-15(a) warning the fingerprint line is left out; the rerun with the
    // right passphrase prints it.
    let (_, o) = hot_from("jf8e-typo");
    has(
        &o,
        "the passphrase given is wrong, and this child is another seed's",
    );
    lacks(&o, "seed A, with its passphrase, has master fingerprint");
    let (_, o) = hot_from("jf8e-true");
    lacks(&o, "the passphrase given is wrong");
    let right = SeedSpec::with_passphrase(0, c13::TAG, "jf8e-true")
        .seed()
        .expect("seed")
        .master_fingerprint();
    has(
        &o,
        &format!("seed A, with its passphrase, has master fingerprint {right}"),
    );
}

// ---- (16) the parentage pointer names the line's flags ------------------------

/// The owner-heir hot card minted from child 24/0's public record (an
/// honest record card): the builder, `create`'s output and the card.
fn hotr_honest() -> (c13::Cr, Output, Vec<String>) {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    let parent = c.owners[0].seed().expect("seed");
    let c0 = parent
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child");
    c.seat_map_off = false;
    c.letter_over.insert(0, (b'A' + c0.letter()) as char);
    let w1 = c0
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let coin = Network::Testnet.coin_type();
    let keys: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([c.path(0)])
        .map(|p| c13::record_of(&c0, &p, Network::Testnet))
        .collect();
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/0={w1}"),
        "--hot-key".into(),
    ];
    a.extend(keys);
    a.extend([
        "--hot-parent-passphrase".to_owned(),
        "no".to_owned(),
        "--hot-parent-fp".to_owned(),
        parent.master_fingerprint().to_string(),
    ]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let c = c.seeds_of(&[1]).with(&refs);
    let o = c.run_in("Alice's phone\n");
    code(&o, 0);
    let card = c13::card_strings(&o);
    (c, o, card)
}

/// The closing checklist's parentage step's command as words (each
/// double-quoted value one word).
fn parentage_step(o: &Output) -> Vec<String> {
    let t = text(o);
    let line = t
        .lines()
        .find(|l| l.contains("'s parentage with seed "))
        .unwrap_or_else(|| panic!("no parentage step:\n{t}"));
    let cmd = line.split('`').nth(1).expect("the command");
    jf8_pr64::sh_words(cmd).expect("words")
}

#[test]
fn jf8_e_pr69_16_parentage_pointer_names_the_flags_and_followed_passes() {
    // Spec §4 (spec PR 69 (16), FOLLOWUPS `mr-jf8-d-r3-nits` N-2): the
    // pointer names the checklist line's flags in words, and followed on an
    // honest card, with every flag that line prints, it passes.
    let (c, created, card) = hotr_honest();
    // Another seed of letter A as the parent: its child is not the card's.
    let other = SeedSpec::tag(0, "jf8e-other");
    let seeds = seeds_arg(&[&other, &c.owners[1]]);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds],
    ));
    code(&o, 1);
    has(
        &o,
        "run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record A/24/0`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child 24/0's from seed A's signer; the mint's transcript has them too, where it was kept)): it compares this card with child 24/0 of seed A, and a card that fails it is minted again",
    );
    lacks(&o, "--hot-key …");
    // Followed: the checklist's line with every flag it prints, the
    // placeholders filled for the creator.
    let step = parentage_step(&created);
    assert!(
        step.iter().any(|w| w == "--hot-parent-passphrase"),
        "{step:?}"
    );
    let mut v: Vec<String> = Vec::new();
    for w in &step[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(card.iter().cloned()),
            "-" if v.last().map(String::as_str) == Some("--seeds") => {
                v.push(seeds_arg(&[&c.owners[0]]));
            }
            "KEY_1" => v.push(c.record(1)),
            "KEY_2" => {}
            _ => v.push(w.clone()),
        }
    }
    let o = mr(&v);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    has(&o, "verify: passed for hot child 24/0's parentage");
}

// ---- (17) the hot seat's form names its mk1 plate --------------------------

#[test]
fn jf8_e_pr69_17_missing_hot_seat_names_its_plate_and_followed_hands_out() {
    // Spec §4 (spec PR 69 (17)): a `member` run missing the hot seat names
    // the hot seat's mk1 plate, which a kit that lists neither seed A nor
    // `hot` holds; bob's kit holds it, and with it `member` hands out.
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    let c = c.seeds_of(&[0, 1]).with(&["--first-hot-child", "A"]);
    let created = c.run_in("Alice's phone\n");
    code(&created, 0);
    let card = c13::card_strings(&created);
    let run = |extra: &[String]| {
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
        a.extend(["--seeds".to_owned(), seeds_arg(&[&c.owners[1]])]);
        a.extend(extra.iter().cloned());
        mr(&a)
    };
    let o = run(&[]);
    code(&o, 2);
    has(
        &o,
        ": the hot seat is child 24/0 of seed A: give the hot child's own words, or its parent seed (with `--passphrase-stdin N` if it has a passphrase), with `--seeds`, or the hot seat's mk1 plate with `--keys`, which a kit that lists neither seed A nor `hot` holds",
    );
    lacks(&o, "no kit holds an mk1 plate for it");
    // Followed with bob's kit plate of seat @0 (the printed `mk encode`
    // line run) and bob's kit values.
    let mut extra = vec!["--keys".to_owned(), kit_plate(&created, 0)];
    for x in kit_values(&created, "bob") {
        extra.extend(["--seat-check".to_owned(), x]);
    }
    let o = run(&extra);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
}
