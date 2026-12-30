//! Read one holder's assigned packet. Each proof uses only evidence present
//! in this packet; another holder's private material is never requested.
use crate::{
    creator_verify::{Slot, derived_origin},
    sheet::Sheet,
};
use mr_codec::{
    Network,
    card::Card,
    plates::{self, KeyInput},
    seeds::{Seed, SeedLanguage},
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use zeroize::Zeroizing;

const BAD: &str = "Invalid holder recovery packet.";
const CONFLICT: &str = "The holder's assigned recovery records disagree.";

type Keys = BTreeMap<u8, (KeyInput, Option<char>)>;

fn seat(s: &str) -> Result<u8, String> {
    let i = s.parse::<u8>().map_err(|_| BAD)?;
    if i >= 32 || i.to_string() != s {
        return Err(BAD.into());
    }
    Ok(i)
}

fn add_key(
    keys: &mut Keys,
    j: u8,
    key: KeyInput,
    letter: Option<char>,
    network: Network,
) -> Result<(), String> {
    if plates::xpub_gap(&key.xpub, &key.path, network, key.fingerprint).is_some()
        || plates::coin_of(&key.path) != Some(mr_codec::root::coin(network))
    {
        return Err(CONFLICT.into());
    }
    if let Some(last) = plates::show_path(&key.path)
        .strip_prefix(&format!("m/270028'/{}'/", mr_codec::root::coin(network)))
        .and_then(|t| t.strip_suffix('\''))
        .and_then(|s| s.parse::<u32>().ok())
    {
        if last % 32 != u32::from(j) {
            return Err(CONFLICT.into());
        }
    }
    if let Some((known, mark)) = keys.get_mut(&j) {
        if known.xpub != key.xpub
            || known.path != key.path
            || known
                .fingerprint
                .zip(key.fingerprint)
                .is_some_and(|(a, b)| a != b)
            || mark.zip(letter).is_some_and(|(a, b)| a != b)
        {
            return Err(CONFLICT.into());
        }
        known.fingerprint = known.fingerprint.or(key.fingerprint);
        *mark = mark.or(letter);
    } else {
        keys.insert(j, (key, letter));
    }
    Ok(())
}

fn members(slots: &[Slot<'_>], entropy: &[&[u8]], person: &str, role: &str) -> Result<(), String> {
    let mut labels = BTreeSet::new();
    for (s, e) in slots.iter().zip(entropy) {
        s.validate(e)?;
        if !labels.insert(s.slot)
            || !((s.person == person && (s.role == role || s.hot()))
                || (role == "creator"
                    && !s.root()
                    && !s.hot()
                    && s.role == "creator"
                    && s.person == format!("{person}-emergency")))
        {
            return Err("The packet contains seed material assigned to another holder.".into());
        }
        if let Some(parent) = s.parent {
            let valid = if s.hot() {
                matches!(parent.as_bytes(), [b'k', b'e', b'y', b' ', b'A'..=b'P'])
                    && s.index.is_some_and(|n| n <= 15)
            } else {
                parent
                    .strip_prefix("root ")
                    .is_some_and(|n| n.parse::<u32>().is_ok_and(|i| i != 0 && i.to_string() == n))
                    && s.letter != 'A'
            };
            if !valid {
                return Err(BAD.into());
            }
        }
    }
    Ok(())
}

struct Recovered {
    keys: Keys,
    signers: BTreeMap<char, Seed>,
    roots_unchecked: usize,
    links_unchecked: usize,
    /// The key plates name no wallet, or the one they name was not compared:
    /// said beside the result.
    plates_warning: Option<String>,
}

/// Read only the passphrases that this packet can actually check. A root
/// with no included child has no public verifier of its own.
fn private_keys(
    slots: &[Slot<'_>],
    entropy: &[&[u8]],
    network: Network,
    mut pass: impl FnMut(&str) -> Result<Zeroizing<String>, String>,
) -> Result<Recovered, String> {
    let mut passwords = Vec::new();
    let mut roots_unchecked = 0;
    for s in slots {
        let root_alone = s.root() && !slots.iter().any(|c| c.parent == Some(s.slot));
        roots_unchecked += usize::from(root_alone);
        passwords.push(if s.asks_passphrase && !root_alone {
            pass(s.slot)?
        } else {
            Zeroizing::new(String::new())
        });
    }
    let mut keys = Keys::new();
    let mut signers = BTreeMap::new();
    let mut links_unchecked = 0;
    let mut owned = BTreeSet::new();
    for (i, s) in slots.iter().enumerate() {
        if let Some(parent) = s.parent {
            if let Some(j) = slots.iter().position(|p| p.slot == parent) {
                s.verify_parent(entropy[i], &slots[j], entropy[j], &passwords[j], network)?;
            } else {
                links_unchecked += 1;
            }
        }
        if s.root() {
            continue;
        }
        let seed = Seed::from_entropy(SeedLanguage::English, entropy[i], &passwords[i])
            .map_err(|_| BAD)?;
        if s.fingerprint != Some(seed.master_fingerprint().to_string().as_str()) {
            return Err(CONFLICT.into());
        }
        for r in &s.records {
            let (n, origin) = r
                .strip_prefix('@')
                .and_then(|s| s.split_once('='))
                .ok_or(BAD)?;
            let j = seat(n)?;
            if !owned.insert(j) {
                return Err(CONFLICT.into());
            }
            derived_origin(&seed, origin, network)?;
            add_key(
                &mut keys,
                j,
                plates::parse_record(1, origin).map_err(|_| BAD)?,
                Some(s.letter),
                network,
            )?;
        }
        for (j, origin) in s.hot_keys.iter().enumerate() {
            if j < 4
                && !origin.starts_with(&format!(
                    "[{}/{}h/{}h/0h]",
                    seed.master_fingerprint(),
                    [86, 84, 49, 44][j],
                    mr_codec::root::coin(network)
                ))
            {
                return Err(BAD.into());
            }
            derived_origin(&seed, origin, network)?;
            if j == 4 {
                let key = plates::parse_record(1, origin).map_err(|_| BAD)?;
                let path = plates::show_path(&key.path);
                let last = path
                    .strip_prefix(&format!("m/270028'/{}'/", mr_codec::root::coin(network)))
                    .and_then(|s| s.strip_suffix('\''))
                    .and_then(|s| s.parse::<u32>().ok())
                    .ok_or(BAD)?;
                let j = (last % 32) as u8;
                if !owned.insert(j) {
                    return Err(CONFLICT.into());
                }
                add_key(&mut keys, j, key, Some(s.letter), network)?;
            }
        }
        if signers.insert(s.letter, seed).is_some() {
            return Err(CONFLICT.into());
        }
    }
    Ok(Recovered {
        keys,
        signers,
        roots_unchecked,
        links_unchecked,
        plates_warning: None,
    })
}

fn safe_code(text: &str, kind: &str) -> bool {
    const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    text.strip_prefix(kind)
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| ALPHABET.as_bytes().contains(&b)))
}

/// Reprint a parsed seat-key line from typed values. The optional typed-seat
/// annotation is input syntax, so unexpected text in it must not reach export.
fn seat_line(
    line: &str,
    keys: &mut Keys,
    network: Network,
    card: Option<&Card>,
    hot: Option<&Slot>,
) -> Result<String, String> {
    let parsed = mr_codec::seatkey::parse(line).map_err(|_| BAD)?;
    let [s] = parsed.as_slice() else {
        return Err(BAD.into());
    };
    if s.seat >= 32 {
        return Err(BAD.into());
    }
    let inner = line
        .split_once(" (")
        .and_then(|(_, after)| after.split_once("): origin path "))
        .map(|(inner, _)| inner)
        .ok_or(BAD)?;
    let who = if let Some(typed) = inner.strip_prefix("typed @") {
        let (n, who) = typed.split_once(", ").ok_or(BAD)?;
        seat(n)?;
        who
    } else {
        inner
    };
    // The codec checked the hot-child form; tighten the numeric fields.
    if s.hot {
        let (n, i) = who
            .strip_prefix("hot child ")
            .and_then(|r| r.split_once(" of seed "))
            .and_then(|(w, _)| w.split_once('/'))
            .ok_or(BAD)?;
        if !matches!(n, "12" | "24") || seat(i)? > 15 {
            return Err(BAD.into());
        }
        let expected = |parent: char, words: usize, index: u32, letter: char| {
            format!("hot child {words}/{index} of seed {parent}, letter {letter}")
        };
        if let Some(card) = card {
            let h = mr_codec::history::HistoryCard::from_card(card, &[]).map_err(|_| BAD)?;
            let entry = h.child.as_ref().ok_or(CONFLICT)?;
            if h.hot_seat() != Some(s.seat)
                || expected(
                    char::from(b'A' + entry.parent),
                    entry.child.length.words() as usize,
                    u32::from(entry.child.index),
                    char::from(b'A' + entry.child.child_letter),
                ) != who
            {
                return Err(CONFLICT.into());
            }
        }
        if let Some(h) = hot {
            let parent = h
                .parent
                .and_then(|n| n.strip_prefix("key "))
                .and_then(|l| l.chars().next())
                .ok_or(BAD)?;
            if expected(parent, h.words, h.index.ok_or(BAD)?, h.letter) != who {
                return Err(CONFLICT.into());
            }
        }
    }
    let origin = format!(
        "[{}/{}]{}",
        s.fingerprint
            .map_or_else(|| "00000000".to_owned(), |fp| fp.to_string()),
        s.path,
        s.xpub
    );
    let mut key = plates::parse_record(1, &origin).map_err(|_| BAD)?;
    key.fingerprint = s.fingerprint;
    add_key(
        keys,
        s.seat,
        key,
        Some(char::from(b'A' + s.letter)),
        network,
    )?;
    Ok(mr_codec::seatkey::line_text(
        s.seat,
        who,
        &plates::show_path(&s.path),
        &s.xpub,
        s.fingerprint,
    ))
}

fn card_key(card: &Card, j: u8, key: &KeyInput, letter: Option<char>) -> Result<(), String> {
    let i = usize::from(j);
    let c = card.card_seats();
    if card
        .seat_letters
        .get(i)
        .is_none_or(|&l| letter.is_some_and(|x| x != char::from(b'A' + l)))
        || c.paths
            .get(i)
            .is_none_or(|p| mr_codec::hot::derivation_path(p) != key.path)
        || c.fingerprints
            .get(i)
            .copied()
            .flatten()
            .zip(key.fingerprint)
            .is_some_and(|(a, b)| a != b)
        || c.xpubs.get(i).copied().flatten().is_some_and(|x| {
            mr_codec::render::seat_key(&x) != mr_codec::render::seat_key(&key.xpub)
        })
    {
        return Err(CONFLICT.into());
    }
    Ok(())
}

fn key_checks(
    checks: &[mr_codec::seatcheck::SeatCheckArg],
    card: Option<&Card>,
    keys: &Keys,
) -> Result<(), String> {
    let card_id = card.map(|c| c.set_id().to_string());
    let longest = checks
        .iter()
        .filter_map(|c| c.set_id.as_deref())
        .max_by_key(|s| s.len());
    let set_id = card_id.as_deref().or(longest);
    for check in checks {
        let j = u8::try_from(check.seat).map_err(|_| BAD)?;
        let prefix = check.set_id.as_deref().ok_or(BAD)?;
        let id = set_id.ok_or(BAD)?;
        if !id.starts_with(prefix) {
            return Err(CONFLICT.into());
        }
        let (key, _) = keys.get(&j).ok_or(CONFLICT)?;
        let Some(id) = mr_codec::identity::hex_to_bytes8(id) else {
            continue;
        };
        let (chain, point) = mr_codec::render::seat_key(&key.xpub);
        let mut hash = Sha256::new();
        hash.update(b"mr1/sc-key");
        hash.update(id);
        hash.update([j]);
        hash.update(chain);
        hash.update(point);
        let expected = hash.finalize();
        let given = mr_codec::identity::hex_to_bytes8(
            &mr_codec::seatcheck::key_half(&check.check).replace('-', ""),
        )
        .ok_or(BAD)?;
        if given[..] != expected[..8] {
            return Err(CONFLICT.into());
        }
        if let Some(card) = card {
            let xpubs = card
                .card_seats()
                .xpubs
                .iter()
                .enumerate()
                .map(|(i, k)| keys.get(&(i as u8)).map(|(k, _)| k.xpub).or(*k))
                .collect::<Vec<_>>();
            if mr_codec::render::seat_checks_of(&id, &xpubs)
                .is_some_and(|all| all.get(j as usize) != Some(&check.check))
            {
                return Err(CONFLICT.into());
            }
        }
    }
    Ok(())
}

/// Accept exactly the public payload kinds produced by holder_wallet_records.
/// No user-controlled title, holder name or moonlighting comment is exported.
fn public_subset(
    records: &[&str],
    slots: &[Slot<'_>],
    recovered: &mut Recovered,
    network: Network,
) -> Result<String, String> {
    let keys = &mut recovered.keys;
    let mut seen = BTreeSet::new();
    let records = records
        .iter()
        .copied()
        .filter(|line| seen.insert(*line))
        .collect::<Vec<_>>();
    let cards = records
        .iter()
        .filter(|l| l.starts_with("mr1"))
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let card = if cards.is_empty() {
        None
    } else {
        if !cards.iter().all(|s| safe_code(s, "mr1")) {
            return Err(BAD.into());
        }
        Some(
            mr_codec::chunked::decode_strings(&cards, network)
                .map_err(|e| mr_codec::error::version_text_or(&e, BAD))?,
        )
    };
    if let Some(c) = &card {
        if let Some(s) = slots.iter().find(|s| s.hot()) {
            let entry = mr_codec::history::HistoryCard::from_card(c, &[])
                .map_err(|_| BAD)?
                .child
                .ok_or(CONFLICT)?;
            if s.parent != Some(format!("key {}", char::from(b'A' + entry.parent)).as_str())
                || s.words != entry.child.length.words() as usize
                || s.index != Some(u32::from(entry.child.index))
                || s.letter != char::from(b'A' + entry.child.child_letter)
            {
                return Err(CONFLICT.into());
            }
        }
    }
    let mut out = Vec::new();
    // In the order of the packet's plates: that order numbers them.
    let mut plates_by_seat: Vec<(u8, Vec<&str>)> = Vec::new();
    let mut checks = Vec::new();
    let mut digest_seen = false;
    let mut checked = BTreeSet::new();
    for line in records {
        if !line.is_ascii() || line.bytes().any(|b| b.is_ascii_control()) {
            return Err(BAD.into());
        }
        if line.starts_with("mr1") {
            out.push(line.to_owned());
        } else if let Some(d) = line.strip_prefix("card digest: ") {
            if digest_seen
                || mr_codec::identity::hex_to_bytes8(d).is_none()
                || card.as_ref().is_some_and(|c| c.digest().to_string() != d)
            {
                return Err(CONFLICT.into());
            }
            digest_seen = true;
            out.push(format!("card digest: {}", d.to_ascii_lowercase()));
        } else if let Some(arg) = line.strip_prefix("--seat-check ") {
            let check = mr_codec::seatcheck::parse(arg).map_err(|_| BAD)?;
            if check.former || check.seat >= 32 || !checked.insert(check.seat) {
                return Err(BAD.into());
            }
            out.push(format!(
                "--seat-check {}:@{}={}",
                check.set_id.as_deref().ok_or(BAD)?,
                check.seat,
                check.check
            ));
            checks.push(check);
        } else if line.starts_with(mr_codec::seatkey::PREFIX) {
            out.push(seat_line(
                line,
                keys,
                network,
                card.as_ref(),
                slots.iter().find(|s| s.hot()),
            )?);
        } else if let Some((n, body)) = line.strip_prefix('@').and_then(|s| s.split_once('=')) {
            let j = seat(n)?;
            if safe_code(body, "mk1") {
                match plates_by_seat.iter_mut().find(|(seat, _)| *seat == j) {
                    Some((_, parts)) => parts.push(body),
                    None => plates_by_seat.push((j, vec![body])),
                }
                out.push(line.to_owned());
            } else {
                let key = plates::parse_record(1, body).map_err(|_| BAD)?;
                let letter = card
                    .as_ref()
                    .and_then(|c| c.seat_letters.get(usize::from(j)))
                    .map(|&l| char::from(b'A' + l))
                    .or_else(|| keys.get(&j).and_then(|(_, l)| *l))
                    .ok_or(BAD)?;
                out.push(mr_codec::seatkey::line_text(
                    j,
                    &format!("letter {letter}"),
                    &plates::show_path(&key.path),
                    &key.xpub,
                    key.fingerprint,
                ));
                add_key(keys, j, key, Some(letter), network)?;
            }
        } else {
            return Err(
                "The packet contains a record outside the holder public-kit format.".into(),
            );
        }
    }
    // The key plates as they were read, for the verdict on the wallet they name.
    let mut read = Vec::new();
    let mut ends = Vec::new();
    for (j, parts) in plates_by_seat {
        let key =
            plates::read_key(1, &parts).map_err(|e| mr_codec::error::version_text_or(&e, BAD))?;
        read.push(plates::KeyInput {
            position: read.len() + 1,
            ..key.clone()
        });
        ends.push(crate::native_restore::string_end(&parts).to_owned());
        add_key(keys, j, key, None, network)?;
    }
    if let Some(c) = &card {
        for (&j, (key, letter)) in keys.iter() {
            card_key(c, j, key, *letter)?;
        }
    }
    for (j, (key, letter)) in keys.iter() {
        let mark = letter.or_else(|| {
            card.as_ref()?
                .seat_letters
                .get(usize::from(*j))
                .map(|l| char::from(b'A' + l))
        });
        if let Some(signer) = mark.and_then(|l| recovered.signers.get(&l)) {
            if key
                .fingerprint
                .is_some_and(|fp| fp != signer.master_fingerprint())
                || signer.xpub_at(&key.path, network).map_err(|_| BAD)? != key.xpub
            {
                return Err(CONFLICT.into());
            }
        }
    }
    key_checks(&checks, card.as_ref(), keys)?;
    if let Some(c) = &card {
        let held: Vec<_> = keys
            .iter()
            .map(|(&seat, (key, _))| mr_codec::app::ties::Held {
                seat,
                path: key.path.clone(),
                xpub: key.xpub,
            })
            .collect();
        let ends: Vec<&str> = ends.iter().map(String::as_str).collect();
        recovered.plates_warning =
            crate::native_restore::plates_say(c, network, &held, &read, &ends, CONFLICT)?;
    }
    if out.is_empty() {
        Ok(String::new())
    } else {
        Ok(format!(
            "# Refugium public kit v1\n# Holder recovery sheet\n{}\n",
            out.join("\n")
        ))
    }
}

pub(crate) fn verify(
    manifest: &Value,
    sheet: &Sheet,
    network: Network,
    pass: impl FnMut(&str) -> Result<Zeroizing<String>, String>,
) -> Result<(String, String), String> {
    if manifest["scope"] != "holder"
        || manifest["network"] != network.to_string()
        || !manifest["plan_id"].as_str().is_some_and(|id| {
            id.len() == 8
                && id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    {
        return Err(BAD.into());
    }
    let person = manifest["holder"]["person"].as_str().ok_or(BAD)?;
    let role = manifest["holder"]["role"].as_str().ok_or(BAD)?;
    if person.is_empty()
        || person.len() > 128
        || !person
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        || !matches!(role, "creator" | "cosigner" | "heir" | "executor")
    {
        return Err(BAD.into());
    }
    let slots = Vec::<Slot>::deserialize(&manifest["seeds"]).map_err(|_| BAD)?;
    let hashes = slots
        .iter()
        .map(|s| s.ms1_sha256.to_owned())
        .collect::<Vec<_>>();
    let entropy = sheet.bind_seeds(&hashes)?;
    let public = Vec::<&str>::deserialize(&manifest["public_records"]).map_err(|_| BAD)?;
    if public.is_empty() && slots.is_empty() {
        return Err("This holder packet contains no recovery material.".into());
    }
    members(&slots, &entropy, person, role)?;
    let mut recovered = private_keys(&slots, &entropy, network, pass)?;
    let text = public_subset(&public, &slots, &mut recovered, network)?;
    let mut status = if slots.is_empty() {
        "Public-only holder packet read. No private seed was supplied.".to_owned()
    } else {
        format!(
            "Holder packet read. {} assigned seed backup(s) recovered; all included signing-key records reproduced.",
            slots.len()
        )
    };
    if recovered.roots_unchecked != 0 {
        status.push_str(" A root has no child in this packet. Its passphrase remains unverified.");
    }
    if slots.iter().filter(|s| s.root()).count() > recovered.roots_unchecked {
        status.push_str(" Root derivations were checked for the children included here.");
    }
    if recovered.links_unchecked != 0 {
        status.push_str(" A parent seed is held separately. Its derivation remains unverified.");
    }
    status
        .push_str(" Complete wallet recovery and custody of other kits require separate evidence.");
    if let Some(w) = recovered.plates_warning {
        status.push(' ');
        status.push_str(&w);
    }
    Ok((text, status))
}

#[cfg(test)]
mod tests;
