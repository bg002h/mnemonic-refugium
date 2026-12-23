//! A closed stdout (`>&-`) fails a run that writes to it: "mr-sitting: cannot
//! write the output: <error>" on stderr (`mr` prints "mr: ..."; FIX stdio
//! contract J7), exit 32 (errata E105, R8; it was 1), the
//! line `mr`'s writer prints
//! (and `root` and `child` already printed through it). std's stdout reports
//! EBADF as a successful write, so the output was lost and the run exited 0.

use crate::common;
use std::process::{Command, Output, Stdio};

const BADF: &str = "mr-sitting: cannot write the output: Bad file descriptor (os error 9)";

/// Runs `mr-sitting <a>` with stdout closed: the shell closes the fd, then
/// execs the program.
fn on_closed(a: &[&str]) -> Output {
    Command::new("sh")
        .arg("-c")
        .arg(r#"exec "$0" "$@" >&-"#)
        .arg(common::sitting_bin())
        .args(a)
        .env("XDG_STATE_HOME", "/nonexistent/mr-sitting-test-state")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

#[test]
fn closed_stdout_exits_32_with_the_line() {
    for a in [
        &["glossary"][..],
        &["glossary", "seed"],
        &["practice"],
        &["--help"],
        &["--version"],
    ] {
        let o = on_closed(a);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(32), "{a:?}: {err}");
        assert_eq!(err.lines().last(), Some(BADF), "{a:?}: {err}");
    }
    // A refusal writes nothing to stdout: its code (an unknown term is a
    // bad command line, 64), and no line.
    let o = on_closed(&["glossary", "no-such-term"]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(64), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
}

/// An open stdout keeps the output and exit 0.
#[test]
fn open_stdout_keeps_the_output() {
    for a in [&["glossary"][..], &["practice"], &["--version"]] {
        let o = common::command(&common::sitting_bin(), a, &common::Opts::bare())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(0), "{a:?}");
        assert!(!o.stdout.is_empty(), "{a:?}");
        assert!(
            o.stderr.is_empty(),
            "{a:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

/// Errata E105, R11: `mr-sitting --help` ends with the exit-status legend.
#[test]
fn e105_sitting_help_legend() {
    let o = common::command(&common::sitting_bin(), &["--help"], &common::Opts::bare())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.trim_end().ends_with(mr_cli::exit_codes::LEGEND),
        "{out}"
    );
}
