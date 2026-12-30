//! W1T §T8: quitting on the TUI (pty rows). Each row reads what a terminal
//! would show (`common::Term`) or the bytes written.

use crate::common;
use crate::tui::has;

const ST_Q_01: &str = "quit the sitting? Nothing is kept: mr-sitting wipes every seed it made or read from its memory and deletes any temporary plates file and print sheet; the seeds it made are never used (a brought seed stays as it was). Destroy any plate or paper copy made in this sitting";
const ENTER: &str = "\r";
const CTRL_C: &str = "\x03";
const CTRL_Q: &str = "\x11";

/// The approval route's sitting of `plan-kc-main.txt` (every backup made), driven up to the screen
/// holding `until`.
fn kc_until(
    until: &str,
) -> (
    common::RuntimeDir,
    common::Seam,
    common::Pty,
    Vec<Vec<String>>,
) {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-kc-main.txt", &rt.0);
    let (seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = common::drive::approval_drive("plan-kc-main.txt").until(until);
    let mut bodies = common::drive::drive(&mut p, &d);
    bodies.push(p.term().body());
    (rt, seam, p, bodies)
}

#[test]
fn ms_w1t_quit_before_handback() {
    // At the first plate check (the wallet is finalized, no backup checked): SI-STOP-B.
    let (rt, _seam, mut p, bodies) = kc_until("written correctly? y = yes");
    p.send(CTRL_C);
    p.wait_body("SI-Q-B after Ctrl-C", |r| has(r, common::SI_Q_B));
    p.send("n");
    p.wait_body("the plate screen as before", |r| {
        has(r, "written correctly? y = yes") && !has(r, common::SI_Q_B)
    });
    p.send(CTRL_Q);
    p.wait_body("SI-Q-B after Ctrl-Q", |r| has(r, common::SI_Q_B));
    p.send("y");
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    let alt_off = out
        .rfind("\x1b[?1049l")
        .unwrap_or_else(|| panic!("no ESC[?1049l in {out:?}"));
    let r = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(
        common::before_19(&r.err_lines()),
        Some(common::SI_STOP_B),
        "{r:?}"
    );
    assert!(
        alt_off
            < out
                .rfind("the sitting stopped before every backup")
                .expect("SI-STOP-B"),
        "{out:?}"
    );
    assert_eq!(code, 130, "{out:?}");
    assert!(
        !rt.0.join("refugium-sitting").exists(),
        "the runtime folder is left"
    );
    assert!(!rt.0.join("hb").exists(), "a hand-back was written");
}

#[test]
fn ms_w1t_sigterm_stops_at_once() {
    let (rt, _seam, mut p, bodies) = kc_until("written correctly? y = yes");
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    let out = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(!out.contains(ST_Q_01), "a quit question: {out:?}");
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(
        common::before_19(&run.err_lines()),
        Some(common::SI_STOP_B),
        "{run:?}"
    );
    // Errata E105 (R10): after the wipe the run ends by SIGTERM itself.
    assert_eq!(code, -1, "{out:?}");
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{out:?}");
    assert!(
        !rt.0.join("refugium-sitting").exists(),
        "the runtime folder is left"
    );
    assert!(!rt.0.join("hb").exists(), "a hand-back was written");
}

#[test]
fn ms_w1t_quit_after_handback() {
    // After delivery the hand-back is written and kept: SI-STOP-C.
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let d = common::drive::approval_drive("plan-c.txt").until("Press Enter to continue.");
    let mut bodies = common::drive::drive(&mut p, &d);
    bodies.push(p.term().body());
    let hb = rt.0.join("hb");
    p.send(CTRL_Q);
    p.wait_body("SI-Q-C", |r| has(r, common::SI_Q_C));
    p.send("y");
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    assert_eq!(
        common::before_19(&run.err_lines()),
        Some(common::SI_STOP_C),
        "{run:?}"
    );
    assert_eq!(code, 130, "{run:?}");
    assert!(hb.exists(), "the hand-back was removed");
}

#[test]
fn ms_w1t_quit_at_start_screen() {
    let (rt, _seam, mut p) = common::approval_pty("plan-c.txt");
    p.wait_tui_or_end();
    p.wait_body("the start screen's SI-SKIP", |r| {
        has(r, "press Enter to make and check every backup")
    });
    p.settle();
    let body = p.term().body();
    p.send(CTRL_Q);
    p.wait_body("ST-Q-01 after Ctrl-Q", |r| has(r, ST_Q_01));
    p.send("y");
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &[body], &[]);
    assert!(
        run.err_lines().iter().any(|l| l == common::SI_STOP_A),
        "no SI-STOP-A: {run:?}"
    );
    assert_eq!(code, 130);
    assert!(!rt.0.join("hb").exists(), "a hand-back was written");
}

const SI0A: &str = "An earlier sitting of this approval did not finish (sitting 1 of this approval on this computer). Its wallet is never used. Destroy every plate and paper of the seeds made in it, if any were made. A plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. If a SeedHammer was connected, run mr-sitting erase-sealed before it leaves your custody. This sitting makes new seeds.";
const SI0B: &str = "An earlier sitting of this approval reached delivery (sitting 1 of this approval on this computer). Keep every plate and paper made in it. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file, do not run this sitting again; take that result to Refugium Wallet. Only if neither exists, destroy that sitting's plates and paper of the seeds made in it, destroy that sitting's recovery sheet if one was made and delete every photo of it, and press Enter to make new seeds; otherwise type stop:";
const SI0C: &str = "This approval was already delivered (sitting 1 of this approval on this computer). Running it again makes a new wallet with new seeds; Refugium Wallet keeps the first one it took. Type again to go on, or press Enter to stop:";
const BANNER: &str = "plan 0000000c on signet: this sitting makes or reads, in this order:";

/// A `sit` of an approval made from `plan-c.txt` whose marker holds `lines`, on a pty.
fn marker_start(lines: &[&str]) -> (common::RuntimeDir, common::Seam, common::Pty) {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    common::write_marker(&approval, &rt.0.join("state"), lines);
    let seam = common::seam();
    let hb = rt.0.join("hb");
    let p = common::Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().unwrap(),
            "--hand-back",
            hb.to_str().unwrap(),
        ],
        &common::Opts::wrapped(&rt.0),
    );
    (rt, seam, p)
}

fn text(p: &common::Pty) -> String {
    String::from_utf8_lossy(p.bytes()).into_owned()
}

/// SI-0a: the last run neither reached `delivering` nor `delivered`.
#[test]
fn ms_unfinished_approval_noticed() {
    let (_rt, _seam, mut p) = marker_start(&["started"]);
    p.wait_for(&format!(
        "Earlier sitting not finished\r\n{SI0A} Press Enter to go on."
    ));
    p.send(ENTER);
    p.wait_for(BANNER);
    assert!(!text(&p).contains("Earlier sitting may have delivered"));
    // A first `started` with a `delivering` line is SI-0b, never SI-0a.
    let (_rt2, _seam2, mut p2) = marker_start(&["started", "delivering"]);
    p2.wait_for("Earlier sitting may have delivered");
    assert!(!text(&p2).contains("Earlier sitting not finished"));
}

/// SI-0b: the last run reached `delivering`; `stop` exits 130.
#[test]
fn ms_delivering_approval_noticed() {
    let (_rt, _seam, mut p) = marker_start(&["started", "delivering"]);
    p.wait_for(&format!("Earlier sitting may have delivered\r\n{SI0B}"));
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(!text(&p).contains(BANNER));
}

/// SI-0c: the last run delivered (paired with `ms_unfinished_approval_noticed`).
#[test]
fn ms_delivered_approval_shows_si0c() {
    let (_rt, _seam, mut p) = marker_start(&["started", "delivering", "delivered"]);
    p.wait_for(&format!("Already delivered\r\n{SI0C}"));
    let seen = text(&p);
    assert!(!seen.contains("Earlier sitting not finished"), "{seen}");
    assert!(
        !seen.contains("Earlier sitting may have delivered"),
        "{seen}"
    );
}

/// SI-0c: `again` (any case, trimmed) goes on; Enter exits 130; anything else repeats the question.
#[test]
fn ms_si0c_again_goes_on_enter_stops() {
    let lines = ["started", "delivering", "delivered"];
    let (_rt, _seam, mut p) = marker_start(&lines);
    p.wait_for(SI0C);
    p.send("yes\r");
    p.wait_for(SI0C);
    p.send("  AgAiN \r");
    p.wait_for(BANNER);
    let (_rt2, _seam2, mut q) = marker_start(&lines);
    q.wait_for(SI0C);
    q.send(ENTER);
    assert_eq!(q.finish(), 130, "{}", text(&q));
    assert!(!text(&q).contains(BANNER));
}

const KEEP: &str = "Sitting 1 of this approval on this computer delivered: keep its plates and paper. This notice is only about the later sitting 2.";
const SECOND_RUN: [&str; 4] = ["started", "delivering", "delivered", "started"];

/// 4.6: started, delivering, delivered, started is SI-0a with the keep line; never SI-0c.
#[test]
fn ms_marker_second_run_after_delivery() {
    let (_rt, _seam, mut p) = marker_start(&SECOND_RUN);
    p.wait_for("Earlier sitting not finished");
    p.wait_for(&format!("{KEEP} Press Enter to go on."));
    assert!(!text(&p).contains("Already delivered"));
}

/// SI-0b ends with the keep line when an earlier run delivered.
#[test]
fn ms_marker_second_delivering_run_ends_with_keep_line() {
    let mut lines = SECOND_RUN.to_vec();
    lines.push("delivering");
    let (_rt, _seam, mut p) = marker_start(&lines);
    p.wait_for("Earlier sitting may have delivered");
    p.wait_for(&format!("otherwise type stop: {KEEP}"));
}

// ---- MR-1 group B: start, SI-SKIP, SI-2 (spec SI-1 to SI-4) ----

fn skip_line(net: &str) -> String {
    format!(
        "This is a {net} test sitting. You may skip making and checking backups: this wallet then has no checked backup, and Refugium Wallet marks every seat \"skipped (test network)\". Type skip to skip them, or press Enter to make and check every backup."
    )
}

const BLANKS: &str = "Each kit above gets its seed backups, its Refugium card and its key plates (mk1), made and checked in this sitting, on paper or steel. Have enough blank paper or steel plates for all of them before you go on. If you do not, type stop now: no seed has been made yet.";
const RF_M9: &str = "mr-sitting: stopped before any seed was made: nothing is kept. Run the sitting again from the same approval when you have the blanks. If the wallet is not what you want, change it in Refugium Wallet and approve it again first.";

/// SI-SKIP is offered on signet, testnet and regtest, each with its own network name.
#[test]
fn ms_start_skip_offered_on_test_networks() {
    for (name, net) in [
        ("plan-c.txt", "signet"),
        ("plan-c-testnet.txt", "testnet"),
        ("plan-c-regtest.txt", "regtest"),
    ] {
        let (_rt, _seam, mut p) = common::approval_pty(name);
        p.wait_body("SI-SKIP", |r| has(r, &skip_line(net)));
    }
}

/// SI-SKIP is absent on main (paired with `ms_start_skip_offered_on_test_networks`).
#[test]
fn ms_start_no_skip_on_main() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-c-main.txt");
    p.wait_body("ST-UI-01 on main", |r| has(r, "press Enter to go on"));
    assert!(
        !has(&p.term().body(), "test sitting"),
        "{:?}",
        p.term().body()
    );
    assert!(!text(&p).contains("Type skip to skip them"));
}

/// SI-SKIP: `skip` (any case, trimmed) sets the skip; Enter does not; anything else repeats.
#[test]
fn ms_skip_offer_other_input_repeats() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-c.txt");
    p.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    p.send("yes\r");
    p.wait_body("SI-SKIP again", |r| {
        r.join(" ").matches("Type skip to skip them").count() == 2
    });
    p.send("\r");
    // Enter (and `yes`) did not set the skip: SI-2's blanks line is shown.
    p.wait_body("SI-2 blanks line", |r| has(r, BLANKS));
    let (_rt2, _seam2, mut q) = common::approval_pty("plan-c.txt");
    q.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    q.send("  SkIp \r");
    q.wait_body("SI-2 review", |r| has(r, "Approval SHA-256"));
    assert!(
        !has(&q.term().body(), BLANKS),
        "the skip hides the blanks line"
    );
}

/// SI-1: the banner and the plan list; no ST-START-12 record-seat line.
#[test]
fn ms_start_banner_lists_plan_without_record_seats() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-c.txt");
    p.wait_body("the banner", |r| has(r, BANNER));
    p.wait_body("the list", |r| has(r, "Seed C (Bob, cosigner)"));
    assert!(!has(&p.term().body(), "not seen here"), "no ST-START-12");
}

/// SI-2: the blanks line (not under the skip); `stop` there prints RF-M9 and exits 130; the next
/// run of the approval then says that this one did not finish.
#[test]
fn ms_blanks_line_and_stop_before_any_seed() {
    let (rt, _seam, mut p) = common::approval_pty("plan-c.txt");
    p.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    p.send("\r");
    p.wait_body("SI-2 blanks line", |r| has(r, BLANKS));
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(text(&p).contains(RF_M9), "{}", text(&p));
    let approval = common::approval_in(&rt.0);
    let (_seam3, mut next) = common::approval_pty_at(&rt, &approval);
    next.wait_for(&format!("{SI0A} Press Enter to go on."));
    // `stop` is also taken under the skip, where the blanks line is not shown.
    let (_rt2, _seam2, mut q) = common::approval_pty("plan-c.txt");
    q.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    q.send("skip\r");
    q.wait_body("SI-2 review", |r| has(r, SI_2_ASK));
    q.send("stop\r");
    assert_eq!(q.finish(), 130, "{}", text(&q));
    assert!(!text(&q).contains(BLANKS));
    assert!(text(&q).contains(RF_M9), "{}", text(&q));
}

/// The question that ends the review.
const SI_2_ASK: &str = "Read above who can spend this wallet (PgUp if it is not on this screen). Type stop to end the sitting here, or press Enter to go on.";

/// E-SIT-91: the review says in words who can spend, before the policy's text.
#[test]
fn ms_review_says_who_can_spend() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    p.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    p.send("\r");
    p.wait_body("SI-2 blanks line", |r| has(r, BLANKS));
    p.settle();
    let t = p.term().body().join(" ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let want = "Who can spend this wallet, and when: - Refuge 0: the seed Dave brings and the seed Erin brings together, any time If that is not what you want, type stop at the end of this review: no seed has been made yet. Then change the wallet in Refugium Wallet and approve it again. Policy: \"test policy\"";
    assert!(t.contains(want), "{t}");
    // The question where `stop` is taken comes last.
    let ask = t.find(SI_2_ASK).expect("the question");
    assert!(t.find("Approval SHA-256").is_some_and(|at| at < ask), "{t}");
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(text(&p).contains(RF_M9), "{}", text(&p));
}

/// SI-3: the tip check runs when backups are skipped (DS-6).
#[test]
fn ms_tip_check_runs_when_backups_skipped() {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture_policy(
        "plan-c.txt",
        &rt.0,
        "template wsh(and_v(v:pk(@0),after(900000)))",
    );
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_body("SI-SKIP", |r| has(r, &skip_line("signet")));
    p.send("skip\r");
    p.wait_body("B3 (D11)", |r| {
        has(
            r,
            "Is this today's block height and date? Press Enter if yes, or e to change them.",
        )
    });
}

/// DS-8: a brought seed gets no ST-PL-12 question on the approval route.
#[test]
fn ms_brought_seed_always_gets_item() {
    let (_rt, _seam, mut p) = crate::sit_brought::r2_brought("plan-k.txt");
    let words = common::k_words();
    let (first, rest) = words.split_once(' ').unwrap();
    p.send(first);
    p.wait_screen("brought word echoed before Enter", |rows| {
        rows.iter()
            .any(|line| line.split_whitespace().any(|w| w == first))
    });
    p.send(&format!(" {rest}\r"));
    p.send("\r");
    p.wait_body("the letter line", |r| has(r, "its letter is K"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "passphrase"));
    p.send("\r");
    p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("the screen after the keys", |r| {
        has(r, "Press Enter to check the wallet.")
    });
    assert!(
        !text(&p).contains("Engrave a new plate for it"),
        "{}",
        text(&p)
    );
}

/// `plan-k.txt` on the approval route, from SI-SKIP (`skip` typed or Enter) through the brought
/// seed and the hold after SI-FP: the finalizer (SI-5) runs next.
fn to_finalize(p: &mut common::Pty, skip: bool) {
    p.wait_body("SI-SKIP", |r| has(r, "test sitting"));
    p.send(if skip { "skip\r" } else { "\r" });
    // With the skip taken SI-2's blanks line is not shown; the review's last line is.
    p.wait_body("SI-2", |r| {
        has(
            r,
            if skip {
                "Approval SHA-256"
            } else {
                "no seed has been made yet"
            },
        )
    });
    p.send("\r");
    p.wait_body("the brought seed's words", |r| has(r, "Seed words or ms1"));
    p.send(&format!("{}\r", common::k_words()));
    p.send("\r");
    p.wait_body("the letter line", |r| has(r, "its letter is K"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "passphrase"));
    p.send("\r");
    p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
}

/// The digest `Wallet <digest> is finalized.` names, from a screen's rows.
fn finalized_digest(rows: &[String]) -> Option<String> {
    let all = rows.join(" ");
    let at = all.find(" is finalized.")?;
    let digest = all[..at].rsplit("Wallet ").next()?;
    Some(digest.to_owned())
}

const SI5_TAIL: &str = " is finalized. It is delivered only after every backup is checked.";
const SI5_TAIL_SKIP: &str =
    " is finalized. It is delivered after the wallet check (backups skipped: test network).";
const SI5_REMOVED: [&str; 8] = [
    "ALL SEEDS CHECKED",
    "SEED CHECKS PENDING",
    "HAND-BACK FILE WRITTEN",
    "All seeds checked.",
    "Some seed checks remain pending.",
    "Hand-back written",
    "Public export pending",
    "Check its recovery material here.",
];

/// SI-5: the heading, the text (with and without the skip) and one pause, "Press Enter to check
/// the wallet."; the legacy banners are gone; a finalization failure ends with exit 2.
#[test]
fn ms_finalize_screen_text_and_single_pause() {
    for (skip, tail) in [(false, SI5_TAIL), (true, SI5_TAIL_SKIP)] {
        let (_rt, _seam, mut p) = common::approval_pty("plan-k.txt");
        to_finalize(&mut p, skip);
        p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
        let rows = p.term().body();
        assert!(
            has(&p.term().used(), "Finalize the approved wallet"),
            "{rows:#?}"
        );
        let digest = finalized_digest(&rows).expect("a Wallet <digest> line");
        assert!(
            !digest.is_empty() && !digest.contains(' ') && digest != "<digest>",
            "{rows:#?}"
        );
        assert!(has(&rows, &format!("Wallet {digest}{tail}")), "{rows:#?}");
        for gone in SI5_REMOVED {
            assert!(!text(&p).contains(gone), "{gone}: {}", text(&p));
        }
        // One pause: a single Enter reaches the wallet check, which asks for nothing.
        p.send("\r");
        p.wait_screen("SI-6 heading", |r| has(r, "Check the finalized wallet"));
        p.wait_body("SI-6 result with no further Enter", |r| {
            has(r, "Wallet check passed")
        });
    }
    // A finalization failure keeps "Wallet finalization stopped. <e>" and exits 2.
    let (_rt, _seam, mut p) = common::approval_pty_mutating(
        "plan-k.txt",
        Box::new(|v| v["core"]["approval"] = serde_json::json!("another")),
    );
    to_finalize(&mut p, false);
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(
        text(&p).contains("Wallet finalization stopped. "),
        "{}",
        text(&p)
    );
    // E-SIT-92: then what to do next, the stop text and the window line, in this order.
    let t = text(&p);
    let mut at = t.find("Wallet finalization stopped. ").unwrap_or(0);
    for next in [
        "If the reason above names a file or a disk, mend that and run a new sitting of this approval. If a new sitting stops here again for another reason, the approval cannot be made into a wallet: change the wallet in Refugium Wallet, approve it again, and use the new approval.",
        common::SI_STOP_A,
        common::ST_END_19,
    ] {
        at += t[at..]
            .find(next)
            .unwrap_or_else(|| panic!("no {next}: {t}"));
    }
}

/// The workspace's `handback.txt` under the run's state folder (SI-5 writes it there).
fn workspace_handback(rt: &common::RuntimeDir) -> Option<std::path::PathBuf> {
    let dir = rt.0.join("state/refugium/sittings");
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join("handback.txt"))
        .find(|p| p.is_file())
}

/// SI-5 and SI-9: the hand-back is written once into the workspace, every `verified` no, and the
/// `--hand-back` path stays empty until delivery.
#[test]
fn ms_handback_written_once_to_workspace_until_delivery() {
    use std::os::unix::fs::MetadataExt;
    let (rt, _seam, mut p) = common::approval_pty("plan-k.txt");
    to_finalize(&mut p, false);
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    let hb = workspace_handback(&rt).expect("handback.txt in the workspace");
    let first = std::fs::metadata(&hb).expect("meta");
    let bytes = std::fs::read_to_string(&hb).expect("read");
    assert!(bytes.lines().any(|l| l.trim() == "verified no"), "{bytes}");
    assert!(
        !bytes.lines().any(|l| l.trim() == "verified yes"),
        "a verified yes: {bytes}"
    );
    assert!(
        !rt.0.join("hb").exists(),
        "the --hand-back path was written at SI-5"
    );
    p.send("\r");
    p.wait_body("SI-6 result", |r| has(r, "Wallet check passed"));
    let later = std::fs::metadata(&hb).expect("meta");
    assert_eq!(
        (first.ino(), first.mtime(), first.mtime_nsec()),
        (later.ino(), later.mtime(), later.mtime_nsec()),
        "the hand-back was written again"
    );
    assert_eq!(std::fs::read_to_string(&hb).expect("read"), bytes);
    assert!(
        !rt.0.join("hb").exists(),
        "written at the --hand-back path before delivery"
    );
}

const SI6_PASS: &str = "Wallet check passed: the seeds made and typed in tonight rebuild this wallet. Next, every backup is made and read back against them.";
const SI6_SKIP: &str = "Wallet check passed on tonight's seeds. No backup is made: this test wallet cannot be recovered.";
const SI6_FAIL_A: &str = "Offline wallet verification failed. No verified kits are available.";
const SI6_FAIL_B: &str = "Nothing is delivered from this sitting. Stop it, and run the sitting again from the same approval.";
const SI6_CARD_DIFFERS: &str = "The finalized wallet card does not match the card supplied for its check. If this happens again, the finalizing program is at fault: do not run the sitting again; report it.";
const SI_STOP_B: &str = "mr-sitting: the sitting stopped before every backup was checked: the wallet it finalized is not delivered and is never used. The seeds and passphrases are wiped from mr-sitting's memory. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. Then run the sitting again from the same approval (new draws make new seeds)";

/// SI-6: the pass text (no skip), the pass text (skip), and the fail texts, then SI-STOP-B with
/// exit 2 after Enter (RF-M10).
#[test]
fn ms_wallet_check_pass_skip_and_fail_texts() {
    for (skip, want, other) in [(false, SI6_PASS, SI6_SKIP), (true, SI6_SKIP, SI6_PASS)] {
        let (_rt, _seam, mut p) = common::approval_pty("plan-k.txt");
        to_finalize(&mut p, skip);
        p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
        p.send("\r");
        p.wait_body("SI-6 result", |r| has(r, want));
        assert!(!has(&p.term().body(), other), "{:#?}", p.term().body());
    }
    let (_rt, _seam, mut p) = common::approval_pty_mutating(
        "plan-k.txt",
        Box::new(|v| v["core"]["closing"] = serde_json::json!("not a closing file")),
    );
    to_finalize(&mut p, false);
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\r");
    p.wait_body("the fail texts", |r| {
        has(r, SI6_FAIL_A) && has(r, SI6_FAIL_B)
    });
    assert!(!text(&p).contains("Wallet check passed"), "{}", text(&p));
    p.send("\r");
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(
        !_rt.0.join("hb").exists(),
        "a failed check delivered the hand-back"
    );
}

/// MR-1 R6 (SI-WORDS, group D part): with the skip taken, after the wallet check each seed's
/// words are shown once, under "Seed <L> (<person>), not backed up"; no backup question is
/// asked. The receipt part of the row (`test_network_skip`, every item skipped) is group F's.
#[test]
fn ms_skip_shows_words_once_and_receipt_marks_items() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-k.txt");
    to_finalize(&mut p, true);
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\r");
    p.wait_body("SI-6 result", |r| has(r, SI6_SKIP));
    p.send("\r");
    p.wait_body("SI-WORDS", |r| {
        has(r, "These are seed K's words, shown once. To load a test signer later, write them down now; nothing checks them. Press Enter to go on.")
    });
    assert!(
        has(&p.term().body(), "not backed up"),
        "{:#?}",
        p.term().body()
    );
    let words = common::k_words();
    let first = words.split(' ').next().unwrap_or_default().to_owned();
    assert!(has(&p.term().body(), &first), "{:#?}", p.term().body());
    assert!(
        !text(&p).contains("This wallet needs") && !text(&p).contains("Paper or steel?"),
        "no backup question on the skip: {}",
        text(&p)
    );
    let body = p.term().body();
    assert_eq!(
        body.iter()
            .filter(|l| l.contains("These are seed K's words"))
            .count(),
        1,
        "shown once on the screen: {body:#?}"
    );
}

// ---------------------------------------------------------------------------------------------
// MR-1 groups E and F: SI-PHOTO, SI-8, SI-9, SI-10 and the stops, on `plan-km.txt` (two brought
// seeds, K for Dave the creator and B for Erin the heir). The approval route refuses a line
// terminal, so every full-run row is a pty row.

const SI_STOP_A: &str = "mr-sitting: the sitting stopped before the wallet was finalized: the seeds and passphrases are wiped from mr-sitting's memory, nothing is kept, and no backup was made yet. Run the sitting again from the same approval (new draws make new seeds)";
const SI_STOP_C: &str = "mr-sitting: the sitting stopped after the wallet was delivered: keep every backup made in it. The seeds and passphrases are wiped from mr-sitting's memory";
const SI8_LINE: &str = "Refuge 0: seed K (Dave) and seed B (Erin) together, any time.";
const END_FULL: &str = "Every backup was read back. In Refugium Wallet, open the wallet. At your leisure, load each signing device and register it; Refugium Wallet says which backup each device is loaded from. Each kit's notes are printed from Refugium Wallet (Print kit notes): add them to the kits (beside a sealed bag, never inside it) before handing them over.";
const END_SKIP: &str = "Backups were skipped on this test network. The seeds are wiped before the wallet is delivered: a seed whose words you did not write down is gone. Send this wallet test coins only.";
const PHOTO_FAILED: &str = "The sheet did not read back. Type a to try again, or drop to keep no sheet (delete it as above):";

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

fn marker_lines(rt: &common::RuntimeDir) -> Vec<String> {
    let m = common::approval_marker(&common::approval_in(&rt.0), &rt.0.join("state"));
    std::fs::read_to_string(m)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Pm18 (SI-PHOTO, DS-19): Enter is no; `sheet` prints with SI-PHOTO's viewer line; a failed
/// read-back asks "a" or "drop", and `drop` keeps no sheet; the sheet's hash is H (the result's
/// `core` hash).
#[test]
fn ms_creator_sheet_default_no_and_failed_readback() {
    let (rt, _seam, mut p) = common::approval_pty_best_effort("plan-km.txt");
    common::to_si_photo(&mut p, "");
    assert!(has(
        &p.term().body(),
        "Type sheet to make it, or press Enter for no:"
    ));
    p.send("other\r");
    p.settle();
    assert!(
        text(&p)
            .matches("Type sheet to make it, or press Enter for no:")
            .count()
            >= 2,
        "other input repeats the question"
    );
    p.send("\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    assert_eq!(r["receipt"]["creator_sheet"], "none", "Enter is no");
    assert!(
        !common::files_under(&rt.0)
            .iter()
            .any(|f| f.contains("creator-check")),
        "no creator receipt without a sheet"
    );

    let (rt, _seam, mut p) = common::approval_pty_best_effort("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("sheet\r");
    p.wait_body("the viewer line", |r| {
        has(r, "in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.")
    });
    let shown = flat(&p);
    assert!(!shown.contains("Fit the whole page"), "{shown}");
    let path = shown
        .split("Open ")
        .nth(1)
        .and_then(|s| s.split(" in a local").next())
        .expect("the sheet path")
        .to_owned();
    let page = std::fs::read_to_string(&path).expect("the RAM copy of the sheet");
    p.send("\r");
    p.wait_body("the photo prompt", |r| has(r, "Enter the JPEG or PNG path"));
    p.send("\r");
    p.wait_body("a failed read-back", |r| has(r, PHOTO_FAILED));
    p.send("a\r");
    p.wait_body("the sheet again", |r| has(r, "Private recovery sheet"));
    p.send("\r");
    p.wait_body("the photo prompt", |r| has(r, "Enter the JPEG or PNG path"));
    p.send("\r");
    p.wait_body("a failed read-back", |r| has(r, PHOTO_FAILED));
    p.send("drop\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    assert_eq!(
        r["receipt"]["creator_sheet"], "none",
        "a failed read-back keeps no sheet"
    );
    assert!(
        !common::files_under(&rt.0)
            .iter()
            .any(|f| f.contains("creator-check")),
        "no creator receipt after a dropped sheet"
    );
    let h = common::finalize::sha256_hex(r["core"].to_string().as_bytes());
    assert!(
        page.contains(&h),
        "the sheet carries H = sha256(core) = {h}"
    );
}

/// Pm19 (SI-8): the heading, the text, one line per path in kit order, and one SI-PASS warning
/// per seed with a passphrase.
#[test]
fn ms_recovery_table_lines_and_passphrase_warning() {
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "pw");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    let f = flat(&p);
    let line = format!("{SI8_LINE} Restored from: Dave's kit and Erin's kit together.");
    let pass = "Seed K has a passphrase. No backup holds it: Dave keeps it apart from the kit. Without it, seed K's backups restore nothing.";
    let at = |s: &str| f.find(s).unwrap_or_else(|| panic!("`{s}` missing in {f}"));
    assert!(
        at("Who can recover what")
            < at(
                "Each line is one way to spend, and the kits that restore it if this computer is gone."
            )
    );
    assert!(at("gone.") < at(&line), "{f}");
    assert!(at(&line) < at(pass), "{f}");
    assert!(at(pass) < at("Press Enter to deliver the wallet."), "{f}");
    assert!(!f.contains("Seed B has a passphrase"), "{f}");
    p.send("\r");
    p.wait_body("SI-9", |r| has(r, "Press Enter to continue."));
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    p.send("\r");
    assert_eq!(p.finish(), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    let rec = &r["receipt"]["recovery"][0];
    assert_eq!(rec["holders"], serde_json::json!(["Dave", "Erin"]));
    assert_eq!(rec["restorable"], true);
    assert_eq!(rec["refuge"], "Refuge 0");
    let pass = |l: &str| {
        r["receipt"]["seeds"]
            .as_array()
            .expect("seeds")
            .iter()
            .find(|s| s["letter"] == l)
            .map(|s| s["passphrase"].clone())
    };
    assert_eq!(pass("K"), Some(serde_json::json!("set")));
    assert_eq!(pass("B"), Some(serde_json::json!("none")));
}

/// Pm20 (SI-8): a path with `restorable` false (a kit-builder fault: no kit holds the card)
/// prints the refusal, then SI-STOP-B with exit 2, and nothing is delivered.
#[test]
fn ms_unrestorable_path_stops_delivery() {
    let (rt, _seam, mut p) = common::approval_pty_mutating(
        "plan-km.txt",
        Box::new(|v| {
            let inv: serde_json::Value =
                serde_json::from_str(v["core"]["inventory"].as_str().expect("inventory"))
                    .expect("json");
            let items: Vec<serde_json::Value> = inv[1]
                .as_array()
                .expect("items")
                .iter()
                .filter(|i| !i[2].as_str().unwrap_or_default().starts_with("mr1"))
                .cloned()
                .collect();
            v["core"]["inventory"] =
                serde_json::json!(serde_json::json!([inv[0], items, inv[2]]).to_string());
        }),
    );
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("the refusal", |r| {
        has(r, "This sitting cannot show a full backup for Refuge 0:")
            && has(r, "Nothing is delivered.")
    });
    assert!(
        !flat(&p).contains("Press Enter to deliver the wallet."),
        "{}",
        flat(&p)
    );
    p.send("\r");
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(
        common::delivered_result(&rt.0).is_none(),
        "a result file was delivered"
    );
    assert!(
        !marker_lines(&rt).iter().any(|l| l == "delivering"),
        "{:?}",
        marker_lines(&rt)
    );
}

/// Pm21 (SI-9, 4.5): the marker reads started, delivering, delivered; the side files are the
/// hand-back, closing-in and closing-out, `.kits.json` and `.holder-kits.json` (no `.backups.json`,
/// no `.creator-check.json` without a sheet); `later` leaves `delivering` as the last line.
#[test]
fn ms_delivery_marker_order_side_files() {
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    assert_eq!(marker_lines(&rt), ["started", "delivering", "delivered"]);
    let files = common::files_under(&rt.0);
    let top: Vec<&String> = files.iter().filter(|f| !f.contains('/')).collect();
    for want in [
        ".kits.json",
        ".holder-kits.json",
        "closing-out-",
        "closing-in-",
        "hb",
    ] {
        assert!(
            top.iter().any(|f| f.contains(want)),
            "{want} missing: {files:?}"
        );
    }
    assert!(
        !files
            .iter()
            .any(|f| f.contains("backups.json") || f.contains("creator-check")),
        "{files:?}"
    );
    // `later`: a conflicting file at the destination makes the transfer pend.
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    let id = common::approval_in(&rt.0)
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .expect("id")
        .to_owned();
    std::fs::write(
        rt.0.join(format!("refugium-result-{id}.json")),
        "in the way",
    )
    .expect("write");
    p.send("\r");
    p.wait_body("pending", |r| has(r, "Public transfer pending"));
    assert_eq!(
        marker_lines(&rt),
        ["started", "delivering"],
        "delivering is written before any byte"
    );
    p.send("later\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    p.send("\r");
    assert_eq!(p.finish(), 0, "{}", text(&p));
    assert_eq!(
        marker_lines(&rt),
        ["started", "delivering"],
        "later never reaches delivered"
    );
}

/// Pm22 (SI-10): the end texts with and without the skip, exit 0.
#[test]
fn ms_end_screen_texts_with_and_without_skip() {
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    p.send("\r");
    p.wait_body("SI-9", |r| {
        has(
            r,
            "Public wallet result and verification receipts delivered.",
        )
    });
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    let f = flat(&p);
    assert!(f.starts_with("Result check for the desktop: "), "{f}");
    assert!(
        f.contains("Keep this screen open until the desktop shows the wallet."),
        "{f}"
    );
    assert!(f.contains("Write the result check down too, if this screen may close before the desktop shows the wallet."), "{f}");
    assert!(f.contains(END_FULL) && !f.contains(END_SKIP), "{f}");
    p.send("\r");
    assert_eq!(p.finish(), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    assert_eq!(r["receipt"]["test_network_skip"], false);

    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::km_to_backups(&mut p, true, "");
    common::enter_until(&mut p, "Who can recover what");
    let f = flat(&p);
    assert!(
        f.contains(&format!(
            "{SI8_LINE} Restored from: not checked (backups skipped on a test network)."
        )),
        "{f}"
    );
    p.send("\r");
    p.wait_body("SI-9", |r| {
        has(
            r,
            "Public wallet result and verification receipts delivered.",
        )
    });
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    let f = flat(&p);
    assert!(f.contains(END_SKIP) && !f.contains(END_FULL), "{f}");
    p.send("\r");
    assert_eq!(p.finish(), 0, "{}", text(&p));
    let r = common::delivered_result(&rt.0).expect("a result file");
    let rc = &r["receipt"];
    assert_eq!(rc["test_network_skip"], true);
    assert_eq!(
        rc["recovery"][0]["restorable"], false,
        "nothing is restorable under the skip"
    );
    assert!(
        rc["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["state"] == "skipped-test-network")
    );
}

/// Pm23 (RF-M11): SI-STOP-A, B and C by stage with the exit codes: a signal ends before SI-5 (A)
/// and after delivery (C) with the signal's own end; a typed stop at SI-8 is B with exit 130.
#[test]
fn ms_stop_texts_by_stage_and_exit_codes() {
    let kill = |p: &common::Pty| unsafe {
        libc::kill(p.pid() as i32, libc::SIGTERM);
    };
    // A: the letter line of the first seed, before SI-5.
    let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    p.wait_body("SI-SKIP", |r| has(r, "test sitting"));
    p.send("\r");
    p.wait_body("SI-2", |r| has(r, "no seed has been made yet"));
    p.send("\r");
    p.wait_body("words", |r| has(r, "Seed words or ms1"));
    p.send(&format!("{}\r\r", common::k_words()));
    p.wait_body("letter", |r| has(r, "its letter is K"));
    kill(&p);
    let _ = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM));
    assert!(text(&p).contains(SI_STOP_A), "A: {}", text(&p));
    assert!(!text(&p).contains(SI_STOP_B) && !text(&p).contains(SI_STOP_C));
    // B: a typed stop at SI-8.
    let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    p.send(CTRL_C);
    p.wait_body("the quit question", |r| has(r, "quit the sitting?"));
    p.send("y\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "B: {}", text(&p));
    // C: a signal at SI-10, after delivery.
    let (_rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    p.send("\r");
    p.wait_body("SI-9", |r| has(r, "Press Enter to continue."));
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    kill(&p);
    let _ = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM));
    assert!(text(&p).contains(SI_STOP_C), "C: {}", text(&p));
    assert!(!text(&p).contains(SI_STOP_A) && !text(&p).contains(SI_STOP_B));
}

/// Pm37 (OPEN-1): when the marker path is replaced by a folder before `delivering`, delivery
/// writes no byte, prints the refusal and SI-STOP-B (exit 2); a `delivered` write failure prints
/// the warning and still reaches SI-10.
#[test]
fn ms_marker_delivering_failure_holds_delivery() {
    let swap = |rt: &common::RuntimeDir| {
        let m = common::approval_marker(&common::approval_in(&rt.0), &rt.0.join("state"));
        std::fs::remove_file(&m).expect("remove the marker");
        std::fs::create_dir(&m).expect("a folder at the marker path");
        m
    };
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    let m = swap(&rt);
    p.send("\r");
    p.wait_body("the refusal", |r| {
        has(r, "mr-sitting: cannot write the power-loss note (")
            && has(r, "so nothing is delivered.")
    });
    assert!(flat(&p).contains(&m.display().to_string()), "{}", flat(&p));
    p.send("\r");
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(
        common::delivered_result(&rt.0).is_none(),
        "a result file was delivered"
    );
    let ws: Vec<String> = common::files_under(&rt.0.join("state/refugium/sittings"));
    assert!(
        !ws.iter().any(|f| f.contains("refugium-result-")),
        "no byte of the result file in the workspace: {ws:?}"
    );

    // `delivered`: made to pend once (a file in the way), the marker swapped while it pends.
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    let id = common::approval_in(&rt.0)
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .expect("id")
        .to_owned();
    let way = rt.0.join(format!("refugium-result-{id}.json"));
    std::fs::write(&way, "in the way").expect("write");
    p.send("\r");
    p.wait_body("pending", |r| has(r, "Public transfer pending"));
    std::fs::remove_file(&way).expect("clear");
    let m = swap(&rt);
    p.send("\r");
    p.wait_body("the warning", |r| {
        has(r, "warning: mr-sitting cannot keep its power-loss note (")
            && has(
                r,
                "a later sitting of this approval will say this one may have delivered.",
            )
    });
    assert!(flat(&p).contains(&m.display().to_string()), "{}", flat(&p));
    assert!(has(
        &p.term().body(),
        "Public wallet result and verification receipts delivered."
    ));
    p.send("\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    p.send("\r");
    assert_eq!(p.finish(), 0, "{}", text(&p));
}

/// Pm45 (SI-9, s1 I-1): from the `delivering` line on, a stop shows SI-STOP-C (keep every
/// backup), never SI-STOP-B: at "Public transfer pending" itself (typed stop, exit 130) and
/// after `later` at SI-10 (signal). The marker's last line stays `delivering`.
#[test]
fn ms_stop_after_delivering_marker_keeps_backups() {
    let pending = |rt: &common::RuntimeDir, p: &mut common::Pty| {
        p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
        let id = common::approval_in(&rt.0)
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix("refugium-approval-"))
            .and_then(|n| n.strip_suffix(".json"))
            .expect("id")
            .to_owned();
        std::fs::write(
            rt.0.join(format!("refugium-result-{id}.json")),
            "in the way",
        )
        .expect("write");
        p.send("\r");
        p.wait_body("pending", |r| has(r, "Public transfer pending"));
    };
    // A typed stop at the pending prompt.
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    pending(&rt, &mut p);
    p.send(CTRL_C);
    p.wait_body("the quit question", |r| has(r, "quit the sitting?"));
    p.send("y\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(
        text(&p).contains(SI_STOP_C) && !text(&p).contains(SI_STOP_B),
        "pending: {}",
        text(&p)
    );
    assert_eq!(marker_lines(&rt), ["started", "delivering"]);
    // `later`, SI-10 shown, then a signal.
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    pending(&rt, &mut p);
    p.send("later\r");
    p.wait_body("SI-10", |r| has(r, "Write the result check down too"));
    unsafe {
        libc::kill(p.pid() as i32, libc::SIGTERM);
    }
    let _ = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM));
    assert!(
        text(&p).contains(SI_STOP_C) && !text(&p).contains(SI_STOP_B),
        "later: {}",
        text(&p)
    );
    assert_eq!(marker_lines(&rt), ["started", "delivering"]);
}

/// Pm47 (SI-9, r2 I1): the result could not be saved (a different file at its path in the
/// workspace) after the `delivering` line: no result is kept, so a stop at "Public transfer
/// pending" shows SI-STOP-B (destroy), never SI-STOP-C. The marker's last line stays `delivering`.
#[test]
fn ms_stop_after_failed_save_destroys_backups() {
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    p.wait_body("SI-8", |r| has(r, "Press Enter to deliver the wallet."));
    let id = common::approval_in(&rt.0)
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("refugium-approval-"))
        .and_then(|n| n.strip_suffix(".json"))
        .expect("id")
        .to_owned();
    let work = std::fs::read_dir(rt.0.join("state/refugium/sittings"))
        .expect("workspaces")
        .flatten()
        .map(|e| e.path())
        .find(|d| {
            d.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("public-"))
        })
        .expect("the workspace");
    std::fs::write(
        work.join(format!("refugium-result-{id}.json")),
        "in the way",
    )
    .expect("write");
    p.send("\r");
    p.wait_body("pending", |r| has(r, "Public transfer pending"));
    p.send(CTRL_C);
    p.wait_body("the quit question", |r| has(r, "quit the sitting?"));
    p.send("y\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(
        text(&p).contains(SI_STOP_B) && !text(&p).contains(SI_STOP_C),
        "failed save: {}",
        text(&p)
    );
    assert_eq!(marker_lines(&rt), ["started", "delivering"]);
}

/// Pm46 (SI-PASS, s1 I-2): plan-root (root 1 grows seeds B and D), `skip`: a root with a
/// passphrase gets its own SI-PASS line (no backup holds it; without it the root's plate regrows
/// no seed); a root without one gets none.
#[test]
fn ms_root_passphrase_warning_si_pass() {
    let line = "Root 1 has a passphrase. No backup holds it: Alice keeps it apart from the kit. Without it, root 1's plate regrows no seed.";
    for pass in ["rootpw", ""] {
        let (_rt, _seam, mut p) = common::approval_pty("plan-root.txt");
        p.wait_body("SI-SKIP", |r| has(r, "test sitting"));
        p.send("skip\r");
        p.wait_body("SI-2", |r| has(r, "Approval SHA-256"));
        p.send("\r");
        p.wait_body("the draw method", |r| {
            has(r, "how are this seed's random bits drawn?")
        });
        p.send("3\r");
        p.wait_body("the coin flips", |r| has(r, "coin flips (H or T)"));
        p.send(&format!("{}\r", common::root_coins()));
        p.send("\r");
        p.wait_body("the root passphrase", |r| {
            has(r, "Use a BIP39 passphrase with this seed?")
        });
        if pass.is_empty() {
            p.send("\r");
        } else {
            p.settle();
            p.send("y");
            p.wait_body("the passphrase line", |r| {
                has(r, "Type your seed passphrase now")
            });
            p.send(&format!("{pass}\r"));
            p.wait_body("the confirmation", |r| has(r, "the same passphrase again:"));
            p.send(&format!("{pass}\r"));
        }
        common::enter_until(&mut p, "Press Enter to deliver the wallet.");
        let f = flat(&p);
        assert_eq!(f.contains(line), !pass.is_empty(), "pass {pass:?}: {f}");
        assert!(!f.contains("Seed B has a passphrase"), "{f}");
        assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    }
}

/// R3: no `refugium-result-*.json` exists anywhere after a stop at the first read-back of SI-7.
#[test]
fn ms_offline_no_result_file_before_backups_checked() {
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::km_to_backups(&mut p, false, "");
    common::drive_backups(&mut p, "", "type it from the paper");
    p.send(CTRL_C);
    p.wait_body("the quit question", |r| has(r, "quit the sitting?"));
    p.send("y\r");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    let files = common::files_under(&rt.0);
    assert!(
        !files.iter().any(|f| f.contains("refugium-result-")),
        "a result file exists before the backups were checked: {files:?}"
    );
}

/// Pm41 (SI-5, finalizer answer): the finalizer's `refuges` and `executors` are recomputed from
/// `core.card`; a seat list that differs, or a missing list, stops the finalization with "The
/// offline finalizer returned invalid public records.", exit 2, no hand-back in the workspace and
/// no result file anywhere. The honest answer's `refuges` and `executors` reach no result file.
#[test]
fn ms_finalizer_refuges_must_match_card() {
    type Mutate = Box<dyn Fn(&mut serde_json::Value) + Send>;
    let mutates: Vec<(&str, Mutate)> = vec![
        (
            "seats differ",
            Box::new(|v| {
                *v.pointer_mut("/refuges/0/paths/0/seats")
                    .expect("existing seats") = serde_json::json!([7, 8])
            }),
        ),
        (
            "quorum differs",
            Box::new(|v| {
                let n = v
                    .pointer("/refuges/0/paths/0/opens")
                    .expect("existing opens")
                    .clone();
                v["refuges"][0]["paths"][0]["opens"] = if n == serde_json::json!("never") {
                    serde_json::json!({"time_lock": 9})
                } else {
                    serde_json::json!("never")
                };
            }),
        ),
        (
            "no executors",
            Box::new(|v| {
                v.as_object_mut()
                    .expect("answer")
                    .remove("executors")
                    .expect("existing executors");
            }),
        ),
        (
            "no refuges",
            Box::new(|v| {
                v.as_object_mut()
                    .expect("answer")
                    .remove("refuges")
                    .expect("existing refuges");
            }),
        ),
    ];
    for (what, m) in mutates {
        let (rt, _seam, mut p) = common::approval_pty_mutating("plan-k.txt", m);
        to_finalize(&mut p, false);
        assert_eq!(p.finish(), 2, "{what}: {}", text(&p));
        assert!(
            text(&p).contains(
                "Wallet finalization stopped. The offline finalizer returned invalid public records."
            ),
            "{what}: {}",
            text(&p)
        );
        assert!(
            workspace_handback(&rt).is_none(),
            "{what}: a hand-back was written"
        );
        let files = common::files_under(&rt.0);
        assert!(
            !files.iter().any(|f| f.contains("refugium-result-")),
            "{what}: {files:?}"
        );
    }
    let (rt, _seam, mut p) = common::approval_pty("plan-km.txt");
    common::to_si_photo(&mut p, "");
    p.send("\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    let r = std::fs::read_to_string(
        std::fs::read_dir(&rt.0)
            .expect("dir")
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.to_string_lossy().contains("refugium-result-")
                    && p.extension().is_some_and(|e| e == "json")
            })
            .expect("a result file"),
    )
    .expect("read");
    assert!(
        !r.contains("\"refuges\"") && !r.contains("\"executors\""),
        "{r}"
    );
}

/// Another wallet's valid mr1 (tests/closing.rs:834, mr-codec test data).
const OTHER_MR1: &str =
    "mr1pz4vaqcxee2gq06nwep3s8tpk0tl2fxy6nz56stc9hqx5n0wjkqq5s9u93v9fg9jn6pw7vjcm9vsvukepjfgj7qu";

type Inv = (String, Vec<(String, String, String)>, Vec<String>);

/// Runs plan-k to the SI-6 result with every finalizer answer through `m`; returns the pty after
/// SI-5's Enter.
fn to_check(m: common::finalize::Mutate) -> (common::RuntimeDir, common::Pty) {
    let (rt, _seam, mut p) = common::approval_pty_mutating("plan-k.txt", m);
    to_finalize(&mut p, false);
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\r");
    std::mem::forget(_seam);
    (rt, p)
}

/// SI-6 checks the whole ordered card in the result against the closing input.
/// SI-5 builds the public summary from string parts only. A different result
/// array must never be marked checked or delivered.
#[test]
fn ms_r2_wallet_check_requires_the_exact_result_card() {
    let (rt, mut p) = to_check(Box::new(|v| {
        let card = v["core"]["card"].as_array_mut().expect("result card");
        assert!(!card.is_empty());
        card.push(serde_json::Value::Null);
    }));
    p.wait_body("SI-6 result", |r| {
        (has(r, SI6_CARD_DIFFERS) && has(r, SI6_FAIL_A) && has(r, SI6_FAIL_B)) || has(r, SI6_PASS)
    });
    let body = p.term().body();
    for t in [SI6_CARD_DIFFERS, SI6_FAIL_A, SI6_FAIL_B] {
        assert!(has(&body, t), "{t}\n{}", text(&p));
    }
    assert!(!text(&p).contains("Wallet check passed"), "{}", text(&p));
    p.send(ENTER);
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(!rt.0.join("hb").exists(), "unexpected hand-back");
    assert!(
        !common::files_under(&rt.0)
            .iter()
            .any(|p| p.contains("refugium-result-"))
    );
}

/// REPLACE the ten kits_inventory_* names: each corrupt kit inventory from the finalizer is
/// refused on route 2: the two refusal texts, exit 2, SI-STOP-B, nothing delivered.
#[test]
fn ms_r2_kit_inventory_refused() {
    type Edit = fn(&mut Inv);
    let cases: [(&str, Edit); 9] = [
        ("binding", |i| i.0 = "0".repeat(64)),
        ("another wallet's mr1", |i| {
            let k = i.1[0].0.clone();
            i.1.push((
                k,
                "Refugium card (mr1) part 1 of 1".into(),
                OTHER_MR1.into(),
            ));
        }),
        ("a key plate the wallet did not make", |i| {
            let k = i.1[0].0.clone();
            i.1.push((
                k,
                "Key plate (mk1) seat 0 part 1 of 1".into(),
                "mk1qqqqqqqqqqqqqqqqqqqqqqqq".into(),
            ));
        }),
        ("an md1 the wallet did not make", |i| {
            let k = i.1[0].0.clone();
            i.1.push((
                k,
                "Descriptor (md1)".into(),
                "md1pqqqqqqqqqqqqqqqqqqqqqqq".into(),
            ));
        }),
        ("an unreadable plan", |i| i.2 = vec!["not a plan".into()]),
        ("an empty list", |i| i.1.clear()),
        ("an empty field", |i| i.1[0].0 = String::new()),
        ("a control character", |i| i.1[0].1.push('\u{7}')),
        ("a value of no known kind", |i| i.1[0].2 = "wallet K".into()),
    ];
    for (name, edit) in cases {
        let m: common::finalize::Mutate = Box::new(move |v| {
            let s = v["core"]["inventory"]
                .as_str()
                .expect("an inventory string");
            let mut inv: Inv = serde_json::from_str(s).expect("inventory");
            edit(&mut inv);
            v["core"]["inventory"] = serde_json::json!(serde_json::to_string(&inv).expect("json"));
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("SI-6 pass", |r| has(r, SI6_PASS));
        p.send("\r");
        let code = p.finish();
        let t = text(&p);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains("This kit inventory could not be matched to the wallet. The sitting cannot continue. No physical checks will be reported to the desktop."), "{name}: {t}");
        assert!(
            flat.contains("The finalized kit inventory cannot be read. Kit preparation stopped."),
            "{name}: {t}"
        );
        assert_eq!(code, 2, "{name}: {t}");
        assert!(t.contains(SI_STOP_B), "{name}: {t}");
        assert!(!rt.0.join("hb").exists(), "{name}: delivered");
    }
}

/// REPLACE ms_sit_closing_ready_fail and the wide_check seat names (ST-W-08 (b) on route 2): the
/// finalizer's I8 for plan-c loses its key record for seat @0, so the card decodes but seat @0 is
/// filled by nothing: the ST-W-08 line and the SI-6 fail texts, Enter, exit 2, SI-STOP-B, the I8
/// renamed `.failed`, the I9 `result pass` false, nothing delivered.
#[test]
fn ms_r2_wallet_check_seat_mismatch() {
    let m: common::finalize::Mutate = Box::new(|v| {
        if let Some(s) = v["core"]["closing"].as_str() {
            let mut c = mr_codec::sitting::closing::parse_i8(s.as_bytes()).expect("i8");
            assert!(!c.records.is_empty(), "plan-c's I8 has a key record: {c:?}");
            c.records.clear();
            let t = String::from_utf8(mr_codec::sitting::closing::write_i8(&c)).expect("utf-8");
            v["core"]["closing"] = serde_json::json!(t);
        }
    });
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let seam = common::seam_with(Some(m));
    let hb = rt.0.join("hb");
    let mut p = common::Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &common::Opts::wrapped(&rt.0),
    );
    p.wait_tui_or_end();
    let _ = common::drive::drive(
        &mut p,
        &common::drive::approval_drive("plan-c.txt").until(SI6_FAIL_B),
    );
    let body = p.term().body().join(" ");
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("ERROR! Seat @0 is filled by no seed of this sitting and by no key record typed in mr-gui!"),
        "{flat}"
    );
    assert!(flat.contains(SI6_FAIL_A), "{flat}");
    assert!(!text(&p).contains("Wallet check passed"), "{}", text(&p));
    p.send("\r");
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(!hb.exists(), "a failed check delivered the hand-back");
    let ws = std::fs::read_dir(rt.0.join("state/refugium/sittings"))
        .expect("sittings")
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("public-"))
        })
        .expect("workspace");
    assert!(ws.join("closing-in.txt.failed").is_file());
    assert!(!ws.join("closing-in.txt").exists());
    let i9 = mr_codec::sitting::closing::parse_i9(
        &std::fs::read(ws.join("closing-out.txt")).expect("i9"),
    )
    .expect("parse i9");
    assert!(!i9.pass, "{i9:?}");
}

/// The one-card kit plan of `record` with `digest` (tests/closing.rs:957-961 grammar).
fn plan(record: &str, digest: &str) -> String {
    format!(
        "refugium-kit-payload 1\nset 0123456789abcdef\npayload 1 of 1\ndigest {digest}\nrecords 1\ncard 1 mr1\nrecord {record}\nend\n"
    )
}

fn digest(record: &str) -> String {
    mr_codec::sitting::sealed::format_hash(&mr_codec::sitting::sealed::public_data_hash(
        &[record],
        false,
    ))
}

fn public(i: &Inv) -> Vec<String> {
    i.1.iter()
        .map(|(_, _, v)| v.clone())
        .filter(|v| ["mk1", "mr1", "md1"].iter().any(|p| v.starts_with(p)))
        .collect()
}

/// REPLACE kits_inventory_refuses_a_plan_whose_digest_does_not_match and
/// kits_inventory_accepts_a_plan_whose_digest_matches on route 2: plan-k's one public value (its
/// card) in a one-card plan; a wrong digest is refused (the two texts, exit 2); the right one is
/// taken (the backups list opens, no refusal text).
#[test]
fn ms_r2_kit_inventory_plan_digest() {
    for right in [false, true] {
        let m: common::finalize::Mutate = Box::new(move |v| {
            let s = v["core"]["inventory"]
                .as_str()
                .expect("an inventory string");
            let mut inv: Inv = serde_json::from_str(s).expect("inventory");
            let pubv = public(&inv);
            let first = pubv
                .iter()
                .find(|v| v.starts_with("mr1"))
                .expect("a card")
                .clone();
            let mut kept = false;
            inv.1.retain(|(_, _, v)| {
                let public = ["mk1", "mr1", "md1"].iter().any(|p| v.starts_with(p));
                if !public {
                    return true;
                }
                if *v == first && !kept {
                    kept = true;
                    return true;
                }
                false
            });
            let pubv = public(&inv);
            assert_eq!(pubv.len(), 1, "{pubv:?}");
            let card = pubv[0].clone();
            let good = digest(&card);
            let digest = if right {
                good
            } else {
                let flip = if good.starts_with('0') { "1" } else { "0" };
                format!("{flip}{}", &good[1..])
            };
            inv.2 = vec![plan(&card, &digest)];
            v["core"]["inventory"] = serde_json::json!(serde_json::to_string(&inv).expect("json"));
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("SI-6 pass", |r| has(r, SI6_PASS));
        p.send("\r");
        if right {
            p.wait_body("the backups list", |r| has(r, "backups, listed by kit"));
            let t = text(&p);
            assert!(
                !t.contains("This kit inventory could not be matched"),
                "{t}"
            );
            continue;
        }
        let code = p.finish();
        let t = text(&p);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("This kit inventory could not be matched to the wallet."),
            "{t}"
        );
        assert!(
            flat.contains("The finalized kit inventory cannot be read. Kit preparation stopped."),
            "{t}"
        );
        assert_eq!(code, 2, "{t}");
        assert!(!rt.0.join("hb").exists());
    }
}

/// REPLACE ms_w1t_closing_hot_mismatch on route 2: the finalizer's I8 for plan-k (no phone
/// wallet) given `arg` lines is refused by load (closing.rs:176-177, ArgNoHot): its text, the two
/// SI-6 fail texts, no pass text, exit 2 with SI-STOP-B, no hand-back.
#[test]
fn ms_r2_closing_hot_mismatch() {
    let m: common::finalize::Mutate = Box::new(|v| {
        if let Some(s) = v["core"]["closing"].as_str() {
            let mut c = mr_codec::sitting::closing::parse_i8(s.as_bytes()).expect("i8");
            assert!(c.args.is_empty(), "plan-k has no phone wallet: {c:?}");
            c.args = vec!["verify".to_owned(), "x".to_owned()];
            let t = String::from_utf8(mr_codec::sitting::closing::write_i8(&c)).expect("utf-8");
            v["core"]["closing"] = serde_json::json!(t);
        }
    });
    let (rt, mut p) = to_check(m);
    p.wait_body("the fail texts", |r| {
        has(r, SI6_FAIL_A) && has(r, SI6_FAIL_B)
    });
    let flat = p
        .term()
        .body()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        flat.contains(
            "holds a phone wallet check, but this sitting's hand-back has no phone wallet"
        ),
        "{flat}"
    );
    assert!(!flat.contains("Wallet check passed"), "{flat}");
    p.send("\r");
    assert_eq!(p.finish(), 2, "{}", text(&p));
    assert!(text(&p).contains(SI_STOP_B), "{}", text(&p));
    assert!(!rt.0.join("hb").exists());
}

/// RED row (review s2): the finalizer's I8 must be this plan's and this hand-back's. Each field of
/// `closing::load`'s binding (plan-id, plan-sha256, network, handback-sha256) changed in the
/// finalizer's I8 is refused: its text, the two SI-6 fail texts, no pass text, exit 2 with
/// SI-STOP-B, no hand-back.
#[test]
fn ms_r2_closing_i8_binding_refused() {
    type Edit = fn(&mut mr_codec::sitting::closing::ClosingIn);
    let cases: [(&str, &str, Edit); 5] = [
        (
            "seat collision",
            "fills seat @4 from a key record typed in mr-gui",
            |c| {
                let record = include_str!("fixtures/w2-hot-vectors.txt")
                    .lines()
                    .find_map(|l| l.strip_prefix("REC0 @0="))
                    .unwrap();
                c.records.push(format!("@4={record}"));
            },
        ),
        ("plan-id", "is not this plan's: its plan-id differs", |c| {
            c.plan_id = "ffffffff".to_owned()
        }),
        (
            "plan-sha256",
            "is not this plan's: its plan-sha256 differs",
            |c| c.plan_sha256 = "0".repeat(64),
        ),
        ("network", "is not this plan's: its network differs", |c| {
            c.network = "regtest".to_owned()
        }),
        (
            "handback-sha256",
            "was made from another hand-back than the one this sitting wrote last",
            |c| c.handback_sha256 = "0".repeat(64),
        ),
    ];
    for (name, want, edit) in cases {
        let m: common::finalize::Mutate = Box::new(move |v| {
            if let Some(s) = v["core"]["closing"].as_str() {
                let mut c = mr_codec::sitting::closing::parse_i8(s.as_bytes()).expect("i8");
                edit(&mut c);
                let t = String::from_utf8(mr_codec::sitting::closing::write_i8(&c)).expect("utf-8");
                v["core"]["closing"] = serde_json::json!(t);
            }
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("the fail texts", |r| {
            has(r, SI6_FAIL_A) && has(r, SI6_FAIL_B)
        });
        let flat = p
            .term()
            .body()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(flat.contains(want), "{name}: {flat}");
        assert!(!flat.contains("Wallet check passed"), "{name}: {flat}");
        p.send("\r");
        assert_eq!(p.finish(), 2, "{name}: {}", text(&p));
        assert!(text(&p).contains(SI_STOP_B), "{name}: {}", text(&p));
        assert!(!rt.0.join("hb").exists(), "{name}");
    }
}

/// The (0, 0) md1 card strings of `cards` on signet.
fn md1(cards: &[String]) -> Vec<String> {
    let card = mr_codec::chunked::decode_strings(cards, mr_codec::Network::Signet).expect("a card");
    card.md1_00().expect("md1").strings
}

/// REPLACE kits_inventory_refuses_another_wallets_md1 and
/// kits_inventory_accepts_the_wallets_own_card_key_plates_and_md1 on route 2
/// (backups.rs:110-132, :170): plan-k's inventory (plans emptied) plus one md1 item. Another
/// wallet's md1 (checksum correct) is refused: the two texts, exit 2, no hand-back. The wallet's
/// own md1 is taken: the backups list opens with no refusal text.
#[test]
fn ms_r2_kit_inventory_md1() {
    const OTHER: &str = "mr1pq2qzz3cjppatmxgqpqsgqpsfxh9q62f2p0nr6z9ddu2t08vknx6jst3uqj3t3dtvvke9h";
    for own in [false, true] {
        let m: common::finalize::Mutate = Box::new(move |v| {
            let s = v["core"]["inventory"]
                .as_str()
                .expect("an inventory string");
            let c = v["core"]["closing"].as_str().expect("a closing string");
            let i8 = mr_codec::sitting::closing::parse_i8(c.as_bytes()).expect("i8");
            let mut inv: Inv = serde_json::from_str(s).expect("inventory");
            let mine = if own {
                md1(&i8.cards)
            } else {
                md1(&[OTHER.to_owned()])
            };
            assert!(!mine.is_empty());
            assert_ne!(md1(&i8.cards), md1(&[OTHER.to_owned()]), "two wallets");
            let kit = inv.1[0].0.clone();
            for (i, d) in mine.iter().enumerate() {
                inv.1
                    .push((kit.clone(), format!("Descriptor part {}", i + 1), d.clone()));
            }
            inv.2 = Vec::new();
            v["core"]["inventory"] = serde_json::json!(serde_json::to_string(&inv).expect("json"));
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("SI-6 pass", |r| has(r, SI6_PASS));
        p.send("\r");
        if own {
            p.wait_body("the backups list", |r| has(r, "· Key plate (mk1) seat"));
            let t = text(&p);
            assert!(
                !t.contains("This kit inventory could not be matched"),
                "{t}"
            );
            continue;
        }
        let code = p.finish();
        let t = text(&p);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("This kit inventory could not be matched to the wallet."),
            "{t}"
        );
        assert!(
            flat.contains("The finalized kit inventory cannot be read. Kit preparation stopped."),
            "{t}"
        );
        assert_eq!(code, 2, "{t}");
        assert!(!rt.0.join("hb").exists());
    }
}

/// BW 4.1 `receipt_states` (architect-skip-capability-1212): an mr-sitting from before D28 takes an
/// approval that carries the key (it reads only the keys it knows), runs the sitting to delivery,
/// binds the result to that approval's digest, and writes every item "verified" (no skip).
#[test]
fn ms_approval_with_receipt_states_is_taken() {
    let rt = common::RuntimeDir::new();
    let made = common::approval_fixture("plan-km.txt", &rt.0);
    let mut v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&made).expect("read")).expect("json");
    std::fs::remove_file(&made).expect("remove the plain approval");
    v["receipt_states"] =
        serde_json::json!(["verified", "printed-not-read-back", "skipped-test-network"]);
    let bytes = serde_json::to_vec(&v).expect("json");
    let id = common::finalize::sha256_hex(&bytes);
    let approval = rt.0.join(format!("refugium-approval-{id}.json"));
    std::fs::write(&approval, bytes).expect("write");
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    common::to_si_photo(&mut p, "");
    p.send("\r");
    assert_eq!(end_run(&mut p), 0, "{}", text(&p));
    let result = common::delivered_result(&rt.0).expect("a delivered result");
    assert_eq!(result["core"]["approval"], serde_json::json!(id));
    let items = result["receipt"]["items"].as_array().expect("items");
    assert!(!items.is_empty());
    assert!(items.iter().all(|i| i["state"] == "verified"), "{items:?}");
}

/// The key plate of one seat of the inventory, made again from its key card
/// as `edit` leaves it: its items' strings replaced.
fn plate_again(inv: &mut Inv, edit: fn(&mut mk_codec::KeyCard)) {
    let is = |label: &str, seat: &str| label.starts_with(&format!("Key plate (mk1) seat {seat} "));
    let (kit, label, _) = inv
        .1
        .iter()
        .find(|(_, l, _)| l.starts_with("Key plate (mk1) seat "))
        .expect("a key plate")
        .clone();
    let seat = label
        .trim_start_matches("Key plate (mk1) seat ")
        .split(' ')
        .next()
        .expect("a seat")
        .to_owned();
    let at = inv
        .1
        .iter()
        .position(|(k, l, _)| *k == kit && is(l, &seat))
        .expect("the plate");
    let strings: Vec<String> = inv
        .1
        .iter()
        .filter(|(k, l, _)| *k == kit && is(l, &seat))
        .map(|(_, _, v)| v.clone())
        .collect();
    inv.1.retain(|(k, l, _)| !(*k == kit && is(l, &seat)));
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let mut card = mk_codec::decode(&refs).expect("the plate reads");
    edit(&mut card);
    let made = mk_codec::encode(&card).expect("mk1");
    assert_ne!(made, strings, "another plate");
    let n = made.len();
    for (i, s) in made.into_iter().enumerate() {
        let label = format!("Key plate (mk1) seat {seat} part {} of {n}", i + 1);
        inv.1.insert(at + i, (kit.clone(), label, s));
    }
}

/// The closing check takes a kit's key plate that names no wallet (`mr
/// create` offers it for every seat) when its key is the wallet's own, and
/// refuses a plate of another key, as before.
#[test]
fn sitting_inventory_takes_untied_plate() {
    for own in [true, false] {
        let m: common::finalize::Mutate = Box::new(move |v| {
            let s = v["core"]["inventory"]
                .as_str()
                .expect("an inventory string");
            let mut inv: Inv = serde_json::from_str(s).expect("inventory");
            plate_again(&mut inv, |c| {
                assert!(
                    !c.wallet_ties.is_empty(),
                    "the kit's plate names the wallet"
                );
                c.wallet_ties = Vec::new();
            });
            if !own {
                // A key of nobody here: the same card with another chain code.
                plate_again(&mut inv, |c| {
                    c.xpub.chain_code = [7; 32].into();
                });
            }
            inv.2 = Vec::new();
            v["core"]["inventory"] = serde_json::json!(serde_json::to_string(&inv).expect("json"));
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("SI-6 pass", |r| has(r, SI6_PASS));
        p.send("\r");
        if own {
            p.wait_body("the backups list", |r| has(r, "· Key plate (mk1) seat"));
            let t = text(&p);
            assert!(
                !t.contains("This kit inventory could not be matched"),
                "{t}"
            );
            continue;
        }
        let code = p.finish();
        let t = text(&p);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("This kit inventory could not be matched to the wallet."),
            "{t}"
        );
        assert_eq!(code, 2, "{t}");
        assert!(!rt.0.join("hb").exists());
    }
}

/// A kit holds the whole tied card of a key or the whole untied one. Strings of
/// both, or a card with a string left out, are no plate that reads.
#[test]
fn sitting_inventory_refuses_a_plate_of_both_cards() {
    for mixed in [true, false] {
        let m: common::finalize::Mutate = Box::new(move |v| {
            let s = v["core"]["inventory"]
                .as_str()
                .expect("an inventory string");
            let mut inv: Inv = serde_json::from_str(s).expect("inventory");
            let tied = inv.1.clone();
            let part = |i: &(String, String, String)| i.1.starts_with("Key plate (mk1) seat ");
            let first = tied.iter().position(part).expect("a key plate");
            if mixed {
                plate_again(&mut inv, |c| c.wallet_ties = Vec::new());
                assert_ne!(inv.1[first].2, tied[first].2);
                inv.1[first].2 = tied[first].2.clone();
            } else {
                inv.1.remove(first);
            }
            inv.2 = Vec::new();
            v["core"]["inventory"] = serde_json::json!(serde_json::to_string(&inv).expect("json"));
        });
        let (rt, mut p) = to_check(m);
        p.wait_body("SI-6 pass", |r| has(r, SI6_PASS));
        p.send("\r");
        let code = p.finish();
        let t = text(&p);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("This kit inventory could not be matched to the wallet."),
            "mixed {mixed}: {t}"
        );
        assert_eq!(code, 2, "{t}");
        assert!(!rt.0.join("hb").exists());
    }
}

/// ST-BK-08.
const WALLET_MADE: &str = "the wallet of this sitting is already made from the answer kept, and it cannot be changed. y ends this sitting: its wallet is not delivered, and every plate and paper of the seeds made in it must be destroyed. n keeps the answer and the wallet";

/// From the finalized wallet (plan-k.txt) back to the brought seed: its words kept, `n` at its
/// fingerprint, the words kept again, another passphrase; the question is on the screen.
fn other_brought_passphrase(p: &mut common::Pty) {
    to_finalize(p, false);
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\x1b");
    p.wait_screen("the step list", |r| has(r, "Up/Down: choose a step"));
    p.send(&"\x1b[A".repeat(30));
    p.send(&"\x1b[B".repeat(2));
    p.send("\r");
    for n in ["", "n\r"] {
        p.send(n);
        p.wait_body("the kept words", |r| {
            has(r, "kept from before: the words typed")
        });
        p.send("\r");
        p.wait_body("the kept passphrase", |r| {
            has(r, "kept from before: the passphrase")
        });
        if n.is_empty() {
            p.send("\r");
            p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
        }
    }
    p.send("c");
    p.wait_body("the choice", |r| has(r, "Does this seed already use"));
    p.send("y");
    p.wait_body("the passphrase", |r| {
        has(r, "Type your seed passphrase now")
    });
    p.send("another\r");
    p.wait_body("its repeat", |r| has(r, "again"));
    p.send("another\r");
    p.wait_body("ST-BK-08", |r| has(r, WALLET_MADE));
}

/// E-SIT-92: `n` at a brought seed's fingerprint, after the wallet is made, forgets no kept
/// passphrase: another one is asked about like every changed answer.
#[test]
fn ms_change_of_a_brought_passphrase_after_the_wallet() {
    let (_rt, _seam, mut p) = common::approval_pty("plan-k.txt");
    other_brought_passphrase(&mut p);
    p.send("y");
    assert_eq!(p.finish(), 130, "{}", text(&p));
    let (b, end) = (
        text(&p).find(common::SI_STOP_B),
        text(&p).find(common::ST_END_19),
    );
    assert!(b.is_some() && b < end, "{}", text(&p));
    assert!(!text(&p).contains("os error"), "{}", text(&p));
    // `n` keeps the passphrase and the wallet, and the sitting goes on.
    let (_rt, _seam, mut p) = common::approval_pty("plan-k.txt");
    other_brought_passphrase(&mut p);
    p.send("n");
    p.wait_body("the kept passphrase again", |r| {
        has(r, "kept from before: the passphrase")
    });
    p.send("\r");
    p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
    p.send("y\r");
    p.wait_body("the hold", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\r");
    p.wait_body("SI-6", |r| has(r, "Wallet check passed"));
}
