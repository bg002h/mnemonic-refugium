//! Full-screen seed pages (E-SIT-85; B8's drawing code, `tui/backup.rs`, is the model): a
//! page holds a title, the seed's CompactSeedQR drawn in half blocks, its 24 words in four
//! numbered columns and one instruction line. [`show`] draws one page and waits for Enter.
//! Phase M4 (the B8 page) reuses [`modules`] and [`frame_rows`] when it lands.

use crate::moh_page::DEVICE_CONDITION;
use crate::tui::keys::Key;
use crate::tui::{Event, Look, Port};
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use std::fmt::Write;
use zeroize::Zeroizing;

/// E-SIT-85: the page's last line.
pub(crate) const LOAD_LINE: &str =
    "Scan the QR with your signing device, or type the 24 words. Then press Enter.";

/// The words' columns: a number of up to two digits, a space, the word, and a gap.
const COL_W: usize = 14;
/// Words in a column (24 words, four columns).
const PER_COL: usize = 6;
/// The quiet zone around a QR, in modules.
pub(crate) const QUIET: usize = 4;

/// How a page ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Closed {
    /// Enter: go on.
    Enter,
    /// Ctrl-C or Ctrl-Q: a typed stop.
    Typed,
    /// The end of input, or a stop signal.
    End,
}

/// The modules of the CompactSeedQR of `entropy`: `size` and a row-major dark map.
pub(crate) fn modules(entropy: &[u8]) -> Option<(usize, Zeroizing<Vec<bool>>)> {
    modules_of(entropy)
}

/// The modules of a binary QR of `entropy` (a CompactSeedQR) or of text bytes (the ms1 QR).
pub(crate) fn modules_of(entropy: &[u8]) -> Option<(usize, Zeroizing<Vec<bool>>)> {
    let capacity = Version::MAX.buffer_len();
    let mut scratch = Zeroizing::new(vec![0u8; capacity]);
    let mut output = Zeroizing::new(vec![0u8; capacity]);
    if entropy.len() > capacity {
        return None;
    }
    scratch[..entropy.len()].copy_from_slice(entropy);
    let code = QrCode::encode_binary(
        &mut scratch,
        entropy.len(),
        &mut output,
        QrCodeEcc::Low,
        Version::MIN,
        Version::MAX,
        None,
        true,
    )
    .ok()?;
    let size = code.size() as usize;
    let mut dark = Zeroizing::new(Vec::with_capacity(size * size));
    for y in 0..size {
        for x in 0..size {
            dark.push(code.get_module(x as i32, y as i32));
        }
    }
    Some((size, dark))
}

/// The half-block rows of a QR with its quiet zone: two module rows to a text row.
pub(crate) fn frame_rows(size: usize, dark: &[bool]) -> Vec<Zeroizing<String>> {
    let side = size + 2 * QUIET;
    let at = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && (x as usize) < size
            && (y as usize) < size
            && dark[y as usize * size + x as usize]
    };
    (0..side.div_ceil(2))
        .map(|row| {
            let mut s = Zeroizing::new(String::with_capacity(side * 3));
            for col in 0..side {
                let x = col as i64 - QUIET as i64;
                let y = 2 * row as i64 - QUIET as i64;
                s.push(match (at(x, y), at(x, y + 1)) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    _ => ' ',
                });
            }
            s
        })
        .collect()
}

/// The columns and rows a page of a QR of `size` modules needs.
fn needed(size: usize) -> (usize, usize) {
    let side = size + 2 * QUIET;
    // title, blank, the QR, blank, the words, the condition, the instruction line
    (
        (side + 2).max(4 * COL_W + 2).max(LOAD_LINE.len() + 2),
        side.div_ceil(2) + 3 + PER_COL + 2,
    )
}

/// The page of seed `letter`: the whole frame for a window of `w` x `h`; only a resize line
/// when the window is too small for the whole page (as B8 does).
pub(crate) fn frame(
    look: Look,
    letter: char,
    words: &str,
    entropy: &[u8],
    w: usize,
    h: usize,
) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(8 * w * h + 4096));
    out.push_str("\x1b[0m\x1b[2J\x1b[H");
    let Some((size, dark)) = modules(entropy) else {
        out.push_str("This seed does not fit one QR code.");
        return out;
    };
    let (need_w, need_h) = needed(size);
    if w < need_w || h < need_h {
        let _ = write!(out, "Resize to {need_w} x {need_h}");
        return out;
    }
    let _ = write!(out, "\x1b[1;2H");
    if look.color {
        out.push_str("\x1b[1;36m");
    } else {
        out.push_str("\x1b[1m");
    }
    let _ = write!(out, "SEED {letter}: SIGNING DEVICE ONLY");
    out.push_str("\x1b[0m");
    let side = size + 2 * QUIET;
    let qr_x = (w - side) / 2 + 1;
    let rows = frame_rows(size, &dark);
    for (i, row) in rows.iter().enumerate() {
        let _ = write!(
            out,
            "\x1b[{};{qr_x}H\x1b[30;107m{row}\x1b[0m",
            3 + i,
            row = row.as_str()
        );
    }
    let list: Vec<&str> = words.split_whitespace().collect();
    let words_y = 3 + rows.len() + 1;
    let words_x = (w - 4 * COL_W) / 2 + 1;
    for r in 0..PER_COL {
        let _ = write!(out, "\x1b[{};{words_x}H", words_y + r);
        for c in 0..4 {
            let n = PER_COL * c + r;
            if let Some(word) = list.get(n) {
                let _ = write!(out, "{:>2} {:<w2$}", n + 1, word, w2 = COL_W - 3);
            }
        }
    }
    let line_x = (w - LOAD_LINE.len()) / 2 + 1;
    // The condition takes the blank row above the line that says to load the seed.
    let cond_x = (w - DEVICE_CONDITION.len()) / 2 + 1;
    let cond_y = words_y + PER_COL;
    let _ = write!(out, "\x1b[{cond_y};{cond_x}H{DEVICE_CONDITION}");
    let _ = write!(out, "\x1b[{};{line_x}H{LOAD_LINE}", words_y + PER_COL + 1);
    out
}

/// Shows the page of seed `letter` until Enter (a resize redraws it).
pub(crate) fn show<P: Port>(port: &mut P, letter: char, words: &str) -> Closed {
    let look = Look::from_env();
    let Some(entropy) = mr_codec::root::words_entropy(words) else {
        return Closed::End;
    };
    loop {
        let (width, height) = port.size();
        let (w, h) = (
            usize::from(width).clamp(1, 256),
            usize::from(height).clamp(1, 128),
        );
        port.write(&frame(look, letter, words, &entropy, w, h));
        loop {
            match port.event() {
                Event::Key(Key::Enter) => return Closed::Enter,
                Event::Key(Key::CtrlC | Key::CtrlQ) => return Closed::Typed,
                Event::Key(_) => {}
                Event::Eof => return Closed::End,
                Event::Tick if port.size() != (width, height) => break,
                Event::Tick => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entropy_and_words() -> (Zeroizing<Vec<u8>>, String) {
        let words = "abandon ".repeat(23) + "art";
        (
            mr_codec::root::words_entropy(&words).expect("24 words"),
            words,
        )
    }

    /// E-SIT-85: a window too small for the whole page shows only a resize line.
    #[test]
    fn load_page_small_window_shows_only_resize_line() {
        let (e, words) = entropy_and_words();
        let look = Look::default();
        let small = frame(look, 'B', &words, &e, 60, 20);
        assert!(small.contains("Resize to "), "{small:?}");
        assert!(!small.contains("SEED B") && !small.contains(LOAD_LINE) && !small.contains('█'));
        // The size it names is enough for the whole page.
        let named = small.split("Resize to ").nth(1).expect("a size");
        let (nw, nh) = named.split_once(" x ").expect("w x h");
        let (nw, nh): (usize, usize) = (nw.parse().expect("w"), nh.parse().expect("h"));
        let whole = frame(look, 'B', &words, &e, nw, nh);
        assert!(whole.contains("SEED B: SIGNING DEVICE ONLY") && whole.contains(LOAD_LINE));
        // The condition stands on the page, above the line that says to scan.
        let cond = "Use a new or empty device, and no other unless its own seed is backed up.";
        assert!(whole.find(cond).expect("the condition") < whole.find(LOAD_LINE).expect("line"));
        let one_less = frame(look, 'B', &words, &e, nw, nh - 1);
        assert!(one_less.contains("Resize to "));
    }
}

#[cfg(test)]
mod review_s2 {
    use super::*;

    /// E-SIT-85: a window too narrow alone, or too short alone, shows only the resize line.
    #[test]
    fn load_page_one_small_dimension_shows_resize_line() {
        let words = "abandon ".repeat(23) + "art";
        let e = mr_codec::root::words_entropy(&words).expect("24 words");
        let look = Look::default();
        let small = frame(look, 'B', &words, &e, 1, 1);
        let named = small.split("Resize to ").nth(1).expect("a size");
        let (nw, nh) = named.split_once(" x ").expect("w x h");
        let (nw, nh): (usize, usize) = (nw.parse().expect("w"), nh.parse().expect("h"));
        let narrow = frame(look, 'B', &words, &e, nw - 1, nh + 100);
        assert!(narrow.contains("Resize to "), "{narrow:?}");
        let short = frame(look, 'B', &words, &e, nw + 100, nh - 1);
        assert!(short.contains("Resize to "), "{short:?}");
    }

    struct SizedPort {
        sizes: std::collections::VecDeque<(u16, u16)>,
        events: std::collections::VecDeque<Event>,
        frames: Vec<String>,
    }

    impl Port for SizedPort {
        fn size(&mut self) -> (u16, u16) {
            let s = self.sizes.front().copied().expect("a size");
            if self.sizes.len() > 1 {
                self.sizes.pop_front();
            }
            s
        }
        fn write(&mut self, frame: &Zeroizing<String>) {
            self.frames.push(frame.to_string());
        }
        fn event(&mut self) -> Event {
            self.events.pop_front().unwrap_or(Event::Eof)
        }
    }

    /// E-SIT-85: a resize while the page is up redraws it: too small first (the resize line), then
    /// the whole page once the window is big enough.
    #[test]
    fn load_page_redraws_when_the_window_is_resized() {
        let words = "abandon ".repeat(23) + "art";
        let mut port = SizedPort {
            sizes: [(60, 20), (200, 100)].into(),
            events: [Event::Tick, Event::Key(Key::Enter)].into(),
            frames: Vec::new(),
        };
        assert_eq!(show(&mut port, 'B', &words), Closed::Enter);
        assert_eq!(port.frames.len(), 2, "{:?}", port.frames);
        assert!(port.frames[0].contains("Resize to "));
        assert!(port.frames[1].contains("SEED B: SIGNING DEVICE ONLY"));
    }
}
