//! An in-process line-mode practice run (spec S3 K13, the practice rows): `session::run` on a
//! library case with the practice Ui, the fake picotool behind the runner's unit seam and the
//! emulator's folder and first port behind its own (K7.8). A closure answers each prompt, seeing
//! every line said so far.
use crate::net::Ui;
use mr_codec::sitting::plan;
use sha2::Digest;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// What a closure sees besides the lines.
pub struct Ctx {
    /// The run's RAM folder (`<runtime>/refugium-sitting`).
    pub ram: PathBuf,
    /// The practice folder (`--dir`).
    pub dir: PathBuf,
    /// The case's plan id.
    pub id: String,
}

impl Ctx {
    /// `<RAM folder>/refugium-emulator-<plan-id>.bin`.
    pub fn emu(&self) -> PathBuf {
        self.ram.join(format!("refugium-emulator-{}.bin", self.id))
    }
}

/// The finished run.
pub struct PLine {
    /// Every line the session said, in order.
    pub lines: Vec<String>,
    /// The exit code.
    pub code: u8,
    /// The context of the run.
    pub ctx: Ctx,
    root: PathBuf,
    /// The fake picotool's folder.
    pub fake: PathBuf,
}

impl PLine {
    /// The calls the fake picotool logged.
    pub fn fake_log(&self) -> Vec<String> {
        std::fs::read_to_string(self.fake.join("log"))
            .map(|t| t.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// The lines joined by a line feed.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// `<runtime>`, the parent of the RAM folder.
    pub fn runtime(&self) -> &Path {
        self.ctx.ram.parent().expect("the runtime folder")
    }
}

impl Drop for PLine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
        let _ = std::fs::remove_dir_all(&self.fake);
    }
}

struct ReactUi<'a> {
    said: Vec<String>,
    ctx: &'a Ctx,
    f: &'a mut dyn FnMut(&Ctx, &[String]) -> Option<String>,
}

impl Ui for ReactUi<'_> {
    fn say(&mut self, text: &str) {
        self.said.extend(text.split('\n').map(str::to_owned));
    }

    fn ask(&mut self) -> Option<String> {
        (self.f)(self.ctx, &self.said)
    }
}

/// The emulator seam: a first port taken from a closed bind of `127.0.0.1:0`.
pub fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    l.local_addr().expect("addr").port()
}

/// A folder holding the three files of `ms_kit_practice_emulator_served`.
pub fn emu_folder(tag: &str) -> PathBuf {
    let d = emu_dir(tag);
    std::fs::write(d.join("index.html"), b"<p>emu</p>").expect("index");
    std::fs::write(d.join("wasm_exec.js"), b"//js").expect("js");
    std::fs::write(d.join("emu.wasm"), [0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0]).expect("wasm");
    d
}

/// A new empty folder for the emulator's files.
pub fn emu_dir(tag: &str) -> PathBuf {
    let d = PathBuf::from(format!("/dev/shm/mr-w1t-emu-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("the emulator folder");
    d
}

/// Runs the practice `case` in line mode: `seam` the emulator's folder and first port; `f`
/// answers every prompt (`None`: the end of input). The RAM folder is in a tmpfs folder of the run.
pub fn practice_line(
    case: &str,
    seam: Option<(PathBuf, u16)>,
    f: &mut dyn FnMut(&Ctx, &[String]) -> Option<String>,
) -> PLine {
    practice_line_fail(case, seam, None, f)
}

/// [`practice_line`] with the fake picotool's `FAKE_PICOTOOL_FAIL` set (it must never be called).
pub fn practice_line_fail(
    case: &str,
    seam: Option<(PathBuf, u16)>,
    fail: Option<&str>,
    f: &mut dyn FnMut(&Ctx, &[String]) -> Option<String>,
) -> PLine {
    let pid = std::process::id();
    let root = PathBuf::from(format!("/dev/shm/mr-w1t-pline-{pid}-{case}"));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = root.join("rt");
    let dir = root.join("dir");
    std::fs::create_dir_all(&runtime).expect("the runtime folder");
    std::fs::create_dir_all(&dir).expect("the practice folder");
    let fake = PathBuf::from(format!("/dev/shm/mr-w1t-pline-{pid}-{case}-fake"));
    let _ = std::fs::remove_dir_all(&fake);
    std::fs::create_dir_all(&fake).expect("the fake folder");
    let mut envs = vec![("FAKE_PICOTOOL_DIR".to_owned(), fake.display().to_string())];
    if let Some(s) = fail {
        envs.push(("FAKE_PICOTOOL_FAIL".to_owned(), s.to_owned()));
    }
    crate::picotool::Runner::set_seam(Some((
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fake-picotool/picotool")
            .into_os_string(),
        envs,
    )));
    crate::emulator::set_seam(seam);
    let c = crate::practice::case(case).expect("a library case");
    let (run, folder) =
        crate::practice::start_case(c, Some(&dir)).unwrap_or_else(|r| panic!("{}", r.0));
    let bytes = run.case.plan.clone();
    let id = run.plan_id.clone();
    let plan: &'static plan::Plan = Box::leak(Box::new(plan::parse(&bytes).expect("parse")));
    let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
    let hand_back: &'static Path =
        Box::leak(folder.join(run.file_name("handback")).into_boxed_path());
    let cin: &'static Path = Box::leak(folder.join(run.file_name("closing-in")).into_boxed_path());
    let cout: &'static Path =
        Box::leak(folder.join(run.file_name("closing-out")).into_boxed_path());
    // The approval route: the case's approval with its stored finalized wallet; the public
    // workspace is under the run's own state folder, the files are delivered into the folder.
    let mut offline = crate::offline::Offline::load_practice(
        Path::new(&run.approval_name()),
        &run.approval,
        &run.case.finalize_response,
    )
    .expect("the practice approval")
    .with_state(root.join("state"));
    let work = offline
        .begin_workspace(hand_back, cin, cout)
        .expect("the practice workspace");
    let work: &'static Path = Box::leak(work.into_boxed_path());
    let (hand_back, cin, cout): (&'static Path, &'static Path, &'static Path) = (
        Box::leak(work.join("handback.txt").into_boxed_path()),
        Box::leak(work.join("closing-in.txt").into_boxed_path()),
        Box::leak(work.join("closing-out.txt").into_boxed_path()),
    );
    let run: &'static crate::practice::Run = Box::leak(Box::new(run));
    let ctx = Ctx {
        ram: runtime.join("refugium-sitting"),
        dir: folder,
        id,
    };
    let mut inner = ReactUi {
        said: Vec::new(),
        ctx: &ctx,
        f,
    };
    let mut pui = crate::practice_ui::PracticeUi::new(&mut inner, run);
    let inp = crate::session::Inputs {
        plan,
        plan_sha256: sha,
        hand_back,
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: Some(runtime.clone()),
        closing_in: Some(cin),
        closing_out: Some(cout),
        rng: crate::practice::rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &crate::session::os_rename,
        hold: None,
    };
    let code = crate::session::run_with_approval(inp, &mut pui, Some(offline));
    drop(pui);
    let lines = std::mem::take(&mut inner.said);
    drop(inner);
    crate::emulator::set_seam(None);
    PLine {
        lines,
        code,
        ctx,
        root,
        fake,
    }
}

/// The plates password of the practice cases (W1T section T12.3).
pub const PW6: &str = "huge eye agree please holiday cotton";

/// The answers of a practice run: an empty line at every prompt but each ST-SH-08, where the
/// ms1 string of the plate the prompt names is typed (read from the emulator file the run wrote,
/// opened with PW6), then the block's empty line.
pub struct Bot {
    q: VecDeque<String>,
    /// The ms1 strings typed, in order.
    pub typed: Vec<String>,
}

impl Bot {
    pub fn new() -> Bot {
        Bot {
            q: VecDeque::new(),
            typed: Vec::new(),
        }
    }

    /// Answers queued before the next default.
    pub fn push(&mut self, a: &str) {
        self.q.push_back(a.to_owned());
    }

    /// The next answer for the prompt at the end of `said`.
    pub fn answer(&mut self, ctx: &Ctx, said: &[String]) -> String {
        if let Some(a) = self.q.pop_front() {
            return a;
        }
        let last = said.last().map_or("", String::as_str);
        if let Some(rest) = last.strip_prefix("steel plate ") {
            if last.contains("type its ms1 string from the steel") {
                let k: usize = rest
                    .split(' ')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("the plate number");
                let ms1 = ms1_of(ctx, k - 1);
                self.typed.push(ms1.clone());
                self.q.push_back(String::new());
                return ms1;
            }
        }
        String::new()
    }
}

/// The `k`-th ms1 string of the emulator file the run holds now.
pub fn ms1_of(ctx: &Ctx, k: usize) -> String {
    let bytes = std::fs::read(ctx.emu()).expect("the emulator file");
    let o = mr_codec::sitting::blob::open(&bytes, PW6).expect("opens with PW6");
    o.secret[k].clone()
}

/// The keys the practice walk of a TUI session sends at the frame now showing: Enter, but at an
/// ST-SH-08 prompt the ms1 string of the plate it names (from the emulator file in `ram`, opened
/// with PW6), then Enter twice (the multi-line input's empty line).
pub fn tui_keys(d: &super::Driver, ram: &Path) -> Vec<u8> {
    let flat = d
        .rows()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let Some(at) = flat.rfind("steel plate ") else {
        return b"\r".to_vec();
    };
    let tail = &flat[at..];
    let active = tail.contains("type its ms1 string from the steel")
        && ![
            "is checked: it matches",
            "does not match",
            "those are words",
            "this is ",
        ]
        .iter()
        .any(|s| tail.contains(s));
    if !active {
        return b"\r".to_vec();
    }
    let k: usize = tail["steel plate ".len()..]
        .split(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .expect("the plate number");
    let id = std::fs::read_dir(ram)
        .expect("the RAM folder")
        .filter_map(Result::ok)
        .find_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix("refugium-emulator-")
                .and_then(|r| r.strip_suffix(".bin"))
                .map(str::to_owned)
        })
        .expect("the emulator file");
    let ctx = Ctx {
        ram: ram.to_owned(),
        dir: PathBuf::new(),
        id,
    };
    format!("{}\r\r", ms1_of(&ctx, k - 1)).into_bytes()
}
