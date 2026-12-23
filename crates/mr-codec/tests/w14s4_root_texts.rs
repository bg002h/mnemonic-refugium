//! W-14 stage 4 Part A: the `mr root` texts and mask helpers are public
//! items of `mr_codec::app::root` (spec S4-1, S4-3). Each text below is a
//! literal copy of the spec block, so a moved text that changes by one byte
//! fails here.

use mr_codec::app::root::{
    ENGRAVE, NONE_WARNING, TOSS_RULE, mask_letters, mask_of_letters, plate_letters_line,
    screen_fingerprint_line,
};
use mr_codec::root::{Source, root_from_draws};

const T5: &str = "warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1\u{2013}2 name nothing. Its first card must still grow at least one seat from it";
const T10: &str = "ONE DRAW = ONE PILL TOSSED: shake the bag, take one pill, toss it in your hand, type only the word facing up (never the other side), put the pill back; 22 draws";
const T23: &str = "engrave this root only after `create` accepts it, as the ms1 string `create` then prints for it; until then the words live on paper at this sitting";
const T21: &str = "this plate names letters B and D: the letters you PLAN to grow from it; its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const A5: &str = "this plate names letters C: the letters you PLAN to grow from it; its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const A6: &str = "this plate names letters B, C and D: the letters you PLAN to grow from it; its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const T22: &str = "this plate names no letter: its first card may grow any letter B \u{2026} P from it, and that card and its kit notes list every letter it grows";
const T14: &str = "root fingerprint with this passphrase: 3c69d3d5 (screen only: compare it with what `mr child` and `create` print; never write it down)";
const A2_FP: &str = "root fingerprint with this passphrase: a7b59809 (screen only: compare it with what `mr child` and `create` print; never write it down)";
const INPUT_P: &str = "orbit sudden lamp vessel cradle ozone fiber humble tunnel walnut eager spice ritual blanket canyon mirror pledge zebra harbor velvet quarter anchor";

#[test]
fn w14s4_app_root_texts_public() {
    // The three texts are `pub const`s (the `use` above) and equal S4-T5, T10, T23.
    let (a, b, c): (&'static str, &'static str, &'static str) = (NONE_WARNING, TOSS_RULE, ENGRAVE);
    assert_eq!(a, T5);
    assert_eq!(b, T10);
    assert_eq!(c, T23);

    // `mask_of_letters` takes `&[String]`.
    let strs = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
    assert_eq!(mask_of_letters(&["B", "D"].map(String::from)), 0x5000);
    assert_eq!(mask_of_letters(&strs(&["C"])), 0x2000);
    assert_eq!(mask_of_letters(&strs(&["none"])), 0);
    // A letter named twice is still one bit (the fold ORs; an XOR would clear it).
    assert_eq!(mask_of_letters(&strs(&["B", "B"])), 0x4000);
    // The ends of the B..P range: P is the lowest bit; A and Q name no seat.
    assert_eq!(mask_of_letters(&strs(&["P"])), 0x0001);
    assert_eq!(mask_of_letters(&strs(&["A", "Q"])), 0);

    assert_eq!(mask_letters(0x5000), "B and D");
    assert_eq!(mask_letters(0x7000), "B, C and D");
    assert_eq!(mask_letters(0x0001), "P");
    assert_eq!(
        mask_letters(0x7fff),
        "B, C, D, E, F, G, H, I, J, K, L, M, N, O and P"
    );

    assert_eq!(plate_letters_line(0x5000), T21);
    assert_eq!(plate_letters_line(0x2000), A5);
    assert_eq!(plate_letters_line(0x7000), A6);
    assert_eq!(plate_letters_line(0), T22);

    let e = root_from_draws(Source::Pills, INPUT_P, 0x5000).expect("input P is a valid root");
    assert_eq!(screen_fingerprint_line(&e, "").expect("fingerprint"), T14);
    let e0 = root_from_draws(Source::Pills, INPUT_P, 0).expect("input P is a valid root");
    assert_eq!(
        screen_fingerprint_line(&e0, "ab").expect("fingerprint"),
        A2_FP
    );
}
