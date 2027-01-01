//! S20: the closing check (spec §7, §8.7, §15 ST-CI-xx, ST-CL-xx, ST-END-04).

use crate::common::{self, RuntimeDir};
use mr_codec::sitting::{closing, handback};

/// plan-full.txt on the approval route: brought K, the 24-word floor question answered `y`.
fn full_drive() -> common::drive::Drive {
    let mut d = common::drive::approval_drive("plan-full.txt");
    d.brought = vec![common::k_words()];
    d.try24 = "y".to_owned();
    d
}

/// A pty sitting of plan-full.txt on the approval route, with `extra` flags.
fn full_tty(extra: &[&str]) -> (RuntimeDir, common::Seam, common::Pty) {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-full.txt", &rt.0);
    let (seam, p) = common::approval_pty_args(&rt, &approval, extra);
    (rt, seam, p)
}

#[test]
fn ms_sit_closing_ready_pass() {
    // Route 2: the finalizer writes I8 itself and the wallet check runs at once (no ST-W-L1).
    let s = crate::sit_hot::full_ap(&crate::sit_hot::plan_text("plan-full.txt"), "y");
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        r.err.contains("verify: passed for hot child"),
        "the parentage form's lines: {r:?}"
    );
    assert!(
        r.err.contains("Wallet check passed on tonight's seeds."),
        "{r:?}"
    );
    let (cin, out) = (
        s.rt.0.join("refugium-closing-in-3f9a0c1e.txt"),
        s.rt.0.join("refugium-closing-out-3f9a0c1e.txt"),
    );
    let h = handback::parse(&std::fs::read(&s.hb).expect("the hand-back")).expect("parse");
    let i9 = closing::parse_i9(&std::fs::read(&out).expect("I9")).expect("parse I9");
    assert!(i9.pass, "{i9:?}");
    // rw#144 s1 I-1: I9 names the I8 bytes this run checked.
    use sha2::Digest as _;
    let i8_sha = sha2::Sha256::digest(std::fs::read(&cin).expect("I8"))
        .iter()
        .fold(String::new(), |mut h, b| {
            use std::fmt::Write as _;
            let _ = write!(h, "{b:02x}");
            h
        });
    assert_eq!(i9.closing_in_sha256, i8_sha, "I9's closing-in-sha256");
    assert_eq!(
        (i9.plan_id, i9.plan_sha256, i9.network),
        (h.plan_id, h.plan_sha256, h.network)
    );
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&out)
        .expect("I9 metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
}

/// Pm33 (DS-16): on the approval route `--closing-in` and `--closing-out` still name where the
/// transfer files are delivered (SI-9): the closing pair, its `.kits.json` and `.holder-kits.json`,
/// and the result file beside the closing-in path; nothing is written at the default names, and
/// the pair is not read as a wait file (the sitting does not wait on it).
#[test]
fn ms_closing_pair_is_transfer_destination() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-km.txt", &rt.0);
    let id = approval
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .expect("id")
        .to_owned();
    let dest = rt.0.join("dest");
    std::fs::create_dir(&dest).expect("dest");
    let (cin, cout) = (dest.join("my-in.txt"), dest.join("my-out.txt"));
    let (seam, mut p) = common::approval_pty_args(
        &rt,
        &approval,
        &[
            "--closing-in",
            cin.to_str().expect("utf-8"),
            "--closing-out",
            cout.to_str().expect("utf-8"),
        ],
    );
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| {
        r.join(" ").contains("Press Enter to deliver the wallet.")
    });
    assert!(!cin.exists() && !cout.exists(), "nothing before delivery");
    p.send("\r");
    p.wait_body("SI-9", |r| r.join(" ").contains("Press Enter to continue."));
    p.send("\r");
    p.wait_body("SI-10", |r| {
        r.join(" ").contains("Write the result check down too")
    });
    p.send("\r");
    assert_eq!(p.finish(), 0);
    drop(seam);
    for f in [
        "my-in.txt",
        "my-out.txt",
        "my-in.kits.json",
        "my-in.holder-kits.json",
        &format!("refugium-result-{id}.json"),
    ] {
        assert!(
            dest.join(f).exists(),
            "{f} missing: {:?}",
            common::files_under(&dest)
        );
    }
    let top = common::files_under(&rt.0);
    assert!(
        !top.iter().any(|f| !f.contains('/')
            && (f.starts_with("refugium-closing-")
                || (f.starts_with("refugium-result-") && f.ends_with(".json")))),
        "nothing at the default names: {top:?}"
    );
}

/// W1b R2: a session whose heap outgrows the lock limit after the lock
/// (5.3 MB: the trial of the approval has grown the heap before it) finishes, in best-effort mode: memory is unlocked, ST-HARD-06
/// (`no longer locked in RAM`) shows on one run of screens, the check passes, exit 0.
/// The row sees the unlock only inside a narrow window of limits, which a change to the binary moves. Measured in steps of
/// 100,000: it passes from 5,200,000 to 5,400,000 with the passphrase edge rules (E196) in, and from 5,000,000 to 5,300,000
/// without them (22727ee). 5,300,000 is in both.
#[test]
fn ms_w1b_valve_unlocks() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "5300000") };
    let (_rt, _seam, mut p) = full_tty(&["--best-effort-memory"]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    let bodies = common::drive::drive(&mut p, &full_drive().bounded(300));
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 0, "{out:?}");
    let head = "warning: mr-sitting's memory is no longer locked in RAM (";
    let seen: Vec<usize> = bodies
        .iter()
        .map(|b| b.iter().filter(|r| r.contains(head)).count())
        .collect();
    let shown: Vec<usize> = (0..seen.len()).filter(|&i| seen[i] > 0).collect();
    assert!(
        seen.iter().all(|n| *n <= 1)
            && !shown.is_empty()
            && shown.last().expect("one") - shown[0] + 1 == shown.len(),
        "body rows holding ST-HARD-06, per screen: {seen:?}"
    );
    // RV-2 (review): the warning comes before the text that follows the unlock.
    let first = bodies[shown[0]].join(" ");
    let first = first.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        first.contains(
            "You chose best-effort, so mr-sitting goes on plan 3f9a0c1e on signet: this sitting makes or reads"
        ),
        "{first}"
    );
    assert!(
        !out.contains("warning: could not lock its memory in RAM ("),
        "{out:?}"
    );
}

/// R2 (FIX A2 section 6.2), route 2: `sit` in default mode under a limit that fails once the
/// wallet is finalized (during the wallet check): ST-HARD-07 with the `<next>` of a hand-back not
/// yet at its path (route 2 delivers it last), then SI-STOP-B, ST-END-19, exit 32 (E-OS-1.10
/// item 3).
#[test]
fn ms_eos_stop_after_handback() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "6600000") };
    let (_rt, _seam, mut p) = full_tty(&[]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    // The run ends under the drive: its panic is the stop.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        common::drive::drive(&mut p, &full_drive().bounded(120));
    }));
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 32, "{out:?}");
    // The text after the TUI closed (the screens before it are cursor-addressed).
    let post = out
        .rsplit_once("\x1b[?1049l")
        .map_or(out.as_str(), |(_, t)| t);
    let ls: Vec<&str> = post.lines().map(|l| l.trim_end_matches('\r')).collect();
    let hard = ls
        .iter()
        .position(|l| {
            l.contains(
                "mr-sitting: stopped: this sitting needs more memory than can be locked in RAM (",
            )
        })
        .unwrap_or_else(|| panic!("no ST-HARD-07 in {out:?}"));
    assert!(
        ls[hard].ends_with(
            " the lines below say what was wiped. To go on, run the plan again with a higher memory lock limit (ulimit -l), or with --best-effort-memory."
        ),
        "the route-2 <next> (the hand-back is not at its path before delivery): {:?}",
        ls[hard]
    );
    assert!(
        ls[hard + 1..].iter().any(|l| *l == common::SI_STOP_B),
        "SI-STOP-B after ST-HARD-07: {out:?}"
    );
    assert!(!out.contains("warning: could not lock"), "{out:?}");
    assert!(
        out.trim_end().ends_with("close this terminal window now."),
        "ST-END-19 is last: {out:?}"
    );
}

/// R1 (FIX A2 section 6.2), the `sit` half, route 2: plan-full's `sit` in default mode at 8 MiB
/// (the mr-sitting-stick's limit) never stops: exit 0, no ST-HARD-07, no ST-HARD-09. The
/// `practice` half (the emulator serving eight connections) cannot run here: the emulator reads
/// three built files from a fixed folder (`/usr/share/mr-sitting/emulator`) that this host lacks.
#[test]
fn ms_eos_vmlck_peak_default() {
    // SAFETY: nextest runs this test alone in its process.
    unsafe { std::env::set_var("W1B_MEMLOCK", "8388608") };
    let (_rt, _seam, mut p) = full_tty(&[]);
    assert!(p.wait_tui_or_end(), "the TUI did not start");
    common::drive::drive(&mut p, &full_drive().bounded(300));
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert_eq!(code, 0, "{out:?}");
    assert!(!out.contains("mr-sitting: stopped:"), "{out:?}");
}
