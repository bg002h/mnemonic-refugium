//! Rows of the minimal owner-heir journey (MOH) that run in the session's own scope.

use super::*;
use mr_codec::sitting::blob;

fn made(letter: char, kind: Kind, fill: u8) -> Made {
    Made {
        key_ix: 0,
        brought: false,
        letter,
        person: "p".to_owned(),
        role: "r".to_owned(),
        name: format!("Seed {letter}"),
        entropy: Zeroizing::new(vec![fill; 32]),
        pass: Zeroizing::new(String::new()),
        fingerprint: String::new(),
        records: Vec::new(),
        kind,
        asks: false,
        rolls: None,
    }
}

fn plan_c() -> &'static Plan {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c.txt"),
    )
    .expect("plan-c.txt");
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

/// M-35 (E-SIT-83): a backup page is titled by where it may go (the full title); a steel
/// backup and its payload carry the short form; root 10 and up has no number on steel.
#[test]
fn b8_titles_by_destination_and_steel_short_forms() {
    let mut ui = crate::net::LineUi;
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    s.made = vec![
        made(
            '-',
            Kind::Root {
                number: 1,
                children: Vec::new(),
            },
            0x55,
        ),
        made(
            '-',
            Kind::Root {
                number: 10,
                children: Vec::new(),
            },
            0x66,
        ),
        made('C', Kind::Own, 0x22),
    ];
    s.build_plates();
    let page: Vec<&str> = s.plates.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(
        page,
        [
            "ROOT 1: OFFLINE COMPUTER ONLY",
            "ROOT 10: OFFLINE COMPUTER ONLY",
            "SEED C: SIGNING DEVICE ONLY"
        ]
    );
    let steel: Vec<String> = s.plates.iter().map(PlateRec::steel_title).collect();
    assert_eq!(
        steel,
        ["ROOT 1: OFFLINE PC", "ROOT: OFFLINE PC", "SEED C: DEVICE"]
    );
    // The payload and the blob take every short form, and refuse the page form.
    for (p, t) in s.plates.iter().zip(&steel) {
        let ms1 = mr_codec::root::entropy_plate_string(&s.made[p.key].entropy).expect("ms1");
        let payload = mr_codec::sitting::payload::Payload {
            network: "signet".into(),
            plate: p.plate,
            title: t.clone(),
            ms1: Zeroizing::new(ms1),
        };
        mr_codec::sitting::payload::write(&payload).expect("a short title writes");
        let long = mr_codec::sitting::payload::Payload {
            title: p.title.clone(),
            ..payload
        };
        assert!(
            mr_codec::sitting::payload::write(&long).is_err(),
            "{} is a page title, not a payload title",
            p.title
        );
    }
    s.r2_steel = (0..s.plates.len()).collect();
    let set = s.steel_set();
    let words = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo";
    let salt = [0xdeu8; 16];
    let key = PlatesKey {
        key: mr_codec::sitting::sealed::plates_key(words, &salt, 600_000),
        salt,
    };
    s.pw_drawn = Some(Zeroizing::new(words.to_owned()));
    let image = s.steel_image(&set, &key, &[0xfa; 12]).expect("an image");
    let o = blob::open(&image, words).expect("opens");
    let want: Vec<String> = set.iter().map(|&i| s.plates[i].steel_title()).collect();
    assert_eq!(o.titles, Some(want));
}

/// A `Ui` that records what is said and answers nothing.
struct Lines(Vec<String>);

impl crate::net::Ui for Lines {
    fn say(&mut self, text: &str) {
        self.0.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        None
    }
}

/// M-28 (D11): the approval review line shows the median block time and the wallet clock as
/// dates (UTC, `YYYY-MM-DD`), each from its own value; no Unix time is shown.
#[test]
fn moh_review_line_shows_dates_not_unix() {
    let approval = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-1","network":"signet",
            "height":850_000,"median_time":1_899_979_200_i64,"clock":1_900_100_000_i64,
            "policy":"template wsh(pk(@0))\nname F","kits":[]}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    let mut ui = Lines(Vec::new());
    assert_eq!(approval.review(&mut ui), Ok(()));
    let line =
        ui.0.iter()
            .find(|l| l.starts_with("Approved wallet on"))
            .expect("the review line");
    assert_eq!(
        line,
        "Approved wallet on \"signet\" \u{b7} height 850000 \u{b7} median block time 2030-03-17 \u{b7} wallet clock 2030-03-18."
    );
    let flat = ui.0.join("\n");
    let digits = flat
        .as_bytes()
        .split(|b| !b.is_ascii_digit())
        .any(|run| run.len() >= 10);
    assert!(!digits, "a Unix time on screen:\n{flat}");
}

// ---- M3: the owner-heir route skeleton ----

const MOH_PLAN: &str = "refugium-plan 1\nnetwork signet\nplan-id 0000004b\n\nroot 1\nletters B\nperson alice\nrole creator\n\nkey B\nperson alice\nrole creator\nmake grown root 1\nseat @0 m/270028h/1h/0h\n\nkey C\nperson carol\nrole heir\nmake draws\nseat @2 m/270028h/1h/2h\n";
const MOH_PLAN_DRAWN: &str = "refugium-plan 1\nnetwork signet\nplan-id 0000004c\n\nkey B\nperson alice\nrole creator\nmake draws\nseat @0 m/270028h/1h/0h\n\nkey C\nperson carol\nrole heir\nmake draws\nseat @2 m/270028h/1h/2h\n";

fn moh_plan(text: &str) -> &'static Plan {
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(text.as_bytes()).expect("parse"),
    ))
}

/// An owner-heir approval; `switch` is the seed C passphrase switch.
fn moh_approval(switch: bool) -> crate::offline::Offline {
    crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"preset owner-heir",
            "names":{"alice":"Alice","carol":"Carol"},
            "configuration":{"sitting":{"make":[
                {"seed":{"person":0,"kind":"creator"},"make":"grown","passphrase":false},
                {"seed":{"person":1,"kind":"heir"},"make":"draws","passphrase":switch}]}}}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    )
}

/// A `Ui` with a script of answers that records what is said, the headings and the passphrase
/// choice questions.
struct Mh {
    said: Vec<String>,
    heads: Vec<String>,
    answers: std::collections::VecDeque<String>,
    chose: usize,
}

impl Mh {
    fn new(answers: &[&str]) -> Self {
        Self {
            said: Vec::new(),
            heads: Vec::new(),
            answers: answers.iter().map(|a| (*a).to_owned()).collect(),
            chose: 0,
        }
    }
    fn count(&self, needle: &str) -> usize {
        self.said.iter().filter(|l| l.contains(needle)).count()
    }
}

impl crate::net::Ui for Mh {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.answers.pop_front()
    }
    fn task_heading(&mut self, text: &str) {
        self.heads.push(text.to_owned());
    }
    fn has_passphrase_choice(&self) -> bool {
        true
    }
    fn choose_seed_passphrase(&mut self, _brought: bool) -> Option<crate::net::PassphraseChoice> {
        self.chose += 1;
        Some(crate::net::PassphraseChoice::No)
    }
}

fn moh_session(ui: &mut Mh, switch: bool) -> Session<'static, '_> {
    let mut s = Session::new(inputs(moh_plan(MOH_PLAN)), ui);
    s.offline = Some(moh_approval(switch));
    s
}

const B5P_C: &str =
    "Type seed C's passphrase (hidden), then press Enter. Then type it again to confirm.";

/// M-5 (B5, A4): the dice screen of a drawn seed says "Hand-checkable dice: ..." and the last
/// roll goes on at once: "Dice entry complete" is not shown and no Enter is asked.
#[test]
fn moh_b5_no_dice_complete_screen() {
    use crate::tui::keys::Key;
    let keys: Vec<Key> = std::iter::repeat_n(Key::Byte(b'1'), 126).collect();
    let frames = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let port = super::backups_r2_tests::KeyPort::new(&frames, keys);
    let mut tui = crate::tui::Tui::with_port(port, false);
    let mut s = Session::new(inputs(moh_plan(MOH_PLAN)), &mut tui);
    s.offline = Some(moh_approval(false));
    let rolls = s.dice_live("Seed C", "roll", 252, "");
    drop(s);
    drop(tui);
    assert!(rolls.is_ok(), "the last roll goes on with no Enter");
    // The frame wraps the line at its width (its last word falls on the next row): compare the
    // first part, with the white space folded.
    let all = frames
        .borrow()
        .join("\n")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!all.contains("Dice entry complete"), "shown");
    assert!(
        all.contains("Hand-checkable dice: roll one die and type each result, 1 to 6, as it"),
        "B5's line is missing"
    );
}

/// M-6 (B5p, D4): a seed whose passphrase switch is off is asked nothing: no "Use a BIP39
/// passphrase" question, no passphrase entry, no "choice recorded" screen.
#[test]
fn moh_no_passphrase_question() {
    let mut ui = Mh::new(&[]);
    let mut s = moh_session(&mut ui, false);
    let pass = s
        .ask_pass(
            "Seed C",
            "carol",
            'C',
            PassKind::Own,
            crate::steps::Id::KPass(1),
        )
        .map_err(|_| "stopped")
        .expect("no answer is needed");
    drop(s);
    assert!(pass.is_empty());
    assert_eq!(ui.chose, 0, "the Yes/No question was asked");
    assert!(
        ui.said
            .iter()
            .all(|l| !l.to_lowercase().contains("passphrase")),
        "{:#?}",
        ui.said
    );
    assert!(
        !ui.heads.iter().any(|h| h.contains("passphrase")),
        "{:#?}",
        ui.heads
    );
}

/// M-14 (B-STOP): the stop question reads B-STOP's text; `stop` exits 130, Enter returns.
#[test]
fn moh_stop_question_text() {
    const Q: &str = "Stop the sitting? Nothing is delivered, and no seed made here is ever used. Type stop, or press Enter.";
    let mut ui = Mh::new(&["q", "", "a", "q", "stop"]);
    let mut s = moh_session(&mut ui, false);
    crate::wipe::reset_typed_stop();
    assert_eq!(
        s.r2_menu(None)
            .map_err(|_| "stopped")
            .expect("Enter goes back to the menu"),
        'a'
    );
    assert!(s.r2_menu(None).is_err(), "stop ends the sitting");
    assert_eq!(s.stopped(), 130);
    drop(s);
    assert_eq!(ui.count(Q), 2);
}

/// M-15 (B13, B14): one deliver screen with B13's instruction, no "who can recover what" text;
/// the end screen keeps the result check line and adds B14's instruction.
#[test]
fn moh_deliver_one_screen_and_end_line() {
    let mut ui = Mh::new(&[""]);
    let mut s = moh_session(&mut ui, false);
    s.si8(&[], false).map_err(|_| "stopped").expect("B13");
    drop(s);
    assert_eq!(
        ui.said.last().map(String::as_str),
        Some(
            "Every seed backup is made and checked. Press Enter to deliver the wallet to the desktop."
        )
    );
    assert_eq!(ui.count("Press Enter to deliver the wallet."), 0);
    assert_eq!(ui.count("Who can recover what"), 0);
    assert!(ui.answers.is_empty(), "one Enter, once");
    let mut ui = Mh::new(&[""]);
    let mut s = moh_session(&mut ui, false);
    s.finalized = Some(serde_json::json!({"digest":"abcd"}));
    let check = crate::offline::result_check(s.finalized.as_ref().expect("set"));
    s.si10(false).map_err(|_| "stopped").expect("B14");
    drop(s);
    assert_eq!(
        ui.said,
        [
            format!("Result check for the desktop: {check}."),
            "Keep this screen open until the desktop shows the wallet, then press Enter."
                .to_owned()
        ]
    );
}

/// M-18 (B14): B-STOP is not shown from B13's Enter on; the end screen asks one line and ends.
#[test]
fn moh_b14_no_stop_after_delivery() {
    let mut ui = Mh::new(&["stop"]);
    let mut s = moh_session(&mut ui, false);
    s.finalized = Some(serde_json::json!({"digest":"abcd"}));
    s.si10(false)
        .map_err(|_| "stopped")
        .expect("B14 ends on any line");
    drop(s);
    assert_eq!(ui.count("Stop the sitting?"), 0);
    assert_eq!(
        ui.count("Keep this screen open until the desktop shows the wallet, then press Enter."),
        1
    );
    assert!(ui.answers.is_empty());
}

/// M-19 (B5p): a switched-on seed is asked its passphrase hidden, twice, with no Yes/No
/// question; an empty one is refused; root 1 is never asked.
#[test]
fn moh_passphrase_switch_on_grown_seed_asked() {
    let mut ui = Mh::new(&["", "pw", "pw"]);
    let mut s = moh_session(&mut ui, true);
    let pass = s
        .ask_pass(
            "Seed C",
            "carol",
            'C',
            PassKind::Own,
            crate::steps::Id::KPass(1),
        )
        .map_err(|_| "stopped")
        .expect("asked");
    assert_eq!(&*pass, "pw");
    // Root 1 is never asked, switch or not.
    let root = s
        .ask_pass(
            "Root 1",
            "alice",
            'A',
            PassKind::Root(1),
            crate::steps::Id::RPass(1),
        )
        .map_err(|_| "stopped")
        .expect("no question");
    assert!(root.is_empty());
    drop(s);
    assert_eq!(ui.chose, 0);
    assert_eq!(ui.count(B5P_C), 2, "{:#?}", ui.said);
    assert_eq!(
        ui.count("Enter a nonempty passphrase."),
        1,
        "{:#?}",
        ui.said
    );
    assert!(!ui.heads.iter().any(|h| h.contains("choice recorded")));
}

/// M-21 (B2): the start list names every secret backup in backup order, one per line, and the
/// instruction counts them; a grown seed B adds "one more to load seed B later".
#[test]
fn moh_b2_backup_list() {
    let single = moh_plan(MOH_PLAN.split_once("\nkey C").unwrap().0);
    let lines = crate::sit::moh_b2(single, &str::to_owned);
    assert_eq!(lines[0], "This sitting makes 1 seed backup:");
    assert!(lines.last().unwrap().contains("1 backup ready,"));
    let name = |t: &str| {
        match t {
            "alice" => "Alice",
            "carol" => "Carol",
            o => o,
        }
        .to_owned()
    };
    assert_eq!(
        crate::sit::moh_b2(moh_plan(MOH_PLAN), &name),
        [
            "This sitting makes 2 seed backups:",
            "root 1's, for Alice;",
            "seed C's, for Carol.",
            "Have paper or plates for 2 backups ready, one more to load seed B later, then press Enter.",
        ]
    );
    assert_eq!(
        crate::sit::moh_b2(moh_plan(MOH_PLAN_DRAWN), &name),
        [
            "This sitting makes 2 seed backups:",
            "seed B's, for Alice;",
            "seed C's, for Carol.",
            "Have paper or plates for 2 backups ready, then press Enter to start.",
        ]
    );
}

/// P-M3 (B4, B5p, B6): B4 names whose bits are drawn and Enter picks dice, hand-checkable; B5p's
/// text; B6 follows a passed wallet check only.
#[test]
fn moh_p_b4_b5p_b6_lines() {
    let mut ui = Mh::new(&["", ""]);
    let mut s = moh_session(&mut ui, false);
    s.cur_label = "root 1".to_owned();
    assert!(matches!(s.ask_method("Root 1", None), Ok(Method::DiceHand)));
    s.cur_label = "key B".to_owned();
    assert!(matches!(s.ask_method("Seed B", None), Ok(Method::DiceHand)));
    s.finalized = Some(serde_json::json!({"digest":"f00d"}));
    let b6 = s.b6_lines();
    drop(s);
    assert_eq!(
        ui.count(
            "How do you want to draw root 1's random bits? Press Enter for dice, hand-checkable."
        ),
        1
    );
    assert_eq!(
        ui.count(
            "How do you want to draw seed B's random bits? Press Enter for dice, hand-checkable."
        ),
        1
    );
    assert_eq!(
        b6,
        [
            "Wallet f00d is made and checked.",
            "Press Enter to make the seed backups."
        ]
    );
    // The B5p text for seed C; an empty passphrase's refusal is M-19's.
    let mut ui = Mh::new(&["pw", "pw"]);
    let mut s = moh_session(&mut ui, true);
    s.ask_pass(
        "Seed C",
        "carol",
        'C',
        PassKind::Own,
        crate::steps::Id::KPass(1),
    )
    .map_err(|_| "stopped")
    .expect("asked");
    drop(s);
    assert_eq!(ui.said.first().map(String::as_str), Some(B5P_C));
    // A failed wallet check shows no B6 line.
    let mut ui = Mh::new(&[""]);
    let mut s = moh_session(&mut ui, false);
    s.inp.closing_in = Some(Path::new("/nonexistent/in"));
    s.inp.closing_out = Some(Path::new("/nonexistent/out"));
    assert!(s.wallet_check_r2().is_err());
    drop(s);
    assert_eq!(ui.count("is made and checked."), 0);
}

/// Security scan (moh_drawn): going back to a bits row after the draws were made asks the
/// method again; the stale draws are never kept silently. A target after the row keeps them.
#[test]
fn moh_redo_of_bits_row_draws_again() {
    use crate::steps::Id;
    let plan = moh_plan(MOH_PLAN_DRAWN);
    let kept = || KeptBits {
        method: Method::DiceHand,
        entropy: Zeroizing::new(vec![7u8; 32]),
        rolls: None,
    };
    // Target at seed C's bits row: the redo reaches B4.
    let mut ui = Mh::new(&[]);
    let mut s = Session::new(inputs(plan), &mut ui);
    s.offline = Some(moh_approval(false));
    for ix in 0..2 {
        s.kept_bits.insert(Id::KBits(ix), kept());
        s.moh_drawn.insert(Id::KBits(ix));
    }
    s.steps = crate::steps::Steps::new(plan, false);
    s.target = Some(Id::KBits(1));
    let _ = s.moh_predraw();
    drop(s);
    assert_eq!(
        ui.count("How do you want to draw seed C's random bits?"),
        1,
        "{:#?}",
        ui.said
    );
    assert_eq!(
        ui.count("How do you want to draw seed B's"),
        0,
        "{:#?}",
        ui.said
    );
}

// ---- M4 to M7: the backups (B7 to B13) ----

use crate::tui::keys::Key;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// A TUI port of a fixed size: scripted keys, every frame kept, and (when `watch` is set) how
/// many entries the watched folder held at each frame.
struct Win {
    frames: Rc<RefCell<Vec<String>>>,
    listed: Rc<RefCell<Vec<usize>>>,
    keys: VecDeque<Key>,
    size: (u16, u16),
    watch: Option<PathBuf>,
}

impl crate::tui::Port for Win {
    fn size(&mut self) -> (u16, u16) {
        self.size
    }
    fn write(&mut self, frame: &Zeroizing<String>) {
        self.frames.borrow_mut().push(frame.to_string());
        if let Some(d) = &self.watch {
            let n = std::fs::read_dir(d).map_or(0, Iterator::count);
            self.listed.borrow_mut().push(n);
        }
    }
    fn event(&mut self) -> crate::tui::Event {
        self.keys
            .pop_front()
            .map_or(crate::tui::Event::Eof, crate::tui::Event::Key)
    }
}

type Frames = Rc<RefCell<Vec<String>>>;

/// A TUI on a [`Win`] of `size` with `keys`: the TUI, its frames, the watched folder's counts.
fn win(
    keys: Vec<Key>,
    size: (u16, u16),
    watch: Option<&Path>,
) -> (crate::tui::Tui<Win>, Frames, Rc<RefCell<Vec<usize>>>) {
    let frames: Frames = Rc::new(RefCell::new(Vec::new()));
    let listed = Rc::new(RefCell::new(Vec::new()));
    let port = Win {
        frames: Rc::clone(&frames),
        listed: Rc::clone(&listed),
        keys: keys.into(),
        size,
        watch: watch.map(Path::to_path_buf),
    };
    (crate::tui::Tui::with_port(port, false), frames, listed)
}

/// `text` typed, then Enter.
fn typed(text: &str) -> Vec<Key> {
    text.bytes().map(Key::Byte).chain([Key::Enter]).collect()
}

/// Every frame as plain text: a cursor move is a line end, other escapes are dropped.
fn plain(frames: &Frames) -> String {
    frames
        .borrow()
        .iter()
        .map(|f| strip(f))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One frame as plain text.
fn strip(f: &str) -> String {
    let mut out = String::new();
    {
        let mut it = f.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\x1b' && it.peek() == Some(&'[') {
                it.next();
                let mut last = ' ';
                for d in it.by_ref() {
                    last = d;
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
                if last == 'H' {
                    out.push('\n');
                }
            } else {
                out.push(c);
            }
        }
    }
    out
}

/// White space folded, so a wrapped sentence is found whole.
fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The made seeds of the owner-heir wallet: root 1, seed B (grown, or drawn when `drawn_b`),
/// seed C (drawn).
fn moh_made(drawn_b: bool) -> Vec<Made> {
    let mk = |letter: char, kind: Kind, fill: u8, person: &str, role: &str| {
        let mut m = made(letter, kind, fill);
        m.person = person.to_owned();
        m.role = role.to_owned();
        m.fingerprint = format!("{fill:02x}{fill:02x}{fill:02x}{fill:02x}");
        m
    };
    let mut out = Vec::new();
    if drawn_b {
        out.push(mk('B', Kind::Own, 0x22, "alice", "creator"));
        out.push(mk('C', Kind::Own, 0x33, "carol", "heir"));
    } else {
        let mut root = mk(
            'A',
            Kind::Root {
                number: 1,
                children: vec![1],
            },
            0x11,
            "alice",
            "creator",
        );
        root.rolls = Some(Zeroizing::new("1".repeat(130)));
        out.push(root);
        out.push(mk(
            'B',
            Kind::Grown { root: 0, index: 1 },
            0x22,
            "alice",
            "creator",
        ));
        out.push(mk('C', Kind::Own, 0x33, "carol", "heir"));
    }
    out
}

fn moh_inventory(drawn_b: bool) -> backups::Inventory {
    let item = |k: &str, l: &str, v: &str| (k.to_owned(), l.to_owned(), v.to_owned());
    let mut items = vec![if drawn_b {
        item("Alice", "Seed B", "seed B")
    } else {
        item("Alice", "Root 1", "root 1")
    }];
    items.push(item("Carol", "Seed C", "seed C"));
    ("binding".to_owned(), items, Vec::new())
}

/// An owner-heir approval with seed C's passphrase `switch` and the Words QR switch `words_qr`.
fn moh_approval_q(switch: bool, words_qr: bool) -> crate::offline::Offline {
    crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"preset owner-heir",
            "names":{"alice":"Alice","carol":"Carol"},
            "configuration":{"sitting":{"words_qr":words_qr,"make":[
                {"seed":{"person":"alice","kind":"creator"},"make":"grown","passphrase":false},
                {"seed":{"person":"carol","kind":"heir"},"make":"draws","passphrase":switch}]}}}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    )
}

/// A session after B6 with the made seeds, the approval and (when `ram`) a RAM folder at `dir`.
fn moh_after_b6<'u>(
    ui: &'u mut dyn crate::net::Ui,
    drawn_b: bool,
    words_qr: bool,
    ram: Option<&Path>,
) -> Session<'static, 'u> {
    let plan = moh_plan(if drawn_b { MOH_PLAN_DRAWN } else { MOH_PLAN });
    let mut s = Session::new(inputs(plan), ui);
    s.offline = Some(moh_approval_q(false, words_qr));
    s.made = moh_made(drawn_b);
    moh_realize(&mut s);
    s.build_plates();
    if let Some(d) = ram {
        let _ = std::fs::remove_dir_all(d);
        std::fs::create_dir_all(d).expect("runtime");
        s.ram = Ram::create(d).ok();
    }
    s
}

/// Root 1's master fingerprint (the fixture's entropy is 0x11 throughout).
fn root_fp() -> String {
    Seed::from_entropy(SeedLanguage::English, &[0x11; 32], "")
        .expect("seed")
        .master_fingerprint()
        .to_string()
}

/// Gives every made seed the real fingerprint and records the plan's keys make of it, so a
/// check against it can match.
fn moh_realize(s: &mut Session<'_, '_>) {
    for n in 0..s.made.len() {
        let (letter, kind) = (s.made[n].letter, s.made[n].kind.clone());
        let key_ix = usize::from(letter == 'C');
        s.made[n].key_ix = key_ix;
        match kind {
            Kind::Root { .. } => {
                s.made[n].fingerprint =
                    Seed::from_entropy(SeedLanguage::English, &s.made[n].entropy, "")
                        .expect("seed")
                        .master_fingerprint()
                        .to_string();
            }
            Kind::Grown { .. } => {
                let (ent, index) = s.regrow(&s.made[0].entropy, "", letter);
                s.made[n].kind = Kind::Grown { root: 0, index };
                let (fp, records) = s.keys_of(&ent, "", &s.inp.plan.keys[key_ix]);
                s.made[n].entropy = ent;
                s.made[n].fingerprint = fp;
                s.made[n].records = records;
            }
            _ => {
                let (fp, records) = s.keys_of(&s.made[n].entropy, "", &s.inp.plan.keys[key_ix]);
                s.made[n].fingerprint = fp;
                s.made[n].records = records;
            }
        }
    }
}

/// A fresh folder under /dev/shm for one test.
fn shm(name: &str) -> PathBuf {
    PathBuf::from(format!("/dev/shm/mr-moh-{name}-{}", std::process::id()))
}

/// A folder holding stub `lpstat`, `lp` and `cancel`: each logs its argv (and `lp` its stdin) to
/// `log`; `lpstat -d` names a default printer when `printer`; `lp` fails when `lp_fails`; `cancel`
/// fails when `cancel_fails`.
fn stub_tools(name: &str, printer: bool, lp_fails: bool, cancel_fails: bool) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = shm(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tools");
    let log = dir.join("log");
    let put = |n: &str, body: &str| {
        let p = dir.join(n);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("stub");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
    };
    let l = log.display();
    put(
        "lpstat",
        &format!(
            "echo \"lpstat $*\" >> {l}\n{}",
            if printer {
                "echo 'system default destination: office'"
            } else {
                "echo 'no system default destination'; exit 0"
            }
        ),
    );
    put(
        "lp",
        &format!(
            "[ \"$#\" = 2 ] && [ \"$1\" = -t ] && [ \"$2\" = 'Refugium page' ] || exit 2\necho \"lp $*\" >> {l}\ncat > {d}/lp-stdin\n{}",
            if lp_fails {
                "echo 'lp: no printer' >&2; exit 1"
            } else {
                "echo 'request id is office-7 (1 file(s))'"
            },
            d = dir.display()
        ),
    );
    put(
        "cancel",
        &format!(
            "echo \"cancel $*\" >> {l}\n{}",
            if cancel_fails {
                "echo 'cancel: failed' >&2; exit 1"
            } else {
                "exit 0"
            }
        ),
    );
    dir
}

/// M-22 (B7): in line mode the page form is not offered: the second form is asked.
#[test]
fn moh_b7_cannot_print_form() {
    let mut ui = Mh::new(&[]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    let r = s.moh_backups(moh_inventory(false));
    assert!(r.is_err(), "the script ends the sitting");
    drop(s);
    let said = fold(&ui.said.join("\n"));
    assert!(
        said.contains(
            "Make every seed backup on paper, by hand? Press Enter for yes, or type steel or both."
        ),
        "{said}"
    );
    assert!(!said.contains("as a page on screen"), "{said}");
}

/// M-7 (B7): one question for every secret backup; `hand` goes on to B7h, never to a
/// per-item paper-or-steel question.
#[test]
fn moh_b7_one_form_question() {
    let dir = shm("b7");
    let (mut tui, frames, _) = win(typed("hand"), (110, 40), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    assert!(
        all.contains(
            "Make every seed backup as a page on screen? Press Enter for yes, or type hand, steel or both."
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "Copy each backup's 24 words or its ms1 string? Press Enter for words, or type ms1."
        ),
        "B7h is not shown after hand"
    );
    assert!(!all.contains("Paper or steel?"), "{all}");
    assert!(!all.contains("Backup 1 of"), "{all}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// M-23 (B8): the page and the hand screens carry B8's lines; the viewer line and photo line of
/// today's record screen are gone; `p` is offered only with a default printer.
#[test]
fn moh_b8_page_and_hand_lines() {
    let dir = shm("b8");
    // No printer: the photo instruction, no `p`.
    let tools = stub_tools("b8-none", false, false, false);
    let (mut tui, frames, _) = win(vec![Key::Enter], (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    s.moh_b.tools = Some(tools.clone());
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    for want in [
        "ROOT 1: OFFLINE COMPUTER ONLY",
        "Every photo of this page is a seed backup, and so is the camera's memory card. Keep them as safely as this backup, or destroy them.",
        "Photograph this page, then press Enter to check the photo.",
    ] {
        assert!(all.contains(want), "missing {want:?} in {all}");
    }
    assert!(!all.contains("p: print"), "p offered with no printer");
    assert!(!all.contains("offline viewer"), "today's viewer line");
    // A default printer: the print instruction and footer.
    let tools = stub_tools("b8-printer", true, false, false);
    let (mut tui, frames, _) = win(vec![Key::Enter], (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    s.moh_b.tools = Some(tools.clone());
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    assert!(
        all.contains("Photograph this page, or press p to print it. Then press Enter to check it."),
        "{all}"
    );
    assert!(all.contains("p: print"), "{all}");
    // By hand: only the chosen form, and root 1's fingerprint.
    let mut keys = typed("hand");
    keys.push(Key::Enter);
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    let words = Seed::from_entropy(SeedLanguage::English, &[0x11; 32], "")
        .expect("seed")
        .words_text();
    let ms1 = mr_codec::root::entropy_plate_string(&[0x11; 32]).expect("ms1");
    assert!(
        all.contains("Write root 1's 24 words on paper, then press Enter."),
        "{all}"
    );
    assert!(
        all.contains(&format!("Root 1 fingerprint: {}.", root_fp())),
        "{all}"
    );
    for w in words.split(' ') {
        assert!(all.contains(w), "the word {w} is not shown");
    }
    assert!(
        !all.contains(&ms1[..12]),
        "the ms1 string is shown with the words form"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&tools);
}

/// M-29 (B8): the page is drawn whole or not at all; a window too small shows only the
/// "Make this window larger" line; the pinned minimum is small enough for a phone terminal.
#[test]
fn moh_b8_page_whole_on_one_screen() {
    let dir = shm("b8w");
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, true, None);
    let page = s.moh_page_for(2);
    let look = crate::tui::Look::default();
    let whole = page.frame(look, 120, 70, false, false);
    assert!(whole.contains("SEED C: SIGNING DEVICE ONLY") && whole.contains('█'));
    let (mw, mh) = page.min_size();
    assert!(
        mw <= 60,
        "the minimum width {mw} does not fit a phone terminal"
    );
    let at_min = page.frame(look, mw, mh, false, false);
    assert!(
        at_min.contains("SEED C: SIGNING DEVICE ONLY"),
        "not whole at its minimum"
    );
    for small in [
        page.frame(look, mw, mh - 1, false, false),
        page.frame(look, mw - 1, mh, false, false),
        page.frame(look, 40, 12, false, false),
    ] {
        let text = fold(&strip(&small));
        assert!(text.contains(crate::moh_page::LARGER), "{text}");
        assert!(!small.contains("SEED C") && !small.contains('█') && !small.contains('▀'));
    }
    drop(s);
    // The session draws it whole in a big window and shows only the larger-window line in a
    // small one.
    for (size, whole) in [((120, 70), true), ((80, 24), false)] {
        let (mut tui, frames, _) = win(vec![Key::Enter], size, None);
        let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
        let _ = s.moh_backups(moh_inventory(false));
        drop(s);
        drop(tui);
        let all = fold(&plain(&frames));
        assert_eq!(
            all.contains("ROOT 1: OFFLINE COMPUTER ONLY"),
            whole,
            "{size:?}: {all}"
        );
        assert_eq!(
            all.contains(crate::moh_page::LARGER),
            !whole,
            "{size:?}: {all}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// M-38 (B8): root 1's page never has a CompactSeedQR; a seed's has one only with Words QR on.
#[test]
fn b8_root_page_has_no_compact_seedqr() {
    let qrs = |p: &Page| {
        p.layout(120, false, false)
            .expect("layout")
            .items
            .iter()
            .filter(|i| matches!(i, crate::moh_page::Item::Qr { .. }))
            .count()
    };
    use crate::moh_page::Page;
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, true, None);
    assert_eq!(qrs(&s.moh_page_for(0)), 1, "root 1's page");
    assert_eq!(qrs(&s.moh_page_for(2)), 2, "seed C's page with Words QR on");
    drop(s);
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    assert_eq!(
        qrs(&s.moh_page_for(2)),
        1,
        "seed C's page with Words QR off"
    );
}

/// P-M4 (B8): the page lives in memory: its title, ms1 groups and root fingerprint are on the
/// screen, `r` swaps in the roll-to-bit lines, and the RAM folder holds no file at any frame.
#[test]
fn moh_p_b8_page_ram_only() {
    let dir = shm("b8r");
    let ramdir = dir.join(crate::wipe::Ram::NAME);
    let (mut tui, frames, listed) =
        win(vec![Key::Enter, Key::Byte(b'r')], (120, 60), Some(&ramdir));
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    let base = std::fs::read_dir(&ramdir).map_or(0, Iterator::count);
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    let ms1 = mr_codec::root::entropy_plate_string(&[0x11; 32]).expect("ms1");
    assert!(all.contains("ROOT 1: OFFLINE COMPUTER ONLY"), "{all}");
    assert!(
        all.contains(&format!("{} {}", &ms1[..4], &ms1[4..8])),
        "ms1 groups: {all}"
    );
    assert!(
        all.contains(&format!("Root 1 fingerprint: {}.", root_fp())),
        "{all}"
    );
    assert!(
        all.contains("word 1: "),
        "r lists the roll-to-bit lines: {all}"
    );
    assert!(
        listed.borrow().iter().all(|n| *n == base),
        "a file was in the RAM folder: {:?}",
        listed.borrow()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// T15 (B7, SPEC section 7): an owner-heir sitting never shows the public-item print question,
/// on the accepted secret-only inventory. The public-item case stops before B7.
#[test]
fn moh_never_shows_the_print_question() {
    let dir = shm("t15");
    let keys: Vec<Key> = std::iter::repeat_n(Key::Enter, 8).collect();
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    let mut inv = moh_inventory(false);
    inv.1.push((
        "Alice".to_owned(),
        "Refugium card (mr1) part 1 of 1".to_owned(),
        "mr1qqqqqqqq".to_owned(),
    ));
    let _ = s.moh_backups(inv);
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    let q = fold(super::print_r2::PUBLIC_Q);
    assert!(!all.contains(&q[..40]), "the print question: {all}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- M5: B9, B9c and B9m ----

/// The 24 words of the seed filled with `fill`.
fn words_of(fill: u8) -> String {
    Seed::from_entropy(SeedLanguage::English, &[fill; 32], "")
        .expect("seed")
        .words_text()
        .to_string()
}

/// `text` as typed keys, then the empty line that ends a seed entry.
fn entry(text: &str) -> Vec<Key> {
    let mut k = typed(text);
    k.push(Key::Enter);
    k
}

/// A page-form sitting (B7 Enter, B8 Enter) with `after` keys following, on a 120x60 window.
fn page_run(after: Vec<Key>, words_qr: bool) -> String {
    let mut keys = vec![Key::Enter, Key::Enter];
    keys.extend(after);
    let dir = shm("m5");
    let (mut tui, frames, _) = win(keys, (120, 60), Some(&dir));
    let mut s = moh_after_b6(&mut tui, false, words_qr, Some(&dir));
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    fold(&plain(&frames))
}

/// M-8 (B9): the read-back follows B8 at once: no "written correctly?" question, root 1's
/// instruction, and a match goes straight to B9c.
#[test]
fn moh_b9_readback_without_written_correctly() {
    let all = page_run(entry(&words_of(0x11)), false);
    assert!(!all.contains("written correctly"), "{all}");
    assert!(
        all.contains(
            "Scan the ms1 QR on root 1's page, or type its 24 words from the page, not memory."
        ),
        "{all}"
    );
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "{all}"
    );
    // With the Words QR switch on, the instruction names the ms1 QR as the one to scan.
    let on = page_run(entry(&words_of(0x11)), true);
    assert!(
        on.contains("Scan the ms1 QR, not the words QR, on root 1's page, or type its 24 words."),
        "{on}"
    );
}

/// M-9 (B9m): a wrong seed shows the result line and the menu line; `a` repeats B9.
#[test]
fn moh_b9m_menu_line() {
    let mut after = entry(&words_of(0x44));
    after.push(Key::Byte(b'a'));
    after.push(Key::Enter);
    after.extend(entry(&words_of(0x11)));
    let all = page_run(after, false);
    assert!(all.contains("SEED DID NOT MATCH"), "{all}");
    assert!(
        all.contains("No match. Type a: type again, e: make again, f: make on steel, q: stop."),
        "{all}"
    );
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "{all}"
    );
}

/// M-32 (B7h, B9): a hand copy's check accepts only the form copied; the other form is neither a
/// match nor a mismatch.
#[test]
fn moh_b7h_hand_form_and_b9_checks_it() {
    let run = |form: &[Key], after: Vec<Key>| {
        let mut keys = typed("hand");
        keys.extend(form.iter().copied());
        keys.push(Key::Enter); // B8's hand screen
        keys.extend(after);
        let (mut tui, frames, _) = win(keys, (120, 60), None);
        let mut s = moh_after_b6(&mut tui, false, false, None);
        let _ = s.moh_backups(moh_inventory(false));
        drop(s);
        drop(tui);
        fold(&plain(&frames))
    };
    let ms1 = mr_codec::root::entropy_plate_string(&[0x11; 32]).expect("ms1");
    // The ms1 string was chosen: the words are refused as the other form, the ms1 string matches.
    let mut after = entry(&words_of(0x11));
    after.extend(entry(&ms1));
    let all = run(&typed("ms1"), after);
    assert!(
        all.contains("Type root 1's ms1 string from your paper, not memory."),
        "{all}"
    );
    assert!(
        all.contains("Your paper has the ms1 string. Type it, not the 24 words."),
        "{all}"
    );
    assert!(!all.contains("SEED DID NOT MATCH"), "{all}");
    assert!(
        all.contains("Checked: root 1's paper copy matches."),
        "{all}"
    );
    // The words were chosen: the ms1 string is refused as the other form.
    let mut after = entry(&ms1);
    after.extend(entry(&words_of(0x11)));
    let all = run(&[Key::Enter], after);
    assert!(
        all.contains("Type root 1's 24 words from your paper, not memory."),
        "{all}"
    );
    assert!(
        all.contains("Your paper has the 24 words. Type them, not the ms1 string."),
        "{all}"
    );
    assert!(
        all.contains("Checked: root 1's paper copy matches."),
        "{all}"
    );
}

/// M-34 (B9c): the first line names what was checked and what it restores, the status list has
/// one row per item, and the instruction is Enter to go on. Seed C's page then follows.
#[test]
fn moh_b9c_names_check_and_lists_status() {
    let all = page_run(entry(&words_of(0x11)), false);
    assert!(
        all.contains("Checked: root 1's backup page matches. It restores seed B."),
        "{all}"
    );
    assert!(!all.contains("It restores seed B and seed C."), "{all}");
    for row in [
        "Root 1              made · backed up · checked",
        "Seed B (Alice)      made · backed up · checked",
        "Seed C (Carol)      made",
        "Wallet card (mr1)   not made yet",
    ] {
        assert!(all.contains(&fold(row)), "missing {row:?}: {all}");
    }
    assert!(all.contains("Press Enter to go on."), "{all}");
    // Enter goes on to seed C's page (B8), then its check names the seed and its holder.
    let mut after = entry(&words_of(0x11));
    after.push(Key::Enter); // B9c
    after.push(Key::Enter); // B10 (M7): seed B's QR
    after.push(Key::Enter); // the device question (W-SEEDC-2)
    after.push(Key::Enter); // B8 for seed C
    after.extend(entry(&words_of(0x33)));
    let all = page_run(after, false);
    assert!(
        all.contains("Checked: seed C's backup page matches. It restores seed C, Carol's key."),
        "{all}"
    );
    assert!(
        all.contains(&fold("Seed C (Carol)      made · backed up · checked")),
        "{all}"
    );
}

// ---- M6: the print path, B12 and B13's purge line ----

/// The first `lp` line of the stub's log, or "".
fn log_of(tools: &Path) -> String {
    std::fs::read_to_string(tools.join("log")).unwrap_or_default()
}

/// A page-form sitting with the stub tools; `after` follows B7's Enter. Returns the frames' text.
fn print_run(tools: &Path, after: Vec<Key>) -> String {
    let mut keys = vec![Key::Enter];
    keys.extend(after);
    let ram = shm("ram-print");
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&ram));
    s.moh_b.tools = Some(tools.to_path_buf());
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&ram);
    fold(&plain(&frames))
}

/// M-30 (B8): `p` pipes a one-page PDF to `lp -t "Refugium page"` and nothing else; B9's match
/// runs `cancel -x <job>`; a failed `lp` shows its message and leaves nothing to purge; with no
/// default printer, and on the stick, `p` is not offered and `lp` is never run.
#[test]
fn moh_b8_print_pipes_pdf_and_purges() {
    let tools = stub_tools("t30", true, false, false);
    let mut after = vec![Key::Byte(b'p'), Key::Enter];
    after.extend(entry(&words_of(0x11)));
    let all = print_run(&tools, after);
    assert!(
        all.contains("Printing. The printer can keep a copy in its memory: use one that is not shared or networked."),
        "{all}"
    );
    assert!(
        all.contains("When the page is printed, press Enter to check it."),
        "{all}"
    );
    let pdf = std::fs::read(tools.join("lp-stdin")).expect("lp's stdin");
    assert!(pdf.starts_with(b"%PDF-"), "not a PDF");
    let log = log_of(&tools);
    let lp_line = log.lines().find(|l| l.starts_with("lp ")).expect("lp ran");
    assert_eq!(lp_line, "lp -t Refugium page", "{log}");
    let ms1 = mr_codec::root::entropy_plate_string(&[0x11; 32]).expect("ms1");
    assert!(!log.contains(&ms1[..12]), "the ms1 string reached an argv");
    assert!(
        log.lines().any(|l| l == "cancel -x office-7"),
        "no purge after the match: {log}"
    );
    let _ = std::fs::remove_dir_all(&tools);
    // lp fails: its message, the page again, and no purge.
    let tools = stub_tools("t30f", true, true, false);
    let all = print_run(&tools, vec![Key::Byte(b'p'), Key::Enter]);
    assert!(
        all.contains("Printing failed: lp: no printer. Photograph the page instead."),
        "{all}"
    );
    assert!(!log_of(&tools).contains("cancel"), "a purge without a job");
    let _ = std::fs::remove_dir_all(&tools);
    // No default printer: no `p` in the footer, and `p` runs nothing.
    let tools = stub_tools("t30n", false, false, false);
    let all = print_run(&tools, vec![Key::Byte(b'p'), Key::Enter]);
    assert!(!all.contains("p: print"), "{all}");
    assert!(!log_of(&tools).contains("lp -t"), "lp ran with no printer");
    let _ = std::fs::remove_dir_all(&tools);
    // The stick never offers `p`, whatever lpstat says.
    crate::hardening::select_memory_mode_for_test(true);
    let tools = stub_tools("t30s", true, false, false);
    let all = print_run(&tools, vec![Key::Byte(b'p'), Key::Enter]);
    assert!(!all.contains("p: print"), "{all}");
    assert!(!log_of(&tools).contains("lp -t"), "lp ran on the stick");
    let _ = std::fs::remove_dir_all(&tools);
}

/// P-M6 (B13): a purge that failed leaves a line naming the job; a purge that worked leaves none.
#[test]
fn moh_p_b13_purge_failure_line() {
    let b13 = |cancel_fails: bool| {
        let tools = stub_tools(
            if cancel_fails { "p6f" } else { "p6o" },
            true,
            false,
            cancel_fails,
        );
        let mut keys = vec![Key::Enter, Key::Byte(b'p'), Key::Enter];
        keys.extend(entry(&words_of(0x11)));
        keys.push(Key::Enter); // B9c
        keys.push(Key::Enter); // B13 (after the run's own keys are used up)
        let ram = shm("ram-p6");
        let (mut tui, frames, _) = win(keys, (120, 60), None);
        let mut s = moh_after_b6(&mut tui, false, false, Some(&ram));
        s.moh_b.tools = Some(tools.clone());
        // Only root 1's page is made here; the sitting ends at the next screen (no more keys).
        let _ = s.moh_backups(moh_inventory(false));
        let _ = s.moh_b13_for_test();
        drop(s);
        drop(tui);
        let _ = std::fs::remove_dir_all(&tools);
        fold(&plain(&frames))
    };
    let line = "A printed seed page is still in this computer's print queue. Run cancel -x office-7 before you leave this computer.";
    assert!(b13(true).contains(line));
    assert!(!b13(false).contains("print queue"));
}

/// M-24 (B12): the new question and its Shows line, Enter is no, and `sheet` writes no file and
/// shows no viewer line.
#[test]
fn moh_b12_line() {
    let q = "Also show one recovery sheet with every seed, to photograph or print? Press Enter for no, or type sheet.";
    let shows = "This sheet holds every seed, so one photo or print of it is every backup at once. Keep it safe, or destroy it.";
    let dir = shm("b12");
    for (keys, name) in [(vec![Key::Enter], "no"), (typed("sheet"), "sheet")] {
        let _ = std::fs::remove_dir_all(&dir);
        let ramdir = dir.join(crate::wipe::Ram::NAME);
        let (mut tui, frames, listed) = win(keys, (120, 60), Some(&ramdir));
        let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
        let base = std::fs::read_dir(&ramdir).map_or(0, Iterator::count);
        let _ = s.moh_b12();
        drop(s);
        drop(tui);
        let all = fold(&plain(&frames));
        assert!(all.contains(&fold(q)), "{name}: {all}");
        assert!(all.contains(&fold(shows)), "{name}: {all}");
        assert!(
            !all.contains("offline viewer"),
            "{name}: a viewer line: {all}"
        );
        assert!(
            listed.borrow().iter().all(|n| *n == base),
            "{name}: a file in the RAM folder"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- M7: B10, B11, `l`, `w`, `d`, the receipt's device and seed item ----

/// The 24 words of grown seed B in the fixture sitting.
fn grown_b_words() -> String {
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    Seed::from_entropy(SeedLanguage::English, &s.made[1].entropy, "")
        .expect("seed")
        .words_text()
        .to_string()
}

/// B7's answer `form` ("" is Enter), then `keys`, through `moh_backups` on a 120x60 window;
/// the frames as plain text (not folded), and `f` of the session before it drops.
fn moh_flow<T>(
    form: &str,
    drawn_b: bool,
    words_qr: bool,
    keys: Vec<Key>,
    f: impl FnOnce(&Session<'_, '_>) -> T,
) -> (String, T) {
    let mut all_keys = if form.is_empty() {
        vec![Key::Enter]
    } else {
        typed(form)
    };
    all_keys.extend(keys);
    let dir = shm("m7");
    let (mut tui, frames, _) = win(all_keys, (120, 60), Some(&dir));
    let mut s = moh_after_b6(&mut tui, drawn_b, words_qr, Some(&dir));
    s.moh_b.steel_probe = true;
    let _ = s.moh_backups(moh_inventory(drawn_b));
    let out = f(&s);
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    (plain(&frames), out)
}

/// The keys of a page-form sitting up to and including root 1's B9c: B8 Enter, B9 typed, Enter.
fn root_checked() -> Vec<Key> {
    let mut k = vec![Key::Enter];
    k.extend(entry(&words_of(0x11)));
    k.push(Key::Enter);
    k
}

/// The keys that check seed C's page: the device question (Enter: yes, W-SEEDC-2), B8 Enter, B9
/// typed, B9c Enter.
fn heir_checked() -> Vec<Key> {
    let mut k = vec![Key::Enter, Key::Enter];
    k.extend(entry(&words_of(0x33)));
    k.push(Key::Enter);
    k
}

/// The rows of seed `entropy`'s CompactSeedQR as drawn (the glyph rows).
fn qr_glyphs(entropy: &[u8]) -> Vec<String> {
    let (size, dark) = crate::page::modules_of(entropy).expect("a QR");
    crate::page::frame_rows(size, &dark)
        .iter()
        .map(|r| r.to_string())
        .collect()
}

fn at(all: &str, needle: &str) -> usize {
    all.find(needle)
        .unwrap_or_else(|| panic!("missing {needle:?}: {all}"))
}

/// A `Win` session at B6 with `keys`, for a direct call; the frames.
fn direct(
    drawn_b: bool,
    keys: Vec<Key>,
    set: impl FnOnce(&mut Session<'_, '_>),
    call: impl FnOnce(&mut Session<'_, '_>),
) -> String {
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, drawn_b, false, None);
    set(&mut s);
    call(&mut s);
    drop(s);
    drop(tui);
    plain(&frames)
}

/// M-1 (3.2): with a grown seed B the order is root 1's check, B10 (seed B), seed C's page and
/// check, B11 (seed C).
#[test]
fn moh_sitting_owner_heir_screen_order() {
    let mut keys = root_checked();
    keys.push(Key::Enter); // B10
    keys.extend(heir_checked());
    keys.push(Key::Enter); // B11
    let (all, ()) = moh_flow("", false, false, keys, |_| ());
    let all = fold(&all);
    let order = [
        "Checked: root 1's backup page matches",
        "Seed B fingerprint:",
        "Checked: seed C's backup page matches",
        "Seed C fingerprint:",
    ];
    let at: Vec<usize> = order.iter().map(|n| at(&all, n)).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}: {all}");
}

/// M-10 (B10): seed B's CompactSeedQR is drawn, with seed B's own fingerprint (not root 1's).
#[test]
fn moh_b10_compactseedqr_and_fingerprint() {
    let mut keys = root_checked();
    keys.push(Key::Enter);
    let (all, fp) = moh_flow("", false, false, keys, |s| s.made[1].fingerprint.clone());
    let flat = fold(&all);
    assert!(
        flat.contains(&format!("Seed B fingerprint: {fp}.")),
        "{flat}"
    );
    assert!(!flat.contains(&format!("Seed B fingerprint: {}.", root_fp())));
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    let rows = qr_glyphs(&s.made[1].entropy);
    assert!(
        rows.iter().all(|r| all.contains(r.as_str())),
        "seed B's QR is not drawn"
    );
    assert!(flat.contains(&fold(
        "Scan this QR with Alice's signing device. Check it shows fingerprint"
    )));
}

/// M-11 (B10 `d`): the line replaces the instruction, then the QR is drawn again.
#[test]
fn moh_b10_d_line() {
    let mut keys = root_checked();
    keys.extend([Key::Byte(b'd'), Key::Enter, Key::Enter]); // `d`, B10's Enter, the device question
    let (all, titles) = moh_flow("", false, false, keys, |s| s.plates[2].title.clone());
    let flat = fold(&all);
    assert!(
        flat.contains(&fold(
            "The device holds another seed or passphrase. Do not wipe it unless its own seed is backed up. Press l and load seed B later on a new or empty device."
        )),
        "{flat}"
    );
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    let first = &qr_glyphs(&s.made[1].entropy)[0];
    assert!(all.matches(first.as_str()).count() >= 2, "QR again: {all}");
    assert!(flat.contains(&fold(&titles)), "the sitting went on: {flat}");
}

/// M-12 (B11): the two instruction lines' first form; Enter records `on device`, `l` records
/// `load later`, and either goes on.
#[test]
fn moh_b11_heir_qr_enter_skips() {
    for (key, want) in [(Key::Enter, "sitting"), (Key::Byte(b'l'), "later")] {
        let mut keys = root_checked();
        keys.push(Key::Enter); // B10
        keys.extend(heir_checked());
        keys.push(key);
        let (all, (dev, fp)) = moh_flow("", false, false, keys, |s| {
            let (_, _, heir) = s.moh_plates();
            (
                s.moh_b.st[&heir.expect("heir")].device,
                s.made[2].fingerprint.clone(),
            )
        });
        assert_eq!(dev, Some(want), "{all}");
        assert!(
            fold(&all).contains(&fold(&format!(
                "Scan this QR with Carol's signing device. Check it shows fingerprint {fp}, then press Enter. Otherwise press l."
            ))),
            "{all}"
        );
        assert!(
            fold(&all).contains("Also show one recovery sheet"),
            "B12 follows: {all}"
        );
    }
}

/// M-13 (B10, Drawn): seed B's own backup is made and checked first; then its QR.
#[test]
fn moh_drawn_owner_seed_gets_backup_then_qr() {
    let mut keys = vec![Key::Enter];
    keys.extend(entry(&words_of(0x22)));
    keys.extend([Key::Enter, Key::Enter]);
    let (all, ()) = moh_flow("", true, false, keys, |_| ());
    let all = fold(&all);
    assert!(
        at(&all, "Checked: seed B's backup page matches") < at(&all, "Seed B fingerprint:"),
        "{all}"
    );
}

/// M-17 (3.2): with `both` the paper checks, B10 and B11 come before the steel series; with
/// `steel` the series comes first and B10 and B11 follow it.
#[test]
fn moh_steel_and_both_order() {
    let mut keys = root_checked();
    keys.push(Key::Enter);
    keys.extend(heir_checked());
    keys.push(Key::Enter);
    let (all, ()) = moh_flow("both", false, false, keys, |_| ());
    let all = fold(&all);
    let order = [
        "Checked: root 1's backup page matches",
        "Seed B fingerprint:",
        "Checked: seed C's backup page matches",
        "Seed C fingerprint:",
        "Steel steps: root 1, seed C",
    ];
    let pos: Vec<usize> = order.iter().map(|n| at(&all, n)).collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "both {pos:?}: {all}");
    let (all, ()) = moh_flow(
        "steel",
        false,
        false,
        vec![Key::Enter, Key::Enter, Key::Enter], // the device question, B10, B11
        |_| (),
    );
    let all = fold(&all);
    let pos = [
        at(&all, "Steel steps: root 1, seed C"),
        at(&all, "Seed B fingerprint:"),
        at(&all, "Seed C fingerprint:"),
    ];
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "steel {pos:?}: {all}");
    // Load later (`l`) with steel: seed B's steel steps at once (B10 `l`), never a page.
    let (all, (dev, labels)) = moh_flow(
        "steel",
        false,
        false,
        vec![Key::Enter, Key::Byte(b'l'), Key::Enter], // the device question, B10 `l`, B11
        |s| {
            let (_, owner, _) = s.moh_plates();
            (
                s.moh_b
                    .st
                    .get(&owner.expect("owner"))
                    .and_then(|t| t.device),
                s.r2_items
                    .iter()
                    .map(|t| t.label.clone())
                    .collect::<Vec<_>>(),
            )
        },
    );
    let all = fold(&all);
    assert_eq!(dev, Some("later"), "{all}");
    assert_eq!(
        labels.last().map(String::as_str),
        Some("SEED B"),
        "{labels:?}"
    );
    assert!(
        !all.contains("Photograph this page"),
        "steel l showed a page: {all}"
    );
    assert!(
        !all.contains("Load later: seed B gets its own backup page now"),
        "{all}"
    );
    let pos = [
        at(&all, "Steel steps: root 1, seed C"),
        at(&all, "Seed B fingerprint:"),
        at(&all, "Steel steps: seed B"),
        at(&all, "Seed C fingerprint:"),
    ];
    assert!(
        pos.windows(2).all(|w| w[0] < w[1]),
        "steel l {pos:?}: {all}"
    );
    // The same on the line protocol (no page can be drawn): the sitting goes on.
    let mut ui = Mh::new(&["l"]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    s.moh_b.form = Some(super::moh_backups::MohForm {
        paper: None,
        steel: true,
        ms1: false,
    });
    s.moh_b.steel_done = true;
    s.moh_b.steel_probe = true;
    let (_, owner, _) = s.moh_plates();
    let ok = s.moh_device(owner.expect("owner")).is_ok();
    drop(s);
    assert!(ok, "B10 `l` ended the sitting: {:#?}", ui.said);
    assert!(
        ui.said.iter().any(|l| l == "Steel steps: seed B"),
        "{:#?}",
        ui.said
    );
    // Load later (`l`) with both: seed B's paper copy now, its steel copy after B11.
    let mut keys = root_checked();
    keys.push(Key::Byte(b'l'));
    keys.push(Key::Enter); // seed B's B8
    keys.extend(entry(&grown_b_words()));
    keys.push(Key::Enter); // B9c
    keys.extend(heir_checked());
    keys.push(Key::Enter); // B11
    let (all, ()) = moh_flow("both", false, false, keys, |_| ());
    let all = fold(&all);
    let pos = [
        at(&all, "Checked: seed B's backup page matches"),
        at(&all, "Checked: seed C's backup page matches"),
        at(&all, "Seed C fingerprint:"),
        at(&all, "Steel steps: root 1, seed B, seed C"),
    ];
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "both l {pos:?}: {all}");
}

/// M-20 (B10, B11, `d`): with the seed's passphrase on, the fingerprint shown is the one made
/// with it and the lines ask for the passphrase on the device.
#[test]
fn moh_b10_b11_passphrase_lines() {
    let all = direct(
        false,
        vec![Key::Byte(b'd'), Key::Enter, Key::Byte(b'd'), Key::Enter],
        |s| {
            for n in 1..=2 {
                s.made[n].pass = Zeroizing::new("pw".to_owned());
                s.made[n].fingerprint = format!("abcd000{n}");
            }
        },
        |s| {
            let (_, owner, heir) = s.moh_plates();
            let _ = s.moh_device(owner.expect("owner"));
            let _ = s.moh_device(heir.expect("heir"));
        },
    );
    let all = fold(&all);
    for want in [
        "Seed B fingerprint: abcd0001.",
        "With a passphrase, type it on the device after the scan. Check it shows fingerprint abcd0001, then press Enter.",
        "The device holds another seed or passphrase. Type seed B's passphrase on it and look again. If the fingerprint is still another one, do not wipe the device unless its own seed is backed up: press l and load seed B later on a new or empty device.",
        "Seed C fingerprint: abcd0002.",
        "With a passphrase, type it on the device after the scan. Check it shows fingerprint abcd0002, then press Enter. Otherwise press l.",
        "The device holds another seed or passphrase. Type seed C's passphrase on it and look again. If the fingerprint is still another one, do not wipe the device unless its own seed is backed up: press l and load seed C later on a new or empty device.",
    ] {
        assert!(all.contains(&fold(want)), "missing {want:?}: {all}");
    }
}

/// ST-PL-13, the words screen of a creator's grown key, says to load the words on a signer: the
/// condition is said before it.
#[test]
fn moh_grown_words_screen_says_the_condition_first() {
    let all = direct(
        false,
        vec![Key::Enter],
        |s| {
            s.made[1].role = "creator".to_owned();
            s.build_plates();
        },
        |s| {
            let i = s.plates.iter().position(|p| p.key == 1).expect("seed B");
            assert!(s.plates[i].show_only, "a creator's grown key has no plate");
            let _ = s.show_words(i);
        },
    );
    let all = fold(&all);
    let load = all
        .find("Its words are shown to load on")
        .expect("ST-PL-13");
    assert!(all[..load].contains(CONDITION), "{all}");
}

/// Puts a passphrase on every made seed (not on the root).
fn moh_pass_on_seeds(s: &mut Session<'_, '_>) {
    for m in &mut s.made {
        if !matches!(m.kind, Kind::Root { .. }) {
            m.pass = Zeroizing::new("pw".to_owned());
        }
    }
}

/// The condition on every screen of a seed's QR, said before the screen says to scan it.
const CONDITION: &str = "Use a new or empty device, and no other unless its own seed is backed up.";

/// B10 and B11 say the condition on the screen itself, before the instruction: the owner's and the
/// heir's, seed B grown or drawn, with and without a passphrase, on the QR, on the words and on the
/// `d` screen.
#[test]
fn moh_every_seed_qr_screen_says_the_condition_first() {
    for (drawn_b, pass) in [(false, false), (false, true), (true, false), (true, true)] {
        // For each screen: words, the QR again, `d`, then Enter.
        let keys: Vec<Key> = [b'w', b'w', b'd']
            .map(Key::Byte)
            .into_iter()
            .chain([Key::Enter])
            .collect();
        let (mut tui, frames, _) = win([keys.clone(), keys].concat(), (120, 60), None);
        let mut s = moh_after_b6(&mut tui, drawn_b, false, None);
        if pass {
            moh_pass_on_seeds(&mut s);
        }
        let (_, owner, heir) = s.moh_plates();
        let _ = s.moh_device(owner.expect("owner"));
        let _ = s.moh_device(heir.expect("heir"));
        drop(s);
        drop(tui);
        let screens: Vec<String> = frames
            .borrow()
            .iter()
            .map(|f| fold(&strip(f)))
            .filter(|f| f.contains(" fingerprint: "))
            .collect();
        assert_eq!(screens.len(), 8, "{drawn_b} {pass}: {screens:#?}");
        for f in &screens {
            let cond = at(f, CONDITION);
            for later in [
                "Scan this QR",
                "With a passphrase",
                "The device holds another",
            ] {
                if let Some(p) = f.find(later) {
                    assert!(cond < p, "{drawn_b} {pass}: {f}");
                }
            }
        }
    }
}

/// The same on the line protocol, where the words stand in for the QR.
#[test]
fn moh_line_mode_seed_screens_say_the_condition_first() {
    for heir in [false, true] {
        let mut ui = Mh::new(&["d", "w", ""]);
        let mut s = moh_after_b6(&mut ui, false, false, None);
        let (_, owner, heir_plate) = s.moh_plates();
        let plate = if heir { heir_plate } else { owner };
        let _ = s.moh_device(plate.expect("a plate"));
        drop(s);
        let all = ui.said.join("\n");
        assert_eq!(ui.count(CONDITION), 2, "heir={heir}: {all}");
        assert!(
            at(&all, CONDITION) < at(&all, "Scan this QR with"),
            "heir={heir}: {all}"
        );
        assert!(
            all.rfind(CONDITION) < all.find("The device holds another"),
            "heir={heir}: {all}"
        );
    }
}

/// At 80 columns and 24 rows every state of B10 and B11 is drawn whole: the condition, the
/// instruction and the footer, with and without a passphrase.
#[test]
fn moh_seed_qr_screens_whole_at_80_by_24() {
    for pass in [false, true] {
        let keys: Vec<Key> = [b'w', b'w', b'd']
            .map(Key::Byte)
            .into_iter()
            .chain([Key::Enter])
            .collect();
        let (mut tui, frames, _) = win([keys.clone(), keys].concat(), (80, 24), None);
        let mut s = moh_after_b6(&mut tui, false, false, None);
        if pass {
            moh_pass_on_seeds(&mut s);
        }
        let (_, owner, heir) = s.moh_plates();
        let _ = s.moh_device(owner.expect("owner"));
        let _ = s.moh_device(heir.expect("heir"));
        drop(s);
        drop(tui);
        let screens: Vec<String> = frames.borrow().iter().map(|f| strip(f)).collect();
        assert!(screens.len() >= 8, "{screens:#?}");
        for f in screens {
            let flat = fold(&f);
            if flat.contains("Make this window larger") {
                panic!("pass={pass}: a screen is not shown at 80x24: {flat}");
            }
            if flat.contains(" fingerprint: ") {
                assert!(flat.contains(CONDITION), "pass={pass}: {flat}");
                assert!(flat.contains("l: load later."), "pass={pass}: {flat}");
            }
        }
    }
}

/// M-25 (B10 footer): the footer lists w, d and l; `w` swaps in the 24 words and `w` again the
/// QR; Enter goes on from either.
#[test]
fn moh_b10_footer_w_toggles() {
    let (mut tui, frames, _) = win(
        vec![
            Key::Byte(b'w'),
            Key::Byte(b'w'),
            Key::Byte(b'w'),
            Key::Enter,
        ],
        (120, 60),
        None,
    );
    let mut s = moh_after_b6(&mut tui, false, false, None);
    let (_, owner, _) = s.moh_plates();
    let _ = s.moh_device(owner.expect("owner"));
    let dev = s
        .moh_b
        .st
        .get(&owner.expect("owner"))
        .and_then(|t| t.device);
    let rows = qr_glyphs(&s.made[1].entropy);
    let w0 = Seed::from_entropy(SeedLanguage::English, &s.made[1].entropy, "")
        .expect("seed")
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    drop(s);
    drop(tui);
    let fr: Vec<String> = frames.borrow().iter().map(|f| strip(f)).collect();
    assert_eq!(dev, Some("sitting"));
    assert!(
        fold(&fr[0]).contains(&fold(
            "w: show the words. d: the device shows another fingerprint. l: load later."
        )),
        "{}",
        fr[0]
    );
    assert!(rows.iter().all(|r| fr[0].contains(r.as_str())));
    assert!(fold(&fr[1]).contains(&format!("1 {w0}")), "{}", fr[1]);
    assert!(!fr[1].contains(rows[0].as_str()), "the QR stays");
    assert!(rows.iter().all(|r| fr[2].contains(r.as_str())), "QR again");
    assert!(fold(&fr[3]).contains(&format!("1 {w0}")), "words again");
}

/// M-26 (T-rule): Esc at B10 does not open B-STOP, and Ctrl-Q opens the quit question.
#[test]
fn moh_esc_keeps_step_list() {
    let all = direct(
        false,
        vec![Key::Esc, Key::CtrlQ, Key::Byte(b'n'), Key::Enter],
        |_| (),
        |s| {
            let (_, owner, _) = s.moh_plates();
            let _ = s.moh_device(owner.expect("owner"));
        },
    );
    let flat = fold(&all);
    assert!(flat.contains("Seed B fingerprint:"), "{flat}");
    assert!(!flat.contains("Stop the sitting?"), "{flat}");
    assert!(flat.contains("quit the sitting?"), "{flat}");
}

/// M-27 (B-STOP, ST-Q-01): once a QR was shown `?` gives the wipe sentence at the stop question
/// and the quit question carries it; before any QR it gives none.
#[test]
fn moh_stop_questions_warn_exposed_seed() {
    const SENTENCE: &str = "A seed already scanned into a device is not part of any wallet. First make sure that every other seed on that device is written down elsewhere. Only then wipe it.";
    let mut ui = Mh::new(&["?", ""]);
    let mut s = moh_session(&mut ui, false);
    s.moh_stop().map_err(|_| ()).expect("Enter returns");
    drop(s);
    assert_eq!(ui.count(SENTENCE), 0, "before any QR");
    let all = direct(
        false,
        vec![Key::CtrlQ, Key::Byte(b'n'), Key::Enter],
        |_| (),
        |s| {
            let (_, owner, _) = s.moh_plates();
            let _ = s.moh_device(owner.expect("owner"));
        },
    );
    let boxed = fold(&all.replace('\u{2502}', " "));
    assert!(boxed.contains(SENTENCE), "ST-Q-01: {boxed}");
    let mut ui = Mh::new(&["?", ""]);
    let mut s = moh_session(&mut ui, false);
    crate::wipe::set_qr_shown(true);
    s.moh_stop().map_err(|_| ()).expect("Enter returns");
    drop(s);
    assert_eq!(ui.count(SENTENCE), 1, "after a QR");
}

/// M-31 (B10, B11): with the Words QR switch on or off, B10 and B11 draw one CompactSeedQR (no
/// second QR), and B11's `?` names the CompactSeedQR only when the switch is on.
#[test]
fn moh_b8_words_qr_only_when_on() {
    for on in [false, true] {
        let mut keys = root_checked();
        keys.push(Key::Enter);
        keys.extend(heir_checked());
        keys.extend([Key::Byte(b'?'), Key::Enter]);
        let (all, rows) = moh_flow("", false, on, keys, |s| qr_glyphs(&s.made[2].entropy));
        let flat = fold(&all);
        let off = "Carol can load seed C later by typing the 24 words from seed C's backup page.";
        let onl = "Carol can load seed C later by scanning the CompactSeedQR on seed C's backup page, or typing its 24 words.";
        assert_eq!(flat.contains(&fold(off)), !on, "on={on}: {flat}");
        assert_eq!(flat.contains(&fold(onl)), on, "on={on}: {flat}");
        let last = all
            .rsplit("Seed C fingerprint:")
            .next()
            .expect("B11 frames")
            .to_owned();
        assert!(
            rows.iter().all(|r| last.contains(r.as_str())),
            "on={on}: seed C's QR"
        );
        let glyph_rows = last
            .lines()
            .filter(|l| l.contains(rows[0].as_str()))
            .count();
        assert!(glyph_rows >= 1);
    }
}

/// M-33 (B10 `l`): a grown seed B gets its own backup now (B8, B9, B9c), is `load later`, and the
/// inventory gains one `seed` item; a Drawn seed B only records `load later`.
#[test]
fn moh_b10_load_later_makes_seed_b_backup() {
    let mut keys = root_checked();
    keys.push(Key::Byte(b'l'));
    keys.push(Key::Enter); // B8 for seed B
    keys.extend(entry(&grown_b_words()));
    keys.push(Key::Enter); // B9c
    keys.extend(heir_checked());
    keys.push(Key::Enter); // B11
    let (all, (dev, facts)) = moh_flow("", false, false, keys, |s| {
        let (_, owner, _) = s.moh_plates();
        assert_eq!(s.moh_device_of(1), Some("later"), "the receipt's fact");
        assert_eq!(s.moh_device_of(2), Some("sitting"));
        assert_eq!(s.moh_device_of(0), None, "root 1 has none");
        (
            s.moh_b.st[&owner.expect("owner")].device,
            s.r2_item_facts(&moh_inventory(false), false)
                .into_iter()
                .map(|i| (i.kit, i.label, i.kind, i.copies))
                .collect::<Vec<_>>(),
        )
    });
    let flat = fold(&all);
    assert_eq!(dev, Some("later"), "{flat}");
    assert!(
        flat.contains(
            "Load later: seed B gets its own backup page now. Load seed B from it later."
        ),
        "{flat}"
    );
    assert!(
        at(&flat, "Checked: seed B's backup page matches") < at(&flat, "Seed C fingerprint:"),
        "{flat}"
    );
    assert_eq!(
        facts.last(),
        Some(&(
            "Alice".to_owned(),
            "SEED B".to_owned(),
            "seed",
            vec!["paper"]
        )),
        "{facts:?}"
    );
    assert_eq!(facts.len(), 3);
    // Drawn seed B: `l` records `load later` and goes on; no second backup.
    let mut keys = vec![Key::Enter];
    keys.extend(entry(&words_of(0x22)));
    keys.extend([Key::Enter, Key::Byte(b'l')]);
    keys.extend(heir_checked());
    let (all, (dev, n)) = moh_flow("", true, false, keys, |s| {
        let (_, owner, _) = s.moh_plates();
        (
            s.moh_b.st[&owner.expect("owner")].device,
            s.r2_item_facts(&moh_inventory(true), false).len(),
        )
    });
    assert_eq!(dev, Some("later"), "{all}");
    assert_eq!(n, 2, "no extra item for a Drawn seed B");
    assert!(
        fold(&all).contains("Checked: seed C's backup page matches"),
        "seed C's backup follows at once (no second backup of seed B): {all}"
    );
}

/// Review s1 probe (B5p `?`): `?` shows today's passphrase text and is never kept as the
/// passphrase.
#[test]
fn review_s1_b5p_question_mark_is_help() {
    let mut ui = Mh::new(&["?", "?", "pw", "pw"]);
    let mut s = moh_session(&mut ui, true);
    let pass = s
        .ask_pass(
            "Seed C",
            "carol",
            'C',
            PassKind::Own,
            crate::steps::Id::KPass(1),
        )
        .map_err(|_| "stopped")
        .expect("asked");
    assert_eq!(&*pass, "pw", "`?` was kept as seed C's passphrase");
}

/// Review s1 probe: going back to the `Start` row on this route shows B2, not ST-START-06.
#[test]
fn review_s1_back_to_start_shows_b2() {
    let plan = moh_plan(MOH_PLAN_DRAWN);
    let mut ui = Mh::new(&[]);
    let mut s = Session::new(inputs(plan), &mut ui);
    s.offline = Some(moh_approval(false));
    s.steps = crate::steps::Steps::new(plan, false);
    s.target = Some(crate::steps::Id::Start);
    let _ = s.sit_from();
    drop(s);
    assert_eq!(
        ui.count("This sitting makes 2 seed backups:"),
        1,
        "{:#?}",
        ui.said
    );
    assert_eq!(ui.count("this sitting makes or reads"), 0, "{:#?}", ui.said);
}

/// Review s1 probe: going back to `Start` (sit_from clears the target before `sit`): every
/// row after Start is done again (today's route asks each bits row, offering its kept bits);
/// on this route the kept draws must not be reused silently.
#[test]
fn review_s1_back_to_start_draws_again() {
    use crate::steps::Id;
    let plan = moh_plan(MOH_PLAN_DRAWN);
    let kept = || KeptBits {
        method: Method::DiceHand,
        entropy: Zeroizing::new(vec![7u8; 32]),
        rolls: None,
    };
    let mut ui = Mh::new(&[]);
    let mut s = Session::new(inputs(plan), &mut ui);
    s.offline = Some(moh_approval(false));
    for ix in 0..2 {
        s.kept_bits.insert(Id::KBits(ix), kept());
        s.moh_drawn.insert(Id::KBits(ix));
    }
    s.steps = crate::steps::Steps::new(plan, false);
    // sit_from: `if self.target == Some(Id::Start) { ...; self.target = None; } self.sit()`.
    s.target = None;
    let _ = s.moh_predraw();
    drop(s);
    assert_eq!(
        ui.count("How do you want to draw seed B's random bits?"),
        1,
        "{:#?}",
        ui.said
    );
}

/// Review mr#323 s2: B4 and B5 drew these rows; making the seed or the root does not ask for the
/// draws again (the kept ones are used as they are, no method question).
#[test]
fn moh_made_rows_do_not_draw_twice() {
    use crate::steps::Id;
    let kept = || KeptBits {
        method: Method::DiceHand,
        entropy: Zeroizing::new(vec![7u8; 32]),
        rolls: None,
    };
    let plan = moh_plan(MOH_PLAN);
    let mut ui = Mh::new(&[]);
    let mut s = Session::new(inputs(plan), &mut ui);
    s.offline = Some(moh_approval(false));
    s.kept_bits.insert(Id::KBits(1), kept());
    s.moh_drawn.insert(Id::KBits(1));
    let made = s
        .make_drawn(1, &plan.keys[1])
        .map_err(|_| "stopped")
        .expect("seed C");
    assert_eq!(&made.entropy[..], &[7u8; 32][..]);
    s.kept_bits.insert(Id::RBits(1), kept());
    s.moh_drawn.insert(Id::RBits(1));
    let made = s
        .make_root(&plan.roots[0])
        .map_err(|_| "stopped")
        .expect("root 1");
    assert_eq!(&made.entropy[..], &[7u8; 32][..]);
    drop(s);
    assert_eq!(ui.count("How do you want to draw"), 0, "{:#?}", ui.said);
}

/// Review mr#323 s2: a redo that goes back to seed C's bits row draws seed C again and keeps
/// root 1's draws (root 1's row is before the target); a redo that goes back to root 1's row
/// asks for root 1 first (the run stops at its rolls, so seed C is not reached).
#[test]
fn moh_redo_keeps_a_passed_root_and_redraws_a_later_one() {
    use crate::steps::Id;
    let kept = || KeptBits {
        method: Method::DiceHand,
        entropy: Zeroizing::new(vec![7u8; 32]),
        rolls: None,
    };
    let plan = moh_plan(MOH_PLAN);
    for (target, root_asked, c_asked) in [(Id::KBits(1), 0, 1), (Id::RBits(1), 1, 0)] {
        let mut ui = Mh::new(&[]);
        let mut s = Session::new(inputs(plan), &mut ui);
        s.offline = Some(moh_approval(false));
        for id in [Id::RBits(1), Id::KBits(1)] {
            s.kept_bits.insert(id, kept());
            s.moh_drawn.insert(id);
        }
        s.steps = crate::steps::Steps::new(plan, false);
        s.target = Some(target);
        let _ = s.moh_predraw();
        drop(s);
        assert_eq!(
            ui.count("How do you want to draw root 1's random bits?"),
            root_asked,
            "{target:?}: {:#?}",
            ui.said
        );
        assert_eq!(
            ui.count("How do you want to draw seed C's random bits?"),
            c_asked,
            "{target:?}: {:#?}",
            ui.said
        );
    }
}

/// Review mr#323 s2 (B5p): the confirmation is compared: a second entry that differs is refused
/// (ST-PP-04) and both are asked again.
#[test]
fn moh_b5p_mismatch_is_refused_and_asked_again() {
    let mut ui = Mh::new(&["pw", "px", "pw", "pw"]);
    let mut s = moh_session(&mut ui, true);
    let pass = s
        .ask_pass(
            "Seed C",
            "carol",
            'C',
            PassKind::Own,
            crate::steps::Id::KPass(1),
        )
        .map_err(|_| "stopped")
        .expect("asked");
    assert_eq!(&*pass, "pw");
    drop(s);
    assert_eq!(ui.count(ST_PP_04), 1, "{:#?}", ui.said);
    assert_eq!(ui.count(B5P_C), 2, "{:#?}", ui.said);
}

/// An approval without the `owner_heir` mark keeps the route it was approved with; the mark false
/// takes the owner-heir route from no policy.
#[test]
fn moh_route_of_an_unmarked_or_false_approval() {
    let two = "preset owner-heir\nslots none\nname A\n\ntemplate wsh(pk(@0))\nslots none\nname B";
    for (policy, mark, want) in [
        (two, None, true),
        (two, Some(false), false),
        (two, Some(true), false),
        ("preset owner-heir", None, true),
        ("preset owner-heir", Some(false), false),
    ] {
        let mut v = serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet","policy":policy});
        if let Some(m) = mark {
            v["owner_heir"] = serde_json::json!(m);
        }
        let a = crate::offline::Offline::for_test(v, "/nonexistent/mr-finalize-sitting".into());
        assert_eq!(a.moh(), want, "{policy:?} {mark:?}");
    }
}

/// Review mr#323 s2 (D4): only a `preset owner-heir` policy line selects the owner-heir route.
#[test]
fn moh_route_is_selected_by_the_owner_heir_preset_only() {
    for (policy, want) in [
        ("preset owner-heir", true),
        // FIX_pq_protect_v0_1: one declaration only; a second refuge is another wallet.
        ("preset owner-heir\ntemplate wsh(pk(@0))", false),
        (
            "preset owner-heir\nslots none\nname A\n\npreset classic\nslots none\nname B",
            false,
        ),
        (
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(471600))))\nslots none\nname V\n\npreset classic\nslots none\nname B",
            false,
        ),
        (
            "template wsh(pk(@0))\nslots none\nname F\n\npreset owner-heir\nslots none\nname V",
            false,
        ),
        ("preset owner-heir\nslots none\nname preset two\n", true),
        ("preset classic", false),
        ("preset owner-heir-extra", false),
        ("template wsh(pk(@0))\nname F", false),
        (
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(471600))))\nslots none\ndelta-blocks 52560\nname V",
            true,
        ),
        (
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(0471600))))",
            false,
        ),
        (
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(500000000))))",
            false,
        ),
        (
            "template wsh(or_d(pk(@0),and_v(v:pkh(@1),older(471600))))",
            false,
        ),
        (
            "template wsh(or_d(pk(@4),and_v(v:pkh(@3),after(471600))))",
            false,
        ),
    ] {
        let a = crate::offline::Offline::for_test(
            serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet","policy":policy,"owner_heir":true}),
            std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
        );
        assert_eq!(a.moh(), want, "{policy:?}");
    }
    let unmarked = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(471600))))"}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    assert!(!unmarked.moh(), "a template without the mark");
}

/// Review mr#323 s2 (B5p), adapted to the s1 C1 fix: the switch is matched by seed kind (rw writes
/// `seed.person` as its row id; one seed per kind, D1). Each seed's switch is its own, and an entry
/// with no `passphrase` key is off.
#[test]
fn moh_passphrase_switch_is_matched_by_role() {
    let a = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"preset owner-heir",
            "configuration":{"sitting":{"make":[
                {"seed":{"person":0,"kind":"creator"},"make":"grown"},
                {"seed":{"person":1,"kind":"heir"},"make":"draws","passphrase":true}]}}}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    assert!(!a.passphrase_on("creator"), "a missing switch is off");
    assert!(a.passphrase_on("heir"));
    let b = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"preset owner-heir",
            "configuration":{"sitting":{"make":[
                {"seed":{"person":0,"kind":"creator"},"make":"grown","passphrase":true},
                {"seed":{"person":1,"kind":"heir"},"make":"draws","passphrase":false}]}}}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    assert!(b.passphrase_on("creator"));
    assert!(!b.passphrase_on("heir"));
}

/// Review mr#323 s2 (B2): an heir seed grown from root 1 is listed (and counted) like a drawn one.
#[test]
fn moh_b2_lists_a_grown_heir_seed() {
    let plan = moh_plan(
        "refugium-plan 1\nnetwork signet\nplan-id 0000004d\n\nroot 1\nletters C\nperson alice\nrole creator\n\nkey C\nperson carol\nrole heir\nmake grown root 1\nseat @2 m/270028h/1h/2h\n",
    );
    let name = |t: &str| {
        match t {
            "alice" => "Alice",
            "carol" => "Carol",
            o => o,
        }
        .to_owned()
    };
    assert_eq!(
        crate::sit::moh_b2(plan, &name),
        [
            "This sitting makes 2 seed backups:",
            "root 1's, for Alice;",
            "seed C's, for Carol.",
            "Have paper or plates for 2 backups ready, then press Enter to start.",
        ]
    );
}

/// Review mr#323 s2 (W-7): B3 comes before B2: the tip line is said before the backup list.
#[test]
fn moh_first_screens_show_b3_before_b2() {
    let plan = moh_plan(MOH_PLAN);
    let approval = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "policy":"template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))","owner_heir":true,
            "height":850000,"median_time":1900000000,"clock":1900000100,
            "names":{"alice":"Alice","carol":"Carol"}}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    let mut ui = Mh::new(&[""]);
    assert!(crate::sit::moh_first_screens(&mut ui, plan, &approval, false, &[]).is_ok());
    let at = |needle: &str| ui.said.iter().position(|l| l.contains(needle));
    let b3 = at("Block 850,000").expect("B3's line");
    let b2 = at("This sitting makes").expect("B2's list");
    assert!(b3 < b2, "{:#?}", ui.said);
    assert!(ui.answers.is_empty(), "B3's Enter was read");
}

/// M-40 (B9m `f` on a steel copy, SI-SF `f`): a steel copy made on paper instead runs B8, B9
/// and B9c in B7's paper form; after B7 `steel`, the page where this route can draw one, else by
/// hand after B7h (asked once). Never today's record screen or "written correctly?".
#[test]
fn moh_steel_to_paper_makes_b8_b9_b9c() {
    let steel = super::moh_backups::MohForm {
        paper: None,
        steel: true,
        ms1: false,
    };
    // SI-SF `f` where a page can be drawn: root 1's page, its check and B9c.
    let mut keys = vec![Key::Enter];
    keys.extend(entry(&words_of(0x11)));
    keys.push(Key::Enter);
    let dir = shm("m40a");
    let (mut tui, frames, _) = win(keys, (120, 60), Some(&dir));
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    s.moh_b.form = Some(steel);
    let (root, _, heir) = s.moh_plates();
    let (root, heir) = (root.expect("root"), heir.expect("heir"));
    let ok = s.r2_to_paper(&[root]).is_ok();
    let st = s.moh_b.st.get(&root).copied().unwrap_or_default();
    let kept = s.moh_b.form.is_some_and(|f| f.paper.is_none() && f.steel);
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    let all = fold(&plain(&frames));
    assert!(!all.contains("written correctly"), "{all}");
    assert!(all.contains("Photograph this page"), "{all}");
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "{all}"
    );
    assert!(ok && st.backed_up && st.checked, "{all}");
    assert!(kept, "B7's steel form holds for the later backups");
    // No page can be drawn (no RAM folder): by hand, B7h asked once for the whole payload.
    let ms1_of = |f: u8| mr_codec::root::entropy_plate_string(&[f; 32]).expect("ms1");
    let mut keys = typed("ms1"); // B7h
    keys.push(Key::Enter); // root 1's hand B8
    keys.extend(entry(&ms1_of(0x11)));
    keys.push(Key::Enter); // B9c
    keys.push(Key::Enter); // seed C's hand B8: no second B7h
    keys.extend(entry(&ms1_of(0x33)));
    keys.push(Key::Enter); // B9c
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, None);
    s.moh_b.form = Some(steel);
    let ok = s.r2_to_paper(&[root, heir]).is_ok();
    drop(s);
    drop(tui);
    let all = fold(&plain(&frames));
    assert!(!all.contains("written correctly"), "{all}");
    assert!(
        all.contains("Copy each backup's 24 words or its ms1 string?"),
        "{all}"
    );
    assert!(
        all.contains("Write root 1's ms1 string on paper, then press Enter."),
        "{all}"
    );
    assert!(
        all.contains("Checked: root 1's paper copy matches."),
        "{all}"
    );
    assert!(
        all.contains("Checked: seed C's paper copy matches."),
        "{all}"
    );
    assert!(ok, "{all}");
    // B9m `f` on a steel read-back: the same page, check and B9c.
    let mut keys = vec![Key::Enter]; // the plates are cut
    keys.extend(entry(
        &mr_codec::root::entropy_plate_string(&[0x44; 32]).expect("ms1"),
    )); // the steel read-back: another seed
    keys.extend(typed("f"));
    keys.push(Key::Enter); // root 1's page
    keys.extend(entry(&words_of(0x11)));
    keys.push(Key::Enter); // B9c
    keys.push(Key::Enter); // E-SIT-87: destroy the steel plates
    let dir = shm("m40c");
    let (mut tui, frames, _) = win(keys, (120, 60), Some(&dir));
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    s.moh_b.form = Some(steel);
    let ok = s.r2_steel_readback(&[root]).is_ok();
    let no_copy = s.plates[root].steel == Steel::NoCopy;
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    let all = fold(&plain(&frames));
    assert!(!all.contains("written correctly"), "{all}");
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "{all}"
    );
    assert!(
        all.contains("Now destroy every steel plate cut for it in this sitting"),
        "{all}"
    );
    assert!(ok && no_copy, "{all}");
}

/// M-9 (B9m): `e` makes the page again (B8, then a good check), `q` asks the B-STOP question and
/// comes back to the menu, `f` makes the backup on steel; with no `f` offered the line has none.
#[test]
fn moh_b9m_keys() {
    // `e`: B8 again, then the right seed checks.
    let mut after = entry(&words_of(0x44));
    after.extend(typed("e"));
    after.push(Key::Enter); // B8 again
    after.extend(entry(&words_of(0x11)));
    after.push(Key::Enter); // B9c
    let all = page_run(after, false);
    assert!(all.contains("SEED DID NOT MATCH"), "{all}");
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "e did not make the page again: {all}"
    );
    // `q`: the B-STOP question, Enter answers no, and the menu is back.
    let mut after = entry(&words_of(0x44));
    after.extend(typed("q"));
    after.push(Key::Enter); // B-STOP: no
    after.extend(typed("a"));
    after.extend(entry(&words_of(0x11)));
    after.push(Key::Enter);
    let all = page_run(after, false);
    assert!(
        all.contains("Stop the sitting? Nothing is delivered"),
        "q did not reach B-STOP: {all}"
    );
    assert!(
        all.contains("Checked: root 1's backup page matches."),
        "{all}"
    );
    // `f`: the backup moves to steel (root 1 queued for the steel steps).
    let mut keys = vec![Key::Enter]; // B8
    keys.extend(entry(&words_of(0x44)));
    keys.extend(typed("f"));
    let (all, queued) = moh_flow("", false, false, keys, |s| s.r2_steel.len());
    let all = fold(&all);
    assert!(queued >= 1, "f queued nothing: {all}");
    // With no `f` offered (a steel copy made on paper), the line has no `f`.
    let mut keys = vec![Key::Enter]; // the plates are cut
    keys.extend(entry(
        &mr_codec::root::entropy_plate_string(&[0x44; 32]).expect("ms1"),
    )); // the steel read-back: another seed
    keys.extend(typed("f"));
    keys.push(Key::Enter); // root 1's page
    keys.extend(entry(&words_of(0x55))); // wrong again
    let dir = shm("m9f");
    let (mut tui, frames, _) = win(keys, (120, 60), Some(&dir));
    let mut s = moh_after_b6(&mut tui, false, false, Some(&dir));
    s.moh_b.form = Some(super::moh_backups::MohForm {
        paper: None,
        steel: true,
        ms1: false,
    });
    let (root, _, _) = s.moh_plates();
    let _ = s.r2_steel_readback(&[root.expect("root")]);
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    let all = fold(&plain(&frames));
    assert!(
        all.contains("No match. Type a: type again, e: make again, q: stop."),
        "{all}"
    );
}

/// E-SIT-87: in the TUI the cutting instructions stay until Enter, the steel plate's form asks for
/// its ms1 string alone, and the seed's own words are refused there.
#[test]
fn ms_steel_form_waits_and_names_ms1() {
    let mut keys = vec![Key::Enter]; // the plates are cut
    keys.extend(entry(&words_of(0x33)));
    keys.extend(typed("a"));
    keys.extend(entry(
        &mr_codec::root::entropy_plate_string(&[0x33; 32]).expect("ms1"),
    ));
    keys.push(Key::Enter);
    let all = direct(
        false,
        keys,
        |s| {
            s.moh_b.form = Some(super::moh_backups::MohForm {
                paper: None,
                steel: true,
                ms1: false,
            });
        },
        |s| {
            let (_, _, heir) = s.moh_plates();
            assert!(s.r2_steel_readback(&[heir.expect("heir")]).is_ok());
        },
    );
    let all = fold(&all);
    let place = |needle: &str| {
        all.find(needle)
            .unwrap_or_else(|| panic!("no `{needle}`: {all}"))
    };
    let wait = place(
        "Wait here until every plate listed above is cut; mr-sitting then asks for each one.",
    );
    let form = place("The steel plate's ms1 string");
    let refused = place("those are words: the steel plate holds the ms1 string, not the words");
    let checked = place("Checked: seed C's steel plate matches.");
    assert!(
        wait < form && form < refused && refused < checked,
        "{wait} {form} {refused} {checked}: {all}"
    );
    assert!(all.contains("type none here"), "{all}");
    assert!(!all.contains("Seed words or ms1"), "{all}");
}

/// M-9 (B9): an entry that is no seed says "COULD NOT READ SEED"; a right seed typed with the
/// wrong passphrase says "KEY DID NOT MATCH".
#[test]
fn moh_b9_headlines() {
    let all = page_run(entry("not a seed at all"), false);
    assert!(all.contains("COULD NOT READ SEED"), "{all}");
    let mut keys = entry(&words_of(0x11));
    keys.extend(typed("wrong")); // the passphrase, hidden
    let all = direct(
        false,
        keys,
        |s| {
            s.made[0].asks = true;
        },
        |s| {
            let (root, _, _) = s.moh_plates();
            let _ = s.moh_check(
                root.expect("root"),
                super::moh_backups::Medium::Page,
                Some("steel"),
            );
        },
    );
    let all = fold(&all);
    assert!(all.contains("KEY DID NOT MATCH"), "{all}");
}

/// M-24 (B12): the sheet's `P` prints every tile through `lp -t "Refugium page"` and tracks each
/// job, so B13's purge cancels it; a purge that fails leaves the B13 line naming the job. The
/// sheet screen itself needs a minted wallet (its cards), which this fixture has not: the print
/// action is driven directly with the tiles.
#[test]
fn moh_b12_sheet_print() {
    for cancel_fails in [false, true] {
        let tools = stub_tools(
            if cancel_fails { "b12pf" } else { "b12po" },
            true,
            false,
            cancel_fails,
        );
        let ram = shm("b12p");
        let (mut tui, frames, _) = win(vec![Key::Enter], (120, 60), None);
        let mut s = moh_after_b6(&mut tui, false, false, Some(&ram));
        s.moh_b.tools = Some(tools.clone());
        s.moh_b.printer = true;
        let tiles = [
            crate::tui::recovery_sheet::Tile {
                label: "ROOT 1".to_owned(),
                text: "ms1 test tile one",
            },
            crate::tui::recovery_sheet::Tile {
                label: "SEED B".to_owned(),
                text: "ms1 test tile two",
            },
        ];
        let _ = s.moh_print_sheet(&tiles);
        let _ = s.moh_b13_for_test();
        drop(s);
        drop(tui);
        let _ = std::fs::remove_dir_all(&ram);
        let all = fold(&plain(&frames));
        let log = log_of(&tools);
        let lps = log.lines().filter(|l| *l == "lp -t Refugium page").count();
        assert_eq!(lps, 2, "one lp per tile: {log}");
        assert!(
            log.lines().any(|l| l == "cancel -x office-7"),
            "no purge after the sheet: {log}"
        );
        let line = "A printed seed page is still in this computer's print queue. Run cancel -x office-7 before you leave this computer.";
        assert_eq!(all.contains(line), cancel_fails, "{all}");
        let _ = std::fs::remove_dir_all(&tools);
    }
}

/// What is said when `lp` takes a job and reports no number.
const NO_JOB_ID: &str = "A page with a seed was printed and its print job's number was not reported, so mr-sitting cannot purge it. Before you leave this computer, in another terminal, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists. The deleted file\'s data can stay on the disk.";

/// Makes the stub `lp` of `tools` succeed and report no job number.
fn lp_reports_no_job(tools: &Path) {
    let body = format!(
        "#!/bin/sh\necho \"lp $*\" >> {}\ncat > /dev/null\n",
        tools.join("log").display()
    );
    std::fs::write(tools.join("lp"), body).expect("stub");
}

/// B8 and B13: a job whose number `lp` did not report cannot be purged, and both say so.
#[test]
fn moh_b8_print_untracked_job_is_said() {
    let tools = stub_tools("t30u", true, false, false);
    lp_reports_no_job(&tools);
    // The third key leaves the print-queue screen; the fourth, the backup page.
    let mut keys = vec![Key::Enter, Key::Byte(b'p'), Key::Enter, Key::Enter];
    keys.extend(entry(&words_of(0x11)));
    keys.push(Key::Enter); // B9c
    let ram = shm("ram-untracked");
    let (mut tui, frames, _) = win(keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&ram));
    s.moh_b.tools = Some(tools.clone());
    let _ = s.moh_backups(moh_inventory(false));
    let before_b13 = frames.borrow().len();
    let _ = s.moh_b13_for_test();
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&ram);
    // Only the frames drawn before B13: B13 says it too.
    let b8: String = frames.borrow()[..before_b13]
        .iter()
        .map(|f| strip(f))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(fold(&b8).contains(NO_JOB_ID), "B8 does not say it: {b8}");
    let after: String = frames.borrow()[before_b13..]
        .iter()
        .map(|f| strip(f))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        fold(&after).contains(NO_JOB_ID),
        "B13 does not say it: {after}"
    );
    assert!(!log_of(&tools).contains("cancel"), "a purge without a job");
    let _ = std::fs::remove_dir_all(&tools);
}

/// B12: the sheet's `P` says the same for a tile's job with no number.
#[test]
fn moh_b12_sheet_untracked_job_is_said() {
    let tools = stub_tools("b12u", true, false, false);
    lp_reports_no_job(&tools);
    let ram = shm("b12u-ram");
    let (mut tui, frames, _) = win(vec![Key::Enter], (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, Some(&ram));
    s.moh_b.tools = Some(tools.clone());
    s.moh_b.printer = true;
    let tiles = [
        crate::tui::recovery_sheet::Tile {
            label: "ROOT 1".to_owned(),
            text: "ms1 test tile one",
        },
        crate::tui::recovery_sheet::Tile {
            label: "SEED B".to_owned(),
            text: "ms1 test tile two",
        },
    ];
    let _ = s.moh_print_sheet(&tiles);
    let said = fold(&plain(&frames));
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&ram);
    assert!(said.contains(NO_JOB_ID), "{said}");
    let lps = log_of(&tools)
        .lines()
        .filter(|l| *l == "lp -t Refugium page")
        .count();
    assert_eq!(lps, 2, "every tile is still printed");
    let _ = std::fs::remove_dir_all(&tools);
}

/// M-33 (B14): after delivery (stage C) the quit question keeps today's text, without the
/// exposed-seed sentence (SPEC B14: "Ctrl-Q and Ctrl-C keep today's behaviour after delivery").
#[test]
fn moh_quit_after_delivery_has_no_wipe_sentence() {
    let all = direct(
        false,
        vec![Key::Enter, Key::CtrlQ, Key::Byte(b'n'), Key::Enter],
        |s| s.finalized = Some(serde_json::json!({"digest":"abcd"})),
        |s| {
            let (_, owner, _) = s.moh_plates();
            let _ = s.moh_device(owner.expect("owner"));
            crate::wipe::register_r2(Some(crate::wipe::Stage::C));
            let _ = s.si10(false);
        },
    );
    let boxed = fold(&all.replace('\u{2502}', " "));
    assert!(boxed.contains("The wallet was delivered"), "{boxed}");
    assert!(!boxed.contains("not part of any wallet"), "{boxed}");
}

/// M-12 (B11): `l` on a grown heir seed only records `load later` (SPEC B11: the heir loads from
/// seed C's page); it makes no second page and no SEED C item.
#[test]
fn moh_b11_grown_heir_load_later_records_only() {
    let mut extra = 0;
    let all = direct(
        false,
        vec![Key::Byte(b'l'), Key::Enter],
        |s| {
            s.made[2].kind = Kind::Grown { root: 0, index: 2 };
            s.moh_b.form = Some(super::moh_backups::MohForm {
                paper: Some(super::moh_backups::Paper::Page),
                steel: false,
                ms1: false,
            });
        },
        |s| {
            let (_, _, heir) = s.moh_plates();
            let _ = s.moh_device(heir.expect("heir"));
            extra = s.r2_items.iter().filter(|t| t.label == "SEED C").count();
        },
    );
    let all = fold(&all);
    assert!(!all.contains("Load later: seed B"), "{all}");
    assert_eq!(extra, 0, "a SEED C receipt item was added: {all}");
}

// ---- MOH rewalk 1 (Brian 2026-12-15) ----

/// W-RAND-1 (B4): the screen shows the B4 line AND the numbered menu (today's ST-M-01 list);
/// Enter is 1 and `?` keeps the option texts.
#[test]
fn moh_w_rand_1_b4_shows_the_numbered_menu() {
    let mut ui = Mh::new(&["", "?", "2"]);
    let mut s = moh_session(&mut ui, false);
    s.cur_label = "root 1".to_owned();
    assert!(matches!(s.ask_method("Root 1", None), Ok(Method::DiceHand)));
    s.cur_label = "key B".to_owned();
    assert!(matches!(
        s.ask_method("Seed B", None),
        Ok(Method::DiceHashed)
    ));
    drop(s);
    let b4 = "How do you want to draw root 1's random bits? Press Enter for dice, hand-checkable.";
    let at = ui
        .said
        .iter()
        .position(|l| l.contains(b4))
        .expect("the B4 line");
    assert_eq!(ui.said[at + 1], ST_M_01_LIST, "{:#?}", ui.said);
    assert!(ST_M_01.ends_with(ST_M_01_LIST));
    // Seed B's screen: the B4 line, the menu, then `?` says the option texts again.
    let again = ui.said.iter().filter(|l| *l == ST_M_01).count();
    assert_eq!(again, 1, "`?` keeps the option texts: {:#?}", ui.said);
}

/// The step list's marks as `+ Label` lines after the seeds of the owner-heir sitting were made
/// the way `sit` makes them (B4/B5 draws kept, then root 1, seed B grown, seed C drawn), at B6.
fn moh_marks_after_making(drawn_b: bool) -> Vec<(char, String)> {
    use crate::steps::Id;
    let kept = |fill: u8| KeptBits {
        method: Method::DiceHand,
        entropy: Zeroizing::new(vec![fill; 32]),
        rolls: None,
    };
    let plan = moh_plan(if drawn_b { MOH_PLAN_DRAWN } else { MOH_PLAN });
    let (mut tui, _frames, _) = win(vec![Key::Enter; 12], (120, 60), None);
    let mut s = Session::new(inputs(plan), &mut tui);
    s.offline = Some(moh_approval_q(false, false));
    s.steps = crate::steps::Steps::new_r2(plan, false);
    if !drawn_b {
        s.kept_bits.insert(Id::RBits(1), kept(0x11));
        s.moh_drawn.insert(Id::RBits(1));
    }
    for ix in 0..plan.keys.len() {
        if plan.keys[ix].make == Make::Draws {
            s.kept_bits.insert(Id::KBits(ix), kept(0x33));
            s.moh_drawn.insert(Id::KBits(ix));
        }
    }
    s.at(Id::Start);
    s.moh_predraw().map_err(|_| "stopped").expect("predraw");
    for (ri, root) in plan.roots.iter().enumerate() {
        let m = s.make_root(root).map_err(|_| "stopped").expect("root");
        s.set_made(ri, m);
    }
    let base = plan.roots.len();
    for (ix, key) in plan.keys.iter().enumerate() {
        let m = match key.make {
            Make::GrownRoot(n) => s
                .make_grown(ix, key, n, base + ix)
                .map_err(|_| "stopped")
                .expect("grown"),
            _ => s.make_drawn(ix, key).map_err(|_| "stopped").expect("drawn"),
        };
        s.set_made(base + ix, m);
    }
    s.at(Id::Wallet);
    s.steps
        .marks()
        .iter()
        .map(|r| (r.mark, r.label.clone()))
        .collect()
}

/// W-AFTERDICE-1 (a): every seed row of the step list is marked done once the seeds are made:
/// a grown seed whose passphrase switch is off (no screen of its own) is done too.
#[test]
fn moh_w_afterdice_1_every_made_seed_row_is_done() {
    for drawn_b in [false, true] {
        let marks = moh_marks_after_making(drawn_b);
        let wallet = marks
            .iter()
            .position(|(_, l)| l == "Wallet")
            .expect("Wallet");
        let open: Vec<_> = marks[..wallet].iter().filter(|(m, _)| *m != '+').collect();
        assert!(open.is_empty(), "drawn_b {drawn_b}: {marks:?}");
        assert_eq!(marks[wallet].0, '>', "{marks:?}");
    }
}

/// W-AFTERDICE-1 (b): B6's first line says what happened: the root is drawn, grown seeds grew
/// from it, drawn seeds are drawn.
#[test]
fn moh_w_afterdice_1_b6_first_line_says_what_happened() {
    let mut ui = Mh::new(&[]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    assert_eq!(
        s.b6_happened(),
        "Root 1 is drawn. Seed B grew from it. Seed C is drawn."
    );
    // Both seeds grown from root 1 (the owner-and-heir walk).
    s.made[2].kind = Kind::Grown { root: 0, index: 2 };
    assert_eq!(
        s.b6_happened(),
        "Root 1 is drawn. Seeds B and C grew from it."
    );
    drop(s);
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, true, false, None);
    assert_eq!(s.b6_happened(), "Seeds B and C are drawn.");
}

/// W-B6-1: on a passed check B6 keeps the seat lines off the screen and behind ; Enter makes
/// the backups with no second "Press Enter to go on.". A failed check, and any other route, say
/// the lines at once as today.
#[test]
fn moh_w_b6_1_seat_lines_behind_question_mark_one_enter() {
    let mut ui = Mh::new(&["x", "?", ""]);
    let mut s = moh_session(&mut ui, false);
    s.closing_say("seat 1 matches", true);
    assert!(
        s.moh_b
            .b6_detail
            .iter()
            .any(|l| l.contains("seat 1 matches"))
    );
    s.moh_b6_wait().map_err(|_| "stopped").expect("enter");
    drop(s);
    assert_eq!(
        ui.count("seat 1 matches"),
        1,
        "shown by ? only: {:#?}",
        ui.said
    );
    assert_eq!(ui.count("press Enter to go on"), 0, "{:#?}", ui.said);
    assert!(ui.answers.is_empty(), "one ? and one Enter were read");
    // A failed check: today's texts, said at once.
    let mut ui = Mh::new(&[]);
    let mut s = moh_session(&mut ui, false);
    s.closing_say("seat 1 differs", false);
    drop(s);
    assert_eq!(ui.count("seat 1 differs"), 1, "{:#?}", ui.said);
    // Not the owner-heir route.
    let mut ui = Mh::new(&[]);
    let mut s = Session::new(inputs(plan_c()), &mut ui);
    s.closing_say("seat 1 matches", true);
    drop(s);
    assert_eq!(ui.count("seat 1 matches"), 1, "{:#?}", ui.said);
}

/// W-B13-1 (B13): the desktop shows the card and the key plates, not the sitting: B13 says so
/// above its instruction.
#[test]
fn moh_w_b13_1_desktop_shows_the_card_and_plates() {
    let mut ui = Mh::new(&[""]);
    let mut s = moh_session(&mut ui, false);
    s.si8(&[], false).map_err(|_| "stopped").expect("B13");
    drop(s);
    let next = "Next, the desktop shows the wallet card (MR1) and key plates for each kit.";
    let at = ui.said.iter().position(|l| l == next).expect("the line");
    assert!(
        ui.said[at + 1].starts_with("Every seed backup is made and checked."),
        "{:#?}",
        ui.said
    );
}

/// deep-read-mr-cli-1225 M2: no backup holds a passphrase, so the check of a backup and the deliver
/// screen both say so of a seed that has one; without one neither names a passphrase.
#[test]
fn moh_backup_of_a_seed_with_a_passphrase_says_what_it_lacks() {
    const LINE: &str = "Seed C has a passphrase. No backup holds it: Carol keeps it apart from the kit. Without it, seed C's backups restore nothing.";
    for with in [true, false] {
        for root_grows_c in [false, true] {
            let mut ui = Mh::new(&["", ""]);
            let mut s = moh_after_b6(&mut ui, false, false, None);
            if with {
                s.made[2].pass = Zeroizing::new("x".to_owned());
            }
            if root_grows_c {
                s.made[2].kind = Kind::Grown { root: 0, index: 2 };
            }
            let of = |s: &Session, c: bool| {
                (0..s.plates.len())
                    .find(|&i| {
                        s.made[s.plates[i].key].letter == if c { 'C' } else { 'A' }
                            && matches!(s.plates[i].plate, Plate::Root(_)) != c
                    })
                    .expect("the plate")
            };
            let i = of(&s, !root_grows_c);
            s.moh_b9c(i, moh_backups::Medium::Page)
                .map_err(|_| "stopped")
                .expect("B9c");
            s.si8(&[], false).map_err(|_| "stopped").expect("B13");
            drop(s);
            let lacks = if with {
                " (only with its passphrase, which no backup holds)"
            } else {
                ""
            };
            let want = if root_grows_c {
                format!(
                    "Checked: root 1's backup page matches. It restores seed B and seed C{lacks}."
                )
            } else {
                format!(
                    "Checked: seed C's backup page matches. It restores seed C, Carol's key{lacks}."
                )
            };
            assert_eq!(ui.count(&want), 1, "{want}: {:#?}", ui.said);
            assert_eq!(ui.count(LINE), usize::from(with), "{:#?}", ui.said);
            if with {
                let at = |t: &str| ui.said.iter().position(|l| l.starts_with(t)).expect("said");
                assert!(at(LINE) < at("Every seed backup is made and checked."));
            }
        }
    }
}

const B8_ONE: &str = "The QR, the 24 words and the ms1 string each hold the whole seed: keeping any one of them is the backup.";

/// The frames of root 1's B8 page with a default printer, `keys` after B7's Enter.
fn b8_frames(keys: Vec<Key>, words_qr: bool) -> String {
    let dir = shm("w8");
    let tools = stub_tools("w8-printer", true, false, false);
    let mut all_keys = vec![Key::Enter];
    all_keys.extend(keys);
    let (mut tui, frames, _) = win(all_keys, (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, words_qr, Some(&dir));
    s.moh_b.tools = Some(tools.clone());
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    drop(tui);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&tools);
    fold(&plain(&frames))
}

/// W-B8-1: every page says that the QR, the words and the ms1 string each hold the whole seed,
/// and the page still fits its minimum window (the one-photo page).
#[test]
fn moh_w_b8_1_page_says_any_one_is_the_backup() {
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    for i in 0..s.plates.len() {
        let page = s.moh_page_for(i);
        let (mw, mh) = page.min_size();
        let at_min = fold(&strip(&page.frame(
            crate::tui::Look::default(),
            mw,
            mh,
            false,
            false,
        )));
        assert!(at_min.contains(B8_ONE), "plate {i} at {mw}x{mh}: {at_min}");
    }
}

/// W-B8-3 and W-B8-4: the footer lists every key the page takes (Enter, ?, the QR key, p with a
/// printer, r on root 1), and `r` is said in plain words.
#[test]
fn moh_w_b8_3_footer_lists_every_key_and_r_is_plain() {
    let all = b8_frames(vec![Key::Enter], false);
    for want in [
        "Enter: check it.",
        "?: help.",
        "c: show the CompactSeedQR instead of the ms1 QR.",
        "p: print.",
        "r: show how your dice became bits.",
    ] {
        assert!(all.contains(want), "missing {want:?}: {all}");
    }
    assert!(!all.contains("roll-to-bit lines."), "{all}");
    // Seed C's page: no `r` (no dice lines), and with Words QR on both QR codes are drawn, so
    // no QR key is offered.
    let mut ui = Mh::new(&[]);
    let mut s = moh_after_b6(&mut ui, false, true, None);
    s.moh_b.printer = true;
    let page = s.moh_page_for(2);
    let text = fold(&strip(&page.frame(
        crate::tui::Look::default(),
        120,
        70,
        false,
        false,
    )));
    assert!(
        text.contains("Enter: check it. ?: help. p: print."),
        "{text}"
    );
    assert!(
        !text.contains("r: show") && !text.contains("c: show"),
        "{text}"
    );
}

/// W-B8-2: `c` swaps the page's QR between the ms1 QR (default) and the CompactSeedQR.
#[test]
fn moh_w_b8_2_c_swaps_the_qr_and_b9_accepts_either() {
    let ms1 = mr_codec::root::entropy_plate_string(&[0x11; 32]).expect("ms1");
    let (size, dark) = crate::page::modules_of(ms1.as_bytes()).expect("a QR");
    let ms1_rows: Vec<String> = crate::page::frame_rows(size, &dark)
        .iter()
        .map(|r| r.to_string())
        .collect();
    let compact_rows = qr_glyphs(&[0x11; 32]);
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    let mut page = s.moh_page_for(0);
    let look = crate::tui::Look::default();
    let ms1_page = page.frame(look, 120, 70, false, false);
    assert!(ms1_rows.iter().all(|r| ms1_page.contains(r.as_str())));
    assert!(!compact_rows.iter().all(|r| ms1_page.contains(r.as_str())));
    page.alt = true;
    let alt = page.frame(look, 120, 70, false, false);
    assert!(compact_rows.iter().all(|r| alt.contains(r.as_str())));
    assert!(!ms1_rows.iter().all(|r| alt.contains(r.as_str())));
    assert!(fold(&strip(&alt)).contains("CompactSeedQR"));
    assert!(
        fold(&strip(&alt)).contains("c: show the ms1 QR instead of the CompactSeedQR."),
        "{}",
        fold(&strip(&alt))
    );
    drop(s);
    // The key, then B9 with the CompactSeedQR read back (the reader's hex output): matched.
    let hex = "11".repeat(32);
    let mut keys = vec![Key::Byte(b'c'), Key::Enter];
    keys.extend(entry(&hex));
    keys.push(Key::Enter);
    let (all, ()) = moh_flow("", false, false, keys, |_| ());
    let flat = fold(&all);
    assert!(
        flat.contains("Scan the CompactSeedQR on root 1's page, or type its 24 words from the page, not memory."),
        "{flat}"
    );
    assert!(
        flat.contains("Checked: root 1's backup page matches"),
        "{flat}"
    );
    // Not toggled: the instruction still names the ms1 QR.
    let mut keys = vec![Key::Enter];
    keys.extend(entry(&hex));
    let (all, ()) = moh_flow("", false, false, keys, |_| ());
    assert!(
        fold(&all).contains(
            "Scan the ms1 QR on root 1's page, or type its 24 words from the page, not memory."
        ),
        "{all}"
    );
    // A CompactSeedQR of a DIFFERENT seed is refused.
    let other = "44".repeat(32);
    let mut keys = vec![Key::Byte(b'c'), Key::Enter];
    keys.extend(entry(&other));
    let (all, ()) = moh_flow("", false, false, keys, |_| ());
    let flat = fold(&all);
    assert!(flat.contains("This is not the seed of root 1"), "{flat}");
    assert!(
        !flat.contains("Checked: root 1's backup page matches"),
        "{flat}"
    );
}

/// W-B8-2 (review I-1): with Words QR on, `c` shows only the CompactSeedQR, so B9 names it.
#[test]
fn moh_w_b8_2_c_with_words_qr_names_the_compactseedqr() {
    let hex = "11".repeat(32);
    let mut keys = vec![Key::Byte(b'c'), Key::Enter];
    keys.extend(entry(&hex));
    keys.push(Key::Enter);
    let (all, ()) = moh_flow("", false, true, keys, |_| ());
    let flat = fold(&all);
    assert!(
        flat.contains("Scan the CompactSeedQR on root 1's page"),
        "{flat}"
    );
    assert!(!flat.contains("Scan the ms1 QR"), "{flat}");
}

/// W-SEEDC-1 (seed C's B8 page): one line says why seed C has its own backup.
#[test]
fn moh_w_seedc_1_page_says_why_seed_c_has_its_own_backup() {
    let mut ui = Mh::new(&[]);
    let s = moh_after_b6(&mut ui, false, false, None);
    let line = "Seed C gets its own backup because Carol does not hold root 1.";
    let c = s.moh_page_for(2);
    let text = fold(&strip(&c.frame(
        crate::tui::Look::default(),
        120,
        70,
        false,
        false,
    )));
    assert!(text.contains(line), "{text}");
    for i in [0, 1] {
        if i < s.plates.len() && i != 2 {
            let p = s.moh_page_for(i);
            let t = fold(&strip(&p.frame(
                crate::tui::Look::default(),
                120,
                70,
                false,
                false,
            )));
            assert!(!t.contains("gets its own backup because"), "plate {i}: {t}");
        }
    }
}

/// W-SEEDC-2: before seed C's page the sitting asks whether Carol's signing device is here
/// (Enter yes, n no). Yes: the page says to make the backup then load it on the device, B11
/// follows. No: the page says Carol loads it later from the page, B11 is not asked again and
/// the status is "later".
#[test]
fn moh_w_seedc_2_asks_whether_the_device_is_here() {
    let q = "Is Carol's signing device here? Press Enter for yes, or type n for no.";
    // Yes.
    let mut keys = root_checked();
    keys.push(Key::Enter); // B10
    keys.extend(heir_checked()); // the question (yes), B8, B9, B9c
    keys.push(Key::Enter); // B11
    let (all, st) = moh_flow("", false, false, keys, |s| {
        s.moh_b
            .st
            .values()
            .filter(|t| t.device == Some("sitting"))
            .count()
    });
    let flat = fold(&all);
    assert!(flat.contains(q), "{flat}");
    assert!(
        flat.contains("Make seed C's backup, then load seed C on Carol's signing device."),
        "{flat}"
    );
    assert!(flat.contains("Seed C fingerprint:"), "B11 follows: {flat}");
    assert_eq!(st, 2, "seed B and seed C loaded in the sitting");
    assert!(
        at(&flat, q) < at(&flat, "SEED C: SIGNING DEVICE ONLY"),
        "{flat}"
    );
    // No.
    let mut keys = root_checked();
    keys.push(Key::Enter); // B10
    keys.extend(typed("n")); // the question: no
    keys.extend(heir_checked()[1..].to_vec()); // B8, B9, B9c
    let (all, later) = moh_flow("", false, false, keys, |s| {
        s.moh_b
            .st
            .values()
            .filter(|t| t.device == Some("later"))
            .count()
    });
    let flat = fold(&all);
    assert!(
        flat.contains("Carol loads seed C later from this page."),
        "{flat}"
    );
    assert!(
        !flat.contains("Seed C fingerprint:"),
        "B11 is not shown again: {flat}"
    );
    assert_eq!(later, 1, "seed C recorded as loaded later");
}

/// W-B11-1: B11 mirrors B10: scan, check the fingerprint, then Enter; otherwise `l`; the
/// passphrase variant likewise.
#[test]
fn moh_w_b11_1_checks_the_fingerprint_like_b10() {
    let mut keys = root_checked();
    keys.push(Key::Enter); // B10
    keys.extend(heir_checked());
    keys.push(Key::Enter); // B11
    let (all, fp) = moh_flow("", false, false, keys, |s| s.made[2].fingerprint.clone());
    let flat = fold(&all);
    assert!(
        flat.contains(&format!(
            "Scan this QR with Carol's signing device. Check it shows fingerprint {fp}, then press Enter. Otherwise press l."
        )),
        "{flat}"
    );
    assert!(
        !flat.contains("If Carol's signing device is here"),
        "{flat}"
    );
}

#[test]
fn heir_hand_copy_identifies_the_holder_and_device_step() {
    for here in [false, true] {
        let mut ui = Mh::new(&[""]);
        let mut s = moh_after_b6(&mut ui, false, false, None);
        s.moh_b.heir_here = Some(here);
        assert!(s.moh_b8_hand(2, true).is_ok());
        drop(s);
        assert_eq!(
            ui.count("Seed C gets its own backup because Carol does not hold root 1."),
            1
        );
        assert_eq!(
            ui.count("Carol loads seed C later from this page."),
            usize::from(!here)
        );
        assert_eq!(
            ui.count("Make seed C's backup, then load seed C on Carol's signing device."),
            usize::from(here)
        );
    }
}

#[test]
fn checked_steel_is_also_backed_up() {
    let mut ui = Mh::new(&[""]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    assert!(!s.moh_b.st.get(&2).is_some_and(|st| st.backed_up));
    assert!(
        s.moh_b9c(2, super::moh_backups::Medium::Steel { again: false })
            .is_ok()
    );
    let st = &s.moh_b.st[&2];
    assert!(st.checked && st.backed_up);
}

#[test]
fn owner_heir_hand_help_names_both_forms() {
    let mut ui = Mh::new(&["?", "hand", "?"]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    let _ = s.moh_backups(moh_inventory(false));
    drop(s);
    assert_eq!(
        ui.count("Both makes one paper and one steel copy, each checked."),
        1
    );
    assert_eq!(ui.count("Either one alone restores the seed."), 1);
}

#[test]
fn owner_heir_page_and_signer_help() {
    let mut keys = vec![Key::Byte(b'?')];
    keys.extend(root_checked());
    keys.push(Key::Byte(b'?'));
    let (shown, ()) = moh_flow("", false, false, keys, |_| ());
    let shown = fold(&shown);
    assert!(shown.contains("Anyone who sees the page, a photo or a print can restore this seed."));
    assert!(shown.contains("Seed B grows from root 1, so root 1's backup restores it"));
}

#[test]
fn moh_b12_local_failure_visible() {
    let (mut tui, frames, _) = win(vec![], (120, 60), None);
    let mut s = moh_after_b6(&mut tui, false, false, None);
    s.moh_b.tools = Some(PathBuf::from("missing-print-tools"));
    s.moh_b.printer = true;
    let tiles = [crate::tui::recovery_sheet::Tile {
        label: "ROOT".into(),
        text: "ms1 test tile",
    }];
    assert!(
        s.moh_print_sheet(&tiles).is_err(),
        "must wait for acknowledgment"
    );
    drop(s);
    assert!(fold(&plain(&frames)).contains("Printing failed"));
}

#[test]
fn moh_b12_local_no_printer() {
    let keys = vec![Key::Byte(b'p'), Key::Byte(b't'), Key::Enter];
    let (mut tui, frames, _) = win(keys, (160, 80), None);
    let mut s = moh_after_b6(&mut tui, false, false, None);
    s.moh_b.printer = false;
    let tiles = [crate::tui::recovery_sheet::Tile {
        label: "ROOT".into(),
        text: "ms1 test tile",
    }];
    let _ = s.moh_show_tiles(&tiles);
    drop(s);
    let all = fold(&plain(&frames));
    assert!(all.contains("Creator recovery sheet | ALL HOLDERS' SECRETS"));
    assert!(all.contains("This sheet holds every seed"));
    assert!(all.contains("T text"));
    assert!(!all.contains("P print"));
}

#[test]
fn moh_b12_local_steel_menu() {
    let mut ui = Mh::new(&["f"]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    assert_eq!(s.r2_menu(Some("paper")).ok(), Some('f'));
    drop(s);
    assert!(ui.said.iter().any(|l| {
        l.contains("No match. Type a: type again, e: make again, f: make on paper, q: stop.")
    }));
}

/// E-SIT-96: B9c names the plates to destroy before its Enter: with "if" when `e` was not
/// pressed, else E-SIT-87's line.
#[test]
fn ms_steel_spare_plates_owner_heir() {
    for (again, line) in [
        (false, "If more than one steel plate was cut for "),
        (true, "Keep the plate you just typed: "),
    ] {
        let mut ui = Mh::new(&[""]);
        let mut s = moh_after_b6(&mut ui, false, false, None);
        assert!(
            s.moh_b9c(2, super::moh_backups::Medium::Steel { again })
                .is_ok()
        );
        drop(s);
        let at = |n: &str| {
            ui.said
                .iter()
                .position(|l| l.contains(n))
                .unwrap_or_else(|| panic!("no {n}: {:?}", ui.said))
        };
        assert!(at(line) < at("Press Enter to go on."), "{:?}", ui.said);
        assert_eq!(ui.count("destroy"), 1, "{:?}", ui.said);
    }
    // A page or a hand copy has no such line.
    let mut ui = Mh::new(&[""]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    assert!(s.moh_b9c(2, super::moh_backups::Medium::Page).is_ok());
    drop(s);
    assert_eq!(ui.count("destroy"), 0, "{:?}", ui.said);
}

/// E-SIT-96: what nobody sees in a name the approval carries is written as its number.
#[test]
fn ms_review_shows_hidden_characters() {
    let approval = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-1","network":"signet",
            "height":850_000,"median_time":1_899_979_200_i64,"clock":1_900_100_000_i64,
            "policy":"template wsh(pk(@0))\nname \u{202e}F\u{e9}\u{200d}","kits":[["Kit\u{200b} 1"]]}),
        std::path::PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    let mut ui = Lines(Vec::new());
    assert_eq!(approval.review(&mut ui), Ok(()));
    let line = |head: &str| {
        ui.0.iter()
            .find(|l| l.starts_with(head))
            .expect("a line")
            .clone()
    };
    assert_eq!(
        line("Policy: "),
        "Policy: \"template wsh(pk(@0))\\nname \\u{202e}F\u{e9}\u{200d}\""
    );
    assert_eq!(
        line("Public kit assignments: "),
        "Public kit assignments: [[\"Kit\\u{200b} 1\"]]"
    );
}

/// E-SIT-92 (owner-heir): once the wallet is made, another passphrase of a seed is asked about;
/// `n` keeps the one the wallet has, `y` ends the sitting. Before that nothing is asked.
#[test]
fn ms_change_of_a_passphrase_after_the_wallet() {
    use crate::tui::keys::Key;
    let typed = |then: &str| -> Vec<Key> {
        "other\rother\r"
            .chars()
            .chain(then.chars())
            .map(|c| {
                if c == '\r' {
                    Key::Enter
                } else {
                    Key::Byte(c as u8)
                }
            })
            .collect()
    };
    for (made, then, want) in [
        (false, "", Some("other")),
        (true, "n", Some("mine")),
        (true, "y", None),
    ] {
        let frames = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let port = super::backups_r2_tests::KeyPort::new(&frames, typed(then));
        let mut tui = crate::tui::Tui::with_port(port, false);
        let mut s = Session::new(inputs(moh_plan(MOH_PLAN)), &mut tui);
        s.offline = Some(moh_approval(true));
        s.steps = crate::steps::Steps::new_r2(s.inp.plan, false);
        let row = crate::steps::Id::KPass(1);
        s.at(row);
        s.kept_pass.insert(row, Zeroizing::new("mine".to_owned()));
        s.finalized = made.then(|| serde_json::json!({}));
        let got = s.moh_pass('C', PassKind::Own, row).ok();
        assert_eq!(got.as_ref().map(|p| p.as_str()), want, "{made} {then}");
        if let Some(w) = want {
            assert_eq!(s.kept_pass[&row].as_str(), w);
        }
        drop(s);
        drop(tui);
        let all = frames.borrow().join(" ");
        let all = all.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(all.contains("take the new answer for"), made, "{then}");
    }
}

/// E-SIT-90: every secret is wiped before the wallet is delivered, and the step list is closed;
/// the last screen uses public values only.
#[test]
fn ms_seeds_wiped_before_delivery() {
    let d = PathBuf::from(format!(
        "/dev/shm/mr-moh-predelivery-{}",
        std::process::id()
    ));
    let mut ui = Mh::new(&["", ""]);
    let mut s = moh_after_b6(&mut ui, false, false, Some(&d));
    let folder = d.join(Ram::NAME);
    assert!(folder.is_dir());
    s.steps = crate::steps::Steps::new_r2(s.inp.plan, false);
    s.steps.at(crate::steps::Id::HandBack);
    let row = crate::steps::Id::KPass(1);
    let secret = || Zeroizing::new("secret".to_owned());
    s.brought = vec![Some(s.made[0].clone())];
    s.last_rolls = Some(secret());
    s.used_draws = vec![crate::draws::UsedDraws {
        owner: "Seed C".to_owned(),
        kind: crate::draws::DrawKind::Dice,
        symbols: Zeroizing::new(vec![1; 9]),
    }];
    s.pw_words = Some(secret());
    s.pw_key = Some(PlatesKey {
        key: Zeroizing::new([7; 32]),
        salt: [0; 16],
    });
    s.pw_drawn = Some(secret());
    s.kept_bits.insert(
        crate::steps::Id::KBits(1),
        KeptBits {
            method: Method::Coins,
            entropy: Zeroizing::new(vec![7; 32]),
            rolls: None,
        },
    );
    s.kept_pass.insert(row, secret());
    s.kept_hot = Some(KeptHot {
        none: false,
        words: Some(Zeroizing::new(vec![7; 16])),
    });
    assert!(s.steps.marks().iter().all(|r| !r.shut));
    s.wipe_before_delivery();
    assert!(!folder.exists(), "the RAM folder");
    assert!(s.ram.is_none() && s.made.is_empty() && s.brought.is_empty());
    assert!(s.last_rolls.is_none() && s.used_draws.is_empty());
    assert!(s.pw_words.is_none() && s.pw_key.is_none() && s.pw_drawn.is_none());
    assert!(s.kept_bits.is_empty() && s.kept_pass.is_empty() && s.kept_hot.is_none());
    for r in s.steps.marks() {
        assert_eq!((r.shut, r.locked), (!r.cur, !r.cur), "{}", r.label);
        assert_eq!(r.go.is_none(), !r.cur, "{}", r.label);
    }
    s.finalized = Some(serde_json::json!({"digest":"abcd"}));
    s.si10(false)
        .map_err(|_| "stopped")
        .expect("the last screen");
    drop(s);
    assert_eq!(ui.count("Result check for the desktop: "), 1);
    assert_eq!(ui.count("still being read"), 0);
    let _ = std::fs::remove_dir_all(&d);
}

/// E-SIT-90: a photo that ran past its limit still holds its pixels: the last screen says so.
#[test]
fn ms_last_screen_names_a_photo_still_read() {
    let _one = crate::sheet::one_read();
    for skip in [false, true] {
        let mut ui = Mh::new(&[""]);
        let mut s = moh_session(&mut ui, false);
        s.finalized = Some(serde_json::json!({"digest":"abcd"}));
        crate::sheet::hold_a_read();
        let end = s.si10(skip).is_ok();
        crate::sheet::let_go();
        drop(s);
        assert!(end);
        assert_eq!(
            ui.count("One photo of this sitting is still being read in the background, so a copy of it stays in memory until that ends: do not let this computer sleep or hibernate until then. End mr-sitting with Enter, not by closing the window. If it then says that a photo was still being read, turn this computer off before you use it for anything else."),
            1,
            "{:?}",
            ui.said
        );
    }
}

/// E-SIT-90: the review of the approval route says that the computer must stay awake.
#[test]
fn ms_review_says_no_sleep() {
    const LINE: &str = "Do not let this computer sleep or hibernate until the sitting has ended: hibernation writes its memory, with the seeds in it, to the disk.";
    let mut ui = Lines(Vec::new());
    let approval = crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "height":850_000,"median_time":1_899_979_200_i64,"clock":1_900_100_000_i64,
            "policy":"template wsh(pk(@0))\nname F","kits":[]}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    );
    assert_eq!(approval.review(&mut ui), Ok(()), "{:?}", ui.0);
    let at: Vec<usize> = (0..ui.0.len()).filter(|&n| ui.0[n] == LINE).collect();
    assert_eq!(at.len(), 1, "{:?}", ui.0);
    assert!(
        ui.0[at[0] - 1].starts_with("Approval SHA-256: "),
        "{:?}",
        ui.0
    );
}

/// The sitting's own check of its seats, for a finalizer that takes one key at two of them.
#[test]
fn ms_one_key_at_two_seats_is_refused() {
    let mut ui = Mh::new(&[]);
    let mut s = moh_after_b6(&mut ui, false, false, None);
    assert_eq!(s.check_sitting_seat_keys(), Ok(()));
    let m = s
        .made
        .iter_mut()
        .find(|m| !m.records.is_empty())
        .expect("a seat");
    let mut again = m.records[0].clone();
    let first = again.seat;
    again.seat = 9;
    m.records.push(again);
    assert_eq!(
        s.check_sitting_seat_keys(),
        Err(format!(
            "seats @{first} and @9 have the same signing public key"
        ))
    );
}
