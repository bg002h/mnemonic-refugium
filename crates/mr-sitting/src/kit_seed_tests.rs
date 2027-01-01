//! Kits plan A, rows T-04 to T-14 (kits spec sections 4 and 14; signet, published test seeds,
//! the fake picotool; nothing reaches a board).
use super::*;
use crate::kit_texts as t;
use mr_codec::Network;
use mr_codec::corpus_m10a::test_entropy;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::kit_files as kf;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};

/// The spec's example request and check file (3.1, 3.2).
const REQUEST: &str = "\
refugium-kit-request 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seeds 2
seed E fay
key @1 c54303d1 m/270028'/1'/1' tpubDDMjX4f7Neaw4J4wGiuPrpQVXKnYFYcLtMbomxRZt2fkLueHMgrN66jDpJbzbJYkEk2U8uMe3RcLQr7FDr24rWdnuHB6nVE4mUvk114ehiC
seed F bob
key @2 0d9dbf98 m/270028'/1'/2' tpubDCytpUXawMApMn6CTyFkqrfhgR24YfgzRrChqX4LDAq99PpEEand4c7PMgtWMQVJHLgA48bjBd7qzqAH37SYCKaJXCgXzrChCdmwM7CwZkE
end
";
const CHECK: &str = "\
refugium-kit-check 1
request 3f9c0a7de1b24c5886d2f0417b9e6a35
request-sha256 130cb0dca23269a7cdc9a99f928ba3852dc4663c23068576d6db09c069057da3
network signet
set 13c4b468c0602615
card 6fcdb7f8d5f32c31
seed F @2
from plate
passphrase none
copy steel
read-back full
seedhammer erased
end
";
const SPEC: &str = include_str!("../tests/fixtures/kit-seed-texts.md");
const MARKER: &str = "13c4b468c0602615.marker";

/// The published test seed of letter `n` (A is 0).
fn ent(n: u8) -> Vec<u8> {
    test_entropy(n, "m13a", 32)
}
fn seed(e: &[u8], pass: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, e, pass).expect("a seed")
}
fn words(e: &[u8]) -> String {
    seed(e, "").words_text().to_string()
}
fn ms1(e: &[u8]) -> String {
    mr_codec::root::entropy_plate_string(e).expect("ms1")
}
/// Walk 2b's child `letter` of the root `e`.
fn grown(e: &[u8], pass: &str, letter: char) -> Vec<u8> {
    let e: [u8; 32] = e.try_into().expect("32 bytes");
    let m = mr_codec::root::root_master(&e, pass).expect("master");
    let l = mr_codec::bip85::grown(
        &m,
        mr_codec::root::coin(Network::Signet),
        u8::try_from(u32::from(letter) - u32::from('A')).expect("letter"),
    )
    .expect("grown");
    mr_codec::root::words_entropy(&l.words)
        .expect("entropy")
        .to_vec()
}
/// A root whose letter mask names every letter.
fn root() -> Vec<u8> {
    let mut e = test_entropy(0, "root", 32);
    e[0] |= 0x0f;
    e[1] = 0xff;
    e[2] |= 0xe0;
    e
}

struct Block {
    letter: char,
    name: &'static str,
    seat: u8,
    fp: String,
    path: String,
    xpub: String,
}
fn block(letter: char, name: &'static str, seat: u8, e: &[u8], pass: &str) -> Block {
    let s = seed(e, pass);
    let path = format!("m/270028'/1'/{seat}'");
    Block {
        letter,
        name,
        seat,
        fp: s.master_fingerprint().to_string(),
        xpub: s
            .xpub_at(&path.parse().expect("path"), Network::Signet)
            .expect("xpub")
            .to_string(),
        path,
    }
}
fn request_text(blocks: &[Block]) -> String {
    let mut o = REQUEST.lines().take(5).collect::<Vec<_>>().join("\n");
    o.push_str(&format!("\nseeds {}\n", blocks.len()));
    for b in blocks {
        o.push_str(&format!(
            "seed {} {}\nkey @{} {} {} {}\n",
            b.letter, b.name, b.seat, b.fp, b.path, b.xpub
        ));
    }
    o.push_str("end\n");
    o
}
fn request(text: &str) -> Request {
    Request {
        bytes: text.as_bytes().to_vec(),
        parsed: kf::read_request(text.as_bytes()).expect("a test request"),
    }
}
fn req_of(blocks: &[Block]) -> Request {
    request(&request_text(blocks))
}

// ---- the scripted Ui

#[derive(Clone, Debug)]
enum A {
    L(String),
    Eof,
    Signal,
    Valve,
    /// The valve fires (best-effort, the image unlocked) and the line is read.
    Fire(String),
}
fn l(s: &str) -> A {
    A::L(s.to_owned())
}
fn lines(v: &[&str]) -> Vec<A> {
    v.iter().map(|s| l(s)).collect()
}

#[derive(Default)]
struct Ui1 {
    answers: VecDeque<A>,
    reads: usize,
    said: Vec<String>,
    finals: Vec<String>,
    /// `screen`, `heading:<t>`, `form:<title>`, `read`, `hidden`, and the id of each KS text said.
    events: Vec<String>,
    tui: bool,
}

/// Whether `text` is the template `tpl` with its `<...>` places filled.
fn fits(tpl: &str, text: &str) -> bool {
    let mut parts = Vec::new();
    let mut rest = tpl;
    while let Some(a) = rest.find('<') {
        let Some(b) = rest[a..].find('>') else { break };
        parts.push(&rest[..a]);
        rest = &rest[a + b + 1..];
    }
    parts.push(rest);
    let Some(mut left) = text.strip_prefix(parts[0]) else {
        return false;
    };
    if parts.len() == 1 {
        return left.is_empty();
    }
    for p in &parts[1..parts.len() - 1] {
        let Some(at) = left.find(p) else { return false };
        left = &left[at + p.len()..];
    }
    left.ends_with(parts[parts.len() - 1])
}
fn id_of(text: &str) -> Option<&'static str> {
    // The longest fixed text wins: KS-27a and KS-28a before their shorter siblings.
    t::ALL
        .iter()
        .filter(|(_, tpl)| fits(tpl, text))
        .max_by_key(|(_, tpl)| tpl.len())
        .map(|(id, _)| *id)
}

impl Ui1 {
    fn new(a: &[A]) -> Ui1 {
        Ui1 {
            answers: a.iter().cloned().collect(),
            ..Ui1::default()
        }
    }
    fn six(&self) -> String {
        let s = self
            .said
            .iter()
            .rev()
            .find(|s| id_of(s) == Some("KS-15"))
            .expect("KS-15 was said");
        let a = s.split("this run ends: ").nth(1).expect("six words");
        a.split(". Then type them back").next().unwrap().to_owned()
    }
    /// The check code KS-23 said; `None`: no check file was written.
    fn code(&self) -> Option<String> {
        let s = self.said.iter().rev().find(|s| id_of(s) == Some("KS-23"))?;
        let a = s.split("check code on paper: ").nth(1).expect("code");
        Some(a.split('.').next().unwrap().to_owned())
    }
    fn next(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.reads += 1;
        assert!(self.reads <= 1000, "more than 1,000 prompts");
        match self.answers.pop_front().unwrap_or(A::Eof) {
            A::Eof => None,
            A::Signal => {
                crate::wipe::signal_for_test(libc::SIGTERM);
                None
            }
            A::Valve => {
                crate::valve::mark_stopping_for_test(libc::ENOMEM);
                Some(Default::default())
            }
            A::Fire(s) => {
                crate::valve::fire_for_test(libc::ENOMEM);
                Some(s.into())
            }
            A::L(s) => {
                match s.as_str() {
                    "{wrong-last}" => {
                        let six = self.six();
                        let (first, last) = six.rsplit_once(' ').unwrap();
                        let other = if last == "apple" { "away" } else { "apple" };
                        Some(format!("{first} {other}").into())
                    }
                    "{prefix}" => self.code().map(|c| c[..4].to_owned().into()),
                    "{six}" => Some(self.six().into()),
                    // No check file: the input ends here.
                    "{code}" => self.code().map(Into::into),
                    _ => Some(s.into()),
                }
            }
        }
    }
    fn ids(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter(|e| e.starts_with("KS-"))
            .map(String::as_str)
            .collect()
    }
    fn count(&self, id: &str) -> usize {
        self.ids().iter().filter(|i| **i == id).count()
    }
    fn has(&self, id: &str) -> bool {
        self.count(id) > 0
    }
    fn text(&self, id: &str) -> &str {
        self.said
            .iter()
            .find(|s| id_of(s) == Some(id))
            .unwrap_or_else(|| panic!("{id} was not said: {:#?}", self.said))
    }
    fn said_line(&self, part: &str) -> bool {
        self.said.iter().any(|s| s.contains(part))
    }
}

impl Ui for Ui1 {
    fn say(&mut self, text: &str) {
        if let Some(id) = id_of(text) {
            self.events.push(id.to_owned());
        }
        self.said.push(text.to_owned());
    }
    fn say_final(&mut self, text: &str) {
        self.finals.push(text.to_owned());
        self.say(text);
    }
    fn ask(&mut self) -> Option<String> {
        self.events.push("read".into());
        self.next().map(|s| s.to_string())
    }
    fn ask_z(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.events.push("read".into());
        self.next()
    }
    fn ask_hidden(&mut self) -> Option<zeroize::Zeroizing<String>> {
        self.events.push("hidden".into());
        self.next()
    }
    fn screen(&mut self) {
        self.events.push("screen".into());
    }
    fn task_heading(&mut self, title: &'static str) {
        self.events.push(format!("heading:{title}"));
    }
    fn seed_form(&mut self, form: crate::tui::seed_form::SeedForm) {
        self.events.push(format!("form:{}", form.title));
    }
    fn is_tui(&self) -> bool {
        self.tui
    }
}

// ---- the sandbox

static RNG_CALLS: AtomicU32 = AtomicU32::new(0);
/// Bit `n` set: call `n` of the random source fails.
static RNG_FAIL: AtomicU32 = AtomicU32::new(0);
fn rng(b: &mut [u8]) -> std::io::Result<()> {
    let n = RNG_CALLS.fetch_add(1, Ordering::SeqCst);
    if n < 32 && RNG_FAIL.load(Ordering::SeqCst) & (1 << n) != 0 {
        return Err(std::io::Error::other("planted"));
    }
    crate::session::os_rng(b)
}
/// The next random calls fail where `mask` has a bit, counted from now.
fn rng_fail(mask: u32) {
    RNG_CALLS.store(0, Ordering::SeqCst);
    RNG_FAIL.store(mask, Ordering::SeqCst);
}
fn write(f: &mut File, b: &[u8]) -> std::io::Result<()> {
    std::io::Write::write_all(f, b)
}
fn full_disk(_: &mut File, _: &[u8]) -> std::io::Result<()> {
    Err(std::io::Error::from_raw_os_error(libc::ENOSPC))
}
static WRITES: AtomicU32 = AtomicU32::new(0);
/// The first write fails (full disk), the next ones work.
fn full_once(f: &mut File, b: &[u8]) -> std::io::Result<()> {
    if WRITES.fetch_add(1, Ordering::SeqCst) == 0 {
        full_disk(f, b)
    } else {
        write(f, b)
    }
}
/// The first write puts other bytes, the next ones work.
fn other_once(f: &mut File, b: &[u8]) -> std::io::Result<()> {
    if WRITES.fetch_add(1, Ordering::SeqCst) == 0 {
        write(f, b"other")
    } else {
        write(f, b)
    }
}

fn fake_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-picotool/picotool")
}

struct Box1 {
    dir: tempfile::TempDir,
    write: fn(&mut File, &[u8]) -> std::io::Result<()>,
    program: PathBuf,
    runtime: Option<Result<PathBuf, String>>,
    /// `--passphrase-exact`.
    exact: bool,
}
impl Box1 {
    fn new() -> Box1 {
        let dir = tempfile::TempDir::new_in("/dev/shm").expect("a test folder");
        for d in ["rt", "state", "out", "fake"] {
            std::fs::create_dir(dir.path().join(d)).expect("mkdir");
        }
        Box1 {
            dir,
            write,
            program: fake_script(),
            runtime: None,
            exact: false,
        }
    }
    fn p(&self, s: &str) -> PathBuf {
        self.dir.path().join(s)
    }
    fn check(&self) -> PathBuf {
        self.p("out/check.txt")
    }
    fn env(&self) -> Env {
        Runner::set_seam(Some((
            self.program.clone().into_os_string(),
            vec![(
                "FAKE_PICOTOOL_DIR".into(),
                self.p("fake").display().to_string(),
            )],
        )));
        Env {
            rng,
            runtime: self.runtime.clone().unwrap_or_else(|| Ok(self.p("rt"))),
            runner: Runner::current(),
            markers: Some(self.p("state")),
            write: self.write,
        }
    }
    /// A shell wrapper before the fake picotool.
    fn wrap(&mut self, body: &str) {
        let w = self.p("wrapper");
        std::fs::write(
            &w,
            format!(
                "#!/bin/sh\n{body}\nexec {} \"$@\"\n",
                fake_script().display()
            ),
        )
        .expect("write");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&w, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        self.program = w;
    }
    fn run(&self, r: &Request, a: &[A]) -> (u8, Ui1) {
        self.run_ui(r, Ui1::new(a))
    }
    fn run_ui(&self, r: &Request, mut ui: Ui1) -> (u8, Ui1) {
        crate::wipe::clear_stop_for_test();
        crate::valve::clear_stopping_for_test();
        let code = run(r, &self.check(), self.exact, &mut ui, &self.env());
        assert!(
            !self.p("rt/refugium-sitting").exists(),
            "the RAM folder is left"
        );
        (code, ui)
    }
    fn marker(&self) -> String {
        std::fs::read_to_string(self.p("state").join(MARKER)).unwrap_or_default()
    }
    fn set_marker(&self, s: &str) {
        std::fs::write(self.p("state").join(MARKER), s).expect("marker");
    }
    fn check_text(&self) -> Option<String> {
        std::fs::read_to_string(self.check()).ok()
    }
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.p("fake/log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
    fn ran(&self, verb: &str) -> usize {
        self.calls().iter().filter(|c| c.starts_with(verb)).count()
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read_dir").flatten() {
        if e.path().is_dir() {
            files(&e.path(), out);
        } else {
            out.push(e.path());
        }
    }
}
/// Sweep S (plan section 5): no secret of the run in any file under the test's
/// root, nor in any output outside the screens that show it (`but`: KS ids, or
/// an exact line).
fn sweep(b: &Box1, ui: &Ui1, secrets: &[String], but: &[String]) {
    let mut all = Vec::new();
    files(b.dir.path(), &mut all);
    for s in secrets {
        assert!(!s.is_empty());
        for f in &all {
            let bytes = std::fs::read(f).expect("read");
            assert!(
                !bytes.windows(s.len()).any(|w| w == s.as_bytes()),
                "a secret is in {}",
                f.display()
            );
        }
        for line in &ui.said {
            let shown = but.iter().any(|x| id_of(line) == Some(x) || line == x);
            assert!(shown || !line.contains(s), "a secret was said: {line}");
        }
    }
}

/// Bob's steel route from `whose` to the code.
fn steel_answers(e: &[u8]) -> Vec<A> {
    let mut a = lines(&["2", "steel"]);
    a.extend([l(&words(e)), l("")]);
    a.extend(lines(&["away", "{six}", ""]));
    a.extend([l(&ms1(e)), l("")]);
    a.extend(lines(&["", "", "destroyed", "{code}"]));
    a
}
/// `have`: the plate, `away`, the second copy, the code.
fn have_answers(pick: &str, plate: &[u8], copy: &[u8]) -> Vec<A> {
    let mut a = lines(&[pick, "have"]);
    a.extend([l(&ms1(plate)), l("")]);
    a.push(l("away"));
    a.extend([l(&ms1(copy)), l("")]);
    a.push(l("{code}"));
    a
}
fn example() -> Request {
    request(REQUEST)
}
fn bob() -> Vec<u8> {
    ent(5)
}

// ---- the rows

#[test]
fn ms_kit_seed_texts() {
    let rows: Vec<(&str, &str)> = SPEC
        .lines()
        .filter_map(|x| x.strip_prefix("| ")?.strip_suffix(" |")?.split_once(" | "))
        .filter(|(id, _)| id.starts_with("KS-"))
        .collect();
    assert_eq!(rows, t::ALL);
    assert_eq!(rows.len(), 49);
    for c in [t::CHOICES_STEEL, t::CHOICES_PAPER] {
        assert!(SPEC.contains(&format!("`{c}`")), "{c}");
    }
    let fill = |tpl: &str, a: &str| tpl.replace("{}", a);
    for x in [
        fill(
            t::WHY_NO_FOLDER,
            &format!(
                "<{}, {}, or {}>",
                t::WHY_NO_FOLDER_UNSET,
                t::WHY_NO_FOLDER_NOT_RAM,
                t::WHY_NO_FOLDER_FOREIGN
            ),
        ),
        t::WHY_FOLDER
            .replace("{path}", "<path>")
            .replace("{e}", "<os error>"),
        fill(t::WHY_PICOTOOL, "<the reason of its own check>"),
        fill(t::WHY_RNG, "<os error>"),
        t::WHY_READ_BACK.to_owned(),
        fill(t::REASON_COUNT, "<n>"),
        fill(t::REASON_UNREAD, "<why>"),
        t::REASON_OTHER
            .replace("{M}", "<M>")
            .replace("{other}", "<other name>"),
        fill(t::REASON_NOT, "<L>"),
    ] {
        assert!(SPEC.contains(&format!("`{x}`")), "{x}");
    }
    use crate::brought::Refusal as R;
    for (r, x) in [
        (
            R::Word(7),
            "word <n> is not a word of the BIP-39 English list",
        ),
        (
            R::Ambiguous(7),
            "word <n> is the start of more than one BIP-39 English word: give at least its first 4 letters",
        ),
        (
            R::Checksum,
            "the words' checksum fails: a word is mistyped, or two are swapped",
        ),
        (
            R::Ms1,
            "the ms1 string does not read as a seed: a character is mistyped",
        ),
    ] {
        assert!(SPEC.contains(&format!("`{x}`")));
        assert_eq!(reader_reason(&r), x.replace("<n>", "7"));
    }
    assert_eq!(
        reader_reason(&R::Count(5)),
        "a seed has 12 or 24 words; this has 5"
    );
    // KS-40 to KS-43 as the command gives them (spec 3.5 for KS-41's reasons).
    let b = Box1::new();
    let r = b.p("r.txt");
    let p = r.display().to_string();
    let c = b.check();
    let refusal = |bytes: &[u8]| {
        std::fs::write(&r, bytes).unwrap();
        start_files(&r, &c).err().expect("refused")
    };
    assert_eq!(
        refusal(b"refugium-kit-request 2\n"),
        (
            t::KS_42
                .replace("<path>", &p)
                .replace("<line 1>", "refugium-kit-request 2"),
            2
        )
    );
    let k41 = |n: usize, why: &str| {
        t::KS_41
            .replace("<path>", &p)
            .replace("<n>", &n.to_string())
            .replace("<reason>", why)
    };
    assert_eq!(
        refusal(format!("{REQUEST}end\n").as_bytes()),
        (k41(12, "there is a line after end"), 2)
    );
    assert_eq!(
        refusal(REQUEST.replace("end\n", "end x\n").as_bytes()),
        (k41(11, "expected end"), 2)
    );
    let missing = b.p("none");
    let e = std::fs::File::open(&missing).unwrap_err().to_string();
    assert_eq!(
        start_files(&missing, &c).err(),
        Some((
            t::KS_40
                .replace("<path>", &missing.display().to_string())
                .replace("<os error>", &e),
            32
        ))
    );
    std::fs::write(&r, REQUEST).unwrap();
    let k43 = |path: &Path, why: &str| {
        t::KS_43
            .replace("<path>", &path.display().to_string())
            .replace(
                "<it already exists; name a new file, or its folder does not exist>",
                why,
            )
    };
    std::fs::write(&c, "x").unwrap();
    assert_eq!(
        start_files(&r, &c).err(),
        Some((k43(&c, "it already exists; name a new file"), 8))
    );
    let dangling = b.p("dangling");
    std::os::unix::fs::symlink(&missing, &dangling).unwrap();
    assert_eq!(
        start_files(&r, &dangling).err(),
        Some((k43(&dangling, "it already exists; name a new file"), 8))
    );
    assert!(!missing.exists());
    let nowhere = b.p("no/check.txt");
    assert_eq!(
        start_files(&r, &nowhere).err(),
        Some((k43(&nowhere, "its folder does not exist"), 32))
    );
    assert!(start_files(&r, &b.p("out/new.txt")).is_ok());
}

#[test]
fn ms_kit_seed_steel_ok() {
    let mut b = Box1::new();
    let e = bob();
    let mut ui = Ui1::new(&steel_answers(&e));
    ui.tui = true;
    let (code, ui) = b.run_ui(&example(), ui);
    assert_eq!(code, 0, "{:#?}", ui.said);
    let want = [
        "KS-01", "KS-04", "KS-06", "KS-08", "KS-14", "KS-15", "KS-17", "KS-18", "KS-19", "KS-29",
        "KS-23", "KS-24", "KS-26", "KS-45",
    ];
    assert_eq!(ui.ids(), want);
    assert_eq!(b.check_text().as_deref(), Some(CHECK));
    assert_eq!(ui.finals.len(), 2);
    assert_eq!(b.marker(), "loaded\nerased\n");
    // The heading is set after every new screen, and the form has its title.
    let screens: Vec<usize> = (0..ui.events.len())
        .filter(|i| ui.events[*i] == "screen")
        .collect();
    assert!(screens.len() >= 2);
    for i in screens {
        assert_eq!(ui.events[i + 1], format!("heading:{HEADING}"));
    }
    assert!(ui.events.contains(&"form:Second seed plate".to_owned()));
    // ST-UI-01 follows KS-19: a line is read before the erase draws over it.
    let at = ui
        .said
        .iter()
        .position(|s| id_of(s) == Some("KS-19"))
        .unwrap();
    assert_eq!(ui.said[at + 1], crate::net::UI_GO_ON);
    let six = ui.six();
    assert_eq!(six.split(' ').count(), 6);
    let load: Vec<u8> = std::fs::read_dir(b.p("fake"))
        .unwrap()
        .flatten()
        .find(|f| f.file_name().to_string_lossy().starts_with("load-"))
        .map(|f| std::fs::read(f.path()).unwrap())
        .expect("a load");
    for s in [ms1(&e), words(&e), six.clone()] {
        assert!(!load.windows(s.len()).any(|w| w == s.as_bytes()));
    }
    // KS-06 takes words as well as the ms1 line (used above); sweep S.
    sweep(&b, &ui, &[ms1(&e), words(&e)], &[]);
    sweep(&b, &ui, &[six.clone()], &["KS-15".to_owned()]);
    // New six words in a second run.
    std::fs::remove_file(b.check()).unwrap();
    b.write = write;
    let (code, ui2) = b.run(&example(), &steel_answers(&e));
    assert_eq!(code, 0);
    assert_ne!(ui2.six(), six);
}

#[test]
fn ms_kit_seed_wrong_seed() {
    let req = example();
    // Cara's plate for Bob: KS-09, nothing written.
    let b = Box1::new();
    let cara = ent(3);
    let with_cara = req_of(&[
        block('F', "bob", 2, &bob(), ""),
        block('D', "cara", 3, &cara, ""),
    ]);
    let mut a = lines(&["bob", "have"]);
    // The last answer: Enter after KS-09.
    a.extend([l(&ms1(&cara)), l(""), l("")]);
    let (code, ui) = b.run(&with_cara, &a);
    assert_eq!(code, 2);
    assert_eq!(
        ui.text("KS-09"),
        "This is SEED D, cara, not SEED F, bob. Put it back and take out SEED F."
    );
    assert_eq!(ui.count("KS-06"), 2, "the plate from the box again");
    assert_eq!(b.check_text(), None);
    // A foreign seed of letter F.
    let b = Box1::new();
    let foreign = test_entropy(5, "foreign", 32);
    let mut a = lines(&["bob", "have"]);
    // The last answer: the seed's passphrase question, answered empty before KS-13.
    a.extend([l(&ms1(&foreign)), l(""), l("")]);
    let (_, ui) = b.run(&req, &a);
    assert!(ui.has("KS-11") && ui.has("KS-13") && !ui.has("KS-08"));
    // K1: a name not listed, a name with two seeds, numbers, case, spaces.
    let two = req_of(&[
        block('F', "Zoë  Ann", 2, &bob(), ""),
        block('D', "2", 3, &cara, ""),
        block('E', "fay", 1, &ent(4), ""),
        block('G', "fay", 4, &ent(6), ""),
    ]);
    let pick = |answers: &[&str]| {
        let b = Box1::new();
        let mut a = lines(answers);
        a.push(l("have"));
        let (_, ui) = b.run(&two, &a);
        ui
    };
    let ui = pick(&["carl", "FAY", "7", "", "ZOË  ann"]);
    assert_eq!(
        ui.text("KS-02"),
        "There is no carl here. Type a number or a name from the list:"
    );
    assert_eq!(
        ui.text("KS-03"),
        "FAY has more than one seed here. Type the number:"
    );
    assert_eq!(ui.count("KS-02"), 2, "a number out of range names nobody");
    assert_eq!(ui.count("KS-01"), 2, "an empty answer shows the list again");
    assert!(ui.text("KS-04").contains("SEED F"));
    let ui = pick(&["2"]);
    assert!(ui.text("KS-04").contains("SEED D"), "digits are a number");
    let ui = pick(&["zoë ann"]);
    assert!(
        ui.text("KS-04").contains("SEED F"),
        "a run of spaces is one"
    );
    assert!(
        ui.said.iter().any(|s| s == "1  Zoë  Ann, SEED F"),
        "{:?}",
        ui.said
    );
    // A fingerprint 00000000 matches by xpub alone.
    let e = bob();
    let run_block = |edit: &dyn Fn(&mut Block)| {
        let b = Box1::new();
        let mut k = block('F', "bob", 2, &e, "");
        edit(&mut k);
        let (code, ui) = b.run(&req_of(&[k]), &have_answers("bob", &e, &e));
        (code, ui.has("KS-08"), b.check_text())
    };
    assert!(run_block(&|k| k.fp = "00000000".into()).1);
    // A wrong xpub with the right fingerprint does not.
    let other = block('F', "bob", 2, &ent(3), "").xpub;
    assert!(!run_block(&|k| k.xpub = other.clone()).1);
    // The parent fingerprint of the xpub is not compared; the chain code is.
    let run_parsed = |edit: &dyn Fn(&mut Request)| {
        let b = Box1::new();
        let mut req = req_of(&[block('F', "bob", 2, &e, "")]);
        edit(&mut req);
        let (_, ui) = b.run(&req, &have_answers("bob", &e, &e));
        ui.has("KS-08")
    };
    assert!(run_parsed(&|r| {
        let x = &mut r.parsed.seeds[0].keys[0].xpub;
        assert_ne!(x.parent_fingerprint, Default::default());
        x.parent_fingerprint = Default::default();
    }));
    assert!(!run_parsed(&|r| {
        r.parsed.seeds[0].keys[0].xpub.chain_code = [7u8; 32].into();
    }));
    // One seed in two blocks: the chosen block's seat.
    let b = Box1::new();
    let both = req_of(&[block('F', "bob", 2, &e, ""), block('F', "bobby", 7, &e, "")]);
    let (code, ui) = b.run(&both, &have_answers("2", &e, &e));
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(b.check_text().unwrap().contains("\nseed F @7\n"));
}

#[test]
fn ms_kit_seed_from_root() {
    let r = root();
    let pick = |b: &Box1, req: &Request, hidden: &[&str], e: &[u8]| {
        let mut a = lines(&["1", "steel"]);
        a.extend([l(&ms1(&r)), l("")]);
        a.extend(lines(hidden));
        a.extend(lines(&["away", "{six}", ""]));
        a.extend([l(&ms1(e)), l("")]);
        a.extend(lines(&["", "", "destroyed", "{code}"]));
        b.run(req, &a)
    };
    // No passphrase at all.
    let e = grown(&r, "", 'F');
    let b = Box1::new();
    let (code, ui) = pick(&b, &req_of(&[block('F', "bob", 2, &e, "")]), &[], &e);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.has("KS-08") && !ui.has("KS-10") && !ui.has("KS-11"));
    let c = b.check_text().unwrap();
    assert!(
        c.contains("\nfrom root\n") && c.contains("\npassphrase none\n"),
        "{c}"
    );
    // The plate cut is the grown seed's: the root's ms1 is not the answer at KS-18.
    let b = Box1::new();
    let (_, ui) = pick(&b, &req_of(&[block('F', "bob", 2, &e, "")]), &[], &r);
    assert!(ui.has("KS-21"));
    // A root passphrase only.
    let e = grown(&r, "rootpw", 'F');
    let b = Box1::new();
    let (code, ui) = pick(
        &b,
        &req_of(&[block('F', "bob", 2, &e, "")]),
        &["rootpw"],
        &e,
    );
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.has("KS-10") && !ui.has("KS-11"));
    assert!(b.check_text().unwrap().contains("\npassphrase none\n"));
    // Both.
    let b = Box1::new();
    let req = req_of(&[block('F', "bob", 2, &e, "seedpw")]);
    let (code, ui) = pick(&b, &req, &["rootpw", "seedpw"], &e);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.has("KS-10") && ui.has("KS-11"));
    let c = b.check_text().unwrap();
    assert!(
        c.contains("\nfrom root\n") && c.contains("\npassphrase typed\n"),
        "{c}"
    );
    sweep(
        &b,
        &ui,
        &["rootpw".into(), "seedpw".into(), ms1(&e), ms1(&r)],
        &[],
    );
    // Only the seed's own passphrase, on a root without one.
    let e = grown(&r, "", 'F');
    let b = Box1::new();
    let req = req_of(&[block('F', "bob", 2, &e, "seedpw")]);
    let (code, ui) = pick(&b, &req, &["", "seedpw"], &e);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(b.check_text().unwrap().contains("\npassphrase typed\n"));
}

/// Errata E196: T1 less the program's name, and T2.
const EDGE_NOTE: &str = ": the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";
const EDGE_ONLY: &str = "mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.";

#[test]
fn ms_kit_seed_passphrase_edge() {
    let e = bob();
    let own = req_of(&[block('F', "bob", 2, &e, "open sesame")]);
    let r = root();
    let child = grown(&r, "rootpw", 'F');
    let grown_req = req_of(&[block('F', "bob", 2, &child, "")]);
    // `typed` is the plate read, `copy` the second copy typed back.
    let go = |req: &Request, typed: &[u8], copy: &[u8], exact: bool, hidden: &[&str]| {
        let mut b = Box1::new();
        b.exact = exact;
        let mut a = lines(&["1", "have"]);
        a.extend([l(&ms1(typed)), l("")]);
        a.extend(lines(hidden));
        a.push(l("away"));
        a.extend([l(&ms1(copy)), l("")]);
        a.push(l("{code}"));
        let (code, ui) = b.run(req, &a);
        (b, code, ui)
    };
    let noted = |ui: &Ui1| ui.said.iter().filter(|s| s.ends_with(EDGE_NOTE)).count();
    // Removed and said: the seed's own passphrase (KS-11).
    let (b, code, ui) = go(&own, &e, &e, false, &[" open sesame\t"]);
    assert_eq!(
        (code, noted(&ui), ui.count("KS-12")),
        (0, 1, 0),
        "{:#?}",
        ui.said
    );
    assert!(b.check_text().unwrap().contains("\npassphrase typed\n"));
    sweep(&b, &ui, &["open sesame".into()], &[]);
    // Once for each question (KS-11, then KS-12).
    let (_, code, ui) = go(&own, &e, &e, false, &["wrong one ", "open sesame\u{a0}"]);
    assert_eq!((code, noted(&ui), ui.count("KS-12")), (0, 2, 1));
    // Kept under the flag.
    let (_, code, ui) = go(&own, &e, &e, true, &["open sesame ", "open sesame"]);
    assert_eq!((code, noted(&ui), ui.count("KS-12")), (0, 0, 1));
    // An empty answer gives up, as before.
    let (b, _, ui) = go(&own, &e, &e, false, &[""]);
    assert!(ui.has("KS-13") && noted(&ui) == 0 && b.check_text().is_none());
    // The root's passphrase (KS-10), and its retry.
    let (_, code, ui) = go(&grown_req, &r, &child, false, &[" rootpw "]);
    assert_eq!((code, noted(&ui)), (0, 1), "{:#?}", ui.said);
    let retry = ["wrong", "", "\trootpw"];
    let (_, code, ui) = go(&grown_req, &r, &child, false, &retry);
    assert_eq!((code, noted(&ui)), (0, 1), "{:#?}", ui.said);
    // Nothing but spaces: refused at each of the four questions, exit 8.
    let refusals: [(&Request, &[u8], &[&str]); 4] = [
        (&own, &e, &["  "]),
        (&own, &e, &["wrong one", "\t"]),
        (&grown_req, &r, &["\u{feff} "]),
        (&grown_req, &r, &["wrong", "", "   "]),
    ];
    for (req, typed, hidden) in refusals {
        let (b, code, ui) = go(req, typed, &e, false, hidden);
        assert_eq!(code, 8, "{hidden:?}: {:#?}", ui.said);
        assert_eq!(
            ui.finals.first().map(String::as_str),
            Some(EDGE_ONLY),
            "{:#?}",
            ui.finals
        );
        assert!(ui.finals.iter().any(|s| id_of(s) == Some("KS-34")));
        assert!(ui.finals.iter().any(|s| id_of(s) == Some("KS-45")));
        assert!(b.check_text().is_none());
        assert!(!ui.has("KS-13") && noted(&ui) == 0);
    }
}

#[test]
fn ms_kit_seed_passphrase() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "open sesame")]);
    let go = |hidden: &[&str]| {
        let b = Box1::new();
        let mut a = lines(&["bob", "have"]);
        a.extend([l(&ms1(&e)), l("")]);
        a.extend(lines(hidden));
        a.push(l("away"));
        a.extend([l(&ms1(&e)), l("")]);
        a.push(l("{code}"));
        let (code, ui) = b.run(&req, &a);
        (b, code, ui)
    };
    let (b, code, ui) = go(&["wrong one", "open sesame"]);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!((ui.count("KS-11"), ui.count("KS-12")), (1, 1));
    assert!(b.check_text().unwrap().contains("\npassphrase typed\n"));
    sweep(&b, &ui, &["open sesame".into(), "wrong one".into()], &[]);
    let (b, _, ui) = go(&["wrong one", ""]);
    assert!(ui.has("KS-13") && b.check_text().is_none());
    let (b, code, ui) = go(&["one", "two", "three", "open sesame"]);
    assert_eq!(code, 0);
    assert_eq!(ui.count("KS-12"), 3);
    assert!(b.check_text().is_some());
    // `stop` at a hidden prompt is a passphrase.
    let (_, _, ui) = go(&["stop", "open sesame"]);
    assert_eq!(ui.count("KS-12"), 1);
    // The valve after the plate is read: ST-HARD-13 before the passphrase.
    crate::hardening::note_network("main");
    let b = Box1::new();
    let mut a = lines(&["bob", "have"]);
    a.extend([
        l(&ms1(&e)),
        A::Fire(String::new()),
        l("no"),
        l("open sesame"),
    ]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 130, "{:#?}", ui.said);
    let at = ui
        .said
        .iter()
        .position(|s| s == crate::hardening::ST_HARD_13)
        .expect("ST-HARD-13");
    assert!(!ui.said[..at].iter().any(|s| id_of(s) == Some("KS-11")));
    assert!(!ui.events.contains(&"hidden".to_owned()));
    crate::hardening::note_network("signet");
}

/// R59: an `ms1` of another release typed as the new plate is named on the
/// screen, and no part of it is shown.
#[test]
fn versioning_kit_seed_unread_plate() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    // The vector row `ms1-version-2`.
    let unread = "ms10entrszqqqqqqqqqqqqqqqqqqqqqqqqqqqwd02e3yrrv9yj";
    let mut a = lines(&["bob", "steel"]);
    a.extend([l(&ms1(&e)), l("")]);
    a.extend(lines(&["away", "{six}", ""]));
    a.extend([l(unread), l("")]);
    let b = Box1::new();
    let (_, ui) = b.run(&req, &a);
    assert_eq!(
        ui.text("KS-21"),
        "The new copy is not right: it does not read as a seed (ms1 version 2 is not one this release reads (it reads 0)). Type a to type it again, e to cut it again, w to load the SeedHammer again, p for paper instead, or press Ctrl-C to stop:"
    );
    let shown = format!("{:?}", ui.said);
    assert!(
        !unread.as_bytes()[3..]
            .windows(8)
            .any(|w| shown.contains(std::str::from_utf8(w).unwrap())),
        "{shown}"
    );
}

#[test]
fn ms_kit_seed_bad_plate() {
    let e = bob();
    let req = req_of(&[
        block('F', "bob", 2, &e, ""),
        block('D', "cara", 3, &ent(3), ""),
    ]);
    let wrong = test_entropy(5, "changed", 32);
    // Up to the first KS-18.
    let head = || {
        let mut a = lines(&["bob", "steel"]);
        a.extend([l(&ms1(&e)), l("")]);
        a.extend(lines(&["away", "{six}", ""]));
        a
    };
    let go = |tail: Vec<A>| {
        let b = Box1::new();
        let mut a = head();
        a.extend(tail);
        let (code, ui) = b.run(&req, &a);
        assert_eq!(b.check_text(), None);
        (b, code, ui)
    };
    let typed = |s: &str| vec![l(s), l("")];
    // Words do not count as reading the new steel. Uppercase ms1 is normalized.
    let mut retry = typed(&words(&[0x22; 16]));
    retry.extend(typed(&ms1(&e).to_ascii_uppercase()));
    let (_, _, accepted) = go(retry);
    assert!(accepted.said_line(sealed_io::ST_SH_09));
    assert_eq!(accepted.count("KS-18"), 2);
    assert!(accepted.has("KS-19"));
    // `a`: type it again.
    let mut t1 = typed(&ms1(&wrong));
    t1.push(l("a"));
    t1.extend(typed(&ms1(&wrong)));
    let (b, _, ui) = go(t1);
    assert_eq!((ui.count("KS-18"), ui.count("KS-21")), (2, 2));
    assert!(!ui.has("KS-27"));
    assert_eq!(
        ui.text("KS-21"),
        "The new copy is not right: it is a seed, but not SEED F. Type a to type it again, e to cut it again, w to load the SeedHammer again, p for paper instead, or press Ctrl-C to stop:"
    );
    assert_eq!(b.ran("load"), 1);
    // `y`, `ok`, `skip` ask again.
    let mut t1 = typed(&ms1(&wrong));
    t1.extend(lines(&["y", "ok", "skip", ""]));
    let (_, _, ui) = go(t1);
    assert_eq!(ui.count("KS-21"), 5);
    assert!(!ui.has("KS-19") && !ui.has("KS-27"));
    // `e`, `w`, `p` after KS-27.
    let step = |choice: &str, more: &[&str]| {
        let mut t1 = typed(&ms1(&wrong));
        t1.extend(lines(&[choice, "maybe", "destroyed"]));
        t1.extend(lines(more));
        go(t1)
    };
    let (b, _, ui) = step("e", &[]);
    assert_eq!(
        (ui.count("KS-27"), ui.count("KS-18"), b.ran("load")),
        (2, 2, 1)
    );
    let (b, _, ui) = step("w", &[""]);
    assert_eq!(
        (ui.count("KS-17"), ui.count("KS-18"), b.ran("load")),
        (2, 2, 2)
    );
    let (b, _, ui) = step("p", &["", ""]);
    assert!(ui.has("KS-29") && b.ran("erase") == 1, "{:#?}", ui.said);
    let mut t1 = typed(&ms1(&wrong));
    t1.extend(lines(&["p", "none", "", "destroyed", ""]));
    let (_, _, ui) = go(t1);
    assert!(ui.has("KS-33"));
    // Cara's plate: KS-27a and no KS-27.
    let mut t1 = typed(&ms1(&ent(3)));
    t1.extend(lines(&["e", "none"]));
    let (_, _, ui) = go(t1);
    assert!(ui.has("KS-27a") && !ui.has("KS-27"), "{:#?}", ui.said);
    assert!(ui.said_line("it is SEED D, cara."));
    assert!(
        ui.text("KS-27a")
            .starts_with("The plate you typed is SEED D, cara, ")
    );
    // 24 right words: ST-SH-09 and asked again.
    let (_, _, ui) = go(typed(&words(&e)));
    assert!(ui.said_line("those are words: the steel plate holds the ms1 string"));
    assert_eq!(ui.count("KS-18"), 2);
    assert!(!ui.has("KS-19") && !ui.has("KS-21"));
    // An empty first line: KS-18 again.
    let (_, _, ui) = go(vec![l("")]);
    assert_eq!((ui.count("KS-18"), ui.count("KS-21")), (2, 0));
    // Neither an ms1 line nor 12 or 24 words: the ms1 reason.
    let (_, _, ui) = go(typed("abandon abandon zzzz"));
    assert!(ui.said_line(
        "it does not read as a seed (the ms1 string does not read as a seed: a character is mistyped)"
    ));
    // A wrong six-word answer.
    let b = Box1::new();
    let mut a = lines(&["bob", "steel"]);
    a.extend([l(&ms1(&e)), l("")]);
    a.extend(lines(&["away", "one two", "{wrong-last}", ""]));
    let (_, ui) = b.run(&req, &a);
    assert_eq!((ui.count("KS-16"), ui.count("KS-15")), (3, 4));
    // KS-07: the reason without "type it again", and no second KS-06.
    let b = Box1::new();
    let mut a = lines(&["bob", "have"]);
    a.extend(lines(&["", "abandon abandon", "", ""]));
    let (_, ui) = b.run(&req, &a);
    assert_eq!(
        ui.text("KS-07"),
        "That does not read as a seed: a seed has 12 or 24 words; this has 2. Nothing is wrong yet. Type it again:"
    );
    assert_eq!((ui.count("KS-06"), ui.count("KS-07")), (2, 2));
    // Other answers at KS-14 and KS-04 show the text again.
    let b = Box1::new();
    let mut a = lines(&["bob", "gold", "", "have"]);
    a.extend([l(&ms1(&e)), l("")]);
    a.extend(lines(&["yes", ""]));
    let (_, ui) = b.run(&req, &a);
    assert_eq!((ui.count("KS-04"), ui.count("KS-14")), (3, 3));
}

/// The paper route up to KS-33's Enter.
fn paper_head(e: &[u8]) -> Vec<A> {
    let mut a = lines(&["1", "paper"]);
    a.extend([l(&ms1(e)), l("")]);
    a.extend(lines(&["away", ""]));
    a
}

#[test]
fn ms_kit_seed_paper_and_have() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let wrong = test_entropy(5, "changed", 32);
    let b = Box1::new();
    let mut a = paper_head(&e);
    a.extend([l(&ms1(&wrong)), l(""), l("w"), l("e"), l("")]);
    a.extend([l(&words(&e)), l(""), l("{code}")]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.said.iter().any(|s| s == "SEED F: SIGNING DEVICE ONLY"));
    let w: Vec<String> = words(&e).split(' ').map(str::to_owned).collect();
    let first = format!(
        " 1 {:<8}   2 {:<8}   3 {:<8}   4 {}",
        w[0], w[1], w[2], w[3]
    );
    let first = first.trim_start_matches(' ');
    assert!(
        ui.said.iter().any(|s| s.trim_start() == first),
        "{first:?} {:#?}",
        ui.said
    );
    let plate: Vec<String> = ui
        .said
        .iter()
        .filter(|s| {
            s.starts_with("ms1")
                || s.starts_with(" 1 ")
                || s.starts_with(" 5 ")
                || s.starts_with(" 9 ")
                || s.starts_with("13 ")
                || s.starts_with("17 ")
                || s.starts_with("21 ")
        })
        .cloned()
        .collect();
    assert!(plate.iter().any(|s| s.replace(' ', "").len() > 30));
    assert_eq!(
        ui.text("KS-21"),
        "The new copy is not right: it is a seed, but not SEED F. Type a to type it again, e to see it again, or press Ctrl-C to stop:"
    );
    assert_eq!(ui.count("KS-33"), 2);
    // The screen is cleared after Enter at KS-33 and before KS-44.
    let k33 = ui.events.iter().position(|x| x == "KS-33").unwrap();
    let k44 = ui.events.iter().position(|x| x == "KS-44").unwrap();
    let read = k33 + ui.events[k33..].iter().position(|x| x == "read").unwrap();
    assert!(ui.events[read..k44].contains(&"screen".to_owned()));
    assert!(!ui.events[k33..read].contains(&"screen".to_owned()));
    let c = b.check_text().unwrap();
    assert!(
        c.contains("\ncopy paper\n") && c.contains("\nseedhammer unused\n"),
        "{c}"
    );
    assert!(b.calls().is_empty());
    assert!(ui.has("KS-19"));
    let mut shown = plate.clone();
    shown.push("KS-33".into());
    sweep(&b, &ui, &[words(&e), ms1(&e)], &shown);
    // `have`: `a` only.
    let b = Box1::new();
    let mut a = have_answers("1", &e, &wrong);
    a.pop();
    a.extend(lines(&["e", "p", "a"]));
    a.extend([l(&ms1(&e)), l(""), l("{code}")]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!(
        ui.text("KS-21"),
        "The new copy is not right: it is a seed, but not SEED F. Type a to type it again, or press Ctrl-C to stop:"
    );
    assert_eq!(
        (ui.count("KS-21"), ui.count("KS-20"), ui.count("KS-19")),
        (3, 2, 1)
    );
    let c = b.check_text().unwrap();
    assert!(c.contains("\ncopy have\n") && c.contains("\nseedhammer unused\n"));
    assert!(b.calls().is_empty());
    sweep(&b, &ui, &[words(&e), ms1(&e)], &[]);
    // A 12-word seed gives a 12-word copy.
    let short = test_entropy(5, "short", 16);
    let b = Box1::new();
    let mut a = paper_head(&short);
    a.extend([l(&words(&short)), l(""), l("{code}")]);
    let (code, ui) = b.run(&req_of(&[block('F', "bob", 2, &short, "")]), &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(
        ui.said.iter().any(|s| s.starts_with(" 9 "))
            && !ui.said.iter().any(|s| s.starts_with("13 "))
    );
    // No RAM folder: KS-05 then KS-04; paper works.
    let mut b = Box1::new();
    let why = "no RAM-only folder was found (XDG_RUNTIME_DIR is not set)".to_owned();
    b.runtime = Some(Err(why.clone()));
    let mut a = lines(&["1", "steel", "paper"]);
    a.extend([
        l(&ms1(&e)),
        l(""),
        l("away"),
        l(""),
        l(&ms1(&e)),
        l(""),
        l("{code}"),
    ]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!(ui.text("KS-05"), t::KS_05.replace("<why>", &why));
    assert_eq!(&ui.ids()[1..4], ["KS-04", "KS-05", "KS-04"]);
    // Both the folder and picotool missing: the folder is named.
    let mut b = Box1::new();
    b.runtime = Some(Err(why.clone()));
    b.program = b.p("no-picotool");
    let (_, ui) = b.run(&req, &lines(&["1", "steel"]));
    assert_eq!(ui.text("KS-05"), t::KS_05.replace("<why>", &why));
    // picotool alone.
    let mut b = Box1::new();
    b.program = b.p("no-picotool");
    let (_, ui) = b.run(&req, &lines(&["1", "steel"]));
    assert!(ui.said_line("Steel is not possible on this computer: picotool cannot be used: "));
    // The folder cannot be made.
    let b = Box1::new();
    std::fs::write(b.p("rt/refugium-sitting"), "a file").unwrap();
    let mut ui = Ui1::new(&lines(&["1", "steel"]));
    crate::wipe::clear_stop_for_test();
    run(&req, &b.check(), false, &mut ui, &b.env());
    let os = std::io::Error::from_raw_os_error(libc::EEXIST);
    assert_eq!(
        ui.text("KS-05"),
        t::KS_05.replace(
            "<why>",
            &format!(
                "the RAM-only folder {} cannot be made: {os}",
                b.p("rt/refugium-sitting").display()
            )
        )
    );
    // The random source at the six words: KS-05, KS-04, then paper.
    let b = Box1::new();
    rng_fail(1);
    let mut a = lines(&["1", "steel"]);
    a.extend([
        l(&ms1(&e)),
        l(""),
        l("away"),
        l("paper"),
        l(""),
        l(&ms1(&e)),
        l(""),
        l("{code}"),
    ]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(
        ui.text("KS-05")
            .contains("this computer's random source failed (planted)")
    );
    assert!(b.calls().iter().all(|c| c == "version"));
    // At the salt twice (calls 1 and 2 of the source) and at the iv (call 2).
    for mask in [0b110, 0b100] {
        let b = Box1::new();
        rng_fail(mask);
        let mut a = lines(&["1", "steel"]);
        a.extend([l(&ms1(&e)), l(""), l("away"), l("{six}"), l("")]);
        let (code, ui) = b.run(&req, &a);
        assert_eq!(code, 2);
        assert!(
            ui.said_line(
                "the plates file could not be written (planted): the SeedHammer was not written"
            ),
            "{:#?}",
            ui.said
        );
        assert_eq!(
            (ui.count("KS-17"), b.ran("load"), b.marker().as_str()),
            (2, 0, "")
        );
        assert!(ui.finals.iter().any(|f| f == t::KS_34));
        // Enter with a good source loads.
        let b = Box1::new();
        rng_fail(mask);
        let mut a = lines(&["1", "steel"]);
        a.extend([l(&ms1(&e)), l(""), l("away"), l("{six}"), l(""), l("")]);
        let (_, ui) = b.run(&req, &a);
        assert!(ui.has("KS-18") && b.ran("load") == 1, "{:#?}", ui.said);
    }
    rng_fail(0);
}

#[test]
fn ms_kit_seed_erase_escape() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let leave = "leave the payload on the SeedHammer";
    // Every erase fails while the file `stuck` exists.
    let stuck =
        "if [ \"$1\" = erase ] && [ -f \"$FAKE_PICOTOOL_DIR/stuck\" ]; then echo stuck; exit 1; fi";
    let to_erase = |tail: &[&str]| {
        let mut a = lines(&["1", "steel"]);
        a.extend([
            l(&ms1(&e)),
            l(""),
            l("away"),
            l("{six}"),
            l(""),
            l(&ms1(&e)),
            l(""),
            l(""),
        ]);
        a.extend(lines(tail));
        a
    };
    // Dirty region: asked again; then a good erase.
    let mut b = Box1::new();
    b.wrap("if [ \"$1\" = erase ] && [ -f \"$FAKE_PICOTOOL_DIR/once\" ]; then rm \"$FAKE_PICOTOOL_DIR/once\"; echo stuck; exit 1; fi");
    std::fs::write(b.p("fake/once"), "").unwrap();
    let (code, ui) = b.run(&req, &to_erase(&[leave, "", "", "destroyed", "{code}"]));
    // The way out was typed before any erase failed: not taken.
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(!ui.has("KS-28") && ui.has("KS-29"));
    assert_eq!(b.marker(), "loaded\nerased\n");
    // Stuck: the way out, KS-28, `left`, no KS-29.
    let mut b = Box1::new();
    b.wrap(stuck);
    std::fs::write(b.p("fake/stuck"), "").unwrap();
    let (code, ui) = b.run(&req, &to_erase(&["", leave, "", "{code}"]));
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.has("KS-28") && !ui.has("KS-29") && !ui.has("KS-28a"));
    assert_eq!(b.marker(), "loaded\nleft\n");
    assert!(b.check_text().unwrap().contains("\nseedhammer left\n"));
    // The same way out in the erase that KS-30 started.
    let mut b = Box1::new();
    b.wrap(stuck);
    std::fs::write(b.p("fake/stuck"), "").unwrap();
    b.set_marker("loaded\n");
    let mut a = lines(&["erase", "", leave, ""]);
    a.extend(have_answers("1", &e, &e));
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.has("KS-28a") && !ui.has("KS-28") && ui.has("KS-01"));
    assert_eq!(b.marker(), "loaded\nleft\n");
    assert!(b.check_text().unwrap().contains("\nseedhammer unused\n"));
    // A stop after that way out: KS-39.
    std::fs::remove_file(b.check()).unwrap();
    b.set_marker("loaded\n");
    let (_, ui) = b.run(&req, &lines(&["erase", "", leave, "", "1"]));
    assert!(ui.finals.iter().any(|f| f == t::KS_39), "{:?}", ui.finals);
    // `stop` at the erase prompt of the run's own erase.
    let b = Box1::new();
    let (code, ui) = b.run(&req, &to_erase(&["stop"]));
    assert_eq!(code, 130, "{:#?}", ui.said);
    assert!(ui.finals.iter().any(|f| *f == t::KS_35.replace("<L>", "F")));
    assert_eq!(b.marker(), "loaded\n");
}

#[test]
fn ms_kit_seed_check_file() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let answers = |tail: Vec<A>| {
        let mut a = have_answers("1", &e, &e);
        a.pop();
        a.extend(tail);
        a
    };
    // A path that exists: exit 8, bytes unchanged.
    let b = Box1::new();
    std::fs::write(b.check(), "theirs").unwrap();
    std::fs::write(b.p("r.txt"), REQUEST).unwrap();
    assert_eq!(
        start_files(&b.p("r.txt"), &b.check()).err().map(|x| x.1),
        Some(8)
    );
    assert_eq!(b.check_text().as_deref(), Some("theirs"));
    // A file made between KS-43 and K8 is unchanged: KS-22.
    let other = b.p("out/second.txt");
    let (code, ui) = b.run(
        &req,
        &answers(vec![l(other.to_str().unwrap()), l("{code}")]),
    );
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!(b.check_text().as_deref(), Some("theirs"));
    assert!(ui.text("KS-22").contains("File exists"));
    assert!(std::fs::read_to_string(&other).unwrap().ends_with("end\n"));
    // A full disk: KS-22, another path works, nothing left at the first.
    let mut b = Box1::new();
    WRITES.store(0, Ordering::SeqCst);
    b.write = full_once;
    let other = b.p("out/second.txt");
    let (code, ui) = b.run(
        &req,
        &answers(vec![l(other.to_str().unwrap()), l("{code}")]),
    );
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!(b.check_text(), None);
    let os = std::io::Error::from_raw_os_error(libc::ENOSPC).to_string();
    assert_eq!(
        ui.text("KS-22"),
        t::KS_22
            .replace("<path>", &b.check().display().to_string())
            .replace("<why>", &os)
    );
    // A read-back that differs removes that file; Enter takes the same path.
    let mut b = Box1::new();
    WRITES.store(0, Ordering::SeqCst);
    b.write = other_once;
    std::fs::write(b.p("out/keep"), "keep").unwrap();
    let (code, ui) = b.run(
        &req,
        &answers(vec![l(""), l("wrong"), l("{prefix}"), l("{code}")]),
    );
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert!(ui.text("KS-22").contains("it read back different bytes"));
    assert!(b.check_text().unwrap().ends_with("end\n"));
    assert_eq!(std::fs::read_to_string(b.p("out/keep")).unwrap(), "keep");
    assert!(
        ui.text("KS-23")
            .contains(&kf::check_code(b.check_text().unwrap().as_bytes()))
    );
    assert_eq!((ui.count("KS-25"), ui.count("KS-24")), (2, 3));
    // The code in small letters with a space for the dash.
    let b = Box1::new();
    let text_code = {
        let (_, ui) = b.run(&req, &answers(vec![A::Eof]));
        ui.code()
    };
    std::fs::remove_file(b.check()).unwrap();
    let typed = format!(
        " {} ",
        text_code
            .as_deref()
            .expect("code")
            .to_lowercase()
            .replace('-', " ")
    );
    let (code, _) = b.run(&req, &answers(vec![l(&typed)]));
    assert_eq!(code, 0);
    // Words, an ms1 line, `y` and a passphrase with a slash make no file.
    let mut b = Box1::new();
    b.write = full_disk;
    let (_, ui) = b.run(
        &req,
        &answers(vec![l(&words(&e)), l(&ms1(&e)), l("y"), l("ab/cd")]),
    );
    assert_eq!(ui.count("KS-22"), 5);
    assert!(!ui.said_line("ab/cd"));
    let mut left = Vec::new();
    files(&b.p("out"), &mut left);
    assert!(left.is_empty(), "{left:?}");
    sweep(&b, &ui, &[words(&e), ms1(&e), "ab/cd".into()], &[]);
}

/// The expected last text of a stopped run, from what the run had done.
fn place(b: &Box1, ui: &Ui1, started_at_ks30: bool) -> String {
    let code_path = |ui: &Ui1| {
        t::KS_37
            .replace("<path>", &b.check().display().to_string())
            .replace("<code>", &ui.code().expect("code"))
    };
    let l = |s: &str| s.replace("<L>", "F");
    if ui.has("KS-23") {
        return code_path(ui);
    }
    let blank_of_ks30 = ui.has("KS-29") && !ui.has("KS-17");
    if started_at_ks30 && !blank_of_ks30 && b.ran("load") == 0 {
        return t::KS_39.to_owned();
    }
    if b.ran("load") == 0 {
        return if ui.has("KS-19") { t::KS_36 } else { t::KS_34 }.to_owned();
    }
    if !ui.said_line("erased and reads back blank") {
        return l(t::KS_35);
    }
    if ui.has("KS-19") {
        t::KS_36.to_owned()
    } else {
        t::KS_38.to_owned()
    }
}

#[test]
fn ms_kit_seed_stop_everywhere() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let steel = {
        let mut a = lines(&["1", "steel"]);
        a.extend([
            l(&ms1(&e)),
            l(""),
            l("away"),
            l("{six}"),
            l(""),
            l(&ms1(&e)),
            l(""),
        ]);
        a.extend(lines(&["", "", "destroyed", "{code}"]));
        a
    };
    let paper = {
        let mut a = paper_head(&e);
        a.extend([l(&ms1(&e)), l(""), l("{code}")]);
        a
    };
    let have = have_answers("1", &e, &e);
    let ks30 = {
        let mut a = lines(&["erase", "", "destroyed"]);
        a.extend(have_answers("1", &e, &e));
        a
    };
    // KS-24 after the way out of KS-30's erase, and a p route.
    let p_route = {
        let mut a = lines(&["1", "steel"]);
        a.extend([l(&ms1(&e)), l(""), l("away"), l("{six}"), l("")]);
        a.extend([
            l(&ms1(&ent(3))),
            l(""),
            l("p"),
            l("none"),
            l(""),
            l("destroyed"),
            l(""),
        ]);
        a.extend([l(&ms1(&e)), l(""), l("{code}")]);
        a
    };
    let decoys = |b: &Box1| {
        for (p, s) in [
            ("state/approval", "A"),
            ("out/card", "C"),
            ("out/hand-back", "H"),
        ] {
            std::fs::write(b.p(p), s).unwrap();
        }
    };
    for (name, marker, route) in [
        ("steel", "", &steel),
        ("paper", "", &paper),
        ("have", "", &have),
        ("ks30", "loaded\n", &ks30),
        ("p", "", &p_route),
    ] {
        // The full run, to know how many prompts there are.
        let b = Box1::new();
        b.set_marker(marker);
        let (code, ui) = b.run(&req, route);
        assert_eq!(code, 0, "{name} {:#?}", ui.said);
        let prompts = ui.reads;
        for n in 0..prompts {
            for (stop, want) in [
                (A::Eof, 2),
                (l("stop"), 130),
                (A::Signal, 143),
                (A::Valve, 32),
            ] {
                let b = Box1::new();
                b.set_marker(marker);
                decoys(&b);
                let mut a: Vec<A> = route[..n].to_vec();
                a.push(stop.clone());
                let (code, ui) = b.run(&req, &a);
                // `stop` is a passphrase at a hidden prompt; none is on these routes.
                assert_eq!(code, want, "{name} {n} {stop:?} {:#?}", ui.said);
                let text = place(&b, &ui, marker == "loaded\n");
                let mut finals = vec![text];
                if ui.has("KS-06") {
                    finals.push(t::KS_45.to_owned());
                }
                if want == 32 {
                    finals.insert(0, crate::valve::st_hard_11_now(false));
                }
                assert_eq!(ui.finals, finals, "{name} {n} {stop:?} {:#?}", ui.said);
                assert_eq!(b.check_text().is_some(), ui.has("KS-23"), "{name} {n}");
                for (p, s) in [
                    ("state/approval", "A"),
                    ("out/card", "C"),
                    ("out/hand-back", "H"),
                ] {
                    assert_eq!(std::fs::read_to_string(b.p(p)).unwrap(), s);
                }
            }
        }
    }
    // After the way out of this run's own erase: KS-35.
    let stuck = "if [ \"$1\" = erase ]; then echo stuck; exit 1; fi";
    let mut b = Box1::new();
    b.wrap(stuck);
    let mut a = steel[..10].to_vec();
    a.extend(lines(&["", "leave the payload on the SeedHammer", "stop"]));
    let (_, ui) = b.run(&req, &a);
    assert!(ui.has("KS-28"));
    assert!(
        ui.finals.contains(&t::KS_35.replace("<L>", "F")),
        "{:#?}",
        ui.said
    );
    // After the way out of KS-30's erase a stop before K8 is KS-39, at KS-24 KS-37.
    for (tail, k37) in [(vec![l("1")], false), (have_answers("1", &e, &e), true)] {
        let mut b = Box1::new();
        b.wrap(stuck);
        b.set_marker("loaded\n");
        let mut a = lines(&["erase", "", "leave the payload on the SeedHammer", ""]);
        a.extend(tail);
        if k37 {
            a.pop();
        }
        let (_, ui) = b.run(&req, &a);
        let want = if k37 {
            t::KS_37
                .replace("<path>", &b.check().display().to_string())
                .replace("<code>", &ui.code().expect("code"))
        } else {
            t::KS_39.to_owned()
        };
        assert!(ui.finals.contains(&want), "{:#?}", ui.said);
    }
    // Any other answer shows the text of the place again and does nothing.
    let b = Box1::new();
    b.set_marker("loaded\n");
    let (_, ui) = b.run(&req, &lines(&["", "what", "gone", "no", "gone", "Y", "1"]));
    assert_eq!(
        (ui.count("KS-30"), ui.count("KS-31")),
        (4, 2),
        "{:#?}",
        ui.said
    );
    assert!(b.calls().is_empty());
}

#[test]
fn ms_kit_seed_marker() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let mut b = Box1::new();
    let m = b.p("state").join(MARKER);
    b.wrap(&format!(
        "if [ \"$1\" = load ]; then if grep -q loaded '{}'; then : > \"$FAKE_PICOTOOL_DIR/saw\"; fi; echo no; exit 1; fi",
        m.display()
    ));
    let mut a = lines(&["1", "steel"]);
    a.extend([l(&ms1(&e)), l(""), l("away"), l("{six}"), l("")]);
    let (_, ui) = b.run(&req, &a);
    assert!(
        b.p("fake/saw").exists(),
        "the marker held `loaded` at the load"
    );
    assert!(ui.said_line("the SeedHammer was not written ("));
    assert!(ui.finals.contains(&t::KS_35.replace("<L>", "F")));
    assert_eq!(b.marker(), "loaded\n");
    // A new run: KS-30 before KS-01; Enter asks again, no erase call.
    b.program = fake_script();
    let (_, ui) = b.run(&req, &lines(&["", "stop"]));
    assert_eq!(ui.ids(), ["KS-30", "KS-30", "KS-39"]);
    assert_eq!(b.ran("erase"), 0);
    // `erase` erases, then KS-29; after `erased` no KS-30.
    let (_, ui) = b.run(&req, &lines(&["erase", "", "destroyed"]));
    assert_eq!(&ui.ids()[..3], ["KS-30", "KS-29", "KS-01"]);
    assert_eq!(b.ran("erase"), 1);
    assert_eq!(b.marker(), "loaded\nerased\n");
    let (_, ui) = b.run(&req, &[]);
    assert!(!ui.has("KS-30"));
    // Unknown words are skipped.
    b.set_marker("loaded\nmoon\n");
    let (_, ui) = b.run(&req, &[]);
    assert!(ui.has("KS-30"));
    // Without a RAM folder, or one that cannot be made: KS-30a, KS-30, no call.
    let calls = b.calls().len();
    let why = "no RAM-only folder was found (XDG_RUNTIME_DIR is not set)".to_owned();
    b.runtime = Some(Err(why.clone()));
    b.set_marker("left\n");
    let (_, ui) = b.run(&req, &lines(&["erase"]));
    assert_eq!(ui.text("KS-30a"), t::KS_30A.replace("<why>", &why));
    assert_eq!(&ui.ids()[..3], ["KS-30", "KS-30a", "KS-30"]);
    b.runtime = Some(Ok(b.p("nowhere")));
    let (_, ui) = b.run(&req, &lines(&["erase"]));
    assert!(
        ui.text("KS-30a").contains("the RAM-only folder "),
        "{:#?}",
        ui.said
    );
    assert!(ui.text("KS-30a").contains(" cannot be made: "));
    assert_eq!(b.calls().len(), calls);
    b.runtime = None;
    // `gone` needs `y`.
    let (_, ui) = b.run(&req, &lines(&["gone", "no", "gone", "y"]));
    assert_eq!((ui.count("KS-31"), ui.has("KS-01")), (2, true));
    assert_eq!(b.marker(), "left\nerased\n");
    assert_eq!(b.calls().len(), calls);
    // A marker that cannot be read says nothing.
    let b = Box1::new();
    std::fs::create_dir(b.p("state").join(MARKER)).unwrap();
    let (_, ui) = b.run(&req, &[]);
    assert_eq!(ui.ids()[0], "KS-01");
    // Unwritable marker: KS-32 once, the run goes on (a load, a second load).
    let mut a = lines(&["1", "steel"]);
    a.extend([l(&ms1(&e)), l(""), l("away"), l("{six}"), l("")]);
    let wrong = test_entropy(5, "changed", 32);
    a.extend([l(&ms1(&wrong)), l(""), l("w"), l("none"), l("")]);
    a.extend([
        l(&ms1(&e)),
        l(""),
        l(""),
        l(""),
        l("destroyed"),
        l("{code}"),
    ]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!((ui.count("KS-32"), b.ran("load")), (1, 2));
}

/// `skip` never passes a type-back: from steel, from paper, of a copy held (spec 4.4 step 5,
/// 4.5, K7).
#[test]
fn ms_kit_seed_type_back_skip() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    for typed in ["skip", " SKIP "] {
        // Steel.
        let b = Box1::new();
        let mut a = lines(&["bob", "steel"]);
        a.extend([l(&ms1(&e)), l("")]);
        a.extend(lines(&["away", "{six}", "", typed, ""]));
        let (code, ui) = b.run(&req, &a);
        assert_eq!(code, 2, "{:#?}", ui.said);
        assert_eq!(
            ui.text("KS-21"),
            "The new copy is not right: it does not read as a seed (the ms1 string does not read as a seed: a character is mistyped). Type a to type it again, e to cut it again, w to load the SeedHammer again, p for paper instead, or press Ctrl-C to stop:"
        );
        assert!(!ui.has("KS-19") && !ui.has("KS-29") && !ui.has("KS-23"));
        assert_eq!(
            (b.check_text(), b.ran("erase"), b.marker().as_str()),
            (None, 0, "loaded\n")
        );
        assert!(ui.finals.contains(&t::KS_35.replace("<L>", "F")));
        // Paper, and a copy held.
        for (how, before) in [("paper", &["away", ""][..]), ("have", &["away"][..])] {
            let b = Box1::new();
            let mut a = lines(&["bob", how]);
            a.extend([l(&ms1(&e)), l("")]);
            a.extend(lines(before));
            a.extend(lines(&[typed, ""]));
            let (code, ui) = b.run(&req, &a);
            assert_eq!(code, 2, "{how} {:#?}", ui.said);
            assert!(ui.text("KS-21").starts_with(
                "The new copy is not right: it does not read as a seed (word 1 is not a word of the BIP-39 English list). Type a to type it again"
            ), "{how}");
            assert!(!ui.has("KS-19") && !ui.has("KS-23"), "{how}");
            assert_eq!(b.check_text(), None, "{how}");
            assert!(ui.finals.iter().any(|f| f == t::KS_34), "{how}");
        }
    }
}

/// `paper` at KS-17 after a tried load erases first (spec 4.4 step 2).
#[test]
fn ms_kit_seed_paper_after_failed_load() {
    let e = bob();
    let req = req_of(&[block('F', "bob", 2, &e, "")]);
    let mut b = Box1::new();
    b.wrap("if [ \"$1\" = load ]; then echo no; exit 1; fi");
    let mut a = lines(&["1", "steel"]);
    a.extend([l(&ms1(&e)), l("")]);
    // KS-17 Enter (the load fails), KS-17 paper, the erase, KS-29, KS-33, the type-back.
    a.extend(lines(&[
        "away",
        "{six}",
        "wait",
        "",
        "paper",
        "",
        "destroyed",
        "wait",
        "",
    ]));
    a.extend([l(&ms1(&e)), l(""), l("{code}")]);
    let (code, ui) = b.run(&req, &a);
    assert_eq!(code, 0, "{:#?}", ui.said);
    assert_eq!(ui.count("KS-17"), 3);
    assert_eq!(ui.count("KS-33"), 2);
    assert_eq!(b.ran("erase"), 1);
    let at = |id: &str| ui.ids().iter().position(|x| *x == id).expect("said");
    assert!(at("KS-29") < at("KS-33"));
    let c = b.check_text().unwrap();
    assert!(
        c.contains("\ncopy paper\n") && c.contains("\nseedhammer erased\n"),
        "{c}"
    );
    assert_eq!(b.marker(), "loaded\nerased\n");
}

#[test]
fn kit_stop_claim_is_scoped_to_this_run() {
    assert!(t::KS_34.contains("in this run"));
    assert!(t::KS_34.contains("earlier load"));
}

#[test]
fn kit_plate_prompts_allow_a_root_source() {
    assert!(t::KS_08.contains("matches your wallets"));
    assert!(!t::KS_08.starts_with("This is SEED"));
    assert!(!t::KS_14.contains("looks exactly the same"));
}

#[test]
fn copy_retry_names_the_stop_key() {
    assert!(t::KS_21.contains("Ctrl-C"));
}

#[test]
fn matched_copy_without_a_load_is_kept() {
    assert_eq!(super::copy_stop_text(true, false, true), t::KS_35);
    assert_eq!(super::copy_stop_text(false, false, false), t::KS_34);
    assert_eq!(super::copy_stop_text(false, false, true), t::KS_36);
}

#[test]
fn named_answers_have_a_wiping_owner() {
    fn check(answer: R<Zeroizing<String>>) -> R<Zeroizing<String>> {
        answer
    }
    let _typed = |run: &mut Run<'_>| check(run.ask());
}

#[test]
fn retry_root_password_without_reentering_plate() {
    let entropy = root();
    let expected = grown(&entropy, "rootpw", 'F');
    let req = req_of(&[block('F', "bob", 2, &expected, "")]);
    let env = Env {
        rng,
        runtime: Err("no folder".into()),
        runner: Runner::current(),
        markers: None,
        write,
    };
    let mut ui = Ui1::new(&lines(&["mistyped", "", "rootpw"]));
    let mut run = Run {
        ui: StopUi(&mut ui),
        r: &req,
        env: &env,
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
        exact: false,
        refused: None,
    };
    let Ok(Some((actual, kf::From::Root, kf::Passphrase::None))) =
        run.judge(Zeroizing::new(entropy))
    else {
        panic!("the correct root password must match the fixture")
    };
    assert!(actual.as_slice() == expected);
    assert!(ui.has("KS-08") && !ui.has("KS-13"));
}

/// A root made with `letters none` (mask 0) also grows seeds: its plate must be tried too.
#[test]
fn dr_root_without_letters_is_tried() {
    let mut entropy = root();
    entropy[0] &= 0xf0;
    entropy[1] = 0;
    entropy[2] &= 0x1f;
    assert_eq!(mr_codec::seeds::mask_of(&entropy), 0);
    let expected = grown(&entropy, "", 'F');
    let req = req_of(&[block('F', "bob", 2, &expected, "")]);
    let env = Env {
        rng,
        runtime: Err("no folder".into()),
        runner: Runner::current(),
        markers: None,
        write,
    };
    let mut ui = Ui1::new(&lines(&[""]));
    let mut run = Run {
        ui: StopUi(&mut ui),
        r: &req,
        env: &env,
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
        exact: false,
        refused: None,
    };
    let got = run.judge(Zeroizing::new(entropy));
    assert!(
        matches!(got, Ok(Some((_, kf::From::Root, kf::Passphrase::None)))),
        "the right root is refused; KS-13 shown: {}",
        ui.has("KS-13")
    );
}
