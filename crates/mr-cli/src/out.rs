//! The one writer (review M13a r4 r4-i-1; r5): every byte `mr` writes to
//! stdout or stderr goes through [`Sink`]. No other file of the CLI names
//! a standard stream or a printing macro (the row
//! `m13a_fold_r5_single_writer_source_scan` checks it).
//!
//! The writer prints what it is given. What keeps a secret off the
//! output is how each message is built (the allowlist, errata E47; review
//! M13a r5): a text the user supplied is quoted only when it parsed as a
//! public typed value (a card string, an xpub, a fingerprint, a path, a
//! number, a verb, a flag name, a row operation, a language name, one of
//! clap's possible values, a checked role or device name, or a template
//! printed from its parsed form); anything else is named by its flag and
//! position. The report's own lines are never examined. The exceptions,
//! and the only ones, that print text derived from a secret input:
//! - the seed-print channel ([`Sink::secret_line`], written by
//!   `Report::write` alone: spec §5c's "seed n read as" lines, a seed's
//!   word 1 and the hot child's words, all on stderr; a line it cannot
//!   deliver is a write error, errata E112);
//! - the `--word1` refusal's nearest list words (spec §5c, E29), marked by
//!   `Failure::keep`, set in one place;
//! - a role or device name that passed `common::label_secret` where it is
//!   taken.

/// The first stdout write error other than a closed pipe, or the first
/// seed-print line that stderr did not take (a closed pipe included, errata
/// E112) (review M11 r2 N-I-2): `main` then exits 32 (errata E105; was 1) with "mr: cannot write the output: …".
pub static WRITE_ERROR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The program that prints the write-error line (FIX stdio contract D3,
/// §6j J7); `None` is `mr`.
static PROGRAM: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Sets the program name the write-error line carries (`mr-sitting` calls it
/// first in its `main`); the first call wins.
pub fn set_program(name: &'static str) {
    let _ = PROGRAM.set(name);
}

/// The program name of the write-error line: what [`set_program`] set, else
/// `mr`.
pub fn program() -> &'static str {
    PROGRAM.get().copied().unwrap_or("mr")
}

/// A standard stream that stops writing once a write fails, instead of
/// panicking as `println!` does (review M11 n-5). A closed pipe (`mr … |
/// head -1`, `ErrorKind::BrokenPipe`) only stops the output; any other
/// stdout error (a full disk) is kept in [`WRITE_ERROR`], so the run fails
/// (r2 N-I-2); so is a seed-print line that stderr does not take (errata
/// E112).
pub struct Sink {
    out: Box<dyn std::io::Write>,
    closed: bool,
    stdout: bool,
}

impl Sink {
    /// Stdout.
    pub fn stdout() -> Sink {
        Sink {
            out: Box::new(std::io::stdout()),
            closed: false,
            stdout: true,
        }
    }

    /// Stderr.
    pub fn stderr() -> Sink {
        Sink {
            out: Box::new(std::io::stderr()),
            closed: false,
            stdout: false,
        }
    }

    fn raw(&mut self, t: &str) {
        self.raw_as(t, false);
    }

    /// `secret`: the text is part of a seed-print line, so a failed write is
    /// a write error whatever its kind, and an unwritable stderr counts.
    fn raw_as(&mut self, t: &str, secret: bool) {
        if self.closed {
            return;
        }
        let r = match unwritable(if self.stdout { 1 } else { 2 }).filter(|_| self.stdout || secret)
        {
            Some(e) => Err(e),
            None => self.out.write_all(t.as_bytes()).and_then(|()| {
                if self.stdout {
                    self.out.flush()
                } else {
                    Ok(())
                }
            }),
        };
        if let Err(e) = r {
            self.closed = true;
            if secret || (self.stdout && e.kind() != std::io::ErrorKind::BrokenPipe) {
                let _ = WRITE_ERROR.set(e.to_string());
            }
        }
    }

    /// Writes text.
    pub fn text(&mut self, t: std::fmt::Arguments<'_>) {
        self.raw(&t.to_string());
    }

    /// Writes a line.
    pub fn line(&mut self, t: std::fmt::Arguments<'_>) {
        self.text(format_args!("{t}\n"));
    }

    /// Writes a line of the seed-print channel: **the one channel** that
    /// prints a seed's words (spec §5c: "seed n read as" lines, a seed's
    /// word 1, the hot child's words; stderr only). The line is written
    /// from its borrowed text and then `"\n"`, as two writes: no `String`
    /// copy of it is built (errata E112, cli-4). Returns whether both
    /// writes landed; a failure is a write error ([`WRITE_ERROR`]).
    pub fn secret_line(&mut self, t: &str) -> bool {
        debug_assert!(!self.stdout, "the seed-print channel is stderr");
        self.raw_as(t, true);
        self.raw_as("\n", true);
        !self.closed
    }
}

/// Whether fd 1 was closed at exec ([`probe_std_fds`]).
#[cfg(unix)]
static STDOUT_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether fd 2 was closed at exec ([`probe_std_fds`]).
#[cfg(unix)]
static STDERR_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A closed fd 0, 1 or 2 at exec (`mr … >&-`). std's runtime opens
/// `/dev/null` read-write on each closed standard fd before `main`, so by
/// `main` a closed stdout looks like a writable one and its output is lost
/// at exit 0. Each binary runs this earlier, from its initializer list
/// (`main.rs`'s `PROBE`): it records a closed fd 1 and plugs each closed fd
/// with `/dev/null` itself (the lowest free fd, so it lands on that number
/// and stays open for the whole run), so no file the run opens later (an
/// `--out` file) can become stdout. A stdout write then fails the run (see
/// `unwritable`); a run that writes nothing to stdout is not touched. The
/// same probe as ms-cli's and mt-cli's. Not unix: nothing.
pub extern "C" fn probe_std_fds() {
    #[cfg(unix)]
    for fd in 0..=2 {
        // SAFETY: fcntl(F_GETFD), open() of a NUL-terminated literal and
        // close() of the fd just opened take no other pointer; a bad fd or
        // a failed open returns -1.
        unsafe {
            if libc::fcntl(fd, libc::F_GETFD) != -1
                || std::io::Error::last_os_error().raw_os_error() != Some(libc::EBADF)
            {
                continue;
            }
            if fd == 1 {
                STDOUT_CLOSED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if fd == 2 {
                STDERR_CLOSED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let n = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
            if n >= 0 && n != fd {
                libc::close(n);
            }
        }
    }
}

/// std's stdout and stderr report EBADF as a successful write, so an fd
/// (1 or 2) that cannot write (opened read-only, `1</dev/null`, with Linux's
/// access mode 3, or closed at exec, `>&-`, see [`probe_std_fds`]) would lose
/// the output and exit 0. Checked once per fd, at the first stdout write
/// (clap's `--help` and `--version` go through [`Sink::stdout`] too) or the
/// first seed-print line on stderr: then EBADF is the write error, kept in
/// [`WRITE_ERROR`] like any other. A run that writes nothing there is not
/// touched. Not unix: `None`.
fn unwritable(fd: i32) -> Option<std::io::Error> {
    #[cfg(unix)]
    {
        static RO1: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        static RO2: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let ro = *(if fd == 1 { &RO1 } else { &RO2 }).get_or_init(|| {
            let closed = if fd == 1 {
                &STDOUT_CLOSED
            } else {
                &STDERR_CLOSED
            };
            if closed.load(std::sync::atomic::Ordering::Relaxed) {
                return true;
            }
            // SAFETY: fcntl(F_GETFL) takes no pointer; a bad fd returns -1.
            let fl = unsafe { libc::fcntl(fd, libc::F_GETFL) };
            fl >= 0 && !matches!(fl & libc::O_ACCMODE, libc::O_WRONLY | libc::O_RDWR)
        });
        ro.then(|| std::io::Error::from_raw_os_error(libc::EBADF))
    }
    // Windows: std turns only an invalid handle into a success, so a
    // read-only handle's error reaches the sink as written.
    #[cfg(not(unix))]
    {
        let _ = fd;
        None
    }
}

/// After a write to [`Sink::stdout`]: when it failed (other than a closed
/// pipe), prints "mr: cannot write the output: …" on stderr and returns
/// true; the caller then exits [`IO`] (errata E105). `finish` prints the same
/// line.
///
/// [`IO`]: crate::exit_codes::IO
pub fn write_failed() -> bool {
    match WRITE_ERROR.get() {
        Some(e) => {
            Sink::stderr().line(format_args!("{}: cannot write the output: {e}", program()));
            true
        }
        None => false,
    }
}

/// Whether stdout is a terminal (errata E52, review r1 N-2: a missing-seat
/// line printed on stdout is not repeated on stderr then).
pub fn stdout_is_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}

/// Writes clap's `--help` or `--version` text on stdout (styled on a
/// terminal): static text, printed as it is (review M13a r5 r5-n-2).
pub fn help(e: &clap::Error) {
    use std::io::IsTerminal;
    let r = e.render();
    let t = if std::io::stdout().is_terminal() {
        r.ansi().to_string()
    } else {
        r.to_string()
    };
    Sink::stdout().text(format_args!("{t}"));
}

/// A path as one shell word (§6h, FIX stdio contract D7): `None` for a path
/// that is not UTF-8 or holds an ASCII control character or a backslash; a
/// leading `-` gets `./`; a path of letters, digits and `_./,:@+-` only
/// prints as it is; any other path is single-quoted, each `'` written
/// `'\''`. (An empty path is quoted, `''`.)
pub fn shell_word(path: &std::path::Path) -> Option<String> {
    let s = path.to_str()?;
    if s.chars().any(|c| c.is_ascii_control() || c == '\\') {
        return None;
    }
    let s = if s.starts_with('-') {
        format!("./{s}")
    } else {
        s.to_owned()
    };
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./,:@+-".contains(c));
    if plain {
        Some(s)
    } else {
        Some(format!("'{}'", s.replace('\'', "'\\''")))
    }
}

/// Writes a question on stderr, with no line end, and flushes it.
pub fn prompt(question: &str) {
    let mut e = Sink::stderr();
    e.text(format_args!("{question} "));
    let _ = e.out.flush();
}

/// The line a panic prints (review M13a r5 r5-n-1): a fixed text and the
/// source location, never the panic's payload, which may quote a value.
pub fn panic_line(file: &str, line: u32) -> String {
    format!("mr: internal error (a bug) at {file}:{line}; please report it")
}

/// What a panic prints (`main`'s panic hook): [`panic_line`] through the
/// writer, and nothing of the payload.
pub fn panic(info: &std::panic::PanicHookInfo<'_>) {
    let (file, line) = info.location().map_or(("?", 0), |l| (l.file(), l.line()));
    Sink::stderr().line(format_args!("{}", panic_line(file, line)));
}

#[cfg(test)]
mod tests {
    use super::shell_word;
    use std::path::Path;

    #[test]
    fn shell_word_follows_section_6h() {
        let w = |s: &str| shell_word(Path::new(s));
        assert_eq!(w("h.txt").as_deref(), Some("h.txt"));
        assert_eq!(
            w("dir/a_b-c.d,e:f@g+h").as_deref(),
            Some("dir/a_b-c.d,e:f@g+h")
        );
        assert_eq!(w("a b.txt").as_deref(), Some("'a b.txt'"));
        assert_eq!(w("it's").as_deref(), Some("'it'\\''s'"));
        assert_eq!(w("-h.txt").as_deref(), Some("./-h.txt"));
        assert_eq!(w("-a b").as_deref(), Some("'./-a b'"));
        assert_eq!(w("t\tb.txt"), None);
        assert_eq!(w("a\\b"), None);
        assert_eq!(w("a\u{7f}b"), None);
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let bad = Path::new(std::ffi::OsStr::from_bytes(b"a\xffb"));
            assert_eq!(shell_word(bad), None);
        }
    }
}
