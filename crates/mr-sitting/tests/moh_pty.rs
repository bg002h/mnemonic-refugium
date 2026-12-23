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

/// The approval policy of an owner-heir sitting with an absolute lock (B3 asks the tip). Its two
/// seats are `plan-moh.txt`'s, both held: the reference finalizer's wallet is then 2 of seat 0
/// (seed B, grown from root 1) and seat 1 (seed C), with no extra seat of its own, so a path is
/// restorable from the two kits alone.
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
    assert!(!rows.is_empty(), "{r}");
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
