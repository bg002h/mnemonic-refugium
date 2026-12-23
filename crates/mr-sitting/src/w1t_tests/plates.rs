//! The `Plates password` row's seam and frame rows (spec §T9.2, §T16), on the approval route
//! (a practice, the one in-process route-2 Driver): the RNG seam is a `fn` pointer; each test
//! is its own process under nextest, so the seams below keep their counters in statics.
use super::pline::{Bot, emu_folder, free_port, practice_line};
use super::{Driver, seam_b};

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

const PW_01: &str = "plates password. The SeedHammer cuts";
const PW6_ROW1: &str = " 1 huge       2 eye        3 agree      4 please";

fn text(d: &Driver) -> String {
    d.rows().join(" ")
}

fn has(d: &Driver, needle: &str) -> bool {
    text(d).contains(needle)
}

/// Empties the practice's pre-filled answer (a typed answer is appended to it).
fn clear(d: &mut Driver) {
    d.keys(&[0x7f; 80]);
}

/// The one-seed practice at the first screen of the `Plates password` row.
fn to_row() -> Driver {
    let mut d = Driver::practice("one-seed");
    d.enter_until(PW_01, 60);
    d
}

#[test]
fn ms_w1t_plates_source_os() {
    let mut d = to_row();
    d.keys(b"12\r");
    d.keys(b"\r");
    let t = text(&d);
    assert!(t.contains("plates password, 12 words:"), "{t}");
    let rows = d.rows();
    assert!(rows.iter().any(|r| r == PW6_ROW1), "{rows:?}");
    // The practice shows the published words: the 12 of them, no checksum word to find.
    assert!(rows.iter().any(|r| r.starts_with(" 9 problem")), "{rows:?}");
    d.keys(b"\r");
    assert!(has(&d, "type word 4 and word 11"), "{}", text(&d));
}

#[test]
fn ms_w1t_plates_source_dice_hand() {
    let mut d = to_row();
    d.keys(b"\r");
    d.keys(b"1\r");
    assert!(
        has(&d, "66 bits are needed, about 40 rolls"),
        "{}",
        text(&d)
    );
    // The practice fills in its published rolls: take them out, then type these.
    clear(&mut d);
    let rolls = "234333331321122122141423414123123";
    for r in rolls[..32].chars() {
        d.keys(&[r as u8]);
    }
    assert!(!has(&d, "stop: 66 bits reached"), "{}", text(&d));
    d.keys(&[rolls.as_bytes()[32]]);
    assert!(has(&d, "stop: 66 bits reached"), "{}", text(&d));
    d.keys(b"\r");
    let rows = d.rows();
    assert!(has(&d, "plates password, 6 words:"), "{}", text(&d));
    assert!(
        rows.iter().any(|r| r.starts_with(" 1 ")) && rows.iter().any(|r| r.starts_with(" 5 ")),
        "{rows:?}"
    );
}

#[test]
fn ms_w1t_plates_check() {
    let mut d = to_row();
    d.keys(b"\r");
    d.keys(b"\r");
    d.keys(b"\r");
    assert!(has(&d, "type word 1 and word 5"), "{}", text(&d));
    // Wrong words, then the right two in the wrong order (plan leg L4).
    for wrong in [&b"huge please\r"[..], &b"holiday huge\r"[..]] {
        clear(&mut d);
        d.keys(wrong);
        let rows = d.rows();
        assert!(
            rows[..2]
                .join(" ")
                .contains("those are not words 1 and 5 of the plates password"),
            "{rows:?}"
        );
        let t = text(&d);
        let at8 = t.find("those are not words 1 and 5").expect("ST-PW-08");
        let at6 = t.find("plates password, 6 words:").expect("ST-PW-06");
        assert!(at8 < at6, "{t}");
        assert!(rows.iter().any(|r| r == PW6_ROW1), "{rows:?}");
        d.keys(b"\r");
        assert!(has(&d, "type word 1 and word 5"), "{}", text(&d));
    }
    clear(&mut d);
    d.keys(b"HUGE   holiday\r");
    assert!(
        has(
            &d,
            "plates password set: the sealed payload for the SeedHammer is encrypted with it"
        ),
        "{}",
        text(&d)
    );
}

/// §T9.2 step 2: the words draw fails once; the row says so and asks the source again. (K7.2
/// step 3's iv draw failure has no practice twin: a practice draws its iv from the OS, K7.8,
/// steel.rs; ST-HARD-03 and its order before ST-SH-30 are `ms_steel_plates_write_failure_r2`'s.)
#[test]
fn ms_w1t_plates_rng_fail() {
    static WORDS: AtomicUsize = AtomicUsize::new(0);
    fn seam(buf: &mut [u8]) -> io::Result<()> {
        // The words draw (9 bytes) fails once; everything else works (the practice draws only
        // the plates password's randomness from the seam).
        if buf.len() == 9 && WORDS.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(io::Error::other("seam words"));
        }
        seam_b(buf)
    }
    let mut d = Driver::practice("one-seed");
    d.rng(seam);
    d.enter_until(PW_01, 60);
    d.keys(b"\r");
    d.keys(b"\r");
    let t = text(&d);
    assert!(
        t.contains("this computer's random source failed (seam words): choose another way to draw the words"),
        "{t}"
    );
    assert!(t.contains("how are the 6 words drawn?"), "{t}");
    d.keys(b"\r");
    let t = text(&d);
    assert!(t.contains("plates password, 6 words:"), "{t}");
    d.enter_until(
        "plates password set: the sealed payload for the SeedHammer is encrypted with it",
        8,
    );
}

#[test]
fn ms_w1t_line_plates_password() {
    let mut bot = Bot::new();
    let r = practice_line(
        "one-seed",
        Some((emu_folder("plp"), free_port())),
        &mut |ctx, said| Some(bot.answer(ctx, said)),
    );
    assert_eq!(r.code, 0, "{}", r.text());
    let at = |needle: &str| {
        r.lines
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("no line holds {needle:?}: {:?}", r.lines))
    };
    let pw = at("plates password. The SeedHammer cuts");
    let words = at("plates password, 6 words:");
    let order = [
        pw,
        at("how are the 6 words drawn?"),
        words,
        at(PW6_ROW1),
        // the ST-UI-01 after the words
        r.lines[words..]
            .iter()
            .position(|l| l == "press Enter to go on")
            .expect("ST-UI-01")
            + words,
        at("check: type word 1 and word 5 of the plates password"),
        at("plates password set: the sealed payload for the SeedHammer is encrypted with it"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
}

#[test]
fn ms_w1t_plates_password_back() {
    let mut d = to_row();
    d.keys(b"\r");
    d.keys(b"\r");
    d.keys(b"\r"); // ST-UI-01 after the words
    d.keys(b"\r"); // the check, its words filled in
    d.enter_until("payload 1 of 1:", 6);
    d.esc();
    d.choose_label("  Plates password", 0);
    d.keys(b"\r");
    // Going back runs the row's steps again (SI-7c); the row, once set, shows ST-PW-10.
    d.enter_until("the plates password is set for this session", 40);
    let rows = d.rows();
    // ST-PW-10 is 65 characters: wrapped at spaces in the body's 53 columns.
    assert_eq!(
        rows[..2].join(" "),
        "the plates password is set for this session and cannot be changed",
        "{rows:?}"
    );
    assert!(rows.iter().any(|r| r == PW6_ROW1), "{rows:?}");
    assert!(
        rows.iter().any(|r| r == " 5 holiday    6 cotton"),
        "{rows:?}"
    );
    assert!(rows.iter().any(|r| r == "press Enter to go on"), "{rows:?}");
    assert!(
        !super::steps::list(&d).iter().any(|r| r.starts_with('!')),
        "a row is marked !: {:?}",
        super::steps::list(&d)
    );
}
