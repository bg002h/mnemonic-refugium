//! MR-1 group E: SI-PHOTO, the optional creator recovery sheet of the approval `-3` route (spec
//! SI-PHOTO, DS-19). It runs after every backup is read back, only when the skip was not taken.
use super::*;

/// SI-PHOTO's question (spec lines 336-348).
pub(super) const SI_PHOTO_Q: &str = "Every backup has been read back. Also make the recovery sheet, one printed page with every seed of this sitting? It is an extra copy only, never a backup by itself: anyone who has it can spend from every refuge, whatever the number of keys a path needs, and can spend as the heirs too. The photo taken to check it is a copy of every seed on it: delete that photo after the check from the phone or camera that took it, from that phone's recently deleted album and cloud photo backup, from the drive and from any computer that copied it. Type sheet to make it, or press Enter for no:";

/// The viewer line of SI-PHOTO (the legacy line without the photo clause).
const SI_PHOTO_VIEWER: &str = "Open {path} in a local offline viewer and print one page. Close the viewer and press Enter to remove the RAM copy. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists.";

/// After a failed read-back.
pub(super) const SI_PHOTO_FAILED: &str = "The sheet did not read back. Type a to try again, or drop to keep no sheet (delete it as above):";

impl Session<'_, '_> {
    /// SI-PHOTO. Enter is no; `sheet` makes the page and reads a photo of it back. The kept sheet is
    /// the printed page only (R-10); `creator_sheet_verified` is true only after a read-back passed.
    pub(super) fn photo_r2(&mut self) -> R<()> {
        // W9 (SI-PHOTO erratum, ST-HARD-18): offer the photo check only if it fits in locked memory.
        // W7 skip: the "every backup" sentences name the exception.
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
        let q = SI_PHOTO_Q.replacen(
            "Every backup has been read back.",
            &format!("Every backup has been read back{except}."),
            1,
        );
        loop {
            self.say(&q);
            match self.ask()?.trim().to_ascii_lowercase().as_str() {
                "" => return Ok(()),
                "sheet" => break,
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
            let title = "Creator recovery sheet | ALL HOLDERS' SECRETS";
            let printed = {
                let tiles = self.sheet_tiles(&sheet);
                self.print_recovery_with(title, &tiles, SI_PHOTO_VIEWER)?
            };
            drop(sheet);
            if !printed {
                return Ok(());
            }
            self.verify_creator_capture(false)?;
            if self.creator_sheet_verified {
                return Ok(());
            }
            loop {
                self.say(SI_PHOTO_FAILED);
                match self.ask()?.trim().to_ascii_lowercase().as_str() {
                    "a" => break,
                    "drop" => return Ok(()),
                    _ => {}
                }
            }
        }
    }
}
