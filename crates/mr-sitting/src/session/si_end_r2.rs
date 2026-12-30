//! MR-1 group F, the approval `-3` route's end: SI-8 (who can recover), the receipt, SI-9
//! (delivery) and SI-10 (the end screen).
use super::recovery_r2;
use super::*;
use crate::receipt::{self, Facts, ItemFact, RecoveryRow, SeedFact};
use backups::Inventory;
use std::collections::BTreeMap;

/// SI-10, while a photo that ran past its limit is still being read.
const LATE_PHOTO: &str = "One photo of this sitting is still being read in the background, so a copy of it stays in memory until that ends: do not let this computer sleep or hibernate until then. End mr-sitting with Enter, not by closing the window. If it then says that a photo was still being read, turn this computer off before you use it for anything else.";
const SI8_TEXT: &str =
    "Each line is one way to spend, and the kits that restore it if this computer is gone.";

impl Session<'_, '_> {
    /// Every card seat's seed slots ("seed K", "hot X", "root 1") and its SI-8 name.
    fn r2_seat_maps(&self) -> (BTreeMap<u8, Vec<String>>, BTreeMap<u8, String>) {
        let mut slots: BTreeMap<u8, Vec<String>> = BTreeMap::new();
        let mut names: BTreeMap<u8, String> = BTreeMap::new();
        for m in &self.made {
            let person = self.person_name(&m.person).to_owned();
            match m.kind {
                Kind::Own | Kind::Grown { .. } => {
                    for seat in &self.inp.plan.keys[m.key_ix].seats {
                        let Ok(i) = u8::try_from(seat.seat) else {
                            continue;
                        };
                        let e = slots.entry(i).or_default();
                        e.push(format!("seed {}", m.letter));
                        if let Kind::Grown { root, .. } = m.kind {
                            if let Kind::Root { number, .. } = self.made[root].kind {
                                e.push(format!("root {number}"));
                            }
                        }
                        names.insert(i, format!("seed {} ({person})", m.letter));
                    }
                }
                Kind::Hot { .. } => {
                    let seat = self.inp.plan.hot.as_ref().and_then(|h| h.seat.as_ref());
                    if let Some(i) = seat.and_then(|s| u8::try_from(s.seat).ok()) {
                        slots
                            .entry(i)
                            .or_default()
                            .push(format!("hot {}", m.letter));
                        names.insert(i, format!("the phone wallet ({person})"));
                    }
                }
                Kind::Root { .. } => {}
            }
        }
        (slots, names)
    }

    /// The mk1 strings each seat's key plate is made of (as `key_plates`, by seat).
    fn r2_seat_plates(&self) -> BTreeMap<u8, Vec<String>> {
        let mut out = BTreeMap::new();
        let (Some(i8), Ok(network)) = (&self.passed_i8, self.inp.network.parse::<Network>()) else {
            return out;
        };
        let mut keys = i8.records.clone();
        for m in &self.made {
            for r in &m.records {
                keys.push(format!(
                    "@{}=[{}/{}]{}",
                    r.seat, r.fingerprint, r.path, r.xpub
                ));
            }
        }
        let Ok(plates) = super::backups::both_plates(&i8.cards, &keys, network) else {
            return out;
        };
        for plate in plates {
            if let Some(seat) = plate.seat {
                out.entry(seat)
                    .or_insert_with(Vec::new)
                    .extend(plate.strings().cloned());
            }
        }
        out
    }

    /// SI-8's and the receipt's `recovery` rows.
    pub(super) fn r2_rows(&self, inventory: &Inventory, skip: bool) -> Vec<RecoveryRow> {
        let (slots, names) = self.r2_seat_maps();
        let plates = self.r2_seat_plates();
        let mut kits = recovery_r2::kit_facts(
            &inventory.1,
            &|idx| self.r2_items.get(idx).map(|i| i.copies.as_slice()),
            &plates,
        );
        if self.moh() {
            // Owner-heir (MOH A10, D5): every kit gets its wallet restore page in the GUI, the
            // card and the key plates of every seat, made and checked at K1 to K3 (Receive waits
            // for a checked page, E18). The sitting reads back only the secret backups, so a path
            // here is restorable when its seeds are.
            for k in &mut kits {
                k.card = true;
                k.plates.extend(plates.keys().copied());
            }
        }
        let name = |i: u8| names.get(&i).cloned().unwrap_or_else(|| format!("@{i}"));
        recovery_r2::recovery_rows(&self.r2_facts, &name, &slots, &kits, &self.r2_exec, skip)
    }

    /// The receipt's `items[]` facts: the inventory with no copies under the skip, else each item
    /// with its read-back copies and (W7 skip) whether its printed page was not read back.
    pub(super) fn r2_item_facts(&self, inventory: &Inventory, skip: bool) -> Vec<ItemFact> {
        if skip {
            inventory
                .1
                .iter()
                .map(|(kit, label, value)| ItemFact {
                    kit: kit.clone(),
                    label: label.clone(),
                    kind: backups_r2::kind_of(value),
                    copies: Vec::new(),
                    unread: false,
                })
                .collect()
        } else {
            self.r2_items
                .iter()
                .map(|i| ItemFact {
                    kit: i.kit.clone(),
                    label: i.label.clone(),
                    kind: i.kind,
                    copies: i.copies.clone(),
                    unread: i.unread,
                })
                .collect()
        }
    }

    /// The receipt (4.4) for the rows SI-8 showed.
    fn r2_receipt(
        &self,
        inventory: &Inventory,
        rows: Vec<RecoveryRow>,
        skip: bool,
    ) -> Result<serde_json::Value, String> {
        let core = self.finalized.as_ref().ok_or("Missing finalized wallet.")?;
        let mut seeds: Vec<(Option<u32>, char, SeedFact)> = Vec::new();
        for (mi, m) in self.made.iter().enumerate() {
            let holder = self.person_name(&m.person).to_owned();
            let passphrase = !m.pass.is_empty();
            let (number, letter, origin) = match &m.kind {
                Kind::Root { number, .. } => (Some(*number), m.letter, "drawn".to_owned()),
                Kind::Grown { root, .. } => (
                    None,
                    m.letter,
                    format!("grown root {}", number_of(&self.made[*root].kind)),
                ),
                Kind::Hot { parent, .. } => (
                    None,
                    m.letter,
                    if matches!(
                        self.inp.plan.hot.as_ref().map(|h| &h.parent),
                        Some(mr_codec::sitting::plan::HotParent::Brought { .. })
                    ) {
                        "phone brought".to_owned()
                    } else {
                        format!("phone child of {}", self.made[*parent].letter)
                    },
                ),
                Kind::Own => (
                    None,
                    m.letter,
                    if m.brought { "brought" } else { "drawn" }.to_owned(),
                ),
            };
            let shown = match number {
                Some(n) => format!("root {n}"),
                None => letter.to_string(),
            };
            seeds.push((
                number,
                letter,
                SeedFact {
                    letter: shown,
                    holder,
                    origin,
                    passphrase,
                    device: self.moh_device_of(mi),
                },
            ));
        }
        // Letters first, in letter order, then the roots in number order.
        seeds.sort_by_key(|(number, letter, _)| (number.is_some(), number.unwrap_or(0), *letter));
        let items = self.r2_item_facts(inventory, skip);
        let (h, _) = self.last_hb.as_ref().ok_or("Missing hand-back.")?;
        let network = match self.inp.network.as_str() {
            "testnet4" => "testnet".to_owned(),
            n => n.to_owned(),
        };
        let (core_sha256, inventory_sha256) = receipt::hashes(core);
        receipt::receipt(&Facts {
            core_sha256,
            inventory_sha256,
            network,
            skip,
            made_by: format!("mr-sitting {} ({})", h.made_by_version, h.made_by_commit),
            seeds: seeds.into_iter().map(|s| s.2).collect(),
            items,
            sheet: self.creator_sheet_verified,
            bags: self.r2_bags.clone(),
            seedhammer_cleared: self.device == Device::None && !self.public_device_used,
            recovery: rows,
        })
    }

    /// One line for each root and seed that has a passphrase: no backup holds it.
    fn say_passphrases_apart(&mut self) {
        let passphrases: Vec<String> = self
            .made
            .iter()
            .filter(|m| !m.pass.is_empty())
            .map(|m| match m.kind {
                Kind::Root { number, .. } => format!(
                    "Root {number} has a passphrase. No backup holds it: {p} keeps it apart from the kit. Without it, root {number}'s plate regrows no seed.",
                    p = self.person_name(&m.person)
                ),
                _ => format!(
                    "Seed {l} has a passphrase. No backup holds it: {p} keeps it apart from the kit. Without it, seed {l}'s backups restore nothing.",
                    l = m.letter,
                    p = self.person_name(&m.person)
                ),
            })
            .collect();
        for l in passphrases {
            self.say(&l);
        }
    }

    /// SI-8: who can recover what. `Err(Stop)` after SI-STOP-B when a path is not restorable
    /// (the skip not taken).
    pub(super) fn si8(&mut self, rows: &[RecoveryRow], skip: bool) -> R<()> {
        if self.moh() && !skip {
            // B13: one deliver screen. A path that cannot be restored still stops the sitting.
            self.ui.task_heading("Deliver the wallet");
            if rows.iter().any(|r| !r.restorable) {
                for r in rows.iter().filter(|r| !r.restorable) {
                    self.say(&format!(
                        "This sitting cannot show a full backup for {}: {}. Nothing is delivered.",
                        r.refuge, r.path
                    ));
                }
                self.report = Some(Report::R2Stop(wipe::Stage::B, wipe::device_end04()));
                self.ended = Some(mr_cli::exit_codes::INVALID);
                self.hold()?;
                return Err(Stop);
            }
            self.moh_b13_lines();
            self.say_passphrases_apart();
            self.say("Next, the desktop shows the wallet card (MR1) and key plates for each kit.");
            self.say("Every seed backup is made and checked. Press Enter to deliver the wallet to the desktop.");
            self.ask()?;
            return Ok(());
        }
        self.ui.task_heading("Who can recover what");
        self.ui.named("Who can recover what", SI8_TEXT);
        for r in rows {
            if skip {
                self.say(&format!(
                    "{}: {}. Restored from: not checked (backups skipped on a test network).",
                    r.refuge, r.path
                ));
            } else if r.restorable {
                self.say(&format!(
                    "{}: {}. Restored from: {}",
                    r.refuge, r.path, r.from
                ));
            } else {
                self.say(&format!(
                    "This sitting cannot show a full backup for {}: {}. Nothing is delivered.",
                    r.refuge, r.path
                ));
                self.report = Some(Report::R2Stop(wipe::Stage::B, wipe::device_end04()));
                self.ended = Some(mr_cli::exit_codes::INVALID);
                self.hold()?;
                return Err(Stop);
            }
        }
        self.say_passphrases_apart();
        self.say("Press Enter to deliver the wallet.");
        self.ask()?;
        Ok(())
    }

    /// SI-9: `delivering` is synced before the first byte; then the result file and the side files
    /// are written and copied. A marker that cannot be written delivers nothing (OPEN-1).
    fn si9(&mut self, receipt: &serde_json::Value) -> R<()> {
        let (Some(a), Some(cin), Some(cout)) = (
            self.offline.clone(),
            self.inp.closing_in,
            self.inp.closing_out,
        ) else {
            return Err(Stop);
        };
        let core = self.finalized.clone().ok_or(Stop)?;
        let marker = a.marker_path();
        let refuse = |s: &mut Self, why: &str| -> R<()> {
            s.say(&format!(
                "mr-sitting: cannot write the power-loss note ({why}), so nothing is delivered."
            ));
            s.report = Some(Report::R2Stop(wipe::Stage::B, wipe::device_end04()));
            s.ended = Some(mr_cli::exit_codes::INVALID);
            s.hold()?;
            Err(Stop)
        };
        match &marker {
            Some(p) => {
                if let Err(e) = crate::marker::append(p, "delivering") {
                    return refuse(self, &format!("{}: {e}", p.display()));
                }
            }
            None if a.is_practice() => {}
            None => return refuse(self, "no home folder"),
        }
        loop {
            let saved = a.save_result_v2(&core, receipt, cin);
            if saved.is_ok() {
                // A result is kept and may reach the desktop: a stop keeps every backup (SI-STOP-C).
                self.r2_delivered = true;
                wipe::register_r2(Some(wipe::Stage::C));
            }
            match saved.and_then(|_| a.deliver(self.inp.hand_back, cin, cout)) {
                Ok(()) => {
                    if !self.moh() {
                        self.say("Public wallet result and verification receipts delivered.");
                    }
                    self.r2_delivered = true;
                    wipe::register_r2(Some(wipe::Stage::C));
                    if let Some(p) = &marker {
                        if let Err(e) = crate::marker::append(p, "delivered") {
                            self.say(&format!(
                                "warning: mr-sitting cannot keep its power-loss note ({}: {e}): a later sitting of this approval will say this one may have delivered.",
                                p.display()
                            ));
                        }
                    }
                    if !self.moh() {
                        self.say("Press Enter to continue.");
                        self.ask()?;
                    }
                    return Ok(());
                }
                Err(e) => {
                    self.ui.named("Public transfer pending",&format!("{e}. The finalized public result is retained in {}. Fix the destination and press Enter to retry, or type later to transfer the same files afterwards.",cin.parent().unwrap_or(Path::new(".")).display()));
                    if self.ask()?.trim().eq_ignore_ascii_case("later") {
                        return Ok(());
                    }
                }
            }
        }
    }

    /// SI-10's printer line (W5, E-SIT-72; FIX_mr_print_purge T7): when a seed backup page or
    /// SI-PHOTO's recovery sheet was printed, the print system's file (and swap) can still hold
    /// those seeds; or the page or sheet this program could not remove.
    pub(super) fn seed_page_printer_line(&self) -> Option<String> {
        let what = match (self.seed_page_printed, self.seed_sheet_written) {
            (false, false) => return None,
            (true, false) => "Each seed backup page you printed was",
            (false, true) => "The recovery sheet you printed was",
            (true, true) => "Each seed backup page and the recovery sheet you printed were",
        };
        let held = if self.swap_active() {
            "this computer's disk (swap) can still hold those seeds, and the print system (CUPS) keeps each printed page as a file on this disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists"
        } else {
            "the print system (CUPS) keeps each printed page as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check, and whose data can stay on the disk after it is deleted: run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists"
        };
        let folder = self.inp.runtime.as_ref().map(|r| r.join(wipe::Ram::NAME));
        let left = folder.and_then(|dir| {
            [
                (print_r2::SEED_PAGE, "seed backup page"),
                (print_r2::SEED_PAGE_TMP, "seed backup page"),
                ("creator-recovery.html", "recovery sheet"),
                ("creator-recovery.html.tmp", "recovery sheet"),
            ]
            .iter()
            .map(|(name, noun)| (dir.join(name), *noun))
            .find(|(p, _)| std::fs::symlink_metadata(p).is_ok())
        });
        Some(match left {
            None => format!(
                "{what} removed from this program's memory, but {held} before you leave this computer."
            ),
            Some((p, noun)) => format!(
                "The {noun} you printed is still a file in this program's memory, {}, which this program could not remove: delete it now; {held} before you leave this computer.",
                self.pshow(&p)
            ),
        })
    }

    /// The W7 skip's items: "`<kit>` · `<label>`" of each printed public item not read back.
    pub(super) fn r2_unread(&self) -> Vec<String> {
        self.r2_items
            .iter()
            .filter(|i| i.unread)
            .map(|i| format!("{} · {}", i.kit, i.label))
            .collect()
    }

    /// SI-10's backups line: the skip's, the full one, or (W7 skip) the one naming the printed
    /// public items not read back.
    pub(super) fn si10_backups_line(&self, skip: bool) -> String {
        const REST: &str = "In Refugium Wallet, open the wallet. At your leisure, load each signing device and register it; Refugium Wallet says which backup each device is loaded from. Each kit's notes are printed from Refugium Wallet (Print kit notes): add them to the kits (beside a sealed bag, never inside it) before handing them over.";
        let unread = self.r2_unread();
        if skip {
            "Backups were skipped on this test network. The seeds are wiped before the wallet is delivered: a seed whose words you did not write down is gone. Send this wallet test coins only.".to_owned()
        } else if unread.is_empty() {
            format!("Every backup was read back. {REST}")
        } else {
            format!(
                "Every backup was read back except these printed public items, whose read-back you skipped: {}. Before you hand over a kit, check by eye that each of them is on its kit's printed page. {REST}",
                unread.join("; ")
            )
        }
    }

    /// SI-10: the end screen; Enter wipes the memory.
    pub(super) fn si10(&mut self, skip: bool) -> R<()> {
        let check = self
            .finalized
            .as_ref()
            .map(crate::offline::result_check)
            .unwrap_or_default();
        self.ui.screen();
        if self.moh() && !skip {
            // B14: the result check line and one instruction.
            self.say(&format!("Result check for the desktop: {check}."));
            self.si10_still_kept();
            self.say("Keep this screen open until the desktop shows the wallet, then press Enter.");
            self.ask()?;
            wipe::stop_deadline();
            return self.si10_end();
        }
        self.say(&format!(
            "Result check for the desktop: {check}. Keep this screen open until the desktop shows the wallet."
        ));
        self.say("Write the result check down too, if this screen may close before the desktop shows the wallet.");
        if let Some(line) = self.seed_page_printer_line() {
            self.say(&line);
        }
        self.si10_still_kept();
        let line = self.si10_backups_line(skip);
        self.say(&line);
        self.ask()?;
        wipe::stop_deadline();
        self.si10_end()
    }

    /// The end of a sitting that delivered: exit 32 when a wipe failed.
    fn si10_end(&mut self) -> R<()> {
        let code = self.wipe_ram(0);
        if code != 0 {
            self.ended = Some(code);
            return Err(Stop);
        }
        Ok(())
    }

    /// What is still in memory while this screen waits: what a failed wipe left (in the full
    /// screen its warning would else show at the end only), and the pixels of a photo that ran past
    /// its limit, until its thread ends.
    fn si10_still_kept(&mut self) {
        if self.ui.is_tui() {
            for t in self.wipe_warned.clone() {
                self.say(&t);
            }
        }
        if crate::sheet::reading() {
            self.say(LATE_PHOTO);
        }
    }

    /// SI-8 to SI-10 after the backups (or the skip's words).
    pub(super) fn end_r2(&mut self, inventory: &Inventory, skip: bool) -> R<()> {
        let rows = self.r2_rows(inventory, skip);
        self.si8(&rows, skip)?;
        let receipt = match self.r2_receipt(inventory, rows, skip) {
            Ok(r) => r,
            Err(e) => {
                self.say(&format!(
                    "The sitting receipt cannot be made: {}. Nothing is delivered.",
                    e.trim_end_matches('.')
                ));
                self.report = Some(Report::R2Stop(wipe::Stage::B, wipe::device_end04()));
                self.ended = Some(mr_cli::exit_codes::INVALID);
                return Err(Stop);
            }
        };
        self.wipe_before_delivery();
        self.si9(&receipt)?;
        self.si10(skip)
    }
}
