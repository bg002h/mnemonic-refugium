//! The M13a confirmation review r2 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r2.md`): no secret echoed from
//! a malformed value (r2-m-1) or a `--slots` file (r2-m-2), an ignored
//! signal left ignored at the passphrase prompt (r2-m-3), the warning when
//! the echo cannot be turned off (r2-m-4), the echo kept off across a stop
//! and a continue (r2-n-1), the bundle merge note printed with the bundle
//! list (r2-n-2) and the hot child's questions asked after the template's
//! own refusals (r2-n-3).
//!
//! Every seed is a public test seed (see `m13a_common`); the phrases and
//! keys fed to the refusals are public test data too.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, on stdin.
const DEV: &str = "Alice's phone\n";

/// The owner-heir template, typed in order.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// The owner-heir template with typed @0 the hot seat, child of seed A.
fn oh_hot(delta: &str) -> Cr {
    Cr::new(OH)
        .with(&["--delta-blocks", delta])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
}

/// A public test seed's words.
fn phrase() -> String {
    SeedSpec::tag(9, "m13a-fold")
        .words()
        .expect("words")
        .to_string()
}

/// A public test tprv.
const TPRV: &str = "tprv8ZgxMBicQKsPd9TeAdPADNnSyH9SSUUbTVeFszDE23Ki6TBB5nCefAdHkK8Fm3qMQR6sHwA56zqRmKmxnHk37JkiFzvncDqoKmPWubu7hDF";

/// Whether the output carries any 12 characters of `secret`, in any case.
fn leaks(o: &std::process::Output, secret: &str) -> bool {
    let text = all(o).to_ascii_lowercase();
    let s = secret.to_ascii_lowercase();
    text.contains(&s)
        || (0..=s.len().saturating_sub(12))
            .any(|i| s.get(i..i + 12).is_some_and(|p| text.contains(p)))
}

/// Runs `c` with `flag value`: refused (exit 2, errata E105) and no 12 characters of
/// `secret` on either stream.
#[track_caller]
fn no_echo(c: &Cr, flag: &str, value: &str, secret: &str) {
    let o = c.clone().with(&[flag, value]).run_in(DEV);
    assert_eq!(o.status.code(), Some(2), "{flag}: {}", all(&o));
    assert!(!leaks(&o, secret), "{flag} echoed its value: {}", all(&o));
    // The refusal names the flag (review M13a r5, errata E47's allowlist:
    // a value that parsed as no public type is named by flag and position).
    has(&o, &format!("`{flag}`"));
}

// ---- r2-m-1: a malformed value is not echoed ----------------------------------

#[test]
fn m13a_fold_r2_scrub_stray_token() {
    let w = phrase();
    no_echo(&oh(), "--role", &format!("carol=cosigner:A {w}"), &w);
    no_echo(&oh(), "--role", &format!("carol=cosigner;{w}"), &w);
    no_echo(&oh(), "--role", &format!("carol=cosigner:{w} x"), &w);
    let semi = w.replace(' ', ";");
    no_echo(&oh(), "--role", &format!("carol=cosigner:{semi}"), &semi);
    let tabs = w.replace(' ', "\t");
    no_echo(&oh(), "--round", &format!("@0={tabs}"), &tabs);
}

#[test]
fn m13a_fold_r2_scrub_misspelt_word() {
    let w = phrase();
    let mut words: Vec<&str> = w.split(' ').collect();
    words[5] = "thnk";
    let typo = words.join(" ");
    no_echo(&oh(), "--role", &format!("carol=cosigner:{typo}'"), &typo);
    // Each run of real words is gone, not only the whole phrase.
    let o = oh()
        .with(&["--role", &format!("carol=cosigner:{typo}'")])
        .run();
    for run in [words[..5].join(" "), words[6..].join(" ")] {
        assert!(!leaks(&o, &run), "a run of real words echoed: {}", all(&o));
    }
}

#[test]
fn m13a_fold_r2_scrub_trailing_punctuation() {
    no_echo(&oh(), "--role", &format!("carol=cosigner:{TPRV}."), TPRV);
    no_echo(&oh(), "--round", &format!("@0={TPRV}!"), TPRV);
    no_echo(&oh(), "--compromised", &format!("{TPRV};x"), TPRV);
    no_echo(&oh(), "--bundle-account", &format!("({TPRV}):84:0"), TPRV);
    let ms1 = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
    no_echo(&oh(), "--round", &format!("@0=\"{ms1}\""), ms1);
    let hex = "0c1e24e5917779d297e14d45f14e1a1a";
    no_echo(&oh(), "--compromised", &format!("{hex}."), hex);
}

// ---- r2-m-2: a `--slots` file is not echoed -----------------------------------

/// A `--slots` file holding `text`, in the test's scratch directory.
fn slots_file(name: &str, text: &str) -> String {
    scratch(name, text)
}

#[test]
fn m13a_fold_r2_slots_file_not_echoed() {
    let w = phrase();
    for (name, text, secret) in [
        ("m13a-r2-seed.txt", format!("{w}\n"), w.clone()),
        (
            "m13a-r2-seed-after-row.txt",
            format!("keep keep\n{w}\n"),
            w.clone(),
        ),
        (
            "m13a-r2-tprv.txt",
            format!("keep {TPRV}\n"),
            TPRV.to_owned(),
        ),
        (
            "m13a-r2-typo.txt",
            format!("# rows\n{}\n", w.replacen(' ', " thnk ", 1)),
            w.split(' ').skip(1).collect::<Vec<_>>().join(" "),
        ),
    ] {
        let p = slots_file(name, &text);
        let o = Cr::new(OH)
            .with(&["--delta-blocks", "52560"])
            .table(&["--slots", &p])
            .run();
        assert_eq!(o.status.code(), Some(2), "{name}: {}", all(&o));
        assert!(!leaks(&o, &secret), "{name} echoed: {}", all(&o));
        has(&o, "`--slots` line");
    }
    // A plain mistyped row is named by line and operation, not quoted
    // (review M13a r5, errata E47).
    let p = slots_file("m13a-r2-plain.txt", "kepp\n");
    let o = Cr::new(OH)
        .with(&["--delta-blocks", "52560"])
        .table(&["--slots", &p])
        .run();
    code(&o, 2);
    has(&o, "`--slots` line 1: operation 1 is not a row operation");
    assert!(!all(&o).contains("kepp"), "{}", all(&o));
}

// ---- r2-m-3, r2-n-1: signals at the passphrase prompt -------------------------

#[cfg(target_os = "linux")]
mod pty {
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::time::{Duration, Instant};

    /// A pseudo-terminal: the master side (the test's keyboard and screen)
    /// and the slave side (the child's stdin).
    pub struct Pty {
        pub master: std::fs::File,
        pub slave: OwnedFd,
    }

    pub fn open() -> Pty {
        // SAFETY: plain libc calls on descriptors this function owns.
        unsafe {
            let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            assert!(m >= 0, "posix_openpt");
            assert_eq!(libc::grantpt(m), 0, "grantpt");
            assert_eq!(libc::unlockpt(m), 0, "unlockpt");
            let mut name = [0 as libc::c_char; 128];
            assert_eq!(libc::ptsname_r(m, name.as_mut_ptr(), name.len()), 0);
            let s = libc::open(name.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
            assert!(s >= 0, "open the slave");
            let fl = libc::fcntl(m, libc::F_GETFL);
            libc::fcntl(m, libc::F_SETFL, fl | libc::O_NONBLOCK);
            Pty {
                master: std::fs::File::from_raw_fd(m),
                slave: OwnedFd::from_raw_fd(s),
            }
        }
    }

    impl Pty {
        /// Whether the terminal echoes typed input now.
        pub fn echo(&self) -> bool {
            // SAFETY: tcgetattr on an open descriptor into a zeroed struct.
            unsafe {
                let mut t: libc::termios = std::mem::zeroed();
                assert_eq!(libc::tcgetattr(self.slave.as_raw_fd(), &mut t), 0);
                t.c_lflag & libc::ECHO != 0
            }
        }

        /// Turns the echo on, as a shell restoring its own settings does.
        pub fn set_echo_on(&self) {
            // SAFETY: as in `echo`.
            unsafe {
                let mut t: libc::termios = std::mem::zeroed();
                assert_eq!(libc::tcgetattr(self.slave.as_raw_fd(), &mut t), 0);
                t.c_lflag |= libc::ECHO;
                assert_eq!(
                    libc::tcsetattr(self.slave.as_raw_fd(), libc::TCSANOW, &t),
                    0
                );
            }
        }

        /// Waits until the echo is `want` (the child switched it).
        pub fn wait_echo(&self, want: bool) -> bool {
            let end = Instant::now() + Duration::from_secs(20);
            while Instant::now() < end {
                if self.echo() == want {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            false
        }

        pub fn type_line(&mut self, line: &str) {
            self.master.write_all(line.as_bytes()).expect("type");
            self.master.flush().expect("flush");
        }

        /// What the terminal showed so far.
        pub fn screen(&mut self) -> String {
            let mut out = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                match self.master.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => out.extend_from_slice(&buf[..n]),
                    Err(_) => break,
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        }
    }
}

/// A run with a passphrase prompt (a no-seat parent's second passphrase).
#[cfg(target_os = "linux")]
fn prompted(pw: &str) -> Cr {
    let _ = pw;
    oh_hot("52560").with(&["--passphrase", "1=-"])
}

/// Spawns `c` with the terminal as stdin, `setup` run in the child before
/// `mr` starts.
#[cfg(target_os = "linux")]
fn spawn_on(c: &Cr, p: &pty::Pty, setup: fn()) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mr"));
    cmd.args(crate::seeds_stdin::seeds_to_stdin(&c.args(), "").0)
        .stdin(Stdio::from(p.slave.try_clone().expect("slave")))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: `setup` makes async-signal-safe calls only.
    unsafe {
        cmd.pre_exec(move || {
            setup();
            Ok(())
        });
    }
    cmd.spawn().expect("run mr")
}

/// The state letter of process `pid` (`T` when stopped).
#[cfg(target_os = "linux")]
fn state(pid: u32) -> char {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    s.rsplit(')')
        .next()
        .and_then(|r| r.trim_start().chars().next())
        .unwrap_or('?')
}

#[cfg(target_os = "linux")]
fn wait_state(pid: u32, want: char) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while std::time::Instant::now() < end {
        if state(pid) == want {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[cfg(target_os = "linux")]
fn kill(child: &std::process::Child, sig: libc::c_int) {
    // SAFETY: a signal to our own child.
    assert_eq!(unsafe { libc::kill(child.id() as libc::pid_t, sig) }, 0);
}

/// The child's standard error, collected as it is written, so a test types
/// each answer only once its question is printed (the echo is turned off,
/// the typed-ahead input flushed, before the question is printed).
#[cfg(target_os = "linux")]
struct Tap(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

#[cfg(target_os = "linux")]
impl Tap {
    fn on(child: &mut std::process::Child) -> Tap {
        use std::io::Read;
        let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut err = child.stderr.take().expect("stderr");
        let sink = std::sync::Arc::clone(&buf);
        std::thread::spawn(move || {
            let mut b = [0u8; 512];
            while let Ok(n) = err.read(&mut b) {
                if n == 0 {
                    break;
                }
                sink.lock().expect("lock").extend_from_slice(&b[..n]);
            }
        });
        Tap(buf)
    }

    /// Waits until `text` is on standard error `nth` times (1 for the first).
    fn wait_for(&self, text: &str, nth: usize) -> bool {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < end {
            let s = String::from_utf8_lossy(&self.0.lock().expect("lock")).into_owned();
            if s.matches(text).count() >= nth {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
}

/// Types the seeds at their prompt (errata E92; echoed, like the draws).
#[cfg(target_os = "linux")]
fn type_seeds(p: &mut pty::Pty, tap: &Tap, pw: &str) {
    let (_, seeds) = crate::seeds_stdin::seeds_to_stdin(&prompted(pw).args(), "");
    assert!(
        tap.wait_for("then an empty line to end:", 1),
        "no seeds prompt"
    );
    p.type_line(&seeds);
}

/// Types the three answers of `--passphrase 1=-` for a no-seat hot parent
/// (twice, then once more), each when its question is printed.
#[cfg(target_os = "linux")]
fn type_answers(p: &mut pty::Pty, tap: &Tap, pw: &str) {
    for q in [
        "seed 1's passphrase (not shown):",
        "seed 1's passphrase, typed a second time:",
        "fills no seat, so nothing on the card checks its passphrase: type it again:",
    ] {
        assert!(tap.wait_for(q, 1), "no question {q:?}");
        p.type_line(&format!("{pw}\n"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn m13a_fold_r2_ignored_signal_stays_ignored() {
    use std::os::unix::process::ExitStatusExt;
    let pw = "hot-parent-pw-m13a";
    let mut p = pty::open();
    let mut child = spawn_on(&prompted(pw), &p, || {
        // SAFETY: signal() is async-signal-safe.
        unsafe {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            libc::signal(libc::SIGINT, libc::SIG_IGN);
        }
    });
    let tap = Tap::on(&mut child);
    type_seeds(&mut p, &tap, pw);
    assert!(p.wait_echo(false), "the prompt turns the echo off");
    kill(&child, libc::SIGHUP);
    kill(&child, libc::SIGINT);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        child.try_wait().expect("try_wait").is_none(),
        "an ignored SIGHUP or SIGINT ended the run"
    );
    assert!(!p.echo(), "the echo stays off at the prompt");
    type_answers(&mut p, &tap, pw);
    assert!(p.wait_echo(true), "the echo is back after the answer");
    p.type_line(DEV);
    let o = child.wait_with_output().expect("wait");
    ok(&o);
    assert!(!p.screen().contains(pw));
    // A signal left at its default still ends the run, echo restored.
    let mut p = pty::open();
    let mut child = spawn_on(&prompted(pw), &p, || {});
    let tap = Tap::on(&mut child);
    type_seeds(&mut p, &tap, pw);
    assert!(p.wait_echo(false));
    kill(&child, libc::SIGTERM);
    let o = child.wait_with_output().expect("wait");
    assert_eq!(o.status.signal(), Some(libc::SIGTERM));
    assert!(p.echo(), "the echo is restored on SIGTERM");
}

#[cfg(target_os = "linux")]
#[test]
fn m13a_fold_r2_stop_continue_keeps_echo_off() {
    let pw = "hot-parent-pw-m13a";
    let mut p = pty::open();
    // Its own process group, as a shell's job: not orphaned (the test is
    // in another group of the session), so SIGTSTP stops it.
    let mut child = spawn_on(&prompted(pw), &p, || {
        // SAFETY: setpgid is async-signal-safe.
        unsafe {
            libc::setpgid(0, 0);
        }
    });
    let tap = Tap::on(&mut child);
    type_seeds(&mut p, &tap, pw);
    assert!(p.wait_echo(false), "the prompt turns the echo off");
    kill(&child, libc::SIGTSTP);
    assert!(wait_state(child.id(), 'T'), "SIGTSTP stops the run");
    assert!(p.echo(), "the echo is back while the run is stopped");
    // The shell's own settings while the job is stopped: echo on.
    p.set_echo_on();
    kill(&child, libc::SIGCONT);
    assert!(p.wait_echo(false), "the echo is off again after SIGCONT");
    type_answers(&mut p, &tap, pw);
    assert!(p.wait_echo(true), "the echo is back after the answer");
    p.type_line(DEV);
    let o = child.wait_with_output().expect("wait");
    ok(&o);
    assert!(!p.screen().contains(pw), "the passphrase was shown");
}

// ---- r2-n-2: the merge note prints with the bundle list -----------------------

#[test]
fn m13a_fold_r2_bundle_merge_note_with_list() {
    let note = "`--bundle-account A:84:0` is given twice: listed once";
    let twice = ["--bundle-account", "A:84:0", "--bundle-account", "A:84:0"];
    // Refused later: the note is not on stdout.
    let o = oh().with(&twice).with(&["--horizon", "5"]).run();
    code(&o, 2);
    has(&o, "`--horizon 5`");
    lacks(&o, "given twice");
    // Minted: the note sits just before the bundle list.
    let o = oh().with(&twice).run();
    ok(&o);
    let l = lines(&o);
    let at = l
        .iter()
        .position(|x| x == note)
        .unwrap_or_else(|| panic!("no merge note:\n{}", out(&o)));
    assert_eq!(
        l.get(at + 1).map(String::as_str),
        Some("bundle list: 1 entry")
    );
    assert_eq!(l.iter().filter(|x| *x == note).count(), 1);
}

// ---- r2-n-3: the questions after the template's own refusals ------------------

#[test]
fn m13a_fold_r2_questions_after_template_refusals() {
    // The row check's refusal of slot 0, before the spending cost's (E123;
    // the reviewer's r1 `thresh` template).
    let c = Cr::new("wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(144),sln:older(52560)))")
        .seeds_of(&[0, 1, 2])
        .with(&[
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--hot-cold-seed",
        ]);
    let o = c.run_in(DEV);
    code(&o, 2);
    has(&o, "All spend paths must require a signature");
    lacks(&o, "name of the device");
    // A guardrail (the minimum delta).
    let o = oh_hot("1000").run_in(DEV);
    code(&o, 8);
    has(&o, "16,384");
    lacks(&o, "name of the device");
    // With no template refusal the question is asked.
    let o = oh_hot("52560").run_in(DEV);
    ok(&o);
    // FIX stdio contract D1: run off a terminal, so the question is not
    // printed.
    lacks(&o, "name of the device");
}

// ---- spec section 18 item 2: the label of `--passphrase-stdin` at a terminal -----

/// `spawn_on` for an argument list (the twin `spawn_on` takes a `Cr`).
#[cfg(target_os = "linux")]
fn spawn_args(args: &[String], p: &pty::Pty) -> std::process::Child {
    use std::process::{Command, Stdio};
    Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(args)
        .stdin(Stdio::from(p.slave.try_clone().expect("slave")))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr")
}

/// Row `pp_rv_stdin_terminal_label`: `export CARD_FP --seeds - TIP
/// --passphrase-stdin 1` at a pseudo-terminal prints the label "seed 1's
/// passphrase (not shown):" once with the echo off, the passphrase is nowhere in
/// the captured output, exit 0.
#[cfg(target_os = "linux")]
#[test]
fn pp_rv_stdin_terminal_label() {
    let card = crate::pp_rv_items::card("CARD_FP");
    let args: Vec<String> = [
        "--network",
        "signet",
        "export",
        card.as_str(),
        "--seeds",
        "-",
        "--height",
        "300000",
        "--time",
        "1700000000",
        "--passphrase-stdin",
        "1",
    ]
    .iter()
    .map(|x| (*x).to_owned())
    .collect();
    let mut p = pty::open();
    let mut child = spawn_args(&args, &p);
    let tap = Tap::on(&mut child);
    assert!(
        tap.wait_for("then an empty line to end:", 1),
        "no seeds prompt"
    );
    p.type_line(&format!(
        "{}\n{}\n\n",
        crate::pp_rv_items::SEED_A,
        crate::pp_rv_items::SEED_Z
    ));
    let label = "seed 1's passphrase (not shown):";
    assert!(tap.wait_for(label, 1), "no label");
    assert!(p.wait_echo(false), "the label turns the echo off");
    p.type_line("TREZOR\n");
    assert!(p.wait_echo(true), "the echo is back after the line");
    let o = child.wait_with_output().expect("wait");
    ok(&o);
    let screen = p.screen();
    let captured = format!("{}{}", out(&o), String::from_utf8_lossy(&o.stderr));
    assert!(!screen.contains("TREZOR"), "typed passphrase echoed");
    assert!(!captured.contains("TREZOR"), "{captured}");
    // `Tap` took stderr while the run went on; the label is on it once.
    assert_eq!(
        tap.0
            .lock()
            .expect("lock")
            .windows(label.len())
            .filter(|w| *w == label.as_bytes())
            .count(),
        1
    );
}

#[cfg(target_os = "linux")]
pub(crate) fn terminal_answers(args: &[String], answers: &[(&str, &str)], code: i32) -> String {
    let mut p = pty::open();
    let mut child = spawn_args(args, &p);
    let tap = Tap::on(&mut child);
    for &(prompt, answer) in answers {
        assert!(tap.wait_for(prompt, 1), "missing prompt {prompt}");
        p.type_line(answer);
    }
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("unexpected further prompt");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(child.wait().unwrap().code(), Some(code));
    while std::sync::Arc::strong_count(&tap.0) > 1 {
        assert!(std::time::Instant::now() < end, "stderr did not close");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    String::from_utf8(tap.0.lock().unwrap().clone()).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn root_passphrase_terminal_eof_line() {
    let args = [
        "root",
        "--letters",
        "B",
        "--network",
        "signet",
        "--from",
        "coins",
    ]
    .map(str::to_owned);
    let coins = format!("{}\n\n", crate::root_fixtures::FC237.input);
    let text = terminal_answers(
        &args,
        &[
            ("coin flips", &coins),
            (
                "this root's passphrase (empty for none; not shown):",
                "\x04",
            ),
        ],
        2,
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("mr: root 1's passphrase was asked"))
    );
}

#[cfg(target_os = "linux")]
#[test]
fn device_label_at_a_terminal() {
    let (args, seeds) = crate::seeds_stdin::seeds_to_stdin(&oh_hot("52560").args(), "");
    let text = terminal_answers(
        &args,
        &[
            ("then an empty line to end:", &seeds),
            ("name of the device that will hold child", DEV),
        ],
        0,
    );
    assert!(text.contains("a free label such as \"Alice's phone\", never on the card"));
}
