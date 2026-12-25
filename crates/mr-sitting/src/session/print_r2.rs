//! FIX_walk_qr3_backups_1212 W5 and W7 (§P): pages the holder prints from the sitting's RAM
//! folder on the approval `-3` route: one seed's backup (SI-7d's `P`) and the public items, one
//! page per kit and one per extra key plate (SI-7c's print question). Each page lives in the RAM
//! folder only while its viewer line is shown; Enter removes it.
use super::*;

/// The seed page's file in the RAM folder.
pub(super) const SEED_PAGE: &str = "seed-backup.html";
/// Its temporary file while it is written.
pub(super) const SEED_PAGE_TMP: &str = "seed-backup.html.tmp";
/// The public pages' file in the RAM folder.
pub(super) const PUBLIC_PAGE: &str = "public-backups.html";

/// The viewer line of one seed's page (SI-PHOTO's viewer line, unchanged).
const SEED_VIEWER: &str = "Open {path} in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy.";
/// The viewer line of the public pages.
const PUBLIC_VIEWER: &str = "Open {path} in a local offline viewer and print every page: each kit starts on a new page. Close the viewer and press Enter to remove the RAM copy.";

/// SI-7c's print question.
pub(super) const PUBLIC_Q: &str = "Print the public cards and key plates now, each kit on its own page(s) with each item's QR code? Type print to print them, or press Enter to write them by hand:";
/// The line after the public pages' viewer line.
pub(super) const PUBLIC_AFTER: &str = "The printed pages are the paper copies of the public items. Each item is read back from its page in list order: scan its QR code or type its string.";

const STYLE: &str = "@page{margin:14mm}body{font:15px system-ui;color:#000;background:white}section{break-after:page;break-inside:avoid}section:last-child{break-after:auto}h1{font-size:22px;margin:0 0 2mm}h2{font-size:16px;margin:5mm 0 1mm}.m{font-family:monospace;font-size:14px;overflow-wrap:anywhere}svg{width:48mm;height:48mm;display:block}ol{columns:4;margin:0;padding-left:8mm}";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A QR code of `payload` (byte mode, low error correction, up to version 40) as an SVG.
pub(super) fn qr_svg(page: &mut String, payload: &[u8]) -> Result<(), String> {
    use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
    use std::fmt::Write;
    let max = Version::MAX;
    let mut scratch = Zeroizing::new(vec![0; max.buffer_len()]);
    let mut output = Zeroizing::new(vec![0; max.buffer_len()]);
    scratch
        .get_mut(..payload.len())
        .ok_or("A backup is too long for a QR code.")?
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
    .map_err(|_| "Could not encode a QR code.".to_owned())?;
    let side = qr.size() + 8;
    write!(page, "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {side} {side}' shape-rendering='crispEdges'><rect width='100%' height='100%' fill='white'/><path d='").expect("String write");
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                write!(page, "M{} {}h1v1h-1z", x + 4, y + 4).expect("String write");
            }
        }
    }
    page.push_str("'/></svg>");
    Ok(())
}

/// One seed's page: its title, the plan, its words, its ms1 string in groups of 4 (10 to a line),
/// an ms1 QR, a CompactSeedQR, and the secret line. No person's name.
pub(super) fn seed_page(
    title: &str,
    plan: &str,
    words: &str,
    ms1: &str,
    entropy: &[u8],
) -> Result<Zeroizing<String>, String> {
    let mut page = Zeroizing::new(String::with_capacity(65536));
    let n = if entropy.len() == 16 { 12 } else { 24 };
    page.push_str("<!doctype html><meta charset='utf-8'><title>Private seed backup</title><style>");
    page.push_str(STYLE);
    page.push_str("</style><section><h1>");
    page.push_str(&esc(title));
    page.push_str("</h1><p>Private seed backup · plan ");
    page.push_str(&esc(plan));
    page.push_str("</p><h2>Words</h2><ol class='m'>");
    for w in words.split_whitespace() {
        page.push_str("<li>");
        page.push_str(w);
        page.push_str("</li>");
    }
    page.push_str("</ol><h2>ms1</h2><p class='m'>");
    let groups: Vec<&str> = ms1
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    for (k, row) in groups.chunks(10).enumerate() {
        if k > 0 {
            page.push_str("<br>");
        }
        for (i, group) in row.iter().enumerate() {
            if i != 0 {
                page.push(' ');
            }
            page.push_str(group);
        }
    }
    page.push_str("</p><h2>Scan in mr-sitting · ms1</h2>");
    qr_svg(&mut page, ms1.as_bytes())?;
    page.push_str(&format!(
        "<h2>CompactSeedQR · {n} words</h2><p>Scan with hex output, or enter raw{n} before a binary scan.</p>"
    ));
    qr_svg(&mut page, entropy)?;
    page.push_str(
        "<p><b>Secret: anyone who reads this page can restore this seed.</b></p></section>",
    );
    Ok(page)
}

/// The public pages: one section per kit, in `kits` order, then one section per extra mk1 plate in
/// `extras` order (label, value, the letter of the seed whose plate it is stored with; BW SI-7c);
/// each item its label, a QR code of its value (the strings as stored, one space between them) and
/// each string on its own line.
pub(super) fn public_pages(
    kits: &[(String, Vec<(String, String)>)],
    extras: &[(String, String, char)],
) -> Result<Zeroizing<String>, String> {
    let mut page = Zeroizing::new(String::with_capacity(65536));
    page.push_str("<!doctype html><meta charset='utf-8'><title>Public backups</title><style>");
    page.push_str(STYLE);
    page.push_str("</style>");
    for (kit, items) in kits {
        page.push_str("<section><h1>");
        page.push_str(&esc(kit));
        page.push_str("</h1><p>Public backups: no seed is on this page. Each code holds the text printed under it.</p>");
        for (label, value) in items {
            page.push_str("<h2>");
            page.push_str(&esc(label));
            page.push_str("</h2>");
            qr_svg(&mut page, value.as_bytes())?;
            page.push_str("<p class='m'>");
            let lines: Vec<String> = value.split_whitespace().map(esc).collect();
            page.push_str(&lines.join("<br>"));
            page.push_str("</p>");
        }
        page.push_str("</section>");
    }
    for (label, value, home) in extras {
        page.push_str("<section><h1>Extra key plate</h1><p>Store it with seed ");
        page.push(*home);
        page.push_str("'s plate, never with its own seed's.</p><p>Public backups: no seed is on this page. Each code holds the text printed under it.</p><h2>");
        page.push_str(&esc(label));
        page.push_str("</h2>");
        qr_svg(&mut page, value.as_bytes())?;
        page.push_str("<p class='m'>");
        let lines: Vec<String> = value.split_whitespace().map(esc).collect();
        page.push_str(&lines.join("<br>"));
        page.push_str("</p></section>");
    }
    Ok(page)
}

impl Session<'_, '_> {
    /// Write `page` to `file` in the RAM folder, show `viewer` (`{path}`) on the screen `screen`
    /// and `notes`, hold, then remove `file` and its `.tmp`. Whether the page was made (false:
    /// "Printing unavailable"). Never sets `seed_sheet_written` (one seed, or no seed).
    pub(super) fn print_page(
        &mut self,
        file: &str,
        screen: &str,
        page: Result<Zeroizing<String>, String>,
        viewer: &str,
        notes: &[String],
    ) -> R<bool> {
        self.retest()?;
        self.valve_gate()?;
        let result = (|| {
            let ram = self
                .ram
                .as_ref()
                .ok_or_else(|| "Printing needs the sitting's RAM-only folder.".to_owned())?;
            let page = page?;
            if let Some(warning) = ram
                .wipe_one_err(file)
                .map_err(|_| "Could not remove an earlier page to print.".to_owned())?
            {
                return Err(warning);
            }
            let note = ram
                .put(file, page.as_bytes())
                .map_err(|_| "Could not write the page to print.".to_owned())?;
            Ok((ram.file_path(file), note))
        })();
        let mut made = false;
        let wait = match result {
            Ok((path, note)) => {
                made = true;
                self.ui.named(
                    screen,
                    &viewer.replace("{path}", &path.display().to_string()),
                );
                for n in notes {
                    self.say(n);
                }
                if let Some(w) = note {
                    self.say(&w);
                }
                self.hold()
            }
            Err(message) => {
                self.ui.named("Printing unavailable", &message);
                self.hold()
            }
        };
        if let Some(ram) = &self.ram {
            let mut warnings = Vec::new();
            let tmp = format!("{file}.tmp");
            for f in [file, tmp.as_str()] {
                if let Some(l) = ram.wipe_one(f, &mut |s| warnings.push(s.to_owned())) {
                    warnings.push(l);
                }
            }
            for w in warnings {
                self.say(&w);
            }
        }
        wait.map(|()| made)
    }

    /// W5: plate `i`'s page (SI-7d's `P`).
    pub(super) fn print_seed_page(&mut self, i: usize) -> R<bool> {
        let m = &self.made[self.plates[i].key];
        let title = self.plates[i].title.clone();
        let words = Seed::from_entropy(SeedLanguage::English, &m.entropy, "")
            .expect("a seed")
            .words_text();
        let ms1 = Zeroizing::new(
            mr_codec::root::entropy_plate_string(&m.entropy).expect("an entropy plate string"),
        );
        let page = seed_page(&title, &self.inp.plan.plan_id, &words, &ms1, &m.entropy);
        let note = format!(
            "This page is a copy of {title}: anyone who reads it can restore this seed. The viewer and the printer's own memory can keep a copy: use a printer that is not shared and not on a network. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists. Show the page to no one, and do not photograph it."
        );
        let made = self.print_page(SEED_PAGE, "Print this backup", page, SEED_VIEWER, &[note])?;
        self.seed_page_printed |= made;
        Ok(made)
    }

    /// W7: the public items `publics` (indexes into `r2_items`), one section per kit in first-seen order, then one per extra key plate.
    pub(super) fn print_public_pages(&mut self, publics: &[usize]) -> R<bool> {
        let mut kits: Vec<(String, Vec<(String, String)>)> = Vec::new();
        let mut extras: Vec<(String, String, char)> = Vec::new();
        for &k in publics {
            let t = &self.r2_items[k];
            if t.kit == "Extra plates" {
                let home = self.r2_extra_home(&t.label).unwrap_or('?');
                extras.push((t.label.clone(), t.value.clone(), home));
                continue;
            }
            match kits.iter_mut().find(|(n, _)| *n == t.kit) {
                Some((_, v)) => v.push((t.label.clone(), t.value.clone())),
                None => kits.push((t.kit.clone(), vec![(t.label.clone(), t.value.clone())])),
            }
        }
        let page = public_pages(&kits, &extras);
        self.print_page(
            PUBLIC_PAGE,
            "Print the public backups",
            page,
            PUBLIC_VIEWER,
            &[],
        )
    }
}

#[cfg(test)]
#[test]
fn seed_page_groups_without_an_intermediate_join() {
    let page = seed_page(
        "test",
        "plan",
        "test",
        "12345678901234567890123456789012345678901234",
        &[0; 16],
    )
    .unwrap();
    assert!(page.contains("1234 5678 9012 3456 7890 1234 5678 9012 3456 7890<br>1234"));
}
