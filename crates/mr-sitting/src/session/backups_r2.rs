//! The approval `-3` route's backups (spec 3.2 SI-7 to SI-BAG, SI-WORDS).
use super::backups::Inventory;
use super::*;

const FORM_Q: &str = "Paper or steel? Press Enter for paper, or type steel or both:";
const FORM_AGAIN: &str = "Press Enter for paper, or type steel or both.";
pub(super) const STOP_Q: &str = "Stop the sitting? Nothing is delivered, and no seed made here is ever used. Type stop, or press Enter.";

/// One backup item: the inventory's (kit, label, value) and the copies made of it.
#[derive(Clone)]
pub(super) struct R2Item {
    pub kit: String,
    pub label: String,
    pub value: String,
    /// "seed" | "root" | "hot" | "mr1" | "mk1" | "md1" | "label" (receipt 4.4).
    pub kind: &'static str,
    /// The forms of the copies made and read back: "paper" and/or "steel".
    pub copies: Vec<&'static str>,
    /// The index into `plates` of a secret item.
    pub plate: Option<usize>,
    /// W7 skip: a public item on a printed page whose read-back the holder skipped (receipt state
    /// "printed-not-read-back", spec 4.4).
    pub unread: bool,
}

impl R2Item {
    fn secret(&self) -> bool {
        matches!(self.kind, "seed" | "root" | "hot")
    }
}

/// What one copy came to.
pub(super) enum Copy {
    Made,
    /// `f` on a paper copy: make it on steel.
    ToSteel,
    /// `f` on a steel copy: make it on paper.
    ToPaper,
}

pub(crate) fn kind_of(value: &str) -> &'static str {
    if value.starts_with("seed ") {
        "seed"
    } else if value.starts_with("root ") {
        "root"
    } else if value.starts_with("hot ") {
        "hot"
    } else if value.starts_with("mr1") {
        "mr1"
    } else if value.starts_with("mk1") {
        "mk1"
    } else {
        "md1"
    }
}

/// The digest line of a kit payload's plan, as the SeedHammer shows it.
fn plan_digest(plan: &str) -> &str {
    plan.lines()
        .find_map(|line| line.strip_prefix("digest "))
        .unwrap_or("unknown")
}

/// The number of records of each card of a kit payload's plan, in order.
fn plan_cards(plan: &str) -> Vec<usize> {
    let mut cards = Vec::new();
    for line in plan.lines() {
        if line.starts_with("card ") {
            cards.push(0);
        } else if line.starts_with("record ") {
            match cards.last_mut() {
                Some(n) => *n += 1,
                None => cards.push(1),
            }
        }
    }
    cards
}

/// The reason for a steel plate's ms1 string that does not read as a seed (E-SIT-87).
const STEEL_UNREAD: &str = "the ms1 string does not read as a 12- or 24-word seed: a character is mistyped or mis-cut, or this is no plate of this sitting";

/// E-SIT-87: what to do with the plates cut before the one of `label` that was checked.
pub(super) fn destroy_others(label: &str) -> String {
    format!(
        "Keep the plate you just typed: {label} is checked. Now destroy every other steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting."
    )
}

/// E-SIT-96: the same where the holder may have cut a second plate before the read-back.
pub(super) fn destroy_spares(label: &str) -> String {
    format!(
        "If more than one steel plate was cut for {label} in this sitting, keep the one you just typed and destroy the others (grind or cut through every character). Destroy no plate of another seed or another sitting."
    )
}

/// E-SIT-96: what of a paper the read-back read (`qr`: a CompactSeedQR), and what to trust.
fn one_form_line(typed: &str, n: usize, qr: bool) -> String {
    let bare: Zeroizing<String> = Zeroizing::new(typed.split_whitespace().collect());
    if qr {
        format!(
            "This read a CompactSeedQR. The {n} words and the ms1 string on the same paper were not read: if they ever fail, use the code."
        )
    } else if mr_codec::seeds::is_ms1(&bare) {
        format!(
            "This read its ms1 string. Its {n} words on the same paper, if you wrote them too, were not read: if they ever fail, use the ms1 string."
        )
    } else {
        format!(
            "This read its {n} words. Its ms1 string on the same paper, if you wrote it too, was not read: if it ever fails, use the words."
        )
    }
}

/// What was typed or scanned from a steel plate, in small letters, its spaces and line ends dropped: the plate's ms1
/// string (E-SIT-87). `Err`: why it is none; words get ST-SH-09, whatever their number.
pub(super) fn steel_ms1(typed: &str) -> Result<Zeroizing<String>, String> {
    let mut ms1 = Zeroizing::new(typed.split_whitespace().collect::<String>());
    ms1.make_ascii_lowercase();
    if mr_codec::seeds::is_ms1(&ms1) {
        return Ok(ms1);
    }
    let letters = ms1.bytes().all(|b| b.is_ascii_alphabetic());
    Err(if letters && typed.split_whitespace().nth(1).is_some() {
        crate::sealed_io::ST_SH_09.to_owned()
    } else {
        "the steel plate's string begins with ms1, and this does not".to_owned()
    })
}

impl Session<'_, '_> {
    /// `(name, role)` of each holder the finalizer reported, in kit order.
    fn r2_holders(&self) -> Vec<(String, String)> {
        let Some(text) = self
            .finalized
            .as_ref()
            .and_then(|f| f.get("holders"))
            .and_then(|h| h.as_str())
        else {
            return Vec::new();
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
            return Vec::new();
        };
        v.get(1)
            .and_then(|r| r.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        Some((
                            r.get(0)?.as_str()?.to_owned(),
                            r.get(1)?.as_str()?.to_owned(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The role of each kit title (the holders, matched to the kits in order).
    fn r2_kit_roles(&self, kits: &[String]) -> Vec<(String, String)> {
        let holders = self.r2_holders();
        kits.iter()
            .enumerate()
            .map(|(k, t)| {
                let role = holders
                    .iter()
                    .find(|(n, _)| n == t)
                    .or_else(|| (holders.len() == kits.len()).then(|| &holders[k]))
                    .map_or(String::new(), |h| h.1.clone());
                let name = holders
                    .iter()
                    .find(|(n, _)| n == t)
                    .or_else(|| (holders.len() == kits.len()).then(|| &holders[k]))
                    .map_or(t.clone(), |h| h.0.clone());
                (role, name)
            })
            .collect()
    }

    /// SI-7b's question: `y` takes it; Enter, `n` and `no` leave it; anything else asks again.
    fn r2_optional(&mut self, q: &str) -> R<bool> {
        loop {
            self.say(q);
            match trim_eol(&self.ask()?).to_ascii_lowercase().as_str() {
                "y" | "yes" => return Ok(true),
                "" | "n" | "no" => return Ok(false),
                _ => {}
            }
        }
    }

    /// SI-7c's form question: `(paper, steel)`.
    fn r2_form(&mut self, q: &str) -> R<(bool, bool)> {
        self.say(q);
        loop {
            match trim_eol(&self.ask()?).to_ascii_lowercase().as_str() {
                "" | "paper" => return Ok((true, false)),
                "steel" => return Ok((false, true)),
                "both" => return Ok((true, true)),
                _ => self.say(FORM_AGAIN),
            }
        }
    }

    /// D28's skip may be offered: the approval names "printed-not-read-back" in `receipt_states`
    /// (BW 4.1), so the Refugium Wallet that wrote it takes the state at import (E-32).
    fn r2_may_skip_printed(&self) -> bool {
        self.offline
            .as_ref()
            .is_some_and(crate::offline::Offline::takes_printed_not_read_back)
    }

    /// The letter whose plate an extra mk1 plate of `label` is stored with: the next seat's seed
    /// that is not the plate's own seed, cyclic from the plate's seat.
    pub(super) fn r2_extra_home(&self, label: &str) -> Option<char> {
        let seat: u32 = label
            .split("seat ")
            .nth(1)?
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()?;
        let mut seats: Vec<(u32, char)> = self
            .made
            .iter()
            .flat_map(|m| m.records.iter().map(move |r| (r.seat, m.letter)))
            .collect();
        seats.sort_unstable();
        seats.dedup();
        let own = seats.iter().find(|s| s.0 == seat)?.1;
        let at = seats.iter().position(|s| s.0 == seat)?;
        (1..=seats.len())
            .map(|d| seats[(at + d) % seats.len()].1)
            .find(|l| *l != own)
    }

    fn extra_storage_hint(&mut self, k: usize) {
        if self.r2_items[k].kit == "Extra plates" {
            let l = self.r2_extra_home(&self.r2_items[k].label);
            self.say(&format!(
                "Extra key plate {}: store it with seed {}'s plate, never with its own seed's.",
                self.r2_items[k].label,
                l.map_or('?', |l| l)
            ));
        }
    }

    /// The copy of item `k` is made and read back.
    pub(super) fn r2_mark(&mut self, k: usize, form: &'static str) {
        if !self.r2_items[k].copies.contains(&form) {
            self.r2_items[k].copies.push(form);
        }
    }

    /// The item that plate `i` holds.
    pub(super) fn r2_item_of(&self, i: usize) -> Option<usize> {
        self.r2_items.iter().position(|t| t.plate == Some(i))
    }

    /// SI-7: every backup is listed, made and read back; `Ok` when every item has a copy.
    pub(super) fn backups_r2(&mut self, inventory: Inventory) -> R<()> {
        self.at(crate::steps::Id::Backups);
        self.build_plates();
        let (_, items, plans) = inventory;
        let mut kits: Vec<String> = Vec::new();
        for (kit, _, _) in &items {
            if kit != "Extra plates" && !kits.contains(kit) {
                kits.push(kit.clone());
            }
        }
        let roles = self.r2_kit_roles(&kits);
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
        // SI-7a (its skip clause only when the approval's Refugium Wallet takes the state, BW 4.1,
        // and a page can be printed here: only a printed item is ever offered the skip).
        let can_print = self.ram.is_some() && self.ui.is_tui();
        let skip_clause = if self.r2_may_skip_printed() && can_print {
            "; only a printed public item's read-back can be skipped"
        } else {
            ""
        };
        self.ui.task_heading("Make and check every backup");
        self.ui.named("Make and check every backup", &format!("This wallet needs {} backups, listed by kit. Make each one now, on paper or steel, and read it back here. Refugium Wallet receives the wallet only when every backup has been read back{skip_clause}. A photo can be an extra copy, never the only one.", items.len()));
        for (kit, label, _) in &items {
            self.say(&format!("{kit} · {label}"));
        }
        // SI-7b.
        let creator = roles
            .iter()
            .position(|r| r.0 == "creator")
            .and_then(|p| kits.get(p).cloned())
            .or_else(|| kits.first().cloned())
            .unwrap_or_default();
        let roots: Vec<u32> = self
            .made
            .iter()
            .filter_map(|m| match m.kind {
                Kind::Root { number, .. } => Some(number),
                _ => None,
            })
            .collect();
        for n in roots {
            let q = format!(
                "Make root {n}'s label plate? It is public, but it tells a finder that root {n}'s plate is a seed-set root, and anyone holding both that plate and the label can test a guessed passphrase offline and learn whether the root has one. Without it, the root plate does not say what it is. (y/n, Enter = n)"
            );
            if self.r2_optional(&q)? {
                let Some(strings) = self
                    .labels
                    .as_array()
                    .and_then(|a| a.iter().find(|l| l["root"] == n))
                    .and_then(|l| l["strings"].as_array())
                    .filter(|a| !a.is_empty())
                    .and_then(|a| {
                        a.iter()
                            .map(|v| {
                                v.as_str().filter(|s| {
                                    !s.trim().is_empty() && !s.chars().any(char::is_control)
                                })
                            })
                            .collect::<Option<Vec<_>>>()
                    })
                else {
                    self.say(&format!("Root {n}'s label plate cannot be made: this sitting has no complete label for it."));
                    continue;
                };
                self.r2_items.push(R2Item {
                    kit: creator.clone(),
                    label: format!("Root {n} label plate"),
                    value: strings.join(" "),
                    kind: "label",
                    copies: Vec::new(),
                    unread: false,
                    plate: None,
                });
            }
        }
        if items.iter().any(|i| i.2.starts_with("mr1")) {
            let q = "Also make the (0, 0) md1 card? It is public and optional, and describes only part of the first refuge; every kit's Refugium card (mr1) already restores the whole wallet. (y/n, Enter = n)";
            if self.r2_optional(q)? {
                let strings = self
                    .passed_i8
                    .as_ref()
                    .and_then(|c| self.md1_card_strings(c))
                    .unwrap_or_default();
                if strings.is_empty() {
                    self.say(
                        "The md1 card cannot be made: this sitting has no md1 strings for it.",
                    );
                } else {
                    self.r2_items.push(R2Item {
                        kit: creator.clone(),
                        label: "Wallet card (md1) (0, 0)".to_owned(),
                        value: strings.join(" "),
                        kind: "md1",
                        copies: Vec::new(),
                        unread: false,
                        plate: None,
                    });
                }
            }
        }
        // SI-7c.
        let mut forms: Vec<(bool, bool)> = vec![(true, false); self.r2_items.len()];
        let secrets: Vec<usize> = (0..self.r2_items.len())
            .filter(|&k| self.r2_items[k].secret())
            .collect();
        for (n, &k) in secrets.iter().enumerate() {
            let q = format!(
                "Backup {} of {}: {}, for {}. {FORM_Q}",
                n + 1,
                secrets.len(),
                self.r2_items[k].label,
                self.r2_items[k].kit
            );
            self.hint(crate::practice_ui::Hint::Form { steel: true });
            forms[k] = self.r2_form(&q)?;
        }
        let publics: Vec<usize> = (0..self.r2_items.len())
            .filter(|&k| !self.r2_items[k].secret())
            .collect();
        let mut printed: Vec<usize> = Vec::new();
        if !publics.is_empty() {
            for &k in &publics {
                self.extra_storage_hint(k);
            }
            self.hint(crate::practice_ui::Hint::Form { steel: false });
            let f = self.r2_form(&format!(
                "The public cards and key plates ({} items, every kit): {FORM_Q}",
                publics.len()
            ))?;
            for &k in &publics {
                forms[k] = f;
            }
            // W7 (SI-7c erratum): a paper form with the RAM folder offers the printed pages, in the
            // TUI only (its hold is the only wait while the page is in the RAM folder, ST-UI-01).
            if f.0 && self.ram.is_some() && self.ui.is_tui() {
                loop {
                    self.say(print_r2::PUBLIC_Q);
                    match self.ask()?.trim() {
                        "" => break,
                        "print" => {
                            if self.print_public_pages(&publics)? {
                                printed = publics.clone();
                                self.say(print_r2::PUBLIC_AFTER);
                            }
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }
        // SI-7d: the paper copies, one at a time, in list order.
        #[allow(clippy::needless_range_loop)]
        for k in 0..self.r2_items.len() {
            if !forms[k].0 {
                if let (true, Some(p)) = (self.r2_items[k].secret(), self.r2_items[k].plate) {
                    self.r2_queue(p);
                }
                continue;
            }
            if self.r2_items[k].secret() {
                let Some(p) = self.r2_items[k].plate else {
                    continue;
                };
                let other = (!forms[k].1).then_some("steel");
                match self.r2_copy_secret(p, false, other)? {
                    Copy::Made => self.r2_mark(k, "paper"),
                    _ => self.r2_queue(p),
                }
                if forms[k].1 {
                    self.r2_queue(p);
                }
            } else {
                self.r2_copy_public(k, None, printed.contains(&k))?;
            }
        }
        // SI-7e: the steel copies, after every paper copy.
        if !self.r2_steel.is_empty() {
            self.steps.add_steel_rows();
            self.sync_steps();
            self.plates_password(false)?;
            self.steel_plates()?;
        }
        let steel_public: Vec<usize> = (0..self.r2_items.len())
            .filter(|&k| forms[k].1 && !self.r2_items[k].secret())
            .collect();
        if !steel_public.is_empty() {
            self.r2_public_steel(&plans, &steel_public)?;
        }
        // SI-BAG.
        for (k, kit) in kits.iter().enumerate() {
            if roles[k].0 == "heir" {
                let heir = roles[k].1.clone();
                let q = format!(
                    "Put {kit}'s Refugium card and key plates (mk1) in the tamper-evident bag and seal it. Keep {heir}'s seed backups outside the bag, each in its own sealed envelope. Type sealed when the bag is sealed:"
                );
                loop {
                    self.hint(crate::practice_ui::Hint::Sealed);
                    self.say(&q);
                    if trim_eol(&self.ask()?).eq_ignore_ascii_case("sealed") {
                        break;
                    }
                }
                self.r2_bags.push(kit.clone());
            }
        }
        Ok(())
    }

    /// Queue plate `p` for SI-7e.
    pub(super) fn r2_queue(&mut self, p: usize) {
        if !self.r2_steel.contains(&p) {
            self.r2_steel.push(p);
        }
    }

    /// SI-MM: the menu after a mismatch. `other` is the other form (`f` is offered with it).
    /// `Ok(Some(c))` ends the copy with `c`; `Ok(None)` is `a`; `Err` is a typed stop.
    pub(super) fn r2_menu(&mut self, other: Option<&str>) -> R<char> {
        if self.moh() && other == Some("paper") {
            return self.moh_b9m(other);
        }
        let menu = match other {
            Some(o) => format!(
                "type it again (a), make it again (e), make it on {o} instead (f), or stop the sitting (q)?"
            ),
            None => "type it again (a), make it again (e), or stop the sitting (q)?".to_owned(),
        };
        loop {
            self.say(&menu);
            let a = trim_eol(&self.ask()?).to_ascii_lowercase();
            match a.as_str() {
                "a" | "e" => return Ok(a.chars().next().unwrap_or('a')),
                "f" if other.is_some() => return Ok('f'),
                "q" => self.moh_stop()?,
                _ => {}
            }
        }
    }

    /// SI-7d and SI-MM for the secret item on plate `i`: shown (paper), read back at once. On steel
    /// (SI-7e, E-SIT-87) only the ms1 string the plate holds is taken, never the seed's words.
    pub(super) fn r2_copy_secret(&mut self, i: usize, steel: bool, other: Option<&str>) -> R<Copy> {
        let (verb, again) = if steel {
            ("engraved", "engrave it again")
        } else {
            ("written", "write it again")
        };
        let show = !steel;
        // E-SIT-87: whether this plate was cut again, so that one still holding the seed is left.
        let mut cut_again = false;
        'show: loop {
            if show {
                self.r2_paper_show = true;
                let shown = self.show_plate(i);
                self.r2_paper_show = false;
                shown?;
                if self.ui.is_tui() {
                    self.ui.screen();
                }
                let q = format!(
                    "is {} {verb} correctly? y = yes, check it now; n = no, show it again",
                    self.plate_label(i)
                );
                let pl = self.pr_label(self.plates[i].key);
                self.hint(crate::practice_ui::Hint::PlOk { label: &pl });
                if !self.ask_yn(&q)? {
                    continue 'show;
                }
            }
            'check: loop {
                let name = self.made[self.plates[i].key].name.clone();
                let n = if self.made[self.plates[i].key].entropy.len() == 16 {
                    12
                } else {
                    24
                };
                let medium = if steel { "steel" } else { "paper" };
                let label = if steel {
                    self.steel_label(i)
                } else {
                    self.plate_label(i)
                };
                self.ui.named(&name, &if steel {
                    format!(
                        "check {label}: type it from the steel itself, not from your paper copy or from memory: its ms1 string (spaces and capitals do not matter), then an empty line. The steel holds no words. {}",
                        self.next_asked(i)
                    )
                } else {
                    format!(
                        "check {label}: type it from the {medium}, not from memory: either its {n} words or its ms1 string (one of the two, not both), then an empty line. {}",
                        self.next_asked(i)
                    )
                });
                if steel {
                    // Practice fills in nothing here, as on every screen of the steel plates.
                    self.hint(crate::practice_ui::Hint::Steel);
                } else {
                    let k = self.plates[i].key;
                    let pl = self.pr_label(k);
                    let w = Seed::from_entropy(SeedLanguage::English, &self.made[k].entropy, "")
                        .expect("a seed")
                        .words_text();
                    self.hint(crate::practice_ui::Hint::PlWords {
                        label: &pl,
                        words: &w,
                    });
                }
                // W6 (SI-7d "the scan-or-type prompt ... kept", E-SIT-65): the seed form in the TUI.
                self.plate_seed_form(i, steel);
                // The steel holds the ms1 string alone (E-SIT-87): no CompactSeedQR is read there.
                let typed = self.read_block_with(!steel)?;
                let qr = self.qr_read;
                let want = self.made[self.plates[i].key].entropy.len();
                let n_words = if want == 16 { 12 } else { 24 };
                let read = if steel {
                    steel_ms1(&typed).and_then(|t| {
                        crate::brought::parse(&t).map_err(|r| match r {
                            crate::brought::Refusal::Ms1 => STEEL_UNREAD.to_owned(),
                            r => r.plate_reason(n_words),
                        })
                    })
                } else {
                    crate::brought::parse(&typed).map_err(|r| r.plate_reason(n_words))
                };
                let outcome = match read {
                    Err(r) => Outcome::Refused(r),
                    Ok(e) if !steel && e.len() != want && self.other_plate(i, &e).is_none() => {
                        Outcome::Refused(format!(
                            "it has {} words; this plate has {}",
                            if e.len() == 16 { 12 } else { 24 },
                            if want == 16 { 12 } else { 24 }
                        ))
                    }
                    Ok(e) => {
                        let passes = self.ask_plate_passes(i)?;
                        match self.compare(i, &e, &passes) {
                            Outcome::NotThisSeed if steel => Outcome::Differs(None),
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
                let scripted = matches!(outcome, Outcome::KeysDiffer(_));
                match outcome {
                    Outcome::Matches if steel && self.offline.as_ref().is_some_and(|o| o.moh()) => {
                        // B9c: every steel read-back match names what was checked, and what to do
                        // with a plate cut before it.
                        self.plates[i].state = State::Checked;
                        self.moh_b9c(i, super::moh_backups::Medium::Steel { again: cut_again })?;
                        return Ok(Copy::Made);
                    }
                    Outcome::Matches => {
                        if steel {
                            self.say(&format!("{label} on steel is checked: it matches"));
                            self.say(&if cut_again {
                                destroy_others(&label)
                            } else {
                                destroy_spares(&label)
                            });
                        } else {
                            self.say(&format!("{label} is checked: it matches"));
                            let read = one_form_line(&typed, n, qr);
                            self.say(&read);
                        }
                        self.plates[i].state = State::Checked;
                        self.hold()?;
                        return Ok(Copy::Made);
                    }
                    Outcome::Other(j, _) => {
                        let o = if steel {
                            self.steel_label(j)
                        } else {
                            self.plate_label(j)
                        };
                        self.say(&format!("this is {o}, not {label}: type {label}"));
                    }
                    Outcome::NotThisSeed => unreachable!("NotThisSeed becomes Differs"),
                    Outcome::Differs(Some(w)) => self.say(&format!(
                        "this is not the seed of {label}: {w}. Type it again from the {medium}; if it fails again, {again}"
                    )),
                    Outcome::Differs(None) if steel => self.say(&format!(
                        "this is not the seed of {label}: the ms1 string read is a whole, valid seed, but another one. So the plate you typed is a good backup of another seed, not a mis-cut plate: keep it. Find {label}, the plate cut in this sitting, and type that one"
                    )),
                    Outcome::Differs(None) => self.say(&format!(
                        "this is not the seed of {label}: the ms1 or CompactSeedQR read is a whole, valid seed, but another one. Check that this backup is {label} and not another seed's; if it is, {again}"
                    )),
                    Outcome::Refused(r) => self.say(&format!("{label} was not read: {r}")),
                    Outcome::KeysDiffer(name) => self.say(&format!(
                        "the words of {label} match, but with the passphrase typed for {name} the keys differ: type that passphrase again"
                    )),
                }
                if scripted {
                    let pl = self.pr_label(self.plates[i].key);
                    self.hint(crate::practice_ui::Hint::PlAgain { label: &pl });
                }
                match self.r2_menu(other)? {
                    'a' => continue 'check,
                    'e' => {
                        if steel {
                            // E-SIT-87: the plate is cut again, never written from the screen.
                            self.say(&format!(
                                "cut {label} again: on the SeedHammer open Sealed Payload again, type the plates password, skip to this plate and cut it on a new plate. The plate cut for it before in this sitting still holds the seed: once the new plate is checked, destroy that one (grind or cut through every character), and no plate of another seed or another sitting. Press Enter here once the new plate is cut."
                            ));
                            self.ask()?;
                            cut_again = true;
                            continue 'check;
                        }
                        continue 'show;
                    }
                    _ => {
                        return Ok(if steel { Copy::ToPaper } else { Copy::ToSteel });
                    }
                }
            }
        }
    }

    /// SI-7d for a public item: shown, then read back by typing its strings. W7: `printed` when the
    /// item is on a printed page (its texts name the page; `e` drops back to the hand texts).
    /// `on_steel`: the payload (its index and every plan) the item was cut from; `None` on paper.
    /// `Ok(true)`: its card was cut again, so the card's other parts are on a plate nobody read.
    pub(super) fn r2_copy_public(
        &mut self,
        k: usize,
        on_steel: Option<(usize, &[String])>,
        printed: bool,
    ) -> R<bool> {
        let steel = on_steel.is_some();
        let mut cut_again = false;
        let mut printed = printed && !steel;
        let (label, kit, value) = {
            let t = &self.r2_items[k];
            (t.label.clone(), t.kit.clone(), t.value.clone())
        };
        let (verb, again) = if steel {
            ("engraved", "engrave it again")
        } else {
            ("written", "write it again")
        };
        let mut show = !steel;
        // W7 skip (Brian 2026-12-12): offered on a printed item's first read-back only, and only
        // when the approval's Refugium Wallet takes the state (BW 4.1 `receipt_states`, E-32).
        let mut may_skip = printed && self.r2_may_skip_printed();
        loop {
            if show {
                if printed {
                    if kit == "Extra plates" {
                        // r1 I2: an extra plate has a page of its own, stored with another seed's plate.
                        let home = self.r2_extra_home(&label).map_or('?', |l| l);
                        self.say(&format!(
                            "backup \"{label}\" is on its own printed page (Extra key plate): {value}. Store that page with seed {home}'s plate, never with its own seed's. Press Enter if it is on that page, or type hand to write it by hand instead:"
                        ));
                    } else {
                        self.say(&format!(
                            "backup \"{label}\" for {kit} is on the printed page for {kit}: {value}. Press Enter if it is on that page, or type hand to write it by hand instead:"
                        ));
                    }
                    match self.ask()?.trim() {
                        "" => {}
                        "hand" => {
                            printed = false;
                            may_skip = false;
                            continue;
                        }
                        _ => continue,
                    }
                } else {
                    // The TUI's backup viewer (QR code, hand copy, text, decoded), as before
                    // ddcece9c4; the line UI shows nothing here.
                    let shown = self.ui.public_copy(&format!("{label} for {kit}"), &value);
                    self.out(shown)?;
                    self.say(&format!(
                        "make backup \"{label}\" for {kit} now: {value}. Press Enter when the backup is done"
                    ));
                    self.ask()?;
                }
                show = false;
            }
            if printed && may_skip {
                self.say(&format!(
                    "scan the QR code of \"{label}\" on its printed page, or type its strings, then press Enter; or type skip to leave it unchecked:"
                ));
            } else if printed {
                self.say(&format!(
                    "scan the QR code of \"{label}\" on its printed page, or type its strings, then press Enter:"
                ));
            } else if steel {
                // Kits hold the same Refugium card, and nothing shown before this names the kit.
                self.say(&format!(
                    "type or scan the strings of \"{label}\" from this copy ({verb}, for {kit}), then press Enter:"
                ));
            } else {
                self.say(&format!(
                    "type or scan the strings of \"{label}\" from this copy ({verb}), then press Enter:"
                ));
            }
            self.hint(crate::practice_ui::Hint::PubCopy { value: &value });
            let typed = self.ask_z()?;
            let matched = backups::record_matches(&value, &typed);
            if !matched && may_skip && typed.trim() == "skip" {
                self.say(&format!(
                    "{label} is not checked: its printed page was not read back"
                ));
                self.r2_items[k].unread = true;
                self.hold()?;
                return Ok(cut_again);
            }
            may_skip = false;
            self.ui.result_banner(
                matched,
                if matched {
                    "RECORD PART MATCHED"
                } else {
                    "RECORD PART DID NOT MATCH"
                },
            );
            if matched {
                self.say(&format!("{label} is checked: it matches"));
                self.r2_mark(k, if steel { "steel" } else { "paper" });
                self.hold()?;
                return Ok(cut_again);
            }
            self.say(&format!(
                "this is not \"{label}\": type it again from the copy; if it fails again, {again}"
            ));
            loop {
                match (self.r2_menu(steel.then_some("paper"))?, on_steel) {
                    ('a', _) => {}
                    ('f', _) => {
                        self.r2_public_paper_instead(k)?;
                        return Ok(cut_again);
                    }
                    (_, Some((p, plans))) => {
                        if !self.r2_cut_again(k, p, plans)? {
                            continue; // the write failed: the menu again
                        }
                        cut_again = true;
                    }
                    (_, None) => {
                        show = true;
                        printed = false;
                    }
                }
                break;
            }
        }
    }

    /// SI-MM's `f` on a public steel copy: made on paper at once, unless its paper copy is checked.
    fn r2_public_paper_instead(&mut self, k: usize) -> R<()> {
        if self.r2_items[k].copies.contains(&"paper") {
            let label = self.r2_items[k].label.clone();
            self.say(&format!(
                "\"{label}\" already has its checked paper copy: it gets no steel copy"
            ));
            return Ok(());
        }
        self.r2_copy_public(k, None, false)?;
        Ok(())
    }

    /// SI-7e: the items `card` of one card of payload `p` are read back from steel. The SeedHammer
    /// cuts a card's parts together, so after a cut again the other parts are read back again.
    fn r2_read_card(&mut self, card: &[usize], p: usize, plans: &[String]) -> R<()> {
        let mut to_read = card.to_vec();
        let mut on_steel = card.to_vec();
        while !to_read.is_empty() {
            let k = to_read.remove(0);
            let cut_again = self.r2_copy_public(k, Some((p, plans)), false)?;
            if !self.r2_items[k].copies.contains(&"steel") {
                on_steel.retain(|&j| j != k); // `f`: on paper
            }
            if cut_again {
                to_read = on_steel.iter().copied().filter(|&j| j != k).collect();
                if !to_read.is_empty() {
                    for &j in &to_read {
                        self.r2_items[j].copies.retain(|c| *c != "steel");
                    }
                    self.say("This card was cut again: read back its other parts from the new plate too. Do not keep the plate it replaces.");
                }
            }
        }
        Ok(())
    }

    /// SI-MM's `e` on a public steel copy: cut again from payload `p`, which is still on the
    /// SeedHammer, or is written to it again. `Ok(false)`: that write failed.
    fn r2_cut_again(&mut self, k: usize, p: usize, plans: &[String]) -> R<bool> {
        let (label, kit, value) = {
            let t = &self.r2_items[k];
            (t.label.clone(), t.kit.clone(), t.value.clone())
        };
        let (x, y) = (p + 1, plans.len());
        let digest = plan_digest(&plans[p]);
        loop {
            self.say(&format!(
                "engrave backup \"{label}\" for {kit} again: {value}. Payload {x} of {y} should still be on the SeedHammer: compare digest {digest}, choose this card, cut it again, press Back on the SeedHammer, then press Enter here. If the payload is not there, connect the SeedHammer in BOOTSEL, then type write to write it again:"
            ));
            match trim_eol(&self.ask()?).to_ascii_lowercase().as_str() {
                "" => return Ok(true),
                "write" => {}
                _ => continue,
            }
            if !self.r2_kit_write(&plans[p])? {
                self.say("The SeedHammer write or its readback failed. Check the connection and BOOTSEL mode.");
                return Ok(false);
            }
            self.say(&format!(
                "Payload {x} of {y} is on the SeedHammer again. Compare this digest on the engraver before cutting: {}. Cut this card again, press Back on the SeedHammer, then press Enter here.",
                plan_digest(&plans[p])
            ));
            self.ask()?;
            return Ok(true);
        }
    }

    /// `mr-sitting`, which writes and wipes the kit payload (a test names another program).
    fn r2_kit_program(&self) -> R<PathBuf> {
        match self.kit_program.clone() {
            Some(p) => Ok(p),
            None => std::env::current_exe().map_err(|_| Stop),
        }
    }

    /// `kit-write` of `plan`: `Ok(true)` when it was written and read back.
    fn r2_kit_write(&mut self, plan: &str) -> R<bool> {
        let program = self.r2_kit_program()?;
        let ram = self.ram.as_ref().ok_or(Stop)?;
        ram.put("public-kit.txt", plan.as_bytes())
            .map_err(|_| Stop)?;
        let file = ram.file_path("public-kit.txt");
        self.public_device_used = true;
        Ok(std::process::Command::new(&program)
            .args(["kit-write", "--kit"])
            .arg(file)
            .output()
            .is_ok_and(|o| o.status.success()))
    }

    /// SI-SF for the payload of plates `payload`: `Ok(true)` when its items were made on paper.
    pub(super) fn r2_sf(&mut self, payload: &[usize]) -> R<bool> {
        let list = payload
            .iter()
            .map(|&i| self.plates[i].steel_title())
            .collect::<Vec<_>>()
            .join(", ");
        loop {
            self.say(&format!("The SeedHammer write or its readback failed: {list} are not made. Type a to try again, or f to make them on paper instead:"));
            match trim_eol(&self.ask()?).to_ascii_lowercase().as_str() {
                "a" => return Ok(false),
                "f" => {
                    self.r2_to_paper(payload)?;
                    return Ok(true);
                }
                _ => {}
            }
        }
    }

    /// SI-SF's `f`: every item of `payload` is made on paper at once, with SI-7d's read-back.
    pub(super) fn r2_to_paper(&mut self, payload: &[usize]) -> R<()> {
        for &i in payload {
            self.plates[i].steel = Steel::NoCopy;
            self.r2_steel.retain(|&p| p != i);
            if self.r2_paper_instead(i)? {
                if let Some(k) = self.r2_item_of(i) {
                    self.r2_mark(k, "paper");
                }
            }
        }
        Ok(())
    }

    /// A steel copy made on paper instead: SI-7d, or on the owner-heir route B8, B9 and B9c.
    fn r2_paper_instead(&mut self, i: usize) -> R<bool> {
        if self.moh() {
            return self.moh_paper_fallback(i);
        }
        Ok(matches!(self.r2_copy_secret(i, false, None)?, Copy::Made))
    }

    /// SI-7e's read-back of a written payload: each plate typed back from the steel.
    pub(super) fn r2_steel_readback(&mut self, payload: &[usize]) -> R<()> {
        // E-SIT-87: in the TUI the cutting instructions stay until the plates are cut.
        if self.ui.is_tui() {
            self.say("Wait here until every plate listed above is cut; mr-sitting then asks for each one.");
            self.hold()?;
        }
        let m = payload.len();
        for (n, &i) in payload.iter().enumerate() {
            let label = self.steel_label(i);
            self.say(&format!(
                "steel plate {} of {m}, {label}: once the SeedHammer has cut it, type its ms1 string from the steel (spaces and capitals do not matter), then an empty line.",
                n + 1
            ));
            match self.r2_copy_secret(i, true, Some("paper"))? {
                Copy::Made => {
                    self.plates[i].steel = Steel::Checked;
                    if let Some(k) = self.r2_item_of(i) {
                        self.r2_mark(k, "steel");
                    }
                }
                _ => {
                    self.plates[i].steel = Steel::NoCopy;
                    self.r2_steel.retain(|&p| p != i);
                    if self.r2_paper_instead(i)? {
                        if let Some(k) = self.r2_item_of(i) {
                            self.r2_mark(k, "paper");
                        }
                        // E-SIT-87: what was cut before `f` may still hold the seed.
                        self.say(&format!(
                            "{label} has no steel copy. Now destroy every steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting."
                        ));
                        self.hold()?;
                    }
                }
            }
        }
        Ok(())
    }

    /// SI-7e's public cards on steel: each payload is written, cut, and its items read back before
    /// the next write and before the wipe; a failed write is SI-SF for that payload's items.
    fn r2_public_steel(&mut self, plans: &[String], items: &[usize]) -> R<()> {
        let program = self.r2_kit_program()?;
        // The payloads' records are the inventory's public items, one record each, in list order
        // (`inventory_plans_match`); the SI-7b items come after them and are in no payload. The
        // same card is in several kits, so an item is found by its place, never by its value.
        let mut planned = 0;
        for (p, plan) in plans.iter().enumerate() {
            let records = plan.lines().filter(|l| l.starts_with("record ")).count();
            let mine: Vec<usize> = items.iter().copied().skip(planned).take(records).collect();
            planned += records;
            if mine.is_empty() {
                continue;
            }
            let digest = plan_digest(plan);
            self.ui.named("Engrave the public cards",&format!("Payload {} of {}. Connect one SeedHammer in BOOTSEL, then press Enter to write. Compare this digest on the engraver before cutting: {digest}", p+1, plans.len()));
            for &k in &mine {
                self.extra_storage_hint(k);
            }
            while !trim_eol(&self.ask()?).is_empty() {
                self.say("Press Enter when the SeedHammer is in BOOTSEL.");
            }
            loop {
                if self.r2_kit_write(plan)? {
                    self.say("Compare the digest, cut this payload’s cards, then press Enter.");
                    self.ask()?;
                    let mut rest = mine.as_slice();
                    for n in plan_cards(plan) {
                        let (card, after) = rest.split_at(n.min(rest.len()));
                        self.r2_read_card(card, p, plans)?;
                        rest = after;
                    }
                    break;
                }
                let list = mine
                    .iter()
                    .map(|&k| self.r2_items[k].label.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                self.say(&format!("The SeedHammer write or its readback failed: {list} are not made. Type a to try again, or f to make them on paper instead:"));
                if trim_eol(&self.ask()?).eq_ignore_ascii_case("f") {
                    for &k in &mine {
                        self.r2_copy_public(k, None, false)?;
                    }
                    break;
                }
            }
        }
        // W0 (architect I1/M1): an item in no kit plan (the SI-7b label plate, the md1 card, or
        // every item when `plans` is empty) cannot be written by a payload; it is made on paper,
        // as SI-SF's `f` does, with SI-7d's read-back, so no steel item ends with no copy.
        for &k in items.iter().skip(planned) {
            if self.r2_items[k].copies.is_empty() && !self.r2_items[k].unread {
                self.r2_copy_public(k, None, false)?;
            }
        }
        if self.public_device_used {
            self.ui.named(
                "Clear the public payload",
                "Reconnect the same SeedHammer in BOOTSEL.",
            );
            while self.ask_yn("Overwrite the kit region and check its readback now? (y/n)")? {
                if std::process::Command::new(&program)
                    .arg("kit-wipe")
                    .output()
                    .is_ok_and(|o| o.status.success())
                {
                    self.public_device_used = false;
                    break;
                }
                self.say("Wipe or readback failed. Check the connection and BOOTSEL mode.");
            }
        }
        Ok(())
    }

    /// SI-WORDS: the skip was taken; each seed's words are shown once.
    pub(super) fn words_r2(&mut self) -> R<()> {
        self.at(crate::steps::Id::Backups);
        self.build_plates();
        for k in 0..self.made.len() {
            let m = &self.made[k];
            if matches!(m.kind, Kind::Root { .. }) {
                continue;
            }
            let person = self.person_name(&m.person).to_owned();
            let (title, what) = if matches!(m.kind, Kind::Hot { .. }) {
                (
                    format!("Phone wallet ({person}), not backed up"),
                    "the phone wallet's".to_owned(),
                )
            } else {
                (
                    format!("Seed {} ({person}), not backed up", m.letter),
                    format!("seed {}'s", m.letter),
                )
            };
            let words = Seed::from_entropy(SeedLanguage::English, &m.entropy, "")
                .expect("a seed")
                .words_text();
            let ms1 = Zeroizing::new(
                mr_codec::root::entropy_plate_string(&m.entropy).expect("seed entropy"),
            );
            let entropy = m.entropy.clone();
            self.ui.named(&title, &format!("These are {what} words, shown once. To load a test signer later, write them down now; nothing checks them. Press Enter to go on."));
            self.say_words(&words);
            let r = self.ui.seed_wait(&title, &ms1, &words, &entropy);
            self.out(r)?;
        }
        Ok(())
    }
}
