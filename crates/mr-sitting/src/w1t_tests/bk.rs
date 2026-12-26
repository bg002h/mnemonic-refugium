//! ---- S19: the cost set and the confirmation (§T7.3, §T7.4). Run on the approval route (a practice). ----
use super::steps::{ST_T_11_BITS, list, row_of, text};
use super::{C_COINS, C_WORDS, Driver, unbroken};

const ST_BK_01_C: &str = "take the new answer for Seed C, random bits, in place of the one kept from before? That costs:";
const ST_BK_02_C: &str = "- Seed C (Bob, creator) gets new words: its words were already shown, so its plate \"SEED C: SIGNING DEVICE ONLY\" and any paper copy of its words is then wrong. Destroy it (grind or cut through every character of a plate; burn paper) and make the new one when this sitting shows it";
const ST_T_09: &str = "y: yes  n or Esc: no";

/// Practice case `one-seed`, at Seed C's plate checked ("it matches"): its words were shown.
fn one_seed_checked() -> Driver {
    let mut d = Driver::practice("one-seed");
    d.enter_until("is checked: it matches", 40);
    d
}

/// Back to Seed C's random bits at the step list, `c` to change it, a new draw (dice, hashed,
/// 99 rolls: the practice's coin flips and method digit are cleared first) up to the question.
fn new_draw(d: &mut Driver) {
    d.keys(b"c");
    d.keys(b"\x7f2\r");
    d.keys(&[0x7f; 400]);
    // Not a published practice vector (that draw is refused): a scrambled sequence.
    let rolls: String = (0..99u32)
        .map(|i| char::from(b'1' + u8::try_from((i * i * 5 + i / 2 + 3) % 6).expect("a digit")))
        .collect();
    d.keys(rolls.as_bytes());
    d.keys(b"\r\r");
}

/// §T3.3 item 7: the change confirmation (§T7.3) is a centred, titled box with its keys inside.
#[test]
fn ms_w1t_overlay_box_change() {
    let mut d = one_seed_checked();
    d.esc();
    let to = row_of(&d, "  random bits", 0);
    d.choose(to);
    d.keys(b"\r");
    new_draw(&mut d);
    let text = super::look::check_box(&d, "Change", ST_T_09);
    assert!(
        text.join(" ").starts_with("take the new answer for Seed C"),
        "{text:?}"
    );
    d.keys(b"n");
    assert!(
        !super::screen(&d.frame(), 80, 24)
            .iter()
            .any(|r| r.contains("Change")),
        "box left open"
    );
}

#[test]
fn ms_w1t_back_words_shown_confirm() {
    let mut d = one_seed_checked();
    let before = list(&d);
    d.esc();
    let to = row_of(&d, "  random bits", 0);
    d.choose(to);
    d.keys(b"\r");
    let t = text(&d);
    assert!(t.contains(ST_T_11_BITS), "{}", d.rows_text());
    assert!(
        !t.contains("take the new answer for"),
        "an overlay on going back:\n{}",
        d.rows_text()
    );
    new_draw(&mut d);
    let t = text(&d);
    assert!(t.contains(ST_BK_01_C), "no ST-BK-01:\n{}", d.rows_text());
    assert!(
        t.contains(ST_BK_02_C),
        "no ST-BK-02 (a):\n{}",
        d.rows_text()
    );
    assert_eq!(d.key_line(), ST_T_09, "{}", d.rows_text());
    d.keys(b"n");
    assert!(
        text(&d).contains(ST_T_11_BITS),
        "after n, ST-T-11 again:\n{}",
        d.rows_text()
    );
    d.esc();
    let after = list(&d);
    assert!(
        !after.iter().any(|r| r.starts_with('!')),
        "a row was marked ! after n: {after:?} (before: {before:?})"
    );
    d.esc();
    new_draw(&mut d);
    assert!(text(&d).contains(ST_BK_01_C), "{}", d.rows_text());
    d.keys(b"y");
    let l = list(&d);
    let pass = row_of(&d, "  passphrase", 0);
    assert!(
        l[pass].starts_with('!'),
        "the passphrase row is not marked !: {l:?}"
    );
    d.esc();
    assert_eq!(d.chosen().expect("focus").0, pass);
}

/// Q3 (Brian 2026-12-03, reaffirmed 2026-12-04): the seed form of a brought
/// seed shows the words as they are typed, and the lines already entered.
#[test]
fn ms_w1t_seed_form_echoes_brought_words() {
    let mut d = Driver::practice("brought-phone-1");
    d.enter_until("Scan the ms1 code or CompactSeedQR from the backup", 10);
    // The practice's own words are cleared, then two lines are typed.
    d.keys(&[0x7f; 400]);
    d.keys(b"point day chuckle\r");
    d.keys(b"bottom maze");
    let t = d.rows_text();
    assert!(
        t.contains("point day chuckle") && t.contains("bottom maze"),
        "the brought seed's words are not echoed:\n{t}"
    );
}

const ROOT_PASS: &str =
    "kept from before: the passphrase. Press Enter to keep it, or c to change it";

/// Back to Root 1's passphrase and its random bits of the practice case `full-1` (at the phone
/// wallet seed's paper plate checked), with the cost sets of the change (§T7.3).
#[test]
fn ms_w1t_back_root_pass_grown_words() {
    const ST_BK_01_P: &str = "take the new answer for Root 1, passphrase, in place of the one kept from before? That costs:";
    const D_A: &str = "- Seed D (Carol, Heir), grown from root 1 gets new words: its words were already shown, so its plate \"SEED D: SIGNING DEVICE ONLY\" and any paper copy of its words is then wrong.";
    let mut d = Driver::practice("full-1");
    d.enter_until(
        "seed D's plate \"SEED D: SIGNING DEVICE ONLY\" is checked: it matches",
        200,
    );
    d.esc();
    // The passphrase rows: Dave's, Erin's, then Root 1's.
    d.choose_label("  passphrase", 2);
    d.keys(b"\r");
    let t = text(&d);
    assert!(t.contains(ROOT_PASS), "{}", d.rows_text());
    assert!(
        !t.contains("take the new answer for"),
        "an overlay on going back:\n{}",
        d.rows_text()
    );
    // The practice's passphrase and its mistyped copy are cleared, then `r` twice.
    d.keys(b"c");
    d.keys(&[0x7f; 40]);
    d.keys(b"r\r");
    d.keys(&[0x7f; 40]);
    d.keys(b"r\r");
    let t = text(&d);
    assert!(t.contains(ST_BK_01_P), "no ST-BK-01:\n{}", d.rows_text());
    assert!(t.contains(D_A), "ST-BK-02 for D:\n{}", d.rows_text());
    // Seed B's words are never shown on this route (no `Words seed L` row, spec 3.2): no line.
    assert_eq!(
        t.matches("gets new words").count(),
        1,
        "only seed D's line:\n{}",
        d.rows_text()
    );

    // The same case with every plate done (the phone wallet seed's too), back to Root 1's draw.
    let mut d = Driver::practice("full-1");
    d.enter_until(
        "the phone wallet seed's plate \"HOT SEED G\" is checked: it matches",
        400,
    );
    d.esc();
    d.choose_label("  random bits", 0);
    d.keys(b"\r");
    assert!(text(&d).contains(ST_T_11_BITS), "{}", d.rows_text());
    new_draw(&mut d);
    let r = d.rows();
    assert!(
        r[0].starts_with("take the new answer for Root 1, random bits"),
        "the overlay does not open at ST-BK-01:\n{}",
        d.rows_text()
    );
    let kl = d.key_line();
    assert_eq!(kl, format!("{ST_T_09}  PgUp/PgDn: scroll"));
    // The whole overlay, taller than the box of 80 x 24: at 80 x 50.
    d.size(80, 50);
    let t = text(&d);
    d.size(80, 24);
    let at = |m: &str| t.find(m);
    let (r1, dd) = (
        at("- Root 1 (Alice, creator) gets new words"),
        at("- Seed D (Carol, Heir), grown from root 1 gets new words"),
    );
    assert!(
        r1.is_some() && dd.is_some() && r1 < dd,
        "ST-BK-02 (a) for root 1, then D:\n{}",
        d.rows_text()
    );
    assert!(
        t.contains("- the phone wallet seed gets new words"),
        "no (b) for the phone wallet seed:\n{t}"
    );
}

/// A jump out of a typed backup check ends that block: a passphrase typed twice after it is
/// asked for twice.
#[test]
fn practice_passphrase_after_a_jump_out_of_a_check() {
    let mut d = Driver::practice("full-1");
    d.enter_until("Check seed D from its backup", 200);
    d.esc();
    d.choose_label("  passphrase", 2);
    d.keys(b"\r");
    assert!(text(&d).contains(ROOT_PASS), "{}", d.rows_text());
    // Enter takes the filled-in passphrase: the second one is asked for, not answered with nothing.
    d.keys(b"c\r");
    let t = text(&d);
    assert!(
        !t.contains("the two passphrases differ") && t.contains("the same passphrase again:"),
        "{}",
        d.rows_text()
    );
}

/// Root 1's 237 coin flips (base `common::root_coins`).
pub(super) const ROOT_COINS: &str = "HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTT|HHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTT|HTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHT|TTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHT|HTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT";

const K_WORDS: &str = "point day chuckle bottom maze lady security inside proud arm immense original twist fiber bundle sting balance nation mix pluck able goose siren scrap";

/// plan-full.txt's words for the plate checks: root 1 (the root coins),
/// seed D (grown, no passphrase) and the phone wallet seed (the first free
/// child of seed B at 12 words, taken letters B, C, D and K).
fn full_words() -> [String; 3] {
    use mr_codec::header::ChildLength;
    use mr_codec::seeds::{Seed, SeedLanguage};
    let root = &unbroken(
        "anxiety above pledge enforce zzz play vendor pact engage zzz ball curve blue need zzz weapon monster flee thumb zzz reward defy mystery exchange zzz farm grab sponsor drastic",
    );
    let e: [u8; 32] = mr_codec::root::words_entropy(root)
        .expect("root words")
        .to_vec()
        .try_into()
        .expect("32 bytes");
    let m = mr_codec::root::root_master(&e, "").expect("master");
    let seed = |l: u8| {
        let w = mr_codec::bip85::grown(&m, 1, l).expect("grown").words;
        let e = mr_codec::root::words_entropy(&w).expect("words").to_vec();
        Seed::from_entropy(SeedLanguage::English, &e, "").expect("seed")
    };
    let taken: std::collections::BTreeSet<u8> = [1u8, 2, 3, 10].into_iter().collect();
    let (_, child) = mr_codec::history::search_above(&seed(1), ChildLength::Words12, &taken, None)
        .expect("a free child");
    [
        root.to_owned(),
        mr_codec::bip85::grown(&m, 1, 3)
            .expect("grown")
            .words
            .to_string(),
        child.words_text().to_string(),
    ]
}

/// Answers whatever the newest prompt on screen asks, until `stop` holds:
/// brought K, coin flips for every draw, plate checks from `full_words`,
/// `y` for every plate question, empty lines for the rest.
pub(super) fn auto_to(d: &mut Driver, stop: impl Fn(&Driver) -> bool) {
    let [root, dw, hot] = full_words();
    let table: Vec<(&str, String)> = vec![
        (
            "Scan the ms1 code or CompactSeedQR from the backup",
            K_WORDS.to_owned(),
        ),
        ("how are this seed's random bits drawn", "3".to_owned()),
        ("how are the 6 words drawn", "3".to_owned()),
        ("type your 237 coin flips", unbroken(ROOT_COINS)),
        ("type your 252 coin flips", C_COINS.to_owned()),
        ("type your 66 coin flips", super::PW_FLIPS.to_owned()),
        ("type word 1 and word 5", "huge holiday".to_owned()),
        ("written or engraved correctly? y = yes", "y".to_owned()),
        ("Engrave a new plate for it? (y/n)", "y".to_owned()),
        ("Check root 1 from its backup", root),
        ("Check seed D from its backup", dw),
        ("Check seed C from its backup", C_WORDS.to_owned()),
        ("Check seed K from its backup", K_WORDS.to_owned()),
        ("Check the phone wallet seed", hot),
        (
            "Enter to continue to mint and check one creator photo",
            "individual".to_owned(),
        ),
    ];
    let mut last: Option<usize> = None;
    for _ in 0..200 {
        if stop(d) {
            return;
        }
        let t = text(d);
        if t.contains("this is not the seed") || t.contains("the keys differ") {
            panic!("a check failed:\n{}", d.rows_text());
        }
        let mut best: Option<(usize, usize)> = None;
        for (i, (m, _)) in table.iter().enumerate() {
            if let Some(p) = t.rfind(m) {
                if best.is_none_or(|(q, _)| p > q) {
                    best = Some((p, i));
                }
            }
        }
        // A secret answer is not echoed: answer each prompt once, then
        // empty lines until another prompt of the table is the newest.
        let line: &str = match best {
            Some((_, i)) if last != Some(i) => {
                last = Some(i);
                &table[i].1
            }
            _ => "",
        };
        d.keys(format!("{line}\r").as_bytes());
    }
    panic!("the stop never held:\n{}", d.rows_text());
}

// ---- RED row, architect-walk1205-rulings F7 ----
