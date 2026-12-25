//! Mainnet consent when memory protection is missing (spec §3.3 step 4,
//! E-SIT-47, §15 ST-HARD-12 and ST-HARD-14; Brian 2026-12-03). `W1B_MEMLOCK=0`
//! runs the binary under `prlimit --memlock=0`, so its memory lock fails; each
//! row sets it in its own process (nextest runs one test per process).

use crate::common::{self, Opts, Run, Sat};
use mr_codec::sitting::handback;

const PHRASE: &str = "ACCEPT MEMORY RISK";
const ST_HARD_12: &str = "this is a mainnet sitting and this computer could not apply all the memory protections warned of above, so a seed typed here may reach its disk or another program. For real funds, use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: \"ACCEPT MEMORY RISK\". Anything else stops before any secret is read:";
const ST_HARD_14: &str = "mr-sitting: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given";
const LOCK_WARNING: &str = "warning: could not lock its memory in RAM (";

/// The lock cannot be taken for the runs of this test.
fn no_lock() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "0") };
}

/// The sitting of `plan` on a pty with `--best-effort-memory` and no lock: `answer` is typed at
/// ST-HARD-12; then, when `go`, the approval route's standard answers (`plan-kc-main.txt`
/// makes every backup: about 20 s).
fn sit_with(plan: &str, answer: Option<&str>, go: bool) -> Sat {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture(plan, &rt.0);
    let (_seam, mut p) = common::approval_pty_args(&rt, &approval, &["--best-effort-memory"]);
    let typed = match answer {
        Some(a) => p.type_lines(&format!("{a}\n")),
        None => Vec::new(),
    };
    let mut bodies = Vec::new();
    if go && p.wait_tui_or_end() {
        bodies = common::drive::drive(&mut p, &common::drive::approval_drive(plan));
    }
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &typed);
    let hb = rt.0.join("hb");
    Sat { rt, hb, run }
}

fn position(r: &Run, needle: &str) -> usize {
    r.err
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is not in {r:?}"))
}

#[test]
fn ms_hard_consent_main_given() {
    no_lock();
    let s = sit_with("plan-kc-main.txt", Some(PHRASE), true);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    assert_eq!(s.run.err.matches(ST_HARD_12).count(), 1, "{:?}", s.run);
    assert!(
        position(&s.run, LOCK_WARNING) < position(&s.run, ST_HARD_12),
        "{:?}",
        s.run
    );
    assert!(
        position(&s.run, ST_HARD_12) < position(&s.run, "plan 0000000c on main"),
        "{:?}",
        s.run
    );
    assert!(!s.run.err.contains(ST_HARD_14), "{:?}", s.run);
    assert!(s.hb.exists(), "the hand-back was written");
}
#[test]
fn ms_hard_consent_main_refused() {
    no_lock();
    for answer in ["no", "", "accept", "ACCEPT MEMORY RISK now"] {
        let s = sit_with("plan-kc-main.txt", Some(answer), false);
        assert_eq!(s.run.code, 130, "{answer:?}: {:?}", s.run);
        assert_eq!(
            s.run.err_lines(),
            [ST_HARD_12, ST_HARD_14],
            "{answer:?}: {:?}",
            s.run
        );
        assert!(s.run.out.is_empty(), "{:?}", s.run);
        assert!(!s.hb.exists(), "{:?}", s.run);
    }
}
#[test]
fn ms_hard_consent_main_end_of_input() {
    no_lock();
    // A pty has no end of input; its Ctrl-D at the prompt is the end of the line terminal's input.
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_args(&rt, &approval, &["--best-effort-memory"]);
    p.wait_line_prompt(0);
    p.send("\x04");
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &[], &[]);
    assert_eq!(run.code, 2, "{run:?}");
    assert_eq!(run.err_lines(), [ST_HARD_12, ST_HARD_14], "{run:?}");
    assert!(!rt.0.join("hb").exists(), "{run:?}");
}
#[test]
fn ms_hard_consent_main_phrase_folded() {
    no_lock();
    let s = sit_with("plan-kc-main.txt", Some("  accept   memory RISK "), true);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
}
#[test]
fn ms_hard_consent_test_network_unchanged() {
    no_lock();
    let s = sit_with("plan-c.txt", None, true);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    assert!(s.run.err.contains(LOCK_WARNING), "{:?}", s.run);
    assert!(!s.run.err.contains(ST_HARD_12), "{:?}", s.run);
    assert!(!s.run.err.contains(ST_HARD_14), "{:?}", s.run);
}
#[test]
fn ms_hard_consent_not_asked_when_protected() {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let o = Opts {
        memlock_8m: true,
        ..Opts::wrapped(&rt.0)
    };
    let mut p = common::Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &o,
    );
    p.wait_tui_or_end();
    let bodies = common::drive::drive(&mut p, &common::drive::approval_drive("plan-kc-main.txt"));
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(run.code, 0, "{run:?}");
    assert!(!run.err.contains(ST_HARD_12), "{run:?}");
    assert!(!run.err.contains(LOCK_WARNING), "{run:?}");
}

/// `verify` on `main` asks too, after its refusals that read no secret.
#[test]
fn ms_hard_consent_verify_main() {
    no_lock();
    let s: Sat = sit_with("plan-kc-main.txt", Some(PHRASE), true);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    // The approval the sitting ran on (the fixture's name is joined to the fixtures folder).
    let plan = common::approval_fixture("plan-kc-main.txt", &s.rt.0);
    let args = [
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        s.hb.to_str().expect("utf-8"),
        "--best-effort-memory",
    ];
    let seam = common::seam();
    let o = Opts::wrapped(&s.rt.0);
    let refused = common::run(&seam.bin(), &args, "no\n", &o);
    assert_eq!(refused.code, 130, "{refused:?}");
    assert_eq!(refused.err_lines(), [ST_HARD_12, ST_HARD_14], "{refused:?}");
    // The hand-back's check of its plan comes first and asks nothing.
    let mut h = handback::parse(&std::fs::read(&s.hb).expect("hb")).expect("parse");
    h.keys.pop();
    let short = s.rt.0.join("hb-short");
    std::fs::write(&short, handback::write(&h)).expect("write");
    let args = [
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        short.to_str().expect("utf-8"),
        "--best-effort-memory",
    ];
    let bad = common::run(&seam.bin(), &args, "", &o);
    assert_eq!(bad.code, 1, "{bad:?}");
    assert_eq!(
        bad.err_lines(),
        ["mr-sitting: incomplete or inconsistent hand-back: the number of roots or keys differs"],
        "{bad:?}"
    );
}

/// `root` and `child` read secrets: the same question, the same stop.
#[test]
fn ms_hard_consent_root_main() {
    no_lock();
    let r = common::sitting(
        &[
            "root",
            "--network",
            "main",
            "--letters",
            "B",
            "--from",
            "coins",
            "--best-effort-memory",
        ],
        "no\n",
    );
    assert_eq!(r.code, 130, "{r:?}");
    assert_eq!(r.err_lines(), [ST_HARD_12, ST_HARD_14], "{r:?}");
    assert!(r.out.is_empty(), "{r:?}");
}

#[test]
fn ms_line_say_call_site_inert() {
    let rt = common::RuntimeDir::new();
    let plan = std::fs::read_to_string(common::fixture("plan-kk.txt"))
        .unwrap()
        .replace("person dave", "person dave\u{1b}[2JPWNED");
    let p = rt.0.join("plan.txt");
    std::fs::write(&p, plan).unwrap();
    let approval = common::approval_fixture(p.to_str().unwrap(), &rt.0);
    let (_seam, mut pty) = common::approval_pty_at(&rt, &approval);
    // The approval route refuses such a name before any screen: the control character cannot
    // reach the terminal (mr#283's intent).
    assert!(!pty.wait_tui_or_end(), "no screen for the plan");
    let code = pty.finish();
    let r = common::drive::run_of(&pty, code, &[], &[]);
    assert_ne!(code, 0, "{r:?}");
    assert!(!r.err.contains("\x1b[2JPWNED"), "{:?}", r.err);
    assert!(
        r.err.contains("participant name that is not up to 64 letters, numbers, spaces or ordinary name punctuation"),
        "{:?}",
        r.err
    );
}
