//! W1T line-mode rows (`ms_w1t_*` that run the real `mr-sitting` binary in line mode).

use crate::common;
use crate::kit::{flat_order, steel, steel_drive};
use crate::sit_hot::{full_found_for_w1t, hand_back_text};

/// §T11.1: I2's `hot` line ends with the child's letter, and no token of I2 but the
/// first of its line is a BIP-39 English word.
#[test]
fn ms_w1t_hot_line_letter() {
    let (s, child) = full_found_for_w1t();
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let text = hand_back_text(&s);
    let line = text
        .lines()
        .find(|l| l.starts_with("hot "))
        .expect("a hot line");
    let c = char::from(b'A' + child.letter());
    assert!(
        line.ends_with(&format!(" {c}")) && line.split(' ').count() == 5,
        "{line}"
    );
    let en = mr_codec::seeds::SeedLanguage::English.words();
    for l in text.lines() {
        for tok in l.split(' ').skip(1) {
            assert!(!en.contains(&tok), "a word of the English list in I2: {l}");
        }
    }
    let _ = common::fixture("plan-full.txt");
}

/// §T9.2 step 1: a count of 5, 13, `06` or `x` is ST-PW-02 then ST-PW-01 again; empty
/// is 6; plan leg L3: ` 7 ` is 7.
#[test]
fn ms_w1t_plates_count() {
    let count = "Press Enter for 6, or type 6 to 12:";
    let mut d = steel_drive(true);
    for (n, k) in ["5\r", "13\r", "06\r", "x\r", " 7 \r"].iter().enumerate() {
        d = d.over(count, n, &[k]);
    }
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(
        d.answered.borrow().iter().filter(|&&r| r == count).count(),
        5
    );
    let p2 = "type a number from 6 to 12, or press Enter for 6".to_owned();
    let p1 = "How many words, from 6 to 12?".to_owned();
    let want: Vec<String> = vec![
        p1.clone(),
        p2.clone(),
        p1.clone(),
        p2.clone(),
        p1.clone(),
        p2.clone(),
        p1.clone(),
        p2.clone(),
        p1,
        "how are the 7 words drawn?".to_owned(),
    ];
    flat_order(&r, &want);
}

/// §T9.2 step 3, coins: the 65-flip refusal, base Q9's refusal, then PW6.
#[test]
fn ms_w1t_plates_source_coins() {
    let h65 = format!("{}\r", "H".repeat(65));
    let h66 = format!("{}\r", "H".repeat(66));
    let flips = format!("{}\r", common::PW_FLIPS);
    let coins = "type your 66 coin flips (H or T), on as many lines as you like, then an empty line to end:";
    let d = steel_drive(true)
        .over("Press Enter for 0, or type 1, 2, 3 or 4:", 0, &["3\r"])
        .over(coins, 0, &[&h65, "\r"])
        .over(coins, 1, &[&h66, "\r"])
        .over(coins, 2, &[&flips, "\r"]);
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "type your 66 coin flips".to_owned(),
        "coins: give exactly 66 flips (H/T), you gave 65".to_owned(),
        "every source gives mixed bits: this input is a test pattern or a mistake".to_owned(),
        "1 mule 2 put 3 wife 4 flower 5 nasty 6 song".to_owned(),
    ];
    flat_order(&r, &want);
}

/// §T9.2 step 3, dice hashed: 25 rolls is refused (at least 26), then 27 give the words.
#[test]
fn ms_w1t_plates_source_dice_hashed() {
    let dice = "dice, hashed: type your dice rolls";
    let r25 = format!("{}\r", "6".repeat(25));
    let d = steel_drive(true)
        .over("Press Enter for 0, or type 1, 2, 3 or 4:", 0, &["2\r"])
        .over(dice, 0, &[&r25, "\r"])
        .over(dice, 1, &["245316642135524613316254435\r", "\r"]);
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "at least 26, 27 recommended".to_owned(),
        "dice: at least 26 rolls, you gave 25".to_owned(),
        "1 eight 2 fever 3 mind 4 shine 5 action 6 kiss".to_owned(),
    ];
    flat_order(&r, &want);
}

/// §T9.2 step 3, pills: TOSS_RULE with `6 draws`, ST-PW-05, the count and the word
/// refusals (never echoing the draw), base Q9's, then PW6.
#[test]
fn ms_w1t_plates_source_pills() {
    let pills = "Entropia pills: type the 6 words that landed face up, one draw at a time, on as many lines as you like, then an empty line:";
    let d = steel_drive(true)
        .over("Press Enter for 0, or type 1, 2, 3 or 4:", 0, &["4\r"])
        .over(pills, 0, &["mule put wife flower nasty\r", "\r"])
        .over(pills, 1, &["mule put wife flower nasty songx\r", "\r"])
        .over(pills, 2, &["mule mule mule mule mule mule\r", "\r"])
        .over(pills, 3, &[&format!("{}\r", common::PW6), "\r"]);
    let (_rt, r) = steel(&[], &d);
    assert_eq!(r.code, 0, "{r:?}");
    let want: Vec<String> = vec![
        "ONE DRAW = ONE PILL TOSSED".to_owned(),
        "put the pill back; 6 draws".to_owned(),
        "pills: give exactly 6 draws, you gave 5".to_owned(),
        "pills: draw 6 is not a word of the BIP-39 English list".to_owned(),
        "every source gives mixed bits: this input is a test pattern or a mistake".to_owned(),
        "1 mule 2 put 3 wife 4 flower 5 nasty 6 song".to_owned(),
    ];
    flat_order(&r, &want);
    assert!(!r.err.contains("songx"), "{r:?}");
}

/// ST-G-E01 … ST-G-E21, one per line, as the spec's table gives them.
fn glossary_entries() -> Vec<String> {
    std::fs::read_to_string(common::fixture("glossary-entries.txt"))
        .expect("glossary-entries.txt")
        .lines()
        .map(str::to_owned)
        .collect()
}

const ST_G_01: &str =
    "mr-sitting glossary: each term and what it means (mr-sitting glossary <term> shows one):";

/// §T13.1: every entry in order after ST-G-01, exit 0, none of the hardening, network or
/// logging texts; the printed `mr-sitting glossary card` prints ST-G-E01 alone.
#[test]
fn ms_w1t_glossary_all() {
    let entries = glossary_entries();
    assert_eq!(entries.len(), 22);
    let r = common::sitting(&["glossary"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let mut want = vec![ST_G_01.to_owned()];
    want.extend(entries.iter().cloned());
    let got: Vec<String> = r.out.lines().map(str::to_owned).collect();
    assert_eq!(got, want, "{r:?}");
    assert_eq!(r.err, "", "no ST-HARD, ST-NET or ST-LOG text: {r:?}");
    // The printed form of ST-G-01 with `<term>` = `card`.
    let one = common::sitting(&["glossary", "card"], "");
    assert_eq!(one.code, 0, "{one:?}");
    assert_eq!(one.out, format!("{}\n", entries[0]), "{one:?}");
}

/// §T13.1: one entry alone; case folded, a space read as `-`, words joined by a space.
#[test]
fn ms_w1t_glossary_one() {
    let entries = glossary_entries();
    for (args, at) in [
        (vec!["glossary", "Phone Wallet"], 15),
        (vec!["glossary", "MS1"], 12),
        (vec!["glossary", "phone", "wallet"], 15),
        (vec!["glossary", "BOOTSEL"], 21),
    ] {
        let r = common::sitting(&args, "");
        assert_eq!(r.code, 0, "{args:?}: {r:?}");
        assert_eq!(r.out, format!("{}\n", entries[at]), "{args:?}: {r:?}");
        assert_eq!(r.err, "", "{args:?}: {r:?}");
    }
}

/// §T13.1: an unknown term is ST-G-02 on stderr naming it, exit 2, nothing on stdout.
#[test]
fn ms_w1t_glossary_unknown() {
    let r = common::sitting(&["glossary", "gloss"], "");
    assert_eq!(r.code, 64, "{r:?}");
    assert_eq!(r.out, "", "{r:?}");
    assert_eq!(
        r.err_text(),
        "mr-sitting: there is no glossary entry gloss: mr-sitting glossary lists them\n",
        "{r:?}"
    );
}

// ---- S33: practice mode (§T12) ----

use std::io::Write as _;

/// `mr-sitting args` wrapped, in the folder `dir`, with `stdin`.
fn sitting_in(dir: &std::path::Path, args: &[&str], stdin: &str) -> common::Run {
    let rt = common::RuntimeDir::new();
    let mut cmd = common::command(&common::sitting_bin(), args, &common::Opts::wrapped(&rt.0));
    cmd.current_dir(dir);
    let mut child: std::process::Child = cmd.spawn().expect("spawn");
    let mut si = child.stdin.take().expect("stdin");
    let _ = si.write_all(stdin.as_bytes());
    drop(si);
    let out = child.wait_with_output().expect("wait");
    common::Run {
        code: out.status.code().unwrap_or(-1),
        signal: std::os::unix::process::ExitStatusExt::signal(&out.status),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn temp_folder(tag: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(format!(
        "/dev/shm/mr-w1t-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the folder");
    d
}

const PR_CASES: [&str; 7] = [
    "full-1",
    "full-2",
    "full-3",
    "full-4",
    "brought-phone-1",
    "brought-phone-2",
    "one-seed",
];

#[test]
fn ms_w1t_practice_list() {
    let dir = temp_folder("plist");
    let r = sitting_in(&dir, &["practice"], "");
    assert_eq!(r.code, 0, "{r:?}");
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(
        lines[0],
        "practice cases (run one with mr-sitting practice <case>):"
    );
    assert_eq!(lines.len(), 8, "{r:?}");
    for (l, c) in lines[1..].iter().zip(PR_CASES) {
        assert!(l.starts_with(&format!("  {c}: ")), "{l}");
    }
    assert!(
        lines[7].ends_with("one drawn seed, no phone wallet"),
        "{}",
        lines[7]
    );
    assert!(!r.err.contains("warning"), "no ST-HARD text: {r:?}");
    let r = sitting_in(&dir, &["practice", "one-seed"], "");
    assert_eq!(r.code, 2, "stdin closed at the first prompt: {r:?}");
    assert!(
        r.err.contains("practice files go into practice-one-seed"),
        "{r:?}"
    );
    assert!(r.err.contains("press Enter"), "{r:?}");
    assert!(
        !r.err.contains("Practice: every answer"),
        "no ST-PF text in line mode"
    );
}

#[test]
fn ms_w1t_practice_unknown() {
    let dir = temp_folder("punk");
    let r = sitting_in(&dir, &["practice", "full-9"], "");
    assert_eq!(r.code, 64, "{r:?}");
    assert_eq!(
        r.err_text(),
        "mr-sitting: there is no practice case full-9: mr-sitting practice lists them\n"
    );
}

#[test]
fn ms_w1t_practice_dirs() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_folder("pdirs");
    for _ in 0..2 {
        let r = sitting_in(&dir, &["practice", "one-seed"], "skip\n");
        // Errata E105: the end of input at a prompt is 2.
        assert!(r.code == 0 || r.code == 2, "{r:?}");
    }
    for n in ["practice-one-seed", "practice-one-seed-2"] {
        let m = std::fs::metadata(dir.join(n))
            .expect(n)
            .permissions()
            .mode();
        assert_eq!(m & 0o777, 0o700, "{n}");
    }
    let have = temp_folder("pdirs-have");
    std::fs::write(have.join("refugium-handback-70000007.txt"), "x").expect("write");
    let r = sitting_in(
        &dir,
        &[
            "practice",
            "one-seed",
            "--dir",
            have.to_str().expect("utf8"),
        ],
        "",
    );
    assert_eq!(r.code, 8, "{r:?}");
    assert!(
        r.err_text().starts_with(&format!(
            "mr-sitting: {}/refugium-handback-70000007.txt already exists: practice writes",
            have.display()
        )),
        "{r:?}"
    );
    let r = sitting_in(&dir, &["practice", "one-seed", "--dir", "nowhere"], "");
    assert_eq!(r.code, 32, "{r:?}");
    assert_eq!(
        r.err_text(),
        "mr-sitting: the folder nowhere does not exist\n"
    );
    // K14: a folder holding `refugium-emulator-70000007.bin` is not a practice file (K7.8; E-KD-8
    // withdrawn): no ST-PR-05, ST-PR-08 printed, the file still holds `abc` after the exit.
    let emu = temp_folder("pdirs-emu");
    let f = emu.join("refugium-emulator-70000007.bin");
    std::fs::write(&f, "abc").expect("write");
    let r = sitting_in(
        &dir,
        &["practice", "one-seed", "--dir", emu.to_str().expect("utf8")],
        "",
    );
    assert!(!r.err.contains("already exists"), "no ST-PR-05: {r:?}");
    assert!(
        r.err.contains(&format!(
            "practice files go into {}: the plan refugium-plan-70000007.txt and approval now; the hand-back, result and closing files as the sitting goes on",
            emu.display()
        )),
        "ST-PR-08: {r:?}"
    );
    assert_eq!(std::fs::read(&f).expect("the file"), b"abc");
}

#[test]
fn ms_w1t_exit_codes() {
    let dir = temp_folder("pexit");
    let have = temp_folder("pexit-have");
    std::fs::write(have.join("refugium-plan-70000007.txt"), "x").expect("write");
    let h = have.to_str().expect("utf8");
    // Errata E105: an existing file is refused (8), a missing folder is a
    // file failure (32), an unknown case or term a bad command line (64).
    for (args, text, code) in [
        (
            vec!["practice", "one-seed", "--dir", h],
            "already exists",
            8,
        ),
        (
            vec!["practice", "one-seed", "--dir", "nowhere"],
            "does not exist",
            32,
        ),
        (
            vec!["practice", "nope"],
            "there is no practice case nope",
            64,
        ),
        (vec!["glossary", "no-such-term"], "no-such-term", 64),
    ] {
        let r = sitting_in(&dir, &args, "");
        assert_eq!(r.code, code, "{args:?}: {r:?}");
        assert!(r.err.contains(text), "{args:?}: {r:?}");
    }
    let r = sitting_in(&dir, &["practice", "one-seed"], "");
    assert_eq!(r.code, 2, "quitting: {r:?}");
}

/// E-SIT-91: a practice's review says who can spend too, from the stored wallet; it has no wallet
/// to change, so it says nothing of that.
#[test]
fn ms_review_practice_says_who_can_spend() {
    let rt = common::RuntimeDir::new();
    let r = sitting_in(&rt.0, &["practice", "one-seed"], "\n\n\n");
    let flat = r.err.split_whitespace().collect::<Vec<_>>().join(" ");
    let at = flat
        .find("Who can spend this wallet, and when: - Refuge 0: seed C (Bob)")
        .unwrap_or_else(|| panic!("{r:?}"));
    assert!(flat[at..].contains("Policy: "), "{r:?}");
    assert!(!flat.contains("If that is not what you want"), "{r:?}");
}
