//! The other draw sources of a drawn key (plan S12/S13; spec §8.3, §9.2 to
//! §9.4, §9.1's character check).

use crate::common::{self, Sat};
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;
use sha2::{Digest, Sha256};

const ST_M_01: &str = "how are this seed's random bits drawn? [1] dice, hand-checkable (selected) more rolls, and each word can be checked by hand from its rolls [2] dice, hashed fewer rolls, mixed by SHA-256, so no word can be checked by hand [3] coin flips [4] Entropia pills Press Enter for 1, or type 2, 3 or 4:";
const ST_M_02: &str = "type 1, 2, 3 or 4, or press Enter for 1";
const ST_D_09: &str = "dice, hashed: type your dice rolls (1 to 6; at least 98, 99 recommended), on as many lines as you like, then an empty line to end:";
const ST_D_10_97: &str = "dice: at least 98 rolls, you gave 97";
const ST_D_11: &str = "coin flips: type your 252 coin flips (H or T), on as many lines as you like, then an empty line to end:";
const ST_D_13A: &str = "Entropia pills: first, 7 coin flips (H or T), then an empty line:";
const ST_D_13B: &str = "then the 22 words that landed face up, one draw at a time, on as many lines as you like, then an empty line:";
const ST_D_13C: &str = "last, 3 coin flips (H or T), then an empty line:";
const TOSS_RULE: &str = "ONE DRAW = ONE PILL TOSSED: shake the bag, take one pill, toss it in your hand, type only the word facing up (never the other side), put the pill back; 22 draws";

fn hb_bytes(s: &Sat) -> Vec<u8> {
    std::fs::read(&s.hb).expect("the hand-back was written")
}

/// The letter-C sitting on the approval route (signet, backups skipped): `method`, then the
/// drive's draw lines (`over` changes a prompt's own answer).
fn c_run(method: &str, draw: &[&str], over: &[(&str, usize, &[&str])]) -> Sat {
    let mut d = common::drive::approval_drive("plan-c.txt");
    d.method = method.to_owned();
    d.draw = draw.iter().map(|s| (*s).to_owned()).collect();
    for (rule, nth, keys) in over {
        d = d.over(rule, *nth, keys);
    }
    let rt = common::RuntimeDir::new();
    let (hb, run) =
        common::sit_approval_in(&rt, "plan-c.txt", "", &d, &common::Opts::wrapped(&rt.0));
    Sat { rt, hb, run }
}

/// The keys that type `lines`, each then Enter, then an empty line.
fn typed(lines: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = lines.iter().map(|l| format!("{l}\r")).collect();
    v.push("\r".into());
    v
}

const D1: &str = "Roll one die. Type each result";
/// The letter-C sitting up to the live dice screen, then `f` types at it; the run goes on with
/// the standard answers once the screen is left.
fn dice_manual(f: impl FnOnce(&mut common::Pty)) -> Sat {
    let rt = common::RuntimeDir::new();
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let (_seam, mut p) = common::approval_pty_at(&rt, &approval);
    p.wait_tui_or_end();
    let mut d = common::drive::approval_drive("plan-c.txt");
    d.method = "1".into();
    let mut bodies = common::drive::drive(&mut p, &d.clone().until(D1));
    f(&mut p);
    bodies.extend(common::drive::drive(&mut p, &d));
    let code = p.finish();
    let run = common::drive::run_of(&p, code, &bodies, &[]);
    let hb = rt.0.join("hb");
    Sat { rt, hb, run }
}

fn body_has(p: &mut common::Pty, what: &str) {
    let w = what.to_owned();
    p.wait_body(what, move |b| b.join(" ").contains(&w));
}

const D9: &str = "dice, hashed: type your dice rolls";
const D11: &str = "coin flips: type your";

fn reference() -> Vec<u8> {
    let s = c_run("3", &[&common::c_coins()], &[]);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    hb_bytes(&s)
}

#[test]
fn ms_sit_dice_hand_too_few() {
    // The live dice screen: Enter before 252 bits says how many there are so far.
    let rolls = common::dice_hand();
    let rest = rolls[125..].to_owned();
    let few = rolls[..125].to_owned();
    let s = dice_manual(|p| {
        p.send(&few);
        p.send("\r");
        body_has(p, "250 of 252 bits so far: keep rolling");
        p.send(&rest);
        body_has(p, "stop: 252 bits reached");
        p.send("\r");
    });
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(hb_bytes(&s), reference());
}

#[test]
fn ms_sit_dice_hand_too_many() {
    // The live dice screen counts no roll after the 252 bits.
    let rolls = common::dice_hand();
    let s = dice_manual(|p| {
        p.send(&rolls);
        body_has(p, "stop: 252 bits reached");
        p.send("5");
        body_has(p, "no more rolls count: 252 bits are reached");
        p.send("\r");
    });
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(hb_bytes(&s), reference());
}

#[test]
fn ms_sit_drawn_dice_hand_equals_coins() {
    let rolls = common::dice_hand();
    let s = c_run("1", &[&rolls], &[]);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    assert_eq!(hb_bytes(&s), reference());
}

#[test]
fn ms_sit_drawn_dice_hashed() {
    let rolls = common::dice_hand();
    let used = &rolls[..99];
    let digest = Sha256::digest(used.as_bytes());
    let mut bits: Vec<bool> = vec![false, false, true, false];
    for i in 0..252 {
        bits.push(digest[i / 8] & (0x80 >> (i % 8)) != 0);
    }
    let entropy: Vec<u8> = bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
        .collect();
    let first = typed(&[&rolls[..97]]);
    let first: Vec<&str> = first.iter().map(String::as_str).collect();
    let mut d = common::drive::approval_drive("plan-c.txt");
    d.method = "2".into();
    d.draw = vec![used.to_owned()];
    d = d.over(D9, 0, &first);
    d.brought = Vec::new();
    let rt = common::RuntimeDir::new();
    let (hb, run) =
        common::sit_approval_in(&rt, "plan-c.txt", "", &d, &common::Opts::wrapped(&rt.0));
    let s = Sat { rt, hb, run };
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    // Leg 1: ST-D-09, then ST-D-10 for 97 digits and the prompt again.
    let want = [
        ST_D_09.to_owned(),
        ST_D_10_97.to_owned(),
        ST_D_09.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    let h = handback::parse(&hb_bytes(&s)).expect("parse");
    let seed = Seed::from_entropy(SeedLanguage::English, &entropy, "").expect("seed");
    assert_eq!(h.keys[0].fingerprint, seed.master_fingerprint().to_string());
}

#[test]
fn ms_sit_drawn_pills_equals_coins() {
    let words = common::pill_words();
    let s = c_run(
        "4",
        &[],
        &[
            (
                "Entropia pills: first, 7 coin flips",
                0,
                &["TTHHTHT\r", "\r"],
            ),
            (
                "then the 22 words that landed face up",
                0,
                &[&format!("{words}\r"), "\r"],
            ),
            ("last, 3 coin flips (H or T)", 0, &["HHT\r", "\r"]),
        ],
    );
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(hb_bytes(&s), reference());
    // Leg 1: ST-D-13a, TOSS_RULE, ST-D-13b, ST-D-13c in that order.
    let want = [
        ST_D_13A.to_owned(),
        TOSS_RULE.to_owned(),
        ST_D_13B.to_owned(),
        ST_D_13C.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

#[test]
fn ms_sit_draws_bad_character() {
    // Coins with `X` at 10.
    let coins = common::c_coins();
    let bad = format!("{}X{}", &coins[..9], &coins[10..]);
    let k = typed(&[&bad]);
    let k: Vec<&str> = k.iter().map(String::as_str).collect();
    let s = c_run("3", &[&coins], &[(D11, 0, &k)]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_D_11.to_owned(),
        "coins: character 10 is not H or T: type them again".to_owned(),
        ST_D_11.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(!r.err.contains(&bad[..20]), "the input is echoed: {r:?}");
    // A key that is no roll (`7`) is not counted: the live dice screen says so.
    let rolls = common::dice_hand();
    let s = dice_manual(|p| {
        p.send(&rolls[..2]);
        p.send("7");
        body_has(p, "only the digits 1 to 6 count: that key was not counted");
        p.send(&rolls[2..]);
        body_has(p, "stop: 252 bits reached");
        p.send("\r");
    });
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(hb_bytes(&s), reference());
}

#[test]
fn ms_sit_method_default() {
    let rolls = common::dice_hand();
    // `5`, then an empty answer.
    let s = c_run(
        "1",
        &[&rolls],
        &[
            ("Press Enter for 1, or type 2, 3 or 4", 0, &["5\r"]),
            ("Press Enter for 1, or type 2, 3 or 4", 1, &["\r"]),
        ],
    );
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        format!("Seed C (Bob, cosigner) {ST_M_01}"),
        ST_M_02.to_owned(),
        ST_M_01.to_owned(),
        D1.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert_eq!(hb_bytes(&s), reference());
}

#[test]
fn ms_sit_pills_counts_and_words() {
    let words = common::pill_words();
    let bad: String = words
        .split(' ')
        .enumerate()
        .map(|(i, w)| if i == 2 { "zzz" } else { w })
        .collect::<Vec<_>>()
        .join(" ");
    let (a, b, c) = (
        "Entropia pills: first, 7 coin flips",
        "then the 22 words that landed face up",
        "last, 3 coin flips (H or T)",
    );
    let w = format!("{words}\r");
    let bw = format!("{bad}\r");
    let s = c_run(
        "4",
        &[],
        &[
            (a, 0, &["TTHHTH\r", "\r"]),
            (a, 1, &["TTHHTHT\r", "\r"]),
            (b, 0, &[&bw, "\r"]),
            (b, 1, &[&w, "\r"]),
            (c, 0, &["HHT\r", "\r"]),
        ],
    );
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ST_D_13A.to_owned(),
        "coins: give exactly 7 flips (H/T), you gave 6".to_owned(),
        ST_D_13A.to_owned(),
        ST_D_13B.to_owned(),
        "pills: draw 3 is not a word of the BIP-39 English list".to_owned(),
        ST_D_13B.to_owned(),
        ST_D_13C.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(!r.err.contains("zzz"), "the typed word is echoed: {r:?}");
    assert_eq!(hb_bytes(&s), reference());
}
