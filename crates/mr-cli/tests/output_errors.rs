//! A stdout that cannot be written (opened read-only, `1</dev/null`, with
//! Linux's access mode 3, or closed, `>&-`) fails the run like any other
//! write error: "mr: cannot write the output: <error>" on stderr, exit 32 (errata E105; was 1)
//! (FOLLOWUPS `mr-output-sink-read-only-stdout`; the rule of ms, mk and md).
//! std's stdout reports EBADF as a successful write, so without the probe in
//! `src/out.rs` the output is lost and the run exits 0.
#![cfg(target_os = "linux")]

use std::os::fd::{FromRawFd, OwnedFd};
use std::process::{Command, Output, Stdio};

const BADF: &str = "mr: cannot write the output: Bad file descriptor (os error 9)";

fn mr() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mr"))
}

fn on_read_only(a: &[&str]) -> Output {
    let ro = std::fs::File::open("/dev/null").unwrap();
    mr().args(a)
        .stdout(Stdio::from(ro))
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

/// std's stdout reports EBADF as a successful write, so a stdout opened
/// read-only (`mr procedure 1</dev/null`) lost the output and exited 0.
#[test]
fn read_only_stdout_exits_32_with_the_line() {
    for a in [&["procedure"][..], &["--help"], &["--version"]] {
        let o = on_read_only(a);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(32), "{a:?}: {err}");
        assert_eq!(err.lines().last(), Some(BADF), "{a:?}: {err}");
    }
    // A run that writes nothing to stdout keeps its code and prints no line:
    // a verb that writes its files, and a verb that fails.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("output_errors_ro");
    let _ = std::fs::remove_dir_all(&dir);
    let o = on_read_only(&["vectors", "--out", dir.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
    let o = on_read_only(&["procedure", "no-such-page"]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(64), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
}

/// Linux accepts access mode 3 (`O_WRONLY | O_RDWR`): the fd can neither read
/// nor write, and a write gets EBADF, which std reports as a success.
#[test]
fn no_access_mode_stdout_exits_32_with_the_line() {
    let fd = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_ACCMODE) };
    assert!(fd >= 0);
    let o = mr()
        .arg("procedure")
        .stdout(Stdio::from(unsafe { OwnedFd::from_raw_fd(fd) }))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(32), "{err}");
    assert_eq!(err.lines().last(), Some(BADF), "{err}");
}

/// A stdout opened read-write (a terminal, `1<>file`) is writable: the probe
/// must not treat it as read-only.
#[test]
fn read_write_stdout_keeps_the_output_and_exits_0() {
    let p = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("output_errors_rw");
    let rw = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&p)
        .unwrap();
    let o = mr()
        .arg("procedure")
        .stdout(Stdio::from(rw))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
    assert!(std::fs::metadata(&p).unwrap().len() > 0, "output lost");
}

/// Runs `mr <a>` with stdout closed (`>&-`); stdin
/// is closed too unless `keep_stdin` (`<&-`): the shell closes the fd, then execs `mr`.
fn on_closed(a: &[&str], keep_stdin: bool) -> Output {
    let script = if keep_stdin {
        r#"exec "$0" "$@" >&-"#
    } else {
        r#"exec "$0" "$@" >&- <&-"#
    };
    Command::new("sh")
        .arg("-c")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_mr"))
        .args(a)
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

/// std's stdout reports EBADF as a successful write, so a closed stdout
/// (`mr procedure >&-`) lost the output and exited 0. The fd is now held
/// by `/dev/null` from the start (no file the run opens can take it), and a
/// write to it fails the run like any other write error.
#[test]
fn closed_stdout_exits_32_with_the_line() {
    for keep_stdin in [true, false] {
        for a in [&["procedure"][..], &["--help"], &["--version"]] {
            let o = on_closed(a, keep_stdin);
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(
                o.status.code(),
                Some(32),
                "{a:?} keep_stdin {keep_stdin}: {err}"
            );
            assert_eq!(err.lines().last(), Some(BADF), "{a:?}: {err}");
        }
    }
    // A run that fails before writing keeps its code and prints no line.
    let o = on_closed(&["procedure", "no-such-page"], true);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(64), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
}

/// The files of `dir`, by name, with their bytes.
fn tree(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut m = std::collections::BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let name = p.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
                m.insert(name, std::fs::read(&p).unwrap());
            }
        }
    }
    m
}

/// A verb whose output goes to `--out` writes nothing to stdout, so a
/// closed stdout does not fail it; and the files it opens are not fd 1, so
/// they hold exactly what an ordinary run writes.
#[test]
fn closed_stdout_with_out_succeeds_and_nothing_goes_astray() {
    let base = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (want, got) = (
        base.join("output_errors_open"),
        base.join("output_errors_closed"),
    );
    for d in [&want, &got] {
        let _ = std::fs::remove_dir_all(d);
    }
    let o = mr()
        .args(["vectors", "--out", want.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let o = on_closed(&["vectors", "--out", got.to_str().unwrap()], false);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(!err.contains("cannot write"), "{err}");
    let (w, g) = (tree(&want), tree(&got));
    assert!(!w.is_empty());
    assert_eq!(w.keys().collect::<Vec<_>>(), g.keys().collect::<Vec<_>>());
    assert!(w == g, "a file differs from an ordinary run's");
}
