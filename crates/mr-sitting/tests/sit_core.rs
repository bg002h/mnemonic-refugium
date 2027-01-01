//! The drawn-key session (plan S8/S9; spec §8.1, §9.1, §9.5, §10, §11.2,
//! §5, §6, §15): one drawn key on coins (`plan-c.txt`).

use crate::common::{self, Opts, Run, RuntimeDir, Sat};
use mr_codec::Network;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;

const NAME: &str = "Seed C (Bob, cosigner)";
const ST_D_11: &str = "coin flips: type your 252 coin flips (H or T), on as many lines as you like, then an empty line to end:";
const ST_PP_01: &str = "Type your seed passphrase now (hidden).";
const ST_PP_03: &str = "the same passphrase again:";
const ST_PP_04: &str = "the two passphrases differ: type it again, twice";
const ST_PL_02: &str = "is seed C's plate \"SEED C: SIGNING DEVICE ONLY\" written correctly? y = yes, check it now; n = no, show it again";
const ST_PL_03: &str = "check seed C's plate \"SEED C: SIGNING DEVICE ONLY\": type it from the paper, not from memory: either its 24 words or its ms1 string (one of the two, not both), then an empty line. Then mr-sitting asks the passphrase of seed C";
const ST_PL_04: &str = "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" is checked: it matches";
const ST_PL_07: &str = "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" was not read: the words' checksum fails: a word is mistyped, or two are swapped";
const ST_PL_09: &str =
    "type it again (a), make it again (e), make it on steel instead (f), or stop the sitting (q)?";
const ST_UI_02: &str = "answer y or n";
const ST_D_12_251: &str = "coins: give exactly 252 flips (H/T), you gave 251";
const Q9: &str = "every source gives mixed bits: this input is a test pattern or a mistake";
const ST_D_17: &str = "these draws are a published test vector's: the seed's words are guessable from the spec; draw again";

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn numbered_words() -> String {
    common::c_words()
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| format!("{} {w}", i + 1))
        .collect::<Vec<_>>()
        .join(" ")
}

fn ms1_grouped() -> String {
    let s = mr_codec::root::entropy_plate_string(&common::c_entropy()).expect("ms1");
    s.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ascii"))
        .collect::<Vec<_>>()
        .chunks(10)
        .map(|row| row.join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn hex8(fp: impl std::fmt::Display) -> String {
    fp.to_string()
}

fn seed_c(pass: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, &common::c_entropy(), pass).expect("seed")
}

fn mutated_words() -> String {
    let w = common::c_words();
    let bad = w.replacen("cash", "dog", 1);
    assert!(
        mr_codec::root::words_entropy(&bad).is_none(),
        "the mistyped word must break the checksum"
    );
    bad
}

fn read_hb(s: &Sat) -> handback::HandBack {
    let bytes = std::fs::read(&s.hb).expect("the hand-back was written");
    handback::parse(&bytes).expect("a valid hand-back")
}

/// The letter-C sitting on signet (SI-SKIP `skip`: no backups): the approval route's happy path.
fn happy() -> Sat {
    common::sit_approval("plan-c.txt", "")
}

/// The sitting that makes every backup: Dave's brought seed K at seat @0 and the drawn seed C at
/// seat @1, on main (plan-kc-main.txt, architect-bw-mr2-stops-1210 Q1 rule 6).
fn happy_kc() -> Sat {
    common::sit_approval("plan-kc-main.txt", "")
}

/// `plan-kc-main.txt` driven by `d`.
fn kc_with(d: &common::drive::Drive) -> Sat {
    let rt = RuntimeDir::new();
    let (hb, run) = common::sit_approval_in(&rt, "plan-kc-main.txt", "", d, &Opts::wrapped(&rt.0));
    Sat { rt, hb, run }
}

/// The drive of plan-kc-main.txt.
fn kc_drive() -> common::drive::Drive {
    common::drive::approval_drive("plan-kc-main.txt")
}

/// C's key block of a hand-back.
fn key_c(h: &handback::HandBack) -> &handback::Key {
    h.keys.iter().find(|k| k.letter == 'C').expect("key C")
}

#[test]
fn ms_sit_drawn_coins() {
    let s = happy_kc();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let err = squash(&r.err_text());
    assert!(err.contains(&numbered_words()), "{r:?}");
    assert!(err.contains(&squash(&ms1_grouped())), "{r:?}");
    let h = read_hb(&s);
    // Dave's brought seed K is the other key of the sitting.
    assert_eq!(h.keys.len(), 2);
    let k = key_c(&h);
    let seed = seed_c("");
    let fp = hex8(seed.master_fingerprint());
    assert_eq!(
        (k.letter, k.person.as_str(), k.role.as_str()),
        ('C', "bob", "cosigner")
    );
    assert_eq!(k.fingerprint, fp);
    assert_eq!(k.records.len(), 1);
    let rec = &k.records[0];
    let xpub = seed
        .xpub_at(&"m/270028h/0h/1h".parse().expect("path"), Network::Main)
        .expect("xpub")
        .to_string();
    assert_eq!(
        (rec.seat, rec.fingerprint.as_str(), rec.path.as_str()),
        (1, fp.as_str(), "270028h/0h/1h")
    );
    assert_eq!(rec.xpub, xpub);
    assert!(h.roots.is_empty() && h.hot.is_none());
    assert_eq!(
        (h.network.as_str(), h.plan_id.as_str()),
        ("main", "0000000c")
    );
    // Leg 1 (§11.2 steps 1-4): ST-PL-03, then after the check ST-PL-04.
    let want = [ST_PL_03.to_owned(), ST_PL_04.to_owned()];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    // `verified` is no on every route-2 hand-back: the read-back of both backups is the receipt's.
    common::assert_read_back(&s.rt, "Seed C");
    common::assert_read_back(&s.rt, "Seed K");
}

#[test]
fn ms_handback_roundtrip() {
    let s = happy();
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let bytes = std::fs::read(&s.hb).expect("hand-back");
    let h = handback::parse(&bytes).expect("parse");
    assert_eq!(handback::write(&h), bytes);
    let text = String::from_utf8(bytes).expect("utf-8");
    let order: Vec<&str> = text
        .lines()
        .filter(|l| {
            ["refugium-handback", "root ", "key ", "hot "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .collect();
    assert_eq!(order, ["refugium-handback 1", "key C"]);
}

#[test]
fn ms_sit_handback_atomic() {
    // The approval route delivers the hand-back in the result file; the harness writes it where
    // `--hand-back` says: its made-by line is what remains of the case here.
    let s = happy();
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let text = std::fs::read_to_string(&s.hb).expect("hand-back");
    assert_eq!(text.lines().next(), Some("refugium-handback 1"));
    let made = text
        .lines()
        .find(|l| l.starts_with("made-by "))
        .expect("made-by");
    let rest = made
        .strip_prefix(&format!(
            "made-by mr-sitting {} (",
            env!("CARGO_PKG_VERSION")
        ))
        .unwrap_or_else(|| panic!("made-by: {made}"));
    let commit = rest.strip_suffix(')').expect("closing paren");
    assert!(
        commit.len() == 8
            && commit
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "{made}"
    );
}

fn plates_file(rt: &RuntimeDir) -> std::path::PathBuf {
    rt.0.join("refugium-sitting").join("plates")
}

#[test]
fn ms_sit_all_equal() {
    let h252 = "H".repeat(252);
    let d = common::drive::approval_drive("plan-c.txt").over(
        "coin flips: type your",
        0,
        &[&format!("{h252}\r"), "\r"],
    );
    let rt = RuntimeDir::new();
    let (_hb, r) = common::sit_approval_in(&rt, "plan-c.txt", "", &d, &Opts::wrapped(&rt.0));
    assert_eq!(r.code, 0, "{r:?}");
    let flat = common::flat_err(&r);
    assert!(flat.contains(Q9), "{r:?}");
    let want = [Q9.to_owned(), ST_D_11.to_owned()];
    assert_eq!(common::flat_in_order(&r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_bad_yn_answer() {
    // C's plate is the second "written correctly?" screen (K's is the first).
    let d = kc_drive().over("written correctly? y = yes", 1, &["x\r"]);
    let s = kc_with(&d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_PL_02.to_owned(),
        ST_PL_02.to_owned(),
        ST_UI_02.to_owned(),
        ST_PL_02.to_owned(),
        ST_PL_03.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_coins_count() {
    let coins = common::c_coins();
    let short = &coins[..251];
    let d = common::drive::approval_drive("plan-c.txt").over(
        "coin flips: type your",
        0,
        &[&format!("{short}\r"), "\r"],
    );
    let rt = RuntimeDir::new();
    let (_hb, r) = common::sit_approval_in(&rt, "plan-c.txt", "", &d, &Opts::wrapped(&rt.0));
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_D_11.to_owned(),
        ST_D_12_251.to_owned(),
        ST_D_11.to_owned(),
    ];
    assert_eq!(common::flat_in_order(&r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_eof_stops() {
    // The TUI has no end of input: its stop is Ctrl-Q then `y`, here at the first plate check
    // (the wallet is finalized, no backup is checked: SI-STOP-B).
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = kc_drive().until("type it from the paper");
    let bodies = common::drive::drive(&mut p, &d);
    p.send("\x11");
    p.wait_body("SI-Q-B after Ctrl-Q", |r| {
        crate::tui::has(r, common::SI_Q_B)
    });
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_B),
        "{r:?}"
    );
    assert!(!rt.0.join("hb").exists(), "no hand-back");
    assert!(
        !rt.0.join("refugium-sitting").exists(),
        "the RAM folder is wiped"
    );
}

#[test]
fn ms_sit_published_drawn() {
    let published = format!("{}{}T", "T".repeat(15), "TH".repeat(118));
    assert_eq!(published.len(), 252);
    let d = common::drive::approval_drive("plan-c.txt").over(
        "coin flips: type your",
        0,
        &[&format!("{published}\r"), "\r"],
    );
    let rt = RuntimeDir::new();
    let (_hb, r) = common::sit_approval_in(&rt, "plan-c.txt", "", &d, &Opts::wrapped(&rt.0));
    assert_eq!(r.code, 0, "{r:?}");
    let want = [ST_D_11.to_owned(), ST_D_17.to_owned(), ST_D_11.to_owned()];
    assert_eq!(common::flat_in_order(&r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_passphrase_prompts() {
    let mut d = kc_drive()
        .over("Use a BIP39 passphrase with this seed?", 0, &["y"])
        .over("Type your seed passphrase now", 0, &["a\r"])
        .over("the same passphrase again:", 0, &["b\r"]);
    d.pass = vec![('C', "x".to_owned())];
    let s = kc_with(&d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let st_pp_06 =
        mr_codec::error::t22_seed_form(0).replacen("seed 0's plate", "seed C's plate", 1);
    let want = [
        ST_PP_01.to_owned(),
        ST_PP_03.to_owned(),
        ST_PP_04.to_owned(),
        ST_PP_01.to_owned(),
        ST_PP_03.to_owned(),
        st_pp_06.clone(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    // The typed passphrases are never shown.
    assert!(
        !r.err_lines()
            .iter()
            .any(|l| l == "x" || l == "a" || l == "b"),
        "{r:?}"
    );
    // The fingerprint is the one with the passphrase.
    let h = read_hb(&s);
    assert_eq!(
        key_c(&h).fingerprint,
        hex8(seed_c("x").master_fingerprint())
    );
}

/// ST-PP-10: a passphrase with a space at an end is asked for again.
#[test]
fn ms_sit_passphrase_edge_space() {
    let mut d = kc_drive()
        .over("Use a BIP39 passphrase with this seed?", 0, &["y"])
        .over("Type your seed passphrase now", 0, &["x \r", "x\r"]);
    d.pass = vec![('C', "x".to_owned())];
    let s = kc_with(&d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(
        common::flat_in_order(r, &[ST_PP_10.to_owned(), ST_PP_03.to_owned()]),
        Ok(()),
        "{r:?}"
    );
    let h = read_hb(&s);
    assert_eq!(
        key_c(&h).fingerprint,
        hex8(seed_c("x").master_fingerprint())
    );
}

/// A sitting takes a passphrase of 1 to 100 printable ASCII characters (ruling
/// of 2026-11-23): another one is asked for again.
#[test]
fn ms_sit_passphrase_limit() {
    let mut d = kc_drive()
        .over("Use a BIP39 passphrase with this seed?", 0, &["y"])
        .over("Type your seed passphrase now", 0, &["caf\u{e9}\r", "x\r"]);
    d.pass = vec![('C', "x".to_owned())];
    let s = kc_with(&d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let line = "the passphrase holds a character at place 4 that is not printable ASCII, so it was not used. Type a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. A seed that already has another passphrase cannot be used in this sitting.";
    assert_eq!(
        common::flat_in_order(r, &[line.to_owned(), ST_PP_03.to_owned()]),
        Ok(()),
        "{r:?}"
    );
    assert_eq!(
        key_c(&read_hb(&s)).fingerprint,
        hex8(seed_c("x").master_fingerprint())
    );
}

const ST_PP_10: &str = "the passphrase begins or ends with spaces, tabs or a byte-order mark, so it was not used. If they are only a slip, type it again without them. If they are part of the passphrase, this sitting cannot take it: stop the sitting (Ctrl-C) and run the same command again with --passphrase-exact added after `mr-sitting sit`. Stopping loses the rolls and wipes the seeds made so far. The flag takes every passphrase in the new sitting exactly as typed.";

/// The whole road ST-PP-10 names for a passphrase that does end in a space:
/// refused, Ctrl-C, the same plan and hand-back again with
/// `--passphrase-exact`, and the wallet of the true passphrase.
#[test]
fn ms_sit_passphrase_edge_space_stop_then_exact() {
    let d = kc_drive()
        .over("Use a BIP39 passphrase with this seed?", 0, &["y"])
        .over("Type your seed passphrase now", 0, &["x \r"])
        .until("(Ctrl-C)");
    let rt = RuntimeDir::new();
    let (hb, r) = common::sit_approval_stop_in(&rt, "plan-kc-main.txt", &d, &Opts::wrapped(&rt.0));
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::flat_in_order(&r, &[ST_PP_10.to_owned()]),
        Ok(()),
        "{r:?}"
    );
    assert!(!hb.exists(), "a stopped sitting wrote a hand-back");

    let mut d = kc_drive().over("Use a BIP39 passphrase with this seed?", 0, &["y"]);
    d.pass = vec![('C', "x ".to_owned())];
    let (hb, run) = common::sit_approval_again_in(
        &rt,
        "plan-kc-main.txt",
        &["--passphrase-exact"],
        &d,
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(run.code, 0, "{run:?}");
    let s = Sat { rt, hb, run };
    assert_eq!(
        key_c(&read_hb(&s)).fingerprint,
        hex8(seed_c("x ").master_fingerprint())
    );
}

#[test]
fn ms_sit_plate_mistyped() {
    // C's plate check is the second "type it from the paper" screen: a mistyped line, then `a`
    // (type it again), then the right words.
    let d = kc_drive().over(
        "type it from the paper",
        1,
        &[&format!("{}\r", mutated_words()), "\r"],
    );
    let s = kc_with(&d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        // §W6: in the TUI the seed form (ST-SF-09) shows before ST-PL-03 reaches the transcript.
        "Use SEED C: SIGNING DEVICE ONLY. Scan its ms1 or CompactSeedQR".to_owned(),
        ST_PL_07.to_owned(),
        ST_PL_09.to_owned(),
        ST_PL_03.to_owned(),
        ST_PL_04.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    // The mistyped plate was read again: both backups are read back in the receipt.
    common::assert_read_back(&s.rt, "Seed C");
    common::assert_read_back(&s.rt, "Seed K");
}

#[test]
fn ms_sit_transcript_drawn() {
    let s = happy_kc();
    let r: &Run = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        format!("{NAME} how are this seed's random bits drawn?"),
        ST_D_11.to_owned(),
        format!("{NAME} Seed passphrase for Bob. Use a BIP39 passphrase with this seed?"),
        "no passphrase: seed C has none".to_owned(),
        ST_PL_02.to_owned(),
        ST_PL_03.to_owned(),
        ST_PL_04.to_owned(),
        "Every backup was read back.".to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_plan_letter_a_warns() {
    let rt = RuntimeDir::new();
    let plan_text = std::fs::read_to_string(common::fixture("plan-c.txt"))
        .expect("plan-c")
        .replace("key C", "key A");
    let plan = rt.0.join("plan-a.txt");
    std::fs::write(&plan, plan_text).expect("write the plan");
    let (hb, r) = common::sit_approval_in(
        &rt,
        plan.to_str().unwrap(),
        "",
        &common::drive::approval_drive("plan-c.txt"),
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(r.code, 0, "{r:?}");
    let w1 = "letter A is a root's by convention; this seed's plate is titled SEED A: SIGNING DEVICE ONLY, a root's ROOT 1: OFFLINE COMPUTER ONLY";
    assert!(common::flat_err(&r).contains(w1), "{r:?}");
    assert!(
        !r.err_lines()
            .iter()
            .any(|l| l.starts_with("warning: seed A")),
        "{r:?}"
    );
    let h = handback::parse(&std::fs::read(&hb).expect("hand-back")).expect("parse");
    assert_eq!(h.keys[0].letter, 'A');
}

// ---- architect RED rows (readings 18-28 ruling, E-SIT-17, -20, -21) ----

#[test]
fn ms_sit_check_screen_named() {
    let s = happy_kc();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let flat = common::flat_err(r);
    assert!(
        flat.contains(&format!("{NAME} {}", squash(ST_PL_03))),
        "{r:?}"
    );
    // E-SIT-17's layout: the ST-NAME alone, then words 1-4 on the first grid line.
    let grid = squash(&common::unbroken(
        " 1 cash       2 dog        3 negative   4 stem",
    ));
    assert!(flat.contains(&format!("{NAME} {grid}")), "{r:?}");
}

#[test]
fn ms_sit_stop_at_end_prompt() {
    // After delivery (the result is written, the wallet delivered) the stop is SI-STOP-C: the
    // TUI's Ctrl-Q then `y` at the last screen's Enter.
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = common::drive::approval_drive("plan-c.txt").until("Press Enter to continue.");
    let bodies = common::drive::drive(&mut p, &d);
    p.send("\x11");
    p.wait_body("SI-Q-C after Ctrl-Q", |r| {
        crate::tui::has(r, common::SI_Q_C)
    });
    p.send("y");
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_C),
        "{r:?}"
    );
    assert!(
        common::delivered_result(&rt.0).is_some(),
        "the result is kept"
    );
}

#[test]
fn duplicate_signing_seats_stop_before_handback_or_engraving() {
    let rt = common::RuntimeDir::new();
    let plan = rt.0.join("duplicate.plan");
    let mut text = std::fs::read_to_string(common::fixture("plan-c.txt")).unwrap();
    text.push_str("seat @2 m/270028h/1h/1h\n");
    std::fs::write(&plan, text).unwrap();
    // The finalizer refuses such a wallet, so it is refused before the first question.
    let approval = common::approval_fixture(plan.to_str().unwrap(), &rt.0);
    let seam = common::seam();
    std::fs::write(
        seam.dir().join("mr-finalize-sitting"),
        crate::start::refusing("mr: seat @2: one key fills one seat; give each seat its own key"),
    )
    .unwrap();
    let said = crate::start::trial_stops(&seam, &approval, &rt);
    assert!(
        said.contains("one key fills one seat; give each seat its own key\nChange the wallet"),
        "{said}"
    );
}

/// rv-codex1206-mr-s1 I2 and s2 I5: `restore-sheet` never assumes a network. Without `--network`
/// it stops before any host check, consent or prompt, opens no file, and names the flag; the
/// mainnet consent texts (made for key creation) never appear for a read-only restore.
#[test]
fn rv_restore_sheet_without_network_is_refused() {
    let rt = common::RuntimeDir::new();
    let photo = rt.0.join("sheet.png");
    std::fs::write(&photo, b"not read").unwrap();
    let photo = photo.to_str().unwrap();
    for args in [
        vec!["restore-sheet", "--photo", photo],
        vec!["restore-sheet", "--photo", photo, "--holder"],
        vec!["restore-sheet", "--scan"],
        vec!["restore-sheet", "--scan", "--holder"],
    ] {
        let run = common::run(
            &common::sitting_bin(),
            &args,
            "",
            &common::Opts::wrapped(&rt.0),
        );
        let lines = run.err_lines().join("\n");
        assert_eq!(run.code, 64, "{args:?}: {lines}");
        assert!(
            lines.contains("--network")
                && !lines.contains("mainnet")
                && !lines.contains("sentence"),
            "{args:?}: {lines}"
        );
    }
}

// ---- route 2 (SI-5, SI-7d): REPLACE tests of architect-bw-mr2a-cont-1210 Q1 ----

/// ST-LINK-01's tail, route 2's.
const R2_LINK_TAIL: &str = "and mr-sitting never makes one there: another program or person made it, as an attacker does to make mr-sitting overwrite or delete other files; mr-sitting deleted it without following or opening it, so no other file was changed";

/// The sitting's workspace folder (`<runtime>/state/refugium/sittings/public-*`, the only one).
fn workspace(rt: &RuntimeDir) -> std::path::PathBuf {
    let base = rt.0.join("state/refugium/sittings");
    std::fs::read_dir(&base)
        .expect("the sittings folder")
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("public-"))
        })
        .expect("the workspace")
}

/// plan-c (signet, skip) on route 2. At the method screen, before the hand-back is written,
/// `plant` runs on the workspace. With `at_fail`, the drive then waits for the HAND-BACK WRITE
/// FAILED screen, runs `at_fail`, and answers it with Enter. Returns the run's runtime folder, the
/// workspace, the exit code and every body the drive answered.
fn ws_run(
    plant: &dyn Fn(&std::path::Path),
    at_fail: Option<&dyn Fn(&std::path::Path)>,
) -> (RuntimeDir, std::path::PathBuf, i32, Vec<Vec<String>>) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = common::drive::approval_drive("plan-c.txt");
    let mut bodies = common::drive::drive(
        &mut p,
        &d.clone().until("Press Enter for 1, or type 2, 3 or 4"),
    );
    let ws = workspace(&rt);
    plant(&ws);
    if let Some(f) = at_fail {
        bodies.extend(common::drive::drive(
            &mut p,
            &d.clone()
                .until("fix the drive and press Enter to try again"),
        ));
        bodies.push(p.term().body());
        f(&ws);
        p.send("\r");
    }
    bodies.extend(common::drive::drive(&mut p, &d));
    let code = p.finish();
    (rt, ws, code, bodies)
}

/// SI-5 (REPLACE ms_sit_handback_write_failure, ms_sit_hand_back_tmp_folder): a folder at the
/// workspace's `handback.txt.tmp` fails the write; the screen says so and waits for Enter; the folder
/// is not touched; after it is removed, Enter writes the hand-back and the sitting is delivered.
#[test]
fn ms_sit_r2_handback_write_retry() {
    let inside: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);
    let (rt, ws, code, bodies) = ws_run(
        &|ws| {
            std::fs::create_dir(ws.join("handback.txt.tmp")).expect("mkdir");
            std::fs::write(ws.join("handback.txt.tmp/inside"), b"keep me").expect("write");
        },
        Some(&|ws| {
            let tmp = ws.join("handback.txt.tmp");
            assert!(
                tmp.is_dir(),
                "the folder is still there at the failure screen"
            );
            *inside.lock().expect("lock") = std::fs::read(tmp.join("inside")).ok();
            std::fs::remove_dir_all(&tmp).expect("rm");
        }),
    );
    assert_eq!(
        inside.lock().expect("lock").as_deref(),
        Some(&b"keep me"[..]),
        "the folder is left as it is"
    );
    let hb = ws.join("handback.txt");
    let want = squash(&format!(
        "HAND-BACK WRITE FAILED the hand-back could not be written to {} ({}.tmp is a folder): fix the drive and press Enter to try again",
        hb.display(),
        hb.display()
    ));
    let at_fail = bodies
        .iter()
        .map(|b| squash(&b.join(" ")))
        .find(|b| b.contains("HAND-BACK WRITE FAILED"))
        .expect("the failure screen");
    assert!(at_fail.contains(&want), "{at_fail}");
    assert!(
        !at_fail.contains("Press Enter to check the wallet."),
        "{at_fail}"
    );
    assert_eq!(code, 0, "{bodies:?}");
    handback::parse(&std::fs::read(&hb).expect("the hand-back")).expect("it parses");
    assert!(
        common::delivered_result(&rt.0).is_some(),
        "delivered after the retry"
    );
}

/// SI-5 (REPLACE ms_sit_hand_back_tmp_link_removed, ms_sit_hand_back_tmp_link_eof): a link at the
/// workspace's `handback.txt.tmp` is removed unfollowed, ST-LINK-01 is shown and acknowledged with
/// its own Enter before the next step, and the hand-back is written.
#[test]
fn ms_sit_r2_handback_tmp_link_removed() {
    let decoy = RuntimeDir::new();
    let victim = decoy.0.join("victim");
    std::fs::write(&victim, b"keep me").expect("write");
    let v2 = victim.clone();
    let (_rt, ws, code, bodies) = ws_run(
        &move |ws| std::os::unix::fs::symlink(&v2, ws.join("handback.txt.tmp")).expect("symlink"),
        None,
    );
    let tmp = ws.join("handback.txt.tmp");
    assert_eq!(code, 0, "{bodies:?}");
    assert_eq!(
        std::fs::read(&victim).ok().as_deref(),
        Some(&b"keep me"[..])
    );
    let hb = ws.join("handback.txt");
    assert!(std::fs::symlink_metadata(&hb).expect("hb").is_file());
    handback::parse(&std::fs::read(&hb).expect("read")).expect("it parses");
    assert!(std::fs::symlink_metadata(&tmp).is_err(), "the link is gone");
    let link = squash(&format!(
        "warning: {} was a link to {}, {R2_LINK_TAIL}",
        tmp.display(),
        victim.display()
    ));
    let first = bodies
        .iter()
        .map(|b| squash(&b.join(" ")))
        .find(|b| b.contains(&link))
        .expect("ST-LINK-01 on a screen");
    // The acknowledgement waits for its own Enter (ST-UI-01) before the next step.
    assert!(first.ends_with("press Enter to go on"), "{first}");
    assert!(
        !first.contains("Press Enter to check the wallet."),
        "{first}"
    );
}

/// SI-5 (REPLACE ms_sit_hand_back_tmp_file_unlinked): a hard link at the workspace's
/// `handback.txt.tmp` is unlinked, not opened: the other name keeps its bytes and no link warning
/// is shown.
#[test]
fn ms_sit_r2_handback_tmp_file_unlinked() {
    let (_rt, ws, code, bodies) = ws_run(
        &|ws| {
            std::fs::write(ws.join("victim"), b"keep me").expect("write");
            std::fs::hard_link(ws.join("victim"), ws.join("handback.txt.tmp")).expect("link");
        },
        None,
    );
    assert_eq!(code, 0, "{bodies:?}");
    assert_eq!(
        std::fs::read(ws.join("victim")).ok().as_deref(),
        Some(&b"keep me"[..])
    );
    assert!(
        !bodies
            .iter()
            .any(|b| squash(&b.join(" ")).contains("mr-sitting never makes one there")),
        "{bodies:?}"
    );
    handback::parse(&std::fs::read(ws.join("handback.txt")).expect("read")).expect("it parses");
}

/// SI-7d (REPLACE ms_sit_engrave_no_resends): a paper copy writes no plates file; `n` at "written
/// correctly?" shows the words again (twice in all); both seeds are read back in the receipt.
#[test]
fn ms_sit_r2_paper_no_plates_file() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = kc_drive();
    let plates = plates_file(&rt);
    let mut bodies = common::drive::drive(&mut p, &d.clone().until("written correctly? y = yes"));
    assert!(!plates.exists(), "no plates file at the paper copy");
    assert!(
        !plates.with_extension("tmp").exists(),
        "no plates.tmp at the paper copy"
    );
    bodies.extend(common::drive::drive(
        &mut p,
        &d.clone().over("written correctly? y = yes", 0, &["n\r"]),
    ));
    let code = p.finish();
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(r.code, 0, "{r:?}");
    let k = common::k_words();
    let w: Vec<&str> = k.split(' ').collect();
    let row1 = format!(" 1 {:<10} 2 {:<10} 3 {:<10} 4 {}", w[0], w[1], w[2], w[3]);
    let prompt = "written correctly? y = yes";
    let answers = d.answered.borrow();
    let first = answers
        .iter()
        .position(|&r| r == prompt)
        .expect("first paper copy");
    // SI-7d: n returns to the paper copy before it asks for confirmation again.
    assert_eq!(
        &answers[first..first + 3],
        &[prompt, "Press Enter when the backup is done", prompt],
        "n must show the copy and ask again"
    );
    assert_eq!(
        answers.iter().filter(|&&r| r == prompt).count(),
        3,
        "K twice, C once"
    );
    assert_eq!(
        r.err
            .lines()
            .filter(|l| l.trim_end() == row1.trim_end())
            .count(),
        2,
        "the words shown at the copy and once again after n"
    );
    common::assert_read_back(&rt, "Seed K");
    common::assert_read_back(&rt, "Seed C");
    let it = common::receipt_item(&rt, "Seed K");
    assert_eq!(it["copies"][0]["form"], "paper", "{it}");
    let it = common::receipt_item(&rt, "Seed C");
    assert_eq!(it["copies"][0]["form"], "paper", "{it}");
}

/// REPLACE ms_sit_closing_tmp_link_removed (E-SIT-46 on route 2): a symlink at the workspace's
/// `closing-out.txt.tmp` is deleted unopened; the victim keeps its bytes; closing-out.txt is a
/// regular file; ST-LINK-01 shows and waits for its own Enter.
#[test]
fn ms_r2_closing_out_tmp_link_removed() {
    let decoy = RuntimeDir::new();
    let victim = decoy.0.join("victim");
    std::fs::write(&victim, b"keep me").expect("write");
    let v2 = victim.clone();
    let (_rt, ws, code, bodies) = ws_run(
        &move |ws| {
            std::os::unix::fs::symlink(&v2, ws.join("closing-out.txt.tmp")).expect("symlink")
        },
        None,
    );
    let tmp = ws.join("closing-out.txt.tmp");
    assert_eq!(code, 0, "{bodies:?}");
    assert_eq!(
        std::fs::read(&victim).ok().as_deref(),
        Some(&b"keep me"[..])
    );
    let out = ws.join("closing-out.txt");
    assert!(
        std::fs::symlink_metadata(&out)
            .expect("closing-out")
            .is_file()
    );
    assert!(std::fs::symlink_metadata(&tmp).is_err(), "the link is gone");
    let link = squash(&format!(
        "warning: {} was a link to {}, {R2_LINK_TAIL}",
        tmp.display(),
        victim.display()
    ));
    let first = bodies
        .iter()
        .map(|b| squash(&b.join(" ")))
        .find(|b| b.contains(&link))
        .expect("ST-LINK-01 on a screen");
    assert!(first.ends_with("press Enter to go on"), "{first}");
}

#[test]
fn ms_two_keys_one_person_whole_sitting() {
    // Use the existing public B and C backups, with different draws for each seat.
    let entropy = common::entropy_of(&common::b_words());
    let coins: String = (4..256)
        .map(|i| {
            if entropy[i / 8] & (128 >> (i % 8)) == 0 {
                'T'
            } else {
                'H'
            }
        })
        .collect();
    let d =
        common::drive::Drive::c().over("coin flips: type your", 0, &[&format!("{coins}\r"), "\r"]);
    let s = common::sit_approval_with("plan-two-draws.txt", &d);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let h = read_hb(&s);
    assert_eq!(h.keys.len(), 2);
    for (i, k) in h.keys.iter().enumerate() {
        assert_eq!(k.letter, ['B', 'C'][i]);
        assert_eq!(k.person, "creator");
        assert_eq!(k.records[0].seat as usize, i);
    }
    let result = common::delivered_result(&s.rt.0).expect("wallet result");
    let receipt = &result["receipt"];
    assert_eq!(receipt["wallet_check"], "passed");
    assert_eq!(receipt["test_network_skip"], false);
    for label in ["Seed B", "Seed C"] {
        let item = receipt["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["label"] == label)
            .expect("seed backup");
        assert_eq!(item["state"], "verified");
        assert!(!item["copies"].as_array().unwrap().is_empty());
    }
}
