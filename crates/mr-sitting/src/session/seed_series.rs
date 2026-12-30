//! Optional paper seed series, before the hand-back. Only planned physical
//! seed backups appear here. The per-kit paper/steel receipts are independent.
use super::*;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use std::collections::BTreeSet;
use std::fmt::Write;

enum SeriesResult {
    Foreign,
    Message(String),
}

const FILE: &str = crate::wipe::SHEET_FILE;
const TMP_FILE: &str = "seed-backups.html.tmp";

const PHOTO_CANCELED: &str = "Photo import canceled.";

const ST_SS_07: &str = "Give each page only to the holder of the plate its top line names, and mark it here when it is handed out. This series checks a seed only after its page is marked.";
const ST_SS_09: &str = "Shred any misprint or spare copy.";
const ST_SS_10: &str = "Type a page number to mark it handed out (again to clear the mark). Enter: back to the series.";

/// A printed page's name (W1T §T19.11 item 5): `Seed <L>`, `Root <n>`, `Phone wallet seed`.
fn page_name(plate: &Plate) -> String {
    match plate {
        Plate::Key(l) => format!("Seed {l}"),
        Plate::Root(n) => format!("Root {n}"),
        Plate::Hot => "Phone wallet seed".to_owned(),
    }
}

/// ST-SS-06: a printed page's top line.
fn handout_heading(plate: &Plate, title: &str) -> String {
    let whose = match plate {
        Plate::Root(n) => format!("root {n}'s plate"),
        _ => format!("plate {title}"),
    };
    format!(
        "{} · hand this page only to the holder of {whose} · do not copy",
        page_name(plate)
    )
}

const ST_SS_02: &str = "Delete the photo now from the phone or camera that took it, from that phone's recently deleted album and cloud photo backup, from this drive and from any computer that copied it: it is a copy of every seed on the sheet.";

/// The camera preview's status line: the series' feedback without ST_SS_02
/// (W1T section T19.10 item 3).
fn preview_status(matched: usize, total: usize, feedback: &str) -> String {
    let feedback = feedback
        .strip_suffix(ST_SS_02)
        .map_or(feedback, str::trim_end);
    format!(
        "{} of {} matched. {}",
        matched,
        total,
        if feedback.is_empty() {
            "Include all four edges of the sheet."
        } else {
            feedback
        }
    )
}

#[cfg(test)]
mod preview_status_tests {
    use super::*;

    #[test]
    fn series_preview_status_leaves_out_st_ss_02() {
        assert_eq!(
            preview_status(0, 2, ""),
            "0 of 2 matched. Include all four edges of the sheet."
        );
        assert_eq!(
            preview_status(1, 2, "No match in this sitting."),
            "1 of 2 matched. No match in this sitting."
        );
        assert_eq!(
            preview_status(0, 2, &format!("No QR codes could be read. {ST_SS_02}")),
            "0 of 2 matched. No QR codes could be read."
        );
        assert!(!preview_status(1, 2, &format!("Read 1 distinct QR payloads · 1 distinct seed records. No match in this sitting. {ST_SS_02}")).contains("Delete the photo now"));
    }
}

fn append_qr(page: &mut String, payload: &[u8]) -> Result<(), &'static str> {
    let max = Version::new(10);
    let mut scratch = Zeroizing::new(vec![0; max.buffer_len()]);
    let mut output = Zeroizing::new(vec![0; max.buffer_len()]);
    scratch
        .get_mut(..payload.len())
        .ok_or("Seed record is too long.")?
        .copy_from_slice(payload);
    let qr = QrCode::encode_binary(
        &mut scratch,
        payload.len(),
        &mut output,
        QrCodeEcc::Low,
        Version::MIN,
        max,
        None,
        true,
    )
    .map_err(|_| "Could not encode the seed QR.")?;
    let side = qr.size() + 8;
    write!(page, "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {side} {side}' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='white'/><path d='").unwrap();
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                write!(page, "M{} {}h1v1h-1z", x + 4, y + 4).unwrap();
            }
        }
    }
    page.push_str("'/></svg>");
    Ok(())
}

fn append_page(
    page: &mut String,
    heading: &str,
    label: &str,
    plan: &str,
    entropy: &[u8],
) -> Result<(), &'static str> {
    // Escape user-controlled labels before putting them in a printable document.
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (heading, label, plan) = (escape(heading), escape(label), escape(plan));
    let record = Zeroizing::new(
        mr_codec::root::entropy_plate_string(entropy).map_err(|_| "Invalid seed length.")?,
    );
    // ST-SS-06 and its cut line; no person's name on the page (STOP-5 (a)).
    write!(page, "<section><p class='handout'>{heading}</p><hr class='cut'><h1>{label}</h1><p>Plan {plan} · Private seed backup</p><h2>Scan in mr-sitting · ms1</h2>").unwrap();
    append_qr(page, record.as_bytes())?;
    let words = if entropy.len() == 16 { 12 } else { 24 };
    write!(page, "<h2>CompactSeedQR · {words} words</h2><p>Scan with hex output, or enter raw{words} before a binary scan.</p>").unwrap();
    append_qr(page, entropy)?;
    page.push_str("</section>");
    Ok(())
}

impl Session<'_, '_> {
    pub(super) fn can_offer_series(&self, index: usize) -> bool {
        self.plates.iter().position(|p| !p.show_only) == Some(index)
            && !self.written
            && !self.r2()
            && self.series_matches.is_empty()
            && self
                .plates
                .iter()
                .filter(|p| !p.show_only)
                .all(|p| p.state == State::Pending)
            && (0..self.plates.len()).all(|i| !self.steps.is_stale(self.plate_step(i)))
    }

    pub(super) fn accept_series_match(&mut self, i: usize) -> bool {
        if !self.series_matches.remove(&i) {
            return false;
        }
        self.plates[i].shown = true;
        self.plates[i].state = State::Checked;
        self.answered();
        true
    }

    pub(super) fn seed_series(&mut self) -> R<()> {
        let indices: Vec<_> = (0..self.plates.len())
            .filter(|&i| !self.plates[i].show_only)
            .collect();
        self.retest()?;
        let result = self.read_seed_series(&indices);
        if let Some(ram) = &self.ram {
            let mut warnings = Vec::new();
            // mr273-sheet-tmp-not-in-series-wipe: a `.tmp` a failed print left is wiped too.
            for name in [FILE, TMP_FILE] {
                if let Some(msg) = ram.wipe_one(name, &mut |msg| warnings.push(msg.to_owned())) {
                    warnings.push(msg);
                }
            }
            for msg in warnings {
                self.say(&msg);
            }
        }
        self.series_matches = result?;
        Ok(())
    }

    fn print_seed_series(
        &mut self,
        indices: &[usize],
    ) -> Result<(PathBuf, Option<String>), String> {
        let ram = self.ram.as_ref().ok_or(
            "Printing needs the sitting’s RAM-only folder. Type view to see the codes here.",
        )?;
        let mut page = Zeroizing::new(String::with_capacity(65536 * indices.len()));
        page.push_str("<!doctype html><meta charset='utf-8'><title>Private seed backups</title><style>@page{margin:16mm}body{font:16px system-ui;color:#000;background:white}section{break-after:page;break-inside:avoid}section:last-child{break-after:auto}.handout{font-weight:bold;margin:0}.cut{border:0;border-top:1px dashed #000;margin:3mm 0 5mm}svg{width:56mm;height:56mm;display:block}h2{font-size:17px;margin:5mm 0 1mm}</style>");
        for &i in indices {
            append_page(
                &mut page,
                &handout_heading(&self.plates[i].plate, &self.plates[i].title),
                &self.plate_label(i),
                &self.inp.plan.plan_id,
                &self.made[self.plates[i].key].entropy,
            )?;
        }
        // mr273-reprint-replaced-sheet-unzeroed: an earlier sheet is zeroed before the new one
        // is renamed over it, so its freed pages hold no seed; any warning is passed on.
        // mr#273 review r2 I1: an earlier sheet that could not be zeroed is replaced all the same;
        // the hand-back says so, and names no path to delete (that path holds the new sheet).
        let mut warnings = Vec::new();
        let earlier = match ram.wipe_one_err(FILE) {
            Ok(link) => {
                warnings.extend(link);
                None
            }
            Err(e) => Some(e),
        };
        let link = match ram.put(FILE, page.as_bytes()) {
            Ok(link) => link,
            Err(_) => {
                // mr#273 review r2 M1: the earlier sheet was not replaced, so its ST-HARD-02
                // ("delete <path> now") is true here; the pre-print warnings go in the reason.
                warnings.extend(earlier.map(|e| crate::wipe::hard_02(&e, &ram.file_path(FILE))));
                let mut reason = vec!["Could not write the private print sheet.".to_owned()];
                reason.extend(warnings);
                return Err(reason.join(" "));
            }
        };
        // S-2: the sheet is at its path now, with an ST-LINK-01 or without; the hand-back says so.
        self.seed_sheet_written = true;
        warnings.extend(link);
        let note = earlier.map(|e| {
            format!(
                "warning: the earlier seed sheet could not be zeroed ({e}); it was replaced, and this computer's disk can still hold its seeds."
            )
        });
        if !warnings.is_empty() {
            warnings.extend(note);
            return Err(warnings.join(" "));
        }
        Ok((ram.file_path(FILE), note))
    }

    /// S-2: the sheet's path while anything is still there (the series' wipe failed).
    pub(super) fn seed_sheet_left(&self) -> Option<PathBuf> {
        let ram = self.ram.as_ref()?;
        [
            FILE,
            TMP_FILE,
            "creator-recovery.html",
            "creator-recovery.html.tmp",
        ]
        .iter()
        .map(|name| ram.file_path(name))
        .find(|p| std::fs::symlink_metadata(p).is_ok())
    }

    pub(super) fn read_sheet(
        &mut self,
        camera: bool,
        selected: &mut Option<usize>,
        status: &str,
    ) -> R<Result<crate::sheet::Sheet, &'static str>> {
        self.retest()?;
        self.valve_gate()?;
        if !camera {
            self.ui.named("Import a seed sheet", "Photo path · This photo is a copy of every seed on the sheet: anyone who has it can restore those seeds. Copies of it are on the phone or camera that took it, in that phone's cloud photo backup if it is turned on, on this drive and on any computer that copied it. After this check, delete every copy. Enter the JPEG or PNG path on this computer or a mounted USB drive. Spaces are fine. Leave blank to go back. Reading a photo can take up to a minute.");
            let path = self.ask()?;
            let path = path.trim();
            if path.is_empty() {
                return Ok(Err(PHOTO_CANCELED));
            }
            return match crate::sheet::photo(Path::new(path)) {
                Ok(input) => input.read_after(|| self.valve_gate()),
                Err(message) => Ok(Err(message)),
            };
        }
        let index = if let Some(index) = *selected {
            index
        } else {
            let cameras = crate::sheet::cameras();
            let Some((default, _)) = cameras.first() else {
                return Ok(Err(
                    "No accessible camera found. Connect a USB camera, or scan each seed with the scanner. A photo of the sheet is a copy of every seed on it; type photo to import one that already exists.",
                ));
            };
            let prompt = if self.ui.is_tui() {
                "Press Enter for a live preview from the first camera, enter a device number, or type back."
            } else {
                "Frame the sheet. Press Enter to capture with the first camera, enter a device number, or type back."
            };
            self.ui.named("Capture a seed sheet", prompt);
            for (index, label) in &cameras {
                self.say(&format!("{index} · {label}"));
            }
            let answer = self.ask()?;
            match answer.trim() {
                "back" => return Ok(Err("Camera capture canceled.")),
                "" => *default,
                text => match text.parse::<usize>() {
                    Ok(i) if cameras.iter().any(|(n, _)| *n == i) => i,
                    _ => return Ok(Err("Unknown camera number. Type camera to choose again.")),
                },
            }
        };
        let mut input = match crate::sheet::camera(index) {
            Ok(input) => input,
            Err(message) => {
                *selected = None;
                return Ok(Err(message));
            }
        };
        if !self.ui.is_tui() {
            return input.read_after(|| self.valve_gate());
        }
        self.ui.named(
            "Camera preview",
            "Starting camera. Press Esc to return to the series.",
        );
        *selected = Some(index);
        let mut displayed = None;
        loop {
            if crate::hardening::needs_valve_consent() {
                if let Err(message) = input.stop() {
                    *selected = None;
                    self.ui.screen();
                    return Ok(Err(message));
                }
                displayed = None;
                self.ui.screen();
            }
            let frame = match input.frame_after(|| self.valve_gate())? {
                Ok(frame) => frame,
                Err(message) => {
                    *selected = None;
                    self.ui.screen();
                    return Ok(Err(message));
                }
            };
            use crate::net::PreviewAction;
            let action = if let Some(frame) = frame {
                let (action, shown) = self.ui.camera_preview(displayed.take(), frame, status);
                displayed = Some(shown);
                action
            } else {
                self.ui.camera_wait(&mut displayed)
            };
            if action == Some(PreviewAction::Refresh) {
                continue;
            }
            self.ui.screen();
            if let Err(message) = input.stop() {
                *selected = None;
                self.out(action)?;
                return Ok(Err(message));
            }
            match self.out(action)? {
                PreviewAction::Capture => {
                    return Ok(displayed
                        .ok_or("No camera frame is ready.")
                        .and_then(crate::sheet::decode));
                }
                PreviewAction::Cancel => {
                    *selected = None;
                    return Ok(Err("Camera preview closed."));
                }
                PreviewAction::Refresh => unreachable!(),
            }
        }
    }

    pub(super) fn read_seed_series(&mut self, indices: &[usize]) -> R<BTreeSet<usize>> {
        let mut matched = BTreeSet::new();
        let mut feedback = String::new();
        let mut selected_camera = None;
        let mut saw_foreign_seed = false;
        let mut saw_unrecognized_qr = false;
        // The version texts of the `ms1` strings of other releases seen in photos.
        let mut saw_unread = BTreeSet::new();
        let mut photo_given = false;
        // W1T §T19.11 items 6-8: after a print, each page's hand-out mark, in `indices` order.
        let mut pages: Option<Vec<bool>> = None;
        let mut printed = String::new();
        loop {
            // ST-SS-13 after a print.
            let choices = if pages.is_some() {
                "view, print, hand, single"
            } else {
                "view, print, single"
            };
            self.ui.named("Seed backup series", &format!("Whole sheet: type camera to capture or photo to import. Scanner: type batch for a private multiline box, scan ms1 or hex, or type raw12/raw24 for binary. Other choices: {choices}."));
            self.say(&format!(
                "{} of {} seeds matched",
                matched.len(),
                indices.len()
            ));
            for &i in indices.iter().filter(|i| !matched.contains(*i)) {
                self.say(&self.plate_label(i));
            }
            if !feedback.is_empty() {
                self.say(&feedback);
            }
            let input = if selected_camera.is_some() {
                Zeroizing::new(String::from("camera"))
            } else {
                self.ask_seed_scan()?
            };
            let mut unrecognized = 0;
            let mut foreign = 0;
            let mut warn = false;
            let seeds = match input.trim() {
                "" => continue,
                "batch" if self.ui.recovery_sheet_supported() => {
                    self.retest()?;
                    self.valve_gate()?;
                    let batch = self.ui.scan_batch(crate::net::ScanScope::Seeds);
                    let Some(sheet) = self.out(batch)? else {
                        continue;
                    };
                    self.valve_gate()?;
                    sheet.seeds
                }
                "single" => break,
                "print" => {
                    self.retest()?;
                    feedback = match self.print_seed_series(indices) {
                        Ok((path, note)) => {
                            let mut text = format!(
                                "Private print sheet: {}. Open locally and print before leaving this check. The sitting removes its file when you leave. The pages can contain every seed. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists.",
                                path.display()
                            );
                            if let Some(note) = note {
                                text.push(' ');
                                text.push_str(&note);
                            }
                            // W1T §T19.11 item 7: a re-print keeps the marks.
                            let marks = pages.get_or_insert_with(|| vec![false; indices.len()]);
                            self.hand_out(indices, marks, &text)?;
                            printed.clone_from(&text);
                            text
                        }
                        Err(reason) => reason,
                    };
                    continue;
                }
                "hand" if pages.is_some() => {
                    let marks = pages.as_mut().expect("a print");
                    self.hand_out(indices, marks, &printed)?;
                    continue;
                }
                "view" => {
                    for &i in indices {
                        self.retest()?;
                        let label = self.plate_label(i);
                        let e = &self.made[self.plates[i].key].entropy;
                        let text = Zeroizing::new(
                            mr_codec::root::entropy_plate_string(e).expect("session seed"),
                        );
                        let words = Seed::from_entropy(SeedLanguage::English, e, "")
                            .expect("session seed")
                            .words_text();
                        self.ui
                            .named(&label, "Enter advances to the next seed backup.");
                        let shown = self.ui.seed_wait(&label, &text, &words, e);
                        self.out(shown)?;
                    }
                    continue;
                }
                "photo" | "camera" => match self.read_sheet(
                    input.trim() == "camera",
                    &mut selected_camera,
                    &preview_status(matched.len(), indices.len(), &feedback),
                )? {
                    Ok(sheet) if sheet.has_creator_parts() => {
                        selected_camera = None;
                        feedback = "This is a creator recovery sheet. Check the entire frame from the creator sheet screen after the wallet check. Read each physical seed backup here.".into();
                        continue;
                    }
                    Ok(sheet) => {
                        warn = input.trim() == "photo";
                        photo_given |= warn;
                        self.valve_gate()?;
                        feedback = format!(
                            "Read {} distinct QR payloads · {} distinct seed records.",
                            sheet.symbols,
                            sheet.seeds.len()
                        );
                        // An `ms1` that does not read, damaged or of another
                        // release, is none of these seeds: it counts as an
                        // unrecognized record. The text of another release
                        // stays in the feedback.
                        unrecognized = sheet.unrecognized + sheet.unreadable_ms1();
                        for text in sheet.unread_ms1_all() {
                            if !feedback.contains(&text) {
                                feedback.push(' ');
                                feedback.push_str(&text);
                            }
                            saw_unread.insert(text);
                        }
                        // The same for an `mr1` or `mk1` that does not read.
                        for fault in sheet.unread_public() {
                            unrecognized += 1;
                            if let Some(text) = fault {
                                if !feedback.contains(&text) {
                                    feedback.push(' ');
                                    feedback.push_str(&text);
                                }
                                saw_unread.insert(text);
                            }
                        }
                        self.say(&feedback);
                        sheet.seeds
                    }
                    Err(message) if crate::sheet::probe_refusal(message, false).is_some() => {
                        // Default mode, the probe refused (ST-HARD-16): that read alone is refused.
                        feedback = crate::sheet::probe_refusal(message, false).unwrap_or_default();
                        continue;
                    }
                    Err(message) => {
                        feedback = message.into();
                        if input.trim() == "photo" && message != PHOTO_CANCELED {
                            photo_given = true;
                            feedback.push(' ');
                            feedback.push_str(ST_SS_02);
                        }
                        continue;
                    }
                },
                _ => match crate::brought::parse(&input) {
                    Ok(seed) => {
                        feedback.clear();
                        vec![seed]
                    }
                    Err(r @ crate::brought::Refusal::Unread(_)) => {
                        feedback = r.text();
                        continue;
                    }
                    Err(_) => {
                        feedback = "Could not read a seed. Scan its ms1 QR or type its English words on one line.".into();
                        continue;
                    }
                },
            };
            for entropy in seeds {
                let result = match self.check_series_seed(
                    indices,
                    &mut matched,
                    pages.as_deref(),
                    &entropy,
                )? {
                    SeriesResult::Foreign => {
                        foreign += 1;
                        "No match in this sitting.".into()
                    }
                    SeriesResult::Message(text) => text,
                };
                if !feedback.is_empty() {
                    feedback.push(' ');
                }
                feedback.push_str(&result);
            }
            let extra = foreign + unrecognized > 0;
            let extra_message = format!(
                "{foreign} seed(s) outside this sitting; {unrecognized} unrecognized QR record(s). Check the extra codes on the sheet."
            );
            if extra {
                feedback.push(' ');
                feedback.push_str(&extra_message);
                if matches!(input.trim(), "photo" | "camera") {
                    saw_foreign_seed |= foreign > 0;
                    saw_unrecognized_qr |= unrecognized > 0;
                }
            }
            if warn {
                feedback.push(' ');
                feedback.push_str(ST_SS_02);
            }
            if matched.len() == indices.len() {
                if extra || saw_foreign_seed || saw_unrecognized_qr {
                    self.ui
                        .result_banner(false, "PLANNED SEEDS MATCHED · CHECK SHEET");
                    if saw_foreign_seed {
                        self.say("Sheet checks found a seed outside this sitting.");
                    }
                    if saw_unrecognized_qr {
                        self.say("Sheet checks found an unrecognized QR record.");
                    }
                    for text in &saw_unread {
                        self.say(text);
                    }
                } else {
                    self.ui.result_banner(true, "ALL SEED BACKUPS MATCHED");
                }
                if photo_given {
                    self.say(ST_SS_02);
                }
                self.say(&format!(
                    "{} of {} matched. Press Enter to continue.",
                    matched.len(),
                    indices.len()
                ));
                self.hold()?;
                break;
            }
            if selected_camera.is_some() {
                self.ui.named("Sheet check", &feedback);
                self.say(&format!(
                    "{} of {} seeds matched. Press Enter to line up the next sheet.",
                    matched.len(),
                    indices.len()
                ));
                self.hold()?;
                feedback.clear();
            }
        }
        Ok(matched)
    }

    /// ST-SS-07 … ST-SS-11: the printed pages' hand-out list; `marks` by page, Enter returns.
    fn hand_out(&mut self, indices: &[usize], marks: &mut [bool], printed: &str) -> R<()> {
        let mut note: Option<String> = None;
        loop {
            self.ui.named("Hand out the printed pages", ST_SS_07);
            self.say(printed);
            for (n, &i) in indices.iter().enumerate() {
                let mark = if marks[n] { 'x' } else { ' ' };
                let name = page_name(&self.plates[i].plate);
                self.say(&format!("[{mark}] {name}: page {}", n + 1));
            }
            self.say(ST_SS_09);
            if let Some(n) = note.take() {
                self.say(&n);
            }
            self.say(ST_SS_10);
            let a = self.ask()?;
            match a.trim() {
                "" => return Ok(()),
                t => match t.parse::<usize>() {
                    Ok(n) if (1..=marks.len()).contains(&n) => marks[n - 1] = !marks[n - 1],
                    _ => {
                        note = Some(format!(
                            "Type a page number from 1 to {}, or press Enter.",
                            marks.len()
                        ))
                    }
                },
            }
        }
    }

    fn check_series_seed(
        &mut self,
        indices: &[usize],
        matched: &mut BTreeSet<usize>,
        pages: Option<&[bool]>,
        entropy: &[u8],
    ) -> R<SeriesResult> {
        let mut candidates = indices
            .iter()
            .copied()
            .filter(|&i| self.made[self.plates[i].key].entropy.as_slice() == entropy);
        let Some(i) = candidates.next() else {
            return Ok(SeriesResult::Foreign);
        };
        if candidates.next().is_some() {
            return Ok(SeriesResult::Message("More than one backup uses those words. Type single to check those copies separately.".into()));
        }
        let label = self.plate_label(i);
        if matched.contains(&i) {
            return Ok(SeriesResult::Message(format!("Already checked · {label}")));
        }
        // ST-SS-12: a printed page is checked only after it is marked handed out.
        if let Some(marks) = pages {
            let n = indices.iter().position(|&x| x == i).expect("a roster seed");
            if !marks[n] {
                return Ok(SeriesResult::Message(format!(
                    "Page {} ({}) is not marked handed out: type hand and mark it, then scan it again.",
                    n + 1,
                    page_name(&self.plates[i].plate)
                )));
            }
        }
        self.say(&format!("Seed read · {label}"));
        let passes = self.ask_plate_passes(i)?;
        match self.compare(i, entropy, &passes) {
            Outcome::Matches => {}
            outcome => {
                // The entropy matched above, so the keys differ: name the passphrase asked
                // for (the grown key whose passphrase failed, else the plate's own seed).
                let name = match outcome {
                    Outcome::KeysDiffer(name) => name,
                    _ => self.made[self.plates[i].key].name.clone(),
                };
                return Ok(SeriesResult::Message(format!(
                    "KEY DID NOT MATCH · {label}: this backup is right, but with the passphrase typed for {name} the keys differ. Scan it again and type that passphrase exactly (Enter alone if it has none)."
                )));
            }
        }
        matched.insert(i);
        Ok(SeriesResult::Message(format!("SEED MATCHED · {label}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printable_pages_hold_two_separate_qrs_for_each_seed_and_escape_labels() {
        let mut page = Zeroizing::new(String::new());
        for bytes in [16, 32] {
            append_page(
                &mut page,
                "Seed B · hand this page only to the holder of plate <B> · do not copy",
                "seed B's plate \"SEED B: SIGNING DEVICE ONLY\"",
                "test",
                &vec![0xa5; bytes],
            )
            .unwrap();
        }
        assert_eq!(page.matches("<section>").count(), 2);
        assert_eq!(page.matches("<svg ").count(), 4);
        assert_eq!(
            page.matches("<section><p class='handout'>Seed B · hand this page only to the holder of plate &lt;B&gt; · do not copy</p><hr class='cut'><h1>").count(),
            2
        );
        assert_eq!(page.matches("viewBox='0 0 29 29'").count(), 1);
        assert_eq!(page.matches("viewBox='0 0 33 33'").count(), 1);
    }

    /// ST-SS-06: each plate kind's top line (W1T §T19.11 item 5).
    #[test]
    fn series_handout_heading_names_page_and_plate() {
        assert_eq!(
            handout_heading(&Plate::Key('A'), "SEED A: SIGNING DEVICE ONLY"),
            "Seed A · hand this page only to the holder of plate SEED A: SIGNING DEVICE ONLY · do not copy"
        );
        assert_eq!(
            handout_heading(&Plate::Root(1), "ROOT 1: OFFLINE COMPUTER ONLY"),
            "Root 1 · hand this page only to the holder of root 1's plate · do not copy"
        );
        assert_eq!(
            handout_heading(&Plate::Hot, "HOT SEED C"),
            "Phone wallet seed · hand this page only to the holder of plate HOT SEED C · do not copy"
        );
    }
}
