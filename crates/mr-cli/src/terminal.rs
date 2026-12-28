//! `mr`'s `Io` (design/SPEC_mr_codec_api.md section 4.2): the terminal
//! prompts of `common.rs` and the writer of `out.rs`, unchanged but for
//! `TerminalIo::reading` (errata E157).

use zeroize::Zeroizing;

use crate::common::Failure;
use crate::io::Io;

/// `mr`'s `Io`: the terminal prompts of `common.rs` and the writer of
/// `out.rs`, unchanged but for `TerminalIo::reading` (errata E157).
#[derive(Default)]
pub struct TerminalIo {
    /// The `--heir-file` plan `heir_file_check` made, which
    /// `heir_file_write` takes.
    heir: Option<crate::export::HeirPlan>,
    /// The remedy of errata E157's refusal, and whether its note went out;
    /// `None`: answers are taken as typed.
    edge: Option<(&'static str, bool)>,
}

impl TerminalIo {
    /// The `Io` of a verb that reads a passphrase at a prompt: unless
    /// `exact` (`--passphrase-exact`), an answer of `ask_secret` loses the
    /// spaces, tabs and byte-order marks at its ends (errata E157); `remedy`
    /// says how to give no passphrase.
    pub fn reading(exact: bool, remedy: &'static str) -> TerminalIo {
        TerminalIo {
            heir: None,
            edge: (!exact).then_some((remedy, false)),
        }
    }
}

impl Io for TerminalIo {
    fn ask(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        crate::common::ask(question)
    }

    fn ask_until_empty(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        crate::common::ask_until_empty(question)
    }

    fn ask_secret(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        let answer = crate::common::ask_secret(question)?;
        match (&mut self.edge, answer) {
            (Some((remedy, said)), Some(pass)) if !pass.is_empty() => {
                crate::passphrase::as_read("the prompt", remedy, pass, said).map(Some)
            }
            (_, answer) => Ok(answer),
        }
    }

    fn stderr_line(&mut self, line: &str) {
        crate::out::Sink::stderr().line(format_args!("{line}"));
    }

    fn stdout_is_terminal(&self) -> bool {
        crate::out::stdout_is_terminal()
    }

    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), Failure> {
        self.heir = Some(crate::export::heir_check(path)?);
        Ok(())
    }

    fn heir_file_write(&mut self, path: &std::path::Path, bytes: &[u8]) -> Result<bool, Failure> {
        let plan = self.heir.take().expect("checked with the path");
        let replaced = crate::export::write_heir(path, plan, bytes).map_err(|e| match e {
            crate::export::HeirWriteError::Refused(m) => Failure::refused(m),
            crate::export::HeirWriteError::Io(e) => {
                Failure::io(format!("cannot write the heir file (`--heir-file`): {e}"))
            }
        })?;
        if replaced {
            // At once after the write (§6j J8, FIX stdio contract D7): the
            // path as the holder gave it, quoted as §6h quotes a path.
            match crate::out::shell_word(path) {
                Some(w) => self.stderr_line(&format!("mr: replaced {w}")),
                None => self.stderr_line("mr: replaced the `--heir-file` file"),
            }
        }
        Ok(replaced)
    }
}
