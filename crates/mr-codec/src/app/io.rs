//! What a run asks of the program around it (design/SPEC_mr_codec_api.md
//! section 3.3).

use crate::app::common::Failure;
use zeroize::Zeroizing;

/// What a run asks of the program around it: answers to its questions, lines it
/// prints at once (before its report), whether stdout is a terminal, the
/// `--heir-file` path, and the values the API returns. `mr`'s implementation is
/// `TerminalIo` (mr-cli); the library's is `ScriptedIo`.
pub trait Io {
    /// One question, one answer line (`common::ask`); `None` at the end of input.
    fn ask(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure>;
    /// One question, lines up to the first empty line or the end of input
    /// (`common::ask_until_empty`); `None` at the end of input before any line.
    fn ask_until_empty(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure>;
    /// `ask` for a passphrase (`common::ask_secret`): never echoed.
    fn ask_secret(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure>;
    /// A stderr line printed at once, not through the report.
    fn stderr_line(&mut self, line: &str);
    /// Whether stdout is a terminal (`out::stdout_is_terminal`).
    fn stdout_is_terminal(&self) -> bool;
    /// `export --heir-file`: checks the path before anything is printed.
    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), Failure>;
    /// `export --heir-file`: writes the file; `Ok(true)` when it replaced a
    /// regular file that was there.
    fn heir_file_write(&mut self, path: &std::path::Path, bytes: &[u8]) -> Result<bool, Failure>;
    /// `create` minted `card` (called once, after its strings are decoded back).
    fn record_minted(&mut self, card: &MintedCard) {
        let _ = card;
    }
    /// `export` listed these descriptors under its `descriptors:` line.
    fn record_descriptors(&mut self, descriptors: &[WatchDescriptor]) {
        let _ = descriptors;
    }
    /// `address` derived this address (its line's last token).
    fn record_address(&mut self, address: &str) {
        let _ = address;
    }
    /// Complete create kits after role checks and report preparation, immediately
    /// before the epoch-axis block. Earlier template output may already exist.
    /// Not called on an earlier refusal; a later failure does not retract it.
    fn record_kits(&mut self, kits: &[crate::api::typed::KitView]) {
        let _ = kits;
    }
    /// The classified refusal selected by create, once before its error returns.
    fn record_failure(&mut self, kind: &crate::api::typed::FailureKind) {
        let _ = kind;
    }
    /// The create checklist's exact public item lines, when they print.
    fn record_closing_checklist(&mut self, lines: &[String]) {
        let _ = lines;
    }
    /// Create's public plate lines belonging to no kit, when they print.
    fn record_other_plate_lines(&mut self, lines: &[String]) {
        let _ = lines;
    }
    /// The guardrail refusals of an `address` or `member` run, called once
    /// after the hand-out checks, with an empty slice when none refused. Not
    /// called on a run that fails before the checks.
    fn record_handout_refusals(&mut self, refusals: &[crate::api::handout::HandOutRefusal]) {
        let _ = refusals;
    }
    /// Whether this `Io` wants `record_row_needs` (it costs one more pass of
    /// the row sweeps). Asked once per `create` run.
    fn wants_row_needs(&self) -> bool {
        false
    }
    /// Each row's hand-out needs, as the creator's kit notes state them,
    /// after `record_kits`. Called only for an `Io` that answered `true` to
    /// `wants_row_needs`, or for the `Io` given to `api::create_typed`,
    /// which is not asked.
    fn record_row_needs(&mut self, rows: &[crate::api::typed::RowNeeds]) {
        let _ = rows;
    }
    /// The create checklist's items, one per line of
    /// `record_closing_checklist`, in order; called right after it.
    fn record_closing_items(&mut self, items: &[crate::api::typed::ChecklistItem]) {
        let _ = items;
    }
}

/// The card a `create` run minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MintedCard {
    /// The card's strings, as `mr` prints them under `card:`.
    pub strings: Vec<String>,
    /// The set id, 16 hex digits.
    pub set_id: String,
    /// The card digest, 16 hex digits.
    pub digest: String,
}

/// One descriptor an `export` run listed: what a watch-only wallet imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchDescriptor {
    /// The label line printed before it (empty when none).
    pub label: String,
    /// The descriptor, with its checksum, as printed.
    pub descriptor: String,
    /// The change chain (else the receive chain).
    pub change: bool,
    /// A child discovery account.
    pub discovery: bool,
}

/// The refusal `ScriptedIo` gives an `export` run with `heir_file` set: its
/// `Io` cannot write the file, 32 (errata E105).
pub const NO_HEIR_FILE: &str =
    "`--heir-file` is not available through the library: leave `heir_file` unset";

/// The library's `Io`: answers come from a text that stands for a stdin that is
/// not a terminal, read line by line exactly as `mr` reads a pipe, and every
/// byte `mr` would print at once on stderr (questions, their line ends, lines
/// printed at once) is kept, in order, in `stderr()`.
pub struct ScriptedIo {
    stdin: Zeroizing<String>,
    at: usize,
    said: String,
    /// What `stdout_is_terminal` answers (`false`, as under a pipe).
    pub terminal_out: bool,
}

impl ScriptedIo {
    /// An `Io` whose stdin holds `stdin` (each answer a line ending `\n`).
    pub fn new(stdin: &str) -> ScriptedIo {
        ScriptedIo {
            stdin: Zeroizing::new(stdin.to_owned()),
            at: 0,
            said: String::new(),
            terminal_out: false,
        }
    }

    /// Every byte printed at once on stderr so far.
    pub fn stderr(&self) -> &str {
        &self.said
    }

    /// `BufRead::read_line` on the stdin text: up to and including the next
    /// `\n`, or the rest; the number of bytes read (0 at the end).
    fn read_line(&mut self, buf: &mut String) -> usize {
        let rest = &self.stdin[self.at..];
        let n = rest.find('\n').map_or(rest.len(), |i| i + 1);
        buf.push_str(&rest[..n]);
        self.at += n;
        n
    }
}

impl Io for ScriptedIo {
    fn ask(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.said.push_str(question);
        self.said.push(' ');
        let mut line = Zeroizing::new(String::new());
        if self.read_line(&mut line) == 0 {
            return Ok(None);
        }
        self.said.push('\n');
        let t = line.trim_end_matches(['\n', '\r']).to_owned();
        Ok(Some(Zeroizing::new(t)))
    }

    fn ask_until_empty(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.said.push_str(question);
        self.said.push(' ');
        let mut text = Zeroizing::new(String::new());
        let mut any = false;
        loop {
            let mut line = Zeroizing::new(String::new());
            if self.read_line(&mut line) == 0 {
                break;
            }
            any = true;
            let t = line.trim_end_matches(['\n', '\r']);
            if t.trim().is_empty() {
                break;
            }
            text.push_str(t);
            text.push('\n');
        }
        self.said.push('\n');
        Ok(any.then_some(text))
    }

    fn ask_secret(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        // `common::ask_secret` on a stdin that is not a terminal: no warning,
        // no echo change, no extra line end.
        self.ask(question)
    }

    fn stderr_line(&mut self, line: &str) {
        self.said.push_str(line);
        self.said.push('\n');
    }

    fn stdout_is_terminal(&self) -> bool {
        self.terminal_out
    }

    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), Failure> {
        let _ = path;
        Err(Failure::io(NO_HEIR_FILE))
    }

    fn heir_file_write(&mut self, path: &std::path::Path, bytes: &[u8]) -> Result<bool, Failure> {
        let _ = (path, bytes);
        Err(Failure::io(NO_HEIR_FILE))
    }
}
