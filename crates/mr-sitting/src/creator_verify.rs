//! Rebuild the recovery relationships from the image and manually entered
//! passphrases. Both the original sitting and the standalone reader call this.
use crate::sheet::Sheet;
use mr_codec::{
    Network,
    header::ChildLength,
    seeds::{Seed, SeedLanguage},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use zeroize::Zeroizing;

const INVALID: &str = "The creator sheet contains invalid recovery metadata.";
const COVERAGE: &str = "The recovered keys did not account for every seat of this wallet.";

#[derive(Deserialize)]
pub(crate) struct Slot<'a> {
    pub(crate) slot: &'a str,
    pub(crate) letter: char,
    pub(crate) person: &'a str,
    pub(crate) role: &'a str,
    pub(crate) words: usize,
    pub(crate) parent: Option<&'a str>,
    pub(crate) index: Option<u32>,
    pub(crate) asks_passphrase: bool,
    pub(crate) fingerprint: Option<&'a str>,
    pub(crate) ms1_sha256: &'a str,
    pub(crate) records: Vec<&'a str>,
    pub(crate) hot_keys: Vec<&'a str>,
}

impl Slot<'_> {
    pub(crate) fn root(&self) -> bool {
        self.slot.starts_with("root ")
    }
    pub(crate) fn hot(&self) -> bool {
        self.slot == "hot"
    }

    pub(crate) fn validate(&self, entropy: &[u8]) -> Result<(), String> {
        if !matches!(self.words, 12 | 24)
            || entropy.len() * 3 / 4 != self.words
            || self.letter != crate::brought::letter_of(entropy)
            || self.parent.is_some() != self.index.is_some()
            || self.person.is_empty()
            || self.person.len() > 64
            || self.person.chars().any(char::is_control)
        {
            return Err(INVALID.into());
        }
        let role_ok = matches!(self.role, "creator" | "cosigner" | "heir" | "executor");
        let valid = if let Some(n) = self.slot.strip_prefix("root ") {
            n.parse::<u32>().is_ok_and(|v| v != 0 && v.to_string() == n)
                && self.letter == 'A'
                && self.words == 24
                && self.parent.is_none()
                && self.fingerprint.is_none()
                && self.asks_passphrase
                && role_ok
                && self.records.is_empty()
                && self.hot_keys.is_empty()
        } else if self.hot() {
            self.parent.is_some()
                && !self.asks_passphrase
                && self.role.is_empty()
                && self.records.is_empty()
                && (4..=5).contains(&self.hot_keys.len())
        } else {
            self.slot == format!("key {}", self.letter)
                && role_ok
                && !self.records.is_empty()
                && self.hot_keys.is_empty()
                && (self.parent.is_some() || self.asks_passphrase)
        };
        if !valid {
            return Err(INVALID.into());
        }
        Ok(())
    }
    /// Reproduce the child whenever the packet contains both ends of a link.
    pub(crate) fn verify_parent(
        &self,
        entropy: &[u8],
        parent: &Slot<'_>,
        parent_entropy: &[u8],
        pass: &str,
        network: Network,
    ) -> Result<(), String> {
        if self.parent != Some(parent.slot) {
            return Err(INVALID.into());
        }
        let index = self.index.ok_or(INVALID)?;
        let words = if self.hot() {
            if parent.root() || parent.hot() {
                return Err(INVALID.into());
            }
            let seed = Seed::from_entropy(SeedLanguage::English, parent_entropy, pass)
                .map_err(|_| INVALID)?;
            let length = if self.words == 12 {
                ChildLength::Words12
            } else {
                ChildLength::Words24
            };
            seed.bip85_child(length, index)
                .map_err(|_| INVALID)?
                .words_text()
        } else {
            // Whether the seed has a passphrase of its own is not judged here: each route has its
            // own rule for it, and the fingerprint, made with the passphrase typed, proves it.
            if !parent.root() || self.letter == 'A' {
                return Err(INVALID.into());
            }
            let root = Zeroizing::new(<[u8; 32]>::try_from(parent_entropy).map_err(|_| INVALID)?);
            let master = mr_codec::root::root_master(&root, pass).map_err(|_| INVALID)?;
            let letter = self.letter as u8 - b'A';
            let child = mr_codec::bip85::grown(&master, mr_codec::root::coin(network), letter)
                .map_err(|_| INVALID)?;
            let mask = mr_codec::seeds::mask_of(parent_entropy);
            if child.index != index {
                return Err(format!(
                    "The recovered root did not reproduce {} at its recorded index.",
                    self.slot
                ));
            }
            if mask != 0 && mask & (1 << (15 - letter)) == 0 {
                return Err(INVALID.into());
            }
            child.words
        };
        if mr_codec::root::words_entropy(&words)
            .as_ref()
            .map(|e| e.as_slice())
            != Some(entropy)
        {
            return Err(format!(
                "The recovered parent did not reproduce {} at its recorded index.",
                self.slot
            ));
        }
        Ok(())
    }
}

pub(crate) fn derived_origin(seed: &Seed, origin: &str, network: Network) -> Result<(), String> {
    let (fp_path, xpub) = origin
        .strip_prefix('[')
        .and_then(|s| s.split_once(']'))
        .ok_or(INVALID)?;
    let (fp, path) = fp_path.split_once('/').ok_or(INVALID)?;
    if seed.master_fingerprint().to_string() != fp {
        return Err(COVERAGE.into());
    }
    let path = format!("m/{path}").parse().map_err(|_| INVALID)?;
    if seed
        .xpub_at(&path, network)
        .map_err(|_| INVALID)?
        .to_string()
        != xpub
    {
        return Err(COVERAGE.into());
    }
    Ok(())
}

/// Verify one captured frame against the manifest extracted from that frame.
/// Callers also validate its public wallet records and, during creation, bind
/// the manifest to the currently minted wallet before reporting success.
pub(crate) fn verify(
    manifest: &Value,
    sheet: &Sheet,
    pass: impl FnMut(&str) -> Result<Zeroizing<String>, String>,
) -> Result<(), String> {
    if !matches!(
        manifest["scope"].as_str(),
        Some("creator" | "creator-with-external")
    ) {
        return Err("A complete creator sheet is required.".into());
    }
    if !manifest["plan_id"].as_str().is_some_and(|id| {
        id.len() == 8
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }) {
        return Err(INVALID.into());
    }
    let network = manifest["network"]
        .as_str()
        .ok_or(INVALID)?
        .parse()
        .map_err(|_| INVALID)?;
    let slots = Vec::<Slot>::deserialize(&manifest["seeds"]).map_err(|_| INVALID)?;
    let ids = slots
        .iter()
        .map(|slot| slot.ms1_sha256.to_owned())
        .collect::<Vec<_>>();
    let entropies = sheet.bind_seeds(&ids)?;
    let public = Vec::<&str>::deserialize(&manifest["public_records"]).map_err(|_| INVALID)?;
    let cards = public
        .iter()
        .filter(|s| s.starts_with("mr1"))
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let card = mr_codec::chunked::decode_strings(&cards, network)
        .map_err(|e| mr_codec::error::version_text_or(&e, INVALID))?;
    // The card commits to the phone child even when it occupies no seat.
    let history = mr_codec::history::HistoryCard::from_card(&card, &[]).map_err(|_| INVALID)?;
    match (history.child, slots.iter().find(|slot| slot.hot())) {
        (None, None) => {}
        (Some(entry), Some(slot))
            if slot.parent == Some(format!("key {}", char::from(b'A' + entry.parent)).as_str())
                && slot.letter == char::from(b'A' + entry.child.child_letter)
                && slot.index == Some(u32::from(entry.child.index))
                && slot.words == entry.child.length.words() as usize => {}
        _ => return Err("The phone seed and the wallet card disagree.".into()),
    }
    let external: Vec<usize> = match manifest["scope"].as_str() {
        Some("creator-with-external") => {
            let seats: Vec<usize> =
                serde_json::from_value(manifest["external_seats"].clone()).map_err(|_| INVALID)?;
            if seats.is_empty()
                || seats.len() >= card.seat_letters.len()
                || seats.windows(2).any(|p| p[0] >= p[1])
                || seats.iter().any(|&n| n >= card.seat_letters.len())
            {
                return Err(COVERAGE.into());
            }
            seats
        }
        _ if manifest.get("external_seats").is_none() => vec![],
        _ => return Err(COVERAGE.into()),
    };
    verify_slots(
        &slots,
        &entropies,
        &public,
        &card.seat_letters,
        &external,
        network,
        pass,
    )
}

fn verify_slots(
    slots: &[Slot<'_>],
    entropies: &[&[u8]],
    public: &[&str],
    letters: &[u8],
    external: &[usize],
    network: Network,
    mut pass: impl FnMut(&str) -> Result<Zeroizing<String>, String>,
) -> Result<(), String> {
    if slots.is_empty() || slots.len() != entropies.len() || letters.is_empty() {
        return Err(INVALID.into());
    }
    let mut by_slot = BTreeMap::new();
    for (i, (slot, ent)) in slots.iter().zip(entropies).enumerate() {
        slot.validate(ent)?;
        if by_slot.insert(slot.slot, i).is_some() {
            return Err(INVALID.into());
        }
    }
    let mut public_seats = BTreeMap::new();
    for record in public.iter().filter(|s| s.starts_with('@')) {
        let (number, origin) = record[1..].split_once('=').ok_or(INVALID)?;
        let index: usize = number.parse().map_err(|_| INVALID)?;
        if index.to_string() != number || public_seats.insert(index, origin).is_some() {
            return Err(INVALID.into());
        }
    }
    if !public_seats.keys().copied().eq(0..letters.len()) {
        return Err(COVERAGE.into());
    }
    let mut passes = Vec::with_capacity(slots.len());
    for slot in slots {
        passes.push(if slot.asks_passphrase {
            pass(slot.slot)?
        } else {
            Zeroizing::new(String::new())
        });
    }
    let mut covered: BTreeSet<usize> = external.iter().copied().collect();
    let mut grown_masks = BTreeMap::<usize, u16>::new();
    for (i, (slot, entropy)) in slots.iter().zip(entropies).enumerate() {
        if slot.root() {
            continue;
        }
        let seed =
            Seed::from_entropy(SeedLanguage::English, entropy, &passes[i]).map_err(|_| INVALID)?;
        if slot.fingerprint != Some(seed.master_fingerprint().to_string().as_str()) {
            return Err(format!(
                "The recovered seed and passphrase did not reproduce {}.",
                slot.slot
            ));
        }
        if let Some(parent) = slot.parent {
            let j = *by_slot.get(parent).ok_or(INVALID)?;
            slot.verify_parent(entropy, &slots[j], entropies[j], &passes[j], network)?;
            if !slot.hot() {
                *grown_masks.entry(j).or_default() |= 1 << (15 - (slot.letter as u8 - b'A'));
            }
        }
        for line in &slot.records {
            let (j, origin) = line
                .strip_prefix('@')
                .and_then(|s| s.split_once('='))
                .ok_or(INVALID)?;
            let seat: usize = j.parse().map_err(|_| INVALID)?;
            if seat.to_string() != j
                || letters.get(seat) != Some(&seed.letter())
                || public_seats.get(&seat) != Some(&origin)
                || !covered.insert(seat)
            {
                return Err(COVERAGE.into());
            }
            derived_origin(&seed, origin, network)?;
        }
        if slot.hot() {
            for (i, origin) in slot.hot_keys.iter().enumerate() {
                if i < 4 {
                    let prefix = format!(
                        "[{}/{}h/{}h/0h]",
                        seed.master_fingerprint(),
                        [86, 84, 49, 44][i],
                        mr_codec::root::coin(network)
                    );
                    if !origin.starts_with(&prefix) {
                        return Err(INVALID.into());
                    }
                }
                derived_origin(&seed, origin, network)?;
                if i == 4 {
                    let (&seat, _) = public_seats
                        .iter()
                        .find(|(_, s)| s == &origin)
                        .ok_or(COVERAGE)?;
                    if letters[seat] != seed.letter() || !covered.insert(seat) {
                        return Err(COVERAGE.into());
                    }
                }
            }
        }
    }
    for (i, slot) in slots.iter().enumerate().filter(|(_, slot)| slot.root()) {
        let mask = mr_codec::seeds::mask_of(entropies[i]);
        let grown = grown_masks
            .get(&i)
            .ok_or_else(|| format!("{} has no recoverable child.", slot.slot))?;
        if mask != 0 && *grown != mask {
            return Err("The seed set does not match its root's letter mask.".into());
        }
    }
    if covered.len() != letters.len() {
        return Err(COVERAGE.into());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
