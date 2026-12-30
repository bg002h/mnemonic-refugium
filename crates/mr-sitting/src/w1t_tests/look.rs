//! The restyle (spec §T3.3 items 2 to 7, §T3.5): box panes, colour, the ASCII frame,
//! the overlay boxes. Rows `ms_w1t_look_env`, `ms_w1t_layout_ascii`, `ms_w1t_no_color`,
//! `ms_w1t_color_palette`, `ms_w1t_key_line_style`, `ms_w1t_overlay_box_quit`,
//! `ms_w1t_overlay_box_glossary` (and `_change` in bk.rs, `_locked` in wait.rs).
use super::{Driver, screen};
use crate::steps::Id;
use crate::tui::{self, Look, Model, StepRow};

const ST_T_03: &str = "Enter  Continue    Esc  All steps    Ctrl-G  Glossary    Ctrl-Q  Quit";
const ST_T_09: &str = "y: yes  n or Esc: no";
const ST_T_10: &str = "Up/Down, PgUp/PgDn: scroll  Esc: close";

fn step(mark: char, label: &str, cur: bool, id: Id) -> StepRow {
    StepRow {
        mark,
        label: label.to_owned(),
        sub: false,
        id,
        go: None,
        cur,
        locked: false,
        shut: false,
        erase: false,
        drops: false,
    }
}

/// A small model: banner, four step rows (a done, the current, one to redo, a locked), a body line.
fn model(look: Look) -> Model {
    let mut m = Model {
        look,
        banner: "mr-sitting: plan 0000000c on signet".to_owned(),
        ..Model::default()
    };
    m.steps = vec![
        step('+', "Done step", false, Id::Start),
        step('>', "Current step", true, Id::Hot),
        step('!', "Redo step", false, Id::PlatesPw),
        step('=', "Locked step", false, Id::HandBack),
    ];
    m.body = vec![zeroize::Zeroizing::new("hello body".to_owned())];
    m
}

/// Every CSI sequence of `f` as its parameters and final byte, e.g. `7m`.
fn csis(f: &str) -> Vec<String> {
    let cs: Vec<char> = f.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '\u{1b}' && cs.get(i + 1) == Some(&'[') {
            let mut j = i + 2;
            while j < cs.len() && !cs[j].is_ascii_alphabetic() {
                j += 1;
            }
            out.push(cs[i + 2..=j].iter().collect());
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn ms_w1t_look_env() {
    let utf = Some("en_US.UTF-8");
    let l = |a, b, c, d, e| Look::from_vars(a, b, c, d, e);
    // The locale: LC_ALL, else LC_CTYPE, else LANG (the first one set and not empty).
    assert!(l(None, None, utf, None, None).unicode);
    assert!(l(Some("de_DE.utf8"), None, None, None, None).unicode);
    assert!(l(None, utf, Some("C"), None, None).unicode);
    assert!(!l(Some("C"), None, utf, None, None).unicode, "LC_ALL wins");
    assert!(
        l(Some(""), None, utf, None, None).unicode,
        "an empty one is unset"
    );
    assert!(!l(None, None, None, None, None).unicode, "no locale: ASCII");
    assert!(!l(None, None, Some("POSIX"), None, None).unicode);
    // NO_COLOR set and not empty, or TERM=dumb: monochrome.
    assert!(l(None, None, utf, None, Some("xterm")).color);
    assert!(!l(None, None, utf, Some("1"), Some("xterm")).color);
    assert!(
        l(None, None, utf, Some(""), Some("xterm")).color,
        "an empty NO_COLOR is unset"
    );
    assert!(!l(None, None, utf, None, Some("dumb")).color);
    assert!(l(None, None, utf, None, None).color);
}

#[test]
fn ms_w1t_layout_ascii() {
    let m = model(Look {
        color: true,
        unicode: false,
    });
    let f = tui::frame(&m, 80, 24);
    assert!(f.is_ascii(), "a non-ASCII byte in the ASCII frame");
    let rows = screen(&f, 80, 24);
    assert_eq!(rows[1], "-".repeat(80));
    assert_eq!(rows[22], "-".repeat(80));
    assert!(rows[2..22].iter().all(|r| r.chars().nth(20) == Some('|')));
    assert!(rows[5].contains("+ Done step"));
    assert_eq!(rows[5].chars().nth(23), Some('h'));
    let u = screen(&tui::frame(&model(Look::default()), 80, 24), 80, 24);
    assert_eq!(u[22], "─".repeat(80));
}

#[test]
fn ms_w1t_no_color() {
    let mut m = model(Look {
        color: false,
        unicode: true,
    });
    m.chosen = Some(1);
    m.banner = "PRACTICE on signet, case full-1: not a real wallet; values are public".to_owned();
    m.footer = Some("practice footer".to_owned());
    let f = tui::frame(&m, 80, 24);
    // Only the reverse video of the banner and the chosen row, and the cursor and cursor-addressing sequences.
    for c in csis(&f) {
        assert!(
            c.ends_with('H')
                || c.ends_with('J')
                || c == "1m"
                || c == "7m"
                || c == "0m"
                || c == "?25l"
                || c == "?25h",
            "a colour or style sequence in the monochrome frame: {c:?}"
        );
    }
    assert!(
        f.contains("\u{1b}[7m") && f.contains("> Current step"),
        "chosen row not in reverse video"
    );
    // The same texts as with colour.
    let c = tui::frame(&model(Look::default()), 80, 24);
    let mut m2 = model(Look::default());
    m2.chosen = Some(1);
    m2.banner.clone_from(&m.banner);
    m2.footer.clone_from(&m.footer);
    let c2 = tui::frame(&m2, 80, 24);
    assert_eq!(
        screen(&c2, 80, 24),
        screen(&f, 80, 24),
        "the rows differ with colour"
    );
    assert!(
        csis(&c)
            .iter()
            .any(|s| s.ends_with('m') && s != "7m" && s != "0m"),
        "no colour at all"
    );
}

#[test]
fn ms_w1t_color_palette() {
    // All four step states retain a visible mark while navigating.
    let mut m = model(Look::default());
    m.chosen = Some(1);
    let f = tui::frame(&m, 80, 24);
    assert!(f.contains("\x1b[1;36mREFUGIUM") && f.contains("\x1b[7m"));
    let rows = screen(&f, 80, 24);
    for label in [
        "+ Done step",
        "> Current step",
        "! Redo step",
        "= Locked step",
    ] {
        assert!(rows.iter().any(|r| r.contains(label)), "{rows:?}");
    }
    m.chosen = None;
    m.banner = "PRACTICE on signet, case full-1: not a real wallet; values are public".into();
    assert_eq!(screen(&tui::frame(&m, 80, 24), 80, 24)[1], m.banner);
}

#[test]
fn ms_w1t_key_line_style() {
    let m = model(Look::default());
    let f = tui::frame(&m, 80, 24);
    assert!(
        f.contains(ST_T_03),
        "navigation shortcuts are legible without color"
    );
    // A message is not styled as keys (ST-T-07).
    let mut m = model(Look::default());
    m.key_line = Some("that step comes later: finish the ones before it first".to_owned());
    let f = tui::frame(&m, 80, 24);
    assert!(
        f.contains("\u{1b}[24;1Hthat step comes later: finish"),
        "message styled"
    );
    assert_eq!(
        screen(&tui::frame(&model(Look::default()), 80, 24), 80, 24)[23],
        ST_T_03
    );
}

/// The overlay box of the frame at 80 x 24 (spec §T3.3 item 7): `title`, `keys` and the
/// geometry checked; the box's text rows (the key row off) returned.
#[allow(clippy::needless_range_loop)]
pub(super) fn check_box(d: &Driver, title: &str, keys: &str) -> Vec<String> {
    let rows = screen(&d.frame(), 80, 24);
    let ch = |r: usize, c: usize| rows[r].chars().nth(c);
    // The panes' borders are intact on rows 3 to 22; a practice's hint block (its own divider
    // row) takes the rows from the divider down.
    let end = (2..22)
        .find(|&r| !rows[r].is_empty() && rows[r].chars().all(|c| c == '─'))
        .unwrap_or(22);
    for r in 2..end {
        assert_eq!(
            ch(r, if d.chosen().is_some() { 25 } else { 20 }),
            Some('│'),
            "row {}: {:?}",
            r + 1,
            rows[r]
        );
    }
    let slice = |r: usize| rows[r].chars().skip(29).take(48).collect::<String>();
    let top = (2..end)
        .find(|r| ch(*r, 29) == Some('┌'))
        .unwrap_or_else(|| panic!("no box:\n{}", rows.join("\n")));
    let dashes = 48 - 2 - (title.chars().count() + 2);
    assert_eq!(slice(top), format!("┌ {title} {}┐", "─".repeat(dashes)));
    let bottom = (top + 1..end)
        .find(|r| ch(*r, 29) == Some('└'))
        .unwrap_or_else(|| panic!("no box bottom:\n{}", rows.join("\n")));
    assert_eq!(slice(bottom), format!("└{}┘", "─".repeat(46)));
    // Centred: the gaps above and below differ by at most one row.
    let (above, below) = (top - 2, end - 1 - bottom);
    assert!(above.abs_diff(below) <= 1, "above {above}, below {below}");
    let mut text = Vec::new();
    for r in top + 1..bottom {
        let s: Vec<char> = slice(r).chars().collect();
        assert_eq!(s.len(), 48, "row {}: {:?}", r + 1, rows[r]);
        assert_eq!(
            (s[0], s[1], s[46], s[47]),
            ('│', ' ', ' ', '│'),
            "row {}: {:?}",
            r + 1,
            rows[r]
        );
        text.push(s[2..46].iter().collect::<String>().trim_end().to_owned());
    }
    // The key row is the last row inside the box.
    assert_eq!(text.pop().as_deref(), Some(keys), "the box's key row");
    text
}

#[test]
fn ms_w1t_overlay_box_quit() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("It is not shown:", 20);
    d.keys(b"\x11");
    let text = check_box(&d, "Quit?", ST_T_09);
    assert!(
        text.join(" ")
            .starts_with("quit the sitting? Nothing is kept"),
        "{text:?}"
    );
    // The key line (row 24) shows the overlay's keys as before.
    assert_eq!(d.key_line(), ST_T_09);
    d.keys(b"n");
    assert!(
        !screen(&d.frame(), 80, 24)
            .iter()
            .any(|r| r.contains("Quit?")),
        "box left open"
    );
    assert_eq!(d.key_line(), ST_T_03);
}

#[test]
fn ms_w1t_overlay_box_glossary() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("how are this seed's random bits drawn?", 20);
    d.ctrl_g();
    let text = check_box(&d, "Glossary", ST_T_10);
    assert!(
        text[0].starts_with("What the words on this screen"),
        "{text:?}"
    );
    assert_eq!(d.key_line().get(..ST_T_10.len()), Some(ST_T_10));
    d.esc();
    assert!(
        !screen(&d.frame(), 80, 24)
            .iter()
            .any(|r| r.contains("┌ Glossary")),
        "box left open"
    );
}

const ST_M_01: &str = "how are this seed's random bits drawn? 1 dice, hand-checkable (selected): more rolls, and each word can be checked by hand from its rolls; 2 dice, hashed: fewer rolls, mixed by SHA-256, so no word can be checked by hand; 3 coin flips; 4 Entropia pills. Press Enter for 1, or type 2, 3 or 4:";

fn choice_model(look: Look) -> Model {
    let mut m = model(look);
    m.body = vec![zeroize::Zeroizing::new(ST_M_01.to_owned())];
    m.input = Some(zeroize::Zeroizing::new(Vec::new()));
    m
}

/// R2 (spec T3.5 r2): one choice per line, the key as a key cap `[1]`, the selected choice in
/// reverse video, a dim hint under a choice; monochrome keeps the brackets.
#[test]
fn ms_w1t_choice_keycap() {
    let f = tui::frame(&choice_model(Look::default()), 80, 24);
    let rows: Vec<String> = screen(&f, 80, 24)
        .iter()
        .map(|r| r.chars().skip(23).collect::<String>().trim_end().to_owned())
        .collect();
    let at = |t: &str| {
        rows.iter()
            .position(|r| r.trim_end_matches('\u{2502}').trim_end() == t)
    };
    for t in [
        "[1] dice, hand-checkable (selected)",
        "[2] dice, hashed",
        "[3] coin flips",
        "[4] Entropia pills",
    ] {
        assert!(at(t).is_some(), "no row {t:?}:\n{}", rows.join("\n"));
    }
    let (a, b) = (
        at("[1] dice, hand-checkable (selected)").unwrap(),
        at("[2] dice, hashed").unwrap(),
    );
    assert!(b > a + 1, "the hint of choice 1 is not under it");
    assert!(
        at("Press Enter for 1, or type 2, 3 or 4:").is_some(),
        "{rows:?}"
    );
    // A blank row separates the lead, the list and the prompt.
    assert!(
        rows[at("how are this seed's random bits drawn?").unwrap() + 1]
            .trim_matches('\u{2502}')
            .trim()
            .is_empty()
    );
    // Colour: the cap in the selection colour, bold; the selected choice in reverse video; a dim hint.
    assert!(
        f.contains("\u{1b}[1;36m[2]\u{1b}[0m dice, hashed"),
        "cap of [2]"
    );
    assert!(
        f.contains("\u{1b}[7m\u{1b}[1;36m[1] dice, hand-checkable (selected)"),
        "selected row"
    );
    assert!(csis(&f).iter().any(|c| c == "2m"), "no dim hint");
    // Monochrome: the brackets carry the meaning; only reverse video remains.
    let mono = tui::frame(
        &choice_model(Look {
            color: false,
            unicode: true,
        }),
        80,
        24,
    );
    assert!(
        csis(&mono).iter().all(|c| c.ends_with('H')
            || c.ends_with('J')
            || c == "7m"
            || c == "0m"
            || c == "?25l"
            || c == "?25h"),
        "{:?}",
        csis(&mono)
    );
    let mrows = screen(&mono, 80, 24);
    assert!(mrows.iter().any(|r| r.contains("[3] coin flips")));
    assert!(mono.contains("\u{1b}[7m[1] dice, hand-checkable (selected)"));
    assert_eq!(screen(&mono, 80, 24), screen(&f, 80, 24));
}

/// R2 (spec T3.5 r2): the y/n shape `lead? (y/n) n: a; y: b` is laid out as key caps too.
#[test]
fn ms_w1t_choice_yn() {
    let mut m = model(Look::default());
    m.body = vec![zeroize::Zeroizing::new(
        "keep it? (y/n) n: stay as it is; y: wipe it".to_owned(),
    )];
    m.input = Some(zeroize::Zeroizing::new(Vec::new()));
    let f = tui::frame(&m, 80, 24);
    let rows: Vec<String> = screen(&f, 80, 24)
        .iter()
        .map(|r| {
            r.chars()
                .skip(23)
                .collect::<String>()
                .trim_end_matches('\u{2502}')
                .trim()
                .to_owned()
        })
        .collect();
    let at = |t: &str| rows.iter().position(|r| r == t);
    let (lead, n, y, tail) = (
        at("keep it?"),
        at("[n] stay as it is"),
        at("[y] wipe it"),
        at("(y/n)"),
    );
    assert!(lead < n && n < y && y < tail && lead.is_some(), "{rows:?}");
    assert!(
        f.contains("\u{1b}[1;36m[n]\u{1b}[0m stay as it is"),
        "cap of [n]"
    );
}

#[test]
fn crowded_sitting_keeps_the_action_heading_and_network_visible() {
    let mut m = model(Look::default());
    m.task_title = Some("Confirm the engraving password");
    m.body = (0..40)
        .map(|i| zeroize::Zeroizing::new(format!("Instruction {i}")))
        .collect();
    for scroll in [0, 8] {
        m.scroll = scroll;
        let rows = screen(&tui::frame(&m, 80, 24), 80, 24);
        assert!(rows[0].contains("SIGNET / TEST"));
        assert!(
            rows.iter()
                .any(|s| s.contains("Confirm the engraving password"))
        );
        assert!(
            rows.iter()
                .any(|s| s.contains(&format!("Instruction {}", 39 - scroll)))
        );
    }
}

/// secmn pp-s1-1 (Brian 2026-12-06, `memory/secmn-held-rulings-1206.md` item 4): a TUI
/// answer holding a byte that is not UTF-8 text is not turned into U+FFFD (a passphrase
/// that derives another wallet); the screen says so and the same prompt asks again.
const ST_UI_NON_UTF8: &str = "this answer holds a character that is not UTF-8 text (set the terminal to UTF-8): type it again";

#[test]
fn ms_tui_non_utf8_answer_asked_again() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("It is not shown:", 20);
    // The passphrase prompt of seed C (the question whether it has one is gone on this route).
    assert!(
        d.rows()
            .join(" ")
            .contains("Empty means none. It is not shown:"),
        "{}",
        d.rows_text()
    );
    d.keys(b"ab\xffcd\r");
    let body = d.rows().join(" ");
    assert!(body.contains(ST_UI_NON_UTF8), "{}", d.rows_text());
    // The same prompt is still waiting: the answer was not taken.
    assert!(
        body.contains("Empty means none. It is not shown:"),
        "{}",
        d.rows_text()
    );
    assert!(
        !body.contains("the same passphrase again"),
        "{}",
        d.rows_text()
    );
    // A printable answer is taken as before: the repeat is asked.
    d.keys(b"cafe\r");
    let body = d.rows().join(" ");
    assert!(
        body.contains("the same passphrase again"),
        "{}",
        d.rows_text()
    );
}
