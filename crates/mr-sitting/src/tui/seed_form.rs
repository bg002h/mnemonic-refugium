//! Focused seed input and backup verification. Esc opens the full step list.
use super::{Model, model::wrap};
use crate::steps::Id;
use std::fmt::Write;
use zeroize::Zeroizing;

/// Presentation data only. The session retains ownership of seed bytes.
pub struct SeedForm {
    pub title: String,
    pub instruction: String,
    pub notice: String,
}

impl SeedForm {
    pub fn frame(&self, m: &Model, w: u16, h: u16, seed_rows: &[usize]) -> Zeroizing<String> {
        let w = usize::from(w);
        let h = usize::from(h);
        let left = 20;
        let x = left + 4;
        let width = (w - x - 2).min(76);
        let mut out = Zeroizing::new(String::with_capacity(w * h * 16 + 4096));
        out.push_str("\x1b[0m\x1b[H\x1b[2J\x1b[?25l");
        let unicode = m.look.unicode;
        let rule = if unicode { '─' } else { '-' };
        let bar = if unicode { '│' } else { '|' };
        chrome(&mut out, m, w, h, Some(&m.people));
        let practice = m.banner.starts_with("PRACTICE");
        let edge_y = h - 1 - m.footer_rows(w as u16).len();
        let mut put = |r, c, s: &str, n, accent| write_at(&mut out, m, r, c, s, n, accent);
        let mut row = 4;
        for line in wrap(&self.title, width, false) {
            put(row, x, &line, width, true);
            row += 1;
        }
        row += 1;
        for line in wrap(&self.instruction, width, false) {
            put(row, x, &line, width, false);
            row += 1;
        }
        row += 1;
        // E-SIT-87: a steel plate's form, where practice fills in nothing.
        let steel = self.instruction.contains("The steel holds no words");
        let label = if self.instruction.contains("CompactSeedQR") {
            "Seed words or ms1 or CompactSeedQR"
        } else if steel {
            "The steel plate's ms1 string"
        } else {
            "Seed words or ms1"
        };
        put(row, x, label, width, true);
        row += 1;
        let edge = |a, b| format!("{a}{}{b}", rule.to_string().repeat(width - 2));
        let corners = if unicode {
            ['┌', '┐', '└', '┘']
        } else {
            ['+'; 4]
        };
        put(row, x, &edge(corners[0], corners[1]), width, false);
        row += 1;
        let help = if practice && !steel {
            "Enter accepts the practice input."
        } else {
            "Finish with an empty line. If the scanner sends Enter, press Enter once more."
        };
        let help_rows = wrap(help, width, false);
        // What was entered is shown as entered (Brian Q3, 2026-12-03 and
        // 2026-12-04): the lines already taken, then the line being typed.
        // Only a passphrase is hidden, and it is never read in this form.
        let inner = width - 4;
        let mut content: Vec<Zeroizing<String>> = Vec::new();
        for l in seed_rows.iter().filter_map(|&row| m.body.get(row)) {
            content.extend(wrap(l, inner, false));
        }
        if let Some(inp) = m.input.as_ref().filter(|_| !m.hidden) {
            let t = Zeroizing::new(String::from_utf8_lossy(inp).into_owned());
            content.extend(wrap(&t, inner, false));
        }
        if content.is_empty() {
            content.push(Zeroizing::new(String::new()));
        }
        // The box grows with the entry, down to the help line; past that
        // it shows the newest rows.
        let room = edge_y.saturating_sub(row + 2 + help_rows.len()).max(1);
        let shown = &content[content.len().saturating_sub(room)..];
        for line in shown {
            put(row, x, &bar.to_string(), 1, false);
            put(row, x + width - 1, &bar.to_string(), 1, false);
            put(row, x + 2, line, inner, false);
            row += 1;
        }
        let cursor = row - 1;
        let cursor_col = x + 2 + shown.last().map_or(0, |l| l.chars().count());
        put(row, x, &edge(corners[2], corners[3]), width, false);
        row += 2;
        for line in help_rows {
            put(row, x, &line, width, false);
            row += 1;
        }
        row += 1;
        for line in wrap(&self.notice, width, false) {
            if row >= edge_y {
                break;
            }
            put(row, x, &line, width, false);
            row += 1;
        }
        put(
            h,
            2,
            if m.verify {
                "Enter  Submit line      Ctrl-C  Quit"
            } else {
                "Esc  All steps      Ctrl-G  Glossary      Ctrl-Q  Quit"
            },
            w - 2,
            false,
        );
        if m.input.is_some() {
            let _ = write!(out, "\x1b[{cursor};{cursor_col}H\x1b[?25h");
        }
        out
    }
}

/// A stable task title stays visible while the working area scrolls.
pub(super) fn task_heading(out: &mut String, m: &Model, w: usize, spacious: bool) {
    let current = m.steps.iter().rfind(|r| r.cur);
    let title = m.task_title.unwrap_or_else(|| match current.map(|r| r.id) {
        Some(Id::Start) => "Prepare for the sitting",
        Some(Id::RBits(_) | Id::KBits(_)) => "Collect randomness",
        Some(Id::RPass(_) | Id::KPass(_) | Id::BPass(_)) => "Set the passphrase",
        Some(Id::Root(_)) => "Create the root seed",
        Some(Id::Key(_)) => "Prepare the wallet seed",
        Some(Id::Brought(_) | Id::BWords(_)) => "Enter a seed",
        Some(Id::Hot) => "Prepare the phone wallet",
        Some(Id::PlateRoot(_) | Id::PlateKey(_) | Id::PlateHot) => "Check the backup plate",
        Some(Id::WordsKey(_) | Id::WordsHot) => "Check the seed words",
        Some(Id::HandBack) => "Hand back to the wallet",
        Some(Id::Wallet) => "Check the wallet",
        Some(Id::Backups) => "Make and check every backup",
        Some(Id::Who) => "Who can recover what",
        Some(Id::PlatesPw) => "Protect the plate bundle",
        Some(Id::SteelPlates) => "Prepare the steel plates",
        Some(Id::End) => "Finish the sitting",
        None if m.verify => "Verify a backup plate",
        None => "Sitting",
    });
    if spacious {
        write_at(out, m, 4, 24, title, w - 25, true);
    } else {
        // A live plan and its network occupy row 1. A practice banner occupies
        // row 2. Use the other row so long prompts keep their full viewport.
        let row = if m.banner.starts_with("PRACTICE") {
            1
        } else {
            2
        };
        write_at(out, m, row, 24, title, w - 25, true);
    }
}

/// Shared sitting header, stage list and practice footer. The caller paints the body.
pub(super) fn chrome(out: &mut String, m: &Model, w: usize, h: usize, people: Option<&[String]>) {
    let detailed = people.is_none();
    let left = if detailed { 25 } else { 20 };
    let unicode = m.look.unicode;
    let rule = if unicode { '─' } else { '-' };
    let bar = if unicode { '│' } else { '|' };
    header(out, m.look, if m.verify { "VERIFY" } else { "SITTING" }, w);
    let mut put = |r, c, s: &str, n, accent| write_at(out, m, r, c, s, n, accent);
    let short = m.banner.strip_prefix("mr-sitting: ").unwrap_or(&m.banner);
    let header = short
        .strip_suffix(" on signet")
        .map(|plan| format!("{plan}   SIGNET / TEST"));
    let banner = header.as_deref().unwrap_or(short);
    let len = banner.chars().count().min(w - 25);
    if !m.banner.starts_with("PRACTICE") {
        put(1, w - len, banner, len, true);
    }
    let horizontal = rule.to_string().repeat(w);
    if m.banner.starts_with("PRACTICE") {
        put(2, 1, &m.banner, w, true);
    } else {
        put(2, 1, &horizontal, w, false);
    }
    let footer = m.footer_rows(w as u16);
    let edge_y = h - 1 - footer.len();
    put(edge_y, 1, &horizontal, w, false);
    for y in 3..edge_y {
        put(y, left + 1, &bar.to_string(), 1, false);
    }
    if detailed {
        let chosen = m
            .chosen
            .or_else(|| m.steps.iter().position(|s| s.cur))
            .unwrap_or(0);
        let room = edge_y - 3;
        let first = (chosen + 1).saturating_sub(room);
        for (row, step) in m.steps.iter().enumerate().skip(first).take(room) {
            let indent = if step.sub { "  " } else { "" };
            let text = format!("{} {indent}{}", step.mark, step.label);
            let _ = write!(out, "\x1b[{};2H", 3 + row - first);
            if m.chosen == Some(row) {
                out.push_str("\x1b[7m");
            }
            if m.look.color {
                out.push_str(if step.cur || m.chosen == Some(row) {
                    "\x1b[1;36m"
                } else {
                    match step.mark {
                        '+' => "\x1b[2m",
                        '!' | '=' => "\x1b[31m",
                        _ => "",
                    }
                });
            }
            out.extend(text.chars().take(24));
            out.extend(std::iter::repeat_n(
                ' ',
                24usize.saturating_sub(text.chars().count()),
            ));
            out.push_str("\x1b[0m");
        }
    } else {
        put(
            4,
            2,
            if m.verify { "PLATE CHECK" } else { "SITTING" },
            left - 2,
            true,
        );
        let stages: Vec<_> = m.steps.iter().filter(|r| !r.sub).collect();
        let active = stages
            .iter()
            .position(|r| r.mark == '>' || r.cur)
            .unwrap_or(0);
        let room = edge_y - 6;
        let start = (active + 1).saturating_sub(room);
        for (i, r) in stages.iter().skip(start).take(room).enumerate() {
            let label = match r.id {
                Id::Brought(k) => people.and_then(|p| p.get(k)).map(|p| format!("{p} seed")),
                Id::PlateKey(k) => people.and_then(|p| p.get(k)).map(|p| format!("Check {p}")),
                Id::End => Some("Finish".into()),
                _ => None,
            };
            let marker = match (r.mark, unicode) {
                ('>', true) => '›',
                ('+', true) => '✓',
                (other, _) => other,
            };
            put(6 + i, 2, &marker.to_string(), 1, r.mark == '>');
            put(
                6 + i,
                4,
                label.as_deref().unwrap_or(&r.label),
                left - 4,
                r.mark == '>',
            );
        }
    }
    let mut put = |r, c, s: &str, n, accent| write_at(out, m, r, c, s, n, accent);
    let foot_start = edge_y + 1;
    for (i, line) in footer.iter().enumerate() {
        put(foot_start + i, 1, line, w, false);
    }
}

fn write_at(
    out: &mut String,
    m: &Model,
    row: usize,
    col: usize,
    s: &str,
    limit: usize,
    accent: bool,
) {
    let _ = write!(out, "\x1b[{row};{col}H");
    if accent && m.look.color {
        out.push_str("\x1b[1;36m");
    }
    out.extend(
        s.chars()
            .take(limit)
            .map(|c| if c.is_control() { ' ' } else { c }),
    );
    if accent {
        out.push_str("\x1b[0m");
    }
}

/// Identifies every terminal workspace, including full-width QR views.
pub(super) fn header(out: &mut String, look: super::Look, section: &str, width: usize) {
    out.push_str("\x1b[1;2H");
    if look.color {
        out.push_str("\x1b[1;36m");
    }
    let title = format!("REFUGIUM  /  {section}");
    out.extend(title.chars().take(width.saturating_sub(2)));
    let version = crate::version();
    if width >= title.chars().count() + version.len() + 5 {
        let _ = write!(out, "\x1b[1;{}H{version}", width - version.len());
    }
    out.push_str("\x1b[0m");
}

#[test]
fn seed_form_respects_hidden_input() {
    let form = SeedForm {
        title: "Check".into(),
        instruction: "Test".into(),
        notice: String::new(),
    };
    let mut model = Model {
        input: Some(Zeroizing::new(b"fixture-marker".to_vec())),
        ..Model::default()
    };
    assert!(form.frame(&model, 100, 30, &[]).contains("fixture-marker"));
    model.hidden = true;
    assert!(!form.frame(&model, 100, 30, &[]).contains("fixture-marker"));
}
