//! What the process leaves open while it holds a seed or a passphrase.

/// Turns core files off and closes the process to a debugger and to
/// `/proc/PID` readers of the same user, as `mr-sitting`, `ms` and `mnemonic`
/// do: a crash, or Ctrl-\ at a prompt, would else write the memory to the
/// system's core store. Runs first in `main`, before any argument is read.
/// Best effort: a step that the system refuses is passed over. Linux closes
/// both; the other unixes turn core files off; Windows does nothing here.
pub fn close() {
    #[cfg(unix)]
    {
        let zero = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `zero` is a valid rlimit that outlives the call.
        let _ = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &zero) };
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: PR_SET_DUMPABLE takes one integer argument.
        let _ = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) };
    }
}
