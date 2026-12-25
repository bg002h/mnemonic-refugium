//! FIX stdio contract (`mr-sitting`; SPEC_constellation_cli_uniformity §6j
//! J7, J12). One test per `mr-sitting` row of `design/FIX_stdio_contract.md`
//! §5. Each row's command is read from `design/FIX_stdio_contract.rows.tsv`
//! (the exact bytes) and run under `bash -c` in a fresh directory with the
//! built `mr-sitting` first on PATH, stdin null, as the doc prints it.

use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn cmd_of(id: &str) -> String {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/FIX_stdio_contract.rows.tsv");
    let text = std::fs::read_to_string(p).expect("rows file");
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('\t') {
            if k == id {
                return v.to_string();
            }
        }
    }
    panic!("no row {id}");
}

fn row(id: &str) -> Out {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_mr-sitting"));
    let bindir = bin.parent().unwrap().to_path_buf();
    let dir = std::env::temp_dir().join(format!(
        "stdio_ms_{}_{}",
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
        .arg(cmd_of(id))
        .current_dir(&dir)
        .env("PATH", path)
        .env("XDG_STATE_HOME", dir.join("state"))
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

/// The row's printed values: the exit code line first, then every line, each
/// compared whole.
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

const BADF: &str = "mr-sitting: cannot write the output: Bad file descriptor (os error 9)";

#[test]
fn stdio_r9_sitting_root_no_label_off_tty() {
    values(&row("R9"), "rc=0\n0\n1\n");
}

#[test]
fn stdio_r11_sitting_help_closed_stdout() {
    values(&row("R11"), &format!("rc=32\n{BADF}\n"));
}

#[test]
fn stdio_r12_sitting_version_closed_stdout() {
    values(&row("R12"), &format!("rc=32\n{BADF}\n"));
}

#[test]
fn stdio_r13_sitting_glossary_closed_stdout() {
    values(&row("R13"), &format!("rc=32\n{BADF}\n"));
}

#[test]
fn stdio_r14_sitting_practice_closed_stdout() {
    values(&row("R14"), &format!("rc=32\n{BADF}\n"));
}

#[test]
fn stdio_r15_sitting_help_full_disk() {
    values(
        &row("R15"),
        "rc=32\nmr-sitting: cannot write the output: No space left on device (os error 28)\n",
    );
}

#[test]
fn stdio_r16_sitting_root_closed_stdout() {
    values(&row("R16"), &format!("rc=32\n{BADF}\n"));
}

#[test]
fn stdio_r18_sitting_usage_text_kept() {
    values(
        &row("R18"),
        "rc=64\nmr-sitting: there is no glossary entry zzz: mr-sitting glossary lists them\n",
    );
}

#[test]
fn stdio_r19_sitting_help_to_file() {
    values(&row("R19"), "rc=0\n0\n2\n");
}

#[test]
fn stdio_root_refusal_keeps_cli_prefix() {
    let out = Command::new(env!("CARGO_BIN_EXE_mr-sitting"))
        .args(["child", "--network", "signet", "--letters", "B"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .any(|l| l.starts_with("mr: root 1 is not a 24-word English root"))
    );
}

#[test]
fn stdio_sitting_dash_refused_before_files() {
    for (verb, flag) in [
        ("sit", "--plan"),
        ("sit", "--closing-in"),
        ("verify", "--plan"),
        ("verify", "--hand-back"),
    ] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mr-sitting"));
        cmd.arg(verb);
        for arg in ["--plan", "--hand-back"] {
            cmd.arg(arg).arg(if flag == arg { "-" } else { "missing" });
        }
        if flag == "--closing-in" {
            cmd.args(["--closing-in", "-", "--closing-out", "unused"]);
        }
        if verb == "verify" {
            cmd.args(["--key", "B"]);
        }
        let out = cmd.stdin(Stdio::null()).output().unwrap();
        assert_eq!(out.status.code(), Some(64));
        assert!(String::from_utf8_lossy(&out.stderr).contains(&format!(
            "mr-sitting: `{flag}` and `{verb}`'s questions both read stdin"
        )));
    }
}
