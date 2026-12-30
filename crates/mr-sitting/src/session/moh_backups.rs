//! The owner-heir route's backups (SPEC 3.2 B7 to B13).
use super::backups::Inventory;
use super::backups_r2::{R2Item, STOP_Q, kind_of};
use super::*;
use crate::moh_page::{MohKey, Page};
use std::process::{Command, Stdio};

const B7_PAGE: &str =
    "Make every seed backup as a page on screen? Press Enter for yes, or type hand, steel or both.";
const B7_HAND: &str =
    "Make every seed backup on paper, by hand? Press Enter for yes, or type steel or both.";
const B7H_Q: &str =
    "Copy each backup's 24 words or its ms1 string? Press Enter for words, or type ms1.";
const B7H_HELP: &str = "Either one alone restores the seed. A signing device takes the words; the ms1 string's checksum catches copying mistakes.";
const B8_PHOTO: &str = "Every photo of this page is a seed backup, and so is the camera's memory card. Keep them as safely as this backup, or destroy them.";
const B8_PHOTO_PRINT: &str =
    "Photograph this page, or press p to print it. Then press Enter to check it.";
const B8_PHOTO_ONLY: &str = "Photograph this page, then press Enter to check the photo.";
const B8_ONE: &str = "The QR, the 24 words and the ms1 string each hold the whole seed: keeping any one of them is the backup.";
const B8_HELP: &str = "This page is the backup. Photograph it with a camera that is not a phone (a phone copies photos to its cloud), or print it. Anyone who sees the page, a photo or a print can restore this seed.";
const PRINTING: &str =
    "Printing. The printer can keep a copy in its memory: use one that is not shared or networked.";
const PRINTED: &str = "When the page is printed, press Enter to check it.";
/// `lp` took the job and reported no number: it cannot be purged by this run.
const NO_JOB_ID: &str = wipe::UNTRACKED_PRINT;
const B12_Q: &str = "Also show one recovery sheet with every seed, to photograph or print? Press Enter for no, or type sheet.";
const B12_SHOWS: &str = "This sheet holds every seed, so one photo or print of it is every backup at once. Keep it safe, or destroy it.";
const B8_LATER: &str = "Load later: seed B gets its own backup page now. Load seed B from it later. Use a new or empty device, and no other unless its own seed is backed up.";

/// How paper copies are made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Paper {
    /// A page on screen, photographed or printed.
    Page,
    /// Copied by hand.
    Hand,
}

/// B7's answer (and B7h's).
#[derive(Clone, Copy, Debug)]
pub(super) struct MohForm {
    pub paper: Option<Paper>,
    pub steel: bool,
    /// B7h: hand copies are the ms1 string, not the 24 words.
    pub ms1: bool,
}

/// How a backup is checked at B9.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Medium {
    Page,
    Hand {
        ms1: bool,
    },
    /// `again`: the plate was cut again at the read-back.
    Steel {
        again: bool,
    },
}

/// What B9 and B9m decided.
pub(super) enum Checked {
    Made,
    /// `e`: B8 again.
    Remake,
    /// `f`: this backup is made on steel instead.
    ToSteel,
}

/// One plate's progress, for the B9c and B13 status list.
#[derive(Clone, Copy, Default)]
pub(super) struct St {
    pub backed_up: bool,
    pub checked: bool,
    /// B10 or B11: "sitting" (Enter) or "later" (`l`).
    pub device: Option<&'static str>,
}

/// The route's state across B7 to B13.
#[derive(Default)]
pub(super) struct MohB {
    /// Test seam: the folder holding `lpstat`, `lp` and `cancel` (`None` = `/usr/bin`).
    pub tools: Option<PathBuf>,
    /// B7's probe: a default printer is named.
    pub printer: bool,
    pub form: Option<MohForm>,
    /// Progress per plate index.
    pub st: std::collections::HashMap<usize, St>,
    /// Print jobs not yet purged: (plate index, CUPS job id).
    pub jobs: Vec<(usize, String)>,
    /// A job `lp` took without reporting its number: said again at B13, never cleared.
    pub untracked: bool,
    /// The main steel series has passed (a later `l` runs its own).
    pub steel_done: bool,
    /// The steel rows, the plates password and the series have started.
    pub steel_started: bool,
    /// B7h's answer once asked (`true`: the ms1 string); it holds for every hand copy.
    pub b7h: Option<bool>,
    /// Plates whose B8 page shows the CompactSeedQR in place of the ms1 QR (B9 names it).
    pub compact: std::collections::HashSet<usize>,
    /// W-SEEDC-2: the answer to "Is the heir's signing device here?" once asked.
    pub heir_here: Option<bool>,
    /// B6: the wallet check's seat lines ( shows them), kept off the screen when the check passed.
    pub b6_detail: Vec<String>,
    /// Test seam: the steel series is listed instead of run.
    #[cfg(test)]
    pub steel_probe: bool,
}

/// The job id in `lp`'s `"request id is <id>"`.
fn job_id(out: &str) -> Option<String> {
    let id = out
        .split("request id is ")
        .nth(1)?
        .split_whitespace()
        .next()?;
    Some(id.to_owned())
}

/// Runs `<tools>/<name>` (`/usr/bin` when `tools` is `None`) with a cleared environment; `None`
/// when it cannot run.
fn run_tool(
    tools: &Option<PathBuf>,
    name: &str,
    args: &[&str],
    stdin: Option<&[u8]>,
) -> Option<(bool, String, String)> {
    use std::io::Write as _;
    let dir = tools.clone().unwrap_or_else(|| PathBuf::from("/usr/bin"));
    let mut child = Command::new(dir.join(name))
        .args(args)
        .env_clear()
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if let (Some(bytes), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let _ = pipe.write_all(bytes);
    }
    let out = child.wait_with_output().ok()?;
    Some((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

impl Drop for MohB {
    /// Quit, B-STOP and any error path: a printed page's job is purged (SPEC B8).
    fn drop(&mut self) {
        if !self.jobs.is_empty() {
            let mut pending = false;
            for (_, id) in std::mem::take(&mut self.jobs) {
                pending |= !run_tool(&self.tools, "cancel", &["-x", &id], None)
                    .is_some_and(|(ok, _, _)| ok);
            }
            wipe::print_pending(pending);
        }
    }
}

impl Session<'_, '_> {
    /// The plates of root 1, the owner's seed (B) and the heir's seed (C), by index into `plates`.
    pub(super) fn moh_plates(&self) -> (Option<usize>, Option<usize>, Option<usize>) {
        let root = self
            .plates
            .iter()
            .position(|p| matches!(p.plate, Plate::Root(_)));
        let heir = |p: &PlateRec| self.made[p.key].role == "heir";
        let owner = self
            .plates
            .iter()
            .position(|p| matches!(p.plate, Plate::Key(_)) && !heir(p));
        let heir_at = self
            .plates
            .iter()
            .position(|p| matches!(p.plate, Plate::Key(_)) && heir(p));
        (root, owner, heir_at)
    }

    /// "root 1" or "seed C".
    fn moh_who(&self, i: usize) -> String {
        match self.plates[i].plate {
            Plate::Root(n) => format!("root {n}"),
            Plate::Key(l) => format!("seed {l}"),
            Plate::Hot => format!("seed {}", self.made[self.plates[i].key].letter),
        }
    }

    /// Runs one of the print tools (see [`run_tool`]).
    fn moh_tool(
        &self,
        name: &str,
        args: &[&str],
        stdin: Option<&[u8]>,
    ) -> Option<(bool, String, String)> {
        run_tool(&self.moh_b.tools, name, args, stdin)
    }

    /// B7's probe: whether `lpstat -d` names a default printer (never on the stick).
    fn moh_probe(&self) -> bool {
        !crate::hardening::strict()
            && self
                .moh_tool("lpstat", &["-d"], None)
                .is_some_and(|(ok, out, _)| {
                    ok && out
                        .lines()
                        .any(|l| l.trim().starts_with("system default destination:"))
                })
    }

    /// B7 and B7h: how every seed backup of the sitting is made.
    fn moh_b7(&mut self) -> R<MohForm> {
        let can_page = self.ui.is_tui() && self.ram.is_some();
        let q = if can_page { B7_PAGE } else { B7_HAND };
        let words_qr = self.offline.as_ref().is_some_and(|o| o.words_qr());
        let help = format!(
            "A backup page has the 24 words, the ms1 string and an ms1 QR code{}. By hand you copy the 24 words or the ms1 string. Steel needs the SeedHammer. Both makes one paper and one steel copy, each checked.",
            if words_qr {
                ", and a CompactSeedQR"
            } else {
                ""
            }
        );
        let paper_default = if can_page { Paper::Page } else { Paper::Hand };
        let mut form = loop {
            self.say(q);
            let a = self.ask()?;
            match trim_eol(&a).to_ascii_lowercase().as_str() {
                "" => {
                    break MohForm {
                        paper: Some(paper_default),
                        steel: false,
                        ms1: false,
                    };
                }
                "hand" => {
                    break MohForm {
                        paper: Some(Paper::Hand),
                        steel: false,
                        ms1: false,
                    };
                }
                "steel" => {
                    break MohForm {
                        paper: None,
                        steel: true,
                        ms1: false,
                    };
                }
                "both" => {
                    break MohForm {
                        paper: Some(paper_default),
                        steel: true,
                        ms1: false,
                    };
                }
                "?" => self.say(&help),
                _ => {}
            }
        };
        if form.paper == Some(Paper::Hand) {
            form.ms1 = self.moh_b7h()?;
        }
        Ok(form)
    }

    /// B7h: the 24 words or the ms1 string, asked once a sitting; the answer holds for every
    /// hand copy (B7's, or a steel copy made by hand instead).
    fn moh_b7h(&mut self) -> R<bool> {
        if let Some(ms1) = self.moh_b.b7h {
            return Ok(ms1);
        }
        let ms1 = loop {
            self.say(B7H_Q);
            let a = self.ask()?;
            match trim_eol(&a).to_ascii_lowercase().as_str() {
                "" => break false,
                "ms1" => break true,
                "?" => self.say(B7H_HELP),
                _ => {}
            }
        };
        self.moh_b.b7h = Some(ms1);
        Ok(ms1)
    }

    /// The heir seed's extra B8 lines (W-SEEDC-1, W-SEEDC-2): why it has its own backup (root 1
    /// exists), and what the answer to the device question means.
    fn moh_heir_lines(&self, i: usize) -> Vec<String> {
        let m = &self.made[self.plates[i].key];
        if m.role != "heir" {
            return Vec::new();
        }
        let (who, l) = (display_person(&m.person), m.letter);
        let mut out = Vec::new();
        if let Some(root) = self.made.iter().find_map(|x| match x.kind {
            Kind::Root { number, .. } => Some(number),
            _ => None,
        }) {
            out.push(format!(
                "Seed {l} gets its own backup because {who} does not hold root {root}."
            ));
        }
        match self.moh_b.heir_here {
            Some(true) => out.push(format!(
                "Make seed {l}'s backup, then load seed {l} on {who}'s signing device. {}",
                crate::moh_page::DEVICE_CONDITION
            )),
            Some(false) => out.push(format!(
                "{who} loads seed {l} later from this page. {}",
                crate::moh_page::DEVICE_CONDITION
            )),
            None => {}
        }
        out
    }

    /// W-SEEDC-2: before the heir seed's backup, whether the heir's signing device is here.
    fn moh_heir_here(&mut self, i: usize) -> R<bool> {
        let m = &self.made[self.plates[i].key];
        let (who, l) = (display_person(&m.person), m.letter);
        let q = format!("Is {who}'s signing device here? Press Enter for yes, or type n for no.");
        let help = format!(
            "If it is here, seed {l} is loaded on it right after seed {l}'s backup is checked. If not, {who} loads seed {l} later from the backup page."
        );
        loop {
            self.say(&q);
            let a = self.ask()?;
            match trim_eol(&a).to_ascii_lowercase().as_str() {
                "" | "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                "?" => self.say(&help),
                _ => {}
            }
        }
    }

    /// The B8 page of plate `i` (`later`: seed B's page made at B10's `l`).
    pub(super) fn moh_page_for(&self, i: usize) -> Page {
        let m = &self.made[self.plates[i].key];
        let words = Seed::from_entropy(SeedLanguage::English, &m.entropy, "")
            .expect("a seed")
            .words_text();
        let ms1 = Zeroizing::new(
            mr_codec::root::entropy_plate_string(&m.entropy).expect("an entropy plate string"),
        );
        let root = matches!(m.kind, Kind::Root { .. });
        let words_qr = self.offline.as_ref().is_some_and(|o| o.words_qr());
        let rolls = m
            .rolls
            .as_ref()
            .and_then(|r| crate::tui::pl17_lines(&m.entropy, r, m.letter, root));
        let mut help = B8_HELP.to_owned();
        if root {
            let n = number_of(&m.kind);
            help.push_str(&format!(
                " Root {n} fingerprint: {}. You can record this fingerprint to compare when you restore the root. A mismatch means you restored a different root.",
                m.fingerprint
            ));
        }
        let print = self.moh_b.printer;
        let mut shows = vec![B8_PHOTO.to_owned(), B8_ONE.to_owned()];
        shows.extend(self.moh_heir_lines(i));
        Page {
            title: self.plates[i].title.clone(),
            ms1,
            words,
            compact: (words_qr && !root).then(|| m.entropy.clone()),
            fingerprint: root.then(|| m.fingerprint.clone()),
            shows,
            instruction: if print { B8_PHOTO_PRINT } else { B8_PHOTO_ONLY }.to_owned(),
            help,
            rolls: if root { rolls } else { None },
            print,
            entropy: m.entropy.clone(),
            alt: false,
            toggle: !words_qr || root,
        }
    }

    /// B8 for plate `i`: the page (or, by hand, the title and the form chosen) until Enter.
    fn moh_b8(&mut self, i: usize, later: bool) -> R<()> {
        let form = self.moh_b.form.expect("B7 ran");
        if form.paper == Some(Paper::Hand) {
            self.moh_b8_hand(i, form.ms1)?;
            self.moh_b.st.entry(i).or_default().backed_up = true;
            return Ok(());
        }
        let mut page = self.moh_page_for(i);
        if later {
            page.shows.insert(0, B8_LATER.to_owned());
        }
        self.moh_b.compact.remove(&i);
        loop {
            let key = self.ui.moh_page(&page);
            match self.out(key)? {
                MohKey::Enter => {
                    self.moh_b.st.entry(i).or_default().backed_up = true;
                    return Ok(());
                }
                MohKey::Toggle if page.toggle => {
                    page.alt = !page.alt;
                    if page.alt {
                        self.moh_b.compact.insert(i);
                    } else {
                        self.moh_b.compact.remove(&i);
                    }
                }
                MohKey::Print if page.print => self.moh_print(i, &mut page)?,
                _ => {}
            }
        }
    }

    /// `p` on B8: the page as a PDF to `lp`'s stdin. The job id is kept to purge it.
    fn moh_print(&mut self, i: usize, page: &mut Page) -> R<()> {
        let pdf = page.pdf();
        let base: Vec<String> = page
            .shows
            .iter()
            .filter(|l| !l.starts_with("Printing"))
            .cloned()
            .collect();
        wipe::print_pending(true);
        match self.moh_tool("lp", &["-t", "Refugium page"], Some(&pdf)) {
            Some((true, out, _)) => {
                page.shows = base;
                page.shows.push(PRINTING.to_owned());
                match job_id(&out) {
                    Some(id) => self.moh_b.jobs.push((i, id)),
                    None => self.moh_untracked()?,
                }
                page.instruction = PRINTED.to_owned();
            }
            other => {
                let why = other
                    .map(|(_, _, err)| err.trim().to_owned())
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| "lp could not run".to_owned());
                page.shows = base;
                page.shows.insert(
                    0,
                    format!("Printing failed: {why}. Photograph the page instead."),
                );
                page.instruction = B8_PHOTO_PRINT.to_owned();
            }
        }
        Ok(())
    }

    /// `lp` reported no job number: said on a screen of its own, which the holder leaves by Enter,
    /// and kept for every end of the run. A line on the backup page or the sheet is lost by the
    /// next print, by a window too small for the longer page, or behind the next screen.
    fn moh_untracked(&mut self) -> R<()> {
        if !self.moh_b.untracked {
            wipe::untracked_print();
        }
        self.moh_b.untracked = true;
        self.ui.named("Print queue", NO_JOB_ID);
        self.hold()
    }

    /// Every end of the run: an untracked print job is said below the sitting's screen.
    pub(super) fn moh_untracked_end(&mut self) {
        if self.moh_b.untracked {
            self.ui.say_final(NO_JOB_ID);
        }
    }

    /// Purges the print jobs of plate `i` (`None`: every job): `cancel -x <id>`. A job whose
    /// purge failed stays listed.
    pub(super) fn moh_purge(&mut self, i: Option<usize>) {
        let tools = self.moh_b.tools.clone();
        self.moh_b.jobs.retain(|(p, id)| {
            if i.is_some_and(|i| i != *p) {
                return true;
            }
            !run_tool(&tools, "cancel", &["-x", id], None).is_some_and(|(ok, _, _)| ok)
        });
        wipe::print_pending(!self.moh_b.jobs.is_empty());
    }

    /// B8 by hand: the title, only the form chosen, and for root 1 its fingerprint.
    pub(super) fn moh_b8_hand(&mut self, i: usize, ms1: bool) -> R<()> {
        let m = &self.made[self.plates[i].key];
        let title = self.plates[i].title.clone();
        let words = Seed::from_entropy(SeedLanguage::English, &m.entropy, "")
            .expect("a seed")
            .words_text();
        let plate = Zeroizing::new(
            mr_codec::root::entropy_plate_string(&m.entropy).expect("an entropy plate string"),
        );
        let fp = matches!(m.kind, Kind::Root { .. }).then(|| {
            format!(
                "Root {} fingerprint: {}.",
                number_of(&m.kind),
                m.fingerprint
            )
        });
        let name = m.name.clone();
        self.ui.named(&name, &title);
        if ms1 {
            let groups: Vec<&str> = plate
                .as_bytes()
                .chunks(4)
                .map(|c| std::str::from_utf8(c).unwrap_or(""))
                .collect();
            for row in groups.chunks(10) {
                let line: Zeroizing<String> = Zeroizing::new(row.join(" "));
                self.say(&line);
            }
        } else {
            self.say_words(&words);
        }
        if let Some(fp) = fp {
            self.say(&fp);
        }
        for l in self.moh_heir_lines(i) {
            self.say(&l);
        }
        let who = self.moh_who(i);
        self.say(&format!(
            "Write {who}'s {} on paper, then press Enter.",
            if ms1 { "ms1 string" } else { "24 words" }
        ));
        self.ask()?;
        Ok(())
    }

    /// B7 to B12: every secret backup of the sitting, made and checked.
    pub(super) fn moh_backups(&mut self, inventory: Inventory) -> R<()> {
        self.at(crate::steps::Id::Backups);
        self.build_plates();
        let (_, items, _) = inventory;
        self.r2_items = items
            .iter()
            .map(|(kit, label, value)| R2Item {
                kit: kit.clone(),
                label: label.clone(),
                value: value.clone(),
                kind: kind_of(value),
                copies: Vec::new(),
                unread: false,
                plate: self.plate_index(value),
            })
            .collect();
        self.ui.task_heading("Make and check every seed backup");
        self.moh_b.printer = self.moh_probe();
        let form = self.moh_b7()?;
        self.moh_b.form = Some(form);
        let (root, owner, heir) = self.moh_plates();
        let owner_grown =
            owner.is_some_and(|i| matches!(self.made[self.plates[i].key].kind, Kind::Grown { .. }));
        // B10 follows the check that covers seed B (its own when Drawn, else root 1's).
        let covers = if owner_grown { root } else { owner };
        let mut order: Vec<usize> = Vec::new();
        order.extend(root);
        if !owner_grown {
            order.extend(owner);
        }
        order.extend(heir);
        let (mut b10, mut b11) = (false, false);
        for i in order {
            if Some(i) == heir {
                // W-SEEDC-2: asked before seed C's backup, never assumed. "No" is B11's `l`,
                // recorded here: B11 is not asked again.
                let here = self.moh_heir_here(i)?;
                self.moh_b.heir_here = Some(here);
                if !here {
                    self.moh_b.st.entry(i).or_default().device = Some("later");
                }
            }
            if form.paper.is_none() {
                self.r2_queue(i);
                continue;
            }
            // A backup moved to steel by `f` is checked in the steel series: its B10 or B11
            // waits for that.
            if self.moh_one(i, false)? {
                continue;
            }
            if Some(i) == covers {
                if let Some(o) = owner {
                    self.moh_device(o)?;
                    b10 = true;
                }
            }
            if Some(i) == heir {
                if self.moh_b.heir_here != Some(false) {
                    self.moh_device(i)?;
                }
                b11 = true;
            }
        }
        // Today's steel steps (SI-7e), after the paper copies and their B10 and B11.
        self.moh_steel()?;
        self.moh_b.steel_done = true;
        if !b10 {
            if let Some(o) = owner {
                self.moh_device(o)?;
            }
        }
        if !b11 {
            if let Some(h) = heir {
                if self.moh_b.heir_here != Some(false) {
                    self.moh_device(h)?;
                }
            }
        }
        self.moh_b12()
    }

    /// B10 and B11 for plate `i`: the seed's CompactSeedQR on the screen (SPEC 3.2).
    pub(super) fn moh_device(&mut self, i: usize) -> R<()> {
        let m = &self.made[self.plates[i].key];
        let (letter, heir, pass) = (m.letter, m.role == "heir", !m.pass.is_empty());
        let who = display_person(&m.person);
        let fp = m.fingerprint.clone();
        let root_n = match m.kind {
            Kind::Grown { root, .. } => Some(number_of(&self.made[root].kind)),
            _ => None,
        };
        let words_qr = self.offline.as_ref().is_some_and(|o| o.words_qr());
        let (instruction, help) = if heir {
            (
                if pass {
                    format!(
                        "With a passphrase, type it on the device after the scan. Check it shows fingerprint {fp}, then press Enter. Otherwise press l."
                    )
                } else {
                    format!(
                        "Scan this QR with {who}'s signing device. Check it shows fingerprint {fp}, then press Enter. Otherwise press l."
                    )
                },
                if words_qr {
                    format!(
                        "{who} can load seed {letter} later by scanning the CompactSeedQR on seed {letter}'s backup page, or typing its 24 words."
                    )
                } else {
                    format!(
                        "{who} can load seed {letter} later by typing the 24 words from seed {letter}'s backup page."
                    )
                },
            )
        } else {
            (
                if pass {
                    format!(
                        "With a passphrase, type it on the device after the scan. Check it shows fingerprint {fp}, then press Enter."
                    )
                } else {
                    format!(
                        "Scan this QR with {who}'s signing device. Check it shows fingerprint {fp}, then press Enter."
                    )
                },
                match root_n {
                    Some(n) => format!(
                        "Seed {letter} grows from root {n}, so root {n}'s backup restores it: seed {letter} gets no backup of its own. Load it on a new device, or on one whose own seed is backed up. l: load seed {letter} later. Seed {letter} then gets its own backup now, made and checked like the others."
                    ),
                    None => format!(
                        "Seed {letter}'s own backup, made above, restores it. l: load seed {letter} later, from its own backup page."
                    ),
                },
            )
        };
        // Another fingerprint: the device holds another seed, which may have no other copy.
        let d_line = if pass {
            format!(
                "The device holds another seed or passphrase. Type seed {letter}'s passphrase on it and look again. If the fingerprint is still another one, do not wipe the device unless its own seed is backed up: press l and load seed {letter} later on a new or empty device."
            )
        } else {
            format!(
                "The device holds another seed or passphrase. Do not wipe it unless its own seed is backed up. Press l and load seed {letter} later on a new or empty device."
            )
        };
        let mut screen = crate::moh_page::QrScreen {
            shows: format!("Seed {letter} fingerprint: {fp}."),
            instruction,
            help,
            footer: "w: show the words. d: the device shows another fingerprint. l: load later."
                .to_owned(),
            entropy: m.entropy.clone(),
            words: Seed::from_entropy(SeedLanguage::English, &m.entropy, "")
                .expect("a seed")
                .words_text(),
        };
        wipe::set_qr_shown(true);
        let tui = self.ui.is_tui();
        loop {
            let key = if tui {
                self.ui.moh_qr(&screen)
            } else {
                self.moh_device_line(&screen)
            };
            match self.out(key)? {
                MohKey::Enter => {
                    self.moh_b.st.entry(i).or_default().device = Some("sitting");
                    return Ok(());
                }
                MohKey::Later => {
                    self.moh_b.st.entry(i).or_default().device = Some("later");
                    if root_n.is_some() && !heir {
                        self.plates[i].show_only = false;
                        let kit = self
                            .r2_items
                            .iter()
                            .find(|t| t.kind == "root")
                            .map(|t| t.kit.clone())
                            .unwrap_or_default();
                        self.r2_items.push(R2Item {
                            kit,
                            label: format!("SEED {letter}"),
                            value: format!("seed {letter}"),
                            kind: "seed",
                            copies: Vec::new(),
                            plate: Some(i),
                            unread: false,
                        });
                        if self.moh_b.form.is_some_and(|f| f.paper.is_some()) {
                            let _ = self.moh_one(i, true)?;
                        } else {
                            // B7 `steel`: seed B's own backup is its steel steps (B10 `l`).
                            self.r2_queue(i);
                        }
                        if self.moh_b.steel_done && !self.r2_steel.is_empty() {
                            self.moh_steel()?;
                        }
                    }
                    return Ok(());
                }
                MohKey::Device => screen.instruction.clone_from(&d_line),
                MohKey::Print | MohKey::Toggle => {}
            }
        }
    }

    /// B10 and B11 on the line protocol: no QR can be drawn, so the 24 words stand in for it.
    fn moh_device_line(&mut self, screen: &crate::moh_page::QrScreen) -> Option<MohKey> {
        self.say(&screen.shows);
        self.say(&screen.words);
        self.say(crate::moh_page::DEVICE_CONDITION);
        self.say(&screen.instruction);
        loop {
            match trim_eol(&self.ask().ok()?).to_ascii_lowercase().as_str() {
                "" => return Some(MohKey::Enter),
                "l" => return Some(MohKey::Later),
                "d" => return Some(MohKey::Device),
                "w" => self.say(&screen.words),
                "?" => self.say(&screen.help),
                _ => {}
            }
        }
    }

    /// The steel steps (SI-7e) for every queued backup.
    fn moh_steel(&mut self) -> R<()> {
        if self.r2_steel.is_empty() {
            return Ok(());
        }
        #[cfg(test)]
        if self.moh_b.steel_probe {
            let list: Vec<String> = std::mem::take(&mut self.r2_steel)
                .into_iter()
                .map(|i| self.moh_who(i))
                .collect();
            self.say(&format!("Steel steps: {}", list.join(", ")));
            return Ok(());
        }
        if !self.moh_b.steel_started {
            self.moh_b.steel_started = true;
            self.steps.add_steel_rows();
            self.sync_steps();
            self.plates_password(false)?;
        }
        self.steel_plates()
    }

    /// B-STOP: the stop question. `stop` ends the sitting (130), Enter returns, and `?` after a
    /// QR was shown gives the exposed-seed sentence and asks again.
    pub(super) fn moh_stop(&mut self) -> R<()> {
        self.say(STOP_Q);
        loop {
            let a = trim_eol(&self.ask()?).to_ascii_lowercase();
            match a.as_str() {
                "stop" => return self.out::<()>(wipe::typed_stop()),
                "?" if wipe::qr_shown() => self.say(wipe::EXPOSED_SEED),
                _ => return Ok(()),
            }
        }
    }

    /// The receipt's `device` fact of made seed `mi` (B10 or B11's answer), if one was given.
    pub(super) fn moh_device_of(&self, mi: usize) -> Option<&'static str> {
        let i = self.plates.iter().position(|p| p.key == mi)?;
        self.moh_b.st.get(&i).and_then(|t| t.device)
    }

    /// One paper backup of plate `i`: B8, then B9 and B9c, marked (and queued for steel with
    /// `both`). `true` when it was moved to steel by `f`.
    fn moh_one(&mut self, i: usize, later: bool) -> R<bool> {
        let form = self.moh_b.form.expect("B7 ran");
        let medium = match form.paper {
            Some(Paper::Hand) => Medium::Hand { ms1: form.ms1 },
            _ => Medium::Page,
        };
        loop {
            self.moh_b8(i, later)?;
            let offer = (!form.steel).then_some("steel");
            match self.moh_check(i, medium, offer)? {
                Checked::Made => {
                    if let Some(k) = self.r2_item_of(i) {
                        self.r2_mark(k, "paper");
                    }
                    if form.steel {
                        self.r2_queue(i);
                    }
                    return Ok(false);
                }
                Checked::Remake => {}
                Checked::ToSteel => {
                    self.r2_queue(i);
                    return Ok(true);
                }
            }
        }
    }

    /// A steel copy of plate `i` made on paper instead (SI-SF `f`, B9m `f` on a steel read-back):
    /// B8, B9 and B9c in B7's paper form; after B7 `steel`, the form B7's Enter gives (the page
    /// where this route can draw one, else by hand after B7h). Its B9m offers no `f`. B7's form
    /// is kept for the later backups. `true` when it was made and checked.
    pub(super) fn moh_paper_fallback(&mut self, i: usize) -> R<bool> {
        let saved = self.moh_b.form.expect("B7 ran");
        let paper = match saved.paper {
            Some(p) => p,
            None if self.ui.is_tui() && self.ram.is_some() => Paper::Page,
            None => Paper::Hand,
        };
        let ms1 = paper == Paper::Hand && self.moh_b7h()?;
        let medium = match paper {
            Paper::Hand => Medium::Hand { ms1 },
            Paper::Page => Medium::Page,
        };
        // Seed B's own backup after B10 `l` keeps B8's "Load later" line.
        let later = self.moh_b.st.get(&i).and_then(|t| t.device) == Some("later");
        self.moh_b.form = Some(MohForm {
            paper: Some(paper),
            steel: false,
            ms1,
        });
        let out = loop {
            match self
                .moh_b8(i, later)
                .and_then(|()| self.moh_check(i, medium, None))
            {
                Ok(Checked::Remake) => {}
                Ok(c) => break Ok(matches!(c, Checked::Made)),
                Err(e) => break Err(e),
            }
        };
        self.moh_b.form = Some(saved);
        out
    }

    /// B13's lines, for a test.
    #[cfg(test)]
    pub(super) fn moh_b13_for_test(&mut self) -> R<()> {
        self.si8(&[], false)
    }

    /// B13: the status list, then (when a purge failed) the print-queue line, above the
    /// instruction the caller says.
    pub(super) fn moh_b13_lines(&mut self) {
        self.moh_purge(None);
        for r in self.moh_rows() {
            self.say(&r);
        }
        let left: Vec<String> = self.moh_b.jobs.iter().map(|(_, id)| id.clone()).collect();
        for id in left {
            self.say(&format!(
                "A printed seed page is still in this computer's print queue. Run cancel -x {id} before you leave this computer."
            ));
        }
        if self.moh_b.untracked {
            self.say(NO_JOB_ID);
        }
    }

    /// B12: the offer of one recovery sheet (SI-PHOTO's check, B12's question), with no file.
    pub(super) fn moh_b12(&mut self) -> R<()> {
        let except = if self.r2_unread().is_empty() {
            ""
        } else {
            ", except the printed public items whose read-back you skipped"
        };
        if !crate::sheet::photo_check_fits() {
            self.say(&format!(
                "The recovery sheet is not offered on this computer: checking it needs more memory than mr-sitting can keep locked in RAM ({}). Every backup is already read back{except}.",
                crate::valve::probe_error()
            ));
            return self.hold();
        }
        let help = super::photo_r2::SI_PHOTO_Q.replacen(
            "Every backup has been read back.",
            &format!("Every backup has been read back{except}."),
            1,
        );
        loop {
            self.say(B12_SHOWS);
            self.say(B12_Q);
            match self.ask()?.trim().to_ascii_lowercase().as_str() {
                "" => return Ok(()),
                "sheet" => break,
                "?" => self.say(&help),
                _ => {}
            }
        }
        loop {
            let sheet = match self.creator_sheet() {
                Ok(s) => s,
                Err(e) => {
                    self.say(&format!("The recovery sheet cannot be made. {e}"));
                    return self.hold();
                }
            };
            let tiles = self.sheet_tiles(&sheet);
            self.moh_show_tiles(&tiles)?;
            drop(sheet);
            self.moh_purge(None);
            self.verify_creator_capture(false)?;
            if self.creator_sheet_verified {
                return Ok(());
            }
            loop {
                self.say(super::photo_r2::SI_PHOTO_FAILED);
                match self.ask()?.trim().to_ascii_lowercase().as_str() {
                    "a" => break,
                    "drop" => return Ok(()),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn moh_show_tiles(
        &mut self,
        tiles: &[crate::tui::recovery_sheet::Tile<'_>],
    ) -> R<()> {
        let title = format!("Creator recovery sheet | ALL HOLDERS' SECRETS | {B12_SHOWS}");
        {
            loop {
                let action = self.ui.recovery_sheet(
                    &title,
                    tiles,
                    crate::tui::recovery_sheet::SheetMode::OwnerHeir {
                        printer: self.moh_b.printer,
                    },
                    false,
                );
                match self.out(action)? {
                    crate::tui::recovery_sheet::Action::Print => {
                        self.moh_print_sheet(tiles)?;
                    }
                    _ => break,
                }
            }
        }
        Ok(())
    }
    /// `P` on the sheet: every tile as its own PDF page through `lp`; a failure is said.
    pub(super) fn moh_print_sheet(
        &mut self,
        tiles: &[crate::tui::recovery_sheet::Tile<'_>],
    ) -> R<()> {
        if !self.moh_b.printer {
            return Ok(());
        }
        let mut untracked = false;
        let mut failed = false;
        for (n, t) in tiles.iter().enumerate() {
            let Some(pdf) = crate::moh_page::tile_pdf(&t.label, t.text) else {
                self.say(
                    "Printing failed: could not prepare a page. Check the complete sheet again.",
                );
                failed = true;
                break;
            };
            wipe::print_pending(true);
            match self.moh_tool("lp", &["-t", "Refugium page"], Some(&pdf)) {
                Some((true, out, _)) => match job_id(&out) {
                    Some(id) => self.moh_b.jobs.push((usize::MAX - n, id)),
                    None => {
                        // Marked at once: a signal or a stop during a later tile's `lp` says it.
                        if !self.moh_b.untracked {
                            wipe::untracked_print();
                        }
                        self.moh_b.untracked = true;
                        untracked = true;
                    }
                },
                other => {
                    let why = other
                        .map(|(_, _, e)| e.trim().to_owned())
                        .filter(|e| !e.is_empty())
                        .unwrap_or_else(|| "lp could not run".to_owned());
                    self.say(&format!("Printing failed: {why}."));
                    failed = true;
                    break;
                }
            }
        }
        if !failed {
            self.say(PRINTING);
        }
        if untracked {
            self.moh_untracked()?;
        } else {
            self.hold()?;
        }
        Ok(())
    }

    /// B9: the seed form for the backup on plate `i`, then B9m on a mismatch, B9c on a match.
    pub(super) fn moh_check(
        &mut self,
        i: usize,
        medium: Medium,
        offer_f: Option<&str>,
    ) -> R<Checked> {
        let who = self.moh_who(i);
        let words_qr = self.offline.as_ref().is_some_and(|o| o.words_qr());
        loop {
            let k = self.plates[i].key;
            let want = self.made[k].entropy.len();
            let n = if want == 16 { 12 } else { 24 };
            let instruction = match medium {
                Medium::Page if self.moh_b.compact.contains(&i) => format!(
                    "Scan the CompactSeedQR on {who}'s page, or type its {n} words from the page, not memory."
                ),
                Medium::Page if words_qr => format!(
                    "Scan the ms1 QR, not the words QR, on {who}'s page, or type its {n} words."
                ),
                Medium::Page | Medium::Steel { .. } => format!(
                    "Scan the ms1 QR on {who}'s page, or type its {n} words from the page, not memory."
                ),
                Medium::Hand { ms1 } => format!(
                    "Type {who}'s {} from your paper, not memory.",
                    if ms1 {
                        "ms1 string".to_owned()
                    } else {
                        format!("{n} words")
                    }
                ),
            };
            let name = self.made[k].name.clone();
            self.ui.named(&name, &instruction);
            let title = format!("Check {who} from its backup");
            let notice = self.next_asked(i);
            self.seed_form(title, instruction, notice);
            let typed = self.read_block_with(true)?;
            if let Medium::Hand { ms1 } = medium {
                let low = typed.trim_start().to_ascii_lowercase();
                if low.starts_with("ms1") != ms1 || low.starts_with("raw") {
                    self.say(if ms1 {
                        "Your paper has the ms1 string. Type it, not the 24 words."
                    } else {
                        "Your paper has the 24 words. Type them, not the ms1 string."
                    });
                    continue;
                }
            }
            let outcome = match crate::brought::parse(&typed) {
                Err(r) => Outcome::Refused(r.plate_reason(n)),
                Ok(e) if e.len() != want && self.other_plate(i, &e).is_none() => {
                    Outcome::Refused(format!(
                        "it has {} words; this plate has {n}",
                        if e.len() == 16 { 12 } else { 24 }
                    ))
                }
                Ok(e) => {
                    let passes = self.ask_plate_passes(i)?;
                    match self.compare(i, &e, &passes) {
                        Outcome::NotThisSeed => {
                            Outcome::Differs(self.first_difference(i, &e, &typed))
                        }
                        o => o,
                    }
                }
            };
            let headline = match &outcome {
                Outcome::Matches => "SEED MATCHED",
                Outcome::Refused(_) => "COULD NOT READ SEED",
                Outcome::KeysDiffer(_) => "KEY DID NOT MATCH",
                _ => "SEED DID NOT MATCH",
            };
            self.ui
                .result_banner(matches!(outcome, Outcome::Matches), headline);
            match outcome {
                Outcome::Matches => {
                    self.plates[i].state = State::Checked;
                    self.moh_purge(Some(i));
                    self.moh_b9c(i, medium)?;
                    return Ok(Checked::Made);
                }
                Outcome::Other(j, _) => {
                    let o = self.moh_who(j);
                    self.say(&format!("This is {o}, not {who}: type {who}."));
                }
                Outcome::NotThisSeed => unreachable!("NotThisSeed becomes Differs"),
                Outcome::Differs(Some(w)) => self.say(&format!(
                    "This is not the seed of {who}: {w}. Type it again from your backup; if it fails again, make it again."
                )),
                Outcome::Differs(None) => self.say(&format!(
                    "This is not the seed of {who}: the ms1 or CompactSeedQR read is a whole, valid seed, but another one. Check that this backup is {who} and not another seed's; if it is, make it again."
                )),
                Outcome::Refused(r) => self.say(&format!("{who} was not read: {r}")),
                Outcome::KeysDiffer(name) => self.say(&format!(
                    "The words of {who} match, but with the passphrase typed for {name} the keys differ: type that passphrase again."
                )),
            }
            match self.moh_b9m(offer_f)? {
                'a' => {}
                'e' => return Ok(Checked::Remake),
                _ => return Ok(Checked::ToSteel),
            }
        }
    }

    /// B9m: the mismatch menu.
    pub(super) fn moh_b9m(&mut self, offer_f: Option<&str>) -> R<char> {
        let line = match offer_f {
            Some(o) => {
                format!("No match. Type a: type again, e: make again, f: make on {o}, q: stop.")
            }
            None => "No match. Type a: type again, e: make again, q: stop.".to_owned(),
        };
        loop {
            self.say(&line);
            let a = trim_eol(&self.ask()?).to_ascii_lowercase();
            match a.as_str() {
                "a" | "e" => return Ok(a.chars().next().unwrap_or('a')),
                "f" if offer_f.is_some() => return Ok('f'),
                "q" => self.moh_stop()?,
                _ => {}
            }
        }
    }

    /// The status of plate `i`: a grown seed shows its root's backed up and checked until it has
    /// its own page.
    fn moh_status(&self, i: usize) -> St {
        let own = self.moh_b.st.get(&i).copied().unwrap_or_default();
        let (root, _, _) = self.moh_plates();
        let grown = matches!(self.made[self.plates[i].key].kind, Kind::Grown { .. });
        match root {
            Some(r) if grown && !own.backed_up => {
                let rs = self.moh_b.st.get(&r).copied().unwrap_or_default();
                St {
                    backed_up: rs.backed_up,
                    checked: rs.checked,
                    device: own.device,
                }
            }
            _ => own,
        }
    }

    /// The status list (B9c, B13): one row per item, statuses joined by " · ".
    pub(super) fn moh_rows(&self) -> Vec<String> {
        let (root, owner, heir) = self.moh_plates();
        let mut rows = Vec::new();
        let row = |label: String, text: String| {
            if label.chars().count() >= 20 {
                format!("{label} {text}")
            } else {
                format!("{label:<20}{text}")
            }
        };
        for (i, label) in [root, owner, heir].into_iter().flatten().map(|i| {
            let m = &self.made[self.plates[i].key];
            let label = match self.plates[i].plate {
                Plate::Root(n) => format!("Root {n}"),
                _ => format!("Seed {} ({})", m.letter, display_person(&m.person)),
            };
            (i, label)
        }) {
            let st = self.moh_status(i);
            let mut parts = vec!["made"];
            if st.backed_up {
                parts.push("backed up");
            }
            if st.checked {
                parts.push("checked");
            }
            match st.device {
                Some("sitting") => parts.push("on device"),
                Some(_) => parts.push("load later"),
                None => {}
            }
            rows.push(row(label, parts.join(" \u{b7} ")));
        }
        rows.push(row(
            "Wallet card (mr1)".to_owned(),
            "not made yet".to_owned(),
        ));
        rows
    }

    /// B9c: what was checked, the status list and Enter to go on.
    pub(super) fn moh_b9c(&mut self, i: usize, medium: Medium) -> R<()> {
        let status = self.moh_b.st.entry(i).or_default();
        status.backed_up = true;
        status.checked = true;
        let form = match medium {
            Medium::Page => "backup page",
            Medium::Hand { .. } => "paper copy",
            Medium::Steel { .. } => "steel plate",
        };
        let who = self.moh_who(i);
        let (_, owner, heir) = self.moh_plates();
        // No backup holds a passphrase: without it these words give another wallet.
        let lacks = |m: &Made| {
            if m.pass.is_empty() {
                ""
            } else {
                " (only with its passphrase, which no backup holds)"
            }
        };
        let first = if matches!(self.plates[i].plate, Plate::Root(_)) {
            let root_key = self.plates[i].key;
            let letters: Vec<String> = [owner, heir]
                .into_iter()
                .flatten()
                .filter(|&j| {
                    matches!(self.made[self.plates[j].key].kind,
                        Kind::Grown { root, .. } if root == root_key)
                })
                .map(|j| {
                    let m = &self.made[self.plates[j].key];
                    format!("seed {}{}", m.letter, lacks(m))
                })
                .collect();
            format!(
                "Checked: {who}'s {form} matches. It restores {}.",
                letters.join(" and ")
            )
        } else {
            let m = &self.made[self.plates[i].key];
            format!(
                "Checked: {who}'s {form} matches. It restores {who}, {}'s key{}.",
                display_person(&m.person),
                lacks(m)
            )
        };
        let name = self.made[self.plates[i].key].name.clone();
        self.ui.named(&name, "Checked");
        self.say(&first);
        for r in self.moh_rows() {
            self.say(&r);
        }
        if let Medium::Steel { again } = medium {
            let label = self.steel_label(i);
            self.say(&if again {
                backups_r2::destroy_others(&label)
            } else {
                backups_r2::destroy_spares(&label)
            });
        }
        self.say("Press Enter to go on.");
        self.ask()?;
        Ok(())
    }
}
