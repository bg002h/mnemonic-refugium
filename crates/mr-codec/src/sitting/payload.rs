//! I3, the plate payload (spec §6): one plate block per file.

use zeroize::Zeroizing;

use super::FileError;
use super::text::{self, KeySpec, Ln};

/// Which plate the payload is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plate {
    /// `plate root <n>`.
    Root(u32),
    /// `plate key <L>`.
    Key(char),
    /// `plate hot`.
    Hot,
}

/// An I3 payload: exactly one plate block. **Secret**: `ms1` is a seed, so
/// `Debug` prints `<redacted>` for it.
#[derive(Clone, PartialEq, Eq)]
pub struct Payload {
    /// `network`: `main`, `signet`, `testnet` or `regtest`.
    pub network: String,
    /// The plate.
    pub plate: Plate,
    /// `title`: at most 18 characters, no lower-case letter.
    pub title: String,
    /// The `ms1` string, bare (no grouping spaces).
    pub ms1: Zeroizing<String>,
}

impl std::fmt::Debug for Payload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Payload")
            .field("network", &self.network)
            .field("plate", &self.plate)
            .field("title", &self.title)
            .field("ms1", &format_args!("<redacted>"))
            .finish()
    }
}

const MAGIC: &str = "refugium-plates";

const RULE_NETWORK: &str = "network is main, signet, testnet or regtest";
const RULE_PLATE: &str =
    "plate is root <n> (a decimal number with no leading zero), key <L> (a letter A to P) or hot";
const RULE_TITLE: &str = "title is at most 18 characters, with no lower-case letter";
const RULE_MS1: &str = "ms1 is a codex32 string starting ms1, in lower case with no space";

const BLOCK: [KeySpec; 3] = [
    KeySpec {
        key: "plate",
        repeats: false,
        required: true,
    },
    KeySpec {
        key: "title",
        repeats: false,
        required: true,
    },
    KeySpec {
        key: "ms1",
        repeats: false,
        required: true,
    },
];
const HEADER: [KeySpec; 1] = [KeySpec {
    key: "network",
    repeats: false,
    required: true,
}];

fn title_fits(t: &str) -> bool {
    t.chars().count() <= 18 && !t.chars().any(char::is_lowercase)
}

/// Reads a payload: §4.1's rules, then §6's.
pub fn parse(bytes: &[u8]) -> Result<Payload, FileError> {
    let all = text::lines(bytes)?;
    if all[0] != format!("{MAGIC} 1") {
        let newer = all[0]
            .strip_prefix(MAGIC)
            .and_then(|r| r.strip_prefix(' '))
            .filter(|v| text::decimal(v, u64::MAX).is_some_and(|n| n > 1));
        return Err(match newer {
            Some(v) => text::newer_version(v),
            None => text::bad_magic(MAGIC),
        });
    }
    let mut blocks: Vec<Vec<Ln<'_>>> = vec![Vec::new()];
    for (i, t) in all.iter().enumerate() {
        if t.is_empty() {
            blocks.push(Vec::new());
        } else {
            blocks
                .last_mut()
                .expect("a block")
                .push(Ln { no: i + 1, text: t });
        }
    }
    let mut it = blocks.into_iter();
    let head = it.next().expect("the header block");
    let seen = text::walk_block(&head[1..], &HEADER, 1)?;
    let net_ln = seen[0].1;
    let network = net_ln.split().1.unwrap_or("");
    if !matches!(network, "main" | "signet" | "testnet" | "regtest") {
        return Err(text::bad_value(&net_ln, RULE_NETWORK));
    }
    let Some(block) = it.next() else {
        // No plate block: the file ends after the header.
        return Err(text::no_key_line(all.len(), "plate"));
    };
    let (word, _) = block[0].split();
    if word != "plate" {
        return Err(text::unknown_block(block[0].no, word));
    }
    if let Some(second) = it.next() {
        let (w, _) = second[0].split();
        return Err(text::unknown_block(second[0].no, w));
    }
    let seen = text::walk_block(&block, &BLOCK, block[0].no)?;
    let mut plate = Plate::Hot;
    let mut title = String::new();
    let mut ms1 = Zeroizing::new(String::new());
    for (i, ln) in &seen {
        let v = ln.split().1.unwrap_or("");
        match *i {
            0 => {
                let parts: Vec<&str> = v.split(' ').collect();
                plate = match parts.as_slice() {
                    ["root", n] => text::decimal(n, (1 << 31) - 1)
                        .and_then(|n| u32::try_from(n).ok())
                        .map(Plate::Root)
                        .ok_or_else(|| text::bad_value(ln, RULE_PLATE))?,
                    ["key", l] => {
                        let mut c = l.chars();
                        match (c.next(), c.next()) {
                            (Some(l), None) if ('A'..='P').contains(&l) => Plate::Key(l),
                            _ => return Err(text::bad_value(ln, RULE_PLATE)),
                        }
                    }
                    ["hot"] => Plate::Hot,
                    _ => return Err(text::bad_value(ln, RULE_PLATE)),
                };
            }
            1 => {
                if v.is_empty() || !title_fits(v) {
                    return Err(text::bad_value(ln, RULE_TITLE));
                }
                title = v.to_owned();
            }
            _ => {
                let ok = v.starts_with("ms1")
                    && v.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
                if !ok {
                    return Err(text::error(ln.no, format!("ms1: {RULE_MS1}")));
                }
                ms1 = Zeroizing::new(v.to_owned());
            }
        }
    }
    Ok(Payload {
        network: network.to_owned(),
        plate,
        title,
        ms1,
    })
}

/// Writes a payload. A title that does not fit is refused as ST-FILE-09 at
/// line 5, the `title` line of the file this would have written (E-SIT-3).
pub fn write(p: &Payload) -> Result<Vec<u8>, FileError> {
    if !title_fits(&p.title) {
        return Err(text::error(5, format!("title {}: {RULE_TITLE}", p.title)));
    }
    let plate = match p.plate {
        Plate::Root(n) => format!("root {n}"),
        Plate::Key(l) => format!("key {l}"),
        Plate::Hot => "hot".to_owned(),
    };
    Ok(format!(
        "{MAGIC} 1\nnetwork {}\n\nplate {plate}\ntitle {}\nms1 {}\n",
        p.network,
        p.title,
        p.ms1.as_str()
    )
    .into_bytes())
}
