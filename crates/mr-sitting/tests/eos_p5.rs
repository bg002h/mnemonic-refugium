//! E-OS-1.5 (DESIGN_refugium_os.md, P5): the signal set, the stop of
//! `verify`, `root` and `child`, and the post-cleanup report's texts
//! (FIX_mr_sitting_memlock_e_os_1.md, rows 523, 524, 526, 527).

use crate::common::{self, Live, Opts, RuntimeDir};

/// ST-END-19 (E-OS-1.8).
const ST_END_19: &str = "The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.";

/// ST-V-09.
const ST_V_09: &str = "mr-sitting: stopped: the plate was not checked";

const ST_V_01: &str = "type the plate as recorded, from the steel or the paper, not from memory: its 12 or 24 words or its ms1 string, then an empty line:";

const COINS_PROMPT: &str =
    "type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:";

/// `sig` while plate SEED C is shown (the approval route, plan-c): the folder is wiped, SI-STOP-A
/// then ST-END-19, and the run ends by `sig`.
fn sit_signal_wipes(sig: i32) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let bodies = common::drive::drive(
        &mut p,
        &common::drive::Drive::c().until("Press Enter for 1, or type 2, 3 or 4"),
    );
    let dir = rt.0.join("refugium-sitting");
    assert!(dir.exists());
    let hb = rt.0.join("hb");
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), sig) };
    assert_eq!(r, 0);
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    assert!(!dir.exists(), "the folder remains: {run:?}");
    assert!(!hb.exists(), "no I2");
    assert_eq!(run.signal, Some(sig), "{run:?}");
    assert_eq!(
        common::before_19(&run.err_lines()),
        Some(common::SI_STOP_A),
        "{run:?}"
    );
}

/// E-OS-1.5, E-OS-1.10 item 4: SIGQUIT is in the signal set.
#[test]
fn ms_eos_sigquit_wipes() {
    sit_signal_wipes(libc::SIGQUIT);
}

/// E-OS-1.5, E-OS-1.10 item 4: SIGUSR1 is in the signal set.
#[test]
fn ms_eos_sigusr1_wipes() {
    sit_signal_wipes(libc::SIGUSR1);
}

/// E-OS-1.5, E-OS-1.10 item 4: a real-time signal (`SIGRTMIN()`) is in the set.
#[test]
fn ms_eos_sigrtmin_wipes() {
    sit_signal_wipes(libc::SIGRTMIN());
}

/// E-OS-1.5 (A-1), E-OS-1.10 item 4: SIGTERM at `verify`'s read: ST-V-09
/// as for an end of input, no ST-END text, the run ends by SIGTERM (143).
#[test]
fn ms_eos_verify_sigterm_at_read() {
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-c.txt");
    let mut l = Live::start(
        &common::sitting_bin(),
        &[
            "verify",
            "--plan",
            plan.to_str().expect("utf-8"),
            "--hand-back",
            s.hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&s.rt.0),
    );
    l.wait_for(ST_V_01, 1);
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(l.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let run = l.finish_signalled();
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert_eq!(
        run.err_lines().last().map(String::as_str),
        Some(ST_V_09),
        "{run:?}"
    );
    assert!(!run.err.contains(ST_END_19), "{run:?}");
    assert_eq!(run.out, "", "{run:?}");
}

/// The signals whose default action ends the process, other than the fault
/// signals and SIGABRT (E-OS-1.5's set).
fn eos_set() -> Vec<i32> {
    let mut v = vec![
        libc::SIGHUP,
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTERM,
        libc::SIGUSR1,
        libc::SIGUSR2,
        libc::SIGALRM,
        libc::SIGVTALRM,
        libc::SIGPROF,
        libc::SIGXCPU,
        libc::SIGXFSZ,
        libc::SIGIO,
        libc::SIGPWR,
        libc::SIGSTKFLT,
    ];
    v.extend(libc::SIGRTMIN()..=libc::SIGRTMAX());
    v
}

/// Every signal of E-OS-1.5's set has a handler in `pid` (`SigCgt` of
/// /proc/<pid>/status: bit N-1 for signal N).
fn assert_set_caught(pid: u32) {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).expect("status");
    let mask = status
        .lines()
        .find_map(|l| l.strip_prefix("SigCgt:"))
        .map(|m| u64::from_str_radix(m.trim(), 16).expect("hex"))
        .expect("SigCgt");
    let missing: Vec<i32> = eos_set()
        .into_iter()
        .filter(|s| mask & (1u64 << (s - 1)) == 0)
        .collect();
    assert!(
        missing.is_empty(),
        "not caught: {missing:?} (SigCgt {mask:#018x})"
    );
}

/// E-OS-1.5 (A-1), architect-mr-memlock-1208 A1-3: `root` installs the set
/// before step 4; SIGTERM at its read is its stop: nothing is printed (no
/// end-of-input refusal, no result), the run ends by SIGTERM well inside the
/// grace (the read returns at the stop, not at the 5 s fallback).
#[test]
fn ms_eos_root_sigterm_at_read() {
    let args = [
        "root",
        "--network",
        "signet",
        "--letters",
        "B,D",
        "--from",
        "coins",
    ];
    let rt = RuntimeDir::new();
    let mut l = Live::start(&common::sitting_bin(), &args, &Opts::wrapped(&rt.0));
    // FIX stdio contract D1: off a terminal the coin question is not
    // printed, so the wait is for the line that asks for new draws (E166), the last
    // line printed before the read. It prints before the read's pre-read hook, so the
    // signal may land just before the read and this no longer pins "at
    // read" (FOLLOWUPS mr-sitting-sigterm-at-read-settle).
    l.wait_for(mr_codec::app::root::NEW_DRAWS, 1);
    assert_set_caught(l.pid());
    let t = std::time::Instant::now();
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(l.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let run = l.finish_signalled();
    assert!(
        t.elapsed() < std::time::Duration::from_secs(3),
        "ended at the fallback: {run:?}"
    );
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert!(!run.err.lines().any(|x| x.starts_with("mr: ")), "{run:?}");
    assert_eq!(
        run.err.lines().last().map(str::trim_end),
        Some(mr_codec::app::root::NEW_DRAWS),
        "{run:?}"
    );
    assert_eq!(run.out, "", "{run:?}");
}

/// E-OS-1.5 (A-1) extended to `restore-sheet` (architect-mr-memlock-1208
/// A1-1): the set is installed before step 4; SIGTERM at the scan screen
/// restores the terminal, prints no result, and ends the run by SIGTERM.
#[test]
fn ms_eos_restore_sheet_sigterm_at_scan() {
    let rt = RuntimeDir::new();
    let mut p = common::Pty::start(
        &common::sitting_bin(),
        &["restore-sheet", "--scan", "--network", "signet"],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for("\x1b[?1049h");
    p.settle();
    assert_set_caught(p.pid());
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
    let on = out.rfind("\x1b[?1049h").expect("alt screen");
    assert!(
        out.rfind("\x1b[?1049l").is_some_and(|off| off > on),
        "terminal not restored: {out:?}"
    );
    assert!(!out.contains("Scan cancelled."), "{out:?}");
    assert!(!out.contains(ST_END_19), "{out:?}");
}

const ST_HARD_12_HEAD: &str = "this is a mainnet sitting and this computer could not apply";

/// The lock cannot be taken for the runs of this test (consent.rs's seam).
fn no_lock() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "0") };
}

/// I-1 (Brian 2026-12-08): SIGTERM at ST-HARD-12 in `root` prints nothing more
/// (never ST-HARD-14): the run ends by SIGTERM. The lock fails (`W1B_MEMLOCK=0`).
#[test]
fn ms_eos_root_sigterm_at_consent() {
    no_lock();
    let rt = RuntimeDir::new();
    let mut p = common::Pty::start(
        &common::sitting_bin(),
        &[
            "root",
            "--network",
            "main",
            "--letters",
            "B,D",
            "--from",
            "coins",
        ],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for(ST_HARD_12_HEAD);
    assert_set_caught(p.pid());
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
    assert!(!out.contains("mr-sitting: stopped:"), "{out:?}");
}

/// E-OS-1.5 (I-1) for `verify`: SIGTERM at ST-HARD-12 prints nothing more (never
/// ST-HARD-14 or ST-NET-06): the run ends by SIGTERM.
#[test]
fn ms_eos_verify_sigterm_at_consent() {
    no_lock();
    // The sitting of plan-kc-main (every backup made: about 20 s) on the approval route.
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (seam, mut p) = common::approval_pty_args(&rt, &approval, &["--best-effort-memory"]);
    p.type_lines("ACCEPT MEMORY RISK\n");
    assert!(p.wait_tui_or_end());
    common::drive::drive(&mut p, &common::drive::approval_drive("plan-kc-main.txt"));
    assert_eq!(p.finish(), 0);
    let hb = rt.0.join("hb");
    assert!(hb.exists(), "the hand-back was written");
    let mut v = common::Pty::start(
        &seam.bin(),
        &[
            "verify",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    v.wait_for(ST_HARD_12_HEAD);
    assert_set_caught(v.pid());
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(v.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = v.finish();
    let out = String::from_utf8_lossy(v.bytes()).into_owned();
    assert_eq!(v.signal(), Some(libc::SIGTERM), "{out:?}");
    assert!(!out.contains("mr-sitting: stopped:"), "{out:?}");
}

/// D19: the stop grace's timer thread under a lock limit with under 2 MiB of headroom
/// (mlockall MCL_FUTURE): a signal stop with no run live still ends with ST-END-03 and
/// ST-END-19, not the ST-END-16 fallback.
#[test]
fn ms_eos_tight_lock_signal_stop() {
    // SAFETY: nextest runs each test in its own process; no other thread reads the
    // environment yet.
    unsafe { std::env::set_var("W1B_MEMLOCK", "3000000") };
    sit_signal_wipes(libc::SIGTERM);
}

/// E-SIT-70: a signal at a host check's ST-UI-01 wait (here ST-LOG-01's, a logger
/// found) is `root`'s stop: nothing more prints (no coins prompt), the run ends by it.
#[test]
fn ms_eos_root_sigterm_at_logger_wait() {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.env.push(("STY", "1.pts-0.host".to_owned()));
    let args = [
        "root",
        "--network",
        "signet",
        "--letters",
        "B,D",
        "--from",
        "coins",
    ];
    let mut l = Live::start(&common::sitting_bin(), &args, &o);
    l.wait_for("press Enter to go on", 1);
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(l.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let run = l.finish_signalled();
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert!(!run.err.contains(COINS_PROMPT), "{run:?}");
    assert_eq!(run.out, "", "{run:?}");
}

// ---- A2 (architect-mr-memlock-1208 Q2): E-OS-1.2's Q7 rule with E-SIT-63 ----

const ST_HARD_09_HEAD: &str =
    "mr-sitting: stopped before any secret was read: its memory could not be locked in RAM (";
const ST_HARD_09_TAIL: &str = "). To go on without the lock, run it again with --best-effort-memory; for real funds, run mr-sitting from the mr-sitting-stick on an offline computer.";
const ST_HARD_05_HEAD: &str = "mr-sitting could not lock its memory in RAM (";

fn assert_st_hard_09_last(run: &common::Run) {
    let last = run.err_lines().last().cloned().unwrap_or_default();
    assert!(
        last.starts_with(ST_HARD_09_HEAD) && last.ends_with(ST_HARD_09_TAIL),
        "{run:?}"
    );
}

/// E-OS-1.2, P-1: on a test network, a terminal, the lock failed, no flag:
/// ST-HARD-05 on stderr before any TUI; `quit` is ST-HARD-09, exit 130.
#[test]
fn ms_eos_q7_tty_quit() {
    no_lock();
    let (rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
    p.wait_for(ST_HARD_05_HEAD);
    p.send("quit\r");
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 130, "{out:?}");
    assert!(out.contains(ST_HARD_09_TAIL), "{out:?}");
    assert!(!out.contains("\x1b[?1049h"), "a TUI opened: {out:?}");
    assert!(!rt.0.join("hb").exists(), "{out:?}");
}

// ---- A2 rows not run by the architect (FIX A2 author, 2026-12-08) ----

const ST_HARD_06_HEAD: &str = "warning: mr-sitting's memory is no longer locked in RAM (";
const ST_HARD_07_HEAD: &str =
    "mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (";
const ST_HARD_11_HEAD: &str =
    "mr-sitting: stopped: this run needs more memory than can be locked in RAM (";
const ST_HARD_11_TAIL: &str = "), and mr-sitting does not go on unlocked. To go on, run it again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.";
const ST_HARD_01_LOCK: &str = "warning: could not lock its memory in RAM (";

/// The approval's `sit` of the fixture `plan` on a pty with `extra` flags (the TUI not yet
/// waited for).
fn tty_sit(plan: &str, extra: &[&str]) -> (RuntimeDir, common::Seam, common::Pty) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture(plan, &rt.0);
    let (seam, p) = common::approval_pty_args(&rt, &approval, extra);
    (rt, seam, p)
}

/// The drive of `d` on `p`, with a failed drive (the run ended under it) let go: its panic message.
fn drive_let_go(p: &mut common::Pty, d: &common::drive::Drive) -> Option<String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        common::drive::drive(p, d);
    }))
    .err()
    .map(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

/// E-OS-1.2 with A2-1: on `main`, a terminal, the lock failed, default mode:
/// ST-HARD-12 is the one question; ST-HARD-05 is never asked (a guard).
#[test]
fn ms_eos_q7_main_tty_consent_only() {
    no_lock();
    let (_rt, _seam, mut p) = tty_sit("plan-kc-main.txt", &[]);
    p.wait_for(ST_HARD_12_HEAD);
    p.send("no\r");
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(!out.contains(ST_HARD_05_HEAD), "{out:?}");
    assert_eq!(code, 130, "{out:?}");
}

/// E-OS-1.2/1.3: default mode, the lock held, the heap outgrows the limit:
/// no unlock; ST-HARD-07, exit 32 (master: the valve unlocks, ST-HARD-01). The approval route's
/// sitting that outgrows 6.3 MB (the lock, its reserve and 0.4 MB) mid-run is plan-root-e (as
/// `ms_eos_stop_tui_shows_reason`).
#[test]
fn ms_eos_valve_default_no_unlock() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "6300000") };
    let (_rt, _seam, mut p) = tty_sit("plan-root-e.txt", &[]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    drive_let_go(&mut p, &common::drive::Drive::c().bounded(60));
    p.wait_for(ST_HARD_07_HEAD);
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(!out.contains(ST_HARD_01_LOCK), "unlocked: {out:?}");
    assert!(out.contains(ST_HARD_07_HEAD), "{out:?}");
    assert_eq!(code, 32, "{out:?}");
}

/// E-OS-1.2 with A2-1: best-effort on a test network: the valve unlocks,
/// ST-HARD-06 once (one run of screens, never shown again), no mid-session ST-HARD-01; the
/// sitting ends, exit 0.
#[test]
fn ms_eos_valve_best_effort_test_net() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "5300000") };
    let (_rt, _seam, mut p) = tty_sit("plan-root-e.txt", &["--best-effort-memory"]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    let bodies = common::drive::drive(&mut p, &common::drive::Drive::c().bounded(300));
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 0, "{out:?}");
    let seen: Vec<usize> = bodies
        .iter()
        .map(|b| b.iter().filter(|r| r.contains(ST_HARD_06_HEAD)).count())
        .collect();
    let shown: Vec<usize> = (0..seen.len()).filter(|&i| seen[i] > 0).collect();
    assert!(
        seen.iter().all(|n| *n <= 1)
            && !shown.is_empty()
            && shown.last().expect("one") - shown[0] + 1 == shown.len(),
        "body rows holding ST-HARD-06, per screen: {seen:?}"
    );
    assert!(!out.contains(ST_HARD_01_LOCK), "{out:?}");
}

/// E-OS-1.2 with A2-1: best-effort on `main`: ST-HARD-13 asks at the valve, never ST-HARD-06; the
/// answer there is not the phrase: 130.
#[test]
fn ms_eos_valve_best_effort_main() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "3000000") };
    let (_rt, _seam, mut p) = tty_sit("plan-kc-main.txt", &["--best-effort-memory"]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    // The drive's Enter at the question is not the phrase: the sitting stops (130).
    drive_let_go(
        &mut p,
        &common::drive::approval_drive("plan-kc-main.txt").bounded(300),
    );
    let code = p.finish();
    let raw = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 130, "{raw:?}");
    assert!(!raw.contains(ST_HARD_06_HEAD), "{raw:?}");
    let lock = raw.find(ST_HARD_01_LOCK).expect("ST-HARD-01");
    let ask = raw
        .find("this is a mainnet sitting and this computer can no longer keep")
        .expect("ST-HARD-13");
    assert!(lock < ask, "{raw:?}");
}

/// A2-2 (Brian 2026-12-08 (3)): `restore-sheet --photo` in default mode, the
/// probe refused (8 MiB): ST-HARD-11, exit 32; nothing decoded.
#[test]
fn ms_eos_restore_sheet_photo_default() {
    let rt = RuntimeDir::new();
    let photo = rt.0.join("sheet.png");
    image::GrayImage::from_pixel(64, 64, image::Luma([255]))
        .save(&photo)
        .unwrap();
    let o = Opts {
        memlock_8m: true,
        ..Opts::wrapped(&rt.0)
    };
    let run = common::run(
        &common::sitting_bin(),
        &[
            "restore-sheet",
            "--photo",
            photo.to_str().unwrap(),
            "--network",
            "signet",
        ],
        "",
        &o,
    );
    assert_eq!(run.code, 32, "{run:?}");
    let last = run.err_lines().last().cloned().unwrap_or_default();
    assert!(
        last.starts_with(ST_HARD_11_HEAD) && last.ends_with(ST_HARD_11_TAIL),
        "{run:?}"
    );
}

/// A2-3: `restore-sheet` takes `--best-effort-memory` (clap accepts it).
#[test]
fn ms_eos_restore_sheet_best_effort_flag() {
    let rt = RuntimeDir::new();
    let photo = rt.0.join("sheet.png");
    std::fs::write(&photo, b"not read").unwrap();
    let run = common::run(
        &common::sitting_bin(),
        &[
            "restore-sheet",
            "--photo",
            photo.to_str().unwrap(),
            "--network",
            "signet",
            "--best-effort-memory",
        ],
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_ne!(run.code, 64, "{run:?}");
}

// ---- fold of review-fixdoc-mr-memlock-1208 (I-1) ----

/// A terminal, the lock failed, SIGTERM at ST-HARD-05 (E-SIT-71): ST-HARD-09 is the
/// last line, no ST-END-03 text, the run ends by SIGTERM.
#[test]
fn ms_eos_q7_tty_sigterm() {
    no_lock();
    let (_rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
    p.wait_for(ST_HARD_05_HEAD);
    p.settle();
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
    let last = out
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or_default();
    assert!(
        last.starts_with(ST_HARD_09_HEAD) && last.ends_with(ST_HARD_09_TAIL),
        "{out:?}"
    );
    assert!(!out.contains("the session stopped before"), "{out:?}");
    assert!(!out.contains(ST_END_19), "{out:?}");
}

/// R3 (FIX A2 section 6.2): `verify` under a limit its read outgrows: no ST-V
/// result, ST-HARD-11 last, exit 32.
#[test]
fn ms_eos_verify_stop() {
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-c.txt");
    let args = [
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        s.hb.to_str().expect("utf-8"),
    ];
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "5800000") };
    let o = Opts::wrapped(&s.rt.0);
    let r = common::run(
        &common::sitting_bin(),
        &args,
        &format!("{}\n\n", common::c_words()),
        &o,
    );
    assert_eq!(r.code, 32, "{r:?}");
    let last = r.err.lines().last().expect("a last line");
    assert!(last.starts_with(ST_HARD_11_HEAD), "{r:?}");
    assert!(last.ends_with(ST_HARD_11_TAIL), "{r:?}");
    assert!(r.out.is_empty(), "no result on stdout: {r:?}");
    assert!(!r.err.contains("ST-V"), "{r:?}");
}

// ---- architect-mr295-abort-band-1208: RED rows (C-1, I-1, I-2) ----

/// ST-HARD-07 with `<os error>` ENOMEM and the off-stick, hand-back-not-written `<next>`.
const AB_ST_HARD_07: &str = "mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (Cannot allocate memory (os error 12)), and mr-sitting does not go on unlocked. It now wipes your secrets with its memory still locked; the lines below say what was wiped. To go on, run the plan again with a higher memory lock limit (ulimit -l), or with --best-effort-memory.";
/// The approval route's emergency report (architect-bw-mr2b-quit-custody-1211 Q2): SI-STOP-A, -B or
/// -C with the stop-beat-the-wipe sentence (spec 3.2), never ST-END-16; plan-c cuts no steel, so no
/// `<device>`.
fn ab_unwiped(line: &str) -> bool {
    let u = "mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else";
    [
        common::SI_STOP_A.replace(
            "the seeds and passphrases are wiped from mr-sitting's memory",
            u,
        ),
        common::SI_STOP_B.replace(
            "The seeds and passphrases are wiped from mr-sitting's memory",
            u,
        ),
        common::SI_STOP_C.replace(
            "The seeds and passphrases are wiped from mr-sitting's memory",
            u,
        ),
    ]
    .iter()
    .any(|t| t == line)
}
/// ST-HARD-09 with `<os error>` ENOMEM.
const AB_ST_HARD_09: &str = "mr-sitting: stopped before any secret was read: its memory could not be locked in RAM (Cannot allocate memory (os error 12)). To go on without the lock, run it again with --best-effort-memory; for real funds, run mr-sitting from the mr-sitting-stick on an offline computer.";

/// C-1, the approval route: inside the abort band (4000000 here) the run never ends by a signal;
/// it takes the emergency stop: ST-HARD-07, an unwiped SI-STOP text (`ab_unwiped`), ST-END-19, exit 32,
/// the RAM folder gone.
#[test]
fn ms_eos_abort_band_line_emergency() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "4000000") };
    let (rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    drive_let_go(
        &mut p,
        &common::drive::approval_drive("plan-c.txt").bounded(60),
    );
    let code = p.finish();
    let s = common::drive::run_of(&p, code, &[], &[]);
    assert_eq!((s.code, s.signal), (32, None), "{s:?}");
    assert!(
        !rt.0.join("refugium-sitting").exists(),
        "the RAM folder was left: {s:?}"
    );
    assert!(!s.err.contains("memory allocation of"), "{s:?}");
    let tail: Vec<&str> = s.err.lines().rev().take(3).collect();
    assert_eq!(tail[0], ST_END_19, "{s:?}");
    // Not the clean stop's ST-END-03: a fall back to it is a fault here.
    assert!(ab_unwiped(tail[1]), "{s:?}");
    assert_eq!(tail[2], AB_ST_HARD_07, "{s:?}");
}

/// C-1, `verify` (no session): inside its abort band (4000000) the run stops with ST-HARD-11
/// as its last line and exit 32, never a signal.
#[test]
fn ms_eos_verify_abort_band_stops() {
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-c.txt");
    let args = [
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        s.hb.to_str().expect("utf-8"),
    ];
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "4000000") };
    let r = common::run(
        &common::sitting_bin(),
        &args,
        &format!("{}\n\n", common::c_words()),
        &Opts::wrapped(&s.rt.0),
    );
    assert_eq!((r.code, r.signal), (32, None), "{r:?}");
    assert!(!r.err.contains("memory allocation of"), "{r:?}");
    let last = r.err.lines().last().expect("a last line");
    assert!(
        last.starts_with(ST_HARD_11_HEAD) && last.ends_with(ST_HARD_11_TAIL),
        "{r:?}"
    );
    assert!(r.out.is_empty(), "{r:?}");
}

/// I-2 (replaces R4 `ms_eos_reserve_measure`), the approval route on a pty: plan-c under a lock
/// limit stepped down from 8300000 to 2300000 in 300000 steps (below that the lock or its reserve
/// fails and ST-HARD-05 asks first: `ms_eos_q7_tty_quit`). Every step ends with no signal, the
/// RAM folder gone, no allocator abort line, and one of: the end (0); the clean stop (ST-HARD-07,
/// SI-STOP-A, -B or -C, ST-END-19; 32); the emergency stop (ST-HARD-07, an unwiped SI-STOP text, ST-END-19; 32). At least
/// one step is a clean stop (the reserve serves).
#[test]
fn ms_eos_stop_band_sweep() {
    let mut clean = 0;
    let mut log = Vec::new();
    let mut bad = Vec::new();
    let mut limit = 8_300_000u32;
    while limit >= 2_300_000 {
        // SAFETY: nextest runs this test alone in its process; one run at a time.
        unsafe { std::env::set_var("W1B_MEMLOCK", limit.to_string()) };
        let (rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
        let mut bodies = Vec::new();
        let up = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.wait_tui_or_end()));
        match up {
            Ok(true) => {
                let d = common::drive::approval_drive("plan-c.txt").bounded(60);
                bodies = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    common::drive::drive(&mut p, &d)
                }))
                .unwrap_or_default();
            }
            Ok(false) => {}
            // Neither the TUI nor the end: ST-HARD-05 asks (the lock or its reserve failed).
            Err(_) => p.send("quit\r"),
        }
        let code = p.finish();
        let r = common::drive::run_of(&p, code, &bodies, &[]);
        let tail: Vec<&str> = r.err.lines().rev().take(3).collect();
        let kind = match (r.code, r.signal) {
            (0, None) => "end",
            (32, None)
                if tail[0] == ST_END_19
                    && tail[2] == AB_ST_HARD_07
                    && [common::SI_STOP_A, common::SI_STOP_B, common::SI_STOP_C]
                        .contains(&tail[1]) =>
            {
                "clean"
            }
            (32, None)
                if tail.len() == 3
                    && tail[0] == ST_END_19
                    && ab_unwiped(tail[1])
                    && tail[2] == AB_ST_HARD_07 =>
            {
                "emergency"
            }
            (130, None) if r.err.contains(ST_HARD_09_TAIL) => "before-secret",
            // The offline wallet check (the seam's verifier child, under the same limit) could not
            // run: the sitting stops before any backup (SI-STOP-B), nothing is delivered.
            (2, None) if common::flat_err(&r).contains("Offline wallet verification failed") => {
                "check-failed"
            }
            _ => "BAD",
        };
        let left = rt.0.join("refugium-sitting").exists();
        let abort_line = r.err.contains("memory allocation of");
        log.push(format!(
            "{limit} {kind} code={} sig={:?} left={left}",
            r.code, r.signal
        ));
        if kind == "clean" {
            clean += 1;
        }
        if kind == "BAD" || left || abort_line {
            bad.push(format!("{limit}: {r:?}"));
        }
        limit -= 300_000;
    }
    assert!(
        bad.is_empty(),
        "{} bad steps; first: {}; log {log:?}",
        bad.len(),
        bad[0]
    );
    assert!(clean > 0, "no clean stop at any step: {log:?}");
}

/// The smallest address-space limit, to 64 KiB, at which `bin` starts on this host: `prlimit
/// --as` with `--sitting-format` prints its line and exits 0 (main's thread name, the worker's
/// spawn and its first allocations; architect-eos-p5-oom-1215). Below it a run ends before
/// argv is read: no session, no secret (DESIGN_refugium_os.md E-OS-1.3: such a run may abort).
fn start_edge(bin: &str) -> u32 {
    let starts = |lim: u32| {
        std::process::Command::new("/usr/bin/prlimit")
            .args([format!("--as={lim}").as_str(), bin, "--sitting-format"])
            .output()
            .is_ok_and(|o| o.status.success() && o.stdout == b"refugium-offline-sitting-3\n")
    };
    let (mut lo, mut hi) = (4u32 << 20, 64u32 << 20);
    assert!(
        !starts(lo) && starts(hi),
        "no start edge between {lo} and {hi}"
    );
    while hi - lo > 1 << 16 {
        let mid = lo + (hi - lo) / 2;
        if starts(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

fn drive_panic_note(payload: &(dyn std::any::Any + Send)) -> String {
    let text = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("non-text panic");
    format!(" drive panic: {text:?}")
}

#[test]
fn drive_panic_note_keeps_the_step_on_one_line() {
    assert_eq!(
        drive_panic_note(&"lost\nstep"),
        r#" drive panic: "lost\nstep""#
    );
    assert!(drive_panic_note(&String::from("timeout")).contains("timeout"));
    assert!(drive_panic_note(&1u8).contains("non-text"));
}

/// Ruling 1, best-effort (architect-mr295-abort-band-1208), the approval route on a pty: `sit
/// --best-effort-memory` under an address-space limit (`prlimit --as`, which unlocking cannot
/// lift) stepped by 1000000 from 1000000 to 12000000 above the binary's start edge, found at run
/// time ([`start_edge`]; architect-eos-p5-oom-1215), so binary growth and the platform do not
/// move the steps. No step ends by a signal, leaves the RAM folder or prints the allocator's
/// abort line; each is: the end (0), the emergency stop (no ST-HARD-07; last lines an unwiped
/// SI-STOP text, ST-END-19; 32), or the wallet check's thread not started (ST-W-12, SI-STOP-B,
/// ST-END-19; 2). At least one step is the emergency stop.
#[test]
fn ms_eos_best_effort_oom_wipes() {
    let (mut em, mut bad, mut log) = (0, Vec::new(), Vec::new());
    let edge = start_edge(common::sitting_bin().to_str().expect("utf-8"));
    log.push(format!("start edge {edge}"));
    for lim in (edge + 1_000_000..=edge + 12_000_000).step_by(1_000_000) {
        let rt = RuntimeDir::new();
        let hb = rt.0.join("hb");
        let approval = common::approval_fixture("plan-c.txt", &rt.0);
        let seam = common::seam();
        let as_arg = format!("--as={lim}");
        let bin = seam.bin().display().to_string();
        let args = [
            as_arg.as_str(),
            bin.as_str(),
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
            "--best-effort-memory",
        ];
        let mut p = common::Pty::start(
            std::path::Path::new("/usr/bin/prlimit"),
            &args,
            &Opts::wrapped(&rt.0),
        );
        let mut bodies = Vec::new();
        let mut note = String::new();
        if p.wait_tui_or_end() {
            let d = common::drive::approval_drive("plan-c.txt").bounded(60);
            bodies = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                common::drive::drive(&mut p, &d)
            }))
            .unwrap_or_else(|payload| {
                note = drive_panic_note(payload.as_ref());
                Vec::new()
            });
        }
        let code = p.finish();
        let r = common::drive::run_of(&p, code, &bodies, &[]);
        let kind = best_effort_kind(&r);
        let left = rt.0.join("refugium-sitting").exists();
        log.push(format!(
            "{lim} {kind} code={} sig={:?} left={left}{note}",
            r.code, r.signal
        ));
        if kind == "emergency" {
            em += 1;
        }
        if kind == "BAD" || left || r.err.contains("memory allocation of") {
            bad.push(format!("{lim}: {r:?}"));
        }
    }
    eprintln!("ms_eos_best_effort_oom_wipes: {log:?}");
    assert!(
        bad.is_empty(),
        "{} bad steps: {bad:?}; log {log:?}",
        bad.len()
    );
    assert!(em > 0, "no emergency stop at any step: {log:?}");
}

/// Ruling 2: the lock holds at 2000000 but the reserve cannot be made; stdin a terminal on a
/// test network: ST-HARD-05 with ENOMEM's `<os error>`; `continue` goes on best-effort with the
/// lock kept (VmLck > 0 once the TUI opens), as `--best-effort-memory` after a lock that held.
#[test]
fn ms_eos_reserve_unarmed_continue_keeps_lock() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "2000000") };
    let (_rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
    p.wait_for(
        "mr-sitting could not lock its memory in RAM (Cannot allocate memory (os error 12)): ",
    );
    p.send("continue\r");
    p.wait_for("\x1b[?1049h");
    let status = std::fs::read_to_string(format!("/proc/{}/status", p.pid())).expect("status");
    let lck: u64 = status
        .lines()
        .find(|l| l.starts_with("VmLck:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .expect("VmLck");
    assert!(
        lck > 0,
        "the lock was given up after continue: VmLck {lck} kB"
    );
}

// ---- s2 review additions (review-build-mr295-s2): plants no A2 test caught ----

/// SIGTERM at ST-HARD-05 in `args` (a terminal, the lock failing): ST-HARD-09 is the last line,
/// no ST-END text, the run ends by SIGTERM (E-SIT-71, I-1).
fn sigterm_at_st_hard_05(args: &[&str]) {
    no_lock();
    let rt = RuntimeDir::new();
    let mut p = common::Pty::start(&common::sitting_bin(), args, &Opts::wrapped(&rt.0));
    p.wait_for(ST_HARD_05_HEAD);
    p.settle();
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
    let last = out
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or_default();
    assert!(
        last.starts_with(ST_HARD_09_HEAD) && last.ends_with(ST_HARD_09_TAIL),
        "{out:?}"
    );
    assert!(!out.contains("the session stopped before"), "{out:?}");
    assert!(!out.contains(ST_END_19), "{out:?}");
}

#[test]
fn ms_eos_q7_tty_sigterm_root() {
    sigterm_at_st_hard_05(&[
        "root",
        "--network",
        "signet",
        "--letters",
        "B",
        "--from",
        "coins",
    ]);
}

#[test]
fn ms_eos_q7_tty_sigterm_child() {
    sigterm_at_st_hard_05(&["child", "--network", "signet", "--letters", "B,D"]);
}

#[test]
fn ms_eos_q7_tty_sigterm_verify() {
    let plan = common::fixture("plan-c.txt");
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    sigterm_at_st_hard_05(&[
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        s.hb.to_str().expect("utf-8"),
    ]);
}

#[test]
fn ms_eos_q7_tty_sigterm_restore_sheet() {
    sigterm_at_st_hard_05(&[
        "restore-sheet",
        "--photo",
        "/nonexistent.png",
        "--network",
        "signet",
    ]);
}

/// ST-HARD-05's answer is ASCII case folded and trimmed (E-SIT-71): `  CONTINUE ` goes on
/// best-effort: ST-HARD-01's lock form is printed and the TUI opens; no ST-HARD-09.
#[test]
fn ms_eos_q7_tty_continue_folded() {
    no_lock();
    let (_rt, _seam, mut p) = tty_sit("plan-c.txt", &[]);
    p.wait_for(ST_HARD_05_HEAD);
    p.send("  CONTINUE \r");
    p.wait_for("\x1b[?1049h");
    p.settle();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(!out.contains(ST_HARD_09_HEAD), "{out:?}");
    assert!(out.contains(ST_HARD_01_LOCK), "{out:?}");
    // SAFETY: a signal to the child this test started.
    unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    let _ = p.finish();
}

/// A flag that is parsed and then ignored must not pass: with the lock failing and
/// `--best-effort-memory`, each subcommand goes on (ST-HARD-01's lock form, no ST-HARD-09).
fn flag_goes_on(args: &[&str]) {
    no_lock();
    let rt = RuntimeDir::new();
    let run = common::run(&common::sitting_bin(), args, "", &Opts::wrapped(&rt.0));
    assert!(run.err.contains(ST_HARD_01_LOCK), "{run:?}");
    assert!(
        !run.err.contains("stopped before any secret was read"),
        "{run:?}"
    );
}

#[test]
fn ms_eos_flag_goes_on_restore_sheet() {
    flag_goes_on(&[
        "restore-sheet",
        "--photo",
        "/nonexistent.png",
        "--network",
        "signet",
        "--best-effort-memory",
    ]);
}

#[test]
fn ms_eos_flag_goes_on_child() {
    flag_goes_on(&[
        "child",
        "--network",
        "signet",
        "--letters",
        "B,D",
        "--best-effort-memory",
    ]);
}

#[test]
fn ms_eos_flag_goes_on_practice() {
    let rt = RuntimeDir::new();
    let dir = rt.0.join("practice-dir");
    std::fs::create_dir(&dir).unwrap();
    flag_goes_on(&[
        "practice",
        "one-seed",
        "--dir",
        dir.to_str().unwrap(),
        "--best-effort-memory",
    ]);
}

/// R1's `practice` half, as far as this host runs it (the emulator's eight connections need
/// `/usr/share/mr-sitting/emulator`, which it lacks): `practice one-seed` in default mode at the
/// stick's 8 MiB limit reaches the backups step and never stops with ST-HARD-07 or ST-HARD-09.
#[test]
fn ms_eos_vmlck_peak_default_practice() {
    let rt = RuntimeDir::new();
    let dir = rt.0.join("practice-dir");
    std::fs::create_dir(&dir).unwrap();
    let stdin = format!("{}none\n{}", "\n".repeat(80), "\n".repeat(40));
    let o = Opts {
        memlock_8m: true,
        ..Opts::wrapped(&rt.0)
    };
    let run = common::run(
        &common::sitting_bin(),
        &["practice", "one-seed", "--dir", dir.to_str().unwrap()],
        &stdin,
        &o,
    );
    assert!(!run.err.contains(ST_HARD_07_HEAD), "{run:?}");
    assert!(
        !run.err.contains("stopped before any secret was read"),
        "{run:?}"
    );
    // Route 2: the Enters carry the practice through the seed, wallet and plates steps; the input
    // ends at the first plate check (the words are not Enter), after the secrets were read.
    assert!(
        run.err
            .contains("the sitting stopped before every backup was checked"),
        "the practice did not reach the backups: {run:?}"
    );
}

fn root(net: &str, stdin: &str, rt: &RuntimeDir) -> common::Run {
    common::run(
        &common::sitting_bin(),
        &[
            "root",
            "--network",
            net,
            "--letters",
            "B,D",
            "--from",
            "coins",
        ],
        stdin,
        &Opts::wrapped(&rt.0),
    )
}

/// REPLACE ms_eos_q7_piped_stops and ms_eos_q7_main_piped_stops_before_consent (E-OS-1.2 and
/// E-SIT-63 on `root`, which still reaches memory_policy piped): no lock, no flag, piped stdin:
/// ST-HARD-09 last, exit 32, nothing on stdout; on main ST-HARD-12 is never asked.
#[test]
fn ms_root_q7_piped_stops() {
    no_lock();
    for net in ["signet", "main"] {
        let rt = RuntimeDir::new();
        let r = root(net, "ACCEPT MEMORY RISK\ncontinue\n\n", &rt);
        assert_eq!(r.code, 32, "{net}: {r:?}");
        assert_st_hard_09_last(&r);
        assert!(!r.err.contains(ST_HARD_12_HEAD), "{net}: {r:?}");
        assert!(r.out.is_empty(), "{net}: {r:?}");
    }
}

/// REPLACE ms_eos_reserve_unarmed_stops (A2-1 on `root`): the lock holds at 2000000 but the
/// reserve cannot be made: piped, ST-HARD-09 alone, exit 32, no signal, no RAM folder.
#[test]
fn ms_root_reserve_unarmed_stops() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "2000000") };
    let rt = RuntimeDir::new();
    let r = root("signet", "", &rt);
    assert_eq!((r.code, r.signal), (32, None), "{r:?}");
    assert_eq!(r.err, format!("{AB_ST_HARD_09}\n"), "{r:?}");
    assert!(r.out.is_empty(), "{r:?}");
    assert!(!rt.0.join("refugium-sitting").exists(), "{r:?}");
}

// ---- FIX_mr_daybreak_d2: strict memory mode (E-OS-1.10 item 7; Daybreak MR-01) ----

/// The stick's marker (DESIGN_refugium_os.md E-OS-1.2).
const STRICT_MARKER: &str = "/etc/mr-sitting/strict-memory";
/// ST-HARD-10.
const ST_HARD_10: &str = "warning: --best-effort-memory has no effect on the mr-sitting-stick: mr-sitting's memory stays locked in RAM here";
/// ST-HARD-08 with `<os error>` ENOMEM's.
const ST_HARD_08_ENOMEM: &str = "mr-sitting: stopped before any secret was read: the mr-sitting-stick could not lock mr-sitting's memory in RAM (Cannot allocate memory (os error 12)). Restart the computer from the mr-sitting-stick and run it again; if this happens again, report it.";
/// ST-HARD-11's strict `<next>`, after the head's `<os error>`.
const ST_HARD_11_STRICT_TAIL: &str = "), and mr-sitting does not go on unlocked. Report this: the mr-sitting-stick's limit is too small for this run.";
/// ST-HARD-07's strict `<next>`.
const ST_HARD_07_STRICT_NEXT: &str =
    " Report this: the mr-sitting-stick's limit is too small for this plan.";
/// ST-T-12's head.
const ST_T_12_HEAD: &str = "read the warning above before any seed is made";
/// The coin read's end of input (L0, L1).
const COINS_NONE: &str = "mr: coins: give exactly 237 flips (H/T), you gave 0";
/// The kernel's own mappings, which `mlockall` leaves unlocked (VM_SPECIAL: measured on
/// Linux 7.3 for `[vvar]`, `[vvar_vclock]`, `[vdso]` and `[vsyscall]`); they hold no data of the run.
const KERNEL_MAPPINGS: [&str; 4] = ["[vsyscall]", "[vdso]", "[vvar]", "[vvar_vclock]"];

/// The `root` run of L0 and L1 (`--letters none`, coins, the flag).
const ROOT_FLAG: [&str; 8] = [
    "root",
    "--network",
    "signet",
    "--letters",
    "none",
    "--from",
    "coins",
    "--best-effort-memory",
];

/// The live rows L1 to L3 run on a marked host only (CI job `strict-memory`).
fn marked() {
    assert!(
        std::path::Path::new(STRICT_MARKER).exists(),
        "this row needs {STRICT_MARKER} and a 536870912-byte lock limit: run it in CI's strict-memory job"
    );
}

/// The mappings of `pid` without `lo` in VmFlags, the kernel's own excepted; None when
/// /proc/<pid>/smaps cannot be read or lists no mapping (the run has ended).
fn unlocked_mappings(pid: u32) -> Option<Vec<String>> {
    let smaps = std::fs::read_to_string(format!("/proc/{pid}/smaps")).ok()?;
    let mut head = String::new();
    let mut seen = 0;
    let mut out = Vec::new();
    for l in smaps.lines() {
        if let Some(flags) = l.strip_prefix("VmFlags:") {
            seen += 1;
            let name = head.split_whitespace().nth(5).unwrap_or("");
            // `dp` (MAP_DROPPABLE) is excepted as in rootchild.rs, `ms_w1b_sit_locked_at_start`.
            if !KERNEL_MAPPINGS.contains(&name)
                && !flags.split_whitespace().any(|f| f == "lo" || f == "dp")
            {
                out.push(head.clone());
            }
        } else if l.split_whitespace().next().is_some_and(|r| {
            r.contains('-') && r.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
        }) {
            head = l.to_owned();
        }
    }
    (seen > 0).then_some(out)
}

/// Polls (at most 60 s) until every mapping of `pid` but the kernel's carries `lo`.
fn wait_all_locked(pid: u32) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let u = unlocked_mappings(pid).expect("the run ended before its memory was locked");
        if u.is_empty() {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mappings still unlocked: {u:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// VmLck of `pid`, in bytes.
fn vmlck_bytes(pid: u32) -> u64 {
    let s = std::fs::read_to_string(format!("/proc/{pid}/status")).expect("status");
    let kb: u64 = s
        .lines()
        .find_map(|l| l.strip_prefix("VmLck:"))
        .and_then(|v| v.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .expect("VmLck");
    kb * 1024
}

/// Samples /proc/<pid>/smaps every 10 ms until `stop` is set; each sample that lists mappings
/// is returned (the mappings without `lo`, the kernel's excepted).
fn sample_unlocked(
    pid: u32,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<Vec<Vec<String>>> {
    std::thread::spawn(move || {
        let mut samples = Vec::new();
        while !stop.load(std::sync::atomic::Ordering::SeqCst) {
            if let Some(u) = unlocked_mappings(pid) {
                samples.push(u);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        samples
    })
}

/// L0 (FIX_mr_daybreak_d2): an ordinary host is unchanged: no marker, a lock limit too small for
/// the lock, `root` with the flag: ST-HARD-01's lock form, no strict text, the run goes on to the
/// coin read, exit 2.
#[test]
fn ms_eos_strict_l0_ordinary_host_unchanged() {
    assert!(
        !std::path::Path::new(STRICT_MARKER).exists(),
        "this row runs on an ordinary host: {STRICT_MARKER} exists here"
    );
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "65536") };
    let rt = RuntimeDir::new();
    let r = common::run(
        &common::sitting_bin(),
        &ROOT_FLAG,
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(r.code, 2, "{r:?}");
    let first = r.err.lines().next().unwrap_or_default();
    assert!(
        first.starts_with(ST_HARD_01_LOCK)
            && first.contains("(Cannot allocate memory (os error 12))"),
        "{r:?}"
    );
    assert!(!r.err.contains(ST_HARD_10), "{r:?}");
    assert!(!r.err.contains("mr-sitting-stick could not lock"), "{r:?}");
    assert_eq!(r.err.lines().last(), Some(COINS_NONE), "{r:?}");
}

/// L1 (FIX_mr_daybreak_d2): strict success at the stick's limit: ST-HARD-10 is stderr's first
/// line and no ST-HARD-01 lock line follows; once locked every mapping but the kernel's is
/// locked (`lo`); the end of input ends it as on an ordinary host (exit 2).
#[test]
#[ignore = "needs the strict-memory marker and a 536870912-byte lock limit (CI job strict-memory)"]
fn ms_eos_strict_l1_whole_process_locked() {
    marked();
    let rt = RuntimeDir::new();
    let mut live = Live::start(&common::sitting_bin(), &ROOT_FLAG, &Opts::wrapped(&rt.0));
    live.wait_for(ST_HARD_10, 1);
    let pid = live.pid();
    wait_all_locked(pid);
    eprintln!("L1: VmLck at the read: {} bytes", vmlck_bytes(pid));
    let r = live.finish();
    assert_eq!(r.code, 2, "{r:?}");
    assert_eq!(r.err.lines().next(), Some(ST_HARD_10), "{r:?}");
    assert!(!r.err.contains(ST_HARD_01_LOCK), "{r:?}");
    assert_eq!(r.err.lines().last(), Some(COINS_NONE), "{r:?}");
}

/// L1b (FIX_mr_daybreak_d2, W1T §T9.1): in the TUI, strict mode with the flag shows ST-HARD-10
/// on the Start screen and no ST-T-12.
#[test]
#[ignore = "needs the strict-memory marker and a 536870912-byte lock limit (CI job strict-memory)"]
fn ms_eos_strict_l1b_start_screen() {
    marked();
    let (_rt, _seam, mut p) = tty_sit("plan-c.txt", &["--best-effort-memory"]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    let flat = |b: &[String]| b.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    p.wait_body("the Start screen's ST-HARD-10", |b| {
        flat(b).contains(ST_HARD_10)
    });
    let body = flat(&p.term().body());
    assert!(!body.contains(ST_T_12_HEAD), "{body}");
    assert!(!body.contains(ST_HARD_01_LOCK), "{body}");
    // SAFETY: a signal to the child this test started.
    unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    let _ = p.finish();
}

/// L2 (FIX_mr_daybreak_d2): strict mode under a limit the whole-process lock outgrows (8 MiB):
/// ST-HARD-08, exit 32, nothing read; with the flag ST-HARD-10 comes first. It needs no
/// privilege: a user and mount namespace puts an empty tmpfs over /etc and makes the marker there
/// (only the run sees it), and `prlimit` lowers the limit.
#[test]
fn ms_eos_strict_l2_lock_refused() {
    const MARK_AND_RUN: &str = "mount -t tmpfs tmpfs /etc && mkdir /etc/mr-sitting && : > /etc/mr-sitting/strict-memory && exec \"$0\" \"$@\"";
    for (args, want) in [
        (
            &ROOT_FLAG[..],
            format!("{ST_HARD_10}\n{ST_HARD_08_ENOMEM}\n"),
        ),
        (&ROOT_FLAG[..7], format!("{ST_HARD_08_ENOMEM}\n")),
    ] {
        let rt = RuntimeDir::new();
        let out = std::process::Command::new("unshare")
            .args([
                "-rnm",
                "sh",
                "-c",
                MARK_AND_RUN,
                "prlimit",
                "--memlock=8388608",
            ])
            .arg(common::sitting_bin())
            .args(args)
            .env("XDG_RUNTIME_DIR", &rt.0)
            .env("XDG_STATE_HOME", rt.0.join("state"))
            .env_remove("TMUX")
            .env_remove("STY")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("spawn unshare");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(32), "{out:?}");
        assert_eq!(err, want, "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
    }
}

/// L3 (FIX_mr_daybreak_d2): strict mode, the lock held, the run outgrows the limit (its own VmLck
/// at the plate's question plus 1 MiB): `verify` gives no result and ends with ST-HARD-11's strict
/// `<next>`, exit 32; no sample of its mappings, from the question to the stop line, shows one
/// unlocked (no munlockall).
#[test]
#[ignore = "needs the strict-memory marker and a 536870912-byte lock limit (CI job strict-memory)"]
fn ms_eos_strict_l3_verify_stop() {
    marked();
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-c.txt");
    let args = [
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        s.hb.to_str().expect("utf-8"),
    ];
    let o = Opts::wrapped(&s.rt.0);
    let mut m = Live::start(&common::sitting_bin(), &args, &o);
    m.wait_for(ST_V_01, 1);
    wait_all_locked(m.pid());
    let limit = vmlck_bytes(m.pid()) + (1 << 20);
    m.close_stdin();
    let _ = m.finish();
    eprintln!("L3 verify: limit {limit} bytes");
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", limit.to_string()) };
    let mut live = Live::start(&common::sitting_bin(), &args, &o);
    live.wait_for(ST_V_01, 1);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sampler = sample_unlocked(live.pid(), std::sync::Arc::clone(&stop));
    live.send(common::c_words().trim_end());
    live.send("");
    live.wait_for(ST_HARD_11_HEAD, 1);
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let samples = sampler.join().expect("sampler");
    let r = live.finish();
    assert_eq!(r.code, 32, "{r:?}");
    let last = r.err.lines().last().expect("a last line");
    assert!(
        last.starts_with(ST_HARD_11_HEAD) && last.ends_with(ST_HARD_11_STRICT_TAIL),
        "{r:?}"
    );
    assert!(r.out.is_empty(), "no result on stdout: {r:?}");
    assert!(!samples.is_empty(), "no sample of the run's mappings");
    assert!(samples.iter().all(Vec::is_empty), "unlocked: {samples:?}");
}

/// L3, `sit`: after strict mode has locked the sitting, give that process no room to grow.
/// The next growth beyond its locked pages must lead to ST-HARD-07, strict advice and exit 32.
#[test]
#[ignore = "needs the strict-memory marker and a 536870912-byte lock limit (CI job strict-memory)"]
fn ms_eos_strict_l3_sit_stop() {
    marked();
    let (_rt, _seam, mut p) = tty_sit("plan-root-e.txt", &[]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    p.settle();
    wait_all_locked(p.pid());
    // A different sitting can start with a different footprint. Even a spare MiB can
    // cover the entire drive. Lower only this child's limit while it waits for input.
    let limit = vmlck_bytes(p.pid());
    assert!(limit > 0, "the sitting has no locked pages");
    let status = std::process::Command::new("prlimit")
        .args(["--pid", &p.pid().to_string(), &format!("--memlock={limit}")])
        .status()
        .expect("run prlimit");
    assert!(
        status.success(),
        "setting the sitting's lock limit: {status}"
    );
    eprintln!("L3 sit: limit {limit} bytes");
    // Grow the frame itself, before any worker starts. A refused thread stack
    // follows a different path. At 24 bytes per cell plus 8192, the new frame
    // needs 728192 bytes, more than the initial 200 × 50 frame but less than
    // the locked 1 MiB reserve that lets the allocator report the stop.
    p.resize(100, 300);
    p.wait_for("\x1b[100;1H");
    // Restore the dimensions the driver reads. Continue through the next
    // input boundary, where the sitting acts on the allocator's stop mark.
    p.resize(common::Term::ROWS as u16, common::Term::COLS as u16);
    p.wait_for(&format!("\x1b[{};1H", common::Term::ROWS));
    drive_let_go(&mut p, &common::drive::Drive::c().bounded(60));
    p.wait_for(ST_HARD_07_HEAD);
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let flat = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(ST_HARD_07_STRICT_NEXT.trim_start()),
        "{out:?}"
    );
    assert!(!out.contains("To go on, run the plan again"), "{out:?}");
    assert_eq!(code, 32, "{out:?}");
}

/// A thread started in mid-sitting whose signal stack is refused (the shim of
/// `fixtures/refuse_sigstack.c`: the memory-lock limit reached between the thread's stack and its
/// signal stack): no signal stack is made, so the sitting goes on, and a later stop wipes the
/// folder and says so.
#[test]
fn ms_eos_thread_refused_signal_stack_sitting_goes_on() {
    let rt = RuntimeDir::new();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sigstack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("make the shim folder");
    let (so, arm, log) = (dir.join("shim.so"), dir.join("arm"), dir.join("log"));
    let _ = std::fs::remove_file(&arm);
    let _ = std::fs::remove_file(&log);
    let built = std::process::Command::new("cc")
        .args(["-shared", "-fPIC", "-O1", "-o"])
        .arg(&so)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/refuse_sigstack.c"
        ))
        .arg("-ldl")
        .status()
        .expect("run cc");
    assert!(built.success(), "the shim does not build");
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let mut opts = Opts::wrapped(&rt.0);
    for (k, v) in [("LD_PRELOAD", &so), ("SHIM_ARM", &arm), ("SHIM_LOG", &log)] {
        opts.env.push((k, v.to_str().expect("utf-8").to_owned()));
    }
    let args = [
        "sit",
        "--plan",
        approval.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ];
    let mut p = common::Pty::start(&seam.bin(), &args, &opts);
    p.wait_tui_or_end();
    let to = |text: &str| common::drive::approval_drive("plan-c.txt").until(text);
    let mut bodies = common::drive::drive(&mut p, &to("Press Enter for 1, or type 2, 3 or 4"));
    std::fs::write(&arm, "").expect("arm the shim");
    bodies.extend(common::drive::drive(
        &mut p,
        &to("Press Enter to deliver the wallet"),
    ));
    let noted = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(noted.contains("armed"), "no thread was started: {noted:?}");
    assert!(
        !p.ended(),
        "the sitting did not go on ({noted:?}): {:?}",
        String::from_utf8_lossy(p.bytes())
    );
    // Before the delivery: the seeds are wiped right after it is started (E-SIT-90).
    let folder = rt.0.join("refugium-sitting");
    assert!(folder.exists());
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!folder.exists(), "the folder remains: {run:?}");
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert!(
        run.err_lines()
            .iter()
            .any(|l| l.contains(common::SI_STOP_B)),
        "{run:?}"
    );
}

fn best_effort_kind(r: &common::Run) -> &'static str {
    let tail: Vec<&str> = r.err.lines().rev().take(2).collect();
    match (r.code, r.signal) {
        (0, None) => "end",
        (32, None)
            if tail.len() == 2
                && tail[0] == ST_END_19
                && ab_unwiped(tail[1])
                && !r
                    .err
                    .contains("mr-sitting: stopped: this sitting needs more memory") =>
        {
            "emergency"
        }
        // The wallet check's thread could not start under the limit (session.rs
        // `run_closing`): ST-W-12, the sitting stops before any backup (SI-STOP-B).
        (2, None)
            if tail.len() == 2
                && tail[0] == ST_END_19
                && tail[1] == common::SI_STOP_B
                && r.err.contains("The wallet check did not run.") =>
        {
            "check-not-run"
        }
        // The offline finalizer could not run under the limit (E-SIT-91): the sitting does not
        // begin, so there is nothing to wipe.
        (8, None)
            if r.err.contains(
                "mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. ",
            ) =>
        {
            "trial-not-run"
        }
        _ => "BAD",
    }
}

#[test]
fn check_not_run_requires_the_complete_stop_tail() {
    let warning = "The wallet check did not run.";
    let stop = common::SI_STOP_B;
    let mut r = common::Run {
        code: 2,
        signal: None,
        out: String::new(),
        err: format!("{warning}\n{stop}\n{ST_END_19}\n"),
    };
    assert_eq!(best_effort_kind(&r), "check-not-run");
    r.signal = Some(15);
    assert_eq!(best_effort_kind(&r), "BAD");
    // The trial of the approval (E-SIT-91): its own text and code.
    r.signal = None;
    r.code = 8;
    assert_eq!(best_effort_kind(&r), "BAD");
    r.err = "mr-sitting: the approval could not be tried, so the sitting does not start. No seed was made and nothing was written. Could not".to_owned();
    assert_eq!(best_effort_kind(&r), "trial-not-run");
    r.code = 2;
    for bad in [
        format!("{stop}\n{ST_END_19}"),
        format!("{warning}\n{ST_END_19}"),
        format!("{warning}\n{stop}"),
    ] {
        r.err = bad;
        assert_eq!(best_effort_kind(&r), "BAD");
    }
}

/// E-SIT-94: SIGTERM while `restore-sheet` reads a photo that keeps the library busy: the run
/// waits 5 seconds for the read, says that the photo is not wiped, and ends by the signal.
#[test]
fn ms_restore_sheet_stopped_while_a_photo_is_read() {
    let rt = RuntimeDir::new();
    let photo = rt.0.join("photo.png");
    common::noise_photo(&photo);
    let l = Live::start(
        &common::sitting_bin(),
        &[
            "restore-sheet",
            "--photo",
            photo.to_str().unwrap(),
            "--network",
            "signet",
            "--best-effort-memory",
        ],
        &Opts::wrapped(&rt.0),
    );
    std::thread::sleep(std::time::Duration::from_secs(4));
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(l.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let run = l.finish_signalled();
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert_eq!(
        run.err_lines().last().map(|l| l.to_string()).as_deref(),
        Some(
            "mr-sitting: a photo was still being read, so mr-sitting ended before it could wipe that photo from its memory: turn this computer off before you use it for anything else"
        ),
        "{run:?}"
    );
}
