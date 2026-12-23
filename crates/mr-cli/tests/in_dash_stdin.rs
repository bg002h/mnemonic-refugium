//! FIX in-dash-stdin (`-` is stdin, SPEC_constellation_cli_uniformity §6j J1).
//! One test per row of `design/FIX_in_dash_stdin.md` §5. Each row's command
//! is read from `design/FIX_in_dash_stdin.rows.tsv` (the exact bytes) and run
//! under `bash -c` in a fresh empty directory with the built `mr` first on
//! PATH, as the doc prints it.

use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn rows_file() -> String {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/FIX_in_dash_stdin.rows.tsv");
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
        "in_dash_{}_{}",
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

fn same(r: &Out, o: &Out, what: &str) {
    assert_eq!(r.code, o.code, "{what}: exit\n{}\n{}", r.stdout, r.stderr);
    assert_eq!(r.stdout, o.stdout, "{what}: stdout");
    assert_eq!(r.stderr, o.stderr, "{what}: stderr");
}

const EMPTY_SLOTS: &str =
    "mr: `--slots`: no rows given: give one row per line, or `--preset none` for slot 0 alone\n";

#[test]
fn in_dash_r1_shapes_reads_stdin() {
    let r = row("R1");
    assert_eq!(r.code, 2, "{}", r.stderr);
    same(&r, &row("O1"), "R1 vs O1");
}

#[test]
fn in_dash_r2_slots_reads_stdin() {
    let r = row("R2");
    assert_eq!(r.code, 2, "{}", r.stderr);
    same(&r, &row("O2"), "R2 vs O2");
}

#[test]
fn in_dash_r3_keys_file_reads_stdin() {
    let r = row("R3");
    assert_eq!(r.code, 0, "{}", r.stderr);
    same(&r, &row("O3"), "R3 vs O3");
}

#[test]
fn in_dash_r4_root_record_reads_stdin() {
    let r = row("R4");
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("mr: `--root-record` - line 1: it must start with refugium-handback 1"),
        "{}",
        r.stderr
    );
}

const W_FILE: &str = "the file `--seat-lines` names holds";
const W_STDIN: &str = "stdin (`--seat-lines -`) holds";

#[test]
fn in_dash_r5_seat_lines_reads_stdin() {
    let r = row("R5");
    let o = row("O5");
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert_eq!(r.stdout, "");
    assert!(o.stderr.contains(W_FILE), "{}", o.stderr);
    assert_eq!(r.stderr, o.stderr.replace(W_FILE, W_STDIN));
}

/// Whether `mr` reads file modes here: on unix only (errata E106). Off unix
/// a `--seeds-file` run has no owner or mode check, and its stderr starts
/// with `SEEDS_NO_MODES`.
const MODES: bool = cfg!(unix);
const SEEDS_NO_MODES: &str = "note: `mr` cannot check who can read a file on this system: make sure only you can read the `--seeds-file` file\n";

#[test]
fn in_dash_r6_seeds_file_redirect() {
    let r = row("R6");
    assert_eq!(r.code, 2, "{}", r.stderr);
    let first = if MODES { "" } else { SEEDS_NO_MODES };
    assert!(
        r.stderr.starts_with(&format!(
            "{first}note: the seeds were read from `--seeds-file`"
        )),
        "{}",
        r.stderr
    );
    same(&r, &row("O6"), "R6 vs O6");
}

#[test]
fn in_dash_r7_seeds_file_pipe_no_mode_check() {
    let r = row("R7");
    assert_eq!(r.code, 2, "{}", r.stderr);
    same(&r, &row("O6"), "R7 vs O6");
}

#[test]
fn in_dash_r8_seeds_file_redirect_mode_checked() {
    let r = row("R8");
    // Off unix no mode check runs: the notes, then the `--seat-lines`
    // refusal (exit 2), as for O8.
    assert_eq!(r.code, if MODES { 8 } else { 2 }, "{}", r.stderr);
    assert_eq!(r.stderr.starts_with(SEEDS_NO_MODES), !MODES, "{}", r.stderr);
    same(&r, &row("O8"), "R8 vs O8");
}

#[test]
fn in_dash_r9_seeds_file_dash_conflicts_seeds_dash() {
    let r = row("R9");
    assert_eq!(r.code, 64, "{}", r.stderr);
    assert!(
        r.stderr
            .contains("the argument '--seeds-file <file>' cannot be used with '--seeds <->...'"),
        "{}",
        r.stderr
    );
}

/// FIX stdio contract D4 (§6j J2): `--seeds` is a line reader, so the advice
/// is to give `--seat-lines` a file.
const J2_SEEDS_SEAT_LINES: &str = "mr: `--seeds` and `--seat-lines` both read stdin, and stdin can be read once. Give `--seat-lines` a file in place of `-`.\n";

#[test]
fn in_dash_r10_seat_lines_after_seeds_prompt() {
    let r = row("R10");
    assert_eq!(r.code, 64, "{}", r.stderr);
    assert_eq!(r.stderr, J2_SEEDS_SEAT_LINES);
}

#[test]
fn in_dash_r11_empty_stdin_is_empty_file() {
    let r = row("R11");
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert_eq!(r.stderr, "mr: `--shapes`: the file holds no block\n");
    same(&r, &row("O11"), "R11 vs O11");
}

#[test]
fn in_dash_r12_dot_slash_dash_is_a_file() {
    let r = row("R12");
    assert_eq!(r.code, 2, "{}", r.stderr);
    same(&r, &row("O1"), "R12 vs O1");
}

const O13_TAIL: &str =
    "seat @0, letter A: no given seed has its fingerprint; seed 1 has this letter but fp 1d39a522";

#[test]
fn in_dash_r13_passphrase_file_dash_is_stdin() {
    let r = row("R13");
    assert_eq!(r.code, 1, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains(O13_TAIL), "{}", r.stdout);
    same(&r, &row("O13"), "R13 vs O13");
}

#[test]
fn in_dash_r14_passphrase_file_dash_after_seeds() {
    let r = row("R14");
    assert_eq!(r.code, 1, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains(O13_TAIL), "{}", r.stdout);
    same(&r, &row("O14"), "R14 vs O14");
}

#[test]
fn in_dash_r15_passphrase_file_dot_slash_dash() {
    let r = row("R15");
    assert_eq!(r.code, 1, "{}{}", r.stdout, r.stderr);
    assert_eq!(r.stdout, row("O13").stdout);
}

#[test]
fn in_dash_r16_seat_lines_after_seeds_reads_rest() {
    let r = row("R16");
    assert_eq!(r.code, 64, "{}", r.stderr);
    assert_eq!(r.stderr, J2_SEEDS_SEAT_LINES);
}

#[test]
fn in_dash_r17_empty_slots_refused() {
    for id in ["R17", "O17"] {
        let r = row(id);
        assert_eq!(r.code, 2, "{id}: {}", r.stderr);
        assert!(r.stderr.ends_with(EMPTY_SLOTS), "{id}: {}", r.stderr);
    }
}

#[test]
fn in_dash_r18_shapes_secret_not_echoed() {
    for id in ["R18", "O18"] {
        let r = row(id);
        assert_eq!(r.stdout.trim(), "0", "{id}");
    }
    // The pipeline's status is grep's; run mr's own for the exit code.
    let cmd = cmd_of("R18");
    let (head, _) = cmd.split_once(" 2>&1 >/dev/null").unwrap();
    let r = run_cmd(head);
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(!r.stderr.contains("xprv9s21"), "{}", r.stderr);
}

#[test]
fn in_dash_r19_seeds_file_char_device_refused() {
    let r = row("R19");
    assert_eq!(r.code, 32, "{}", r.stderr);
    assert!(
        !r.stderr.contains("note: the seeds were read"),
        "{}",
        r.stderr
    );
    same(&r, &row("O19"), "R19 vs O19");
}

#[test]
fn in_dash_r20_comment_only_slots_refused() {
    let r = row("R20");
    assert_eq!(r.code, 2, "{}", r.stderr);
    assert!(r.stderr.ends_with(EMPTY_SLOTS), "{}", r.stderr);
}

#[test]
fn in_dash_shapes_block_slots_dash_is_a_file() {
    // I-5: a `--shapes` block's `slots -` is no flag, so `-` stays a file
    // named `-` (here absent), never stdin.
    use crate::fi4_shapes::{block, create, three_seat_args};
    use crate::m11_common::{code, err};
    use crate::root_fixtures::{J1_TEMPLATE, J4_SHAPE_1};
    let blocks = [
        block(J1_TEMPLATE, &[]),
        format!("template {J4_SHAPE_1}\nslots -"),
    ];
    let o = create(&three_seat_args(&blocks, &[]));
    code(&o, 32);
    // The OS's own text for a missing file (error 2).
    let missing = if cfg!(windows) {
        "The system cannot find the file specified."
    } else {
        "No such file or directory"
    };
    assert!(
        err(&o).contains(&format!(
            "`--slots`: cannot read the file: {missing} (os error 2)"
        )),
        "{}",
        err(&o)
    );
}
