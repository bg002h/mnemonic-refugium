//! `cargo run -p mr-codec --example rekey-mr1 FILE...`: stored mr1 test cards
//! whose md1 part holds its keys in the old field (0x02, 65 bytes a key) become
//! cards of today's form (field 0x06, 69 bytes). The parent fingerprint of such
//! a key is not known: `00000000`. The card's set id and digest change with it.

use std::collections::{BTreeMap, HashSet};

use md_codec::bitstream::BitReader;
use md_codec::decode::{DecodeOpts, decode_payload_with_opts};
use md_codec::{AccountKey, Descriptor};
use mr_codec::card::{self, BitRun};
use mr_codec::rows::CardRows;
use mr_codec::{Network, chunked, header};

/// The field that held the keys before 0x06.
const OLD_PUBKEYS: u8 = 0x02;

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Puts the keys of `d`'s old field in today's; whether it had one.
fn rekey_payload(d: &mut Descriptor) -> Result<bool, String> {
    let unknown = &d.tlv.unknown;
    let Some(at) = unknown.iter().position(|(t, _, _)| *t == OLD_PUBKEYS) else {
        return Ok(false);
    };
    let (_, bytes, bits) = d.tlv.unknown.remove(at);
    let width = usize::from(d.key_index_width());
    let mut r = BitReader::with_bit_limit(&bytes, bits);
    let mut keys = Vec::new();
    while r.remaining_bits() >= width + 65 * 8 {
        let slot = r.read_bits(width).map_err(text)? as u8;
        let mut key = [0u8; 65];
        for b in &mut key {
            *b = r.read_bits(8).map_err(text)? as u8;
        }
        keys.push((slot, AccountKey::with_unknown_parent(key)));
    }
    d.tlv.pubkeys = Some(keys);
    Ok(true)
}

/// The strings of the card `old` in today's form, or `None` when no shape of
/// it holds the old field.
fn rekey_card(old: &[&str]) -> Result<Option<Vec<String>>, String> {
    let network = Network::Testnet;
    let run = chunked::check_set(old)
        .and_then(|s| s.content_run())
        .map_err(text)?;
    let head = header::decode(&run.to_symbols(), &CardRows).map_err(text)?;
    let h = &head.header;
    let mut at = head.symbols * header::SYMBOL_BITS;
    let mut any = false;
    let mut shapes = Vec::new();
    for k in 0..h.shape_count() {
        let rest = run.tail(at);
        let p = match head.total_bits.get(k) {
            Some(&bits) => BitRun::new(rest.bytes(), bits).map_err(text)?,
            None => rest,
        };
        at += p.bit_len();
        let seats = match k {
            0 => h.shape0_mapping.as_deref(),
            _ => Some(h.more_shapes[k - 1].mapping.as_slice()),
        };
        let rounds = h.rounds.as_deref();
        let p = match (h.purpose_number(), seats) {
            (None, _) => p,
            (Some(n), None) => card::rebuild_pplus_at(&p, n, rounds, network).map_err(text)?,
            (Some(n), Some(s)) => {
                card::rebuild_pplus_seats(&p, n, s, rounds, network).map_err(text)?
            }
        };
        let mut opts = DecodeOpts::partial();
        opts.allow_unknown_fields = true;
        let mut d = decode_payload_with_opts(p.bytes(), p.bit_len(), opts).map_err(text)?;
        any |= rekey_payload(&mut d)?;
        shapes.push(d);
    }
    if !any {
        return Ok(None);
    }
    chunked::encode_card_shapes(h, &shapes, network)
        .map(Some)
        .map_err(text)
}

/// What stands between two strings of a card in `text`, when it is only
/// spaces, line ends, quotes and commas.
fn gap<'a>(text: &'a str, before: &str, at: usize) -> Option<&'a str> {
    let end = text[..at].rfind(before)? + before.len();
    let gap = &text[end..at];
    (!gap.is_empty() && !gap.contains(|c: char| c.is_alphanumeric())).then_some(gap)
}

/// `text` with the strings `old` replaced by `new`, which may be more: the
/// further ones follow the last one, set apart as the strings before are.
/// `None` when the text gives no such place.
fn replaced(text: &str, old: &[&str], new: &[String]) -> Option<String> {
    let (last, more) = new.split_at(old.len());
    let mut out = text.to_owned();
    if !more.is_empty() {
        let [.., before, end] = old else { return None };
        out = String::new();
        let mut from = 0;
        for (at, _) in text.match_indices(end) {
            let gap = gap(text, before, at)?;
            out.push_str(&text[from..at + end.len()]);
            for word in more {
                out.push_str(gap);
                out.push_str(word);
            }
            from = at + end.len();
        }
        out.push_str(&text[from..]);
    }
    for (a, b) in old.iter().zip(last) {
        out = out.replace(a, b);
    }
    Some(out)
}

/// `text` with each whole old card made again, how many, and a line for each
/// card that a person has to look at.
fn rekey(text: &str) -> (String, usize, Vec<String>) {
    let mut seen = HashSet::new();
    let mut sets: BTreeMap<(u32, u8), BTreeMap<u8, &str>> = BTreeMap::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        if !word.starts_with("mr1") || !seen.insert(word) {
            continue;
        }
        if let Ok(c) = chunked::read_chunk(word) {
            sets.entry((c.header.set_id, c.header.count))
                .or_default()
                .insert(c.header.index, word);
        }
    }
    let mut look = Vec::new();
    let mut out = text.to_owned();
    let mut done = 0;
    for ((id, count), strings) in sets {
        let old: Vec<&str> = strings.values().copied().collect();
        if old.len() != usize::from(count) {
            look.push(format!("{id:05x}: {} of {count} strings here", old.len()));
            continue;
        }
        match rekey_card(&old) {
            Ok(None) => {}
            Err(e) => look.push(format!("{id:05x}: {e}")),
            Ok(Some(new)) => {
                if let Some(text) = replaced(&out, &old, &new) {
                    out = text;
                    done += 1;
                    if new.len() != old.len() {
                        look.push(format!(
                            "{id:05x}: made again, {count} strings became {}: correct each count beside it",
                            new.len()
                        ));
                    }
                } else {
                    look.push(format!(
                        "{id:05x}: {count} strings become {}: {}",
                        new.len(),
                        new.join(" ")
                    ));
                }
            }
        }
    }
    (out, done, look)
}

fn main() -> std::process::ExitCode {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: cargo run -p mr-codec --example rekey-mr1 FILE...");
        return std::process::ExitCode::FAILURE;
    }
    for path in &files {
        let old = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("rekey-mr1: {path}: {e}");
                return std::process::ExitCode::FAILURE;
            }
        };
        let (new, done, look) = rekey(&old);
        if new != old {
            if let Err(e) = std::fs::write(path, new) {
                eprintln!("rekey-mr1: {path}: {e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        println!("{path}: {done} made again, {} to look at", look.len());
        for line in look {
            println!("  {line}");
        }
    }
    std::process::ExitCode::SUCCESS
}
