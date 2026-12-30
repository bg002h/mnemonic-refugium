//! Stick detection and the network test (spec §3.4). Each function takes
//! the filesystem root it reads, so a unit row can hand it a fake one.

use std::collections::BTreeSet;
use std::path::Path;

/// Whether the computer is the mr-sitting-stick under `root`: both the
/// markers and the property (§3.4).
pub fn is_stick(root: &Path) -> bool {
    markers(root) && property(root)
}

/// (a) `ID=mr-sitting-stick` in `/etc/os-release` (the value may be in
/// double quotes) and an osrelease ending `-mr-sitting`.
fn markers(root: &Path) -> bool {
    let Ok(os) = std::fs::read_to_string(root.join("etc/os-release")) else {
        return false;
    };
    let id = os.lines().any(|l| {
        l.strip_prefix("ID=")
            .is_some_and(|v| v == "mr-sitting-stick" || v == "\"mr-sitting-stick\"")
    });
    let Ok(rel) = std::fs::read_to_string(root.join("proc/sys/kernel/osrelease")) else {
        return false;
    };
    id && rel.trim_end().ends_with("-mr-sitting")
}

/// Network driver module path prefixes of `modules.dep`.
const NET_PREFIXES: [&str; 5] = [
    "kernel/drivers/net/",
    "kernel/net/wireless/",
    "kernel/net/mac80211/",
    "kernel/drivers/bluetooth/",
    "kernel/net/bluetooth/",
];

/// (b) `sys/class/net` lists exactly `lo`, and no loaded module is a network
/// driver. `proc/modules` absent counts as none loaded; any other read
/// failure, or a loaded module missing from `modules.dep`, fails.
fn property(root: &Path) -> bool {
    if netnames(root) != Vec::<String>::new() {
        return false;
    }
    let modules = match std::fs::read_to_string(root.join("proc/modules")) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let Ok(rel) = std::fs::read_to_string(root.join("proc/sys/kernel/osrelease")) else {
        return false;
    };
    let dep = root
        .join("lib/modules")
        .join(rel.trim_end())
        .join("modules.dep");
    let Ok(dep) = std::fs::read_to_string(dep) else {
        return false;
    };
    let norm = |n: &str| n.replace('-', "_");
    let paths: Vec<(String, &str)> = dep
        .lines()
        .filter_map(|l| l.split_once(':').map(|(p, _)| p))
        .map(|p| {
            let file = p.rsplit('/').next().unwrap_or(p);
            let name = file.split(".ko").next().unwrap_or(file);
            (norm(name), p)
        })
        .collect();
    for m in modules.lines().filter_map(|l| l.split_whitespace().next()) {
        let m = norm(m);
        match paths.iter().find(|(n, _)| *n == m) {
            None => return false,
            Some((_, p)) if NET_PREFIXES.iter().any(|x| p.starts_with(x)) => return false,
            Some(_) => {}
        }
    }
    true
}

/// The names of the networks under `root` (`sys/class/net` less `lo`),
/// sorted; an unreadable folder is one network named `unreadable` (fail
/// closed).
pub fn netnames(root: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(root.join("sys/class/net")) else {
        return vec!["unreadable".to_owned()];
    };
    let mut names = BTreeSet::new();
    for e in rd {
        match e {
            Ok(e) => {
                let n = e.file_name().to_string_lossy().into_owned();
                if n != "lo" {
                    names.insert(n);
                }
            }
            Err(_) => return vec!["unreadable".to_owned()],
        }
    }
    names.into_iter().collect()
}

/// The re-test rule (M4): the names accepted so far, and whether a new
/// test finds a name outside them.
pub struct Retest {
    accepted: BTreeSet<String>,
}

impl Retest {
    /// A rule that has accepted `names`.
    pub fn new(names: &[String]) -> Retest {
        Retest {
            accepted: names.iter().cloned().collect(),
        }
    }

    /// Tests `names`: `Some(<names joined by ", ">)` when one is new (the
    /// rule fires; the new set is accepted), else `None`.
    pub fn check(&mut self, names: &[String]) -> Option<String> {
        if names.iter().all(|n| self.accepted.contains(n)) {
            return None;
        }
        self.accepted = names.iter().cloned().collect();
        Some(names.join(", "))
    }
}

/// ST-NET-03: B2's sentence, verbatim.
pub const NET_SENTENCE: &str = "I understand creating private key material on a networked computer is unwise and has an unnecessarily high probability of causing loss of funds";

/// ST-NET-06.
pub const NET_STOPPED: &str = "mr-sitting: stopped: no mainnet key is made on a networked computer";

/// ST-UI-01.
pub const UI_GO_ON: &str = "press Enter to go on";

/// The match rule of M5: trim, runs of spaces and tabs as one space, ASCII
/// case folded.
pub fn matches_rule(typed: &str, want: &str) -> bool {
    let fold = |s: &str| {
        s.split([' ', '\t'])
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    };
    fold(typed) == fold(want)
}

/// The next line of stdin, `None` at the end of input.
pub fn ask_line() -> Option<String> {
    LineUi.ask()
}

/// The answer on a seed record screen (SI-7d): Enter, `S` (the legacy series) or `P` (print this
/// backup, the approval `-3` route's paper copy with a RAM folder, the TUI only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedChoice {
    Continue,
    Series,
    Print,
}

/// Operator input for one displayed camera frame.
#[derive(Debug, PartialEq, Eq)]
pub enum PreviewAction {
    Refresh,
    Capture,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScanScope {
    Creator,
    Holder,
    Seeds,
}

/// How a seed passphrase will be entered for this interface.
pub enum PassphraseChoice {
    /// Skip both hidden entries.
    No,
    /// The user explicitly selected a nonempty passphrase.
    Yes,
    /// Existing line and prefilled rehearsal protocols accept an empty hidden entry.
    Prompt,
}

/// What the network test says and asks (line mode here; the TUI has its own).
pub trait Ui {
    fn scan_batch(&mut self, _scope: ScanScope) -> Option<Option<crate::sheet::Sheet>> {
        Some(None)
    }

    fn complete_scan(
        &mut self,
        scope: ScanScope,
        _initial: &crate::sheet::Sheet,
    ) -> Option<Option<crate::sheet::Sheet>> {
        self.scan_batch(scope)
    }

    /// A private full-frame display is available. Line-mode transcripts and
    /// pipes never receive the creator's complete backup.
    fn recovery_sheet_supported(&self) -> bool {
        false
    }
    fn recovery_sheet(
        &mut self,
        _title: &str,
        _tiles: &[crate::tui::recovery_sheet::Tile<'_>],
        _mode: crate::tui::recovery_sheet::SheetMode,
        _holders: bool,
    ) -> Option<crate::tui::recovery_sheet::Action> {
        Some(crate::tui::recovery_sheet::Action::Close)
    }

    /// One line of text.
    fn say(&mut self, text: &str);
    /// Highlight a verification outcome on the interactive display.
    fn result_banner(&mut self, _positive: bool, _heading: &str) {}
    /// The next answer line, `None` at the end of input.
    fn ask(&mut self) -> Option<String>;
    /// Process controls while waiting for a usable camera frame.
    fn camera_wait(&mut self, _shown: &mut Option<image::GrayImage>) -> Option<PreviewAction> {
        Some(PreviewAction::Cancel)
    }
    /// Display one private camera frame on the interactive terminal.
    fn camera_preview(
        &mut self,
        _previous: Option<image::GrayImage>,
        next: image::GrayImage,
        _status: &str,
    ) -> (Option<PreviewAction>, image::GrayImage) {
        (Some(PreviewAction::Cancel), next)
    }
    /// A seed reveal where the holder may switch to the series.
    fn seed_wait_choice(
        &mut self,
        title: &str,
        record: &str,
        words: &str,
        entropy: &[u8],
        _series: bool,
        _print: bool,
    ) -> Option<SeedChoice> {
        self.seed_wait(title, record, words, entropy)
            .map(|()| SeedChoice::Continue)
    }
    /// Show one public backup (a card or a key plate part) before its paper copy is made. The line UI
    /// shows nothing here (its "make backup" text names the record); the TUI opens the backup viewer.
    fn public_copy(&mut self, _title: &str, _record: &str) -> Option<()> {
        Some(())
    }
    /// Hold a seed reveal screen until the holder is ready to continue.
    fn seed_wait(
        &mut self,
        _title: &str,
        _record: &str,
        _words: &str,
        _entropy: &[u8],
    ) -> Option<()> {
        self.ask().map(|_| ())
    }
    /// [`Ui::ask`] for a secret: the line is a `Zeroizing` value.
    fn ask_z(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.ask().map(zeroize::Zeroizing::new)
    }
    /// [`Ui::ask_z`] for a passphrase: nothing is shown as it is typed.
    fn ask_hidden(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.ask_z()
    }
    /// The next answer is a passphrase shown as it is typed: a Tab in it stays.
    fn keep_tab(&mut self) {}
    /// Interpret a seed verification line after the ordinary secret-input gate.
    fn seed_scan_line(
        &mut self,
        line: zeroize::Zeroizing<String>,
    ) -> Option<zeroize::Zeroizing<String>> {
        Some(crate::brought::scanner_text(line))
    }
    /// A named screen starts with `text` (§15): line mode prefixes the name
    /// (alone when `text` is empty); the TUI clears and puts it on line 1.
    fn named(&mut self, name: &str, text: &str) {
        if text.is_empty() {
            self.say(name);
        } else {
            self.say(&format!("{name}: {text}"));
        }
    }
    /// Set the action heading in the interactive workspace.
    fn task_heading(&mut self, _title: &'static str) {}
    /// Whether this interface presents the passphrase question before hidden entry.
    /// The owner-heir route is running (B5: the dice screen ends at its last roll).
    fn set_moh(&mut self, _on: bool) {}
    /// B8: the backup page drawn whole on one screen; `None` at the end of input. Only a TUI
    /// draws it (the session asks `is_tui` first).
    fn moh_page(&mut self, _page: &crate::moh_page::Page) -> Option<crate::moh_page::MohKey> {
        None
    }
    /// B10 and B11: a seed's CompactSeedQR screen (`w` shows its words).
    fn moh_qr(&mut self, _screen: &crate::moh_page::QrScreen) -> Option<crate::moh_page::MohKey> {
        None
    }
    fn has_passphrase_choice(&self) -> bool {
        false
    }
    /// The line protocol retains its existing pair of hidden passphrase entries.
    fn choose_seed_passphrase(&mut self, _brought: bool) -> Option<PassphraseChoice> {
        Some(PassphraseChoice::Prompt)
    }
    /// An unnamed screen starts (the TUI only).
    fn screen(&mut self) {}
    /// ST-UI-01 where the TUI waits before the next screen (E-SIT-33);
    /// `None`: the end of input or Ctrl-C.
    fn hold(&mut self) -> Option<()> {
        Some(())
    }
    /// The layout for the seed entry screen.
    fn seed_form(&mut self, _form: crate::tui::seed_form::SeedForm) {}
    /// A multi-line answer begins (`true`) or its input ends (`false`).
    fn block(&mut self, _on: bool) {}
    /// ST-PL-17's lines on the words screen, `b` toggling them (the TUI only).
    fn set_toggle(&mut self, _lines: Vec<String>) {}
    /// Whether this is the TUI.
    fn is_tui(&self) -> bool {
        false
    }
    /// A text printed after the TUI is left (the final status lines).
    fn say_final(&mut self, text: &str) {
        self.say(text);
        // The residue row reads the memory at the moment the wiped report (ST-END-02, 03 or 04)
        // is out, so a report printed before the drops is caught; ST-END-19 parks too.
        #[cfg(feature = "residue-row")]
        if (text.starts_with("session over: the seeds and passphrases are wiped")
            || text.starts_with("mr-sitting: the sitting stopped")
            || text == crate::wipe::ST_END_19)
            && crate::hardening::residue_row()
        {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
    /// Drops every screen line the UI holds (the TUI's body lines, which may
    /// hold words), before the post-cleanup report prints (E-SIT-70).
    fn forget_screen(&mut self) {}
    /// ST-T-01, the banner (the TUI only).
    fn banner(&mut self, _text: &str) {}
    /// The participant labels for this sitting.
    fn people(&mut self, _people: Vec<String>) {}
    /// The step list's rows with their marks (the TUI only, §T5.1).
    fn steps(&mut self, _rows: Vec<crate::tui::StepRow>) {}
    /// The step the holder chose in the list (the TUI only, §T6): the
    /// answer that was being read returned `None` for it.
    fn take_goto(&mut self) -> Option<crate::steps::Id> {
        None
    }
    /// The next answer line starts as `text` (a kept non-secret answer,
    /// §T7.1; the TUI only).
    fn prefill(&mut self, _text: &str) {}
    /// ST-T-11 for a kept secret answer (§T7.1; the TUI only): `Some(true)`
    /// Enter, keep it; `Some(false)` `c`, change it; `None` the stop or a goto.
    fn offer_kept(&mut self, _what: &str) -> Option<bool> {
        Some(false)
    }
    /// The change confirmation (§T7.3; the TUI only): the overlay's lines
    /// (ST-BK-01, then one line per cost) and its question. `Some(true)` y;
    /// `Some(false)` n or Esc; `None` the end of input.
    fn confirm(&mut self, _lines: Vec<String>) -> Option<bool> {
        Some(true)
    }
    /// §T7.4 after a failed rename: the overlay again with `lines` (ST-BK-01's
    /// question, then ST-BK-06 or ST-BK-06b in place of the cost lines).
    /// `y_ok` (ST-BK-06): `y` tries again, `n` or Esc keeps the answer from
    /// before; not `y_ok` (ST-BK-06b): `n` or Esc, `y` ignored.
    fn confirm_failed(&mut self, _lines: Vec<String>, _y_ok: bool) -> Option<bool> {
        Some(false)
    }
    /// The body's length now (the TUI only), for [`Ui::rewind`].
    fn mark(&mut self) -> usize {
        0
    }
    /// The body goes back to `at` lines (the TUI only).
    fn rewind(&mut self, _at: usize) {}
    /// The key line of the screen in place of ST-T-03 (the TUI only).
    fn key_line(&mut self, _text: Option<&str>) {}
    /// The waiting screen sleeps until a poll timeout or a key (§T10.3; the
    /// TUI only). `found`: ST-W-09 is shown, so Esc is dropped. `None`: the
    /// end of input, Ctrl-C, or a step the holder chose.
    fn wake(&mut self, _found: bool) -> Option<Wake> {
        None
    }
    /// A line drawn in reverse video across the body (the TUI; line mode
    /// prints it as it is): ST-END-05.
    fn say_rev(&mut self, text: &str) {
        self.say(text);
    }
    /// A closing check's run is in flight (§T10.2, §T10.3; the TUI reads keys
    /// and drops all but the quit and glossary ones): the worker's result, or
    /// `None` at the end of input or a stop. Line mode just waits.
    fn run_wait(
        &mut self,
        rx: &std::sync::mpsc::Receiver<crate::session::RunDone>,
    ) -> Option<crate::session::RunDone> {
        // A signal's stop ends the wait (the run's result is dropped).
        loop {
            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(d) => return Some(d),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if crate::wipe::stop_requested() {
                        return None;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
    /// What the worker calls after it hands over its result, to wake
    /// [`Ui::run_wait`].
    fn run_waker(&self) -> Box<dyn Fn() + Send> {
        Box::new(|| {})
    }
    /// The practice run, when this is a practice session (§T12).
    fn practice(&self) -> Option<&crate::practice::Run> {
        None
    }
    /// Practice: the next prompt takes `fill` (§T12.2 item 2); the TUI has it
    /// in the input line, line mode on an empty line.
    fn fill(&mut self, _fill: crate::practice::Fill) {}
    /// Practice: ST-SH-21 names the emulator file (K11's practice fill); set once by the practice Ui.
    fn practice_steel(&mut self, _on: bool) {}
    /// Practice: the footer's text (§T12.5), `None` when there is none.
    fn footer(&mut self, _text: Option<&str>) {}
    /// Practice: a taken answer differed from its pre-fill (§T12.4).
    fn practice_changed(&self) -> bool {
        false
    }
    /// §9.2's live dice screen (the TUI only): the rolls typed, or `None`.
    fn dice_live(
        &mut self,
        _name: &str,
        _intro: &str,
        _n: usize,
        _status: &str,
    ) -> Option<zeroize::Zeroizing<String>> {
        None
    }
}

/// What woke the waiting screen (§T10.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wake {
    /// A poll timeout, or a key the screen reads and drops.
    Tick,
    /// Enter.
    Enter,
    /// `s`.
    Skip,
}

/// Host checks use canonical input until hardening and network checks finish.
pub struct HostPrompts {
    show_heading: bool,
}

impl HostPrompts {
    pub fn new(terminal: bool) -> Self {
        Self {
            show_heading: terminal,
        }
    }
}

impl Ui for HostPrompts {
    fn say(&mut self, text: &str) {
        if std::mem::take(&mut self.show_heading) {
            let look = crate::tui::Look::from_env();
            let title = "REFUGIUM  /  HOST CHECKS";
            let title = if look.color {
                format!("\x1b[1;36m{title}\x1b[0m")
            } else {
                title.into()
            };
            eprintln!(
                " {title}\n{}\n",
                if look.unicode { "─" } else { "-" }.repeat(36)
            );
        }
        LineUi.say(text);
    }
    fn ask(&mut self) -> Option<String> {
        LineUi.ask()
    }
}

/// Whether `c` cannot be seen and can hide text or turn round the text beside it. The two joiners
/// (U+200C, U+200D) are not of these: names of some languages are written with them.
pub(crate) fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// `s` with each [`hidden`] character written as its number, `\u{202e}`.
pub(crate) fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if hidden(c) {
            out.push_str(&format!("\\u{{{:04x}}}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    out
}

/// The most characters of a file's own text that a refusal shows.
const SHOWN: usize = 40;

/// A file's own text as a refusal shows it: no [`hidden`] character (a line end included), and cut.
pub(crate) fn shown(s: &str) -> String {
    let mut out: String = s
        .chars()
        .take(SHOWN)
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect();
    if s.chars().nth(SHOWN).is_some() {
        out.push_str("...");
    }
    out
}

/// `text` and a line end, each control character but the line end written as a space.
pub(crate) fn say_to(e: &mut impl std::io::Write, text: &str) -> std::io::Result<()> {
    for (i, part) in text
        .split(|c: char| c.is_control() && c != '\n')
        .enumerate()
    {
        if i > 0 {
            e.write_all(b" ")?;
        }
        e.write_all(part.as_bytes())?;
    }
    e.write_all(b"\n")
}

/// Line mode: text on stderr, answers from stdin.
pub struct LineUi;

impl Ui for LineUi {
    fn say(&mut self, text: &str) {
        use std::io::Write;
        let mut e = std::io::stderr().lock();
        if let Some(t) = crate::valve::take_report() {
            let _ = writeln!(e, "{t}");
        }
        let _ = say_to(&mut e, text);
    }

    fn ask(&mut self) -> Option<String> {
        self.ask_z().map(|z| z.to_string())
    }

    fn ask_z(&mut self) -> Option<zeroize::Zeroizing<String>> {
        read_line_z(0)
    }

    /// A passphrase: the terminal's echo is off for the read (when stdin is
    /// a terminal), as the TUI's raw mode has it.
    fn ask_hidden(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.read_hidden(std::io::IsTerminal::is_terminal(&std::io::stdin()))
    }
}

impl LineUi {
    /// Standalone sheet recovery requires a private terminal for every password.
    pub(crate) fn read_hidden(
        &mut self,
        require_terminal: bool,
    ) -> Option<zeroize::Zeroizing<String>> {
        let changed = echo_off(0);
        let line = if require_terminal && !input_is_private(0, false) {
            None
        } else {
            self.ask_z()
        };
        if changed {
            restore_echo();
            let _ = std::io::Write::write_all(&mut std::io::stderr(), b"\n");
        }
        line
    }
}

/// The termios `echo_off` changed, for [`restore_echo`] (also the signal
/// stop's).
static ECHO_SAVED: std::sync::Mutex<Option<(i32, libc::termios)>> = std::sync::Mutex::new(None);

/// Check the actual terminal state before collecting private records.
pub(crate) fn input_is_private(fd: i32, raw: bool) -> bool {
    // SAFETY: termios is written by tcgetattr before it is read.
    let mut term = std::mem::MaybeUninit::<libc::termios>::uninit();
    if unsafe { libc::tcgetattr(fd, term.as_mut_ptr()) } != 0 {
        return false;
    }
    let flags = unsafe { term.assume_init() }.c_lflag;
    flags & libc::ECHO == 0 && (!raw || flags & libc::ICANON == 0)
}

/// Turns `ECHO` off on `fd` when it is a terminal; `true` when it did.
fn echo_off(fd: i32) -> bool {
    // SAFETY: a zeroed termios is a valid out-value for tcgetattr.
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: a valid pointer; a non-terminal `fd` just fails.
    if unsafe { libc::tcgetattr(fd, &mut t) } != 0 || t.c_lflag & libc::ECHO == 0 {
        return false;
    }
    *ECHO_SAVED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((fd, t));
    let mut q = t;
    q.c_lflag &= !libc::ECHO;
    // SAFETY: a valid termios.
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &q) };
    true
}

/// Puts back what `echo_off` changed (a no-op when it changed nothing).
pub fn restore_echo_raw() {
    let Ok(mut g) = ECHO_SAVED.try_lock() else {
        return;
    };
    if let Some((fd, t)) = g.take() {
        // SAFETY: a valid termios.
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &t) };
    }
}

/// Puts the echo back (the signal stop's path).
pub fn restore_echo() {
    let saved = ECHO_SAVED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some((fd, t)) = saved {
        // SAFETY: a valid termios.
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &t) };
    }
}

/// One line from `fd`, read a byte at a time with no buffer of ours or
/// std's (std's global stdin buffer keeps every typed line, seed words and
/// passphrases included, until the process ends: FOLLOWUPS
/// `w3-c1-heap-residue`), into a buffer that is replaced, never grown in
/// place, so no earlier copy is freed unwiped. The line end (`\n`, `\r\n`)
/// is dropped; end of input before any byte, an error or bytes that are not
/// UTF-8 give `None`, as `read_line` gave.
pub fn read_line_z(fd: i32) -> Option<zeroize::Zeroizing<String>> {
    checked_line(fd).ok().flatten()
}

/// Root and child must distinguish a malformed line from an absent answer.
pub fn checked_line(fd: i32) -> std::io::Result<Option<zeroize::Zeroizing<String>>> {
    use zeroize::Zeroizing;
    let mut buf: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(1024));
    loop {
        // A signal asked the session to stop: the read ends with `None` (the
        // buffer drops wiped). The stop pipe makes `poll` return; a negative
        // fd (no signals installed) is ignored by `poll`.
        if crate::wipe::stop_requested() {
            return Ok(None);
        }
        let mut p = [
            libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: crate::wipe::stop_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        // SAFETY: two valid pollfds.
        let r = unsafe { libc::poll(p.as_mut_ptr(), 2, -1) };
        if r < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Ok(None);
        }
        if p[0].revents == 0 {
            // Only the stop pipe is ready: the flag is checked again.
            continue;
        }
        let mut b = Zeroizing::new([0u8; 1]);
        // SAFETY: `b` is one valid byte.
        let n = unsafe { libc::read(fd, b.as_mut_ptr().cast(), 1) };
        if n < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Ok(None);
        }
        if n == 0 {
            if buf.is_empty() {
                return Ok(None);
            }
            break;
        }
        if buf.len() == buf.capacity() {
            let mut bigger = Zeroizing::new(Vec::with_capacity(buf.capacity() * 2));
            bigger.extend_from_slice(&buf);
            buf = bigger;
        }
        buf.push(b[0]);
        if b[0] == b'\n' {
            break;
        }
    }
    let end = buf
        .iter()
        .rposition(|c| *c != b'\n' && *c != b'\r')
        .map_or(0, |i| i + 1);
    buf.truncate(end);
    let text = std::str::from_utf8(&buf).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "input is not UTF-8 text")
    })?;
    let mut line = Zeroizing::new(String::with_capacity(text.len()));
    line.push_str(text);
    Ok(Some(line))
}

/// The holder did not give the mainnet answers (ST-NET-06; exit 130 since errata E105: a stop the holder typed).
#[derive(Debug, PartialEq, Eq)]
pub struct Refused;

/// The rule for a network found: a test network warns and goes on; on
/// `main` the sentence and `yes` are asked (§3.4).
pub fn fire(network: &str, names: &str, ui: &mut dyn Ui) -> Result<(), Refused> {
    if network == "main" {
        ui.say(&format!("this computer has a network ({names}): making mainnet keys here is refused. To go on anyway, type this sentence:"));
        ui.say(NET_SENTENCE);
        ui.say("type the sentence above exactly to go on, or anything else to stop:");
        if !ui.ask().is_some_and(|a| matches_rule(&a, NET_SENTENCE)) {
            return Err(Refused);
        }
        ui.say("are you sure? The better way: run mr-sitting on the mr-sitting-stick, or on an offline computer with its network hardware removed. Type yes to go on here anyway, or anything else to stop:");
        if !ui.ask().is_some_and(|a| matches_rule(&a, "yes")) {
            return Err(Refused);
        }
        Ok(())
    } else {
        ui.say(&format!("warning: this computer has a network ({names}): it is not offline. On {network} this is a test run, so mr-sitting goes on; for real funds use the mr-sitting-stick, or an offline computer with its network hardware removed"));
        ui.say(UI_GO_ON);
        let _ = ui.ask();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ms_line_say_control_inert() {
        let mut out = Vec::new();
        super::say_to(&mut out, "a\u{1b}[2Jb\nc").unwrap();
        assert_eq!(out, b"a [2Jb\nc\n");
    }

    /// FOLLOWUPS pp-s1-2: line mode's `ask_hidden` on a terminal turns echo
    /// off for the read: the typed line is not echoed back, and the
    /// terminal's echo is on again afterwards.
    #[test]
    fn ms_hard_line_ask_hidden_no_echo() {
        use super::Ui;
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
        // SAFETY: fd 0 becomes the terminal's slave side; each test is its
        // own process under nextest.
        assert!(unsafe { libc::dup2(s, 0) } >= 0);
        let line = std::thread::spawn(|| super::LineUi.ask_hidden());
        std::thread::sleep(std::time::Duration::from_millis(300));
        let typed = b"hunter2 hunter2\n";
        // SAFETY: `m` is the master side; `typed` is valid.
        unsafe { libc::write(m, typed.as_ptr().cast(), typed.len()) };
        let got = line.join().expect("thread");
        assert_eq!(got.as_deref().map(String::as_str), Some("hunter2 hunter2"));
        // SAFETY: a non-blocking read of the master side.
        unsafe { libc::fcntl(m, libc::F_SETFL, libc::O_NONBLOCK) };
        let mut buf = [0u8; 256];
        // SAFETY: a valid buffer.
        let n = unsafe { libc::read(m, buf.as_mut_ptr().cast(), buf.len()) };
        let seen = if n > 0 { &buf[..n as usize] } else { &[][..] };
        assert!(
            !String::from_utf8_lossy(seen).contains("hunter2"),
            "the typed line was echoed: {seen:?}"
        );
        // SAFETY: a zeroed termios is a valid out-value.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: fd 0 is the slave side.
        assert_eq!(unsafe { libc::tcgetattr(0, &mut t) }, 0);
        assert!(t.c_lflag & libc::ECHO != 0, "echo is restored");
    }

    /// Secret defect w3-c1 (line mode): a typed line is read with no
    /// buffer, so a second reader of the same descriptor still gets the next
    /// line whole; the line end (LF or CRLF) is dropped; a last line with no
    /// end is a line; then the end of input.
    #[test]
    fn ms_line_read_unbuffered() {
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out-buffer.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let data = b"first line\r\nsecond\n\nlast";
        // SAFETY: `fds[1]` is the pipe's write end; `data` is valid.
        unsafe {
            assert_eq!(
                libc::write(fds[1], data.as_ptr().cast(), data.len()),
                data.len() as isize
            );
            libc::close(fds[1]);
        }
        let got: Vec<Option<String>> = (0..5)
            .map(|_| read_line_z(fds[0]).map(|z| z.to_string()))
            .collect();
        // SAFETY: the read end is ours.
        unsafe { libc::close(fds[0]) };
        assert_eq!(
            got,
            [
                Some("first line".to_owned()),
                Some("second".to_owned()),
                Some(String::new()),
                Some("last".to_owned()),
                None
            ]
        );
    }

    use super::{Retest, is_stick, netnames, read_line_z};

    /// A signal's stop ends line mode's wait for a closing check's run.
    #[test]
    fn ms_sig_term_ends_line_run_wait() {
        use super::Ui;
        let (tx, rx) = std::sync::mpsc::channel::<crate::session::RunDone>();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done_tx.send(super::LineUi.run_wait(&rx).is_none());
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        crate::wipe::request_stop();
        assert_eq!(
            done_rx.recv_timeout(std::time::Duration::from_secs(2)),
            Ok(true),
            "the run wait is still blocked 2 s after the stop"
        );
        drop(tx);
    }
    use std::fs;
    use std::path::{Path, PathBuf};

    /// A fake root under `/dev/shm`, removed file by file on drop.
    struct Fake(PathBuf);

    impl Fake {
        fn new(tag: &str) -> Fake {
            let p = PathBuf::from(format!(
                "/dev/shm/mr-sitting-unit-{}-{tag}",
                std::process::id()
            ));
            fs::create_dir_all(&p).unwrap();
            Fake(p)
        }

        fn put(&self, rel: &str, text: &str) {
            let f = self.0.join(rel);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, text).unwrap();
        }

        fn dir(&self, rel: &str) {
            fs::create_dir_all(self.0.join(rel)).unwrap();
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            fn clean(p: &Path) {
                if let Ok(rd) = fs::read_dir(p) {
                    for e in rd.flatten() {
                        let q = e.path();
                        if q.is_dir() {
                            clean(&q);
                        } else {
                            let _ = fs::remove_file(&q);
                        }
                    }
                }
                let _ = fs::remove_dir(p);
            }
            clean(&self.0);
        }
    }

    /// Markers and property all true.
    fn stick(tag: &str) -> Fake {
        let f = Fake::new(tag);
        f.put("etc/os-release", "NAME=x\nID=\"mr-sitting-stick\"\n");
        f.put("proc/sys/kernel/osrelease", "6.1.0-mr-sitting\n");
        f.dir("sys/class/net/lo");
        f.put("proc/modules", "ext4 1 0 - Live 0x0\nvfat 1 0 - Live 0x0\n");
        f.put(
            "lib/modules/6.1.0-mr-sitting/modules.dep",
            "kernel/fs/ext4/ext4.ko.zst: kernel/fs/jbd2/jbd2.ko.zst\nkernel/fs/fat/vfat.ko.xz:\n",
        );
        f
    }

    #[test]
    fn ms_stick_detection() {
        // Markers and property: the stick.
        let f = stick("all");
        assert!(is_stick(&f.0));
        // Markers without the property (a second network device).
        let f = stick("noprop");
        f.dir("sys/class/net/eth0");
        assert!(!is_stick(&f.0));
        // Property without the markers.
        let f = stick("nomark");
        f.put("etc/os-release", "ID=debian\n");
        assert!(!is_stick(&f.0));
        // `/proc/modules` absent counts as no module loaded: the stick.
        let f = stick("nomods");
        fs::remove_file(f.0.join("proc/modules")).unwrap();
        assert!(is_stick(&f.0));
        // A loaded network driver fails the property; `-` and `_` compare equal.
        let f = stick("netmod");
        f.put("proc/modules", "e1000_x 1 0 - Live 0x0\n");
        f.put(
            "lib/modules/6.1.0-mr-sitting/modules.dep",
            "kernel/drivers/net/ethernet/e1000-x.ko.gz:\n",
        );
        assert!(!is_stick(&f.0));
        // A loaded module missing from modules.dep fails the property.
        let f = stick("unlisted");
        f.put("proc/modules", "mystery 1 0 - Live 0x0\n");
        assert!(!is_stick(&f.0));
    }

    #[test]
    fn ms_net_unreadable_fail_closed() {
        let f = Fake::new("noreadable");
        // No `sys/class/net` at all: unreadable.
        assert_eq!(netnames(&f.0), vec!["unreadable".to_owned()]);
        f.dir("sys/class/net/lo");
        assert!(netnames(&f.0).is_empty());
        f.dir("sys/class/net/wg0");
        f.dir("sys/class/net/eth0");
        assert_eq!(netnames(&f.0), vec!["eth0".to_owned(), "wg0".to_owned()]);
    }

    #[test]
    fn ms_net_retest_new_name() {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let mut r = Retest::new(&names(&["eth0"]));
        assert_eq!(r.check(&names(&["eth0"])), None);
        assert_eq!(r.check(&names(&["eth0"])), None);
        assert_eq!(
            r.check(&names(&["eth0", "wg0"])),
            Some("eth0, wg0".to_owned())
        );
        // The new set is accepted: the next test of it is quiet.
        assert_eq!(r.check(&names(&["eth0", "wg0"])), None);
    }
}

#[test]
fn invalid_answer_is_distinct_from_eof() {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let (input, mut output) = std::os::unix::net::UnixStream::pair().unwrap();
    output.write_all(b"\xff\n").unwrap();
    drop(output);
    let fd = input.as_raw_fd();
    assert!(matches!(checked_line(fd), Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
    assert!(matches!(checked_line(fd), Ok(None)));
}
