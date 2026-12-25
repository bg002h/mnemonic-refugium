//! On-screen paper backup. The matrix and the frame borrow or wipe private data.
use super::{Event, Key, Port};
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use std::fmt::Write;
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Matrix,
    Cell,
    Record,
    Decoded,
}

pub(crate) enum Exit {
    Close,
    Previous,
    Next,
    Stop,
    Eof,
}

pub(crate) fn view<P: Port>(
    port: &mut P,
    title: &str,
    record: &str,
    decoded: &str,
    entropy: Option<&[u8]>,
) -> Exit {
    view_with_look(
        port,
        title,
        record,
        decoded,
        entropy,
        super::Look::from_env(),
    )
}
fn view_with_look<P: Port>(
    port: &mut P,
    title: &str,
    record: &str,
    decoded: &str,
    entropy: Option<&[u8]>,
    look: super::Look,
) -> Exit {
    let mut compact = entropy.is_some();
    let mut mode = Mode::Matrix;
    let mut cell = 0usize;
    let mut offset = 0usize;
    loop {
        let bytes = if compact {
            entropy.unwrap_or(record.as_bytes())
        } else {
            record.as_bytes()
        };
        let capacity = Version::MAX.buffer_len();
        let mut scratch = Zeroizing::new(vec![0u8; capacity]);
        let mut output = Zeroizing::new(vec![0u8; capacity]);
        let qr = if bytes.len() <= capacity {
            scratch[..bytes.len()].copy_from_slice(bytes);
            QrCode::encode_binary(
                &mut scratch,
                bytes.len(),
                &mut output,
                QrCodeEcc::Low,
                Version::MIN,
                Version::MAX,
                None,
                true,
            )
            .ok()
        } else {
            None
        };
        loop {
            let (width, height) = port.size();
            let w = usize::from(width).clamp(1, 256);
            let h = usize::from(height).clamp(1, 128);
            let size = qr.as_ref().map_or(0, |q| q.size() as usize);
            let kind = if compact {
                "CompactSeedQR"
            } else {
                record.get(..3).unwrap_or("record")
            };
            let mut frame = Zeroizing::new(String::with_capacity(4 * w * h + 4096));
            frame.push_str("\x1b[0m\x1b[2J\x1b[H");
            let mut max_offset = 0;
            let mut short_footer = false;
            if w < 50 || h < 10 {
                frame.push_str("Resize to 50 x 10");
            } else {
                let label = match mode {
                    Mode::Record => "Exact backup text",
                    Mode::Decoded if entropy.is_some() => "Seed words",
                    Mode::Decoded => "Decoded card",
                    _ => kind,
                };
                let heading = if matches!(mode, Mode::Matrix | Mode::Cell) {
                    format!("{label} {size}x{size}  |  {title}")
                } else {
                    format!("{label}  |  {title}")
                };
                super::seed_form::header(
                    &mut frame,
                    look,
                    if entropy.is_some() {
                        "SEED BACKUP"
                    } else {
                        "KIT BACKUP"
                    },
                    w,
                );
                let rule = if look.unicode { '─' } else { '-' };
                let bar = if look.unicode { '│' } else { '|' };
                let rail = w >= 80 && h >= 20 && (mode != Mode::Matrix || size + 8 <= w - 25);
                let x = if rail { 24 } else { 2 };
                // Keep the full quiet zone even on the smallest usable terminal.
                let panel_y =
                    if h >= 14 && (h >= (size + 8).div_ceil(2) + 8 || mode != Mode::Matrix) {
                        5
                    } else {
                        3
                    };
                if panel_y == 5 {
                    let _ = write!(frame, "\x1b[2;1H{}", rule.to_string().repeat(w));
                }
                if rail {
                    for y in 3..h - 2 {
                        let _ = write!(frame, "\x1b[{y};21H{bar}");
                    }
                    for (i, (value, text)) in [
                        (Mode::Matrix, "QR code"),
                        (Mode::Cell, "Hand copy"),
                        (Mode::Record, "Backup text"),
                        (Mode::Decoded, "Decoded"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let mark = if *value == mode {
                            if look.unicode { "›" } else { ">" }
                        } else {
                            " "
                        };
                        let _ = write!(frame, "\x1b[{};2H{mark} {text}", 5 + i);
                    }
                }
                let heading_y = panel_y - 1;
                let _ = write!(frame, "\x1b[{heading_y};{x}H");
                if look.color {
                    frame.push_str("\x1b[1;36m");
                }
                for ch in heading.chars().take(w - x) {
                    frame.push(if ch.is_control() { ' ' } else { ch });
                }
                frame.push_str("\x1b[0m");
                let _ = write!(frame, "\x1b[{panel_y};{x}H");
                match mode {
                    Mode::Matrix | Mode::Cell if qr.is_none() => {
                        frame.push_str("Too large for one QR. Press T for exact text.")
                    }
                    Mode::Matrix => {
                        let q = qr.as_ref().unwrap();
                        let side = size + 8;
                        if !look.unicode {
                            frame.push_str("QR needs UTF-8. C hand copy, T exact text.");
                        } else if w > side && h >= side.div_ceil(2) + 3 {
                            short_footer = h < side.div_ceil(2) + 5;
                            for row in 0..side.div_ceil(2) {
                                let _ = write!(
                                    frame,
                                    "\x1b[{};{}H\x1b[30;107m",
                                    panel_y + row,
                                    x + (w + 1 - x - side) / 2
                                );
                                for col in 0..side {
                                    let x = col as i32 - 4;
                                    let y = 2 * row as i32 - 4;
                                    frame.push(
                                        match (q.get_module(x, y), q.get_module(x, y + 1)) {
                                            (true, true) => '█',
                                            (true, false) => '▀',
                                            (false, true) => '▄',
                                            _ => ' ',
                                        },
                                    );
                                }
                                frame.push_str("\x1b[0m");
                            }
                        } else {
                            let _ = write!(
                                frame,
                                "Full QR needs {} columns x {} rows.\r\nC opens hand copy.",
                                side + 1,
                                side.div_ceil(2) + 3
                            );
                        }
                    }
                    Mode::Cell => {
                        let cx = cell % size;
                        let cy = cell / size;
                        let dark = qr.as_ref().unwrap().get_module(cx as i32, cy as i32);
                        let _ = write!(
                            frame,
                            "Row {} of {}    Column {} of {}\x1b[{};{x}H{}\x1b[{};{x}H{} of {}   P back / N next",
                            cy + 1,
                            size,
                            cx + 1,
                            size,
                            panel_y + 2,
                            if dark {
                                "[###]  FILL BLACK"
                            } else {
                                "[   ]  LEAVE WHITE"
                            },
                            panel_y + 3,
                            cell + 1,
                            size * size
                        );
                        if h >= 15 {
                            let _ = write!(
                                frame,
                                "\x1b[{};{x}HCopy left to right. Leave a 4-cell white border.",
                                panel_y + 5
                            );
                        }
                    }
                    Mode::Record | Mode::Decoded => {
                        let content = if mode == Mode::Record {
                            record
                        } else {
                            decoded
                        };
                        let mut line = 0;
                        let rows = h - 2 - panel_y;
                        for source in content.lines() {
                            // Canonical records and sanitized descriptions are ASCII.
                            for part in source.as_bytes().chunks(w - x) {
                                if (offset..offset + rows).contains(&line) {
                                    let _ = write!(frame, "\x1b[{};{x}H", panel_y + line - offset);
                                    for &b in part {
                                        frame.push(if b.is_ascii_graphic() || b == b' ' {
                                            char::from(b)
                                        } else {
                                            ' '
                                        });
                                    }
                                }
                                line += 1;
                            }
                        }
                        max_offset = line.saturating_sub(rows);
                        if offset > max_offset {
                            offset = max_offset;
                            continue;
                        }
                    }
                }
                if short_footer {
                    let _ = write!(frame, "\x1b[{h};1HC cell  T text  D decoded  Esc back");
                    if entropy.is_some() {
                        frame.push_str("  F switch QR");
                    }
                } else {
                    let _ = write!(frame, "\x1b[{};1H{}", h - 2, rule.to_string().repeat(w));
                    let _ = write!(
                        frame,
                        "\x1b[{};1HQ QR   C cell   T record   D decoded   Esc back",
                        h - 1
                    );
                    let _ = write!(frame, "\x1b[{};1H", h);
                    frame.push_str(if entropy.is_some() {
                        if compact {
                            "F ms1 for text scanners   Up/Down scroll"
                        } else {
                            "F CompactSeedQR   Up/Down scroll"
                        }
                    } else {
                        "[ previous record   ] next   Up/Down scroll"
                    });
                }
            }
            port.write(&frame);
            let key = loop {
                match port.event() {
                    Event::Key(k) => break k,
                    Event::Eof => return Exit::Eof,
                    Event::Tick if port.size() != (width, height) => break Key::Tick,
                    Event::Tick => {}
                }
            };
            match key {
                Key::Esc => return Exit::Close,
                Key::CtrlQ | Key::CtrlC => return Exit::Stop,
                Key::Byte(b'[') if entropy.is_none() => return Exit::Previous,
                Key::Byte(b']') if entropy.is_none() => return Exit::Next,
                Key::Byte(b'f' | b'F') if entropy.is_some() => {
                    compact = !compact;
                    cell = 0;
                    mode = Mode::Matrix;
                    break;
                }
                Key::Byte(b'q' | b'Q') => mode = Mode::Matrix,
                Key::Byte(b'c' | b'C') => mode = Mode::Cell,
                Key::Byte(b't' | b'T') => {
                    mode = Mode::Record;
                    offset = 0;
                }
                Key::Byte(b'd' | b'D') => {
                    mode = Mode::Decoded;
                    offset = 0;
                }
                Key::Byte(b'n' | b'N' | b' ') if mode == Mode::Cell => {
                    cell = (cell + 1).min((size * size).saturating_sub(1))
                }
                Key::Backspace | Key::Byte(b'p' | b'P') if mode == Mode::Cell => {
                    cell = cell.saturating_sub(1)
                }
                Key::Down => offset = (offset + 1).min(max_offset),
                Key::Up => offset = offset.saturating_sub(1),
                Key::PgDn => offset = (offset + h.saturating_sub(7)).min(max_offset),
                Key::PgUp => offset = offset.saturating_sub(h.saturating_sub(7)),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Screen {
        frames: Vec<String>,
        keys: VecDeque<Key>,
    }

    impl Port for Screen {
        fn size(&mut self) -> (u16, u16) {
            (80, 24)
        }
        fn write(&mut self, text: &Zeroizing<String>) {
            self.frames.push(text.to_string());
        }
        fn event(&mut self) -> Event {
            self.keys.pop_front().map_or(Event::Eof, Event::Key)
        }
    }

    #[test]
    fn viewer_control_keys_request_stop() {
        for key in [Key::CtrlC, Key::CtrlQ] {
            let mut screen = Screen {
                frames: vec![],
                keys: vec![key].into(),
            };
            assert!(matches!(
                view(&mut screen, "kit", "abc", "public", None),
                Exit::Stop
            ));
        }
    }

    // Capture only deterministic, publicly known test entropy.
    #[test]
    fn paper_seed_matrix_and_every_hand_copy_cell_agree() {
        for len in [16, 32] {
            let entropy: Vec<_> = (0..len).collect();
            let record = mr_codec::root::entropy_plate_string(&entropy).unwrap();
            let size: usize = if len == 16 { 21 } else { 25 };
            let cells = size * size;
            let mut keys = vec![Key::Byte(b'c')];
            keys.extend(std::iter::repeat_n(Key::Byte(b'n'), cells));
            keys.extend([
                Key::Byte(b'p'),
                Key::Byte(b'd'),
                Key::Byte(b't'),
                Key::Byte(b'f'),
                Key::Esc,
            ]);
            let mut screen = Screen {
                frames: Vec::new(),
                keys: keys.into(),
            };
            assert!(matches!(
                view(
                    &mut screen,
                    "Public test vector",
                    &record,
                    "fixture words",
                    Some(&entropy)
                ),
                Exit::Close
            ));
            let full = &screen.frames[0];
            assert!(full.contains(&format!("CompactSeedQR {size}x{size}")));
            let rows: Vec<Vec<_>> = full
                .split("\x1b[30;107m")
                .skip(1)
                .map(|row| row.split('\x1b').next().unwrap().chars().collect())
                .collect();
            assert_eq!(rows.len(), (size + 8).div_ceil(2));
            for y in 0..size + 8 {
                for x in 0..size + 8 {
                    let glyph = rows[y / 2][x];
                    let dark = glyph == '█'
                        || (y % 2 == 0 && glyph == '▀')
                        || (y % 2 == 1 && glyph == '▄');
                    if (4..size + 4).contains(&y) && (4..size + 4).contains(&x) {
                        let frame = &screen.frames[1 + (y - 4) * size + x - 4];
                        assert!(frame.contains(&format!(
                            "Row {} of {size}    Column {} of {size}",
                            y - 3,
                            x - 3
                        )));
                        for row in [7, 8, 10] {
                            assert!(
                                frame.contains(&format!("\x1b[{row};24H")),
                                "panel row {row}"
                            );
                        }
                        assert_eq!(dark, frame.contains("FILL BLACK"));
                    } else {
                        assert!(!dark);
                    }
                }
            }
            assert!(screen.frames[cells + 1].contains(&format!("{cells} of {cells}")));
            assert!(screen.frames[cells + 2].contains(&format!("{} of {cells}", cells - 1)));
            assert!(screen.frames[cells + 3].contains("fixture words"));
            assert!(screen.frames[cells + 4].contains(&record[..16]));
            assert!(screen.frames[cells + 5].contains("ms1 "));
        }
    }

    /// A port big enough for the 24-word ms1 text QR (80 x 24 holds only the
    /// 16-byte form).
    struct Big(Screen);

    impl Port for Big {
        fn size(&mut self) -> (u16, u16) {
            (120, 60)
        }
        fn write(&mut self, text: &Zeroizing<String>) {
            self.0.write(text)
        }
        fn event(&mut self) -> Event {
            self.0.event()
        }
    }

    /// The dark modules a frame draws (half blocks, a 4-module quiet zone).
    fn modules(frame: &str, size: usize) -> Vec<Vec<bool>> {
        let rows: Vec<Vec<char>> = frame
            .split("\x1b[30;107m")
            .skip(1)
            .map(|row| row.split('\x1b').next().unwrap().chars().collect())
            .collect();
        (0..size)
            .map(|y| {
                (0..size)
                    .map(|x| {
                        let (gy, gx) = (y + 4, x + 4);
                        let g = rows[gy / 2][gx];
                        g == '█' || (gy % 2 == 0 && g == '▀') || (gy % 2 == 1 && g == '▄')
                    })
                    .collect()
            })
            .collect()
    }

    /// The modules of a QR of exactly `bytes`, encoded here and not by `view`.
    fn expect(bytes: &[u8]) -> Vec<Vec<bool>> {
        let cap = Version::MAX.buffer_len();
        let mut scratch = vec![0u8; cap];
        let mut out = vec![0u8; cap];
        scratch[..bytes.len()].copy_from_slice(bytes);
        let q = QrCode::encode_binary(
            &mut scratch,
            bytes.len(),
            &mut out,
            QrCodeEcc::Low,
            Version::MIN,
            Version::MAX,
            None,
            true,
        )
        .unwrap();
        (0..q.size())
            .map(|y| (0..q.size()).map(|x| q.get_module(x, y)).collect())
            .collect()
    }

    // Public test entropy only. The nearest in-tree guard to a decode round
    // trip (no decoder crate is in the tree): the payload is re-encoded here.
    #[test]
    fn paper_seed_qr_payloads_are_the_entropy_and_the_ms1_text() {
        for len in [16u8, 32] {
            let entropy: Vec<u8> = (0..len)
                .map(|b| b.wrapping_mul(7).wrapping_add(3))
                .collect();
            let record = mr_codec::root::entropy_plate_string(&entropy).unwrap();
            let mut screen = Big(Screen {
                frames: Vec::new(),
                keys: vec![Key::Byte(b'f'), Key::Byte(b'f'), Key::Esc].into(),
            });
            view(&mut screen, "t", &record, "w", Some(&entropy));
            let screen = screen.0;
            let want = expect(&entropy);
            assert_eq!(
                modules(&screen.frames[0], want.len()),
                want,
                "CompactSeedQR is not the entropy"
            );
            assert_eq!(modules(&screen.frames[2], want.len()), want);
            let want = expect(record.as_bytes());
            assert_eq!(
                modules(&screen.frames[1], want.len()),
                want,
                "the ms1 QR is not the exact text"
            );
        }
    }

    // A public kit record's QR is the record text, whatever the entropy slot.
    #[test]
    fn paper_kit_qr_payload_is_the_record() {
        let record = format!("mr1{}", "qpzry9x8gf2tvdw0s3jn54khce6mua7l".repeat(2));
        let mut screen = Big(Screen {
            frames: Vec::new(),
            keys: vec![Key::Esc].into(),
        });
        view(&mut screen, "Kit 1/1  Card 1  Part 1/1", &record, "d", None);
        let screen = screen.0;
        let want = expect(record.as_bytes());
        assert_eq!(
            modules(&screen.frames[0], want.len()),
            want,
            "the kit QR is not the record"
        );
    }

    // A public kit's seat key line `@1=mk1…` shows the record after `=`: that is the QR payload.
    #[test]
    fn paper_kit_qr_payload_is_the_record_after_the_seat_binding() {
        let record = format!("mk1{}", "qpzry9x8gf2tvdw0s3jn54khce6mua7l".repeat(2));
        let kit = format!("# Refugium public kit v1\n@1={record}\n");
        let texts: Vec<String> = crate::kit::public_shown(kit.as_bytes())
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        assert_eq!(texts, vec![record.clone()]);
        let mut screen = Big(Screen {
            frames: Vec::new(),
            keys: vec![Key::Esc].into(),
        });
        view(
            &mut screen,
            "Public kit  Card 1  Part 1/1  Seat @1",
            &texts[0],
            "d",
            None,
        );
        let screen = screen.0;
        let want = expect(record.as_bytes());
        assert_eq!(
            modules(&screen.frames[0], want.len()),
            want,
            "the QR is not the record after the binding"
        );
    }

    #[test]
    fn paper_seed_full_record_at_80x24() {
        let entropy = [7u8; 32];
        let record = mr_codec::root::entropy_plate_string(&entropy).unwrap();
        let mut screen = Screen {
            frames: vec![],
            keys: vec![Key::Byte(b'f'), Key::Esc].into(),
        };
        view(&mut screen, "Test", &record, "words", Some(&entropy));
        let expected = expect(record.as_bytes());
        assert_eq!(modules(&screen.frames[1], expected.len()), expected);
        assert!(screen.frames[1].contains("Esc back"));
    }
    #[test]
    fn backup_header_version() {
        let mut frame = String::new();
        super::super::seed_form::header(&mut frame, Default::default(), "KIT BACKUP", 80);
        assert!(frame.contains(crate::version()));
    }

    #[test]
    fn paper_seed_ascii_offers_text() {
        let mut screen = Screen {
            frames: vec![],
            keys: vec![Key::Esc].into(),
        };
        view_with_look(
            &mut screen,
            "Test",
            "ms1test",
            "words",
            Some(&[7; 32]),
            super::super::Look {
                unicode: false,
                color: false,
            },
        );
        assert!(screen.frames[0].is_ascii());
        assert!(screen.frames[0].contains("T exact text"));
    }
}
