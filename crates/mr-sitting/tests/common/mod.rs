//! The harness every binary row uses (plan S4, spec §13.3): the
//! `unshare -rnm` wrapper (a sysfs of its own, so only `lo` is a network), a
//! fresh `XDG_RUNTIME_DIR` under `/dev/shm`, `TMUX` and `STY` removed from
//! every child's environment, stdin and stderr captured.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub mod drive;
pub mod finalize;

/// The `mr-sitting` binary cargo built for this test run.
pub fn sitting_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_mr-sitting"))
}

/// The workspace's `mr`, built once per test process: `cargo build --locked
/// -p mr-cli --bin mr --message-format=json` with the test's
/// `CARGO_TARGET_DIR`, the `executable` of the `mr` artifact; the build's
/// stderr is the panic message if it fails.
pub fn mr_bin() -> &'static Path {
    static MR: OnceLock<PathBuf> = OnceLock::new();
    MR.get_or_init(|| {
        let out = Command::new(env!("CARGO"))
            .args([
                "build",
                "--locked",
                "-p",
                "mr-cli",
                "--bin",
                "mr",
                "--message-format=json",
            ])
            .output()
            .expect("run cargo");
        assert!(
            out.status.success(),
            "building mr failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if !(line.contains("\"compiler-artifact\"") && line.contains("\"name\":\"mr\"")) {
                continue;
            }
            if let Some(at) = line.find("\"executable\":\"") {
                let rest = &line[at + "\"executable\":\"".len()..];
                if let Some(end) = rest.find('"') {
                    return PathBuf::from(&rest[..end]);
                }
            }
        }
        panic!("cargo's JSON named no `mr` executable");
    })
}

// A PID is not unique across containers sharing the same parent directory.
// Reserve a fresh path atomically. RuntimeDir and Seam own cleanup.
fn fresh_workspace(parent: &Path, prefix: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    tempfile::Builder::new()
        .prefix(prefix)
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(parent)
        .expect("reserve private test workspace")
        .keep()
}

#[test]
fn harness_unique_workspace() {
    use std::os::unix::fs::PermissionsExt;
    let parent = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    for prefix in ["seam-", "mr-sitting-test-"] {
        let stale = parent
            .path()
            .join(format!("{prefix}{}-0", std::process::id()));
        std::fs::create_dir(&stale).unwrap();
        let a = fresh_workspace(parent.path(), prefix);
        let b = fresh_workspace(parent.path(), prefix);
        assert_ne!(a, stale);
        assert_ne!(a, b);
        assert_eq!(a.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        assert!(stale.is_dir());
    }
}

/// A fresh `XDG_RUNTIME_DIR` under `/dev/shm` (tmpfs), removed on drop.
pub struct RuntimeDir(pub PathBuf);

impl RuntimeDir {
    /// A new, empty, mode-0700 folder.
    pub fn new() -> RuntimeDir {
        let p = fresh_workspace(Path::new("/dev/shm"), "mr-sitting-test-");
        RuntimeDir(p)
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        fn clean(p: &Path) {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    let q = e.path();
                    if q.is_dir() {
                        clean(&q);
                    } else {
                        let _ = std::fs::remove_file(&q);
                    }
                }
            }
            let _ = std::fs::remove_dir(p);
        }
        clean(&self.0);
        clean(&default_fake_dir(Some(&self.0)));
    }
}

/// The folder of the fake picotool script (spec S3 K12a).
pub fn fake_picotool_dir() -> PathBuf {
    fixture("fake-picotool")
}

/// The `FAKE_PICOTOOL_DIR` a run gets when its `Opts::env` names none: the
/// runtime folder's name with `-fake` after it (removed with the runtime
/// folder), or one folder of this test process when there is no runtime folder.
pub fn default_fake_dir(runtime: Option<&Path>) -> PathBuf {
    match runtime {
        Some(p) => {
            let mut s = p.as_os_str().to_owned();
            s.push("-fake");
            PathBuf::from(s)
        }
        None => PathBuf::from(format!(
            "/dev/shm/mr-sitting-fake-{}-none",
            std::process::id()
        )),
    }
}

/// The calls the fake picotool logged in `dir`, one string per call.
pub fn fake_log(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("log"))
        .map(|t| t.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The fake picotool's region file for `addr` (`10E00000` or `10D00000`).
pub fn fake_region(dir: &Path, addr: &str) -> Vec<u8> {
    std::fs::read(dir.join(format!("{addr}.bin"))).unwrap_or_default()
}

/// A folder of the test's holding the fake's regions and log, removed on drop.
pub struct FakeDir(pub PathBuf);

impl FakeDir {
    /// A new, empty folder under `/dev/shm`.
    pub fn new() -> FakeDir {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let p = PathBuf::from(format!(
            "/dev/shm/mr-sitting-fake-{}-d{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).expect("make the fake folder");
        FakeDir(p)
    }
}

impl Drop for FakeDir {
    fn drop(&mut self) {
        if let Ok(rd) = std::fs::read_dir(&self.0) {
            for e in rd.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// What a run printed and returned.
#[derive(Debug)]
pub struct Run {
    /// The exit code (-1 if killed by a signal).
    pub code: i32,
    /// The signal that ended the run, if one did (errata E105, R10).
    pub signal: Option<i32>,
    /// Stdout.
    pub out: String,
    /// Stderr.
    pub err: String,
}

impl Run {
    /// Stderr less ST-HARD-01 lines (`warning: could not … For real funds, use the mr-sitting-stick on an offline computer.`).
    pub fn err_lines(&self) -> Vec<String> {
        self.err
            .lines()
            .filter(|l| !is_hard_01(l))
            .map(str::to_owned)
            .collect()
    }

    /// Stderr with ST-HARD-01 lines removed, lines joined by LF (and the
    /// final line's LF kept as it was).
    pub fn err_text(&self) -> String {
        let mut out = String::new();
        for l in self.err.split_inclusive('\n') {
            if !is_hard_01(l.trim_end_matches('\n')) {
                out.push_str(l);
            }
        }
        out
    }
}

/// ST-HARD-01's shape.
pub fn is_hard_01(line: &str) -> bool {
    line.starts_with("warning: could not ")
        && line.ends_with("For real funds, use the mr-sitting-stick on an offline computer.")
}

/// How a run is made. A wrapped run whose `env` holds `MRT_NO_V4L` (any value)
/// sees no V4L2 device: the wrapper mounts an empty tmpfs over its
/// `/sys/class/video4linux` (when the host has that folder), so the camera
/// discovery is empty whatever the host has; the production code is unchanged.
pub struct Opts<'a> {
    /// Environment set for the child.
    pub env: Vec<(&'a str, String)>,
    /// `XDG_RUNTIME_DIR` (None: unset).
    pub runtime: Option<&'a Path>,
    /// Run inside `unshare -rnm` (only `lo`); false = the host's devices.
    pub wrapped: bool,
    /// Run under `prlimit --memlock=8388608`.
    pub memlock_8m: bool,
}

impl<'a> Opts<'a> {
    /// No runtime folder, no extra environment, unwrapped: a run that only prints (its state
    /// folder is a path that does not exist).
    pub fn bare() -> Opts<'static> {
        Opts {
            env: Vec::new(),
            runtime: None,
            wrapped: false,
            memlock_8m: false,
        }
    }

    /// The usual: wrapped, with `runtime` as `XDG_RUNTIME_DIR`.
    pub fn wrapped(runtime: &'a Path) -> Opts<'a> {
        Opts {
            env: vec![(
                "XDG_STATE_HOME",
                runtime.join("state").to_str().expect("utf-8").to_owned(),
            )],
            runtime: Some(runtime),
            wrapped: true,
            memlock_8m: false,
        }
    }
}

/// The state folder of the child (architect-bw-mr2a-cont-1210 Q3): `opts.env`'s `XDG_STATE_HOME` if it
/// has one, else `<runtime>/state`, else a path that does not exist, so a state write fails loudly
/// instead of landing in the home folder.
fn set_state_home(cmd: &mut Command, opts: &Opts<'_>) {
    if opts.env.iter().any(|(k, _)| *k == "XDG_STATE_HOME") {
        return;
    }
    match opts.runtime {
        Some(p) => cmd.env("XDG_STATE_HOME", p.join("state")),
        None => cmd.env("XDG_STATE_HOME", "/nonexistent/mr-sitting-test-state"),
    };
}

/// The command `bin args` under `opts`, stdio piped, `TMUX` and `STY` removed.
pub fn command(bin: &Path, args: &[&str], opts: &Opts<'_>) -> Command {
    let mut words: Vec<std::ffi::OsString> = Vec::new();
    if opts.memlock_8m {
        words.extend(["prlimit", "--memlock=8388608"].map(Into::into));
    } else if let Ok(m) = std::env::var("W1B_MEMLOCK") {
        words.push("prlimit".into());
        words.push(format!("--memlock={m}").into());
    }
    if opts.wrapped {
        words.extend(
            [
                "unshare",
                "-rnm",
                "sh",
                "-c",
                // MRT_TOOLS: a folder of fake print tools laid over /usr/bin, in this
                // namespace only; a mount that fails ends the run before the program starts.
                "mount -t sysfs sysfs /sys && { [ -z \"$MRT_NO_V4L\" ] || [ ! -d /sys/class/video4linux ] || mount -t tmpfs tmpfs /sys/class/video4linux; } && { [ -z \"$MRT_TOOLS\" ] || mount -t overlay overlay -o \"lowerdir=$MRT_TOOLS:/usr/bin\" /usr/bin; } && PATH=\"$MRT_PATH\" exec \"$0\" \"$@\"",
            ]
            .map(Into::into),
        );
    }
    words.push(bin.into());
    words.extend(args.iter().map(Into::into));
    let mut cmd = Command::new(&words[0]);
    cmd.args(&words[1..]);
    cmd.env_remove("TMUX").env_remove("STY");
    match opts.runtime {
        Some(p) => cmd.env("XDG_RUNTIME_DIR", p),
        None => cmd.env_remove("XDG_RUNTIME_DIR"),
    };
    set_state_home(&mut cmd, opts);
    // The fake picotool is first on the binary's PATH for every run (spec S3 K12a);
    // a `PATH` in `opts.env` replaces it for the binary only (the wrapper's own
    // tools still come from the inherited PATH).
    let mut bin_path = std::ffi::OsString::from(fake_picotool_dir());
    bin_path.push(":");
    bin_path.push(std::env::var_os("PATH").unwrap_or_default());
    let mut has_fake_dir = false;
    for (k, v) in &opts.env {
        match *k {
            "PATH" => bin_path = v.into(),
            "FAKE_PICOTOOL_DIR" => {
                has_fake_dir = true;
                cmd.env(k, v);
            }
            _ => {
                cmd.env(k, v);
            }
        }
    }
    if !has_fake_dir {
        cmd.env("FAKE_PICOTOOL_DIR", default_fake_dir(opts.runtime));
    }
    if opts.wrapped {
        cmd.env("MRT_PATH", &bin_path);
    } else {
        cmd.env("PATH", &bin_path);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

/// Runs `bin args` with `stdin`, under `opts`.
pub fn run(bin: &Path, args: &[&str], stdin: &str, opts: &Opts<'_>) -> Run {
    let mut child = command(bin, args, opts).spawn().expect("spawn");
    let mut si = child.stdin.take().expect("stdin");
    let data = stdin.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        // The child may exit before reading all of it.
        let _ = si.write_all(&data);
    });
    let out = child.wait_with_output().expect("wait");
    writer.join().expect("stdin writer");
    Run {
        code: out.status.code().unwrap_or(-1),
        signal: std::os::unix::process::ExitStatusExt::signal(&out.status),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// Writes a photo of one-pixel noise to `at`: a single scan of it takes minutes.
pub fn noise_photo(at: &Path) {
    let mut x = 1u64;
    let photo = image::GrayImage::from_fn(3000, 3000, |_, _| {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        image::Luma([if x >> 63 == 0 { 0 } else { 255 }])
    });
    photo.save(at).expect("save the photo");
}

/// A run the test talks to: lines are sent when the test chooses, and
/// stderr is read as it comes.
pub struct Live {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    rx: std::sync::mpsc::Receiver<String>,
    seen: String,
    out: Option<std::thread::JoinHandle<String>>,
}

impl Live {
    /// Starts `bin args` under `opts`.
    pub fn start(bin: &Path, args: &[&str], opts: &Opts<'_>) -> Live {
        use std::io::Read;
        let mut child = command(bin, args, opts).spawn().expect("spawn");
        let stdin = child.stdin.take();
        let mut err = child.stderr.take().expect("stderr");
        let mut so = child.stdout.take().expect("stdout");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0
                    || tx
                        .send(String::from_utf8_lossy(&buf[..n]).into_owned())
                        .is_err()
                {
                    break;
                }
            }
        });
        let out = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = so.read_to_string(&mut s);
            s
        });
        Live {
            child,
            stdin,
            rx,
            seen: String::new(),
            out: Some(out),
        }
    }

    /// The child's process id.
    /// Closes the child's stdin: its next read meets the end of input.
    pub fn close_stdin(&mut self) {
        self.stdin = None;
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Waits (at most 60 seconds) until the child has exited.
    pub fn wait_exited(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.child.try_wait().expect("try_wait").is_none() {
            assert!(std::time::Instant::now() < deadline, "child still running");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Sends `line` and a line end. A broken pipe is no panic when the child
    /// has exited (it refused and left before this line): the test's later
    /// assertions on the exit status and output judge the run. A broken pipe
    /// on a child still running after 5 seconds panics.
    pub fn send(&mut self, line: &str) {
        let si = self.stdin.as_mut().expect("stdin open");
        let r = si
            .write_all(line.as_bytes())
            .and_then(|()| si.write_all(b"\n"))
            .and_then(|()| si.flush());
        match r {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while self.child.try_wait().expect("try_wait").is_none() {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "write stdin: {e:?} and the child has not exited"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            Err(e) => panic!("write stdin: {e:?}"),
        }
    }

    /// Reads stderr until it holds `needle` at least `nth` times (1-based),
    /// or panics after 60 seconds; the stderr so far.
    pub fn wait_for(&mut self, needle: &str, nth: usize) -> &str {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.seen.matches(needle).count() < nth {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(chunk) => self.seen.push_str(&chunk),
                Err(e) => panic!(
                    "waiting for {needle:?} x{nth} ({e}); stderr so far:\n{}",
                    self.seen
                ),
            }
        }
        &self.seen
    }

    /// Closes stdin, waits for the end, and gives the whole run.
    pub fn finish(mut self) -> Run {
        drop(self.stdin.take());
        self.collect()
    }

    /// Waits for a run a signal ends, stdin still open (an end of input
    /// would race the signal: errata E105 gives them different codes).
    pub fn finish_signalled(self) -> Run {
        self.collect()
    }

    fn collect(mut self) -> Run {
        let status = self.child.wait().expect("wait");
        while let Ok(chunk) = self.rx.recv_timeout(std::time::Duration::from_secs(5)) {
            self.seen.push_str(&chunk);
        }
        Run {
            code: status.code().unwrap_or(-1),
            signal: std::os::unix::process::ExitStatusExt::signal(&status),
            out: self
                .out
                .take()
                .expect("stdout thread")
                .join()
                .expect("join"),
            err: std::mem::take(&mut self.seen),
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            while let Ok(s) = self.rx.try_recv() {
                self.seen.push_str(&s);
            }
            let mut from = self.seen.len().saturating_sub(4096);
            while !self.seen.is_char_boundary(from) {
                from += 1;
            }
            eprintln!("--- child output ---\n{}", &self.seen[from..]);
        }
    }
}

/// `mr-sitting args` wrapped, in a fresh runtime dir.
pub fn sitting(args: &[&str], stdin: &str) -> Run {
    let rt = RuntimeDir::new();
    run(&sitting_bin(), args, stdin, &Opts::wrapped(&rt.0))
}

/// A fixture file's path (`tests/fixtures/<name>`).
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A §9.6 string kept in a test source with `|` breaks (coins, dice) or
/// ` zzz ` between words, put back here: `crates/mr-cli/tests/fi2_scan.rs`
/// scans every test source for phrases and inputs, and fails on one that is
/// in neither of its lists.
pub fn unbroken(s: &str) -> String {
    s.replace('|', "").replace(" zzz", "")
}

/// The §9.6 root-1 coins (237 flips).
pub fn root_coins() -> String {
    unbroken(
        "HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTT|HHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTT|HTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHT|TTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHT|HTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT",
    )
}

/// The §9.6 dice-hand rolls (126).
pub fn dice_hand() -> String {
    unbroken(
        "14213112132144433333241324113213324343424431222442|33142243241332344412344214243211243132132423441321|34321343312324241144233423",
    )
}

/// The host's network names less `lo`, sorted, joined by `, ` (what the
/// network test names on the host).
pub fn host_netnames() -> String {
    let mut v: Vec<String> = std::fs::read_dir("/sys/class/net")
        .expect("read /sys/class/net")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "lo")
        .collect();
    v.sort();
    assert!(!v.is_empty(), "this host has no network device besides lo");
    v.join(", ")
}

/// Holds an exclusive `flock` on `path` (created 0600) until dropped.
pub struct Lock(std::fs::File);

impl Lock {
    /// Takes the lock, or panics.
    pub fn take(path: &Path) -> Lock {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(path)
            .expect("open the lock file");
        // SAFETY: a valid open descriptor.
        let r = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_eq!(r, 0, "flock");
        Lock(f)
    }
}

/// The first stderr lines of a run whose stdin is a terminal (a pty of this
/// test's own), stderr and stdout pipes: lines are read until one is not an
/// ST-HARD-01 line, then the pty is closed and the child killed.
pub fn first_err_line_with_tty_stdin(args: &[&str], opts: &Opts<'_>) -> String {
    use std::io::{BufRead, BufReader};
    use std::os::fd::FromRawFd;
    let (mut m, mut s) = (0, 0);
    // SAFETY: valid out-pointers; null name, termios and winsize.
    let r = unsafe {
        libc::openpty(
            &mut m,
            &mut s,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    assert_eq!(r, 0, "openpty");
    // SAFETY: fresh descriptors from openpty, owned here.
    let (master, slave) = unsafe { (std::fs::File::from_raw_fd(m), std::fs::File::from_raw_fd(s)) };
    let mut words: Vec<std::ffi::OsString> = Vec::new();
    if opts.wrapped {
        words.extend(
            [
                "unshare",
                "-rnm",
                "sh",
                "-c",
                "mount -t sysfs sysfs /sys && exec \"$0\" \"$@\"",
            ]
            .map(Into::into),
        );
    }
    words.push(sitting_bin().into());
    words.extend(args.iter().map(Into::into));
    let mut cmd = Command::new(&words[0]);
    cmd.args(&words[1..]);
    cmd.env_remove("TMUX").env_remove("STY");
    // The frame's characters follow the locale (spec §T3.5): the rows read the UTF-8 frame.
    cmd.env("LANG", "C.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_CTYPE")
        .env_remove("NO_COLOR");
    if let Some(p) = opts.runtime {
        cmd.env("XDG_RUNTIME_DIR", p);
    }
    set_state_home(&mut cmd, opts);
    for (k, v) in &opts.env {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::from(slave))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn");
    let mut err = BufReader::new(child.stderr.take().expect("stderr"));
    let found = loop {
        let mut line = String::new();
        let n = err.read_line(&mut line).expect("read stderr");
        let line = line.trim_end_matches('\n').to_owned();
        if n == 0 || !is_hard_01(&line) {
            break line;
        }
    };
    drop(master);
    let _ = child.kill();
    let _ = child.wait();
    found
}

/// §9.6's letter-C seed: the 252 coin flips.
pub fn c_coins() -> String {
    unbroken(
        "TTHHTHTTHTTTTTTHTTHTTHTTHHHHHHHTHTHTHTHTTHHHTTHTTH|HHTTTTHTTHTTHTHTTHHHHTHHHTHHTHHHHHHTTTTHTHTHHHHHTH|HTHTTTHHTHTHHHHTTHHHTTHTHTTHHTHHHHHHTTTHHTHHHHTHTT|HHTHHHHTTHTTTTTHHHHTTTHTTHTTHTTHHHTHHTHHHHTTHTTHTT|HTHHHTTHTTHTHHHTHTTTTHHTTHHHTHHHTTTTHHHHTHHTHTHHTH|HT",
    )
}

/// §9.6's letter-C seed: its 24 words.
pub fn c_words() -> String {
    unbroken(
        "cash dog negative stem include loyal zzz police swim lyrics unfair stuff topple zzz sample teach tattoo audit mystery resource zzz napkin chair major reveal suspect swear",
    )
}

/// §9.6's letter-C seed: its entropy.
pub fn c_entropy() -> Vec<u8> {
    let hex = "2348124feaa7270929eedf857da35e729bf1bd3790789276f24b92e86770f6b6";
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

/// Lines joined, each with a line end.
pub fn script(lines: &[&str]) -> String {
    let mut s = String::new();
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    s
}

/// "The C answers" (spec §18.1) up to the wallet check's answer: Enter; `3`; the
/// §9.6 coins; an empty line; an empty passphrase twice; Enter (plate); `y`; the
/// §9.6 words; an empty line; an empty passphrase; `skip` (the wallet check).
pub fn c_to_wallet() -> Vec<String> {
    let coins = c_coins();
    let words = c_words();
    ["", "3", &coins, "", "", "", "", "y", &words, "", "", "skip"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

/// What follows the wallet check in a sitting that cuts no steel plate (S3 K3):
/// the plates password answers, `none` and `y` at ST-SH-02 and ST-SH-03, an
/// empty line at ST-SH-19's wait, and Enter at the end.
pub fn after_wallet_no_steel() -> Vec<String> {
    plates_answers()
        .into_iter()
        .chain(["none", "y", "", ""].iter().map(|s| (*s).to_owned()))
        .collect()
}

/// "The C answers" (spec §18.1): [`c_to_wallet`], then [`after_wallet_no_steel`].
pub fn c_answers() -> String {
    let v: Vec<String> = c_to_wallet()
        .into_iter()
        .chain(after_wallet_no_steel())
        .collect();
    let refs: Vec<&str> = v.iter().map(String::as_str).collect();
    script(&refs)
}

/// The 66 coin flips of §T12.3's plates answers: PW6 (no draws of a practice, ST-D-20).
pub const PW_FLIPS: &str = "HTTHTTTHTHTHTHTHHHTHHTHHHHHTHTHHHTHTHHTTHHTTHTTHTTHHTTHHHTTHHHHTTH";
/// The plates password the plates answers make.
pub const PW6: &str = "mule put wife flower nasty song";
/// The check answer of the plates answers.
pub const PW_CHECK: &str = "mule song";

/// The plates answers (spec §T16) in line mode: Enter (6 words); `3`; the 66
/// flips; an empty line; Enter (ST-UI-01); the check.
pub fn plates_answers() -> Vec<String> {
    PLATES.iter().map(|s| (*s).to_owned()).collect()
}

/// [`plates_answers`] as a constant.
pub const PLATES: [&str; 6] = ["", "3", PW_FLIPS, "", "", PW_CHECK];

/// What the password row and the steel row say, in order, when plate `SEED C` is declined at
/// ST-SH-02 (`none`, `y`): ST-PW-01's head, ST-PW-09, ST-SH-01, ST-SH-02, ST-SH-03, ST-SH-19.
pub const STEEL_DECLINED_C: [&str; 6] = [
    "plates password. The SeedHammer cuts",
    "plates password set: the sealed payload for the SeedHammer is encrypted with it",
    "steel plates: the SeedHammer can cut \"SEED C: DEVICE\" on steel from one sealed payload",
    "payload 1 of 1: connect the SeedHammer to this computer in BOOTSEL",
    "cut no more steel plates in this sitting? \"SEED C: DEVICE\" then keep only their paper copy",
    "steel plates: no steel copy: \"SEED C: DEVICE\"",
];

/// The answers after the wallet check's answer in a sitting that cuts no steel plate: [`PLATES`],
/// `none` and `y` at ST-SH-02 and ST-SH-03, an empty line at ST-SH-19's wait, Enter at the end.
pub const AFTER_WALLET: [&str; 10] = ["", "3", PW_FLIPS, "", "", PW_CHECK, "none", "y", "", ""];

/// The letter-C session's run: `plan-c.txt` in the wrapper, a fresh runtime
/// folder, the hand-back at `<runtime>/hb`.
pub struct Sat {
    /// The runtime folder (removed on drop).
    pub rt: RuntimeDir,
    /// The hand-back's path.
    pub hb: PathBuf,
    /// The run.
    pub run: Run,
}

/// Runs `sit` on `plan` with `stdin`.
pub fn sit_plan(plan: &str, stdin: &str) -> Sat {
    sit_plan_with(plan, &[], stdin)
}

/// `sit_plan` with `extra` flags after the sit arguments.
pub fn sit_plan_with(plan: &str, extra: &[&str], stdin: &str) -> Sat {
    let rt = RuntimeDir::new();
    let hb = rt.0.join("hb");
    let plan = fixture(plan);
    let mut args = vec![
        "sit",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ];
    args.extend_from_slice(extra);
    let run = run(&sitting_bin(), &args, stdin, &Opts::wrapped(&rt.0));
    Sat { rt, hb, run }
}

/// Lines of stderr, ST-HARD-01 lines left out.
pub fn lines(r: &Run) -> Vec<String> {
    r.err_lines()
}

/// Whether each of `want` is found, in order, in the lines (a line holds
/// the text); the first one not found.
pub fn in_order<'a>(have: &[String], want: &'a [String]) -> Result<(), &'a str> {
    let mut at = 0;
    for w in want {
        match have[at..].iter().position(|l| l.contains(w.as_str())) {
            Some(i) => at += i + 1,
            None => return Err(w),
        }
    }
    Ok(())
}

/// ST-PL-01 (S3 K11) for plate `SEED C`.
pub const ST_PL_01_C: &str = "make plate \"SEED C: DEVICE\" now: write these words and the ms1 string on paper under the title \"SEED C: DEVICE\", or engrave them on steel by typing them on the SeedHammer. After the wallet check, this sitting's steel plates step can have the SeedHammer cut this plate on steel from a sealed payload. Press Enter when the plate is done";

pub fn tui_plate_prompt() -> &'static str {
    ST_PL_01_C.trim_end_matches(" Press Enter when the plate is done")
}

/// Starts `plan-c.txt` live; the runtime folder, the hand-back's path.
pub fn live_c() -> (RuntimeDir, std::path::PathBuf, Live) {
    let rt = RuntimeDir::new();
    let hb = rt.0.join("hbdir").join("hb");
    std::fs::create_dir_all(hb.parent().expect("dir")).expect("mkdir");
    let plan = fixture("plan-c.txt");
    let live = Live::start(
        &sitting_bin(),
        &[
            "sit",
            "--plan",
            plan.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    (rt, hb, live)
}

/// Sends the lines up to the plate screen.
pub fn to_plate_screen(l: &mut Live) {
    let coins = c_coins();
    for line in ["", "3", &coins, "", "", ""] {
        l.send(line);
    }
    l.wait_for(ST_PL_01_C, 1);
}

/// §9.6's pills: the 22 words.
pub fn pill_words() -> String {
    unbroken(
        "dog negative stem include loyal police zzz swim lyrics unfair stuff topple sample zzz teach tattoo audit mystery resource napkin zzz chair major reveal suspect",
    )
}

/// What follows the draws of the letter-C seed: an empty passphrase twice, Enter
/// (plate), `y`, the §9.6 words, an empty line, an empty passphrase, `skip`
/// (wallet check), then [`after_wallet_no_steel`].
pub fn c_tail() -> Vec<String> {
    ["", ""]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(["", "y"].iter().map(|s| (*s).to_owned()))
        .chain([c_words()])
        .chain(["", "", "skip"].iter().map(|s| (*s).to_owned()))
        .chain(after_wallet_no_steel())
        .collect()
}

/// A `sit plan-c` run: Enter, the method answer, the `draw` lines, then the
/// tail.
pub fn c_run(method: &str, draw: &[&str]) -> Sat {
    let mut v: Vec<String> = vec![String::new(), method.to_owned()];
    v.extend(draw.iter().map(|s| (*s).to_owned()));
    v.extend(c_tail());
    let refs: Vec<&str> = v.iter().map(String::as_str).collect();
    sit_plan("plan-c.txt", &script(&refs))
}

/// §9.6's brought 24 (letter K): its words.
pub fn k_words() -> String {
    unbroken(
        "point day chuckle bottom maze zzz lady security inside proud arm zzz immense original twist fiber bundle zzz sting balance nation mix pluck zzz able goose siren scrap",
    )
}

/// §9.6's brought 12 (letter M): its words.
pub fn m_words() -> String {
    unbroken("soup spatial fix turkey zzz legend carbon vessel giraffe zzz donor math enhance undo")
}

/// §9.6's brought 24 whose letter clashes (letter B): its words.
pub fn b_words() -> String {
    unbroken(
        "behind salute dice decorate hard zzz keen clown slam anxiety crouch zzz clarify library vacuum few announce zzz text digital churn strike engage zzz knife enroll orchard spend",
    )
}

/// The entropy of a seed's words.
pub fn entropy_of(words: &str) -> Vec<u8> {
    mr_codec::root::words_entropy(words)
        .expect("the words are a seed")
        .to_vec()
}

/// Starts `sit` on the fixture `plan` live; the runtime folder, the
/// hand-back's path.
pub fn live_plan(plan: &str) -> (RuntimeDir, std::path::PathBuf, Live) {
    let rt = RuntimeDir::new();
    let hb = rt.0.join("hbdir").join("hb");
    std::fs::create_dir_all(hb.parent().expect("dir")).expect("mkdir");
    let plan = fixture(plan);
    let live = Live::start(
        &sitting_bin(),
        &[
            "sit",
            "--plan",
            plan.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    (rt, hb, live)
}

/// The text rows of the overlay box in the body region's `rows`, if there is one: the
/// box's top-left `┌` is right of column 28; its border, padding and key row are off.
fn overlay_text(rows: &[Vec<char>]) -> Option<Vec<String>> {
    let top = rows.iter().position(|r| {
        r.iter()
            .enumerate()
            .any(|(i, c)| i > 27 && *c == '\u{250c}')
    })?;
    let t = &rows[top];
    let l = t
        .iter()
        .enumerate()
        .position(|(i, c)| i > 27 && *c == '\u{250c}')?;
    let r = t.iter().rposition(|c| *c == '\u{2510}')?;
    let mut out = Vec::new();
    for row in &rows[top + 1..] {
        if row.get(l) == Some(&'\u{2514}') {
            out.pop(); // the key row
            return Some(out);
        }
        let inner: String = row
            .get(l + 2..r.saturating_sub(1))
            .unwrap_or(&[])
            .iter()
            .collect();
        out.push(inner.trim_end().to_owned());
    }
    None
}

/// Where the last full repaint in `bytes` starts (0: none).
pub fn last_repaint(bytes: &[u8]) -> usize {
    bytes
        .windows(7)
        .rposition(|w| w == b"\x1b[H\x1b[2J" || w == b"\x1b[2J\x1b[H")
        .unwrap_or(0)
}

/// How long the output must be still before the screen at its end counts as whole.
const STILL: std::time::Duration = std::time::Duration::from_millis(400);

/// Whether `bytes` end inside a TUI frame: home and erase, but not yet the cursor setting that
/// `tui::model::frame` writes after the key line (nor the TUI left). Output of another shape
/// (line mode, the seed form, the QR, batch and scanner screens) has no end mark.
fn half_frame(bytes: &[u8]) -> bool {
    let at = last_repaint(bytes);
    // The seed form homes and erases too, after `ESC[0m`, and hides the cursor first.
    if !bytes[at..].starts_with(b"\x1b[H\x1b[2J") || bytes[..at].ends_with(b"\x1b[0m") {
        return false;
    }
    ![&b"\x1b[?25h"[..], b"\x1b[?25l", b"\x1b[?1049l"]
        .iter()
        .any(|m| bytes[at..].windows(m.len()).any(|w| w == *m))
}

/// A tiny terminal: the cursor, `ESC[2J`, `ESC[H`, `ESC[<r>;<c>H`, `ESC[K`,
/// `ESC[A`..`ESC[D`, `ESC[<n>G`, CR, LF, BS and autowrap; every other escape
/// sequence is skipped. Plan S24: the TUI rows read what a terminal would
/// show, not the bytes.
pub struct Term {
    rows: Vec<Vec<char>>,
    r: usize,
    c: usize,
    cols: usize,
}

impl Term {
    /// The window the pty is given: 50 rows of 200 columns.
    pub const ROWS: usize = 50;
    /// Columns.
    pub const COLS: usize = 200;

    /// The screen after `bytes`.
    pub fn render(bytes: &[u8]) -> Term {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let mut t = Term {
            rows: vec![vec![' '; Term::COLS]; Term::ROWS],
            r: 0,
            c: 0,
            cols: Term::COLS,
        };
        let cs: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            let ch = cs[i];
            i += 1;
            match ch {
                '\r' => t.c = 0,
                '\n' => t.down(),
                '\u{8}' => t.c = t.c.saturating_sub(1),
                '\u{1b}' => {
                    if cs.get(i) != Some(&'[') {
                        continue;
                    }
                    i += 1;
                    let start = i;
                    while i < cs.len() && !cs[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    if i >= cs.len() {
                        break;
                    }
                    let params: String = cs[start..i].iter().collect();
                    let fin = cs[i];
                    i += 1;
                    t.csi(&params, fin);
                }
                c if c.is_control() => {}
                c => t.put(c),
            }
        }
        t
    }

    /// `render`, replaying only from the last full repaint: the same screen, for the cost of
    /// one frame.
    pub fn render_last(bytes: &[u8]) -> Term {
        Term::render(&bytes[last_repaint(bytes)..])
    }

    fn down(&mut self) {
        if self.r + 1 >= Term::ROWS {
            self.rows.remove(0);
            self.rows.push(vec![' '; self.cols]);
        } else {
            self.r += 1;
        }
    }

    fn put(&mut self, ch: char) {
        if self.c >= self.cols {
            self.c = 0;
            self.down();
        }
        self.rows[self.r][self.c] = ch;
        self.c += 1;
    }

    fn csi(&mut self, params: &str, fin: char) {
        if params.starts_with('?') {
            return;
        }
        let nums: Vec<usize> = params
            .split(';')
            .map(|p| p.parse::<usize>().unwrap_or(0))
            .collect();
        let n1 = nums.first().copied().unwrap_or(0).max(1);
        match fin {
            'H' | 'f' => {
                let row = nums.first().copied().unwrap_or(0).max(1);
                let col = nums.get(1).copied().unwrap_or(0).max(1);
                self.r = (row - 1).min(Term::ROWS - 1);
                self.c = (col - 1).min(self.cols - 1);
            }
            'A' => self.r = self.r.saturating_sub(n1),
            'B' => self.r = (self.r + n1).min(Term::ROWS - 1),
            'C' => self.c = (self.c + n1).min(self.cols - 1),
            'D' => self.c = self.c.saturating_sub(n1),
            'G' => self.c = (n1 - 1).min(self.cols - 1),
            'J' => {
                if nums.first().copied().unwrap_or(0) == 2 {
                    for row in &mut self.rows {
                        row.fill(' ');
                    }
                } else if nums.first().copied().unwrap_or(0) == 0 {
                    self.rows[self.r][self.c..].fill(' ');
                    for row in &mut self.rows[self.r + 1..] {
                        row.fill(' ');
                    }
                }
            }
            'K' => match nums.first().copied().unwrap_or(0) {
                0 => self.rows[self.r][self.c..].fill(' '),
                1 => self.rows[self.r][..=self.c.min(self.cols - 1)].fill(' '),
                _ => self.rows[self.r].fill(' '),
            },
            _ => {}
        }
    }

    /// The rows, each cut at its last non-blank character.
    pub fn lines(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|r| r.iter().collect::<String>().trim_end().to_owned())
            .collect()
    }

    /// The body region of spec §T3.3 (rows 3 to H-1, columns 28 on; H is
    /// `ROWS`), from its first to its last non-blank row. The step list,
    /// divider, banner and key line are not in it.
    pub fn body(&self) -> Vec<String> {
        // Down to the panes' bottom edge (spec §T3.3 item 2: `└` or, with a non-UTF-8
        // locale, `+`); the right pane's right border off.
        let lines = self.lines();
        if lines[0].contains("REFUGIUM  /  ") {
            if let Some(text) = overlay_text(&self.rows[2..Term::ROWS - 1]) {
                return text;
            }
            let compact = lines[2]
                .chars()
                .nth(20)
                .is_some_and(|c| matches!(c, '│' | '|'));
            let seed_form = lines.iter().any(|r| {
                r.contains("Seed words or ms1") || r.contains("The steel plate's ms1 string")
            });
            let first = if compact
                && !seed_form
                && lines[2].chars().skip(23).all(char::is_whitespace)
                && lines[4].chars().skip(23).all(char::is_whitespace)
            {
                5
            } else {
                2
            };
            return lines[first..Term::ROWS - 1]
                .iter()
                .take_while(|r| !r.starts_with(['─', '-']))
                .map(|r| {
                    let border = r.chars().nth(22);
                    if compact && matches!(border, Some('┌' | '└' | '+')) {
                        return String::new();
                    }
                    let text: String = r.chars().skip(if compact { 23 } else { 28 }).collect();
                    if matches!(border, Some('│' | '|')) {
                        text.trim_end_matches(['│', '|']).trim_end().into()
                    } else {
                        text.trim_end().into()
                    }
                })
                .collect();
        }
        let end = lines[2..Term::ROWS - 1]
            .iter()
            .position(|r| r.starts_with('\u{2514}') || r.starts_with('+'))
            .map_or(Term::ROWS - 1, |p| p + 2);
        // An overlay box (spec §T3.3 item 7) hides the body: its text rows are the body,
        // the border, the padding and the key row off.
        if let Some(text) = overlay_text(&self.rows[2..end]) {
            return text;
        }
        let rows: Vec<String> = self.rows[2..end]
            .iter()
            .map(|r| {
                // Column 28 on, the padding column off (spec T3.5 r2 R1).
                let t: String = r.iter().skip(28).collect();
                let t = t.trim_end();
                let t = t
                    .strip_suffix('\u{2502}')
                    .or_else(|| t.strip_suffix('|'))
                    .unwrap_or(t);
                t.trim_end().to_owned()
            })
            .collect();
        match rows.iter().rposition(|s| !s.is_empty()) {
            Some(n) => rows[..=n].to_vec(),
            None => Vec::new(),
        }
    }

    /// The rows from the first to the last non-blank one.
    pub fn used(&self) -> Vec<String> {
        let l = self.lines();
        let last = l.iter().rposition(|s| !s.is_empty());
        match last {
            Some(n) => l[..=n].to_vec(),
            None => Vec::new(),
        }
    }
}

/// A run with stdin, stdout and stderr on one pty (a terminal of 50 rows by
/// 200 columns), the test typing keys and reading what a terminal would show.
pub struct Pty {
    master: std::fs::File,
    child: std::process::Child,
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
    seen: Vec<u8>,
    mark: usize,
    initial: libc::termios,
    signal: Option<i32>,
}

/// Whether two termios are the same setting.
pub fn same_termios(a: &libc::termios, b: &libc::termios) -> bool {
    a.c_iflag == b.c_iflag
        && a.c_oflag == b.c_oflag
        && a.c_cflag == b.c_cflag
        && a.c_lflag == b.c_lflag
        && a.c_line == b.c_line
        && a.c_cc == b.c_cc
}

fn tcgetattr_of(master: &std::fs::File) -> libc::termios {
    use std::os::fd::AsRawFd;
    // SAFETY: a zeroed termios is a valid out-value for tcgetattr.
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: the master descriptor is open; `t` is a valid pointer.
    let r = unsafe { libc::tcgetattr(master.as_raw_fd(), &mut t) };
    assert_eq!(r, 0, "tcgetattr");
    t
}

impl Pty {
    /// Starts `bin args` under `opts` on a fresh pty.
    pub fn start(bin: &Path, args: &[&str], opts: &Opts<'_>) -> Pty {
        use std::os::fd::FromRawFd;
        let ws = libc::winsize {
            ws_row: Term::ROWS as u16,
            ws_col: Term::COLS as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let (mut m, mut s) = (0, 0);
        // SAFETY: valid out-pointers; null name and termios; a winsize.
        let r =
            unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &ws) };
        assert_eq!(r, 0, "openpty");
        // SAFETY: fresh descriptors from openpty, owned here.
        let (master, slave) =
            unsafe { (std::fs::File::from_raw_fd(m), std::fs::File::from_raw_fd(s)) };
        let initial = tcgetattr_of(&master);
        let mut cmd = command(bin, args, opts);
        cmd.stdin(Stdio::from(slave.try_clone().expect("dup")))
            .stdout(Stdio::from(slave.try_clone().expect("dup")))
            .stderr(Stdio::from(slave));
        let child = cmd.spawn().expect("spawn");
        // The slave's last copies in this process go with `cmd`.
        drop(cmd);
        let mut reader = master.try_clone().expect("dup");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::Read;
            let mut buf = [0u8; 4096];
            // EIO once every slave descriptor is closed: the run is over.
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Pty {
            master,
            child,
            rx,
            seen: Vec::new(),
            mark: 0,
            initial,
            signal: None,
        }
    }

    /// Whether the run has ended (its exit is not consumed: [`Pty::finish`] still reads it).
    pub fn ended(&mut self) -> bool {
        while self.pull(std::time::Duration::ZERO) {}
        // `try_wait` keeps the status for the later `wait`.
        self.child.try_wait().ok().flatten().is_some()
    }

    /// The run's process id (`sit` itself: `unshare` and `sh` exec it).
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Makes the terminal `rows` by `cols`: the program reads the size at its next screen.
    pub fn resize(&self, rows: u16, cols: u16) {
        use std::os::fd::AsRawFd;
        let ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: the master descriptor is open and `ws` is a winsize.
        let r = unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &ws) };
        assert_eq!(r, 0, "resize");
    }

    /// The terminal's settings before the run started.
    pub fn initial_termios(&self) -> libc::termios {
        self.initial
    }

    /// The terminal's settings now.
    pub fn termios(&self) -> libc::termios {
        tcgetattr_of(&self.master)
    }

    /// Types `keys` (bytes, as a terminal sends them: Enter is `\r`,
    /// Backspace `\x7f`, Ctrl-C `\x03`).
    pub fn send(&mut self, keys: &str) {
        self.send_bytes(keys.as_bytes());
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        self.master.write_all(bytes).expect("type bytes");
        self.master.flush().expect("flush keys");
    }

    /// Called once a wait has found what it looks for: true when the screen holding it is
    /// whole, that is no frame is half drawn and the output has been still for [`STILL`] (a
    /// screen may be several frames). False after reading more (look again); `None` when the
    /// screen did not become whole by `deadline`, or its run ended on a half frame.
    fn whole(&mut self, deadline: std::time::Instant) -> Option<bool> {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            None
        } else if half_frame(&self.seen) {
            self.pull(left).then_some(false)
        } else {
            Some(!self.pull(STILL))
        }
    }

    fn pull(&mut self, wait: std::time::Duration) -> bool {
        match self.rx.recv_timeout(wait) {
            Ok(chunk) => {
                self.seen.extend_from_slice(&chunk);
                true
            }
            Err(_) => false,
        }
    }

    /// Reads until the output after the mark holds `needle` and the screen holding it is
    /// whole; the mark moves past the needle. Panics after 60 seconds with the output so far.
    pub fn wait_for(&mut self, needle: &str) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            let tail = String::from_utf8_lossy(&self.seen[self.mark..]).into_owned();
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let more = if let Some(at) = tail.find(needle) {
                match self.whole(deadline) {
                    Some(true) => {
                        self.mark += tail[..at + needle.len()].len();
                        return;
                    }
                    Some(false) => true,
                    None => false,
                }
            } else {
                !left.is_zero() && self.pull(left)
            };
            if !more {
                panic!(
                    "waiting for {needle:?}; the terminal shows:\n{}",
                    self.term().used().join("\n")
                );
            }
        }
    }

    /// Reads until a whole screen a terminal would show satisfies `ok`
    /// (`what` names it); panics after 60 seconds with the screen.
    /// A screen replaced within [`STILL`] is not judged. If several frames arrive
    /// more than [`STILL`] apart, match the final line to avoid accepting a partial screen.
    pub fn wait_screen(&mut self, what: &str, ok: impl Fn(&[String]) -> bool) {
        self.wait_rows(what, "the terminal", Term::used, ok);
    }

    /// As `wait_screen`, on the body region's rows (`Term::body`).
    pub fn wait_body(&mut self, what: &str, ok: impl Fn(&[String]) -> bool) {
        self.wait_rows(what, "the body region", Term::body, ok);
    }

    fn wait_rows(
        &mut self,
        what: &str,
        shows: &str,
        rows: impl Fn(&Term) -> Vec<String>,
        ok: impl Fn(&[String]) -> bool,
    ) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            while self.pull(std::time::Duration::ZERO) {}
            let now = rows(&self.term_last());
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let more = if ok(&now) {
                match self.whole(deadline) {
                    Some(true) => return,
                    Some(false) => true,
                    None => false,
                }
            } else {
                !left.is_zero() && self.pull(left)
            };
            if !more {
                panic!("waiting for {what}; {shows} shows:\n{}", now.join("\n"));
            }
        }
    }

    /// Waits (60 s at most) until the run ended or reads a line-mode answer: the output is
    /// quiet for 200 ms and its last line, ended, ends in `:` or is `press Enter to go on`.
    pub fn wait_line_prompt(&mut self, since: usize) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            while self.pull(std::time::Duration::from_millis(200)) {}
            let t = String::from_utf8_lossy(&self.seen).into_owned();
            let ready = t.strip_suffix("\r\n").is_some_and(|b| {
                let last = b.rsplit("\r\n").next().unwrap_or("");
                last.ends_with(':') || last == "press Enter to go on"
            });
            if (ready && self.seen.len() > since) || self.child.try_wait().ok().flatten().is_some()
            {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "no line-mode prompt; the terminal shows:\n{}",
                String::from_utf8_lossy(&self.seen)
            );
        }
    }

    /// Types `stdin` as a holder would: each line (then Enter) once a line-mode prompt shows, and
    /// a last part with no line end (for example Ctrl-D, end of input) the same way. The typed
    /// lines, which the terminal echoes.
    /// Waits until the TUI is entered (ENTER_SEQ seen) or the child has ended; false when it
    /// ended first. 60 s bound.
    pub fn wait_tui_or_end(&mut self) -> bool {
        let start = std::time::Instant::now();
        let tui = |b: &[u8]| b.windows(8).any(|w| w == b"\x1b[?1049h");
        loop {
            if tui(&self.seen) {
                return true;
            }
            if self.ended() {
                self.pull(std::time::Duration::from_millis(200));
                return tui(&self.seen);
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(60),
                "neither the TUI nor the end"
            );
            self.pull(std::time::Duration::from_millis(100));
        }
    }

    pub fn type_lines(&mut self, stdin: &str) -> Vec<String> {
        let mut typed = Vec::new();
        let mut parts: Vec<&str> = stdin.split('\n').collect();
        let last = parts.pop().unwrap_or("");
        let mut since = 0;
        for l in parts {
            self.wait_line_prompt(since);
            since = self.seen.len();
            self.send(&format!("{l}\r"));
            typed.push(l.to_owned());
        }
        if !last.is_empty() {
            self.wait_line_prompt(since);
            self.send(last);
        }
        typed
    }

    /// Reads until 400 ms pass with no output and no screen is half drawn (or 10 s in all).
    /// At the deadline this returns whatever arrived, even a partial frame.
    pub fn settle(&mut self) {
        use std::sync::mpsc::RecvTimeoutError;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < end {
            match self.rx.recv_timeout(STILL) {
                Ok(chunk) => self.seen.extend_from_slice(&chunk),
                Err(RecvTimeoutError::Timeout) if !half_frame(&self.seen) => return,
                Err(RecvTimeoutError::Timeout) => {}
                // The output is closed but the child may not be reapable yet: a caller that
                // counts settles (`drive`) must not spend them all in that moment.
                Err(RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(STILL);
                    return;
                }
            }
        }
    }

    /// The terminal as it shows now.
    pub fn term(&self) -> Term {
        Term::render(&self.seen)
    }

    /// `term`, by `Term::render_last`: for output that has stopped.
    pub fn term_last(&self) -> Term {
        Term::render_last(&self.seen)
    }

    /// Everything the run wrote so far.
    pub fn bytes(&self) -> &[u8] {
        &self.seen
    }

    /// The signal that ended the run, once [`Pty::finish`] saw it end
    /// (errata E105, R10).
    pub fn signal(&self) -> Option<i32> {
        self.signal
    }

    /// Waits for the end (60 seconds at most), reads the rest; the exit code.
    pub fn finish(&mut self) -> i32 {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let code = loop {
            if let Some(st) = self.child.try_wait().expect("try_wait") {
                self.signal = std::os::unix::process::ExitStatusExt::signal(&st);
                break st.code().unwrap_or(-1);
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the run did not end; the terminal shows:\n{}",
                self.term().used().join("\n")
            );
            self.pull(std::time::Duration::from_millis(50));
        };
        while self.pull(std::time::Duration::from_secs(2)) {}
        code
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            while let Ok(b) = self.rx.try_recv() {
                self.seen.extend_from_slice(&b);
            }
            let from = self.seen.len().saturating_sub(4096);
            eprintln!(
                "--- child output ---\n{}",
                String::from_utf8_lossy(&self.seen[from..])
            );
        }
    }
}

/// The network line of a plan text.
fn plan_network(plan: &str) -> String {
    plan.lines()
        .find_map(|l| l.strip_prefix("network "))
        .expect("a network line")
        .trim()
        .to_owned()
}

/// Writes `<dir>/refugium-approval-<sha256 of its bytes>.json`: an approval
/// `refugium-offline-sitting-3` embedding `tests/fixtures/<name>`, with fixed names, the plan's
/// network and a fixed height, median time and clock. Its path.
pub fn approval_fixture(name: &str, dir: &Path) -> PathBuf {
    approval_fixture_policy(name, dir, "test policy")
}

/// [`approval_fixture`] with the approval's `policy` text (for example an absolute lock).
pub fn approval_fixture_policy(name: &str, dir: &Path, policy: &str) -> PathBuf {
    approval_fixture_marked(name, dir, policy, false)
}

/// [`approval_fixture_policy`], with the `owner_heir` mark Refugium Wallet writes for an owner and
/// heir wallet (FIX_pq_protect_v0_1).
pub fn approval_fixture_marked(name: &str, dir: &Path, policy: &str, owner_heir: bool) -> PathBuf {
    let plan = std::fs::read_to_string(fixture(name)).expect("the fixture");
    let mut names = serde_json::Map::new();
    for l in plan.lines() {
        if let Some(t) = l.strip_prefix("person ") {
            let t = t.trim();
            let mut c = t.chars();
            let cap: String = c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
            names.insert(t.to_owned(), serde_json::Value::String(cap));
        }
    }
    let mut approval = serde_json::json!({
        "format": "refugium-offline-sitting-3",
        "network": plan_network(&plan),
        "height": 100,
        "median_time": 1_700_000_000i64,
        "clock": 1_700_000_100i64,
        "names": names,
        "policy": policy,
        "kits": [],
        "consents": {},
        "configuration": {},
        "plan": plan,
    });
    if owner_heir {
        approval["owner_heir"] = serde_json::Value::Bool(true);
    }
    let bytes = serde_json::to_vec(&approval).expect("json");
    let path = dir.join(format!(
        "refugium-approval-{}.json",
        finalize::sha256_hex(&bytes)
    ));
    std::fs::write(&path, bytes).expect("write the approval");
    path
}

/// The marker file the sitting of `approval` keeps under the state folder `state`
/// (`<state>/refugium/sittings/<approval digest>.marker`, spec 4.6).
pub fn approval_marker(approval: &Path, state: &Path) -> PathBuf {
    let name = approval.file_name().and_then(|n| n.to_str()).expect("name");
    let id = name
        .strip_prefix("refugium-approval-")
        .and_then(|n| n.strip_suffix(".json"))
        .expect("an approval's file name");
    state.join("refugium/sittings").join(format!("{id}.marker"))
}

/// Writes `lines` (one per line) as the marker of `approval` under `state`.
pub fn write_marker(approval: &Path, state: &Path, lines: &[&str]) {
    let m = approval_marker(approval, state);
    std::fs::create_dir_all(m.parent().expect("parent")).expect("marker folder");
    std::fs::write(&m, format!("{}\n", lines.join("\n"))).expect("marker");
}

/// The PD-7 seam: a folder under `CARGO_TARGET_TMPDIR` holding a hard link of the binary, the
/// `mr-finalize-sitting` relay and the two FIFOs, with the reference finalizer's thread.
pub struct Seam {
    dir: PathBuf,
    fin: Option<finalize::Finalizer>,
}

/// `sit` on the approval at `approval` beside the PD-7 seam, on a pty (the approval route
/// refuses a line terminal); the hand-back is `<rt>/hb`.
pub fn approval_pty_at(rt: &RuntimeDir, approval: &Path) -> (Seam, Pty) {
    let seam = seam();
    let hb = rt.0.join("hb");
    let p = Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    (seam, p)
}

/// [`approval_pty_at`] with `extra` arguments after the hand-back's.
pub fn approval_pty_args(rt: &RuntimeDir, approval: &Path, extra: &[&str]) -> (Seam, Pty) {
    let seam = seam();
    let hb = rt.0.join("hb");
    let mut args = vec![
        "sit",
        "--plan",
        approval.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ];
    args.extend_from_slice(extra);
    let p = Pty::start(&seam.bin(), &args, &Opts::wrapped(&rt.0));
    (seam, p)
}

/// [`approval_pty`] with `--best-effort-memory` (FIX_walk_qr3_backups_1212 §W9: SI-PHOTO is offered
/// at the host's 8 MiB memlock only in best-effort mode).
pub fn approval_pty_best_effort(name: &str) -> (RuntimeDir, Seam, Pty) {
    let rt = RuntimeDir::new();
    let approval = approval_fixture(name, &rt.0);
    let (seam, p) = approval_pty_args(&rt, &approval, &["--best-effort-memory"]);
    (rt, seam, p)
}

/// [`approval_pty_at`] on an approval made from the fixture `name`.
pub fn approval_pty(name: &str) -> (RuntimeDir, Seam, Pty) {
    let rt = RuntimeDir::new();
    let approval = approval_fixture(name, &rt.0);
    let (seam, p) = approval_pty_at(&rt, &approval);
    (rt, seam, p)
}

/// [`approval_pty`] with a finalizer whose every answer goes through `mutate`.
pub fn approval_pty_mutating(name: &str, mutate: finalize::Mutate) -> (RuntimeDir, Seam, Pty) {
    let rt = RuntimeDir::new();
    let approval = approval_fixture(name, &rt.0);
    let seam = seam_with(Some(mutate));
    let hb = rt.0.join("hb");
    let p = Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &Opts::wrapped(&rt.0),
    );
    (rt, seam, p)
}

/// Makes a [`Seam`] whose finalizer answers as the reference finalizer.
pub fn seam() -> Seam {
    seam_with(None)
}

/// [`seam`] with `mutate` over every computed response.
pub fn seam_with(mutate: Option<finalize::Mutate>) -> Seam {
    // The trial's hand-back (E-SIT-91) is answered as it is: `mutate` is for the sitting's own.
    seam_from(mutate, 2)
}

/// [`seam_with`], whose `mutate` changes the answer to the trial's hand-back too.
pub fn seam_with_trial(mutate: finalize::Mutate) -> Seam {
    seam_from(Some(mutate), 1)
}

fn seam_from(mutate: Option<finalize::Mutate>, from: u32) -> Seam {
    use std::os::unix::fs::PermissionsExt;
    let dir = fresh_workspace(Path::new(env!("CARGO_TARGET_TMPDIR")), "seam-");
    let bin = dir.join("mr-sitting");
    if std::fs::hard_link(sitting_bin(), &bin).is_err() {
        std::fs::copy(sitting_bin(), &bin).expect("copy the binary");
    }
    let relay = dir.join("mr-finalize-sitting");
    let d = dir.to_str().expect("utf-8");
    std::fs::write(
        &relay,
        format!("#!/bin/sh\n/bin/cat > \"{d}/req\"\nexec /bin/cat \"{d}/resp\"\n"),
    )
    .expect("write the relay");
    std::fs::set_permissions(&relay, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let fin = Some(finalize::Finalizer::serve(&dir, mutate, from));
    Seam { dir, fin }
}

impl Seam {
    /// The linked `mr-sitting` binary.
    pub fn bin(&self) -> PathBuf {
        self.dir.join("mr-sitting")
    }
    /// The seam's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Seam {
    fn drop(&mut self) {
        if let Some(mut f) = self.fin.take() {
            f.stop();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The approval route runs on a terminal only (line mode is refused, exit 8), so the full-run
/// rows are pty rows. `plan-km.txt` (two brought 24-word seeds, K for Dave the creator and B for
/// Erin the heir) answered from SI-SKIP to the first screen of SI-7: `skip` is true to take the
/// SI-SKIP, `pass_k` is the passphrase typed for seed K ("" for none).
pub fn km_to_backups(p: &mut Pty, skip: bool, pass_k: &str) {
    let has = |r: &[String], n: &str| r.join(" ").contains(n);
    p.wait_body("SI-SKIP", |r| has(r, "test sitting"));
    p.send(if skip { "skip\r" } else { "\r" });
    p.wait_body("SI-2", |r| {
        has(
            r,
            if skip {
                "Approval SHA-256"
            } else {
                "no seed has been made yet"
            },
        )
    });
    p.send("\r");
    p.wait_body("the brought seed's words", |r| has(r, "Seed words or ms1"));
    p.send(&format!("{}\r", k_words()));
    p.send("\r");
    p.wait_body("the letter line", |r| has(r, "its letter is K"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "passphrase"));
    if !pass_k.is_empty() {
        p.settle();
        p.send("y");
        p.wait_body("the passphrase line", |r| {
            has(r, "Type your seed passphrase now")
        });
    }
    p.send(&format!("{pass_k}\r"));
    if !pass_k.is_empty() {
        p.wait_body("the confirmation", |r| has(r, "the same passphrase again:"));
        p.send(&format!("{pass_k}\r"));
    }
    p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("the second seed", |r| has(r, "Letters already used: K"));
    p.send(&format!("{}\r", b_words()));
    p.send("\r");
    p.wait_body("the letter line", |r| has(r, "its letter is B"));
    p.send("\r");
    p.wait_body("the passphrase", |r| has(r, "passphrase"));
    p.send("\r");
    p.wait_body("SI-FP", |r| has(r, "Is this the right seed?"));
    p.send("y\r");
    p.wait_body("the hold after SI-FP", |r| has(r, "press Enter to go on"));
    p.send("\r");
    p.wait_body("SI-5", |r| has(r, "Press Enter to check the wallet."));
    p.send("\r");
    p.wait_body("SI-6", |r| has(r, "Wallet check passed"));
    p.send("\r");
}

/// `plan-km.txt` from the start to SI-PHOTO's question (no skip; the backups are all read back).
pub fn to_si_photo(p: &mut Pty, pass_k: &str) {
    km_to_backups(p, false, pass_k);
    // FIX_walk_qr3_backups_1212 §W9: at a default 8 MiB memlock SI-PHOTO is withheld (ST-HARD-18);
    // both screens take Enter to go on.
    drive_backups_any(
        p,
        pass_k,
        &[
            "Type sheet to make it",
            "The recovery sheet is not offered on this computer",
        ],
    );
}

/// Presses Enter until the body shows `until` (bounded: 40 presses, each after the screen settles).
pub fn enter_until(p: &mut Pty, until: &str) {
    for _ in 0..40 {
        p.settle();
        if p.term().body().join(" ").contains(until) {
            return;
        }
        p.send("\r");
    }
    panic!("{until:?} never showed:\n{}", p.term().body().join("\n"));
}

/// Every file under `dir`, as paths relative to it.
pub fn files_under(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(at) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.push(p.strip_prefix(base).expect("under").display().to_string());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The delivered result file under `dir` (`refugium-result-<id>.json`, not the workspace copy).
pub fn delivered_result(dir: &Path) -> Option<serde_json::Value> {
    let f = std::fs::read_dir(dir).ok()?.flatten().find(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        n.starts_with("refugium-result-") && n.ends_with(".json")
    })?;
    serde_json::from_slice(&std::fs::read(f.path()).ok()?).ok()
}

/// The delivered receipt's item labelled `label` (architect-bw-mr2a-cont-1210 Q4 I-2: `verified` in a
/// route-2 hand-back is always no, so a read-back is checked in the receipt): panics if the run
/// delivered nothing or has no such item.
pub fn receipt_item(rt: &RuntimeDir, label: &str) -> serde_json::Value {
    let res = delivered_result(&rt.0).expect("a delivered result");
    res["receipt"]["items"]
        .as_array()
        .expect("receipt items")
        .iter()
        .find(|i| i["label"] == label)
        .unwrap_or_else(|| panic!("no receipt item {label:?}: {}", res["receipt"]))
        .clone()
}

// Section 4.4: the inventory is a prefix of the receipt, before optional items.
fn inventory_matches_receipt(result: &serde_json::Value) -> bool {
    use sha2::{Digest, Sha256};
    let core = &result["core"];
    let receipt = &result["receipt"];
    let inventory = core["inventory"].as_str().expect("inventory");
    let decoded: serde_json::Value = serde_json::from_str(inventory).expect("inventory JSON");
    let required = decoded[1].as_array().expect("items");
    let items = receipt["items"].as_array().expect("receipt items");
    let digest = |s: &str| format!("{:x}", Sha256::digest(s.as_bytes()));
    receipt["core_sha256"] == digest(&core.to_string())
        && receipt["inventory_sha256"] == digest(inventory)
        && items.len() >= required.len()
        && required
            .iter()
            .zip(items)
            .enumerate()
            .all(|(i, (source, item))| {
                item["index"] == i && item["kit"] == source[0] && item["label"] == source[1]
            })
}

#[test]
fn harness_inventory_needs_the_last_required_item() {
    let mut result: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/receipt-v1.golden.json")).unwrap();
    assert!(inventory_matches_receipt(&result));
    let required: serde_json::Value =
        serde_json::from_str(result["core"]["inventory"].as_str().unwrap()).unwrap();
    result["receipt"]["items"]
        .as_array_mut()
        .unwrap()
        .remove(required[1].as_array().unwrap().len() - 1);
    assert!(!inventory_matches_receipt(&result));
}

/// Asserts the delivered receipt is not a test-network skip and its item `label` is `verified` with
/// at least one copy.
pub fn assert_read_back(rt: &RuntimeDir, label: &str) {
    let res = delivered_result(&rt.0).expect("a delivered result");
    assert_eq!(
        res["receipt"]["test_network_skip"],
        serde_json::json!(false)
    );
    assert!(inventory_matches_receipt(&res));
    let it = receipt_item(rt, label);
    assert_eq!(it["state"], "verified", "{it}");
    assert!(!it["copies"].as_array().expect("copies").is_empty(), "{it}");
}

/// The approval file the fixture made in `dir`.
pub fn approval_in(dir: &Path) -> PathBuf {
    std::fs::read_dir(dir)
        .expect("read the folder")
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("refugium-approval-"))
        })
        .expect("an approval file")
}

/// Drives SI-7 from its list screen until the body shows `until`: the md1 question and every form
/// question are answered with Enter (md1 no, paper), each paper copy is read back (secret items
/// typed from `k_words` and `b_words` with `pass_k` for seed K, public items from the screen's own
/// string), and the sealed bag is answered `sealed`. Every wait is bounded (settle: 10 s at most
/// per step, 80 steps).
pub fn drive_backups(p: &mut Pty, pass_k: &str, until: &str) {
    drive_backups_any(p, pass_k, &[until]);
}

/// [`drive_backups`] until the body shows any of `untils`.
pub fn drive_backups_any(p: &mut Pty, pass_k: &str, untils: &[&str]) {
    for _ in 0..400 {
        p.settle();
        let b = p.term().body().join("\n");
        if untils.iter().any(|u| b.contains(u)) {
            return;
        }
        if b.trim().is_empty() {
            continue;
        }
        if b.contains("█▀▀▀▀▀█") {
            // The KIT BACKUP viewer of a public hand copy (its pty body is only the QR): Esc closes it.
            p.send("\x1b");
        } else if b.contains("sealed when the bag") {
            p.send("sealed\r");
        } else if b.contains("Also make the (0, 0) md1 card")
            || b.contains("Paper or steel?")
            || b.contains("Type print to print them")
        {
            p.send("\r");
        } else if b.contains("written correctly? y = yes") {
            p.send("y\r");
        } else if b.contains("its passphrase") && !b.contains("P: print this backup") {
            // (§W5: the record screen's secret line names "its passphrase" too; P there prints.)
            let pw = if b.contains("Seed K") { pass_k } else { "" };
            p.send(&format!("{pw}\r"));
        } else if b.contains("type it from the paper")
            || b.contains("Scan its ms1 or CompactSeedQR")
        {
            let w = if b.contains("seed K") || b.contains("SEED K") {
                k_words()
            } else {
                b_words()
            };
            p.send(&format!("{w}\r"));
            p.send("\r");
        } else if b.contains("Press Enter when the backup is done") && !b.contains("type or scan") {
            p.send("\r");
        } else if b.contains("P: print this backup") {
            // §W5: the record screen after a print wraps its printed-page line inside "Press Enter";
            // Enter goes on with the copy.
            p.send("\r");
        } else if b.contains("type or scan the strings") {
            let flat: String = b.split_whitespace().collect();
            let a = flat.find("now:").map(|i| i + 4);
            let e = flat.find(".PressEnter");
            let (Some(a), Some(e)) = (a, e) else {
                panic!("no string to type on the screen:\n{b}");
            };
            p.send(&format!("{}\r", &flat[a..e]));
        } else if b.contains("press Enter to go on") || b.contains("is checked: it matches") {
            p.send("\r");
        } else {
            panic!("the backups are stuck on:\n{b:?}");
        }
    }
    panic!(
        "SI-7 did not reach {untils:?}:\n{}",
        p.term().body().join("\n")
    );
}

/// The approval analogue of [`sit_plan`] (PD-2 as amended by `architect-mr1-1209.md` ruling 1): `sit`
/// on an approval made from `name` on a pty, beside its finalizer relay, in the wrapper. `prefix`
/// is typed first (the network answers the pre-TUI prompts read); then, unless the run has
/// ended, [`drive::approval_drive`] answers the rest. `Sat::hb` is `<runtime>/hb`, written after
/// the run from the delivered result's `core.handback` (the approval route delivers no file of
/// that name); `run.err` is the pre-TUI text, then the rows of the last screen.
pub fn sit_approval(name: &str, prefix: &str) -> Sat {
    let rt = RuntimeDir::new();
    let (hb, run) = sit_approval_in(
        &rt,
        name,
        prefix,
        &drive::approval_drive(name),
        &Opts::wrapped(&rt.0),
    );
    Sat { rt, hb, run }
}

/// [`sit_approval_with`] under `prlimit --memlock=8388608` (FIX_walk_qr3_backups_1212 §W9: SI-PHOTO's
/// ST-HARD-18 whatever the host's own limit).
pub fn sit_approval_8m(name: &str, d: &drive::Drive) -> Sat {
    let rt = RuntimeDir::new();
    let mut o = Opts::wrapped(&rt.0);
    o.memlock_8m = true;
    let (hb, run) = sit_approval_in(&rt, name, "", d, &o);
    Sat { rt, hb, run }
}

/// [`sit_approval`] with the answers `d` (the passphrase of a root is `d.pass`'s `'0'`).
pub fn sit_approval_with(name: &str, d: &drive::Drive) -> Sat {
    let rt = RuntimeDir::new();
    let (hb, run) = sit_approval_in(&rt, name, "", d, &Opts::wrapped(&rt.0));
    Sat { rt, hb, run }
}

/// [`sit_approval`] in `rt` with `opts` (the net rows run unwrapped) and the answers `d`: the
/// hand-back's path and the run.
pub fn sit_approval_in(
    rt: &RuntimeDir,
    name: &str,
    prefix: &str,
    d: &drive::Drive,
    opts: &Opts<'_>,
) -> (PathBuf, Run) {
    sit_approval_run(rt, name, &[], Road::Once, prefix, d, opts)
}

#[derive(PartialEq)]
enum Road {
    /// One sitting, to its end.
    Once,
    /// The holder stops it at `d`'s last screen.
    Stop,
    /// A second sitting after a stopped one.
    Again,
}

/// [`sit_approval_in`] stopped by the holder: `d` ends at its `until` screen, which is kept in the
/// run; then Ctrl-C and `y`.
pub fn sit_approval_stop_in(
    rt: &RuntimeDir,
    name: &str,
    d: &drive::Drive,
    opts: &Opts<'_>,
) -> (PathBuf, Run) {
    sit_approval_run(rt, name, &[], Road::Stop, "", d, opts)
}

/// [`sit_approval_in`] a second time in the same `rt` after a stopped sitting: the same plan and
/// hand-back path, with `flags` after `sit`, and Enter at the unfinished-sitting screen.
pub fn sit_approval_again_in(
    rt: &RuntimeDir,
    name: &str,
    flags: &[&str],
    d: &drive::Drive,
    opts: &Opts<'_>,
) -> (PathBuf, Run) {
    sit_approval_run(rt, name, flags, Road::Again, "", d, opts)
}

fn sit_approval_run(
    rt: &RuntimeDir,
    name: &str,
    flags: &[&str],
    road: Road,
    prefix: &str,
    d: &drive::Drive,
    opts: &Opts<'_>,
) -> (PathBuf, Run) {
    let hb = rt.0.join("hb");
    let approval = approval_fixture(name, &rt.0);
    let seam = seam();
    let mut argv = vec!["sit"];
    argv.extend_from_slice(flags);
    argv.extend_from_slice(&[
        "--plan",
        approval.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ]);
    let mut p = Pty::start(&seam.bin(), &argv, opts);
    if road == Road::Again {
        p.wait_for("Press Enter to go on.");
        p.send("\r");
    }
    let typed = p.type_lines(prefix);
    let mut bodies = if p.wait_tui_or_end() {
        drive::drive(&mut p, d)
    } else {
        Vec::new()
    };
    if road == Road::Stop {
        bodies.push(p.term_last().body());
        p.send("\u{3}");
        p.settle();
        p.send("y");
    }
    let code = p.finish();
    let run = drive::run_of(&p, code, &bodies, &typed);
    if let Some(core) = delivered_result(&rt.0).map(|r| r["core"].clone()) {
        if let Some(h) = core["handback"].as_str() {
            std::fs::write(&hb, h).expect("write the hand-back");
        }
    }
    drop(seam);
    (hb, run)
}

/// SI-STOP-A (spec 3.2): the stop before the wallet was finalized, on the approval route.
pub const SI_STOP_A: &str = "mr-sitting: the sitting stopped before the wallet was finalized: the seeds and passphrases are wiped from mr-sitting's memory, nothing is kept, and no backup was made yet. Run the sitting again from the same approval (new draws make new seeds)";

/// SI-STOP-B (spec 3.2): the stop after the wallet was finalized and before every backup was checked.
pub const SI_STOP_B: &str = "mr-sitting: the sitting stopped before every backup was checked: the wallet it finalized is not delivered and is never used. The seeds and passphrases are wiped from mr-sitting's memory. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. Then run the sitting again from the same approval (new draws make new seeds)";

/// SI-STOP-C (spec 3.2): the stop after the wallet was delivered.
pub const SI_STOP_C: &str = "mr-sitting: the sitting stopped after the wallet was delivered: keep every backup made in it. The seeds and passphrases are wiped from mr-sitting's memory";
/// SI-Q-B (architect-bw-mr2b-quit-custody-1211 Q1): the route-2 quit question after SI-5 and
/// before SI-9 delivered, with no check running and no `<device>`.
pub const SI_Q_B: &str = "quit the sitting? The wallet it finalized is not delivered and is never used: mr-sitting wipes the seeds and passphrases from its memory. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup.";
/// SI-Q-C (same ruling): the route-2 quit question once the result is saved (SI-9).
pub const SI_Q_C: &str = "quit the sitting? The wallet was delivered: keep every backup made in this sitting; mr-sitting wipes the seeds and passphrases from its memory.";

/// `r.err` as one line of single-spaced words: a TUI body wraps text, so a prompt is found whole
/// in this form.
pub fn flat_err(r: &Run) -> String {
    r.err.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether each text of `want` (single-spaced) is in `r.err`, flattened, each after the end of the
/// one before it (repeats of a screen's text are fine). Err: the first text not found in order.
pub fn flat_in_order<'a>(r: &Run, want: &'a [String]) -> Result<(), &'a str> {
    let hay = flat_err(r);
    let mut from = 0;
    for w in want {
        let w1 = w.split_whitespace().collect::<Vec<_>>().join(" ");
        match hay[from..].find(&w1) {
            Some(i) => from += i + w1.len(),
            None => return Err(w.as_str()),
        }
    }
    Ok(())
}

/// ST-END-19: the last line every end report prints (E-SIT-70).
pub const ST_END_19: &str = "The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.";

/// The end text before ST-END-19: asserts `lines` end with ST-END-19, returns the line before it.
pub fn before_19(lines: &[String]) -> Option<&str> {
    assert_eq!(
        lines.last().map(String::as_str),
        Some(ST_END_19),
        "ST-END-19 is not last: {lines:?}"
    );
    lines.len().checked_sub(2).map(|i| lines[i].as_str())
}

/// §T15.1's ST-END-02 with no skipped plate: `next` is its `<next>` (`NEXT_PASSED`,
/// `NEXT_SKIPPED`, or the failed one).
pub fn st_end_02(next: &str) -> String {
    format!(
        "session over: the seeds and passphrases are wiped from mr-sitting's memory. Next, in order: (1) {next}; (2) keep every plate (steel or paper) that passed its check, each in its own safe place; (3) only once the wallet check has passed, destroy every other copy of words or of an ms1 string (a note, a print, a photo; not a plate), and every plate engraved again after a failed check; (4) destroy the paper with the plates password. mr-sitting glossary explains each term"
    )
}

/// [`st_end_02`] after a sitting that registered a plates file (a SeedHammer payload was written).
pub fn st_end_02_plates(next: &str) -> String {
    st_end_02(next).replacen(
        "mr-sitting's memory. Next",
        "mr-sitting's memory, and the plates file is deleted. Next",
        1,
    )
}

/// ST-END-02's `<next>` for a skipped wallet check.
pub const NEXT_SKIPPED: &str = "in mr-gui, finish the wallet card (its mr1 strings) and run the wallet check before any deposit, as mr-gui lists it";

/// §T15.1's ST-END-04 for the hand-back at `hb`, with no I9 at the closing-out path.
pub fn st_end_04_no_check(hb: &str) -> String {
    format!(
        "mr-sitting: the sitting stopped after the hand-back was written: the hand-back {hb} is kept (take it to mr-gui to make the wallet card, its mr1 strings), and the seeds and passphrases are wiped from mr-sitting's memory; the wallet check was not run: run it before any deposit, as mr-gui lists it"
    )
}
