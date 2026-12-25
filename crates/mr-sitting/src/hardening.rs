//! Hardening (spec §3.3 step 4, E-SIT-48): no core dump, not dumpable,
//! memory locked, after the refusals that read no secret and before the
//! first that can. A failure prints ST-HARD-01 once; on a test network the
//! run goes on, on `main` the holder's consent comes first (E-SIT-47,
//! ST-HARD-12 at the start, ST-HARD-13 after the valve).

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// E-OS-1.2. CLI flags express a request only, never an override of the image.
static REQUESTED: AtomicBool = AtomicBool::new(false);
static STRICT: AtomicBool = AtomicBool::new(false);

/// Record the flag. Step 4 applies it only if the image permits it.
pub fn request_best_effort() {
    REQUESTED.store(true, Ordering::SeqCst);
}

/// Whether step 4 requires whole-process locking for this run.
pub fn strict() -> bool {
    STRICT.load(Ordering::SeqCst)
}

fn strict_marker(result: io::Result<()>) -> bool {
    !matches!(result, Err(e) if e.raw_os_error() == Some(libc::ENOENT))
}

/// Whether the marker at `path` makes the run strict: a `stat` of it, read by [`strict_marker`]
/// (a directory, or a path under an unreadable parent, counts as present).
fn marker_present(path: &std::path::Path) -> bool {
    strict_marker(std::fs::metadata(path).map(|_| ()))
}

/// A test seam: step 4's mode choice.
#[cfg(test)]
pub fn select_memory_mode_for_test(on_stick: bool) {
    select_memory_mode(on_stick);
}

/// ST-HARD-10, advisory only. It does not indicate a failed protection.
pub const ST_HARD_10: &str = "warning: --best-effort-memory has no effect on the mr-sitting-stick: mr-sitting's memory stays locked in RAM here";

fn select_memory_mode(on_stick: bool) {
    STRICT.store(on_stick, Ordering::SeqCst);
    if on_stick {
        crate::wipe::refresh_emergency();
        if REQUESTED.load(Ordering::SeqCst) {
            show_or_keep(ST_HARD_10.to_owned());
        }
    } else if REQUESTED.load(Ordering::SeqCst) {
        crate::valve::set_best_effort();
    }
}

fn lock_flags() -> libc::c_int {
    libc::MCL_CURRENT | libc::MCL_FUTURE
}

/// The three steps, each `Ok` or the OS error; a test passes its own.
pub struct Steps<'a> {
    /// `setrlimit(RLIMIT_CORE, 0)`.
    pub core: &'a dyn Fn() -> io::Result<()>,
    /// `prctl(PR_SET_DUMPABLE, 0)`.
    pub dumpable: &'a dyn Fn() -> io::Result<()>,
    /// `lock_writable` (W1b): `mlock2` of every private writable mapping, then
    /// `mlockall(MCL_FUTURE | MCL_ONFAULT)`.
    pub mlock: &'a dyn Fn() -> io::Result<()>,
}

/// One hardening step: `Ok` or the OS error.
type Step<'a> = &'a dyn Fn() -> io::Result<()>;

/// ST-HARD-01's end: the next step (E-SIT-47).
pub const NEXT: &str = "For real funds, use the mr-sitting-stick on an offline computer.";

/// Runs `steps`; each failure writes ST-HARD-01 to `err`. `true` when no
/// step failed.
pub fn harden_with(steps: &Steps<'_>, err: &mut dyn Write) -> bool {
    harden_deferring(steps, err, false)
}

/// ST-HARD-01's `lock its memory in RAM` risk words.
const LOCK_RISK: &str =
    "this computer can write the seeds in mr-sitting's memory to its disk (swap)";

/// ST-HARD-01 for the failed memory lock, `e` the OS error as it prints.
fn lock_warning(e: &str) -> String {
    format!("warning: could not lock its memory in RAM ({e}): {LOCK_RISK}. {NEXT}")
}

/// The failed initial lock's OS error, held back in default mode: the policy of §3.3 step 4
/// (E-SIT-71) says which text it gets (ST-HARD-05, ST-HARD-09 or ST-HARD-01).
static LOCK_ERR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// As [`harden_with`]; with `defer_lock` a failed lock step prints nothing (its error is kept for
/// [`memory_policy`]) and the run is still not protected.
fn harden_deferring(steps: &Steps<'_>, err: &mut dyn Write, defer_lock: bool) -> bool {
    // ST-HARD-01's `<what>` and `<risk>` (E-SIT-47).
    let all: [(&str, &str, Step<'_>); 3] = [
        (
            "turn core dumps off",
            "if mr-sitting crashes, this computer can write its memory, seeds included, to a file on its disk",
            steps.core,
        ),
        (
            "mark this process undumpable",
            "other programs of this user can read the seeds in mr-sitting's memory",
            steps.dumpable,
        ),
        ("lock its memory in RAM", LOCK_RISK, steps.mlock),
    ];
    let mut protected = true;
    for (what, risk, step) in all {
        if let Err(e) = step() {
            protected = false;
            if defer_lock && what == "lock its memory in RAM" {
                if let Ok(mut k) = LOCK_ERR.lock() {
                    *k = Some(e.to_string());
                }
                continue;
            }
            let _ = writeln!(err, "warning: could not {what} ({e}): {risk}. {NEXT}");
        }
    }
    protected
}

/// §T9.1: the TUI keeps each ST-HARD-01 for the `Start` screen instead of
/// writing it to stderr; set before [`harden`] when the run will open the TUI.
static KEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static KEPT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The run will open the TUI: keep the warnings (§T9.1).
pub fn keep_for_tui() {
    KEEP.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The warnings kept so far, one per ST-HARD-01, in the order they were said.
pub fn kept() -> Vec<String> {
    KEPT.lock().map(|k| k.clone()).unwrap_or_default()
}

/// The real steps, ST-HARD-01 on stderr; once per process (E-SIT-48).
/// `true` when every step worked.
pub fn harden() -> bool {
    static PROTECTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PROTECTED.get_or_init(harden_now)
}

fn harden_now() -> bool {
    fn check(r: libc::c_int) -> io::Result<()> {
        if r == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    let core = || {
        let zero = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `zero` is a valid rlimit that outlives the call.
        check(unsafe { libc::setrlimit(libc::RLIMIT_CORE, &zero) })
    };
    // SAFETY: PR_SET_DUMPABLE takes one integer argument.
    let dumpable = || {
        // The residue row (feature `residue-row`, off by default, and the test's env var) reads
        // the child's memory.
        if residue_row() {
            return Ok(());
        }
        check(unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) })
    };
    // Step 4. No host flag or environment variable can disable the image policy.
    select_memory_mode(marker_present(std::path::Path::new(
        "/etc/mr-sitting/strict-memory",
    )));
    let mlock = || {
        if strict() {
            // SAFETY: mlockall takes flags only.
            check(unsafe { libc::mlockall(lock_flags()) })
        } else {
            lock_writable()
        }
    };
    let steps = Steps {
        core: &core,
        dumpable: &dumpable,
        mlock: &mlock,
    };
    // Default mode (no `--best-effort-memory`): a failed lock waits for the policy (E-SIT-71).
    let defer = !crate::valve::best_effort();
    if KEEP.load(std::sync::atomic::Ordering::SeqCst) {
        let mut buf: Vec<u8> = Vec::new();
        let protected = harden_deferring(&steps, &mut buf, defer);
        if let Ok(mut k) = KEPT.lock() {
            k.extend(String::from_utf8_lossy(&buf).lines().map(str::to_owned));
        }
        protected
    } else {
        harden_deferring(&steps, &mut io::stderr(), defer)
    }
}

/// Says ST-HARD-01 for the failed lock: kept for the `Start` screen in the TUI, else on stderr.
fn say_lock_warning(e: &str) {
    show_or_keep(lock_warning(e));
}

fn show_or_keep(text: String) {
    if KEEP.load(std::sync::atomic::Ordering::SeqCst) {
        if let Ok(mut k) = KEPT.lock() {
            k.push(text);
        }
    } else {
        let _ = writeln!(io::stderr(), "{text}");
    }
}

/// ST-HARD-05 (E-OS-1.8), the question of §3.3 step 4 on a test network.
fn st_hard_05(e: &str) -> String {
    format!(
        "mr-sitting could not lock its memory in RAM ({e}): {LOCK_RISK}. Type continue to go on best-effort anyway, or quit to stop (for real funds, stop and run mr-sitting from the mr-sitting-stick on an offline computer):"
    )
}

/// ST-HARD-09 (E-OS-1.8), the stop before any secret was read.
pub fn st_hard_09(e: &str) -> String {
    format!(
        "mr-sitting: stopped before any secret was read: its memory could not be locked in RAM ({e}). To go on without the lock, run it again with --best-effort-memory; for real funds, run mr-sitting from the mr-sitting-stick on an offline computer."
    )
}

/// How the memory-lock policy stopped the run, including the OS error and the exit code.
static Q7_STOP: std::sync::Mutex<Option<(String, Q7Code)>> = std::sync::Mutex::new(None);

#[derive(Clone, Copy)]
enum Q7Code {
    /// A required lock or reserve failed on the stick, on any network.
    Strict,
    /// `quit` (130).
    Typed,
    /// Piped input (32).
    Piped,
    /// The end of input, or a signal (`wipe::stop_code`: 2 or 128+N).
    Ended,
}

/// Whether the memory-lock policy stopped the run.
pub fn q7_stopped() -> bool {
    Q7_STOP.lock().map(|k| k.is_some()).unwrap_or(false)
}

/// ST-HARD-08 (stick) or ST-HARD-09 (ordinary host) when the policy stopped the run.
pub fn q7_text() -> Option<String> {
    Q7_STOP.lock().ok()?.as_ref().map(|(e, c)| match c {
        Q7Code::Strict => format!("mr-sitting: stopped before any secret was read: the mr-sitting-stick could not lock mr-sitting's memory in RAM ({e}). Restart the computer from the mr-sitting-stick and run it again; if this happens again, report it."),
        _ => st_hard_09(e),
    })
}

/// The exit code of the policy's stop.
pub fn q7_code() -> Option<u8> {
    Q7_STOP.lock().ok()?.as_ref().map(|(_, c)| match c {
        Q7Code::Typed => mr_cli::exit_codes::STOPPED,
        Q7Code::Strict | Q7Code::Piped => mr_cli::exit_codes::IO,
        Q7Code::Ended => crate::wipe::stop_code(),
    })
}

fn q7_stop(e: String, c: Q7Code) {
    if let Ok(mut k) = Q7_STOP.lock() {
        *k = Some((e, c));
    }
}

/// Whether the run's own stdin is a terminal (ST-HARD-05 reads it).
fn stdin_is_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}

/// The memory-lock policy of §3.3 step 4 (E-OS-1.2, E-SIT-71), after [`harden`]: with a failed
/// lock and no `--best-effort-memory`, ST-HARD-09 and `Err` when stdin is not a terminal; on a
/// test network ST-HARD-05 (`continue` is best-effort and ST-HARD-01 follows, `quit` and the end
/// of input stop with ST-HARD-09); on `main` ST-HARD-01, then ST-HARD-12 asks in
/// [`start_consent`] (the phrase is best-effort). With the lock held in default mode the
/// reserve is made. `Err` after ST-HARD-09 is recorded: [`q7_text`], [`q7_code`].
pub fn memory_policy(
    network: &str,
    ui: &mut dyn crate::net::Ui,
) -> Result<(), crate::net::Refused> {
    memory_policy_on(network, ui, stdin_is_terminal())
}

/// [`memory_policy`] with the terminal answer given (a test seam).
fn memory_policy_on(
    network: &str,
    ui: &mut dyn crate::net::Ui,
    tty: bool,
) -> Result<(), crate::net::Refused> {
    let e = match LOCK_ERR.lock().ok().and_then(|mut k| k.take()) {
        Some(e) => e,
        None => match crate::valve::arm_reserve() {
            Ok(()) => return Ok(()),
            Err(n) => {
                // The reserve could not be locked: a failed lock (ruling 2), before any secret.
                // SAFETY: no arguments.
                std::io::Error::from_raw_os_error(n).to_string()
            }
        },
    };
    if strict() {
        q7_stop(e, Q7Code::Strict);
        return Err(crate::net::Refused);
    }
    if !tty {
        q7_stop(e, Q7Code::Piped);
        return Err(crate::net::Refused);
    }
    if network == "main" {
        // ST-HARD-01 (lock form), then ST-HARD-12 as master; its phrase is best-effort.
        say_lock_warning(&e);
        LOCK_ASKED_ON_MAIN.store(true, std::sync::atomic::Ordering::SeqCst);
        return Ok(());
    }
    loop {
        ui.say(&st_hard_05(&e));
        match ui.ask() {
            None => {
                q7_stop(e, Q7Code::Ended);
                return Err(crate::net::Refused);
            }
            Some(a) => match a.trim().to_ascii_lowercase().as_str() {
                "continue" => {
                    crate::valve::set_best_effort();
                    say_lock_warning(&e);
                    return Ok(());
                }
                "quit" => {
                    q7_stop(e, Q7Code::Typed);
                    return Err(crate::net::Refused);
                }
                _ => {}
            },
        }
    }
}

/// `main`, default mode, the lock failed: ST-HARD-12's phrase makes the run best-effort.
static LOCK_ASKED_ON_MAIN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
std::thread_local! { static TEST_MAINNET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Whether the network is `main`.
pub fn is_mainnet() -> bool {
    #[cfg(test)]
    if TEST_MAINNET.with(|v| v.get()) {
        return true;
    }
    MAINNET.load(std::sync::atomic::Ordering::SeqCst)
}

/// W1b (spec §3.3 step 4): `mlock2(MLOCK_ONFAULT)` of every private writable
/// mapping (`rw` and `p` in `/proc/self/maps`: heap, stacks, `.data`, `.bss`),
/// then `mlockall(MCL_FUTURE | MCL_ONFAULT)` for what is mapped later.
/// Read-only file pages (code, rodata) hold no secret and are never written
/// to swap, so they stay unlocked. The first error is the one returned.
fn lock_writable() -> io::Result<()> {
    let maps = std::fs::read_to_string("/proc/self/maps")?;
    let mut first_err = None;
    for l in maps.lines() {
        let mut it = l.split_whitespace();
        let (Some(range), Some(perms)) = (it.next(), it.next()) else {
            continue;
        };
        if !perms.starts_with("rw") || !perms.ends_with('p') {
            continue;
        }
        let Some((a, b)) = range.split_once('-') else {
            continue;
        };
        let (Ok(a), Ok(b)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)) else {
            continue;
        };
        // SAFETY: a range of this process's own mapping.
        let r = unsafe { libc::mlock2(a as *const libc::c_void, b - a, libc::MLOCK_ONFAULT) };
        if r != 0 && first_err.is_none() {
            first_err = Some(io::Error::last_os_error());
        }
    }
    if let Some(e) = first_err {
        return Err(e);
    }
    // SAFETY: mlockall takes flags only.
    if unsafe { libc::mlockall(libc::MCL_FUTURE | libc::MCL_ONFAULT) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// ST-HARD-12 (the start) and ST-HARD-13 (after the valve): the phrase the
/// holder types on `main` to go on without memory protection.
pub const PHRASE: &str = "ACCEPT MEMORY RISK";

/// ST-HARD-12, asked at the end of step 4 on `main` when a step failed.
pub const ST_HARD_12: &str = "this is a mainnet sitting and this computer could not apply all the memory protections warned of above, so a seed typed here may reach its disk or another program. For real funds, use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: \"ACCEPT MEMORY RISK\". Anything else stops before any secret is read:";

/// ST-HARD-13, asked before the next secret read on `main` after the valve
/// unlocked memory.
/// The residue row is on: the cargo feature `residue-row` and `MR_SITTING_RESIDUE_ROW` set.
#[cfg(feature = "residue-row")]
pub(crate) fn residue_row() -> bool {
    std::env::var_os("MR_SITTING_RESIDUE_ROW").is_some()
}

#[cfg(not(feature = "residue-row"))]
pub(crate) fn residue_row() -> bool {
    false
}

pub const ST_HARD_13: &str = "this is a mainnet sitting and this computer can no longer keep mr-sitting's memory locked in RAM (warned of above), so the seeds in it may now reach its disk (swap). For real funds, stop and use the mr-sitting-stick on an offline computer. To go on here anyway, type this phrase without the quotes: \"ACCEPT MEMORY RISK\". Anything else stops the sitting here:";

/// ST-HARD-14, the stop after a refused or unanswered ST-HARD-12.
pub const ST_HARD_14: &str = "mr-sitting: stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given";

/// ST-HARD-15: `root`'s and `child`'s stop at a refused or unanswered
/// ST-HARD-13, printed through `mr`'s error line (`mr: ` first).
pub const ST_HARD_15: &str = "stopped: this computer could not protect mr-sitting's memory, and the consent to enter mainnet secrets here was not given";

/// How a consent question ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    /// The phrase was typed (or nothing was asked).
    Given,
    /// Any other answer.
    Refused,
    /// The end of input.
    EndOfInput,
}

static MAINNET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static VALVE_CONSENTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether step 4's consent was refused or unanswered (for the stop's text).
pub fn consent_refused() -> bool {
    REFUSED.load(std::sync::atomic::Ordering::SeqCst)
}

/// The run's network, noted at step 4: the valve's consent is asked on
/// `main` only.
pub fn note_network(network: &str) {
    MAINNET.store(network == "main", std::sync::atomic::Ordering::SeqCst);
}

/// Says `text` and reads one answer; [`PHRASE`] (matched as the network
/// sentence is, §3.4) is consent.
fn ask_phrase(ui: &mut dyn crate::net::Ui, text: &str) -> Consent {
    ui.say(text);
    match ui.ask() {
        None => Consent::EndOfInput,
        Some(a) if crate::net::matches_rule(&a, PHRASE) => Consent::Given,
        Some(_) => Consent::Refused,
    }
}

/// Step 4's consent (ST-HARD-12): on `main`, when a hardening step failed,
/// the holder types [`PHRASE`] before the run reads any secret. A test
/// network is never asked. In TUI mode the warnings kept for the `Start`
/// screen are said first, so the question has its reason above it.
pub fn start_consent(protected: bool, network: &str, ui: &mut dyn crate::net::Ui) -> Consent {
    if protected || network != "main" {
        return Consent::Given;
    }
    for w in kept() {
        if w != ST_HARD_10 {
            ui.say(&w);
        }
    }
    let c = ask_phrase(ui, ST_HARD_12);
    if c != Consent::Given {
        REFUSED.store(true, std::sync::atomic::Ordering::SeqCst);
    } else if LOCK_ASKED_ON_MAIN.load(std::sync::atomic::Ordering::SeqCst) {
        // The phrase after a failed lock (E-OS-1.2): the run is best-effort.
        crate::valve::set_best_effort();
    }
    c
}

/// True when a mainnet secret input must pause for memory protection consent.
pub(crate) fn needs_valve_consent() -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    is_mainnet() && crate::valve::fired() && !VALVE_CONSENTED.load(SeqCst)
}

/// The valve's consent (ST-HARD-13), before each secret read: on `main`,
/// once the valve has unlocked memory (it fires inside an allocation and only
/// sets [`crate::valve::fired`]), the holder types [`PHRASE`], once; before
/// that the secret is not read. Nothing is asked on a test network, before
/// the valve fires or after the phrase.
pub fn valve_gate(ui: &mut dyn crate::net::Ui) -> Consent {
    use std::sync::atomic::Ordering::SeqCst;
    if !needs_valve_consent() {
        return Consent::Given;
    }
    let c = ask_phrase(ui, ST_HARD_13);
    if c == Consent::Given {
        VALVE_CONSENTED.store(true, SeqCst);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::{Steps, harden_with};
    use std::io;

    #[test]
    fn strict_marker_only_enoent_means_ordinary() {
        assert!(super::strict_marker(Ok(())));
        for errno in [libc::EACCES, libc::EIO, libc::ENOTDIR, libc::ELOOP] {
            assert!(super::strict_marker(Err(io::Error::from_raw_os_error(
                errno
            ))));
        }
        assert!(!super::strict_marker(Err(io::Error::from_raw_os_error(
            libc::ENOENT
        ))));
    }

    /// A probe refused in best-effort mode is pending; once the image is strict (the marker), `commit` must not
    /// carry the unlock out (P3: its `best_effort()` guard).
    #[test]
    fn strict_commit_never_unlocks_a_pending_probe() {
        crate::valve::set_best_effort();
        crate::valve::refuse_probe_for_test(libc::ENOMEM);
        assert!(crate::valve::probe(4096).is_ok());
        assert!(crate::valve::fired());
        super::select_memory_mode(true);
        crate::valve::commit();
        crate::valve::cancel();
        assert!(!crate::valve::fired());
    }

    #[test]
    fn strict_marker_path_reads_present_dir_file_and_unreadable() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().expect("marker test directory");
        let inner = base.path().join("etc");
        std::fs::create_dir_all(&inner).expect("mkdir");
        let file = inner.join("strict-memory");
        assert!(!super::marker_present(&file));
        std::fs::write(&file, b"").expect("write");
        assert!(super::marker_present(&file));
        std::fs::remove_file(&file).expect("rm");
        std::fs::create_dir(&file).expect("mkdir marker");
        assert!(super::marker_present(&file));
        std::fs::remove_dir(&file).expect("rmdir");
        // SAFETY: no arguments.
        if unsafe { libc::geteuid() } != 0 {
            std::fs::write(&file, b"").expect("write");
            std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000))
                .expect("chmod");
            let unreadable = super::marker_present(&file);
            std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o755))
                .expect("chmod");
            assert!(unreadable, "EACCES on the marker's path is strict");
        } else {
            eprintln!("skipped unreadable parent check because root bypasses folder permissions");
        }
    }

    /// Strict mode stops a failed lock on a terminal too: no ST-HARD-05 question, exit 32.
    #[test]
    fn strict_lock_failure_on_a_terminal_stops_without_a_question() {
        struct NoInput;
        impl crate::net::Ui for NoInput {
            fn ask(&mut self) -> Option<String> {
                panic!("unexpected read")
            }
            fn say(&mut self, _: &str) {
                panic!("unexpected question")
            }
        }
        super::select_memory_mode_for_test(true);
        let ok = || Ok(());
        let failed = || Err(io::Error::from_raw_os_error(libc::ENOMEM));
        let mut err = Vec::new();
        assert!(!super::harden_deferring(
            &Steps {
                core: &ok,
                dumpable: &ok,
                mlock: &failed
            },
            &mut err,
            true
        ));
        assert!(super::memory_policy_on("signet", &mut NoInput, true).is_err());
        assert_eq!(crate::start::refused_code(false), 32);
        assert!(crate::start::refused_text().contains("the mr-sitting-stick could not lock"));
    }

    #[test]
    fn start_consent_keeps_only_applicable_warnings() {
        #[derive(Default)]
        struct Screen(Vec<String>);
        impl crate::net::Ui for Screen {
            fn ask(&mut self) -> Option<String> {
                Some(super::PHRASE.to_owned())
            }
            fn say(&mut self, text: &str) {
                self.0.push(text.to_owned());
            }
        }
        super::keep_for_tui();
        super::show_or_keep(super::ST_HARD_10.to_owned());
        super::show_or_keep("other warning".to_owned());
        assert!(super::kept().iter().any(|w| w == super::ST_HARD_10));
        let mut ui = Screen::default();
        assert_eq!(
            super::start_consent(false, "main", &mut ui),
            super::Consent::Given
        );
        assert_eq!(ui.0, ["other warning", super::ST_HARD_12]);
    }

    // Process-global hardening state. Like the root/child tests this runs under nextest.
    #[test]
    fn strict_lock_failure_stops_before_consent_or_secret() {
        struct NoInput;
        impl crate::net::Ui for NoInput {
            fn ask(&mut self) -> Option<String> {
                panic!("unexpected read")
            }
            fn say(&mut self, _: &str) {
                panic!("unexpected question")
            }
        }
        super::keep_for_tui();
        super::request_best_effort();
        super::select_memory_mode(true);
        assert_eq!(super::kept(), [super::ST_HARD_10]);
        crate::valve::set_best_effort();
        assert!(!crate::valve::best_effort());
        assert_eq!(super::lock_flags(), libc::MCL_CURRENT | libc::MCL_FUTURE);
        let ok = || Ok(());
        let failed = || Err(io::Error::from_raw_os_error(libc::ENOMEM));
        let mut err = Vec::new();
        assert!(!super::harden_deferring(
            &Steps {
                core: &ok,
                dumpable: &ok,
                mlock: &failed
            },
            &mut err,
            !crate::valve::best_effort()
        ));
        assert!(err.is_empty());
        assert!(super::memory_policy("main", &mut NoInput).is_err());
        assert_eq!(crate::start::refused_code(false), 32);
        let text = crate::start::refused_text();
        assert!(text.contains("the mr-sitting-stick could not lock"));
        assert!(!text.contains("best-effort"));
        for written in [false, true] {
            assert!(crate::valve::sitting_next(written).contains("Report this"));
        }
        assert!(crate::valve::st_hard_11(&io::Error::other("test")).contains("Report this"));
        crate::valve::refuse_probe_for_test(libc::ENOMEM);
        assert!(crate::valve::probe(4096).is_err());
        assert!(!crate::valve::fired());
    }

    #[test]
    fn ms_start_hardening_warning() {
        // ST-HARD-01's end, spelled out (E-SIT-47).
        const N: &str = "For real funds, use the mr-sitting-stick on an offline computer.";
        let ok = || Ok(());
        let fail = || Err(io::Error::other("nope"));
        let mut err = Vec::new();
        harden_with(
            &Steps {
                core: &ok,
                dumpable: &ok,
                mlock: &fail,
            },
            &mut err,
        );
        assert_eq!(
            String::from_utf8(err).unwrap(),
            format!(
                "warning: could not lock its memory in RAM (nope): this computer can write the seeds in mr-sitting's memory to its disk (swap). {}\n",
                N
            )
        );
        // Each step names its own `<what>`; the run goes on after each.
        let mut err = Vec::new();
        harden_with(
            &Steps {
                core: &fail,
                dumpable: &fail,
                mlock: &ok,
            },
            &mut err,
        );
        assert_eq!(
            String::from_utf8(err).unwrap(),
            format!(
                "warning: could not turn core dumps off (nope): if mr-sitting crashes, this computer can write its memory, seeds included, to a file on its disk. {n}\n\
                 warning: could not mark this process undumpable (nope): other programs of this user can read the seeds in mr-sitting's memory. {n}\n",
                n = N
            )
        );
        // Nothing failed: nothing printed.
        let mut err = Vec::new();
        harden_with(
            &Steps {
                core: &ok,
                dumpable: &ok,
                mlock: &ok,
            },
            &mut err,
        );
        assert!(err.is_empty());
    }
}

/// Select mainnet for a single test driver without affecting another test.
#[cfg(test)]
pub(crate) fn test_mainnet() {
    TEST_MAINNET.with(|v| v.set(true));
}
