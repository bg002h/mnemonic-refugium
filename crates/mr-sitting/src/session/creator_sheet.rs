//! The creator's complete image is assembled only from the live sitting and the
//! wallet that passed its closing check. Passwords are entered again at readback.
use super::*;
use crate::tui::recovery_sheet::{Action, Tile};
use serde_json::{Value, json};

pub(super) struct RecoverySheet {
    pub(super) metadata: Vec<String>,
    public: Vec<(String, String)>,
    /// Index into made and the canonical seed QR.
    pub(super) seeds: Vec<(usize, Zeroizing<String>)>,
}

const CHUNK: usize = 512;
const PRINT: &str = "creator-recovery.html";

/// Use ASCII JSON for byte-exact chunk boundaries, including Unicode person tokens.
fn parts(value: &Value) -> Result<Vec<String>, String> {
    let text =
        serde_json::to_string(value).map_err(|_| "Could not encode the recovery records.")?;
    let mut ascii = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            ascii.push(c);
        } else {
            use std::fmt::Write;
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(ascii, "\\u{unit:04x}").expect("String write");
            }
        }
    }
    let text = ascii;
    if text.len() > 512 * CHUNK {
        return Err("Recovery metadata exceeds the supported sheet format.".into());
    }
    let digest = sha256_hex(text.as_bytes());
    let n = text.len().div_ceil(CHUNK);
    Ok(text
        .as_bytes()
        .chunks(CHUNK)
        .enumerate()
        .map(|(i, s)| {
            format!(
                "refugium-sheet-v1 {digest} {}/{n}\n{}",
                i + 1,
                std::str::from_utf8(s).expect("ASCII")
            )
        })
        .collect())
}

fn slot(m: &Made) -> String {
    match m.kind {
        Kind::Root { number, .. } => format!("root {number}"),
        Kind::Hot { .. } => "hot".into(),
        _ => format!("key {}", m.letter),
    }
}

impl Session<'_, '_> {
    /// Whether the seed a sheet's reader names `label` is one of this sitting for which the
    /// owner-heir route set no passphrase, so that none is asked. The labels are a sheet's slot
    /// (`root 1`, `key C`) and `native_restore`'s two forms.
    pub(super) fn no_passphrase(&self, label: &str) -> bool {
        self.moh()
            && self.made.iter().any(|m| {
                !m.asks
                    && (label == slot(m)
                        || label == format!("root-grown key {}", m.letter)
                        || label.ends_with(&format!("(letter {})", m.letter)))
            })
    }

    /// Old plans may omit public-only seats entirely from I1. A gap already
    /// proves that some private material is outside this sitting. The minted
    /// card later determines whether any trailing seats were also omitted.
    fn private_seat_count(&self) -> Option<usize> {
        if !self.inp.plan.records.is_empty() {
            return None;
        }
        let mut seats = self
            .made
            .iter()
            .flat_map(|m| m.records.iter().map(|r| r.seat))
            .collect::<std::collections::BTreeSet<_>>();
        if self.made.iter().any(|m| matches!(m.kind, Kind::Hot { .. })) {
            if let Some(seat) = self.inp.plan.hot.as_ref().and_then(|h| h.seat.as_ref()) {
                seats.insert(seat.seat);
            }
        }
        (!seats.is_empty() && seats.iter().copied().eq(0..seats.len() as u32))
            .then_some(seats.len())
    }

    /// The wallet card exists only after mint. Waiting for that card makes a
    /// single creator photo possible without claiming any individual plate
    /// was already checked.
    pub(super) fn defer_creator_checks(&mut self) -> R<bool> {
        if !self.ui.recovery_sheet_supported()
            || self.is_practice()
            || self.written
            || self.plates.is_empty()
            || (self.offline.is_none() && self.private_seat_count().is_none())
            || self.inp.closing_in.is_none()
            || self.inp.closing_out.is_none()
        {
            return Ok(false);
        }
        if self.offline.is_some() {
            return Ok(true);
        }
        loop {
            self.ui.named("Seed backups", "Enter to continue to mint and check one creator photo afterwards. The photo includes every seed present in this sitting. External signers keep their own seeds. Type individual to check each backup now, or view for a seed-only preview. Keep this sitting open until after mint.");
            match self.ask()?.trim().to_ascii_lowercase().as_str() {
                "" => return Ok(true),
                "individual" => return Ok(false),
                "view" => self.creator_recovery_view(false)?,
                _ => self.say("Press Enter, or type individual or view."),
            }
        }
    }

    pub(super) fn creator_sheet(&self) -> Result<RecoverySheet, String> {
        let records = self.creator_wallet_records()?;
        if self.offline.is_none()
            && self.private_seat_count()
                != Some(records.iter().filter(|r| r.starts_with('@')).count())
        {
            return Err("The minted wallet contains a seat whose seed was never entered in this sitting. Its private backup must be recovered separately. This sitting cannot produce a complete creator sheet.".into());
        }
        self.recovery_sheet("creator", &records, None)
    }

    fn recovery_sheet(
        &self,
        scope: &str,
        records: &[String],
        owner: Option<(&str, &str)>,
    ) -> Result<RecoverySheet, String> {
        let mut manifest = Vec::new();
        let mut seeds = Vec::new();
        let mut seed_ids = std::collections::BTreeSet::new();
        for (i, m) in self.made.iter().enumerate() {
            if let Some((person, role)) = owner {
                let assigned = if matches!(m.kind, Kind::Hot { .. }) {
                    m.person == person && self.holder_has_hot(person, role)
                } else if m.person == person && m.role == role {
                    true
                } else {
                    // I1 gives the creator's emergency signing seed a separate
                    // person token. Its letter must also be in this minted kit.
                    !matches!(m.kind, Kind::Root { .. })
                        && role == "creator"
                        && m.role == role
                        && m.person == format!("{person}-emergency")
                        && self.holder_has_emergency(person, role, m.letter)
                };
                if !assigned {
                    continue;
                }
            }
            let mut record = Zeroizing::new(
                mr_codec::root::entropy_plate_string(&m.entropy)
                    .map_err(|_| "A seed cannot be encoded as an ms1 record.")?,
            );
            record.retain(|c| !c.is_ascii_whitespace());
            record.make_ascii_lowercase();
            let id = sha256_hex(record.as_bytes());
            if !seed_ids.insert(id.clone()) {
                return Err("Two seed slots contain the same entropy. The photo cannot independently distinguish their seed records.".into());
            }
            let (parent, index) = match m.kind {
                Kind::Grown { root, index } => (Some(slot(&self.made[root])), Some(index)),
                Kind::Hot { parent, index, .. } => (Some(slot(&self.made[parent])), Some(index)),
                _ => (None, None),
            };
            let keys: Vec<String> = m
                .records
                .iter()
                .map(|r| format!("@{}=[{}/{}]{}", r.seat, r.fingerprint, r.path, r.xpub))
                .collect();
            let hot_keys = if matches!(m.kind, Kind::Hot { .. }) {
                self.hot_block(&|_| false)
                    .ok_or("Cannot identify the phone wallet's keys.")?
                    .keys
            } else {
                Vec::new()
            };
            manifest.push(json!({
                "slot":slot(m),"person":m.person,"role":m.role,"letter":m.letter,
                "fingerprint": if matches!(m.kind,Kind::Root{..}) { None } else { Some(&m.fingerprint) },
                "ms1_sha256":id,"parent":parent,"index":index,
                "words":m.entropy.len()*3/4,"asks_passphrase":m.asks || !matches!(m.kind, Kind::Grown { .. } | Kind::Hot { .. }),
                "records":keys,"hot_keys":hot_keys,
            }));
            seeds.push((i, record));
        }
        if seeds.is_empty() && owner.is_none() {
            return Err("There are no seed records in this sitting.".into());
        }
        let mut manifest = json!({
            "scope":scope,"network":self.inp.network,"plan_id":self.inp.plan.plan_id,
            "seeds":manifest,"public_records":records,
        });
        if scope == "creator" && self.offline.is_some() {
            let packet = self
                .finalized
                .as_ref()
                .ok_or("Missing finalized wallet identity.")?;
            manifest["public_result_sha256"] = json!(sha256_hex(packet.to_string().as_bytes()));
            let mut external: Vec<u32> = self
                .passed_i8
                .as_ref()
                .ok_or("Missing finalized wallet.")?
                .records
                .iter()
                .map(|r| {
                    r.strip_prefix('@')
                        .and_then(|s| s.split_once('='))
                        .and_then(|(i, _)| i.parse().ok())
                        .ok_or("Invalid external seat.")
                })
                .collect::<Result<_, _>>()?;
            external.sort_unstable();
            external.dedup();
            if !external.is_empty() {
                manifest["scope"] = json!("creator-with-external");
                manifest["external_seats"] = json!(external);
            }
        }
        if let Some((person, role)) = owner {
            manifest["holder"] = json!({"person":person,"role":role});
        }
        let metadata = parts(&manifest)?;
        let public = crate::sheet::public_codes(&manifest)?;
        Ok(RecoverySheet {
            seeds,
            metadata,
            public,
        })
    }

    pub(super) fn sheet_tiles<'a>(&self, sheet: &'a RecoverySheet) -> Vec<Tile<'a>> {
        let mut tiles = Vec::new();
        for (i, record) in &sheet.seeds {
            tiles.push(Tile {
                label: if let Some(a) = &self.offline {
                    let m = &self.made[*i];
                    format!("{} · {} ({})", slot(m), a.name(&m.person), m.role)
                } else {
                    slot(&self.made[*i])
                },
                text: record,
            });
        }
        for (label, text) in &sheet.public {
            tiles.push(Tile {
                label: label.clone(),
                text,
            });
        }
        for (i, r) in sheet.metadata.iter().enumerate() {
            tiles.push(Tile {
                label: format!("Recovery data {}/{}", i + 1, sheet.metadata.len()),
                text: r,
            });
        }
        tiles
    }

    /// RAM-only printable equivalent of the visible sheet. Its file is kept
    /// only while this prompt is open, including cancellation and navigation.
    fn print_recovery(&mut self, title: &str, tiles: &[Tile<'_>]) -> R<()> {
        self.print_recovery_with(
            title,
            tiles,
            "Open {path} in a local offline viewer. Fit the whole page on screen for a photo, or print one page. Close the viewer and press Enter to remove the RAM copy. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists.",
        )
        .map(|_| ())
    }

    /// [`Self::print_recovery`] with the viewer line (`{path}` is the RAM copy's path); whether the
    /// page was made (false: "Printing unavailable").
    pub(super) fn print_recovery_with(
        &mut self,
        title: &str,
        tiles: &[Tile<'_>],
        viewer: &str,
    ) -> R<bool> {
        self.retest()?;
        self.valve_gate()?;
        let result = (|| {
            let ram = self
                .ram
                .as_ref()
                .ok_or_else(|| "Printing needs the sitting's RAM-only folder.".to_owned())?;
            let page = crate::tui::recovery_sheet::html(title, tiles)?;
            if let Some(warning) = ram
                .wipe_one_err(PRINT)
                .map_err(|_| "Could not remove an earlier private sheet.".to_owned())?
            {
                return Err(warning);
            }
            let note = ram
                .put(PRINT, page.as_bytes())
                .map_err(|_| "Could not write the private recovery sheet.".to_owned())?;
            Ok((ram.file_path(PRINT), note))
        })();
        let mut made = false;
        let wait = match result {
            Ok((path, note)) => {
                made = true;
                self.seed_sheet_written = true;
                self.ui.named(
                    "Private recovery sheet",
                    &viewer.replace("{path}", &path.display().to_string()),
                );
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
            for file in [PRINT, "creator-recovery.html.tmp"] {
                if let Some(l) = ram.wipe_one(file, &mut |s| warnings.push(s.to_owned())) {
                    warnings.push(l);
                }
            }
            for w in warnings {
                self.say(&w);
            }
        }
        wait.map(|()| made)
    }

    /// A holder's private image is rebuilt from that holder's identity and
    /// the bound public kit. Never render the creator's image under a holder title.
    pub(super) fn creator_recovery_view(&mut self, final_wallet: bool) -> R<()> {
        if !self.ui.recovery_sheet_supported() || self.is_practice() {
            return Ok(());
        }
        let holders = if final_wallet {
            match self.holder_sheet_owners() {
                Ok(owners) if !owners.is_empty() => owners,
                _ if self.offline.is_some() => {
                    self.ui.say_final(
                        "Finalized holder kits are unavailable. Kit preparation stopped.",
                    );
                    self.ended = Some(mr_cli::exit_codes::INVALID);
                    return Err(Stop);
                }
                _ => vec![],
            }
        } else {
            Vec::new()
        };
        let next = |current| match current {
            None if !holders.is_empty() => Some(0),
            Some(n) if n + 1 < holders.len() => Some(n + 1),
            _ => None,
        };
        let mut selected = None;
        let mut native_only = false;
        loop {
            self.retest()?;
            self.valve_gate()?;
            if self.offline.is_some() && !self.creator_sheet_verified {
                selected = None;
            }
            let (sheet, title) = if let Some(n) = selected {
                let (person, role): &(String, String) = &holders[n];
                let sheet = self
                    .holder_wallet_records(person, role)
                    .and_then(|records| {
                        self.recovery_sheet("holder", &records, Some((person, role)))
                    });
                (
                    sheet,
                    format!("Holder kit: {} ({role})", self.person_name(person)),
                )
            } else if final_wallet {
                (
                    self.creator_sheet(),
                    if self.offline.is_some()
                        && self
                            .passed_i8
                            .as_ref()
                            .is_some_and(|i| !i.records.is_empty())
                    {
                        "Creator recovery sheet | EXTERNAL SIGNING KEYS HELD SEPARATELY"
                    } else {
                        "Creator recovery sheet | ALL HOLDERS' SECRETS"
                    }
                    .into(),
                )
            } else {
                (
                    self.recovery_sheet("seed-stage", &[], None),
                    "Creator seed sheet | Wallet records follow mint".into(),
                )
            };
            let sheet = match sheet {
                Ok(s) => s,
                Err(e) => {
                    if self.offline.is_some() {
                        self.ui
                            .say_final(&format!("The recovery kit could not be prepared. {e}"));
                        self.ended = Some(mr_cli::exit_codes::INVALID);
                        return Err(Stop);
                    }
                    if holders.is_empty() {
                        self.say(&format!("Recovery sheet unavailable. {e}"));
                        // The individual-backup workflow already dealt with
                        // known partial plans. There is no sheet to review.
                        if self.private_seat_count().is_some() {
                            self.hold()?;
                        }
                    } else {
                        self.ui.named(
                            "Recovery sheet unavailable",
                            &format!("{e} Type H for the next kit or Enter to continue."),
                        );
                        if self.ask()?.trim().eq_ignore_ascii_case("h") {
                            selected = next(selected);
                            continue;
                        }
                    }
                    return Ok(());
                }
            };
            let mut tiles = self.sheet_tiles(&sheet);
            let native = native_only && final_wallet && selected.is_none();
            if native {
                tiles.retain(|t| !t.text.starts_with("refugium-sheet-v1 "));
            }
            let title = if native {
                format!("{title} | Native plates")
            } else {
                title
            };

            use crate::tui::recovery_sheet::SheetMode;
            let mode = if !final_wallet {
                SheetMode::Preview
            } else if selected.is_some() {
                SheetMode::Holder
            } else if self.offline.is_some() && !self.creator_sheet_verified {
                SheetMode::CreatorRequired
            } else {
                SheetMode::CreatorVerified
            };
            let action =
                self.ui
                    .recovery_sheet(&title, &tiles, mode, final_wallet && !holders.is_empty());
            match self.out(action)? {
                Action::Close | Action::Next
                    if final_wallet && self.offline.is_some() && !self.creator_sheet_verified =>
                {
                    self.ui.named("Verify the creator recovery sheet","Read back the photo, camera image or scanned records before preparing holder kits. Press Enter to return to the sheet.");
                    self.hold()?;
                }
                Action::Close => return Ok(()),
                Action::Print => self.print_recovery(&title, &tiles)?,
                Action::Native => native_only = !native_only,
                Action::Next => {
                    let next_owner = next(selected);
                    let reveal = match next_owner {
                        Some(n) => format!("Show only the kit for {} ({}).", self.person_name(&holders[n].0), holders[n].1),
                        None => "Show the creator sheet with all recovery material held at this sitting again.".into(),
                    };
                    self.ui.named(
                        "Change recovery sheet",
                        &format!("{reveal} Type show to reveal it, or Enter to close."),
                    );
                    if self.ask()?.trim().eq_ignore_ascii_case("show") {
                        selected = next_owner;
                    } else {
                        return Ok(());
                    }
                }
                Action::Scan | Action::Photo | Action::Camera
                    if final_wallet && selected.is_some() =>
                {
                    self.verify_holder_capture(action.unwrap(), &sheet.metadata)?;
                }
                Action::Scan if final_wallet && selected.is_none() => self.verify_creator_scan()?,
                Action::Photo | Action::Camera if final_wallet && selected.is_none() => {
                    self.verify_creator_capture(action == Some(Action::Camera))?;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod review_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_holder_gets_only_their_own_seed_and_supplied_kit() {
        let plan =
            mr_codec::sitting::plan::parse(include_bytes!("../../tests/fixtures/plan-full.txt"))
                .unwrap();
        let mut ui = crate::net::LineUi;
        let mut s = Session::new(
            Inputs {
                plan: &plan,
                network: plan.network.clone(),
                plan_sha256: String::new(),
                hand_back: Path::new("unused"),
                networked: false,
                retest: None,
                runtime: None,
                closing_in: None,
                closing_out: None,
                rng: os_rng,
                start_warnings: &[],
                locked: true,
                swaps: Path::new("/proc/swaps"),
                rename: &os_rename,
                hold: None,
            },
            &mut ui,
        );
        let made = |person: &str, role: &str, letter, kind, byte| Made {
            key_ix: 0,
            brought: false,
            letter,
            person: person.into(),
            role: role.into(),
            name: "seed".into(),
            entropy: Zeroizing::new(vec![byte; 32]),
            pass: Zeroizing::new("manual-only-private-input".into()),
            fingerprint: if letter == 'A' {
                "89abcdef".into()
            } else {
                "23456789".into()
            },
            records: vec![],
            kind,
            asks: true,
            rolls: None,
        };
        s.made = vec![
            made(
                "creator",
                "creator",
                'A',
                Kind::Root {
                    number: 1,
                    children: vec![1],
                },
                1,
            ),
            made("member", "heir", 'B', Kind::Grown { root: 0, index: 19 }, 2),
            made("member", "cosigner", 'C', Kind::Own, 3),
            made("creator-emergency", "creator", 'D', Kind::Own, 4),
        ];
        let manifest = |sheet: &RecoverySheet| -> Value {
            let body: String = sheet
                .metadata
                .iter()
                .map(|s| s.split_once('\n').unwrap().1)
                .collect();
            assert!(!body.contains("manual-only-private-input"));
            assert!(!body.contains("89abcdef"));
            serde_json::from_str(&body).unwrap()
        };
        let master = s
            .recovery_sheet("creator", &["public-wallet".into()], None)
            .unwrap();
        assert_eq!(master.seeds.len(), 4);
        let creator_kit = s
            .recovery_sheet("holder", &[], Some(("creator", "creator")))
            .unwrap();
        // An untrusted token suffix by itself does not authorize the emergency seed.
        assert_eq!(
            creator_kit
                .seeds
                .iter()
                .map(|(i, _)| *i)
                .collect::<Vec<_>>(),
            vec![0]
        );
        let records = manifest(&master);
        assert_eq!(records["seeds"][1]["parent"], "root 1");
        assert_eq!(records["seeds"][1]["index"], 19);
        let heir = s
            .recovery_sheet("holder", &["heir-public".into()], Some(("member", "heir")))
            .unwrap();
        assert_eq!(heir.seeds.len(), 1);
        assert_eq!(heir.seeds[0].0, 1);
        let records = manifest(&heir);
        assert_eq!(records["seeds"][0]["slot"], "key B");
        assert_eq!(records["public_records"], json!(["heir-public"]));
        let public_only = s
            .recovery_sheet(
                "holder",
                &["executor-public".into()],
                Some(("member", "executor")),
            )
            .unwrap();
        assert!(public_only.seeds.is_empty());
        assert_eq!(
            manifest(&public_only)["holder"],
            json!({"person":"member","role":"executor"})
        );
        assert!(manifest(&master).get("holder").is_none());
        assert_eq!(
            manifest(&public_only)["public_records"],
            json!(["executor-public"])
        );
    }

    #[test]
    fn unicode_names_roundtrip_in_ascii_metadata_chunks() {
        let value = json!({"name":"🦦 Béa".repeat(140)});
        let chunks = parts(&value).unwrap();
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|s| s.is_ascii()));
        let body: String = chunks
            .iter()
            .map(|s| s.split_once('\n').unwrap().1)
            .collect();
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), value);
        assert!(chunks[0].contains(&sha256_hex(body.as_bytes())));
    }

    struct Said(Vec<String>);
    impl crate::net::Ui for Said {
        fn say(&mut self, text: &str) {
            self.0.push(text.to_owned());
        }
        fn ask(&mut self) -> Option<String> {
            Some(String::new())
        }
    }

    #[test]
    fn ms_print_purge_creator_viewer() {
        let plan =
            mr_codec::sitting::plan::parse(include_bytes!("../../tests/fixtures/plan-full.txt"))
                .unwrap();
        let d = PathBuf::from(format!("/dev/shm/mr-pp5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut ui = Said(Vec::new());
        let path;
        {
            let mut s = Session::new(
                Inputs {
                    plan: &plan,
                    network: plan.network.clone(),
                    plan_sha256: String::new(),
                    hand_back: Path::new("unused"),
                    networked: false,
                    retest: None,
                    runtime: Some(d.clone()),
                    closing_in: None,
                    closing_out: None,
                    rng: os_rng,
                    start_warnings: &[],
                    locked: true,
                    swaps: Path::new("/proc/swaps"),
                    rename: &os_rename,
                    hold: None,
                },
                &mut ui,
            );
            s.ram = Ram::create(&d).ok();
            path = s.ram.as_ref().expect("ram").file_path(PRINT);
            let tiles = [Tile {
                label: "Recovery data 1/1".into(),
                text: "public test text",
            }];
            assert!(s.print_recovery("Private recovery sheet", &tiles).is_ok());
        }
        let _ = std::fs::remove_dir_all(&d);
        let line = format!(
            "Open {} in a local offline viewer. Fit the whole page on screen for a photo, or print one page. Close the viewer and press Enter to remove the RAM copy. The print system (CUPS) keeps each printed page as a file on this computer's disk for a day, and clearing the queue does not remove it; this program cannot check that file, and its data can stay on the disk after it is deleted. After printing, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists.",
            path.display()
        );
        let said = ui.0.join("\n");
        assert!(said.contains(&line), "{said}");
    }
}
