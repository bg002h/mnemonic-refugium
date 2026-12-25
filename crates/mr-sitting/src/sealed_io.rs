//! The steps of a sealed payload that `sit` and `kit-seed` share (kits spec 4.4 "Steel" 2;
//! spec S3 K4, K5, K7): the plates password's key, the plates file, the picotool check,
//! the load, and the erase with its read-back. The questions, screens and prompts before
//! the draw and the load stay with the caller.

use crate::net::Ui;
use crate::picotool::{self, Erase, Runner};
use crate::wipe::Ram;
use mr_codec::sitting::blob::{self, SealPlate};
use mr_codec::sitting::sealed;
use zeroize::Zeroizing;

/// The random source: fills the buffer or says why it cannot.
pub(crate) type Rng = fn(&mut [u8]) -> std::io::Result<()>;

/// The plates password's key and the salt it was made with.
pub(crate) struct PlatesKey {
    pub(crate) key: Zeroizing<[u8; 32]>,
    pub(crate) salt: [u8; 16],
}

/// ST-SH-09: words typed where the steel plate's `ms1` string is asked for.
pub(crate) const ST_SH_09: &str =
    "those are words: the steel plate holds the ms1 string, not the words; type the ms1 string";

/// The part of ST-SH-07 and ST-SH-17 that says what to look at.
const CHECK_BOARD: &str =
    "check that it is the only board plugged into this computer and that it is in BOOTSEL";

/// The salt draw and the key of `words` under it.
pub(crate) fn key(rng: Rng, words: &str) -> std::io::Result<PlatesKey> {
    let mut salt = [0u8; 16];
    rng(&mut salt)?;
    let key = sealed::plates_key(words, &salt, sealed::PLATES_ITERATIONS);
    Ok(PlatesKey { key, salt })
}

/// K4.3: the region image of `records` sealed under `key` with `iv`, for a plates
/// password of `words` words.
pub(crate) fn image(
    records: &[SealPlate],
    key: &PlatesKey,
    iv: &[u8; 12],
    words: u8,
) -> Result<Vec<u8>, String> {
    let blob = blob::seal(records, &key.key, &key.salt, iv, words).map_err(|e| e.to_string())?;
    Ok(blob::region_image(&blob))
}

/// K7.2 step 3: the plates file of `records` in the RAM folder, under a fresh iv from
/// `iv_rng`. `Ok`: the links met; `Err`: the warning (the file is wiped) and the links.
/// A `key` whose salt draw failed ends in the same warning.
pub(crate) fn steel_write(
    ram: Option<&Ram>,
    records: &[SealPlate],
    key: std::io::Result<&PlatesKey>,
    words: u8,
    iv_rng: Rng,
    practice: bool,
) -> Result<Vec<String>, (String, Vec<String>)> {
    // §T9.3: the signal texts name the plates file from here on.
    crate::wipe::register_plates();
    let made = key.and_then(|k| {
        let mut iv = [0u8; 12];
        iv_rng(&mut iv)?;
        image(records, k, &iv, words).map_err(std::io::Error::other)
    });
    let Some(ram) = ram else {
        return Err(("no RAM folder".to_owned(), Vec::new()));
    };
    match made.and_then(|bytes| ram.put("plates", &bytes)) {
        Ok(w) => Ok(w.into_iter().collect()),
        Err(e) => {
            let mut lines: Vec<String> = Vec::new();
            let links: Vec<String> = ram
                .wipe_one("plates", &mut |t| lines.push(t.to_owned()))
                .into_iter()
                .collect();
            lines.push(format!(
                "warning: the plates file could not be written ({e}): the {} was not written",
                if practice {
                    "emulator file"
                } else {
                    "SeedHammer"
                }
            ));
            Err((lines.join("\n"), links))
        }
    }
}

/// K5.1: whether picotool can be used; ST-SH-05 is said when it cannot.
pub(crate) fn check(ui: &mut dyn Ui, runner: &Runner) -> bool {
    match runner.usable() {
        Ok(()) => true,
        Err(why) => {
            ui.say(&format!(
                "picotool, the program that writes the SeedHammer, cannot be used: {why}. Install picotool 2.0 or later to write the SeedHammer from this computer"
            ));
            false
        }
    }
}

/// `picotool load` of the plates file of the RAM folder; ST-SH-07 is said when it fails.
pub(crate) fn load(ui: &mut dyn Ui, runner: &Runner, ram: Option<&Ram>) -> bool {
    let file = ram
        .map(|r| r.file_path("plates").to_string_lossy().into_owned())
        .unwrap_or_default();
    let why = match runner.load(&file, picotool::SEALED.0) {
        Ok(o) if o.ok() => return true,
        Ok(o) => o.exit_and_last(),
        Err(e) => e.to_string(),
    };
    ui.say(&format!(
        "the SeedHammer was not written ({why}): {CHECK_BOARD}"
    ));
    false
}

/// How [`erase`] ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Erased {
    /// The region reads back blank, and the line that says so was said.
    Blank,
    /// The holder typed the way out; its text was said, ST-UI-01 was not.
    Left,
    /// The end of input, or the run is marked stopping.
    Stopped,
}

/// The one-file wipe of `erase-check` (ST-LINK-01, ST-HARD-02 as base §3.5).
pub(crate) fn erase_check_wipe(ui: &mut dyn Ui, ram: Option<&Ram>) {
    let Some(ram) = ram else {
        return;
    };
    let mut said: Vec<String> = Vec::new();
    let link = ram.wipe_one("erase-check", &mut |t| said.push(t.to_owned()));
    for l in link.into_iter().chain(said) {
        ui.say(&l);
    }
}

/// K7.5: the erase of the sealed region and its read-back, until it reads back blank or
/// the holder takes the way out. `word` is `sitting` or `kit sitting`; the way out is
/// offered once `erase_failed` is set, and every failed try sets it.
pub(crate) fn erase(
    ui: &mut dyn Ui,
    runner: &Runner,
    ram: Option<&Ram>,
    word: &str,
    way_out: &str,
    erase_failed: &mut bool,
) -> Erased {
    // One screen for the erase: a failed try's text (ST-SH-17) stays above ST-SH-15.
    ui.screen();
    loop {
        let escape = if *erase_failed {
            ". If it cannot be erased (it is lost or broken, or this keeps failing), type leave the payload on the SeedHammer to go on without erasing it".to_owned()
        } else {
            format!("; the {word} cannot end before this is done")
        };
        ui.say(&format!(
            "erase the sealed payload from the SeedHammer now: connect it to this computer in BOOTSEL (unplug every other board, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go). Press Enter when it is connected{escape}"
        ));
        let a = match ui.ask() {
            // E-OS-1.3: marked stopping: what was read is dropped.
            Some(a) if !crate::valve::stopping() => a,
            _ => return Erased::Stopped,
        };
        let norm = a
            .to_ascii_lowercase()
            .split([' ', '\t'])
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if norm == "leave the payload on the seedhammer" && *erase_failed {
            // K7.9: the holder goes on without the erase; nothing is run on the device.
            ui.say(way_out);
            return Erased::Left;
        }
        if !norm.is_empty() {
            continue;
        }
        if !check(ui, runner) {
            *erase_failed = true;
            continue;
        }
        let Some(path) = ram.map(|r| r.file_path("erase-check")) else {
            continue;
        };
        erase_check_wipe(ui, ram);
        let r = picotool::erase_and_check(runner, &path);
        erase_check_wipe(ui, ram);
        match r {
            Erase::Picotool(why) => {
                ui.say(&format!(
                    "the SeedHammer was not erased ({why}): {CHECK_BOARD}"
                ));
                *erase_failed = true;
            }
            Erase::Read(d) => {
                ui.say(&format!(
                    "the SeedHammer was not erased (its region could not be read back: {d}): {CHECK_BOARD}"
                ));
                *erase_failed = true;
            }
            Erase::NotBlank(b) => {
                ui.say(&format!(
                    "the SeedHammer's sealed payload region did not read back blank ({b} of 65536 bytes are not erased): erase it again"
                ));
                *erase_failed = true;
            }
            Erase::Blank => {
                ui.say(&format!(
                    "the SeedHammer's sealed payload region is erased and reads back blank: no payload of this {word} is left on it"
                ));
                return Erased::Blank;
            }
        }
    }
}
