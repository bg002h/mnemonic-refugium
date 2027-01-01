//! The valve's consent (spec §3.3 step 4, §15 ST-HARD-13; Brian 2026-12-03):
//! on `main`, once the valve has unlocked memory, the holder types the phrase
//! before the next secret read. The valve fires inside an allocation, so these
//! rows set its flag through the test seam, which is process-wide: run them
//! under nextest (one process per test).

use super::*;
use crate::hardening::{PHRASE, ST_HARD_13};
use std::collections::VecDeque;

/// A `Ui` that answers from a script and notes what it was asked.
struct Script {
    said: Vec<String>,
    answers: VecDeque<String>,
    dice_calls: usize,
    tui: bool,
    /// Fire the valve when an answer is taken (it fires inside an allocation).
    fire_on_ask: bool,
    /// How often the session held the screen (`hold`).
    holds: usize,
}

impl Script {
    fn new(answers: &[&str]) -> Script {
        Script {
            said: Vec::new(),
            answers: answers.iter().map(|a| (*a).to_owned()).collect(),
            dice_calls: 0,
            tui: false,
            fire_on_ask: false,
            holds: 0,
        }
    }

    /// The same, answering as the TUI (the live dice screens are TUI-only).
    fn tui(answers: &[&str]) -> Script {
        Script {
            tui: true,
            ..Script::new(answers)
        }
    }
}

impl crate::net::Ui for Script {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn result_banner(&mut self, _positive: bool, heading: &str) {
        self.said.push(format!("BANNER {heading}"));
    }
    fn ask(&mut self) -> Option<String> {
        if self.fire_on_ask {
            crate::valve::fire_for_test(12);
        }
        self.answers.pop_front()
    }
    fn is_tui(&self) -> bool {
        self.tui
    }
    fn hold(&mut self) -> Option<()> {
        self.holds += 1;
        Some(())
    }
    fn dice_live(&mut self, _: &str, _: &str, _: usize, _: &str) -> Option<Zeroizing<String>> {
        self.dice_calls += 1;
        // Rolls the dice screens refuse as too few: a path that reads them
        // by mistake ends at the end of input, not in a loop.
        (self.dice_calls <= 2).then(|| Zeroizing::new("1234".to_owned()))
    }
}

fn plan_c() -> &'static Plan {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c-main.txt"),
    )
    .expect("plan-c-main.txt");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

fn inputs(plan: &'static Plan) -> Inputs<'static> {
    Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    }
}

fn asked(ui: &Script) -> usize {
    ui.said.iter().filter(|t| t.as_str() == ST_HARD_13).count()
}

/// The phrase is asked once, before the first secret read after the valve
/// fires; the secret is then read, and the next read is not gated.
#[test]
fn ms_hard_valve_gate_main_given() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&[PHRASE, "first secret", "second secret"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert_eq!(s.ask_z().ok().expect("read").as_str(), "first secret");
    assert_eq!(s.ask_hidden().ok().expect("read").as_str(), "second secret");
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
}

/// Any other answer is a typed stop (130); the secret is not read.
#[test]
fn ms_hard_valve_gate_main_refused() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&["no", "the secret"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(s.ask_z().is_err(), "a refusal is the stop");
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
    assert_eq!(ui.answers, ["the secret"], "the secret was not read");
}

/// The end of input at the question is the stop with the end-of-input code.
#[test]
fn ms_hard_valve_gate_main_end_of_input() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&[]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(s.ask_z().is_err());
    assert_eq!(crate::wipe::stop_code(), 2);
}

/// A passphrase read is a secret read too.
#[test]
fn ms_hard_valve_gate_hidden_read() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&["no", "the passphrase"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(s.ask_hidden().is_err());
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(ui.answers, ["the passphrase"]);
}

/// So is the live dice screen: it is not drawn before the consent.
#[test]
fn ms_hard_valve_gate_dice_live() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&["no"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(s.dice_live("Seed C", "roll", 252, "").is_err());
    drop(s);
    assert_eq!(ui.dice_calls, 0, "the dice screen was drawn");
    let mut ui = Script::new(&[PHRASE]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert_eq!(
        s.dice_live("Seed C", "roll", 252, "")
            .ok()
            .expect("rolls")
            .as_str(),
        "1234"
    );
    drop(s);
    assert_eq!(ui.dice_calls, 1);
}

/// A test network is as before: nothing is asked after the valve fires.
#[test]
fn ms_hard_valve_gate_test_network_silent() {
    crate::hardening::note_network("signet");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&["a secret"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert_eq!(s.ask_z().ok().expect("read").as_str(), "a secret");
    drop(s);
    assert_eq!(asked(&ui), 0, "{:?}", ui.said);
}

/// Nothing is asked while the valve has not fired.
#[test]
fn ms_hard_valve_gate_not_fired_silent() {
    crate::hardening::note_network("main");
    let mut ui = Script::new(&["a secret"]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert_eq!(s.ask_z().ok().expect("read").as_str(), "a secret");
    drop(s);
    assert_eq!(asked(&ui), 0, "{:?}", ui.said);
}

/// Each live-dice call site reads dice rolls (seed entropy) only through the
/// gated `Session::dice_live`: on `main`, the valve fired, `no` at the first
/// dice screen is the typed stop and the screen is never drawn. One row per
/// call site: the wrapper row above proves the wrapper,
/// these prove the sit's own paths go through it.
fn dice_site_refused(drive: impl FnOnce(&mut Session<'_, '_>) -> bool, answers: &[&str]) {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::tui(answers);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(drive(&mut s), "a refusal is the stop");
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(ui.dice_calls, 0, "the dice screen was drawn: {:?}", ui.said);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
}

/// The password words' dice screen (`pw_draw`, source `1`).
#[test]
fn ms_hard_valve_gate_dice_site_pw() {
    dice_site_refused(|s| s.pw_draw(12).is_err(), &["1", "no"]);
}

/// A root's 237-roll dice screen (`draw_root`, dice by hand).
#[test]
fn ms_hard_valve_gate_dice_site_root() {
    dice_site_refused(|s| s.draw_root(Method::DiceHand, 0, 1).is_err(), &["no"]);
}

/// A drawn seed's 252-roll dice screen (`draw`, dice by hand).
#[test]
fn ms_hard_valve_gate_dice_site_drawn() {
    dice_site_refused(|s| s.draw(Method::DiceHand, 2).is_err(), &["no"]);
}

const PHOTO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

/// Whole-sheet photo import: the phrase is asked before the path prompt, and a
/// refusal ends the sitting without the photo being named or opened.
#[test]
fn ms_hard_valve_gate_photo_import_before_path() {
    crate::hardening::note_network("main");
    crate::valve::fire_for_test(12);
    let mut ui = Script::new(&["no", PHOTO]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(
        s.read_sheet(false, &mut None, "").is_err(),
        "a refusal is the stop"
    );
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
    assert_eq!(ui.answers, [PHOTO], "the path was asked for");
}

/// The valve fires while the photo buffer is allocated (after the path is
/// typed): the phrase is asked before any photo byte is read, and a refusal
/// is the stop.
#[test]
fn ms_hard_valve_gate_photo_import_after_allocation() {
    crate::hardening::note_network("main");
    let mut ui = Script::new(&[PHOTO, "no"]);
    ui.fire_on_ask = true;
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(
        s.read_sheet(false, &mut None, "").is_err(),
        "a refusal is the stop"
    );
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
}

// ---- Whole-sheet verification: which seeds are credited ----

fn seed(n: u8) -> Vec<u8> {
    vec![n; 16]
}

/// A session of the phone-seed plates A, B and C (no passphrase: equal entropy
/// is equal keys), whose entropies are `entropies`.
fn series_session<'a>(ui: &'a mut Script, entropies: &[Vec<u8>]) -> Session<'static, 'a> {
    let mut s = Session::new(inputs(plan_c()), ui);
    for (i, e) in entropies.iter().enumerate() {
        let letter = (b'A' + i as u8) as char;
        s.made.push(Made {
            key_ix: 0,
            brought: false,
            letter,
            person: "bob".into(),
            role: "cosigner".into(),
            name: format!("seed {letter}"),
            entropy: Zeroizing::new(e.clone()),
            pass: Zeroizing::new(String::new()),
            fingerprint: String::new(),
            records: Vec::new(),
            kind: Kind::Hot {
                parent: 0,
                words: 12,
                index: 0,
            },
            asks: false,
            rolls: None,
        });
        s.plates.push(PlateRec {
            title: format!("SEED {letter}"),
            plate: Plate::Key(letter),
            key: i,
            state: State::Pending,
            show_only: false,
            shown: false,
            steel: Steel::Owed,
        });
    }
    s
}

fn ms1(e: &[u8]) -> String {
    mr_codec::root::entropy_plate_string(e).unwrap()
}

/// A sheet image of one QR per payload.
fn sheet_image(payloads: &[&[u8]]) -> image::GrayImage {
    use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
    let mut img =
        image::GrayImage::from_pixel(300 * payloads.len() as u32, 320, image::Luma([255]));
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
                    img.put_pixel(
                        24 + 300 * slot as u32 + x as u32,
                        24 + y as u32,
                        image::Luma([0]),
                    );
                }
            }
        }
    }
    img
}

/// A PNG of one QR per payload, written under the build's temp folder.
pub(super) fn sheet_png(name: &str, payloads: &[&[u8]]) -> String {
    let img = sheet_image(payloads);
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mr274-{}-{name}-{id}.png", std::process::id()));
    img.save(&path).unwrap();
    path.to_str().unwrap().to_owned()
}

fn said(ui: &Script, text: &str) -> bool {
    ui.said.iter().any(|t| t.contains(text))
}

/// A photo that holds one of two seeds, a foreign seed and an unrecognised
/// record credits that one seed only: the other stays pending, the foreign
/// and unrecognised records are counted and reported, and the series does not
/// finish (it still asks for the next input, here `single`).
#[test]
fn photo_with_one_of_two_seeds_leaves_the_other_pending_and_reports_extras() {
    let png = sheet_png("pending", &[&seed(1), &seed(9), b"unrelated"]);
    let mut ui = Script::new(&["photo", &png, "single"]);
    let mut s = series_session(&mut ui, &[seed(1), seed(2)]);
    let matched = s.read_seed_series(&[0, 1]).ok().expect("series");
    drop(s);
    let _ = std::fs::remove_file(&png);
    assert_eq!(matched.into_iter().collect::<Vec<_>>(), [0]);
    assert!(
        ui.answers.is_empty(),
        "the series ended early: {:?}",
        ui.said
    );
    assert!(
        !said(&ui, "BANNER ALL SEED BACKUPS MATCHED"),
        "{:?}",
        ui.said
    );
    assert!(said(&ui, "1 of 2 seeds matched"), "{:?}", ui.said);
    assert!(
        said(
            &ui,
            "1 seed(s) outside this sitting; 1 unrecognized QR record(s)"
        ),
        "{:?}",
        ui.said
    );
}

/// A seed twice, two backups of one seed, a foreign seed and an unreadable
/// line each leave the earlier match intact and credit nothing new.
#[test]
fn duplicate_conflicting_foreign_and_bad_records_keep_prior_matches() {
    let (a, b) = (ms1(&seed(1)), ms1(&seed(2)));
    let foreign = ms1(&seed(9));
    let mut ui = Script::new(&[&a, &a, &b, &foreign, "not a seed", "single"]);
    // Plates 1 and 2 are two backups of one seed.
    let mut s = series_session(&mut ui, &[seed(1), seed(2), seed(2)]);
    let matched = s.read_seed_series(&[0, 1, 2]).ok().expect("series");
    drop(s);
    assert_eq!(matched.into_iter().collect::<Vec<_>>(), [0]);
    assert!(ui.answers.is_empty(), "{:?}", ui.said);
    for text in [
        "Already checked",
        "More than one backup",
        "No match in this sitting.",
        "Could not read a seed",
    ] {
        assert!(said(&ui, text), "no {text:?}: {:?}", ui.said);
    }
}

/// The camera's consent gate, line mode: the valve fires once the camera is
/// chosen (while the camera's buffers are prepared), the phrase is asked before
/// any frame is read, and `no` is the typed stop.
#[test]
fn ms_hard_valve_gate_camera_line_mode_before_frame() {
    crate::hardening::note_network("main");
    crate::sheet::fake_camera_for_test(Some(sheet_image(&[&seed(1)])));
    let mut ui = Script::new(&["", "no"]);
    ui.fire_on_ask = true;
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(
        s.read_sheet(true, &mut None, "").is_err(),
        "a refusal is the stop"
    );
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
}

/// The same in the TUI's live preview: the phrase comes before the first frame.
#[test]
fn ms_hard_valve_gate_camera_tui_before_frame() {
    crate::hardening::note_network("main");
    crate::sheet::fake_camera_for_test(Some(sheet_image(&[&seed(1)])));
    let mut ui = Script::tui(&["", "no"]);
    ui.fire_on_ask = true;
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    assert!(
        s.read_sheet(true, &mut None, "").is_err(),
        "a refusal is the stop"
    );
    assert_eq!(crate::wipe::stop_code(), 130);
    drop(s);
    assert_eq!(asked(&ui), 1, "{:?}", ui.said);
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
}

/// A camera capture is no photo: no capture, good or failed, tells the holder
/// to delete a photo (ST-SS-02 follows `photo` only; Brian's Q2(b)).
#[test]
fn series_camera_capture_never_warns_to_delete_a_photo() {
    for frame in [Some(sheet_image(&[&seed(1)])), None] {
        let good = frame.is_some();
        crate::hardening::note_network("signet");
        crate::sheet::fake_camera_for_test(frame);
        let mut ui = Script::new(&["camera", "", "single"]);
        let mut s = series_session(&mut ui, &[seed(1), seed(2)]);
        let matched = s.read_seed_series(&[0, 1]).ok().expect("series");
        drop(s);
        assert!(ui.answers.is_empty(), "{:?}", ui.said);
        assert_eq!(matched.len(), usize::from(good), "{:?}", ui.said);
        let outcome = if good {
            "1 of 2 seeds matched"
        } else {
            "Camera capture failed"
        };
        assert!(said(&ui, outcome), "{:?}", ui.said);
        assert!(!said(&ui, "Delete the photo now"), "{:?}", ui.said);
    }
}

// ---- A2 rows 12, 12a, 12b (FIX A2 section 6.1): the creator read-back legs, default mode ----

const ST_HARD_17_HEAD: &str = "This sheet picture cannot be read here: ";
const ST_HARD_17_TAIL: &str = "Use the scanner or type the records instead.";

/// The path of a regular file that is no image (the probe refuses before any read).
fn refused_photo_path() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").to_owned()
}

/// Row 12 (I-2): the creator recovery sheet's photo path, default mode, the probe refused:
/// ST-HARD-17 is shown and nothing is decoded.
#[test]
fn ms_eos_probe_default_refused_creator_readback() {
    crate::hardening::note_network("signet");
    crate::valve::refuse_probe_for_test(libc::ENOMEM);
    let path = refused_photo_path();
    let mut ui = Script::new(&[&path, "", ""]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    let _ = s.verify_creator_capture(false);
    drop(s);
    assert!(said(&ui, ST_HARD_17_HEAD), "{:?}", ui.said);
    assert!(said(&ui, ST_HARD_17_TAIL), "{:?}", ui.said);
    assert!(!said(&ui, "CREATOR SHEET VERIFIED"), "{:?}", ui.said);
    assert!(!crate::valve::fired(), "default mode never fires the valve");
}

/// Row 12a (P-1): the `Verify holder kit` photo path says ST-HARD-17 then holds, as for any
/// photo it cannot decode.
#[test]
fn ms_eos_probe_default_refused_holder_kit() {
    crate::hardening::note_network("signet");
    crate::valve::refuse_probe_for_test(libc::ENOMEM);
    let path = refused_photo_path();
    let mut ui = Script::new(&[&path]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    let _ = s.verify_holder_capture(crate::tui::recovery_sheet::Action::Photo, &[]);
    drop(s);
    // After ST-HARD-17 the leg holds the screen, as it does for any photo it cannot decode.
    assert_eq!(ui.holds, 1, "the leg did not hold: {:?}", ui.said);
    let at = ui
        .said
        .iter()
        .position(|t| t.starts_with(ST_HARD_17_HEAD))
        .unwrap_or_else(|| panic!("no ST-HARD-17 in {:?}", ui.said));
    assert!(ui.said[at].ends_with(ST_HARD_17_TAIL), "{:?}", ui.said);
    assert!(
        !said(&ui, "HOLDER KIT"),
        "nothing was decoded: {:?}",
        ui.said
    );
}

/// Row 12b (P-1): the creator read-back's camera leg, the probe refused: ST-HARD-17, then the
/// leg's existing capture-failure return; nothing decoded.
#[test]
fn ms_eos_probe_default_refused_creator_camera() {
    crate::hardening::note_network("signet");
    crate::valve::refuse_probe_for_test(libc::ENOMEM);
    crate::sheet::fake_camera_for_test(Some(sheet_image(&[&seed(1)])));
    let mut ui = Script::tui(&["", "", ""]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    let _ = s.verify_creator_capture(true);
    drop(s);
    assert!(said(&ui, ST_HARD_17_HEAD), "{:?}", ui.said);
    assert!(said(&ui, ST_HARD_17_TAIL), "{:?}", ui.said);
    assert!(!said(&ui, "CREATOR SHEET VERIFIED"), "{:?}", ui.said);
}

/// A terminal for the binary-scan rows: scripted keys; a scan counts itself, fires the valve
/// while it waits and reads nothing.
struct Scan {
    keys: VecDeque<crate::tui::keys::Key>,
    frames: std::rc::Rc<std::cell::RefCell<String>>,
    scans: std::rc::Rc<std::cell::Cell<usize>>,
}

impl crate::tui::Port for Scan {
    fn size(&mut self) -> (u16, u16) {
        (100, 60)
    }
    fn write(&mut self, frame: &Zeroizing<String>) {
        self.frames.borrow_mut().push_str(frame);
    }
    fn event(&mut self) -> crate::tui::Event {
        self.keys
            .pop_front()
            .map_or(crate::tui::Event::Eof, crate::tui::Event::Key)
    }
    fn raw_seed(&mut self, _length: usize) -> Option<Zeroizing<Vec<u8>>> {
        self.scans.set(self.scans.get() + 1);
        crate::valve::fire_for_test(12);
        Some(Zeroizing::new(Vec::new()))
    }
}

/// `seed_scan_line("raw12")` on `main` with `lines` typed: what it returned, what was drawn,
/// how many scans ran and whether any typed key was left unread.
fn scan(lines: &[&str], fired_before: bool) -> (Option<String>, String, usize, usize) {
    crate::hardening::test_mainnet();
    let keys = lines
        .iter()
        .flat_map(|l| {
            l.bytes()
                .map(crate::tui::keys::Key::Byte)
                .chain([crate::tui::keys::Key::Enter])
        })
        .collect();
    let frames = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let scans = std::rc::Rc::new(std::cell::Cell::new(0));
    let port = Scan {
        keys,
        frames: std::rc::Rc::clone(&frames),
        scans: std::rc::Rc::clone(&scans),
    };
    let mut ui = crate::tui::Tui::with_port(port, false);
    if fired_before {
        crate::valve::fire_for_test(12);
    }
    let got = crate::net::Ui::seed_scan_line(&mut ui, Zeroizing::new("raw12".to_owned()))
        .map(|z| z.to_string());
    // What a further read gets is what the call left unread.
    let mut left = 0;
    while crate::net::Ui::ask(&mut ui).is_some() {
        left += 1;
    }
    drop(ui);
    let drawn = frames.borrow().clone();
    (got, drawn, scans.get(), left)
}

/// The words of ST-HARD-13 that no other line holds, short enough not to wrap.
const GATE: &str = "can no longer keep";

/// The valve fires during a binary scan that fails; the retry read asks the
/// phrase first, and takes the seed line only after it.
#[test]
fn ms_hard_valve_gate_raw_retry() {
    let (got, drawn, scans, left) = scan(&[PHRASE, "seed line"], false);
    assert!(drawn.contains(GATE), "no consent before the retry read");
    assert_eq!(got.as_deref(), Some("seed line"));
    assert_eq!((scans, left), (1, 0));
}

/// A refused phrase at the retry gate stops; the seed line is not read.
#[test]
fn ms_hard_valve_gate_raw_retry_refused() {
    let (got, drawn, scans, left) = scan(&["no", "seed line"], false);
    assert!(drawn.contains(GATE), "no consent before the retry read");
    assert_eq!(got, None, "the seed line was read after a refusal");
    assert_eq!((scans, left), (1, 1));
}

/// The valve fired while the holder's line was awaited; no scan starts
/// before the consent.
#[test]
fn ms_hard_valve_gate_raw_first_scan() {
    let (got, drawn, scans, _) = scan(&["no"], true);
    assert!(drawn.contains(GATE), "no consent before the scan");
    assert_eq!(got, None);
    assert_eq!(scans, 0, "the scan started without the consent");
    assert!(!drawn.contains("Ready for binary"), "{drawn}");
}

/// ST-HARD-07 on the stick (B6): the strict `<next>`, written or not, never the ordinary host's.
#[test]
fn ms_eos_strict_st_hard_07_next() {
    crate::hardening::select_memory_mode_for_test(true);
    let mut ui = Script::new(&[]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    for written in [false, true] {
        s.written = written;
        let t = s.st_hard_07();
        assert!(
            t.ends_with(" Report this: the mr-sitting-stick's limit is too small for this plan."),
            "{t}"
        );
        assert!(!t.contains("To go on"), "{t}");
    }
}

#[test]
fn marked_session_queues_lock_failure_for_fallback() {
    let mut ui = Script::tui(&[]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    crate::valve::mark_stopping_for_test(libc::ENOMEM);
    let notice = s.st_hard_07();
    assert!(!wipe::pending_contains(&notice));
    assert_eq!(s.stopped(), 32);
    assert!(wipe::pending_contains(&notice));
    crate::valve::clear_stopping_for_test();
    wipe::wipe_texts_shown();
    drop(s);
    assert!(ui.said.contains(&notice));
}

#[test]
fn mismatched_phone_block_has_no_success_banner() {
    use mr_codec::seeds::{Seed, SeedLanguage};
    use mr_codec::sitting::handback::{HandBack, Hot};
    let p = mr_codec::sitting::plan::parse(include_bytes!("../../tests/fixtures/plan-full.txt"))
        .unwrap();
    let entropy = [1; 16];
    let plate = mr_codec::root::entropy_plate_string(&entropy).unwrap();
    let seed = Seed::from_entropy(SeedLanguage::English, &entropy, "").unwrap();
    let keys = p
        .hot
        .as_ref()
        .unwrap()
        .paths
        .iter()
        .map(|path| {
            let key = seed
                .xpub_at(&path.parse().unwrap(), p.network.parse().unwrap())
                .unwrap();
            format!(
                "[{}/{}]{key}",
                seed.master_fingerprint(),
                path.trim_start_matches("m/")
            )
        })
        .collect();
    let h = HandBack {
        network: p.network.clone(),
        plan_id: "00000000".into(),
        plan_sha256: "0".repeat(64),
        made_by_version: "0".into(),
        made_by_commit: "0".repeat(8),
        networked: false,
        roots: vec![],
        keys: vec![],
        practice: false,
        hot: Some(Hot {
            letter: 'B',
            words: 24,
            index: 0,
            word1: char::from(b'A' + mr_codec::seeds::letter_of(&entropy)).to_string(),
            parent_passphrase: false,
            seat: None,
            keys,
            verified: None,
        }),
    };
    let mut ui = Script::tui(&[&plate, ""]);
    let result = crate::verify::run(&p, &h, Some(crate::verify::Selector::Hot), false, &mut ui);
    assert!(
        matches!(result, Err(crate::verify::Stop(t,1)) if t.contains("it records 24 words, and this plate has 12"))
    );
    assert!(!ui.said.iter().any(|s| s.starts_with("BANNER ")));
}

#[test]
fn partial_photo_feedback_keeps_the_version_sentence() {
    let line = include_str!("../../../../testdata/version-rule.tsv")
        .lines()
        .find(|l| l.starts_with("ms1-version-2\t"))
        .unwrap();
    let fields: Vec<_> = line.split('\t').collect();
    let png = sheet_png("partial-version", &[&seed(1), fields[3].as_bytes()]);
    let mut ui = Script::new(&["photo", &png, "single"]);
    let mut s = series_session(&mut ui, &[seed(1), seed(2)]);
    assert!(s.read_seed_series(&[0, 1]).is_ok());
    drop(s);
    let _ = std::fs::remove_file(&png);
    assert!(
        ui.said
            .iter()
            .any(|line| line.contains(fields[4]) && line.contains("1 unrecognized QR record"))
    );
}

#[test]
fn device_warning_survives_a_later_cleared_device() {
    let mut ui = Script::new(&[]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    s.device_set(Device::None);
    assert!(wipe::device_q02().is_empty());
    s.device_set(Device::Left);
    s.device_set(Device::None);
    assert!(wipe::device_q02().contains("erase-sealed"));
}
