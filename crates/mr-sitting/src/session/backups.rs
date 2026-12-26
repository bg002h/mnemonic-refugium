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

/// One key's plate on the wallet's cards: the strings of the tied one and of
/// the untied one (the same where a key of the wallet is not known). Either is
/// the wallet's own, whole; strings of both make no plate.
pub(super) struct OwnPlate {
    /// The seat it is bound to.
    pub seat: Option<u8>,
    pub tied: Vec<String>,
    pub untied: Vec<String>,
}

impl OwnPlate {
    /// Whether `held`, the strings of one kit, has nothing of this plate, or
    /// every string of one of the two and none of the other.
    fn whole_in(&self, held: &[&str]) -> bool {
        let has = |s: &String| held.iter().any(|h| record_matches(s, h));
        let all = |own: &[String], other: &[String]| {
            own.iter().all(has) && !other.iter().any(|s| !own.contains(s) && has(s))
        };
        !self.strings().any(has) || all(&self.tied, &self.untied) || all(&self.untied, &self.tied)
    }

    /// The strings of both.
    pub fn strings(&self) -> impl Iterator<Item = &String> {
        self.tied.iter().chain(&self.untied)
    }
}

/// Whether the key plate strings `held` of one kit are whole plates of `own`,
/// and nothing else.
pub(super) fn whole_plates(own: &[OwnPlate], held: &[&str]) -> bool {
    held.iter().all(|h| {
        own.iter()
            .any(|p| p.strings().any(|s| record_matches(s, h)))
    }) && own.iter().all(|p| p.whole_in(held))
}

/// The key plates of `keys` on `cards`, each in both kinds.
pub(super) fn both_plates(
    cards: &[String],
    keys: &[String],
    network: Network,
) -> std::result::Result<Vec<OwnPlate>, mr_codec::api::Failure> {
    use mr_codec::api::{PlateUse, record_plates};
    let of = |purpose| record_plates(cards.to_vec(), keys.to_vec(), network, purpose);
    let strings = |s: &str| s.split_whitespace().map(str::to_owned).collect();
    let bound = |plate: &str| {
        plate
            .split_once('=')
            .and_then(|(b, s)| Some((b.strip_prefix('@')?.parse().ok()?, strings(s))))
    };
    Ok(of(PlateUse::Cut)?
        .iter()
        .zip(&of(PlateUse::Read)?)
        .map(|(tied, untied)| match (bound(tied), bound(untied)) {
            (Some((seat, tied)), Some((_, untied))) => OwnPlate {
                seat: Some(seat),
                tied,
                untied,
            },
            _ => OwnPlate {
                seat: None,
                tied: strings(tied),
                untied: strings(untied),
            },
        })
        .collect())
}

impl Session<'_, '_> {
    /// The wallet's own key plates, tied and untied (`mr create` offers both
    /// of a key): what `api::record_plates` makes of the passed I8's cards and the keys the desktop
    /// minted from (the I8's records, and this sitting's seat records); `None`
    /// when `record_plates` refuses them. It runs on the sitting's own thread
    /// (its 1 MiB stack, spec §2.1), as the closing check's `verify` does: a
    /// 64 MiB `par::STACK_BYTES` spawn fails under the memory lock.
    fn key_plates(&self, i8: &mr_codec::sitting::closing::ClosingIn) -> Option<Vec<OwnPlate>> {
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
        both_plates(&i8.cards, &keys, network).ok()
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

    /// The public values of the inventory are the wallet's own: the `mk1`
    /// items of each kit are whole key plates that `record_plates` makes for
    /// this wallet, each the tied or the untied one, never strings of both,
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
            && (of("mk1").is_empty()
                || self.key_plates(i8).is_some_and(|own| {
                    let kits: std::collections::BTreeSet<&str> =
                        items.iter().map(|(kit, _, _)| kit.as_str()).collect();
                    kits.iter().all(|kit| {
                        let held: Vec<&str> = items
                            .iter()
                            .filter(|(k, _, v)| k == kit && v.starts_with("mk1"))
                            .map(|(_, _, v)| v.as_str())
                            .collect();
                        whole_plates(&own, &held)
                    })
                }))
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

    #[test]
    fn whole_plates_only() {
        let own = |seat, t: [&str; 3], u: [&str; 2]| OwnPlate {
            seat: Some(seat),
            tied: t.map(str::to_owned).to_vec(),
            untied: u.map(str::to_owned).to_vec(),
        };
        let own = [
            own(0, ["mk1ta", "mk1tb", "mk1tc"], ["mk1ua", "mk1ub"]),
            own(1, ["mk1va", "mk1vb", "mk1vc"], ["mk1wa", "mk1wb"]),
        ];
        let ok: [&[&str]; 7] = [
            &[],
            &["mk1ta", "mk1tb", "mk1tc"],
            &["mk1ua", "mk1ub"],
            // One key's plate tied, the other's untied, in any order.
            &["mk1wb", "mk1tc", "mk1ta", "mk1wa", "mk1tb"],
            // As typed: capitals and blanks.
            &["MK1 TA", "mk1tb", "mk1t c"],
            // The strings of a second copy.
            &["mk1ta", "mk1tb", "mk1tc", "mk1ta", "mk1tb", "mk1tc"],
            &["mk1ta", "mk1tb", "mk1tb", "mk1tc"],
        ];
        for held in ok {
            assert!(whole_plates(&own, held), "{held:?}");
        }
        let bad: [&[&str]; 8] = [
            &["mk1ta", "mk1tb"],
            // A string given twice does not stand for the one left out.
            &["mk1ta", "mk1tb", "mk1tb"],
            &["mk1ta", "mk1ub"],
            &["mk1ta", "mk1tb", "mk1ub"],
            // Strings of two keys' plates.
            &["mk1ta", "mk1tb", "mk1vc"],
            // Both whole plates of one key.
            &["mk1ta", "mk1tb", "mk1tc", "mk1ua", "mk1ub"],
            // Another wallet's string beside whole plates.
            &["mk1ta", "mk1tb", "mk1tc", "mk1xa"],
            &["mk1xa"],
        ];
        for held in bad {
            assert!(!whole_plates(&own, held), "{held:?}");
        }
    }
}
