//! The step list and `Start` rows (spec §T5.1, §T9.1, §T16), on the approval route: a practice
//! (`Driver::practice`, its line twin `practice_line`) is the one in-process route-2 session. The
//! legacy text-plan flow these rows first ran is retired (RF-M1, RF-M2); the verdict of each
//! legacy row is in `design/agent-reports/build-bw-mr-2b-decisions-fix-1211.md` (D6).
use super::pline::{Bot, emu_folder, free_port, practice_line};
use super::{Driver, screen};

const ST_T_04: &str = "Up/Down: choose a step  Enter: go to it  Esc: back to this screen";
const ST_T_07: &str = "that step comes later: finish the ones before it first";
const ST_T_10: &str = "Up/Down, PgUp/PgDn: scroll  Esc: close";
pub(super) const ST_T_11_BITS: &str =
    "kept from before: the random bits drawn. Press Enter to keep it, or c to change it";
const ST_T_11_PASS: &str =
    "kept from before: the passphrase. Press Enter to keep it, or c to change it";
pub(super) const PW_01: &str = "plates password. The SeedHammer cuts";
/// The first plate screen's ST-PL-01 head (the draws are done, S3 K3 step 6).
pub(super) const PL_01: &str = "make plate \"";
pub(super) const HB_ENTER: &str = "Press Enter to write the hand-back"; // the Hand-back screen (the End screen is after the plate

/// The step list's rows (the mark and label, columns 2 to 25, the pane's border off), down to the
/// divider above a practice's hint block.
pub(super) fn list(d: &Driver) -> Vec<String> {
    let opened = d.chosen().is_none();
    if opened {
        d.toggle_steps();
    }
    let f = d.frame();
    if opened {
        d.toggle_steps();
    }
    let rows = screen(&f, 80, 24);
    rows[2..22]
        .iter()
        .map(|r| {
            r.chars()
                .skip(1)
                .take(24)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .take_while(|r| !r.is_empty() && !r.starts_with('─'))
        .collect()
}

pub(super) fn text(d: &Driver) -> String {
    d.rows().join(" ")
}

/// The list row `n` (0-based) whose text after its mark is `label`.
pub(super) fn row_of(d: &Driver, label: &str, n: usize) -> usize {
    list(d)
        .iter()
        .enumerate()
        .filter(|(_, r)| r.chars().skip(2).collect::<String>() == label)
        .nth(n)
        .unwrap_or_else(|| panic!("no list row {label:?} (#{n}): {:?}", list(d)))
        .0
}

/// The one-seed practice at its first draw screen (the practice has filled in the coin flips).
fn at_bits() -> Driver {
    let mut d = Driver::practice("one-seed");
    d.keys(b"\r");
    d.keys(b"\r");
    assert!(
        text(&d).contains("coin flips: type your 252"),
        "{}",
        d.rows_text()
    );
    d
}

/// §T5.1 marks on the route-2 list (ST-T-22: `+` done, `>` current, blank to do). Legacy row
/// `ms_w1t_step_marks` (its Root/Seed B marks are the plan-root list, retired).
#[test]
fn ms_w1t_step_marks() {
    let mut d = Driver::practice("one-seed");
    d.keys(b"\r");
    d.esc();
    assert_eq!(
        list(&d),
        [
            "+ Start",
            "> Seed C",
            ">   random bits",
            "    passphrase",
            "  Wallet",
            "  Backups",
            "  Who can recover",
            "  Hand-back",
            "  End"
        ]
    );
}

/// A plan without a `record-seed` block says nothing of `not seen here` (ST-START-12).
#[test]
fn ms_w1t_start_no_record_seats() {
    let d = Driver::practice("one-seed");
    assert!(
        !d.rows().iter().any(|r| r.contains("not seen here")),
        "{:?}",
        d.rows()
    );
}

/// ST-START-12 (§T9.1) on the Start lines: a plan with a `record-seed` block lists its seats
/// after the seed names, as the one paragraph; `sit::start_screen` is what both the practice and a
/// sitting say (no practice plan has a record block, so this runs the screen on the fixture).
#[test]
fn ms_w1t_start_record_seats() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c-rec.txt"),
    )
    .expect("plan-c-rec.txt");
    let plan = mr_codec::sitting::plan::parse(&bytes).expect("parse");
    let mut ui = super::ScriptUi {
        answers: std::collections::VecDeque::new(),
        said: Vec::new(),
    };
    crate::sit::start_screen(&mut ui, &plan, true, &[]);
    let lines = ui.said;
    let h = lines
        .iter()
        .position(|l| l == "plan 0000000c on signet: this sitting makes or reads, in this order:")
        .expect("line head");
    assert_eq!(lines[h + 1], "Seed C (bob, cosigner)");
    assert_eq!(lines[h + 2], "");
    assert!(
        lines[h + 3].starts_with("not seen here: seat @0 (extra0, creator). Each is filled")
            && lines[h + 3].contains("less well tested and is not recommended"),
        "{:?}",
        lines[h + 3]
    );
}

/// §T5.1: Enter on a step that comes later says ST-T-07, keeps the list's focus, and the next
/// key puts ST-T-04 back.
#[test]
fn ms_w1t_forward_limit() {
    let mut d = at_bits();
    d.esc();
    let to = row_of(&d, "Hand-back", 0);
    d.choose(to);
    assert_eq!(
        d.chosen().expect("chosen").1,
        format!("{:<24}", "  Hand-back")
    );
    d.keys(b"\r");
    assert_eq!(d.key_line(), ST_T_07, "first leg:\n{}", d.rows_text());
    assert_eq!(
        d.chosen().expect("focus kept").1,
        format!("{:<24}", "  Hand-back")
    );
    d.up();
    assert_eq!(d.key_line(), ST_T_04);
    // Second leg: the passphrase row, still to come after the random bits.
    d.esc();
    let mut d = at_bits();
    d.esc();
    let to = row_of(&d, "  passphrase", 0);
    d.choose(to);
    d.keys(b"\r");
    assert_eq!(d.key_line(), ST_T_07, "second leg:\n{}", d.rows_text());
    assert!(d.chosen().is_some(), "the list lost its focus");
    d.esc();
    assert!(
        text(&d).contains("HHTHHTHTTHTHTHTTTHTTHHHHHHTTTTHTHHTHHTTTTHTTTTHTHH"),
        "the typed coins were dropped:\n{}",
        d.rows_text()
    );
}

/// SPEC_mr_sitting.md:195-196: a stop a signal asked for takes no pending goto: the row the
/// holder chose is not re-run, the session stops (exit 2 under errata E105).
#[test]
fn ms_w1t_signal_stop_takes_no_goto() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("passphrase. Only", 40);
    d.esc();
    let to = row_of(&d, "  random bits", 0);
    d.choose(to);
    // The signal came as the holder chose a step: both the stop and a goto are pending when the
    // read returns `None`.
    crate::wipe::request_stop();
    d.keys(b"\r");
    let (_, code) = d.finals();
    assert_eq!(
        code,
        Some(2),
        "the session did not stop:\n{}",
        d.rows_text()
    );
}

/// §T6, §T7.1: a step gone back to shows its kept answer (ST-T-11) and Enter keeps it, taking
/// no new answer (no ST-BK-01). The change-and-redo half is `ms_w1t_back_root_pass_grown_words`.
#[test]
fn ms_w1t_back_keeps_answers() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("Wallet c", 40);
    d.esc();
    let to = row_of(&d, "  random bits", 0);
    d.choose(to);
    d.keys(b"\r");
    assert!(text(&d).contains(ST_T_11_BITS), "{}", d.rows_text());
    assert!(!text(&d).contains("take the new answer for"));
    d.keys(b"\r");
    assert!(text(&d).contains(ST_T_11_PASS), "{}", d.rows_text());
    assert!(!text(&d).contains("take the new answer for"));
    d.keys(b"\r");
    assert!(
        !list(&d).iter().any(|r| r.starts_with('!')),
        "{:?}",
        list(&d)
    );
}

/// ST-HARD-01 and ST-T-12 on the practice's Start body (§T9.1): the kept warning, a blank, the
/// ST-T-12 text, a blank, then the plan head; stderr stays empty; and the same ST-HARD-01 text is
/// what the hardening step writes.
#[test]
fn ms_w1t_hard_on_start() {
    const NEXT: &str = crate::hardening::NEXT;
    let hard = format!(
        "warning: could not lock its memory in RAM (nope): this computer can write the seeds in mr-sitting's memory to its disk (swap). {NEXT}"
    );
    const ST_T_12: &str = "read the warning above before any seed is made: for real funds, quit now (Ctrl-Q) and run mr-sitting from the mr-sitting-stick on an offline computer";
    let ok = || Ok(());
    let fail = || Err(std::io::Error::other("nope"));
    let mut err = Vec::new();
    crate::hardening::harden_with(
        &crate::hardening::Steps {
            core: &ok,
            dumpable: &ok,
            mlock: &fail,
        },
        &mut err,
    );
    assert_eq!(
        String::from_utf8(err.clone()).expect("utf-8"),
        format!("{hard}\n")
    );
    let warnings: Vec<String> = String::from_utf8_lossy(&err)
        .lines()
        .map(str::to_owned)
        .collect();
    let mut d = Driver::practice_with("one-seed", warnings);
    // The Start body is taller than 20 rows: read it at 80x80.
    d.size(80, 80);
    assert_eq!(
        d.stderr(),
        "",
        "ST-HARD-01 was printed to stderr before the alternate screen"
    );
    let rows = d.rows();
    let end = rows
        .iter()
        .position(|r| r.ends_with("an offline computer."))
        .unwrap_or_else(|| panic!("no ST-HARD-01 on the Start body: {rows:?}"));
    assert!(rows[..=end].join(" ").ends_with(&hard), "{rows:?}");
    assert_eq!(rows[end + 1], "");
    let t12: Vec<&str> = rows[end + 2..]
        .iter()
        .take_while(|r| !r.is_empty())
        .map(String::as_str)
        .collect();
    assert_eq!(t12.join(" "), ST_T_12);
    assert_eq!(rows[end + 2 + t12.len()], "");
    // The practice's own paragraph, then the plan head.
    assert!(
        rows[end + 3 + t12.len()..]
            .join(" ")
            .contains("plan 70000007 on signet: this sitting makes or reads, in this order:"),
        "{rows:?}"
    );
}

/// FIX_mr_daybreak_d2 (W1T §T9.1, DESIGN_refugium_os.md E-OS-1.2): ST-HARD-10 alone on the
/// practice's Start body is followed by a blank and brings no ST-T-12; with a kept ST-HARD-01
/// after it, ST-T-12 is shown as before.
#[test]
fn ms_w1t_strict_st_hard_10_on_start() {
    const ST_HARD_10: &str = "warning: --best-effort-memory has no effect on the mr-sitting-stick: mr-sitting's memory stays locked in RAM here";
    const ST_T_12_HEAD: &str = "read the warning above before any seed is made";
    let mut d = Driver::practice_with("one-seed", vec![ST_HARD_10.to_owned()]);
    // The Start body is taller than 20 rows: read it at 80x80.
    d.size(80, 80);
    let rows = d.rows();
    let end = rows
        .iter()
        .position(|r| r.ends_with("in RAM here"))
        .unwrap_or_else(|| panic!("no ST-HARD-10 on the Start body: {rows:?}"));
    assert!(rows[..=end].join(" ").ends_with(ST_HARD_10), "{rows:?}");
    assert_eq!(rows[end + 1], "");
    assert!(!rows.join(" ").contains(ST_T_12_HEAD), "{rows:?}");
    let hard = format!(
        "warning: could not lock its memory in RAM (nope): this computer can write the seeds in mr-sitting's memory to its disk (swap). {}",
        crate::hardening::NEXT
    );
    let mut d = Driver::practice_with("one-seed", vec![ST_HARD_10.to_owned(), hard]);
    d.size(80, 80);
    let rows = d.rows();
    assert!(rows.join(" ").contains(ST_T_12_HEAD), "{rows:?}");
}

/// ST-BR-02 (a word not on the BIP-39 list) is said on the brought seed's own screen, which asks
/// the seed again and stays on that step (§T7.1).
#[test]
fn ms_w1t_refusal_stays() {
    let mut d = Driver::practice("full-2");
    d.enter_until("Seed words or ms1", 60);
    d.keys(&[0x7f; 400]);
    d.keys(b"put during recycle lobster zzzz hole\r\r");
    d.size(80, 80);
    let t = text(&d);
    assert!(
        t.contains("word 5 is not a word of the BIP-39 English list"),
        "ST-BR-02 not on the body:\n{}",
        d.rows_text()
    );
    assert!(t.contains("Seed words or ms1"), "{t}");
    assert!(list(&d).iter().any(|r| r == ">   words"), "{:?}", list(&d));
}

/// The dice screen keeps its keys: Esc opens the step list, a second Esc closes it, Ctrl-G the
/// glossary, and a die typed after them counts (no ST-D-03).
#[test]
fn ms_w1t_dice_live_nav() {
    let mut d = Driver::practice("one-seed");
    d.keys(b"\r");
    d.keys(&[0x7f; 4]);
    d.keys(b"1\r");
    d.keys(&[0x7f; 400]);
    assert!(text(&d).contains("bits: 0 of"), "{}", d.rows_text());
    d.esc();
    assert_eq!(d.key_line(), ST_T_04, "Esc did not open the step list");
    d.esc();
    assert!(
        d.key_line().starts_with("Enter  Continue"),
        "{}",
        d.key_line()
    );
    d.ctrl_g();
    assert_eq!(d.key_line(), ST_T_10, "Ctrl-G did not open the glossary");
    d.esc();
    assert!(
        d.key_line().starts_with("Enter  Continue"),
        "{}",
        d.key_line()
    );
    d.keys(b"1");
    let t = text(&d);
    assert!(t.contains("last rolls: 1"), "{t}");
    assert!(
        !t.contains("only the digits 1 to 6 count"),
        "ST-D-03 shown: {t}"
    );
}

/// E-SIT-62: the end of input at the start screen marks the end text printed.
#[test]
fn ms_sig_term_end_printed_marked_end_of_input() {
    crate::wipe::reset_end_printed();
    let mut ui = super::ScriptUi {
        answers: std::collections::VecDeque::new(),
        said: Vec::new(),
    };
    assert_eq!(crate::sit::end_of_input_stop(&mut ui), 2);
    assert_eq!(
        ui.said,
        vec![
            crate::wipe::ST_END_03.to_owned(),
            // E-OS-1.8, A1 §3 item 4: ST-END-19 follows every post-cleanup report.
            "The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.".to_owned()
        ]
    );
    assert!(crate::wipe::end_printed());
    crate::wipe::reset_end_printed();
}

/// E-SIT-62: the session's stop (`Session::stopped`) marks the end text printed. On the approval
/// route the stop texts are SI-STOP-A (before the wallet is finalized), -B and -C; the answers
/// run out at `cut` prompts and the session stops (exit 2, errata E105).
#[test]
fn ms_sig_term_end_printed_marked_session_stop() {
    let run = |cut: usize| {
        crate::wipe::reset_end_printed();
        let mut bot = Bot::new();
        let mut n = 0usize;
        let r = practice_line(
            "one-seed",
            Some((emu_folder("sigst"), free_port())),
            &mut |ctx, said| {
                n += 1;
                if n > cut {
                    return None;
                }
                Some(bot.answer(ctx, said))
            },
        );
        let marked = crate::wipe::end_printed();
        crate::wipe::reset_end_printed();
        (r, marked)
    };
    // Found by trial on the one-seed practice: 0 stops before the wallet is finalized, 4 after it
    // (before every backup is checked), 26 after it is delivered (28 and more finish the sitting).
    for (cut, said) in [
        (
            0usize,
            "the sitting stopped before the wallet was finalized",
        ),
        (4, "the sitting stopped before every backup was checked"),
        (26, "the sitting stopped after the wallet was delivered"),
    ] {
        let (r, marked) = run(cut);
        assert_eq!(r.code, 2, "cut {cut}: {:?}", r.lines);
        assert!(
            r.lines.iter().any(|l| l.contains(said)),
            "cut {cut}: {:?}",
            r.lines
        );
        assert!(marked, "cut {cut}: END_PRINTED not set");
    }
}

/// E-SIT-94: a sitting that ends while a photo is still being read never says that its secrets are
/// wiped: a stop has E-SIT-62's sentence, any other end ST-END-20.
#[test]
fn ms_end_while_a_photo_is_read() {
    const PHOTO: &str = "mr-sitting: a photo was still being read, so mr-sitting ended before it could wipe that photo from its memory: turn this computer off before you use it for anything else";
    let run = |cut: usize| {
        let mut bot = Bot::new();
        let mut n = 0usize;
        practice_line(
            "one-seed",
            Some((emu_folder("photoend"), free_port())),
            &mut |ctx, said| {
                n += 1;
                (n <= cut).then(|| bot.answer(ctx, said))
            },
        )
    };
    let _one = crate::sheet::one_read();
    crate::sheet::hold_a_read();
    for (cut, code) in [(0, 2), (4, 2), (26, 2), (usize::MAX, 0)] {
        let r = run(cut);
        assert_eq!(r.code, code, "{cut}: {}", r.text());
        let count = |t: &str| r.lines.iter().filter(|l| l.contains(t)).count();
        assert_eq!(count(PHOTO), usize::from(code == 0), "{cut}: {}", r.text());
        assert_eq!(
            count(
                "mr-sitting ended before it could wipe the seeds in its memory: turn this computer off"
            ),
            usize::from(code != 0),
            "{cut}: {}",
            r.text()
        );
        assert_eq!(count("are wiped from mr-sitting's memory"), 0, "{cut}");
    }
    crate::sheet::let_go();
    let r = run(usize::MAX);
    assert_eq!(r.code, 0, "{}", r.text());
    assert!(!r.lines.iter().any(|l| l.contains(PHOTO)), "{}", r.text());
}

/// E-SIT-90: from the last Enter before the delivery on, every row but the current one is locked.
#[test]
fn ms_locked_after_the_end() {
    const ST_T_27: &str = "locked: this sitting's seeds are no longer kept, so nothing can be shown or changed any more. Esc goes back to this sitting's last screens.";
    crate::emulator::set_seam(Some((emu_folder("locked"), free_port())));
    let mut d = Driver::practice("one-seed");
    let ram = d.plates_file().parent().expect("the RAM folder").to_owned();
    for _ in 0..200 {
        if text(&d).contains("Press Enter to deliver the wallet") {
            break;
        }
        let k = super::pline::tui_keys(&d, &ram);
        d.keys(&k);
    }
    assert!(text(&d).contains("Press Enter to deliver the wallet"));
    // Before it, the rows can be opened.
    d.esc();
    let bits = row_of(&d, "  random bits", 0);
    let l = list(&d);
    assert!(!l[bits].starts_with('='), "{l:?}");
    d.esc();
    d.keys(b"\r");
    let l = list(&d);
    assert!(l[bits].starts_with('='), "{l:?}");
    d.esc();
    let up = d.chosen().expect("the list").0 - bits;
    for _ in 0..up {
        d.keys(b"\x1b[A");
    }
    assert_eq!(d.chosen().expect("the list").0, bits);
    d.keys(b"\r");
    assert!(text(&d).contains(ST_T_27), "{}", d.rows_text());
    // Any key, then Esc: the last screens, and the sitting ends as before.
    d.keys(b" ");
    d.esc();
    d.enter_until(
        "Keep this screen open until the desktop shows the wallet",
        20,
    );
    crate::emulator::set_seam(None);
}

/// E-SIT-90: a run that succeeded ends with the window line too.
#[test]
fn ms_close_window_line_after_practice() {
    let mut bot = Bot::new();
    let r = practice_line(
        "one-seed",
        Some((emu_folder("endline"), free_port())),
        &mut |ctx, said| Some(bot.answer(ctx, said)),
    );
    assert_eq!(r.code, 0, "{}", r.text());
    assert_eq!(
        r.lines.last().map(String::as_str),
        Some(crate::wipe::ST_END_19),
        "{}",
        r.text()
    );
}

#[test]
fn ms_two_brought_seeds_are_numbered() {
    use mr_codec::sitting::plan;
    let text = include_str!("../../tests/fixtures/plan-two-brought.txt");
    let two = text.rsplit_once("\nkey ?").unwrap().0;
    let p = plan::parse(two.as_bytes()).unwrap();
    let mut ui = super::ScriptUi {
        answers: Default::default(),
        said: Vec::new(),
    };
    crate::sit::start_screen(&mut ui, &p, true, &[]);
    assert!(ui.said.windows(2).any(|w| w
        == [
            "Brought seed 1 (creator, creator)",
            "Brought seed 2 (creator, creator)",
        ]));
    let mut steps = crate::steps::Steps::new(&p, true);
    let labels = steps.labels();
    for n in [1, 2] {
        assert!(labels.contains(&format!("Brought seed {n}")));
        assert!(labels.contains(&format!("Plate brought seed {n}")));
    }
    steps.set_letter(0, 'B');
    assert!(steps.labels().contains(&"Seed B (brought)".to_owned()));
    assert!(steps.labels().contains(&"Brought seed 2".to_owned()));
    let single = plan::parse(two.rsplit_once("\nkey ?").unwrap().0.as_bytes()).unwrap();
    assert_eq!(
        crate::sit::start_names(&single, &single),
        ["Brought seed (creator, creator)"]
    );
}

#[test]
fn ms_hot_parent_number_follows_plan_order() {
    use mr_codec::sitting::plan::{self, HotParent};
    let text = include_str!("../../tests/fixtures/plan-hotq.txt").replace(
        "key ?",
        "key B\nperson dave\nrole cosigner\nmake draws\nseat @0 m/270028h/1h/0h\n\nkey ?",
    );
    let p = plan::parse(text.as_bytes()).unwrap();
    let mut shown = p.clone();
    for key in &mut shown.keys {
        key.person = "Dave".into();
    }
    let hot = shown.hot.as_mut().unwrap();
    hot.holder = "Dave".into();
    let HotParent::Brought { person, .. } = &mut hot.parent else {
        unreachable!()
    };
    *person = "Dave".into();
    // Existing keys are read first, but numbered in file order.
    assert_eq!(crate::steps::Steps::new(&p, true).hot_parent(), Some(1));
    assert_eq!(
        crate::sit::start_names(&p, &shown),
        [
            "Brought seed 2 (Dave, cosigner)",
            "Seed B (Dave, cosigner)",
            "Phone wallet seed (Dave), from brought seed 2 (Dave, cosigner)",
        ]
    );
}

#[test]
fn ms_brought_prompt_titles_same_display_name() {
    let text = include_str!("../../tests/fixtures/plan-two-brought.txt");
    let p = mr_codec::sitting::plan::parse(text.as_bytes()).unwrap();
    let titles = |ix| {
        (
            crate::sit::brought_name(&p, ix, "Creator"),
            crate::session::brought_title(&p, ix, "Creator"),
        )
    };
    assert_eq!(
        [0, 1, 2].map(titles),
        [
            (
                "Brought seed 1 (Creator, creator)".into(),
                "Enter the creator’s seed 1".into()
            ),
            (
                "Brought seed 2 (Creator, creator)".into(),
                "Enter the creator’s seed 2".into()
            ),
            (
                "Brought seed (Creator, creator)".into(),
                "Enter Creator’s seed".into()
            ),
        ]
    );
}
