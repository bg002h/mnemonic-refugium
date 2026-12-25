//! Match each finished copy to the public inventory from the desktop.
use super::*;
use std::io::Read;

type Item = (String, String, String);
pub(super) type Inventory = (String, Vec<Item>, Vec<String>);

fn public_value(s: &str) -> bool {
    ["mk1", "mr1", "md1"]
        .iter()
        .any(|prefix| s.starts_with(prefix))
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ')
}

pub(super) fn record_matches(expected: &str, supplied: &str) -> bool {
    let chars = |b: u8| !b.is_ascii_whitespace();
    expected
        .bytes()
        .filter(|b| chars(*b))
        .map(|b| b.to_ascii_lowercase())
        .eq(supplied
            .bytes()
            .filter(|b| chars(*b))
            .map(|b| b.to_ascii_lowercase()))
}

/// The key plates of `keys` on `cards`, the tied ones and then the untied
/// ones: a key's plate of either kind is the wallet's own.
pub(super) fn both_plates(
    cards: &[String],
    keys: &[String],
    network: Network,
) -> std::result::Result<Vec<String>, mr_codec::api::Failure> {
    use mr_codec::api::{PlateUse, record_plates};
    let mut plates = record_plates(cards.to_vec(), keys.to_vec(), network, PlateUse::Cut)?;
    plates.extend(record_plates(
        cards.to_vec(),
        keys.to_vec(),
        network,
        PlateUse::Read,
    )?);
    Ok(plates)
}

impl Session<'_, '_> {
    /// Every `mk1` string the wallet's own key plates can be, tied and untied
    /// (`mr create` offers both of a key): each string of
    /// `api::record_plates` of the passed I8's cards and the keys the desktop
    /// minted from (the I8's records, and this sitting's seat records); `None`
    /// when `record_plates` refuses them. It runs on the sitting's own thread
    /// (its 1 MiB stack, spec §2.1), as the closing check's `verify` does: a
    /// 64 MiB `par::STACK_BYTES` spawn fails under the memory lock.
    fn key_plate_strings(&self, i8: &mr_codec::sitting::closing::ClosingIn) -> Option<Vec<String>> {
        let network: Network = self.inp.network.parse().ok()?;
        let mut keys = i8.records.clone();
        for m in &self.made {
            for r in &m.records {
                keys.push(format!(
                    "@{}=[{}/{}]{}",
                    r.seat, r.fingerprint, r.path, r.xpub
                ));
            }
        }
        let plates = both_plates(&i8.cards, &keys, network).ok()?;
        Some(
            plates
                .iter()
                .flat_map(|plate| {
                    plate
                        .split_once('=')
                        .filter(|(binding, _)| binding.starts_with('@'))
                        .map_or(plate.as_str(), |(_, strings)| strings)
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .collect(),
        )
    }

    /// Every string of the wallet's (0, 0) md1 card, rebuilt from the passed
    /// I8's mr1 cards as `mr` prints it; `None` when they do not read.
    pub(super) fn md1_card_strings(
        &self,
        i8: &mr_codec::sitting::closing::ClosingIn,
    ) -> Option<Vec<String>> {
        let network: Network = self.inp.network.parse().ok()?;
        let card = mr_codec::chunked::decode_strings(&i8.cards, network).ok()?;
        Some(card.md1_00().ok()?.strings)
    }

    /// The public values of the inventory are the wallet's own: every `mk1`
    /// item is a string of a key plate `record_plates` makes for this wallet
    /// and every `md1` item is a string of the wallet's (0, 0) md1 card (the
    /// `mr1` items are checked against the I8's cards by the caller). A
    /// string that is not among them, as a damaged or another wallet's
    /// string is, refuses the inventory.
    fn public_values_are_the_wallets(
        &self,
        i8: &mr_codec::sitting::closing::ClosingIn,
        items: &[Item],
    ) -> bool {
        let of = |prefix: &str| {
            items
                .iter()
                .map(|(_, _, v)| v.as_str())
                .filter(|v| v.starts_with(prefix))
                .collect::<Vec<_>>()
        };
        let among = |values: &[&str], own: &dyn Fn() -> Option<Vec<String>>| {
            values.is_empty()
                || own().is_some_and(|own| {
                    values
                        .iter()
                        .all(|v| own.iter().any(|o| record_matches(o, v)))
                })
        };
        among(&of("md1"), &|| self.md1_card_strings(i8))
            && among(&of("mk1"), &|| self.key_plate_strings(i8))
    }

    pub(super) fn kit_inventory(&mut self) -> Option<Inventory> {
        let i8 = self.passed_i8.as_ref()?;
        let path = self.inp.closing_in?.with_extension("kits.json");
        let f = std::fs::File::open(path).ok()?;
        let mut bytes = Vec::new();
        f.take(4_194_305).read_to_end(&mut bytes).ok()?;
        if self.offline.is_some()
            && self
                .finalized
                .as_ref()
                .and_then(|p| p["inventory"].as_str())
                .map(str::as_bytes)
                != Some(bytes.as_slice())
        {
            return None;
        }
        let data = serde_json::from_slice::<Inventory>(&bytes).ok();
        if let Some((binding, items, plans)) = data {
            if bytes.len() <= 4_194_304
                && !items.is_empty()
                && items.len() <= 4096
                && crate::kit::inventory_plans_match(
                    &plans,
                    &items
                        .iter()
                        .filter(|(_, _, v)| public_value(v))
                        .map(|(_, _, v)| v.as_str())
                        .collect::<Vec<_>>(),
                )
                && binding == sha256_hex(&mr_codec::sitting::closing::write_i8(i8))
                && items
                    .iter()
                    .filter(|(_, _, v)| v.starts_with("mr1"))
                    .all(|(_, _, v)| i8.cards.iter().any(|c| record_matches(c, v)))
                && self.public_values_are_the_wallets(i8, &items)
                // Owner-heir (MOH 3.2 "Not shown", build impact 8, D5): the sitting's inventory
                // lists secret backups only; a public item is the GUI's (A10, K1 to K3) and has no
                // read-back here, so its receipt could never be written.
                && !(self.moh() && items.iter().any(|(_, _, v)| public_value(v)))
                && items.iter().all(|(kit, label, value)| {
                    [kit, label, value]
                        .iter()
                        .all(|s| !s.is_empty() && !s.chars().any(char::is_control))
                        && (public_value(value)
                            || ["seed ", "hot ", "root "]
                                .iter()
                                .any(|p| value.starts_with(p)))
                })
            {
                return Some((sha256_hex(&bytes), items, plans));
            }
        }
        self.say("This kit inventory could not be matched to the wallet. The sitting cannot continue. No physical checks will be reported to the desktop.");
        None
    }

    pub(super) fn plate_index(&self, slot: &str) -> Option<usize> {
        self.plates.iter().position(|p| match p.plate {
            Plate::Key(l) => slot == format!("seed {l}"),
            Plate::Root(n) => slot == format!("root {n}"),
            Plate::Hot => slot == format!("hot {}", self.made[p.key].letter),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_every_character_of_each_public_part() {
        assert!(record_matches("mr1abcde", "MR1 ABCDE"));
        assert!(!record_matches("mk1abcde", "mk1abcd"));
        assert!(!record_matches("mr1abcde", "mr1abcdf"));
    }
}
