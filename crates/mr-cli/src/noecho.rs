//! The terminal's echo off while a passphrase is typed (review M13a I-4;
//! spec §7: "the passphrase prompt (§5c), read from the terminal, keeps a
//! passphrase out of" the recorded places; §1a lists passphrases among the
//! secrets on no plate).
//!
//! [`Echo::stdin`] turns the echo off on a terminal stdin and back on when
//! dropped: on success, on a refusal and on a panic's unwind. A stdin that
//! is not a terminal (a pipe, a file, the tests) is left as it is; a
//! terminal whose echo cannot be turned off is warned about before the
//! question (review M13a r2 r2-m-4).
//!
//! On unix a signal that ends the run (interrupt, quit, hang-up,
//! terminate) restores the terminal first; a signal the parent left
//! ignored stays ignored (r2-m-3). A stop (Ctrl-Z) restores the terminal
//! while stopped, and a continue turns the echo off again (r2-n-1). On
//! Windows a Ctrl+C or Ctrl+Break restores the console mode, then the
//! default handler ends the run (r2-m-4).

/// The warning printed before the question when the echo cannot be
/// turned off.
const SHOWN: &str =
    "the terminal's echo cannot be turned off here: the passphrase will be shown as it is typed";

/// What became of stdin's echo.
pub enum Echo {
    /// Off until dropped.
    Off(Box<EchoOff>),
    /// Not a terminal: left as it is.
    NotTerminal,
    /// A terminal whose echo cannot be turned off (mintty on Windows; a
    /// terminal that refuses termios on unix): the answer is shown.
    Shown,
    /// Another live guard holds the echo: nothing may be asked. Not
    /// holder-reachable (no shipped verb holds two guards, so there is no
    /// spec text); both callers refuse it with exit 101 before they print
    /// anything, and no warning is printed for it.
    Held,
}

/// What `off` made of a request for the echo.
enum Taken<T> {
    /// The echo is off; the guard's state.
    Got(T),
    /// Another guard is live.
    Held,
    /// The terminal refused (or there is no console).
    Refused,
}

impl Echo {
    /// Turns the echo off when stdin is a terminal.
    pub fn stdin() -> Echo {
        if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            return Echo::NotTerminal;
        }
        match EchoOff::off() {
            Taken::Got(e) => Echo::Off(Box::new(e)),
            Taken::Held => Echo::Held,
            Taken::Refused => Echo::Shown,
        }
    }

    /// The warning to print before the question, if any.
    pub fn warning(&self) -> Option<String> {
        matches!(self, Echo::Shown).then(|| format!("warning: {SHOWN}"))
    }
}

/// The echo turned off on stdin, until dropped.
pub struct EchoOff {
    #[cfg(unix)]
    saved: sys::Saved,
    #[cfg(windows)]
    saved: (windows_sys::Win32::Foundation::HANDLE, u32),
}

impl EchoOff {
    #[cfg(unix)]
    fn off() -> Taken<EchoOff> {
        match sys::off() {
            Taken::Got(saved) => Taken::Got(EchoOff { saved }),
            Taken::Held => Taken::Held,
            Taken::Refused => Taken::Refused,
        }
    }

    #[cfg(windows)]
    fn off() -> Taken<EchoOff> {
        match win::off() {
            Taken::Got(saved) => Taken::Got(EchoOff { saved }),
            Taken::Held => Taken::Held,
            Taken::Refused => Taken::Refused,
        }
    }

    #[cfg(not(any(unix, windows)))]
    fn off() -> Taken<EchoOff> {
        Taken::Refused
    }
}

impl Drop for EchoOff {
    fn drop(&mut self) {
        #[cfg(unix)]
        sys::restore(&self.saved);
        #[cfg(windows)]
        win::restore(self.saved);
    }
}

#[cfg(windows)]
mod win {
    //! The console mode, and the control handler that restores it.

    use super::Taken;
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
    use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Console::{
        ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE, SetConsoleCtrlHandler,
        SetConsoleMode,
    };

    /// The handle and mode to restore, for the control handler.
    static HANDLE_SAVED: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
    static MODE_SAVED: AtomicU32 = AtomicU32::new(0);
    /// Whether a guard is live: taken by compare-exchange as the first
    /// step of [`off`], stored false on each return of `off` that gives no
    /// guard and as the last step of [`restore`] (errata E112, cli-5).
    static HELD: AtomicBool = AtomicBool::new(false);

    /// Ctrl+C, Ctrl+Break, a closed console: restores the mode, then
    /// returns FALSE so the next handler (the default one) ends the run.
    ///
    /// It restores unconditionally (review M13a r3 r3-n-2): it is
    /// registered only after the handle and mode are stored, and removed
    /// by [`restore`] (after its own `SetConsoleMode`) before they can be
    /// stored again, so a Ctrl+C at any point while it is registered
    /// leaves the echo on, one landing inside [`restore`] included. The
    /// handler runs on its own thread; setting the saved mode twice is
    /// harmless.
    unsafe extern "system" fn on_ctrl(_ctrl: u32) -> windows_sys::core::BOOL {
        // SAFETY: the handle and mode read in `off`, stored before this
        // handler was registered.
        unsafe {
            SetConsoleMode(
                HANDLE_SAVED.load(Ordering::SeqCst),
                MODE_SAVED.load(Ordering::SeqCst),
            );
        }
        0
    }

    /// Turns the echo off; returns the handle and the mode to restore, or
    /// `Held` when another guard is live.
    pub fn off() -> Taken<(HANDLE, u32)> {
        if HELD
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Taken::Held;
        }
        // SAFETY: console calls on the process's own stdin handle.
        unsafe {
            let h = GetStdHandle(STD_INPUT_HANDLE);
            if h.is_null() || h == INVALID_HANDLE_VALUE {
                HELD.store(false, Ordering::SeqCst);
                return Taken::Refused;
            }
            let mut mode: u32 = 0;
            if GetConsoleMode(h, &mut mode) == 0 {
                HELD.store(false, Ordering::SeqCst);
                return Taken::Refused;
            }
            HANDLE_SAVED.store(h, Ordering::SeqCst);
            MODE_SAVED.store(mode, Ordering::SeqCst);
            SetConsoleCtrlHandler(Some(on_ctrl), 1);
            if SetConsoleMode(h, mode & !ENABLE_ECHO_INPUT) == 0 {
                restore((h, mode));
                return Taken::Refused;
            }
            Taken::Got((h, mode))
        }
    }

    /// Restores the mode, then removes the control handler.
    pub fn restore((h, mode): (HANDLE, u32)) {
        // SAFETY: restoring the mode read from this handle.
        unsafe {
            SetConsoleMode(h, mode);
            SetConsoleCtrlHandler(Some(on_ctrl), 0);
        }
        HELD.store(false, Ordering::SeqCst);
    }
}

#[cfg(unix)]
mod sys {
    //! termios, and the signal handlers that restore it.

    use super::Taken;
    use std::cell::UnsafeCell;
    use std::mem::MaybeUninit;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A termios for the signal handlers.
    struct Shared(UnsafeCell<MaybeUninit<libc::termios>>);

    // SAFETY: written only in `off`, before the handlers that read it are
    // installed; they are removed in `restore` before it can be written
    // again.
    unsafe impl Sync for Shared {}

    /// The settings to restore.
    static SAVED: Shared = Shared(UnsafeCell::new(MaybeUninit::uninit()));
    /// Whether a guard is live (errata E112, cli-5): taken by
    /// compare-exchange as the first step of [`off`], stored false on each
    /// return of `off` that gives no guard and as the last step of
    /// [`restore`], after the replaced handlers are put back. Separate from
    /// `ACTIVE`, which keeps its signal-handler role and order: `restore`
    /// clears `ACTIVE` before its `tcsetattr`, so a lock on `ACTIVE` would
    /// let a second guard in while the first is still restoring.
    static HELD: AtomicBool = AtomicBool::new(false);
    /// The quiet settings, re-applied after a stop.
    static QUIET: Shared = Shared(UnsafeCell::new(MaybeUninit::uninit()));
    static ACTIVE: AtomicBool = AtomicBool::new(false);

    /// The signals handled: those whose default action ends the run, then
    /// the stop and the continue.
    const SIGNALS: [libc::c_int; 6] = [
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGHUP,
        libc::SIGTERM,
        libc::SIGTSTP,
        libc::SIGCONT,
    ];

    /// What [`restore`] needs: the settings, and each signal's previous
    /// action where a handler replaced it (`None`: the signal was ignored,
    /// and is left so).
    pub struct Saved {
        t: libc::termios,
        old: [Option<libc::sigaction>; 6],
    }

    /// Restores the terminal, then ends the run as the signal would have
    /// (async-signal-safe: `tcsetattr`, `signal` and `raise` only).
    ///
    /// It restores whatever `ACTIVE` says (review M13a r3 r3-n-2): it is
    /// installed only after SAVED is written and removed by [`restore`]
    /// before SAVED can be written again, so SAVED is always valid here,
    /// and a signal landing in [`restore`] after `ACTIVE` is cleared but
    /// before its `tcsetattr` still leaves the echo on. Restoring twice is
    /// harmless.
    extern "C" fn restore_and_reraise(sig: libc::c_int) {
        ACTIVE.store(false, Ordering::SeqCst);
        // SAFETY: SAVED is written before this handler is installed (see
        // above); then back to the default action, and the signal again.
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, (*SAVED.0.get()).as_ptr());
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// Ctrl-Z: restores the terminal, stops as the default action does,
    /// and on resuming turns the echo off again (async-signal-safe:
    /// `tcsetattr`, `sigaction`, `pthread_sigmask` and `raise` only).
    extern "C" fn stop(_sig: libc::c_int) {
        // SAFETY: SAVED and QUIET were written before this handler was
        // installed; the sigaction structs are this handler's own.
        unsafe {
            // Whatever ACTIVE says, as in `restore_and_reraise`: stopped
            // with the echo on, even inside `restore`.
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, (*SAVED.0.get()).as_ptr());
            let mut dfl: libc::sigaction = std::mem::zeroed();
            dfl.sa_sigaction = libc::SIG_DFL;
            libc::sigemptyset(&mut dfl.sa_mask);
            let mut mine: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGTSTP, &dfl, &mut mine);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGTSTP);
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
            // Stops here; returns once continued.
            libc::raise(libc::SIGTSTP);
            if ACTIVE.load(Ordering::SeqCst) {
                libc::sigaction(libc::SIGTSTP, &mine, std::ptr::null_mut());
                libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, (*QUIET.0.get()).as_ptr());
            }
        }
    }

    /// A continue after any stop (SIGSTOP included): the echo off again,
    /// whatever the shell set while the run was stopped.
    extern "C" fn resume(_sig: libc::c_int) {
        if ACTIVE.load(Ordering::SeqCst) {
            // SAFETY: QUIET was written before ACTIVE was set.
            unsafe {
                libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, (*QUIET.0.get()).as_ptr());
            }
        }
    }

    /// Turns the echo off; returns the settings to restore and the
    /// handlers replaced. `Refused` when the terminal refuses; `Held` when
    /// another guard is live: the lost compare-exchange on `HELD` decides
    /// that on its own, with no later re-read of any flag.
    pub fn off() -> Taken<Saved> {
        if HELD
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Taken::Held;
        }
        // SAFETY: termios and sigaction calls on stdin, with structs this
        // function owns.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut t) != 0 {
                HELD.store(false, Ordering::SeqCst);
                return Taken::Refused;
            }
            // No echo, not even of the newline; still read by lines.
            let mut quiet = t;
            quiet.c_lflag &= !(libc::ECHO | libc::ECHONL);
            quiet.c_lflag |= libc::ICANON;
            (*SAVED.0.get()).write(t);
            (*QUIET.0.get()).write(quiet);
            ACTIVE.store(true, Ordering::SeqCst);
            let mut old: [Option<libc::sigaction>; 6] = [None; 6];
            for (k, sig) in SIGNALS.iter().enumerate() {
                let mut prev: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(*sig, std::ptr::null(), &mut prev) != 0
                    || prev.sa_sigaction == libc::SIG_IGN
                {
                    // Ignored by the parent (`nohup`, a job started with
                    // SIGINT ignored): left ignored.
                    continue;
                }
                let handler: extern "C" fn(libc::c_int) = match *sig {
                    libc::SIGTSTP => stop,
                    libc::SIGCONT => resume,
                    _ => restore_and_reraise,
                };
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = handler as *const () as usize;
                libc::sigemptyset(&mut sa.sa_mask);
                if libc::sigaction(*sig, &sa, &mut prev) == 0 {
                    old[k] = Some(prev);
                }
            }
            let saved = Saved { t, old };
            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &quiet) != 0 {
                restore(&saved);
                return Taken::Refused;
            }
            Taken::Got(saved)
        }
    }

    /// Restores the settings, then the handlers replaced.
    ///
    /// The order matters (review M13a r3 r3-n-2). `ACTIVE` is cleared
    /// **before** the `tcsetattr`: a continue (SIGCONT) or the end of a
    /// stop (SIGTSTP) re-applies the quiet settings only while `ACTIVE` is
    /// set, so one landing at any point after the store cannot turn the
    /// echo off again behind the restore, and one landing before it is
    /// undone by the `tcsetattr` that follows. An ending signal
    /// (interrupt, quit, hang-up, terminate) at any point before its
    /// handler is removed restores the terminal itself, whatever `ACTIVE`
    /// says ([`restore_and_reraise`]); after the handlers are removed its
    /// default action ends a run whose terminal is already restored. `mr`
    /// takes these signals on its one thread, so a handler never runs
    /// alongside this function.
    pub fn restore(s: &Saved) {
        // SAFETY: as in `off`.
        unsafe {
            ACTIVE.store(false, Ordering::SeqCst);
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &s.t);
            for (k, sig) in SIGNALS.iter().enumerate() {
                if let Some(old) = &s.old[k] {
                    libc::sigaction(*sig, old, std::ptr::null_mut());
                }
            }
        }
        // Last: a new guard may be taken only after this one is fully gone.
        HELD.store(false, Ordering::SeqCst);
    }
}

/// A refused request (here: stdin is no terminal, so `tcgetattr` fails)
/// leaves no guard held: the next request is refused the same way, not
/// `Held` (FIX_mra1205_out item 3).
#[cfg(all(test, unix))]
mod held_tests {
    #[test]
    fn a_tcgetattr_failure_releases_held() {
        // SAFETY: fd 0 is closed, then /dev/null (read-only) takes the lowest
        // free descriptor, which is 0; tcgetattr then fails ENOTTY. Each
        // nextest test runs in its own process.
        unsafe {
            libc::close(0);
            let n = libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY);
            assert_eq!(n, 0);
        }
        for i in 0..2 {
            assert!(
                matches!(super::EchoOff::off(), super::Taken::Refused),
                "request {i} was not Refused"
            );
        }
    }
}
