//! The TUI key parser (spec §T4).

/// A key the TUI reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A printable byte or any other byte the answer takes.
    Byte(u8),
    Enter,
    Tab,
    Backspace,
    Esc,
    Up,
    Down,
    Left,
    Right,
    PgUp,
    PgDn,
    CtrlK,
    CtrlO,
    CtrlD,
    CtrlU,
    CtrlG,
    CtrlQ,
    CtrlC,
    /// No key came within 500 ms of the waiting screen's poll (§T10.3).
    Tick,
}

/// How long an `ESC` waits for the byte that would make it a sequence (§T4).
pub const ESC_MS: u32 = 50;

/// Parse the bytes read so far. `idle_ms` is how long nothing has followed the
/// last byte. Returns the keys read and how many bytes they used; bytes left
/// over are an unfinished sequence (an `ESC` still inside its 50 ms).
/// Unknown sequences and control bytes with no key are used and dropped.
pub fn parse(bytes: &[u8], idle_ms: u32) -> (Vec<Key>, usize) {
    let mut keys = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            3 => keys.push(Key::CtrlC),
            4 => keys.push(Key::CtrlD),
            21 => keys.push(Key::CtrlU),
            7 => keys.push(Key::CtrlG),
            17 => keys.push(Key::CtrlQ),
            9 => keys.push(Key::Tab),
            11 => keys.push(Key::CtrlK),
            15 => keys.push(Key::CtrlO),
            10 | 13 => keys.push(Key::Enter),
            8 | 127 => keys.push(Key::Backspace),
            27 => {
                let Some(&intro) = bytes.get(i + 1) else {
                    if idle_ms >= ESC_MS {
                        keys.push(Key::Esc);
                        i += 1;
                    }
                    return (keys, i);
                };
                match intro {
                    b'[' => {
                        // CSI: parameter and intermediate bytes, then a final one.
                        let mut j = i + 2;
                        while j < bytes.len() && (0x20..=0x3f).contains(&bytes[j]) {
                            j += 1;
                        }
                        let Some(&fin) = bytes.get(j) else {
                            return (keys, i);
                        };
                        if !(0x40..=0x7e).contains(&fin) {
                            // Not a sequence: dropped up to here.
                            i = j;
                            continue;
                        }
                        match (&bytes[i + 2..j], fin) {
                            (b"", b'A') => keys.push(Key::Up),
                            (b"", b'B') => keys.push(Key::Down),
                            (b"", b'C') => keys.push(Key::Right),
                            (b"", b'D') => keys.push(Key::Left),
                            (b"5", b'~') => keys.push(Key::PgUp),
                            (b"6", b'~') => keys.push(Key::PgDn),
                            _ => {}
                        }
                        i = j + 1;
                        continue;
                    }
                    b'O' => {
                        let Some(&fin) = bytes.get(i + 2) else {
                            return (keys, i);
                        };
                        match fin {
                            b'A' => keys.push(Key::Up),
                            b'B' => keys.push(Key::Down),
                            _ => {}
                        }
                        i += 3;
                        continue;
                    }
                    // An ESC and a byte that is no sequence: the key Esc.
                    _ => keys.push(Key::Esc),
                }
            }
            0..=31 => {}
            b => keys.push(Key::Byte(b)),
        }
        i += 1;
    }
    (keys, i)
}
