//! Read back a creator recovery sheet in one capture. Physical plate checks and
//! the kit holder's independent confirmation have their own evidence.
use super::*;
use crate::sheet::Sheet;

impl Session<'_, '_> {
    pub(super) fn verify_holder_capture(
        &mut self,
        action: crate::tui::recovery_sheet::Action,
        expected: &[String],
    ) -> R<()> {
        use crate::net::ScanScope;
        use crate::tui::recovery_sheet::Action;
        self.retest()?;
        self.valve_gate()?;
        let frame = if action == Action::Scan {
            let input = self.ui.scan_batch(ScanScope::Holder);
            let Some(frame) = self.out(input)? else {
                return Ok(());
            };
            frame
        } else {
            let photo = if action == Action::Camera {
                self.read_sheet(true, &mut None, "Capture the selected holder kit.")?
            } else {
                self.ui.named(
                    "Verify holder kit",
                    "Enter the JPEG or PNG path. Leave blank to return. Reading a photo can take up to a minute.",
                );
                let path = self.ask()?;
                if path.trim().is_empty() {
                    return Ok(());
                }
                match crate::sheet::photo(Path::new(path.trim())) {
                    Ok(photo) => photo.read_after(|| self.valve_gate())?,
                    Err(e) => Err(e),
                }
            };
            let frame = match photo {
                Ok(s) => s.resolve_photo(),
                Err(e) => {
                    // A refused probe (default mode) is ST-HARD-17; then what this leg does for
                    // any photo it cannot decode (E-SIT-71).
                    let text = crate::sheet::probe_refusal(e, true).unwrap_or_else(|| e.to_owned());
                    self.say(&text);
                    return self.hold();
                }
            };
            if frame.needs_more() {
                let input = self.ui.complete_scan(ScanScope::Holder, &frame);
                let Some(frame) = self.out(input)? else {
                    return Ok(());
                };
                frame
            } else {
                frame
            }
        };
        let result = if frame.matches_creator_parts(expected) {
            let network = self.inp.network.parse().map_err(|_| Stop)?;
            frame
                .creator_manifest()
                .and_then(|s| {
                    serde_json::from_str(&s).map_err(|_| "Invalid holder metadata.".to_owned())
                })
                .and_then(|m| {
                    crate::holder_restore::verify(&m, &frame, network, |label| {
                        if self.no_passphrase(label) {
                            return Ok(Zeroizing::new(String::new()));
                        }
                        self.say(&format!(
                            "Type the passphrase for {label} (empty for none; hidden)."
                        ));
                        self.ask_hidden().map_err(|_| "Input cancelled.".to_owned())
                    })
                })
        } else {
            Err("This backup does not match the selected participant and kit.".to_owned())
        };
        match result {
            Ok((_, detail)) => {
                self.ui.result_banner(true, "HOLDER KIT VERIFIED");
                self.say(&detail);
            }
            Err(e) => {
                self.ui.result_banner(false, "HOLDER KIT NOT VERIFIED");
                self.say(&e);
            }
        }
        self.hold()
    }

    pub(super) fn verify_creator_capture(&mut self, camera: bool) -> R<()> {
        let image = if camera {
            self.read_sheet(true, &mut None, "Capture the entire creator sheet.")?
        } else {
            self.retest()?;
            self.valve_gate()?;
            self.ui.named(
                "Verify creator recovery sheet",
                "Enter the JPEG or PNG path. Use the full frame or the first page. You can add more photos. The image contains the signing material for this sitting. Leave blank to return. Reading a photo can take up to a minute.",
            );
            self.ui.task_heading("Verify the creator photo");
            let path = self.ask()?;
            if path.trim().is_empty() {
                return Ok(());
            }
            match crate::sheet::photo(Path::new(path.trim())) {
                Ok(photo) => photo.read_after(|| self.valve_gate())?,
                Err(e) => Err(e),
            }
        };
        match image.map(Sheet::resolve_photo) {
            Ok(photo) if photo.needs_more() => {
                let scan = self
                    .ui
                    .complete_scan(crate::net::ScanScope::Creator, &photo);
                if let Some(sheet) = self.out(scan)? {
                    self.finish_creator_readback(Ok(sheet))
                } else {
                    Ok(())
                }
            }
            other => self.finish_creator_readback(other),
        }
    }

    pub(super) fn verify_creator_scan(&mut self) -> R<()> {
        self.retest()?;
        self.valve_gate()?;
        let scanned = self.ui.scan_batch(crate::net::ScanScope::Creator);
        let Some(sheet) = self.out(scanned)? else {
            return Ok(());
        };
        self.finish_creator_readback(Ok(sheet))
    }

    fn finish_creator_readback(&mut self, image: Result<Sheet, &str>) -> R<()> {
        let mut image = image;
        let result = loop {
            let frame = match image {
                Ok(f) => f,
                Err(reason) => {
                    break Err(crate::sheet::probe_refusal(reason, true)
                        .unwrap_or_else(|| reason.to_owned()));
                }
            };
            self.valve_gate()?;
            let result = self.verify_creator_photo(&frame)?;
            if let Err(reason) = &result {
                if frame.native() {
                    self.ui.result_banner(false, "CREATOR SHEET NOT VERIFIED");
                    self.say(reason);
                    self.say("Type add to keep these scans and add or edit records. Enter returns to the sheet.");
                    if self.ask()?.trim() != "add" {
                        return Ok(());
                    }
                    self.valve_gate()?;
                    let next = self
                        .ui
                        .complete_scan(crate::net::ScanScope::Creator, &frame);
                    let Some(next) = self.out(next)? else {
                        return Ok(());
                    };
                    image = Ok(next);
                    continue;
                }
            }
            break result;
        };
        match result {
            Ok(()) => {
                self.creator_sheet_verified = true;
                let receipt = self.publish_creator_receipt();
                self.ui.result_banner(true, "CREATOR SHEET VERIFIED");
                self.say("All recovery records matched the minted wallet. The scanned seeds and the passphrases you entered reproduced this sitting’s keys.");
                if let Some(packet) = &self.finalized {
                    self.say(&format!(
                        "Result check for the desktop: {}",
                        crate::offline::result_check(packet)
                    ));
                }
                if let Some(i8) = &self.passed_i8 {
                    if !i8.records.is_empty() {
                        self.say(&format!(
                            "External signing seats {} require separate private backups.",
                            i8.records
                                .iter()
                                .filter_map(|r| r.split_once('=').map(|p| p.0))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                }
                if let Err(reason) = receipt {
                    self.say(&format!("Automatic transfer of the public verification receipt was unavailable. {reason}"));
                }
            }
            Err(reason) => {
                self.ui.result_banner(false, "CREATOR SHEET NOT VERIFIED");
                self.say(&reason);
            }
        }
        self.hold()
    }

    pub(super) fn verify_creator_photo(&mut self, photo: &Sheet) -> R<Result<(), String>> {
        if let Some(text) = photo.unread_ms1() {
            return Ok(Err(text));
        }
        if photo.native() {
            let expected = match self.creator_sheet() {
                Ok(v) => v,
                Err(e) => return Ok(Err(e)),
            };
            // A creator receipt also acknowledges each local private backup originally issued.
            let names: Vec<_> = expected
                .seeds
                .iter()
                .filter(|(i, _)| {
                    // The root holder’s own grown seed has no separate steel plate.
                    // Native restore must independently regrow and match every local seat.
                    !self.plates.iter().any(|p| {
                        p.key == *i
                            && p.show_only
                            && matches!(self.made[*i].kind, Kind::Grown { .. })
                    })
                })
                .filter(|(_, code)| {
                    !photo.seeds.iter().any(|e| {
                        mr_codec::root::entropy_plate_string(e)
                            .ok()
                            .map(Zeroizing::new)
                            .is_some_and(|s| s.as_str() == code.as_str())
                    })
                })
                .map(|(i, _)| match self.made[*i].kind {
                    Kind::Root { number, .. } => format!("root {number}"),
                    Kind::Hot { .. } => "phone seed".to_owned(),
                    _ => format!("key {}", self.made[*i].letter),
                })
                .collect();
            if !names.is_empty() {
                return Ok(Err(format!(
                    "Still needed for this sitting’s backup verification: {}. Add the missing scans.",
                    names.join(", ")
                )));
            }
            if photo.seeds.iter().any(|seed| {
                !expected
                    .seeds
                    .iter()
                    .any(|(i, _)| self.made[*i].entropy.as_slice() == seed.as_slice())
            }) {
                return Ok(Err("The scan includes a seed outside this sitting.".into()));
            }
            let external: std::collections::BTreeSet<u8> = self
                .passed_i8
                .as_ref()
                .map(|wallet| {
                    wallet
                        .records
                        .iter()
                        .filter_map(|r| r.strip_prefix('@')?.split_once('=')?.0.parse().ok())
                        .collect()
                })
                .unwrap_or_default();
            let reference = match self.creator_wallet_records() {
                Ok(v) => v,
                Err(e) => return Ok(Err(e)),
            };
            let network = self.inp.network.parse().map_err(|_| Stop)?;
            let mut stopped = false;
            let recovered = crate::native_restore::recover(photo, network, |p| {
                use crate::native_restore::Prompt;
                match p {
                    Prompt::Password(label) if self.no_passphrase(&label) => {
                        return Ok(Zeroizing::new(String::new()));
                    }
                    Prompt::Password(label) => {
                        self.ui.task_heading("Verify the seed passphrase");
                        self.say(&format!(
                            "Type the passphrase for {label} (empty for none; hidden)."
                        ));
                    }
                    Prompt::SeatCheck { seat, set } => {
                        self.ui.task_heading("Verify a public signing key");
                        self.say(&format!("Scan the independently confirmed seat check for @{seat} of set {set} from the holder or kit notes."));
                    }
                }
                self.ask_hidden().map_err(|_| {
                    stopped = true;
                    "Input cancelled.".to_string()
                })
            });
            if stopped {
                return Err(Stop);
            }
            let result =
                recovered.and_then(|wallet| bind_to_minted(&wallet, &external, &reference));
            return Ok(result);
        }
        let manifest = match photo.creator_manifest() {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(_) => return Ok(Err("Invalid creator sheet manifest.".into())),
            },
            Err(message) => return Ok(Err(message)),
        };
        let expected = match self.creator_sheet() {
            Ok(sheet) => sheet,
            Err(reason) => return Ok(Err(reason)),
        };
        if !photo.matches_creator_parts(&expected.metadata) {
            return Ok(Err(
                "The recovery metadata differs from this minted wallet.".into(),
            ));
        }
        let mut stopped = false;
        let result = crate::creator_verify::verify(&manifest, photo, |label| {
            if self.no_passphrase(label) {
                return Ok(Zeroizing::new(String::new()));
            }
            self.ui.task_heading("Verify the seed passphrase");
            self.say(&format!(
                "Type the passphrase for {label} (empty for none; hidden)."
            ));
            self.ask_hidden().map_err(|_| {
                stopped = true;
                "Passphrase entry ended.".to_owned()
            })
        });
        if stopped { Err(Stop) } else { Ok(result) }
    }
}

/// The native readback's last two checks: every seat not recovered from a seed is an external
/// seat of the approved wallet, and the recovered card and seat keys are the minted wallet's.
pub(super) fn bind_to_minted(
    wallet: &crate::native_restore::Recovered,
    external: &std::collections::BTreeSet<u8>,
    reference: &[String],
) -> Result<(), String> {
    if !wallet.covers_local_seats(external) {
        return Err("A locally issued signing key was not reproduced. Creator verification remains pending.".into());
    }
    if crate::native_restore::same_wallet(&wallet.records, reference)? {
        Ok(())
    } else {
        Err("The recovered card or seat keys differ from the minted wallet.".into())
    }
}
