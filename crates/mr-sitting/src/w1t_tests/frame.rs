//! Frame rows (spec §T16): too_small, wrap_body, scroll_hint, keys_parser,
//! frame_zeroizing. RED at S13: they fail on the skeleton.
use super::{Driver, body, screen};
use crate::tui::keys::{self, Key};
use crate::tui::{self, BodyLine, Fd2Writer, Input, Model};
use zeroize::Zeroizing;

const ST_T_02: &str = "make this window at least 80 columns wide and 24 rows high: the sitting shows again when it is";
const ST_T_03: &str = "Enter  Continue    Esc  All steps    Ctrl-G  Glossary    Ctrl-Q  Quit";

#[test]
fn ms_w1t_too_small() {
    let mut d = Driver::practice("one-seed");
    for (w, h) in [(79u16, 24u16), (80, 23)] {
        d.size(w, h);
        let before = screen(&d.frame(), w as usize, h as usize);
        let rows = &before;
        assert!(rows[0].len() <= w as usize);
        // ST-T-02 alone at row 1, wrapped at spaces to the width.
        let n = rows.iter().take_while(|r| !r.is_empty()).count();
        assert!(n >= 1, "row 1 is empty at {w} x {h}");
        assert!(
            rows[n..].iter().all(|r| r.is_empty()),
            "more than ST-T-02 at {w} x {h}"
        );
        assert!(rows[..n].iter().all(|r| r.chars().count() <= w as usize));
        assert_eq!(rows[..n].join(" "), ST_T_02);
        d.keys(b"1");
        assert_eq!(
            screen(&d.frame(), w as usize, h as usize),
            before,
            "key 1 changed {w} x {h}"
        );
    }
}

/// Greedy wrap at `width` of the words of `text`: what the body rows must be.
fn greedy(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match out.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.to_owned()),
        }
    }
    out
}

#[test]
fn ms_w1t_wrap_body() {
    // A practice (the approval route): seed C's passphrase screen, at its first line.
    let mut d = Driver::practice("one-seed");
    d.enter_until("It is not shown:", 20);
    let rows = d.rows();
    let start = rows
        .iter()
        .position(|r| r.starts_with("passphrase. Only Bob types it;"))
        .unwrap();
    let expected = greedy(
        "passphrase. Only Bob types it; Bob will need it to sign and to check this seed's plate. Empty means none. It is not shown:",
        50,
    );
    assert_eq!(rows[start..start + expected.len()], expected);
    let b = body(&screen(&d.frame(), 80, 24), 24);
    assert!(b.iter().all(|row| row.chars().count() <= 53));

    // ST-PL-17 on the case full-2 (root 1 drawn by hand-checkable dice: 119 rolls, root 1's 237
    // bits end in roll 119's first bit), at root 1's words screen.
    let mut d = Driver::practice("full-2");
    d.enter_until("word 24:", 200);
    let b = body(&screen(&d.frame(), 80, 24), 24);
    let i = b
        .iter()
        .position(|r| r.starts_with("word 24: "))
        .expect("word 24 line");
    // `word 24: <11 bits> from rolls 118-119 and the checksum` (56 columns),
    // greedy at 52: `and the` ends row 1 (47 columns), row 2 is the indent then
    // `checksum`.
    let bits = b[i].get(9..20).unwrap_or("");
    assert!(
        bits.len() == 11 && bits.chars().all(|c| c == '0' || c == '1'),
        "word 24 bits: {:?}",
        b[i]
    );
    assert_eq!(b[i], format!("word 24: {bits} from rolls 118-119 and the"));
    assert_eq!(b[i + 1], "    checksum", "continuation of word 24");
    // Every other ST-PL-17 line fits 50 columns and is one row; the four-word
    // lines and ms1 lines are not re-wrapped: the only row indented 4 spaces is
    // word 24's continuation.
    let cont: Vec<&String> = b.iter().filter(|r| r.starts_with("    ")).collect();
    assert_eq!(cont, vec!["    checksum"], "rows indented 4 spaces");
    assert!(b.iter().all(|r| r.chars().count() <= 50));
}

#[test]
fn ms_w1t_scroll_hint() {
    // A body taller than the pane: root 1's words screen of the case full-2 drawn by dice (no
    // input line there: it opens at its last rows all the same).
    let mut d = Driver::practice("full-2");
    d.enter_until("word 24:", 200);
    let rows = screen(&d.frame(), 80, 24);
    assert_eq!(
        rows[23],
        "Enter  Continue   Esc  Steps   Ctrl-G  Glossary   Ctrl-Q  Quit    PgUp/PgDn"
    );
    let first = body(&rows, 24);
    // The practice's hint block takes the rows below its divider: the pane is `h` rows tall.
    let h = first.len();
    // It opens at its last rows: PgDn changes nothing.
    d.keys(b"\x1b[6~");
    assert_eq!(
        body(&screen(&d.frame(), 80, 24), 24),
        first,
        "the screen did not open at its last rows"
    );
    // PgUp moves it by its height less one row: the first row shown before is the last row
    // shown after.
    d.keys(b"\x1b[5~");
    let after = body(&screen(&d.frame(), 80, 24), 24);
    assert_ne!(after, first, "PgUp changed nothing");
    assert_eq!(
        after[h - 1],
        first[0],
        "PgUp did not move by {} rows",
        h - 1
    );
    // PgDn then shows the last rows again.
    d.keys(b"\x1b[6~");
    assert_eq!(body(&screen(&d.frame(), 80, 24), 24), first, "PgDn");

    // A body of at most the pane's rows: the case's `Start`. No ST-T-05; the cursor is shown at
    // the input line, the row below ST-UI-01.
    let d = Driver::practice("one-seed");
    let f = d.frame();
    let rows = screen(&f, 80, 24);
    assert_eq!(rows[23], ST_T_03);
    let ui = rows
        .iter()
        .position(|r| r.contains("press Enter to go on"))
        .expect("ST-UI-01");
    assert!(
        f.ends_with(&format!("\u{1b}[{};24H\u{1b}[?25h", ui + 3)),
        "the cursor is not at the input line: {:?}",
        &f[f.len().saturating_sub(20)..]
    );
}

#[test]
fn ms_w1t_keys_parser() {
    assert_eq!(keys::parse(b"\x1b", 60), (vec![Key::Esc], 1));
    assert_eq!(
        keys::parse(b"\x1b", 0),
        (vec![], 0),
        "Esc read before its 50 ms"
    );
    assert_eq!(keys::parse(b"\x1b[A", 0), (vec![Key::Up], 3));
    assert_eq!(keys::parse(b"\x1b[5~", 0), (vec![Key::PgUp], 4));
    assert_eq!(keys::parse(b"\x11", 0), (vec![Key::CtrlQ], 1));
    assert_eq!(keys::parse(b"\x03", 0), (vec![Key::CtrlC], 1));
    assert_eq!(keys::parse(b"\x07", 0), (vec![Key::CtrlG], 1));
    assert_eq!(
        keys::parse(b"\x1b[99~", 0),
        (vec![], 5),
        "an unknown sequence is dropped"
    );
}

#[test]
fn ms_w1t_frame_zeroizing() {
    fn is_frame(_: &Zeroizing<String>) {}
    fn is_line(_: &BodyLine) {}
    fn is_input(_: &Zeroizing<Vec<u8>>) {}
    let line: BodyLine = Zeroizing::new(String::new());
    let input: Input = Zeroizing::new(Vec::new());
    is_line(&line);
    is_input(&input);
    let f = tui::frame(&Model::default(), 80, 24);
    is_frame(&f);
    let w = std::any::type_name::<Fd2Writer>();
    for bad in ["BufWriter", "LineWriter", "Stderr"] {
        assert!(!w.contains(bad), "{w}");
    }
}

const ST_T_09: &str = "y: yes  n or Esc: no";
const ST_T_10: &str = "Up/Down, PgUp/PgDn: scroll  Esc: close";

/// §T13.3: Ctrl-G at ST-M-01 (body: ST-NAME-02, ST-M-01) shows ST-G-03, then the entries
/// whose terms the body holds in §T13.2's order, an empty line, then the rest from `card`;
/// Esc leaves the screen as it was.
#[test]
fn ms_w1t_glossary_overlay() {
    let mut d = Driver::practice("one-seed");
    d.size(120, 60);
    d.enter_until("how are this seed's random bits drawn?", 20);
    let before = d.frame().to_string();
    d.ctrl_g();
    let rows = d.rows();
    let text = rows.join("\n");
    assert!(
        rows[..2]
            .join(" ")
            .starts_with("What the words on this screen mean, then the rest (Esc closes):"),
        "{text}"
    );
    let pos = |t: &str| {
        rows.iter()
            .position(|r| r.starts_with(&format!("{t}: ")))
            .unwrap_or_else(|| panic!("no entry {t}: {text}"))
    };
    let first = [
        "seed",
        "drawn",
        "hand-checkable",
        "hashed",
        "coins",
        "pills",
    ]
    .map(pos);
    assert!(first.windows(2).all(|w| w[0] < w[1]), "{text}");
    let card = pos("card");
    assert!(card > first[5], "card after pills: {text}");
    assert!(
        rows[first[5]..card].iter().any(String::is_empty),
        "an empty line between the groups: {text}"
    );
    d.esc();
    assert_eq!(d.frame().to_string(), before, "the screen is as it was");
}

/// §T4's last paragraph: row 24 holds ST-T-09 while the quit question shows, ST-T-03 after
/// `n`, ST-T-10 while the glossary shows, ST-T-03 after Esc.
#[test]
fn ms_w1t_x_overlay_key_lines() {
    let mut d = Driver::practice("one-seed");
    d.enter_until("It is not shown:", 20);
    d.keys(b"\x11");
    assert!(d.key_line().starts_with(ST_T_09), "{}", d.rows_text());
    d.keys(b"n");
    assert!(d.key_line().starts_with(ST_T_03), "{}", d.rows_text());
    d.ctrl_g();
    assert!(d.key_line().starts_with(ST_T_10), "{}", d.rows_text());
    d.esc();
    assert!(d.key_line().starts_with(ST_T_03), "{}", d.rows_text());
}
