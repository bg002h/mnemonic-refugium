//! `mr-sitting kit-seed` (kits spec section 4): the second seed plate of one person's seed
//! for a kit. It draws no seed and makes no wallet. The kit marker (4.7) and the check file
//! (3.2) are the only files it keeps.
use crate::brought::{self, Refusal};
use crate::kit_texts as t;
use crate::net::{UI_GO_ON, Ui, matches_rule};
use crate::picotool::Runner;
use crate::sealed_io::{self, Erased, PlatesKey};
use crate::wipe::{self, Ram};
use mr_codec::app::root::EMPTY_LINE;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::blob::SealPlate;
use mr_codec::sitting::kit_files::{self as kf, KitRequest, KitSeed};
use mr_codec::sitting::payload::Plate;
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// The TUI's task heading (spec 4.1 item 6).
pub(crate) const HEADING: &str = "Make a second seed plate";
/// The title of the typed plate's form (spec 4.2).
const FORM_TITLE: &str = "Second seed plate";

type Entropy = Zeroizing<Vec<u8>>;

/// The request as read: its bytes and what they say.
pub(crate) struct Request {
    pub(crate) bytes: Vec<u8>,
    pub(crate) parsed: KitRequest,
}

/// What a run reaches outside itself (spec section 14).
pub(crate) struct Env {
    pub(crate) rng: sealed_io::Rng,
    /// The runtime folder, or KS-05's reason.
    pub(crate) runtime: Result<PathBuf, String>,
    pub(crate) runner: Runner,
    /// The folder of the kit markers.
    pub(crate) markers: Option<PathBuf>,
    /// Writes the check file's bytes into the file just made.
    pub(crate) write: fn(&mut File, &[u8]) -> std::io::Result<()>,
}

impl Env {
    #[allow(deprecated)] // `home_dir`: Linux only, as the sitting's marker.
    fn real() -> Env {
        let runtime = wipe::runtime_dir().ok_or_else(|| {
            let why = match std::env::var_os("XDG_RUNTIME_DIR") {
                None => t::WHY_NO_FOLDER_UNSET,
                // SAFETY: `geteuid` has no preconditions.
                Some(x) if wipe::foreign_folder(Path::new(&x), unsafe { libc::geteuid() }) => {
                    t::WHY_NO_FOLDER_FOREIGN
                }
                Some(_) => t::WHY_NO_FOLDER_NOT_RAM,
            };
            t::WHY_NO_FOLDER.replace("{}", why)
        });
        Env {
            rng: crate::session::os_rng,
            runtime,
            runner: Runner::current(),
            markers: crate::marker::state_dir(
                std::env::var_os("XDG_STATE_HOME").as_deref(),
                std::env::home_dir().as_deref(),
            )
            .map(|d| d.join("refugium/kits")),
            write: |f, b| f.write_all(b),
        }
    }
}

/// `tpl` with each `<...>` place named in `with` filled, in one pass (a filled text is not
/// read again). The buffer is sized first, so no copy of a secret is left behind.
fn fill(tpl: &str, with: &[(&str, &str)]) -> Zeroizing<String> {
    let extra: usize = with.iter().map(|(_, v)| v.len()).sum();
    let mut out = Zeroizing::new(String::with_capacity(tpl.len() + 2 * extra + 16));
    let mut rest = tpl;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match with.iter().find(|(k, _)| rest.starts_with(k)) {
            Some((k, v)) => {
                out.push_str(v);
                rest = &rest[k.len()..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// KS-07's `<reason>` and KS-21's `<why>`: the reader's refusal.
pub(crate) fn reader_reason(r: &Refusal) -> String {
    match r {
        Refusal::Count(n) => t::REASON_COUNT.replace("{}", &n.to_string()),
        r => r.plate_reason(0),
    }
}

/// Spec 4.1 items 3 and 4: the request (KS-40, KS-42, KS-41) and the check file's path
/// (KS-43). `Err`: the refusal and its code.
pub(crate) fn start_files(request: &Path, check: &Path) -> Result<Request, (String, u8)> {
    use mr_cli::exit_codes as x;
    use std::io::Read as _;
    let path = request.display().to_string();
    let mut bytes = Vec::new();
    File::open(request)
        .and_then(|f| f.take(kf::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| {
            let e = e.to_string();
            let text = fill(t::KS_40, &[("<path>", &path), ("<os error>", &e)]);
            (text.to_string(), x::IO)
        })?;
    let parsed = kf::read_request(&bytes).map_err(|e| {
        let text = match e {
            kf::KitFileError::Version(l) => fill(t::KS_42, &[("<path>", &path), ("<line 1>", &l)]),
            kf::KitFileError::Line(e) => fill(
                t::KS_41,
                &[
                    ("<path>", &path),
                    ("<n>", &e.line.to_string()),
                    ("<reason>", &e.reason),
                ],
            ),
        };
        (text.to_string(), x::INVALID)
    })?;
    let shown = check.display().to_string();
    let k43 = |why: &str| {
        fill(
            t::KS_43,
            &[
                ("<path>", &shown),
                (
                    "<it already exists; name a new file, or its folder does not exist>",
                    why,
                ),
            ],
        )
        .to_string()
    };
    if std::fs::symlink_metadata(check).is_ok() {
        return Err((k43(t::K43_EXISTS), x::REFUSED));
    }
    if !folder_of(check).is_dir() {
        return Err((k43(t::K43_NO_FOLDER), x::IO));
    }
    Ok(Request { bytes, parsed })
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Through `net::say_to`: a refusal can hold text from a file or a path.
fn say_err(text: &str) {
    let _ = crate::net::say_to(&mut std::io::stderr().lock(), text);
}

/// The command: spec 4.1 in its order, then the run.
pub(crate) fn command(request: &Path, check: &Path, exact: bool) -> u8 {
    // As `verify` (4.1 item 2): the signal set before anything.
    wipe::install_signals_bare();
    let mut found = Vec::new();
    let lock = match crate::sit::session_lock(&mut found) {
        Ok(l) => l,
        Err(crate::sit::Refusal(text, code)) => {
            say_err(&text);
            return code;
        }
    };
    let code = locked(request, check, exact, &found);
    // The lock is held until here, the end of the run.
    drop(lock);
    code
}

fn locked(request: &Path, check: &Path, exact: bool, found: &[String]) -> u8 {
    use std::io::IsTerminal as _;
    if !found.is_empty() {
        for text in found {
            say_err(text);
        }
        say_err(UI_GO_ON);
        let answer = crate::net::ask_line();
        let stop = answer.as_ref().is_some_and(|a| matches_rule(a, "stop"));
        if stop {
            wipe::typed_stop::<()>();
        }
        if answer.is_none() || stop {
            say_err(t::KS_34);
            return wipe::stop_code();
        }
    }
    let r = match start_files(request, check) {
        Ok(r) => r,
        Err((text, code)) => {
            say_err(&format!("mr-sitting: {text}"));
            return code;
        }
    };
    if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
        say_err(&format!("mr-sitting: {}", t::KS_46));
        return mr_cli::exit_codes::REFUSED;
    }
    // Spec 4.1 item 6: the host checks of `verify`, on the request's network.
    let mut preflight = crate::net::HostPrompts::new(true);
    if let Err(code) = crate::start::host_checks_code(r.parsed.network.as_str(), &mut preflight) {
        if wipe::stop_requested() && !crate::hardening::q7_stopped() {
            return wipe::stop_code();
        }
        say_err(&crate::start::refused_text());
        return code;
    }
    let env = Env::real();
    let mut tui = crate::tui::Tui::start(true);
    let code = run(&r, check, exact, &mut tui, &env);
    drop(tui);
    wipe::wipe_texts_shown();
    code
}

/// The run stops; the 4.6 text follows from [`Run::place`].
struct Stop;
type R<T> = Result<T, Stop>;

/// The `Ui` of `kit-seed`: a line that is `stop` alone is a typed stop at every prompt but
/// the hidden ones (spec 4.2 "Answers"), inside a typed plate and at the shared erase
/// prompt too; a new screen keeps the task heading.
struct StopUi<'a>(&'a mut dyn Ui);

impl Ui for StopUi<'_> {
    fn say(&mut self, text: &str) {
        self.0.say(text);
    }
    fn say_final(&mut self, text: &str) {
        self.0.say_final(text);
    }
    fn ask(&mut self) -> Option<String> {
        match self.0.ask() {
            Some(a) if matches_rule(&a, "stop") => wipe::typed_stop(),
            a => a,
        }
    }
    fn ask_z(&mut self) -> Option<Zeroizing<String>> {
        match self.0.ask_z() {
            Some(a) if matches_rule(&a, "stop") => wipe::typed_stop(),
            a => a,
        }
    }
    fn ask_hidden(&mut self) -> Option<Zeroizing<String>> {
        self.0.ask_hidden()
    }
    fn seed_scan_line(&mut self, line: Zeroizing<String>) -> Option<Zeroizing<String>> {
        self.0.seed_scan_line(line)
    }
    fn screen(&mut self) {
        self.0.screen();
        self.0.task_heading(HEADING);
    }
    fn task_heading(&mut self, title: &'static str) {
        self.0.task_heading(title);
    }
    fn seed_form(&mut self, form: crate::tui::seed_form::SeedForm) {
        self.0.seed_form(form);
    }
    fn block(&mut self, on: bool) {
        self.0.block(on);
    }
    fn is_tui(&self) -> bool {
        self.0.is_tui()
    }
}

#[derive(Clone, Copy)]
enum Way {
    Steel,
    Paper,
    Have,
}

/// How the steel route ended.
enum Steel {
    /// The new plate matched.
    Done,
    /// The holder changed to paper.
    Paper,
    /// The six words could not be drawn: KS-04 again.
    Again,
}

/// The plates password of a steel run: its words, and the key once the salt is drawn.
struct Password {
    words: Zeroizing<String>,
    key: Option<PlatesKey>,
}

struct Run<'a> {
    ui: StopUi<'a>,
    r: &'a Request,
    env: &'a Env,
    ram: Option<Ram>,
    chosen: usize,
    // What 4.6's table asks about.
    /// At KS-30 or KS-31.
    at_marker: bool,
    /// The erase KS-30 asks for has not read back blank.
    earlier: bool,
    /// This run's first load was tried.
    wrote: bool,
    /// The erase of this run's load read back blank.
    blank: bool,
    /// The way out of that erase was used.
    left: bool,
    /// The new copy was answered `matches`.
    matched: bool,
    /// K8 done: the path and the code.
    done: Option<(String, String)>,
    /// KS-06 was asked: KS-45 ends the run.
    asked: bool,
    /// KS-32 was said.
    no_marker_said: bool,
    /// `--passphrase-exact`.
    exact: bool,
    /// The refusal of a passphrase that holds only spaces (errata E196); it
    /// ends the run, exit 8.
    refused: Option<String>,
}

/// Runs the steps of 4.2 on `ui`; every ending text goes to `say_final`. The exit code.
pub(crate) fn run(r: &Request, check: &Path, exact: bool, ui: &mut dyn Ui, env: &Env) -> u8 {
    let mut run = Run {
        ui: StopUi(ui),
        r,
        env,
        ram: None,
        chosen: 0,
        at_marker: false,
        earlier: false,
        wrote: false,
        blank: false,
        left: false,
        matched: false,
        done: None,
        asked: false,
        no_marker_said: false,
        exact,
        refused: None,
    };
    run.ui.screen();
    let result = run.steps(check);
    run.end(result.is_ok())
}

fn copy_stop_text(wrote: bool, blank: bool, matched: bool) -> &'static str {
    if wrote && !blank {
        t::KS_35
    } else if matched {
        t::KS_36
    } else if !wrote {
        t::KS_34
    } else {
        t::KS_38
    }
}

impl<'a> Run<'a> {
    /// 4.6: the valve's text, a RAM file that could not be wiped, one text of the table (or
    /// KS-26), KS-45; the code of 4.8.
    fn end(mut self, done: bool) -> u8 {
        let stopping = crate::valve::stopping();
        let ok = done && !stopping && !wipe::stop_requested();
        let code = if stopping {
            mr_cli::exit_codes::IO
        } else if ok {
            0
        } else if self.refused.is_some() {
            mr_cli::exit_codes::REFUSED
        } else {
            wipe::stop_code()
        };
        let mut last: Vec<String> = self.refused.take().into_iter().collect();
        if stopping {
            last.push(crate::valve::st_hard_11_now(false));
        }
        let code = match self.ram.take() {
            Some(ram) => ram.wipe(code, &mut |t| last.push(t.to_owned())),
            None => code,
        };
        let text = if ok {
            self.text(t::KS_26)
        } else {
            let (path, code) = self.done.clone().unwrap_or_default();
            self.text_with(self.place(), &[("<path>", &path), ("<code>", &code)])
        };
        last.push(text.to_string());
        if self.asked {
            last.push(t::KS_45.to_owned());
        }
        for text in &last {
            self.ui.say_final(text);
        }
        code
    }

    /// 4.6's table, its rows in order.
    fn place(&self) -> &'static str {
        if self.done.is_some() {
            t::KS_37
        } else if self.at_marker || (self.earlier && !self.wrote) {
            t::KS_39
        } else {
            copy_stop_text(self.wrote, self.blank, self.matched)
        }
    }

    // ---- asking

    fn say(&mut self, text: &str) {
        self.ui.say(text);
    }
    /// An answer; the end of input, or a run marked stopping (E-OS-1.3), is the stop.
    fn got<T>(v: Option<T>) -> R<T> {
        match v {
            Some(x) if !crate::valve::stopping() => Ok(x),
            _ => Err(Stop),
        }
    }
    fn ask(&mut self) -> R<Zeroizing<String>> {
        let a = self.ui.ask_z();
        Self::got(a)
    }
    /// The valve's consent before a secret is read (4.1 item 6).
    fn gate(&mut self) -> R<()> {
        if crate::valve::stopping() {
            return Err(Stop);
        }
        match crate::hardening::valve_gate(&mut self.ui) {
            crate::hardening::Consent::Given => Ok(()),
            crate::hardening::Consent::Refused => {
                wipe::typed_stop::<()>();
                Err(Stop)
            }
            crate::hardening::Consent::EndOfInput => Err(Stop),
        }
    }
    /// `text`, then a passphrase, as a reading verb takes it (errata E196).
    fn hidden(&mut self, text: &str) -> R<Zeroizing<String>> {
        self.gate()?;
        self.say(text);
        let a = self.ui.ask_hidden();
        let pass = Self::got(a)?;
        if self.exact {
            return Ok(pass);
        }
        match mr_cli::passphrase::read_with_note("the prompt", EMPTY_LINE, pass, &mut false) {
            Ok((pass, note)) => {
                if let Some(note) = note {
                    self.say(&note);
                }
                Ok(pass)
            }
            Err(f) => {
                self.refused = Some(format!("mr-sitting: {}", f.message));
                Err(Stop)
            }
        }
    }
    /// ST-UI-01 and one line.
    fn go_on(&mut self) -> R<()> {
        self.say(UI_GO_ON);
        self.ask().map(|_| ())
    }
    fn links(&mut self, links: &[String]) -> R<()> {
        if links.is_empty() {
            return Ok(());
        }
        for l in links {
            self.say(l);
        }
        self.go_on()
    }
    /// `text` until one of `words` is typed.
    fn word(&mut self, text: &str, words: &[&'static str]) -> R<&'static str> {
        loop {
            self.say(text);
            let a = self.ask()?;
            if let Some(w) = words.iter().find(|w| matches_rule(&a, w)) {
                return Ok(w);
            }
        }
    }

    // ---- the chosen seed

    fn seed(&self) -> &'a KitSeed {
        &self.r.parsed.seeds[self.chosen]
    }
    /// `tpl` with `<L>`, `<name>` and `<NAME>` of the chosen seed, and `more`.
    fn text_with(&self, tpl: &str, more: &[(&str, &str)]) -> Zeroizing<String> {
        let s = self.seed();
        let (letter, upper) = (s.letter.to_string(), s.name.to_uppercase());
        let mut with: Vec<(&str, &str)> =
            vec![("<L>", &letter), ("<name>", &s.name), ("<NAME>", &upper)];
        with.extend_from_slice(more);
        fill(tpl, &with)
    }
    fn text(&self, tpl: &str) -> Zeroizing<String> {
        self.text_with(tpl, &[])
    }

    // ---- 4.7, the kit marker

    fn marker(&self) -> Option<PathBuf> {
        let dir = self.env.markers.as_ref()?;
        Some(dir.join(format!("{}.marker", self.r.parsed.set)))
    }
    fn mark(&self, word: &str) -> bool {
        self.marker()
            .is_some_and(|p| crate::marker::append(&p, word).is_ok())
    }
    /// Whether the last known word is `loaded` or `left`; a marker that cannot be read
    /// counts as none.
    fn marker_open(&self) -> bool {
        let text = self
            .marker()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let last = text
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .filter(|w| matches!(*w, "loaded" | "erased" | "left"))
            .last();
        matches!(last, Some("loaded" | "left"))
    }

    /// The RAM-only folder, made at its first use and kept to the end; `Err` is the reason.
    fn folder(&mut self) -> Result<(), String> {
        if self.ram.is_some() {
            return Ok(());
        }
        let runtime = self.env.runtime.clone()?;
        match Ram::create(&runtime) {
            Ok(r) => {
                self.ram = Some(r);
                Ok(())
            }
            Err(e) => Err(t::WHY_FOLDER
                .replace("{path}", &runtime.join(Ram::NAME).display().to_string())
                .replace("{e}", &e.to_string())),
        }
    }

    /// An earlier run may have left the SeedHammer loaded: KS-30.
    fn earlier_load(&mut self) -> R<()> {
        if !self.marker_open() {
            return Ok(());
        }
        self.earlier = true;
        loop {
            self.at_marker = true;
            self.say(t::KS_30);
            let a = self.ask()?;
            if matches_rule(&a, "erase") {
                if let Err(why) = self.folder() {
                    self.say(&fill(t::KS_30A, &[("<why>", &why)]));
                    continue;
                }
                self.at_marker = false;
                if self.erase(t::KS_28A, false)? {
                    self.earlier = false;
                    self.word(t::KS_29, &["destroyed"])?;
                }
                return Ok(());
            }
            if matches_rule(&a, "gone") {
                self.say(t::KS_31);
                let a = self.ask()?;
                if matches_rule(&a, "y") || matches_rule(&a, "yes") {
                    self.mark("erased");
                    self.at_marker = false;
                    self.earlier = false;
                    return Ok(());
                }
            }
        }
    }

    /// The sitting's erase (4.4 step 6): `true` blank, `false` the way out. `own`: the erase
    /// of this run's load.
    fn erase(&mut self, way_out: &str, own: bool) -> R<bool> {
        let way_out = if own {
            self.text(way_out)
        } else {
            Zeroizing::new(way_out.to_owned())
        };
        let mut failed = false;
        match sealed_io::erase(
            &mut self.ui,
            &self.env.runner,
            self.ram.as_ref(),
            "kit sitting",
            &way_out,
            &mut failed,
        ) {
            Erased::Stopped => Err(Stop),
            Erased::Blank => {
                self.mark("erased");
                if own {
                    self.blank = true;
                    self.earlier = false;
                }
                Ok(true)
            }
            Erased::Left => {
                self.mark("left");
                if own {
                    self.left = true;
                }
                self.go_on()?;
                Ok(false)
            }
        }
    }

    /// This run's erase, and KS-29 after a blank read-back.
    fn erase_own(&mut self) -> R<()> {
        if self.erase(t::KS_28, true)? {
            self.word(t::KS_29, &["destroyed"])?;
        }
        Ok(())
    }

    // ---- K1, K2

    /// K1: whose kit.
    fn whose(&mut self) -> R<()> {
        let fold = |s: &str| {
            s.split([' ', '\t'])
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let seeds = &self.r.parsed.seeds;
        let list: Vec<String> = seeds
            .iter()
            .enumerate()
            .map(|(n, s)| format!("{}  {}, SEED {}", n + 1, s.name, s.letter))
            .collect();
        let mut show = true;
        loop {
            if show {
                self.say(t::KS_01);
                for l in &list {
                    self.say(l);
                }
            }
            let a = self.ask()?;
            let a = a.trim_matches([' ', '\t']);
            show = a.is_empty();
            if show {
                continue;
            }
            // Digits are always a number, whatever the names are.
            let hits: Vec<usize> = if a.bytes().all(|b| b.is_ascii_digit()) {
                a.parse::<usize>()
                    .ok()
                    .filter(|n| (1..=list.len()).contains(n))
                    .map(|n| n - 1)
                    .into_iter()
                    .collect()
            } else {
                (0..list.len())
                    .filter(|&k| fold(&seeds[k].name) == fold(a))
                    .collect()
            };
            match hits[..] {
                [k] => {
                    self.chosen = k;
                    return Ok(());
                }
                [] => self.say(&fill(t::KS_02, &[("<answer>", a)])),
                _ => self.say(&fill(t::KS_03, &[("<answer>", a)])),
            }
        }
    }

    /// K2: how the second copy is made.
    fn how(&mut self) -> R<Way> {
        loop {
            let text = self.text(t::KS_04);
            self.say(&text);
            let a = self.ask()?;
            if matches_rule(&a, "paper") {
                return Ok(Way::Paper);
            }
            if matches_rule(&a, "have") {
                return Ok(Way::Have);
            }
            if !matches_rule(&a, "steel") {
                continue;
            }
            // The folder first, then picotool.
            let ready = self.folder().and_then(|()| {
                self.env
                    .runner
                    .usable()
                    .map_err(|e| t::WHY_PICOTOOL.replace("{}", &e))
            });
            match ready {
                Ok(()) => return Ok(Way::Steel),
                Err(why) => self.say(&fill(t::KS_05, &[("<why>", &why)])),
            }
        }
    }

    // ---- K3, 4.3

    /// Whether `entropy` with `pass` is the seed of block `k`: its letter, and for every key
    /// its fingerprint (unless all zero) and the public key and chain code at its path.
    fn matches(&self, k: usize, entropy: &[u8], pass: &str) -> bool {
        let block = &self.r.parsed.seeds[k];
        if brought::letter_of(entropy) != block.letter {
            return false;
        }
        let seed = seed_of(entropy, pass);
        block.keys.iter().all(|key| {
            (key.fingerprint.to_bytes() == [0; 4] || key.fingerprint == seed.master_fingerprint())
                && seed
                    .xpub_at(&key.path, self.r.parsed.network)
                    .is_ok_and(|x| {
                        mr_codec::render::seat_key(&x) == mr_codec::render::seat_key(&key.xpub)
                    })
        })
    }

    /// The first other block in file order that `entropy` matches with no passphrase.
    fn other(&self, entropy: &[u8]) -> Option<usize> {
        (0..self.r.parsed.seeds.len()).find(|&k| k != self.chosen && self.matches(k, entropy, ""))
    }

    /// `<M>` and `<other name>` of block `k` in `tpl`.
    fn text_other(&self, tpl: &str, k: usize) -> Zeroizing<String> {
        let s = &self.r.parsed.seeds[k];
        self.text_with(
            tpl,
            &[("<M>", &s.letter.to_string()), ("<other name>", &s.name)],
        )
    }

    /// KS-11, KS-12: the seed's own passphrase, until it matches or an empty answer.
    fn own_passphrase(&mut self, entropy: &[u8]) -> R<bool> {
        let text = self.text(t::KS_11);
        let mut pass = self.hidden(&text)?;
        loop {
            if pass.is_empty() {
                return Ok(false);
            }
            if self.matches(self.chosen, entropy, &pass) {
                return Ok(true);
            }
            pass = self.hidden(t::KS_12)?;
        }
    }

    /// 4.3's table. `None`: K3 again.
    fn judge(&mut self, typed: Entropy) -> R<Option<(Entropy, kf::From, kf::Passphrase)>> {
        use kf::{From, Passphrase};
        let k = self.chosen;
        let letter = self.seed().letter;
        let mut found = None;
        if self.matches(k, &typed, "") {
            found = Some((typed, From::Plate, Passphrase::None));
        } else if let Some(m) = self.other(&typed) {
            let text = self.text_other(t::KS_09, m);
            self.say(&text);
            // The seed form covers the screen: the text is held until Enter.
            self.go_on()?;
            return Ok(None);
        } else if typed.len() == 32
            && brought::letter_of(&typed) == 'A'
            && letter != 'A'
            && matches!(mr_codec::seeds::mask_of(&typed), m if m == 0
                || m & mr_codec::app::root::mask_of_letters(&[letter.to_string()]) != 0)
        {
            let network = self.r.parsed.network;
            let mut grown = regrow(&typed, "", letter, network);
            let hit = self.matches(k, &grown, "");
            if hit {
                found = Some((grown, From::Root, Passphrase::None));
            } else {
                let mut root_pass = self.hidden(t::KS_10)?;
                loop {
                    grown = regrow(&typed, &root_pass, letter, network);
                    drop(root_pass);
                    if self.matches(k, &grown, "") {
                        found = Some((grown, From::Root, Passphrase::None));
                        break;
                    }
                    if self.own_passphrase(&grown)? {
                        found = Some((grown, From::Root, Passphrase::Typed));
                        break;
                    }
                    root_pass = self.hidden("No match. Retry the root passphrase (hidden), or press Enter to read the plate again:")?;
                    if root_pass.is_empty() {
                        break;
                    }
                }
            }
        } else if brought::letter_of(&typed) == letter && self.own_passphrase(&typed)? {
            found = Some((typed, From::Plate, Passphrase::Typed));
        }
        let text = self.text(if found.is_some() { t::KS_08 } else { t::KS_13 });
        self.say(&text);
        if found.is_none() {
            self.go_on()?;
        }
        Ok(found)
    }

    /// One read of a typed plate by `verify`'s reader, `prompt` its text and instruction.
    fn read_plate(&mut self, prompt: &str) -> R<Result<Entropy, Refusal>> {
        let read = crate::verify::read_typed(
            &mut self.ui,
            prompt,
            FORM_TITLE,
            prompt.to_owned(),
            String::new(),
            &mut self.asked,
        );
        Self::got(read)
    }

    /// K3: the plate from the box.
    fn plate(&mut self) -> R<(Entropy, kf::From, kf::Passphrase)> {
        let mut prompt = self.text(t::KS_06);
        loop {
            match self.read_plate(&prompt)? {
                // An empty first line: the text again, nothing judged.
                Err(Refusal::Count(0)) => {}
                Err(r) => prompt = fill(t::KS_07, &[("<reason>", &reader_reason(&r))]),
                Ok(typed) => match self.judge(typed)? {
                    Some(found) => return Ok(found),
                    None => prompt = self.text(t::KS_06),
                },
            }
        }
    }

    // ---- K5, K6, K7

    /// KS-21 until one of `letters` is typed.
    fn choice(&mut self, reason: &str, choices: &str, letters: &str) -> R<char> {
        let text = fill(t::KS_21, &[("<reason>", reason), ("<choices>", choices)]);
        loop {
            self.say(&text);
            let a = self.ask()?;
            if let Some(c) = letters.chars().find(|c| matches_rule(&a, &c.to_string())) {
                return Ok(c);
            }
        }
    }

    /// The type-back from paper or of a copy held (KS-44, KS-20): `true` it matches, `false`
    /// the answer `e`.
    fn typed_copy(&mut self, prompt: &str, choices: &str, letters: &str, e: &Entropy) -> R<bool> {
        let prompt = self.text(prompt);
        loop {
            let reason = match self.read_plate(&prompt)? {
                Err(Refusal::Count(0)) => continue,
                Ok(typed) if *typed == **e => {
                    self.matched = true;
                    let text = self.text(t::KS_19);
                    self.say(&text);
                    return Ok(true);
                }
                Ok(typed) => self.wrong_seed(&typed).0,
                Err(r) => t::REASON_UNREAD.replace("{}", &reader_reason(&r)),
            };
            if self.choice(&reason, choices, letters)? == 'e' {
                return Ok(false);
            }
        }
    }

    /// KS-21's reason for a seed that is not this one, and whose it is.
    fn wrong_seed(&self, typed: &[u8]) -> (String, Option<usize>) {
        match self.other(typed) {
            Some(m) => {
                let s = &self.r.parsed.seeds[m];
                let reason = t::REASON_OTHER
                    .replace("{M}", &s.letter.to_string())
                    .replace("{other}", &s.name);
                (reason, Some(m))
            }
            None => (
                t::REASON_NOT.replace("{}", &self.seed().letter.to_string()),
                None,
            ),
        }
    }

    /// KS-15, KS-16: the six words of this run, typed back. `None`: they could not be drawn.
    fn password(&mut self) -> R<Option<Password>> {
        let mut bits = Zeroizing::new([0u8; 9]);
        if let Err(e) = (self.env.rng)(bits.as_mut()) {
            let why = t::WHY_RNG.replace("{}", &e.to_string());
            self.say(&fill(t::KS_05, &[("<why>", &why)]));
            return Ok(None);
        }
        let words = mr_codec::sitting::sealed::words_from_bits(bits.as_ref(), 6);
        loop {
            self.gate()?;
            let text = fill(t::KS_15, &[("<six words>", &words)]);
            self.say(&text);
            let a = self.ui.ask_z();
            let a = Self::got(a)?;
            // Compared in place: no copy of the six words is made.
            if a.split_whitespace().count() == words.split(' ').count()
                && a.split_whitespace()
                    .zip(words.split(' '))
                    .all(|(x, w)| x.eq_ignore_ascii_case(w))
            {
                break;
            }
            self.say(t::KS_16);
        }
        // They are on paper: the screen is cleared.
        self.ui.screen();
        let key = sealed_io::key(self.env.rng, &words).ok();
        Ok(Some(Password { words, key }))
    }

    /// 4.4 step 2: KS-17, the plates file and the load. `false`: the holder changed to paper.
    fn load(&mut self, records: &[SealPlate], pw: &mut Password) -> R<bool> {
        loop {
            self.say(t::KS_17);
            let a = self.ask()?;
            if matches_rule(&a, "paper") {
                if self.wrote {
                    self.erase_own()?;
                }
                return Ok(false);
            }
            if !a.trim_matches([' ', '\t']).is_empty() {
                continue;
            }
            if !sealed_io::check(&mut self.ui, &self.env.runner) {
                continue;
            }
            let key = match pw.key.take() {
                Some(k) => Ok(k),
                None => sealed_io::key(self.env.rng, &pw.words),
            };
            let written = sealed_io::steel_write(
                self.ram.as_ref(),
                records,
                key.as_ref()
                    .map_err(|e| std::io::Error::new(e.kind(), e.to_string())),
                6,
                self.env.rng,
                false,
            );
            pw.key = key.ok();
            let links = match written {
                Ok(links) => links,
                Err((warning, links)) => {
                    for l in warning.lines() {
                        self.say(l);
                    }
                    self.links(&links)?;
                    continue;
                }
            };
            self.links(&links)?;
            if !self.mark("loaded") && !self.no_marker_said {
                self.no_marker_said = true;
                self.say(t::KS_32);
            }
            // From here the SeedHammer may hold the seed.
            self.wrote = true;
            self.blank = false;
            let loaded = sealed_io::load(&mut self.ui, &self.env.runner, self.ram.as_ref());
            self.wipe_plates()?;
            if loaded {
                return Ok(true);
            }
        }
    }

    /// The plates file is wiped after the write.
    fn wipe_plates(&mut self) -> R<()> {
        let Some(ram) = self.ram.as_ref() else {
            return Ok(());
        };
        let mut said = Vec::new();
        let link = ram.wipe_one("plates", &mut |t| said.push(t.to_owned()));
        for l in &said {
            self.say(l);
        }
        self.links(&link.into_iter().collect::<Vec<_>>())
    }

    /// KS-18: the block typed from the new steel, lower case, on one line.
    fn steel_line(&mut self) -> R<Zeroizing<String>> {
        let text = self.text(t::KS_18);
        loop {
            self.gate()?;
            self.say(&text);
            self.ui.block(true);
            let mut all = Zeroizing::new(String::with_capacity(4096));
            loop {
                self.gate()?;
                let line = self.ui.ask_z();
                let line = Self::got(line)?;
                if line.trim().is_empty() {
                    break;
                }
                if !all.is_empty() {
                    all.push(' ');
                }
                all.push_str(&line);
            }
            self.ui.block(false);
            if !all.is_empty() {
                return Ok(Zeroizing::new(
                    all.trim_matches([' ', '\t']).to_ascii_lowercase(),
                ));
            }
        }
    }

    /// 4.4: the six words, the load, the cut, the type-back and the erase.
    fn steel(&mut self, e: &Entropy) -> R<Steel> {
        let Some(mut pw) = self.password()? else {
            return Ok(Steel::Again);
        };
        let ms1 = Zeroizing::new(
            mr_codec::root::entropy_plate_string(e).expect("an entropy plate string"),
        );
        let letter = self.seed().letter;
        let records = [SealPlate {
            title: crate::titles::steel_title(&Plate::Key(letter), letter),
            ms1,
        }];
        if !self.load(&records, &mut pw)? {
            return Ok(Steel::Paper);
        }
        loop {
            let typed = self.steel_line()?;
            // Sized first, so no copy of the typed line is left behind.
            let mut stripped = Zeroizing::new(String::with_capacity(typed.len()));
            stripped.extend(typed.chars().filter(|c| !matches!(c, ' ' | '\t')));
            let words = typed.split_whitespace().count();
            if !stripped.is_empty()
                && stripped.chars().all(|c| c.is_ascii_lowercase())
                && matches!(words, 12 | 24)
            {
                self.say(sealed_io::ST_SH_09);
                continue;
            }
            let (reason, other) = match brought::parse(&stripped) {
                Ok(typed) if *typed == **e => {
                    self.matched = true;
                    let text = self.text(t::KS_19);
                    self.say(&text);
                    self.go_on()?;
                    self.erase_own()?;
                    return Ok(Steel::Done);
                }
                Ok(typed) => self.wrong_seed(&typed),
                Err(r @ Refusal::Unread(_)) => {
                    (t::REASON_UNREAD.replace("{}", &reader_reason(&r)), None)
                }
                // Steel holds no words: always the `ms1` reason.
                Err(_) => (
                    t::REASON_UNREAD.replace("{}", &reader_reason(&Refusal::Ms1)),
                    None,
                ),
            };
            let choice = self.choice(&reason, t::CHOICES_STEEL, "aewp")?;
            if choice == 'a' {
                continue;
            }
            let warn = match other {
                Some(m) => self.text_other(t::KS_27A, m),
                None => self.text(t::KS_27),
            };
            self.word(&warn, &["destroyed", "none"])?;
            match choice {
                'w' => {
                    if !self.load(&records, &mut pw)? {
                        return Ok(Steel::Paper);
                    }
                }
                'p' => {
                    self.erase_own()?;
                    return Ok(Steel::Paper);
                }
                _ => {}
            }
        }
    }

    /// 4.5: the plate on the screen, the clear, the type-back.
    fn paper(&mut self, e: &Entropy) -> R<()> {
        let words = seed_of(e, "").words_text();
        let ms1 = Zeroizing::new(
            mr_codec::root::entropy_plate_string(e).expect("an entropy plate string"),
        );
        let letter = self.seed().letter;
        let title = crate::titles::page_title(&Plate::Key(letter), letter);
        loop {
            self.say(t::KS_33);
            self.say(&title);
            for line in crate::titles::word_lines(&words) {
                self.say(&line);
            }
            for line in crate::titles::ms1_lines(&ms1) {
                self.say(&line);
            }
            if !self.ask()?.trim_matches([' ', '\t']).is_empty() {
                continue;
            }
            self.ui.screen();
            if self.typed_copy(t::KS_44, t::CHOICES_PAPER, "ae", e)? {
                return Ok(());
            }
        }
    }

    // ---- K8, K9

    fn check_file(&mut self, check: &Path, bytes: &[u8]) -> R<()> {
        let mut path = check.to_path_buf();
        let code = kf::check_code(bytes);
        loop {
            let Err(why) = write_check(&path, bytes, self.env.write) else {
                break;
            };
            let text = fill(
                t::KS_22,
                &[("<path>", &path.display().to_string()), ("<why>", &why)],
            );
            loop {
                self.say(&text);
                let a = self.ask()?;
                let a = a.trim();
                if a.is_empty() {
                    break;
                }
                // Only a path's start is a path: a seed or a passphrase typed here by
                // mistake must not become a file's name.
                if ["/", "./", "../"].iter().any(|p| a.starts_with(p)) {
                    path = PathBuf::from(a);
                    break;
                }
            }
        }
        let shown = path.display().to_string();
        self.done = Some((shown.clone(), code.clone()));
        self.say(&fill(t::KS_23, &[("<path>", &shown), ("<code>", &code)]));
        let bare = |s: &str| {
            s.chars()
                .filter(|c| !matches!(c, ' ' | '\t' | '-'))
                .collect::<String>()
                .to_ascii_uppercase()
        };
        loop {
            self.say(t::KS_24);
            if bare(&self.ask()?) == bare(&code) {
                return Ok(());
            }
            self.say(t::KS_25);
        }
    }

    /// 4.2.
    fn steps(&mut self, check: &Path) -> R<()> {
        self.earlier_load()?;
        self.whose()?;
        let mut way = self.how()?;
        let (e, from, passphrase) = self.plate()?;
        let text = self.text(t::KS_14);
        self.word(&text, &["away"])?;
        let copy = loop {
            match way {
                Way::Steel => match self.steel(&e)? {
                    Steel::Done => break kf::CopyKind::Steel,
                    Steel::Paper => way = Way::Paper,
                    Steel::Again => way = self.how()?,
                },
                Way::Paper => {
                    self.paper(&e)?;
                    break kf::CopyKind::Paper;
                }
                Way::Have => {
                    self.typed_copy(t::KS_20, "", "a", &e)?;
                    break kf::CopyKind::Have;
                }
            }
        };
        let seed = self.seed();
        let parsed = &self.r.parsed;
        let file = kf::CheckFile {
            request: parsed.request.clone(),
            request_sha256: kf::request_sha256(&self.r.bytes),
            network: parsed.network,
            set: parsed.set.clone(),
            card: parsed.card.clone(),
            letter: seed.letter,
            seat: seed.keys[0].seat,
            from,
            passphrase,
            copy,
            seedhammer: if self.blank {
                kf::SeedHammer::Erased
            } else if self.left {
                kf::SeedHammer::Left
            } else {
                kf::SeedHammer::Unused
            },
        };
        self.check_file(check, file.to_text().as_bytes())
    }
}

fn seed_of(entropy: &[u8], pass: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, entropy, pass).expect("a seed")
}

/// Walk 2b: the child of `letter` (B to P) of the root `entropy` with `pass`.
fn regrow(entropy: &[u8], pass: &str, letter: char, network: mr_codec::Network) -> Entropy {
    let e: Zeroizing<[u8; 32]> = Zeroizing::new(entropy.try_into().expect("a root's 32 bytes"));
    let master = mr_codec::root::root_master(&e, pass).expect("a root master");
    let link = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(network),
        u8::try_from(u32::from(letter) - u32::from('A')).expect("a letter B to P"),
    )
    .expect("a letter's window holds it (walk 2b)");
    mr_codec::root::words_entropy(&link.words).expect("a child's words")
}

/// K8: the file is made with `create_new` (nothing is replaced), written, synced with its
/// folder and read back. Any failure after the create removes this file.
fn write_check(
    path: &Path,
    bytes: &[u8],
    write: fn(&mut File, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut finish = || -> std::io::Result<bool> {
        write(&mut file, bytes)?;
        file.sync_all()?;
        File::open(folder_of(path))?.sync_all()?;
        Ok(std::fs::read(path)? == bytes)
    };
    let why = match finish() {
        Ok(true) => return Ok(()),
        Ok(false) => t::WHY_READ_BACK.to_owned(),
        Err(e) => e.to_string(),
    };
    let _ = std::fs::remove_file(path);
    Err(why)
}

#[cfg(test)]
#[path = "kit_seed_tests.rs"]
mod tests;
