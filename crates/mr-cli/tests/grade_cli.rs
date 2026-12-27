//! FIX_mra1205_out (grading mra1205 rulings R1, R3): cli-1 and cli-5.
#![cfg(target_os = "linux")]
use std::process::{Command, Stdio};

const DICE: &str =
    "35324311511141422543113431465616556455434512646432235113464453546523222252214312336532453365";

fn feed(mut c: std::process::Child) -> std::process::Output {
    use std::io::Write;
    c.stdin
        .take()
        .unwrap()
        .write_all(format!("{DICE}\n\n\n\n").as_bytes())
        .unwrap();
    c.wait_with_output().unwrap()
}

fn root(stderr: Stdio) -> std::process::Output {
    feed(
        Command::new(env!("CARGO_BIN_EXE_mr"))
            .args(["root", "--letters", "B,D", "--from", "dice"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .unwrap(),
    )
}

fn ruled(o: &std::process::Output, how: &str) {
    let so = String::from_utf8_lossy(&o.stdout);
    eprintln!(
        "GRADE cli-1 {how}: code={:?} stdout=<<{so}>>",
        o.status.code()
    );
    assert_eq!(o.status.code(), Some(32), "{how}: exit IO (32)");
    assert!(
        !so.contains("engrave"),
        "{how}: no engrave/destroy lines after the words were lost"
    );
}

#[test]
fn grade_cli1_control_writable_stderr_prints_engrave() {
    let o = root(Stdio::piped());
    assert_eq!(o.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&o.stdout).contains("engrave"));
}

#[test]
fn grade_cli1_full_stderr() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    ruled(&root(Stdio::from(full)), "full");
}

#[test]
fn grade_cli1_readonly_stderr() {
    ruled(
        &root(Stdio::from(std::fs::File::open("/dev/null").unwrap())),
        "read-only",
    );
}

#[test]
fn grade_cli1_closed_stderr() {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mr"));
    cmd.args(["root", "--letters", "B,D", "--from", "dice"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::close(2);
            Ok(())
        });
    }
    ruled(&feed(cmd.spawn().unwrap()), "closed");
}

/// DECIDED (FIX_mra1205_out): a stderr pipe whose reader has gone does not
/// take the words either: exit 32, no engrave or destroy line.
#[test]
fn grade_cli1_broken_pipe_stderr() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["root", "--letters", "B,D", "--from", "dice"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(c.stderr.take());
    ruled(&feed(c), "broken pipe");
}

fn echo_on(fd: i32) -> bool {
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(fd, &mut t) }, 0);
    t.c_lflag & libc::ECHO != 0
}

/// A pty slave on fd 0; returns the master.
fn pty_stdin() -> i32 {
    unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        let s = libc::open(libc::ptsname(m), libc::O_RDWR | libc::O_NOCTTY);
        assert!(s >= 0);
        assert_eq!(libc::dup2(s, 0), 0);
        m
    }
}

/// cli-5 ruling: an overlapping guard is refused (not Off, not Shown), and the
/// terminal ends with its echo on.
#[test]
fn grade_cli5_overlapping_guard_is_refused() {
    let _m = pty_stdin();
    assert!(echo_on(0));
    let a = mr_cli::noecho::Echo::stdin();
    assert!(!echo_on(0));
    let b = mr_cli::noecho::Echo::stdin();
    let off = matches!(b, mr_cli::noecho::Echo::Off(_));
    let shown = matches!(b, mr_cli::noecho::Echo::Shown);
    drop(a);
    drop(b);
    assert!(echo_on(0), "echo left off");
    assert!(
        !off && !shown,
        "second guard was not refused (off={off}, shown={shown})"
    );
}

/// cli-5 ruling at the caller: a secret question asked while another guard
/// holds the echo is refused, exit 101, before it reads anything.
#[test]
fn grade_cli5_ask_secret_under_a_live_guard_refuses() {
    let m = pty_stdin();
    let a = mr_cli::noecho::Echo::stdin();
    // An answer arrives on the terminal after each flush (echo-off uses
    // TCSAFLUSH), so the unmodified code reads it instead of hanging.
    std::thread::spawn(move || {
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            unsafe { libc::write(m, b"typed\n".as_ptr().cast(), 6) };
        }
    });
    let r = mr_cli::common::ask_secret("q:");
    drop(a);
    match r {
        Err(f) => {
            eprintln!(
                "GRADE cli-5 caller: code {} message <<{}>>",
                f.code, f.message
            );
            assert_eq!(f.code, 101);
            assert_eq!(
                f.message,
                "another prompt holds the terminal's echo: nothing was asked"
            );
        }
        Ok(v) => panic!(
            "asked under a live guard: answered {:?}",
            v.map(|z| z.len())
        ),
    }
}

/// cli-5 ruling at the second caller (`--passphrase-stdin`'s line read on a
/// terminal): refused the same way, before its label is printed.
#[test]
fn grade_cli5_passphrase_stdin_under_a_live_guard_refuses() {
    let m = pty_stdin();
    let a = mr_cli::noecho::Echo::stdin();
    std::thread::spawn(move || {
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            unsafe { libc::write(m, b"typed\n".as_ptr().cast(), 6) };
        }
    });
    let plan = mr_cli::passphrase::Plan::check(&["1".to_string()], &[], true, false).unwrap();
    let (mut entries, mut flags) = (Vec::new(), Vec::new());
    let r = plan.read(&mut entries, &mut flags);
    drop(a);
    match r {
        Err(f) => {
            eprintln!(
                "GRADE cli-5 passphrase caller: code {} message <<{}>>",
                f.code, f.message
            );
            assert_eq!(f.code, 101);
            assert_eq!(
                f.message,
                "another prompt holds the terminal's echo: nothing was asked"
            );
            assert!(entries.is_empty());
        }
        Ok(()) => panic!("asked under a live guard: read {} entries", entries.len()),
    }
}

/// cli-5 ruling under threads: guards taken and dropped on four threads.
/// R3's rule ("a second guard while one is live gets Held") must hold while
/// the first guard is inside its drop too: the echo must end on.
#[test]
fn grade_cli5_guard_race_with_a_dropping_guard() {
    let _m = pty_stdin();
    assert!(echo_on(0));
    let go = std::sync::Arc::new(std::sync::Barrier::new(4));
    let hs: Vec<_> = (0..4)
        .map(|_| {
            let go = go.clone();
            std::thread::spawn(move || {
                go.wait();
                for _ in 0..20000 {
                    let g = mr_cli::noecho::Echo::stdin();
                    drop(g);
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    assert!(
        echo_on(0),
        "echo left off after guards raced a dropping guard"
    );
}

/// Item 7 / R3: a lost compare-exchange is `Held` and nothing else. On a pty
/// every request is `Off` or `Held`; `Shown` or `NotTerminal` means the
/// outcome was re-derived from a flag read afterwards.
#[test]
fn grade_cli5_race_outcomes_are_only_off_or_held() {
    let _m = pty_stdin();
    let go = std::sync::Arc::new(std::sync::Barrier::new(4));
    let hs: Vec<_> = (0..4)
        .map(|_| {
            let go = go.clone();
            std::thread::spawn(move || {
                go.wait();
                let mut odd = 0usize;
                for _ in 0..20000 {
                    let g = mr_cli::noecho::Echo::stdin();
                    if !matches!(g, mr_cli::noecho::Echo::Off(_) | mr_cli::noecho::Echo::Held) {
                        odd += 1;
                    }
                    drop(g);
                }
                odd
            })
        })
        .collect();
    let odd: usize = hs.into_iter().map(|h| h.join().unwrap()).sum();
    assert_eq!(odd, 0, "{odd} request(s) were neither Off nor Held");
    assert!(echo_on(0));
}

/// A guard that is dropped frees the echo: the next request gets `Off`.
#[test]
fn grade_cli5_guard_is_free_again_after_a_drop() {
    let _m = pty_stdin();
    drop(mr_cli::noecho::Echo::stdin());
    let b = mr_cli::noecho::Echo::stdin();
    let off = matches!(b, mr_cli::noecho::Echo::Off(_));
    drop(b);
    assert!(off, "a dropped guard left the echo held");
    assert!(echo_on(0));
}

/// Both callers refuse `Held` before printing anything: fd 2 stays empty.
#[test]
fn grade_cli5_refusal_prints_nothing_before_refusing() {
    use std::os::fd::AsRawFd;
    let m = pty_stdin();
    let a = mr_cli::noecho::Echo::stdin();
    std::thread::spawn(move || {
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            unsafe { libc::write(m, b"typed\n".as_ptr().cast(), 6) };
        }
    });
    let path = std::env::temp_dir().join(format!("grade_cli5_stderr_{}", std::process::id()));
    let f = std::fs::File::create(&path).unwrap();
    assert_eq!(unsafe { libc::dup2(f.as_raw_fd(), 2) }, 2);
    let r1 = mr_cli::common::ask_secret("q:");
    let plan = mr_cli::passphrase::Plan::check(&["1".to_string()], &[], true, false).unwrap();
    let (mut entries, mut flags) = (Vec::new(), Vec::new());
    let r2 = plan.read(&mut entries, &mut flags);
    drop(a);
    let got = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(r1.is_err() && r2.is_err());
    assert!(
        got.is_empty(),
        "printed before refusing: {:?}",
        String::from_utf8_lossy(&got)
    );
}
