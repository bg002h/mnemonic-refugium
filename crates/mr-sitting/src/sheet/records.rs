//! Public QR copies are checked against the same manifest used for cold recovery.
use super::*;
use serde_json::Value;

pub(crate) fn public_codes(meta: &Value) -> std::result::Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let Some(records) = meta["public_records"].as_array() else {
        return Ok(out);
    };
    let mut cards = Vec::new();
    let mut keys = Vec::new();
    for value in records {
        let s = value.as_str().ok_or(INVALID_CREATOR)?;
        if s.starts_with("mr1") {
            cards.push(s.to_owned());
            out.push((format!("MR1 wallet card {}", cards.len()), s.to_owned()));
        } else if let Some((seat, body)) = s.split_once('=') {
            if seat.starts_with('@') && body.starts_with("mk1") {
                out.push((format!("MK1 public key {seat}"), s.to_owned()));
            } else if seat.starts_with('@') && body.starts_with('[') {
                keys.push(s.to_owned());
            }
        }
    }
    if !keys.is_empty()
        && matches!(
            meta["scope"].as_str(),
            Some("creator" | "creator-with-external")
        )
    {
        let network = meta["network"]
            .as_str()
            .ok_or(INVALID_CREATOR)?
            .parse()
            .map_err(|_| INVALID_CREATOR)?;
        // A card of another release is named (R59), by the variant: the
        // facade's refusal is rendered text.
        let plates = mr_codec::api::record_plates(
            cards.clone(),
            keys,
            network,
            mr_codec::api::PlateUse::Cut,
        )
        .map_err(
            |_| match mr_codec::chunked::decode_strings(&cards, network) {
                Err(e) => mr_codec::error::version_text_or(&e, INVALID_CREATOR),
                Ok(_) => INVALID_CREATOR.to_owned(),
            },
        )?;
        for plate in plates {
            let (seat, pieces) = plate.split_once('=').ok_or(INVALID_CREATOR)?;
            for (i, piece) in pieces.split_whitespace().enumerate() {
                out.push((
                    format!("MK1 key {seat} part {}", i + 1),
                    format!("{seat}={piece}"),
                ));
            }
        }
    }
    Ok(out)
}

pub(super) fn public_line(s: &str) -> bool {
    s.starts_with("mr1")
        || s.starts_with("mk1")
        || s.split_once('=')
            .is_some_and(|(p, k)| p.starts_with('@') && k.starts_with("mk1"))
}

// The independently captured public manifest contains the complete public records.
// An intact record from another wallet must never be silently "repaired".
pub(super) fn public_match(scanned: &str, codes: &[(String, String)]) -> Option<(usize, bool)> {
    let mut candidate = None;
    let mut matches = 0;
    for (record_index, (_, code)) in codes.iter().enumerate() {
        let (binding, scanned) = scanned
            .split_once('=')
            .map_or((None, scanned), |(seat, value)| (Some(seat), value));
        let (target_binding, target) = code
            .split_once('=')
            .map_or((None, code.as_str()), |(seat, value)| (Some(seat), value));
        if binding.is_some() && binding != target_binding {
            continue;
        }
        if scanned == target {
            return Some((record_index, true));
        }
        let data = |s: &str| s.as_bytes().iter().position(|&b| b == b'1').map(|p| p + 1);
        if let (Some(i), Some(j)) = (data(scanned), data(target)) {
            if scanned[..i] == target[..j]
                && target.len() > scanned.len()
                && target.len() - scanned.len() <= 4
            {
                let mut remaining = target[j..].bytes();
                if scanned[i..].bytes().all(|b| remaining.any(|c| c == b)) {
                    candidate = Some((record_index, false));
                    matches += 1
                }
            }
        }
    }
    candidate.filter(|_| matches == 1)
}

/// An intact plate that this reader takes in another form only: typed in
/// groups or in capitals, as a plate may be engraved.
pub(super) fn typed_seed_line(row: usize) -> String {
    format!(
        "Line {row}: this ms1 plate is intact, but this reader takes it only as one string in small letters, with no spaces or hyphens. Replace the line with Ctrl-K and enter it so. Keep the other lines."
    )
}

/// What to do about a seed on line `row` that does not read. Symbols marked
/// `?` are filled in only against the seed hashes of a scanned manifest
/// ([`repair_seed`]): without one the holder is not told to mark them.
pub(super) fn unread_seed_line(row: usize, line: &str, manifest: bool) -> String {
    if mr_codec::seeds::is_ms1(line) && crate::brought::parse_plate(line).is_ok() {
        return typed_seed_line(row);
    }
    if manifest {
        return format!(
            "Line {row} needs a fresh scan. Replace it with Ctrl-K or mark up to four missing symbols with ?. Keep the other lines."
        );
    }
    if !mr_codec::seeds::is_ms1(line) {
        return format!(
            "Line {row} needs a fresh scan. Replace it with Ctrl-K. Keep the other lines."
        );
    }
    if mr_codec::seeds::read_ms1(row, line).is_ok() {
        return format!(
            "Line {row}: this ms1 plate is intact, but its seed is in another word list, and this reader takes English seeds only. Use `mr export` with the same card and plates."
        );
    }
    format!(
        "Line {row}: this ms1 plate does not read. Scan it again, or compare the line with the plate, and replace it with Ctrl-K. If the plate itself is damaged, run `ms repair --ms1 -` on this offline computer and type the plate's string with q for each symbol you cannot read: it corrects up to four. Then enter the string it prints. Keep the other lines."
    )
}

/// Repair against hashes read from the physical backup. No live seed is used as an oracle.
pub(super) fn repair_seed(
    s: &str,
    ids: &[String],
    budget: &mut usize,
) -> Option<Zeroizing<String>> {
    if !s.starts_with("ms1") || !s.is_ascii() {
        return None;
    }
    let n = [50, 75]
        .into_iter()
        .find(|n| s.len() <= *n && n - s.len() <= 4)?;
    let gap = n - s.len();
    let marked = s.bytes().filter(|&b| b == b'?').count();
    if marked + gap > 4 {
        return None;
    }
    let end = if gap == 0 { 3 } else { s.len() };
    for at in 3..=end {
        *budget = budget.checked_sub(1)?;
        let mut probe = Zeroizing::new(String::with_capacity(n));
        probe.push_str(&s[..at]);
        for _ in 0..gap {
            probe.push('q')
        }
        probe.push_str(&s[at..]);
        let probe = Zeroizing::new(probe.replace('?', "q"));
        let Ok((_, mut payload, _)) = ms_codec::decode_with_correction(&probe) else {
            continue;
        };
        let entropy = match &mut payload {
            ms_codec::Payload::Entr(bytes) => Zeroizing::new(std::mem::take(bytes)),
            ms_codec::Payload::Mnem { entropy, .. } => {
                drop(Zeroizing::new(std::mem::take(entropy)));
                continue;
            }
            _ => continue,
        };
        let corrected = Zeroizing::new(mr_codec::root::entropy_plate_string(&entropy).ok()?);
        let cost = corrected
            .bytes()
            .zip(probe.bytes())
            .enumerate()
            .filter(|(i, (a, b))| {
                let missing = (*i >= at && *i < at + gap)
                    || s.as_bytes()
                        .get(if *i < at { *i } else { i.saturating_sub(gap) })
                        == Some(&b'?');
                missing || a != b
            })
            .count();
        if corrected.len() == n
            && cost <= 4
            && ids.contains(&crate::session::sha256_hex(corrected.as_bytes()))
        {
            return Some(corrected);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_seed_symbols_require_an_independent_manifest_hash() {
        let s = mr_codec::root::entropy_plate_string(&[39; 32]).unwrap();
        let ids = vec![crate::session::sha256_hex(s.as_bytes())];
        for n in 1..=4 {
            let mut cut = s.clone();
            cut.drain(21..21 + n);
            assert_eq!(repair_seed(&cut, &ids, &mut 1000).unwrap().as_str(), s);
            assert!(repair_seed(&cut, &[], &mut 1000).is_none());
            let mut marked = s.clone().into_bytes();
            for i in 0..n {
                marked[15 + 9 * i] = b'?';
            }
            assert_eq!(
                repair_seed(std::str::from_utf8(&marked).unwrap(), &ids, &mut 1000)
                    .unwrap()
                    .as_str(),
                s
            );
        }
        let mut cut = s.clone();
        cut.drain(20..25);
        assert!(repair_seed(&cut, &ids, &mut 1000).is_none());
    }
}

#[cfg(test)]
mod readback_tests;

#[cfg(test)]
mod public_match_tests {
    use super::public_match;

    fn codes(v: &[&str]) -> Vec<(String, String)> {
        v.iter().map(|c| (String::new(), (*c).to_owned())).collect()
    }

    /// mr#278 review s2 I6: an intact record of another wallet is never silently "repaired".
    #[test]
    fn rv_a_damaged_public_record_matching_two_records_or_another_seat_is_not_repaired() {
        let two = codes(&["@0=xpub1abcdefgh", "@0=xpub1abcdxfgh"]);
        assert_eq!(public_match("@0=xpub1abcdfgh", &two), None);
        let one = codes(&["@0=xpub1abcdefgh", "@0=xpub1zzzzzzzz"]);
        assert_eq!(public_match("@0=xpub1abcdfgh", &one), Some((0, false)));
        let other = codes(&["@0=xpub1abcdefgh"]);
        assert_eq!(public_match("@1=xpub1abcdfgh", &other), None);
    }
}
