//! Practice's pre-fills and footers (§T12.2, §T12.3, §T12.5) and the Ui wrapper
//! that turns them into input lines (TUI) or prompt hints (line mode).

use crate::net::Ui;
use crate::practice::{Block, Run, values};
use std::collections::VecDeque;
use zeroize::Zeroizing;

/// What the next prompt group takes: one element per answer asked, a multi-line
/// element holding its lines joined by `\n`, and the screen's footer text.
#[derive(Clone, Debug, Default)]
pub struct Fill {
    /// Secret values (practice's words, flips, passphrases) are scrubbed on drop.
    pub lines: Vec<Zeroizing<String>>,
    pub footer: String,
}

/// A screen or prompt the session reached (§T12.3's table, §T12.5's kinds).
pub enum Hint<'a> {
    /// The `Start` screen (ST-PF-01).
    Start,
    /// Any other screen (ST-PF-21).
    Other,
    /// ST-M-01 for the seed `label`.
    Method(&'a str),
    /// A draw's prompt: `n` bits, and for pills the part 1 to 3 (a root has part 0).
    Draw { label: &'a str, n: usize, part: u8 },
    /// A passphrase pair; `second`: after a scripted mismatch.
    Pass {
        label: &'a str,
        person: &'a str,
        second: bool,
    },
    /// The `Plates password` row (§T9.2): ST-PF-22 count.
    PwCount,
    /// ST-PF-23: the source.
    PwSource,
    /// ST-PF-24: a hand source's draws, `n` bits for the method digit `d`.
    PwDraws { digit: u8, n: usize, words: usize },
    /// ST-PF-25: its words.
    PwWords,
    /// ST-PF-26: its check, positions `a` and `b` (1-based), the words typed.
    PwCheck {
        a: usize,
        b: usize,
        typed: Zeroizing<String>,
    },
    /// ST-PF-27: set.
    PwSet,
    /// ST-BR-01: a brought seed's words (ST-PF-06).
    BrWords { label: &'a str },
    /// ST-BR-08 (ST-PF-07).
    BrYn { label: &'a str },
    /// SI-FP: the fingerprint question of a brought seed (or a brought phone wallet seed).
    Fp { label: &'a str },
    /// ST-GR-01's screen (ST-PF-08): seed `letter` is made from root `root`.
    Grown {
        label: &'a str,
        letter: char,
        root: u32,
    },
    /// The phone wallet screen of `hot <L>` (ST-PF-09); `parent`'s block label.
    HotFound { parent: &'a str },
    /// `hot ?`: ST-HOT-09 (`words` none) or ST-HOT-06 (ST-PF-10).
    HotQ {
        parent: &'a str,
        letter: char,
        index: u32,
        words: Option<Zeroizing<String>>,
    },
    /// Any words screen (ST-PF-11).
    Words { label: &'a str },
    /// Every screen of the `Steel plates` row (ST-PF-28); nothing is filled in.
    Steel,
    /// ST-PL-02 (ST-PF-12).
    PlOk { label: &'a str },
    /// ST-PL-03, ST-PL-14 (ST-PF-13): the plate's seed's words.
    PlWords { label: &'a str, words: &'a str },
    /// ST-PL-15, ST-PL-16 (ST-PF-14, ST-PF-15); `first`: the first time asked.
    PlPass { label: &'a str, first: bool },
    /// ST-PL-09 after the scripted ST-PL-08 (ST-PF-16).
    PlAgain { label: &'a str },
    /// SI-7d: a public card's strings, typed back from the copy (a practice fills them in).
    PubCopy { value: &'a str },
    /// SI-BAG: the bag is sealed.
    Sealed,
    /// SI-7c: the form of a backup, paper or steel; a practice makes each seed's backup on both
    /// (`both`) and the public cards on paper.
    Form { steel: bool },
    /// `Hand-back` (ST-PF-18).
    HandBack,
    /// The finalize step (SI-5; ST-PF-19, or ST-PF-21 when changed).
    Wallet { changed: bool },
    /// `End` (ST-PF-20).
    End { changed: bool },
}

/// `s` in lines of 50 bytes, built into one buffer sized up front (no
/// piece or reallocation is left behind unwiped).
fn chunk(s: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(s.len() + s.len() / 50 + 2));
    for (i, c) in s.as_bytes().chunks(50).enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&String::from_utf8_lossy(c));
    }
    out
}

fn block<'a>(run: &'a Run, label: &str) -> Option<&'a Block> {
    run.file.blocks.iter().find(|b| b.label == label)
}

/// The seed's kind phrase (§T12.5).
fn kind_phrase(run: &Run, label: &str) -> String {
    let Some(b) = block(run, label) else {
        return label.to_owned();
    };
    let Ok(plan) = mr_codec::sitting::plan::parse(&run.case.plan) else {
        return label.to_owned();
    };
    match crate::practice::block_kind(&plan, b).as_deref() {
        Some("root") => label.to_owned(),
        Some("drawn") => "drawn seed".into(),
        Some("brought24") => "brought seed, 24 words".into(),
        Some("brought12") => "brought seed, 12 words".into(),
        Some("grown-creator") => "the creator's grown seed".into(),
        Some("grown-emergency") => "the root holder's grown emergency seed".into(),
        Some("grown-other") => "a grown seed".into(),
        _ => "phone wallet seed".into(),
    }
}

/// The phone wallet screens' tags: the kind phrase and the parent's passphrase.
fn hot_tags(run: &Run, parent: &str) -> String {
    let yes = block(run, parent).and_then(|b| b.passphrase) == Some(true);
    format!("phone wallet seed, parent passphrase {}", yn(yes))
}

fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Describes a draw for ST-PF-03/24: (`<what>`, `<does>`).
fn what_does(digit: u8, n: usize) -> (String, &'static str) {
    match digit {
        3 => (format!("{n} coin flips"), "flips a coin"),
        1 | 2 => {
            let k = if digit == 1 { n.div_ceil(2) } else { n };
            (format!("{k} dice rolls"), "rolls one die")
        }
        _ => ("pill words and coin flips".into(), "draws the pills"),
    }
}

/// The practice values' draws of seed `label` by method `digit` (§T12.3), `n` bits.
fn draw_lines(label: &str, digit: u8, n: usize, part: u8) -> Vec<Zeroizing<String>> {
    match digit {
        3 => vec![chunk(&values::coins(label, n))],
        1 => vec![chunk(&values::dice_hand(label, n))],
        2 => vec![chunk(&values::dice_hashed(label, 99))],
        _ => {
            let b = values::bits(label);
            let flips = |from: usize, c: usize| -> Zeroizing<String> {
                let mut out = Zeroizing::new(String::with_capacity(c));
                out.extend((from..from + c).map(|k| if values::bit(&b, k) { 'H' } else { 'T' }));
                out
            };
            match (n, part) {
                (237, _) => vec![values::pill_line(label, 0, 22)],
                (_, 1) => vec![flips(0, 7)],
                (_, 2) => vec![values::pill_line(label, 7, 22)],
                _ => vec![flips(249, 3)],
            }
        }
    }
}

/// The fill for `hint` in `run` (§T12.2 to §T12.5).
pub fn fill(run: &Run, hint: &Hint<'_>) -> Fill {
    let case = &run.case.name;
    let plates_tag = "plates password";
    fn mk<L: Into<Zeroizing<String>>>(lines: Vec<L>, footer: String) -> Fill {
        Fill {
            lines: lines.into_iter().map(Into::into).collect(),
            footer,
        }
    }
    match hint {
        Hint::Start => mk::<String>(
            vec![],
            format!(
                "Practice: every answer is filled in from the practice file and the published practice value; press Enter to take each one, or change it (the banner then says so). Case {case}: {}",
                crate::practice::description(case)
            ),
        ),
        Hint::Other => mk::<String>(vec![], format!("Nothing is filled in on this screen. Case: {case}")),
        Hint::Method(label) => {
            let d = block(run, label).and_then(|b| b.method).unwrap_or(3);
            mk(
                vec![d.to_string()],
                format!(
                    "Filled in: {d}, from the practice file. A real holder chooses how to draw this seed's random bits. Case: {}, method {d}",
                    kind_phrase(run, label)
                ),
            )
        }
        Hint::Draw { label, n, part } => {
            let d = block(run, label).and_then(|b| b.method).unwrap_or(3);
            let (what, does) = what_does(d, *n);
            mk(
                draw_lines(label, d, *n, *part),
                format!(
                    "Filled in: the {what}, made from the published practice value. A real holder {does} and types each result as it comes. Case: {}",
                    kind_phrase(run, label)
                ),
            )
        }
        Hint::Pass { label, person, second } => {
            let b = block(run, label);
            let yes = b.and_then(|b| b.passphrase) == Some(true);
            let mismatch = b.and_then(|b| b.mismatch) == Some(true);
            let v = if yes { values::passphrase(label) } else { Zeroizing::new(String::new()) };
            let kind = kind_phrase(run, label);
            if mismatch && !second {
                let typo = Zeroizing::new(format!("{}-typo", v.as_str()));
                let typo_shown = typo.as_str();
                mk(
                    vec![v.clone(), typo.clone()],
                    format!(
                        "Filled in: {typo_shown} the second time, on purpose: the two differ, so mr-sitting refuses them and asks for both again. A real holder who mistypes types both again. Case: {kind}, passphrase yes"
                    ),
                )
            } else {
                let pp = if yes {
                    format!("the passphrase {}", v.as_str())
                } else {
                    "no passphrase (empty)".to_owned()
                };
                let tag = if *second && mismatch {
                    "passphrase typed differently: refused".to_owned()
                } else {
                    format!("passphrase {}", yn(yes))
                };
                mk(
                    vec![v.clone(), v],
                    format!(
                        "Filled in: {pp}, from the practice file. A real holder ({person}) types their own, twice, seen by no one. Case: {kind}, {tag}"
                    ),
                )
            }
        }
        Hint::PwCount => mk(
            vec![String::new()],
            format!("Filled in: an empty answer, which is 6 words, the published practice count. A real holder chooses how many words the plates password has, 6 to 12. Case: {plates_tag}"),
        ),
        Hint::PwSource => mk(
            vec![String::new()],
            format!("Filled in: an empty answer, this computer's random source; in practice the words come from the published practice value instead. A real holder chooses how to draw the plates password's words. Case: {plates_tag}"),
        ),
        Hint::PwDraws { digit, n, words } => {
            let (what, does) = match digit {
                4 => (format!("{words} pill words"), "draws the pills"),
                _ => what_does(*digit, *n),
            };
            let lines = match digit {
                4 => vec![values::pill_line("plates", 0, *words)],
                _ => draw_lines_plain("plates", *digit, *n),
            };
            mk(
                lines,
                format!("Filled in: the {what} for the plates password, made from the published practice value. A real holder {does} and types each result as it comes. Case: {plates_tag}"),
            )
        }
        Hint::PwWords => mk::<String>(
            vec![],
            format!("Shown: the practice plates password (the published one, unless this run's draws were changed). A real holder writes these words on paper, seen by no one, and keeps the paper until the session ends. Case: {plates_tag}"),
        ),
        Hint::PwCheck { a, b, typed } => mk(
            vec![typed.clone()],
            format!("Filled in: words {a} and {b} of the practice plates password, as if typed from the paper. A real holder types them from their paper, not from the screen or from memory. Case: {plates_tag}"),
        ),
        Hint::PwSet => mk::<String>(
            vec![],
            format!("Nothing to fill in: the practice plates password is set for this session and cannot be changed. A real holder checks their paper against these words and goes on. Case: {plates_tag}"),
        ),
        Hint::BrWords { label } => {
            let (n, l) = block(run, label)
                .and_then(|b| b.words)
                .unwrap_or((24, 'A'));
            let person = label.strip_prefix("brought ").unwrap_or(label);
            mk(
                vec![values::brought_words(label, n, l)],
                format!(
                    "Filled in: {person}'s practice seed ({n} words, letter {l}), made from the published practice value. A real holder types the seed they already have, from its backup. Case: {}",
                    kind_phrase(run, label)
                ),
            )
        }
        Hint::BrYn { label } => mk(
            vec!["y".to_owned()],
            format!(
                "Filled in: y, from the practice file. A real holder answers from how this seed was made. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::Fp { label } => mk(
            vec!["y".to_owned()],
            format!(
                "Filled in: y, from the practice file. A real holder compares the fingerprint with the one their existing wallet or signer shows. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::Grown { label, letter, root } => mk::<String>(
            vec![],
            format!(
                "Nothing to fill in: seed {letter} is made from root {root}. A real holder reads this screen and goes on. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::HotFound { parent } => mk::<String>(
            vec![],
            format!(
                "Nothing to fill in: mr-sitting finds the phone wallet seed itself. A real holder reads where it came from and goes on. Case: {}",
                hot_tags(run, parent)
            ),
        ),
        Hint::HotQ { parent, letter, index, words } => {
            let (answer, lines): (String, Vec<Zeroizing<String>>) = match words {
                None => ("n".to_owned(), vec![Zeroizing::new("n".to_owned())]),
                Some(w) => (
                    "the phone wallet seed's 24 words".to_owned(),
                    vec![w.clone()],
                ),
            };
            mk(
                lines,
                format!(
                    "Filled in: {answer}, from the practice file and seed {letter}'s BIP-85 child {index}. A real holder answers for their own seed and types the phone wallet's words from its backup. Case: {}",
                    hot_tags(run, parent)
                ),
            )
        }
        Hint::Words { label } => mk::<String>(
            vec![],
            format!(
                "Shown: practice words, which are published: engrave or keep none of them; this practice's steel plates step cuts them only in the SeedHammer emulator. A real holder writes or engraves them now, seen by no one. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::Steel => mk::<String>(
            vec![],
            "Practice: the steel plates step writes a file for the SeedHammer emulator and never a SeedHammer; nothing is filled in. A real holder writes the SeedHammer in BOOTSEL, cuts each plate on steel and types it here from the steel. Case: steel plates".to_owned(),
        ),
        Hint::PlOk { label } => mk(
            vec!["y".to_owned()],
            format!(
                "Filled in: y. Compare the plate with the words shown earlier. Type n to show them again. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::PlWords { label, words } => mk(
            vec![(*words).to_owned()],
            format!(
                "Filled in: this plate's words, as if typed from it. A real holder types them from the steel or the paper, not from memory or the screen. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::PlPass { label, first } => {
            let b = block(run, label);
            let yes = b.and_then(|b| b.passphrase) == Some(true);
            let wrong = *first && b.and_then(|b| b.check) == Some(crate::practice::Check::WrongPassphrase);
            let v = if yes { values::passphrase(label) } else { Zeroizing::new(String::new()) };
            let kind = kind_phrase(run, label);
            if wrong {
                let w = Zeroizing::new(format!("{}-wrong", values::passphrase(label).as_str()));
                let w_shown = w.as_str();
                mk(
                    vec![w.clone()],
                    format!(
                        "Filled in: {w_shown}, a wrong passphrase on purpose: the keys then differ, and mr-sitting says so. A real holder types it again (a). Case: {kind}, plate check, wrong passphrase: refused"
                    ),
                )
            } else {
                let pp = if yes {
                    format!("the passphrase {}", v.as_str())
                } else {
                    "no passphrase (empty)".to_owned()
                };
                mk(
                    vec![v],
                    format!(
                        "Filled in: {pp}, from the practice file. A real holder types it again, as they would to sign. Case: {kind}, plate check, passphrase right"
                    ),
                )
            }
        }
        Hint::PlAgain { label } => mk(
            vec!["a".to_owned()],
            format!(
                "Filled in: a, to type the plate and its passphrase again. Case: {}",
                kind_phrase(run, label)
            ),
        ),
        Hint::PubCopy { value } => mk(
            vec![(*value).to_owned()],
            "Filled in: this copy's strings, as if typed or scanned from it. A real holder types or scans them from the paper or the steel, not from the screen. Case: public cards".to_owned(),
        ),
        Hint::Form { steel: true } => mk(
            vec!["both".to_owned()],
            "Filled in: both, so that this practice shows the plate on paper and then runs the steel plates step in the SeedHammer emulator. A real holder chooses paper, steel or both for each backup. Case: seed backups".to_owned(),
        ),
        Hint::Form { steel: false } => mk(
            vec![String::new()],
            "Filled in: an empty answer, which is paper. A real holder chooses paper, steel or both for the public cards. Case: public cards".to_owned(),
        ),
        Hint::Sealed => mk(
            vec!["sealed".to_owned()],
            "Filled in: sealed. A real holder types it only when the tamper-evident bag is sealed. Case: public cards".to_owned(),
        ),
        Hint::HandBack => mk::<String>(
            vec![],
            format!("Written: the practice hand-back, public keys only. A real holder takes this file to mr-gui. Case: {case}"),
        ),
        Hint::Wallet { changed: true } => mk::<String>(vec![], other_text(case)),
        Hint::Wallet { .. } => mk::<String>(
            vec![],
            "Filled in: the stored finalized wallet, as mr-finalize-sitting would make it from this hand-back. A real holder's sitting runs the finalizer beside mr-sitting here. Case: wallet check".to_owned(),
        ),
        Hint::End { changed } => mk::<String>(
            vec![],
            format!(
                "A real holder now keeps the plates and destroys paper copies once the checks pass. Case: {case}, {}",
                if *changed {
                    "no longer matching the stored files"
                } else {
                    "matching the stored files"
                }
            ),
        ),
    }
}

fn draw_lines_plain(label: &str, digit: u8, n: usize) -> Vec<Zeroizing<String>> {
    match digit {
        3 => vec![chunk(&values::coins(label, n))],
        1 => vec![chunk(&values::dice_hand(label, n))],
        _ => vec![chunk(&values::dice_hashed(label, n))],
    }
}

/// The ST-PF text of the `Wallet check` screen in a changed run (ST-PF-21).
pub fn other_text(case: &str) -> String {
    format!("Nothing is filled in on this screen. Case: {case}")
}

/// ST-PR-09's `<value>` of a pre-fill element.
fn shown(el: &str) -> Zeroizing<String> {
    match el.matches('\n').count() {
        0 => Zeroizing::new(el.to_owned()),
        n => Zeroizing::new(format!("{} lines", n + 1)),
    }
}

/// The session's Ui in practice (§T12): pre-fills, footer, banner, changed.
pub struct PracticeUi<'a> {
    inner: &'a mut dyn Ui,
    run: &'a Run,
    queue: VecDeque<Zeroizing<String>>,
    /// Remaining lines of a multi-line element taken in line mode.
    pending: VecDeque<Zeroizing<String>>,
    held: Option<Zeroizing<String>>,
    /// A multi-line answer is being read (`Ui::block`).
    in_block: bool,
    changed: std::cell::Cell<bool>,
}

impl<'a> PracticeUi<'a> {
    pub fn new(inner: &'a mut dyn Ui, run: &'a Run) -> Self {
        inner.practice_steel(true);
        PracticeUi {
            inner,
            run,
            queue: VecDeque::new(),
            pending: VecDeque::new(),
            held: None,
            in_block: false,
            changed: std::cell::Cell::new(false),
        }
    }

    fn flush(&mut self) {
        if let Some(h) = self.held.take() {
            self.inner.say(&h);
        }
    }

    /// Arms the pre-fill for the next ask; the line-mode prompt gets ST-PR-09.
    fn arm(&mut self) {
        use std::fmt::Write as _;
        let tui = self.inner.is_tui();
        if let Some(el) = self.queue.front() {
            if tui {
                let one = Zeroizing::new(el.replace('\n', ""));
                self.inner.prefill(&one);
            } else if let Some(h) = self.held.take() {
                let v = shown(el);
                let mut line = Zeroizing::new(String::with_capacity(h.len() + v.len() + 48));
                let _ = write!(
                    line,
                    "{} [practice: {}; press Enter to take it]",
                    h.as_str(),
                    v.as_str()
                );
                self.inner.say(&line);
            }
        }
        self.flush();
    }

    /// `expected` is the pre-fill with its line ends taken out.
    fn note(&mut self, expected: Option<&str>, got: &str) {
        if let Some(e) = expected {
            if e != got {
                self.changed.set(true);
                let b = self.run.banner(true);
                self.inner.banner(&b);
            }
        }
    }

    fn take(&mut self, tui: bool, secret: bool) -> Option<Zeroizing<String>> {
        if let Some(p) = self.pending.pop_front() {
            return Some(p);
        }
        let el = self.queue.front().cloned();
        self.arm();
        let got = if secret {
            self.inner.ask_hidden()
        } else {
            self.inner.ask_z()
        }?;
        let Some(el) = el else { return Some(got) };
        self.queue.pop_front();
        if !tui && got.is_empty() {
            let mut it = el.split('\n').map(|l| Zeroizing::new(l.to_owned()));
            let first = it.next().unwrap_or_default();
            let rest: Vec<Zeroizing<String>> = it.collect();
            if self.in_block || !rest.is_empty() {
                self.pending.extend(rest);
                self.pending.push_back(Zeroizing::new(String::new()));
            }
            return Some(first);
        }
        let flat = Zeroizing::new(el.replace('\n', ""));
        self.note(Some(&flat), &got);
        if tui && self.in_block && *flat == *got {
            // §T12.2: Enter takes the pre-fill, so the block it fills ends with it
            // (line mode's empty first line takes the whole block the same way, for a one-line pre-fill too).
            self.pending.push_back(Zeroizing::new(String::new()));
        }
        Some(got)
    }
}

impl Ui for PracticeUi<'_> {
    fn say(&mut self, text: &str) {
        self.flush();
        if self.inner.is_tui() {
            self.inner.say(text);
        } else {
            self.held = Some(Zeroizing::new(text.to_owned()));
        }
    }
    fn result_banner(&mut self, positive: bool, heading: &str) {
        if self.inner.is_tui() {
            self.flush();
            self.inner.result_banner(positive, heading);
        }
    }
    fn ask(&mut self) -> Option<String> {
        let t = self.is_tui();
        self.take(t, false).map(|z| z.to_string())
    }
    fn ask_z(&mut self) -> Option<Zeroizing<String>> {
        let t = self.is_tui();
        self.take(t, false)
    }
    fn seed_scan_line(&mut self, line: Zeroizing<String>) -> Option<Zeroizing<String>> {
        self.inner.seed_scan_line(line)
    }
    fn ask_hidden(&mut self) -> Option<Zeroizing<String>> {
        // Practice values are published: shown in clear (§T12.2 item 2).
        let t = self.is_tui();
        self.inner.keep_tab();
        self.take(t, false)
    }
    fn named(&mut self, name: &str, text: &str) {
        self.flush();
        self.queue.clear();
        self.pending.clear();
        if self.inner.is_tui() {
            self.inner.named(name, text);
        } else {
            // Line mode: the name's line may be the prompt (ST-PR-09 ends it).
            self.held = Some(Zeroizing::new(if text.is_empty() {
                name.to_owned()
            } else {
                format!("{name}: {text}")
            }));
        }
        let o = crate::practice_ui::fill(self.run, &Hint::Other).footer;
        self.inner.footer(Some(&o));
    }
    fn task_heading(&mut self, title: &'static str) {
        self.inner.task_heading(title);
    }
    fn screen(&mut self) {
        self.flush();
        self.queue.clear();
        self.inner.screen();
        let o = crate::practice_ui::fill(self.run, &Hint::Other).footer;
        self.inner.footer(Some(&o));
    }
    fn hold(&mut self) -> Option<()> {
        self.flush();
        self.queue.clear();
        self.inner.hold()
    }
    fn camera_wait(
        &mut self,
        shown: &mut Option<image::GrayImage>,
    ) -> Option<crate::net::PreviewAction> {
        self.inner.camera_wait(shown)
    }
    fn camera_preview(
        &mut self,
        previous: Option<image::GrayImage>,
        next: image::GrayImage,
        status: &str,
    ) -> (Option<crate::net::PreviewAction>, image::GrayImage) {
        self.flush();
        self.inner.camera_preview(previous, next, status)
    }
    fn seed_wait_choice(
        &mut self,
        title: &str,
        record: &str,
        words: &str,
        entropy: &[u8],
        series: bool,
        print: bool,
    ) -> Option<crate::net::SeedChoice> {
        if self.inner.is_tui() {
            self.flush();
            self.inner
                .seed_wait_choice(title, record, words, entropy, series, print)
        } else {
            self.ask().map(|_| crate::net::SeedChoice::Continue)
        }
    }
    fn seed_wait(&mut self, title: &str, record: &str, words: &str, entropy: &[u8]) -> Option<()> {
        if self.inner.is_tui() {
            self.flush();
            self.inner.seed_wait(title, record, words, entropy)
        } else {
            self.ask().map(|_| ())
        }
    }
    fn seed_form(&mut self, form: crate::tui::seed_form::SeedForm) {
        self.inner.seed_form(form);
    }
    fn block(&mut self, on: bool) {
        self.in_block = on;
        if !on {
            self.pending.clear();
        }
        self.inner.block(on);
    }
    fn set_toggle(&mut self, lines: Vec<String>) {
        self.inner.set_toggle(lines);
    }
    fn is_tui(&self) -> bool {
        self.inner.is_tui()
    }
    fn say_final(&mut self, text: &str) {
        self.flush();
        self.inner.say_final(text);
    }
    fn forget_screen(&mut self) {
        self.inner.forget_screen();
    }
    fn banner(&mut self, _text: &str) {
        let b = self.run.banner(self.changed.get());
        self.inner.banner(&b);
    }
    fn people(&mut self, people: Vec<String>) {
        self.inner.people(people);
    }
    fn steps(&mut self, rows: Vec<crate::tui::StepRow>) {
        self.inner.steps(rows);
    }
    fn take_goto(&mut self) -> Option<crate::steps::Id> {
        self.inner.take_goto()
    }
    fn prefill(&mut self, text: &str) {
        // A kept answer (going back) wins over the practice pre-fill.
        self.queue.clear();
        self.inner.prefill(text);
    }
    fn offer_kept(&mut self, what: &str) -> Option<bool> {
        self.inner.offer_kept(what)
    }
    fn confirm(&mut self, lines: Vec<String>) -> Option<bool> {
        self.inner.confirm(lines)
    }
    fn confirm_failed(&mut self, lines: Vec<String>, y_ok: bool) -> Option<bool> {
        self.inner.confirm_failed(lines, y_ok)
    }
    fn mark(&mut self) -> usize {
        self.inner.mark()
    }
    fn rewind(&mut self, at: usize) {
        self.inner.rewind(at);
    }
    fn key_line(&mut self, text: Option<&str>) {
        self.inner.key_line(text);
    }
    fn wake(&mut self, found: bool) -> Option<crate::net::Wake> {
        self.flush();
        self.inner.wake(found)
    }
    fn say_rev(&mut self, text: &str) {
        self.flush();
        self.inner.say_rev(text);
    }
    fn run_wait(
        &mut self,
        rx: &std::sync::mpsc::Receiver<crate::session::RunDone>,
    ) -> Option<crate::session::RunDone> {
        self.flush();
        self.inner.run_wait(rx)
    }
    fn run_waker(&self) -> Box<dyn Fn() + Send> {
        self.inner.run_waker()
    }
    fn practice(&self) -> Option<&Run> {
        Some(self.run)
    }
    fn fill(&mut self, fill: Fill) {
        // A held prompt line stays held: the next ask puts ST-PR-09 on it.
        self.queue = fill.lines.into_iter().collect();
        self.pending.clear();
        self.inner.footer(Some(&fill.footer));
    }
    fn footer(&mut self, text: Option<&str>) {
        self.inner.footer(text);
    }
    fn practice_changed(&self) -> bool {
        self.changed.get()
    }
    fn dice_live(
        &mut self,
        name: &str,
        intro: &str,
        n: usize,
        status: &str,
    ) -> Option<Zeroizing<String>> {
        let el = self
            .queue
            .pop_front()
            .map(|e| Zeroizing::new(e.replace('\n', "")));
        if let Some(e) = &el {
            self.inner.prefill(e);
        }
        let got = self.inner.dice_live(name, intro, n, status)?;
        self.note(el.as_ref().map(|e| e.as_str()), &got);
        Some(got)
    }
}

#[test]
fn practice_plate_points_to_previous_words() {
    let case = crate::practice::case("one-seed").unwrap();
    let run = Run {
        file: case.file().unwrap(),
        case,
        dir_shown: String::new(),
        plan_id: String::new(),
        approval: Vec::new(),
    };
    let answer = fill(&run, &Hint::PlOk { label: "seed C" });
    assert!(answer.footer.contains("words shown earlier"));
    assert!(answer.footer.contains("n to show them again"));
}
