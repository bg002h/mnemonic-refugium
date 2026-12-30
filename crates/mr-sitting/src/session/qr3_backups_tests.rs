//! FIX_walk_qr3_backups_1212 rows (scratch, fix-walk-qr3-backups-1212): W5 (print one seed's
//! backup), W6 (the r2 seed read-back's kept seed form), W7 (print the public items, one page per
//! kit and one per extra key plate, then each item read back from its page), W9 (SI-PHOTO probes
//! locked memory first).

use super::*;
use crate::net::SeedChoice;
use std::collections::VecDeque;

const MR1_A: &str = "mr1paaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MR1_B: &str = "mr1bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const MK1_A: &str = "mk1cccccccccccccccccccccccccccccc";
const MK1_B: &str = "mk1dddddddddddddddddddddddddddddd";

const PUB_Q: &str = "Print the public cards and key plates now, each kit on its own page(s) with each item's QR code? Type print to print them, or press Enter to write them by hand:";
const PUB_VIEWER: &str = "in a local offline viewer and print every page: each kit starts on a new page. Close the viewer and press Enter to remove the RAM copy.";
const PUB_AFTER: &str = "The printed pages are the paper copies of the public items. Each item is read back from its page in list order: scan its QR code or type its string.";

/// A scripted `Ui`: line answers, seed record choices, and a snapshot of the RAM folder at each hold.
struct T {
    tui: bool,
    said: Vec<String>,
    answers: VecDeque<String>,
    forms: Vec<(String, String, String)>,
    choices: VecDeque<SeedChoice>,
    prints: Vec<bool>,
    ram: Option<PathBuf>,
    held: Vec<Vec<(String, String)>>,
}

impl crate::net::Ui for T {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn named(&mut self, name: &str, text: &str) {
        self.said.push(format!("[{name}] {text}"));
    }
    fn ask(&mut self) -> Option<String> {
        self.answers.pop_front()
    }
    fn is_tui(&self) -> bool {
        self.tui
    }
    fn seed_form(&mut self, form: crate::tui::seed_form::SeedForm) {
        self.forms.push((form.title, form.instruction, form.notice));
    }
    fn seed_wait_choice(
        &mut self,
        _title: &str,
        _record: &str,
        _words: &str,
        _entropy: &[u8],
        _series: bool,
        print: bool,
    ) -> Option<SeedChoice> {
        self.prints.push(print);
        if !self.tui {
            return self.ask().map(|_| SeedChoice::Continue);
        }
        Some(self.choices.pop_front().unwrap_or(SeedChoice::Continue))
    }
    fn hold(&mut self) -> Option<()> {
        let mut files = Vec::new();
        if let Some(d) = &self.ram {
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let body = std::fs::read_to_string(e.path()).unwrap_or_default();
                    files.push((name, body));
                }
            }
        }
        files.sort();
        self.held.push(files);
        Some(())
    }
}

fn t(tui: bool, answers: &[String], choices: &[SeedChoice], ram: Option<&Path>) -> T {
    T {
        tui,
        said: Vec::new(),
        answers: answers.iter().cloned().collect(),
        forms: Vec::new(),
        choices: choices.iter().copied().collect(),
        prints: Vec::new(),
        ram: ram.map(|d| d.join("refugium-sitting")),
        held: Vec::new(),
    }
}

fn plan_c() -> &'static Plan {
    let bytes =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c.txt"))
            .expect("plan-c.txt");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

fn inputs(plan: &'static Plan, runtime: Option<PathBuf>) -> Inputs<'static> {
    Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime,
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

/// An approval `-3` session of plan-c, holders Alice and Bob (cosigners), with a RAM folder at
/// `ram` when given. The approval is a D28 Refugium Wallet's (BW 4.1 `receipt_states`).
fn r2<'a>(ui: &'a mut dyn crate::net::Ui, ram: Option<&Path>) -> Session<'static, 'a> {
    r2_with(
        ui,
        ram,
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "receipt_states":["verified","printed-not-read-back","skipped-test-network"]}),
    )
}

/// [`r2`] with the approval `approval`.
fn r2_with<'a>(
    ui: &'a mut dyn crate::net::Ui,
    ram: Option<&Path>,
    approval: serde_json::Value,
) -> Session<'static, 'a> {
    let mut s = Session::new(inputs(plan_c(), ram.map(Path::to_path_buf)), ui);
    s.offline = Some(crate::offline::Offline::for_test(
        approval,
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    ));
    let rows: Vec<(&str, &str, Vec<String>, Vec<String>)> = vec![
        ("Alice", "cosigner", Vec::new(), Vec::new()),
        ("Bob", "cosigner", Vec::new(), Vec::new()),
    ];
    s.finalized = Some(serde_json::json!({
        "holders": serde_json::to_string(&("b", rows)).expect("json"),
    }));
    if let Some(d) = ram {
        s.ram = Ram::create(d).ok();
        assert!(s.ram.is_some(), "a RAM folder at {}", d.display());
    }
    s
}

fn seed(s: &Session, letter: char, fill: u8) -> Made {
    let mut m = Made {
        key_ix: 0,
        brought: false,
        letter,
        person: "Bob".to_owned(),
        role: "cosigner".to_owned(),
        name: format!("Seed {letter}"),
        entropy: Zeroizing::new(vec![fill; 32]),
        pass: Zeroizing::new(String::new()),
        fingerprint: String::new(),
        records: Vec::new(),
        kind: Kind::Own,
        asks: false,
        rolls: None,
    };
    let (fp, records) = s.keys_of(&m.entropy, "", &s.inp.plan.keys[0]);
    m.fingerprint = fp;
    m.records = records;
    m
}

fn ms1(fill: u8) -> String {
    mr_codec::root::entropy_plate_string(&[fill; 32]).expect("ms1")
}

fn words(fill: u8) -> String {
    Seed::from_entropy(SeedLanguage::English, &[fill; 32], "")
        .expect("a seed")
        .words_text()
        .to_string()
}

fn item(kit: &str, label: &str, value: &str) -> (String, String, String) {
    (kit.to_owned(), label.to_owned(), value.to_owned())
}

fn inv(items: Vec<(String, String, String)>) -> backups::Inventory {
    ("binding".to_owned(), items, Vec::new())
}

/// A fresh RAM folder for one row (removed by the row).
fn ramdir(tag: &str) -> PathBuf {
    let d = PathBuf::from(format!("/dev/shm/mr-qr3-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("ram dir");
    d
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

fn files_in(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// W5 (SI-7d erratum, ST-SW-01b): on a paper copy with the RAM folder, in the TUI, the record screen
/// offers P; P writes `seed-backup.html` with this seed only (its words, its ms1 string, an ms1 QR and a
/// CompactSeedQR), shows the viewer line and the secret note, removes it on Enter, returns to the record
/// screen, and the read-back then runs as for any paper copy.
#[test]
fn ms_r2_seed_print_offered_on_paper() {
    let d = ramdir("w5a");
    let answers = s(&["", "", "", "y"])
        .into_iter()
        .chain([ms1(0x11), String::new()])
        .chain(s(&["y"]))
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(
        true,
        &answers,
        &[
            SeedChoice::Continue,
            SeedChoice::Print,
            SeedChoice::Continue,
        ],
        Some(&d),
    );
    let left;
    {
        let mut x = r2(&mut ui, Some(&d));
        x.made = vec![seed(&x, 'B', 0x11), seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![
            item("Bob", "Seed B", "seed B"),
            item("Bob", "Seed C", "seed C"),
        ]));
        left = files_in(&d.join("refugium-sitting"));
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(
        ui.prints,
        [true, true, true],
        "P offered on every paper record screen: {said}"
    );
    let page = ui
        .held
        .iter()
        .flatten()
        .find(|(n, _)| n == "seed-backup.html")
        .map(|(_, b)| b.clone())
        .unwrap_or_else(|| panic!("no seed-backup.html while the viewer line showed: {said}"));
    let code = ms1(0x22);
    let first_line = (0..40)
        .step_by(4)
        .map(|i| &code[i..i + 4])
        .collect::<Vec<_>>()
        .join(" ");
    assert!(page.contains(&format!("{first_line}<br>{}", &code[40..44])));
    let flat: String = page.replace("<br>", "").split_whitespace().collect();
    assert!(
        flat.contains(&ms1(0x22)),
        "seed C's ms1 string is on the page"
    );
    let w = words(0x22);
    assert!(
        w.split_whitespace().all(|x| page.contains(x)),
        "seed C's words are on the page"
    );
    assert!(
        !flat.contains(&ms1(0x11)),
        "seed B's ms1 is not on seed C's page"
    );
    assert_eq!(
        page.matches("<svg").count(),
        2,
        "an ms1 QR and a CompactSeedQR"
    );
    assert!(page.contains("SEED C"), "the page's title");
    let (mut q1, mut q2) = (String::new(), String::new());
    super::print_r2::qr_svg(&mut q1, ms1(0x22).as_bytes()).expect("qr");
    super::print_r2::qr_svg(&mut q2, &[0x22u8; 32]).expect("qr");
    assert!(page.contains(&q1), "the ms1 QR carries the ms1 text");
    assert!(
        page.contains(&q2),
        "the CompactSeedQR carries the entropy bytes"
    );
    assert!(page.contains("Secret: anyone who reads this page can restore this seed."));
    assert!(said.contains(VIEWER_ONE), "{said}");
    assert!(said.contains(SEED_P_NOTE), "{said}");
    assert!(
        left.is_empty(),
        "the RAM copy is removed on Enter: {left:?}"
    );
    let shows = ui
        .said
        .iter()
        .filter(|l| l.contains("make backup \"SEED C: SIGNING DEVICE ONLY\" now"))
        .count();
    assert_eq!(
        shows, 1,
        "the hand-copy line shows once, before the print: {said}"
    );
    let printed_line = ui
        .said
        .iter()
        .filter(|l| l.contains("backup \"SEED C: SIGNING DEVICE ONLY\" is on the printed page"))
        .count();
    assert_eq!(
        printed_line, 1,
        "the record screen returns after the print with the printed-page line: {said}"
    );
    assert!(
        said.contains("backup \"SEED C: SIGNING DEVICE ONLY\" is on the printed page: its words and ms1 string under the title \"SEED C: SIGNING DEVICE ONLY\". If that page did not print, write them on paper under that title now. Press Enter when the backup is done"),
        "{said}"
    );
    assert_eq!(said.matches("is checked: it matches").count(), 2, "{said}");
}

/// W5 (BW SI-10, E-SIT-72): the SI-10 printer line's forms. After a seed backup page was printed:
/// the queue form (swap off), the queue-and-swap form (swap on), and, when `seed-backup.html` is
/// still in the RAM folder, the left-page form in both; without a print there is no line.
#[test]
fn ms_r2_si10_printer_line_forms() {
    const OFF: &str = "Each seed backup page you printed was removed from this program's memory, but the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists before you leave this computer.";
    const SWAP: &str = "Each seed backup page you printed was removed from this program's memory, but this computer's disk (swap) can still hold those seeds, and the print system (CUPS) keeps each printed page as a file on this disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists before you leave this computer.";
    for printed in [true, false] {
        let d = ramdir(if printed { "w5e" } else { "w5f" });
        let off: &'static Path = Box::leak(d.join("swaps-off").into_boxed_path());
        let on: &'static Path = Box::leak(d.join("swaps-on").into_boxed_path());
        std::fs::write(off, "Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n").expect("swaps");
        std::fs::write(
            on,
            "Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n/dev/x\tpartition\t1\t0\t-2\n",
        )
        .expect("swaps");
        let answers = s(&["", "y"])
            .into_iter()
            .chain([ms1(0x22), String::new()])
            .collect::<Vec<_>>();
        let choices: &[SeedChoice] = if printed {
            &[SeedChoice::Print, SeedChoice::Continue]
        } else {
            &[SeedChoice::Continue]
        };
        let mut ui = t(true, &answers, choices, Some(&d));
        {
            let mut x = r2(&mut ui, Some(&d));
            x.made = vec![seed(&x, 'C', 0x22)];
            let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
            x.inp.swaps = off;
            let line = x.seed_page_printer_line();
            assert_eq!(line.as_deref(), printed.then_some(OFF), "{line:?}");
            x.inp.swaps = on;
            let line = x.seed_page_printer_line();
            assert_eq!(line.as_deref(), printed.then_some(SWAP), "{line:?}");
            // A page the wipe could not remove is named instead.
            let stuck = d.join("refugium-sitting").join("seed-backup.html");
            std::fs::write(&stuck, b"x").expect("a left page");
            for (swaps, held) in [
                (
                    off,
                    "the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists",
                ),
                (
                    on,
                    "this computer's disk (swap) can still hold those seeds, and the print system (CUPS) keeps each printed page as a file on this disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists",
                ),
            ] {
                x.inp.swaps = swaps;
                let left = x.seed_page_printer_line();
                assert_eq!(left.is_some(), printed, "{left:?}");
                if let Some(left) = left {
                    assert!(
                        left.starts_with("The seed backup page you printed is still a file in this program's memory, ")
                            && left.contains(", which this program could not remove: delete it now; ")
                            && left.ends_with(&format!("{held} before you leave this computer.")),
                        "{left}"
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
        let said = ui.said.join("\n");
        assert_eq!(said.matches("is checked: it matches").count(), 1, "{said}");
    }
}

/// W5: P is not offered without the RAM folder, in line mode, or on a steel copy's record screen.
#[test]
fn ms_r2_seed_print_not_offered_on_steel_or_without_ram() {
    // No RAM folder, TUI.
    let answers = s(&["", "y"])
        .into_iter()
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(true, &answers, &[SeedChoice::Continue], None);
    {
        let mut x = r2(&mut ui, None);
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    assert_eq!(ui.prints, [false], "no RAM folder: {:#?}", ui.said);
    // Line mode, RAM folder.
    let d = ramdir("w5b");
    let answers = s(&["", "", "y"])
        .into_iter()
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(false, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(ui.prints, [false], "line mode: {:#?}", ui.said);
    // Steel: `e` after a mismatch shows no record screen, so nothing to print or to copy from
    // (E-SIT-87).
    let st = steel_mismatch_e();
    assert!(st.is_empty(), "a record screen for a steel plate: {st:?}");
}

/// Seed C on steel, a mismatch, `e`: the print flags of every record screen shown.
fn steel_mismatch_e() -> Vec<bool> {
    let dir = PathBuf::from(format!("/dev/shm/mr-qr3-steel-{}", std::process::id()));
    let fake = PathBuf::from(format!("/dev/shm/mr-qr3-fake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    std::fs::create_dir_all(&dir).expect("runtime");
    std::fs::create_dir_all(&fake).expect("fake");
    crate::picotool::Runner::set_seam(Some((
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fake-picotool/picotool")
            .into_os_string(),
        vec![("FAKE_PICOTOOL_DIR".to_owned(), fake.display().to_string())],
    )));
    let flips = "HTTHTTTHTHTHTHTHHHTHHTHHHHHTHTHHHTHTHHTTHHTTHTTHTTHHTTHHHTTHHHHTTH";
    let mut answers: Vec<String> = s(&["steel", "", "3", flips, "", "", "mule song", ""]);
    answers.extend([
        ms1(0x99),
        String::new(),
        "e".into(),
        String::new(), // the new plate is cut
        ms1(0x22),
        String::new(),
    ]);
    let mut ui = t(true, &answers, &[], Some(&dir));
    {
        let mut x = r2(&mut ui, Some(&dir));
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    for said in ["again: on the SeedHammer open", "on steel is checked"] {
        assert!(ui.said.iter().any(|x| x.contains(said)), "{:#?}", ui.said);
    }
    ui.prints
}

fn two_kits() -> backups::Inventory {
    inv(vec![
        item("Alice", "Refugium card (mr1) part 1 of 1", MR1_A),
        item("Alice", "Key plate (mk1) seat 1 part 1 of 1", MK1_A),
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1_B),
        item("Bob", "Key plate (mk1) seat 2 part 1 of 1", MK1_B),
    ])
}

/// The answers after the public form question for four printed public items read back by scan.
fn readbacks(values: &[&str]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| [String::new(), (*v).to_owned()])
        .collect()
}

/// W7 (SI-7c erratum): `print` writes `public-backups.html`, one page (section) per kit in kit order,
/// each item's string once and only on its kit's page with a QR code each; the viewer line, then the
/// RAM copy is removed on Enter; the line after it; every item is then read back from its page.
#[test]
fn ms_r2_public_print_one_page_per_kit() {
    let d = ramdir("w7a");
    let mut answers = s(&["", "", "print"]);
    answers.extend(readbacks(&[MR1_A, MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    let copies;
    let left;
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
        left = files_in(&d.join("refugium-sitting"));
        copies = x
            .r2_items
            .iter()
            .map(|i| i.copies.clone())
            .collect::<Vec<_>>();
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(said.matches(PUB_Q).count(), 1, "{said}");
    let page = ui
        .held
        .iter()
        .flatten()
        .find(|(n, _)| n == "public-backups.html")
        .map(|(_, b)| b.clone())
        .unwrap_or_else(|| panic!("no public-backups.html at the viewer line: {said}"));
    let sections: Vec<&str> = page.split("<section").skip(1).collect();
    assert_eq!(sections.len(), 2, "one page per kit");
    assert!(sections[0].contains("<h1>Alice</h1>") && sections[1].contains("<h1>Bob</h1>"));
    for (v, k) in [(MR1_A, 0), (MK1_A, 0), (MR1_B, 1), (MK1_B, 1)] {
        assert_eq!(page.matches(v).count(), 1, "{v} once");
        assert!(sections[k].contains(v), "{v} on its kit's page");
    }
    assert_eq!(page.matches("<svg").count(), 4, "a QR code per item");
    assert!(said.contains(PUB_VIEWER), "{said}");
    assert!(
        left.is_empty(),
        "the RAM copy is removed on Enter: {left:?}"
    );
    assert!(
        at(&ui.said, PUB_VIEWER) < at(&ui.said, PUB_AFTER),
        "the line after the viewer: {said}"
    );
    assert!(
        said.contains("backup \"Refugium card (mr1) part 1 of 1\" for Alice is on the printed page for Alice: mr1paaa"),
        "{said}"
    );
    assert_eq!(said.matches(SKIP_PROMPT_TAIL).count(), 4, "{said}");
    assert_eq!(said.matches("is checked: it matches").count(), 4, "{said}");
    assert!(
        copies.iter().all(|c| c == &vec!["paper"]),
        "receipt form paper: {copies:?}"
    );
}

/// W7 (BW SI-7c, E-SIT-72): each item of the kit "Extra plates" is a printed section of its own,
/// after the kits, with its own "Store it with seed <L>'s plate" line; no extra plate shares a page
/// with another extra plate or with a holder kit.
#[test]
fn ms_r2_public_print_extra_plate_own_page() {
    let d = ramdir("w7x");
    let mut answers = s(&["", "", "print"]);
    answers.extend(readbacks(&[MR1_A, MK1_A, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let mut c = seed(&x, 'C', 0x22);
        c.records = vec![Record {
            seat: 1,
            fingerprint: "00000000".into(),
            path: "p".into(),
            xpub: "x".into(),
        }];
        let mut k = seed(&x, 'K', 0x23);
        k.records = vec![Record {
            seat: 2,
            fingerprint: "00000001".into(),
            path: "p".into(),
            xpub: "x".into(),
        }];
        x.made = vec![c, k];
        let _ = x.backups_r2(inv(vec![
            item("Alice", "Refugium card (mr1) part 1 of 1", MR1_A),
            item("Extra plates", "Key plate (mk1) seat 1 part 1 of 1", MK1_A),
            item("Extra plates", "Key plate (mk1) seat 2 part 1 of 1", MK1_B),
        ]));
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    let page = ui
        .held
        .iter()
        .flatten()
        .find(|(n, _)| n == "public-backups.html")
        .map(|(_, b)| b.clone())
        .unwrap_or_else(|| panic!("no public-backups.html at the viewer line: {said}"));
    let sections: Vec<&str> = page.split("<section").skip(1).collect();
    assert_eq!(
        sections.len(),
        3,
        "Alice's kit, then one section per extra plate"
    );
    assert!(sections[0].contains("<h1>Alice</h1>") && sections[0].contains(MR1_A));
    assert!(
        !sections[0].contains("mk1") && !sections[0].contains("Store it with"),
        "Alice's section holds no extra plate"
    );
    for (n, v, other, l) in [(1, MK1_A, MK1_B, 'K'), (2, MK1_B, MK1_A, 'C')] {
        assert!(
            sections[n].contains("<h1>Extra key plate</h1>"),
            "{}",
            sections[n]
        );
        assert!(
            sections[n].contains(v) && !sections[n].contains(other),
            "{}",
            sections[n]
        );
        assert!(
            sections[n].contains(&format!(
                "Store it with seed {l}'s plate, never with its own seed's."
            )),
            "{}",
            sections[n]
        );
    }
    assert_eq!(page.matches("<svg").count(), 3, "a QR code per item");
    assert_eq!(said.matches("is checked: it matches").count(), 3, "{said}");
    // r1 I2: the printed show line of an extra plate (SI-7d's repeat of SI-7c's extra-plate line).
    for (label, v, l) in [
        ("Key plate (mk1) seat 1 part 1 of 1", MK1_A, 'K'),
        ("Key plate (mk1) seat 2 part 1 of 1", MK1_B, 'C'),
    ] {
        let line = format!(
            "backup \"{label}\" is on its own printed page (Extra key plate): {v}. Store that page with seed {l}'s plate, never with its own seed's. Press Enter if it is on that page, or type hand to write it by hand instead:"
        );
        assert_eq!(said.matches(&line).count(), 1, "{said}");
    }
}

fn at(said: &[String], needle: &str) -> usize {
    said.iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` was never said: {said:#?}"))
}

/// W7: Enter is no (nothing written, the hand texts); anything else asks again.
#[test]
fn ms_r2_public_print_enter_means_no() {
    let d = ramdir("w7b");
    let mut answers = s(&["", "", "x", ""]);
    answers.extend(readbacks(&[MR1_A, MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(
        said.matches(PUB_Q).count(),
        2,
        "other input asks again: {said}"
    );
    assert!(
        ui.held
            .iter()
            .flatten()
            .all(|(n, _)| n != "public-backups.html"),
        "{said}"
    );
    assert!(!said.contains(PUB_AFTER), "{said}");
    assert_eq!(
        said.matches("type or scan the strings of").count(),
        4,
        "the hand texts: {said}"
    );
    assert!(
        said.contains("make backup \"Refugium card (mr1) part 1 of 1\" for Alice now"),
        "{said}"
    );
}

/// W7: the question is not asked without the RAM folder, in line mode (no wait holds the page), nor
/// when the public form is steel.
#[test]
fn ms_r2_public_print_not_asked_without_ram_in_line_mode_or_on_steel() {
    let mut answers = s(&["", ""]);
    answers.extend(readbacks(&[MR1_A, MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], None);
    {
        let mut x = r2(&mut ui, None);
        let _ = x.backups_r2(two_kits());
    }
    let said = ui.said.join("\n");
    assert!(!said.contains(PUB_Q), "no RAM folder: {said}");
    assert!(
        said.contains("type or scan the strings of"),
        "the hand texts: {said}"
    );
    let d = ramdir("w7e");
    let mut ui = t(false, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
    }
    let said = ui.said.join("\n");
    assert!(!said.contains(PUB_Q), "line mode: {said}");
    assert!(
        said.contains("type or scan the strings of"),
        "the hand texts: {said}"
    );
    assert!(
        ui.held
            .iter()
            .flatten()
            .all(|(n, _)| n != "public-backups.html"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&d);
    let d = ramdir("w7c");
    let mut ui = t(true, &s(&["", "steel"]), &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert!(
        said.contains("The public cards and key plates (4 items"),
        "{said}"
    );
    assert!(!said.contains(PUB_Q), "steel: {said}");
}

/// W7: a printed item that does not match gets SI-MM without `f`; `e` shows it again with the hand
/// texts (it is then written by hand).
#[test]
fn ms_r2_public_printed_mismatch_e_writes_by_hand() {
    let d = ramdir("w7d");
    let mut answers = s(&["", "", "print", "", "mr1wrong", "e", ""]);
    answers.push(MR1_A.to_owned());
    answers.extend(readbacks(&[MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    let menu = at(
        &ui.said,
        "type it again (a), make it again (e), or stop the sitting (q)?",
    );
    let hand = at(
        &ui.said,
        "make backup \"Refugium card (mr1) part 1 of 1\" for Alice now: mr1paaa",
    );
    assert!(menu < hand, "{said}");
    assert!(
        ui.said[hand..].iter().any(|l| l.contains("type or scan the strings of \"Refugium card (mr1) part 1 of 1\" from this copy (written)")),
        "{said}"
    );
    assert_eq!(said.matches("is checked: it matches").count(), 4, "{said}");
}

/// W6 (SI-7d "the scan-or-type prompt ... kept", E-SIT-65, ST-SF-09 erratum): in the TUI the r2 seed
/// read-back shows the kept seed form, whose instruction names the ms1 and CompactSeedQR scan.
#[test]
fn ms_r2_readback_seed_form_names_scan() {
    let answers = s(&["", "y"])
        .into_iter()
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(true, &answers, &[SeedChoice::Continue], None);
    {
        let mut x = r2(&mut ui, None);
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    assert!(
        ui.said.iter().any(|l| l.contains("is checked: it matches")),
        "the row reached the read-back: {:#?}",
        ui.said
    );
    assert_eq!(
        ui.forms,
        [(
            "Check seed C from its backup".to_owned(),
            "Use SEED C: SIGNING DEVICE ONLY. Scan its ms1 or CompactSeedQR if present (hex scanner, or type raw12/raw24 for binary). Or type its 24 words from the paper or steel, not from memory.".to_owned(),
            "No passphrase is asked for this plate".to_owned()
        )],
        "{:#?}",
        ui.said
    );
}

const SEED_P_NOTE: &str = "This page is a copy of SEED C: SIGNING DEVICE ONLY: anyone who reads it can restore this seed. The viewer and the printer's own memory can keep a copy: use a printer that is not shared and not on a network. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists. Show the page to no one, and do not photograph it.";
const VIEWER_ONE: &str = "in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.";
const ST_HARD_18: &str = "The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM (";

/// W9 (SI-PHOTO erratum, ST-HARD-18): a refused probe means SI-PHOTO's question is not asked and no
/// page is made; ST-HARD-18 says why with the probe's OS error, then the step ends as Enter would.
#[test]
fn ms_si_photo_withheld_when_probe_refused() {
    crate::valve::refuse_probe_for_test(libc::EPERM);
    let mut ui = t(false, &s(&["sheet"]), &[], None);
    let verified;
    {
        let mut x = r2(&mut ui, None);
        let r = x.photo_r2();
        assert!(r.is_ok());
        verified = x.creator_sheet_verified;
    }
    crate::valve::refuse_probe_for_test(0);
    let said = ui.said.join("\n");
    assert!(
        !said.contains(photo_r2::SI_PHOTO_Q),
        "SI-PHOTO was offered: {said}"
    );
    assert_eq!(
        ui.said,
        [format!(
            "{ST_HARD_18}{}). Every backup is already read back.",
            std::io::Error::from_raw_os_error(libc::EPERM)
        )],
        "{said}"
    );
    assert!(
        said.contains("Operation not permitted (os error 1)"),
        "{said}"
    );
    assert_eq!(ui.held.len(), 1, "one hold after ST-HARD-18");
    assert_eq!(ui.answers.len(), 1, "nothing was asked");
    assert!(!verified);
}

/// A mixed-case answer should not repeat the offer.
#[test]
fn ms_si_photo_mixed_case_enters_sheet_once() {
    let mut ui = t(false, &s(&["ShEeT", ""]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        let _ = x.photo_r2();
    }
    assert_eq!(ui.said.join("\n").matches(photo_r2::SI_PHOTO_Q).count(), 1);
}

#[test]
fn ms_si_photo_offered_when_probe_fits() {
    let mut ui = t(false, &s(&[""]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        let _ = x.photo_r2();
    }
    let said = ui.said.join("\n");
    assert!(said.contains(photo_r2::SI_PHOTO_Q), "{said}");
    assert!(!said.contains(ST_HARD_18), "{said}");
}

/// W9: with --best-effort-memory the offer probes nothing, so no refusal is left pending.
#[test]
fn ms_si_photo_best_effort_leaves_no_pending_refusal() {
    crate::valve::set_best_effort();
    crate::valve::refuse_probe_for_test(libc::EPERM);
    let mut ui = t(false, &s(&[""]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        let _ = x.photo_r2();
    }
    crate::valve::refuse_probe_for_test(0);
    let said = ui.said.join("\n");
    assert!(said.contains(photo_r2::SI_PHOTO_Q), "{said}");
    assert!(!crate::valve::fired(), "a refusal was left pending");
}

/// A P whose page cannot be written (a folder stands where the page goes, so the pre-print wipe fails):
/// the screen text, and SI-10's seed-page printer line after it (`None` when nothing was printed).
fn failed_seed_print(tag: &str) -> (String, Option<String>) {
    let d = ramdir(tag);
    let answers = s(&["", "y"])
        .into_iter()
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(
        true,
        &answers,
        &[SeedChoice::Print, SeedChoice::Continue],
        Some(&d),
    );
    let line;
    {
        let mut x = r2(&mut ui, Some(&d));
        std::fs::create_dir(d.join("refugium-sitting").join("seed-backup.html")).expect("plant");
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
        line = x.seed_page_printer_line();
    }
    let _ = std::fs::remove_dir_all(&d);
    (ui.said.join("\n"), line)
}

/// W5 review s1 I1: after "Printing unavailable" no page was made, so the record screen keeps the
/// `make backup ... now` line and never says the backup is on the printed page.
#[test]
fn ms_r2_seed_print_unavailable_keeps_hand_copy_line() {
    let (said, _) = failed_seed_print("w5u");
    assert!(said.contains("[Printing unavailable]"), "{said}");
    assert!(
        !said.contains("the plates file could not be wiped"),
        "the seed page is named as the plates file:\n{said}"
    );
    assert!(
        !said.contains("backup \"SEED C: SIGNING DEVICE ONLY\" is on the printed page"),
        "no page was made, yet the record screen says it is on the printed page:\n{said}"
    );
    assert!(
        said.contains("make backup \"SEED C: SIGNING DEVICE ONLY\" now"),
        "{said}"
    );
}

/// W5 review s2 M2 (a guard: `seed_page_printed |= made` already holds at f830fdec4): a failed print
/// leaves no SI-10 printer line.
#[test]
fn ms_r2_failed_print_leaves_no_si10_printer_line() {
    let (said, line) = failed_seed_print("w5v");
    assert!(said.contains("[Printing unavailable]"), "{said}");
    assert_eq!(line, None, "{line:?}");
}

const SKIP_PROMPT_TAIL: &str = "on its printed page, or type its strings, then press Enter; or type skip to leave it unchecked:";
const SKIPPED_LINE: &str = "is not checked: its printed page was not read back";

/// W7 skip (Brian 2026-12-12 "They may skip it we must offer to verify it"; BW SI-7d, 4.4, E-32):
/// the printed read-back prompt offers skip; `skip` leaves that item with no paper copy and goes
/// on (no SI-MM); the item still counts for restorable (its kit holds the printed card/plate).
#[test]
fn ms_r2_public_printed_skip_leaves_item_unread() {
    let d = ramdir("w7s");
    let answers = s(&[
        "", "", "print", "", "skip", "", MK1_A, "", "skip", "", MK1_B,
    ]);
    let mut ui = t(true, &answers, &[], Some(&d));
    let copies;
    let cards;
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
        copies = x
            .r2_items
            .iter()
            .map(|i| i.copies.clone())
            .collect::<Vec<_>>();
        let (_, items, _) = two_kits();
        let kits = recovery_r2::kit_facts(
            &items,
            &|k| x.r2_items.get(k).map(|i| i.copies.as_slice()),
            &std::collections::BTreeMap::new(),
        );
        cards = kits
            .iter()
            .map(|k| (k.title.clone(), k.card))
            .collect::<Vec<_>>();
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert!(
        said.contains(&format!(
            "scan the QR code of \"Refugium card (mr1) part 1 of 1\" {SKIP_PROMPT_TAIL}"
        )),
        "{said}"
    );
    assert_eq!(said.matches(SKIP_PROMPT_TAIL).count(), 4, "{said}");
    assert_eq!(
        said.matches(&format!("Refugium card (mr1) part 1 of 1 {SKIPPED_LINE}"))
            .count(),
        2,
        "{said}"
    );
    assert_eq!(said.matches("is checked: it matches").count(), 2, "{said}");
    assert!(!said.contains("stop the sitting (q)?"), "no SI-MM: {said}");
    let paper: Vec<&'static str> = vec!["paper"];
    assert_eq!(
        copies,
        vec![vec![], paper.clone(), vec![], paper],
        "a skipped item has no read-back copy"
    );
    assert_eq!(
        cards,
        vec![("Alice".to_owned(), true), ("Bob".to_owned(), true)],
        "a skipped printed card still counts for restorable"
    );
}

/// W7 skip, BW 4.1 `receipt_states`, E-32 (architect-skip-capability-1212): an approval without
/// "printed-not-read-back" in `receipt_states` (a Refugium Wallet from before D28, which refuses
/// the state with RF-G4) gets no skip: every printed prompt is the one without skip, `skip` is a
/// mismatch (SI-MM), and SI-7a has no skip clause.
#[test]
fn ms_r2_public_no_skip_without_receipt_states() {
    let d = ramdir("w7o");
    let mut answers = s(&["", "", "print", "", "skip", "a", MR1_A]);
    answers.extend(readbacks(&[MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    let copies;
    {
        let mut x = r2_with(
            &mut ui,
            Some(&d),
            serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet"}),
        );
        let _ = x.backups_r2(two_kits());
        copies = x
            .r2_items
            .iter()
            .map(|i| i.copies.clone())
            .collect::<Vec<_>>();
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(said.matches(SKIP_PROMPT_TAIL).count(), 0, "{said}");
    assert_eq!(
        said.matches("on its printed page, or type its strings, then press Enter:")
            .count(),
        5,
        "item 1 twice (skip was a mismatch), items 2-4 once: {said}"
    );
    assert_eq!(said.matches(SKIPPED_LINE).count(), 0, "{said}");
    assert_eq!(
        said.matches("type it again (a), make it again (e), or stop the sitting (q)?")
            .count(),
        1,
        "{said}"
    );
    assert_eq!(said.matches("is checked: it matches").count(), 4, "{said}");
    assert!(copies.iter().all(|c| c == &vec!["paper"]), "{copies:?}");
    assert!(
        said.contains("Refugium Wallet receives the wallet only when every backup has been read back. A photo can be an extra copy, never the only one."),
        "SI-7a without the skip clause: {said}"
    );
}

/// SI-7a names the skip only where a page can be printed: on the full screen with a RAM folder.
#[test]
fn ms_r2_si7a_names_the_skip_only_where_it_can_happen() {
    const SKIP: &str =
        "has been read back; only a printed public item's read-back can be skipped. A photo";
    for (tui, ram) in [(true, true), (true, false), (false, true), (false, false)] {
        let d = ramdir(&format!("w7c{}{}", u8::from(tui), u8::from(ram)));
        let mut ui = t(tui, &[], &[], Some(&d));
        {
            let mut x = r2(&mut ui, Some(&d));
            if !ram {
                x.ram = None;
            }
            let _ = x.backups_r2(two_kits());
        }
        let _ = std::fs::remove_dir_all(&d);
        let said = ui.said.join("\n");
        assert!(
            said.contains("Make each one now, on paper or steel"),
            "{said}"
        );
        assert_eq!(said.contains(SKIP), tui && ram, "{tui} {ram}: {said}");
    }
}

/// W7 skip, the cases with no skip: after a mismatch (the prompt drops skip, and `skip` is then a
/// mismatch), and for an item written by hand because its page did not print (`hand`).
#[test]
fn ms_r2_public_skip_not_after_mismatch_or_by_hand() {
    let d = ramdir("w7n");
    let mut answers = s(&[
        "", "", "print", "", "mr1wrong", "a", "skip", "a", MR1_A, "hand", "", "skip", "a",
    ]);
    answers.push(MK1_A.to_owned());
    answers.extend(readbacks(&[MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    let copies;
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
        copies = x
            .r2_items
            .iter()
            .map(|i| i.copies.clone())
            .collect::<Vec<_>>();
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(
        said.matches(SKIP_PROMPT_TAIL).count(),
        3,
        "items 1 (first try), 3, 4: {said}"
    );
    assert_eq!(said.matches(SKIPPED_LINE).count(), 0, "{said}");
    assert_eq!(
        said.matches("scan the QR code of \"Refugium card (mr1) part 1 of 1\" on its printed page, or type its strings, then press Enter:")
            .count(),
        2,
        "after a mismatch: the prompt without skip: {said}"
    );
    assert!(
        said.contains("make backup \"Key plate (mk1) seat 1 part 1 of 1\" for Alice now: mk1cccc"),
        "hand: the hand texts: {said}"
    );
    assert_eq!(
        said.matches("type it again (a), make it again (e), or stop the sitting (q)?")
            .count(),
        3,
        "{said}"
    );
    assert_eq!(said.matches("is checked: it matches").count(), 4, "{said}");
    assert!(copies.iter().all(|c| c == &vec!["paper"]), "{copies:?}");
}

/// W7 skip (BW 4.4, SI-PHOTO, SI-10): the skipped item's receipt state is "printed-not-read-back"
/// with no copy; SI-PHOTO's and SI-10's "every backup" sentences name the exception.
#[test]
fn ms_r2_public_skip_receipt_state_and_end_texts() {
    let d = ramdir("w7r");
    let mut answers = s(&["", "", "print", "", "skip"]);
    answers.extend(readbacks(&[MK1_A, MR1_B, MK1_B]));
    answers.push(String::new());
    let mut ui = t(true, &answers, &[], Some(&d));
    let (states, copies, end) = {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
        let _ = x.photo_r2();
        let facts = x.r2_item_facts(&two_kits(), false);
        let receipt = crate::receipt::receipt(&crate::receipt::Facts {
            core_sha256: String::new(),
            inventory_sha256: String::new(),
            network: "signet".into(),
            skip: false,
            made_by: String::new(),
            seeds: Vec::new(),
            items: facts,
            sheet: false,
            bags: Vec::new(),
            seedhammer_cleared: true,
            recovery: Vec::new(),
        })
        .expect("receipt");
        let items = receipt["items"].as_array().expect("items").clone();
        (
            items
                .iter()
                .map(|i| i["state"].as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>(),
            items
                .iter()
                .map(|i| i["copies"].clone())
                .collect::<Vec<_>>(),
            (x.si10_backups_line(false), x.si10_backups_line(true)),
        )
    };
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert_eq!(
        states,
        ["printed-not-read-back", "verified", "verified", "verified"]
    );
    assert_eq!(copies[0], serde_json::json!([]));
    assert_eq!(copies[1], serde_json::json!([{"form": "paper"}]));
    assert!(
        said.contains("Every backup has been read back, except the printed public items whose read-back you skipped. Also make the recovery sheet,"),
        "{said}"
    );
    assert_eq!(
        end.0,
        "Every backup was read back except these printed public items, whose read-back you skipped: Alice · Refugium card (mr1) part 1 of 1. Before you hand over a kit, check by eye that each of them is on its kit's printed page. In Refugium Wallet, open the wallet. At your leisure, load each signing device and register it; Refugium Wallet says which backup each device is loaded from. Each kit's notes are printed from Refugium Wallet (Print kit notes): add them to the kits (beside a sealed bag, never inside it) before handing them over."
    );
    assert!(
        end.1
            .starts_with("Backups were skipped on this test network."),
        "{}",
        end.1
    );
}

/// Skipping a printed copy names the exception when the recovery sheet is withheld.
#[test]
fn ms_r2_public_skip_withheld_sheet_names_exception() {
    let d = ramdir("w9skip");
    let mut answers = s(&["", "", "print", "", "skip"]);
    answers.extend(readbacks(&[MK1_A, MR1_B, MK1_B]));
    answers.push(String::new());
    let mut ui = t(true, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        let _ = x.backups_r2(two_kits());
        crate::valve::refuse_probe_for_test(libc::EAGAIN);
        let _ = x.photo_r2();
        crate::valve::refuse_probe_for_test(0);
    }
    let _ = std::fs::remove_dir_all(&d);
    let said = ui.said.join("\n");
    assert!(said.contains("Every backup is already read back, except the printed public items whose read-back you skipped."), "{said}");
}

const PP_FILE: &str = "The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted.";
const PP_RUN: &str = "After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists.";
const PP_HELD_SHEET_OFF: &str = "the print system (CUPS) keeps the printed sheet as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists";
const PP_HELD_SHEET_ON: &str = "this computer's disk (swap) can still hold every seed, and the print system (CUPS) keeps the printed sheet as a file on this disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists";
const PP_HELD_PAGE_OFF: &str = "the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists";
const PP_HELD_PAGE_ON: &str = "this computer's disk (swap) can still hold those seeds, and the print system (CUPS) keeps each printed page as a file on this disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists";

fn pp_swaps(d: &Path) -> (&'static Path, &'static Path) {
    let off: &'static Path = Box::leak(d.join("swaps-off").into_boxed_path());
    let on: &'static Path = Box::leak(d.join("swaps-on").into_boxed_path());
    std::fs::write(off, "Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n").expect("swaps");
    std::fs::write(
        on,
        "Filename\t\t\t\tType\t\tSize\tUsed\tPriority\n/dev/x\tpartition\t1\t0\t-2\n",
    )
    .expect("swaps");
    (off, on)
}

#[test]
fn ms_print_purge_seed_page_note() {
    let d = ramdir("pp1");
    let answers = s(&["", "y"])
        .into_iter()
        .chain([ms1(0x22), String::new()])
        .collect::<Vec<_>>();
    let mut ui = t(
        true,
        &answers,
        &[SeedChoice::Print, SeedChoice::Continue],
        Some(&d),
    );
    {
        let mut x = r2(&mut ui, Some(&d));
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    let _ = std::fs::remove_dir_all(&d);
    let note = format!(
        "This page is a copy of SEED C: SIGNING DEVICE ONLY: anyone who reads it can restore this seed. The viewer and the printer's own memory can keep a copy: use a printer that is not shared and not on a network. {PP_FILE} {PP_RUN} Show the page to no one, and do not photograph it."
    );
    let said = ui.said.join("\n");
    assert!(said.contains(&note), "{said}");
}

#[test]
fn ms_print_purge_series_sheet_line() {
    let d = ramdir("pp2");
    let mut ui = t(false, &s(&["print", "", "single"]), &[], Some(&d));
    let path;
    {
        let mut x = r2(&mut ui, Some(&d));
        x.made = vec![seed(&x, 'C', 0x22)];
        x.plates = vec![PlateRec {
            title: "SEED C: SIGNING DEVICE ONLY".into(),
            plate: Plate::Key('C'),
            key: 0,
            state: State::Pending,
            show_only: false,
            shown: false,
            steel: Steel::Owed,
        }];
        path = x.ram.as_ref().expect("ram").file_path("seed-backups.html");
        let _ = x.read_seed_series(&[0]);
    }
    let _ = std::fs::remove_dir_all(&d);
    let line = format!(
        "Private print sheet: {}. Open locally and print before leaving this check. The sitting removes its file when you leave. The pages can contain every seed. {PP_FILE} {PP_RUN}",
        path.display()
    );
    let said = ui.said.join("\n");
    assert!(said.contains(&line), "{said}");
}

#[test]
fn ms_print_purge_wait_text() {
    let d = ramdir("pp3");
    let (off, on) = pp_swaps(&d);
    let mut ui = t(true, &[], &[], None);
    {
        let mut x = r2(&mut ui, None);
        x.seed_sheet_written = true;
        for (swaps, held) in [(off, PP_HELD_SHEET_OFF), (on, PP_HELD_SHEET_ON)] {
            x.inp.swaps = swaps;
            assert_eq!(
                x.memory_disclosure(),
                format!(
                    "Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the seed sheet you printed was a file in this program's memory, removed when you left the series, but {held} before you leave this computer."
                )
            );
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ms_print_purge_si10_line() {
    let d = ramdir("pp4");
    let (off, on) = pp_swaps(&d);
    let mut ui = t(true, &[], &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        x.seed_page_printed = true;
        for (swaps, held) in [(off, PP_HELD_PAGE_OFF), (on, PP_HELD_PAGE_ON)] {
            x.inp.swaps = swaps;
            assert_eq!(
                x.seed_page_printer_line().as_deref(),
                Some(format!("Each seed backup page you printed was removed from this program's memory, but {held} before you leave this computer.").as_str())
            );
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// FIX_mr_print_purge T7: SI-10's printer line also shows after SI-PHOTO printed the recovery
/// sheet (`seed_sheet_written`), alone or with a seed page, and names a recovery sheet left in RAM.
#[test]
fn ms_print_purge_si10_sheet_line() {
    let d = ramdir("pp6");
    let (off, on) = pp_swaps(&d);
    let mut ui = t(true, &[], &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        x.seed_sheet_written = true;
        for (page, what) in [
            (false, "The recovery sheet you printed was"),
            (
                true,
                "Each seed backup page and the recovery sheet you printed were",
            ),
        ] {
            x.seed_page_printed = page;
            for (swaps, held) in [(off, PP_HELD_PAGE_OFF), (on, PP_HELD_PAGE_ON)] {
                x.inp.swaps = swaps;
                assert_eq!(
                    x.seed_page_printer_line().as_deref(),
                    Some(format!("{what} removed from this program's memory, but {held} before you leave this computer.").as_str())
                );
            }
        }
        x.seed_page_printed = false;
        x.inp.swaps = off;
        let stuck = d.join("refugium-sitting").join("creator-recovery.html");
        std::fs::write(&stuck, b"x").expect("a left sheet");
        let left = x.seed_page_printer_line().expect("the left-sheet form");
        assert!(
            left.starts_with(
                "The recovery sheet you printed is still a file in this program's memory, "
            ) && left.contains(
                "creator-recovery.html, which this program could not remove: delete it now; "
            ) && left.ends_with(&format!(
                "{PP_HELD_PAGE_OFF} before you leave this computer."
            )),
            "{left}"
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ms_r2_plate_titles_and_public_readback() {
    let mut ui = t(true, &[], &[], None);
    {
        let mut x = r2(&mut ui, None);
        x.made = vec![seed(&x, 'C', 0x22)];
        for plate in [Plate::Root(1), Plate::Hot] {
            x.plates = vec![PlateRec {
                title: "Paper C".into(),
                plate,
                key: 0,
                state: State::Pending,
                show_only: false,
                shown: false,
                steel: Steel::Owed,
            }];
            x.plate_seed_form(0, false);
            x.plate_seed_form(0, true);
        }
    }
    assert_eq!(ui.forms.len(), 4);
    for ((title, prompt, _), (want, medium)) in ui.forms.iter().zip([
        ("Check root 1 from its backup", "Paper C"),
        ("Check root 1 from its steel plate", "ROOT 1: OFFLINE PC"),
        ("Check the phone wallet seed", "Paper C"),
        ("Check the phone wallet seed", "HOT SEED C"),
    ]) {
        assert_eq!(title, want);
        assert!(prompt.starts_with(&format!("Use {medium}.")), "{prompt}");
    }
    let mut ui = t(true, &s(&["", "", "", MR1_B, "a", MR1_A]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        let _ = x.backups_r2(inv(vec![item(
            "Bob",
            "Refugium card (mr1) part 1 of 1",
            MR1_A,
        )]));
    }
    assert!(ui.forms.is_empty());
    assert!(ui.said.iter().any(|line| line.contains("this is not")));
    assert!(
        ui.said
            .iter()
            .any(|line| line.contains("is checked: it matches"))
    );
}

#[test]
fn ms_r2_si10_names_the_unread_public_item() {
    let mut ui = t(true, &s(&[""]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        x.r2_items.push(super::backups_r2::R2Item {
            kit: "Alice".into(),
            label: "Refugium card (mr1) part 1 of 1".into(),
            value: MR1_A.into(),
            kind: "mr1",
            copies: vec![],
            plate: None,
            unread: true,
        });
        assert!(x.si10(false).is_ok());
    }
    assert!(ui.said.iter().any(|l| {
        l.contains("whose read-back you skipped: Alice · Refugium card (mr1) part 1 of 1.")
    }));
}

#[test]
fn ms_r2_receipt_error_stops_before_delivery() {
    let mut ui = t(true, &s(&[""]), &[], None);
    {
        let mut x = r2(&mut ui, None);
        x.finalized = None;
        assert!(x.end_r2(&inv(vec![]), false).is_err());
        assert_eq!(x.ended, Some(mr_cli::exit_codes::INVALID));
        assert!(matches!(x.report, Some(Report::R2Stop(wipe::Stage::B, _))));
    }
    assert!(ui.said.iter().any(|l| l.contains(
        "The sitting receipt cannot be made: Missing finalized wallet. Nothing is delivered."
    )));
}

#[test]
fn public_print_failure_uses_hand_copy_prompts() {
    let parent = tempfile::tempdir_in("/dev/shm").unwrap();
    let d = parent.path().to_path_buf();
    let mut answers = s(&["", "", "print"]);
    answers.extend(readbacks(&[MR1_A, MK1_A, MR1_B, MK1_B]));
    let mut ui = t(true, &answers, &[], Some(&d));
    {
        let mut x = r2(&mut ui, Some(&d));
        std::fs::create_dir(d.join("refugium-sitting").join("public-backups.html")).unwrap();
        let _ = x.backups_r2(two_kits());
    }
    let said = ui.said.join("\n");
    assert!(said.contains("[Printing unavailable]"));
    assert!(!said.contains(PUB_AFTER));
    assert_eq!(said.matches("type or scan the strings of").count(), 4);
}

#[test]
fn legacy_plate_check_requests_the_seed_form() {
    let mut ui = t(true, &s(&["y"]), &[SeedChoice::Continue], None);
    {
        let mut x = Session::new(inputs(plan_c(), None), &mut ui);
        x.made = vec![seed(&x, 'C', 0x22)];
        x.plates = vec![PlateRec {
            title: "Seed C".into(),
            plate: Plate::Key('C'),
            key: 0,
            state: State::Pending,
            show_only: false,
            shown: false,
            steel: Steel::Owed,
        }];
        assert!(x.plate_checked(0).is_err());
    }
    assert!(
        ui.forms
            .iter()
            .any(|f| f.0 == "Check seed C from its backup")
    );
}

#[test]
fn readback_reports_the_first_different_word() {
    let mut answers = s(&["", "y"]);
    answers.extend([words(0x33), String::new()]);
    let mut ui = t(true, &answers, &[SeedChoice::Continue], None);
    {
        let mut x = r2(&mut ui, None);
        x.made = vec![seed(&x, 'C', 0x22)];
        let _ = x.backups_r2(inv(vec![item("Bob", "Seed C", "seed C")]));
    }
    assert!(
        ui.said
            .iter()
            .any(|l| l.contains("word 1 is not this seed's word 1 (the first that differs)"))
    );
}

#[test]
fn skipped_paper_is_distinct_from_checked_steel() {
    for planned in [false, true] {
        let parent = tempfile::tempdir_in("/dev/shm").unwrap();
        let mut answers = s(&["", "both", "print", "", "skip"]);
        let mut inventory = inv(vec![item(
            "Alice",
            "Refugium card (mr1) part 1 of 1",
            MR1_A,
        )]);
        if planned {
            inventory
                .2
                .push(format!("digest 1111\ncard 1 mr1\nrecord {MR1_A}\nend\n"));
            answers.extend(s(&["", "", MR1_A, "y"]));
        }
        let mut ui = t(true, &answers, &[], Some(parent.path()));
        let mut x = r2(&mut ui, Some(parent.path()));
        x.kit_program = Some(PathBuf::from("/bin/true"));
        assert!(x.backups_r2(inventory).is_ok());
        assert!(x.r2_items[0].unread);
        let copies: &[&str] = if planned { &["steel"] } else { &[] };
        assert_eq!(x.r2_items[0].copies, copies);
    }
}

/// E-SIT-90: a RAM folder that could not be removed gives exit 32, also after a delivery, and at
/// the last screen when the wipe before the delivery failed. In the full screen, which prints its
/// last texts when it is left, SI-10 then says the warning too.
#[test]
fn ms_failed_wipe_ends_with_32() {
    for (before, tui) in [(false, false), (true, false), (false, true), (true, true)] {
        let d = PathBuf::from(format!("/dev/shm/mr-qr3-wipe32-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("runtime");
        let mut ui = t(tui, &[String::new()], &[], None);
        let mut x = r2(&mut ui, Some(&d));
        // The wipe removes files only, so the folder stays.
        std::fs::create_dir(d.join(Ram::NAME).join("planted")).expect("planted");
        if before {
            x.wipe_before_delivery();
            assert!(x.ram.is_none());
        }
        assert!(x.si10(false).is_err());
        assert_eq!(x.ended, Some(32), "{before}");
        // The end of the run keeps the code, and says the warning once.
        assert_eq!(x.wipe_ram(32), 32);
        drop(x);
        let _ = std::fs::remove_dir_all(&d);
        let at = |what: &str| -> Vec<usize> {
            (0..ui.said.len())
                .filter(|&n| ui.said[n].contains(what))
                .collect()
        };
        let warned = at("could not be wiped");
        assert_eq!(
            warned.len(),
            1 + usize::from(before && tui),
            "{:?}",
            ui.said
        );
        if before && tui {
            let screen = at("Result check for the desktop:");
            assert!(
                warned[0] < screen[0] && screen[0] < warned[1],
                "{:?}",
                ui.said
            );
        }
    }
}
