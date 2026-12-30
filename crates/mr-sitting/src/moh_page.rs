//! The owner-heir route's full-screen pages (SPEC 3.2 B8, B10, B11): the backup page drawn whole
//! on one screen, the seed's CompactSeedQR screen, and the one-page PDF `p` prints. Nothing
//! here writes a file: a page lives in the sitting's memory.

use crate::page::{QUIET, frame_rows, modules_of};
use crate::tui::Look;
use std::fmt::Write;
use zeroize::Zeroizing;

/// The words' columns: a number of up to two digits, a space, the word, and a gap.
const COL_W: usize = 14;
/// Words in a column (24 words, four columns).
const PER_COL: usize = 6;
/// The window the page needs at least (columns): four word columns and their margin.
pub(crate) const MIN_W: usize = 4 * COL_W + 2;

/// The text B8 shows when the window is too small for the whole page.
pub(crate) const LARGER: &str =
    "Make this window larger: the whole backup page must fit on one screen.";

/// What a page screen returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MohKey {
    /// Enter: go on.
    Enter,
    /// `p`: print the page.
    Print,
    /// B10 and B11: `l`, load later.
    Later,
    /// B10 and B11: `d`, the device shows another fingerprint.
    Device,
    /// B8: the QR on the page swaps between the ms1 QR and the CompactSeedQR.
    Toggle,
}

/// One backup page (B8).
pub(crate) struct Page {
    /// `ROOT 1: OFFLINE COMPUTER ONLY` or `SEED <L>: SIGNING DEVICE ONLY`.
    pub title: String,
    pub ms1: Zeroizing<String>,
    pub words: Zeroizing<String>,
    /// The CompactSeedQR of this entropy is drawn beside the ms1 QR (a seed's page, Words QR on).
    pub compact: Option<Zeroizing<Vec<u8>>>,
    /// `Root 1 fingerprint: <fp>.` on root 1's page.
    pub fingerprint: Option<String>,
    /// `Shows:` lines above the instruction.
    pub shows: Vec<String>,
    pub instruction: String,
    /// `?`.
    pub help: String,
    /// Root 1's roll-to-bit lines (`r` shows them in the page's place).
    pub rolls: Option<Vec<String>>,
    pub print: bool,
    /// The seed's entropy: the CompactSeedQR the page can show in place of the ms1 QR.
    pub entropy: Zeroizing<Vec<u8>>,
    /// The CompactSeedQR is drawn in place of the ms1 QR (the page's toggle key).
    pub alt: bool,
    /// The page takes the toggle key (it does not already draw both QR codes).
    pub toggle: bool,
}

/// One drawn thing.
pub(crate) enum Item {
    Text {
        row: usize,
        col: usize,
        text: Zeroizing<String>,
        bold: bool,
    },
    Qr {
        row: usize,
        col: usize,
        size: usize,
        dark: Zeroizing<Vec<bool>>,
    },
}

/// The page laid out for a window `w` columns wide: its items and the rows it uses.
pub(crate) struct Layout {
    pub items: Vec<Item>,
    pub rows: usize,
}

/// `text` wrapped at `width` columns on word breaks.
pub(crate) fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

fn text(items: &mut Vec<Item>, row: usize, col: usize, s: &str, bold: bool) {
    items.push(Item::Text {
        row,
        col,
        text: Zeroizing::new(s.to_owned()),
        bold,
    });
}

impl Page {
    /// The footer: every key the page takes (W-B8-3).
    pub(crate) fn footer_text(&self) -> String {
        let mut keys = vec!["Enter: check it.", "?: help."];
        if self.toggle {
            keys.push(if self.alt {
                "c: show the ms1 QR instead of the CompactSeedQR."
            } else {
                "c: show the CompactSeedQR instead of the ms1 QR."
            });
        }
        if self.print {
            keys.push("p: print.");
        }
        if self.rolls.is_some() {
            keys.push("r: show how your dice became bits.");
        }
        keys.join(" ")
    }

    /// The page for a window `w` columns wide (`rolls`: the roll lines in the page's place;
    /// `help`: `?`'s text in place of the Shows lines). `None`: a QR does not fit.
    pub(crate) fn layout(&self, w: usize, rolls: bool, help: bool) -> Option<Layout> {
        let mut items: Vec<Item> = Vec::new();
        let mut row = 1;
        text(&mut items, row, 1, &self.title, true);
        row += 2;
        if rolls {
            for l in self.rolls.iter().flatten() {
                for part in wrap_words(l, w.saturating_sub(2).max(10)) {
                    text(&mut items, row, 1, &part, false);
                    row += 1;
                }
            }
            row += 1;
        } else {
            let mut qrs = Vec::new();
            if self.alt && self.compact.is_none() {
                // W-B8-2: the page's one QR is the CompactSeedQR.
                let (s, d) = modules_of(&self.entropy)?;
                qrs.push(("CompactSeedQR", s, d));
            } else {
                let (size1, dark1) = modules_of(self.ms1.as_bytes())?;
                qrs.push(("ms1 QR", size1, dark1));
                if let Some(e) = &self.compact {
                    let (s, d) = modules_of(e)?;
                    qrs.push(("CompactSeedQR", s, d));
                }
            }
            let side = |s: usize| s + 2 * QUIET;
            let beside = qrs.len() == 2 && side(qrs[0].1) + side(qrs[1].1) + 2 <= w;
            let mut col = 1;
            let mut top = row;
            let mut bottom = row;
            for (caption, size, dark) in qrs {
                if !beside && col != 1 {
                    col = 1;
                    top = bottom + 1;
                }
                items.push(Item::Qr {
                    row: top,
                    col,
                    size,
                    dark,
                });
                let qr_rows = side(size).div_ceil(2);
                text(&mut items, top + qr_rows, col, caption, false);
                bottom = bottom.max(top + qr_rows + 1);
                col += side(size) + 2;
            }
            row = bottom + 1;
            let list: Vec<&str> = self.words.split_whitespace().collect();
            for r in 0..PER_COL {
                let mut line = String::new();
                for c in 0..4 {
                    let n = PER_COL * c + r;
                    if let Some(word) = list.get(n) {
                        let _ = write!(line, "{:>2} {:<w2$}", n + 1, word, w2 = COL_W - 3);
                    }
                }
                text(&mut items, row + r, 1, line.trim_end(), false);
            }
            row += PER_COL + 1;
            let groups: Vec<&str> = self
                .ms1
                .as_bytes()
                .chunks(4)
                .map(|c| std::str::from_utf8(c).unwrap_or(""))
                .collect();
            let per_line = (w.saturating_sub(2) + 1) / 5;
            for g in groups.chunks(per_line.max(1)) {
                text(&mut items, row, 1, &g.join(" "), false);
                row += 1;
            }
            if let Some(fp) = &self.fingerprint {
                row += 1;
                text(
                    &mut items,
                    row,
                    1,
                    &format!("Root 1 fingerprint: {fp}."),
                    false,
                );
                row += 1;
            }
            row += 1;
        }
        let width = w.saturating_sub(2).max(10);
        if help {
            for part in wrap_words(&self.help, width) {
                text(&mut items, row, 1, &part, false);
                row += 1;
            }
        } else {
            for line in &self.shows {
                for part in wrap_words(line, width) {
                    text(&mut items, row, 1, &part, false);
                    row += 1;
                }
            }
        }
        for part in wrap_words(&self.instruction, width) {
            text(&mut items, row, 1, &part, true);
            row += 1;
        }
        for part in wrap_words(&self.footer_text(), width) {
            text(&mut items, row, 1, &part, false);
            row += 1;
        }
        Some(Layout {
            items,
            rows: row - 1,
        })
    }

    /// The frame for a window `w` x `h`: the whole page, or only [`LARGER`] when it does not fit.
    pub(crate) fn frame(
        &self,
        look: Look,
        w: usize,
        h: usize,
        rolls: bool,
        help: bool,
    ) -> Zeroizing<String> {
        let mut out = Zeroizing::new(String::with_capacity(8 * w * h + 4096));
        out.push_str("\x1b[0m\x1b[2J\x1b[H");
        let whole = if w >= MIN_W {
            self.layout(w, rolls, help).filter(|l| l.rows <= h)
        } else {
            None
        };
        let Some(layout) = whole else {
            let _ = write!(out, "\x1b[1;1H");
            for (i, part) in wrap_words(LARGER, w.max(10)).iter().enumerate() {
                let _ = write!(out, "\x1b[{};1H{part}", i + 1);
            }
            return out;
        };
        draw(&mut out, look, &layout);
        out
    }

    /// The smallest window (columns, rows) that holds the whole page: the narrowest width, QRs
    /// stacked.
    #[cfg(test)]
    pub(crate) fn min_size(&self) -> (usize, usize) {
        let rows = self
            .layout(MIN_W, false, false)
            .map_or(usize::MAX, |l| l.rows);
        (MIN_W, rows)
    }

    /// The page as a one-page PDF (base-14 Courier text, QR modules as filled squares).
    pub(crate) fn pdf(&self) -> Zeroizing<Vec<u8>> {
        let layout = self.layout(100, false, false).unwrap_or(Layout {
            items: Vec::new(),
            rows: 1,
        });
        pdf_of(&layout)
    }
}

/// One recovery-sheet tile as a one-page PDF: its label and its QR.
pub(crate) fn tile_pdf(label: &str, text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let (size, dark) = modules_of(text.as_bytes())?;
    let side = size + 2 * QUIET;
    let items = vec![
        Item::Text {
            row: 1,
            col: 1,
            text: Zeroizing::new(label.to_owned()),
            bold: true,
        },
        Item::Qr {
            row: 3,
            col: 1,
            size,
            dark,
        },
    ];
    Some(pdf_of(&Layout {
        items,
        rows: 3 + side.div_ceil(2),
    }))
}

/// Draws `layout` with absolute cursor positions.
fn draw(out: &mut String, look: Look, layout: &Layout) {
    for item in &layout.items {
        match item {
            Item::Text {
                row,
                col,
                text,
                bold,
            } => {
                let _ = write!(out, "\x1b[{row};{col}H");
                if *bold {
                    out.push_str(if look.color { "\x1b[1;36m" } else { "\x1b[1m" });
                }
                out.push_str(text);
                if *bold {
                    out.push_str("\x1b[0m");
                }
            }
            Item::Qr {
                row,
                col,
                size,
                dark,
            } => {
                for (i, r) in frame_rows(*size, dark).iter().enumerate() {
                    let _ = write!(
                        out,
                        "\x1b[{};{col}H\x1b[30;107m{}\x1b[0m",
                        row + i,
                        r.as_str()
                    );
                }
            }
        }
    }
}

fn pdf_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            _ => o.push('?'),
        }
    }
    o
}

/// One-page PDF of `layout`: a text cell is 5.4 x 11 points (Courier 9), a QR module 5.4 x 5.5.
fn pdf_of(layout: &Layout) -> Zeroizing<Vec<u8>> {
    const CW: f32 = 5.4;
    const CH: f32 = 11.0;
    let height = (layout.rows as f32 + 3.0) * CH;
    let width = 100.0 * CW + 20.0;
    let mut content = Zeroizing::new(String::new());
    for item in &layout.items {
        match item {
            Item::Text { row, col, text, .. } => {
                let x = 10.0 + (*col as f32 - 1.0) * CW;
                let y = height - (*row as f32 + 0.5) * CH;
                let _ = writeln!(
                    content,
                    "BT /F1 9 Tf {x:.1} {y:.1} Td ({}) Tj ET",
                    pdf_escape(text)
                );
            }
            Item::Qr {
                row,
                col,
                size,
                dark,
            } => {
                let x0 = 10.0 + (*col as f32 - 1.0 + QUIET as f32) * CW;
                let y0 = height - (*row as f32 - 1.0) * CH - (QUIET as f32) * CH / 2.0;
                for my in 0..*size {
                    for mx in 0..*size {
                        if dark[my * size + mx] {
                            let _ = writeln!(
                                content,
                                "{:.1} {:.1} {:.1} {:.1} re f",
                                x0 + mx as f32 * CW,
                                y0 - (my as f32 + 1.0) * CH / 2.0,
                                CW,
                                CH / 2.0
                            );
                        }
                    }
                }
            }
        }
    }
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.0} {height:.0}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content.as_str()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_owned(),
    ];
    let mut pdf = Zeroizing::new(Vec::with_capacity(content.len() + 1024));
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// Stands on every screen that shows a seed for a signing device, before the sentence that says
/// to load it: the device taken for it may hold the only copy of another seed.
pub(crate) const DEVICE_CONDITION: &str =
    "Use a new or empty device, and no other unless its own seed is backed up.";

/// The B10 and B11 screen: a seed's CompactSeedQR drawn large, or its 24 words (`w`).
pub(crate) struct QrScreen {
    pub shows: String,
    pub instruction: String,
    pub help: String,
    pub footer: String,
    pub entropy: Zeroizing<Vec<u8>>,
    pub words: Zeroizing<String>,
}

impl QrScreen {
    /// `tight` leaves out the two blank rows, for a window that is just too low.
    fn layout(&self, w: usize, words: bool, help: bool, tight: bool) -> Option<Layout> {
        let mut items = Vec::new();
        let mut row = 1;
        let width = w.saturating_sub(2).max(10);
        let gap = usize::from(!tight);
        for part in wrap_words(&self.shows, width) {
            text(&mut items, row, 1, &part, false);
            row += 1;
        }
        row += gap;
        if words {
            let list: Vec<&str> = self.words.split_whitespace().collect();
            for r in 0..PER_COL {
                let mut line = String::new();
                for c in 0..4 {
                    let n = PER_COL * c + r;
                    if let Some(word) = list.get(n) {
                        let _ = write!(line, "{:>2} {:<w2$}", n + 1, word, w2 = COL_W - 3);
                    }
                }
                text(&mut items, row + r, 1, line.trim_end(), false);
            }
            row += PER_COL + gap;
        } else {
            let (size, dark) = modules_of(&self.entropy)?;
            let side = size + 2 * QUIET;
            items.push(Item::Qr {
                row,
                col: (w.saturating_sub(side) / 2).max(1),
                size,
                dark,
            });
            row += side.div_ceil(2) + gap;
        }
        let body = if help { &self.help } else { "" };
        for part in wrap_words(body, width) {
            text(&mut items, row, 1, &part, false);
            row += 1;
        }
        for part in wrap_words(DEVICE_CONDITION, width) {
            text(&mut items, row, 1, &part, true);
            row += 1;
        }
        for part in wrap_words(&self.instruction, width) {
            text(&mut items, row, 1, &part, true);
            row += 1;
        }
        for part in wrap_words(&self.footer, width) {
            text(&mut items, row, 1, &part, false);
            row += 1;
        }
        Some(Layout {
            items,
            rows: row - 1,
        })
    }

    /// The frame for a window `w` x `h`; a window too small shows only [`LARGER`]'s kind of line.
    pub(crate) fn frame(
        &self,
        look: Look,
        w: usize,
        h: usize,
        words: bool,
        help: bool,
    ) -> Zeroizing<String> {
        let mut out = Zeroizing::new(String::with_capacity(8 * w * h + 4096));
        out.push_str("\x1b[0m\x1b[2J\x1b[H");
        let fits = |tight| {
            self.layout(w, words, help, tight)
                .filter(|l| l.rows <= h && w >= 30)
        };
        match fits(false).or_else(|| fits(true)) {
            Some(l) => draw(&mut out, look, &l),
            None => {
                let _ = write!(
                    out,
                    "\x1b[1;1HMake this window larger: the whole screen must fit."
                );
            }
        }
        out
    }
}
