#![cfg(target_os = "linux")]
//! FIX stdio contract (`mr`; SPEC_constellation_cli_uniformity §6j J2, J4,
//! J7, J8, J12). One test per row of `design/FIX_stdio_contract.md` §5. Each
//! row's command is read from `design/FIX_stdio_contract.rows.tsv` (the exact
//! bytes) and run under `bash -c` in a fresh directory with the built `mr`
//! first on PATH, stdin null, as the doc prints it. A test captures the exit
//! code first, then asserts the row's printed values (its GREEN column).

use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn rows_file() -> String {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/FIX_stdio_contract.rows.tsv");
    std::fs::read_to_string(p).expect("rows file")
}

fn cmd_of(id: &str) -> String {
    for line in rows_file().lines() {
        if let Some((k, v)) = line.split_once('\t') {
            if k == id {
                return v.to_string();
            }
        }
    }
    panic!("no row {id}");
}

fn run_cmd(cmd: &str) -> Out {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_mr"));
    let bindir = bin.parent().unwrap().to_path_buf();
    let dir = std::env::temp_dir().join(format!(
        "stdio_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = format!(
        "{}:{}",
        bindir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let o = Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .current_dir(&dir)
        .env("PATH", path)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("SHELL", "/bin/bash")
        .env_remove("BASH_ENV")
        .stdin(Stdio::null())
        .output()
        .expect("bash");
    let _ = std::fs::remove_dir_all(&dir);
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn row(id: &str) -> Out {
    run_cmd(&cmd_of(id))
}

/// Whether util-linux `script(1)` is on PATH; a pty row skips, printing why,
/// when it is not.
fn have_script(test: &str) -> bool {
    let ok = Command::new("sh")
        .arg("-c")
        .arg("command -v script >/dev/null 2>&1")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("{test}: skipped, `script` (util-linux) is not on PATH");
    }
    ok
}

/// The row's printed values: the exit code line (`rc=N`, when the row echoes
/// one) first, then every line, each compared whole. (The runner's own exit
/// code is the last command's, often a `grep -c` that counted 0.)
fn values(r: &Out, want: &str) {
    if let (Some(w), Some(g)) = (want.lines().next(), r.stdout.lines().next()) {
        if w.starts_with("rc=") {
            assert_eq!(
                g, w,
                "exit code\nstdout:\n{}\nstderr:\n{}",
                r.stdout, r.stderr
            );
        }
    }
    assert_eq!(r.stdout, want, "row values (runner exit {})", r.code);
}

fn same(r: &Out, o: &Out, what: &str) {
    assert_eq!(r.stdout, o.stdout, "{what}: values");
}

const J2_TAIL: &str = "both read stdin, and stdin can be read once.";
const BOTH_WHOLE: &str = "Give `-` to one of them and a file to the other.";

fn j2(a: &str, b: &str, remedy: &str) -> String {
    format!("mr: {a} and {b} {J2_TAIL} {remedy}")
}

fn in_place(a: &str) -> String {
    format!("Give {a} a file in place of `-`.")
}

const SEAT_RACE: &str = "mr: seat @0, letter A: no given seed has its fingerprint; seed 1 has this letter but fp 1d39a522, not the card's 73c5da0a: a wrong seed or a wrong passphrase? check the seed words and its passphrase (a passphrase was given), or give seat @0's mk1 plate with `--keys` (kits that do not hold seat @0's seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @0, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does))";

// ---------------------------------------------------------------- J12

#[test]
fn stdio_r1_create_seeds_no_label_off_tty() {
    values(&row("R1"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r2_export_seeds_no_label_off_tty() {
    values(&row("R2"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r3_verify_seeds_no_label_off_tty() {
    values(&row("R3"), "rc=0\n0\n2\n");
}

#[test]
fn stdio_r4_root_draws_no_label_off_tty() {
    values(&row("R4"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r5_child_root_no_label_off_tty() {
    values(&row("R5"), "rc=2\n0\n1\n0\n");
}

#[test]
fn stdio_r6_create_passphrase_no_label_off_tty() {
    values(&row("R6"), "rc=1\n0\n1\n");
}

#[test]
fn stdio_r8_tty_label_and_typed_words_shown() {
    if !have_script("stdio_r8") {
        return;
    }
    values(&row("R8"), "1\n1\n1\n");
}

#[test]
fn stdio_r10_tty_child_label() {
    if !have_script("stdio_r10") {
        return;
    }
    values(&row("R10"), "1\n1\n");
}

#[test]
fn stdio_r8b_label_follows_stdin_not_stderr() {
    if !have_script("stdio_r8b") {
        return;
    }
    values(&row("R8b"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r8c_label_at_tty_stdin_with_stderr_redirected() {
    if !have_script("stdio_r8c") {
        return;
    }
    values(&row("R8c"), "rc=0\n1\n1\n1\n");
}

#[test]
fn stdio_r28d_create_question_kept_at_tty_after_keys_file_dash() {
    if !have_script("stdio_r28d") {
        return;
    }
    values(&row("R28d"), "rc=0\n2\n223\n");
}

// ---------------------------------------------------------------- J7

#[test]
fn stdio_r17_mr_keeps_mr_prefix() {
    values(
        &row("R17"),
        "rc=32\nmr: cannot write the output: Bad file descriptor (os error 9)\n",
    );
}

// ---------------------------------------------------------------- J2

#[test]
fn stdio_r20_seeds_and_seat_lines_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--seeds`", "`--seat-lines`", &in_place("`--seat-lines`"))
    );
    values(&row("R20"), &want);
}

#[test]
fn stdio_r21_seeds_file_and_seat_lines_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--seeds-file` 1", "`--seat-lines`", BOTH_WHOLE)
    );
    values(&row("R21"), &want);
}

#[test]
fn stdio_r22_slots_and_keys_file_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--slots`", "`--keys-file`", BOTH_WHOLE)
    );
    values(&row("R22"), &want);
}

#[test]
fn stdio_r23_root_record_and_shapes_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--root-record`", "`--shapes`", BOTH_WHOLE)
    );
    values(&row("R23"), &want);
}

#[test]
fn stdio_r24_seeds_file_and_passphrase_stdin_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2(
            "`--seeds-file` 1",
            "`--passphrase-stdin 1`",
            "To avoid seed files, replace all `--seeds-file` arguments with `--seeds -` and enter the seeds in order, then an empty line."
        )
    );
    values(&row("R24"), &want);
}

#[test]
fn stdio_r25_seeds_file_and_passphrase_file_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2(
            "`--seeds-file` 1",
            "`--passphrase-file 1`",
            "To avoid seed files, replace all `--seeds-file` arguments with `--seeds -` and enter the seeds in order, then an empty line."
        )
    );
    values(&row("R25"), &want);
}

#[test]
fn stdio_r26_seeds_and_keys_file_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--seeds`", "`--keys-file`", &in_place("`--keys-file`"))
    );
    values(&row("R26"), &want);
}

#[test]
fn stdio_r26b_create_keys_file_and_seeds_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--seeds`", "`--keys-file`", &in_place("`--keys-file`"))
    );
    values(&row("R26b"), &want);
}

#[test]
fn stdio_r28_two_seeds_files_refused() {
    let want = format!(
        "rc=64\n{}\n0\n",
        j2("`--seeds-file` 1", "`--seeds-file` 2", BOTH_WHOLE)
    );
    values(&row("R28"), &want);
}

#[test]
fn stdio_r28b_create_question_after_keys_file_refused() {
    values(
        &row("R28b"),
        "rc=64\nmr: `--keys-file` and `create`'s questions both read stdin, and stdin can be read once. Give `--keys-file` a file.\n3\n",
    );
}

#[test]
fn stdio_r28e_create_question_after_seeds_file_dash_refused() {
    values(
        &row("R28e"),
        "rc=64\nmr: `--seeds-file` 1 and `create`'s questions both read stdin, and stdin can be read once. To avoid seed files, replace all `--seeds-file` arguments with `--seeds -` and enter the seeds in order, then an empty line.\n3\n",
    );
}

#[test]
fn stdio_r29_line_readers_passphrase_file_dash_kept() {
    values(&row("R29"), &format!("rc=1\n{SEAT_RACE}\n"));
}

#[test]
fn stdio_r30_line_readers_passphrase_stdin_kept() {
    values(&row("R30"), &format!("rc=1\n{SEAT_RACE}\n"));
}

#[test]
fn stdio_r31_seeds_file_path_and_seat_lines_dash_kept() {
    values(&row("R31"), "rc=0\nseed 1 read as English: as given\n");
}

#[test]
fn stdio_r32_e92_before_j2() {
    values(
        &row("R32"),
        "rc=8\nmr: `--seeds` value 2: type the seeds at their prompt, never on the command line: give `--seeds -`\n0\n",
    );
}

#[test]
fn stdio_r33_dot_slash_dash_is_a_file() {
    values(&row("R33"), "rc=0\nseed 1 read as English: as given\n");
}

#[test]
fn stdio_r28c_create_question_kept_with_keys_file_path() {
    values(&row("R28c"), "rc=0\n2\n223\n");
}

// ---------------------------------------------------------------- J4

const KEY_REFUSED: &str =
    "mr: `--keys-file` line 1: key 1: neither an mk1 plate nor a `[fingerprint/path]xpub` record";

#[test]
fn stdio_r39_root_draws_bom_skipped() {
    values(&row("R39"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r40_keys_file_bom_skipped() {
    let r = row("R40");
    let o = row("O40");
    assert!(o.stdout.starts_with("rc=0\n"), "{}", o.stdout);
    same(&r, &o, "R40 vs O40");
}

#[test]
fn stdio_r41_keys_file_dash_bom_skipped() {
    let r = row("R41");
    let o = row("O40");
    assert!(o.stdout.starts_with("rc=0\n"), "{}", o.stdout);
    same(&r, &o, "R41 vs O40");
}

#[test]
fn stdio_r42_slots_bom_skipped() {
    let r = row("R42");
    let o = row("O42");
    assert!(o.stdout.starts_with("rc=2\n"), "{}", o.stdout);
    assert!(!o.stdout.contains("not a row operation"), "{}", o.stdout);
    same(&r, &o, "R42 vs O42");
}

#[test]
fn stdio_r43_shapes_bom_skipped() {
    let r = row("R43");
    let o = row("O43");
    assert!(o.stdout.starts_with("rc=2\n"), "{}", o.stdout);
    assert!(!o.stdout.contains("block key"), "{}", o.stdout);
    same(&r, &o, "R43 vs O43");
}

#[test]
fn stdio_r44_seat_lines_bom_skipped() {
    let r = row("R44");
    let o = row("O44");
    assert_eq!(o.stdout, "rc=0\nseed 1 read as English: as given\n");
    same(&r, &o, "R44 vs O44");
}

#[test]
fn stdio_r45_seat_lines_dash_bom_skipped() {
    let r = row("R45");
    let o = row("O44");
    assert_eq!(o.stdout, "rc=0\nseed 1 read as English: as given\n");
    same(&r, &o, "R45 vs O44");
}

#[test]
fn stdio_r46_typed_seeds_bom_skipped() {
    let r = row("R46");
    let o = row("O46");
    assert!(o.stdout.starts_with("rc=0\n"), "{}", o.stdout);
    same(&r, &o, "R46 vs O46");
}

#[test]
fn stdio_r47_second_bom_kept() {
    values(&row("R47"), &format!("rc=2\n{KEY_REFUSED}\n0\n"));
}

#[test]
fn stdio_r47b_second_bom_kept_typed_seeds() {
    values(
        &row("R47b"),
        "rc=2\nmr: seed 1: these words are not a valid BIP-39 phrase in any wordlist: word 1 is not in the English list, the list the other words are in: check word 1 against your backup\n",
    );
}

#[test]
fn stdio_r48_root_record_bom_refused() {
    values(
        &row("R48"),
        "rc=2\nmr: `--root-record` - line 1: not this file's text: a byte-order mark\n",
    );
}

#[test]
fn stdio_r49_seeds_file_bom_skipped() {
    values(
        &row("R49"),
        "rc=0\nyour seats' seat checks are printed for comparison where a kit asks for them; never keep them beside your seed: with the seed they test the passphrase\n",
    );
}

// ---------------------------------------------------------------- J8

fn heir_refusal(place: &str) -> String {
    format!(
        "mr: the `--heir-file` path is the file {place} reads: give another path with `--heir-file`"
    )
}

#[test]
fn stdio_r50_heir_replace_notice() {
    values(&row("R50"), "rc=0\n1\n1\n600\n547\n");
}

#[test]
fn stdio_r51_heir_new_file_no_notice() {
    values(&row("R51"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r51b_heir_device_no_notice() {
    values(&row("R51b"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r52_heir_same_as_seeds_file_refused() {
    let want = format!("rc=8\n{}\nunchanged\n0\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R52"), &want);
}

#[test]
fn stdio_r53_heir_same_as_passphrase_file_refused() {
    let want = format!(
        "rc=8\n{}\nunchanged\n",
        heir_refusal("`--passphrase-file 1`")
    );
    values(&row("R53"), &want);
}

#[test]
fn stdio_r54_heir_symlink_to_input_refused() {
    let want = format!("rc=8\n{}\nunchanged\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R54"), &want);
}

#[test]
fn stdio_r55_heir_hard_link_to_input_refused() {
    let want = format!("rc=8\n{}\nunchanged\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R55"), &want);
}

#[test]
fn stdio_r55b_heir_dev_fd_input_refused() {
    let want = format!("rc=8\n{}\nunchanged\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R55b"), &want);
}

#[test]
fn stdio_r55c_heir_proc_self_fd_input_refused() {
    let want = format!("rc=8\n{}\nunchanged\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R55c"), &want);
}

#[test]
fn stdio_r55d_heir_absolute_path_input_refused() {
    let want = format!("rc=8\n{}\nunchanged\n", heir_refusal("`--seeds-file` 1"));
    values(&row("R55d"), &want);
}

#[test]
fn stdio_r56_heir_stdin_never_same_file() {
    values(&row("R56"), "rc=0\n1\n0\n");
}

#[test]
fn stdio_r57_heir_notice_quoted() {
    values(&row("R57"), "rc=0\nmr: replaced 'a b.txt'\n");
}

#[test]
fn stdio_r58_heir_notice_leading_dash() {
    values(&row("R58"), "rc=0\nmr: replaced ./-h.txt\n");
}

#[test]
fn stdio_r59_heir_notice_placeholder() {
    values(&row("R59"), "rc=0\nmr: replaced the `--heir-file` file\n");
}

#[test]
fn stdio_r60_heir_pipe_no_notice() {
    values(&row("R60"), "0\n1\n");
}

#[test]
fn stdio_r61_heir_stream_refused_kept() {
    values(
        &row("R61"),
        "rc=8\nmr: the `--heir-file` path is the file this run's stdout or stderr goes to: give another path with `--heir-file`\n",
    );
}

#[test]
fn keys_file_stdin_aliases_obey_single_reader_rules() {
    for alias in ["/dev/stdin", "/proc/self/fd/0"] {
        for id in ["R26", "R26b", "R28b"] {
            let cmd = cmd_of(id);
            assert!(cmd.contains("--keys-file -"));
            let out = run_cmd(&cmd.replace("--keys-file -", &format!("--keys-file {alias}")));
            assert_eq!(out.stdout, row(id).stdout, "{id}: {alias}");
            assert!(out.stdout.starts_with("rc=64\n"));
        }
    }
}

#[test]
fn network_help_explains_unmarked_paths() {
    let out = run_cmd("mr --help");
    assert!(
        out.stdout
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("A Pubkeys TLV does not identify the network")
    );
}
