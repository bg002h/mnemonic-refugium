//! `mr-sitting verify` after its start (spec §12): which block a typed plate
//! is (§12.2), the comparison (§12.3) and the verify code (§12.4). Writes
//! nothing (B38).

use crate::net::Ui;
use mr_codec::Network;
use mr_codec::app::root::EMPTY_LINE;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback::{HandBack, Record};
use mr_codec::sitting::plan::{Make, Plan};
use zeroize::Zeroizing;

const ST_V_01: &str = "type the plate as recorded, from the steel or the paper, not from memory: its 12 or 24 words or its ms1 string, then an empty line:";
/// ST-V-12 (E-SIT-96): the hand-back is a practice's.
const ST_V_12: &str = "warning: this hand-back is of a practice: its seeds are published, so anyone can have them. A plate that matches here is no backup of a real wallet";
pub(crate) const ST_V_09: &str = "mr-sitting: stopped: the plate was not checked";

/// The block a plate may be.
#[derive(Clone, PartialEq, Eq)]
enum Block {
    /// `root <n>`.
    Root(u32),
    /// `key <L>`.
    Key(char),
    /// The phone wallet seed.
    Hot,
}

/// The selector of the arguments.
#[derive(Clone, Copy)]
pub enum Selector {
    /// `--root <n>`.
    Root(u32),
    /// `--key <L>`.
    Key(char),
    /// `--hot`.
    Hot,
}

/// Why `verify` ends: the text printed on stderr and the exit code.
pub struct Stop(pub String, pub u8);

fn backup_title(plate: &mr_codec::sitting::payload::Plate, letter: char) -> String {
    let steel = crate::titles::steel_title(plate, letter);
    let paper = crate::titles::page_title(plate, letter);
    format!("{steel} (paper: {paper})")
}

#[test]
fn backup_title_names_both_media() {
    use mr_codec::sitting::payload::Plate;
    assert_eq!(
        backup_title(&Plate::Key('C'), 'C'),
        "SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY)"
    );
    assert_eq!(
        backup_title(&Plate::Root(10), '-'),
        "ROOT: OFFLINE PC (paper: ROOT 10: OFFLINE COMPUTER ONLY)"
    );
}

fn letter_char(l: u8) -> char {
    char::from(b'A' + l)
}

/// ST-V-08: the selector names a block the hand-back lacks.
pub fn check_selector(h: &HandBack, sel: Option<Selector>) -> Result<(), Stop> {
    let lacks = |what: &str| Stop(format!("mr-sitting: this plan has no {what}"), 2);
    match sel {
        Some(Selector::Root(n)) if !h.roots.iter().any(|r| r.number == n) => {
            Err(lacks(&format!("root {n}")))
        }
        Some(Selector::Key(l)) if !h.keys.iter().any(|k| k.letter == l) => {
            Err(lacks(&format!("key {l}")))
        }
        Some(Selector::Hot) if h.hot.is_none() => Err(lacks("phone wallet seed")),
        _ => Ok(()),
    }
}

/// ST-V-10 (§12.1): the hand-back does not cover its plan; exit 1, before
/// the hardening step, the network test and any prompt (it reads no secret).
pub fn check_coverage(p: &Plan, h: &HandBack) -> Result<(), Stop> {
    h.check_plan_coverage(p).map_err(|reason| {
        Stop(
            format!("mr-sitting: incomplete or inconsistent hand-back: {reason}"),
            1,
        )
    })
}

/// A key's plan block, when it is a grown key of root `n` by a creator.
fn grown_of(p: &Plan, l: char) -> Option<(u32, &mr_codec::sitting::plan::Key)> {
    p.keys.iter().find_map(|k| match k.make {
        Make::GrownRoot(n) if k.letter == Some(l) => Some((n, k)),
        _ => None,
    })
}

/// §12.2: a creator's grown key (no plate, §11.1) is no candidate.
fn is_candidate_key(p: &Plan, l: char) -> bool {
    !matches!(grown_of(p, l), Some((_, k)) if k.role == "creator")
}

/// `<block>` in ST-V-02's form.
fn block_name(p: &Plan, h: &HandBack, b: &Block) -> String {
    match b {
        Block::Root(n) => {
            let r = p.roots.iter().find(|r| r.number == *n);
            let (person, role) = r.map_or(("", ""), |r| (r.person.as_str(), r.role.as_str()));
            format!("root {n} ({person}, {role})")
        }
        Block::Key(l) => {
            let k = h.keys.iter().find(|k| k.letter == *l);
            let (person, role) = k.map_or(("", ""), |k| (k.person.as_str(), k.role.as_str()));
            format!("key {l} ({person}, {role})")
        }
        Block::Hot => format!(
            "the phone wallet seed ({})",
            p.hot.as_ref().map_or("", |x| x.holder.as_str())
        ),
    }
}

/// The selector's words, for ST-V-07.
fn selector_words(b: &Block) -> String {
    match b {
        Block::Root(n) => format!("--root {n}"),
        Block::Key(l) => format!("--key {l}"),
        Block::Hot => "--hot".to_owned(),
    }
}

/// §12.2: the candidates for a plate of `entropy`, in order.
fn candidates(p: &Plan, h: &HandBack, entropy: &[u8]) -> Vec<Block> {
    let letter = mr_codec::seeds::letter_of(entropy);
    let mut v = Vec::new();
    if letter == 0 && entropy.len() == 32 {
        let mask = mr_codec::seeds::mask_of(entropy);
        for r in &h.roots {
            let letters: Vec<String> = r.letters.iter().map(char::to_string).collect();
            if mr_codec::app::root::mask_of_letters(&letters) == mask {
                v.push(Block::Root(r.number));
            }
        }
    }
    let l = letter_char(letter);
    if h.keys.iter().any(|k| k.letter == l) && is_candidate_key(p, l) {
        v.push(Block::Key(l));
    }
    let hot_letter = h
        .hot
        .as_ref()
        .and_then(|x| x.word1.bytes().next())
        .map(|c| c - b'A');
    if hot_letter == Some(letter) {
        v.push(Block::Hot);
    }
    v
}

/// Before each secret read (§3.3 step 4, ST-HARD-13): on `main`, once the
/// valve has unlocked memory, the holder's consent. `None` ends `verify` as
/// ST-V-09 does: a refusal is a typed stop (130), the end of input the
/// stop's code.
fn gate(ui: &mut dyn Ui) -> Option<()> {
    // The run is marked stopping (E-OS-1.3): no more reads; `main` prints ST-HARD-11.
    if crate::valve::stopping() {
        return None;
    }
    match crate::hardening::valve_gate(ui) {
        crate::hardening::Consent::Given => Some(()),
        crate::hardening::Consent::Refused => crate::wipe::typed_stop(),
        crate::hardening::Consent::EndOfInput => None,
    }
}

/// The comparison's passphrase questions and result.
struct Ask<'a> {
    ui: &'a mut dyn Ui,
    /// `--passphrase-exact`.
    exact: bool,
    /// The last answer earned the note on removed spaces.
    noted: bool,
}

impl Ask<'_> {
    /// ST-PL-15 / ST-PL-16 text answered, as a reading verb takes it (errata
    /// E196); the stop at the end of input.
    fn pass(&mut self, text: &str) -> Result<Zeroizing<String>, Stop> {
        let stopped = || Stop(ST_V_09.into(), crate::wipe::stop_code());
        gate(self.ui).ok_or_else(stopped)?;
        self.ui.say(text);
        let pass = self.ui.ask_hidden().ok_or_else(stopped)?;
        self.noted = false;
        if self.exact {
            return Ok(pass);
        }
        let (pass, note) =
            mr_cli::passphrase::read_with_note("the prompt", EMPTY_LINE, pass, &mut false)
                .map_err(|f| Stop(format!("mr-sitting: {}", f.message), f.code))?;
        if let Some(note) = note {
            self.ui.say(&note);
            self.noted = true;
        }
        Ok(pass)
    }
}

fn seed_of(entropy: &[u8], pass: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, entropy, pass).expect("a seed")
}

/// The fingerprint and the records of `entropy` with `pass`, at the paths of
/// `records` (a key block's).
fn records_of(
    entropy: &[u8],
    pass: &str,
    records: &[Record],
    network: Network,
) -> (String, Vec<Record>) {
    let seed = seed_of(entropy, pass);
    let fp = seed.master_fingerprint().to_string();
    let rs = records
        .iter()
        .map(|r| {
            let path = format!("m/{}", r.path);
            let xpub = path
                .parse()
                .ok()
                .and_then(|p| seed.xpub_at(&p, network).ok())
                .map_or_else(String::new, |x| x.to_string());
            Record {
                seat: r.seat,
                fingerprint: fp.clone(),
                path: r.path.clone(),
                xpub,
            }
        })
        .collect();
    (fp, rs)
}

/// Walk 2b for a root with `pass`: the child of `letter` and its index.
fn regrow(entropy: &[u8], pass: &str, letter: char, network: Network) -> (Zeroizing<Vec<u8>>, u32) {
    let e: Zeroizing<[u8; 32]> = Zeroizing::new(entropy.try_into().expect("a root's 32 bytes"));
    let master = mr_codec::root::root_master(&e, pass).expect("a root master");
    let link = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(network),
        u8::try_from(u32::from(letter) - u32::from('A')).expect("a letter B to P"),
    )
    .expect("a letter's window holds it (walk 2b)");
    let ent = mr_codec::root::words_entropy(&link.words).expect("a child's words");
    (ent, link.index)
}

/// One read of a typed plate, `verify`'s and `kit-seed`'s (kits spec 4.2): `prompt` is said
/// (`asked` notes it), the TUI shows the form `title` with `instruction`, and lines are read
/// up to an empty one. The entropy or the reader's refusal; `None`: the stop.
pub(crate) fn read_typed(
    ui: &mut dyn Ui,
    prompt: &str,
    title: &str,
    instruction: String,
    notice: String,
    asked: &mut bool,
) -> Option<Result<Zeroizing<Vec<u8>>, crate::brought::Refusal>> {
    gate(ui)?;
    ui.say(prompt);
    *asked = true;
    if ui.is_tui() {
        ui.seed_form(crate::tui::seed_form::SeedForm {
            title: title.into(),
            instruction,
            notice,
        });
    }
    let mut text = Zeroizing::new(String::with_capacity(4096));
    ui.block(true);
    loop {
        gate(ui)?;
        let line = ui.ask_z()?;
        let line = ui.seed_scan_line(line)?;
        if line.trim().is_empty() {
            ui.block(false);
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    Some(crate::brought::parse(&text))
}

/// §12.1: the typed plate (ST-V-01 until it reads); `None` at the end of
/// input. With a `practice` hand-back ST-V-12 stands before the question.
fn read_plate(ui: &mut dyn Ui, practice: bool) -> Option<Zeroizing<Vec<u8>>> {
    let mut notice = String::new();
    if practice {
        notice = ST_V_12.to_owned();
        ui.say(&notice);
    }
    loop {
        let instruction = format!(
            "{ST_V_01} CompactSeedQR, if present: use hex scanner output, or type raw12/raw24 for binary."
        );
        match read_typed(
            ui,
            ST_V_01,
            "Verify a backup plate",
            instruction,
            std::mem::take(&mut notice),
            &mut false,
        )? {
            Ok(e) => return Some(e),
            Err(r) => {
                notice = r.text();
                ui.say(&notice);
            }
        }
    }
}

fn plate_letters_text(h: &HandBack, n: u32) -> String {
    let r = h.roots.iter().find(|r| r.number == n);
    match r {
        Some(r) if !r.letters.is_empty() => {
            let l: Vec<String> = r.letters.iter().map(char::to_string).collect();
            format!("names letters {}", l.join(", "))
        }
        _ => "names no letter".to_owned(),
    }
}

/// Every form of ST-V-04 (E-SIT-89): the plate read, so it is a whole seed.
const KEEP: &str = "keep this plate: it reads as a whole seed, which can be another card's";

/// ST-V-04's text for a mismatch of `b`.
fn mismatch(p: &Plan, h: &HandBack, b: &Block, letter: char) -> String {
    let tail = "A forgotten passphrase cannot be rebuilt: the seat is lost and needs a new card";
    match b {
        Block::Key(l) => {
            let name = block_name(p, h, b);
            let regrow = match grown_of(p, *l) {
                Some((n, _)) => format!(
                    "if it still fails, {KEEP}. The creator regrows seed {l} from root {n}'s plate with mr-sitting child (with seed {l}'s own passphrase, if it has one), and engraves and checks a fresh plate for it"
                ),
                None => format!(
                    "if it still fails, this plate does not restore seed {l}, and no other plate rebuilds it; {KEEP}"
                ),
            };
            format!(
                "this plate has letter {letter}; {name} does not match it: a wrong passphrase, or another set's seed {l}. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) {regrow}. {tail}"
            )
        }
        Block::Root(n) => format!(
            "this plate has letter A and {}; root {n} does not match it: a wrong passphrase (the root's, or a grown seed's own), or another set's root. Next: (1) type the plate again from the steel; (2) check the passphrases; (3) if it still fails, this plate does not restore root {n}'s seeds; {KEEP}",
            plate_letters_text(h, *n)
        ),
        Block::Hot => format!(
            "this plate has letter {letter}; the phone wallet seed does not match it: a wrong passphrase, or another set's seed. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, {KEEP}"
        ),
    }
}

/// Runs `verify` after its start: the plate, the block, the comparison.
/// `Ok(code)`: the result was printed; `Err`: a refusal to print.
pub fn run(
    p: &Plan,
    h: &HandBack,
    sel: Option<Selector>,
    exact: bool,
    ui: &mut dyn Ui,
) -> Result<(u8, String), Stop> {
    let network: Network = p.network.parse().expect("the plan's network is valid");
    let Some(typed) = read_plate(ui, h.practice) else {
        return Err(Stop(ST_V_09.into(), crate::wipe::stop_code()));
    };
    let letter = mr_codec::seeds::letter_of(&typed);
    let lc = letter_char(letter);
    let cands = candidates(p, h, &typed);
    if cands.is_empty() {
        return Err(Stop(
            format!("this plate's letter, {lc}, is on no plate of this plan"),
            1,
        ));
    }
    let as_block = |s: Selector| match s {
        Selector::Root(n) => Block::Root(n),
        Selector::Key(l) => Block::Key(l),
        Selector::Hot => Block::Hot,
    };
    let block = match sel.map(as_block) {
        Some(b) if !cands.contains(&b) => {
            return Err(Stop(
                format!(
                    "you named {}; this plate has letter {lc}",
                    block_name(p, h, &b)
                ),
                1,
            ));
        }
        Some(b) => b,
        None if cands.len() > 1 => {
            let names: Vec<String> = cands.iter().map(|b| block_name(p, h, b)).collect();
            let (last, init) = names.split_last().expect("two candidates");
            let list = format!("{} or {last}", init.join(", "));
            let sels: Vec<String> = cands.iter().map(selector_words).collect();
            return Err(Stop(
                format!(
                    "mr-sitting: this plate could be {list}: run again with one of {}; the one that exits 0 is this plate's",
                    sels.join(", ")
                ),
                // A choice `--root`/`--key`/`--hot` makes, declined: ruling 7,
                // 8 (errata E105, final review M3).
                8,
            ));
        }
        None => cands[0].clone(),
    };
    let mut ask = Ask {
        ui,
        exact,
        noted: false,
    };
    let stopped = || Stop(ST_V_09.into(), crate::wipe::stop_code());
    let (matched, title, id, fp_field) = match &block {
        Block::Key(l) => {
            let key = h.keys.iter().find(|k| k.letter == *l).expect("a candidate");
            let name = grown_of(p, *l).map_or_else(
                || format!("Seed {l} ({}, {})", key.person, key.role),
                |(n, _)| {
                    format!(
                        "Seed {l} ({}, {}), grown from root {n}",
                        key.person, key.role
                    )
                },
            );
            let asks = match grown_of(p, *l) {
                None => true,
                Some((n, k)) => root_asks(p, n, k),
            };
            let pass = if asks {
                ask.pass(&format!(
                    "{name}: its passphrase, as {} types it to sign (empty for none; not shown):",
                    key.person
                ))?
            } else {
                Zeroizing::new(String::new())
            };
            let (fp, rs) = records_of(&typed, &pass, &key.records, network);
            (
                fp == key.fingerprint && rs == key.records,
                backup_title(&mr_codec::sitting::payload::Plate::Key(*l), *l),
                format!("key {l}"),
                key.fingerprint.clone(),
            )
        }
        Block::Root(n) => {
            let root = h
                .roots
                .iter()
                .find(|r| r.number == *n)
                .expect("a candidate");
            let proot = p.roots.iter().find(|r| r.number == *n).expect("plan root");
            let rname = format!("Root {n} ({}, {})", proot.person, proot.role);
            let rpass = ask.pass(&format!(
                "{rname}: its passphrase, as {} types it to sign (empty for none; not shown):",
                proot.person
            ))?;
            let mut ok = true;
            for c in &root.children {
                let (ent, index) = regrow(&typed, &rpass, c.letter, network);
                let plan_key = grown_of(p, c.letter);
                let cpass = match plan_key {
                    Some((_, k)) if root_asks(p, *n, k) => {
                        let name = format!(
                            "Seed {} ({}, {}), grown from root {n}",
                            c.letter, k.person, k.role
                        );
                        ask.pass(&format!(
                            "{name}: its own passphrase, if it was given one (empty for none; not shown):"
                        ))?
                    }
                    _ => Zeroizing::new(String::new()),
                };
                let records = h
                    .keys
                    .iter()
                    .find(|k| k.letter == c.letter)
                    .map(|k| k.records.clone())
                    .unwrap_or_default();
                let (fp, rs) = records_of(&ent, &cpass, &records, network);
                let want = h.keys.iter().find(|k| k.letter == c.letter);
                if index != c.index
                    || fp != c.fingerprint
                    || want.is_none_or(|k| k.fingerprint != fp || k.records != rs)
                {
                    ok = false;
                }
            }
            let fps: Vec<&str> = root
                .children
                .iter()
                .map(|c| c.fingerprint.as_str())
                .collect();
            (
                ok,
                backup_title(&mr_codec::sitting::payload::Plate::Root(*n), '-'),
                format!("root {n}"),
                fps.join(","),
            )
        }
        Block::Hot => {
            let hot = h.hot.as_ref().expect("a candidate");
            let child = seed_of(&typed, "");
            let fp = child.master_fingerprint().to_string();
            let keys: Vec<String> = p
                .hot
                .as_ref()
                .map(|x| x.paths.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|path| {
                    let x = path
                        .parse()
                        .ok()
                        .and_then(|q| child.xpub_at(&q, network).ok())
                        .map_or_else(String::new, |x| x.to_string());
                    format!("[{fp}/{}]{x}", path.strip_prefix("m/").unwrap_or(path))
                })
                .collect();
            let want_fp = hot
                .keys
                .first()
                .and_then(|k| k.strip_prefix('['))
                .and_then(|k| k.split('/').next())
                .unwrap_or_default()
                .to_owned();
            let matched = keys == hot.keys;
            if matched {
                if let Some(reason) = hot_record_differs(p, h, hot, typed.len()) {
                    return Err(Stop(
                        format!(
                            "mr-sitting: the phone wallet seed's plate matches, but the hand-back's phone wallet block does not: {reason}. No verify code: a card made from this hand-back would not regrow this seed from its parent. Next: verify with the hand-back the sitting wrote, unchanged"
                        ),
                        1,
                    ));
                }
            }
            (matched, format!("HOT SEED {lc}"), "hot".to_owned(), want_fp)
        }
    };
    let Ask { ui, noted, .. } = ask;
    if ui.is_tui() {
        // The result clears the screen: a note on the last answer is read
        // first (E-SIT-33).
        if noted {
            ui.hold().ok_or_else(stopped)?;
        }
        ui.result_banner(
            matched,
            if matched {
                "BACKUP VERIFIED"
            } else {
                "BACKUP DID NOT MATCH"
            },
        );
        ui.say(&format!("{title} · {}", block_name(p, h, &block)));
        if !matched {
            ui.say(&mismatch(p, h, &block, lc));
        }
        ui.hold().ok_or_else(stopped)?;
    }
    if !matched {
        return Err(Stop(mismatch(p, h, &block, lc), 1));
    }
    // ST-V-02, ST-V-03: stdout, printed by the caller after the TUI is left.
    let label = if matches!(block, Block::Hot) {
        format!("its title must read \"{title}\"")
    } else {
        format!("check the title on your backup: {title}")
    };
    let out = format!(
        "plate {title} is {}: matches; {label}\nverify code {}\n",
        block_name(p, h, &block),
        mr_codec::sitting::verify_code(&h.plan_sha256, &id, &fp_field)
    );
    Ok((0, out))
}

/// ST-V-11's reason: the hand-back's `hot` length is not the plate's, or
/// its parent is not the plan's (§12.3, E-SIT-68).
fn hot_record_differs(
    p: &Plan,
    h: &HandBack,
    hot: &mr_codec::sitting::handback::Hot,
    plate_len: usize,
) -> Option<String> {
    let plate_words = if plate_len == 32 { 24 } else { 12 };
    if hot.words != plate_words {
        return Some(format!(
            "it records {} words, and this plate has {plate_words}",
            hot.words
        ));
    }
    let ph = p.hot.as_ref()?;
    match &ph.parent {
        mr_codec::sitting::plan::HotParent::Letter { letter, .. } => {
            (hot.letter != *letter).then(|| {
                format!(
                    "it records parent seed {}, and the plan's parent is seed {letter}",
                    hot.letter
                )
            })
        }
        mr_codec::sitting::plan::HotParent::Brought { person, role } => {
            // The I2 key of the parent is the one covering its first planned
            // seat (as check_plan_coverage pairs them), not the one in the
            // same position.
            let ok = p
                .keys
                .iter()
                .filter(|pk| pk.letter.is_none() && pk.person == *person && pk.role == *role)
                .filter_map(|pk| pk.seats.first())
                .filter_map(|s| {
                    h.keys
                        .iter()
                        .find(|k| k.records.iter().any(|r| r.seat == s.seat))
                })
                .any(|k| k.letter == hot.letter);
            (!ok).then(|| format!("it records parent seed {}, and the plan's parent is the brought key of {person} ({role})", hot.letter))
        }
    }
}

/// §10: a grown key asks a passphrase when its role is `creator` and its
/// person is its root's person (or that person's emergency key).
fn root_asks(p: &Plan, n: u32, k: &mr_codec::sitting::plan::Key) -> bool {
    let root_person = p
        .roots
        .iter()
        .find(|r| r.number == n)
        .map_or("", |r| r.person.as_str());
    k.role == "creator"
        && (k.person == root_person || k.person == format!("{root_person}-emergency"))
}

/// The valve's consent (§3.3 step 4, ST-HARD-13) before `verify`'s plate:
/// on `main`, after the valve fires, a refusal is ST-V-09 with the typed
/// stop's code, and the plate is not read. The valve flag is process-wide:
/// run under nextest.
#[cfg(test)]
mod valve_gate_tests {
    use super::*;
    use crate::hardening::{PHRASE, ST_HARD_13};

    struct Script(Vec<String>, std::collections::VecDeque<String>);

    impl Ui for Script {
        fn say(&mut self, text: &str) {
            self.0.push(text.to_owned());
        }
        fn ask(&mut self) -> Option<String> {
            self.1.pop_front()
        }
    }

    fn fixtures() -> (Plan, HandBack) {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c-main.txt"),
        )
        .expect("plan-c-main.txt");
        let p = mr_codec::sitting::plan::parse(&bytes).expect("parse");
        let h = HandBack {
            network: p.network.clone(),
            plan_id: p.plan_id.clone(),
            plan_sha256: "0".repeat(64),
            made_by_version: "0.1.0".to_owned(),
            made_by_commit: "00000000".to_owned(),
            networked: false,
            roots: Vec::new(),
            keys: Vec::new(),
            hot: None,
            practice: false,
        };
        (p, h)
    }

    #[test]
    fn ms_hard_valve_gate_verify_refused() {
        crate::hardening::note_network("main");
        crate::valve::fire_for_test(12);
        let (p, h) = fixtures();
        let mut ui = Script(Vec::new(), ["no".to_owned(), "plate".to_owned()].into());
        let Err(Stop(text, code)) = run(&p, &h, None, false, &mut ui) else {
            panic!("a refusal ends verify")
        };
        assert_eq!((text.as_str(), code), (ST_V_09, 130));
        assert_eq!(ui.0, [ST_HARD_13], "the plate prompt was not shown");
        assert_eq!(ui.1, ["plate"], "the plate was not read");
    }

    /// With the phrase, the plate prompt follows.
    #[test]
    fn ms_hard_valve_gate_verify_given() {
        crate::hardening::note_network("main");
        crate::valve::fire_for_test(12);
        let (p, h) = fixtures();
        let mut ui = Script(Vec::new(), [PHRASE.to_owned()].into());
        let r = run(&p, &h, None, false, &mut ui);
        assert!(r.is_err(), "the end of input at the plate stops verify");
        assert_eq!(ui.0, [ST_HARD_13, ST_V_01]);
    }

    /// A `Ui` whose valve fires after its `fire_after`th answer is handed
    /// out: the allocation that trips the valve happens mid-run, so the
    /// consent is asked at the next secret read, not at the first.
    struct Fire {
        said: Vec<String>,
        answers: std::collections::VecDeque<String>,
        fire_after: usize,
        handed: usize,
    }

    impl Ui for Fire {
        fn say(&mut self, text: &str) {
            self.said.push(text.to_owned());
        }
        fn ask(&mut self) -> Option<String> {
            let a = self.answers.pop_front();
            self.handed += 1;
            if self.handed == self.fire_after {
                crate::valve::fire_for_test(12);
            }
            a
        }
    }

    const ST_PL_15_PREFIX: &str = "Seed C (bob, cosigner): its passphrase";

    /// plan-c-main's hand-back with its key block C, and the two lines of a
    /// plate whose letter is C.
    pub(super) fn key_c_fixtures() -> (Plan, HandBack, [String; 2]) {
        let (p, mut h) = fixtures();
        h.keys.push(mr_codec::sitting::handback::Key {
            letter: 'C',
            person: "bob".to_owned(),
            role: "cosigner".to_owned(),
            fingerprint: "00000000".to_owned(),
            records: Vec::new(),
            verified: true,
        });
        let seed = Seed::from_entropy(SeedLanguage::English, &[0x20; 16], "").expect("a seed");
        let words = seed.words_text();
        let w: Vec<&str> = words.split(' ').collect();
        assert_eq!(w.len(), 12);
        (p, h, [w[..6].join(" "), w[6..].join(" ")])
    }

    fn fire(answers: &[&str], fire_after: usize) -> Fire {
        Fire {
            said: Vec::new(),
            answers: answers.iter().map(|a| (*a).to_owned()).collect(),
            fire_after,
            handed: 0,
        }
    }

    /// The valve fires after the plate is read (the plate gate has already
    /// run, so the consent is still unasked): the passphrase question is
    /// gated by `Ask::pass`, which is the only gate left to ask it.
    #[test]
    fn ms_hard_valve_gate_verify_passphrase() {
        crate::hardening::note_network("main");
        let (p, h, [l1, l2]) = key_c_fixtures();
        let mut ui = fire(&[&l1, &l2, "", "no", "the passphrase"], 3);
        let Err(Stop(text, code)) = run(&p, &h, None, false, &mut ui) else {
            panic!("a refusal ends verify")
        };
        assert_eq!((text.as_str(), code), (ST_V_09, 130), "{:?}", ui.said);
        assert_eq!(
            ui.said,
            [ST_V_01, ST_HARD_13],
            "the passphrase question was not shown"
        );
        assert!(!ui.said.iter().any(|t| t.starts_with(ST_PL_15_PREFIX)));
        assert_eq!(
            ui.answers,
            ["the passphrase"],
            "the passphrase was not read"
        );
    }

    /// The valve fires between the plate's lines: the next line is gated by
    /// `read_plate`'s own gate, before `ask_z`.
    #[test]
    fn ms_hard_valve_gate_verify_plate_line() {
        crate::hardening::note_network("main");
        let (p, h, [l1, l2]) = key_c_fixtures();
        let mut ui = fire(&[&l1, "no", &l2, ""], 1);
        let Err(Stop(text, code)) = run(&p, &h, None, false, &mut ui) else {
            panic!("a refusal ends verify")
        };
        assert_eq!((text.as_str(), code), (ST_V_09, 130), "{:?}", ui.said);
        assert_eq!(ui.said, [ST_V_01, ST_HARD_13]);
        assert_eq!(
            ui.answers,
            [l2.as_str(), ""],
            "the second line was not read"
        );
    }
}

/// Errata E196: on the TUI the result clears the screen, so a note on the last
/// answer is held first. Line mode has no wait.
#[cfg(test)]
mod passphrase_edge_tests {
    use super::valve_gate_tests::key_c_fixtures;
    use super::*;

    struct Screen {
        events: Vec<String>,
        answers: std::collections::VecDeque<String>,
        tui: bool,
    }

    impl Ui for Screen {
        fn say(&mut self, text: &str) {
            self.events.push(text.to_owned());
        }
        fn ask(&mut self) -> Option<String> {
            self.answers.pop_front()
        }
        fn is_tui(&self) -> bool {
            self.tui
        }
        fn hold(&mut self) -> Option<()> {
            self.events.push("HOLD".into());
            Some(())
        }
        fn result_banner(&mut self, _positive: bool, heading: &str) {
            self.events.push(format!("BANNER {heading}"));
        }
    }

    #[test]
    fn ms_verify_passphrase_edge_held() {
        crate::hardening::note_network("main");
        let (p, h, [l1, l2]) = key_c_fixtures();
        let go = |tui: bool, pass: &str| {
            let mut ui = Screen {
                events: Vec::new(),
                answers: [l1.as_str(), l2.as_str(), "", pass]
                    .iter()
                    .map(|a| (*a).to_owned())
                    .collect(),
                tui,
            };
            let r = run(&p, &h, None, false, &mut ui);
            (r, ui.events)
        };
        let noted = |e: &str| e.contains(": the passphrase from the prompt began or ended");
        let (r, ev) = go(true, " x ");
        assert!(matches!(r, Err(Stop(_, 1))), "{ev:#?}");
        assert!(noted(&ev[2]), "{ev:#?}");
        assert_eq!(ev[3], "HOLD", "{ev:#?}");
        assert!(ev[4].starts_with("BANNER "), "{ev:#?}");
        // No note: the result follows the answer.
        let (r, ev) = go(true, "x");
        assert!(matches!(r, Err(Stop(_, 1))), "{ev:#?}");
        assert!(ev[2].starts_with("BANNER "), "{ev:#?}");
        let (r, ev) = go(false, " x ");
        assert!(matches!(r, Err(Stop(_, 1))), "{ev:#?}");
        assert!(noted(&ev[2]), "{ev:#?}");
        assert!(!ev.iter().any(|e| e == "HOLD"), "{ev:#?}");
        // Refused: no result, on either.
        for tui in [true, false] {
            let (r, ev) = go(tui, "  ");
            assert!(matches!(r, Err(Stop(_, 8))), "{ev:#?}");
            assert!(!ev.iter().any(|e| e.starts_with("BANNER ")), "{ev:#?}");
        }
    }
}

#[test]
fn refused_plate_explains_the_retry_on_the_next_form() {
    #[derive(Default)]
    struct Forms {
        notices: Vec<String>,
        answers: std::collections::VecDeque<String>,
    }
    impl Ui for Forms {
        fn say(&mut self, _: &str) {}
        fn is_tui(&self) -> bool {
            true
        }
        fn ask(&mut self) -> Option<String> {
            self.answers.pop_front()
        }
        fn seed_form(&mut self, form: crate::tui::seed_form::SeedForm) {
            self.notices.push(form.notice);
        }
    }
    for (practice, first) in [(false, ""), (true, ST_V_12)] {
        let mut ui = Forms {
            answers: ["abandon".into(), String::new()].into(),
            ..Default::default()
        };
        assert!(read_plate(&mut ui, practice).is_none());
        assert_eq!(
            ui.notices,
            [
                first,
                "a seed has 12 or 24 words; this has 1: type the seed again"
            ]
        );
    }
}
