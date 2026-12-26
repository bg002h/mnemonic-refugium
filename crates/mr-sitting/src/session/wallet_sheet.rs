//! Bind the recovery sheet to the completed mint, including the assignment of every public key.
use super::*;
use std::collections::BTreeMap;
use std::io::Read;

const INVALID: &str = "The recovery records do not reconstruct the verified wallet.";
type HolderRecords = (String, String, Vec<String>, Vec<String>);
const MISSING: &str = "No matching holder packet from the minted wallet is available.";
type KitMap = (String, Vec<HolderRecords>);

/// Apply the same compressed-public-key identity rule as the policy compiler.
fn require_distinct_seats<K: std::fmt::Display + Copy>(
    seats: impl IntoIterator<Item = (K, [u8; 33])>,
) -> Result<(), String> {
    let mut seen = BTreeMap::new();
    for (seat, key) in seats {
        if let Some(first) = seen.insert(key, seat) {
            return Err(format!(
                "seats @{first} and @{seat} have the same signing public key"
            ));
        }
    }
    Ok(())
}

/// The same canonical records are consumed by the offline reader and the desktop's public-kit importer.
pub(crate) fn wallet_records(
    network: Network,
    cards: &[String],
    records: &[String],
) -> Result<Vec<String>, String> {
    let card = mr_codec::chunked::decode_strings(cards, network)
        .map_err(|e| mr_codec::error::version_text_or(&e, INVALID))?;
    let mut seats = BTreeMap::new();
    for line in records {
        let (seat, origin) = line
            .strip_prefix('@')
            .and_then(|l| l.split_once("=["))
            .ok_or(INVALID)?;
        let j: usize = seat.parse().map_err(|_| INVALID)?;
        let (_, xpub) = origin.split_once(']').ok_or(INVALID)?;
        let key = xpub.parse().map_err(|_| INVALID)?;
        if seat != j.to_string() || seats.insert(j, (line, key)).is_some() {
            return Err(INVALID.into());
        }
    }
    if seats.is_empty()
        || seats.len() != card.seat_letters.len()
        || !seats.keys().copied().eq(0..seats.len())
    {
        return Err(INVALID.into());
    }
    // record_plates validates each explicit binding's path and card-origin requirements.
    use mr_codec::api::{PlateUse, record_plates};
    record_plates(cards.to_vec(), records.to_vec(), network, PlateUse::Read)
        .map_err(|_| INVALID)?;
    // A card can embed the actual public key and chain code for a seat.
    // Its fingerprint and path alone cannot establish that key's identity.
    let assigned = card.card_seats();
    for (seat, expected) in assigned.xpubs.iter().enumerate() {
        if let Some(expected) = expected {
            let actual = seats.get(&seat).ok_or(INVALID)?.1;
            if mr_codec::render::seat_key(expected) != mr_codec::render::seat_key(&actual) {
                return Err(INVALID.into());
            }
        }
    }
    require_distinct_seats(
        seats
            .iter()
            .map(|(&seat, (_, key))| (seat, key.public_key.serialize())),
    )?;
    let keys: Vec<_> = seats.values().map(|(_, k)| *k).collect();
    let id = card.set_id();
    let mut out = cards.to_vec();
    out.push(format!("card digest: {}", card.digest()));
    for (j, (line, _)) in seats {
        out.push(line.clone());
        let check = mr_codec::render::seat_check_xpubs(
            id.as_bytes(),
            j.try_into().map_err(|_| INVALID)?,
            &keys,
        );
        out.push(format!("--seat-check {id}:@{j}={check}"));
    }
    Ok(out)
}

impl Session<'_, '_> {
    pub(super) fn check_sitting_seat_keys(&self) -> Result<(), String> {
        let hot = self.hot_block(&|_| false);
        let hot_seat = match hot.as_ref().and_then(|h| h.seat.map(|seat| (seat, h))) {
            Some((seat, h)) => {
                let (_, key) = h
                    .keys
                    .last()
                    .and_then(|record| record.split_once(']'))
                    .ok_or(INVALID)?;
                Some((seat, key))
            }
            None => None,
        };
        let mut keys = Vec::new();
        for (seat, text) in self
            .made
            .iter()
            .flat_map(|m| &m.records)
            .map(|r| (r.seat, r.xpub.as_str()))
            .chain(hot_seat)
        {
            let key = text.parse().map_err(|_| INVALID)?;
            keys.push((seat, mr_codec::render::seat_key(&key).1));
        }
        require_distinct_seats(keys)
    }

    /// Transfer public verification codes only after the complete frame was checked.
    pub(super) fn publish_creator_receipt(&self) -> Result<(), String> {
        let wallet = self.passed_i8.as_ref().ok_or(INVALID)?;
        let (hb, _) = self.last_hb.as_ref().ok_or(INVALID)?;
        let path = self
            .inp
            .closing_out
            .ok_or(INVALID)?
            .with_extension("creator-check.json");
        let mut codes = BTreeMap::new();
        let mut add = |id: String, fp: &str| {
            let code = mr_codec::sitting::verify_code(&hb.plan_sha256, &id, fp);
            codes.insert(id, code);
        };
        for root in &hb.roots {
            let children = root
                .children
                .iter()
                .map(|c| c.fingerprint.as_str())
                .collect::<Vec<_>>()
                .join(",");
            add(format!("root {}", root.number), &children);
        }
        for key in &hb.keys {
            add(format!("key {}", key.letter), &key.fingerprint);
        }
        if let Some(hot) = &hb.hot {
            let first = hot
                .keys
                .first()
                .and_then(|k| k.strip_prefix('['))
                .and_then(|k| k.split('/').next())
                .ok_or(INVALID)?;
            add("hot".into(), first);
        }
        let binding = sha256_hex(&mr_codec::sitting::closing::write_i8(wallet));
        let bytes = serde_json::to_vec(&(binding, codes)).map_err(|_| INVALID)?;
        wipe::write_atomic(&path, &bytes)
            .map_err(|_| "Could not write the wallet's public verification receipt.".to_owned())?;
        Ok(())
    }

    pub(super) fn creator_wallet_records(&self) -> Result<Vec<String>, String> {
        let wallet = self
            .passed_i8
            .as_ref()
            .ok_or("Mint and check the wallet before making its complete recovery sheet.")?;
        let mut keys = wallet.records.clone();
        for r in self.made.iter().flat_map(|m| m.records.iter()) {
            keys.push(format!(
                "@{}=[{}/{}]{}",
                r.seat, r.fingerprint, r.path, r.xpub
            ));
        }
        if let Some(seat) = self.inp.plan.hot.as_ref().and_then(|h| h.seat.as_ref()) {
            let hot = self.hot_block(&|_| false).ok_or(INVALID)?;
            let origin = hot.keys.last().ok_or(INVALID)?;
            let record = format!("@{}={origin}", seat.seat);
            if !keys.contains(&record) {
                keys.push(record);
            }
        }
        wallet_records(
            self.inp.network.parse().map_err(|_| INVALID)?,
            &wallet.cards,
            &keys,
        )
    }

    fn minted_holders(&self) -> Result<Vec<HolderRecords>, String> {
        use std::os::unix::fs::OpenOptionsExt;
        let wallet = self.passed_i8.as_ref().ok_or(INVALID)?;
        let path = self
            .inp
            .closing_in
            .ok_or(INVALID)?
            .with_extension("holder-kits.json");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(path)
            .map_err(|_| MISSING)?;
        if !file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 4_194_304)
        {
            return Err(MISSING.into());
        }
        let mut bytes = Vec::new();
        file.take(4_194_305)
            .read_to_end(&mut bytes)
            .map_err(|_| MISSING)?;
        if self.offline.is_some()
            && self
                .finalized
                .as_ref()
                .and_then(|p| p["holders"].as_str())
                .map(str::as_bytes)
                != Some(bytes.as_slice())
        {
            return Err(MISSING.into());
        }
        let (binding, kits): KitMap = serde_json::from_slice(&bytes).map_err(|_| MISSING)?;
        let mut owners = std::collections::BTreeSet::new();
        if bytes.len() > 4_194_304
            || binding != sha256_hex(&mr_codec::sitting::closing::write_i8(wallet))
            || kits.iter().any(|(p, r, _, _)| {
                p.is_empty()
                    || p.len() > 128
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    || !matches!(r.as_str(), "creator" | "cosigner" | "heir" | "executor")
                    || !owners.insert((p, r))
            })
        {
            return Err(MISSING.into());
        }
        Ok(kits)
    }

    pub(super) fn holder_sheet_owners(&self) -> Result<Vec<(String, String)>, String> {
        Ok(self
            .minted_holders()?
            .into_iter()
            .map(|(p, r, _, _)| (p, r))
            .collect())
    }

    pub(super) fn holder_has_emergency(&self, person: &str, role: &str, letter: char) -> bool {
        role == "creator"
            && self.minted_holders().is_ok_and(|kits| {
                kits.iter().any(|(p, r, _, slots)| {
                    p == person && r == role && slots.contains(&format!("seed {letter}"))
                })
            })
    }

    pub(super) fn holder_has_hot(&self, person: &str, role: &str) -> bool {
        self.inp
            .plan
            .hot
            .as_ref()
            .is_some_and(|h| h.holder == person)
            && self.minted_holders().is_ok_and(|kits| {
                let mut matches = kits
                    .iter()
                    .filter(|(_, _, _, slots)| slots.iter().any(|s| s.starts_with("hot ")));
                matches
                    .next()
                    .is_some_and(|(p, r, _, _)| p == person && r == role)
                    && matches.next().is_none()
            })
    }

    pub(super) fn holder_wallet_records(
        &self,
        person: &str,
        role: &str,
    ) -> Result<Vec<String>, String> {
        let wallet = self.passed_i8.as_ref().ok_or(INVALID)?;
        let (_, _, values, _) = self
            .minted_holders()?
            .into_iter()
            .find(|(p, r, _, _)| p == person && r == role)
            .ok_or(MISSING)?;
        let creator = self.creator_wallet_records()?;
        let keys: Vec<String> = creator
            .iter()
            .filter(|r| r.starts_with('@'))
            .cloned()
            .collect();
        let plates = super::backups::both_plates(
            &wallet.cards,
            &keys,
            self.inp.network.parse().map_err(|_| INVALID)?,
        )
        .map_err(|_| INVALID)?;
        let mut allowed: std::collections::BTreeSet<_> = creator.into_iter().collect();
        for plate in &plates {
            let seat = plate.seat.ok_or(INVALID)?;
            allowed.extend(plate.strings().map(|c| format!("@{seat}={c}")));
        }
        // The kit's key plates are whole, each the tied or the untied one.
        let held: Vec<&str> = values
            .iter()
            .filter_map(|v| v.strip_prefix('@')?.split_once('='))
            .map(|(_, s)| s)
            .filter(|s| s.starts_with("mk1"))
            .collect();
        if !super::backups::whole_plates(&plates, &held) {
            return Err(MISSING.into());
        }
        let id = mr_codec::chunked::decode_strings(
            &wallet.cards,
            self.inp.network.parse().map_err(|_| INVALID)?,
        )
        .map_err(|_| INVALID)?
        .set_id()
        .to_string();
        if !values.iter().all(|r| {
            if allowed.contains(r) {
                return true;
            }
            if r.starts_with(mr_codec::seatkey::PREFIX) && !r.contains(['\r', '\n']) {
                // A minted holder note may omit the fingerprint. The checked card's
                // seat record supplies it only if the path and entire xpub match.
                if let Ok(parsed) = mr_codec::seatkey::parse(r) {
                    let [key] = parsed.as_slice() else {
                        return false;
                    };
                    let start = format!("@{}=[", key.seat);
                    if let Some(origin) = allowed.iter().find(|s| s.starts_with(&start)) {
                        let Some((authority, xpub)) = origin[start.len()..].split_once(']') else {
                            return false;
                        };
                        let Some((fp, path)) = authority.split_once('/') else {
                            return false;
                        };
                        // Compare decoded BIP32 values: kits may print 1' where I2 uses 1h.
                        return path.parse().ok().as_ref() == Some(&key.path)
                            && xpub.parse().ok().as_ref() == Some(&key.xpub)
                            && key
                                .fingerprint
                                .is_none_or(|actual| fp.parse().ok() == Some(actual));
                    }
                }
            }
            if let Some(arg) = r
                .strip_prefix("--seat-check ")
                .and_then(|r| mr_codec::seatcheck::parse(r).ok())
            {
                return arg
                    .set_id
                    .as_ref()
                    .is_some_and(|prefix| id.starts_with(prefix))
                    && allowed.contains(&format!("--seat-check {id}:@{}={}", arg.seat, arg.check));
            }
            false
        }) {
            return Err(MISSING.into());
        }
        Ok(values)
    }
}
