use crate::app::common::Failure;
use crate::app::io::Io;
use mr_codec::error::T22_ROOT_FORM;
use mr_codec::seeds::passphrase_ends;
use zeroize::Zeroizing;

/// The warning `--letters none` prints first (spec W-14 stage 3 section 3.1).
pub const NONE_WARNING: &str = "warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1\u{2013}2 name nothing. Its first card must still grow at least one seat from it";

/// The draw rule `--from pills` prints first (spec §7 `mr root`).
pub const TOSS_RULE: &str = "ONE DRAW = ONE PILL TOSSED: shake the bag, take one pill, toss it in your hand, type only the word facing up (never the other side), put the pill back; 22 draws";

/// The line before every prompt for draws (spec §7 `mr root`; errata E166).
pub const NEW_DRAWS: &str = "use new rolls, flips or pills for every root, seed and password: never any that you used before";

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
    ask_new_root_passphrase(io, root, first, again, true, OutsideLimit::Take)
}

/// What a verb does with a root passphrase that [`passphrase_limit_fault`]
/// finds outside a new card's limit.
#[derive(Clone, Copy)]
pub enum OutsideLimit<'a> {
    /// Refuses it (exit 8) after its first entry; the text is what follows
    /// the fault.
    Refuse(&'a str),
    /// Says so and asks the same question again; the text is what follows
    /// the fault.
    AskAgain(&'a str),
    /// Warns and goes on: the verb may grow again what an older root made.
    Warn,
    /// Takes it as typed: the verb makes nothing.
    Take,
}

/// [`ask_root_passphrase`] for a verb that makes something with the
/// passphrase: one outside a new card's limit goes as `outside` says, before
/// `exact` is looked at, since `--passphrase-exact` does not lift the limit;
/// then, unless `exact`, one that begins or ends with a space is
/// refused after its first entry ([`passphrase_edge_line`]; exit 8). Unless
/// `outside` is [`OutsideLimit::Take`], which only a verb that makes nothing
/// passes, one with such a space that was taken draws its note
/// ([`passphrase_edge_note`]).
pub fn ask_new_root_passphrase(
    io: &mut dyn Io,
    root: usize,
    first: &str,
    again: &str,
    exact: bool,
    outside: OutsideLimit<'_>,
) -> Result<Zeroizing<String>, Failure> {
    // The end of input is no answer: refused, as `--passphrase-stdin` is
    // (secmn pp-s1-3, Brian 2026-12-06). An empty line is "none".
    let none = || {
        Failure::invalid(format!(
            "root {root}'s passphrase was asked for on stdin, and none was given"
        ))
    };
    let p = loop {
        let p = io.ask_secret(first)?.ok_or_else(none)?;
        match (passphrase_limit_fault(&p), outside) {
            (Some(fault), OutsideLimit::Refuse(rest)) => {
                return Err(Failure::refused(format!(
                    "root {root}'s passphrase {fault}, so it was not used. {rest}"
                )));
            }
            (Some(fault), OutsideLimit::AskAgain(rest)) => {
                io.stderr_line(&format!(
                    "the passphrase {fault}, so it was not used. {rest}"
                ));
            }
            _ => break p,
        }
    };
    if !exact {
        if let Some(line) = passphrase_edge_line(&p, Some(EMPTY_LINE)) {
            return Err(Failure::refused(line));
        }
    }
    let q = io.ask_secret(again)?.ok_or_else(none)?;
    if *p != *q {
        return Err(mr_codec::Error::RootPassphraseRepeat(root).into());
    }
    if let OutsideLimit::Warn = outside {
        if let Some(w) = mr_codec::seeds::outside_limit_warning("the root's passphrase", &p) {
            io.stderr_line(&format!("warning: {w}"));
        }
    }
    if !p.is_empty() {
        io.stderr_line(T22_ROOT_FORM);
    }
    if !matches!(outside, OutsideLimit::Take) {
        if let Some(note) = passphrase_edge_note(&format!("root {root}'s"), &p) {
            io.stderr_line(&note);
        }
    }
    Ok(p)
}

/// How a prompt takes "no passphrase", for [`passphrase_edge_line`].
pub const EMPTY_LINE: &str = "answer with an empty line";

/// The part remaining after excluding only the edge characters covered by
/// the passphrase warning, and the line ends at the end
/// ([`passphrase_ends`]). Never use this for key derivation.
pub fn passphrase_edge_interior(pass: &str) -> &str {
    passphrase_ends(pass).1
}

/// The refusal of a passphrase from `source` that holds only spaces, tabs or
/// a byte-order mark; `none` says how to give no passphrase, where the
/// question allows that.
pub fn passphrase_only_line(source: &str, none: Option<&str>) -> String {
    let none = none.map_or(String::new(), |n| format!("; for no passphrase, {n}"));
    format!(
        "the passphrase from {source} held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact{none}."
    )
}

/// The note on a passphrase with a space at an end that goes into something
/// made (errata E196); `whose` is `seed 1's` or `root 1's`. `None` for every
/// other one. The line shows nothing of the passphrase.
pub fn passphrase_edge_note(whose: &str, pass: &str) -> Option<String> {
    mr_codec::seeds::passphrase_has_edge(pass).then(|| {
        format!(
            "note: {whose} passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every mr command that reads it needs --passphrase-exact; without that flag mr removes those characters, and another wallet opens."
        )
    })
}

/// The refusal of a passphrase that begins or ends with a space, a tab or a
/// byte-order mark, or holds nothing else; `None` for every other one, the
/// empty one included. Nobody can see that space on paper or on a screen,
/// and the passphrase without it makes another wallet. `none` says how to
/// give no passphrase, where the question allows that. A space is U+0009 or a character whose
/// NFKD form is exactly U+0020, judged before NFKD, so a leading U+00B4 is
/// none. The line shows nothing of the passphrase.
pub fn passphrase_edge_line(pass: &str, none: Option<&str>) -> Option<String> {
    let (line, kept) = passphrase_ends(pass);
    if kept.len() == line.len() {
        None
    } else if kept.is_empty() {
        Some(passphrase_only_line("the prompt", none))
    } else {
        Some(
            "the passphrase from the prompt begins or ends with spaces, tabs or a byte-order mark, so it was not used. Remove them; or, if they are part of the passphrase, give --passphrase-exact, here and every time this passphrase is read."
                .to_owned(),
        )
    }
}

/// The most characters a new card's or plate's passphrase holds.
pub const PASSPHRASE_MAX: usize = 100;

/// What a new card, plate or root takes as its passphrase, for the texts
/// that ask for another one.
pub const PASSPHRASE_LIMIT: &str =
    "a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces";

/// What keeps `pass` out of a new card or a new plate, which take 1 to
/// [`PASSPHRASE_MAX`] printable ASCII characters (ruling of 2026-11-23; no
/// flag lifts it); `None` for one inside the limit, the empty one included.
/// The text shows nothing of the passphrase but a character's place.
pub fn passphrase_limit_fault(pass: &str) -> Option<String> {
    if let Some(at) = pass.chars().position(|c| !matches!(c, ' '..='~')) {
        return Some(format!(
            "holds a character at place {} that is not printable ASCII",
            at + 1
        ));
    }
    // Only ASCII is left: one byte is one character.
    (pass.len() > PASSPHRASE_MAX).then(|| format!("is longer than {PASSPHRASE_MAX} characters"))
}

/// The refusal (exit 8) of a new card's seed passphrase outside the limit;
/// `key` names the seed as `--passphrase KEY=-` does.
pub fn seed_passphrase_refusal(key: &str, pass: &str) -> Option<Failure> {
    passphrase_limit_fault(pass).map(|fault| {
        Failure::refused(format!(
            "seed {key}'s passphrase {fault}, so it was not used. A new card takes {PASSPHRASE_LIMIT}. If this seed already has this passphrase, leave the seed out and give its seat's key from its signer with `--keys`."
        ))
    })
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
