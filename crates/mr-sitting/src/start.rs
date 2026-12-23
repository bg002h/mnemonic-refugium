//! What every run does after its arguments (spec §3.3 steps 5 and 6): stick
//! detection and the network test, then the logging-terminal check.

use crate::{logger, net};
use std::path::Path;

/// What steps 5 and 6 found.
pub struct Checked {
    /// Whether any test found a network.
    pub networked: bool,
    /// The re-test rule (§3.4 "When") with the names accepted so far; `None`
    /// on the stick, where no test runs.
    pub retest: Option<net::Retest>,
}

/// Steps 5 and 6 on the host (`/`), in line mode. `Err(Refused)` after
/// ST-NET-06 is to be printed.
pub fn host_checks(network: &str, ui: &mut dyn net::Ui) -> Result<Checked, net::Refused> {
    // §3.3 step 4 (E-SIT-48): after every refusal that reads no secret, before
    // the first step that can; `--help` and usage errors never get here.
    let protected = crate::hardening::harden();
    crate::hardening::note_network(network);
    // The memory-lock policy (E-SIT-71): ST-HARD-05 or ST-HARD-09 after a failed lock without
    // `--best-effort-memory`; the reserve when the lock held.
    crate::hardening::memory_policy(network, ui)?;
    // On `main`, a failed step needs the holder's consent before any secret
    // (E-SIT-47, ST-HARD-12); a refusal or the end of input stops here.
    if crate::hardening::start_consent(protected, network, ui) != crate::hardening::Consent::Given {
        return Err(net::Refused);
    }
    let root = Path::new("/");
    let mut networked = false;
    let mut retest = None;
    if !net::is_stick(root) {
        let names = net::netnames(root);
        if !names.is_empty() {
            networked = true;
            net::fire(network, &names.join(", "), ui)?;
        }
        retest = Some(net::Retest::new(&names));
    }
    logger_check(ui);
    Ok(Checked { networked, retest })
}

/// Step 6: ST-LOG-01 once, then ST-UI-01 (line mode: one line read).
pub fn logger_check(ui: &mut dyn net::Ui) {
    // SAFETY: getppid has no arguments and cannot fail.
    let parent = u32::try_from(unsafe { libc::getppid() }).unwrap_or(0);
    let env = |k: &str| std::env::var(k).ok();
    if let Some(what) = logger::detect(&env, Path::new("/proc"), parent) {
        ui.say(&logger::warning(what));
        ui.say(net::UI_GO_ON);
        let _ = ui.ask();
    }
}

/// How `sit`'s start checks end early.
pub enum Stop {
    /// ST-NET-06, with its exit code ([`refused_code`]).
    Refused(u8),
    /// End of input at an ST-UI-01: the stop of §3.5 (E-SIT-12).
    EndOfInput,
}

/// Steps 5 and 6 for `sit`: end of input at ST-UI-01 is the stop (§3.7).
pub fn host_checks_sit(network: &str, ui: &mut dyn net::Ui) -> Result<Checked, Stop> {
    /// A `Ui` that notes an end of input.
    struct Watch<'a>(&'a mut dyn net::Ui, bool);
    impl net::Ui for Watch<'_> {
        fn say(&mut self, t: &str) {
            self.0.say(t);
        }
        fn ask(&mut self) -> Option<String> {
            let a = self.0.ask();
            if a.is_none() {
                self.1 = true;
            }
            a
        }
    }
    let mut w = Watch(ui, false);
    match host_checks(network, &mut w) {
        // A signal ended the read: the session's stop (ST-END-03, R10), not
        // the holder's refusal (errata E105).
        Err(net::Refused) if crate::hardening::q7_stopped() => {
            Err(Stop::Refused(refused_code(w.1)))
        }
        Err(net::Refused) if w.1 && crate::wipe::stop_requested() => Err(Stop::EndOfInput),
        Err(net::Refused) => Err(Stop::Refused(refused_code(w.1))),
        Ok(_) if w.1 => Err(Stop::EndOfInput),
        Ok(c) => Ok(c),
    }
}

/// The text printed when [`host_checks`] ends in `Err(Refused)`: ST-HARD-14
/// after a refused memory-risk consent, else ST-NET-06.
pub fn refused_text() -> std::borrow::Cow<'static, str> {
    if let Some(t) = crate::hardening::q7_text() {
        // The memory-lock policy's stop (E-SIT-71): ST-HARD-09.
        std::borrow::Cow::Owned(t)
    } else if crate::hardening::consent_refused() {
        crate::hardening::ST_HARD_14.into()
    } else {
        net::NET_STOPPED.into()
    }
}

/// ST-NET-06's exit code (errata E105): the holder who answered the
/// mainnet questions with anything else stopped the run (130, the
/// exit-code spec's test 0 and decision 9); a read that ended at them
/// takes [`crate::wipe::stop_code`]: 128+N after signal N, which `main`
/// re-raises (R10), else the end of input, empty input (2, decision 3).
pub fn refused_code(end_of_input: bool) -> u8 {
    if let Some(code) = crate::hardening::q7_code() {
        return code;
    }
    if end_of_input {
        crate::wipe::stop_code()
    } else {
        mr_cli::exit_codes::STOPPED
    }
}

/// [`host_checks`] with ST-NET-06's exit code ([`refused_code`]).
pub fn host_checks_code(network: &str, ui: &mut dyn net::Ui) -> Result<Checked, u8> {
    /// A `Ui` that notes an end of input.
    struct Watch<'a>(&'a mut dyn net::Ui, bool);
    impl net::Ui for Watch<'_> {
        fn say(&mut self, t: &str) {
            self.0.say(t);
        }
        fn ask(&mut self) -> Option<String> {
            let a = self.0.ask();
            if a.is_none() {
                self.1 = true;
            }
            a
        }
    }
    let mut w = Watch(ui, false);
    match host_checks(network, &mut w) {
        // A signal ended an ST-UI-01 wait (ST-NET-01, ST-LOG-01): the run's stop (E-SIT-70).
        Ok(_) if w.1 && crate::wipe::stop_requested() => Err(crate::wipe::stop_code()),
        r => r.map_err(|net::Refused| refused_code(w.1)),
    }
}
