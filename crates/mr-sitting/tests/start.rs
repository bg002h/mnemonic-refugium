//! `sit`'s and `verify`'s start (plan S6/S7; spec §3.1, §3.3, §3.5, §15
//! ST-START-*, ST-FILE-*).

use crate::common::{self, Opts, RuntimeDir};
use mr_codec::sitting::{handback, plan};

const ST_START_02: &str =
    "mr-sitting: another mr-sitting session is running on this computer: finish or stop it first";
const ST_Q_01: &str = "quit the sitting? Nothing is kept: mr-sitting wipes every seed it made or read from its memory and deletes any temporary plates file and print sheet; the seeds it made are never used (a brought seed stays as it was). Destroy any plate or paper copy made in this sitting";
const ST_SKIP_1: &str = "This is a signet test sitting. You may skip making and checking backups: this wallet then has no checked backup, and Refugium Wallet marks every seat \"skipped (test";
const ST_SKIP_2: &str =
    "network)\". Type skip to skip them, or press Enter to make and check every backup.";
const ST_UI_01: &str = "press Enter to go on";
const ST_END_03: &str = "mr-sitting: the sitting stopped before the hand-back was written: the seeds and passphrases are wiped from mr-sitting's memory, and nothing is kept. The seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)";

fn s(p: &std::path::Path) -> &str {
    p.to_str().expect("utf-8 path")
}

#[test]
fn ms_start_lock_held() {
    let rt = RuntimeDir::new();
    let _lock = common::Lock::take(&rt.0.join("refugium-sitting.lock"));
    let plan = common::fixture("plan-c.txt");
    let hb = rt.0.join("hb");
    let r = common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(&plan), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt.0),
    );
    // Errata E105: another session's lock is a system state (§7h), 32.
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(r.err_lines(), [ST_START_02], "{r:?}");
}

#[test]
fn ms_start_file_refusals() {
    let rt = RuntimeDir::new();
    let o = Opts::wrapped(&rt.0);
    let plan_c = common::approval_fixture("plan-c.txt", &rt.0);
    let plan_full = common::approval_fixture("plan-full.txt", &rt.0);
    let seam = common::seam();
    let run = |args: &[&str]| common::run(&seam.bin(), args, "", &o);
    // An existing hand-back (RF-M12 on the approval route).
    let there = rt.0.join("there");
    std::fs::write(&there, "x").unwrap();
    let r = run(&["sit", "--plan", s(&plan_c), "--hand-back", s(&there)]);
    assert_eq!(r.code, 8, "{r:?}");
    assert_eq!(r.err_lines(), [rf_m12(&plan_c, &there)]);
    // A hand-back in a folder that does not exist.
    let lost = rt.0.join("nowhere").join("hb");
    let r = run(&["sit", "--plan", s(&plan_c), "--hand-back", s(&lost)]);
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: the hand-back's folder {} does not exist",
            rt.0.join("nowhere").display()
        )]
    );
    // An existing --closing-out.
    let hb = rt.0.join("hb");
    let cin = rt.0.join("closing-in");
    let r = run(&[
        "sit",
        "--plan",
        s(&plan_full),
        "--hand-back",
        s(&hb),
        "--closing-in",
        s(&cin),
        "--closing-out",
        s(&there),
    ]);
    assert_eq!(r.code, 8, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: {} already exists: give a new --closing-out path",
            there.display()
        )]
    );
}

/// RF-M12's refusal (the approval route's text for an existing `--hand-back`).
fn rf_m12(approval: &std::path::Path, there: &std::path::Path) -> String {
    let id = approval
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .unwrap()
        .to_owned();
    format!(
        "mr-sitting: {} is the hand-back of an earlier sitting of this approval that reached delivery, and mr-sitting never overwrites one. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file (refugium-result-{id}.json), do not run this sitting again: take that result to Refugium Wallet and keep every plate and paper made in that sitting. Only if neither exists: destroy that sitting's plates and paper of the seeds made in it (a plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup), destroy that sitting's recovery sheet if one was made and delete every photo of it, move every file of that sitting that is still in this folder out of it (refugium-handback-{id}.txt and, if they exist, refugium-result-{id}.json, the refugium-closing-in/out-{id} files and their .kits.json, .holder-kits.json, .creator-check.json), then run this command again.",
        there.display()
    )
}

#[test]
fn ms_line_mode_history_off() {
    // `sit` has no line mode on the approval route (RF-M1): the line-mode history line is now
    // `verify`'s, on a terminal stdin with stderr piped.
    let s0 = common::sit_approval("plan-c.txt", "");
    assert_eq!(s0.run.code, 0, "{:?}", s0.run);
    let plan = common::fixture("plan-c.txt");
    let first = common::first_err_line_with_tty_stdin(
        &["verify", "--plan", s(&plan), "--hand-back", s(&s0.hb)],
        &Opts::wrapped(&s0.rt.0),
    );
    assert_eq!(first, mr_codec::error::HISTORY_OFF_LINE);
}

/// The approval's sitting of `name` up to its start screen's ST-UI-01, then stopped there (Ctrl-Q,
/// then `y`, the TUI's stop): the run, its `err` the transcript of the start screen's body.
fn stop_at_start_screen(name: &str) -> common::Run {
    let (_rt, _seam, mut p) = common::approval_pty(name);
    p.wait_tui_or_end();
    p.wait_body("the start screen's SI-SKIP", |r| {
        crate::tui::has(r, "press Enter to make and check every backup")
    });
    p.settle();
    let body = p.term().body();
    p.send("\x11");
    p.wait_body("ST-Q-01 after Ctrl-Q", |r| crate::tui::has(r, ST_Q_01));
    p.send("y");
    let code = p.finish();
    common::drive::run_of(&p, code, &[body], &[])
}

#[test]
fn ms_sit_start_screen_names() {
    // The TUI's start screen, then the stop of §3.5 (Ctrl-Q, y: 130 in the TUI).
    let r = stop_at_start_screen("plan-full.txt");
    assert_eq!(r.code, 130, "{r:?}");
    // The approval's names are capitalised; the screen's blank lines are not text.
    let lines: Vec<String> = r
        .err_lines()
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(
        lines,
        [
            "plan 3f9a0c1e on signet: this sitting makes or reads, in this order:",
            "Brought seed (Dave, heir)",
            "Root 1 (Alice, creator)",
            "Seed B (Alice, creator), grown from root 1",
            "Seed D (Carol, heir), grown from root 1",
            "Seed C (Bob, cosigner)",
            "Phone wallet seed (Alice), from seed B",
            ST_SKIP_1,
            ST_SKIP_2,
            common::SI_STOP_A,
            common::ST_END_19,
        ],
        "{r:?}"
    );
}

/// `base` with the whole line `from` replaced by `to`.
fn swap(base: &str, from: &str, to: &str) -> String {
    let want = format!("{from}\n");
    assert!(base.contains(&want), "no line {from:?}");
    base.replacen(&want, &format!("{to}\n"), 1)
}

#[test]
fn ms_file_refusals_exit_2() {
    let rt = RuntimeDir::new();
    let o = Opts::wrapped(&rt.0);
    let text = |n: &str| std::fs::read_to_string(common::fixture(n)).expect("fixture");
    let (c, full, none2, hotq) = (
        text("plan-c.txt"),
        text("plan-full.txt"),
        text("plan-none2.txt"),
        text("plan-hotq.txt"),
    );
    let seat1 = |p: &str| swap(&c, "seat @1 m/270028h/1h/1h", &format!("seat @1 {p}"));
    let cases = [
        // ST-FILE-01 .. -04, -09
        c.replacen("make draws", "make\tdraws", 1),
        c.replacen("refugium-plan 1", "refugium-plans 1", 1),
        c.replacen("refugium-plan 1", "refugium-plan 2", 1),
        c.replacen("make draws", "mak draws", 1),
        c.replacen("plan-id 0000000c", "plan-id 0000000C", 1),
        // ST-PLAN: coin, hot parent, hot holder, hot floor, root numbering, grown letter A, letters, heir parent (hot ?, hot <L>)
        seat1("m/270028h/0h/1h"),
        swap(&full, "hot B 12", "hot E 12"),
        swap(&full, "hot-holder alice", "hot-holder carol"),
        swap(&full, "hot-floor none", "hot-floor 15"),
        swap(&none2, "root 2", "root 3"),
        swap(&none2, "key B", "key A"),
        swap(
            &hotq,
            "hot-parent dave cosigner",
            "hot-parent erin cosigner",
        ),
        swap(
            &swap(&hotq, "role cosigner", "role heir"),
            "hot-parent dave cosigner",
            "hot-parent dave heir",
        ),
        swap(
            &swap(&full, "hot B 12", "hot D 12"),
            "hot-holder alice",
            "hot-holder carol",
        ),
        format!("{c}\nkey C\nperson carol\nrole heir\nmake draws\nseat @2 m/270028h/1h/2h\n"),
    ];
    for (i, plan_text) in cases.iter().enumerate() {
        let e = plan::parse(plan_text.as_bytes()).expect_err("the case is refused by the codec");
        let p = rt.0.join(format!("plan-{i}"));
        std::fs::write(&p, plan_text).unwrap();
        let hb = rt.0.join(format!("hb-{i}"));
        let r = common::run(
            &common::sitting_bin(),
            &["sit", "--plan", s(&p), "--hand-back", s(&hb)],
            "",
            &o,
        );
        // RF-M1: a text plan is refused by `sit` before the codec reads it; `verify` still reads it.
        assert_eq!(r.code, 8, "case {i}: {r:?}");
        assert_eq!(r.err_lines(), [rf_m1(&p)], "case {i}");
        assert!(!hb.exists(), "case {i}");
        assert!(!rt.0.join("refugium-sitting").exists(), "case {i}");
        // `verify` reads the same plan first.
        let r = common::run(
            &common::sitting_bin(),
            &["verify", "--plan", s(&p), "--hand-back", s(&hb)],
            "",
            &o,
        );
        assert_eq!(r.code, 2, "verify case {i}: {r:?}");
        assert_eq!(
            r.err_lines(),
            [format!(
                "mr-sitting: plan {} line {}: {}",
                p.display(),
                e.line,
                e
            )],
            "verify case {i}"
        );
    }
    // `verify` with a hand-back that has one bad line.
    let plan_c = common::fixture("plan-c.txt");
    let bad = "refugium-handback 2\n";
    let e = handback::parse(bad.as_bytes()).expect_err("the codec refuses it");
    let hbp = rt.0.join("bad-handback");
    std::fs::write(&hbp, bad).unwrap();
    let r = common::run(
        &common::sitting_bin(),
        &["verify", "--plan", s(&plan_c), "--hand-back", s(&hbp)],
        "",
        &o,
    );
    assert_eq!(r.code, 2, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: hand-back {} line {}: {}",
            hbp.display(),
            e.line,
            e
        )]
    );
}

const ST_START_01: &str = "a session that did not finish left its plates file: it is now wiped (overwritten, then deleted). That session cannot be resumed: run a sitting's plan again with new draws, or start a kit sitting (kit-seed) again";
const ST_RAM_01: &str = "warning: no RAM-only folder was found (XDG_RUNTIME_DIR is not set): no plates file is written; engrave or write each plate from the screen";

/// §3.5: a plates file left in the runtime folder is overwritten with zeros
/// and unlinked, ST-START-01 first, before any input file is read.
#[test]
fn ms_start_stale_wipe() {
    use std::os::unix::fs::OpenOptionsExt;
    let rt = RuntimeDir::new();
    let stale = rt.0.join("refugium-sitting");
    std::fs::create_dir(&stale).expect("make the stale folder");
    let file = stale.join("plates");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&file)
        .expect("create");
    std::io::Write::write_all(&mut f, &[0xa5u8; 300]).expect("write");
    drop(f);
    let kept = rt.0.join("kept-link");
    std::fs::hard_link(&file, &kept).expect("hard link");
    let (_hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "",
        &common::drive::approval_drive("plan-c.txt"),
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(
        r.err_lines().first().map(String::as_str),
        Some(ST_START_01),
        "{r:?}"
    );
    assert_eq!(
        std::fs::read(&kept).expect("the link"),
        vec![0u8; 300],
        "zeros before the unlink"
    );
    assert!(!stale.exists(), "the folder is gone at the end");
}

/// w1-start-01-untrue-claims (architect-secmn-stops-mr-1206): a stale folder the wipe
/// cannot remove (here a subfolder keeps it) is named by ST-HARD-02, and ST-START-01,
/// which says it is wiped, is not shown (§3.5).
#[test]
fn ms_start_stale_wipe_failed_no_start_01() {
    let rt = RuntimeDir::new();
    let stale = rt.0.join("refugium-sitting");
    std::fs::create_dir_all(stale.join("stuck")).expect("make the stale folders");
    std::fs::write(stale.join("plates"), [0xa5u8; 300]).expect("write");
    let hb = rt.0.join("hb");
    let plan = common::fixture("plan-c.txt");
    let r = common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(&plan), "--hand-back", s(&hb)],
        &common::c_answers(),
        &Opts::wrapped(&rt.0),
    );
    let notempty = std::io::Error::from_raw_os_error(libc::ENOTEMPTY);
    let hard = format!(
        "warning: the plates file could not be wiped ({notempty}): delete {} now",
        stale.display()
    );
    let lines = r.err_lines();
    let _ = std::fs::remove_dir_all(&stale);
    assert_eq!(lines.first(), Some(&hard), "{r:?}");
    assert!(
        !lines.iter().any(|l| l == ST_START_01),
        "no ST-START-01: {r:?}"
    );
}

/// §3.5 M13: no usable runtime folder: ST-RAM-01, ST-PL-01b in place of
/// ST-PL-01, no `refugium-sitting` folder anywhere.
#[test]
fn ms_ram_none_warns() {
    let dir = RuntimeDir::new();
    let o = Opts {
        env: vec![(
            "XDG_STATE_HOME",
            dir.0.join("state").to_str().expect("utf-8").to_owned(),
        )],
        runtime: None,
        wrapped: true,
        memlock_8m: false,
    };
    let (_hb, r) = common::sit_approval_in(
        &dir,
        "plan-c.txt",
        "",
        &common::drive::approval_drive("plan-c.txt"),
        &o,
    );
    assert_eq!(r.code, 0, "{r:?}");
    let lines = r.err_lines();
    // ST-PL-01b belongs to the old plate screen, which the approval route does not have: the
    // warning is what remains of the case.
    let want = [ST_RAM_01.to_owned()];
    assert_eq!(common::in_order(&lines, &want), Ok(()), "{r:?}");
    assert!(!lines.iter().any(|l| l == common::ST_PL_01_C), "{r:?}");
    for p in [
        "/dev/shm/refugium-sitting",
        "/tmp/refugium-sitting",
        "refugium-sitting",
    ] {
        assert!(!std::path::Path::new(p).exists(), "{p} exists");
    }
    assert!(!dir.0.join("refugium-sitting").exists());
}

/// §3.5: SIGTERM while a plate is shown: the folder is gone, ST-END-03,
/// the run ends by SIGTERM (errata E105; was exit 1), no I2.
#[test]
fn ms_sit_wipe_on_sigterm() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let bodies = common::drive::drive(
        &mut p,
        &common::drive::Drive::c().until("Press Enter for 1, or type 2, 3 or 4"),
    );
    // S3 K3 step 6: the RAM folder exists and holds no `plates` entry (ST-PL-21 is withdrawn).
    let dir = rt.0.join("refugium-sitting");
    assert!(dir.exists());
    assert!(!dir.join("plates").exists());
    let hb = rt.0.join("hb");
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    // Errata E105 (R10): after the wipe the run ends by the signal itself.
    assert_eq!(run.code, -1, "{run:?}");
    assert_eq!(run.signal, Some(libc::SIGTERM), "{run:?}");
    assert!(!dir.exists(), "the folder remains");
    assert!(!hb.exists(), "no I2");
    assert_eq!(
        common::before_19(&run.err_lines()),
        Some(common::SI_STOP_A),
        "{run:?}"
    );
}

/// §15 ST-START-06, E-SIT-6: a `hot ?` plan's start screen names the parent
/// by its brought seed's person and role.
#[test]
fn ms_sit_start_screen_hotq() {
    let r = stop_at_start_screen("plan-hotq.txt");
    assert_eq!(r.code, 130, "{r:?}");
    let lines: Vec<String> = r
        .err_lines()
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(
        lines,
        [
            "plan 0000003a on signet: this sitting makes or reads, in this order:",
            "Brought seed (Dave, cosigner)",
            "Phone wallet seed (Dave), from brought seed (Dave, cosigner)",
            ST_SKIP_1,
            ST_SKIP_2,
            common::SI_STOP_A,
            common::ST_END_19,
        ],
        "{r:?}"
    );
}

/// §3.3 item 4, §3.5 Lock, E-SIT-15: ST-FILE-11 and ST-START-11.
#[test]
fn ms_start_unreadable_inputs() {
    let rt = RuntimeDir::new();
    let o = Opts::wrapped(&rt.0);
    let folder = rt.0.join("folder");
    std::fs::create_dir(&folder).unwrap();
    let hb = rt.0.join("hb");
    let r = common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(&folder), "--hand-back", s(&hb)],
        "",
        &o,
    );
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: plan {}: cannot read the file: Is a directory (os error 21)",
            folder.display()
        )],
        "{r:?}"
    );
    let plan_c = common::fixture("plan-c.txt");
    let r = common::run(
        &common::sitting_bin(),
        &["verify", "--plan", s(&plan_c), "--hand-back", s(&folder)],
        "",
        &o,
    );
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: hand-back {}: cannot read the file: Is a directory (os error 21)",
            folder.display()
        )],
        "{r:?}"
    );
    // The lock file a folder.
    let rt2 = RuntimeDir::new();
    let lock = rt2.0.join("refugium-sitting.lock");
    std::fs::create_dir(&lock).unwrap();
    let r = common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(&plan_c), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt2.0),
    );
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: the session lock {} cannot be taken: Is a directory (os error 21)",
            lock.display()
        )],
        "{r:?}"
    );
}

/// ST-LINK-01 (E-SIT-45, E-SIT-46) for `path`, `what` its fill.
fn st_link_01(path: &std::path::Path, what: &str) -> String {
    format!(
        "warning: {} was {what}, and mr-sitting never makes one there: another program or person made it, as an attacker does to make mr-sitting overwrite or delete other files; mr-sitting deleted it without following or opening it, so no other file was changed",
        path.display()
    )
}

/// E-SIT-45: a link at the RAM folder's path is unlinked, never followed:
/// the folder it names keeps its files; ST-LINK-01 then ST-UI-01 first on
/// stderr, one line read; no ST-START-01; exit 0.
#[test]
fn ms_start_stale_link_removed() {
    let rt = RuntimeDir::new();
    let decoy = RuntimeDir::new();
    let precious = decoy.0.join("precious");
    std::fs::write(&precious, b"keep me").expect("write");
    let stale = rt.0.join("refugium-sitting");
    std::os::unix::fs::symlink(&decoy.0, &stale).expect("symlink");
    let (_hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "\n",
        &common::drive::approval_drive("plan-c.txt"),
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(
        std::fs::read(&precious).ok().as_deref(),
        Some(&b"keep me"[..]),
        "the linked folder's file is untouched: {r:?}"
    );
    let lines = r.err_lines();
    let want = st_link_01(&stale, &format!("a link to {}", decoy.0.display()));
    assert_eq!(
        lines.get(..2),
        Some(&[want, ST_UI_01.to_owned()][..]),
        "{r:?}"
    );
    assert!(
        !lines.iter().any(|l| l == ST_START_01),
        "no ST-START-01: {r:?}"
    );
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        std::fs::symlink_metadata(&stale).is_err(),
        "the link is gone"
    );
}

/// E-SIT-45: the end of input at the link's ST-UI-01 is the stop: ST-END-03,
/// exit 1, no start screen; the link is gone and its target untouched.
#[test]
fn ms_start_stale_link_eof() {
    let rt = RuntimeDir::new();
    let decoy = RuntimeDir::new();
    let precious = decoy.0.join("precious");
    std::fs::write(&precious, b"keep me").expect("write");
    let stale = rt.0.join("refugium-sitting");
    std::os::unix::fs::symlink(&decoy.0, &stale).expect("symlink");
    let hb = rt.0.join("hb");
    let plan = common::fixture("plan-c.txt");
    let r = common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(&plan), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(
        std::fs::read(&precious).ok().as_deref(),
        Some(&b"keep me"[..]),
        "the linked folder's file is untouched: {r:?}"
    );
    let want = [
        st_link_01(&stale, &format!("a link to {}", decoy.0.display())),
        ST_UI_01.to_owned(),
        ST_END_03.to_owned(),
        common::ST_END_19.to_owned(),
    ];
    assert_eq!(r.err_lines(), want, "{r:?}");
    assert_eq!(r.code, 2, "{r:?}");
    assert!(
        std::fs::symlink_metadata(&stale).is_err(),
        "the link is gone"
    );
}

/// E-SIT-45: a file (not a folder) at the RAM folder's path is unlinked,
/// never opened: a hard link to it keeps its bytes; ST-LINK-01 with
/// `a file`; no ST-START-01.
#[test]
fn ms_start_stale_file_removed() {
    let rt = RuntimeDir::new();
    let decoy = RuntimeDir::new();
    let precious = decoy.0.join("precious");
    std::fs::write(&precious, b"keep me").expect("write");
    let stale = rt.0.join("refugium-sitting");
    std::fs::hard_link(&precious, &stale).expect("hard link");
    let (_hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "\n",
        &common::drive::approval_drive("plan-c.txt"),
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(
        std::fs::read(&precious).ok().as_deref(),
        Some(&b"keep me"[..]),
        "the other name's bytes are untouched: {r:?}"
    );
    let lines = r.err_lines();
    assert_eq!(
        lines.get(..2),
        Some(&[st_link_01(&stale, "a file"), ST_UI_01.to_owned()][..]),
        "{r:?}"
    );
    assert!(
        !lines.iter().any(|l| l == ST_START_01),
        "no ST-START-01: {r:?}"
    );
    assert_eq!(r.code, 0, "{r:?}");
}

/// E-SIT-45: a link at the lock file's path is unlinked before the lock is
/// taken: a dangling link's target is never created; ST-LINK-01, ST-UI-01.
#[test]
fn ms_start_lock_link_removed() {
    let rt = RuntimeDir::new();
    let decoy = RuntimeDir::new();
    let target = decoy.0.join("made-through-the-link");
    let lock = rt.0.join("refugium-sitting.lock");
    std::os::unix::fs::symlink(&target, &lock).expect("symlink");
    let (_hb, r) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "\n",
        &common::drive::approval_drive("plan-c.txt"),
        &Opts::wrapped(&rt.0),
    );
    assert!(
        std::fs::symlink_metadata(&target).is_err(),
        "nothing is made through the link: {r:?}"
    );
    let want = st_link_01(&lock, &format!("a link to {}", target.display()));
    assert_eq!(
        r.err_lines().get(..2),
        Some(&[want, ST_UI_01.to_owned()][..]),
        "{r:?}"
    );
    assert_eq!(r.code, 0, "{r:?}");
}

/// `sit` on an approval made from `name`, run beside the PD-7 seam with `opts`.
fn sit_on(
    name: &str,
    rt: &RuntimeDir,
    stdin: &str,
    opts: &Opts<'_>,
) -> (std::path::PathBuf, common::Run) {
    let approval = common::approval_fixture(name, &rt.0);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let r = common::run(
        &seam.bin(),
        &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
        stdin,
        opts,
    );
    (approval, r)
}

/// RF-M3: an approval `-3` whose plan has a `record-seed` block.
#[test]
fn ms_sit_record_seed_refused() {
    let rt = RuntimeDir::new();
    let (approval, r) = sit_on("plan-c-rec.txt", &rt, "", &Opts::wrapped(&rt.0));
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: {} has a seat filled from a key record. This version makes or reads every seed in the sitting: approve the Refugium again in Refugium Wallet.",
            approval.display()
        )],
        "{r:?}"
    );
    assert_eq!(r.code, 8, "{r:?}");
}

/// An approval `-3` runs to SI-1; the digest-name refusal and the finalizer check keep their texts.
#[test]
fn ms_sit_approval_v2_accepted_name_checks_kept() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    {
        // The approval route needs a terminal (SI-0): the run is on a pty.
        let seam = common::seam();
        let hb = rt.0.join("hb");
        let mut p = common::Pty::start(
            &seam.bin(),
            &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
            &Opts::wrapped(&rt.0),
        );
        p.wait_for("plan 0000000c on signet: this sitting makes or reads, in this order:");
        let seen = String::from_utf8_lossy(p.bytes()).into_owned();
        assert!(!seen.contains("The authorization does not match"), "{seen}");
    }
    // The name check.
    let other = rt.0.join("renamed.json");
    std::fs::copy(&approval, &other).unwrap();
    let seam = common::seam();
    let hb = rt.0.join("hb2");
    let r = common::run(
        &seam.bin(),
        &["sit", "--plan", s(&other), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(
        r.err_lines(),
        [
            "The authorization does not match its approved filename. Copy the original file with its complete name."
        ],
        "{r:?}"
    );
    assert_eq!(r.code, 8, "{r:?}");
    // The finalizer check: a finalizer that does not answer "ready".
    let seam = common::seam();
    std::fs::write(
        seam.dir().join("mr-finalize-sitting"),
        "#!/bin/sh\n/bin/cat > /dev/null\necho '\"not ready\"'\n",
    )
    .unwrap();
    let hb = rt.0.join("hb3");
    let r = common::run(
        &seam.bin(),
        &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(r.err_lines(), ["Incompatible offline finalizer."], "{r:?}");
    assert_eq!(r.code, 8, "{r:?}");
}

/// RF-M12: the `--hand-back` path exists on the approval route.
#[test]
fn ms_rerun_after_delivery_names_the_files_to_move() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let id = approval
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .unwrap()
        .to_owned();
    let there = rt.0.join("there");
    std::fs::write(&there, "x").unwrap();
    let seam = common::seam();
    let r = common::run(
        &seam.bin(),
        &["sit", "--plan", s(&approval), "--hand-back", s(&there)],
        "",
        &Opts::wrapped(&rt.0),
    );
    assert_eq!(
        r.err_lines(),
        [format!(
            "mr-sitting: {} is the hand-back of an earlier sitting of this approval that reached delivery, and mr-sitting never overwrites one. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file (refugium-result-{id}.json), do not run this sitting again: take that result to Refugium Wallet and keep every plate and paper made in that sitting. Only if neither exists: destroy that sitting's plates and paper of the seeds made in it (a plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup), destroy that sitting's recovery sheet if one was made and delete every photo of it, move every file of that sitting that is still in this folder out of it (refugium-handback-{id}.txt and, if they exist, refugium-result-{id}.json, the refugium-closing-in/out-{id} files and their .kits.json, .holder-kits.json, .creator-check.json), then run this command again.",
            there.display()
        )],
        "{r:?}"
    );
    assert_eq!(r.code, 8, "{r:?}");
    assert!(
        !common::approval_marker(&approval, &rt.0.join("state")).exists(),
        "RF-M12 is checked before the marker"
    );
}

const BANNER_C: &str = "plan 0000000c on signet: this sitting makes or reads, in this order:";

/// OPEN-1 (provisional): the marker cannot be written at `started`. Driven on a pty (the approval
/// route refuses a line terminal).
#[test]
fn ms_marker_write_failure_at_start_warns_and_goes_on() {
    let rt = RuntimeDir::new();
    // `<state>/refugium` is a regular file: making `<state>/refugium/sittings` fails.
    let state = rt.0.join("state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("refugium"), "x").unwrap();
    let mut o = Opts::wrapped(&rt.0);
    o.env = vec![("XDG_STATE_HOME", state.to_str().unwrap().to_owned())];
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let marker = common::approval_marker(&approval, &state);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let args = ["sit", "--plan", s(&approval), "--hand-back", s(&hb)];
    let mut p = common::Pty::start(&seam.bin(), &args, &o);
    p.wait_for(&format!(
        "warning: mr-sitting cannot keep its power-loss note ({}: ",
        marker.display()
    ));
    p.wait_for("): if this computer loses power, the next sitting of this approval cannot tell whether this one delivered.");
    p.wait_for(ST_UI_01);
    p.send("\r");
    p.wait_for(BANNER_C);
    // Inside the TUI end of input cannot be typed: Ctrl-Q then y stops the sitting (130).
    p.send("\x11");
    p.wait_body("ST-Q-01 after Ctrl-Q", |r| crate::tui::has(r, ST_Q_01));
    p.send("y");
    assert_eq!(p.finish(), 130, "{}", String::from_utf8_lossy(p.bytes()));
    // End of input at the warning's prompt (printed before the TUI, canonical mode) is the stop.
    let seam = common::seam();
    let mut q = common::Pty::start(&seam.bin(), &args, &o);
    q.wait_for(ST_UI_01);
    q.send("\x04");
    assert_eq!(q.finish(), 2, "{}", String::from_utf8_lossy(q.bytes()));
    assert!(
        !String::from_utf8_lossy(q.bytes()).contains("this sitting makes or reads"),
        "no SI-1 banner"
    );
}

/// Pm40: every approval route refuses without a terminal (SI-0 kept refusal), before the marker.
#[test]
fn ms_route2_refuses_line_terminal() {
    let rt = RuntimeDir::new();
    let state = rt.0.join("state");
    let mut o = Opts::wrapped(&rt.0);
    o.env = vec![("XDG_STATE_HOME", state.to_str().unwrap().to_owned())];
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    common::write_marker(&approval, &state, &["started", "delivering"]);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let r = common::run(
        &seam.bin(),
        &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
        "\n",
        &o,
    );
    assert_eq!(
        r.err_lines(),
        ["Use a terminal for approved wallet creation and creator-sheet verification."],
        "{r:?}"
    );
    assert_eq!(r.code, 8, "{r:?}");
    assert!(!r.err.contains("Earlier sitting"), "{r:?}");
    assert_eq!(
        std::fs::read_to_string(common::approval_marker(&approval, &state)).unwrap(),
        "started\ndelivering\n",
        "the marker is untouched"
    );
}

/// Q3 (architect-bw-mr2a-cont-1210): a harness run with no `XDG_STATE_HOME` of its own keeps its
/// sitting workspace and marker under its own runtime folder, never the home folder.
#[test]
fn ms_harness_state_dir_is_private() {
    let rt = RuntimeDir::new();
    let opts = Opts {
        env: Vec::new(),
        runtime: Some(&rt.0),
        wrapped: true,
        memlock_8m: false,
    };
    let (_hb, run) = common::sit_approval_in(
        &rt,
        "plan-c.txt",
        "",
        &common::drive::approval_drive("plan-c.txt"),
        &opts,
    );
    assert_eq!(run.code, 0, "{run:?}");
    let names: Vec<String> = std::fs::read_dir(rt.0.join("state/refugium/sittings"))
        .expect("the private state folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let publics = names.iter().filter(|n| n.starts_with("public-")).count();
    let markers = names.iter().filter(|n| n.ends_with(".marker")).count();
    assert_eq!((publics, markers), (1, 1), "{names:?}");
}

/// RF-M1 (spec 3.5 and the SI-0 list): the refusal of a text plan, with `path` as the plan's name.
fn rf_m1(path: &std::path::Path) -> String {
    format!(
        "mr-sitting: plan {} is a text plan: this mr-sitting runs only an approval from Refugium Wallet (refugium-approval-<id>.json). Make the Refugium again in Refugium Wallet, approve it, and start the sitting from there.",
        path.display()
    )
}

/// RF-M2: the refusal of an approval of any format other than `-3`.
fn rf_m2(path: &std::path::Path, format: &str) -> String {
    let says = match format.strip_prefix("refugium-offline-sitting-") {
        Some(n) => format!(
            "refugium-offline-sitting version {n} is not one this release reads (it reads 3)."
        ),
        None => format!(
            "format \"{format}\" is not one this release reads (it reads refugium-offline-sitting-3)."
        ),
    };
    format!(
        "mr-sitting: {}: {says} Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.",
        path.display()
    )
}

/// The approval of fixture `name` with its `format` field replaced by `format`, kept under its own
/// digest name (so the filename check passes and only the format is wrong).
pub(crate) fn approval_with_format(
    name: &str,
    dir: &std::path::Path,
    format: &str,
) -> std::path::PathBuf {
    let made = common::approval_fixture(name, dir);
    let mut v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&made).expect("read")).expect("json");
    v["format"] = serde_json::Value::String(format.to_owned());
    let bytes = serde_json::to_vec(&v).expect("json");
    let path = dir.join(format!(
        "refugium-approval-{}.json",
        common::finalize::sha256_hex(&bytes)
    ));
    std::fs::write(&path, bytes).expect("write");
    path
}

/// `sit` on the file `plan` (no pty, no stdin) in the wrapper.
fn sit_file(rt: &RuntimeDir, plan: &std::path::Path) -> common::Run {
    let hb = rt.0.join("hb");
    common::run(
        &common::sitting_bin(),
        &["sit", "--plan", s(plan), "--hand-back", s(&hb)],
        "",
        &Opts::wrapped(&rt.0),
    )
}

/// R1 (RF-M1): `sit` on a text plan refuses with RF-M1, exit 8, and prints no prompt (no network
/// question first); a text plan that starts with blank lines is refused too, on either network.
#[test]
fn ms_sit_text_plan_refused() {
    for name in ["plan-c.txt", "plan-kc-main.txt"] {
        let rt = RuntimeDir::new();
        let plan = common::fixture(name);
        let r = sit_file(&rt, &plan);
        assert_eq!(r.err_lines(), [rf_m1(&plan)], "{name}: {r:?}");
        assert_eq!(r.code, 8, "{name}: {r:?}");
        assert_eq!(r.out, "", "{name}: {r:?}");
    }
    let rt = RuntimeDir::new();
    let blanks = rt.0.join("blanks.txt");
    let text = std::fs::read_to_string(common::fixture("plan-c.txt")).expect("fixture");
    std::fs::write(&blanks, format!("\n  \n{text}")).expect("write");
    let r = sit_file(&rt, &blanks);
    assert_eq!(r.err_lines(), [rf_m1(&blanks)], "{r:?}");
    assert_eq!(r.code, 8, "{r:?}");
}

/// R2 (RF-M2): an approval `-1` is refused with RF-M2, exit 8, on signet and on main.
#[test]
fn ms_sit_approval_v1_refused() {
    for name in ["plan-c.txt", "plan-kc-main.txt"] {
        let rt = RuntimeDir::new();
        let approval = approval_with_format(name, &rt.0, "refugium-offline-sitting-1");
        let (seam, hb) = (common::seam(), rt.0.join("hb"));
        let r = common::run(
            &seam.bin(),
            &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
            "",
            &Opts::wrapped(&rt.0),
        );
        assert_eq!(
            r.err_lines(),
            [rf_m2(&approval, "refugium-offline-sitting-1")],
            "{name}: {r:?}"
        );
        assert_eq!(r.code, 8, "{name}: {r:?}");
        assert_eq!(r.out, "", "{name}: {r:?}");
    }
}

/// Pm34 (RF-M2): any approval format other than `-3` is refused the same way, exit 8.
#[test]
fn ms_sit_unknown_format_refused() {
    for format in [
        "refugium-offline-sitting-0",
        "refugium-offline-sitting-2",
        "refugium-offline-sitting-10",
        "refugium-offline-sitting",
    ] {
        let rt = RuntimeDir::new();
        let approval = approval_with_format("plan-c.txt", &rt.0, format);
        let (seam, hb) = (common::seam(), rt.0.join("hb"));
        let r = common::run(
            &seam.bin(),
            &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
            "",
            &Opts::wrapped(&rt.0),
        );
        assert_eq!(r.err_lines(), [rf_m2(&approval, format)], "{format}: {r:?}");
        assert_eq!(r.code, 8, "{format}: {r:?}");
    }
}

/// R42 (PARK-3): `verify --plan <text plan>` still runs (its first prompt is ST-V-01) while
/// `sit` on the same text plan gets RF-M1.
#[test]
fn ms_verify_reads_text_plan() {
    let s0 = common::sit_approval("plan-c.txt", "");
    assert_eq!(s0.run.code, 0, "{:?}", s0.run);
    let plan = common::fixture("plan-c.txt");
    let v = common::run(
        &common::sitting_bin(),
        &["verify", "--plan", s(&plan), "--hand-back", s(&s0.hb)],
        "",
        &Opts::wrapped(&s0.rt.0),
    );
    assert!(
        v.err_lines().iter().any(|l| l.starts_with(
            "type the plate as recorded, from the steel or the paper, not from memory: its 12 or 24 words or its ms1 string"
        )),
        "verify asked for a plate: {v:?}"
    );
    assert!(
        !v.err.contains("is a text plan"),
        "verify applies no RF-M1: {v:?}"
    );
    let r = sit_file(&RuntimeDir::new(), &plan);
    assert_eq!(r.err_lines(), [rf_m1(&plan)], "{r:?}");
    assert_eq!(r.code, 8, "{r:?}");
}

/// A refusal of `sit` puts no control character on the terminal, whatever the approval file or its
/// path holds, and a long `format` gives a short line.
#[test]
fn sit_refusal_has_no_control_characters() {
    let refused = |dir: &std::path::Path, rt: &RuntimeDir, format: &str| {
        let approval = approval_with_format("plan-c.txt", dir, format);
        let (seam, hb) = (common::seam(), rt.0.join("hb"));
        let r = common::run(
            &seam.bin(),
            &["sit", "--plan", s(&approval), "--hand-back", s(&hb)],
            "",
            &Opts::wrapped(&rt.0),
        );
        assert_eq!((r.code, r.out.as_str()), (8, ""), "{r:?}");
        let line = r.err.strip_suffix('\n').expect("a line end");
        assert!(!line.chars().any(char::is_control), "{:?}", r.err);
        (approval, line.to_owned())
    };
    let tail = "is not one this release reads (it reads refugium-offline-sitting-3). Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.";
    let rt = RuntimeDir::new();
    let (approval, line) = refused(&rt.0, &rt, "a\u{1b}[2Jb\u{7}c\rd\u{9b}e\nf");
    assert_eq!(
        line,
        format!(
            "mr-sitting: {}: format \"a [2Jb c d e f\" {tail}",
            approval.display()
        )
    );
    // The path is the holder's file name, not the refusal's own text.
    let odd = rt.0.join("a\u{1b}[2Jb");
    std::fs::create_dir(&odd).expect("make the folder");
    let (approval, line) = refused(&odd, &rt, "x");
    assert_eq!(
        line,
        format!(
            "mr-sitting: {}: format \"x\" {tail}",
            approval.display().to_string().replace('\u{1b}', " ")
        )
    );
    let (approval, line) = refused(&rt.0, &rt, &"z".repeat(10_000));
    assert_eq!(
        line,
        format!(
            "mr-sitting: {}: format \"{}...\" {tail}",
            approval.display(),
            "z".repeat(40)
        )
    );
    let digits = format!("refugium-offline-sitting-{}", "7".repeat(10_000));
    let (approval, line) = refused(&rt.0, &rt, &digits);
    assert_eq!(
        line,
        format!(
            "mr-sitting: {}: refugium-offline-sitting version {}... is not one this release reads (it reads 3). Approve the Refugium in the Refugium Wallet that belongs to this mr-sitting, and start the sitting from there.",
            approval.display(),
            "7".repeat(40)
        )
    );
}

/// A finalizer that is ready and refuses every wallet with `why`.
pub fn refusing(why: &str) -> String {
    format!(
        "#!/bin/sh\nif /bin/cat | /bin/grep -q '\"handback\":null'; then echo '\"ready\"'; else echo '{why}' >&2; exit 2; fi\n"
    )
}

/// `sit` on a pty with `seam`'s finalizer, which stops at the trial: exit 8, no question was
/// asked and no note or folder was made. What it said.
pub fn trial_stops(seam: &common::Seam, approval: &std::path::Path, rt: &RuntimeDir) -> String {
    let hb = rt.0.join("hb");
    let mut p = common::Pty::start(
        &seam.bin(),
        &["sit", "--plan", s(approval), "--hand-back", s(&hb)],
        &Opts::wrapped(&rt.0),
    );
    let code = p.finish();
    let said = String::from_utf8_lossy(p.bytes()).replace("\r\n", "\n");
    assert_eq!(code, 8, "{said}");
    for later in [
        "Earlier sitting",
        "this sitting makes or reads",
        "\u{1b}[?1049h",
    ] {
        assert!(!said.contains(later), "{later:?} in {said}");
    }
    assert!(!hb.exists());
    assert!(!common::approval_marker(approval, &rt.0.join("state")).exists());
    assert!(!rt.0.join("state/refugium/sittings").exists());
    said
}

/// E-SIT-91: a wallet that the finalizer refuses is refused before the sitting begins.
#[test]
fn ms_trial_refused_wallet_starts_nothing() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam();
    let finalizer = seam.dir().join("mr-finalize-sitting");
    let text = |why: &str, option: &str| {
        format!(
            "mr-sitting: this approval cannot be made into a wallet, so the sitting does not start. No seed was made and nothing was written. mr-sitting first tries the approval with seeds made up for the test, and mr-finalize-sitting refused:\n{why}\n{option}Change the wallet in Refugium Wallet, approve it again, and run mr-sitting sit with the new approval.\n"
        )
    };
    let why = "mr: this wallet is refused; override: --accept-grown-cosigner";
    std::fs::write(&finalizer, refusing(why)).unwrap();
    let said = trial_stops(&seam, &approval, &rt);
    let option = "An option with -- that this text names cannot be given here. ";
    assert!(said.contains(&text(why, option)), "{said}");
    // A reason that names no option.
    let why = "mr: this wallet is refused";
    std::fs::write(&finalizer, refusing(why)).unwrap();
    let said = trial_stops(&seam, &approval, &rt);
    assert!(said.contains(&text(why, "")), "{said}");
}

/// E-SIT-91: Ctrl-C while the approval is tried is the stop, not a finalizer that failed.
#[test]
fn ms_ctrl_c_in_the_trial_is_the_stop() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam();
    let tried = rt.0.join("tried");
    let script = format!(
        "#!/bin/sh\ntrap 'echo signalled >> {0}' INT\nif /bin/cat | /bin/grep -q '\"handback\":null'; then echo '\"ready\"'; else echo x >> {0}; /bin/sleep 1; echo 'mr: refused' >&2; exit 2; fi\n",
        s(&tried)
    );
    std::fs::write(seam.dir().join("mr-finalize-sitting"), script).unwrap();
    let hb = rt.0.join("hb");
    // `setsid -c`: the pty is the controlling terminal, so that its Ctrl-C is a signal to the
    // programs in its foreground, as in a real one.
    let mut p = common::Pty::start(
        std::path::Path::new("setsid"),
        &[
            "-c",
            s(&seam.bin()),
            "sit",
            "--plan",
            s(&approval),
            "--hand-back",
            s(&hb),
        ],
        &Opts::wrapped(&rt.0),
    );
    let start = std::time::Instant::now();
    while !tried.exists() {
        assert!(start.elapsed().as_secs() < 30, "no trial");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    p.send("\u{3}");
    let _ = p.finish();
    let said = String::from_utf8_lossy(p.bytes()).replace("\r\n", "\n");
    assert_eq!(p.signal(), Some(libc::SIGINT), "{said}");
    assert!(
        said.contains("mr-sitting: the sitting stopped before the wallet was finalized: ")
            && said.contains("close this terminal window now."),
        "{said}"
    );
    for no in ["could not be tried", "cannot be made into a wallet"] {
        assert!(!said.contains(no), "{said}");
    }
    // The finalizer had no signal, and another set of stand-ins is not tried after the stop.
    assert_eq!(std::fs::read_to_string(&tried).unwrap(), "x\n");
    assert!(!hb.exists());
}

fn misfit(why: &str) -> String {
    format!(
        "mr-sitting: this mr-sitting and the mr-finalize-sitting beside it do not fit together, so the sitting does not start. No seed was made and nothing was written. {why} mr-finalize-sitting comes with Refugium Wallet: install the releases of the two that are made for each other, then run this command again. If they are already, report this.\n"
    )
}

/// E-SIT-91: key plates that this mr-sitting does not make are found before any seed is made.
#[test]
fn ms_trial_finds_other_key_plates() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam_with_trial(Box::new(|v| {
        let core = &mut v["core"]["inventory"];
        let mut inventory: serde_json::Value =
            serde_json::from_str(core.as_str().unwrap()).unwrap();
        let plate = inventory[1]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|i| i[2].as_str().unwrap().starts_with("mk1"))
            .expect("a key plate");
        let mut value = plate[2].as_str().unwrap().to_owned();
        let last = if value.ends_with('q') { "p" } else { "q" };
        value.truncate(value.len() - 1);
        plate[2] = format!("{value}{last}").into();
        *core = inventory.to_string().into();
    }));
    let said = trial_stops(&seam, &approval, &rt);
    let why =
        "The key plates of the wallet made for the test are not plates this mr-sitting makes.";
    assert!(said.contains(&misfit(why)), "{said}");
}

/// E-SIT-91: so is an answer about another approval.
#[test]
fn ms_trial_finds_other_records() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam_with_trial(Box::new(|v| v["core"]["approval"] = "another".into()));
    let said = trial_stops(&seam, &approval, &rt);
    assert!(
        said.contains(&misfit("Finalized wallet belongs to another approval.")),
        "{said}"
    );
}
