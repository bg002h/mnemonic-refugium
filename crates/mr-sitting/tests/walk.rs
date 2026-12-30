//! The W1 walk fold (Brian's walk 2026-11-18, spec E-SIT-47 … E-SIT-58):
//! the texts and defaults the walk changed, each row through the binary. MR-2a: on the approval
//! route (a screen of the TUI keeps the screens above it, so a text is looked for flattened).

use crate::common::drive::{self, Drive};
use crate::common::{self, Opts, RuntimeDir};
use crate::sit_hot::full_child;

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the run's screens hold `text` (flattened).
fn shows(r: &common::Run, text: &str) -> bool {
    common::flat_err(r).contains(&squash(text))
}

/// The run's screens hold each of `want`, flattened, in order.
fn in_order(r: &common::Run, want: &[&str]) {
    let w: Vec<String> = want.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(common::flat_in_order(r, &w), Ok(()), "{r:?}");
}

/// plan-full.txt (signet, skip) with the brought seed K: the hot child found at once.
fn full() -> common::Sat {
    let mut d = Drive::c().skipping();
    d.brought = vec![common::k_words()];
    common::sit_approval_with("plan-full.txt", &d)
}

/// plan-kc-main (main, every backup made) with the brought seed K and the answers `over` at the
/// plate checks (K's is the first, seed C's the second).
fn kc(d: Drive) -> common::Sat {
    let mut d = d.bounded(300);
    d.brought = vec![common::k_words()];
    common::sit_approval_with("plan-kc-main.txt", &d)
}

/// E-SIT-47, E-SIT-48 (divergences 2, 3): under an 8 MiB memlock limit,
/// `--help`, a refused plan and `root` print no ST-HARD-01 (W1b: the lock
/// holds).
#[test]
fn ms_walk_hardening_secret_paths() {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.memlock_8m = true;
    let help = common::run(&common::sitting_bin(), &["--help"], "", &o);
    assert_eq!(help.code, 0, "{help:?}");
    assert!(!help.err.contains("warning: could not"), "{help:?}");
    let missing = rt.0.join("no-such-plan");
    let hb = rt.0.join("hb");
    let refused = common::run(
        &common::sitting_bin(),
        &[
            "sit",
            "--plan",
            missing.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        "",
        &o,
    );
    assert_eq!(refused.code, 32, "{refused:?}");
    assert!(!refused.err.contains("warning: could not"), "{refused:?}");
    let root = common::run(
        &common::sitting_bin(),
        &[
            "root",
            "--network",
            "signet",
            "--letters",
            "B,D",
            "--from",
            "coins",
        ],
        // The empty line ends the draws; two empty lines are the passphrase
        // (none) and its repeat: end of input there is refused (secmn pp-s1-3).
        &format!("{}\n\n\n\n", common::root_coins()),
        &o,
    );
    assert_eq!(root.code, 0, "{root:?}");
    // W1b: the lock holds at 8 MiB, so `root` prints no ST-HARD-01 either.
    assert!(!root.err.contains("warning: could not"), "{root:?}");
}

/// E-SIT-49, E-SIT-50 (divergences 4, 4+, 5, 11): the brought seed's screen
/// says which letters end the session; its passphrase follows its letter,
/// before root 1's method.
#[test]
fn ms_walk_brought_letter_and_passphrase() {
    let s = full();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    in_order(
        r,
        &[
            "the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P), and any letter is fine but B, C or D, which this card's other seeds have: one of those ends the session, before any draw",
            "type this seed's 12 or 24 words, or its ms1 string",
            "its letter is K (read from its words)",
            "Does this seed already use a BIP39 passphrase?",
            "no passphrase: seed K has none",
            "how are this seed's random bits drawn?",
        ],
    );
}

/// E-SIT-50, ST-BR-12 (reviewer I-1, I-2): two brought seeds. The first's
/// passphrase comes before the second's screen, and the second's ST-BR-12
/// names the first's letter (one letter: "but K").
#[test]
fn ms_walk_two_brought_order() {
    let mut d = Drive::c().skipping();
    d.brought = vec![common::k_words(), common::b_words()];
    let s = common::sit_approval_with("plan-kk.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let flat = common::flat_err(r);
    // The first seed's screen names no letter to avoid: nothing follows "A to P)" on its sentence.
    let head = "the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P)";
    let at = flat.find(head).expect("the first ST-BR-12");
    assert!(
        !flat[at + head.len()..].starts_with(", and any letter is fine"),
        "{r:?}"
    );
    in_order(
        r,
        &[
            head,
            "type this seed's 12 or 24 words, or its ms1 string",
            "its letter is K (read from its words)",
            "Does this seed already use a BIP39 passphrase?",
            "no passphrase: seed K has none",
            "the plan needs no particular letter for this seed: its letter is read from its words (the first 4 bits of its entropy, A to P), and any letter is fine but K, which this card's other seeds have: one of those ends the session, before any draw",
            "its letter is B (read from its words)",
        ],
    );
}

/// E-SIT-52, E-SIT-53, E-SIT-57 (divergences 6-10): the method's meanings,
/// every passphrase's outcome, root 1's own fingerprint line, seed D's line.
#[test]
fn ms_walk_passphrase_and_grown_lines() {
    let s = full();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        shows(
            r,
            "how are this seed's random bits drawn? [1] dice, hand-checkable (selected) more rolls, and each word can be checked by hand from its rolls [2] dice, hashed fewer rolls, mixed by SHA-256, so no word can be checked by hand [3] coin flips [4] Entropia pills Press Enter for 1, or type 2, 3 or 4:"
        ),
        "{r:?}"
    );
    for who in ["root 1", "seed B", "seed C", "seed K"] {
        assert!(
            shows(r, &format!("no passphrase: {who} has none")),
            "{who}: {r:?}"
        );
    }
    let flat = common::flat_err(r);
    let fp = flat
        .split("Root 1 fingerprint: ")
        .nth(1)
        .unwrap_or_else(|| panic!("no ST-PP-09: {r:?}"));
    assert!(fp[..8].chars().all(|c| c.is_ascii_hexdigit()), "{fp}");
    assert!(
        fp[8..].starts_with(
            ". You can record this fingerprint to compare when you restore the root. A mismatch means you restored a different root."
        ),
        "{fp}"
    );
    assert!(!flat.contains("compare it with what `mr child`"), "{r:?}");
    assert!(
        shows(
            r,
            "Seed D (Carol, Heir), grown from root 1 seed D is grown from root 1: made now, with no passphrase (only the root holder's own grown seeds are asked one). Its words and its plate, SEED D: SIGNING DEVICE ONLY, come later in this sitting"
        ),
        "{r:?}"
    );
}

/// E-SIT-56 (divergence 12): ST-HOT-04's form (a).
#[test]
fn ms_walk_hot_found_text() {
    let s = full();
    let r = &s.run;
    let (i, child) = full_child();
    let c = char::from(b'A' + child.letter());
    assert!(
        shows(
            r,
            &format!(
                "phone wallet seed: made from seed B by BIP-85: its child {i} at 12 words, the first child whose letter, {c}, no other seed of this card has (a card holds one seed per letter). Its words are shown with the plates, for Alice's phone wallet"
            )
        ),
        "{r:?}"
    );
    assert_eq!(r.code, 0, "{r:?}");
}

/// E-SIT-54 (divergences 13a-13e, 13g): root 1's plate screen. plan-root-e: every backup made, the
/// root's the first.
#[test]
fn ms_walk_root_plate_screen() {
    let d = Drive::c().bounded(300);
    let s = common::sit_approval_with("plan-root-e.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let keep = crate::sit_roots::KEEP;
    in_order(
        r,
        &[
            "the 24 words above are root 1's seed; the ms1 string under them is the same seed, written another way (codex32): either one alone restores root 1. Root 1 is never loaded on a signer: its plate is kept to make again the seeds grown from it (B, D, E and F), with mr-sitting child",
            "these are secrets: anyone who reads the words or the ms1 string can make root 1 and the seeds grown from it again (with root 1's passphrase, if it has one) and sign with them. Show them to no one, and photograph neither",
            &format!(
                "make backup \"{keep}\" now: write these words and the ms1 string on paper under the title \"{keep}\". Press Enter when the backup is done"
            ),
            &format!(
                "is root 1's plate \"{keep}\" written correctly? y = yes, check it now; n = no, show it again"
            ),
            &format!(
                "check root 1's plate \"{keep}\": type it from the paper, not from memory: either its 24 words or its ms1 string (one of the two, not both), then an empty line. Then mr-sitting asks the passphrase of root 1, then of seed B"
            ),
            &format!("root 1's plate \"{keep}\" is checked: it matches"),
        ],
    );
    // E-SIT-59 (divergence 13f): the ms1 string, 10 groups, then the rest.
    let l = r.err_lines();
    let p18 = l
        .iter()
        .position(|x| x.starts_with("the 24 words above are root 1's seed"))
        .expect("the 24-words line");
    let m = l[..p18]
        .iter()
        .rposition(|x| x.starts_with("ms10"))
        .expect("the ms1 line");
    assert_eq!(l[m].split(' ').count(), 10, "{}", l[m]);
    // The ms1 string is two lines; only blank lines may separate it from the sentence.
    assert!(l[m + 2..p18].iter().all(|x| x.trim().is_empty()), "{r:?}");
    assert!(l[m + 1].split(' ').count() <= 10, "{}", l[m + 1]);
}

/// E-SIT-54, E-SIT-55 (divergence 14b): a refused plate names its reason
/// and place; another seed's plate names whose it is.
#[test]
fn ms_walk_plate_refusal_reasons() {
    let words = common::c_words();
    let ws: Vec<&str> = words.split(' ').collect();
    let short = ws[..23].join(" ");
    let k = common::k_words();
    // Seed C's plate is the second check: 23 words, then seed K's plate, then (the shown) C's.
    let d = Drive::c()
        .over("type it from the paper", 1, &[&format!("{short}\r"), "\r"])
        .over("type it from the paper", 2, &[&format!("{k}\r"), "\r"]);
    let s = kc(d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    in_order(
        r,
        &[
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" was not read: it has 23 words; this plate has 24",
            "this is seed K's plate \"SEED K: SIGNING DEVICE ONLY\", not seed C's plate \"SEED C: SIGNING DEVICE ONLY\": type seed C's plate \"SEED C: SIGNING DEVICE ONLY\"",
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" is checked: it matches",
        ],
    );
    common::assert_read_back(&s.rt, "Seed C");
}

/// E-SIT-51 (divergence 14c): a plate typed by prefixes (4 letters, 3 when
/// unique, letters after the 4th mistyped) checks; 3 letters that begin
/// several words are refused naming the word.
#[test]
fn ms_walk_word_prefixes() {
    let words = common::c_words();
    let typed: Vec<String> = words
        .split(' ')
        .enumerate()
        .map(|(i, w)| match i + 1 {
            3 => "negaxyz".to_owned(),
            6 | 9 | 15 | 16 | 19 | 21 => w[..3].to_owned(),
            _ => w.chars().take(4).collect(),
        })
        .collect();
    let typed = typed.join(" ");
    let amb = words.replacen("cash", "cas", 1);
    let d = Drive::c()
        .over("type it from the paper", 1, &[&format!("{amb}\r"), "\r"])
        .over("type it from the paper", 2, &[&format!("{typed}\r"), "\r"]);
    let s = kc(d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    in_order(
        r,
        &[
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" was not read: word 1 is the start of more than one BIP-39 English word: give at least its first 4 letters",
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" is checked: it matches",
        ],
    );
    common::assert_read_back(&s.rt, "Seed C");
}

/// E-SIT-58 (divergences 17, 18): the wallet check's close (a test wallet: no backup) and the end.
#[test]
fn ms_walk_closing_and_end_texts() {
    let s = full();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    in_order(
        r,
        &[
            "Wallet check passed on tonight's seeds. No backup is made: this test wallet cannot be recovered.",
            "Who can recover what",
            "Restored from: not checked (backups skipped on a test network).",
            "Public wallet result and verification receipts delivered.",
            "Result check for the desktop:",
            "Backups were skipped on this test network. The seeds are wiped before the wallet is delivered: a seed whose words you did not write down is gone. Send this wallet test coins only.",
        ],
    );
    assert!(s.hb.exists(), "the hand-back was written");
}

/// E-SIT-58: SI-STOP-A (stopped at the method screen, nothing made) and SI-STOP-C (stopped at the
/// last screen, after the delivery; plan-full's phone wallet clause is in the receipt).
#[test]
fn ms_walk_stop_texts() {
    let stop = |p: &mut common::Pty| {
        p.send("\x11");
        p.wait_body("the quit question after Ctrl-Q", |r| {
            crate::tui::has(r, "quit the sitting?")
        });
        p.send("y");
    };
    // Early: at the method screen, before a seed is made.
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = drive::approval_drive("plan-c.txt").until("Press Enter for 1, or type 2, 3 or 4");
    let bodies = drive::drive(&mut p, &d);
    stop(&mut p);
    let code = p.finish();
    let early = drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(early.code, 130, "{early:?}");
    assert_eq!(
        common::before_19(&early.err_lines()),
        Some(common::SI_STOP_A),
        "{early:?}"
    );
    // Late: plan-full, delivered, at the last screen's Enter.
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-full.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let mut d = drive::approval_drive("plan-full.txt").until("Press Enter to continue.");
    d.brought = vec![common::k_words()];
    let bodies = drive::drive(&mut p, &d);
    stop(&mut p);
    let code = p.finish();
    let late = drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(late.code, 130, "{late:?}");
    assert_eq!(
        common::before_19(&late.err_lines()),
        Some(common::SI_STOP_C),
        "{late:?}"
    );
    assert!(common::delivered_result(&rt.0).is_some(), "{late:?}");
}
