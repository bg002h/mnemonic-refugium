//! Recover a single wallet card from native plates. Identity evidence is supplied
//! by the card, derived seeds, or an independently recorded seat check.
use crate::sheet::Sheet;
use mk_codec::string_layer::{StringLayerHeader, decode_string};
use mr_codec::{
    Network, api,
    error::{mk_version_text, version_text_or},
    plates::{self, KeyInput, SeatVerb},
    seating::{self, SeatingCard, SeatingInputs},
    seeds::{PassphraseKey, SeedOptions, read_seeds},
};
use std::collections::{BTreeMap, BTreeSet};
use zeroize::Zeroizing;

pub(crate) struct Plates {
    pub cards: Vec<String>,
    keys: Vec<(Option<u8>, Vec<String>)>,
}

impl Plates {
    pub fn read(sheet: &Sheet) -> Result<Self, String> {
        // An `ms1` of another release is named first, as `scanner_batch` does.
        if let Some(text) = sheet.unread_ms1() {
            return Err(text);
        }
        // Reject raw, unrecognized or noncanonical QR data beside native records.
        sheet.scanner_text()?;
        if sheet.public.len() > 1024 || sheet.seeds.len() > 64 {
            return Err("Too many native wallet records.".into());
        }
        let mut cards = BTreeSet::new();
        let mut groups = BTreeMap::new();
        // One entry a key plate, in the order the plates were read: that
        // order numbers them.
        let mut keys = Vec::new();
        let mut seen = BTreeSet::new();
        for bytes in &sheet.public {
            let line = std::str::from_utf8(bytes).map_err(|_| "Unreadable plate.")?;
            if line.len() > 4096 || !line.bytes().all(|b| b.is_ascii_graphic()) {
                return Err("Invalid characters or length in a native plate.".into());
            }
            if !seen.insert(line) {
                continue;
            }
            if line.starts_with("mr1") {
                cards.insert(line.to_owned());
                continue;
            }
            let (bound, code) = match line.split_once('=') {
                Some((prefix, code)) => {
                    let n = prefix
                        .strip_prefix('@')
                        .and_then(|s| s.parse::<u8>().ok())
                        .ok_or("Invalid MK1 seat label.")?;
                    if format!("@{n}") != prefix {
                        return Err("Invalid MK1 seat label.".into());
                    }
                    (Some(n), code)
                }
                None => (None, line),
            };
            let data = decode_string(code).map_err(|e| {
                mk_version_text(&e).unwrap_or_else(|| {
                    "Unexpected or damaged native record. Rescan the original plate.".into()
                })
            })?;
            match StringLayerHeader::from_5bit_symbols(data.data())
                .map_err(|e| mk_version_text(&e).unwrap_or_else(|| "Invalid MK1 header.".into()))?
                .0
            {
                StringLayerHeader::SingleString { .. } => keys.push((bound, vec![code.to_owned()])),
                StringLayerHeader::Chunked {
                    chunk_set_id,
                    total_chunks,
                    chunk_index,
                    ..
                } => {
                    let (at, total, chunks) = groups.entry(chunk_set_id).or_insert_with(|| {
                        // Filled below, once every piece is read.
                        keys.push((None, Vec::new()));
                        (keys.len() - 1, total_chunks, BTreeMap::new())
                    });
                    let label: &mut Option<u8> = &mut keys[*at].0;
                    if label.is_some() && bound.is_some() && *label != bound
                        || *total != total_chunks
                        || chunk_index >= *total
                    {
                        return Err("Conflicting MK1 pieces. Check the original plates.".into());
                    }
                    *label = label.or(bound);
                    if chunks
                        .insert(chunk_index, code)
                        .is_some_and(|old| old != code)
                    {
                        return Err("Two different MK1 pieces have the same index.".into());
                    }
                }
                _ => return Err("Unsupported MK1 encoding.".into()),
            }
        }
        for (id, (at, total, chunks)) in groups {
            if let Some(i) = (0..total).find(|i| !chunks.contains_key(i)) {
                return Err(format!(
                    "Still needed: MK1 piece {} of {total} for set {id:x}.",
                    i + 1
                ));
            }
            keys[at].1 = chunks.into_values().map(str::to_owned).collect();
        }
        let mut cards: Vec<_> = cards.into_iter().collect();
        if cards.is_empty() {
            return Err("Still needed: MR1 wallet card.".into());
        }
        if cards.len() > 1 {
            cards.sort_by_key(|s| mr_codec::chunked::read_chunk(s).map_or(0, |c| c.header.index));
        }
        Ok(Self { cards, keys })
    }

    fn keys(&self, network: Network) -> Result<(Vec<KeyInput>, BTreeMap<u8, usize>), String> {
        let mut keys = Vec::new();
        let mut bindings = BTreeMap::new();
        for (bound, parts) in &self.keys {
            let k = keys.len() + 1;
            let values = parts.iter().map(String::as_str).collect::<Vec<_>>();
            let key = plates::read_key(k, &values)
                .map_err(|e| version_text_or(&e, "Incomplete or invalid MK1 plate."))?;
            let joined = parts.join(" ");
            let data = bound.map_or_else(|| joined.clone(), |n| format!("@{n}={joined}"));
            let verdict = api::verify_plate(self.cards.clone(), data, network)
                .map_err(|_| "Card or plate cannot be read on this network.")?;
            if !matches!(verdict, api::PlateVerdict::Read(check) if check.problem.is_none()) {
                return Err("An MK1 plate disagrees with the card, path or seat binding.".into());
            }
            if let Some(n) = bound {
                if bindings.insert(*n, k).is_some() {
                    return Err(format!("Two plates claim seat @{n}."));
                }
            }
            keys.push(key);
        }
        Ok((keys, bindings))
    }
}

pub(crate) enum Prompt {
    Password(String),
    SeatCheck { seat: u8, set: String },
}

pub(crate) struct Recovered {
    pub records: Vec<String>,
    pub public_only: Vec<u8>,
    /// The key plates name no wallet, or the one they name was not compared:
    /// said beside the result.
    pub warning: Option<String>,
}

impl Recovered {
    pub fn covers_local_seats(&self, external: &BTreeSet<u8>) -> bool {
        self.public_only.iter().all(|n| external.contains(n))
    }
}
pub(crate) fn recover(
    sheet: &Sheet,
    network: Network,
    mut prompt: impl FnMut(Prompt) -> Result<Zeroizing<String>, String>,
) -> Result<Recovered, String> {
    let plates = Plates::read(sheet)?;
    let card = mr_codec::chunked::decode_strings(&plates.cards, network)
        .map_err(|e| format!("Cannot read the complete MR1 wallet card: {e}"))?;
    if mr_codec::network::check_card_network(&card, network, true, plates::Rerun::Bare)
        .map_err(|_| "Cannot confirm card network.")?
        .is_some()
    {
        return Err("The encoded coin type disagrees with the selected wallet network.".into());
    }
    let history = mr_codec::history::HistoryCard::from_card(&card, &[])
        .map_err(|_| "Invalid wallet card.")?;
    if card.header.link.is_some() {
        return Err(
            "This is a linked MR1 card. Recover the card chain together with mr export --card."
                .into(),
        );
    }
    let sc = SeatingCard::of(&card, network);
    let paths = sc.paths().map_err(|_| "Invalid wallet paths.")?;
    let (keys, bindings) = plates.keys(network)?;
    let seeds = signing_seeds(sheet, &card, network, &mut prompt)?;
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.keys = &keys;
    if !seeds.seeds.is_empty() {
        inputs.seeds = Some(&seeds);
    }
    // Verify may leave a seat unconfirmed; handle that below with independent evidence.
    let mut seats = seating::seat(&sc, &inputs)
        .map_err(|_| "A seed, passphrase or plate does not match this wallet. Check the inputs.")?;
    seats
        .apply_bindings(&sc, &bindings, &keys)
        .map_err(|_| "Conflicting seat assignment.")?;
    if !seats.extra_seeds.is_empty() || !seats.fingerprint_disputed.is_empty() {
        return Err("An input seed or fingerprint disagrees with the card.".into());
    }
    let set = card.set_id().to_string();
    let mut records = Vec::new();
    let mut public_only = Vec::new();
    let mut required = Vec::new();
    let private_seats = confirm_private_inputs(&seats, &seeds, &history, network)?;
    for (i, fill) in seats.seats.iter().enumerate() {
        let n = i as u8;
        let f = fill.as_ref().ok_or_else(|| {
            format!(
                "Still needed: a seed or MK1 plate for seat @{i} (key {}).",
                char::from(b'A' + card.seat_letters[i])
            )
        })?;
        let private = private_seats.contains(&n);
        if !private {
            public_only.push(n);
        }
        if sc.keyed_xpub(n).is_none() && (!private || !f.confirmed() || seats.untied.contains(&n)) {
            required.push(n);
        }
        let fp = f
            .master_fingerprint
            .or_else(|| sc.fingerprint(n))
            .unwrap_or_default();
        records.push(format!("@{i}=[{fp}/{}]{}", paths[i], f.xpub));
    }
    // Every scanned plate must agree with the actual seated key, including on keyed cards.
    for key in &keys {
        let count = seats
            .seats
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                paths[*i] == key.path
                    && f.as_ref().is_some_and(|f| {
                        mr_codec::render::seat_key(&f.xpub) == mr_codec::render::seat_key(&key.xpub)
                    })
                    && !bindings
                        .iter()
                        .any(|(&n, &pos)| pos == key.position && usize::from(n) != *i)
            })
            .count();
        if count != 1 {
            return Err("A scanned MK1 plate does not uniquely match the recovered wallet.".into());
        }
    }
    // The plates as they were read, against the wallet that all keys make.
    let held = mr_codec::app::ties::held(&sc, &seats.seats).map_err(|_| "Invalid wallet paths.")?;
    let ends: Vec<&str> = plates.keys.iter().map(|(_, s)| string_end(s)).collect();
    let warning = plates_say(&card, network, &held, &keys, &ends, NOT_ONE_REFUGIUM)?;
    let records = crate::session::wallet_sheet::wallet_records(network, &plates.cards, &records)?;
    for seat in required {
        let value = prompt(Prompt::SeatCheck {
            seat,
            set: set.clone(),
        })?;
        let raw = value
            .trim()
            .strip_prefix("--seat-check ")
            .unwrap_or(value.trim());
        let full = Zeroizing::new(if raw.starts_with("sc:") {
            format!("{set}:@{seat}={raw}")
        } else {
            raw.to_owned()
        });
        let check=mr_codec::seatcheck::parse(&full).map_err(|_|"Invalid seat check. Use the previously confirmed value from the holder or kit notes.")?;
        if check.former
            || check.seat != u32::from(seat)
            || check.set_id.is_some_and(|id| !set.starts_with(&id))
            || !records.contains(&format!("--seat-check {set}:@{seat}={}", check.check))
        {
            return Err(format!(
                "The independent seat check for @{seat} did not match. Recovery stopped."
            ));
        }
    }
    Ok(Recovered {
        records,
        public_only,
        warning,
    })
}

/// Key plates of which none names the wallet that the keys make.
const NOT_ONE_REFUGIUM: &str =
    "These key plates are not of one Refugium. A plate of another wallet may be among them.";
/// Key plates that name no wallet.
const NAME_NO_WALLET: &str =
    "These key plates name no wallet. Compare the first two addresses with ones you know.";

/// Where `mr verify` wants the parent card of an addendum and no shape is
/// wrong: its first words, and what a packet without that card can tell.
const NO_PLATE_NAMES_ADDENDUM: &str = "No key plate was found to name a wallet of this addendum. The plates may have been made for its parent card, or for another wallet. Compare the first two addresses with ones you know.";

/// How a holder finds a key plate: the last characters of a string on it. Its
/// place in the reading is no name: a photo is read in no order that the holder
/// sees, and a plate read in parts comes after the whole ones.
pub(crate) fn string_end<S: AsRef<str>>(strings: &[S]) -> &str {
    let last = strings.last().map_or("", AsRef::as_ref);
    last.get(last.len().saturating_sub(8)..).unwrap_or(last)
}

/// The key plate with a string that ends in `end` names only another wallet,
/// beside plates that name this one.
fn stray_plate(end: &str) -> String {
    format!(
        "The key plate with a string that ends in {end} was made for another wallet. Its key may be in both wallets, or the plate may have been put in by mistake. Compare the first two addresses with ones you know."
    )
}

/// The verdict on the key plates `keys` of `card`, whose seats have the keys
/// `held`: refused with `wrong` when some shape's keys make a wallet that no
/// plate names, though one names another; the warning when they name none, or
/// when the wallet they name could not be worked out, and then one for each
/// plate that `mr verify` says was made for another wallet. `ends` holds the
/// [`string_end`] of each key plate, in the order of `keys`.
pub(crate) fn plates_say(
    card: &mr_codec::card::Card,
    network: Network,
    held: &[mr_codec::app::ties::Held],
    keys: &[KeyInput],
    ends: &[&str],
    wrong: &str,
) -> Result<Option<String>, String> {
    use mr_codec::ties::Said;
    let given = mr_codec::app::ties::Given {
        keys,
        seeds: None,
        verb: SeatVerb::Verify,
    };
    let judged = mr_codec::app::ties::judged(std::slice::from_ref(card), 0, network, held, given)
        .map_err(|_| "The key plates cannot be compared with the wallet card.")?;
    let Some(judged) = judged else {
        return Ok(None);
    };
    // A wrong shape refuses, for an addendum too.
    let (untied, note) = match judged.said() {
        Said::Wrong => return Err(wrong.to_owned()),
        Said::Untied => (Some(NAME_NO_WALLET.to_owned()), None),
        Said::NotCompared { note } => (None, note),
        Said::Fine => (None, None),
    };
    let report = judged.report(SeatVerb::Verify, &|_| true, false, false);
    let words: Vec<String> = match report.refusal {
        // An addendum read without its parent card recovers no wallet, and a
        // holder may rightly hold only the addendum: say it and read on. It
        // stands for "name no wallet", which a parent's plate makes untrue.
        Some(mr_codec::Error::AddendumParentWanted { .. }) => {
            vec![NO_PLATE_NAMES_ADDENDUM.to_owned()]
        }
        // Every other refusal refuses.
        Some(_) => return Err(wrong.to_owned()),
        None => untied
            .into_iter()
            .chain(report.strays.into_iter().map(|k| {
                // Positions count from 1.
                stray_plate(ends.get(k - 1).copied().unwrap_or_default())
            }))
            .collect(),
    };
    // The note last: it ends with no full stop.
    let words: Vec<String> = words.into_iter().chain(note).collect();
    Ok((!words.is_empty()).then(|| words.join(" ")))
}

/// The codec retains the seed-to-seat assignments from before applying explicit
/// plate bindings. Re-derive their keys against the final fills before issuing a receipt.
fn confirm_private_inputs(
    seats: &seating::Seating,
    seeds: &mr_codec::seeds::SeedSet,
    history: &mr_codec::history::HistoryCard,
    network: Network,
) -> Result<BTreeSet<u8>, String> {
    let mut private = BTreeSet::new();
    let mut used_seeds = BTreeSet::new();
    for (i, fill) in seats.seats.iter().enumerate() {
        let n = i as u8;
        let Some(f) = fill else { continue };

        for assignment in seats.seed_seats.iter().filter(|a| a.seat == n) {
            let source = seeds
                .at_position(assignment.seed)
                .ok_or("Invalid seed assignment.")?;
            let child;
            let signer = if assignment.child.is_some() {
                let h = history.child.ok_or("Missing phone derivation.")?;
                child = source
                    .bip85_child(h.child.length, u32::from(h.child.index))
                    .map_err(|_| "Invalid child derivation.")?;
                &child
            } else {
                source
            };
            let actual = signer
                .xpub_at(&history.paths[i], network)
                .map_err(|_| "Could not derive signing key.")?;
            if mr_codec::render::seat_key(&actual) != mr_codec::render::seat_key(&f.xpub) {
                return Err(format!(
                    "The scanned seed does not reproduce the final public key for seat @{i}."
                ));
            }
            used_seeds.insert(assignment.seed);
            private.insert(n);
        }
    }
    if seeds
        .seeds
        .iter()
        .any(|s| !used_seeds.contains(&s.position()))
    {
        return Err("A seed or its passphrase did not reproduce a wallet signing key.".into());
    }
    Ok(private)
}

fn signing_seeds(
    sheet: &Sheet,
    card: &mr_codec::card::Card,
    network: Network,
    prompt: &mut impl FnMut(Prompt) -> Result<Zeroizing<String>, String>,
) -> Result<mr_codec::seeds::SeedSet, String> {
    use mr_codec::seeds::{Seed, SeedLanguage};
    let history = mr_codec::history::HistoryCard::from_card(card, &[])
        .map_err(|_| "Invalid child declaration on wallet card.")?;
    let mut letters = card.seat_letters.iter().copied().collect::<BTreeSet<_>>();
    if let Some(h) = history.child {
        letters.insert(h.parent);
    }
    let mut entropies = Vec::new();
    let mut passes = Vec::new();
    let mut roots = Vec::new();
    for (i, entropy) in sheet.seeds.iter().enumerate() {
        let l = mr_codec::seeds::letter_of(entropy);
        let pass = prompt(Prompt::Password(format!(
            "scanned MS1 {} (letter {})",
            i + 1,
            char::from(b'A' + l)
        )))?;
        if l == 0 && entropy.len() == 32 && !letters.contains(&0) {
            roots.push((entropy, pass));
        } else {
            entropies.push(entropy.clone());
            passes.push(pass);
        }
    }
    for (entropy, pass) in roots {
        let bytes = entropy
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid root size.")?;
        let master = mr_codec::root::root_master(bytes, &pass).map_err(|_| "Invalid root.")?;
        let mask = mr_codec::seeds::mask_of(entropy);
        let mut used = false;
        for &l in &letters {
            if l == 0
                || history.child.is_some_and(|h| h.child.child_letter == l)
                || (mask != 0 && mask & (1 << (15 - l)) == 0)
            {
                continue;
            }
            let child = mr_codec::bip85::grown(&master, mr_codec::root::coin(network), l)
                .map_err(|_| "Could not derive a root child.")?;
            let child = mr_codec::root::words_entropy(&child.words).ok_or("Invalid root child.")?;
            if !entropies.contains(&child) {
                let pass = prompt(Prompt::Password(format!(
                    "root-grown key {}",
                    char::from(b'A' + l)
                )))?;
                entropies.push(child);
                passes.push(pass);
            }
            used = true;
        }
        if !used {
            return Err("This root supplies no listed wallet seat.".into());
        }
    }
    // A separate phone seed can accompany its parent even when the phone has no wallet seat.
    // Compare its entropy to the child derived from the card before removing that redundant input.
    if let Some(h) = history.child {
        let mut redundant = BTreeSet::new();
        for (i, parent) in entropies
            .iter()
            .enumerate()
            .filter(|(_, e)| mr_codec::seeds::letter_of(e) == h.parent)
        {
            let seed = Seed::from_entropy(SeedLanguage::English, parent, &passes[i])
                .map_err(|_| "Invalid parent seed.")?;
            let child = seed
                .bip85_child(h.child.length, u32::from(h.child.index))
                .map_err(|_| "Invalid phone derivation.")?;
            let entropy =
                mr_codec::root::words_entropy(&child.words_text()).ok_or("Invalid phone seed.")?;
            for (j, value) in entropies.iter().enumerate() {
                if value == &entropy && i != j {
                    if !passes[j].is_empty() {
                        return Err("The derived phone seed uses an empty passphrase.".into());
                    }
                    redundant.insert(j);
                }
            }
        }
        for i in redundant.into_iter().rev() {
            entropies.remove(i);
            passes.remove(i);
        }
    }
    let mut codes = Vec::new();
    let mut opts = SeedOptions::default();
    for (i, (entropy, pass)) in entropies.iter().zip(passes).enumerate() {
        codes.push(Zeroizing::new(
            mr_codec::root::entropy_plate_string(entropy).map_err(|_| "Invalid MS1 seed.")?,
        ));
        if !pass.is_empty() {
            opts.passphrases
                .push((PassphraseKey::Position(i + 1), pass));
        }
    }
    if codes.is_empty() {
        return Ok(Default::default());
    }
    let input = codes.iter().map(|s| s.as_str()).collect::<Vec<_>>();
    read_seeds(&input, &opts).map_err(|_| "Could not read this set of native seed plates.".into())
}

/// Compare the full scanned card, each origin and complete extended key identity to the minted wallet.
pub(crate) fn same_wallet(left: &[String], right: &[String]) -> Result<bool, String> {
    type SeatIdentity = (String, String, [u8; 32], [u8; 33]);
    type Identity<'a> = (BTreeSet<&'a str>, BTreeMap<u8, SeatIdentity>);
    fn identity(records: &[String]) -> Result<Identity<'_>, String> {
        let cards = records
            .iter()
            .filter(|s| s.starts_with("mr1"))
            .map(String::as_str)
            .collect();
        let mut keys = BTreeMap::new();
        for line in records.iter().filter(|s| s.starts_with('@')) {
            let (seat, origin) = line[1..].split_once('=').ok_or("Invalid seat record.")?;
            let seat = seat.parse().map_err(|_| "Invalid seat number.")?;
            let k = plates::parse_record(1, origin).map_err(|_| "Invalid seat origin.")?;
            let (chain, point) = mr_codec::render::seat_key(&k.xpub);
            if keys
                .insert(
                    seat,
                    (
                        k.path.to_string(),
                        k.fingerprint.unwrap_or_default().to_string(),
                        chain,
                        point,
                    ),
                )
                .is_some()
            {
                return Err("Duplicate signing seat.".into());
            }
        }
        Ok((cards, keys))
    }
    Ok(identity(left)? == identity(right)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    fn pass(p: Prompt) -> Result<Zeroizing<String>, String> {
        match p {
            Prompt::Password(s) => Ok(Zeroizing::new(
                if s.contains("letter A") {
                    "public test root passphrase"
                } else if s.contains("letter C") {
                    "public test independent passphrase"
                } else {
                    ""
                }
                .to_string(),
            )),
            Prompt::SeatCheck { seat, .. } => Err(format!("Unexpected request for seat {seat}")),
        }
    }
    #[test]
    fn seeds_and_root_recover_without_metadata() {
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let cards: Vec<_> = public
            .iter()
            .filter(|s| s.starts_with("mr1"))
            .cloned()
            .collect();
        for indices in [vec![0, 2], vec![0, 1, 2, 3], vec![1, 2]] {
            let mut lines = cards.clone();
            lines.extend(indices.into_iter().map(|i| seeds[i].clone()));
            let s = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
            let recovered = recover(&s, Network::Signet, pass).unwrap();
            assert!(recovered.public_only.is_empty());
            assert!(
                public
                    .iter()
                    .filter(|r| r.starts_with("--seat-check "))
                    .all(|r| recovered.records.contains(r))
            );
        }
    }
    #[test]
    fn changed_final_assignment_cannot_inherit_a_seed_confirmation() {
        let (m, ms) = crate::creator_verify::tests::fixture();
        let mut lines = m["public_records"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| {
                v.as_str()
                    .filter(|s| s.starts_with("mr1"))
                    .map(str::to_owned)
            })
            .collect::<Vec<_>>();
        let card = mr_codec::chunked::decode_strings(&lines, Network::Signet).unwrap();
        lines.extend([ms[1].clone(), ms[2].clone()]);
        let frame = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
        let seeds = signing_seeds(&frame, &card, Network::Signet, &mut pass).unwrap();
        let sc = SeatingCard::of(&card, Network::Signet);
        let history = mr_codec::history::HistoryCard::from_card(&card, &[]).unwrap();
        let mut inputs = SeatingInputs::new(SeatVerb::Verify);
        inputs.seeds = Some(&seeds);
        let mut seated = seating::seat(&sc, &inputs).unwrap();
        assert_eq!(
            confirm_private_inputs(&seated, &seeds, &history, Network::Signet)
                .unwrap()
                .len(),
            2
        );
        seated.seats[0].as_mut().unwrap().xpub = seated.seats[1].as_ref().unwrap().xpub;
        assert!(confirm_private_inputs(&seated, &seeds, &history, Network::Signet).is_err());
    }

    #[test]
    fn wrong_password_is_rejected_even_with_every_public_plate() {
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let mut codes = crate::sheet::public_codes(&m)
            .unwrap()
            .into_iter()
            .map(|(_, s)| s)
            .collect::<Vec<_>>();
        codes.push(seeds[1].clone());
        codes.push(seeds[2].clone());
        let s = crate::sheet::scanner_batch(&codes.join("\n")).unwrap();
        let result = recover(&s, Network::Signet, |p| match p {
            Prompt::Password(_) => Ok(Zeroizing::new(String::new())),
            Prompt::SeatCheck { .. } => {
                panic!("bad seed must never degrade to a public-only recovery")
            }
        });
        assert!(result.is_err());
    }

    #[test]
    fn explicit_native_scan_keeps_plates_after_a_clipped_metadata_header() {
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let card = m["public_records"][0].as_str().unwrap();
        let batch = format!(
            "refugium-sheet-v1 {} 1/4\n{}\n{}\n{}",
            "a".repeat(64),
            card,
            seeds[1],
            seeds[2]
        );
        assert!(crate::sheet::scanner_batch(&batch).is_err());
        let frame = crate::sheet::native_batch(&batch).unwrap();
        assert!(
            recover(&frame, Network::Signet, pass)
                .unwrap()
                .public_only
                .is_empty()
        );
    }

    #[test]
    fn mixed_wallet_requests_only_the_public_seat_check() {
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let codes = crate::sheet::public_codes(&m).unwrap();
        let mut lines = codes.into_iter().map(|(_, v)| v).collect::<Vec<_>>();
        lines.push(seeds[1].clone());
        let frame = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
        let result = recover(&frame, Network::Signet, |p| match p {
            Prompt::SeatCheck { seat, set } => {
                assert_eq!(seat, 1);
                Ok(Zeroizing::new(
                    public
                        .iter()
                        .find(|s| s.starts_with(&format!("--seat-check {set}:@1=")))
                        .unwrap()
                        .clone(),
                ))
            }
            other => pass(other),
        })
        .unwrap();
        assert_eq!(result.public_only, vec![1]);
        assert!(!result.covers_local_seats(&BTreeSet::new()));
        assert!(result.covers_local_seats(&BTreeSet::from([1])));
    }

    #[test]
    fn public_plates_require_the_original_checks() {
        let (m, _) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let codes = crate::sheet::public_codes(&m).unwrap();
        let text = codes
            .iter()
            .rev()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let s = crate::sheet::scanner_batch(&text).unwrap();
        let mut asked = Vec::new();
        let good = recover(&s, Network::Signet, |p| match p {
            Prompt::SeatCheck { seat, set } => {
                asked.push(seat);
                Ok(Zeroizing::new(
                    public
                        .iter()
                        .find(|s| s.starts_with(&format!("--seat-check {set}:@{seat}=")))
                        .unwrap()
                        .clone(),
                ))
            }
            Prompt::Password(_) => panic!("public-only"),
        })
        .unwrap();
        assert_eq!(asked, vec![0, 1]);
        assert_eq!(good.public_only, asked);
        assert!(
            recover(&s, Network::Signet, |_| Ok(Zeroizing::new(
                "sc:0000-0000-0000-0000-0000-0000-0000-0000".into()
            )))
            .is_err()
        );
    }

    /// mr#278 review s2 I2: `same_wallet` tells another wallet's records from this one's.
    #[test]
    fn rv_same_wallet_rejects_a_changed_seat_origin_and_a_changed_card() {
        let (m, _) = crate::creator_verify::tests::fixture();
        let records: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        assert_eq!(same_wallet(&records, &records), Ok(true));
        let mut changed = records.clone();
        let seat1 = changed.iter().position(|r| r.starts_with("@1=[")).unwrap();
        let (head, tail) = changed[seat1].split_once('[').unwrap();
        let (_, rest) = tail.split_once('/').unwrap();
        changed[seat1] = format!("{head}[00000000/{rest}");
        assert_eq!(same_wallet(&records, &changed), Ok(false));
        let no_card: Vec<String> = records
            .iter()
            .filter(|r| !r.starts_with("mr1"))
            .cloned()
            .collect();
        assert_eq!(same_wallet(&records, &no_card), Ok(false));
    }

    /// Both seats' key plates of the fixture, plate `i` naming the wallets
    /// `ties(own, i)`, `own` being the ties it is cut with: bound, `@i=mk1…`.
    pub(crate) fn plates_naming(
        m: &serde_json::Value,
        ties: impl Fn(Vec<[u8; 4]>, usize) -> Vec<[u8; 4]>,
    ) -> Vec<String> {
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let of = |p: &str| {
            let v = public.iter().filter(|s| s.starts_with(p));
            v.cloned().collect::<Vec<_>>()
        };
        let cut = mr_codec::api::PlateUse::Cut;
        mr_codec::api::record_plates(of("mr1"), of("@"), Network::Signet, cut)
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, plate)| {
                let (binding, strings) = plate.split_once('=').unwrap();
                let strings: Vec<&str> = strings.split(' ').collect();
                let mut card = mk_codec::decode(&strings).unwrap();
                card.wallet_ties = ties(card.wallet_ties, i);
                format!("{binding}={}", mk_codec::encode(&card).unwrap().join(" "))
            })
            .collect()
    }

    /// A key plate whose path is in the short form of mk1 restores as the
    /// long one does: both long, both short, and one of each.
    #[test]
    fn sitting_restore_reads_short_plates() {
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let long = plates_naming(&m, |t, _| t);
        let short: Vec<String> = long
            .iter()
            .map(|p| {
                let (binding, strings) = p.split_once('=').unwrap();
                let strings: Vec<&str> = strings.split(' ').collect();
                let mut card = mk_codec::decode(&strings).unwrap();
                card.short_path = true;
                let again = mk_codec::encode(&card).unwrap().join(" ");
                assert_ne!(again, strings.join(" "));
                format!("{binding}={again}")
            })
            .collect();
        let one_of_each = vec![long[0].clone(), short[1].clone()];
        // One key is one key, whatever parent its plate states.
        let parents = |p: [[u8; 4]; 2]| -> Vec<String> {
            short
                .iter()
                .zip(p)
                .map(|(s, parent)| {
                    let (binding, strings) = s.split_once('=').unwrap();
                    let strings: Vec<&str> = strings.split(' ').collect();
                    let mut card = mk_codec::decode(&strings).unwrap();
                    card.xpub.parent_fingerprint = parent.into();
                    let again = mk_codec::encode(&card).unwrap().join(" ");
                    assert_ne!(again, strings.join(" "));
                    format!("{binding}={again}")
                })
                .collect()
        };
        let unknown = parents([[0; 4]; 2]);
        let other = parents([[0; 4], [0x0b, 0xad, 0xca, 0xfe]]);
        // The seed at seat @0 beside its own plate: still one key.
        let seed = Some(&seeds[1]);
        for (plates, seed) in [
            (&long, None),
            (&short, None),
            (&one_of_each, None),
            (&unknown, None),
            (&other, None),
            (&unknown, seed),
            (&other, seed),
        ] {
            let mut lines: Vec<String> = public
                .iter()
                .filter(|s| s.starts_with("mr1"))
                .cloned()
                .collect();
            for p in plates {
                let (_, strings) = p.split_once('=').unwrap();
                lines.extend(strings.split(' ').map(str::to_owned));
            }
            lines.extend(seed.cloned());
            let s = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
            let got = recover(&s, Network::Signet, |p| match p {
                Prompt::SeatCheck { seat, set } => Ok(Zeroizing::new(
                    public
                        .iter()
                        .find(|s| s.starts_with(&format!("--seat-check {set}:@{seat}=")))
                        .unwrap()
                        .clone(),
                )),
                other => pass(other),
            });
            assert_eq!(got.map(|r| r.warning), Ok(None), "{plates:?}");
        }
    }

    /// Restore judges the wallet that all keys make by the plates as they
    /// were read: right in silence, no wallet named with a warning, and
    /// another wallet named with a stop that has no override.
    #[test]
    fn restore_judges_what_the_key_plates_name() {
        const ODD: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];
        let (m, seeds) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let read = |plates: &[String], seed: Option<&String>| {
            let mut lines: Vec<String> = public
                .iter()
                .filter(|s| s.starts_with("mr1"))
                .cloned()
                .collect();
            for p in plates {
                let (_, strings) = p.split_once('=').unwrap();
                lines.extend(strings.split(' ').map(str::to_owned));
            }
            lines.extend(seed.cloned());
            let s = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
            recover(&s, Network::Signet, |p| match p {
                Prompt::SeatCheck { seat, set } => Ok(Zeroizing::new(
                    public
                        .iter()
                        .find(|s| s.starts_with(&format!("--seat-check {set}:@{seat}=")))
                        .unwrap()
                        .clone(),
                )),
                other => pass(other),
            })
            .map(|r| r.warning)
        };
        let own = plates_naming(&m, |t, _| {
            assert_eq!(t.len(), 1);
            t
        });
        assert_eq!(read(&own, None), Ok(None));
        let untied = plates_naming(&m, |_, _| Vec::new());
        let none =
            "These key plates name no wallet. Compare the first two addresses with ones you know.";
        assert_eq!(read(&untied, None), Ok(Some(none.to_owned())));
        let odd = plates_naming(&m, |_, _| vec![ODD]);
        let wrong = "These key plates are not of one Refugium. A plate of another wallet may be among them.";
        assert_eq!(read(&odd, None), Err(wrong.to_owned()));
        // One plate that names the wallet is enough. One that names nothing
        // beside it is silent; one that names another wallet is said, by the
        // end of a string on it, and nothing stops.
        let one = plates_naming(&m, |t, i| if i == 0 { t } else { Vec::new() });
        assert_eq!(read(&one, None), Ok(None));
        let stray = |plate: &String| {
            format!(
                "The key plate with a string that ends in {} was made for another wallet. Its key may be in both wallets, or the plate may have been put in by mistake. Compare the first two addresses with ones you know.",
                &plate[plate.len() - 8..]
            )
        };
        let one = plates_naming(&m, |t, i| if i == 0 { t } else { vec![ODD] });
        assert_eq!(read(&one, None), Ok(Some(stray(&one[1]))));
        let turned: Vec<String> = one.iter().rev().cloned().collect();
        assert_eq!(read(&turned, None), Ok(Some(stray(&one[1]))));
        // A plate shown in a small window is read in parts (`rs1/`), after the
        // whole ones, and a photo is read in the order the codes are found in:
        // neither may change which plate is named.
        let mut lines: Vec<String> = public
            .iter()
            .filter(|s| s.starts_with("mr1"))
            .cloned()
            .collect();
        let strings = |p: &String| -> Vec<String> {
            let (_, strings) = p.split_once('=').unwrap();
            strings.split(' ').map(str::to_owned).collect()
        };
        let judge = |sheet: &Sheet| {
            recover(sheet, Network::Signet, |p| match p {
                Prompt::SeatCheck { seat, set } => Ok(Zeroizing::new(
                    public
                        .iter()
                        .find(|s| s.starts_with(&format!("--seat-check {set}:@{seat}=")))
                        .unwrap()
                        .clone(),
                )),
                other => pass(other),
            })
            .map(|r| r.warning)
        };
        let whole: Vec<String> = [lines.clone(), strings(&one[0]), strings(&one[1])].concat();
        for string in strings(&one[1]) {
            let id = crate::session::sha256_hex(string.as_bytes());
            for (i, part) in string.as_bytes().chunks(40).enumerate() {
                let part = crate::sheet::fragments::slice(&id[..16], string.len(), i * 40, part);
                lines.push(part.to_string());
            }
        }
        lines.extend(strings(&one[0]));
        let parts = crate::sheet::scanner_batch(&lines.join("\n")).unwrap();
        assert_eq!(judge(&parts), Ok(Some(stray(&one[1]))));
        let tiles: Vec<_> = whole
            .iter()
            .map(|s| crate::tui::recovery_sheet::Tile {
                label: "Fixture".to_owned(),
                text: s,
            })
            .collect();
        let frame = crate::tui::recovery_sheet::fixture_frame(&tiles);
        for photo in [image::imageops::rotate180(&frame), frame] {
            let sheet = crate::sheet::decode(photo).unwrap();
            assert_eq!(judge(&sheet), Ok(Some(stray(&one[1]))));
        }
        // The seed at seat @0 fills its key: the plate at seat @1 is judged by
        // the wallet that both make.
        assert_eq!(read(&own[1..], Some(&seeds[1])), Ok(None));
        assert_eq!(
            read(&untied[1..], Some(&seeds[1])),
            Ok(Some(none.to_owned()))
        );
        assert_eq!(read(&odd[1..], Some(&seeds[1])), Err(wrong.to_owned()));
    }

    /// A shape with a key missing gets no verdict, and that may not read as a
    /// good one: where a plate there names a wallet, the run says that it was
    /// not compared.
    #[test]
    fn restore_says_when_the_plates_wallet_was_not_compared() {
        let (m, _) = crate::creator_verify::tests::fixture();
        let public: Vec<String> = serde_json::from_value(m["public_records"].clone()).unwrap();
        let strings: Vec<String> = public
            .iter()
            .filter(|s| s.starts_with("mr1"))
            .cloned()
            .collect();
        let card = mr_codec::chunked::decode_strings(&strings, Network::Signet).unwrap();
        let say = |plates: &[String], with: usize| {
            let keys: Vec<KeyInput> = plates
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let parts: Vec<&str> = p.split_once('=').unwrap().1.split(' ').collect();
                    mr_codec::plates::read_key(i + 1, &parts).unwrap()
                })
                .collect();
            let held: Vec<_> = keys
                .iter()
                .enumerate()
                .map(|(i, k)| mr_codec::app::ties::Held {
                    seat: i as u8,
                    path: k.path.clone(),
                    xpub: k.xpub,
                })
                .take(with)
                .collect();
            plates_say(&card, Network::Signet, &held, &keys[..with], &[], "wrong")
        };
        let own = plates_naming(&m, |t, _| t);
        assert_eq!(say(&own, 2), Ok(None));
        let note = "note: the wallet that the key plates name was not compared: the key of seat @1 is missing";
        assert_eq!(say(&own, 1), Ok(Some(note.to_owned())));
        // Plates that name nothing leave nothing to compare.
        let untied = plates_naming(&m, |_, _| Vec::new());
        assert_eq!(say(&untied, 1), Ok(None));
    }
}
