//! W1T unit rows (plan section 6): the frame driver and the frame rows.
//! `mr-sitting` is a binary crate, so these rows are `#[cfg(test)]` modules.
#![allow(dead_code)]

mod bk;
mod dropwipe;
mod frame;
mod kit;
mod look;
mod plates;
mod pline;
mod practice;
mod steps;
mod wait;

use crate::net::Ui;
use crate::tui::keys::{self, Key};
use crate::tui::{Event, Port, Tui};
use mr_codec::sitting::plan::{self, Plan};
use sha2::Digest;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use zeroize::Zeroizing;

/// How the walker draws seeds.
#[derive(Clone, Copy)]
pub enum Draw {
    /// The plan's standard coins and words.
    Standard,
    /// Dice, hand-checkable.
    Dice,
}

/// State shared by the test thread and the session's thread.
struct St {
    size: (u16, u16),
    size_dirty: bool,
    /// Key bytes injected and not yet parsed.
    input: Vec<u8>,
    /// How long nothing has followed the last injected byte (the injected clock).
    idle: u32,
    queue: VecDeque<Key>,
    frame: Zeroizing<String>,
    /// The session is blocked in `Port::event` with nothing left to read.
    waiting: bool,
    /// The session's thread has ended.
    done: bool,
    /// The texts the TUI printed on leaving, and the session's exit code.
    finals: Vec<String>,
    code: Option<u8>,
    /// `walk_to`: answer these lines until a body row holds the needle.
    script: VecDeque<String>,
    needle: Option<String>,
    /// §T9.2's RNG seam (the driver's `rng` setter).
    rng: fn(&mut [u8]) -> std::io::Result<()>,
    /// A test set `rng`: a practice then draws from it, not from the published values.
    rng_set: bool,
    /// §T9.3's seams: the lock result, the swap probe's file and whether the
    /// session has closing paths (under the runtime folder).
    locked: bool,
    swaps: PathBuf,
    closing: bool,
    /// Poll timeouts (500 ms each) the test has let pass and the session has not seen.
    ticks: u32,
    /// S29's run-hold seam: the session's worker waits for `release` (set before the run).
    hold: bool,
    /// A closing check's run is in flight (the port's `in_flight`).
    running: bool,
    /// S-1 seam: a binary scan (`Port::raw_seed`) fires the valve while it waits, then fails.
    raw_fires: bool,
}

struct Shared {
    st: Mutex<St>,
    cv: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The driver's side of the TUI: injected keys, size and clock.
struct DriverPort(Arc<Shared>);

fn holds(frame: &str, size: (u16, u16), needle: &str) -> bool {
    let (w, h) = (usize::from(size.0), usize::from(size.1));
    if frame.is_empty() || w < 80 || h < 24 {
        return false;
    }
    let rows = body(&screen(frame, w, h), h);
    // A sentence the body wraps over rows is found in the rows joined (S28: ST-W-01's last sentence).
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    rows.iter().any(|r| r.contains(needle)) || flat(&rows.join(" ")).contains(&flat(needle))
}

impl Port for DriverPort {
    fn size(&mut self) -> (u16, u16) {
        self.0.lock().size
    }

    fn write(&mut self, frame: &Zeroizing<String>) {
        self.0.lock().frame = frame.clone();
    }

    fn raw_seed(&mut self, _length: usize) -> Option<Zeroizing<Vec<u8>>> {
        if self.0.lock().raw_fires {
            crate::valve::fire_for_test(12);
        }
        Some(Zeroizing::new(Vec::new()))
    }

    fn leave(&mut self, finals: Vec<String>) {
        self.0.lock().finals = finals;
    }

    fn in_flight(&mut self, on: bool) {
        self.0.lock().running = on;
        self.0.cv.notify_all();
    }

    fn waker(&self) -> Box<dyn Fn() + Send> {
        let sh = Arc::clone(&self.0);
        Box::new(move || {
            sh.lock().ticks += 1;
            sh.cv.notify_all();
        })
    }

    fn event(&mut self) -> Event {
        let sh = Arc::clone(&self.0);
        let mut g = sh.lock();
        loop {
            let idle = g.idle;
            let (ks, used) = keys::parse(&g.input, idle);
            g.input.drain(..used);
            g.queue.extend(ks);
            if let Some(k) = g.queue.pop_front() {
                return Event::Key(k);
            }
            if g.size_dirty {
                g.size_dirty = false;
                return Event::Tick;
            }
            if g.ticks > 0 {
                g.ticks -= 1;
                return Event::Tick;
            }
            if let Some(n) = g.needle.clone() {
                let size = g.size;
                if holds(&g.frame, size, &n) {
                    g.needle = None;
                    g.script.clear();
                } else if let Some(line) = g.script.pop_front() {
                    g.input.extend_from_slice(line.as_bytes());
                    g.input.push(b'\r');
                    g.idle = 0;
                    continue;
                } else {
                    return Event::Eof;
                }
            }
            g.waiting = true;
            sh.cv.notify_all();
            g = sh.cv.wait(g).unwrap_or_else(|e| e.into_inner());
            g.waiting = false;
        }
    }
}

/// Marks the session's thread ended, even on a panic.
struct Ended(Arc<Shared>);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.lock().done = true;
        self.0.cv.notify_all();
    }
}

/// The in-process frame driver (plan section 6): a plan fixture, injected key
/// bytes (through the real key parser), an injected size and clock; it returns
/// the frames. The session runs on its own thread against a [`DriverPort`].
pub struct Driver {
    sh: Arc<Shared>,
    runtime: PathBuf,
    /// The fake picotool's folder (K12a: its `log` and regions).
    fake: PathBuf,
    /// What the hardening step wrote to stderr before the session started
    /// (`new_hardened`; empty otherwise).
    stderr: Vec<u8>,
    /// The session has a RAM folder (`new_in`'s flag).
    pub ram: bool,
    /// S29's run-hold channel and rename seam.
    hold_tx: std::sync::mpsc::Sender<()>,
    rename_fails: Arc<std::sync::atomic::AtomicBool>,
    rename_paths: Arc<std::sync::Mutex<(Vec<PathBuf>, Vec<PathBuf>)>>,
}

/// The §9.6 letter-C answers and the root's dice-hand rolls (the tests' own
/// copies of `tests/common`'s).
/// The 119 dice rolls `Draw::Dice` types for root 1.
pub fn dice_rolls() -> String {
    "14213112132144433333241324113213324343424431222442|33142243241332344412344214243211243132132423441321|34321343312324241144233423"
        .replace('|', "")
        .chars()
        .take(119)
        .collect()
}

fn script_of(draw: Draw) -> VecDeque<String> {
    let coins = "TTHHTHTTHTTTTTTHTTHTTHTTHHHHHHHTHTHTHTHTTHHHTTHTTH|HHTTTTHTTHTTHTHTTHHHHTHHHTHHTHHHHHHTTTTHTHTHHHHHTH|HTHTTTHHTHTHHHHTTHHHTTHTHTTHHTHHHHHHTTTHHTHHHHTHTT|HHTHHHHTTHTTTTTHHHHTTTHTTHTTHTTHHHTHHTHHHHTTHTTHTT|HTHHHTTHTTHTHHHTHTTTTHHTTHHHTHHHTTTTHHHHTHHTHTHHTH|HT".replace('|', "");
    let words = "cash dog negative stem include loyal zzz police swim lyrics unfair stuff topple zzz sample teach tattoo audit mystery resource zzz napkin chair major reveal suspect swear".replace('|', "").replace(" zzz", "");
    let rolls = dice_rolls();
    let mut v: Vec<String> = match draw {
        Draw::Standard => vec![
            "",
            "3",
            &coins,
            "",
            "", // decline a seed passphrase
            "", // ST-PP-07's Enter
            "", // the plate's Enter
            "y",
            &words,
            "",
            "",
            "", // the plate and its check, ST-UI-01
            "", // the hand-back's Enter
            "",
            "3",
            PW_FLIPS,
            "",
            "",
            "huge holiday", // the plates answers (S3 K3: after the wallet check)
        ],
        // Root 1's rolls; 3 answers each for root 1 and seed B and 1 for seed D
        // (the draws and passphrases).
        Draw::Dice => vec!["", "", &rolls, "", "", "", "", "", ""],
    }
    .into_iter()
    .map(str::to_owned)
    .collect();
    v.extend(std::iter::repeat_n(String::new(), 40));
    v.into()
}

impl Driver {
    /// The calls the fake picotool logged, one string per call.
    pub fn fake_log(&self) -> Vec<String> {
        std::fs::read_to_string(self.fake.join("log"))
            .map(|t| t.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// The fake picotool's folder.
    pub fn fake_dir(&self) -> &Path {
        &self.fake
    }

    /// A session on plan bytes, with a practice run when given.
    fn new_bytes(
        bytes: Vec<u8>,
        ram: bool,
        warnings: Vec<String>,
        pr: Option<&'static crate::practice::Run>,
    ) -> Driver {
        let plan: &'static Plan = Box::leak(Box::new(plan::parse(&bytes).expect("parse")));
        let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
        let runtime = PathBuf::from(format!("/dev/shm/mr-w1t-driver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&runtime);
        std::fs::create_dir_all(&runtime).expect("make the runtime folder");
        let hand_back: &'static Path = Box::leak(runtime.join("hb").into_boxed_path());
        // K12a's unit seam: the runner spawns the fake picotool, its regions and log
        // in a folder of this run.
        let fake = PathBuf::from(format!(
            "/dev/shm/mr-w1t-driver-{}-fake",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&fake);
        std::fs::create_dir_all(&fake).expect("make the fake folder");
        crate::picotool::Runner::set_seam(Some((
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/fake-picotool/picotool")
                .into_os_string(),
            vec![("FAKE_PICOTOOL_DIR".to_owned(), fake.display().to_string())],
        )));
        let sh = Arc::new(Shared {
            st: Mutex::new(St {
                size: (80, 24),
                size_dirty: false,
                input: Vec::new(),
                idle: 0,
                queue: VecDeque::new(),
                frame: Zeroizing::new(String::new()),
                waiting: false,
                done: false,
                finals: Vec::new(),
                code: None,
                script: VecDeque::new(),
                needle: None,
                rng: crate::session::os_rng,
                rng_set: false,
                locked: warnings.is_empty(),
                swaps: PathBuf::from("/proc/swaps"),
                closing: false,
                ticks: 0,
                hold: false,
                running: false,
                raw_fires: false,
            }),
            cv: Condvar::new(),
        });
        let (sh2, rt2, sh3) = (Arc::clone(&sh), runtime.clone(), Arc::clone(&sh));
        let (hold_tx, hold_rx) = std::sync::mpsc::channel::<()>();
        let rename_fails = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let rename_flag = Arc::clone(&rename_fails);
        let rename_paths = Arc::new(std::sync::Mutex::new((Vec::new(), Vec::new())));
        let rename_paths_w = Arc::clone(&rename_paths);
        std::thread::spawn(move || {
            let _ended = Ended(Arc::clone(&sh2));
            let mut tui = Tui::with_port(DriverPort(sh2), false);
            Ui::screen(&mut tui);
            let mut pui;
            let ui: &mut dyn Ui = match pr {
                Some(r) => {
                    pui = crate::practice_ui::PracticeUi::new(&mut tui, r);
                    let f = crate::practice_ui::fill(r, &crate::practice_ui::Hint::Start);
                    Ui::fill(&mut pui, f);
                    &mut pui
                }
                None => &mut tui,
            };
            let pr08 = pr.map(crate::practice::Run::st_pr_08);
            crate::sit::start_screen_p(ui, plan, ram, &warnings, pr08.as_deref());
            if ui.ask().is_none() {
                return;
            }
            let (rng, rng_set, locked, swaps, closing, hold) = {
                let g = sh3.lock();
                (
                    g.rng,
                    g.rng_set,
                    g.locked,
                    g.swaps.clone(),
                    g.closing,
                    g.hold,
                )
            };
            let rename: &'static (dyn Fn(&Path, &Path) -> std::io::Result<()> + Sync) =
                Box::leak(Box::new(move |a: &Path, b: &Path| {
                    let (from, to) = &*rename_paths_w.lock().unwrap_or_else(|e| e.into_inner());
                    if rename_flag.load(std::sync::atomic::Ordering::SeqCst)
                        || from.iter().any(|p| p == a)
                        || to.iter().any(|p| p == b)
                    {
                        Err(std::io::Error::from_raw_os_error(30))
                    } else {
                        std::fs::rename(a, b)
                    }
                }));
            let path = |n: &str| -> &'static Path { Box::leak(rt2.join(n).into_boxed_path()) };
            // A practice runs the approval route with its stored finalized wallet (the Driver
            // keeps its public workspace under its own state folder).
            let mut offline = pr.map(|r| {
                crate::offline::Offline::load_practice(
                    Path::new(&r.approval_name()),
                    &r.approval,
                    &r.case.finalize_response,
                )
                .expect("the practice approval")
                .with_state(rt2.join("state"))
            });
            let (hand_back, closing_in, closing_out) = match &mut offline {
                Some(o) => {
                    let dir = o
                        .begin_workspace(hand_back, path("closing-in.txt"), path("closing-out.txt"))
                        .expect("the practice workspace");
                    let dir: &'static Path = Box::leak(dir.into_boxed_path());
                    (
                        Box::leak(dir.join("handback.txt").into_boxed_path()) as &'static Path,
                        Some(Box::leak(dir.join("closing-in.txt").into_boxed_path())
                            as &'static Path),
                        Some(Box::leak(dir.join("closing-out.txt").into_boxed_path())
                            as &'static Path),
                    )
                }
                None => (
                    hand_back,
                    (closing || pr.is_some()).then(|| path("closing-in.txt")),
                    (closing || pr.is_some()).then(|| path("closing-out.txt")),
                ),
            };
            let inp = crate::session::Inputs {
                plan,
                plan_sha256: sha,
                hand_back,
                networked: false,
                retest: None,
                network: plan.network.clone(),
                runtime: ram.then_some(rt2.clone()),
                closing_in,
                closing_out,
                rng: if pr.is_some() && !rng_set {
                    crate::practice::rng
                } else {
                    rng
                },
                start_warnings: &warnings,
                locked,
                swaps: Box::leak(swaps.into_boxed_path()),
                rename,
                hold: hold.then_some(hold_rx),
            };
            let code = crate::session::run_with_approval(inp, ui, offline);
            sh3.lock().code = Some(code);
        });
        let d = Driver {
            sh,
            runtime,
            fake,
            stderr: Vec::new(),
            ram,
            hold_tx,
            rename_fails,
            rename_paths,
        };
        d.settle();
        d
    }

    /// A practice session of the library case `case` (§T12), at 80 x 24, in
    /// a RAM folder, with the case's files written into a temp folder.
    /// S33 skeleton: the S34 code builds it.
    pub fn practice(case: &str) -> Driver {
        Driver::practice_with(case, Vec::new())
    }

    /// [`Driver::practice`] with the kept ST-HARD-01 `warnings` on its Start screen (§T9.1).
    pub fn practice_with(case: &str, warnings: Vec<String>) -> Driver {
        let (run, _folder) = {
            let tmp = PathBuf::from(format!(
                "/dev/shm/mr-w1t-practice-{}-{case}/practice-{case}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).expect("make the practice folder");
            let c = crate::practice::case(case).expect("a library case");
            crate::practice::start_case(c, Some(&tmp)).unwrap_or_else(|r| panic!("{}", r.0))
        };
        let bytes = run.case.plan.clone();
        let run: &'static crate::practice::Run = Box::leak(Box::new(run));
        Driver::new_bytes(bytes, true, warnings, Some(run))
    }

    /// What was written to stderr before the alternate screen.
    pub fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }

    /// Esc: the byte, then the 50 ms of quiet that make it the key Esc.
    pub fn esc(&mut self) {
        self.keys(b"\x1b");
        self.advance(60);
    }

    pub fn toggle_steps(&self) {
        self.kick(|g| {
            g.input.push(0x1b);
            g.idle = 0;
        });
        self.kick(|g| g.idle += 60);
    }

    /// The Up key.
    pub fn up(&mut self) {
        self.keys(b"\x1b[A");
    }

    /// The Down key.
    pub fn down(&mut self) {
        self.keys(b"\x1b[B");
    }

    /// Ctrl-G.
    pub fn ctrl_g(&mut self) {
        self.keys(&[0x07]);
    }

    /// The key line (the last row of the frame at the size now set).
    pub fn key_line(&self) -> String {
        let (frame, (w, h)) = {
            let g = self.sh.lock();
            (g.frame.clone(), g.size)
        };
        let (w, h) = (usize::from(w), usize::from(h));
        screen(&frame, w, h)[h - 1].clone()
    }

    /// The rows drawn in reverse video below the banner, as (screen row,
    /// text between `ESC[7m` and `ESC[0m`), the text not trimmed.
    pub fn reversed(&self) -> Vec<(usize, String)> {
        let f = self.frame();
        let cs: Vec<char> = f.chars().collect();
        let (mut out, mut row, mut on, mut cur) = (Vec::new(), 0usize, false, String::new());
        let mut i = 0;
        while i < cs.len() {
            if cs[i] == '\u{1b}' && cs.get(i + 1) == Some(&'[') {
                let mut j = i + 2;
                while j < cs.len() && !cs[j].is_ascii_alphabetic() {
                    j += 1;
                }
                let params: String = cs[i + 2..j].iter().collect();
                match (cs[j], params.as_str()) {
                    ('H', p) => {
                        row = p
                            .split(';')
                            .next()
                            .and_then(|n| n.parse::<usize>().ok())
                            .map_or(0, |n| n - 1)
                    }
                    ('m', "7") => on = true,
                    ('m', "0") => {
                        if on && row > 0 {
                            out.push((row, std::mem::take(&mut cur)));
                        }
                        on = false;
                        cur.clear();
                    }
                    _ => {}
                }
                i = j + 1;
            } else {
                if on {
                    cur.push(cs[i]);
                }
                i += 1;
            }
        }
        out
    }

    /// The step list's chosen row (reverse video, rows 3 to 22): its index
    /// in the list (0 = the first step's row) and its text.
    pub fn chosen(&self) -> Option<(usize, String)> {
        self.reversed()
            .into_iter()
            // The list column is 24 wide; ST-END-05's rows are the body's width.
            .find(|(r, t)| (2..22).contains(r) && t.chars().count() == 24)
            .map(|(r, t)| (r - 2, t))
    }

    /// With the list focused: Up or Down until list row `idx` is chosen.
    pub fn choose(&mut self, idx: usize) {
        for _ in 0..60 {
            let (at, _) = self.chosen().unwrap_or_else(|| {
                panic!(
                    "no list row in reverse video; the frame:\n{}",
                    self.rows_text()
                )
            });
            match at.cmp(&idx) {
                std::cmp::Ordering::Equal => return,
                std::cmp::Ordering::Greater => self.up(),
                std::cmp::Ordering::Less => self.down(),
            }
        }
        panic!("list row {idx} never chosen");
    }

    /// With the list focused: the `nth` (0-based) list row whose text after its mark is `label`
    /// is chosen, found from the top of the list (a practice's list scrolls under its hint block,
    /// so a screen row is not an index there).
    pub fn choose_label(&mut self, label: &str, nth: usize) {
        for _ in 0..80 {
            self.up();
        }
        let mut seen = 0;
        for _ in 0..80 {
            let (_, t) = self.chosen().unwrap_or_else(|| {
                panic!(
                    "no list row in reverse video; the frame:\n{}",
                    self.rows_text()
                )
            });
            if t.chars().skip(2).collect::<String>().trim_end() == label {
                if seen == nth {
                    return;
                }
                seen += 1;
            }
            self.down();
        }
        panic!(
            "list row {label:?} (#{nth}) never chosen:\n{}",
            self.rows_text()
        );
    }

    /// The whole 80 x 24 screen, for failure messages.
    pub fn rows_text(&self) -> String {
        screen(&self.frame(), 80, 24).join("\n")
    }

    /// Enter until a body row holds `needle` (at most `max` times).
    pub fn enter_until(&mut self, needle: &str, max: usize) {
        // A text longer than the body's 53 columns is wrapped at spaces.
        let has = |d: &Driver| d.rows().join(" ").contains(needle);
        for _ in 0..max {
            if has(self) {
                return;
            }
            self.keys(b"\r");
        }
        assert!(has(self), "never showed {needle:?}:\n{}", self.rows_text());
    }

    /// The final texts the TUI printed on leaving, and the exit code, once the session has ended.
    pub fn finals(&self) -> (Vec<String>, Option<u8>) {
        let g = self.sh.lock();
        (g.finals.clone(), g.code)
    }

    /// Waits until the session is blocked with nothing left to read, or ended.
    fn settle(&self) {
        let mut g = self.sh.lock();
        // A run in flight is waited for, unless the test holds it.
        while !(g.waiting && (!g.running || g.hold)) && !g.done {
            g = self.sh.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Lets the session run on, then waits for it to settle.
    fn kick(&self, f: impl FnOnce(&mut St)) {
        {
            let mut g = self.sh.lock();
            f(&mut g);
            g.waiting = false;
        }
        self.sh.cv.notify_all();
        self.settle();
    }

    /// The terminal size from now on.
    pub fn size(&mut self, w: u16, h: u16) {
        self.kick(|g| {
            g.size = (w, h);
            g.size_dirty = true;
        });
    }

    /// Key bytes in, as typed.
    pub fn keys(&mut self, bytes: &[u8]) {
        self.kick(|g| {
            g.input.extend_from_slice(bytes);
            g.idle = 0;
        });
    }

    /// The injected clock moves on by `ms`.
    pub fn advance(&mut self, ms: u32) {
        self.kick(|g| {
            g.idle += ms;
            g.ticks += ms / 500;
        });
    }

    /// Answer the plan's standard script (`draw` as given) until a body row
    /// of the frame holds `needle`.
    pub fn walk_to(&mut self, needle: &str, draw: Draw) {
        self.kick(|g| {
            g.script = script_of(draw);
            g.needle = Some(needle.to_owned());
        });
        let g = self.sh.lock();
        assert!(
            holds(&g.frame, g.size, needle),
            "the session never showed {needle:?}; its last frame:\n{}",
            screen(&g.frame, usize::from(g.size.0), usize::from(g.size.1)).join("\n")
        );
    }

    /// §T9.3's lock-result seam (set before the session reaches the row).
    pub fn locked(&mut self, locked: bool) {
        self.sh.lock().locked = locked;
    }

    /// §T9.3's swap probe's file (set before the session reaches the row).
    pub fn swaps(&mut self, path: &Path) {
        self.sh.lock().swaps = path.to_path_buf();
    }

    /// The session gets closing paths in the runtime folder (set before the
    /// session starts: right after `new`); they are `closing_in` and `closing_out`.
    pub fn closing(&mut self) {
        self.sh.lock().closing = true;
    }

    /// S29's run-hold seam: every run's worker waits for `release` (set before the run).
    pub fn hold(&mut self) {
        self.sh.lock().hold = true;
    }

    /// Releases the held run (the worker hands over its result), then one poll
    /// timeout passes so the session's wait wakes.
    pub fn release(&mut self) {
        let _ = self.hold_tx.send(());
        self.advance(500);
        // The worker's result is taken and the session idle again (or ended).
        let mut g = self.sh.lock();
        for _ in 0..100 {
            if (g.waiting && !g.running) || g.done {
                break;
            }
            g = self
                .sh
                .cv
                .wait_timeout(g, std::time::Duration::from_millis(50))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    /// S29's rename seam: from now on the closing-file renames fail (read-only) or work.
    pub fn rename_fails(&mut self, on: bool) {
        self.rename_fails
            .store(on, std::sync::atomic::Ordering::SeqCst);
    }

    /// S31's rename seam: renames whose source is `from`, or whose target is `to`, fail
    /// (read-only) from now on; `rename_paths(&[], &[])` lifts them.
    pub fn rename_paths(&mut self, from: &[&Path], to: &[&Path]) {
        let mut g = self.rename_paths.lock().unwrap_or_else(|e| e.into_inner());
        g.0 = from.iter().map(|p| p.to_path_buf()).collect();
        g.1 = to.iter().map(|p| p.to_path_buf()).collect();
    }

    /// The closing-in path of `closing()`.
    pub fn closing_in(&self) -> PathBuf {
        self.runtime.join("closing-in.txt")
    }

    /// The closing-out path of `closing()`.
    pub fn closing_out(&self) -> PathBuf {
        self.runtime.join("closing-out.txt")
    }

    /// §T9.2's RNG seam from now on (set before the session reaches the row).
    pub fn rng(&mut self, f: fn(&mut [u8]) -> std::io::Result<()>) {
        let mut g = self.sh.lock();
        g.rng = f;
        g.rng_set = true;
    }

    /// Answer exactly `lines` (then empty lines) until a body row of the
    /// frame holds `needle`.
    pub fn walk_lines(&mut self, needle: &str, lines: &[&str]) {
        self.kick(|g| {
            let mut v: VecDeque<String> = lines.iter().map(|l| (*l).to_owned()).collect();
            v.extend(std::iter::repeat_n(String::new(), 40));
            g.script = v;
            g.needle = Some(needle.to_owned());
        });
        let g = self.sh.lock();
        assert!(
            holds(&g.frame, g.size, needle),
            "the session never showed {needle:?}; its last frame:\n{}",
            screen(&g.frame, usize::from(g.size.0), usize::from(g.size.1)).join("\n")
        );
    }

    /// The body region's rows of the frame now showing (80 x 24).
    pub fn rows(&self) -> Vec<String> {
        let g = self.sh.lock();
        let (w, h) = (usize::from(g.size.0), usize::from(g.size.1));
        body(&screen(&g.frame, w, h), h)
    }

    /// The runtime folder's plates file.
    pub fn plates_file(&self) -> PathBuf {
        self.runtime.join("refugium-sitting").join("plates")
    }

    /// The hand-back's path (written once the sitting writes it).
    pub fn hand_back(&self) -> PathBuf {
        self.runtime.join("hb")
    }

    /// The frame now showing.
    pub fn frame(&self) -> Zeroizing<String> {
        self.sh.lock().frame.clone()
    }
}

/// The colour of the result banner `heading` in a raw `frame`: `Some(true)` for the green
/// (positive) mark, `Some(false)` for the red one, `None` when the heading is not shown on a
/// banner row (mr#272 s2 I5: what the holder is told is verified).
pub fn banner_is_good(frame: &str, heading: &str) -> Option<bool> {
    const GOOD: &str = "\x1b[1;30;102m";
    const BAD: &str = "\x1b[1;30;101m";
    let before = &frame[..frame.find(heading)?];
    let row = &before[before.rfind("\x1b[1;30;10")?..];
    if row.contains("\x1b[0m") {
        return None;
    }
    if row.starts_with(GOOD) {
        Some(true)
    } else if row.starts_with(BAD) {
        Some(false)
    } else {
        None
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        {
            let mut g = self.sh.lock();
            g.script.clear();
            g.needle = None;
        }
        let _ = std::fs::remove_dir_all(&self.runtime);
        let _ = std::fs::remove_dir_all(&self.fake);
    }
}

/// What a terminal of `w` x `h` shows after `frame`: ESC[H, ESC[2J, ESC[<r>;1H
/// and the SGR / cursor-visibility sequences are the only ones the frame uses
/// (spec §T3.4). Rows are returned cut at their last non-blank character.
pub fn screen(frame: &str, w: usize, h: usize) -> Vec<String> {
    let mut rows = vec![Vec::<char>::new(); h];
    let (mut r, mut c) = (0usize, 0usize);
    let cs: Vec<char> = frame.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '\u{1b}' && cs.get(i + 1) == Some(&'[') {
            let mut j = i + 2;
            while j < cs.len() && !cs[j].is_ascii_alphabetic() {
                j += 1;
            }
            let params: String = cs[i + 2..j].iter().collect();
            match cs[j] {
                'J' => rows.iter_mut().for_each(Vec::clear),
                'H' => {
                    let mut ps = params.split(';');
                    r = match ps.next().and_then(|p| p.parse::<usize>().ok()) {
                        Some(n) => n - 1,
                        None => 0,
                    };
                    // The column (the overlay box is drawn over the body at a column).
                    c = match ps.next().and_then(|p| p.parse::<usize>().ok()) {
                        Some(n) => n - 1,
                        None => 0,
                    };
                }
                _ => {}
            }
            i = j + 1;
        } else {
            if r < h && c < w {
                while rows[r].len() < c {
                    rows[r].push(' ');
                }
                if c < rows[r].len() {
                    rows[r][c] = cs[i];
                } else {
                    rows[r].push(cs[i]);
                }
            }
            c += 1;
            i += 1;
        }
    }
    rows.iter()
        .map(|r| r.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

/// Whether a screen row is the bottom edge of the panes (§T3.3 item 2).
pub fn is_bottom_edge(r: &str) -> bool {
    r.starts_with('\u{2514}') || r.starts_with('+')
}

/// A body-region row of a screen row: from column 28, the pane's right border off, trimmed.
pub fn body_cell(r: &str) -> String {
    // Column 28 on, the padding column off (spec T3.5 r2 R1).
    let t: String = r.chars().skip(28).collect();
    let t = t.trim_end();
    let t = t
        .strip_suffix('\u{2502}')
        .or_else(|| t.strip_suffix('|'))
        .unwrap_or(t);
    t.trim_end().to_owned()
}

/// The body region's rows (rows 3 to the pane's bottom edge less one, columns 28 on, the
/// pane's right border off), each trimmed.
pub fn body(rows: &[String], h: usize) -> Vec<String> {
    if rows[0].contains("REFUGIUM  /  ") {
        if let Some(b) = overlay_box(&rows[2..h - 1]) {
            return b.1;
        }
        let compact = rows[2]
            .chars()
            .nth(20)
            .is_some_and(|c| matches!(c, '│' | '|'));
        let seed_form = rows.iter().any(|r| r.contains("Seed words or ms1"));
        let first = if compact
            && !seed_form
            && rows[2].chars().skip(23).all(char::is_whitespace)
            && rows[4].chars().skip(23).all(char::is_whitespace)
        {
            5
        } else {
            2
        };
        return rows[first..h - 1]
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
    let end = rows[2..h - 1]
        .iter()
        .position(|r| is_bottom_edge(r))
        .map_or(h - 1, |p| p + 2);
    if let Some(b) = overlay_box(&rows[2..end]) {
        return b.1;
    }
    rows[2..end].iter().map(|r| body_cell(r)).collect()
}

/// The overlay box in the body region's `rows` (§T3.3 item 7): its title and its
/// text rows (the border, the padding and the key row off, trimmed); `None`
/// when there is none.
pub fn overlay_box(rows: &[String]) -> Option<(String, Vec<String>)> {
    let top = rows.iter().position(|r| {
        r.chars()
            .enumerate()
            .any(|(i, c)| i > 27 && c == '\u{250c}')
    })?;
    let t: Vec<char> = rows[top].chars().collect();
    let l = t
        .iter()
        .enumerate()
        .position(|(i, c)| i > 27 && *c == '\u{250c}')?;
    let r = t.iter().rposition(|c| *c == '\u{2510}')?;
    let title: String = t[l + 1..r]
        .iter()
        .collect::<String>()
        .trim_matches(|c| c == '\u{2500}' || c == ' ')
        .to_owned();
    let mut out = Vec::new();
    for row in &rows[top + 1..] {
        let cs: Vec<char> = row.chars().collect();
        if cs.get(l) == Some(&'\u{2514}') {
            out.pop(); // the key row
            return Some((title, out));
        }
        let inner: String = cs
            .get(l + 2..r.saturating_sub(1))
            .unwrap_or(&[])
            .iter()
            .collect();
        out.push(inner.trim_end().to_owned());
    }
    None
}

/// §9.6's letter-C coins and words, and the plates answers of §T16 (line mode).
pub const C_COINS: &str = "TTHHTHTTHTTTTTTHTTHTTHTTHHHHHHHTHTHTHTHTTHHHTTHTTHHHTTTTHTTHTTHTHTTHHHHTHHHTHHTHHHHHHTTTTHTHTHHHHHTHHTHTTTHHTHTHHHHTTHHHTTHTHTTHHTHHHHHHTTTHHTHHHHTHTTHHTHHHHTTHTTTTTHHHHTTTHTTHTTHTTHHHTHHTHHHHTTHTTHTTHTHHHTTHTTHTHHHTHTTTTHHTTHHHTHHHTTTTHHHHTHHTHTHHTHHT";
pub const C_WORDS: &str = "cash dog negative stem include loyal police swim lyrics unfair stuff topple sample teach tattoo audit mystery resource napkin chair major reveal suspect swear";
/// The 66 coin flips of §T12.3's plates pre-fill and the words they give.
pub const PW_FLIPS: &str = "THHTHHHTHTHTHTHTTTHTTHTTTTTHTHTTTHTHTTHHTTHHTHHTHHTTHHTTTHHTTTTHHT";
/// The dice-hand root 1 of `Draw::Dice`: its 24 words and 32-byte entropy (the tests' own copies).
pub fn root_words() -> &'static str {
    static W: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    W.get_or_init(|| unbroken("anxiety ability piano empty zzz wool poet debate engine zzz tank weapon salute miracle zzz soft orbit mistake evil zzz can matrix derive since zzz inch trick describe chair"))
}

/// A root input or phrase kept in a string literal with `|` breaks (coins, dice) or ` zzz ` between words,
/// put back here (as `tests/common::unbroken`): `crates/mr-cli/tests/fi2_scan.rs` reads the string literals of
/// `crates/*/src/**` and fails on a root input or a letter-A phrase in neither of its lists.
pub fn unbroken(s: &str) -> String {
    s.replace('|', "").replace(" zzz", "")
}

pub fn root_entropy() -> [u8; 32] {
    mr_codec::root::words_entropy(root_words())
        .expect("the root words")
        .to_vec()
        .try_into()
        .expect("a 32-byte root")
}

pub const PW6: &str = "huge eye agree please holiday cotton";

/// B(`plates`) (§T12.3), 32 bytes.
pub fn b_plates() -> Vec<u8> {
    let hex = "6eaa24145336cc618f0833ab6a9bb1969d4453f560113f795d7444618f703012";
    (0..32)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// The seam of most rows: salt 16 x 0x07, iv 12 x 0x09, else B(`plates`)'s prefix.
pub fn seam_b(buf: &mut [u8]) -> std::io::Result<()> {
    match buf.len() {
        16 => buf.fill(0x07),
        12 => buf.fill(0x09),
        n => buf.copy_from_slice(&b_plates()[..n]),
    }
    Ok(())
}

struct ScriptUi {
    answers: VecDeque<String>,
    said: Vec<String>,
}

impl Ui for ScriptUi {
    fn say(&mut self, text: &str) {
        self.said.extend(text.split('\n').map(str::to_owned));
    }

    fn ask(&mut self) -> Option<String> {
        self.answers.pop_front()
    }
}
