//! E-SIT-83: a plate is titled by where it may go. The full title is the page
//! form (a backup page, and every sitting text that names a page); the short
//! form is the steel and payload form (`title_fits`: at most 18 characters,
//! upper case).

use mr_codec::sitting::payload::Plate;
use std::fmt::Write as _;
use zeroize::Zeroizing;

/// The words, numbered, four to a line (§11.2 step 1's layout).
pub(crate) fn word_lines(words: &str) -> Vec<Zeroizing<String>> {
    let words: Vec<&str> = words.split(' ').collect();
    words
        .chunks(4)
        .enumerate()
        .map(|(r, row)| {
            // Sized up front (a row is at most 50 bytes for the English list), so
            // nothing reallocates and no temporary holds the words.
            let mut line = Zeroizing::new(String::with_capacity(160));
            for (c, w) in row.iter().enumerate() {
                if c > 0 {
                    line.push_str("  ");
                }
                let _ = write!(line, "{:>2} {w:<8}", r * 4 + c + 1);
            }
            let len = line.trim_end().len();
            line.truncate(len);
            line
        })
        .collect()
}

/// The `ms1` string in groups of 4, at most 10 groups to a line, so no terminal wraps a
/// short last group onto a line of its own (E-SIT-59).
pub(crate) fn ms1_lines(ms1: &str) -> Vec<Zeroizing<String>> {
    let groups: Vec<&str> = ms1
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    groups
        .chunks(10)
        .map(|row| Zeroizing::new(row.join(" ")))
        .collect()
}

/// The page title of `plate`: root n `ROOT <n>: OFFLINE COMPUTER ONLY`, a seed
/// `SEED <L>: SIGNING DEVICE ONLY`; `letter` is the seed's letter (used by the
/// phone wallet seed, `HOT SEED <L>`, only; a key carries its own).
pub(crate) fn page_title(plate: &Plate, letter: char) -> String {
    match plate {
        Plate::Root(n) => format!("ROOT {n}: OFFLINE COMPUTER ONLY"),
        Plate::Key(l) => format!("SEED {l}: SIGNING DEVICE ONLY"),
        Plate::Hot => format!("HOT SEED {letter}"),
    }
}

/// The steel and payload title of `plate` (`title_fits`: at most 18 characters):
/// `ROOT <n>: OFFLINE PC` for n of 1 to 9, `ROOT: OFFLINE PC` above, `SEED <L>: DEVICE`.
pub(crate) fn steel_title(plate: &Plate, letter: char) -> String {
    match plate {
        Plate::Root(n) if *n <= 9 => format!("ROOT {n}: OFFLINE PC"),
        Plate::Root(_) => "ROOT: OFFLINE PC".to_owned(),
        Plate::Key(l) => format!("SEED {l}: DEVICE"),
        Plate::Hot => format!("HOT SEED {letter}"),
    }
}
