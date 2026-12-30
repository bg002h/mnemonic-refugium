//! W1T S33 rows (plan section 3): practice mode, §T12. Written RED at S33,
//! when the library was empty; S34 and S35 built the practice code and the
//! case library (`practice/`), and the rows pass.
use super::{Driver, screen};
use crate::practice::{self, Case, values};
use std::collections::BTreeSet;
use std::path::Path;

const CASES: [&str; 7] = [
    "full-1",
    "full-2",
    "full-3",
    "full-4",
    "brought-phone-1",
    "brought-phone-2",
    "one-seed",
];

fn lib_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("practice")
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// The screen's 24 rows of the driver's current frame.
fn rows24(d: &Driver) -> Vec<String> {
    screen(&d.frame(), 80, 24)
}

/// The practice footer's text: the rows between the panes' bottom edge and the
/// key line, joined by one space, and its row count.
fn footer(d: &Driver) -> (String, usize) {
    let r = rows24(d);
    let rule = r[..23]
        .iter()
        .rposition(|l| super::is_bottom_edge(l) || l.starts_with(['─', '-']))
        .expect("the panes' bottom edge");
    let rows: Vec<&str> = r[rule + 1..23].iter().map(|l| l.trim_end()).collect();
    (rows.join(" ").trim().to_owned(), rows.len())
}

#[test]
fn ms_w1t_practice_mainnet_refused() {
    let plan = b"refugium-plan 1\nnetwork main\nplan-id 70000007\n";
    let r = practice::check_network("one-seed", plan);
    let Err(crate::sit::Refusal(text, code)) = r else {
        panic!("a main-network case was accepted")
    };
    assert_eq!(
        text,
        "mr-sitting: practice case one-seed is on main: practice runs on signet only"
    );
    assert_eq!(code, 2);
}

#[test]
fn ms_w1t_practice_values() {
    for (label, want) in [
        (
            "root 1",
            "d3562aadd5ea0c8789669aff0656b639646c1187f9611d2a3ab7fa6cc6c60aac",
        ),
        (
            "key C",
            "da544fc2d842ffc85148449af09fb747d71296abd07746e0f4bd83c39f4cf4ea",
        ),
        (
            "brought dave",
            "ec886cfc1958ad9453bbf8b34ade6d807bdb0bb611dc0c6e5f6685d58e757bd5",
        ),
        (
            "brought erin",
            "1c6861df70df46f71c09b9c88810f66b9c55cd4f518e46bf89a007d0830ef399",
        ),
    ] {
        assert_eq!(hex(&values::bits(label)), want, "{label}");
    }
    let coins = values::coins("key C", 252);
    assert_eq!(coins.len(), 252);
    assert!(coins.starts_with("HHTHHTHT"), "{}", coins.as_str());
    let dice = values::dice_hand("root 1", 237);
    assert_eq!(dice.len(), 119);
    assert!(dice.starts_with("4214"), "{}", dice.as_str());
}

#[test]
fn ms_w1t_practice_library_current() {
    let built = practice::build_library();
    assert!(built.iter().any(|(p, _)| p == "cases.txt"));
    assert_eq!(
        built.len(),
        1 + 4 * CASES.len(),
        "four files a case, cases.txt"
    );
    if std::env::var_os("MR_PRACTICE_WRITE").is_some() {
        for (p, b) in &built {
            let f = lib_dir().join(p);
            std::fs::create_dir_all(f.parent().expect("a parent")).expect("make the folder");
            std::fs::write(f, b).expect("write the file");
        }
        return;
    }
    for (p, b) in &built {
        let have = std::fs::read(lib_dir().join(p)).unwrap_or_default();
        assert!(have == *b, "{p}: the committed file differs from the build");
    }
}

/// The 51 tags §T12.7's coverage rule requires.
fn required() -> BTreeSet<String> {
    let mut t = BTreeSet::new();
    let ks = [
        "root",
        "drawn",
        "brought24",
        "brought12",
        "grown-creator",
        "grown-emergency",
    ];
    for k in ks {
        for v in ["yes", "no"] {
            t.insert(format!("pp:{k}:{v}"));
        }
        t.insert(format!("mismatch:{k}"));
    }
    for r in ["root", "drawn"] {
        for d in 1..=4 {
            t.insert(format!("method:{r}:{d}"));
        }
    }
    t.insert("check-wrong:root".into());
    t.insert("check-wrong:key".into());
    for p in ["grown-creator", "grown-emergency"] {
        for r in ["yes", "no"] {
            for g in ["yes", "no"] {
                t.insert(format!("pair:root+{p}:{r}/{g}"));
            }
        }
    }
    for r in ["yes", "no"] {
        t.insert(format!("pair:root+grown-other:{r}"));
    }
    for h in ["none", "letter", "brought"] {
        t.insert(format!("hot:{h}"));
    }
    for v in ["yes", "no"] {
        t.insert(format!("hot-plate:{v}"));
        t.insert(format!("new-plate:{v}"));
    }
    for k in ["drawn", "grown-creator", "brought24"] {
        for v in ["yes", "no"] {
            t.insert(format!("pair:hot-parent:{k}:{v}"));
        }
    }
    t
}

fn missing(cases: &[Case]) -> Vec<String> {
    let have: BTreeSet<String> = cases.iter().flat_map(practice::tags).collect();
    required().difference(&have).cloned().collect()
}

#[test]
fn ms_w1t_practice_coverage_complete() {
    assert_eq!(required().len(), 51);
    let mut cases = practice::committed_cases();
    assert_eq!(missing(&cases), Vec::<String>::new());
    cases.retain(|c| c.name != "full-2");
    assert!(
        missing(&cases).contains(&"mismatch:grown-emergency".to_owned()),
        "a copy without full-2 must miss mismatch:grown-emergency"
    );
}

/// Enters until the body shows `needle`.
fn to(d: &mut Driver, needle: &str) {
    d.enter_until(needle, 80);
}

#[test]
fn ms_w1t_practice_banners_fit_80() {
    // Row 1 is cut at W = 80 (§T3.3 item 1): every case's ST-PR-01 and ST-PR-02 fit it whole.
    for c in CASES {
        let case = practice::case(c).expect("a library case");
        let run = practice::Run {
            file: case.file().expect("the case file"),
            case,
            dir_shown: String::new(),
            plan_id: String::new(),
            approval: Vec::new(),
        };
        for changed in [false, true] {
            let b = run.banner(changed);
            assert!(b.chars().count() <= 80, "{c}: {b}");
        }
    }
}

#[test]
fn ms_w1t_practice_changed_banner() {
    let st_pr_01 = "PRACTICE on signet, case one-seed: not a real wallet; values are public";
    let st_pr_02 = "PRACTICE on signet, case one-seed, changed: differs from the stored files";
    // Row 1 is cut at W = 80 (§T3.3 item 1): both banners fit it whole, for every case.
    for c in CASES {
        let case = practice::case(c).expect("a library case");
        let run = practice::Run {
            file: case.file().expect("the case file"),
            case,
            dir_shown: String::new(),
            plan_id: String::new(),
            approval: Vec::new(),
        };
        for b in [run.banner(false), run.banner(true)] {
            assert!(b.chars().count() <= 80, "{c}: {b}");
        }
    }
    let banner = |d: &Driver| rows24(d)[1].trim_end().to_owned();
    let mut d = Driver::practice("one-seed");
    assert_eq!(banner(&d), st_pr_01);
    to(&mut d, "passphrase. Only");
    assert_eq!(banner(&d), st_pr_01);
    // The banner changes when the answer is taken (§T12.4).
    d.keys(b"x");
    assert_eq!(banner(&d), st_pr_01);
    d.keys(b"\r");
    assert_eq!(banner(&d), st_pr_02);
    // The same passphrase again; the finalize step then finds no stored wallet for this hand-back
    // (route 2 has no wallet check of its own to go on to): the practice text, exit 2.
    to(&mut d, "the same passphrase again");
    d.keys(b"x\r");
    let mut last = String::new();
    for _ in 0..400 {
        let f = rows24(&d).join("\n");
        if f == last || d.finals().1.is_some() {
            break;
        }
        last = f;
        d.keys(b"\r");
    }
    let (finals, code) = d.finals();
    assert_eq!(code, Some(2), "{finals:?}");
    assert!(
        finals
            .join(" ")
            .contains("practice: this run changed, so no stored wallet fits its hand-back"),
        "{finals:?}"
    );
    assert!(
        !d.hand_back().exists(),
        "a changed run delivers no hand-back"
    );
}

#[test]
fn ms_w1t_practice_e2e_tui() {
    // K14: practice runs both rows (K7.8); the emulator's folder and first port are K13's seam.
    crate::emulator::set_seam(Some((
        super::pline::emu_folder("e2e-tui"),
        super::pline::free_port(),
    )));
    let mut d = Driver::practice("full-1");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    let mut last = String::new();
    let mut steel_row = false;
    for _ in 0..400 {
        let r = rows24(&d);
        steel_row |= r.join(" ").contains("SeedHammer emulator");
        assert!(
            r[1].contains("PRACTICE on signet, case full-1:"),
            "{}",
            r[1]
        );
        let f = r.join("\n");
        if f == last || d.finals().1.is_some() {
            break;
        }
        last = f;
        let k = super::pline::tui_keys(&d, &ram);
        d.keys(&k);
    }
    assert_eq!(d.finals().1, Some(0));
    assert!(
        steel_row,
        "practice ran the Steel row: the emulator step was shown"
    );
    assert!(
        d.fake_log().is_empty(),
        "no picotool call: {:?}",
        d.fake_log()
    );
    assert!(!ram.exists(), "the RAM folder is wiped");
    let want = std::fs::read_to_string(lib_dir().join("full-1/hand-back.txt")).expect("library");
    let have = std::fs::read_to_string(d.hand_back()).expect("the hand-back");
    let strip = |s: &str| {
        s.lines()
            .filter(|l| !l.starts_with("made-by ") && !l.starts_with("networked "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip(&have), strip(&want));
    crate::emulator::set_seam(None);
}

#[test]
fn ms_w1t_practice_footer_texts() {
    // K14: ST-PF-11 is K11's text, and every `Steel plates` screen's footer is ST-PF-28.
    crate::emulator::set_seam(Some((
        super::pline::emu_folder("footers"),
        super::pline::free_port(),
    )));
    let mut d = Driver::practice("full-1");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut steel: Vec<String> = Vec::new();
    let mut last = String::new();
    for _ in 0..400 {
        let (text, n) = footer(&d);
        assert!(n <= 5, "a footer of {n} rows: {text}");
        assert!(text.contains(" Case"), "{text}");
        let body = d.rows().join(" ");
        if [
            "steel plate ",
            "payload 1 of",
            "erase the practice payload",
            "steel plates: ",
        ]
        .iter()
        .any(|k| body.contains(k))
            // A match's lines stand under the footer of the passphrase asked before them.
            && !body.contains("is checked: it matches")
        {
            steel.push(text.clone());
        }
        seen.insert(text);
        let f = rows24(&d).join("\n");
        if f == last || d.finals().1.is_some() {
            break;
        }
        last = f;
        let k = super::pline::tui_keys(&d, &ram);
        d.keys(&k);
    }
    let all = seen.iter().cloned().collect::<Vec<_>>().join("\n");
    assert!(
        all.contains("Case: root 1, passphrase typed differently: refused"),
        "{all}"
    );
    assert!(
        all.contains("Case: root 1, plate check, wrong passphrase: refused"),
        "{all}"
    );
    assert!(all.contains("Case: full-1:") || all.contains("Practice: every answer is filled in"));
    assert!(!all.contains("<case tags>"), "{all}");
    let pf11 = "Shown: practice words, which are published: engrave or keep none of them; this practice's steel plates step cuts them only in the SeedHammer emulator. A real holder writes or engraves them now, seen by no one. Case: ";
    assert!(seen.iter().any(|t| t.starts_with(pf11)), "ST-PF-11: {all}");
    assert!(
        !all.contains("engrave or keep none of them. A real holder"),
        "today's ST-PF-11 is gone: {all}"
    );
    let pf28 = "Practice: the steel plates step writes a file for the SeedHammer emulator and never a SeedHammer; nothing is filled in. A real holder writes the SeedHammer in BOOTSEL, cuts each plate on steel and types it here from the steel. Case: steel plates";
    assert!(!steel.is_empty(), "the walk reached the Steel plates row");
    for t in &steel {
        assert_eq!(t, pf28, "every Steel plates screen shows ST-PF-28");
    }
    crate::emulator::set_seam(None);
}

/// The words of ST-PW-06 for the practice plates password (§T12.3).
const PW6: &str = "huge eye agree please holiday cotton";

#[test]
fn ms_w1t_practice_plates_password() {
    crate::emulator::set_seam(Some((
        super::pline::emu_folder("pw"),
        super::pline::free_port(),
    )));
    let mut d = Driver::practice("one-seed");
    to(&mut d, "plates password. The SeedHammer cuts");
    d.keys(b"\r"); // count, pre-filled empty
    to(&mut d, "0");
    d.keys(b"\r"); // source, pre-filled empty
    let body = d.rows().join(" ");
    assert!(
        body.contains("huge") || d.rows_text().contains("plates password"),
        "{body}"
    );
    to(&mut d, "plates password, ");
    let words = d.rows().join(" ");
    for w in PW6.split(' ') {
        assert!(words.contains(w), "{w}: {words}");
    }
    d.keys(b"\r");
    assert!(d.rows().join(" ").contains("huge holiday") || d.rows_text().contains("huge holiday"));
    // K14: the case's emulator file opens with PW6 by `blob::open` once the Steel row has written it.
    to(&mut d, "practice writes it to a file");
    d.keys(b"\r"); // the emulator is open: the file is written and read back
    to(&mut d, "The steel plate's ms1 string");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    let file =
        std::fs::read(ram.join("refugium-emulator-70000007.bin")).expect("the emulator file");
    let o = mr_codec::sitting::blob::open(&file, PW6).expect("opens with PW6");
    assert_eq!(
        o.titles.as_deref(),
        Some(&["SEED C: DEVICE".to_owned()][..])
    );
    crate::emulator::set_seam(None);
}

#[test]
fn ms_w1t_practice_plates_footers() {
    let mut d = Driver::practice("one-seed");
    to(&mut d, "plates password. The SeedHammer cuts");
    let end = "Case: plates password";
    let mut got: Vec<String> = Vec::new();
    let (t, _) = footer(&d);
    got.push(t);
    d.keys(b"\r");
    got.push(footer(&d).0); // source screen
    d.keys(b"3\r"); // a change
    got.push(footer(&d).0); // the draws
    d.keys(b"\r");
    got.push(footer(&d).0); // the words
    d.keys(b"\r");
    got.push(footer(&d).0); // the check
    d.keys(b"\r");
    for (i, n) in [22, 23, 24, 25, 26].iter().enumerate() {
        assert!(got[i].ends_with(end), "ST-PF-{n}: {}", got[i]);
        assert!(got[i].len() <= 5 * 80, "ST-PF-{n} over 5 rows");
    }
    assert!(
        got[2].contains("66 coin flips") && got[2].contains("flips a coin"),
        "{}",
        got[2]
    );
    assert!(got[4].contains("words 1 and 5"), "{}", got[4]);
}

#[test]
fn ms_w1t_x_practice_start_body() {
    let mut d = Driver::practice("one-seed");
    // A screen opens at its last rows (§T3.3 item 5): PgUp to its first.
    for _ in 0..4 {
        if d.rows().join(" ").contains("practice files go into ") {
            break;
        }
        d.keys(b"\x1b[5~");
    }
    let body = d.rows().join(" ");
    let at = body.find("practice files go into ").expect("ST-PR-08");
    let rest = &body[at + "practice files go into ".len()..];
    // A long folder name is wrapped inside the word: the rows are joined by spaces.
    let dir = rest
        .split(": the plan ")
        .next()
        .expect("<dir>")
        .replace(' ', "");
    let dir = dir.as_str();
    assert!(
        dir.trim_end_matches('/').ends_with("practice-one-seed"),
        "{dir}"
    );
    assert!(
        rest.contains("refugium-plan-70000007.txt and approval now"),
        "{rest}"
    );
    assert!(body.contains("the hand-back, result and closing files as the sitting goes on"));
}

/// K14: every case runs both rows in line mode (K7.8): an empty line at every prompt but each
/// ST-SH-08, where the plate's ms1 string is typed; no picotool call, no emulator file left.
/// Pm32 (spec 3.2 side commands; plan section 6, MR-2b group D): practice builds the case's
/// approval (deterministic per case) into the practice folder and runs the approval route with no
/// finalizer process (this test's own executable has no `mr-finalize-sitting` beside it, so any
/// spawn fails the run); at SI-5 the stored finalized wallet is fitted to this run's hand-back, so
/// SI-6 passes; the hint of that step is the plan's text; and a hand-back that differs beyond the
/// `made-by` and `networked` lines ends with the practice text, exit 2.
#[test]
fn ms_practice_builds_and_runs_approval() {
    const HINT: &str = "Filled in: the stored finalized wallet, as mr-finalize-sitting would make it from this hand-back. A real holder's sitting runs the finalizer beside mr-sitting here. Case: wallet check";
    const CHANGED: &str = "practice: this run changed, so no stored wallet fits its hand-back.";
    let folder = |case: &str| {
        std::path::PathBuf::from(format!(
            "/dev/shm/mr-w1t-practice-{}-{case}/practice-{case}",
            std::process::id()
        ))
    };
    let approvals = |dir: &Path| -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .expect("the practice folder")
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("refugium-approval-") && n.ends_with(".json"))
            })
            .collect();
        v.sort();
        v
    };
    crate::emulator::set_seam(Some((
        super::pline::emu_folder("approval-run"),
        super::pline::free_port(),
    )));
    let mut d = Driver::practice("full-1");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    // The case's approval is in the practice folder: format -2, named by its own digest.
    let found = approvals(&folder("full-1"));
    assert_eq!(
        found.len(),
        1,
        "one approval in the practice folder: {found:?}"
    );
    let bytes = std::fs::read(&found[0]).expect("the approval");
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["format"], "refugium-offline-sitting-3");
    assert_eq!(
        found[0].file_name().and_then(|n| n.to_str()),
        Some(
            format!(
                "refugium-approval-{}.json",
                crate::session::sha256_hex(&bytes)
            )
            .as_str()
        )
    );
    // The run goes through to the end with exit 0, showing the plan's hint at the wallet step.
    let mut hint_seen = false;
    let mut last = String::new();
    for _ in 0..400 {
        hint_seen |= footer(&d).0 == HINT;
        let f = rows24(&d).join("\n");
        if f == last || d.finals().1.is_some() {
            break;
        }
        last = f;
        let k = super::pline::tui_keys(&d, &ram);
        d.keys(&k);
    }
    assert!(hint_seen, "the wallet step's practice hint was shown");
    assert_eq!(
        d.finals().1,
        Some(0),
        "{:?} {}",
        d.finals(),
        rows24(&d).join("\n")
    );
    let want = std::fs::read_to_string(lib_dir().join("full-1/hand-back.txt")).expect("library");
    let have = std::fs::read_to_string(d.hand_back()).expect("the hand-back");
    let strip = |s: &str| {
        s.lines()
            .filter(|l| !l.starts_with("made-by ") && !l.starts_with("networked "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip(&have), strip(&want));
    drop(d);
    // Deterministic per case: a second run of the case writes the same approval.
    let d2 = Driver::practice("full-1");
    let again = approvals(&folder("full-1"));
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(std::fs::read(&again[0]).expect("the approval"), bytes);
    drop(d2);
    // A changed run: a typed passphrase makes the hand-back differ from the stored one beyond
    // `made-by` and `networked`, so no stored wallet fits it: the practice text, exit 2.
    let mut d = Driver::practice("one-seed");
    let mut last = String::new();
    for _ in 0..400 {
        let body = d.rows().join(" ");
        if body.contains(CHANGED) || d.finals().1.is_some() {
            break;
        }
        let f = rows24(&d).join("\n");
        if f == last {
            break;
        }
        last = f;
        let typed = ["passphrase. Only", "the same passphrase again", "types it"]
            .iter()
            .any(|k| body.contains(k));
        d.keys(if typed { b"x\r" } else { b"\r" });
    }
    let (finals, code) = d.finals();
    let shown = format!("{} {}", d.rows().join(" "), finals.join(" "));
    assert!(shown.contains(CHANGED), "{shown}");
    assert_eq!(code, Some(2), "{shown}");
    crate::emulator::set_seam(None);
}

#[test]
fn ms_w1t_practice_e2e() {
    use super::pline::{Bot, emu_folder, free_port, practice_line};
    for c in CASES {
        let mut bot = Bot::new();
        let mut n = 0usize;
        let r = practice_line(
            c,
            Some((emu_folder(&format!("e2e-{c}")), free_port())),
            &mut |ctx, said| {
                n += 1;
                (n < 5000).then(|| bot.answer(ctx, said))
            },
        );
        let t = r.text();
        assert_eq!(r.code, 0, "{c}: {t}");
        assert!(r.fake_log().is_empty(), "{c}: no picotool call");
        assert!(!r.ctx.emu().exists(), "{c}: no emulator file at its path");
        // Route 2 makes a backup of every seed the wallet holds, a brought seed's included: every
        // case has a steel set.
        assert!(
            t.contains("practice writes it to a file for the SeedHammer emulator"),
            "{c}: the Steel row writes the emulator file"
        );
        let lib = lib_dir().join(c);
        let strip = |s: String| {
            s.lines()
                .filter(|l| !l.starts_with("made-by ") && !l.starts_with("networked "))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let hb = r
            .ctx
            .dir
            .join(format!("refugium-handback-{}.txt", r.ctx.id));
        let have = strip(std::fs::read_to_string(hb).expect("a hand-back"));
        let want = strip(std::fs::read_to_string(lib.join("hand-back.txt")).expect("library"));
        assert_eq!(have, want, "{c}");
        assert!(have.iter().any(|l| l == "practice yes"), "{c}");
        let case = std::fs::read_to_string(lib.join("practice.txt")).expect("library");
        let count = |l: &str| case.lines().filter(|x| *x == l).count();
        assert_eq!(
            t.matches("the two passphrases differ: type it again, twice")
                .count(),
            count("mismatch yes"),
            "{c}: ST-PP-04"
        );
        assert_eq!(
            t.matches("the keys differ: type that passphrase again")
                .count(),
            count("check wrong-passphrase"),
            "{c}: ST-PL-08"
        );
    }
}

/// K14: `practice brought-phone-2`'s input is empty lines with the case's plates' ms1 strings at
/// each ST-SH-08, then stdin closed; exit 0.
#[test]
fn ms_w1t_practice_prefill_line_mode() {
    use super::pline::{Bot, emu_folder, free_port, practice_line};
    let seam = |t: &str| Some((emu_folder(t), free_port()));
    let r = practice_line("one-seed", seam("pf1"), &mut {
        let mut left = 2;
        move |_, _| {
            left -= 1;
            (left >= 0).then(String::new)
        }
    });
    assert!(
        r.text().contains(" [practice: 3; press Enter to take it]"),
        "ST-M-01: {}",
        r.text()
    );
    let mut left = 6;
    let r = practice_line("one-seed", seam("pf2"), &mut |_, _| {
        left -= 1;
        (left >= 0).then(String::new)
    });
    assert!(
        r.text()
            .contains(" [practice: 6 lines; press Enter to take it]"),
        "ST-D-11: {}",
        r.text()
    );
    // §T12.2: an empty first line takes a pre-filled one-line block whole (its ending empty line included).
    let mut bot = Bot::new();
    let mut n = 0usize;
    let r = practice_line("brought-phone-2", seam("pf3"), &mut |ctx, said| {
        n += 1;
        (n < 5000).then(|| bot.answer(ctx, said))
    });
    assert_eq!(r.code, 0, "one Enter per pre-filled block: {}", r.text());
    // Route 2 makes a backup of the brought seed and the phone wallet seed whatever `new-plate`
    // and `hot-plate` say: the Steel row runs.
    assert!(
        r.text().contains("practice writes it to a file"),
        "the Steel row runs: {}",
        r.text()
    );
}

/// Q2b fix 3 (architect-bw-mr2-stops-1210): on route 2 every steel plate is cut, so the practice's
/// ST-SH-02 (served emulator) offers no `none`, and the refusal of a wrong answer is not ST-SH-04.
#[test]
fn ms_r2_practice_st_sh_02_offers_no_none() {
    use super::pline::{Bot, emu_folder, free_port, practice_line};
    let mut bot = Bot::new();
    let mut n = 0usize;
    let r = practice_line(
        "one-seed",
        Some((emu_folder("st-sh-02"), free_port())),
        &mut |ctx, said| {
            n += 1;
            (n < 5000).then(|| bot.answer(ctx, said))
        },
    );
    let t = r.text();
    assert_eq!(r.code, 0, "{t}");
    assert!(
        t.contains("payload 1 of 1: practice writes it to a file for the SeedHammer emulator"),
        "the route-2 practice steel flow ran: {t}"
    );
    for bad in [", or type none to cut no", "press Enter, or type none"] {
        assert!(!t.contains(bad), "{bad:?} on route 2: {t}");
    }
}

/// Going back to Root 1's passphrase, keeping it, and going on to a later done row keeps the
/// root's children: the hand-back still has its `child` lines and the wallet is finalized.
#[test]
fn ms_w1t_back_root_kept_keeps_children() {
    crate::emulator::set_seam(Some((
        super::pline::emu_folder("root-kept"),
        super::pline::free_port(),
    )));
    let mut d = Driver::practice("full-1");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    // On to the first screen of the phone wallet's row.
    for _ in 0..200 {
        if super::steps::list(&d)
            .iter()
            .any(|r| r.starts_with('>') && r.contains("Phone wallet"))
        {
            break;
        }
        d.keys(b"\r");
    }
    d.esc();
    d.choose_label("  passphrase", 2);
    d.keys(b"\r");
    let t = super::steps::text(&d);
    assert!(
        t.contains("kept from before: the passphrase"),
        "{}",
        d.rows_text()
    );
    // Keep it, then go on by the list to the last seed made before the phone wallet.
    d.keys(b"\r");
    d.esc();
    d.choose_label("Phone wallet", 0);
    d.keys(b"\r");
    let mut last = String::new();
    for _ in 0..400 {
        let f = rows24(&d).join("\n");
        if f == last || d.finals().1.is_some() {
            break;
        }
        last = f;
        let k = super::pline::tui_keys(&d, &ram);
        d.keys(&k);
    }
    assert_eq!(d.finals().1, Some(0), "{:?}\n{}", d.finals(), d.rows_text());
    crate::emulator::set_seam(None);
}

/// E-SIT-96: after two passphrases that differ the question names the seed again, in a practice too.
#[test]
fn ms_practice_passphrase_question_names_the_seed_again() {
    let mut asked = 0;
    let mut done = false;
    let run = super::pline::practice_line("one-seed", None, &mut |_, said| {
        if done {
            return None;
        }
        let questions = said
            .iter()
            .filter(|l| l.contains("passphrase. Only "))
            .count();
        let new = questions > asked;
        asked = questions;
        Some(match (questions, new) {
            (1, true) => "one".to_owned(),
            (1, false) => "two".to_owned(),
            (2, true) => {
                done = true;
                String::new()
            }
            _ => String::new(),
        })
    });
    let questions: Vec<&String> = run
        .lines
        .iter()
        .filter(|l| l.contains("passphrase. Only "))
        .collect();
    assert_eq!(questions.len(), 2, "{:#?}", run.lines);
    let name = questions[0].split(": ").next().unwrap();
    assert!(name.contains('('), "{name}");
    assert!(
        questions[1].starts_with(&format!("{name}: passphrase. ")),
        "{questions:#?}"
    );
}

/// E-SIT-93: a practice takes the draws that it fills in itself.
#[test]
fn ms_practice_takes_its_own_draws() {
    let mut d = Driver::practice("one-seed");
    for _ in 0..40 {
        let t = d.rows().join(" ");
        assert!(!t.contains("a practice fills in"), "{t}");
        if t.contains("is checked: it matches") {
            return;
        }
        d.keys(b"\r");
    }
    panic!("no checked plate: {}", d.rows_text());
}
