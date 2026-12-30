//! S24: the TUI (spec §3.7, §9.2, §15 ST-D-02..06, ST-PL-17, E-SIT-36,
//! E-SIT-39..41). Each row types keys to a pty and reads what a terminal
//! would show (`common::Term`), except `ms_tui_restores_terminal`, which
//! reads the bytes.

use crate::common::drive::{self, Drive};
use crate::common::{self, Opts, Pty, RuntimeDir};
use sha2::{Digest, Sha256};

const ST_UI_03: &str = "Ctrl-C stops the session and wipes its plates file";
const NAME_C: &str = "Seed C (Bob, cosigner)";
const ST_D_01_HEAD: &str = "Roll one die. Type each result";
const ST_D_03: &str = "only the digits 1 to 6 count: that key was not counted";
const ST_D_04: &str =
    "stop: 252 bits reached. Press Enter to go on, or Backspace to take back the last roll";
const ST_D_05: &str = "no more rolls count: 252 bits are reached";
const ENTER: &str = "\r";
const BACKSPACE: &str = "\x7f";
const CTRL_C: &str = "\x03";

/// Spec §T3.3: a text is looked for in the body region's rows joined with spaces.
pub(crate) fn has(rows: &[String], needle: &str) -> bool {
    rows.join(" ").contains(needle)
}

/// plan-c.txt on the approval route to its live dice screen (method 1; the TUI is up).
fn to_dice(p: &mut Pty) {
    run_to(p, c_skip(), "Press Enter for 1, or type 2, 3 or 4");
    p.send(ENTER);
    p.wait_body("the live dice screen", |r| has(r, ST_D_01_HEAD));
}

/// The ST-D-02 line a screen shows, if any: the last row holding `bits: `.
fn d02(rows: &[String]) -> Option<String> {
    rows.iter()
        .rev()
        .find(|r| r.contains("bits: "))
        .map(|r| r.trim().to_owned())
}

fn last_rolls(rolls: &str, n: usize) -> String {
    let all: Vec<String> = rolls.chars().map(|c| c.to_string()).collect();
    all[all.len().saturating_sub(n)..].join(" ")
}

/// The approval route (MR-2a): the sitting of the fixture `name` on a pty, the TUI up.
fn start_a(name: &str) -> (RuntimeDir, common::Seam, Pty) {
    let (rt, seam, mut p) = common::approval_pty(name);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    (rt, seam, p)
}

/// [`start_a`] with `extra` flags after the sit arguments.
fn start_a_with(name: &str, extra: &[&str]) -> (RuntimeDir, common::Seam, Pty) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture(name, &rt.0);
    let (seam, mut p) = common::approval_pty_args(&rt, &approval, extra);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    (rt, seam, p)
}

/// Answers the sitting with `d` up to the screen whose body holds `until` (not yet answered).
fn run_to(p: &mut Pty, d: Drive, until: &str) {
    drive::drive(p, &d.until(until));
}

/// plan-c.txt's answers (a test network: SI-SKIP `skip`; a no-skip plan-c refuses, SI-8).
fn c_skip() -> Drive {
    drive::approval_drive("plan-c.txt")
}

/// plan-kc-main.txt (main, every backup made, brought seed K): the answers, bound 300 s.
fn kc_main() -> Drive {
    drive::approval_drive("plan-kc-main.txt").bounded(300)
}

/// Ctrl-Q, its question (ST-Q-01 before SI-5, SI-Q-B or SI-Q-C after: pinned by their own rows), `y`:
/// the sitting stops.
fn stop_q(p: &mut Pty) {
    p.send("\x11");
    p.wait_body("the quit question after Ctrl-Q", |r| {
        has(r, "quit the sitting?")
    });
    p.send("y");
}

/// plan-kc-main.txt at seed C's plate check (seed K's checks done): the form is up.
fn to_plate_c() -> (RuntimeDir, common::Seam, Pty) {
    let (rt, seam, mut p) = start_a("plan-kc-main.txt");
    run_to(&mut p, kc_main(), "Check seed C from its backup");
    (rt, seam, p)
}

#[test]
fn ms_tui_restores_terminal() {
    let (_rt, _seam, mut p) = start_a("plan-c.txt");
    let before = p.initial_termios();
    run_to(&mut p, c_skip(), "no passphrase: seed C has none");
    // SI-STOP-A: stopped before the wallet was finalized (route 2's Ctrl-Q, not Ctrl-C).
    stop_q(&mut p);
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let at = |needle: &str| {
        out.find(needle)
            .unwrap_or_else(|| panic!("no {needle:?} in {out:?}"))
    };
    let alt_on = at("\x1b[?1049h");
    let mouse_on = at("\x1b[?1000h");
    let clear3 = out
        .rfind("\x1b[3J")
        .unwrap_or_else(|| panic!("no ESC[3J in {out:?}"));
    let alt_off = out
        .rfind("\x1b[?1049l")
        .unwrap_or_else(|| panic!("no ESC[?1049l in {out:?}"));
    assert!(alt_on < clear3 && mouse_on < clear3, "{out:?}");
    assert!(clear3 < alt_off, "{out:?}");
    let end = out
        .rfind(common::SI_STOP_A)
        .unwrap_or_else(|| panic!("no SI-STOP-A in {out:?}"));
    assert!(
        alt_off < end,
        "SI-STOP-A inside the alternate screen: {out:?}"
    );
    assert!(
        common::same_termios(&before, &p.termios()),
        "termios not restored"
    );
    assert_eq!(code, 130, "{out:?}");
}

#[test]
fn ms_tui_screen_layout() {
    // The finished run's screens carry no ST-UI-03.
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    assert!(!s.run.err_text().contains(ST_UI_03), "{:?}", s.run);

    let (_rt, _seam, mut p) = start_a("plan-c.txt");
    // No screen ends with ST-UI-03 (withdrawn, spec §T15.2).
    let no_ui03 = |r: &[String]| !has(r, ST_UI_03);
    p.settle();
    let rows = p.term().body();
    assert!(no_ui03(&rows), "start screen:\n{}", rows.join("\n"));
    // The method screen shows the seed's ST-NAME (the body is a transcript: a row of its own).
    run_to(&mut p, c_skip(), "Press Enter for 1, or type 2, 3 or 4");
    p.settle();
    let rows = p.term().body();
    assert!(
        rows.iter()
            .enumerate()
            .any(|(i, r)| r.trim_end() == NAME_C && (i == 0 || rows[i - 1].trim().is_empty())),
        "method screen:\n{}",
        rows.join("\n")
    );
    assert!(no_ui03(&rows), "method screen:\n{}", rows.join("\n"));
    p.send("3\r");
    p.wait_body("the coin flips prompt", |r| {
        has(r, "type your 252 coin flips")
    });
    p.send(&format!("{}\r\r", common::c_coins()));
    // The passphrase screen: a typed passphrase shows no character.
    p.wait_body("the passphrase screen", |r| {
        has(r, "Seed passphrase for Bob.")
    });
    p.send("y");
    p.wait_body("hidden entry", |r| has(r, "Type your seed passphrase now"));
    p.send(ENTER);
    p.wait_body("empty entry refused", |r| {
        has(r, "Enter a nonempty passphrase")
    });
    p.send("zq9");
    p.settle();
    let rows = p.term().body();
    assert!(
        rows.iter()
            .enumerate()
            .any(|(i, r)| r.trim_end() == NAME_C && (i == 0 || rows[i - 1].trim().is_empty())),
        "passphrase screen:\n{}",
        rows.join("\n")
    );
    assert!(no_ui03(&rows), "passphrase screen:\n{}", rows.join("\n"));
    assert!(
        !has(&rows, "zq9") && !has(&rows, "*"),
        "a typed passphrase shows something:\n{}",
        rows.join("\n")
    );
    p.send(ENTER);
    p.wait_body("the second passphrase prompt", |r| {
        has(r, "the same passphrase again")
    });
    p.send("zq9\r");
    p.settle();
    let rows = p.term().body();
    assert!(
        !has(&rows, "zq9") && !has(&rows, "*"),
        "a typed passphrase shows something:\n{}",
        rows.join("\n")
    );
}

#[test]
fn ms_tui_dice_keys() {
    let rolls = common::dice_hand();
    let (_rt, _seam, mut p) = start_a("plan-c.txt");
    to_dice(&mut p);
    let zero = "bits: 0 of 252; last rolls:";
    p.wait_body("ST-D-02 with no roll", |r| d02(r).as_deref() == Some(zero));
    // `7` is not counted: ST-D-03, the count unchanged.
    p.send("7");
    p.wait_body("ST-D-03", |r| has(r, ST_D_03));
    assert_eq!(d02(&p.term().body()).as_deref(), Some(zero));
    // `1` counts (two bits); Backspace takes it back.
    p.send("1");
    p.wait_body("one roll counted", |r| {
        d02(r).as_deref() == Some("bits: 2 of 252; last rolls: 1") && !has(r, ST_D_03)
    });
    p.send(BACKSPACE);
    p.wait_body("the roll taken back", |r| d02(r).as_deref() == Some(zero));
    // Every roll to 252 bits: ST-D-02 shows the last ten rolls, then ST-D-04.
    p.send(&rolls);
    let full = format!("bits: 252 of 252; last rolls: {}", last_rolls(&rolls, 10));
    p.wait_body("ST-D-04 at 252 bits", |r| {
        has(r, ST_D_04) && d02(r).as_deref() == Some(full.as_str())
    });
    // A digit after it: ST-D-05, not counted.
    p.send("3");
    p.wait_body("ST-D-05", |r| has(r, ST_D_05));
    p.settle();
    let rows = p.term().body();
    assert_eq!(
        d02(&rows).as_deref(),
        Some(full.as_str()),
        "{}",
        rows.join("\n")
    );
    // Backspace after the stop takes the last roll back.
    p.send(BACKSPACE);
    let back = format!(
        "bits: 250 of 252; last rolls: {}",
        last_rolls(&rolls[..125], 10)
    );
    p.wait_body("a roll taken back after the stop", |r| {
        d02(r).as_deref() == Some(back.as_str())
    });
    drop(p);

    // A second run: Enter before 252 bits shows ST-D-06.
    let (_rt, _seam, mut p) = start_a("plan-c.txt");
    to_dice(&mut p);
    p.send("1");
    p.wait_body("one roll counted", |r| {
        d02(r).as_deref() == Some("bits: 2 of 252; last rolls: 1")
    });
    p.send(ENTER);
    p.wait_body("ST-D-06", |r| has(r, "2 of 252 bits so far: keep rolling"));
    p.settle();
    let rows = p.term().body();
    assert_eq!(
        d02(&rows).as_deref(),
        Some("bits: 2 of 252; last rolls: 1"),
        "{}",
        rows.join("\n")
    );
}

/// ST-PL-17's lines for letter C and `rolls` (E-SIT-41): bits are the
/// letter's `0010`, then each roll's bits.
fn pl17(rolls: &str) -> Vec<String> {
    let mut bits = String::from("0010");
    for c in rolls.chars() {
        bits.push_str(match c {
            '1' => "00",
            '2' => "01",
            '3' => "10",
            '4' => "11",
            '5' => "0",
            '6' => "1",
            other => panic!("not a roll: {other}"),
        });
    }
    assert_eq!(bits.len(), 256);
    let bytes: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&bits[8 * i..8 * i + 8], 2).expect("bits"))
        .collect();
    let sum = Sha256::digest(&bytes)[0];
    bits.push_str(&format!("{sum:08b}"));
    let mut out = Vec::new();
    for w in 1..=24usize {
        let start = 11 * (w - 1);
        let word = &bits[start..start + 11];
        // Roll-bit positions of the word's drawn bits (the letter takes the
        // first four bits of the entropy; the checksum follows it).
        let rs = start.saturating_sub(4);
        let re = (start + 11 - 4).min(252);
        let first = rs / 2 + 1;
        let last = (re - 1) / 2 + 1;
        let span = if rs % 2 == 1 {
            format!("rolls {first} (2nd bit)-{last}")
        } else {
            format!("rolls {first}-{last}")
        };
        let src = match w {
            1 => format!("letter C and {span}"),
            24 => format!("{span} and the checksum"),
            _ => span,
        };
        out.push(format!("word {w}: {word} from {src}"));
    }
    out
}

#[test]
fn ms_tui_dice_hand_bits_toggle() {
    let rolls = common::dice_hand();
    let want = pl17(&rolls);
    let shown = |r: &[String]| want.iter().all(|w| r.iter().any(|row| row.trim() == w));
    let none = |r: &[String]| !r.iter().any(|row| row.trim_start().starts_with("word 1:"));
    let prompt = "make backup \"SEED C: SIGNING DEVICE ONLY\" now: write these words and the ms1 string on paper under the title \"SEED C: SIGNING DEVICE ONLY\"";

    // plan-kc-main (a no-skip plan-c refuses, SI-8): seed K is brought, seed C drawn by hand dice.
    let (_rt, _seam, mut p) = start_a("plan-kc-main.txt");
    let mut d = kc_main();
    d.method = "1".into();
    d.draw = vec![rolls.clone()];
    run_to(&mut p, d, "word 24:");
    p.settle();
    let rows = p.term().body();
    assert!(
        rows.iter().any(|r| r.trim_end() == NAME_C),
        "{}",
        rows.join("\n")
    );
    assert!(shown(&rows), "{}", rows.join("\n"));
    assert!(!has(&rows, ST_UI_03), "{}", rows.join("\n"));
    let ms1 = rows
        .iter()
        .rposition(|r| r.starts_with("ms1"))
        .expect("ms1 line");
    let plate = rows
        .iter()
        .rposition(|r| r.starts_with("make backup \"SEED C: SIGNING DEVICE ONLY\""))
        .expect("the make-backup line");
    let w1 = rows
        .iter()
        .position(|r| r.trim() == want[0])
        .expect("word 1 line");
    let w24 = rows
        .iter()
        .position(|r| r.trim() == want[23])
        .expect("word 24 line");
    assert!(ms1 < w1 && w1 < w24 && w24 < plate, "{}", rows.join("\n"));
    assert!(has(&rows, prompt), "{}", rows.join("\n"));
    // `b` hides them, `b` shows them again; the make-backup line stays.
    p.send("b");
    p.wait_body("ST-PL-17 hidden", |r| none(r) && has(r, prompt));
    p.send("b");
    p.wait_body("ST-PL-17 shown again", |r| shown(r) && has(r, prompt));
    stop_q(&mut p);
    let _ = p.finish();
}

/// What a run wrote after it left the alternate screen for the last time
/// (`Term` does not model the alternate screen: what a real terminal shows
/// once `ESC[?1049l` restores the main screen is this tail).
pub(crate) fn after_restore(p: &Pty) -> String {
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let at = out
        .rfind("\x1b[?1049l")
        .unwrap_or_else(|| panic!("no ESC[?1049l in {out:?}"));
    out[at + "\x1b[?1049l".len()..].to_owned()
}

/// `verify` on a pty: `plan` and `hb`, no selector.
fn start_verify(rt: &std::path::Path, plan: &std::path::Path, hb: &std::path::Path) -> Pty {
    let mut opts = Opts::wrapped(rt);
    // This test explicitly asserts the green and red ANSI color sequences.
    opts.env.push(("TERM", "xterm-256color".into()));
    opts.env.push(("NO_COLOR", "".into()));
    Pty::start(
        &common::sitting_bin(),
        &[
            "verify",
            "--plan",
            plan.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &opts,
    )
}

/// mr#272 s2 I5: the colour of the result banner `heading` in the bytes a run wrote: green
/// (`Some(true)`) or red (`Some(false)`); what the holder is told is verified.
fn banner_is_good(all: &str, heading: &str) -> Option<bool> {
    let before = &all[..all.find(heading)?];
    let row = &before[before.rfind("\x1b[1;30;10")?..];
    if row.contains("\x1b[0m") {
        return None;
    }
    match row.as_bytes().get("\x1b[1;30;10".len()) {
        Some(b'2') => Some(true),
        Some(b'1') => Some(false),
        _ => None,
    }
}

const ST_V_01_HEAD: &str = "type the plate as recorded";
const ST_V_09: &str = "mr-sitting: stopped: the plate was not checked";

#[test]
fn ms_tui_verify_after_restore() {
    // The hand-back is the approval route's (its `core.handback`); `verify` reads the plan's text.
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-c.txt");

    // A match: ST-V-02 and ST-V-03 on the terminal after the restore.
    let mut p = start_verify(&s.rt.0, &plan, &s.hb);
    p.wait_screen("ST-V-01", |r| has(r, ST_V_01_HEAD));
    p.send(&format!("{}\r\r", common::c_words()));
    p.wait_screen("ST-PL-15", |r| has(r, "its passphrase, as bob types it"));
    p.send(ENTER);
    p.wait_screen("verification result", |r| has(r, "BACKUP VERIFIED"));
    p.send(ENTER);
    let code = p.finish();
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(
        banner_is_good(&all, "BACKUP VERIFIED"),
        Some(true),
        "not a green banner: {all:?}"
    );
    let tail = after_restore(&p);
    assert!(
        tail.contains(
            "plate SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY) is key C (bob, cosigner): matches; check the title on your backup: SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY)"
        ) && tail.contains("verify code "),
        "ST-V-02/ST-V-03 not after the restore: {all:?}"
    );
    assert!(!all.contains(ST_UI_03), "ST-UI-03 in verify: {all:?}");
    assert!(
        common::same_termios(&p.initial_termios(), &p.termios()),
        "termios not restored"
    );
    assert_eq!(code, 0, "{all:?}");

    // A mismatch (passphrase `x`): ST-V-04 after the restore, exit 1.
    let mut p = start_verify(&s.rt.0, &plan, &s.hb);
    p.wait_screen("ST-V-01", |r| has(r, ST_V_01_HEAD));
    p.send(&format!("{}\r\r", common::c_words()));
    p.wait_screen("ST-PL-15", |r| has(r, "its passphrase, as bob types it"));
    p.send("x\r");
    p.wait_screen("verification refusal", |r| has(r, "BACKUP DID NOT MATCH"));
    p.send(ENTER);
    let code = p.finish();
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(
        banner_is_good(&all, "BACKUP DID NOT MATCH"),
        Some(false),
        "not a red banner: {all:?}"
    );
    assert!(
        after_restore(&p)
            .contains("this plate has letter C; key C (bob, cosigner) does not match it"),
        "ST-V-04 not after the restore: {all:?}"
    );
    assert_eq!(code, 1, "{all:?}");

    // Ctrl-C at ST-V-01: ST-V-09 after the restore, exit 1.
    let mut p = start_verify(&s.rt.0, &plan, &s.hb);
    p.wait_screen("ST-V-01", |r| has(r, ST_V_01_HEAD));
    p.send(CTRL_C);
    let code = p.finish();
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(
        after_restore(&p).contains(ST_V_09),
        "ST-V-09 not after the restore: {all:?}"
    );
    assert_eq!(code, 130, "{all:?}");
}

#[test]
fn ms_tui_session_end() {
    // plan-kc-main (a no-skip plan-c refuses, SI-8): seed C's words screen is the one that shows
    // the backup QR.
    let (_rt, _seam, mut p) = start_a("plan-kc-main.txt");
    run_to(&mut p, kc_main(), "the 24 words above are seed C's seed");
    p.send("q");
    p.wait_screen("optional backup QR", |rows| {
        rows.iter().any(|r| r.contains("CompactSeedQR"))
            && rows.iter().any(|r| r.contains(['▀', '▄', '█']))
    });
    p.send("\x1b");
    p.wait_body("back to backup options", |rows| has(rows, "Q: view backup"));
    // The drive goes on from the words screen to the last screen (its Enter ends the sitting).
    let bodies = drive::drive(&mut p, &kc_main());
    let last = bodies.last().expect("a last screen").join(" ");
    assert!(
        last.contains("Keep this screen open until the desktop shows the wallet"),
        "{last}"
    );
    assert!(last.contains("Every backup was read back."), "{last}");
    assert!(!last.contains("is checked: it matches"), "{last}");
    let code = p.finish();
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(
        common::same_termios(&p.initial_termios(), &p.termios()),
        "termios not restored"
    );
    assert_eq!(code, 0, "{all:?}");
}

#[test]
fn ms_tui_signal_restores() {
    let (_rt, _seam, mut p) = start_a("plan-c.txt");
    run_to(&mut p, c_skip(), "Press Enter for 1, or type 2, 3 or 4");
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let alt_on = out
        .find("\x1b[?1049h")
        .unwrap_or_else(|| panic!("no ESC[?1049h in {out:?}"));
    let leave = out
        .rfind("\x1b[2J\x1b[3J\x1b[?1000l\x1b[?1006l\x1b[?1049l")
        .unwrap_or_else(|| panic!("no leaving sequence in {out:?}"));
    assert!(alt_on < leave, "{out:?}");
    // SI-STOP-A (nothing made yet) after the restore, then ST-END-19.
    let tail = after_restore(&p);
    assert!(
        tail.contains(common::SI_STOP_A),
        "SI-STOP-A not after the restore: {out:?}"
    );
    assert!(
        tail.find(common::SI_STOP_A)
            .zip(tail.find(common::ST_END_19))
            .is_some_and(|(a, b)| a < b),
        "ST-END-19 not after SI-STOP-A: {out:?}"
    );
    assert!(
        common::same_termios(&p.initial_termios(), &p.termios()),
        "termios not restored"
    );
    // Errata E105 (R10): after the wipe the run ends by SIGTERM itself.
    assert_eq!(code, -1, "{out:?}");
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
}

/// ST-PL-17's lines for root 1 of plan-root-e.txt (grown letters B, D, E, F) drawn from
/// `rolls` (each giving 2 bits): `0000`, the mask's 15 bits, the first 237
/// roll bits, the checksum (E-SIT-41's root forms).
fn pl17_root(rolls: &str) -> Vec<String> {
    let mask = mr_codec::app::root::mask_of_letters(&["B", "D", "E", "F"].map(str::to_owned));
    let mut bits = format!("0000{mask:015b}");
    for c in rolls.chars() {
        bits.push_str(match c {
            '1' => "00",
            '2' => "01",
            '3' => "10",
            '4' => "11",
            other => panic!("not a 2-bit roll: {other}"),
        });
    }
    bits.truncate(256);
    assert_eq!(bits.len(), 256);
    let bytes: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&bits[8 * i..8 * i + 8], 2).expect("bits"))
        .collect();
    let sum = Sha256::digest(&bytes)[0];
    bits.push_str(&format!("{sum:08b}"));
    let mut out = Vec::new();
    for w in 1..=24usize {
        let start = 11 * (w - 1);
        let word = &bits[start..start + 11];
        let src = if w == 1 {
            "letter A and the mask".to_owned()
        } else {
            let rs = start.max(19) - 19;
            let re = (start + 11).min(256) - 19;
            let (first, last) = (rs / 2 + 1, (re - 1) / 2 + 1);
            let span = if rs % 2 == 1 {
                format!("rolls {first} (2nd bit)-{last}")
            } else {
                format!("rolls {first}-{last}")
            };
            match w {
                2 => format!("the mask and {span}"),
                24 => format!("{span} and the checksum"),
                _ => span,
            }
        };
        out.push(format!("word {w}: {word} from {src}"));
    }
    out
}

#[test]
fn ms_tui_root_dice_hand_bits() {
    let rolls: String = common::dice_hand().chars().take(119).collect();
    let want = pl17_root(&rolls);
    // plan-root-e: every backup made, root 1's first; its draw is the hand dice.
    let (_rt, _seam, mut p) = start_a("plan-root-e.txt");
    let mut d = Drive::c().bounded(300);
    d.method = "1".into();
    d.root_draw = vec![rolls];
    run_to(&mut p, d, "word 24:");
    p.settle();
    let rows = p.term().body();
    assert!(
        rows.iter()
            .any(|r| r.trim_end() == "Root 1 (Alice, creator)"),
        "{}",
        rows.join("\n")
    );
    for w in &want {
        assert!(
            rows.iter().any(|row| row.trim() == w),
            "no {w:?} on the root's words screen:\n{}",
            rows.join("\n")
        );
    }
    stop_q(&mut p);
    let _ = p.finish();
}

/// A white sheet holding one binary QR per payload, side by side, saved at `path`.
fn write_sheet(path: &std::path::Path, payloads: &[&[u8]]) {
    use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
    let mut sheet = image::GrayImage::from_pixel(1200, 320, image::Luma([255]));
    for (slot, data) in payloads.iter().enumerate() {
        let max = Version::new(10);
        let mut scratch = vec![0; max.buffer_len()];
        let mut out = scratch.clone();
        scratch[..data.len()].copy_from_slice(data);
        let qr = QrCode::encode_binary(
            &mut scratch,
            data.len(),
            &mut out,
            QrCodeEcc::Low,
            Version::MIN,
            max,
            None,
            true,
        )
        .unwrap();
        for y in 0..qr.size() * 6 {
            for x in 0..qr.size() * 6 {
                if qr.get_module(x / 6, y / 6) {
                    sheet.put_pixel(
                        24 + 300 * slot as u32 + x as u32,
                        24 + y as u32,
                        image::Luma([0]),
                    );
                }
            }
        }
    }
    sheet.save(path).unwrap();
}

/// E-SIT-54 / walk 15a: the passphrase prompt says "not shown", and the TUI shows
/// nothing as the passphrase is typed.
#[test]
fn ms_walk_tui_plate_pass_hidden() {
    let (_rt, _seam, mut p) = to_plate_c();
    p.send(&format!("{}\r\r", common::c_words()));
    p.wait_body("the passphrase prompt", |r| {
        has(
            r,
            "its passphrase, as bob types it to sign (empty for none; not shown)",
        )
    });
    p.send("zq9hidden");
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        !has(&rows, "zq9hidden"),
        "the plate check's passphrase is shown:\n{}",
        rows.join("\n")
    );
}

/// The words (the source) are off the screen before the readback: after the
/// review, the question that follows shows none of them, and nor does the
/// readback form.
#[test]
fn ms_walk_tui_plate_source_cleared() {
    let (_rt, _seam, mut p) = start_a("plan-kc-main.txt");
    // Seed C's words screen (coins; the words are on it).
    run_to(&mut p, kc_main(), "the 24 words above are seed C's seed");
    assert!(has(&p.term().body(), "negative"), "the words are not shown");
    p.send(ENTER);
    p.wait_body("the question, the words gone", |r| {
        has(r, "written correctly") && !has(r, "negative")
    });
    p.send("y\r");
    p.wait_body("the readback form, the words gone", |r| {
        has(r, "Check seed C from its backup") && !has(r, "negative")
    });
    stop_q(&mut p);
    let _ = p.finish();
}

/// ST-PL-03's meaning in the full-screen readback form: the words are typed
/// from the paper, not from memory.
#[test]
fn ms_walk_tui_plate_form_not_from_memory() {
    let (_rt, _seam, mut p) = to_plate_c();
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        has(&rows, "from the paper or steel, not from memory"),
        "the readback form does not say not from memory:\n{}",
        rows.join("\n")
    );
}

/// Q3 (Brian 2026-12-03, reaffirmed 2026-12-04): what the holder types in
/// the plate check's seed form is shown as typed, so it can be checked by
/// keyboard. Only a passphrase stays hidden (`ms_walk_tui_plate_pass_hidden`).
#[test]
fn ms_walk_tui_plate_words_echo() {
    let (_rt, _seam, mut p) = to_plate_c();
    let w = common::c_words();
    let few = w.split(' ').take(3).collect::<Vec<_>>().join(" ");
    p.send(&few);
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        has(&rows, &few),
        "typed words are not echoed:\n{}",
        rows.join("\n")
    );
}

/// The lines already entered stay in the form with the line being typed
/// (the scanner's lines, or a long keyboard entry broken at Enter).
#[test]
fn ms_walk_tui_plate_lines_echo() {
    let (_rt, _seam, mut p) = to_plate_c();
    p.send("cash dog negative\r");
    p.send("stem include");
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        has(&rows, "cash dog negative") && has(&rows, "stem include"),
        "an entered line or the line being typed is not shown:\n{}",
        rows.join("\n")
    );
}

/// A whole 24-word entry on one line wraps inside the form at 80x24 and
/// leaves the help line and the cursor's row on the screen.
#[test]
fn ms_walk_tui_plate_full_entry_fits() {
    let (_rt, _seam, mut p) = to_plate_c();
    p.send(&common::c_words());
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        has(&rows, "cash dog") && has(&rows, "reveal suspect swear"),
        "the 24 words are not all shown:\n{}",
        rows.join("\n")
    );
    // The r2 read-back is the E-SIT-65 seed form (FIX_walk_qr3_backups_1212 §W6): its instruction ST-SF-09 stays above the entry.
    assert!(
        has(&rows, "from the paper or steel, not from memory"),
        "the form's sentence is pushed off:\n{}",
        rows.join("\n")
    );
}

/// Walk 14a (not reproduced at 69fca21dc): a refused plate's reason stays
/// on the screen (route 2: the refusal and the form that asks again).
#[test]
fn ms_walk_tui_plate_refusal_visible() {
    let (_rt, _seam, mut p) = to_plate_c();
    let words = common::c_words();
    let short: Vec<&str> = words.split(' ').take(23).collect();
    p.send(&format!("{}\r\r", short.join(" ")));
    p.wait_body("the refusal", |r| {
        has(
            r,
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" was not read: it has 23 words; this plate has 24",
        )
    });
    p.settle();
    let rows = p.term().body();
    stop_q(&mut p);
    let _ = p.finish();
    assert!(
        has(
            &rows,
            "seed C's plate \"SEED C: SIGNING DEVICE ONLY\" was not read: it has 23 words; this plate has 24"
        ),
        "the refusal's reason is not on the screen:\n{}",
        rows.join("\n")
    );
}

/// RV-1 (review): the valve's ST-HARD-01 shows once on a TUI screen. W1T S13
/// (STOP-B3, build readings 3): the body region (§T3.3) is read at every
/// screen the row waits on, so the row holds wherever the valve fires: no
/// screen shows the text on two rows, some screen shows it, and the screens
/// that show it are one run (shown once, never shown again). SIGTERM ends it.
#[test]
fn ms_w1b_valve_tui_once() {
    const HARD: &str = "warning: mr-sitting's memory is no longer locked in RAM (";
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "5300000") };
    let (_rt, _seam, mut p) = start_a_with("plan-root-e.txt", &["--best-effort-memory"]);
    let bodies = drive::drive(&mut p, &Drive::c().bounded(300));
    let _ = p.finish();
    let seen: Vec<usize> = bodies
        .iter()
        .map(|b| b.iter().filter(|r| r.contains(HARD)).count())
        .collect();
    let shown: Vec<usize> = (0..seen.len()).filter(|&i| seen[i] > 0).collect();
    assert!(
        seen.iter().all(|n| *n <= 1)
            && !shown.is_empty()
            && shown.last().expect("one") - shown[0] + 1 == shown.len(),
        "body rows holding ST-HARD-01, per screen: {seen:?}"
    );
}

// ---- fold 1 (review-fixdoc-mr-memlock-1208 I-2, I-4; 2026-12-08) ----

/// I-2 (Brian 2026-12-08): default mode, the probe refused at the scan batch's
/// Ctrl-O (`restore-sheet --scan`): ST-HARD-17's head on the batch's message
/// line, the file is not read, nothing is decoded; the batch goes on.
#[test]
fn ms_eos_probe_default_refused_scan_batch() {
    const ST_HARD_17_HEAD: &str = "This sheet picture cannot be read here:";
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "8388608") };
    let rt = RuntimeDir::new();
    let file = rt.0.join("sheet.png");
    let entropy = mr_codec::root::words_entropy(&common::c_words()).unwrap();
    let ms1 = mr_codec::root::entropy_plate_string(&entropy).unwrap();
    write_sheet(&file, &[ms1.as_bytes()]);
    let mut p = Pty::start(
        &common::sitting_bin(),
        &["restore-sheet", "--scan", "--network", "signet"],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for("\x1b[?1049h");
    p.settle();
    p.send("\x0f");
    p.wait_body("the photo path prompt", |r| {
        has(r, "Add another recovery photo")
    });
    p.send(&format!("{}\r", file.display()));
    p.wait_screen("the batch's message line", |r| {
        has(r, ST_HARD_17_HEAD) || has(r, "Photo added.") || has(r, "Photo and scanned")
    });
    let screen = p.term().lines().join(" ");
    assert!(
        screen.contains(ST_HARD_17_HEAD),
        "decoded or not refused: {screen}"
    );
    assert!(!screen.contains("Photo added."), "{screen}");
    // ST-HARD-17's own last sentence (not ST-HARD-16's); the screen may break a word, so no spaces.
    let squeezed: String = screen.split_whitespace().collect();
    assert!(
        squeezed.contains("Usethescannerortypetherecordsinstead."),
        "{squeezed}"
    );
    assert!(!squeezed.contains("Entereachseed"), "{squeezed}");
}

/// I-4 (reviewer): a TUI sitting stopped by the memory limit shows ST-HARD-07
/// after the last `\x1b[?1049l` and before SI-STOP-A (route 2: plan-root-e).
#[test]
fn ms_eos_stop_tui_shows_reason() {
    const ST_HARD_07_HEAD: &str =
        "mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (";
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "6300000") };
    // plan-root-e is the route-2 sitting that outgrows 6.3 MB mid-run (the valve test's run, here
    // without best-effort: the default mode stops).
    let (_rt, _seam, mut p) = start_a("plan-root-e.txt");
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        drive::drive(&mut p, &Drive::c().bounded(60));
    }));
    p.wait_for(ST_HARD_07_HEAD);
    let _ = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let left = out.rfind("\x1b[?1049l").expect("the TUI was left");
    let reason = out.rfind(ST_HARD_07_HEAD).expect("ST-HARD-07");
    let end = out
        .rfind("mr-sitting: the sitting stopped before the wallet was finalized")
        .unwrap_or_else(|| panic!("the stop text: {:?}", &out[left..]));
    assert!(left < reason && reason < end, "{out:?}");
}
