//! `mr-sitting`'s own command line, `root` and `child` (plan S4/S5; spec
//! §3.1, §3.2, §3.6, §13.1, §13.2).

use crate::common::{self, Opts, Run, RuntimeDir};

const COINS_PROMPT: &str =
    "type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:";
const ST_R_01: &str = "type your dice rolls (1 to 6) as they land, on as many lines as you like, then an empty line to end: 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; 237 bits are needed, about 142 rolls";
const ST_UI_01: &str = "press Enter to go on";

/// `mr-sitting root --network signet --letters <l> --from <from>`, wrapped.
fn root(letters: &str, from: &str, stdin: &str) -> Run {
    common::sitting(
        &[
            "root",
            "--network",
            "signet",
            "--letters",
            letters,
            "--from",
            from,
        ],
        stdin,
    )
}

/// The §9.6 root-1 coins, an empty line, and the passphrase's two empty lines.
fn coins_stdin() -> String {
    format!("{}\n\n\n\n", common::root_coins())
}

/// The bits the rolls make by §9.2's mapping (1 -> 00, 2 -> 01, 3 -> 10,
/// 4 -> 11, 5 -> 0, 6 -> 1), the count of rolls that reached `n` bits, and
/// the bits before the last is cut to `n`.
fn dice_bits(rolls: &str, n: usize) -> (Vec<bool>, Option<usize>) {
    let mut bits = Vec::new();
    for (i, c) in rolls.chars().enumerate() {
        match c {
            '1' => bits.extend([false, false]),
            '2' => bits.extend([false, true]),
            '3' => bits.extend([true, false]),
            '4' => bits.extend([true, true]),
            '5' => bits.push(false),
            '6' => bits.push(true),
            _ => panic!("not a roll: {c}"),
        }
        if bits.len() >= n {
            bits.truncate(n);
            return (bits, Some(i + 1));
        }
    }
    (bits, None)
}

/// The words of root 1 for letters B,D from `tail` (237 bits): `0000`, the
/// mask's 15 bits, the tail.
fn words_of(tail: &[bool]) -> String {
    assert_eq!(tail.len(), 237);
    let mut bits = vec![false; 4];
    // B, C, D, ...: B is the first mask bit.
    bits.extend((1..=15).map(|l| l == 1 || l == 3));
    bits.extend_from_slice(tail);
    let bytes: Vec<u8> = bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
        .collect();
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &bytes, "")
        .expect("a seed")
        .words_text()
        .to_string()
}

#[test]
fn ms_cli_args_and_version() {
    // `--version`: `mr --version` with `mr ` replaced by `mr-sitting `.
    let rt = RuntimeDir::new();
    let v = common::run(
        &common::sitting_bin(),
        &["--version"],
        "",
        &Opts::wrapped(&rt.0),
    );
    let mr = common::run(common::mr_bin(), &["--version"], "", &Opts::wrapped(&rt.0));
    assert_eq!((v.code, mr.code), (0, 0), "{v:?} {mr:?}");
    let want = format!(
        "mr-sitting {}",
        mr.out.strip_prefix("mr ").expect("mr --version")
    );
    assert_eq!(v.out, want);
    // Two selectors: clap's conflict error, exit 2.
    for sel in [
        vec!["--hot", "--key", "A"],
        vec!["--root", "1", "--key", "A"],
    ] {
        let mut args = vec!["verify", "--plan", "p", "--hand-back", "h"];
        args.extend(sel);
        let r = common::sitting(&args, "");
        assert_eq!(r.code, 64, "{r:?}");
        assert!(r.err_text().contains("cannot be used with"), "{r:?}");
    }
    // `sit` without `--plan` or `--hand-back`: exit 64 (errata E105).
    for args in [
        vec!["sit", "--hand-back", "h"],
        vec!["sit", "--plan", "p"],
        vec!["sit"],
    ] {
        let r = common::sitting(&args, "");
        assert_eq!(r.code, 64, "{args:?}: {r:?}");
        assert!(r.err_text().starts_with("error: "), "{r:?}");
    }
    // `--closing-in` without `--closing-out`: clap's `requires` error.
    let plan = common::fixture("plan-full.txt");
    let r = common::sitting(
        &[
            "sit",
            "--plan",
            plan.to_str().unwrap(),
            "--hand-back",
            "/dev/shm/mr-sitting-never-written",
            "--closing-in",
            plan.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(r.code, 64, "{r:?}");
    let lines = r.err_lines();
    assert_eq!(
        lines[0],
        "error: the following required arguments were not provided:"
    );
    assert!(
        lines.iter().skip(1).any(|l| l.contains("--closing-out")),
        "{r:?}"
    );
    // Each subcommand's `--help`.
    for sub in ["sit", "verify", "root", "child", "practice", "glossary"] {
        let r = common::sitting(&[sub, "--help"], "");
        assert_eq!(r.code, 0, "{sub}: {r:?}");
        assert!(!r.out.is_empty(), "{sub}");
    }
    // `practice --dir` without a case: clap's `requires` error, exit 64 (errata E105).
    let r = common::sitting(&["practice", "--dir", "d"], "");
    assert_eq!(r.code, 64, "{r:?}");
    assert!(r.err_text().starts_with("error: "), "{r:?}");
}

#[test]
fn ms_logger_detected() {
    let rt = RuntimeDir::new();
    let args = [
        "root",
        "--network",
        "signet",
        "--letters",
        "B",
        "--from",
        "coins",
    ];
    let stdin = format!("\n{}", coins_stdin());
    for (var, value, what) in [
        ("TMUX", "/x", "tmux"),
        ("STY", "1.x", "screen"),
        ("ZELLIJ", "0", "zellij"),
        ("ASCIINEMA_SESSION", "x", "asciinema"),
        ("ASCIINEMA_REC", "1", "asciinema"),
    ] {
        let mut o = Opts::wrapped(&rt.0);
        o.env.push((var, value.to_owned()));
        let r = common::run(&common::sitting_bin(), &args, &stdin, &o);
        assert_eq!(r.code, 0, "{r:?}");
        let lines = r.err_lines();
        assert_eq!(lines[0], log_line(what), "{r:?}");
        assert_eq!(lines[1], ST_UI_01, "{r:?}");
    }
    // Under `script`: a `script` process among the ancestors.
    let inner = format!(
        "unshare -rnm sh -c 'mount -t sysfs sysfs /sys && exec {} {}'",
        common::sitting_bin().display(),
        args.join(" ")
    );
    let o = Opts {
        env: Vec::new(),
        runtime: Some(&rt.0),
        wrapped: false,
        memlock_8m: false,
    };
    let r = common::run(
        std::path::Path::new("script"),
        &["-qec", &inner, "/dev/null"],
        "\n",
        &o,
    );
    assert_eq!(r.code, 2, "{r:?}");
    let all: String = format!("{}{}", r.out, r.err).replace('\r', "");
    let text: Vec<&str> = all.lines().filter(|l| !common::is_hard_01(l)).collect();
    let text = text.join("\n");
    let log = log_line("script");
    assert_eq!(text.matches(&log).count(), 1, "{text}");
    let at_log = text.find(&log).unwrap();
    let at_ui = text.find(ST_UI_01).expect("ST-UI-01");
    let at_prompt = text.find(COINS_PROMPT).expect("the coin prompt");
    assert!(at_log < at_ui && at_ui < at_prompt, "{text}");
    assert!(
        text.ends_with("mr: coins: give exactly 237 flips (H/T), you gave 0"),
        "{text}"
    );
}

/// ST-LOG-01 with `what`.
fn log_line(what: &str) -> String {
    format!(
        "warning: mr-sitting is running inside {what}, which can record everything shown here, seeds included: end it and start mr-sitting in a terminal of its own; mr-sitting goes on"
    )
}

#[test]
fn ms_root_dice_hand() {
    let rolls: String = common::dice_hand().chars().take(119).collect();
    let (tail, reached) = dice_bits(&rolls, 237);
    assert_eq!(reached, Some(119));
    let r = root("B,D", "dice-hand", &format!("{rolls}\n\n\n\n"));
    assert_eq!(r.code, 0, "{r:?}");
    // FIX stdio contract D1: run off a terminal, so the question is not
    // printed.
    assert!(
        !r.err_lines()
            .iter()
            .any(|l| l == ST_R_01 || l.starts_with(ST_R_01)),
        "{r:?}"
    );
    // ST-D-18, once.
    let new_draws = mr_codec::app::root::NEW_DRAWS;
    assert_eq!(
        r.err_lines().iter().filter(|l| *l == new_draws).count(),
        1,
        "{r:?}"
    );
    let words = words_of(&tail);
    assert!(
        format!("{}{}", r.out, r.err).contains(&words),
        "the words of the 237 bits are not in {r:?}"
    );
}

/// §9.2: the 119th roll makes exactly 237 bits (118 two-bit rolls and one
/// one-bit roll): the 237 bits are reached at that roll, not refused.
#[test]
fn ms_root_dice_hand_exact_bits() {
    let rolls: String = "1234".chars().cycle().take(118).chain(['5']).collect();
    let (_, reached) = dice_bits(&rolls, 237);
    assert_eq!(reached, Some(119));
    let r = root("B,D", "dice-hand", &format!("{rolls}\n\n\n\n"));
    assert_eq!(r.code, 0, "{r:?}");
}

#[test]
fn ms_root_dice_hand_counts() {
    let all = common::dice_hand();
    // 118 rolls: too few.
    let few: String = all.chars().take(118).collect();
    let (bits, reached) = dice_bits(&few, 237);
    assert_eq!(reached, None);
    let r = root("B,D", "dice-hand", &format!("{few}\n\n\n\n"));
    assert_eq!(r.code, 2, "{r:?}");
    let want = format!(
        "mr: dice: 118 rolls make {} of the 237 bits needed: type them again with more rolls",
        bits.len()
    );
    assert_eq!(r.err_lines().last().unwrap(), &want, "{r:?}");
    // 120 rolls: the 120th does not count.
    let many: String = all.chars().take(120).collect();
    let r = root("B,D", "dice-hand", &format!("{many}\n\n\n\n"));
    assert_eq!(r.code, 2, "{r:?}");
    let want = "mr: dice: roll 119 reached the 237 bits needed, but 120 rolls were given: rolls after roll 119 do not count; type them again";
    assert_eq!(r.err_lines().last().unwrap(), want, "{r:?}");
}

#[test]
fn ms_root_dice_hand_equals_coins() {
    let rolls: String = common::dice_hand().chars().take(119).collect();
    let (tail, _) = dice_bits(&rolls, 237);
    let flips: String = tail.iter().map(|b| if *b { 'H' } else { 'T' }).collect();
    let d = root("B,D", "dice-hand", &format!("{rolls}\n\n\n\n"));
    let c = root("B,D", "coins", &format!("{flips}\n\n\n\n"));
    assert_eq!((d.code, c.code), (0, 0), "{d:?} {c:?}");
    assert_eq!(d.out, c.out);
    let coins_err = c.err_text();
    // FIX stdio contract D1: run off a terminal, so neither question is
    // printed and the two stderrs are equal as they stand.
    assert!(!coins_err.contains(COINS_PROMPT), "{c:?}");
    assert!(!d.err_text().contains(ST_R_01), "{d:?}");
    assert_eq!(d.err_text(), coins_err);
}

#[test]
fn ms_root_dice_hand_letters_none_mixed() {
    // Nothing is read: stdin holds rolls that would be refused if it were.
    let r = root("none,B", "dice-hand", "1\n\n");
    assert_eq!(r.code, 64, "{r:?}");
    assert_eq!(
        r.err_text(),
        "mr: `--letters none` names no letter: give it alone\n"
    );
    assert!(!r.err.contains("1 gives 00"), "{r:?}");
}

#[test]
fn ms_start_hardening_real() {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.memlock_8m = true;
    let r = common::run(
        &common::sitting_bin(),
        &[
            "root",
            "--network",
            "signet",
            "--letters",
            "B,D",
            "--from",
            "coins",
        ],
        &coins_stdin(),
        &o,
    );
    assert_eq!(r.code, 0, "{r:?}");
    // W1b: the lock holds at 8 MiB, so no ST-HARD-01 prints.
    let hard: Vec<&str> = r.err.lines().filter(|l| common::is_hard_01(l)).collect();
    assert!(hard.is_empty(), "{hard:?}");
}

/// W1b R1: under an 8 MiB lock limit `root` prints no ST-HARD-01.
#[test]
fn ms_w1b_lock_holds_8m() {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.memlock_8m = true;
    let r = common::run(
        &common::sitting_bin(),
        &[
            "root",
            "--network",
            "signet",
            "--letters",
            "B,D",
            "--from",
            "coins",
        ],
        &coins_stdin(),
        &o,
    );
    assert_eq!(r.code, 0, "{r:?}");
    let hard: Vec<&str> = r.err.lines().filter(|l| common::is_hard_01(l)).collect();
    assert!(hard.is_empty(), "{hard:?}");
}

/// W1b R1b: `sit` at its start screen, under an 8 MiB lock limit, holds a
/// lock (VmLck > 0) and has printed no ST-HARD-01.
#[test]
fn ms_w1b_sit_locked_at_start() {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.memlock_8m = true;
    let hb = rt.0.join("hb");
    let approval = common::approval_fixture("plan-k.txt", &rt.0);
    let seam = common::seam();
    let mut live = common::Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().unwrap(),
            "--hand-back",
            hb.to_str().unwrap(),
        ],
        &o,
    );
    assert!(live.wait_tui_or_end(), "the start screen");
    // Entering the alternate screen precedes the first completed prompt.
    live.wait_body("first sitting prompt", |r| {
        r.join(" ").contains("test sitting")
    });
    let seen = String::from_utf8_lossy(live.bytes()).into_owned();
    let status = std::fs::read_to_string(format!("/proc/{}/status", live.pid())).expect("status");
    let lck: u64 = status
        .lines()
        .find(|l| l.starts_with("VmLck:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .expect("VmLck");
    // RV-3 (review): every private writable mapping is locked.
    let smaps = std::fs::read_to_string(format!("/proc/{}/smaps", live.pid())).expect("smaps");
    let mut rw_p = false;
    let mut bad = Vec::new();
    let mut head = String::new();
    for l in smaps.lines() {
        let mut it = l.split_whitespace();
        let first = it.next().unwrap_or("");
        if first.contains('-') && first.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            rw_p = it
                .next()
                .is_some_and(|p| p.starts_with("rw") && p.ends_with('p'));
            head = l.to_owned();
        // `dp` (MAP_DROPPABLE): glibc's page for `getrandom`. The kernel refuses to lock such a
        // page and never writes it to swap; it drops it instead.
        } else if first == "VmFlags:" && rw_p && !it.any(|f| f == "lo" || f == "dp") {
            bad.push(head.clone());
        }
    }
    assert!(
        bad.is_empty(),
        "unlocked rw-p mappings:\n{}",
        bad.join("\n")
    );
    assert!(!seen.lines().any(common::is_hard_01), "{seen}");
    assert!(lck > 0, "VmLck {lck} kB\n{seen}");
    live.send("\x11");
    live.wait_body("ST-Q-01 after Ctrl-Q", |r| {
        r.join(" ").contains("quit the sitting?")
    });
    live.send("y");
    assert_eq!(live.finish(), 130);
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R3; w1-clap-errors-echo-typed-value):
/// a usage error names a typed value by its position, as `mr`'s does
/// (`mr_cli::common::clap_message`), never quoting it.
#[test]
fn secmn_sitting_clap_errors_not_echoed() {
    let secret = "ms1secretvaluezz";
    for (args, code, want) in [
        (
            vec![
                "root",
                "--network",
                "signet",
                "--letters",
                "B",
                "--from",
                secret,
            ],
            64,
            "invalid value for '--from <FROM>' at position 7 (not echoed)",
        ),
        (
            vec!["sit", secret],
            64,
            "unexpected argument at position 2 (not echoed)",
        ),
    ] {
        let o = common::command(&common::sitting_bin(), &args, &common::Opts::bare())
            .output()
            .expect("run mr-sitting");
        let e = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(!e.contains(secret), "value echoed for {args:?}:\n{e}");
        assert!(e.contains(want), "{args:?}: no {want:?} in:\n{e}");
        assert_eq!(o.status.code(), Some(code), "{args:?}:\n{e}");
    }
}

/// Review secmn mr-3 s1 I-1: a missing-argument usage error prints
/// `mr-sitting`'s own usage line for the subcommand, never `mr`'s verb of
/// the same name (E-SIT-11's reason).
#[test]
fn secmn_sitting_missing_argument_usage_is_its_own() {
    for (args, want) in [
        (
            vec!["verify", "--plan", "p"],
            "Usage: mr-sitting verify [OPTIONS] --plan <PLAN> --hand-back <HAND_BACK>",
        ),
        (
            vec!["root", "--network", "signet", "--from", "coins"],
            "Usage: mr-sitting root [OPTIONS] --network <NETWORK> --letters <L,…> --from <FROM>",
        ),
    ] {
        let o = common::command(&common::sitting_bin(), &args, &common::Opts::bare())
            .output()
            .expect("run mr-sitting");
        let e = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(
            !e.contains("Usage: mr "),
            "{args:?}: mr's usage line in:\n{e}"
        );
        assert!(e.contains(want), "{args:?}: no {want:?} in:\n{e}");
        assert_eq!(o.status.code(), Some(64), "{args:?}:\n{e}");
    }
}

#[test]
fn ms_cli_public_sitting_format() {
    let r = common::sitting(&["--sitting-format"], "");
    assert_eq!(r.code, 0);
    assert_eq!(r.out, "refugium-offline-sitting-3\n");
    let invalid = common::sitting(&["--sitting-format", "sit"], "");
    assert_eq!(invalid.code, 64);
    assert!(invalid.out.is_empty());
}
