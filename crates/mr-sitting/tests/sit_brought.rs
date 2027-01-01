//! Brought seeds (plan S14/S15; spec §8.2, §10, §11.1, §11.3, §15's ST-BR-xx).

use crate::common::{self, Sat};
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;

const ST_BR_01: &str = "type this seed's 12 or 24 words, or its ms1 string, on one line or several, then an empty line:";
const ST_BR_09: &str = "mr-sitting: dave's 12-word seed is not used. The session ends here, before any draw: bring a 24-word seed, or in Refugium Wallet have this seed drawn in the sitting, and start a new sitting";
const ST_BR_08: &str = "this seed has 12 words. only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead Was word 1 of this seed random? (y/n)";
const ST_BR_07_B: &str = "mr-sitting: letter B is already Seed B (alice, creator)'s: two seeds of one card cannot share a letter. The session ends here, before any draw: Seed B (alice, creator)'s seed holds letter B in the plan. If this seed's first word is in block B, make one of the two seeds another way; otherwise correct the block answer in Refugium Wallet, at this seed (\"Which block holds this seed's first word?\"), approve again, and start a new sitting";
const ST_BR_10: &str = "warning: seed A: letter A is also a root's letter; this seed's plate is titled SEED A: SIGNING DEVICE ONLY, a root's ROOT 1: OFFLINE COMPUTER ONLY";
const ST_M_01: &str = "how are this seed's random bits drawn?";
const ST_PP_02_DAVE: &str = "Seed passphrase for Dave.";
/// An approval run of `plan` (signet, every backup made) driven by `d`.
fn run_with(plan: &str, d: &common::drive::Drive) -> Sat {
    let rt = common::RuntimeDir::new();
    let (hb, run) = common::sit_approval_in(&rt, plan, "", d, &common::Opts::wrapped(&rt.0));
    Sat { rt, hb, run }
}

/// The drive of a brought-seed plan: `words`, the passphrase `pass` for K, backups skipped (the
/// signet plans of this file carry kits whose every backup would be made one by one).
fn brought_drive(words: &[String], pass: &str) -> common::drive::Drive {
    let mut d = common::drive::Drive::c().skipping();
    d.brought = words.to_vec();
    if !pass.is_empty() {
        d.pass = vec![('K', pass.to_owned())];
    }
    d
}

/// A run of `plan` driven by `d` up to the screen holding `until`, where it is stopped (Ctrl-Q,
/// then `y`: exit 130).
fn stop_at(plan: &str, d: &common::drive::Drive, until: &str) -> Sat {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture(plan, &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let mut bodies = common::drive::drive(&mut p, &d.clone().until(until));
    bodies.push(p.term().body());
    p.send("\x11");
    p.wait_body("ST-Q-01 after Ctrl-Q", |r| has(r, "quit the sitting?"));
    p.send("y");
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    let hb = rt.0.join("hb");
    Sat { rt, hb, run }
}

fn hand_back(s: &Sat) -> handback::HandBack {
    handback::parse(&std::fs::read(&s.hb).expect("the hand-back was written")).expect("parse")
}

#[test]
fn ms_sit_brought_24() {
    let words = common::k_words();
    let s = run_with("plan-k.txt", &brought_drive(&[words.clone()], "y"));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_BR_01.to_owned(),
        "its letter is K (read from its words): it is seed K from now on".to_owned(),
        ST_PP_02_DAVE.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(
        !r.err.contains(ST_M_01),
        "a brought seed asks no method: {r:?}"
    );
    // Leg 1: the fingerprint and the record carry the typed passphrase.
    let seed =
        Seed::from_entropy(SeedLanguage::English, &common::entropy_of(&words), "y").expect("seed");
    let bare =
        Seed::from_entropy(SeedLanguage::English, &common::entropy_of(&words), "").expect("seed");
    let h = hand_back(&s);
    assert_eq!(h.keys.len(), 1);
    let k = &h.keys[0];
    assert_eq!(k.letter, 'K');
    assert_eq!(k.fingerprint, seed.master_fingerprint().to_string());
    assert_ne!(k.fingerprint, bare.master_fingerprint().to_string());
    let net: mr_codec::Network = "signet".parse().expect("network");
    let xpub = seed
        .xpub_at(&"m/270028h/1h/4h".parse().expect("path"), net)
        .expect("xpub");
    assert_eq!(k.records.len(), 1);
    assert_eq!(k.records[0].seat, 4);
    assert_eq!(k.records[0].xpub, xpub.to_string());
    // The backups were skipped (signet): the hand-back says verified no.
    assert!(!k.verified);
}

#[test]
fn ms_sit_brought_12_yes() {
    let words = common::m_words();
    let s = run_with("plan-k.txt", &brought_drive(&[words.clone()], ""));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_BR_01.to_owned(),
        "its letter is M (read from its words): it is seed M from now on".to_owned(),
        ST_BR_08.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert_eq!(hand_back(&s).keys[0].letter, 'M');
}

#[test]
fn ms_sit_brought_12_no() {
    let d = brought_drive(&[common::m_words()], "").over(
        "Was word 1 of this seed random?",
        0,
        &["n\r"],
    );
    let s = run_with("plan-k.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 8, "{r:?}");
    let want = [ST_BR_08.to_owned(), ST_BR_09.to_owned()];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(!s.hb.exists(), "no hand-back after the refusal");
    assert!(
        !s.rt.0.join("refugium-sitting").exists(),
        "the RAM folder is left wiped"
    );
}

#[test]
fn ms_sit_brought_clash() {
    let s = run_with("plan-kb.txt", &brought_drive(&[common::b_words()], ""));
    let r = &s.run;
    assert_eq!(r.code, 2, "{r:?}");
    assert!(common::flat_err(r).contains(ST_BR_07_B), "{r:?}");
    assert!(!r.err.contains(ST_M_01), "no draw prompt: {r:?}");
    assert!(!s.hb.exists());
}

#[test]
fn ms_sit_brought_first() {
    // K's passphrase follows its letter (E-SIT-50), before the root's method.
    let d = brought_drive(&[common::k_words()], "");
    let s = stop_at("plan-kb.txt", &d, "Press Enter for 1, or type 2, 3 or 4");
    let r = &s.run;
    let want = [ST_BR_01.to_owned(), ST_M_01.to_owned()];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_brought_letter_a() {
    let entropy = [0x05u8; 32];
    let words = Seed::from_entropy(SeedLanguage::English, &entropy, "")
        .expect("seed")
        .words_text()
        .to_string();
    let s = run_with("plan-k.txt", &brought_drive(&[words], ""));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        "its letter is A (read from its words): it is seed A from now on".to_owned(),
        ST_BR_10.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert_eq!(hand_back(&s).keys[0].letter, 'A');
}

#[test]
fn ms_sit_brought_refusals() {
    let words = common::k_words();
    let w: Vec<&str> = words.split(' ').collect();
    let mut zzzz = w.clone();
    zzzz[4] = "zzzz";
    // E-SIT-23: 23 words with a bad one is ST-BR-02 (word 5), not ST-BR-03.
    zzzz.truncate(23);
    let short = w[..23].join(" ");
    // The last word swapped for one that breaks the checksum.
    let swapped = ["abandon", "ability", "able", "about", "above"]
        .iter()
        .map(|c| format!("{} {c}", w[..23].join(" ")))
        .find(|t| mr_codec::root::words_entropy(t).is_none())
        .expect("a swap that fails the checksum");
    // An ms1 string with one character changed.
    let ms1 = mr_codec::root::entropy_plate_string(&common::entropy_of(&words)).expect("ms1");
    let at = ms1.len() - 8;
    let old = ms1.as_bytes()[at] as char;
    let new = if old == 'q' { 'p' } else { 'q' };
    let bad_ms1 = format!("{}{new}{}", &ms1[..at], &ms1[at + 1..]);
    // E-SIT-23: an ms1 string is read as one however it is cased and broken
    // with `-`: refused by ST-BR-05 only.
    let dashed = format!("MS-1{}", &bad_ms1[3..]);
    let bad = [zzzz.join(" "), short, swapped, bad_ms1, dashed];
    let said = [
        "word 5 is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again",
        "a seed has 12 or 24 words; this has 23: type the seed again",
        "the words' checksum fails: a word is mistyped or out of order: type the seed again",
        "this ms1 string does not read as a 12- or 24-word seed: type it again",
        "this ms1 string does not read as a 12- or 24-word seed: type it again",
    ];
    // Each refusal replaces the screen's line: the test types one at a time and keeps the body.
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-k.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = brought_drive(&[words.clone()], "").skipping();
    let mut bodies = common::drive::drive(&mut p, &d.clone().until("Seed words or ms1"));
    let mut seen = 0;
    for (b, m) in bad.iter().zip(said) {
        p.send(&format!("{b}\r"));
        p.send("\r");
        p.wait_body(m, |r| r.join(" ").contains(m));
        bodies.push(p.term().body());
        seen += 1;
    }
    assert_eq!(seen, 5);
    bodies.extend(common::drive::drive(&mut p, &d));
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    let s = Sat {
        hb: rt.0.join("hb"),
        rt,
        run,
    };
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let mut want = vec![ST_BR_01.to_owned()];
    want.extend(said.iter().map(|m| (*m).to_owned()));
    want.push("its letter is K (read from its words)".to_owned());
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(!r.err.contains("zzzz"), "a refusal never echoes: {r:?}");
}

#[test]
fn ms_sit_transcript_brought() {
    let words = common::k_words();
    let s = run_with("plan-k.txt", &brought_drive(&[words], "y"));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        "Brought seed (Dave, heir) the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P)".to_owned(),
        ST_BR_01.to_owned(),
        "its letter is K (read from its words): it is seed K from now on".to_owned(),
        format!("Seed K (Dave, heir) {ST_PP_02_DAVE}"),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

// ---- MR-1 group B: the approval route's brought seeds (SI-FP, RF-M5, RF-M6, DS-8) ----

use crate::tui::has;

/// Starts `sit` on an approval of `name` on a pty and answers SI-SKIP (Enter) and SI-2 (Enter):
/// the brought seed's screen is next.
pub(crate) fn r2_brought(name: &str) -> (common::RuntimeDir, common::Seam, common::Pty) {
    let (rt, seam, mut p) = common::approval_pty(name);
    p.wait_body("SI-SKIP", |r| has(r, "test sitting"));
    p.send("\r");
    p.wait_body("SI-2", |r| has(r, "no seed has been made yet"));
    p.send("\r");
    p.wait_body("the brought seed's words", |r| has(r, "Seed words or ms1"));
    (rt, seam, p)
}

/// Types `words` and the empty line that ends them.
fn type_words(p: &mut common::Pty, words: &str) {
    p.send(&format!("{words}\r"));
    p.send("\r");
}

fn fp_of(words: &str, pass: &str) -> String {
    Seed::from_entropy(SeedLanguage::English, &common::entropy_of(words), pass)
        .expect("seed")
        .master_fingerprint()
        .to_string()
}

/// SI-FP: the fingerprint is of the seed with the passphrase just typed; `n` asks the words, then
/// the passphrase; `y` goes on (spec SI-4).
#[test]
fn ms_brought_fingerprint_after_passphrase_n_retypes() {
    let words = common::k_words();
    let (_rt, _seam, mut p) = r2_brought("plan-k.txt");
    type_words(&mut p, &words);
    p.wait_body("the letter line", |r| has(r, "its letter is K"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "Seed passphrase for Dave."));
    p.send("y");
    p.wait_body("the hidden passphrase", |r| {
        has(r, "Type your seed passphrase now")
    });
    p.send("y\r");
    p.wait_body("the passphrase again", |r| {
        has(r, "the same passphrase again:")
    });
    p.send("y\r");
    let fp = fp_of(&words, "y");
    let q = format!(
        "Seed K with the passphrase just typed has fingerprint {fp}. If Dave's existing wallet or signer shows a fingerprint for this seed and passphrase, it must be this one. Is this the right seed? (y = yes, n = type the seed and its passphrase again)"
    );
    p.wait_body("SI-FP", |r| has(r, &q));
    assert_ne!(
        fp,
        fp_of(&words, ""),
        "the passphrase changes the fingerprint"
    );
    assert_eq!(fp, fp.to_lowercase(), "lower-case hex");
    // `n` asks the words again, then the passphrase (here: none, a different fingerprint).
    p.send("n\r");
    p.wait_body("the words again", |r| has(r, "Seed words or ms1"));
    type_words(&mut p, &words);
    p.wait_body("the letter line again", |r| has(r, "its letter is K"));
    p.send("\r");
    p.wait_body("the passphrase again", |r| has(r, "passphrase"));
    p.send("\r");
    let fp2 = fp_of(&words, "");
    p.wait_body("SI-FP again", |r| {
        has(r, &format!("has fingerprint {fp2}."))
    });
    // `y` goes on: the seed of the second typing is the one used, and no ST-PL-12 (DS-8).
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("the next screen", |r| !has(r, "Is this the right seed?"));
}

/// RF-M5: the brought seed's letter is the plan's other seed's (exit 2), before any draw.
#[test]
fn ms_brought_letter_collision_refused_before_draw() {
    let (_rt, _seam, mut p) = r2_brought("plan-kb.txt");
    type_words(&mut p, &common::b_words());
    let code = p.finish();
    let seen = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(
        seen.contains("mr-sitting: letter B is already Seed B (alice, creator)'s: two seeds of one card cannot share a letter. The session ends here, before any draw: Seed B (alice, creator)'s seed holds letter B in the plan. If this seed's first word is in block B, make one of the two seeds another way; otherwise correct the block answer in Refugium Wallet, at this seed (\"Which block holds this seed's first word?\"), approve again, and start a new sitting"),
        "{seen}"
    );
    assert!(!seen.contains(ST_M_01), "no draw prompt: {seen}");
    assert_eq!(code, 2, "{seen}");
}

/// RF-M6: a 12-word brought seed whose word 1 was not random (`n`) is refused, exit 8.
#[test]
fn ms_brought_twelve_word_n_refused() {
    let (_rt, _seam, mut p) = r2_brought("plan-k.txt");
    type_words(&mut p, &common::m_words());
    p.wait_body("the word 1 question", |r| {
        has(r, "Was word 1 of this seed random?")
    });
    p.send("n\r");
    let code = p.finish();
    let seen = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(
        seen.contains("mr-sitting: dave's 12-word seed is not used. The session ends here, before any draw: bring a 24-word seed, or in Refugium Wallet have this seed drawn in the sitting, and start a new sitting"),
        "{seen}"
    );
    assert_eq!(code, 8, "{seen}");
}

/// OPEN-2 (provisional): the phone wallet's brought words get the SI-FP line without the
/// passphrase clauses; `n` asks the words again; `y` goes on with those words.
#[test]
fn ms_brought_phone_fingerprint_check() {
    let (_rt, _seam, mut p) = r2_brought("plan-hotq.txt");
    type_words(&mut p, &crate::sit_hot::seed_b_words());
    p.wait_body("the letter line", |r| has(r, "its letter is B"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "passphrase"));
    p.send("\r");
    p.wait_body("SI-FP of the brought seed", |r| {
        has(r, "Is this the right seed?")
    });
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("ST-HOT-09", |r| {
        has(r, "has seed B made a phone wallet for another card before?")
    });
    p.send("n\r");
    p.wait_body("ST-HOT-06", |r| has(r, "type Dave's phone wallet seed"));
    let c5 = crate::sit_hot::c5();
    type_words(&mut p, &c5);
    let fp = fp_of(&c5, "");
    let q = format!(
        "Seed D has fingerprint {fp}. If Dave's existing wallet shows a fingerprint for this seed, it must be this one. Is this the right seed? (y = yes, n = type the seed again)"
    );
    p.wait_body("the phone wallet's SI-FP", |r| has(r, &q));
    assert!(
        !has(&p.term().body(), "passphrase just typed"),
        "no passphrase clause"
    );
    // `n` asks the words again.
    p.send("n\r");
    p.wait_body("ST-HOT-06 again", |r| {
        r.join(" ").matches("type Dave's phone wallet seed").count() == 2
    });
    type_words(&mut p, &c5);
    p.wait_body("the phone wallet's SI-FP again", |r| {
        r.join(" ").matches(&q).count() == 2
    });
    p.send("y\r");
    p.wait_body("ST-HOT-04", |r| {
        has(
            r,
            "these words are seed B's BIP-85 child 5 at 24 words, letter D",
        )
    });
}

#[test]
fn ms_brought_numbers_on_the_approval_route() {
    // The display name of creator-emergency is also Creator. It has its own role group.
    let d = brought_drive(
        &[common::b_words(), common::c_words(), common::k_words()],
        "",
    );
    let s = run_with("plan-two-brought.txt", &d);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let want = [
        "Brought seed 1 (Creator, creator)",
        "Brought seed 2 (Creator, creator)",
        "Brought seed (Creator, creator)",
        "Enter the creator’s seed 1",
        "Enter the creator’s seed 2",
    ]
    .map(str::to_owned);
    assert_eq!(common::flat_in_order(&s.run, &want), Ok(()));
    assert!(!s.run.err.contains("Brought seed 3"));
    assert_eq!(
        hand_back(&s)
            .keys
            .iter()
            .map(|k| k.letter)
            .collect::<String>(),
        "BCK"
    );
}

#[test]
fn ms_brought_same_words_twice_says_so() {
    let d = brought_drive(
        &[common::b_words(), common::b_words(), common::k_words()],
        "",
    );
    let s = run_with("plan-two-brought.txt", &d);
    assert_eq!(s.run.code, 2);
    let t = common::flat_err(&s.run);
    assert!(t.contains("these are the words already typed for Brought seed 1 (Creator, creator): Brought seed 2 (Creator, creator) must be a different seed"), "{t}");
    assert!(!t.contains("another way"), "{t}");
    assert!(!s.hb.exists());
}
#[test]
fn ms_brought_exchanged_pair_is_said() {
    let d = brought_drive(
        &[common::c_words(), common::b_words(), common::k_words()],
        "",
    );
    let s = run_with("plan-two-brought.txt", &d);
    let want = ["Seed C with the passphrase just typed", "It is used as Brought seed 1 (Creator, creator): mr-sitting cannot tell if it was exchanged with another seed of this person. Is this the right seed?",
        "Seed B with the passphrase just typed", "It is used as Brought seed 2 (Creator, creator): mr-sitting cannot tell"].map(str::to_owned);
    assert_eq!(common::flat_in_order(&s.run, &want), Ok(()));
    assert!(
        !s.run.err.contains("It is used as Brought seed ("),
        "the sole emergency key"
    );
}
