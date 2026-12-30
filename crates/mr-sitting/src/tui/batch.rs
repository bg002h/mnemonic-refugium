//! An Enter-terminated wedge scanner and a multiline paste use the same editor.
//! Records remain private. The display shows record types, line lengths and counts.
use super::{Event, Key, Port, Tui};
use crate::net::ScanScope;
use crate::sheet::{MAX_SCANNER_BATCH, Sheet};
use std::fmt::Write;
use zeroize::{Zeroize, Zeroizing};

#[derive(Default)]
struct Buffer {
    bytes: Zeroizing<Vec<u8>>,
    cursor: usize,
    overflow: bool,
}

impl Buffer {
    fn line_start(&self) -> usize {
        self.bytes[..self.cursor]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1)
    }

    fn insert(&mut self, byte: u8) {
        if self.bytes.len() == MAX_SCANNER_BATCH {
            self.overflow = true;
            return;
        }
        self.bytes.insert(self.cursor, byte);
        self.cursor += 1;
    }

    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.cursor -= 1;
        self.bytes.copy_within(self.cursor + 1.., self.cursor);
        if let Some(last) = self.bytes.last_mut() {
            last.zeroize();
        }
        self.bytes.pop();
    }

    fn remove_line(&mut self) {
        let start = self.line_start();
        let end = self.bytes[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(self.bytes.len(), |i| start + i + 1);
        let new_len = self.bytes.len() - (end - start);
        self.bytes.copy_within(end.., start);
        self.bytes[new_len..].zeroize();
        self.bytes.truncate(new_len);
        self.cursor = start;
    }

    fn change_line(&mut self, up: bool) {
        let start = self.line_start();
        let column = self.cursor - start;
        let next = if up {
            if start == 0 {
                return;
            }
            self.bytes[..start - 1]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |i| i + 1)
        } else {
            let Some(n) = self.bytes[self.cursor..].iter().position(|&b| b == b'\n') else {
                return;
            };
            self.cursor + n + 1
        };
        let length = self.bytes[next..]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(self.bytes.len() - next);
        self.cursor = next + column.min(length);
    }

    fn frame(&self, cols: u16, rows: u16, feedback: &str) -> Zeroizing<String> {
        let mut out = Zeroizing::new(String::from("\x1b[0m\x1b[2J\x1b[H"));
        let mut put = |row: usize, line: &str| {
            if row <= usize::from(rows) {
                let _ = write!(out, "\x1b[{row};1H");
                out.extend(line.chars().take(usize::from(cols)));
            }
        };
        put(1, "Scan recovery codes");
        put(
            2,
            "Scan or paste all records here. Enter ends a record. Enter on a blank final line checks all records.",
        );
        put(
            3,
            "Ctrl-O adds a photo. Arrows move. Ctrl-K removes a line. Ctrl-U clears. Esc cancels.",
        );
        let lines: Vec<_> = self.bytes.split(|&b| b == b'\n').collect();
        let current = self.bytes[..self.cursor]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        let feedback = if self.overflow {
            "Batch too large. Ctrl-U clears it for a fresh scan."
        } else {
            feedback
        };
        let width = usize::from(cols).max(1);
        let message = feedback.chars().collect::<Vec<_>>();
        let feedback_rows = message
            .len()
            .div_ceil(width)
            .clamp(1, usize::from(rows).saturating_sub(6).max(1));
        let footer = usize::from(rows).saturating_sub(feedback_rows);
        let height = footer.saturating_sub(5);
        let first = (current + 1).saturating_sub(height);
        for (row, line) in lines.iter().enumerate().skip(first).take(height) {
            let kind = if line.is_empty() {
                "empty"
            } else if line.starts_with(b"ms1") {
                "seed QR"
            } else if line.starts_with(b"refugium-sheet-v1 ") {
                "recovery QR header"
            } else {
                "record text"
            };
            put(
                5 + row - first,
                &format!(
                    "{} {:>3}  {kind}  ({} bytes)",
                    if row == current { ">" } else { " " },
                    row + 1,
                    line.len()
                ),
            );
        }
        put(
            footer,
            &format!("{} bytes collected · input hidden", self.bytes.len()),
        );
        for (i, line) in message.chunks(width).take(feedback_rows).enumerate() {
            put(footer + 1 + i, &line.iter().collect::<String>());
        }
        out
    }
}

impl<P: Port> Tui<P> {
    pub(super) fn scan_records(
        &mut self,
        scope: ScanScope,
        initial: Option<&Sheet>,
    ) -> Option<Option<Sheet>> {
        if !self.port.private_input() {
            self.port.write(&Zeroizing::new(
                "Cannot scan privately in this terminal.\r\n".to_owned(),
            ));
            return None;
        }
        let mut input = Buffer {
            bytes: Zeroizing::new(Vec::with_capacity(MAX_SCANNER_BATCH)),
            ..Buffer::default()
        };
        self.valve_consent()?;
        let mut message = if scope == ScanScope::Creator {
            "Ctrl-G checks native wallet plates only. Ctrl-D includes sheet metadata.".to_owned()
        } else {
            String::new()
        };
        if let Some(sheet) = initial {
            match sheet.scanner_text() {
                Ok(text) => {
                    input.bytes.extend_from_slice(text.as_bytes());
                    input.cursor = input.bytes.len();
                    message = crate::sheet::scanner_batch(&text).err().unwrap_or_else(|| {
                        "Add more scans or use Ctrl-D to check the batch.".into()
                    });
                    if scope == ScanScope::Creator {
                        message.push_str(" Ctrl-G uses native plates only.");
                    }
                }
                Err(e) => message = e.into(),
            }
        }
        let mut painted_bytes = 0;
        let mut paint = true;
        let mut dirty = true;
        let mut size = self.port.size();
        let result = loop {
            if paint || input.bytes.len().abs_diff(painted_bytes) >= 1024 {
                if !self.port.paint(&input.frame(size.0, size.1, &message)) {
                    break None;
                }
                painted_bytes = input.bytes.len();
                paint = false;
                dirty = false;
            }
            match self.port.preview_event() {
                Event::Eof => break None,
                Event::Key(Key::CtrlQ | Key::CtrlC) => {
                    if self.verify {
                        break crate::wipe::typed_stop();
                    }
                    match self.quit_question() {
                        Some(false) => paint = true,
                        Some(true) => break crate::wipe::typed_stop(),
                        None => break None,
                    }
                }
                Event::Key(Key::Esc) => break Some(None),
                Event::Key(Key::CtrlU) => {
                    input.bytes.zeroize();
                    input.cursor = 0;
                    input.overflow = false;
                    message.clear();
                    paint = true;
                }
                Event::Key(Key::CtrlO) => {
                    use crate::net::Ui;
                    self.named(
                        "Add another recovery photo",
                        "JPEG or PNG path (Enter to add, blank to keep scanning). Reading a photo can take up to a minute.",
                    );
                    let path = self.ask()?;
                    if !path.trim().is_empty() {
                        self.valve_consent()?;
                        let result = match crate::sheet::photo(std::path::Path::new(path.trim())) {
                            Ok(photo) => photo
                                .read_after(|| self.valve_consent().ok_or(()))
                                .ok()?
                                .and_then(|s| s.scanner_text()),
                            Err(e) => Err(e),
                        };
                        match result {
                            Ok(text) if input.bytes.len() + text.len() < MAX_SCANNER_BATCH => {
                                if !input.bytes.ends_with(b"\n") {
                                    input.bytes.push(b'\n');
                                }
                                input.bytes.extend_from_slice(text.as_bytes());
                                input.cursor = input.bytes.len();
                                message =
                                    "Photo added. Ctrl-D checks all collected records.".into();
                            }
                            Ok(_) => message = "Photo and scanned lines exceed 512 KiB.".into(),
                            Err(e) => {
                                message = crate::sheet::probe_refusal(e, true)
                                    .unwrap_or_else(|| e.into());
                            }
                        }
                    }
                    paint = true;
                }
                Event::Key(Key::CtrlG) if scope == ScanScope::Creator && !input.overflow => {
                    self.valve_consent()?;
                    let native = std::str::from_utf8(&input.bytes)
                        .map_err(|_| "Invalid scan text.".to_string())
                        .and_then(crate::sheet::native_batch)
                        .and_then(|s| {
                            crate::native_restore::Plates::read(&s)?;
                            Ok(s)
                        });
                    match native {
                        Ok(s) => break Some(Some(s)),
                        Err(reason) => {
                            message = reason;
                            paint = true;
                        }
                    }
                }
                Event::Key(key @ (Key::CtrlD | Key::Enter))
                    if !input.overflow
                        && (key == Key::CtrlD
                            || (input.cursor == input.bytes.len()
                                && input.bytes.ends_with(b"\n"))) =>
                {
                    self.valve_consent()?;
                    let result = std::str::from_utf8(&input.bytes)
                        .map_err(|_| "A scanned record contains invalid text.".to_owned())
                        .and_then(crate::sheet::scanner_batch)
                        .and_then(|sheet| {
                            if !sheet.has_creator_parts() {
                                return if scope == ScanScope::Creator && sheet.native() {
                                    crate::native_restore::Plates::read(&sheet)?;
                                    Ok(sheet)
                                } else if scope != ScanScope::Seeds || sheet.has_wallet_card() {
                                    Err("Still needed: the wallet card for native recovery, or the matching sheet metadata. Add scans below.".into())
                                } else {
                                    Ok(sheet)
                                };
                            }
                            let m = sheet.creator_manifest()?;
                            let meta: serde_json::Value = serde_json::from_str(&m)
                                .map_err(|_| "Invalid recovery metadata.")?;
                            let scope = match scope {
                                ScanScope::Creator => "creator",
                                ScanScope::Holder => "holder",
                                ScanScope::Seeds => "seed-stage",
                            };
                            if meta["scope"] != scope && !(scope=="creator" && meta["scope"]=="creator-with-external") {
                                return Err(
                                    "This sheet belongs to a different verification screen.".into(),
                                );
                            }
                            Ok(sheet)
                        });
                    match result {
                        Ok(sheet) => break Some(Some(sheet)),
                        Err(reason) => {
                            message = reason;
                            paint = true;
                        }
                    }
                }
                Event::Key(Key::Enter | Key::Tab) => {
                    input.insert(b'\n');
                    dirty = true;
                }
                Event::Key(Key::Byte(b)) if b >= 32 => {
                    input.insert(b);
                    dirty = true;
                }
                Event::Key(Key::CtrlK) => {
                    input.remove_line();
                    paint = true;
                }
                Event::Key(Key::Left) => {
                    input.cursor = input.cursor.saturating_sub(1);
                    dirty = true;
                }
                Event::Key(Key::Right) => {
                    input.cursor = (input.cursor + 1).min(input.bytes.len());
                    dirty = true;
                }
                Event::Key(Key::Backspace) => {
                    input.backspace();
                    dirty = true;
                }
                Event::Key(key @ (Key::Up | Key::Down)) => {
                    input.change_line(key == Key::Up);
                    paint = true;
                }
                Event::Tick => {
                    let new = self.port.size();
                    paint = new != size || dirty;
                    size = new;
                }
                _ => {}
            }
        };
        self.port.end_scan();
        self.port
            .write(&Zeroizing::new("\x1b[0m\x1b[2J\x1b[H".into()));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Keys(std::collections::VecDeque<Key>, String);
    impl Port for Keys {
        fn size(&mut self) -> (u16, u16) {
            (80, 24)
        }
        fn write(&mut self, frame: &Zeroizing<String>) {
            self.1.push_str(frame);
        }
        fn event(&mut self) -> Event {
            self.0.pop_front().map_or(Event::Eof, Event::Key)
        }
    }

    /// Ctrl-C on the scan screen asks before it ends the sitting; `n` goes back to the scan.
    #[test]
    fn dr_scan_screen_asks_before_it_quits() {
        for key in [Key::CtrlC, Key::CtrlQ] {
            let port = Keys([key, Key::Byte(b'n'), Key::Esc].into(), String::new());
            let mut t = Tui::with_port(port, false);
            let got = t.scan_records(ScanScope::Creator, None);
            assert!(t.port.1.contains("quit the sitting?"), "no quit question");
            assert!(
                matches!(got, Some(None)),
                "the scan screen ended the sitting"
            );
        }
    }

    #[test]
    fn multiline_buffer_edits_hide_every_seed_character() {
        let mut batch = Buffer::default();
        let seed = b"ms1PRIVATE_FIXTURE";
        for b in seed {
            batch.insert(*b);
        }
        batch.insert(b'\n');
        for b in b"second" {
            batch.insert(*b);
        }
        batch.change_line(true);
        assert_eq!(batch.cursor, 6);
        batch.backspace();
        batch.change_line(false);
        assert_eq!(batch.cursor, batch.bytes.len() - 1);
        let screen = batch.frame(80, 24, "");
        assert!(screen.contains("seed QR"));
        assert!(!screen.contains("PRIVATE") && !screen.contains("second"));
        batch.bytes.zeroize();
        assert!(batch.bytes.is_empty());
    }
}
