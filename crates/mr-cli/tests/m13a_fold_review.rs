//! The M13a whole-diff review fold (`design/agent-reports/whole-diff-mr-M13a.md`):
//! the typed `@j` beside the stored `@i` mapped once (I-1), every refusal
//! before the report (I-2), no secret echoed by a post-parse refusal
//! (I-3), the passphrase read with the terminal's echo off (I-4), the
//! `00000000` fingerprint warning (m-1) and the set-end epoch's thousands
//! separator (n-1).
//!
//! Every seed is a public test seed (see `m13a_common`); the phrases and
//! keys fed to the refusals are public test data too.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;

/// The hot device's name, on stdin.
const DEV: &str = "Alice's phone\n";

/// The owner-heir template typed out of order (typed @1 is stored @0,
/// typed @0 is stored @1), with its epoch axis.
fn swapped() -> Cr {
    Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"])
}

/// The swapped template with typed @1 (stored @0) the hot seat, child of
/// seed B (errata E47: the hot seat's key is derived).
fn swapped_hot() -> Cr {
    swapped()
        .roles(&["alice=creator:B", "bob=heir:A"])
        .hot_seat(1)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@1",
            "--hot-child",
            "B:24",
            "--first-hot-child",
            "B",
        ])
}

/// The owner-heir template, typed in order.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// The `mr: ` line of stderr (the refusal).
#[track_caller]
fn refusal(o: &std::process::Output) -> String {
    err_lines(o)
        .into_iter()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_else(|| panic!("no refusal in:\n{}", all(o)))
}

/// The `warning: ` lines of stderr.
fn warnings(o: &std::process::Output) -> Vec<String> {
    err_lines(o)
        .into_iter()
        .filter(|l| l.starts_with("warning: "))
        .collect()
}

/// Whether the output carries `secret` or any 12 characters of it.
fn leaks(o: &std::process::Output, secret: &str) -> bool {
    let text = all(o).to_ascii_lowercase();
    let s = secret.to_ascii_lowercase();
    text.contains(&s)
        || (0..s.len().saturating_sub(12))
            .any(|i| s.get(i..i + 12).is_some_and(|p| text.contains(p)))
}

// ---- I-1: the typed `@j` on a non-identity numbering -------------------------

#[test]
fn m13a_fold_typed_missing_key() {
    let mut c = swapped();
    c.no_key = vec![1];
    let o = c.run();
    code(&o, 2);
    assert_eq!(
        refusal(&o),
        "mr: typed @1 (stored @0) has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/270028'/1'/0'; `mr` never generates a seed"
    );
    // Following the instruction mints.
    ok(&swapped().run());
}

#[test]
fn m13a_fold_typed_wrong_path() {
    let mut c = swapped();
    c.key_path.insert(0, "m/84'/1'/0'".into());
    let o = c.run();
    code(&o, 2);
    assert_eq!(
        refusal(&o),
        format!(
            "mr: typed @0 (stored @1): record 1 is at m/84'/1'/0', not at this seat's path m/270028'/1'/1'; the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {}",
            POINTER
        )
    );
}

#[test]
fn m13a_fold_typed_word1() {
    // `zoo` is in block 15, letter P; typed @0's `--seat-map` letter is A.
    let o = swapped().with(&["--word1", "@0=zoo"]).run();
    code(&o, 2);
    assert_eq!(
        refusal(&o),
        // Spec §4's tie refusal (spec fold "Seat advice simplified"): the
        // seat in both numberings, both letters and the seat-key pointer;
        // neither cause is named.
        format!(
            "mr: seat 1 (typed @0): `--word1 @0` gives letter P, but `--seat-map` gives letter A; {}",
            POINTER
        )
    );
}

#[test]
fn m13a_fold_typed_accept_typed_letter() {
    // Without fingerprints or seeds, each typed letter is refused; the
    // instruction names the value the user types, and typing it works.
    let c = swapped().with(&["--no-fingerprints"]);
    let o = c.run();
    code(&o, 8);
    let r = refusal(&o);
    // Both seats, in one refusal (errata E51 "fix-list Minors and Nits").
    assert_eq!(
        r,
        "mr: seats @0 (typed @1, letter B) and @1 (typed @0, letter A): letters typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds or `--word1`, or pass `--accept-typed-letter @1 --accept-typed-letter @0`",
    );
    let o = c.clone().with(&["--accept-typed-letter", "@1"]).run();
    code(&o, 8);
    let r = refusal(&o);
    assert!(
        r.starts_with("mr: seat 1 (typed @0): letter A typed"),
        "{r}"
    );
    assert!(r.ends_with("or pass `--accept-typed-letter @0`"), "{r}");
    let o = c
        .with(&["--accept-typed-letter", "@1", "--accept-typed-letter", "@0"])
        .run();
    ok(&o);
}

#[test]
fn m13a_fold_typed_hot_key() {
    // A `--keys @1=` for the hot seat that is not the child's key.
    let mut c = swapped_hot();
    c.no_key.clear();
    let o = c.run_in(DEV);
    code(&o, 2);
    let r = refusal(&o);
    assert!(
        r.starts_with(
            "mr: typed @1 (stored @0), the hot seat: record 2 is not the key of hot child 24/"
        ),
        "{r}"
    );
    assert!(
        r.ends_with(
            " of seed B at this seat's path: the hot seat's key is the child's, which `create` derives; drop its `--keys`"
        ),
        "{r}"
    );
}

#[test]
fn m13a_fold_typed_policy_warning() {
    // A guardrail warning (a marked row's reorder) names each seat once,
    // typed beside stored, never mapped twice.
    let f = scratch("m13a-fold-reorder-rows", "add-wait:7000 keep\n");
    let c = Cr::new("wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--lockup-slot",
            "--lockup-no-window",
            "--own-wallet",
            "1",
        ])
        .table(&["--slots", &f]);
    let o = c.run();
    ok(&o);
    let ws = warnings(&o);
    assert!(
        ws.iter().any(|w| w.contains(
            "the @1 (typed @0) path opens before the @0 (typed @1) path, which opens first at slot 0"
        )),
        "{}",
        ws.join("\n")
    );
    for w in &ws {
        assert!(!w.contains("(typed @0 (typed"), "{w}");
        assert!(!w.contains("(typed @1 (typed"), "{w}");
    }
}

#[test]
fn m13a_fold_typed_letter_reuse_warning() {
    // Another set on these paths whose seat @0 has letter B from another
    // seed: the warning names this card's seat typed beside stored, and
    // the other set's seat in that set's own numbering.
    let mut other = swapped();
    other.owners = vec![SeedSpec::tag(0, "m13a-fold"), SeedSpec::tag(1, "m13a-fold")];
    other.letter_over.insert(0, 'A');
    other.letter_over.insert(1, 'B');
    let o = other.run();
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let mut c = swapped();
    c.sibling = vec!["--sibling".into(), card_strings(&o).join(" ")];
    let o = c.run();
    ok(&o);
    let want = format!(
        "warning: the seed of seat @0 (typed @1) has letter B, as set {id}'s seat @0, which is another seed: "
    );
    assert!(
        warnings(&o).iter().any(|w| w.starts_with(&want)),
        "{}",
        err(&o)
    );
    // The creator's kit note carries the same text once mapped.
    let note = want.trim_start_matches("warning: ");
    assert!(
        lines(&o).iter().any(|l| l.trim_start().starts_with(note)),
        "{}",
        out(&o)
    );
}

#[test]
fn m13a_fold_typed_other_card_seat_unmapped() {
    // Another card's seat keeps that card's numbering: the collision names
    // this card's seat with its typed number, the sibling's as it is.
    let o = swapped().run();
    ok(&o);
    let card = card_strings(&o).join(" ");
    let mut c = swapped();
    c.sibling = vec!["--sibling".into(), card];
    let o = c.run();
    code(&o, 2);
    let r = refusal(&o);
    assert!(
        r.starts_with("mr: this card's seat @0 (typed @1) collides with "),
        "{r}"
    );
    let (_, theirs) = r.split_once("collides with ").expect("the other card");
    // The other colliding seats of this card follow, mapped (errata E51
    // "fix-list Minors and Nits").
    let (theirs, more) = theirs
        .split_once("; this card's seat ")
        .expect("the other seat");
    // One seat, singular (review r1-N-1).
    assert!(
        more.starts_with("@1 (typed @0) collides with it too"),
        "{r}"
    );
    assert!(theirs.contains("'s seat @0 (the same "), "{r}");
    assert!(!theirs.contains("(typed"), "{r}");
    assert!(theirs.contains("): one key on two cards"), "{r}");
}

// ---- I-2: every refusal before the report ------------------------------------

#[test]
fn m13a_fold_cost_refusal_before_report() {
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
    let r = refusal(&o);
    // The row check of slot 0 comes before the spending cost (E-HMA-2).
    assert!(
        r.contains("All spend paths must require a signature"),
        "{r}"
    );
    let so = out(&o);
    for x in [
        "card:",
        "mr1",
        "md1",
        "set id",
        "kit ",
        "mk encode",
        "cheap hot wallet",
        "hot child: child",
        "bundle list",
        "closing checklist",
    ] {
        assert!(!so.contains(x), "stdout carries {x:?}:\n{so}");
    }
    let parent = SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed");
    for i in 0..32 {
        let child = parent.bip85_child(ChildLength::Words24, i).expect("child");
        assert!(
            !err(&o).contains(child.words_text().as_str()),
            "stderr carries child {i}'s words"
        );
    }
}

// ---- I-3: no secret echoed by a post-parse refusal ---------------------------

/// A public test seed's words, and a public test tprv.
fn secrets() -> [String; 2] {
    [
        SeedSpec::tag(9, "m13a-fold")
            .words()
            .expect("words")
            .to_string(),
        "tprv8ZgxMBicQKsPd9TeAdPADNnSyH9SSUUbTVeFszDE23Ki6TBB5nCefAdHkK8Fm3qMQR6sHwA56zqRmKmxnHk37JkiFzvncDqoKmPWubu7hDF".to_owned(),
    ]
}

/// Runs `c` with `flag <secret>` for each secret: refused, and neither
/// the secret nor any 12 characters of it on either stream.
#[track_caller]
fn no_echo(c: &Cr, flag: &str, form: impl Fn(&str) -> String) {
    for s in secrets() {
        let v = form(&s);
        let o = c.clone().with(&[flag, &v]).run_in(DEV);
        assert_eq!(o.status.code(), Some(2), "{flag}: {}", all(&o));
        assert!(!leaks(&o, &s), "{flag} echoed its value: {}", all(&o));
        // Named by its flag (review M13a r5, errata E47's allowlist).
        has(&o, &format!("`{flag}"));
    }
}

#[test]
fn m13a_fold_no_echo_bundle_account() {
    no_echo(&oh(), "--bundle-account", str::to_owned);
    no_echo(&oh(), "--bundle-account", |s| format!("{s}:84:0"));
}

#[test]
fn m13a_fold_no_echo_role() {
    no_echo(&oh(), "--role", str::to_owned);
    no_echo(&oh(), "--role", |s| format!("carol=cosigner:{s}"));
}

#[test]
fn m13a_fold_no_echo_hot_child() {
    no_echo(&oh(), "--hot-child", str::to_owned);
    no_echo(&oh(), "--hot-child", |s| format!("{s}:24"));
}

#[test]
fn m13a_fold_no_echo_retire_child() {
    no_echo(&oh(), "--retire-child", str::to_owned);
}

#[test]
fn m13a_fold_no_echo_round() {
    no_echo(&oh(), "--round", str::to_owned);
    no_echo(&oh(), "--round", |s| format!("@0={s}"));
    no_echo(&oh(), "--round", |s| format!("@{s}=1"));
}

#[test]
fn m13a_fold_no_echo_compromised() {
    no_echo(&oh(), "--compromised", str::to_owned);
}

#[test]
fn m13a_fold_no_echo_first_hot_child() {
    no_echo(&oh(), "--first-hot-child", str::to_owned);
}

#[test]
fn m13a_fold_no_echo_accept_typed_letter() {
    no_echo(&oh(), "--accept-typed-letter", str::to_owned);
    // `--hot`'s placeholder, read the same way.
    let c = oh().with(&["--hot-child", "A:24"]);
    no_echo(&c, "--hot", str::to_owned);
}

// ---- I-4: the passphrase read with echo off ----------------------------------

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

/// The child's standard error, collected as it is written, so a test types
/// each answer only once its question is printed (the echo is turned off,
/// the typed-ahead input flushed, before the question is printed).
#[cfg(target_os = "linux")]
struct Tap(
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    std::thread::JoinHandle<()>,
);

#[cfg(target_os = "linux")]
impl Tap {
    fn on(child: &mut std::process::Child) -> Tap {
        use std::io::Read;
        let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut err = child.stderr.take().expect("stderr");
        let sink = std::sync::Arc::clone(&buf);
        let join = std::thread::spawn(move || {
            let mut b = [0u8; 512];
            while let Ok(n) = err.read(&mut b) {
                if n == 0 {
                    break;
                }
                sink.lock().expect("lock").extend_from_slice(&b[..n]);
            }
        });
        Tap(buf, join)
    }

    /// Everything the child wrote, once it has ended.
    fn finish(self) -> Vec<u8> {
        self.1.join().expect("join");
        let b = self.0.lock().expect("lock").clone();
        b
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

/// Types the three answers of `--passphrase 1=-` for a no-seat hot parent
/// (twice, then once more), each when its question is printed.
#[cfg(target_os = "linux")]
fn type_answers(p: &mut pty::Pty, tap: &Tap, pw: &str, third: &str) {
    for (q, answer) in [
        ("seed 1's passphrase (not shown):", pw),
        ("seed 1's passphrase, typed a second time:", pw),
        (
            "fills no seat, so nothing on the card checks its passphrase: type it again:",
            third,
        ),
    ] {
        assert!(tap.wait_for(q, 1), "no question {q:?}");
        p.type_line(&format!("{answer}\n"));
    }
}

/// Runs `c` with a terminal as stdin: the passphrase typed while the echo
/// is off, then the device name with the echo on again. Returns the
/// output, what the terminal showed and whether the echo was on at the end.
#[cfg(target_os = "linux")]
fn on_terminal(c: &Cr, pw: &str, third: &str) -> (std::process::Output, String, bool) {
    use std::process::{Command, Stdio};
    let mut p = pty::open();
    // Checked before `mr` starts: once it runs it may turn the echo off
    // before this thread looks (a race seen under CI load).
    assert!(p.echo(), "a terminal echoes by default");
    let mut child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(crate::seeds_stdin::seeds_to_stdin(&c.args(), "").0)
        .stdin(Stdio::from(p.slave.try_clone().expect("slave")))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr");
    let tap = Tap::on(&mut child);
    // The seeds first, at their prompt (errata E92; echoed, like the draws).
    let (_, seeds) = crate::seeds_stdin::seeds_to_stdin(&c.args(), "");
    assert!(
        tap.wait_for("then an empty line to end:", 1),
        "no seeds prompt"
    );
    p.type_line(&seeds);
    assert!(
        p.wait_echo(false),
        "the passphrase question turns the echo off"
    );
    type_answers(&mut p, &tap, pw, third);
    // After the answer the echo is back (on success, before the name; on
    // a refusal, before the exit).
    let back = p.wait_echo(true);
    if back {
        p.type_line(DEV);
    }
    let mut o = child.wait_with_output().expect("wait for mr");
    o.stderr = tap.finish();
    let screen = p.screen();
    (o, screen, p.echo())
}

#[cfg(target_os = "linux")]
#[test]
fn m13a_fold_passphrase_prompt_echo_off() {
    let pw = "hot-parent-pw-m13a";
    let c = || {
        oh().roles(&["alice=creator:A", "bob=heir:B"])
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
            .with(&["--passphrase", "1=-"])
    };
    let (o, screen, echo) = on_terminal(&c(), pw, pw);
    ok(&o);
    assert!(!screen.contains(pw), "the terminal showed the passphrase");
    assert!(
        screen.contains("Alice's phone"),
        "the device name is echoed as usual: {screen:?}"
    );
    assert!(echo, "the echo is restored");
    assert!(!all(&o).contains(pw));
    // A wrong passphrase: refused, the echo restored all the same.
    let (o, screen, echo) = on_terminal(&c(), "pw-m13a", "wrong-pw-m13a");
    code(&o, 1);
    has(&o, "typed a second time, differs from the one given");
    assert!(!screen.contains("wrong-pw-m13a"), "{screen:?}");
    assert!(echo, "the echo is restored after a refusal");
}

// ---- m-1: the `00000000` fingerprint -----------------------------------------

#[test]
fn m13a_fold_zero_fingerprint_warned() {
    let mut c = oh();
    let path = c.path(0);
    let rec = c.record(0);
    let xpub = rec.rsplit(']').next().expect("xpub").to_owned();
    c.record_over.insert(
        0,
        format!("[00000000/{}]{xpub}", path.trim_start_matches("m/")),
    );
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = c.run();
    ok(&o);
    let want = "seat @0's key record gives master fingerprint 00000000, the usual mark of an unknown fingerprint: the card will carry it, so `mr verify --seeds` and `mr export --seeds` cannot match the seat's seed by it; give the seed, or a record with the seed's real fingerprint";
    assert!(
        warnings(&o)
            .iter()
            .any(|w| w == &format!("warning: {want}")),
        "{}",
        err(&o)
    );
    // A real fingerprint gives no such warning.
    let o = oh().run();
    ok(&o);
    lacks(&o, "fingerprint 00000000, the usual mark");
}

// ---- n-1: the set-end epoch's thousands separator ----------------------------

#[test]
fn m13a_fold_set_end_epoch_separator() {
    let o = oh().run();
    ok(&o);
    let e = err(&o);
    assert!(
        e.contains(
            "warning: slot 0 ends at epoch 9,488 (height 499,949,280, estimated after the year 9999)"
        ),
        "{e}"
    );
}
