//! Practice mode (§T12): the built-in cases, their pre-fills and the generator.

pub use crate::practice_ui::Fill;
use crate::sit::Refusal;
#[cfg(test)]
use std::collections::BTreeSet;

/// §T12.6's case block, committed as `practice/cases.in` (the gate checks it
/// against the spec).
#[cfg(test)]
pub const CASES_IN: &str = include_str!("../practice/cases.in");

/// One library case (§T12.6): the three files of its folder the program reads (the plan, the case
/// file and `finalize-response.json`); `hand-back.txt`, the fourth, only the generator and the
/// tests read.
pub struct Case {
    pub name: String,
    pub plan: Vec<u8>,
    pub practice: String,
    /// `finalize-response.json`: the finalizer's answer `{core, labels, refuges, executors}` to
    /// this case's approval and `hand-back.txt` (made by `practice_gen`).
    pub finalize_response: Vec<u8>,
}

macro_rules! lib_case {
    ($n:literal) => {
        (
            $n,
            include_bytes!(concat!("../practice/", $n, "/plan.txt")) as &[u8],
            include_bytes!(concat!("../practice/", $n, "/practice.txt")) as &[u8],
            include_bytes!(concat!("../practice/", $n, "/finalize-response.json")) as &[u8],
        )
    };
}

type Files = (&'static str, &'static [u8], &'static [u8], &'static [u8]);

/// The library, built into the binary (§T12.1), in §T12.6's order.
const LIBRARY: [Files; 7] = [
    lib_case!("full-1"),
    lib_case!("full-2"),
    lib_case!("full-3"),
    lib_case!("full-4"),
    lib_case!("brought-phone-1"),
    lib_case!("brought-phone-2"),
    lib_case!("one-seed"),
];

/// `cases.txt`, built in.
pub const CASES_TXT: &str = include_str!("../practice/cases.txt");

/// The case `name` of the library, if there is one.
pub fn case(name: &str) -> Option<Case> {
    LIBRARY.iter().find(|f| f.0 == name).map(|f| Case {
        name: f.0.to_owned(),
        plan: f.1.to_vec(),
        practice: String::from_utf8_lossy(f.2).into_owned(),
        finalize_response: f.3.to_vec(),
    })
}

/// ST-PR-03 (stdout): the list, one line per case of `cases.txt`.
pub fn list_text() -> String {
    let mut out = String::from("practice cases (run one with mr-sitting practice <case>):\n");
    for l in CASES_TXT.lines() {
        out.push_str("  ");
        out.push_str(&l.replacen(' ', ": ", 1));
        out.push('\n');
    }
    out
}

/// ST-PR-06.
pub fn st_pr_06(case: &str) -> String {
    format!("mr-sitting: there is no practice case {case}: mr-sitting practice lists them")
}

/// The case loader's network test (§T12.1): ST-PR-04 as `Refusal(text, 2)`
/// when `plan`'s network is not `signet`.
pub fn check_network(name: &str, plan: &[u8]) -> Result<(), Refusal> {
    let net = plan
        .split(|b| *b == b'\n')
        .filter_map(|l| std::str::from_utf8(l).ok())
        .find_map(|l| l.strip_prefix("network "))
        .unwrap_or("");
    if net == "signet" {
        Ok(())
    } else {
        Err(Refusal(
            format!("mr-sitting: practice case {name} is on {net}: practice runs on signet only"),
            2,
        ))
    }
}

/// Every committed case, in `cases.txt`'s order (§T12.6).
#[cfg(test)]
pub fn committed_cases() -> Vec<Case> {
    CASES_TXT
        .lines()
        .filter_map(|l| l.split(' ').next())
        .filter_map(case)
        .collect()
}

/// How a seed's plate check goes (§T12.6 `check`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Right,
    WrongPassphrase,
}

/// The practice run the session sees (§T12.1): the case, its files' folder.
pub struct Run {
    pub case: Case,
    pub file: CaseFile,
    /// `<dir>` as ST-PR-08 names it.
    pub dir_shown: String,
    pub plan_id: String,
    /// The case's approval (format `-3`), the bytes written into the practice folder.
    pub approval: Vec<u8>,
}

impl Run {
    /// The approval's file name: `refugium-approval-<sha256 of its bytes>.json`.
    pub fn approval_name(&self) -> String {
        format!(
            "refugium-approval-{}.json",
            crate::session::sha256_hex(&self.approval)
        )
    }

    /// A practice file's name for `kind` (`plan`, `handback`, `closing-in`, `closing-out`).
    pub fn file_name(&self, kind: &str) -> String {
        format!("refugium-{kind}-{}.txt", self.plan_id)
    }

    /// `<dir>/<file>`, the way the texts print a practice path.
    pub fn shown(&self, kind: &str) -> String {
        format!("{}/{}", self.dir_shown, self.file_name(kind))
    }

    /// ST-PR-08.
    pub fn st_pr_08(&self) -> String {
        format!(
            "practice files go into {}: the plan {} and approval now; the hand-back, result and closing files as the sitting goes on",
            self.dir_shown,
            self.file_name("plan")
        )
    }

    /// ST-PR-01, or ST-PR-02 for a changed run (§T12.4).
    pub fn banner(&self, changed: bool) -> String {
        if changed {
            format!(
                "PRACTICE on signet, case {}, changed: differs from the stored files",
                self.case.name
            )
        } else {
            format!(
                "PRACTICE on signet, case {}: not a real wallet; values are public",
                self.case.name
            )
        }
    }
}

const FILE_KINDS: [&str; 4] = ["plan", "handback", "closing-in", "closing-out"];

/// §T12.1: the case, the folder and the plan file; the run, the folder and
/// the path of each file.
pub fn start(
    name: &str,
    dir: Option<&std::path::Path>,
) -> Result<(Run, std::path::PathBuf), Refusal> {
    let Some(case) = case(name) else {
        return Err(Refusal(st_pr_06(name), mr_cli::exit_codes::USAGE));
    };
    start_case(case, dir)
}

/// [`start`] for a case already in hand (the generator and the tests' driver).
pub fn start_case(
    case: Case,
    dir: Option<&std::path::Path>,
) -> Result<(Run, std::path::PathBuf), Refusal> {
    use std::os::unix::fs::DirBuilderExt as _;
    let name = case.name.clone();
    let name = name.as_str();
    check_network(name, &case.plan)?;
    let file = case.file().map_err(|e| {
        Refusal(
            format!("mr-sitting: practice file practice/{name}/practice.txt: {e}"),
            mr_cli::exit_codes::INTERNAL,
        )
    })?;
    let plan_id = if file.plan_id.is_empty() {
        // The empty library of S34 holds no case file: the plan's own id.
        String::from_utf8_lossy(&case.plan)
            .lines()
            .find_map(|l| l.strip_prefix("plan-id ").map(str::to_owned))
            .unwrap_or_default()
    } else {
        file.plan_id.clone()
    };
    let approval = approval_bytes(&case.plan);
    let mut run = Run {
        case,
        file,
        dir_shown: String::new(),
        plan_id,
        approval,
    };
    let folder = if let Some(d) = dir {
        if !d.is_dir() {
            return Err(Refusal(
                format!("mr-sitting: the folder {} does not exist", d.display()),
                mr_cli::exit_codes::IO,
            ));
        }
        let names = FILE_KINDS
            .iter()
            .map(|k| run.file_name(k))
            .chain([run.approval_name()]);
        for name in names {
            let f = d.join(&name);
            if f.symlink_metadata().is_ok() {
                return Err(Refusal(
                    format!(
                        "mr-sitting: {}/{name} already exists: practice writes its files into a folder that has none of them; give another --dir",
                        d.display(),
                    ),
                    mr_cli::exit_codes::REFUSED,
                ));
            }
        }
        run.dir_shown = d.display().to_string();
        d.to_owned()
    } else {
        let mut n = 1;
        loop {
            let shown = if n == 1 {
                format!("practice-{name}")
            } else {
                format!("practice-{name}-{n}")
            };
            let p = std::path::PathBuf::from(&shown);
            if p.symlink_metadata().is_err() {
                if let Err(e) = std::fs::DirBuilder::new().mode(0o700).create(&p) {
                    return Err(st_pr_12(&shown, &e));
                }
                run.dir_shown = shown;
                break p;
            }
            n += 1;
        }
    };
    let plan_path = folder.join(run.file_name("plan"));
    if let Err(e) = crate::wipe::write_atomic(&plan_path, &run.case.plan) {
        return Err(st_pr_12(&plan_path.display().to_string(), &e));
    }
    let approval_path = folder.join(run.approval_name());
    if let Err(e) = crate::wipe::write_atomic(&approval_path, &run.approval) {
        return Err(st_pr_12(&approval_path.display().to_string(), &e));
    }
    Ok((run, folder))
}

/// The approval of a practice case (spec 3.2 side commands): format `-3`, the case's plan, its
/// network, a fixed height, median time and clock, the people's names as the plan writes them
/// with a capital, and the practice policy text. The same bytes every time for a case.
fn approval_bytes(plan: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(plan).into_owned();
    let mut names = serde_json::Map::new();
    for l in text.lines() {
        if let Some(t) = l.strip_prefix("person ") {
            let t = t.trim();
            let mut c = t.chars();
            let cap: String = c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
            names.insert(t.to_owned(), serde_json::Value::String(cap));
        }
    }
    let network = text
        .lines()
        .find_map(|l| l.strip_prefix("network "))
        .unwrap_or_default()
        .trim()
        .to_owned();
    let approval = serde_json::json!({
        "format": "refugium-offline-sitting-3",
        "network": network,
        "height": 100,
        "median_time": 1_700_000_000i64,
        "clock": 1_700_000_100i64,
        "names": names,
        "policy": "practice policy: not a real wallet",
        "kits": [],
        "consents": {},
        "configuration": {},
        "plan": text,
    });
    serde_json::to_vec(&approval).expect("an approval is JSON")
}

/// ST-PR-12.
fn st_pr_12(path: &str, e: &std::io::Error) -> Refusal {
    Refusal(
        format!(
            "mr-sitting: could not make {path} ({e}): practice writes its files into a folder it can write; give another --dir"
        ),
        mr_cli::exit_codes::IO,
    )
}

/// One seed block of a case file (§T12.6).
#[derive(Clone, Debug, Default)]
pub struct Block {
    /// `root <n>`, `key <L>`, `brought <person>` or `hot`.
    pub label: String,
    /// The generator's kind word (`drawn`, `grown-creator`, ...), empty when read from a file.
    #[cfg(test)]
    pub kind: String,
    pub method: Option<u8>,
    pub words: Option<(u8, char)>,
    pub passphrase: Option<bool>,
    pub mismatch: Option<bool>,
    pub new_plate: Option<bool>,
    pub check: Option<Check>,
    pub index: Option<u32>,
}

impl Block {
    /// The block's lines after `seed <label>`, in §T12.6's order.
    #[cfg(test)]
    fn lines(&self) -> Vec<String> {
        let yn = |b: bool| if b { "yes" } else { "no" };
        let mut v = Vec::new();
        if let Some(m) = self.method {
            v.push(format!("method {m}"));
        }
        if let Some((n, l)) = self.words {
            v.push(format!("words {n} {l}"));
        }
        if let Some(b) = self.passphrase {
            v.push(format!("passphrase {}", yn(b)));
        }
        if let Some(b) = self.mismatch {
            v.push(format!("mismatch {}", yn(b)));
        }
        if let Some(b) = self.new_plate {
            v.push(format!("new-plate {}", yn(b)));
        }
        if let Some(c) = self.check {
            v.push(
                match c {
                    Check::Right => "check right",
                    Check::WrongPassphrase => "check wrong-passphrase",
                }
                .to_owned(),
            );
        }
        if let Some(i) = self.index {
            v.push(format!("index {i}"));
        }
        v
    }
}

/// A case file (§T12.6), parsed.
#[derive(Clone, Debug)]
pub struct CaseFile {
    pub name: String,
    pub plan_id: String,
    pub blocks: Vec<Block>,
}

impl CaseFile {
    /// The file's text.
    #[cfg(test)]
    pub fn text(&self) -> String {
        let mut s = format!(
            "refugium-practice 1\ncase {}\nplan-id {}\n",
            self.name, self.plan_id
        );
        for b in &self.blocks {
            s.push_str(&format!("\nseed {}\n", b.label));
            for l in b.lines() {
                s.push_str(&l);
                s.push('\n');
            }
        }
        s
    }

    /// Reads a case file's text (§T12.6).
    pub fn parse(text: &str) -> Result<CaseFile, String> {
        let mut lines = text.lines();
        if lines.next() != Some("refugium-practice 1") {
            return Err("not a practice file".into());
        }
        let mut cf = CaseFile {
            name: String::new(),
            plan_id: String::new(),
            blocks: Vec::new(),
        };
        for l in lines {
            if l.is_empty() {
                continue;
            }
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            let yn = |v: &str| match v {
                "yes" => Ok(true),
                "no" => Ok(false),
                _ => Err(format!("{k} is yes or no")),
            };
            if k == "seed" {
                cf.blocks.push(Block {
                    label: v.to_owned(),
                    ..Block::default()
                });
                continue;
            }
            let Some(b) = cf.blocks.last_mut() else {
                match k {
                    "case" => cf.name = v.to_owned(),
                    "plan-id" => cf.plan_id = v.to_owned(),
                    _ => return Err(format!("unknown line {k}")),
                }
                continue;
            };
            match k {
                "method" => b.method = v.parse().ok(),
                "words" => {
                    let (n, l) = v.split_once(' ').ok_or("words is 12 or 24 and a letter")?;
                    b.words = Some((
                        n.parse().map_err(|_| "words is 12 or 24 and a letter")?,
                        l.chars().next().ok_or("words is 12 or 24 and a letter")?,
                    ));
                }
                "passphrase" => b.passphrase = Some(yn(v)?),
                "mismatch" => b.mismatch = Some(yn(v)?),
                "new-plate" => b.new_plate = Some(yn(v)?),
                "check" => {
                    b.check = Some(match v {
                        "right" => Check::Right,
                        "wrong-passphrase" => Check::WrongPassphrase,
                        _ => return Err("check is right or wrong-passphrase".into()),
                    });
                }
                "index" => b.index = v.parse().ok(),
                _ => return Err(format!("unknown line {k}")),
            }
        }
        Ok(cf)
    }
}

impl Case {
    /// The case file, parsed.
    pub fn file(&self) -> Result<CaseFile, String> {
        CaseFile::parse(&self.practice)
    }
}

/// A seed block's kind K (§T12.7): `root`, `drawn`, `brought24`, `brought12`,
/// `grown-creator`, `grown-emergency`, `grown-other`; `None` for `hot`.
pub fn block_kind(plan: &mr_codec::sitting::plan::Plan, b: &Block) -> Option<String> {
    let root_person = |n: u32| {
        plan.roots
            .iter()
            .find(|r| r.number == n)
            .map(|r| r.person.clone())
            .unwrap_or_default()
    };
    let mut parts = b.label.split(' ');
    let (what, arg) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    Some(match what {
        "root" => "root".to_owned(),
        "brought" => match b.words {
            Some((12, _)) => "brought12".to_owned(),
            _ => "brought24".to_owned(),
        },
        "key" => {
            let key = plan
                .keys
                .iter()
                .find(|k| k.letter.is_some_and(|l| arg.starts_with(l)));
            match key.map(|k| (&k.make, k.role.as_str(), k.person.as_str())) {
                Some((mr_codec::sitting::plan::Make::GrownRoot(n), role, person)) => {
                    let rp = root_person(*n);
                    if role == "creator" && person == rp {
                        "grown-creator".to_owned()
                    } else if role == "creator" && person == format!("{rp}-emergency") {
                        "grown-emergency".to_owned()
                    } else {
                        "grown-other".to_owned()
                    }
                }
                _ => "drawn".to_owned(),
            }
        }
        _ => return None,
    })
}

/// `practice::tags(case)` (§T12.7), computed from the case file and plan.
#[cfg(test)]
pub fn tags(case: &Case) -> BTreeSet<String> {
    let mut t = BTreeSet::new();
    let (Ok(cf), Ok(plan)) = (case.file(), mr_codec::sitting::plan::parse(&case.plan)) else {
        return t;
    };
    let yn = |b: bool| if b { "yes" } else { "no" };
    // Each block's kind K, and its passphrase answer.
    let mut kinds: Vec<(String, Option<bool>)> = Vec::new();
    for b in &cf.blocks {
        let Some(k) = block_kind(&plan, b) else {
            continue;
        };
        if let Some(p) = b.passphrase {
            t.insert(format!("pp:{k}:{}", yn(p)));
        }
        if let Some(m) = b.method {
            t.insert(format!(
                "method:{}:{m}",
                if k == "root" { "root" } else { "drawn" }
            ));
        }
        if b.mismatch == Some(true) {
            t.insert(format!("mismatch:{k}"));
        }
        if b.check == Some(Check::WrongPassphrase) {
            t.insert(format!(
                "check-wrong:{}",
                if k == "root" { "root" } else { "key" }
            ));
        }
        if let Some(n) = b.new_plate {
            t.insert(format!("new-plate:{}", yn(n)));
        }
        kinds.push((k, b.passphrase));
    }
    let pp_of = |kind: &str| kinds.iter().find(|(k, _)| k == kind).and_then(|(_, p)| *p);
    if let Some(r) = pp_of("root") {
        for g in ["grown-creator", "grown-emergency"] {
            if let Some(v) = pp_of(g) {
                t.insert(format!("pair:root+{g}:{}/{}", yn(r), yn(v)));
            }
        }
        if kinds.iter().any(|(k, _)| k == "grown-other") {
            t.insert(format!("pair:root+grown-other:{}", yn(r)));
        }
    }
    match &plan.hot {
        None => {
            t.insert("hot:none".into());
        }
        Some(h) => {
            let (hot_kind, parent_kind): (&str, Option<String>) = match &h.parent {
                mr_codec::sitting::plan::HotParent::Letter { letter, .. } => (
                    "letter",
                    cf.blocks
                        .iter()
                        .zip(&kinds)
                        .find(|(b, _)| b.label == format!("key {letter}"))
                        .map(|(_, k)| k.0.clone()),
                ),
                mr_codec::sitting::plan::HotParent::Brought { person, .. } => (
                    "brought",
                    cf.blocks
                        .iter()
                        .zip(&kinds)
                        .find(|(b, _)| b.label == format!("brought {person}"))
                        .map(|(_, k)| k.0.clone()),
                ),
            };
            t.insert(format!("hot:{hot_kind}"));
            t.insert(format!("hot-plate:{}", yn(h.plate)));
            if let Some(k) = parent_kind {
                if let Some(v) = pp_of(&k) {
                    t.insert(format!("pair:hot-parent:{k}:{}", yn(v)));
                }
            }
        }
    }
    t
}

/// A plan's shape (§T12.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg(test)]
pub enum Shape {
    Full,
    Hotq,
    C,
}

/// One line of `cases.in`'s `case` header and its seed lines (§T12.6).
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Spec {
    pub name: String,
    pub plan_id: String,
    pub shape: Shape,
    /// `Some((letter, words))` for `hot <L> <len>`, `None` for `hot ?` or `hot none`.
    pub hot_letter: Option<(char, u8)>,
    pub hot_query: bool,
    pub hot_plate: bool,
    pub blocks: Vec<Block>,
}

/// §T12.6's exact descriptions (`cases.txt` and ST-PR-03).
pub fn description(name: &str) -> &'static str {
    match name {
        "full-1" => {
            "every kind of seed; passphrases on root 1, seeds B and C and erin's; two passphrases typed differently; a wrong passphrase at root 1's plate check; phone wallet from seed B"
        }
        "full-2" => {
            "every kind of seed; passphrases on seed E and dave's; a passphrase typed differently; a wrong passphrase at seed C's plate check; phone wallet from seed B, no plate"
        }
        "full-3" => {
            "every kind of seed; passphrases on root 1, seeds E and C and erin's; passphrases typed differently twice; phone wallet from seed C"
        }
        "full-4" => {
            "every kind of seed; passphrases on seed B and dave's; passphrases typed differently twice; phone wallet from seed C, no plate"
        }
        "brought-phone-1" => "a brought seed with a passphrase and its phone wallet",
        "brought-phone-2" => "a brought seed with no passphrase and its phone wallet, no plate",
        "one-seed" => "one drawn seed, no phone wallet",
        _ => "",
    }
}

/// Reads `cases.in` (§T12.6's block).
#[cfg(test)]
pub fn specs() -> Vec<Spec> {
    let mut out: Vec<Spec> = Vec::new();
    for l in CASES_IN.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if l.starts_with("case ") {
            // case <name> plan <id> shape <s> hot <B 12|C 24|?|none> hot-plate <yes|no|none>
            let hot_at = w.iter().position(|x| *x == "hot").unwrap_or(0);
            let (hot_letter, hot_query, next) = match w.get(hot_at + 1).copied() {
                Some("?") => (None, true, hot_at + 2),
                Some("none") => (None, false, hot_at + 2),
                Some(letter) => (
                    letter
                        .chars()
                        .next()
                        .zip(w.get(hot_at + 2).and_then(|n| n.parse().ok())),
                    false,
                    hot_at + 3,
                ),
                None => (None, false, hot_at + 1),
            };
            out.push(Spec {
                name: w[1].to_owned(),
                plan_id: w[3].to_owned(),
                shape: match w[5] {
                    "full" => Shape::Full,
                    "hotq" => Shape::Hotq,
                    _ => Shape::C,
                },
                hot_letter,
                hot_query,
                hot_plate: w.get(next + 1) == Some(&"yes"),
                blocks: Vec::new(),
            });
            continue;
        }
        let Some(spec) = out.last_mut() else { continue };
        // `  <label>: <kind-or-fields>, ...`
        let Some((label, rest)) = l.trim().split_once(": ") else {
            continue;
        };
        let mut b = Block {
            label: label.to_owned(),
            ..Block::default()
        };
        for f in rest.split(", ") {
            let (k, v) = f.split_once(' ').unwrap_or((f, ""));
            let yn = v == "yes";
            match k {
                "method" => b.method = v.parse().ok(),
                "words" => {
                    let (n, l) = v.split_once(' ').unwrap_or(("24", "A"));
                    b.words = Some((n.parse().unwrap_or(24), l.chars().next().unwrap_or('A')));
                }
                "passphrase" => b.passphrase = Some(yn),
                "mismatch" => b.mismatch = Some(yn),
                "new-plate" => b.new_plate = Some(yn),
                "check" => {
                    b.check = Some(if v == "right" {
                        Check::Right
                    } else {
                        Check::WrongPassphrase
                    });
                }
                _ => b.kind = f.to_owned(),
            }
        }
        spec.blocks.push(b);
    }
    out
}

#[cfg(test)]
impl Spec {
    /// The case's plan (§T12.6 **Shapes**). No seat has a `record-seed` block (the
    /// approval route refuses one, RF-M3): the key of the shape holds every seat the shape has.
    pub fn plan_text(&self) -> String {
        let hdr = format!(
            "refugium-plan 1\nnetwork signet\nplan-id {}\n",
            self.plan_id
        );
        let key = |letter: &str, person: &str, role: &str, make: &str, seats: &[u32]| {
            let mut s = format!("\nkey {letter}\nperson {person}\nrole {role}\nmake {make}\n");
            for j in seats {
                s.push_str(&format!("seat @{j} m/270028h/1h/{j}h\n"));
            }
            s
        };
        let mut s = hdr;
        match self.shape {
            Shape::Full => {
                s.push_str("\nroot 1\nletters B,D,E\nperson alice\nrole creator\n");
                s.push_str(&key("B", "alice", "creator", "grown root 1", &[0, 3]));
                s.push_str(&key("D", "carol", "heir", "grown root 1", &[2]));
                s.push_str(&key(
                    "E",
                    "alice-emergency",
                    "creator",
                    "grown root 1",
                    &[5],
                ));
                s.push_str(&key("C", "bob", "cosigner", "draws", &[1]));
                s.push_str(&key("?", "dave", "heir", "existing", &[4]));
                s.push_str(&key("?", "erin", "heir", "existing", &[6]));
            }
            Shape::Hotq => {
                s.push_str(&key("?", "dave", "creator", "existing", &[0, 1, 2, 3, 4]));
            }
            Shape::C => {
                s.push_str(&key("C", "bob", "creator", "draws", &[0, 1]));
            }
        }
        let paths = "hot-path m/86h/1h/0h\nhot-path m/84h/1h/0h\nhot-path m/49h/1h/0h\nhot-path m/44h/1h/0h\n";
        let plate = if self.hot_plate { "yes" } else { "no" };
        if let Some((l, len)) = self.hot_letter {
            let holder = if l == 'B' { "alice" } else { "bob" };
            s.push_str(&format!(
                "\nhot {l} {len}\nhot-holder {holder}\nhot-floor none\nhot-taken B,C,D,E\nhot-plate {plate}\n{paths}"
            ));
        } else if self.hot_query {
            s.push_str(&format!(
                "\nhot ?\nhot-holder dave\nhot-parent dave creator\nhot-taken none\nhot-plate {plate}\n{paths}"
            ));
        }
        s
    }

    /// The case file with the generator's `index` for a `hot ?` plan (§T12.6).
    pub fn case_file(&self, index: Option<u32>) -> CaseFile {
        let mut blocks: Vec<Block> = self
            .blocks
            .iter()
            .map(|b| Block {
                kind: String::new(),
                ..b.clone()
            })
            .collect();
        if self.hot_letter.is_some() || self.hot_query {
            blocks.push(Block {
                label: "hot".into(),
                index: if self.hot_query { index } else { None },
                ..Block::default()
            });
        }
        CaseFile {
            name: self.name.clone(),
            plan_id: self.plan_id.clone(),
            blocks,
        }
    }
}

/// The generator in memory (§T12.7): every library file as (path under
/// `crates/mr-sitting/practice/`, bytes), `cases.txt` included. Each
/// `hand-back.txt` is a line-mode session over the case with every pre-fill
/// taken; `finalize-response.json` follows from it (`practice_gen`).
#[cfg(test)]
pub fn build_library() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut cases = String::new();
    for sp in specs() {
        cases.push_str(&format!("{} {}\n", sp.name, description(&sp.name)));
        let plan = sp.plan_text().into_bytes();
        let practice = sp
            .case_file(crate::practice_gen::hot_index(&sp))
            .text()
            .into_bytes();
        let case = Case {
            name: sp.name.clone(),
            plan: plan.clone(),
            practice: String::from_utf8_lossy(&practice).into_owned(),
            finalize_response: Vec::new(),
        };
        let [hb, response] = crate::practice_gen::session_files(&sp, case);
        out.push((format!("{}/plan.txt", sp.name), plan));
        out.push((format!("{}/practice.txt", sp.name), practice));
        out.push((format!("{}/hand-back.txt", sp.name), hb));
        out.push((format!("{}/finalize-response.json", sp.name), response));
    }
    out.push(("cases.txt".into(), cases.into_bytes()));
    out
}

/// The published practice values (§T12.3).
/// The plates password's random source in practice (§T12.3): B(`plates`),
/// repeated; the published practice value in place of the random source.
pub fn rng(buf: &mut [u8]) -> std::io::Result<()> {
    let b = values::bits("plates");
    for (i, x) in buf.iter_mut().enumerate() {
        *x = b[i % 32];
    }
    Ok(())
}

pub mod values {
    use sha2::{Digest, Sha256};
    use zeroize::Zeroizing;

    /// The practice value P.
    pub const P: &[u8] = b"mr-sitting practice 1";

    /// B(X): SHA-256(`mr-sitting practice 1` || 0x00 || X).
    pub fn bits(label: &str) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(P);
        h.update([0u8]);
        h.update(label.as_bytes());
        h.finalize().into()
    }

    /// Bit `k` of B(X), most significant first.
    pub fn bit(b: &[u8; 32], k: usize) -> bool {
        (b[k / 8] >> (7 - k % 8)) & 1 == 1
    }

    /// The coins pre-fill: `n` characters `H`/`T`, bits of B(X) from 0.
    pub fn coins(label: &str, n: usize) -> Zeroizing<String> {
        let b = bits(label);
        let mut out = Zeroizing::new(String::with_capacity(n));
        out.extend((0..n).map(|k| if bit(&b, k) { 'H' } else { 'T' }));
        out
    }

    /// The dice, hand-checkable pre-fill: one roll per bit pair, `n` bits.
    pub fn dice_hand(label: &str, n: usize) -> Zeroizing<String> {
        let b = bits(label);
        let mut out = Zeroizing::new(String::with_capacity(n));
        let mut k = 0;
        while k < n {
            if k + 1 < n {
                let v = usize::from(bit(&b, k)) * 2 + usize::from(bit(&b, k + 1));
                out.push(char::from(b'1' + v as u8));
                k += 2;
            } else {
                out.push(if bit(&b, k) { '6' } else { '5' });
                k += 1;
            }
        }
        out
    }

    /// The dice, hashed pre-fill: `n` digits, digit k = 1 + (byte k mod 6) of
    /// D = SHA-256(P || 0 || X || 0 || `dice 0`) || ... (`dice 1` ...).
    pub fn dice_hashed(label: &str, n: usize) -> Zeroizing<String> {
        let mut d: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(n + 32));
        let mut i = 0;
        while d.len() < n {
            let mut h = Sha256::new();
            h.update(P);
            h.update([0u8]);
            h.update(label.as_bytes());
            h.update([0u8]);
            h.update(format!("dice {i}").as_bytes());
            d.extend_from_slice(&h.finalize());
            i += 1;
        }
        let mut out = Zeroizing::new(String::with_capacity(n));
        out.extend(d.iter().take(n).map(|x| char::from(b'1' + x % 6)));
        out
    }

    /// The BIP-39 English words of the `count` 11-bit groups of B(X) from bit
    /// `from` (pills, §T12.3).
    pub fn pill_words(label: &str, from: usize, count: usize) -> Zeroizing<Vec<String>> {
        let b = bits(label);
        let list = mr_codec::seeds::SeedLanguage::English.words();
        Zeroizing::new(
            (0..count)
                .map(|g| {
                    let ix = (0..11).fold(0usize, |a, j| {
                        a * 2 + usize::from(bit(&b, from + g * 11 + j))
                    });
                    list[ix].to_owned()
                })
                .collect(),
        )
    }

    /// [`pill_words`], joined by one space.
    pub fn pill_line(label: &str, from: usize, count: usize) -> Zeroizing<String> {
        let w = pill_words(label, from, count);
        let mut out = Zeroizing::new(String::with_capacity(count * 9));
        for (i, x) in w.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(x);
        }
        out
    }

    /// Whether the draws `new` ([`crate::draws::symbols`]) share a run with the draws a practice
    /// fills in, for any root, any seed or the plates password: anyone can make those.
    pub fn practised(kind: crate::draws::DrawKind, new: &[u16]) -> bool {
        use crate::draws::{DrawKind, repeats, symbols};
        let labels = (1..=9)
            .map(|n| format!("root {n}"))
            .chain(('A'..='P').map(|l| format!("key {l}")))
            .chain(["plates".to_owned()]);
        labels
            .flat_map(|l| match kind {
                DrawKind::Coins => vec![coins(&l, 256)],
                DrawKind::Dice => vec![dice_hand(&l, 256), dice_hashed(&l, 128)],
                DrawKind::Pills => vec![pill_line(&l, 0, 23), pill_line(&l, 7, 22)],
            })
            .any(|d| repeats(kind, &symbols(kind, &d), new).is_some())
    }

    /// A brought seed's words (§T12.3): the letter's 4 bits then bits of
    /// B(X) (252 for 24 words, 124 for 12), with the BIP-39 checksum; one line.
    pub fn brought_words(label: &str, n: u8, letter: char) -> Zeroizing<String> {
        let b = bits(label);
        let take = if n == 12 { 124 } else { 252 };
        let l = u32::from(letter) - u32::from('A');
        let mut all: Vec<bool> = (0..4).map(|j| (l >> (3 - j)) & 1 == 1).collect();
        all.extend((0..take).map(|k| bit(&b, k)));
        let bytes: Zeroizing<Vec<u8>> = Zeroizing::new(
            all.chunks(8)
                .map(|c| c.iter().fold(0u8, |a, x| a * 2 + u8::from(*x)))
                .collect(),
        );
        mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &bytes, "")
            .expect("a seed")
            .words_text()
    }

    /// `label`'s case-file form of a passphrase: `practice-<X with - for each space>`.
    pub fn passphrase(label: &str) -> Zeroizing<String> {
        Zeroizing::new(format!("practice-{}", label.replace(' ', "-")))
    }
}
