//! Kits plan A, row T-15: `kit-seed`'s exit codes, on the built binary (signet, published test
//! seeds, the fake picotool).
use crate::common::{self, Lock, Opts, Pty, RuntimeDir};
use mr_codec::Network;
use mr_codec::corpus_m10a::test_entropy;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::kit_files as kf;
use std::path::{Path, PathBuf};

/// The spec's example request (3.1).
const REQUEST: &str = "\
refugium-kit-request 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seeds 2
seed E fay
key @1 c54303d1 m/270028'/1'/1' tpubDDMjX4f7Neaw4J4wGiuPrpQVXKnYFYcLtMbomxRZt2fkLueHMgrN66jDpJbzbJYkEk2U8uMe3RcLQr7FDr24rWdnuHB6nVE4mUvk114ehiC
seed F bob
key @2 0d9dbf98 m/270028'/1'/2' tpubDCytpUXawMApMn6CTyFkqrfhgR24YfgzRrChqX4LDAq99PpEEand4c7PMgtWMQVJHLgA48bjBd7qzqAH37SYCKaJXCgXzrChCdmwM7CwZkE
end
";

/// A runtime folder, a folder for the files, and the paths of one run.
struct T {
    rt: RuntimeDir,
    files: RuntimeDir,
}
impl T {
    fn new() -> T {
        let t = T {
            rt: RuntimeDir::new(),
            files: RuntimeDir::new(),
        };
        std::fs::write(t.request(), REQUEST).expect("write");
        t
    }
    fn request(&self) -> PathBuf {
        self.files.0.join("request.txt")
    }
    fn check(&self) -> PathBuf {
        self.files.0.join("check.txt")
    }
    fn state(&self) -> String {
        self.files.0.join("state").display().to_string()
    }
    fn opts(&self, wrapped: bool) -> Opts<'_> {
        let mut o = if wrapped {
            Opts::wrapped(&self.rt.0)
        } else {
            Opts {
                runtime: Some(&self.rt.0),
                ..Opts::bare()
            }
        };
        o.env.push(("XDG_STATE_HOME", self.state()));
        o
    }
    fn args<'a>(&self, request: &'a Path, check: &'a Path) -> [&'a str; 5] {
        [
            "kit-seed",
            "--request",
            request.to_str().expect("utf-8"),
            "--check",
            check.to_str().expect("utf-8"),
        ]
    }
    /// Runs with `stdin` a pipe.
    fn run(&self, request: &Path, check: &Path) -> common::Run {
        common::run(
            &common::sitting_bin(),
            &self.args(request, check),
            "",
            &self.opts(false),
        )
    }
    fn pty(&self, wrapped: bool, opts: &[(&'static str, String)]) -> Pty {
        let (r, c) = (self.request(), self.check());
        let mut o = self.opts(wrapped);
        o.env.extend(opts.iter().cloned());
        Pty::start(&common::sitting_bin(), &self.args(&r, &c), &o)
    }
}

/// Waits for `text` on the screen, wrapped lines joined.
fn shows(p: &mut Pty, text: &str) {
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join("");
    let want = flat(text);
    p.wait_screen(text, |rows| flat(&rows.join(" ")).contains(&want));
}

/// Starts a run on a pty of this test's own and, once `needle` is shown, closes the pty's
/// master (a closed terminal window: the end of input; the run has no controlling terminal,
/// so no SIGHUP comes). The exit code.
fn hang_up_at(t: &T, needle: &str) -> i32 {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let ws = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let (mut m, mut s) = (0, 0);
    // SAFETY: valid out-pointers; null name and termios; a winsize.
    let r = unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &ws) };
    assert_eq!(r, 0, "openpty");
    // SAFETY: fresh descriptors from openpty, owned here.
    let (mut master, slave) =
        unsafe { (std::fs::File::from_raw_fd(m), std::fs::File::from_raw_fd(s)) };
    // SAFETY: the child must not inherit the master.
    unsafe { libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC) };
    let (req, chk) = (t.request(), t.check());
    let mut cmd = common::command(&common::sitting_bin(), &t.args(&req, &chk), &t.opts(true));
    cmd.stdin(slave.try_clone().expect("dup"))
        .stdout(slave.try_clone().expect("dup"))
        .stderr(slave);
    let mut child = cmd.spawn().expect("spawn");
    drop(cmd);
    let mut seen = Vec::new();
    let mut buf = [0u8; 4096];
    while !String::from_utf8_lossy(&seen).contains(needle) {
        let n = master.read(&mut buf).expect("the run's output");
        assert!(n > 0, "{}", String::from_utf8_lossy(&seen));
        seen.extend_from_slice(&buf[..n]);
    }
    drop(master);
    child.wait().expect("wait").code().unwrap_or(-1)
}

/// [`shows`] for a run outside the namespace, whose host checks may warn (this computer's
/// network) and ask for Enter first.
fn past_host_warnings(p: &mut Pty, text: &str) {
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join("");
    let (want, go_on) = (flat(text), flat("press Enter to go on"));
    for _ in 0..20 {
        let asks = std::cell::Cell::new(false);
        p.wait_screen(text, |rows| {
            let all = flat(&rows.join(" "));
            asks.set(all.contains(&go_on));
            asks.get() || all.contains(&want)
        });
        if !asks.get() {
            return;
        }
        p.send("\r");
        p.settle();
    }
    panic!("more than 20 host warnings");
}

/// The text is refused: `code`, on stderr with `mr-sitting: `, and no prompt.
fn refused(r: &common::Run, code: i32, has: &str) {
    assert_eq!(r.code, code, "{r:?}");
    let line = r
        .err_lines()
        .into_iter()
        .find(|l| l.contains(has))
        .unwrap_or_else(|| panic!("no {has:?} in {r:?}"));
    assert!(line.starts_with("mr-sitting: "), "{line}");
    assert!(
        !r.err.contains("Whose kit?") && !r.out.contains("Whose kit?"),
        "{r:?}"
    );
}

#[test]
fn ms_kit_seed_exit_codes() {
    let t = T::new();
    let (req, chk) = (t.request(), t.check());
    // Usage.
    let r = common::run(&common::sitting_bin(), &["kit-seed"], "", &t.opts(false));
    assert_eq!(r.code, 64, "{r:?}");
    // The request: version, lines, unreadable.
    let v2 = t.files.0.join("v2.txt");
    std::fs::write(&v2, "refugium-kit-request 2\n").unwrap();
    refused(&t.run(&v2, &chk), 2, "was written for a different version");
    let bad = t.files.0.join("bad.txt");
    std::fs::write(&bad, REQUEST.replace("end\n", "end x\n")).unwrap();
    refused(
        &t.run(&bad, &chk),
        2,
        "line 11 is not a kit request this program reads: expected end",
    );
    refused(&t.run(&t.files.0.join("none"), &chk), 32, "cannot be read");
    // The check file's path.
    refused(&t.run(&req, &v2), 8, "it already exists; name a new file");
    refused(
        &t.run(&req, &t.files.0.join("no/check.txt")),
        32,
        "its folder does not exist",
    );
    // Not a terminal: stdin a pipe; then stdin a terminal, stderr a pipe.
    refused(&t.run(&req, &chk), 8, "it runs only in a terminal");
    let line = common::first_err_line_with_tty_stdin(&t.args(&req, &chk), &t.opts(false));
    assert!(
        line.starts_with("mr-sitting: kit-seed shows and reads a seed"),
        "{line}"
    );
    // The lock held: ST-START-02.
    {
        let _l = Lock::take(&t.rt.0.join("refugium-sitting.lock"));
        refused(
            &t.run(&req, &chk),
            32,
            "another mr-sitting session is running",
        );
    }
    // A stale folder is wiped, and said, before the request is refused.
    std::fs::create_dir(t.rt.0.join("refugium-sitting")).unwrap();
    std::fs::write(t.rt.0.join("refugium-sitting/plates"), "old").unwrap();
    let r = t.run(&bad, &chk);
    assert!(!t.rt.0.join("refugium-sitting").exists(), "{r:?}");
    let lines = r.err_lines();
    let stale = lines.iter().position(|l| l.starts_with("a session that did not finish left its plates file: it is now wiped (overwritten, then deleted). That session cannot be resumed: run a sitting's plan again with new draws, or start a kit sitting (kit-seed) again"));
    let k41 = lines
        .iter()
        .position(|l| l.contains("is not a kit request"));
    assert!(stale.is_some() && stale < k41, "{r:?}");
    // While one waits at KS-01, a second gets ST-START-02; the first still reads.
    let mut p = t.pty(true, &[]);
    shows(&mut p, "Whose kit?");
    refused(
        &t.run(&req, &chk),
        32,
        "another mr-sitting session is running",
    );
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{:?}", p.term().used());
    // SIGTERM there.
    let mut p = t.pty(true, &[]);
    shows(&mut p, "Whose kit?");
    // SAFETY: the run's own process id.
    unsafe { libc::kill(p.pid() as i32, libc::SIGTERM) };
    p.finish();
    assert_eq!(p.signal(), Some(libc::SIGTERM), "{:?}", p.term().used());
    // The end of input there.
    assert_eq!(hang_up_at(&t, "Whose"), 2);
    // A full run: 0.
    let e = test_entropy(5, "m13a", 32);
    let ms1 = mr_codec::root::entropy_plate_string(&e).unwrap();
    let have = |p: &mut Pty| {
        shows(p, "Whose kit?");
        p.send("bob\r");
        shows(p, "How do you want the second copy");
        p.send("have\r");
        shows(p, "out of your backup box");
        p.send(&format!("{}\r\r", ms1));
        shows(p, "Type away when it is done");
        p.send("away\r");
        shows(p, "Type your second copy");
        p.send(&format!("{}\r\r", ms1));
        shows(p, "Type the check code from your paper");
    };
    let mut p = t.pty(true, &[]);
    have(&mut p);
    let code = kf::check_code(&std::fs::read(&chk).unwrap());
    p.send(&format!("{code}\r"));
    assert_eq!(p.finish(), 0, "{:?}", p.term().used());
    // A RAM file that cannot be wiped: the plates file loses its write permission during `load`
    // (run without the namespace, whose root would write it anyway).
    std::fs::remove_file(&chk).unwrap();
    let dir = t.files.0.join("bin");
    std::fs::create_dir(&dir).unwrap();
    let fake = common::fake_picotool_dir().join("picotool");
    std::fs::write(
        dir.join("picotool"),
        format!(
            "#!/bin/sh\nif [ \"$1\" = load ]; then chmod 400 \"$3\"; fi\nexec {} \"$@\"\n",
            fake.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir.join("picotool"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
    let mut p = t.pty(false, &[("PATH", path)]);
    past_host_warnings(&mut p, "Whose kit?");
    p.send("bob\r");
    shows(&mut p, "How do you want the second copy");
    p.send("steel\r");
    shows(&mut p, "out of your backup box");
    p.send(&format!("{}\r\r", ms1));
    shows(&mut p, "Type away when it is done");
    p.send("away\r");
    shows(&mut p, "Then type them back");
    let six = {
        let flat = p
            .term()
            .used()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let a = flat
            .split("this run ends: ")
            .nth(1)
            .expect("six words")
            .to_owned();
        // The pane's border wraps into the text: only the words are kept.
        let words: Vec<&str> = a
            .split(". Then type")
            .next()
            .unwrap()
            .split_whitespace()
            .filter(|w| w.chars().all(|c| c.is_ascii_lowercase()))
            .collect();
        assert_eq!(words.len(), 6, "{words:?}");
        words.join(" ")
    };
    p.send(&format!("{six}\r"));
    shows(&mut p, "Press Enter when it is connected");
    p.send("\r");
    shows(&mut p, "then an empty line");
    p.send("stop\r");
    assert_eq!(p.finish(), 32, "{:?}", p.term().used());
    // The help texts.
    let help = |args: &[&str]| {
        let r = common::run(&common::sitting_bin(), args, "", &t.opts(false));
        assert_eq!(r.code, 0, "{r:?}");
        common::unbroken(&r.out)
    };
    let all = help(&["--help"]);
    let at = |s: &str| all.find(s).unwrap_or_else(|| panic!("{s:?} in {all}"));
    assert!(at("erase-sealed") < at("kit-seed"));
    assert!(all.contains("Make a second seed plate of one person's seed for a kit, check it, and write a check file"), "{all}");
    let own = help(&["kit-seed", "--help"]);
    for s in [
        "--request <FILE>",
        "The kit request file Refugium Wallet saved",
        "--check <NEW_FILE>",
        "The check file to write; it must not exist",
        "--best-effort-memory",
        "Go on even if mr-sitting's memory cannot be locked in RAM",
    ] {
        assert!(own.contains(s), "{s:?} in {own}");
    }
}

/// The seed form covers the screen, so KS-09 and KS-13 wait for Enter before KS-06 comes again.
#[test]
fn ms_kit_seed_wrong_plate_is_seen() {
    let t = T::new();
    let ms1 = |n| mr_codec::root::entropy_plate_string(&test_entropy(n, "m13a", 32)).unwrap();
    let mut p = t.pty(true, &[]);
    shows(&mut p, "Whose kit?");
    p.send("bob\r");
    shows(&mut p, "How do you want the second copy");
    p.send("have\r");
    shows(&mut p, "out of your backup box");
    p.send(&format!("{}\r\r", ms1(4)));
    shows(
        &mut p,
        "This is SEED E, fay, not SEED F, bob. Put it back and take out SEED F.",
    );
    p.send("\r");
    shows(&mut p, "Seed words or ms1");
    p.send(&format!("{}\r\r", ms1(2)));
    shows(&mut p, "Do not throw the plate away.");
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{:?}", p.term().used());
}

/// Errata E196 on a terminal, the built binary: the note stands on the screen beside the next
/// text; `--passphrase-exact` keeps the spaces; only spaces end the run, exit 8. Both verbs'
/// help names the flag.
#[test]
fn ms_kit_seed_passphrase_edge_terminal() {
    let t = T::new();
    // Bob's seed now takes a passphrase.
    let e = test_entropy(5, "m13a", 32);
    let seed = Seed::from_entropy(SeedLanguage::English, &e, "open sesame").expect("a seed");
    let at = "m/270028'/1'/2'";
    let key = format!(
        "key @2 {} {at} {}",
        seed.master_fingerprint(),
        seed.xpub_at(&at.parse().expect("a path"), Network::Signet)
            .expect("an xpub")
    );
    let line = REQUEST
        .lines()
        .find(|l| l.starts_with("key @2 "))
        .expect("bob's key line");
    std::fs::write(t.request(), REQUEST.replace(line, &key)).expect("write");
    let ms1 = mr_codec::root::entropy_plate_string(&e).expect("ms1");
    let to_the_question = |p: &mut Pty| {
        shows(p, "Whose kit?");
        p.send("bob\r");
        shows(p, "How do you want the second copy");
        p.send("have\r");
        shows(p, "out of your backup box");
        p.send(&format!("{ms1}\r\r"));
        shows(p, "Type the passphrase bob uses with this seed");
    };
    let mut p = t.pty(true, &[]);
    to_the_question(&mut p);
    p.send(" open sesame \r");
    shows(&mut p, "Type away when it is done");
    shows(
        &mut p,
        "mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed.",
    );
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{:?}", p.term().used());
    let (req, chk) = (t.request(), t.check());
    let mut args = t.args(&req, &chk).to_vec();
    args.push("--passphrase-exact");
    let mut p = Pty::start(&common::sitting_bin(), &args, &t.opts(true));
    to_the_question(&mut p);
    p.send(" open sesame \r");
    shows(&mut p, "That passphrase does not match.");
    p.send("\r");
    shows(&mut p, "Do not throw the plate away.");
    p.send("stop\r");
    assert_eq!(p.finish(), 130, "{:?}", p.term().used());
    let mut p = t.pty(true, &[]);
    to_the_question(&mut p);
    p.send("   \r");
    assert_eq!(p.finish(), 8, "{:?}", p.term().used());
    shows(
        &mut p,
        "mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.",
    );
    for verb in ["kit-seed", "verify"] {
        let r = common::run(
            &common::sitting_bin(),
            &[verb, "--help"],
            "",
            &t.opts(false),
        );
        let help = common::unbroken(&r.out);
        for s in [
            "--passphrase-exact",
            "Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)",
        ] {
            assert!(help.contains(s), "{s:?} in {help}");
        }
    }
}
