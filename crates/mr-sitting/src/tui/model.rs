//! The screen model `tui::frame` draws (spec §T3, §T2, §T3.4).

use zeroize::Zeroizing;

/// A body line that may hold words, an ms1 string, draws or a typed plate.
pub type BodyLine = Zeroizing<String>;

/// A body line (and each row it wraps to) that starts with this is drawn in
/// reverse video across the body's width (ST-END-05, §T9.5).
pub const REV: char = '\u{1}';
/// Row markers (§T3.5 r2): a laid-out row that starts with one of these is drawn dim, bold, as
/// a choice row (its `[k]` key cap in the selection colour) or as the selected choice row.
pub const GOOD: char = '\u{e}';
pub const BAD: char = '\u{f}';
const DIM: char = '\u{2}';
const BOLD: char = '\u{3}';
const CAP: char = '\u{4}';
const SEL: char = '\u{5}';
/// Columns of white space inside the right pane, each side (§T3.5 r2 R1).
/// One, not two: at 80 columns the base's own lines (the four-word rows 50, an ms1 row 49 columns)
/// must stay on one row each, and they need the 50 columns the pane has left.
const PAD: usize = 1;

/// A control character drawn as a space: untrusted text cannot steer the terminal.
fn inert(c: char) -> char {
    if c.is_control() { ' ' } else { c }
}

/// `line` without the row markers it starts with.
pub fn bare(line: &str) -> &str {
    line.trim_start_matches([REV, DIM, BOLD, CAP, SEL, GOOD, BAD])
}

/// One choice of a choice list (§T3.5 r2 R2).
struct Choice {
    key: char,
    label: String,
    hint: String,
    selected: bool,
}

/// `text` as a choice list: the lead sentence, the choices, the tail (the prompt). The two
/// shapes of the sitting: `lead? 1 label: hint; 2 label; ... Press Enter for 1, or type ...:`
/// and `lead? (y/n) n: label; y: label`. `None` for any other text.
fn choices(text: &str) -> Option<(String, Vec<Choice>, String)> {
    let q = text.find("? ")?;
    let lead = text[..=q].to_owned();
    let rest = &text[q + 2..];
    if let Some(yn) = rest.strip_prefix("(y/n) ") {
        let mut out = Vec::new();
        for it in yn.split("; ") {
            let mut cs = it.chars();
            let key = cs.next().filter(char::is_ascii_lowercase)?;
            let label = it.strip_prefix(key)?.strip_prefix(": ")?;
            out.push(Choice {
                key,
                label: label.to_owned(),
                hint: String::new(),
                selected: false,
            });
        }
        return (out.len() >= 2).then(|| (lead, out, "(y/n)".to_owned()));
    }
    let p = rest.find(". Press ")?;
    let tail = rest[p + 2..].to_owned();
    let mut out = Vec::new();
    for it in rest[..p].split("; ") {
        let b = it.as_bytes();
        if b.len() < 3 || !b[0].is_ascii_digit() || b[1] != b' ' {
            return None;
        }
        let body = &it[2..];
        let (label, hint) = body.split_once(": ").unwrap_or((body, ""));
        out.push(Choice {
            key: char::from(b[0]),
            label: label.to_owned(),
            hint: hint.to_owned(),
            selected: label.contains("(selected)"),
        });
    }
    (out.len() >= 3).then_some((lead, out, tail))
}
/// The input line (§T2 (c)).
pub type Input = Zeroizing<Vec<u8>>;

/// ST-T-02.
const ST_T_02: &str = "make this window at least 80 columns wide and 24 rows high: the sitting shows again when it is";
/// ST-T-03.
const ST_T_03: &str = "Enter  Continue    Esc  All steps    Ctrl-G  Glossary    Ctrl-Q  Quit";
/// ST-T-05.
const ST_T_05: &str = "    PgUp/PgDn";
/// The body starts at column 28 (§T3.3 item 5): 27 columns before it.
const BODY_AT: usize = 27;

/// One row of the step list (§T5.1): its mark (ST-T-22), label, and whether it
/// is a sub-step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
    pub mark: char,
    pub label: String,
    pub sub: bool,
    pub id: crate::steps::Id,
    /// Where Enter on this row goes (§T5.2), `None`: ST-T-07.
    pub go: Option<crate::steps::Id>,
    /// The current step or sub-step (whatever its mark).
    pub cur: bool,
    /// Locked while the hand-back waits for a result (§T5.3): Enter shows ST-T-13.
    pub locked: bool,
    /// Locked because the seeds are wiped: Enter shows ST-T-27.
    pub shut: bool,
    /// K7.6: Enter on this row first asks to erase the device (ST-SH-21).
    pub erase: bool,
    /// K7.6: Enter on this (current) row drops a pending going back instead of returning.
    pub drops: bool,
}

/// How the frame is drawn (§T3.5): box-drawing or ASCII frame characters, colour or monochrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Colour sequences (palette of §T3.5) are written.
    pub color: bool,
    /// The frame uses box-drawing characters (else `+ - |`).
    pub unicode: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            color: true,
            unicode: true,
        }
    }
}

impl Look {
    /// From the environment values: the locale (`LC_ALL`, else `LC_CTYPE`, else `LANG`;
    /// the first one that is set and not empty must name UTF-8), `NO_COLOR` (set and
    /// not empty: monochrome) and `TERM` (`dumb`: monochrome).
    pub fn from_vars(
        lc_all: Option<&str>,
        lc_ctype: Option<&str>,
        lang: Option<&str>,
        no_color: Option<&str>,
        term: Option<&str>,
    ) -> Look {
        let loc = [lc_all, lc_ctype, lang]
            .into_iter()
            .flatten()
            .find(|v| !v.is_empty())
            .map(str::to_ascii_lowercase);
        let unicode = loc.is_some_and(|l| l.contains("utf-8") || l.contains("utf8"));
        let color = no_color.is_none_or(str::is_empty) && term != Some("dumb");
        Look { color, unicode }
    }

    /// [`Look::from_vars`] on the process environment.
    pub fn from_env() -> Look {
        let get = |k: &str| std::env::var(k).ok();
        Look::from_vars(
            get("LC_ALL").as_deref(),
            get("LC_CTYPE").as_deref(),
            get("LANG").as_deref(),
            get("NO_COLOR").as_deref(),
            get("TERM").as_deref(),
        )
    }
}

/// What one redraw shows.
#[derive(Default)]
pub struct Model {
    pub verify: bool,
    pub people: Vec<String>,
    pub entry_field: bool,
    pub task_title: Option<&'static str>,
    /// How the frame is drawn (§T3.5).
    pub look: Look,
    /// The overlay box's title (§T3.3 item 7).
    pub overlay_title: String,
    /// The overlay box's key row, inside the box (§T3.3 item 7).
    pub overlay_keys: String,
    /// The overlay is a warning: its border is red (§T3.5).
    pub overlay_warn: bool,
    /// ST-T-01; empty: no banner row text.
    pub banner: String,
    /// The practice footer's text (§T3.3 item 6; ST-PF-…), practice only.
    pub footer: Option<String>,
    /// The step list's rows.
    pub steps: Vec<StepRow>,
    /// The row chosen while the list has the focus.
    pub chosen: Option<usize>,
    pub body: Vec<BodyLine>,
    /// The first body line is the screen's name: drawn bold (§T3.5 r2 R3).
    pub heading: bool,
    /// Parallel to `body` where set: the line wraps with a 4-space hanging
    /// indent (ST-PL-17's lines, §T3.3 item 5).
    pub hang: Vec<bool>,
    pub input: Option<Input>,
    /// The input is not shown as it is typed.
    pub hidden: bool,
    /// Rows the body is scrolled back from its last rows.
    pub scroll: usize,
    /// The key line in place of ST-T-03 (ST-T-04, ST-T-07, ST-T-10, §T4).
    pub key_line: Option<String>,
    /// An overlay's rows (the glossary, §T13.3), drawn over the body region.
    pub overlay: Option<Vec<String>>,
    /// Rows the overlay is scrolled from its first row.
    pub overlay_scroll: usize,
}

impl Model {
    /// Rows of the body region at `h` rows (rows 3 to h-2, no practice footer: the top
    /// edge of the panes is row 2, the bottom edge row h-1, the key line row h).
    pub fn body_rows(h: u16) -> usize {
        usize::from(h).saturating_sub(4)
    }

    /// The right pane's inside width at `w` columns (§T3.3 item 5).
    pub fn body_w(w: u16) -> usize {
        usize::from(w).saturating_sub(BODY_AT + 1).max(1)
    }

    /// The text's width at `w` columns: the pane's inside less the padding each side (§T3.5 r2 R1).
    pub fn text_w(w: u16) -> usize {
        Self::body_w(w).saturating_sub(2 * PAD).max(1)
    }

    /// The overlay box's width and its text width at `w` columns (§T3.3 item 7).
    pub fn overlay_geom(w: u16) -> (usize, usize) {
        let box_w = Self::body_w(w).saturating_sub(4).clamp(8, 64);
        (box_w, box_w - 4)
    }

    /// The text rows an overlay box shows at most at `w` x `h` (its edges and key row off).
    pub fn overlay_rows(&self, w: u16, h: u16) -> usize {
        self.body_rows_m(w, h).saturating_sub(3).max(1)
    }

    /// The practice footer's wrapped rows at `w`, at most 5 (§T3.3 item 6).
    pub fn footer_rows(&self, w: u16) -> Vec<Zeroizing<String>> {
        match &self.footer {
            Some(t) => wrap(t, usize::from(w).max(1), false)
                .into_iter()
                .take(5)
                .collect(),
            None => Vec::new(),
        }
    }

    /// Rows of the body region at `w` x `h`, the practice footer taken off.
    pub fn body_rows_m(&self, w: u16, h: u16) -> usize {
        self.visible_rows(
            Self::body_rows(h).saturating_sub(self.footer_rows(w).len()),
            self.total_rows(w),
        )
    }

    fn visible_rows(&self, available: usize, total: usize) -> usize {
        if self.chosen.is_none() && self.overlay.is_none() && total.saturating_add(3) <= available {
            available - 3
        } else {
            available
        }
    }

    /// Whether a terminal of `w` x `h` is too small (§T3.2).
    pub fn too_small(w: u16, h: u16) -> bool {
        w < 80 || h < 24
    }

    /// The wrapped rows of the body then the input line, and the input's own
    /// first row index.
    fn rows(&self, w: u16) -> (Vec<Zeroizing<String>>, Option<usize>) {
        let width = Self::text_w(w);
        let mut out: Vec<Zeroizing<String>> = Vec::new();
        // `text` wrapped to the width, each row led by `mark` when there is one.
        let put = |out: &mut Vec<Zeroizing<String>>, mark: Option<char>, text: &str, hang: bool| {
            for r in wrap(text, width, hang) {
                match mark {
                    Some(m) => {
                        let mut row = Zeroizing::new(String::with_capacity(r.len() + 4));
                        row.push(m);
                        row.push_str(&r);
                        out.push(row);
                    }
                    None => out.push(r),
                }
            }
        };
        let blank = |out: &mut Vec<Zeroizing<String>>| {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(Zeroizing::new(String::new()));
            }
        };
        for (i, l) in self.body.iter().enumerate() {
            let hang = self.hang.get(i).copied().unwrap_or(false);
            if let Some(mark) = l.chars().next().filter(|c| [REV, GOOD, BAD].contains(c)) {
                put(&mut out, Some(mark), &l[mark.len_utf8()..], hang);
            } else if i == 0 && self.heading {
                put(&mut out, Some(BOLD), l, hang);
            } else if let Some((lead, items, tail)) = choices(l) {
                put(&mut out, None, &lead, false);
                blank(&mut out);
                for c in &items {
                    let mark = if c.selected { SEL } else { CAP };
                    put(
                        &mut out,
                        Some(mark),
                        &format!("[{}] {}", c.key, c.label),
                        true,
                    );
                    if !c.hint.is_empty() {
                        put(&mut out, Some(DIM), &format!("    {}", c.hint), true);
                    }
                }
                blank(&mut out);
                put(&mut out, Some(DIM), &tail, false);
            } else {
                put(&mut out, None, l, hang);
            }
        }
        let mut at = None;
        if let Some(inp) = &self.input {
            // A blank row between the body and its prompt's input line (§T3.5 r2 R1).
            blank(&mut out);
            at = Some(out.len());
            if self.hidden || inp.is_empty() {
                out.push(Zeroizing::new(String::new()));
            } else {
                let t = Zeroizing::new(String::from_utf8_lossy(inp).into_owned());
                out.extend(pieces(&t, width));
            }
        }

        (out, at)
    }

    /// The scroll the overlay may show at `w` x `h`.
    pub fn overlay_max(&self, w: u16, h: u16) -> usize {
        let width = Self::overlay_geom(w).1;
        let rows: usize = self
            .overlay
            .iter()
            .flatten()
            .map(|l| wrap(l, width, false).len())
            .sum();
        rows.saturating_sub(self.overlay_rows(w, h))
    }

    /// How many rows the body (its texts and input line) takes at `w`.
    pub fn total_rows(&self, w: u16) -> usize {
        self.rows(w).0.len()
    }

    /// The scroll the body may show at `w` x `h`.
    pub fn max_scroll(&self, w: u16, h: u16) -> usize {
        self.total_rows(w).saturating_sub(self.body_rows_m(w, h))
    }
}

/// A row buffer sized for `width` characters of up to four bytes each, so it
/// never reallocates (a reallocation would free its old bytes unwiped).
fn row_buf(width: usize) -> Zeroizing<String> {
    Zeroizing::new(String::with_capacity(width * 4 + 8))
}

/// `s` cut into pieces of `width` characters (an empty string is one piece),
/// each in a buffer that is wiped on drop.
fn pieces(s: &str, width: usize) -> Vec<Zeroizing<String>> {
    let width = width.max(1);
    let mut out = vec![row_buf(width)];
    let mut n = 0usize;
    for c in s.chars() {
        if n == width {
            out.push(row_buf(width));
            n = 0;
        }
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
        n += 1;
    }
    out
}

/// `line` wrapped at spaces to `width` columns; a word longer than the width is
/// cut into pieces of the width. A line that fits is left as it is. With
/// `hang`, each continuation row is indented 4 spaces (the indent counts in
/// the row's width). Every row is a `Zeroizing` buffer (§T3.5 R4).
pub fn wrap(line: &str, width: usize, hang: bool) -> Vec<Zeroizing<String>> {
    if line.chars().count() <= width {
        return vec![Zeroizing::new(line.to_owned())];
    }
    let indent = if hang { 4 } else { 0 };
    let mut rows: Vec<Zeroizing<String>> = Vec::new();
    let mut cur = row_buf(line.chars().count().min(width));
    let mut len = 0usize;
    let mut fresh = true;
    for word in line.split(' ') {
        let wl = word.chars().count();
        if !fresh && len + 1 + wl <= width {
            cur.push(' ');
            cur.push_str(word);
            len += 1 + wl;
            continue;
        }
        if !fresh {
            rows.push(std::mem::replace(&mut cur, row_buf(width)));
        }
        // A continuation row starts with the indent.
        let lead = if rows.is_empty() { 0 } else { indent };
        cur.extend(std::iter::repeat_n(' ', lead));
        len = lead;
        let mut ps = pieces(word, width - lead).into_iter().peekable();
        while let Some(p) = ps.next() {
            cur.push_str(&p);
            len += p.chars().count();
            if ps.peek().is_some() {
                rows.push(std::mem::replace(&mut cur, row_buf(width)));
                cur.extend(std::iter::repeat_n(' ', indent));
                len = indent;
            }
        }
        fresh = false;
    }
    rows.push(cur);
    rows
}

/// The fd-2 writer (§T2 (d)): `write(2)` from the frame's own bytes.
pub struct Fd2Writer;

impl Fd2Writer {
    pub fn write_frame(&self, frame: &Zeroizing<String>) -> bool {
        let mut b: &[u8] = frame.as_bytes();
        while !b.is_empty() {
            // Never retry a partial or interrupted frame once emergency
            // restoration starts. The emergency path must not wait for us.
            if crate::wipe::emergency_in_progress() {
                return false;
            }
            // SAFETY: writes from a valid slice to fd 2.
            let n = unsafe { libc::write(2, b.as_ptr().cast(), b.len()) };
            if n > 0 {
                b = &b[n as usize..];
            } else if n < 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
                continue;
            } else {
                return false;
            }
        }
        true
    }
}

/// `text` in the SGR `codes` (`;`-joined), reset after; as it is when there are no codes
/// or the look is monochrome (§T3.5).
fn sty(look: Look, codes: &str, text: &str) -> String {
    if look.color && !codes.is_empty() {
        format!("\x1b[{codes}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

/// The key line with each key (the words before `: `, at most three) cyan and bold; the
/// visible text is `key` as it is (§T3.5). A message is not styled.
fn key_text(look: Look, key: &str) -> String {
    if !look.color {
        return key.to_owned();
    }
    key.split("  ")
        .map(|seg| match seg.split_once(": ") {
            Some((k, d)) if !k.is_empty() && k.split(' ').count() <= 3 => {
                format!("\x1b[1;36m{k}\x1b[0m: {d}")
            }
            _ => seg.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("  ")
}

/// The frame characters (§T3.3 item 2): box-drawing, or `+ - |` when the locale is not UTF-8.
struct Glyphs {
    tl: char,
    tr: char,
    bl: char,
    br: char,
    h: char,
    v: char,
}

impl Glyphs {
    fn of(look: Look) -> Glyphs {
        if look.unicode {
            Glyphs {
                tl: '\u{250c}',
                tr: '\u{2510}',
                bl: '\u{2514}',
                br: '\u{2518}',
                h: '\u{2500}',
                v: '\u{2502}',
            }
        } else {
            Glyphs {
                tl: '+',
                tr: '+',
                bl: '+',
                br: '+',
                h: '-',
                v: '|',
            }
        }
    }

    /// A top edge `width` columns wide with ` title ` after the corner (cut to fit).
    fn top(&self, width: usize, title: &str) -> String {
        let mut s = String::from(self.tl);
        let room = width.saturating_sub(2);
        let mut used = 0;
        if !title.is_empty() && room >= 4 {
            let t: String = title.chars().take(room - 2).collect();
            s.push(' ');
            s.push_str(&t);
            s.push(' ');
            used = t.chars().count() + 2;
        }
        s.extend(std::iter::repeat_n(self.h, room - used));
        s.push(self.tr);
        s
    }

    /// A bottom edge `width` columns wide.
    fn bottom(&self, width: usize) -> String {
        let mut s = String::from(self.bl);
        s.extend(std::iter::repeat_n(self.h, width.saturating_sub(2)));
        s.push(self.br);
        s
    }
}

/// The overlay box (§T3.3 item 7), drawn over the body pane at its column: centred in the
/// pane, cleared (every cell of the box written), titled, its text rows scrolled by
/// `overlay_scroll`, its keys on the last row inside.
fn draw_overlay(
    s: &mut Zeroizing<String>,
    model: &Model,
    o: &[String],
    (w, h): (u16, u16),
    nrows: usize,
) {
    let look = model.look;
    let g = Glyphs::of(look);
    let (box_w, text_w) = Model::overlay_geom(w);
    let lines: Vec<Zeroizing<String>> = o.iter().flat_map(|l| wrap(l, text_w, false)).collect();
    let th = lines.len().min(model.overlay_rows(w, h));
    let start = model.overlay_scroll.min(lines.len() - th);
    let box_h = (th + 3).min(nrows);
    let top = 3 + (nrows - box_h) / 2;
    let col = BODY_AT + 1 + (Model::body_w(w) - box_w) / 2;
    let bc = if model.overlay_warn { "1;31" } else { "1;33" };
    let v = sty(look, bc, &g.v.to_string());
    s.push_str(&format!("\x1b[{top};{col}H"));
    s.push_str(&sty(look, bc, &g.top(box_w, &model.overlay_title)));
    for i in 0..th {
        s.push_str(&format!("\x1b[{};{col}H{v} ", top + 1 + i));
        let t = lines.get(start + i).map_or("", |l| l.as_str());
        s.extend(t.chars().take(text_w));
        s.push_str(&" ".repeat(text_w.saturating_sub(t.chars().count())));
        s.push(' ');
        s.push_str(&v);
    }
    // The key row, inside the box.
    let keys: String = model.overlay_keys.chars().take(text_w).collect();
    let keys = format!("{keys}{}", " ".repeat(text_w - keys.chars().count()));
    s.push_str(&format!("\x1b[{};{col}H{v} ", top + 1 + th));
    s.push_str(&sty(look, "1;36", &keys));
    s.push(' ');
    s.push_str(&v);
    s.push_str(&format!("\x1b[{};{col}H", top + 2 + th));
    s.push_str(&sty(look, bc, &g.bottom(box_w)));
}

/// The whole screen for a terminal of `w` columns and `h` rows (§T3.4).
pub fn frame(model: &Model, w: u16, h: u16) -> Zeroizing<String> {
    // Sized once for the whole frame (24 bytes a cell with styling is far
    // more than a frame uses): a frame that grew by reallocation would free
    // its smaller, secret-holding buffers unwiped.
    let mut s = Zeroizing::new(String::with_capacity(
        usize::from(w) * usize::from(h) * 24 + 8192,
    ));
    s.push_str("\x1b[H\x1b[2J");
    if Model::too_small(w, h) {
        // ST-T-02 alone, at row 1, wrapped to the width (§T3.2).
        for (i, r) in wrap(ST_T_02, usize::from(w).max(1), false)
            .iter()
            .take(usize::from(h))
            .enumerate()
        {
            s.push_str(&format!("\x1b[{};1H", i + 1));
            s.push_str(r);
        }
        s.push_str("\x1b[?25l");
        return s;
    }
    let (wu, hu) = (usize::from(w), usize::from(h));
    let look = model.look;
    let bw = Model::body_w(w);
    let tw = Model::text_w(w);
    let compact = model.chosen.is_none();
    let task_view = compact && model.overlay.is_none();
    let body_col = if compact { 23 } else { 28 };
    let (rows, input_at) = model.rows(w);
    let total = rows.len();
    let available = Model::body_rows(h).saturating_sub(model.footer_rows(w).len());
    let nrows = model.visible_rows(available, total);
    let first_row = 3 + available - nrows;
    super::seed_form::chrome(
        &mut s,
        model,
        wu,
        hu,
        compact.then_some(model.people.as_slice()),
    );
    if task_view {
        super::seed_form::task_heading(&mut s, model, wu, first_row == 6);
    }
    let input_at = input_at.filter(|_| task_view);
    let scroll = model.scroll.min(total.saturating_sub(nrows));
    let start = total.saturating_sub(nrows) - scroll;
    for r in 0..if model.overlay.is_some() { 0 } else { nrows } {
        let row_no = r + first_row;
        s.push_str(&format!("\x1b[{row_no};{body_col}H"));
        // Right pane: the body's row, padded to the pane's width.
        match rows.get(start + r) {
            Some(b) => {
                s.extend(std::iter::repeat_n(' ', PAD));
                let t = bare(b);
                let mark = b
                    .chars()
                    .next()
                    .filter(|c| [REV, DIM, BOLD, CAP, SEL, GOOD, BAD].contains(c));
                let fill = tw.saturating_sub(t.chars().count());
                // The row's characters go straight into the frame (§T3.5 D6:
                // no plain copy of a body line): prefix, `extend`, suffix.
                let open = |s: &mut Zeroizing<String>, codes: &str| {
                    if look.color && !codes.is_empty() {
                        s.push_str("\x1b[");
                        s.push_str(codes);
                        s.push('m');
                    }
                };
                let close = |s: &mut Zeroizing<String>, codes: &str| {
                    if look.color && !codes.is_empty() {
                        s.push_str("\x1b[0m");
                    }
                };
                match mark {
                    Some(m @ (GOOD | BAD)) => {
                        s.push_str(if !look.color {
                            "\x1b[1;7m"
                        } else if m == GOOD {
                            "\x1b[1;30;102m"
                        } else {
                            "\x1b[1;30;101m"
                        });
                        s.extend(t.chars().take(tw).map(inert));
                        s.extend(std::iter::repeat_n(' ', fill));
                        s.push_str("\x1b[0m");
                    }
                    Some(REV) | Some(SEL) => {
                        s.push_str("\x1b[7m");
                        if mark == Some(SEL) && look.color {
                            s.push_str("\x1b[1;36m");
                        }
                        s.extend(t.chars().take(tw).map(inert));
                        s.extend(std::iter::repeat_n(' ', fill));
                        s.push_str("\x1b[0m");
                    }
                    Some(CAP) => {
                        // Only the key cap (three characters) is styled.
                        open(&mut s, "1;36");
                        s.extend(t.chars().take(tw.min(3)).map(inert));
                        close(&mut s, "1;33");
                        s.extend(t.chars().skip(3).take(tw.saturating_sub(3)).map(inert));
                        s.extend(std::iter::repeat_n(' ', fill));
                    }
                    Some(m @ (DIM | BOLD)) => {
                        let codes = if m == DIM { "2" } else { "1;36" };
                        open(&mut s, codes);
                        s.extend(t.chars().take(tw).map(inert));
                        close(&mut s, codes);
                        s.extend(std::iter::repeat_n(' ', fill));
                    }
                    _ => {
                        s.extend(t.chars().take(tw).map(inert));
                        s.extend(std::iter::repeat_n(' ', fill));
                    }
                }
                s.extend(std::iter::repeat_n(' ', PAD));
            }
            None => s.push_str(&" ".repeat(bw)),
        }
    }
    if let Some(at) = input_at.filter(|_| task_view && model.entry_field) {
        let glyph = Glyphs::of(look);
        let x = body_col;
        let width = tw + 2;
        for line in start..(start + nrows).min(total + 1) {
            let y = first_row + line - start;
            if line + 1 == at || line == total {
                let edge = if line + 1 == at {
                    glyph.top(width, "")
                } else {
                    glyph.bottom(width)
                };
                s.push_str(&format!("\x1b[{y};{x}H{edge}"));
            } else if line >= at {
                s.push_str(&format!(
                    "\x1b[{y};{x}H{}\x1b[{y};{}H{}",
                    glyph.v,
                    x + width - 1,
                    glyph.v
                ));
            }
        }
    }
    if let Some(o) = &model.overlay {
        draw_overlay(&mut s, model, o, (w, h), nrows);
    }
    // The key line (row H): the keys cyan and bold (§T3.5).
    let mut key = match &model.key_line {
        Some(k) => k.clone(),
        None if model.verify => "Enter: continue  PgUp/PgDn: scroll  Ctrl-C: quit".into(),
        None => String::from(ST_T_03),
    };
    if total > nrows && model.key_line.is_none() && !model.verify {
        if key.len() + ST_T_05.len() > wu {
            key = "Enter  Continue   Esc  Steps   Ctrl-G  Glossary   Ctrl-Q  Quit".into();
        }
        key.push_str(ST_T_05);
    }
    let key: String = key.chars().take(wu).collect();
    s.push_str(&format!("\x1b[{hu};1H{}", key_text(look, &key)));
    let input_col = body_col + PAD;
    // The cursor.
    match input_at {
        Some(at) if at >= start && at < start + nrows && !model.hidden => {
            let last = total - 1;
            let (row, text) = if last >= start && last < start + nrows {
                (last, rows[last].chars().count())
            } else {
                (at, 0)
            };
            s.push_str(&format!(
                "\x1b[{};{}H\x1b[?25h",
                row - start + first_row,
                input_col + text
            ));
        }
        Some(at) if at >= start && at < start + nrows => {
            s.push_str(&format!(
                "\x1b[{};{}H\x1b[?25h",
                at - start + first_row,
                input_col
            ));
        }
        _ => s.push_str("\x1b[?25l"),
    }
    s
}
