//! Harness self-tests: `Live::send` to a child that has already exited, and what
//! `drive` types into a program that is still working.

use crate::common::{Live, Opts, Pty, Term, drive, last_repaint};
use std::path::Path;

fn bare() -> Opts<'static> {
    Opts {
        env: Vec::new(),
        runtime: None,
        wrapped: false,
        memlock_8m: false,
    }
}

/// A child that exits at once (`true`) closes its stdin; the test's later
/// `send` hits a broken pipe. That is not a panic: the test's assertions on
/// the exit status and output judge the run.
#[test]
fn harness_send_to_exited_child_is_not_a_panic() {
    let mut live = Live::start(Path::new("/bin/true"), &[], &bare());
    live.wait_exited();
    live.send("first line");
    live.send("second line");
    let run = live.finish();
    assert_eq!(run.code, 0);
}

/// A second hazard seen while reading the 2026-12-22 `ms_kit_order_steel_after_wallet_check`
/// failure (not its cause): the drive retyped its last keys whenever two settles saw the same
/// screen. A program that computes for longer than that got the Enter twice: the second one
/// dismissed the next screen before the drive had read it.
#[test]
fn harness_drive_does_not_retype_into_a_working_program() {
    const SCRIPT: &str = r"row() { printf '\033[H\033[2J\033[3;29H%s\033[4;29HPress Enter when the backup is done\033[?25l' $1; }
row first; read -r a
row second; read -r a
sleep 3
row third; read -r a
row fourth; read -r a";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    let bodies = drive::drive(&mut p, &drive::Drive::c().bounded(60));
    let screens: Vec<String> = bodies.iter().map(|b| b.join(" ")).collect();
    assert!(
        screens.iter().any(|s| s.contains("third")),
        "the screen after the slow step was dismissed unread: {screens:?}"
    );
    assert_eq!(p.finish(), 0);
}

/// `ms_sit_hot_*` passed the 300 s drive deadline on a loaded machine (mr push run 50985467963):
/// every look at the screen replayed all output so far, 57 MB by the end of a sitting. A full
/// repaint (home and erase, in either order) leaves nothing of what came before, so the replay
/// starts there and shows the same screen.
#[test]
fn harness_render_starts_at_the_last_repaint() {
    let old = "\x1b[5;9Hold text";
    for repaint in ["\x1b[H\x1b[2J", "\x1b[2J\x1b[H"] {
        let bytes = format!("{old}{repaint}one{repaint}two\r\nthree");
        let at = bytes.rfind(repaint).expect("a repaint");
        assert_eq!(last_repaint(bytes.as_bytes()), at, "{repaint:?}");
        let lines = Term::render_last(bytes.as_bytes()).used();
        assert_eq!(lines, Term::render(bytes.as_bytes()).used(), "{repaint:?}");
        assert_eq!(lines, ["two", "three"], "{repaint:?}");
    }
    // Erase alone keeps the cursor where it was: not a place to start from.
    assert_eq!(last_repaint(b"abc\x1b[2Jdef"), 0);
    assert_eq!(Term::render_last(b"abc\x1b[2Jdef").used(), ["   def"]);
}

/// The cause of the 2026-12-22 `ms_kit_order_steel_after_wallet_check` failure: the plates
/// password check echoes the typed words and then derives the key. The drive took the echo for
/// a new question and answered again; the second Enter dismissed "plates password set".
#[test]
fn harness_drive_does_not_answer_the_echo_of_its_answer() {
    const SCRIPT: &str = r#"row() { printf '\033[H\033[2J\033[3;29H%s\033[4;29H%s\033[?25l' "$1" "$2"; }
row first 'Press Enter for 1, or type 2, 3 or 4: '; read -r a
sleep 3
row held 'Press Enter when the backup is done'; read -r a
row after 'Press Enter when the backup is done'; read -r a"#;
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    let bodies = drive::drive(&mut p, &drive::Drive::c().bounded(60));
    let screens: Vec<String> = bodies.iter().map(|b| b.join(" ")).collect();
    assert!(
        screens.iter().any(|s| s.contains("held")),
        "the screen after the slow step was dismissed unread: {screens:?}"
    );
    assert_eq!(p.finish(), 0);
}

/// Master CI on 1e9a4fa1 (`ms_r2_wallet_check_requires_the_exact_result_card`): a wait took
/// the first part of a screen as the whole. A TUI frame ends with the cursor set, after its key
/// line; the two halves here are further apart than any quiet time the harness waits.
const TWO_HALVES: &str = r"printf '\033[?1049h\033[H\033[2J\033[3;29Hfirst line'
sleep 1
printf '\033[4;29Hlast line\033[?25l'
exec sleep 30";

#[test]
fn harness_wait_body_takes_a_whole_frame() {
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", TWO_HALVES], &bare());
    p.wait_body("the screen", |r| r.join(" ").contains("first line"));
    assert!(p.term().body().join(" ").contains("last line"));
}

#[test]
fn harness_wait_screen_takes_a_whole_frame() {
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", TWO_HALVES], &bare());
    p.wait_screen("the screen", |r| r.join(" ").contains("first line"));
    assert!(p.term().used().join(" ").contains("last line"));
}

#[test]
fn harness_wait_for_takes_a_whole_frame() {
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", TWO_HALVES], &bare());
    p.wait_for("first line");
    assert!(p.term().used().join(" ").contains("last line"));
}

#[test]
fn harness_settle_takes_a_whole_frame() {
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", TWO_HALVES], &bare());
    p.wait_tui_or_end();
    p.settle();
    assert!(p.term().body().join(" ").contains("last line"));
}

/// Output with no end mark (line mode, the QR and scanner screens) counts once it has been still.
#[test]
fn harness_waits_for_still_output_without_a_frame_end() {
    const SCRIPT: &str = r"printf 'first half, '
sleep 0.1
printf 'second half'
exec sleep 30";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    p.wait_screen("the line", |r| r.join(" ").contains("first half"));
    assert!(p.term().used().join(" ").contains("second half"));
}

/// The cure hides nothing: a frame that never gets its end fails at the wait's deadline, even
/// though the row's words are on it.
#[test]
#[should_panic(expected = "waiting for the half screen")]
fn harness_a_screen_that_never_completes_fails() {
    const SCRIPT: &str = r"printf '\033[H\033[2J\033[3;29Hfirst line'
exec sleep 90";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    p.wait_body("the half screen", |r| r.join(" ").contains("first line"));
}

/// A program that asks the same question again after the answer is not answered again.
#[test]
#[should_panic(expected = "the run is stuck on")]
fn harness_a_prompt_that_comes_twice_fails() {
    const SCRIPT: &str = r"row() { printf '\033[H\033[2J\033[3;29HPress Enter when the backup is done\033[?25l'; }
row; read -r a
row; read -r a";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    drive::drive(&mut p, &drive::Drive::c().bounded(60));
}

/// A program that drops the answer is not typed to again.
#[test]
#[should_panic(expected = "the run is stuck on")]
fn harness_a_dropped_key_fails() {
    const SCRIPT: &str = r"printf '\033[H\033[2J\033[3;29HPress Enter when the backup is done\033[?25l'
read -r dropped; read -r a";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    drive::drive(&mut p, &drive::Drive::c().bounded(60));
}

/// The TUI draws a screen line by line, a whole frame each time (SI-6's failed wallet check):
/// the first frame with the row's words is not yet the screen the row reads.
#[test]
fn harness_wait_body_takes_the_last_of_a_screens_frames() {
    const SCRIPT: &str = r"printf '\033[H\033[2J\033[3;29Hfirst line\033[?25l'
sleep 0.1
printf '\033[H\033[2J\033[3;29Hfirst line\033[4;29Hlast line\033[?25l'
exec sleep 30";
    let mut p = Pty::start(Path::new("/bin/sh"), &["-c", SCRIPT], &bare());
    p.wait_body("the screen", |r| r.join(" ").contains("first line"));
    assert!(p.term().body().join(" ").contains("last line"));
}

#[test]
fn harness_settle_paces_closed_output() {
    let mut p = Pty::start(Path::new("/bin/true"), &[], &bare());
    assert_eq!(p.finish(), 0);
    // With the stream drained, each settle must still pace the driver's retries.
    let start = std::time::Instant::now();
    p.settle();
    assert!(start.elapsed() >= std::time::Duration::from_millis(400));
}
