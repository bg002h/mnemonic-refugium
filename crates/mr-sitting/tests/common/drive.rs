//! The screen-driven answerer of the approval route (MR-2 group A, PD-2 amended by
//! `architect-mr1-1209.md` ruling 1): it reads the TUI body (a transcript: earlier prompts stay
//! above the newest) after each settle, finds the newest prompt a rule names, and types the
//! rule's answer once per occurrence, until the run's last screen. A body whose newest prompt no
//! rule names stops the test with the body shown.
#![allow(dead_code)]

use super::Pty;

/// What a run draws and types, by the screen that asks for it.
#[derive(Clone)]
pub struct Drive {
    /// SI-SKIP answered `skip` (no backups).
    pub skip: bool,
    /// The draw method typed at ST-M-01 (`1` dice by hand, `2` hashed, `3` coins, `4` pills).
    pub method: String,
    /// The lines typed at the draw prompt, each then Enter, then an empty line.
    pub draw: Vec<String>,
    /// The lines typed at a root's draw prompt.
    pub root_draw: Vec<String>,
    /// The answer to "has this seed made a phone wallet for another card before?" (`y` or `n`).
    pub hot_made: String,
    /// The answer to "Try 24 words? (y/n)" after the 12-word children are used up.
    pub try24: String,
    /// Words (or ms1) typed for the brought seeds, in the order the sitting asks.
    pub brought: Vec<String>,
    /// The passphrase of the seed with that letter ("" or absent: none).
    pub pass: Vec<(char, String)>,
    /// The screen text that ends the drive (the body holds it), when not the end of the run.
    pub until: Option<String>,
    /// Answers in place of a rule's: (the rule's text, how many times its prompt was answered
    /// before, the keys typed in its place).
    pub over: Vec<(String, usize, Vec<String>)>,
    /// The longest the drive may run, in seconds (default 120; a no-skip plan-full run takes
    /// 97-102 s on an idle machine: see `bounded`).
    pub bound: u64,
    /// Rule names only, recorded at answer time rather than scraped from old screen text.
    pub answered: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>,
    /// The answers to the "Paper or steel?" questions, in the order asked ("" or absent: paper).
    pub forms: Vec<String>,
}

impl Drive {
    /// The letter-C run: coins, no passphrase, every backup made.
    pub fn c() -> Drive {
        Drive {
            skip: false,
            method: "3".into(),
            draw: vec![super::c_coins()],
            root_draw: vec![super::root_coins()],
            hot_made: "n".into(),
            try24: "y".into(),
            brought: Vec::new(),
            pass: Vec::new(),
            until: None,
            over: Vec::new(),
            bound: 120,
            answered: Default::default(),
            forms: Vec::new(),
        }
    }

    /// The same run typing `keys` at the `nth` (from 0) answer of the prompt whose rule text is
    /// `rule`, in place of the rule's own.
    pub fn over(mut self, rule: &str, nth: usize, keys: &[&str]) -> Drive {
        assert!(RULES.iter().any(|(n, _)| *n == rule), "no rule {rule:?}");
        self.over.push((
            rule.to_owned(),
            nth,
            keys.iter().map(|k| (*k).to_owned()).collect(),
        ));
        self
    }

    /// The same run with the drive bound set to `secs` seconds (a no-skip plan-full drive: 300).
    pub fn bounded(mut self, secs: u64) -> Drive {
        self.bound = secs;
        self
    }

    /// The same run with SI-SKIP answered `skip`.
    pub fn skipping(mut self) -> Drive {
        self.skip = true;
        self
    }

    /// The same run stopping when the body holds `text`.
    pub fn until(mut self, text: &str) -> Drive {
        self.until = Some(text.to_owned());
        self
    }

    fn pass_of(&self, l: char) -> &str {
        self.pass
            .iter()
            .find(|(c, _)| *c == l)
            .map_or("", |(_, p)| p.as_str())
    }
}

/// The text of the body with line ends removed, so a wrapped sentence is found whole.
pub fn flat(p: &Pty) -> String {
    p.term().body().join(" ")
}

/// The letter of the last `Seed <L>` or `seed <L>` in `b` (`L` one capital letter on its own).
fn seed_letter(b: &str) -> char {
    let cs: Vec<(usize, char)> = b.char_indices().collect();
    let mut found = '?';
    for (n, &(i, _)) in cs.iter().enumerate() {
        let rest = &b[i..];
        if !(rest.starts_with("Seed ") || rest.starts_with("seed ")) {
            continue;
        }
        let l = cs.get(n + 5).map(|c| c.1);
        let after = cs.get(n + 6).map(|c| c.1);
        if let Some(l) = l {
            if l.is_ascii_uppercase() && after.is_none_or(|a| !a.is_alphanumeric()) {
                found = l;
            }
        }
    }
    found
}

/// Whose passphrase a prompt asks (a key of `Drive::pass`): `'0'` for a root (its heading `Root <n>`
/// is the newest subject on the screen), else the letter of the newest seed.
fn who(b: &str) -> char {
    let root = b.rfind("Root ");
    // The newest `Seed <L>` (a capital letter after it: not "Seed passphrase for ...").
    let seed = ["Seed ", "seed "]
        .iter()
        .filter_map(|n| {
            b.match_indices(*n)
                .filter(|(i, _)| {
                    b[i + 5..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_uppercase())
                })
                .map(|(i, _)| i)
                .last()
        })
        .max();
    match (root, seed) {
        (Some(r), s) if s.is_none_or(|s| r > s) => '0',
        _ => seed_letter(b),
    }
}

/// One prompt the answerer knows: the text that shows it and what it types.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Skip,
    Blanks,
    Method,
    Draw,
    Dice,
    HotQ,
    Try24,
    Brought,
    PassYn,
    PassText,
    Fp,
    Sealed,
    Enter,
    Ok,
    Words,
    Strings,
    Menu,
    PwCheck,
    Form,
    Steel,
}

const RULES: [(&str, Kind); 53] = [
    ("Try 24 words? (y/n)", Kind::Try24),
    ("made a phone wallet for another card before?", Kind::HotQ),
    (
        "phone wallet seed: the 12 or 24 words of a BIP-85 child",
        Kind::Brought,
    ),
    ("(y/n, Enter = n)", Kind::Enter),
    ("type your 237 coin flips", Kind::Draw),
    ("Was word 1 of this seed random?", Kind::Fp),
    ("Roll one die. Type each result", Kind::Dice),
    ("Entropia pills: first, 7 coin flips", Kind::Draw),
    ("then the 22 words that landed face up", Kind::Draw),
    ("last, 3 coin flips (H or T)", Kind::Draw),
    ("or stop the sitting (q)?", Kind::Menu),
    ("n = type the seed and its passphrase again)", Kind::Fp),
    (
        "Does this seed already use a BIP39 passphrase?",
        Kind::PassYn,
    ),
    (
        "If the scanner sends Enter, press Enter once more.",
        Kind::Brought,
    ),
    ("Approval SHA-256", Kind::Enter),
    ("press Enter to make and check every backup", Kind::Skip),
    ("type stop now: no seed has been made yet", Kind::Blanks),
    ("Press Enter for 1, or type 2, 3 or 4", Kind::Method),
    ("coin flips: type your", Kind::Draw),
    ("dice, hand-checkable: roll one die", Kind::Draw),
    ("dice, hashed: type your dice rolls", Kind::Draw),
    ("Seed words or ms1", Kind::Brought),
    ("Use a BIP39 passphrase with this seed?", Kind::PassYn),
    ("Type your seed passphrase now", Kind::PassText),
    ("the same passphrase again:", Kind::PassText),
    ("its passphrase", Kind::PassText),
    ("'s passphrase again:", Kind::PassText),
    ("Is this the right seed?", Kind::Fp),
    ("sealed when the bag", Kind::Sealed),
    ("Also make the (0, 0) md1 card", Kind::Enter),
    ("Paper or steel?", Kind::Enter),
    ("written correctly? y = yes", Kind::Ok),
    ("type it from the paper", Kind::Words),
    ("then press Enter:", Kind::Strings),
    ("Press Enter when the backup is done", Kind::Enter),
    ("press Enter to go on", Kind::Enter),
    ("Press Enter", Kind::Enter),
    ("press Enter", Kind::Enter),
    ("is checked: it matches", Kind::Enter),
    ("its letter is", Kind::Enter),
    (
        "of the plates password, from your paper, on one line:",
        Kind::PwCheck,
    ),
    // The plates password count (ST-PW-01) and source prompts, named for `Drive::over`.
    ("Press Enter for 6, or type 6 to 12:", Kind::Enter),
    (
        "type your 66 coin flips (H or T), on as many lines as you like, then an empty line to end:",
        Kind::Enter,
    ),
    ("Press Enter for 0, or type 1, 2, 3 or 4:", Kind::Enter),
    (
        "Entropia pills: type the 6 words that landed face up, one draw at a time, on as many lines as you like, then an empty line:",
        Kind::Enter,
    ),
    ("Press Enter for paper, or type steel or both:", Kind::Form),
    (
        "type it from the steel itself, not from your paper copy or from memory",
        Kind::Steel,
    ),
    // The steel step's connect prompts (ST-SH-02, ST-SH-15) and SI-SF, each named for `Drive::over`.
    (
        "or type none to cut no steel plate in this sitting",
        Kind::Enter,
    ),
    (
        "or type none to cut no more steel plates in this sitting",
        Kind::Enter,
    ),
    ("(mr-sitting then erases the SeedHammer)", Kind::Enter),
    ("the sitting cannot end before this is done", Kind::Enter),
    ("to go on without erasing it", Kind::Enter),
    (
        "Type a to try again, or f to make them on paper instead:",
        Kind::Enter,
    ),
];

/// Scanner help is shared with brought seeds. Require the backup instruction too.
fn plate_readback(body: &str) -> bool {
    let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
    text.contains("Scan its ms1 or CompactSeedQR")
        && text.contains("words from the paper or steel, not from memory.")
}

/// The steel plate read-back's seed form (E-SIT-87).
fn steel_readback(body: &str) -> bool {
    let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
    text.contains("The steel holds no words: type none here.")
}

#[test]
fn scanner_hint_alone_is_not_a_plate_readback() {
    let hint = "Scan its ms1 or CompactSeedQR";
    assert!(!plate_readback(hint));
    assert!(plate_readback(&format!(
        "{hint}. Or type its 24 words from the paper\n or steel, not from memory."
    )));
}

/// The newest prompt in `b`: its rule index, the end of its text, and how many times its text
/// shows.
fn newest(b: &str) -> Option<(usize, usize, usize)> {
    let mut best: Option<(usize, usize, usize)> = None;
    for (i, (needle, _)) in RULES.iter().enumerate() {
        if let Some(at) = b.rfind(needle) {
            let end = at + needle.len();
            // The newest wins; at the same place the longer (more specific) text wins.
            if best.is_none_or(|(j, e, _)| end > e || (end == e && needle.len() > RULES[j].0.len()))
            {
                best = Some((i, end, b.matches(needle).count()));
            }
        }
    }
    best
}

/// Whether `after`, the text behind a prompt, is `before` with the answer just typed (`keys`)
/// echoed into it: the program is still working on that answer, so it is not a new question.
fn is_echo(before: &str, after: &str, keys: &[String]) -> bool {
    let joined = keys.concat();
    let typed: Vec<&str> = joined.split_whitespace().collect();
    let before: Vec<&str> = before.split_whitespace().collect();
    let after: Vec<&str> = after.split_whitespace().collect();
    let n = typed.len();
    n > 0
        && after.len() == before.len() + n
        && (0..=before.len()).any(|at| {
            after[..at] == before[..at]
                && after[at..at + n] == typed[..]
                && after[at + n..] == before[at..]
        })
}

/// Whether the newest subject on the screen is a root (`Root <n>` after the last `Seed `).
fn root_screen(before: &str) -> bool {
    before
        .rfind("Root ")
        .is_some_and(|r| before.rfind("Seed ").is_none_or(|s| r > s))
}

fn keys(
    kind: Kind,
    before: &str,
    d: &Drive,
    brought: &mut usize,
    b: &str,
    pw: &str,
) -> Vec<String> {
    let one = |s: &str| vec![s.to_owned()];
    match kind {
        Kind::Menu => one("a\r"),
        Kind::Skip => one(if d.skip { "skip\r" } else { "\r" }),
        Kind::Blanks | Kind::Enter => one("\r"),
        Kind::Method => one(&format!("{}\r", d.method)),
        Kind::Draw => {
            let lines = if root_screen(before) {
                &d.root_draw
            } else {
                &d.draw
            };
            let mut v: Vec<String> = lines.iter().map(|l| format!("{l}\r")).collect();
            v.push("\r".into());
            v
        }
        Kind::Try24 => one(&format!("{}\r", d.try24)),
        Kind::HotQ => one(&format!("{}\r", d.hot_made)),
        Kind::Dice => {
            let lines = if root_screen(before) {
                &d.root_draw
            } else {
                &d.draw
            };
            vec![lines.concat(), "\r".into()]
        }
        Kind::Brought => {
            let w = d.brought.get(*brought).cloned().unwrap_or_default();
            *brought += 1;
            vec![format!("{w}\r"), "\r".into()]
        }
        Kind::PassYn => one(if d.pass_of(who(before)).is_empty() {
            "\r"
        } else {
            "y"
        }),
        Kind::PassText => one(&format!("{}\r", d.pass_of(who(before)))),
        Kind::Fp => one("y\r"),
        Kind::Sealed => one("sealed\r"),
        Kind::Ok => one("y\r"),
        Kind::Words => {
            let w = match seed_letter(before) {
                'K' => super::k_words(),
                'B' => super::b_words(),
                'C' => super::c_words(),
                _ => String::new(),
            };
            vec![format!("{w}\r"), "\r".into()]
        }
        Kind::PwCheck => {
            let flat = b.rsplit("type word ").next().unwrap_or("");
            let mut t = flat.split_whitespace();
            let a: usize = t.next().and_then(|x| x.parse().ok()).expect("word a");
            let b2: usize = t.nth(2).and_then(|x| x.parse().ok()).expect("word b");
            let words: Vec<&str> = pw.split(' ').collect();
            one(&format!("{} {}\r", words[a - 1], words[b2 - 1]))
        }
        Kind::Form => one("\r"),
        Kind::Steel => {
            // The form names the plate alone ("Use SEED C: DEVICE."): the letter in its label.
            let letter = before
                .rsplit_once("SEED ")
                .and_then(|(_, r)| r.chars().next())
                .unwrap_or_else(|| seed_letter(before));
            let w = match letter {
                'K' => super::k_words(),
                'B' => super::b_words(),
                'C' => super::c_words(),
                l => panic!("no steel plate for seed {l}"),
            };
            // The steel plate holds the seed's ms1 string alone (E-SIT-87).
            let ms1 = mr_codec::root::entropy_plate_string(&super::entropy_of(&w)).expect("ms1");
            vec![format!("{ms1}\r"), "\r".into()]
        }
        Kind::Strings => {
            let flat: String = b.split_whitespace().collect();
            let a = flat.rfind("now:").map(|i| i + 4);
            let e = flat.rfind(".PressEnter");
            let (Some(a), Some(e)) = (a, e) else {
                panic!("no string to type on the screen:\n{b}");
            };
            one(&format!("{}\r", &flat[a..e]))
        }
    }
}

/// The words of the last numbered word grid in `body` (`<n> <word>` pairs, in
/// order of `n`), the SI-7d show screen's.
pub fn shown_words(body: &[String]) -> String {
    let mut grid: Vec<(usize, String)> = Vec::new();
    for l in body {
        let t: Vec<&str> = l.split_whitespace().collect();
        let pairs = !t.is_empty()
            && t.len() % 2 == 0
            && t.chunks(2).all(|c| {
                c[0].parse::<usize>().is_ok() && c[1].chars().all(|ch| ch.is_ascii_lowercase())
            });
        if pairs {
            for c in t.chunks(2) {
                let n: usize = c[0].parse().expect("n");
                if n == 1 {
                    grid.clear();
                }
                grid.push((n, c[1].to_owned()));
            }
        }
    }
    grid.sort_by_key(|g| g.0);
    grid.into_iter().map(|g| g.1).collect::<Vec<_>>().join(" ")
}

/// Drives the run from where it is. Returns when the body holds `d.until`, or at the end of the
/// run (the last screen answered with Enter).
pub fn drive(p: &mut Pty, d: &Drive) -> Vec<Vec<String>> {
    let mut bodies: Vec<Vec<String>> = Vec::new();
    let mut done: Option<(usize, usize, String)> = None;
    let mut waited = 0;
    let mut sent: Vec<String> = Vec::new();
    let mut brought = 0usize;
    let mut nth = [0usize; RULES.len()];
    let mut shown = String::new();
    let mut pw = String::new();
    let mut esc_sent = false;
    let start = std::time::Instant::now();
    for _ in 0..800 {
        if let Some(m) = super::finalize::failed() {
            panic!("the reference finalizer failed: {m}");
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(d.bound),
            "the drive passed {} s; the body shows:\n{}",
            d.bound,
            p.term_last().body().join(" ")
        );
        p.settle();
        if p.ended() {
            return bodies;
        }
        let screen = p.term_last();
        let b = screen.body().join(" ");
        if d.until.as_ref().is_some_and(|u| b.contains(u.as_str())) {
            return bodies;
        }
        if b.trim().is_empty() {
            continue;
        }
        if b.contains("Keep this screen open until the desktop shows the wallet") {
            bodies.push(p.term_last().body());
            p.send("\r");
            return bodies;
        }
        // Only the public hand-copy viewer opens without a user request.
        let viewer = kit_viewer(&screen);
        if viewer {
            if !esc_sent {
                p.send("\x1b");
                esc_sent = true;
            }
            continue;
        }
        esc_sent = false;
        let Some((i, end, count)) = newest(&b) else {
            // A final report printed after the TUI left: the run is about to end.
            for _ in 0..20 {
                p.settle();
                if p.ended() {
                    return bodies;
                }
            }
            panic!("no rule for the screen:\n{b}");
        };
        // FIX_walk_qr3_backups_1212 §W6: the r2 read-back's seed form (instruction ST-SF-09, "Scan its
        // ms1 or CompactSeedQR") carries the scanner help a brought seed's prompt has; it is the plate read-back
        // ("type it from the paper"), with that rule's `over`, count and shown words.
        let i = if RULES[i].1 == Kind::Brought && plate_readback(&b[..end]) {
            RULES
                .iter()
                .position(|r| r.0 == "type it from the paper")
                .expect("the plate read-back rule")
        } else if RULES[i].1 == Kind::Brought && steel_readback(&b[..end]) {
            RULES
                .iter()
                .position(|r| r.1 == Kind::Steel)
                .expect("the steel plate read-back rule")
        } else {
            i
        };
        // A refused seed leaves the same prompt with one more refusal line above it.
        let count = if RULES[i].1 == Kind::Brought {
            count + b.matches("type the seed again").count() + b.matches("type it again").count()
        } else {
            count
        };
        let same = done.as_ref().is_some_and(|(j, n, was)| {
            (*j, *n) == (i, count)
                && (*was == b
                    || was.get(..end) == Some(&b[..end]) && is_echo(&was[end..], &b[end..], &sent))
        });
        if same {
            waited += 1;
            assert!(waited < 40, "the run is stuck on:\n{b}");
            // Never type the keys again: an unchanged screen is a program still working (a key
            // derivation on a loaded machine), and a second Enter would dismiss the next screen
            // unread. Keys sent to a drawn frame are not lost: the TUI drops pending input only
            // before it draws (raw mode start, the end of a scan).
            continue;
        }
        waited = 0;
        done = Some((i, count, b.clone()));
        if RULES[i].0 == "Press Enter when the backup is done" {
            shown = shown_words(&p.term_last().body());
        }
        if b.contains(
            "write them down now, in this order, and keep the paper until the session ends:",
        ) {
            pw = shown_words(&p.term_last().body());
        }
        let mut k = keys(RULES[i].1, &b[..end], d, &mut brought, &b, &pw);
        if RULES[i].1 == Kind::Words && !shown.is_empty() {
            k = vec![format!("{shown}\r"), "\r".into()];
        }
        if let Some((_, _, o)) = d
            .over
            .iter()
            .find(|(r, n, _)| *r == RULES[i].0 && *n == nth[i])
        {
            k.clone_from(o);
        }
        if RULES[i].1 == Kind::Form {
            k = vec![format!(
                "{}\r",
                d.forms.get(nth[i]).map_or("", String::as_str)
            )];
        }
        d.answered.borrow_mut().push(RULES[i].0);
        nth[i] += 1;
        if std::env::var_os("MR_DRIVE_TRACE").is_some() {
            eprintln!(
                "--- prompt: {:?} keys: {k:?}\n--- tail: {}",
                RULES[i].0,
                b.chars()
                    .rev()
                    .take(500)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            );
        }
        bodies.push(p.term_last().body());
        sent.clone_from(&k);
        for key in k {
            p.send(&key);
        }
    }
    panic!("the drive did not end:\n{}", p.term_last().body().join(" "));
}

/// The answers that take a sitting of the fixture `name` to its end (exit 0): the letter-C
/// fixtures on a test network skip the backups (SI-SKIP `skip`); on main every backup is made.
pub fn approval_drive(name: &str) -> Drive {
    let mut d = Drive::c();
    if name == "plan-kc-main.txt" {
        d.brought = vec![super::k_words()];
    }
    if name.contains("main") {
        d
    } else {
        d.skipping()
    }
}

/// The heading the host checks print first on a terminal (MS net.rs HostPrompts), colour removed.
pub const HOST_HEADING: &str =
    " REFUGIUM  /  HOST CHECKS\n────────────────────────────────────\n\n";

/// The run as `Run` (architect-bw-mr2-stops-1210 Q1): `err` is what a pipe would have carried, rebuilt
/// from the pty: the main screen before the TUI's ENTER and after its last LEAVE (raw bytes, so no
/// wrapping), SGR colour removed, `\r\n` as `\n`, the terminal's echo of each line in `typed` removed
/// (one line equal to it, the first after the previous one removed), and the host-check heading
/// removed when the text starts with it; the TUI part is the body of each screen the drive answered,
/// in order, between them. Any other escape or carriage return left in the main screen panics.
pub fn run_of(p: &Pty, code: i32, bodies: &[Vec<String>], typed: &[String]) -> super::Run {
    let bytes = p.bytes();
    let find = |hay: &[u8], n: &[u8]| hay.windows(n.len()).position(|w| w == n);
    let rfind = |hay: &[u8], n: &[u8]| hay.windows(n.len()).rposition(|w| w == n);
    let (pre, post): (&[u8], &[u8]) = match find(bytes, b"\x1b[?1049h") {
        Some(e) => (
            &bytes[..e],
            rfind(bytes, b"\x1b[?1049l").map_or(&[][..], |l| &bytes[l + 8..]),
        ),
        None => (bytes, &[][..]),
    };
    let clean = |b: &[u8]| -> Vec<String> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == 0x1b && b.get(i + 1) == Some(&b'[') {
                let mut j = i + 2;
                while j < b.len() && (b[j].is_ascii_digit() || b[j] == b';') {
                    j += 1;
                }
                assert_eq!(
                    b.get(j),
                    Some(&b'm'),
                    "an escape other than SGR on the main screen: {:?}",
                    String::from_utf8_lossy(&b[i..b.len().min(i + 16)])
                );
                i = j + 1;
                continue;
            }
            out.push(b[i]);
            i += 1;
        }
        let t = String::from_utf8(out).expect("utf-8").replace("\r\n", "\n");
        assert!(
            !t.contains('\r'),
            "a carriage return left on the main screen: {t:?}"
        );
        t.lines().map(str::to_owned).collect()
    };
    let mut lines = clean(pre);
    let head: Vec<&str> = HOST_HEADING.lines().collect();
    if lines.len() >= head.len() && lines[..head.len()].iter().zip(&head).all(|(a, b)| a == b) {
        lines.drain(..head.len());
    }
    let mut from = 0;
    for t in typed {
        let Some(k) = lines[from..].iter().position(|l| l == t) else {
            panic!("no echo of the typed line {t:?} in {lines:?}");
        };
        lines.remove(from + k);
        from += k;
    }
    let mut err = String::new();
    for l in &lines {
        err.push_str(l);
        err.push('\n');
    }
    for b in bodies {
        for l in b {
            err.push_str(l);
            err.push('\n');
        }
    }
    for l in clean(post) {
        err.push_str(&l);
        err.push('\n');
    }
    super::Run {
        code,
        signal: p.signal(),
        out: String::new(),
        err,
    }
}

// ---- The owner-heir arm (MOH T14): B3 to B13 answered from the screen ----

/// Waits for `needle` in the flat body, then types `keys`.
pub fn step(p: &mut Pty, needle: &str, keys: &str) {
    p.wait_body(needle, |r| r.join(" ").contains(needle));
    if !keys.is_empty() {
        p.send(keys);
    }
}

/// Shows the screen the run stands at, and fails.
pub fn peek(p: &mut Pty) -> ! {
    p.settle();
    panic!("PEEK:\n{}", p.term().used().join("\n"));
}

/// Waits for the whole-screen page or QR screen holding `needle`; its rows.
pub fn screen_with(p: &mut Pty, needle: &str) -> Vec<String> {
    p.wait_screen(needle, |r| r.join(" ").contains(needle));
    p.settle();
    p.term().used()
}

/// The 24 words of a backup page, from its numbered columns.
pub fn page_words(rows: &[String]) -> String {
    let mut found: Vec<(usize, String)> = Vec::new();
    for row in rows {
        let t: Vec<&str> = row.split_whitespace().collect();
        for w in t.windows(2) {
            if let Ok(n) = w[0].parse::<usize>() {
                if (1..=24).contains(&n)
                    && w[1].chars().all(|c| c.is_ascii_lowercase())
                    && !found.iter().any(|(m, _)| *m == n)
                {
                    found.push((n, w[1].to_owned()));
                }
            }
        }
    }
    found.sort();
    assert_eq!(found.len(), 24, "the page's words: {rows:?}");
    found
        .into_iter()
        .map(|(_, w)| w)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the owner-heir arm saw: B10's and B11's whole screens and B13's body.
pub struct OwnerHeirScreens {
    pub b10: String,
    pub b11: String,
    pub b13: String,
}

/// The owner-heir arm of the drive: answers B3, B2, the draws (dice for root 1, coins for seed
/// C), B6, B7 (pages), each page read back from the screen, B10, B11 and B12, and returns when
/// B13's screen (a deliver screen, or SI-8's refusal) shows. The caller answers it.
pub fn owner_heir_drive(p: &mut Pty) -> OwnerHeirScreens {
    step(p, "Is this today's block height and date?", "\r");
    step(p, "or press Enter to make and check every backup", "\r");
    step(p, "Press Enter for dice, hand-checkable", "\r");
    step(p, "Hand-checkable dice: roll one die", "");
    p.send(&super::dice_hand()[..119]);
    step(p, "How do you want to draw seed C's random bits", "3\r");
    step(p, "coin flips", "");
    p.send(&format!("{}\r\r", super::c_coins()));
    step(p, "Press Enter to make the seed backups.", "\r");
    step(p, "Make every seed backup as a page on screen?", "\r");
    let root = page_words(&screen_with(p, "Photograph this page"));
    p.send("\r");
    step(p, "Scan the ms1 QR on root 1's page", "");
    p.send(&format!("{root}\r\r"));
    step(p, "its passphrase, as alice types it", "\r");
    step(p, "Checked: root 1's backup page matches", "\r");
    let b10 = screen_with(p, "Seed B fingerprint:").join("\n");
    p.send("\r");
    step(p, "Is Carol's signing device here?", "\r");
    let page = page_words(&screen_with(p, "SEED C"));
    p.send("\r");
    step(p, "Scan the ms1 QR on seed C's page", "");
    p.send(&format!("{page}\r\r"));
    step(p, "its passphrase, as carol types it", "\r");
    step(p, "Checked: seed C's backup page matches", "\r");
    let b11 = screen_with(p, "Seed C fingerprint:").join("\n");
    p.send("\r");
    // B12: the sheet is offered only where memory can be locked; the host's limit may refuse.
    p.wait_body("B12", |r| {
        let t = r.join(" ");
        t.contains("Also show one recovery sheet")
            || t.contains("Every backup is already read back.")
    });
    p.send("\r");
    p.wait_body("B13", |r| {
        let t = r.join(" ");
        t.contains("Press Enter to deliver the wallet") || t.contains("Nothing is delivered")
    });
    p.settle();
    OwnerHeirScreens {
        b10,
        b11,
        b13: p.term().body().join("\n"),
    }
}

fn kit_viewer(screen: &super::Term) -> bool {
    let title = " REFUGIUM  /  KIT BACKUP";
    let version = format!("{} ({})", env!("CARGO_PKG_VERSION"), mr_cli::GIT_COMMIT);
    // seed_form::header leaves one cell clear on the right.
    let expected = if screen.cols >= title.len() + version.len() + 4 {
        format!(
            "{title}{version:>width$}",
            width = screen.cols - title.len() - 1
        )
    } else {
        title.to_owned()
    };
    screen.lines()[0] == expected
}

#[test]
fn harness_kit_viewer_uses_the_heading() {
    let screen =
        |name: &str| super::Term::render(format!(" REFUGIUM  /  {name}\r\n█▀▀▀▀▀█").as_bytes());
    let version = format!("{} ({})", env!("CARGO_PKG_VERSION"), mr_cli::GIT_COMMIT);
    let first = format!(
        "KIT BACKUP{version:>width$}",
        width = super::Term::COLS - " REFUGIUM  /  KIT BACKUP".len() - 1
    );
    assert!(kit_viewer(&screen(&first)));
    assert!(!kit_viewer(&screen("KIT BACKUP")));
    assert!(!kit_viewer(&screen("KIT BACKUP OTHER")));
    assert!(!kit_viewer(&screen("SEED BACKUP")));
    assert!(!kit_viewer(&screen("SCAN")));
}
