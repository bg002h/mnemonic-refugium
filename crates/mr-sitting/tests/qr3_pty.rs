//! FIX_walk_qr3_backups_1212 pty rows: W9 here (SI-PHOTO withheld at an 8 MiB lock limit,
//! ST-HARD-18) and W5 (P prints one seed backup, SI-10 names the printer queue); the later PR (W7) adds its rows to this file.

use crate::common;
use crate::tui::has;
use std::path::Path;

fn text(p: &common::Pty) -> String {
    String::from_utf8_lossy(p.bytes()).into_owned()
}

/// Flat text of the body (wrapped lines joined with single spaces).
fn flat(p: &common::Pty) -> String {
    p.term()
        .body()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// From SI-8's prompt to the exit: Enter at SI-8, at SI-9's pause and at SI-10; the exit code.
fn end_run(p: &mut common::Pty) -> i32 {
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    p.send("\r");
    p.wait_body("SI-9", |r| has(r, "Press Enter to continue."));
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    p.send("\r");
    p.finish()
}

/// W9 (SI-PHOTO erratum, ST-HARD-18): at an 8 MiB lock limit without --best-effort-memory,
/// SI-PHOTO's question never shows; ST-HARD-18 does, and Enter goes on to SI-8; no sheet.
#[test]
fn ms_si_photo_withheld_at_8mib_memlock_pty() {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-km.txt", &rt.0);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let mut o = common::Opts::wrapped(&rt.0);
    o.memlock_8m = true;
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
    common::km_to_backups(&mut p, false, "");
    common::drive_backups(
        &mut p,
        "",
        "The recovery sheet is not offered on this computer",
    );
    let shown = flat(&p);
    assert!(
        shown.contains("The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM (")
            && shown.contains("(Resource temporarily unavailable (os error 11)). Every backup is already read back."),
        "{shown}"
    );
    assert!(!text(&p).contains("Type sheet to make it"), "{}", text(&p));
    p.send("\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    assert_eq!(r["receipt"]["creator_sheet"], "none");
}

/// W5 (ST-SW-01b): the TUI record screen of a paper copy offers P; P writes the one-seed page to
/// the RAM folder and shows the viewer line and the secret note; Enter removes it and the record
/// screen returns.
#[test]
fn ms_w1t_record_screen_print_key() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::km_to_backups(&mut p, false, "");
    common::drive_backups(&mut p, "", "P: print this backup");
    let shown = flat(&p);
    assert!(
        shown.contains(
            "Q: view backup (QR, words or text) · P: print this backup · Enter: continue with your copy."
        ),
        "{shown}"
    );
    p.send("p");
    p.wait_body("the viewer line", |r| {
        has(r, "in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.")
    });
    let shown = flat(&p);
    assert!(
        shown.contains("anyone who reads it can restore this seed. The viewer and the printer's own memory can keep a copy")
            && shown.contains("this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists."),
        "{shown}"
    );
    let path = shown
        .split("Open ")
        .nth(1)
        .and_then(|s| s.split(" in a local").next())
        .expect("the page path")
        .to_owned();
    assert!(path.ends_with("seed-backup.html"), "{path}");
    let page = std::fs::read_to_string(&path).expect("the RAM copy of the page");
    assert_eq!(
        page.matches("<svg").count(),
        2,
        "an ms1 QR and a CompactSeedQR"
    );
    p.send("\r");
    p.wait_body("the record screen again", |r| {
        has(r, "P: print this backup")
    });
    assert!(
        !Path::new(&path).exists(),
        "the RAM copy is removed on Enter"
    );
}

/// From SI-8's prompt to the exit like `end_run`, also returning SI-10's screen text (flat).
fn end_run_si10(p: &mut common::Pty) -> (i32, String) {
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    p.send("\r");
    p.wait_body("SI-9", |r| has(r, "Press Enter to continue."));
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    let si10 = flat(p);
    p.send("\r");
    (p.finish(), si10)
}

/// W5 (BW SI-10, E-SIT-72): on the approval -3 route, which shows no ST-W-01, SI-10 names the
/// printer's queue after a seed page was printed (between the result-check line and the "Every
/// backup was read back" line); without a print it does not.
#[test]
fn ms_r2_seed_print_end_screen_names_printer_queue() {
    const LINE: &str =
        "Each seed backup page you printed was removed from this program's memory, but";
    for printed in [true, false] {
        let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
        common::km_to_backups(&mut p, false, "");
        if printed {
            common::drive_backups(&mut p, "", "P: print this backup");
            p.send("p");
            p.wait_body("the viewer line", |r| {
                has(
                    r,
                    "print one page. Close the viewer and press Enter to remove the RAM copy.",
                )
            });
            p.send("\r");
            p.wait_body("the record screen again", |r| {
                has(r, "P: print this backup")
            });
        }
        common::drive_backups_any(
            &mut p,
            "",
            &[
                "Type sheet to make it",
                "The recovery sheet is not offered on this computer",
            ],
        );
        p.send("\r");
        let (code, si10) = end_run_si10(&mut p);
        assert_eq!(code, 0, "{}", text(&p));
        assert_eq!(si10.contains(LINE), printed, "printed {printed}: {si10}");
        if printed {
            assert!(
                si10.contains("which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists")
                    && si10.contains("before you leave this computer."),
                "{si10}"
            );
            let at = |s: &str| {
                si10.find(s)
                    .unwrap_or_else(|| panic!("`{s}` missing: {si10}"))
            };
            assert!(
                at("Write the result check down too") < at(LINE)
                    && at(LINE) < at("Every backup was read back."),
                "the printer line sits between the two: {si10}"
            );
        }
    }
}

/// FIX_mr_print_purge T6, T7: SI-PHOTO's viewer line names the print system's file and the purge,
/// and after a printed recovery sheet SI-10 names it with the purge.
#[test]
fn ms_print_purge_si_photo() {
    let (_rt, _seam, mut p) = common::approval_pty_best_effort("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("sheet\r");
    p.wait_body("the viewer line", |r| {
        has(r, "in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.")
    });
    let shown = flat(&p);
    assert!(
        shown.contains("print one page. Close the viewer and press Enter to remove the RAM copy. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists."),
        "{shown}"
    );
    p.send("\r");
    p.wait_body("the photo prompt", |r| has(r, "Enter the JPEG or PNG path"));
    p.send("\r");
    p.wait_body("a failed read-back", |r| {
        has(r, "The sheet did not read back.")
    });
    p.send("drop\r");
    let (code, si10) = end_run_si10(&mut p);
    assert_eq!(code, 0, "{}", text(&p));
    assert!(
        si10.contains("The recovery sheet you printed was removed from this program's memory, but")
            && si10.contains(
                "then cancel -x <job> (the first word of each line) for each of your jobs it lists before you leave this computer."
            ),
        "{si10}"
    );
}

/// E-SIT-94, E-SIT-62: SIGTERM while the recovery sheet's photo is read and the library does not
/// come back: the stop text says that the memory is not wiped.
#[test]
fn ms_stop_while_a_photo_is_read_says_not_wiped() {
    let (rt, _seam, mut p) = common::approval_pty_best_effort("plan-km.txt");
    let photo = rt.0.join("noise.png");
    common::noise_photo(&photo);
    common::to_si_photo(&mut p, "");
    p.send("sheet\r");
    p.wait_body("the viewer line", |r| {
        has(r, "Close the viewer and press Enter")
    });
    p.send("\r");
    p.wait_body("the photo prompt", |r| has(r, "Enter the JPEG or PNG path"));
    p.send(&format!("{}\r", photo.display()));
    std::thread::sleep(std::time::Duration::from_secs(4));
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let _ = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM));
    let said = text(&p);
    let end = &said[said.rfind("\x1b[?1049l").expect("the full screen is left")..];
    assert!(
        end.contains("the wallet it finalized is not delivered and is never used. mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else."),
        "{end}"
    );
    assert!(!end.contains("are wiped"), "{end}");
}
