use crate::app::common::Failure;
use crate::app::io::Io;
use mr_codec::error::T22_ROOT_FORM;
use zeroize::Zeroizing;

/// The warning `--letters none` prints first (spec W-14 stage 3 section 3.1).
pub const NONE_WARNING: &str = "warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1\u{2013}2 name nothing. Its first card must still grow at least one seat from it";

/// The draw rule `--from pills` prints first (spec §7 `mr root`).
pub const TOSS_RULE: &str = "ONE DRAW = ONE PILL TOSSED: shake the bag, take one pill, toss it in your hand, type only the word facing up (never the other side), put the pill back; 22 draws";

/// The engrave line (spec §7 `mr root`).
pub const ENGRAVE: &str = "engrave this root only after `create` accepts it, as the ms1 string `create` then prints for it; until then the words live on paper at this sitting";

/// The root's passphrase and its repeat, each at its own prompt (echo off
/// on a terminal; empty = none; the end of input is refused, exit 2). A repeat
/// that differs is T7; a non-empty passphrase is followed at once by T22's
/// root form, on stderr (spec §5c *Root mode*).
pub fn ask_root_passphrase(
    io: &mut dyn Io,
    root: usize,
    first: &str,
    again: &str,
) -> Result<Zeroizing<String>, Failure> {
    // The end of input is no answer: refused, as `--passphrase-stdin` is
    // (secmn pp-s1-3, Brian 2026-12-06). An empty line is "none".
    let none = || {
        Failure::invalid(format!(
            "root {root}'s passphrase was asked for on stdin, and none was given"
        ))
    };
    let p = io.ask_secret(first)?.ok_or_else(none)?;
    let q = io.ask_secret(again)?.ok_or_else(none)?;
    if *p != *q {
        return Err(mr_codec::Error::RootPassphraseRepeat(root).into());
    }
    if !p.is_empty() {
        io.stderr_line(T22_ROOT_FORM);
    }
    Ok(p)
}

/// The 15-bit mask of `letters` (letter B its top bit).
///
/// Each item must be exactly one of "B" … "P" or "none" (mr's `--letters`
/// parser and mr-gui's letters-file check ensure it); this function does not
/// check. It reads only an item's first byte: "none", "", "A", "Q" and any
/// lower-case letter add no bit (so a list of only such items gives mask 0,
/// the none mask), "None" adds N's bit, "BX" adds B's, and a first byte
/// below `A` overflows (a panic where overflow checks are on). A letter
/// named twice is one bit.
pub fn mask_of_letters(letters: &[String]) -> u16 {
    letters
        .iter()
        .filter_map(|l| l.bytes().next())
        .map(|c| c - b'A')
        .filter(|l| (1..=15).contains(l))
        .fold(0u16, |m, l| m | (1 << (15 - l)))
}

/// The letters of `mask`, in order B … P, as "B", "B and D", "B, C and D".
pub fn mask_letters(mask: u16) -> String {
    let ls: Vec<char> = (1..=15u8)
        .filter(|l| mask & (1 << (15 - l)) != 0)
        .map(crate::header::letter_char)
        .collect();
    crate::seeds::and_list(&ls)
}

/// The "this plate names ..." line `mr root` prints on stdout after the
/// words: for mask 0 the none form, otherwise the letters form naming
/// `mask_letters(mask)`.
pub fn plate_letters_line(mask: u16) -> String {
    if mask == 0 {
        "this plate names no letter: its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows".to_string()
    } else {
        format!(
            "this plate names letters {}: the letters you PLAN to grow from it; its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows",
            mask_letters(mask)
        )
    }
}

/// The screen-only fingerprint line of a root made with `passphrase`:
/// the master fingerprint of `entropy` and `passphrase`, in `mr root`'s form.
/// The error is `root_master`'s.
pub fn screen_fingerprint_line(
    entropy: &[u8; 32],
    passphrase: &str,
) -> Result<String, crate::Error> {
    let fp = crate::root::root_master(entropy, passphrase)?
        .fingerprint(&bitcoin::secp256k1::Secp256k1::new());
    Ok(format!(
        "root fingerprint with this passphrase: {fp} (screen only: compare it with what `mr child` and `create` print; never write it down)"
    ))
}
