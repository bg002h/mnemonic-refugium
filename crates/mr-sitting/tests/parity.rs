//! The parity suite (spec §13.3, plan S26): `mr root` and `mr child` against
//! `mr-sitting root` and `mr-sitting child`, each run inside the `unshare -rnm`
//! wrapper (only `lo`) with identical stdin. Required: equal exit codes and
//! byte-equal stdout and stderr, except clap's own errors (they name the
//! program: exit 64, or 2 for an input's value under errata E105, and end
//! with clap's "try '--help'" line), compared by exit code only; ST-HARD-01 lines are removed from
//! `mr-sitting`'s stderr first (`mr` has none).

use crate::common::{self, Opts, Run, RuntimeDir};

/// Runs `mr <args>` and `mr-sitting <args>` with `stdin` and compares them.
#[track_caller]
fn same(label: &str, args: &[&str], stdin: &str) {
    let rt_a = RuntimeDir::new();
    let a = common::run(common::mr_bin(), args, stdin, &Opts::wrapped(&rt_a.0));
    let rt_b = RuntimeDir::new();
    let b = common::run(&common::sitting_bin(), args, stdin, &Opts::wrapped(&rt_b.0));
    compare(label, &a, &b);
}

#[track_caller]
fn compare(label: &str, mr: &Run, sitting: &Run) {
    assert_eq!(mr.code, sitting.code, "{label}: exit codes differ");
    // Clap's own errors name the program (errata E105: 64 a bad command
    // line, 2 an input's value, 8 a value that reads as a secret).
    if mr.code == 64 || mr.err.contains("try '--help'") {
        return;
    }
    assert_eq!(mr.out, sitting.out, "{label}: stdout differs");
    assert_eq!(mr.err, sitting.err_text(), "{label}: stderr differs");
}

/// `args` as `mr-sitting` takes them: its `--network` is required and `mr`'s
/// defaults to `main`; `child`'s `--letters` is required too (`B,D`). Both
/// binaries are then run with these same arguments.
fn as_sitting(args: &[String]) -> Vec<String> {
    let has = |flag: &str| {
        args.iter()
            .any(|a| a == flag || a.starts_with(&format!("{flag}=")))
    };
    let mut out = vec![args[0].clone()];
    if !has("--network") {
        out.extend(["--network".to_owned(), "main".to_owned()]);
    }
    out.extend(args[1..].iter().cloned());
    out
}

/// The draws a source takes: the §9.6 root-1 coins, the §9.6 dice-hand rolls
/// (as `--from dice`), the 22 §9.6 pill words.
fn draws(source: &str) -> String {
    match source {
        "coins" => common::root_coins(),
        "dice" => common::dice_hand(),
        "pills" => common::pill_words(),
        other => panic!("no source {other}"),
    }
}

/// One matrix case: `root --network <net> --letters <mask> --from <source>`,
/// the draws, an empty line, an empty passphrase twice.
#[track_caller]
fn root_case(source: &str, letters: &str, network: &str) {
    same(
        &format!("root {source} {letters} {network}"),
        &[
            "root",
            "--network",
            network,
            "--letters",
            letters,
            "--from",
            source,
        ],
        &format!("{}\n\n\n\n", draws(source)),
    );
}

macro_rules! root_case {
    ($name:ident, $source:expr, $letters:expr, $network:expr) => {
        #[test]
        fn $name() {
            root_case($source, $letters, $network);
        }
    };
}

/// `ms_parity_preflight` (§13.3): the suite's first step is `unshare -rnm true`;
/// if it fails the suite fails with this message (no row skips).
#[test]
fn ms_parity_preflight() {
    let st = common::command(
        std::path::Path::new("unshare"),
        &["-rnm", "true"],
        &common::Opts::bare(),
    )
    .status()
    .expect("run unshare");
    assert!(
        st.success(),
        "PARITY PREFLIGHT FAILED: `unshare -rnm true` exited {:?}; the parity suite needs user, network and mount namespaces (runner sysctls are Brian's alone)",
        st.code()
    );
}

// ms_parity_root: 3 sources x 4 masks x 3 networks.
root_case!(ms_parity_root_coins_b_signet, "coins", "B", "signet");
root_case!(ms_parity_root_coins_b_regtest, "coins", "B", "regtest");
root_case!(ms_parity_root_coins_b_main, "coins", "B", "main");
root_case!(ms_parity_root_coins_bdk_signet, "coins", "B,D,K", "signet");
root_case!(
    ms_parity_root_coins_bdk_regtest,
    "coins",
    "B,D,K",
    "regtest"
);
root_case!(ms_parity_root_coins_bdk_main, "coins", "B,D,K", "main");
root_case!(
    ms_parity_root_coins_ball_signet,
    "coins",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "signet"
);
root_case!(
    ms_parity_root_coins_ball_regtest,
    "coins",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "regtest"
);
root_case!(
    ms_parity_root_coins_ball_main,
    "coins",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "main"
);
root_case!(ms_parity_root_coins_none_signet, "coins", "none", "signet");
root_case!(
    ms_parity_root_coins_none_regtest,
    "coins",
    "none",
    "regtest"
);
root_case!(ms_parity_root_coins_none_main, "coins", "none", "main");
root_case!(ms_parity_root_dice_b_signet, "dice", "B", "signet");
root_case!(ms_parity_root_dice_b_regtest, "dice", "B", "regtest");
root_case!(ms_parity_root_dice_b_main, "dice", "B", "main");
root_case!(ms_parity_root_dice_bdk_signet, "dice", "B,D,K", "signet");
root_case!(ms_parity_root_dice_bdk_regtest, "dice", "B,D,K", "regtest");
root_case!(ms_parity_root_dice_bdk_main, "dice", "B,D,K", "main");
root_case!(
    ms_parity_root_dice_ball_signet,
    "dice",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "signet"
);
root_case!(
    ms_parity_root_dice_ball_regtest,
    "dice",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "regtest"
);
root_case!(
    ms_parity_root_dice_ball_main,
    "dice",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "main"
);
root_case!(ms_parity_root_dice_none_signet, "dice", "none", "signet");
root_case!(ms_parity_root_dice_none_regtest, "dice", "none", "regtest");
root_case!(ms_parity_root_dice_none_main, "dice", "none", "main");
root_case!(ms_parity_root_pills_b_signet, "pills", "B", "signet");
root_case!(ms_parity_root_pills_b_regtest, "pills", "B", "regtest");
root_case!(ms_parity_root_pills_b_main, "pills", "B", "main");
root_case!(ms_parity_root_pills_bdk_signet, "pills", "B,D,K", "signet");
root_case!(
    ms_parity_root_pills_bdk_regtest,
    "pills",
    "B,D,K",
    "regtest"
);
root_case!(ms_parity_root_pills_bdk_main, "pills", "B,D,K", "main");
root_case!(
    ms_parity_root_pills_ball_signet,
    "pills",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "signet"
);
root_case!(
    ms_parity_root_pills_ball_regtest,
    "pills",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "regtest"
);
root_case!(
    ms_parity_root_pills_ball_main,
    "pills",
    "B,C,D,E,F,G,H,I,J,K,L,M,N,O,P",
    "main"
);
root_case!(ms_parity_root_pills_none_signet, "pills", "none", "signet");
root_case!(
    ms_parity_root_pills_none_regtest,
    "pills",
    "none",
    "regtest"
);
root_case!(ms_parity_root_pills_none_main, "pills", "none", "main");

/// The `mr child` cases' root, card and another set's card
/// (`fixtures/parity_child.txt`: `ROOT <24 words>`, `CARD <mr1>`, `OTHER <mr1>`).
struct Child {
    root: String,
    card: Vec<String>,
    other: Vec<String>,
}

fn child_fixture() -> Child {
    let text = std::fs::read_to_string(common::fixture("parity_child.txt")).expect("fixture");
    let pick = |tag: &str| -> Vec<String> {
        text.lines()
            .filter_map(|l| l.strip_prefix(tag).and_then(|r| r.strip_prefix(' ')))
            .map(str::to_owned)
            .collect()
    };
    Child {
        root: pick("ROOT").remove(0),
        card: pick("CARD"),
        other: pick("OTHER"),
    }
}

/// `child`'s stdin: the root, an empty line, an empty passphrase twice.
fn child_stdin(root: &str) -> String {
    format!("{root}\n\n\n\n")
}

#[test]
fn ms_parity_child_nocard() {
    let c = child_fixture();
    same(
        "child nocard",
        &["child", "--network", "main", "--letters", "B,D"],
        &child_stdin(&c.root),
    );
}

#[test]
fn ms_parity_child_card() {
    let c = child_fixture();
    let mut args = vec!["child", "--network", "main", "--letters", "B,D"];
    args.extend(c.card.iter().map(String::as_str));
    same("child card", &args, &child_stdin(&c.root));
}

#[test]
fn ms_parity_child_check() {
    let c = child_fixture();
    let mut args = vec!["child", "--network", "main", "--letters", "B,D", "--check"];
    args.extend(c.card.iter().map(String::as_str));
    same("child check", &args, &child_stdin(&c.root));
}

#[test]
fn ms_parity_child_chain() {
    let c = child_fixture();
    let mut args = vec!["child", "--network", "main", "--letters", "B,D", "--check"];
    args.extend(c.card.iter().map(String::as_str));
    args.push("--card");
    args.extend(c.other.iter().map(String::as_str));
    same("child chain", &args, &child_stdin(&c.root));
}

/// One recorded refused run of a row of `fixtures/parity_refused.txt`.
struct Refused {
    code: i32,
    args: Vec<String>,
    stdin: String,
}

/// `\\` and `\n` undone.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The refused runs of `row`.
fn refused_runs(row: &str) -> Vec<Refused> {
    let text = std::fs::read_to_string(common::fixture("parity_refused.txt")).expect("fixture");
    let mut runs = Vec::new();
    let mut cur: Option<(String, Refused)> = None;
    for l in text.lines() {
        if l.starts_with('#') {
            continue;
        }
        if let Some(r) = l.strip_prefix("ROW ") {
            cur = Some((
                r.to_owned(),
                Refused {
                    code: 0,
                    args: Vec::new(),
                    stdin: String::new(),
                },
            ));
        } else if let Some((_, r)) = cur.as_mut() {
            if let Some(c) = l.strip_prefix("CODE ") {
                r.code = c.parse().expect("code");
            } else if let Some(a) = l.strip_prefix("ARG ") {
                if a != "zzz" {
                    r.args.push(common::unbroken(&unescape(a)));
                }
            } else if let Some(s) = l.strip_prefix("STDIN ") {
                r.stdin = common::unbroken(&unescape(s));
            } else if l == "END" {
                let (name, run) = cur.take().expect("a run");
                if name == row {
                    runs.push(run);
                }
            }
        }
    }
    runs
}

/// The rows of `parity_refusals.list` (comment lines skipped).
fn listed_rows() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/parity_refusals.list");
    std::fs::read_to_string(path)
        .expect("parity_refusals.list")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// One refusal case: every refused run of `row`, both binaries, compared.
#[track_caller]
fn refusal_case(row: &str) {
    assert!(
        listed_rows().iter().any(|r| r == row),
        "{row} is not in parity_refusals.list"
    );
    let runs = refused_runs(row);
    assert!(!runs.is_empty(), "{row}: no refused run in the fixture");
    for (i, r) in runs.iter().enumerate() {
        let full = as_sitting(&r.args);
        let args: Vec<&str> = full.iter().map(String::as_str).collect();
        let rt = RuntimeDir::new();
        let a = common::run(common::mr_bin(), &args, &r.stdin, &Opts::wrapped(&rt.0));
        assert_ne!(
            a.code, 0,
            "{row} run {i} (recorded exit {}): no longer refused",
            r.code
        );
        same(&format!("{row} run {i}"), &args, &r.stdin);
    }
}

macro_rules! refusal_case {
    ($name:ident, $row:expr) => {
        #[test]
        fn $name() {
            refusal_case($row);
        }
    };
}

// ms_parity_refusals: one per line of parity_refusals.list.
refusal_case!(
    ms_parity_refusals_fi_mr_child_check_prints_no_words_and_needs_a_card,
    "fi_mr_child_check_prints_no_words_and_needs_a_card"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_letter_outside_mask_usage,
    "fi_mr_child_letter_outside_mask_usage"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_no_seat_matched_exit_1_t23,
    "fi_mr_child_no_seat_matched_exit_1_t23"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_nothing_to_check_without_fingerprints,
    "fi_mr_child_nothing_to_check_without_fingerprints"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_per_seat_lines,
    "fi_mr_child_per_seat_lines"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_prompts_on_stderr_after_root_checks,
    "fi_mr_child_prompts_on_stderr_after_root_checks"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_published_tail_refused_mainnet_signet,
    "fi_mr_child_published_tail_refused_mainnet_signet"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_refused_root_asks_no_passphrase,
    "fi_mr_child_refused_root_asks_no_passphrase"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_root_form_words_and_ms1_accepted,
    "fi_mr_child_root_form_words_and_ms1_accepted"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_root_or_passphrase_as_argument_refused,
    "fi_mr_child_root_or_passphrase_as_argument_refused"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_t17_letter_on_no_seat,
    "fi_mr_child_t17_letter_on_no_seat"
);
refusal_case!(
    ms_parity_refusals_fi_mr_child_t22_root_form,
    "fi_mr_child_t22_root_form"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_all_equal_inputs_refused,
    "fi_mr_root_all_equal_inputs_refused"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_coins_236_237_238,
    "fi_mr_root_coins_236_237_238"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_dice_91_92,
    "fi_mr_root_dice_91_92"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_empty_stdin_refused,
    "fi_mr_root_empty_stdin_refused"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_exit_codes,
    "fi_mr_root_exit_codes"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_pills_21_22_23,
    "fi_mr_root_pills_21_22_23"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_pills_non_list_word_by_position_not_echoed,
    "fi_mr_root_pills_non_list_word_by_position_not_echoed"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_published_input_refused_mainnet_signet,
    "fi_mr_root_published_input_refused_mainnet_signet"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_refused_count_asks_no_passphrase,
    "fi_mr_root_refused_count_asks_no_passphrase"
);
refusal_case!(
    ms_parity_refusals_fi_mr_root_t22_root_form_after_nonempty_passphrase_only,
    "fi_mr_root_t22_root_form_after_nonempty_passphrase_only"
);
refusal_case!(
    ms_parity_refusals_w14s3_child_at27_later_card,
    "w14s3_child_at27_later_card"
);
refusal_case!(
    ms_parity_refusals_w14s3_child_exit_rule,
    "w14s3_child_exit_rule"
);
refusal_case!(
    ms_parity_refusals_w14s3_child_letter_outside_plate_with_card,
    "w14s3_child_letter_outside_plate_with_card"
);
refusal_case!(
    ms_parity_refusals_w14s3_child_letters_domain,
    "w14s3_child_letters_domain"
);
refusal_case!(
    ms_parity_refusals_w14s3_root_none_with_letter_usage,
    "w14s3_root_none_with_letter_usage"
);

refusal_case!(
    ms_parity_refusals_w14s3_child_no_card_usage,
    "w14s3_child_no_card_usage"
);
