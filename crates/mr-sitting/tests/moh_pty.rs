//! The minimal owner-heir journey's screen rows of `mr-sitting` (SPEC_mr_sitting E-SIT-83 to
//! E-SIT-85; MOH §11): driven over the pty harness of `common`. Phase M9 adds M-39; later
//! phases add their rows to this file.

use crate::common::{self, Opts, Pty, RuntimeDir};
use mr_codec::Network;
use mr_codec::bip85::grown;
use mr_codec::root::{coin, read_root, root_master};
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};

/// The text of the page's last line (E-SIT-85).
const LOAD_LINE: &str =
    "Scan the QR with your signing device, or type the 24 words. Then press Enter.";

/// The parity fixture's root words (a fixture root, never a published one).
fn fixture_root() -> String {
    let text = std::fs::read_to_string(common::fixture("parity_child.txt")).expect("fixture");
    text.lines()
        .find_map(|l| l.strip_prefix("ROOT "))
        .expect("a ROOT line")
        .to_owned()
}

/// The 24 words of child `letter` (1 = B) of `root` on signet with no passphrase.
fn child_words(root: &str, letter: u8) -> Vec<String> {
    let e = read_root(1, root).expect("fixture root");
    let x = root_master(&e, "").expect("master");
    grown(&x, coin(Network::Signet), letter)
        .expect("walk 2b")
        .words
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// The CompactSeedQR half-block rows of `words`' entropy, a 4-module quiet zone around.
fn qr_rows(words: &[String]) -> Vec<String> {
    let entropy = mr_codec::root::words_entropy(&words.join(" ")).expect("24 words");
    let mut scratch = vec![0u8; Version::MAX.buffer_len()];
    let mut output = vec![0u8; Version::MAX.buffer_len()];
    scratch[..entropy.len()].copy_from_slice(&entropy);
    let q = QrCode::encode_binary(
        &mut scratch,
        entropy.len(),
        &mut output,
        QrCodeEcc::Low,
        Version::MIN,
        Version::MAX,
        None,
        true,
    )
    .expect("a QR");
    let side = q.size() as usize + 8;
    (0..side.div_ceil(2))
        .map(|row| {
            (0..side)
                .map(|col| {
                    let (x, y) = (col as i32 - 4, 2 * row as i32 - 4);
                    match (q.get_module(x, y), q.get_module(x, y + 1)) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        _ => ' ',
                    }
                })
                .collect()
        })
        .collect()
}

/// Whether `body` shows exactly the load page of `letter`: its title, the QR rows, the
/// 24 words in four numbered columns, and the instruction line.
fn shows_page(body: &[String], letter: char, words: &[String]) -> bool {
    let title = format!("SEED {letter}: SIGNING DEVICE ONLY");
    let has_row = |want: &[String]| {
        body.iter()
            .any(|l| l.split_whitespace().eq(want.iter().map(String::as_str)))
    };
    let numbered = (0..6).all(|r| {
        let mut want = Vec::new();
        for c in 0..4 {
            want.push((6 * c + r + 1).to_string());
            want.push(words[6 * c + r].clone());
        }
        has_row(&want)
    });
    body.iter().any(|l| l.trim() == title)
        && qr_rows(words)
            .iter()
            .all(|q| body.iter().any(|l| l.contains(q.trim())))
        && numbered
        && body.iter().any(|l| l.trim() == LOAD_LINE)
}

/// M-39 (E-SIT-85): on a terminal `mr-sitting child --network signet --letters B,D` shows one
/// load page per letter, in order (title, CompactSeedQR, 24 numbered words in four columns, the
/// scan line); Enter wipes the screen and shows the next; the run ends with exit 0 after the
/// last; the root fingerprint, the letters and the card-note lines are not shown.
#[test]
fn sitting_child_shows_load_page_per_letter() {
    let rt = RuntimeDir::new();
    let root = fixture_root();
    let (b, d) = (child_words(&root, 1), child_words(&root, 3));
    let mut p = Pty::start(
        &common::sitting_bin(),
        &["child", "--network", "signet", "--letters", "B,D"],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for("root: type or scan");
    p.send(&format!("{root}\r"));
    p.wait_for("passphrase");
    p.send("\r");
    p.wait_for("again");
    p.send("\r");
    p.wait_screen("the page of seed B", |r| shows_page(r, 'B', &b));
    let first = p.term().used().join("\n");
    assert!(
        !first.contains("SEED D"),
        "the second letter shown first:\n{first}"
    );
    p.send("\r");
    p.wait_screen("the page of seed D", |r| shows_page(r, 'D', &d));
    let second = p.term().used().join("\n");
    assert!(
        !second.contains("SEED B"),
        "Enter did not wipe the page:\n{second}"
    );
    p.send("\r");
    assert_eq!(p.finish(), 0);
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    for gone in [
        "root fingerprint with this passphrase",
        "this plate names",
        "not checked against any card",
    ] {
        assert!(!all.contains(gone), "{gone:?} shown on a terminal:\n{all}");
    }
}

/// The owner signs alone now, the heir alone after the approved height.
const OWNER_HEIR_POLICY: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))";

/// T14: an owner-heir sitting answered from B3 to B13 over the pty by the owner-heir arm of the
/// drive (`common::drive::owner_heir_drive`), beside a finalizer whose kit inventory lists secret
/// backups only (rw's, build impact 8): B13 delivers.
#[test]
fn moh_owner_heir_walk() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    let s = common::drive::owner_heir_drive(&mut p);
    assert!(
        s.b10.contains("Scan this QR with Alice's signing device"),
        "{}",
        s.b10
    );
    assert!(
        s.b11
            .contains("Scan this QR with Carol's signing device. Check it shows fingerprint"),
        "{}",
        s.b11
    );
    assert!(s.b13.contains("Seed B (Alice)      made"), "{}", s.b13);
    assert!(s.b13.contains("on device"), "{}", s.b13);
    p.send("\r");
    p.wait_body("B14", |r| {
        r.join(" ")
            .contains("Keep this screen open until the desktop shows the wallet")
    });
    p.send("\r");
    assert_eq!(p.finish(), 0, "delivered");
}

/// rw's owner-heir kit inventory (MOH build impact 8, D5): secret backups only. The reference
/// finalizer lists each kit's card and key plates too (today's shape, which rw still sends);
/// this keeps only its seed, root and phone items and no payload plans, as rw's writer must for
/// an owner-heir approval.
fn secret_only(resp: &mut serde_json::Value) {
    let Some(text) = resp["core"]["inventory"].as_str() else {
        return;
    };
    let (binding, items, _): (String, Vec<(String, String, String)>, serde_json::Value) =
        serde_json::from_str(text).expect("the inventory");
    let items: Vec<(String, String, String)> = items
        .into_iter()
        .filter(|(_, _, v)| ["seed ", "root ", "hot "].iter().any(|p| v.starts_with(p)))
        .collect();
    resp["core"]["inventory"] = serde_json::Value::String(
        serde_json::to_string(&(binding, items, Vec::<String>::new())).expect("json"),
    );
}

/// An owner-heir sitting on `approval`, beside a finalizer that `mutate`s every answer.
fn moh_pty_with(
    rt: &RuntimeDir,
    approval: &std::path::Path,
    mutate: Option<common::finalize::Mutate>,
) -> (common::Seam, Pty) {
    let seam = common::seam_with(mutate);
    let hb = rt.0.join("hb");
    let p = Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    (seam, p)
}

/// architect-moh-b13-card-1215 (B13, 3.2 "Not shown", build impact 8): on rw's secret-only
/// inventory the owner-heir sitting delivers; its receipt holds exactly the backups read back,
/// each `verified` with a copy, no public item, and every recovery row restorable (rw's
/// `check_sitting_receipt` refuses any other: RF_G4).
#[test]
fn moh_b13_delivers_secret_only_inventory() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    let s = common::drive::owner_heir_drive(&mut p);
    assert!(
        s.b13
            .contains("Press Enter to deliver the wallet to the desktop."),
        "{}",
        s.b13
    );
    p.send("\r");
    p.wait_body("B14", |r| {
        r.join(" ")
            .contains("Keep this screen open until the desktop shows the wallet")
    });
    p.send("\r");
    assert_eq!(p.finish(), 0, "delivered");
    let res = common::delivered_result(&rt.0).expect("a delivered result");
    let r = &res["receipt"];
    let items = r["items"].as_array().expect("items");
    let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
    assert_eq!(labels, ["Root 1", "Seed C"], "{r}");
    for i in items {
        assert_eq!(i["state"], "verified", "{i}");
        assert!(i["copies"].as_array().is_some_and(|c| !c.is_empty()), "{i}");
    }
    let rows = r["recovery"].as_array().expect("recovery");
    assert_eq!(rows.len(), 2, "{r}");
    for (person, when) in [("Alice", "any time"), ("Carol", "block 870,000")] {
        assert!(
            rows.iter().any(|row| {
                let holders = row["holders"].as_array().unwrap();
                holders.len() == 1
                    && holders[0].as_str().unwrap().contains(person)
                    && row["path"].as_str().unwrap().contains(when)
            }),
            "{r}"
        );
    }
    assert!(
        rows.iter().all(|row| row["restorable"] == true),
        "{}",
        r["recovery"]
    );
}

/// architect-moh-b13-card-1215: an owner-heir inventory that lists a public item (the shape rw
/// sends before build impact 8) is refused when the sitting reads it, before B7: no backup is
/// made for a receipt that could never be written, and nothing is delivered (exit 2).
#[test]
fn moh_public_item_in_inventory_stops_before_b7() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, None);
    common::drive::step(&mut p, "Is this today's block height and date?", "\r");
    common::drive::step(
        &mut p,
        "or press Enter to make and check every backup",
        "\r",
    );
    common::drive::step(&mut p, "Press Enter for dice, hand-checkable", "\r");
    common::drive::step(&mut p, "Hand-checkable dice: roll one die", "");
    p.send(&common::dice_hand()[..119]);
    common::drive::step(
        &mut p,
        "How do you want to draw seed C's random bits",
        "3\r",
    );
    common::drive::step(&mut p, "coin flips", "");
    p.send(&format!("{}\r\r", common::c_coins()));
    // B6: the inventory is read after its Enter; the refusal ends the run there.
    common::drive::step(&mut p, "Press Enter to make the seed backups.", "\r");
    let code = p.finish();
    let shown = p.term().used().join("\n");
    assert!(
        !shown.contains("Make every seed backup as a page on screen?"),
        "B7 was shown:\n{shown}"
    );
    assert!(
        String::from_utf8_lossy(p.bytes()).contains("The finalized kit inventory cannot be read."),
        "unexpected stop: {shown}"
    );
    assert_eq!(code, 2, "nothing delivered:\n{shown}");
    assert!(common::delivered_result(&rt.0).is_none());
}

/// Review s1 probe (B2 `?`): on a main-network owner-heir sitting, `?` at B2 shows today's
/// preamble and stays on B2; it must not start the sitting (B4).
#[test]
fn review_s1_b2_question_mark_stays() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_policy("plan-c-main.txt", &rt.0, "preset owner-heir");
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    p.wait_for("Press Enter if yes, or e to change them.");
    p.send("\r");
    p.wait_for("then press Enter to start.");
    p.send("?\r");
    p.wait_for("this sitting makes or reads");
    p.wait_for("then press Enter to start.");
    let screen = p.term().used().join("\n");
    assert!(
        !screen.contains("random bits"),
        "`?` at B2 started the sitting:\n{screen}"
    );
    p.send("\r");
    p.wait_for("random bits");
}

/// Review mr#323 s2 (E-SIT-85): Ctrl-C on a load page stops the run (a typed stop, exit 130): the
/// next letter's page is never shown.
#[test]
fn sitting_child_ctrl_c_on_a_load_page_stops() {
    let rt = RuntimeDir::new();
    let root = fixture_root();
    let b = child_words(&root, 1);
    let mut p = Pty::start(
        &common::sitting_bin(),
        &["child", "--network", "signet", "--letters", "B,D"],
        &Opts::wrapped(&rt.0),
    );
    p.wait_for("root: type or scan");
    p.send(&format!("{root}\r"));
    p.wait_for("passphrase");
    p.send("\r");
    p.wait_for("again");
    p.send("\r");
    p.wait_screen("the page of seed B", |r| shows_page(r, 'B', &b));
    p.send("\x03");
    assert_eq!(p.finish(), 130);
    let all = String::from_utf8_lossy(p.bytes()).into_owned();
    assert!(
        !all.contains("SEED D: SIGNING DEVICE ONLY"),
        "the second page was shown after Ctrl-C:\n{all}"
    );
}

// ---- A print job whose number `lp` does not report ----

/// What the holder must be told of it.
const NO_JOB: &str = "A page with a seed was printed and its print job's number was not reported, so mr-sitting cannot purge it. Before you leave this computer, in another terminal, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists. The deleted file\'s data can stay on the disk.";

/// A fake `lp` that takes the page and reports no job number.
const LP_SILENT: &str = "cat > /dev/null";

/// Fake `lpstat`, `lp` and `cancel`, laid over `/usr/bin` for one run (`MRT_TOOLS`): no printer is
/// reached. `lp` runs `first` the first time and `then` afterwards, and logs each run.
struct Tools(std::path::PathBuf);

impl Tools {
    fn new(name: &str, first: &str, then: &str) -> Tools {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("tools-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tools");
        let d = dir.display();
        for (tool, body) in [
            (
                "lpstat",
                "echo 'system default destination: fake'".to_owned(),
            ),
            ("cancel", "exit 0".to_owned()),
            (
                "lp",
                format!(
                    "echo run >> {d}/log\nif [ -e {d}/once ]; then {then}\nelse : > {d}/once; {first}\nfi"
                ),
            ),
        ] {
            let p = dir.join(tool);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("fake tool");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
        }
        Tools(dir)
    }

    /// Waits until `lp` has been started `n` times.
    fn wait_runs(&self, n: usize) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while std::fs::read_to_string(self.0.join("log")).map_or(0, |l| l.lines().count()) < n {
            assert!(std::time::Instant::now() < end, "lp did not run {n} times");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn flat(rows: &[String]) -> String {
    rows.join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// An owner-heir sitting with `tools` over `/usr/bin`, taken to root 1's backup page; the page's
/// words.
fn root_page(rt: &RuntimeDir, tools: &Tools, extra: &[&str]) -> (common::Seam, Pty, String) {
    use common::drive::{screen_with, step};
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let seam = common::seam_with(Some(Box::new(secret_only)));
    let hb = rt.0.join("hb");
    let mut args = vec![
        "sit",
        "--plan",
        approval.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ];
    args.extend_from_slice(extra);
    let mut opts = Opts::wrapped(&rt.0);
    opts.env
        .push(("MRT_TOOLS", tools.0.to_str().expect("utf-8").to_owned()));
    let mut p = Pty::start(&seam.bin(), &args, &opts);
    step(&mut p, "Is this today's block height and date?", "\r");
    step(
        &mut p,
        "or press Enter to make and check every backup",
        "\r",
    );
    step(&mut p, "Press Enter for dice, hand-checkable", "\r");
    step(&mut p, "Hand-checkable dice: roll one die", "");
    p.send(&common::dice_hand()[..119]);
    step(
        &mut p,
        "How do you want to draw seed C's random bits",
        "3\r",
    );
    step(&mut p, "coin flips", "");
    p.send(&format!("{}\r\r", common::c_coins()));
    step(&mut p, "Press Enter to make the seed backups.", "\r");
    step(&mut p, "Make every seed backup as a page on screen?", "\r");
    let words = common::drive::page_words(&screen_with(&mut p, "Photograph this page"));
    (seam, p, words)
}

/// `p` on a backup page or the sheet, until the holder has the line in front of them; Enter leaves
/// a screen of its own.
fn print_and_read(p: &mut Pty) {
    p.send("p");
    // The body region: the step list stands beside it.
    p.wait_body("the print-queue line", |r| flat(r).contains(NO_JOB));
    p.send("\r");
    p.wait_screen("the screen after it", |r| {
        !flat(r).contains("lpstat -W all")
    });
    p.settle();
}

/// What the run left on the main screen after it ended.
fn end_text(p: &Pty, code: i32) -> String {
    let err = common::drive::run_of(p, code, &[], &[]).err;
    flat(&err.lines().map(str::to_owned).collect::<Vec<_>>())
}

/// Ctrl-C, then the end's text, which must still say it. The backup page does not read Ctrl-C:
/// from there, Enter goes on to the check of the page first.
fn stop_and_check(mut p: Pty) {
    p.settle();
    let now = flat(&p.term().used());
    if now.contains("Photograph this page") || now.contains("When the page is printed") {
        p.send("\r");
        common::drive::step(&mut p, "Scan the ms1 QR on root 1's page", "");
    }
    p.send("\x03");
    p.wait_body("the quit question", |r| {
        flat(r).contains("quit the sitting?")
    });
    p.send("y\r");
    let code = p.finish();
    assert_eq!(code, 130);
    let end = end_text(&p, code);
    assert!(end.contains(NO_JOB), "the end does not say it: {end}");
}

/// The run is stopped before B13.
#[test]
fn moh_pty_untracked_job_is_said_at_a_stop() {
    let rt = RuntimeDir::new();
    let tools = Tools::new("stop", LP_SILENT, LP_SILENT);
    let (_seam, mut p, _) = root_page(&rt, &tools, &[]);
    print_and_read(&mut p);
    stop_and_check(p);
}

/// A second print that gets a job number does not take the first job's line away.
#[test]
fn moh_pty_untracked_job_outlives_a_tracked_second_print() {
    let rt = RuntimeDir::new();
    let tools = Tools::new(
        "then-ok",
        LP_SILENT,
        "echo 'request id is fake-7 (1 file(s))'",
    );
    let (_seam, mut p, _) = root_page(&rt, &tools, &[]);
    print_and_read(&mut p);
    p.send("p");
    tools.wait_runs(2);
    p.settle();
    stop_and_check(p);
}

/// A second print that fails does not take it away either.
#[test]
fn moh_pty_untracked_job_outlives_a_failed_second_print() {
    let rt = RuntimeDir::new();
    let tools = Tools::new("then-fail", LP_SILENT, "echo 'lp: gone' >&2; exit 1");
    let (_seam, mut p, _) = root_page(&rt, &tools, &[]);
    print_and_read(&mut p);
    p.send("p");
    p.wait_screen("the failure", |r| flat(r).contains("Printing failed"));
    p.settle();
    stop_and_check(p);
}

/// A window too small for the backup page, where `p` still prints: the line is seen.
#[test]
fn moh_pty_untracked_job_is_said_in_a_small_window() {
    let rt = RuntimeDir::new();
    let tools = Tools::new("small", LP_SILENT, LP_SILENT);
    let (_seam, mut p, _) = root_page(&rt, &tools, &[]);
    // Above the 80 by 24 floor, and lower than the page.
    p.resize(40, 100);
    p.send("p");
    tools.wait_runs(1);
    p.wait_body("the print-queue line", |r| flat(r).contains(NO_JOB));
}

/// The recovery sheet printed after an untracked seed page says it again.
#[test]
fn moh_pty_untracked_sheet_after_an_untracked_page() {
    use common::drive::{screen_with, step};
    let rt = RuntimeDir::new();
    let tools = Tools::new("sheet", LP_SILENT, LP_SILENT);
    let (_seam, mut p, root) = root_page(&rt, &tools, &["--best-effort-memory"]);
    print_and_read(&mut p);
    p.send("\r");
    step(&mut p, "Scan the ms1 QR on root 1's page", "");
    p.send(&format!("{root}\r\r"));
    step(&mut p, "Checked: root 1's backup page matches", "\r");
    screen_with(&mut p, "Seed B fingerprint:");
    p.send("\r");
    step(&mut p, "Is Carol's signing device here?", "\r");
    let page = common::drive::page_words(&screen_with(&mut p, "SEED C"));
    p.send("\r");
    step(&mut p, "Scan the ms1 QR on seed C's page", "");
    p.send(&format!("{page}\r\r"));
    step(&mut p, "Checked: seed C's backup page matches", "\r");
    screen_with(&mut p, "Seed C fingerprint:");
    p.send("\r");
    step(&mut p, "Also show one recovery sheet", "sheet\r");
    screen_with(&mut p, "ALL HOLDERS' SECRETS");
    print_and_read(&mut p);
    stop_and_check(p);
}

/// SIGTERM while a second `lp` does not return: the run ends by the signal fallback, which says it.
#[test]
fn moh_pty_untracked_job_is_said_by_the_signal_fallback() {
    let rt = RuntimeDir::new();
    let tools = Tools::new("signal", LP_SILENT, "exec sleep 30");
    let (_seam, mut p, _) = root_page(&rt, &tools, &[]);
    print_and_read(&mut p);
    p.send("p");
    tools.wait_runs(2);
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "code {code}");
    let end = end_text(&p, code);
    assert!(end.contains(NO_JOB), "the fallback does not say it: {end}");
}

/// SIGTERM while the sheet's second `lp` does not return; the first job has no number.
#[test]
fn moh_pty_sheet_signal_during_second_tile() {
    use common::drive::{screen_with, step};
    let rt = RuntimeDir::new();
    let tools = Tools::new("sheet-second-tile", LP_SILENT, "exec sleep 30");
    let (_seam, mut p, root) = root_page(&rt, &tools, &["--best-effort-memory"]);
    p.send("\r");
    step(&mut p, "Scan the ms1 QR on root 1's page", "");
    p.send(&format!("{root}\r\r"));
    step(&mut p, "Checked: root 1's backup page matches", "\r");
    screen_with(&mut p, "Seed B fingerprint:");
    p.send("\r");
    step(&mut p, "Is Carol's signing device here?", "\r");
    let page = common::drive::page_words(&screen_with(&mut p, "SEED C"));
    p.send("\r");
    step(&mut p, "Scan the ms1 QR on seed C's page", "");
    p.send(&format!("{page}\r\r"));
    step(&mut p, "Checked: seed C's backup page matches", "\r");
    screen_with(&mut p, "Seed C fingerprint:");
    p.send("\r");
    step(&mut p, "Also show one recovery sheet", "sheet\r");
    screen_with(&mut p, "ALL HOLDERS' SECRETS");
    p.send("p");
    tools.wait_runs(2);
    // SAFETY: a signal to the child this test started.
    let r = unsafe { libc::kill(i32::try_from(p.pid()).expect("pid"), libc::SIGTERM) };
    assert_eq!(r, 0);
    let code = p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "code {code}");
    let end = end_text(&p, code);
    assert!(end.contains(NO_JOB), "the fallback does not say it: {end}");
}

/// E-SIT-93: a sitting that is no practice refuses the rolls that a practice fills in for root 1.
#[test]
fn ms_real_sitting_refuses_practice_rolls() {
    use common::drive::step;
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    step(&mut p, "Is this today's block height and date?", "\r");
    step(
        &mut p,
        "or press Enter to make and check every backup",
        "\r",
    );
    step(&mut p, "Press Enter for dice, hand-checkable", "\r");
    step(&mut p, "Hand-checkable dice: roll one die", "");
    // In two pieces: whole, it would read as a root's draws in this repository.
    p.send("421422231331334242224333114131243132232332334444112322233423143");
    p.send("22321234112123124443223121242133314333424443323414123415");
    step(&mut p, "they are published, so anyone can make", "");
    p.send(&common::dice_hand()[..119]);
    step(&mut p, "How do you want to draw seed C's random bits", "");
}

/// An owner-heir sitting whose wallet is made (B6), back at Root 1's random bits with new rolls
/// typed for them: the question about the change is on the screen.
fn new_rolls_after_the_wallet(p: &mut Pty) {
    use common::drive::step;
    step(p, "Is this today's block height and date?", "\r");
    step(p, "or press Enter to make and check every backup", "\r");
    step(p, "Press Enter for dice, hand-checkable", "\r");
    step(p, "Hand-checkable dice: roll one die", "");
    p.send(&common::dice_hand()[..119]);
    step(p, "How do you want to draw seed C's random bits", "3\r");
    step(p, "coin flips", "");
    p.send(&format!("{}\r\r", common::c_coins()));
    step(p, "Press Enter to make the seed backups.", "\x1b");
    p.wait_screen("the step list", |r| {
        r.join(" ").contains("Up/Down: choose a step")
    });
    p.send(&"\x1b[A".repeat(30));
    p.send(&"\x1b[B".repeat(2));
    p.send("\r");
    step(p, "kept from before: the random bits drawn", "c");
    step(p, "Press Enter for dice, hand-checkable", "\r");
    step(p, "Hand-checkable dice: roll one die", "");
    let other: String = common::dice_hand()[..119].chars().rev().collect();
    p.send(&other);
    p.wait_body("ST-BK-08", |r| {
        let t = r.join(" ");
        t.contains("take the new answer for Root 1, random bits")
            && t.contains("the wallet of this sitting is already made from the answer kept")
    });
}

/// E-SIT-92: once the wallet is made a changed answer ends the sitting, and only after a question
/// that says so.
#[test]
fn ms_change_after_the_wallet_ends_the_sitting() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    new_rolls_after_the_wallet(&mut p);
    p.send("y");
    assert_eq!(p.finish(), 130);
    let t = String::from_utf8_lossy(p.bytes()).into_owned();
    let (b, end) = (t.find(common::SI_STOP_B), t.find(common::ST_END_19));
    assert!(b.is_some() && b < end, "{t}");
    assert!(!t.contains("os error"), "{t}");
    assert!(common::delivered_result(&rt.0).is_none());
}

/// E-SIT-92: `n` keeps the answer and the wallet, and the sitting goes on with them.
#[test]
fn ms_change_after_the_wallet_kept() {
    use common::drive::step;
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    new_rolls_after_the_wallet(&mut p);
    p.send("n");
    step(&mut p, "kept from before: the random bits drawn", "\r");
    step(&mut p, "kept from before: the random bits drawn", "\r");
    step(&mut p, "Press Enter to make the seed backups.", "\r");
    step(&mut p, "Make every seed backup as a page on screen?", "");
}

/// E-SIT-90: a sitting that delivered its wallet ends with the line on the terminal window too,
/// on the normal screen.
#[test]
fn ms_close_window_line_after_success() {
    let rt = RuntimeDir::new();
    let approval = common::approval_fixture_marked("plan-moh.txt", &rt.0, OWNER_HEIR_POLICY, true);
    let (_seam, mut p) = moh_pty_with(&rt, &approval, Some(Box::new(secret_only)));
    common::drive::owner_heir_drive(&mut p);
    p.send("\r");
    p.wait_body("B14", |r| {
        r.join(" ")
            .contains("Keep this screen open until the desktop shows the wallet")
    });
    assert!(!rt.0.join("refugium-sitting").exists(), "the RAM folder");
    p.send("\r");
    assert_eq!(p.finish(), 0, "delivered");
    let t = String::from_utf8_lossy(p.bytes()).into_owned();
    let (left, line) = (t.rfind("\x1b[?1049l"), t.find(common::ST_END_19));
    assert!(left.is_some() && left < line, "{t}");
    assert_eq!(t.matches(common::ST_END_19).count(), 1, "{t}");
}
