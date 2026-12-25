//! The session's screens that read a typed or photographed `ms1`, driven one
//! string at a time for `versioning_sitting_readers` (R59), and the scan
//! screen with them. Each gives what the screen said.

use super::*;
use crate::net::ScanScope;
use crate::sheet::Sheet;
use crate::tui::keys::Key;
use crate::tui::recovery_sheet::Action;
use crate::tui::{Event, Port, Tui};
use moh_backups::Medium;

/// A terminal that gives `events` in turn and then ends; `painted` is all it
/// was sent.
struct Keys {
    events: std::collections::VecDeque<Event>,
    painted: std::rc::Rc<std::cell::RefCell<String>>,
}

impl Port for Keys {
    fn size(&mut self) -> (u16, u16) {
        // Wide, so that no sentence on the screen is broken.
        (4000, 40)
    }
    fn write(&mut self, frame: &Zeroizing<String>) {
        self.painted.borrow_mut().push_str(frame);
    }
    fn event(&mut self) -> Event {
        self.events.pop_front().unwrap_or(Event::Eof)
    }
}

/// The scan screen on `events`: what it painted, and the batch it accepted.
fn scan(initial: Option<&Sheet>, events: Vec<Event>) -> (String, Option<Sheet>) {
    let painted = std::rc::Rc::default();
    let port = Keys {
        events: events.into(),
        painted: std::rc::Rc::clone(&painted),
    };
    let mut ui = Tui::with_port(port, false);
    let taken = match initial {
        Some(sheet) => crate::net::Ui::complete_scan(&mut ui, ScanScope::Creator, sheet),
        None => crate::net::Ui::scan_batch(&mut ui, ScanScope::Creator),
    };
    let text = painted.borrow().clone();
    (text, taken.flatten())
}

/// The scan screen with `lines` typed and then `check` pressed.
pub(crate) fn scan_typed(lines: &[String], check: Key) -> (String, Option<Sheet>) {
    let mut events: Vec<Event> = lines
        .join("\n")
        .bytes()
        .map(|b| Event::Key(if b == b'\n' { Key::Enter } else { Key::Byte(b) }))
        .collect();
    events.push(Event::Key(check));
    events.push(Event::Key(Key::Esc));
    scan(None, events)
}

/// A `Ui` that says `y` to a yes/no question and gives `answers` in turn to
/// everything else; then the input ends.
struct Script {
    said: Vec<String>,
    answers: std::collections::VecDeque<String>,
    asked: usize,
}

impl crate::net::Ui for Script {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn result_banner(&mut self, _positive: bool, heading: &str) {
        self.said.push(format!("BANNER {heading}"));
    }
    /// A photo that needs more scans opens the scan screen over it.
    fn complete_scan(&mut self, _scope: ScanScope, initial: &Sheet) -> Option<Option<Sheet>> {
        let (painted, _) = scan(Some(initial), vec![Event::Key(Key::Esc)]);
        self.said.push(painted);
        Some(None)
    }
    fn ask(&mut self) -> Option<String> {
        self.asked += 1;
        if self.asked > 20 {
            return None;
        }
        if self.said.last().is_some_and(|t| t.contains("y = yes")) {
            return Some("y".to_owned());
        }
        self.answers.pop_front()
    }
}

fn plan(name: &str) -> &'static Plan {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .expect("a plan fixture");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

/// What a session on `plan` says while `screen` runs on `answers`.
fn run(plan: &'static Plan, answers: &[&str], screen: impl FnOnce(&mut Session)) -> String {
    let mut ui = Script {
        said: Vec::new(),
        answers: answers.iter().map(|a| (*a).to_owned()).collect(),
        asked: 0,
    };
    let inputs = Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: std::path::Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: std::path::Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    };
    screen(&mut Session::new(inputs, &mut ui));
    ui.said.join("\n")
}

fn made(entropy: &[u8], kind: Kind) -> Made {
    Made {
        key_ix: 0,
        brought: false,
        letter: 'C',
        person: "p".to_owned(),
        role: "r".to_owned(),
        name: "Seed C".to_owned(),
        entropy: Zeroizing::new(entropy.to_vec()),
        pass: Zeroizing::new(String::new()),
        fingerprint: String::new(),
        records: Vec::new(),
        kind,
        asks: false,
        rolls: None,
    }
}

/// A screen of one made seed's plate.
fn on_plate(answers: &[&str], screen: impl FnOnce(&mut Session)) -> String {
    run(plan("plan-c.txt"), answers, |s| {
        s.made = vec![made(&[0x22; 32], Kind::Own)];
        s.build_plates();
        screen(s);
    })
}

pub(crate) fn steel_read_back(s: &str) -> String {
    on_plate(&[s, ""], |x| {
        let _ = x.steel_readback(0, &[0], 0, false);
    })
}

pub(crate) fn plate_check(s: &str) -> String {
    // The first answer is the Enter after the plate is shown.
    on_plate(&["", s, ""], |x| {
        let _ = x.plate_checked(0);
    })
}

pub(crate) fn second_copy_check(s: &str) -> String {
    on_plate(&[s, ""], |x| {
        let _ = x.r2_copy_secret(0, true, None);
    })
}

pub(crate) fn backup_check(s: &str) -> String {
    on_plate(&[s, ""], |x| {
        let _ = x.moh_check(0, Medium::Page, None);
    })
}

pub(crate) fn brought_seed(s: &str) -> String {
    run(plan("plan-c.txt"), &[s, ""], |x| {
        let n = x.inp.plan.keys.len();
        x.brought.resize_with(n, || None);
        x.brought_letters.resize(n, None);
        let _ = x.read_brought_once(0);
    })
}

fn series(answers: &[&str]) -> String {
    run(plan("plan-c-main.txt"), answers, |x| {
        x.made = vec![made(
            &[1; 16],
            Kind::Hot {
                parent: 0,
                words: 12,
                index: 0,
            },
        )];
        x.build_plates();
        let _ = x.read_seed_series(&[0]);
    })
}

pub(crate) fn series_typed(s: &str) -> String {
    series(&[s, "single"])
}

/// The series reading a photo of one QR code holding `s`: what is on the
/// terminal when it waits again (the real screen, which clears on a redraw).
pub(crate) fn series_photo(s: &str) -> String {
    series_photo_screen(&[s])
}

/// A terminal that keeps the last frame it was sent.
struct Last {
    events: std::collections::VecDeque<Event>,
    frame: std::rc::Rc<std::cell::RefCell<String>>,
}

impl Port for Last {
    fn size(&mut self) -> (u16, u16) {
        (4000, 40)
    }
    fn write(&mut self, frame: &Zeroizing<String>) {
        self.frame.borrow_mut().clone_from(frame);
    }
    fn event(&mut self) -> Event {
        self.events.pop_front().unwrap_or(Event::Eof)
    }
}

/// The screen after the series has read a photo of `payloads`.
fn series_photo_screen(payloads: &[&str]) -> String {
    let bytes: Vec<&[u8]> = payloads.iter().map(|s| s.as_bytes()).collect();
    let path = valve_gate_tests::sheet_png("versioning", &bytes);
    let events = format!("photo\n{path}\n")
        .bytes()
        .map(|b| Event::Key(if b == b'\n' { Key::Enter } else { Key::Byte(b) }))
        .collect();
    let frame = std::rc::Rc::default();
    let port = Last {
        events,
        frame: std::rc::Rc::clone(&frame),
    };
    let mut ui = Tui::with_port(port, false);
    let plan = plan("plan-c-main.txt");
    let inputs = Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: std::path::Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: std::path::Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    };
    {
        let mut x = Session::new(inputs, &mut ui);
        x.made = vec![made(
            &[1; 16],
            Kind::Hot {
                parent: 0,
                words: 12,
                index: 0,
            },
        )];
        x.build_plates();
        let _ = x.read_seed_series(&[0]);
    }
    let _ = std::fs::remove_file(&path);
    let screen = frame.borrow().clone();
    screen
}

/// A photo that holds an `ms1` of another release does not end with all seed
/// backups matched: the string counts as an unrecognized record, and its
/// version text is on the screen that waits.
#[test]
fn versioning_series_photo_verdict() {
    let vectors = include_str!("../../../../testdata/version-rule.tsv");
    let row = |id: &str| {
        let line = vectors
            .lines()
            .find(|l| l.split('\t').next() == Some(id))
            .unwrap();
        let f: Vec<&str> = line.split('\t').collect();
        (f[3], f[4])
    };
    let good = mr_codec::root::entropy_plate_string(&[1; 16]).unwrap();
    let version = row("ms1-version-2");
    let kind = row("ms1-kind-1");
    let upper = version.0.to_ascii_uppercase();
    let strays = [
        vec![version],
        vec![row("ms1-version-1-length-33")],
        vec![row("ms1-version-1-length-40")],
        vec![(upper.as_str(), version.1)],
        vec![version, kind],
    ];
    for stray in strays {
        let mut payloads = vec![good.as_str()];
        payloads.extend(stray.iter().map(|s| s.0));
        let screen = series_photo_screen(&payloads);
        assert!(
            screen.contains("PLANNED SEEDS MATCHED · CHECK SHEET"),
            "{screen}"
        );
        assert!(!screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
        assert!(
            screen.contains("found an unrecognized QR record"),
            "{screen}"
        );
        for (_, sentence) in &stray {
            assert!(screen.contains(sentence), "{sentence}: {screen}");
        }
    }
    // With no seed of this sitting beside them, each one is counted.
    let screen = series_photo_screen(&[version.0, kind.0]);
    for text in [version.1, kind.1, "2 unrecognized QR record(s)"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
}

/// A photo that holds a damaged `ms1` of this release beside the good seed
/// does not end with all seed backups matched; a good `mk1` there does.
#[test]
fn versioning_series_photo_damaged() {
    let good = mr_codec::root::entropy_plate_string(&[1; 16]).unwrap();
    // `good` with the character at `at` changed to another of the alphabet.
    let changed = |at: usize| {
        let mut s = good.to_string();
        let to = if &s[at..=at] == "q" { "p" } else { "q" };
        s.replace_range(at..=at, to);
        s
    };
    let last = changed(good.len() - 1);
    let middle = changed(good.len() / 2);
    for damaged in [&last, &middle, &last.to_ascii_uppercase()] {
        let screen = series_photo_screen(&[good.as_str(), damaged]);
        assert!(
            screen.contains("PLANNED SEEDS MATCHED · CHECK SHEET"),
            "{damaged}: {screen}"
        );
        assert!(!screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
        assert!(
            screen.contains("found an unrecognized QR record"),
            "{damaged}: {screen}"
        );
        let alone = series_photo_screen(&[damaged]);
        assert!(
            alone.contains("1 unrecognized QR record(s)"),
            "{damaged}: {alone}"
        );
    }
    let mk1 = "mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql";
    let screen = series_photo_screen(&[good.as_str(), mk1]);
    assert!(screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
}

/// A photo that holds a damaged `mr1` or `mk1`, or one of another release,
/// beside the good seed does not end with all seed backups matched.
#[test]
fn versioning_series_photo_public_cards() {
    let good = mr_codec::root::entropy_plate_string(&[1; 16]).unwrap();
    let mut rows = 0;
    for line in include_str!("../../../../testdata/version-rule.tsv").lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [_, "mr1" | "mk1", "version", strings, sentence, ..] = f[..] else {
            continue;
        };
        let stray = strings.split(',').next().unwrap_or_default();
        if rows % 9 == 0 {
            let screen = series_photo_screen(&[good.as_str(), stray]);
            assert!(!screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
            assert!(screen.contains(sentence), "{sentence}: {screen}");
        }
        rows += 1;
    }
    assert!(rows > 90, "{rows}");
    // A good `mr1` of any wallet, then the same with its last character changed.
    let whole = "mr1pqtz7g65x9ql27ejqpqggqpsfs2ye5hdsqyeeuqdlnd53qja4rke";
    let screen = series_photo_screen(&[good.as_str(), whole]);
    assert!(screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
    let damaged = "mr1pqtz7g65x9ql27ejqpqggqpsfs2ye5hdsqyeeuqdlnd53qja4rkq";
    let screen = series_photo_screen(&[good.as_str(), damaged]);
    assert!(!screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
    assert!(
        screen.contains("found an unrecognized QR record"),
        "{screen}"
    );
    // A sheet's `mk1` carries its seat prefix. A damaged one, with or without
    // it, is not matched; the good set with prefixes is.
    let set = include_str!("../../../../testdata/version-rule.tsv")
        .lines()
        .find_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (f[0] == "mk1-ok-set").then(|| f[3])
        })
        .expect("the row");
    let keys: Vec<&str> = set.split(',').collect();
    let seated: Vec<String> = keys.iter().map(|k| format!("@0={k}")).collect();
    let screen = series_photo_screen(&[good.as_str(), &seated[0], &seated[1]]);
    assert!(screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
    let damaged = format!("{}q", &keys[0][..keys[0].len() - 1]);
    for line in [format!("@0={damaged}"), damaged] {
        let screen = series_photo_screen(&[good.as_str(), line.as_str()]);
        assert!(
            !screen.contains("ALL SEED BACKUPS MATCHED")
                && screen.contains("found an unrecognized QR record"),
            "{line}: {screen}"
        );
    }
    // A whole card whose strings each read and whose content does not: every
    // string is a record of its own, so the fault shows only when they are put
    // together. A whole good card beside the seed stays as today.
    let mut faulty = 0;
    for line in include_str!("../../../../testdata/version-rule.tsv").lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [id, "mr1" | "mk1", _, strings, sentence, ..] = f[..] else {
            continue;
        };
        let mut payloads = vec![good.as_str()];
        payloads.extend(strings.split(','));
        match id {
            "mr1-content-version-2"
            | "mr1-carried-md1-version-2"
            | "mk1-content-version-2"
            | "mk1-content-reserved-09"
            | "mk1-single-content-version-0" => {
                let screen = series_photo_screen(&payloads);
                assert!(!screen.contains("ALL SEED BACKUPS MATCHED"), "{screen}");
                assert!(screen.contains(sentence), "{sentence}: {screen}");
                faulty += 1;
            }
            // Cards refused for another reason than the version rule.
            "mr1-old-1"
            | "mr1-content-chunk-flag"
            | "mr1-content-version-2-three-slices"
            | "mk1-content-version-2-hash-wrong" => {
                let screen = series_photo_screen(&payloads);
                assert!(
                    !screen.contains("ALL SEED BACKUPS MATCHED"),
                    "{id}: {screen}"
                );
                assert!(
                    screen.contains("found an unrecognized QR record"),
                    "{id}: {screen}"
                );
                faulty += 1;
            }
            "mr1-ok-two-chunks" | "mr1-ok-four-chunks" | "mk1-ok-set" => {
                let screen = series_photo_screen(&payloads);
                assert!(
                    screen.contains("ALL SEED BACKUPS MATCHED"),
                    "{id}: {screen}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(faulty, 9);
    // A string of a card that reads is never blamed, and more than 256 ways to
    // put a set together are not read (R49). The other strings are the good
    // card's second chunk with another content and a checksum of its own.
    let two = include_str!("../../../../testdata/version-rule.tsv")
        .lines()
        .find_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (f[0] == "mr1-ok-two-chunks").then(|| f[3])
        })
        .expect("the row");
    let two: Vec<&str> = two.split(',').collect();
    let symbols = mr_codec::codex32::unwrap(two[1]).unwrap();
    let other = |k: u16| {
        let mut changed = symbols.clone();
        changed[12] ^= (k & 31) as u8;
        changed[13] ^= (k >> 5) as u8;
        mr_codec::codex32::wrap(&changed).unwrap()
    };
    // (other strings, entries): 256 ways, then 257.
    for (others, entries) in [(1, 1), (255, 255), (256, 258)] {
        let mut lines: Vec<String> = two.iter().map(|s| (*s).to_owned()).collect();
        lines.extend((1..=others).map(other));
        let sheet = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
        assert_eq!(sheet.unread_public().count(), entries, "{others}");
    }
}

/// The strings of one row of the shared vectors.
fn row(id: &str) -> Vec<String> {
    include_str!("../../../../testdata/version-rule.tsv")
        .lines()
        .find_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0] == id).then(|| f[3].split(',').map(str::to_owned).collect())
        })
        .expect("the row")
}

/// Whether `payloads` beside the good seed end with all seed backups matched.
fn green(payloads: &[&str]) -> bool {
    let good = mr_codec::root::entropy_plate_string(&[1; 16]).unwrap();
    let mut all = vec![good.as_str()];
    all.extend(payloads);
    series_photo_screen(&all).contains("ALL SEED BACKUPS MATCHED")
}

/// An `mr1` chunk with another index, and a checksum of its own.
fn index(s: &str, i: u8) -> String {
    let mut d = mr_codec::codex32::unwrap(s).unwrap();
    d[6] = (d[6] & 0b11000) | (i >> 3);
    d[7] = (d[7] & 0b00011) | ((i & 7) << 2);
    mr_codec::codex32::wrap(&d).unwrap()
}

/// The same with another count.
fn count(s: &str, n: u8) -> String {
    let mut d = mr_codec::codex32::unwrap(s).unwrap();
    let w = n - 1;
    d[5] = (d[5] & 0b10000) | (w >> 2);
    d[6] = (d[6] & 0b00111) | ((w & 3) << 3);
    mr_codec::codex32::wrap(&d).unwrap()
}

/// The same with another content.
fn body(s: &str, k: u8) -> String {
    let mut d = mr_codec::codex32::unwrap(s).unwrap();
    d[12] ^= k;
    mr_codec::codex32::wrap(&d).unwrap()
}

/// 8 slots of 2 strings: 256 ways, for the set id `id`.
fn hostile(id: u32) -> Vec<String> {
    let two = row("mr1-ok-two-chunks");
    let mut d = mr_codec::codex32::unwrap(&two[1]).unwrap();
    let old = d.clone();
    // Bits 6 to 25 hold the set id.
    d[1] = (old[1] & 0b10000) | ((id >> 16) & 0xf) as u8;
    d[2] = ((id >> 11) & 31) as u8;
    d[3] = ((id >> 6) & 31) as u8;
    d[4] = ((id >> 1) & 31) as u8;
    d[5] = (old[5] & 0b01111) | (((id & 1) as u8) << 4);
    let s = mr_codec::codex32::wrap(&d).unwrap();
    (0..8)
        .flat_map(|i| {
            let c = index(&count(&s, 8), i);
            [c.clone(), body(&c, 1)]
        })
        .collect()
}

/// No string that no card can use ends green.
#[test]
fn rv_row_unusable() {
    let two = row("mr1-ok-two-chunks");
    let (a, b) = (two[0].as_str(), two[1].as_str());
    let mut passed = Vec::new();
    for (name, payloads) in [
        ("index 5 of 2", vec![index(b, 5)]),
        ("count 1 index 1", vec![count(b, 1)]),
        (
            "mr1 with =",
            // What follows the `=` reads alone: the whole line is the code.
            vec![format!("mr1pjvf9sgqypggyq74a={a}")],
        ),
        ("two chunks 0", vec![a.to_owned(), body(a, 3)]),
        ("rs1", vec!["rs1/0123456789abcdef/900/0/abcdef".to_owned()]),
    ] {
        let refs: Vec<&str> = payloads.iter().map(String::as_str).collect();
        if green(&refs) {
            passed.push(name);
        }
    }
    assert!(green(&[a, b]), "the good set");
    assert_eq!(passed, Vec::<&str>::new());
}

/// One worker thread for the whole sheet, however many sets, ways and strings:
/// a locked sitting fills each new thread's whole stack. std numbers threads in
/// order, so the row counts every thread made while the sheet is judged,
/// wherever it is made. It does so alone in a process of its own.
#[test]
fn rv_row_cost() {
    const ALONE: &str = "MR_RV_ROW_COST_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "session::versioning_readers::rv_row_cost",
                "--test-threads=1",
            ])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&child.stdout);
        assert!(
            child.status.success() && out.contains("1 passed"),
            "{out}{}",
            String::from_utf8_lossy(&child.stderr)
        );
        return;
    }
    let number = || {
        let made = std::thread::spawn(|| {});
        let id = format!("{:?}", made.thread().id());
        made.join().unwrap();
        id.trim_start_matches("ThreadId(")
            .trim_end_matches(')')
            .parse::<u64>()
            .unwrap()
    };
    let lines: Vec<String> = (0x4321..0x4325).flat_map(hostile).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let sheet = crate::sheet::photographed(&refs);
    let before = number();
    assert_eq!(sheet.unread_public().count(), 64);
    assert_eq!(number() - before - 1, 1, "threads made");
}

/// A screen that is given the path of a picture of `payloads`.
fn on_picture(payloads: &[String], screen: impl FnOnce(&mut Session)) -> String {
    let bytes: Vec<&[u8]> = payloads.iter().map(String::as_bytes).collect();
    let path = valve_gate_tests::sheet_png("versioning", &bytes);
    let said = run(plan("plan-c.txt"), &[&path], screen);
    let _ = std::fs::remove_file(&path);
    said
}

/// The creator's read-back screen, given a picture of `payloads`.
pub(crate) fn creator_capture(payloads: &[String]) -> String {
    on_picture(payloads, |x| {
        let _ = x.verify_creator_capture(false);
    })
}

/// The holder kit check, given a picture of `payloads`.
pub(crate) fn holder_capture(payloads: &[String]) -> String {
    on_picture(payloads, |x| {
        let _ = x.verify_holder_capture(Action::Photo, &[]);
    })
}

/// The creator's read-back of `photo`.
pub(crate) fn creator_photo(photo: &crate::sheet::Sheet) -> Result<(), String> {
    let mut out = Ok(());
    let said = run(plan("plan-c.txt"), &[], |x| {
        if let Ok(r) = x.verify_creator_photo(photo) {
            out = r;
        }
    });
    out.map_err(|e| format!("{e}\n{said}"))
}

#[test]
fn kit_card_too_many_choices_and_first_sentence() {
    let mut group = hostile(7);
    group.push(body(&group[0], 2));
    assert!(
        crate::kit::unread_card(&group)
            .unwrap()
            .contains("too many different strings")
    );
    for (first, second) in [(2, 3), (3, 2)] {
        let mut inputs = row(&format!("mr1-version-{first}-single"));
        inputs.extend(row(&format!("mr1-version-{second}-single")));
        let expected = format!("mr1 version {first} is not one this release reads (it reads 1)");
        assert_eq!(
            crate::kit::unread_card(&inputs).as_deref(),
            Some(expected.as_str())
        );
    }
}

#[test]
fn separate_chunk_sets_do_not_create_conflicting_slots() {
    let a = hostile(7);
    let b = hostile(8);
    // Each partial set has a single part at index zero. Combining them
    // would create a duplicate position and blame both.
    assert_eq!(crate::sheet::unread_cards(&[&a[0], &b[0]]), (vec![], None));
    assert_eq!(crate::sheet::unread_cards(&[&a[0], &a[1]]).0.len(), 2);
}

#[test]
fn kit_keeps_version_refusal_even_when_each_chunk_has_a_good_pair() {
    let a = row("mr1-ok-two-chunks");
    let b = [body(&a[0], 1), body(&a[1], 1)];
    // Model two readable pairs sharing a set id, with unreadable cross-pairs.
    let decision = crate::sheet::judge_cards(&[&a[0], &b[0], &a[1], &b[1]], |pair| {
        ((pair[0] == a[0]) != (pair[1] == a[1])).then(|| Some("unsupported".to_owned()))
    });
    assert!(decision.0.is_empty());
    assert_eq!(
        crate::kit::refusal(decision).as_deref(),
        Some("unsupported")
    );
}
