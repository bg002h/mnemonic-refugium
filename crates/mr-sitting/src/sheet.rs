//! Local sheet capture and multi-symbol decoding for the sitting's seed series.
pub(crate) mod fragments;
mod records;
use image::{GrayImage, ImageFormat, ImageReader};
pub(crate) use records::public_codes;
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use zeroize::Zeroizing;

type Result<T> = std::result::Result<T, &'static str>;
const MAX_BYTES: usize = 32 << 20;
const MAX_PIXELS: u64 = 25_000_000;
const LARGE: &str = "Image too large. Use a JPEG or PNG up to 25 megapixels and 32 MiB.";
const BAD_IMAGE: &str = "Could not read this image. Choose a JPEG or PNG photo.";

pub(crate) struct Sheet {
    pub seeds: Vec<Zeroizing<Vec<u8>>>,
    pub symbols: usize,
    pub(crate) public: Vec<Zeroizing<Vec<u8>>>,
    pub unrecognized: usize,
    // Only canonical ms1 QRs qualify for a complete creator sheet. The legacy
    // seed reader also accepts raw CompactSeedQR and equivalent encodings.
    canonical_ms1: usize,
    creator_parts: Vec<Zeroizing<Vec<u8>>>,
}

const CREATOR_PREFIX: &[u8] = b"refugium-sheet-v1 ";
const INVALID_CREATOR: &str = "Invalid creator sheet metadata.";
const INCOMPLETE_CREATOR: &str = "The creator sheet is incomplete or contains conflicting metadata. Capture the whole sheet in one frame.";

impl Sheet {
    /// Reassemble a single photo's versioned, digest-bound manifest. The
    /// digest detects mixed/damaged pages; callers still verify the public
    /// wallet and rederive its keys from the scanned seeds and passphrases.
    pub(crate) fn creator_manifest(&self) -> std::result::Result<Zeroizing<String>, String> {
        if self.creator_parts.is_empty() {
            return Err(
                "No creator sheet metadata was read. Capture all records and their white borders."
                    .into(),
            );
        }
        if self.unrecognized != 0
            || self.symbols != self.creator_parts.len() + self.canonical_ms1 + self.public.len()
            || self.canonical_ms1 != self.seeds.len()
        {
            return Err("Unexpected QR record on the creator sheet.".into());
        }

        let mut chunks = vec![None; self.creator_parts.len()];
        let mut digest = None;
        for part in &self.creator_parts {
            let text = std::str::from_utf8(part).map_err(|_| INVALID_CREATOR)?;
            let (header, body) = text.split_once('\n').ok_or(INVALID_CREATOR)?;
            let mut fields = header.split(' ');
            if fields.next() != Some("refugium-sheet-v1") || body.is_empty() {
                return Err(INVALID_CREATOR.into());
            }
            let hash = fields.next().ok_or(INVALID_CREATOR)?;
            if hash.len() != 64
                || !hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(INVALID_CREATOR.into());
            }
            if digest.replace(hash).is_some_and(|prior| prior != hash) {
                return Err(INCOMPLETE_CREATOR.into());
            }
            let (number, total) = fields
                .next()
                .and_then(|s| s.split_once('/'))
                .ok_or(INVALID_CREATOR)?;
            let decimal = |value: &str| {
                if value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(INVALID_CREATOR);
                }
                value.parse::<usize>().map_err(|_| INVALID_CREATOR)
            };
            let number = decimal(number)?;
            if fields.next().is_some() || decimal(total)? != chunks.len() {
                return Err(INCOMPLETE_CREATOR.into());
            }
            let slot = chunks.get_mut(number - 1).ok_or(INCOMPLETE_CREATOR)?;
            if slot.replace(body).is_some() {
                return Err(INCOMPLETE_CREATOR.into());
            }
        }

        let mut manifest = Zeroizing::new(String::new());
        for chunk in chunks {
            manifest.push_str(chunk.ok_or(INCOMPLETE_CREATOR)?);
        }
        if Some(crate::session::sha256_hex(manifest.as_bytes()).as_str()) != digest {
            return Err("Creator sheet metadata checksum did not match.".into());
        }
        if let Some(text) = self.unread_ms1() {
            return Err(text);
        }
        if !self.public.is_empty() {
            let meta = serde_json::from_str(&manifest).map_err(|_| INVALID_CREATOR)?;
            let codes = public_codes(&meta)?;
            let mut corrected = std::collections::BTreeSet::new();
            let mut intact = std::collections::BTreeSet::new();
            for bytes in &self.public {
                let matched = std::str::from_utf8(bytes)
                    .ok()
                    .and_then(|s| records::public_match(s, &codes));
                match matched {
                    Some((i, true)) => {
                        intact.insert(i);
                    }
                    Some((i, false)) => {
                        corrected.insert(i);
                    }
                    None => {
                        return Err(
                            "A scanned public key or wallet card differs from the recovery metadata. Remove the unrelated record.".into(),
                        );
                    }
                }
            }
            if corrected.difference(&intact).next().is_some() {
                return Err(
                    "CORRECTION NEEDED: a public record has missing characters. Reread the original or remake it, then append a clean scan.".into(),
                );
            }
        }
        Ok(manifest)
    }

    /// Bind each manifest slot to one canonical ms1 QR from the same frame.
    /// No seed can fill two slots; unused seeds also invalidate the evidence.
    pub(crate) fn bind_seeds(&self, ms1_hashes: &[String]) -> Result<Vec<&[u8]>> {
        use std::collections::BTreeMap;
        if ms1_hashes.len() != self.seeds.len() {
            return Err("The number of seed backups differs from the creator manifest.");
        }
        let mut found = BTreeMap::new();
        for seed in &self.seeds {
            let ms1 = Zeroizing::new(
                mr_codec::root::entropy_plate_string(seed)
                    .map_err(|_| "Invalid seed record in the creator sheet.")?,
            );
            found.insert(crate::session::sha256_hex(ms1.as_bytes()), seed.as_slice());
        }
        ms1_hashes
            .iter()
            .map(|id| {
                found
                    .remove(id)
                    .ok_or("A seed backup is missing, duplicated or belongs to another sitting.")
            })
            .collect()
    }

    /// The version rule's text of each scanned `ms1` of another release.
    pub(crate) fn unread_ms1_all(&self) -> impl Iterator<Item = String> + '_ {
        self.public.iter().filter_map(|p| {
            match crate::brought::parse(std::str::from_utf8(p).ok()?) {
                Err(r @ crate::brought::Refusal::Unread(_)) => Some(r.text()),
                _ => None,
            }
        })
    }

    /// How many scanned `ms1` strings do not read: damaged ones kept for
    /// repair, and those of another release.
    pub(crate) fn unreadable_ms1(&self) -> usize {
        self.public
            .iter()
            .filter(|p| std::str::from_utf8(p).is_ok_and(mr_codec::seeds::is_ms1))
            .count()
    }

    /// One entry for each scanned `mr1` or `mk1` string that does not read:
    /// the version rule's text for one of another release, `None` for a
    /// damaged one. Strings that each read are then put together: each one of
    /// a whole card that does not read gives an entry, with the card's sentence
    /// if the version rule refuses it. A string of a card that reads gives no
    /// entry, whatever wallet it belongs to.
    pub(crate) fn unread_public(&self) -> impl Iterator<Item = Option<String>> + '_ {
        use mk_codec::string_layer::{StringLayerHeader, decode_string};
        let mut faults = Vec::new();
        let mut read = Vec::new();
        for p in &self.public {
            let Ok(line) = std::str::from_utf8(p) else {
                faults.push(None);
                continue;
            };
            // Only a seat (`@0=`) stands before a code.
            let code = match line.split_once('=') {
                Some((seat, code)) if seat.starts_with('@') => code,
                _ => line,
            };
            if code.starts_with("mr1") {
                match mr_codec::codex32::unwrap(code) {
                    Ok(symbols) => match symbols.first() {
                        Some(&v) if v == mr_codec::layout::VERSION => read.push(code),
                        Some(&v) => faults.push(Some(
                            mr_codec::error::Error::UnknownVersion(u64::from(v)).to_string(),
                        )),
                        None => faults.push(None),
                    },
                    Err(_) => faults.push(None),
                }
            } else if code.starts_with("mk1") {
                // `decode_string` mends up to 4 characters: a mended string is a damaged one.
                match decode_string(code).and_then(|d| {
                    StringLayerHeader::from_5bit_symbols(d.data()).map(|_| d.corrections_applied)
                }) {
                    Ok(0) => read.push(code),
                    Ok(_) => faults.push(None),
                    Err(e) => faults.push(mr_codec::error::mk_version_text(&e)),
                }
            } else if !mr_codec::seeds::is_ms1(code) {
                // A piece of a recovery sheet's code: nothing here reads it.
                faults.push(None);
            }
        }
        // One worker for all the cards: each spawn locks its whole stack in RAM.
        faults.extend(
            crate::kit::on_codec_stack(|| unread_cards(&read).0)
                .unwrap_or_else(|| read.iter().map(|_| None).collect()),
        );
        faults.into_iter()
    }

    /// The first of them, for a screen that refuses the whole frame.
    pub(crate) fn unread_ms1(&self) -> Option<String> {
        self.unread_ms1_all().next()
    }

    pub(crate) fn has_creator_parts(&self) -> bool {
        !self.creator_parts.is_empty()
    }

    pub(crate) fn matches_creator_parts(&self, expected: &[String]) -> bool {
        self.creator_parts.len() == expected.len()
            && expected.iter().all(|s| {
                self.creator_parts
                    .iter()
                    .any(|p| p.as_slice() == s.as_bytes())
            })
    }
}

/// The most ways one chunk set's strings are put together (`SPEC_versioning_v0_1.md` R49).
const MAX_CARD_CHOICES: usize = 256;

/// The entries of the whole cards in `strings`, each of which reads alone: one
/// for each string of a card that does not read, with the version rule's
/// sentence if it has one. A string that is in a card that reads is never
/// blamed (R49). A set that misses a chunk is not judged; one with more than
/// [`MAX_CARD_CHOICES`] ways to put it together is not read, and each of its
/// strings gives `None`.
///
/// Call it on the codec's stack ([`crate::kit::on_codec_stack`]).
///
/// Beside them, the reason a writer refuses the whole list: the version rule's
/// sentence of any choice, whether or not a string is blamed for it, or the
/// sentence for a set with too many ways.
pub(crate) fn unread_cards(strings: &[&str]) -> (Vec<Option<String>>, Option<String>) {
    judge_cards(strings, crate::kit::card_fault)
}

pub(crate) fn judge_cards(
    strings: &[&str],
    judge: impl Fn(&[String]) -> Option<Option<String>>,
) -> (Vec<Option<String>>, Option<String>) {
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    use std::collections::{BTreeMap, BTreeSet};
    let mut faults = Vec::new();
    let mut refused = None;
    // (format, set id, chunks in the set) to the strings at each chunk index.
    let mut sets = BTreeMap::<(&str, u32, u8), BTreeMap<u8, BTreeSet<&str>>>::new();
    // Each card as its chunk slots, each slot with the strings that can fill it.
    let mut cards = Vec::<Vec<Vec<&str>>>::new();
    // An md1 string's set id, count and index: the 38-bit header mr1 has too.
    let md1_chunk = |s: &str| {
        let bits = s.get(3..11)?.chars().try_fold(0u64, |bits, c| {
            Some((bits << 5) | mr_codec::codex32::ALPHABET.find(c)? as u64)
        })?;
        // Version 1 and the chunked bit; a string of another version is judged alone.
        (bits >> 34 == 0b11).then_some((
            (
                "md1",
                ((bits >> 14) & 0xf_ffff) as u32,
                ((bits >> 8) & 63) as u8 + 1,
            ),
            ((bits >> 2) & 63) as u8,
        ))
    };
    for &s in strings {
        let chunk = if s.starts_with("mk1") {
            match decode_string(s)
                .and_then(|d| StringLayerHeader::from_5bit_symbols(d.data()))
                .map(|(header, _)| header)
            {
                Ok(StringLayerHeader::Chunked {
                    chunk_set_id,
                    total_chunks,
                    chunk_index,
                    ..
                }) => Some((("mk1", chunk_set_id, total_chunks), chunk_index)),
                _ => None,
            }
        } else if s.starts_with("md1") {
            md1_chunk(s)
        } else {
            mr_codec::chunked::read_chunk(s)
                .ok()
                .map(|c| (("mr1", c.header.set_id, c.header.count), c.header.index))
        };
        match chunk {
            // No card has such a string: its index is not below its count.
            Some((set, index)) if index >= set.2 => faults.push(None),
            Some((set, index)) => {
                sets.entry(set)
                    .or_default()
                    .entry(index)
                    .or_default()
                    .insert(s);
            }
            None => cards.push(vec![vec![s]]),
        }
    }
    for ((_, id, count), slots) in sets {
        if !(0..count).all(|i| slots.contains_key(&i)) {
            // Two different strings with one place in the set: one is not of it.
            let twice = slots.values().filter(|slot| slot.len() > 1);
            faults.extend(twice.flatten().map(|_| None));
            continue;
        }
        let slots: Vec<Vec<&str>> = slots.into_values().map(Vec::from_iter).collect();
        if slots
            .iter()
            .try_fold(1usize, |n, slot| n.checked_mul(slot.len()))
            .is_some_and(|n| n <= MAX_CARD_CHOICES)
        {
            cards.push(slots);
        } else {
            faults.extend(slots.iter().flatten().map(|_| None));
            refused.get_or_insert_with(|| {
                format!(
                    "too many different strings have the set id {id:05x} to check them: give the strings of one card at a time"
                )
            });
        }
    }
    let mut blamed = BTreeMap::new();
    let mut good = BTreeSet::new();
    for slots in cards {
        let mut choices: Vec<Vec<String>> = vec![Vec::new()];
        for slot in &slots {
            choices = choices
                .iter()
                .flat_map(|head| {
                    slot.iter().map(|&s| {
                        let mut card = head.clone();
                        card.push(s.to_owned());
                        card
                    })
                })
                .collect();
        }
        for card in choices {
            match judge(&card) {
                None => good.extend(card),
                Some(sentence) => {
                    refused = refused.or_else(|| sentence.clone());
                    for s in card {
                        let entry = blamed.entry(s).or_insert(None);
                        *entry = entry.take().or_else(|| sentence.clone());
                    }
                }
            }
        }
    }
    blamed.retain(|s, _| !good.contains(s));
    faults.extend(blamed.into_values());
    (faults, refused)
}

fn dimensions(w: u32, h: u32) -> Result<()> {
    if w == 0 || h == 0 || w.max(h) > 16384 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(LARGE);
    }
    Ok(())
}

fn grayscale(bytes: &[u8]) -> Result<GrayImage> {
    let format = image::guess_format(bytes).map_err(|_| BAD_IMAGE)?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg) {
        return Err(BAD_IMAGE);
    }
    let reader = || ImageReader::with_format(Cursor::new(bytes), format);
    let (w, h) = reader().into_dimensions().map_err(|_| BAD_IMAGE)?;
    dimensions(w, h)?;
    reader()
        .decode()
        .map(|im| im.into_luma8())
        .map_err(|_| BAD_IMAGE)
}

/// The stack of the thread that reads a photo (the program's own is as large).
const SCAN_STACK: usize = 1 << 20;
/// The longest one photo is read; the codes found by then count.
const READ_LIMIT: Duration = Duration::from_secs(60);
/// One wait for the thread that reads. The limit is counted in these waits: `mr-sitting` never
/// reads the machine's clock (mr spec section 7).
const WAIT: Duration = Duration::from_millis(100);
const TOO_LONG: &str = "Reading this photo took more than a minute, so mr-sitting no longer waits for it, and no code was read. Take the photo again: the page fills the picture, on a plain background, in good light.";
const STILL_READING: &str = "The photo before this one is still being read. Wait a few minutes, then choose this photo again.";
const CANCELLED: &str = "Scan cancelled.";
/// A photo is being read. One at a time: a read that ran past its limit keeps its pixels until
/// the scan it is in ends.
static READING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// This thread only reads a photo: a panic in it ends the read and not the program.
    static SCANNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this thread is one that reads a photo.
pub(crate) fn scanning() -> bool {
    SCANNING.with(std::cell::Cell::get)
}

/// Whether a photo is still being read, so that its pixels are in memory.
pub(crate) fn reading() -> bool {
    READING.load(Ordering::Acquire)
}

/// Test seams of the scan thread: it cannot start; it panics; it goes on until it is let go.
#[cfg(test)]
static NO_THREAD: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static PANICS: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static HELD: AtomicBool = AtomicBool::new(false);

/// The scan thread's seams and [`READING`] are the whole program's: a test that uses them holds this.
#[cfg(test)]
pub(crate) fn one_read() -> std::sync::MutexGuard<'static, ()> {
    static ONE_READ: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE_READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Test seam: a photo ran past its limit and is read until [`let_go`].
#[cfg(test)]
pub(crate) fn hold_a_read() {
    HELD.store(true, Ordering::SeqCst);
    let e = decode_within(GrayImage::new(100, 100), Duration::from_millis(1)).err();
    assert_eq!(e, Some(TOO_LONG));
}

/// Ends [`hold_a_read`]'s read, and waits until its pixels are wiped.
#[cfg(test)]
pub(crate) fn let_go() {
    HELD.store(false, Ordering::SeqCst);
    while reading() {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Clears [`READING`] when the read ends, by a panic too.
struct Reading;
impl Drop for Reading {
    fn drop(&mut self) {
        READING.store(false, Ordering::Release);
    }
}

pub(crate) fn decode(image: GrayImage) -> Result<Sheet> {
    decode_within(image, READ_LIMIT)
}

/// [`decode`] with its time limit. The scans run on their own thread, because one scan of a busy
/// photo can take minutes and the library has no way to stop it: at the limit the thread is told
/// to stop after the scan it is in, and its locked pixels are wiped when it does.
fn decode_within(image: GrayImage, limit: Duration) -> Result<Sheet> {
    let (w, h) = image.dimensions();
    dimensions(w, h)?;
    let mut left = limit;
    while READING.swap(true, Ordering::AcqRel) {
        if crate::wipe::stop_requested() {
            return Err(CANCELLED);
        }
        if left.is_zero() {
            return Err(STILL_READING);
        }
        let wait = WAIT.min(left);
        std::thread::sleep(wait);
        left -= wait;
    }
    let mut left = limit;
    let pixels = Arc::new(Zeroizing::new(image.into_raw()));
    let quit = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<Zeroizing<Vec<u8>>>();
    let work = {
        let (pixels, quit) = (pixels.clone(), quit.clone());
        // Counted before the spawn, so that an end of the program waits for the wipe of the pixels
        // and does not call them wiped before (E-SIT-62).
        let guard = crate::wipe::RunGuard::start();
        move || {
            let _run = guard;
            // Dropped in reverse order: the pixels are wiped before the next read may start.
            let _reading = Reading;
            let (pixels, tx) = (pixels, tx);
            SCANNING.with(|s| s.set(true));
            #[cfg(test)]
            assert!(!PANICS.load(Ordering::SeqCst), "a test's panic");
            #[cfg(test)]
            while HELD.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            scan_all(&pixels, w, h, &quit, &mut |code| {
                let _ = tx.send(code);
            });
        }
    };
    let mut payloads: Vec<Zeroizing<Vec<u8>>> = Vec::new();
    let mut late = false;
    #[cfg(test)]
    let refused = NO_THREAD.load(Ordering::SeqCst);
    #[cfg(not(test))]
    let refused = false;
    let started = !refused
        && std::thread::Builder::new()
            .stack_size(SCAN_STACK)
            .spawn(work)
            .is_ok();
    if !started {
        // No thread (e.g. under the memory lock): read here, with no limit.
        let _reading = Reading;
        scan_all(&pixels, w, h, &quit, &mut |code| {
            if !payloads.contains(&code) {
                payloads.push(code);
            }
        });
        drop(pixels);
    } else {
        drop(pixels);
        loop {
            let wait = WAIT.min(left);
            match rx.recv_timeout(wait) {
                Ok(code) => {
                    if !payloads.contains(&code) {
                        payloads.push(code);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => left -= wait,
            }
            if crate::wipe::stop_requested() {
                quit.store(true, Ordering::Release);
                return Err(CANCELLED);
            }
            if left.is_zero() {
                quit.store(true, Ordering::Release);
                late = true;
                break;
            }
        }
    }
    if payloads.is_empty() {
        return Err(if late {
            TOO_LONG
        } else {
            "No QR codes could be read. Include the white borders, improve the light, or move closer and try again."
        });
    }
    classify(payloads)
}

/// The 20 scans of a photo of `w` by `h` `pixels`: each code read goes to `found`; `quit` ends
/// them after the scan under way.
fn scan_all(
    pixels: &[u8],
    w: u32,
    h: u32,
    quit: &AtomicBool,
    found: &mut dyn FnMut(Zeroizing<Vec<u8>>),
) {
    // A dense sheet can make finder patterns from adjacent codes look like
    // one symbol. Overlapping crops isolate them while the full-frame pass
    // retains codes crossing a crop boundary.
    let mut scan = |x: u32, y: u32, width: u32, height: u32, turn: u8| {
        if width < 21 || height < 21 || quit.load(Ordering::Acquire) {
            return;
        }
        let (rw, rh) = if turn % 2 == 0 {
            (width, height)
        } else {
            (height, width)
        };
        let mut region =
            rqrr::PreparedImage::prepare_from_greyscale(rw as usize, rh as usize, |dx, dy| {
                let (dx, dy) = (dx as u32, dy as u32);
                let (px, py) = match turn {
                    1 => (dy, height - 1 - dx),
                    2 => (width - 1 - dx, height - 1 - dy),
                    3 => (width - 1 - dy, dx),
                    _ => (dx, dy),
                };
                pixels[((y + py) * w + x + px) as usize]
            });
        for grid in region.detect_grids() {
            let mut bytes = Zeroizing::new(Vec::new());
            if grid.decode_to(&mut *bytes).is_ok() {
                found(bytes);
            }
        }
    };
    let cw = (w * 5).div_ceil(8);
    let ch = (h * 5).div_ceil(8);
    for turn in 0..4 {
        // Finder grouping in a dense sheet is order-dependent. Try all four
        // scan directions over the original pixels. Detection runs on a
        // single capture, after the operator closes the camera preview.
        scan(0, 0, w, h, turn);
        for x in [0, w - cw] {
            for y in [0, h - ch] {
                scan(x, y, cw, ch, turn);
            }
        }
    }
}

/// The sheet a photo whose QR codes read `payloads` gives.
#[cfg(test)]
pub(crate) fn photographed(payloads: &[&str]) -> Sheet {
    let payloads = payloads
        .iter()
        .map(|s| Zeroizing::new(s.as_bytes().to_vec()))
        .collect();
    classify(payloads)
        .expect("classify the codes")
        .resolve_photo()
}

fn classify(payloads: Vec<Zeroizing<Vec<u8>>>) -> Result<Sheet> {
    let mut sheet = Sheet {
        seeds: Vec::new(),
        symbols: payloads.len(),
        public: Vec::new(),
        unrecognized: payloads.len(),
        canonical_ms1: 0,
        creator_parts: Vec::new(),
    };
    for bytes in payloads {
        if bytes.starts_with(fragments::PREFIX.as_bytes()) {
            sheet.public.push(bytes);
            sheet.unrecognized -= 1;
            continue;
        }
        if bytes.starts_with(CREATOR_PREFIX) {
            sheet.creator_parts.push(bytes);
            sheet.unrecognized -= 1;
            continue;
        }
        if std::str::from_utf8(&bytes).is_ok_and(records::public_line) {
            sheet.public.push(bytes);
            sheet.unrecognized -= 1;
            continue;
        }
        // Keep an `ms1` of another release, whatever its length: `unread_ms1` names it.
        if std::str::from_utf8(&bytes).is_ok_and(|text| {
            matches!(
                crate::brought::parse_plate(text),
                Err(crate::brought::Refusal::Unread(_))
            )
        }) {
            sheet.public.push(bytes);
            sheet.unrecognized -= 1;
            continue;
        }
        // Keep scan-shaped damaged seed strings for evidence-bound repair in the batch editor.
        if bytes.starts_with(b"ms1")
            && matches!(bytes.len(), 46..=50 | 52..=56 | 58..=62 | 65..=69 | 71..=75)
            && bytes.iter().all(|b| b.is_ascii_graphic())
        {
            let text = std::str::from_utf8(&bytes).map_err(|_| INVALID_SCAN)?;
            let canonical = crate::brought::parse_plate(text).ok().and_then(|seed| {
                mr_codec::root::entropy_plate_string(&seed)
                    .ok()
                    .map(Zeroizing::new)
            });
            if canonical.as_deref().is_none_or(|s| s != text) {
                sheet.public.push(bytes);
                sheet.unrecognized -= 1;
                continue;
            }
        }
        let seed = match bytes.len() {
            16 | 32 => bytes,
            _ => {
                let Ok(text) = std::str::from_utf8(&bytes) else {
                    continue;
                };
                if !mr_codec::seeds::is_ms1(text) {
                    continue;
                }
                let Ok(seed) = crate::brought::parse_plate(text) else {
                    continue;
                };
                let canonical = Zeroizing::new(
                    mr_codec::root::entropy_plate_string(&seed)
                        .map_err(|_| "Could not read the seed record.")?,
                );
                if canonical.as_bytes() == bytes.as_slice() {
                    sheet.canonical_ms1 += 1;
                }
                seed
            }
        };
        sheet.unrecognized -= 1;
        if !sheet.seeds.contains(&seed) {
            sheet.seeds.push(seed);
        }
    }
    Ok(sheet)
}

/// One explicit scanner submission, including repeats. The writer's largest
/// manifest has 512 512-byte fragments plus their headers.
pub(crate) const MAX_SCANNER_BATCH: usize = 512 * 1024;
const INVALID_SCAN: &str =
    "The batch includes an invalid scanner record. Scan each complete QR again.";

/// Wedge scanners submit a code as text followed by Return. The header and
/// body inside a metadata QR are separated by a newline of their own.
pub(crate) fn scanner_batch(text: &str) -> std::result::Result<Sheet, String> {
    use std::collections::BTreeSet;
    if text.len() > MAX_SCANNER_BATCH {
        return Err("Scanner batch exceeds 512 KiB.".into());
    }
    let expanded;
    let text = if text.lines().any(|s| s.starts_with(fragments::PREFIX))
        || text.split('\r').any(|s| s.starts_with(fragments::PREFIX))
    {
        expanded = fragments::expand(text)?;
        expanded.as_str()
    } else {
        text
    };
    let mut lines = text
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .enumerate();
    let mut metadata = Vec::new();
    let mut unique = BTreeSet::new();
    let mut pieces = BTreeSet::new();
    let mut total = None;
    let mut rest = Vec::new();
    while let Some((row, line)) = lines.next() {
        if line.as_bytes().starts_with(CREATOR_PREFIX) {
            let Some((_, body)) = lines.next() else {
                return Err(format!(
                    "Metadata header on line {} needs its body.",
                    row + 1
                ));
            };
            if line.len() > 128
                || body.len() > 512
                || !body.is_ascii()
                || body.bytes().any(|c| c.is_ascii_control())
            {
                return Err(INVALID_SCAN.into());
            }
            if unique.insert((line, body)) {
                let (i, n) = line
                    .rsplit_once(' ')
                    .and_then(|(_, s)| s.split_once('/'))
                    .ok_or(INVALID_SCAN)?;
                let i = i.parse::<usize>().map_err(|_| INVALID_SCAN)?;
                let n = n.parse::<usize>().map_err(|_| INVALID_SCAN)?;
                if n > 512
                    || i == 0
                    || i > n
                    || total.replace(n).is_some_and(|t| t != n)
                    || !pieces.insert(i)
                {
                    return Err("Conflicting recovery parts. Remove the unrelated lines or start a new batch.".into());
                }
                metadata.push(Zeroizing::new(format!("{line}\n{body}").into_bytes()));
            }
        } else if unique.insert((line, "")) {
            rest.push((row + 1, line));
        }
        if unique.len() > 1024 {
            return Err("Too many distinct QR records in this batch.".into());
        }
    }
    if let Some(n) = total {
        let missing: Vec<_> = (1..=n)
            .filter(|i| !pieces.contains(i))
            .map(|i| i.to_string())
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Still needed: recovery metadata part(s) {} of {n}. Add scans below.",
                missing.join(", ")
            ));
        }
    }
    if unique.is_empty() {
        return Err("No records scanned.".into());
    }
    let mut sheet = classify(metadata)?;
    let mut ids = Vec::new();
    let mut slots = Vec::new();
    let mut public_inventory = None;
    if sheet.has_creator_parts() {
        let raw = sheet.creator_manifest()?;
        let m: serde_json::Value = serde_json::from_str(&raw).map_err(|_| INVALID_SCAN)?;
        if !matches!(
            m["scope"].as_str(),
            Some("seed-stage" | "creator" | "creator-with-external" | "holder")
        ) {
            return Err(INVALID_SCAN.into());
        }
        public_inventory = Some(public_codes(&m)?);
        for (i, seed) in m["seeds"]
            .as_array()
            .ok_or(INVALID_SCAN)?
            .iter()
            .enumerate()
        {
            ids.push(seed["ms1_sha256"].as_str().ok_or(INVALID_SCAN)?.to_owned());
            // A manifest is untrusted terminal input. Only display known slot syntax.
            let label = seed["slot"].as_str().filter(|s| {
                matches!(*s, "hot")
                    || s.strip_prefix("key ")
                        .is_some_and(|l| l.len() == 1 && l.bytes().all(|b| b.is_ascii_uppercase()))
                    || s.strip_prefix("root ").is_some_and(|n| {
                        !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit())
                    })
            });
            slots.push(
                label
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("seed {}", i + 1)),
            );
        }
        if ids.is_empty() && m["scope"] != "holder" {
            return Err(INVALID_SCAN.into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut intact = BTreeSet::new();
    let mut corrections = Vec::new();
    let mut budget = 4096usize;
    let mut public_rereads = Vec::new();
    let mut public_intact = BTreeSet::new();
    for (row, line) in rest {
        if records::public_line(line) {
            if let Some(codes) = &public_inventory {
                match records::public_match(line, codes) {
                    Some((index, true)) => {
                        public_intact.insert(index);
                    }
                    Some((index, false)) => public_rereads.push((row, index)),
                    None => {
                        return Err(format!(
                            "The public key or wallet card on line {row} does not match this recovery kit. Remove that line and retain the others."
                        ));
                    }
                }
            }
            sheet.public.push(Zeroizing::new(line.as_bytes().to_vec()));
            sheet.symbols += 1;
            continue;
        }
        // An ms1 of another release is named, whatever its length (R59): no
        // fresh scan mends it.
        let ms1 = mr_codec::seeds::is_ms1(line).then(|| crate::brought::parse_plate(line));
        if let Some(Err(r @ crate::brought::Refusal::Unread(_))) = ms1 {
            return Err(format!("Line {row}: {}", r.text()));
        }
        let mut repaired = None;
        let words = matches!(
            line.split_ascii_whitespace().count(),
            12 | 15 | 18 | 21 | 24
        );
        // Every ms1 length that `mr` reads.
        let mut seed =
            if words || (matches!(line.len(), 50 | 56 | 62 | 69 | 75) && line.starts_with("ms1")) {
                crate::brought::parse_plate(line).ok()
            } else {
                None
            };
        if seed.is_none() && !ids.is_empty() {
            repaired = records::repair_seed(line, &ids, &mut budget);
            seed = repaired
                .as_deref()
                .and_then(|v| crate::brought::parse_plate(v).ok());
        }
        let Some(seed) = seed else {
            return Err(records::unread_seed_line(row, line, !ids.is_empty()));
        };
        let canonical =
            Zeroizing::new(mr_codec::root::entropy_plate_string(&seed).map_err(|_| INVALID_SCAN)?);
        if !words && canonical.as_str() != repaired.as_ref().map_or(line, |r| r.as_str()) {
            return Err(records::typed_seed_line(row));
        }
        let hash = crate::session::sha256_hex(canonical.as_bytes());
        if !ids.is_empty() && !ids.contains(&hash) {
            return Err(format!(
                "Seed on line {row} belongs to another sheet. Remove that line with Ctrl-K."
            ));
        }
        if repaired.is_some() {
            let slot = ids
                .iter()
                .position(|id| id == &hash)
                .map(|i| slots[i].as_str())
                .unwrap_or("seed");
            corrections.push((hash.clone(), format!("{slot} on line {row}")));
        } else {
            intact.insert(hash.clone());
        }
        if seen.insert(hash) {
            sheet.seeds.push(seed);
            sheet.symbols += 1;
            sheet.canonical_ms1 += 1;
        }
    }
    for (row, index) in public_rereads {
        if !public_intact.contains(&index) {
            return Err(format!(
                "CORRECTION NEEDED: public record on line {row}. Reread that QR or remake the copy, then append its clean scan."
            ));
        }
    }
    let pending: Vec<_> = corrections
        .iter()
        .filter(|(hash, _)| !intact.contains(hash))
        .map(|(_, label)| label.as_str())
        .collect();
    if !pending.is_empty() {
        return Err(format!(
            "CORRECTION NEEDED: {}. Reread the original or remake the backup. Append a clean scan to verify it.",
            pending.join(", ")
        ));
    }
    if sheet.has_creator_parts() {
        let missing: Vec<_> = ids
            .iter()
            .zip(&slots)
            .filter(|(id, _)| !seen.contains(*id))
            .map(|(_, name)| name.as_str())
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Still needed: {}. Matched {} seed(s). Add scans below.",
                missing.join(", "),
                seen.len()
            ));
        }
        sheet.creator_manifest()?;
        sheet.bind_seeds(&ids)?;
    } else if !sheet.public.is_empty() && !sheet.has_wallet_card() {
        return Err("Still needed: MR1 wallet card or recovery metadata. Add scans below.".into());
    }
    Ok(sheet)
}

/// Explicit scanner action for a wallet whose optional manifest is incomplete.
pub(crate) fn native_batch(text: &str) -> std::result::Result<Sheet, String> {
    if text.len() > MAX_SCANNER_BATCH {
        return Err(INVALID_SCAN.into());
    }
    let mut native = Zeroizing::new(String::with_capacity(text.len()));
    let mut lines = text
        .split(['\n', '\r'])
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(line) = lines.next() {
        if line.as_bytes().starts_with(CREATOR_PREFIX) {
            // A clipped header may be followed immediately by the next native scan.
            if lines.peek().is_some_and(|s| {
                !records::public_line(s)
                    && !s.starts_with("ms1")
                    && !s.starts_with(fragments::PREFIX)
                    && !s.as_bytes().starts_with(CREATOR_PREFIX)
            }) {
                lines.next();
            }
        } else {
            native.push_str(line);
            native.push('\n');
        }
    }
    let sheet = scanner_batch(&native)?;
    if !sheet.native() {
        return Err("Still needed: the MR1 wallet card.".into());
    }
    Ok(sheet)
}

impl Sheet {
    pub(crate) fn has_wallet_card(&self) -> bool {
        self.public.iter().any(|p| p.starts_with(b"mr1"))
    }

    pub(crate) fn native(&self) -> bool {
        !self.has_creator_parts() && self.has_wallet_card()
    }

    pub(crate) fn scanner_text(&self) -> std::result::Result<Zeroizing<String>, &'static str> {
        if self.unrecognized != 0 || self.canonical_ms1 != self.seeds.len() {
            return Err("Unexpected QR in photo. Reframe the recovery codes.");
        }
        let mut text = Zeroizing::new(String::with_capacity(MAX_SCANNER_BATCH));
        let mut add = |s: &str| {
            if text.len() + s.len() + 1 > MAX_SCANNER_BATCH {
                return Err("Scanner batch exceeds 512 KiB.");
            }
            text.push_str(s);
            text.push('\n');
            Ok(())
        };
        for p in self.creator_parts.iter().chain(&self.public) {
            add(std::str::from_utf8(p).map_err(|_| INVALID_SCAN)?)?;
        }
        for seed in &self.seeds {
            add(&Zeroizing::new(
                mr_codec::root::entropy_plate_string(seed).map_err(|_| INVALID_SCAN)?,
            ))?;
        }
        Ok(text)
    }

    pub(crate) fn resolve_photo(self) -> Self {
        if self
            .public
            .iter()
            .any(|p| p.starts_with(fragments::PREFIX.as_bytes()) || p.starts_with(b"ms1"))
        {
            if let Some(sheet) = self
                .scanner_text()
                .ok()
                .and_then(|s| scanner_batch(&s).ok())
            {
                return sheet;
            }
        }
        self
    }

    pub(crate) fn needs_more(&self) -> bool {
        self.scanner_text().ok().is_some_and(|s| {
            self.public
                .iter()
                .any(|p| p.starts_with(fragments::PREFIX.as_bytes()))
                || (self.native() && crate::native_restore::Plates::read(self).is_err())
                || (!self.has_creator_parts() && !self.has_wallet_card())
                || scanner_batch(&s).is_err()
        })
    }
}
/// The refusal of a photo or camera read whose memory probe the kernel refused in default mode
/// (E-SIT-71): a sentinel; [`probe_refusal`] turns it into the holder's text.
pub(crate) const PROBE_REFUSED: &str = "probe refused";

/// The text for a refused probe `e` (ST-HARD-16, or ST-HARD-17 with `st17`: the creator read-back
/// and the scan batch), with the probe's OS error; `None` for any other error.
pub(crate) fn probe_refusal(e: &str, st17: bool) -> Option<String> {
    (e == PROBE_REFUSED).then(|| {
        format!(
            "This sheet picture cannot be read here: decoding it needs more memory than mr-sitting can keep locked in RAM ({}), and mr-sitting does not go on unlocked. {}",
            crate::valve::probe_error(),
            if st17 {
                "Use the scanner or type the records instead."
            } else {
                "Enter each seed another way instead."
            }
        )
    })
}

fn photo_budget(size: usize) -> usize {
    MAX_PIXELS as usize * 16 + size
}

/// W9 (SI-PHOTO erratum): whether a photo read of the largest accepted image could run now.
/// Best-effort mode always can (and probes nothing, so no refusal is left pending); otherwise the
/// kernel is asked as `Prepared::try_new` asks, at the largest pixel count and file size.
pub(crate) fn photo_check_fits() -> bool {
    crate::valve::best_effort() || crate::valve::probe(photo_budget(MAX_BYTES)).is_ok()
}

pub(crate) fn photo(path: &Path) -> Result<Prepared> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .map_err(|_| "Could not open the photo. Check its path and read permission.")?;
    let meta = file.metadata().map_err(|_| BAD_IMAGE)?;
    if !meta.is_file() {
        return Err("Choose a regular JPEG or PNG file.");
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err(LARGE);
    }
    Prepared::try_new(Source::Photo(file), meta.len() as usize)
}

#[repr(C)]
#[derive(Default)]
struct CameraFormat {
    width: u32,
    height: u32,
    stride: u32,
    size: u32,
    jpeg: u32,
}

impl CameraFormat {
    fn image(&self, frame: &[u8]) -> Result<GrayImage> {
        if self.jpeg != 0 {
            return grayscale(frame);
        }
        let stride = self.stride as usize;
        if stride < self.width as usize * 2
            || stride.saturating_mul(self.height as usize) > frame.len()
        {
            return Err("Incomplete camera frame.");
        }
        Ok(GrayImage::from_fn(self.width, self.height, |x, y| {
            image::Luma([frame[y as usize * stride + 2 * x as usize]])
        }))
    }

    fn capture_result(
        &self,
        count: libc::c_int,
        bytes: &[u8],
        bad_frames: &mut u8,
    ) -> Result<Option<GrayImage>> {
        let image = match count {
            0 => return Ok(None), // Warm-up or idle poll. Keep the current streak.
            -2 => Err("Camera flagged the frame as unusable."),
            n if n > 0 => self.image(
                bytes
                    .get(..n as usize)
                    .ok_or("Invalid camera buffer size.")?,
            ),
            _ => return Err(CAPTURE_FAILED),
        };
        match image {
            Ok(frame) => {
                *bad_frames = 0;
                Ok(Some(frame))
            }
            Err(_) => {
                *bad_frames += 1;
                if *bad_frames > 3 {
                    Err(
                        "Four consecutive camera frames were unreadable. Reposition the camera or reconnect it and retry.",
                    )
                } else {
                    Ok(None)
                }
            }
        }
    }
}

const CAPTURE_FAILED: &str =
    "Camera capture failed. Check the connection, close other camera apps and try again.";

unsafe extern "C" {
    fn sitting_camera_supported(fd: libc::c_int) -> libc::c_int;
    fn sitting_camera_format(fd: libc::c_int, out: *mut CameraFormat) -> libc::c_int;
    fn sitting_camera_start(fd: libc::c_int) -> *mut libc::c_void;
    fn sitting_camera_stop(stream: *mut libc::c_void) -> libc::c_int;
    fn sitting_camera_frame(
        stream: *mut libc::c_void,
        out: *mut u8,
        capacity: usize,
    ) -> libc::c_int;
}

fn open_camera(index: usize) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(format!("/dev/video{index}"))
}

enum Source {
    Photo(File),
    Camera(File, CameraFormat),
    /// Test seam ([`fake_camera_for_test`]): a camera that yields this frame, or
    /// whose capture fails (`None`).
    #[cfg(test)]
    Fake(Option<GrayImage>),
}

#[cfg(test)]
thread_local! {
    static FAKE_CAMERA: std::cell::RefCell<Option<Option<GrayImage>>> =
        const { std::cell::RefCell::new(None) };
}

/// Test seam: `cameras()` lists one camera and `camera(0)` opens one that yields
/// `frame` (`None`: a capture that fails), so the Session's camera paths run on a
/// host with no /dev/video node. Not compiled outside tests.
#[cfg(test)]
pub(crate) fn fake_camera_for_test(frame: Option<GrayImage>) {
    FAKE_CAMERA.with(|f| *f.borrow_mut() = Some(frame));
}

pub(crate) struct Prepared {
    bad_frames: u8,
    stream: Option<std::ptr::NonNull<libc::c_void>>,
    source: Source,
    /// The read buffer's size; the buffer itself is allocated after consent.
    size: usize,
    bytes: Zeroizing<Vec<u8>>,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        // A probe refusal still unconsented (given up) leaves no trace.
        crate::valve::cancel();
        let _ = self.stop();
    }
}

// Forget the handle only when the adapter has released every mapping.
fn stop_stream<T: Copy>(stream: &mut Option<T>, stop: impl FnOnce(T) -> bool) -> Result<()> {
    if let Some(handle) = *stream {
        if !stop(handle) {
            return Err("Could not stop the camera cleanly. Reconnect it and retry.");
        }
        *stream = None;
    }
    Ok(())
}

#[test]
fn failed_stream_stop_preserves_the_handle_for_retry() {
    let mut stream = Some(42);
    assert!(stop_stream(&mut stream, |_| false).is_err());
    assert_eq!(stream, Some(42));
    stop_stream(&mut stream, |id| id == 42).unwrap();
    assert_eq!(stream, None);
    stop_stream(&mut stream, |_| panic!("already released")).unwrap();
}

impl Prepared {
    pub(crate) fn stop(&mut self) -> Result<()> {
        self.bad_frames = 0;
        stop_stream(&mut self.stream, |stream| {
            // SAFETY: this exclusive borrow owns the stream and its file descriptor is live.
            unsafe { sitting_camera_stop(stream.as_ptr()) == 0 }
        })
    }

    /// The unit rows' constructor: they test the valve, so they run in best-effort mode (E-SIT-71).
    #[cfg(test)]
    fn new(source: Source, size: usize) -> Self {
        crate::valve::set_best_effort();
        Self::try_new(source, size).expect("a best-effort probe never refuses")
    }

    fn try_new(source: Source, size: usize) -> Result<Self> {
        // The decode's peak working set (measured at most 11.1 bytes per
        // MAX_PIXELS pixel, a progressive CMYK JPEG; 16 leaves headroom),
        // asked of the kernel once before consent (an untouched mapping,
        // unmapped at once, not an allocation): a refusal makes the valve
        // report fired, so the gate asks, but the unlock itself waits for the
        // consent (`valve::commit` after the gate), so a holder who declines
        // keeps every lock. A refusal after consent is met by the decode.
        // The read buffer (`size`, up to MAX_BYTES) is part of the same ask and
        // is allocated only after the consent, for the same reason.
        // In default mode (E-SIT-71) a refusal refuses this read alone: nothing is unlocked and
        // nothing is read (the sentinel [`PROBE_REFUSED`]; each caller shows ST-HARD-16, -17 or -11).
        if crate::valve::probe(photo_budget(size)).is_err() {
            return Err(PROBE_REFUSED);
        }
        Ok(Self {
            bad_frames: 0,
            stream: None,
            source,
            size,
            bytes: Zeroizing::new(Vec::new()),
        })
    }

    /// No allocation that can fail under the lock limit precedes consent (the
    /// kernel is asked instead, `new`); the read buffer is allocated right
    /// after it, before any external secret is read, and neither acquisition
    /// path grows it afterwards.
    pub(crate) fn read_after<E>(
        mut self,
        mut gate: impl FnMut() -> std::result::Result<(), E>,
    ) -> std::result::Result<Result<Sheet>, E> {
        loop {
            match self.frame_after(&mut gate)? {
                Ok(Some(frame)) => return Ok(self.stop().and_then(|()| decode(frame))),
                Ok(None) => continue,
                Err(error) => return Ok(Err(error)),
            }
        }
    }

    pub(crate) fn frame_after<E>(
        &mut self,
        gate: impl FnOnce() -> std::result::Result<(), E>,
    ) -> std::result::Result<Result<Option<GrayImage>>, E> {
        if let Err(e) = gate() {
            crate::valve::cancel();
            return Err(e);
        }
        crate::valve::commit();
        Ok(self.read())
    }

    fn read(&mut self) -> Result<Option<GrayImage>> {
        if self.bytes.len() != self.size {
            self.bytes = Zeroizing::new(vec![0; self.size]);
        }
        let gray = match &mut self.source {
            Source::Photo(file) => {
                file.read_exact(&mut self.bytes).map_err(|_| BAD_IMAGE)?;
                if file.read(&mut [0]).map_err(|_| BAD_IMAGE)? != 0 {
                    return Err("Photo size changed. Select it again.");
                }
                grayscale(&self.bytes)?
            }
            #[cfg(test)]
            Source::Fake(frame) => frame.clone().ok_or(CAPTURE_FAILED)?,
            Source::Camera(file, fmt) => {
                if self.stream.is_none() {
                    // SAFETY: the fd remains owned by this Prepared until after stop.
                    self.stream =
                        std::ptr::NonNull::new(unsafe { sitting_camera_start(file.as_raw_fd()) });
                }
                let stream = self.stream.ok_or(CAPTURE_FAILED)?;
                // SAFETY: the stream is live, and the adapter writes at most the
                // supplied length without retaining the pointer.
                let count = unsafe {
                    sitting_camera_frame(stream.as_ptr(), self.bytes.as_mut_ptr(), self.bytes.len())
                };
                return fmt.capture_result(count, &self.bytes, &mut self.bad_frames);
            }
        };
        Ok(Some(gray))
    }
}

/// List accessible capture nodes, excluding metadata interfaces of the same camera.
pub(crate) fn cameras() -> Vec<(usize, String)> {
    #[cfg(test)]
    if FAKE_CAMERA.with(|f| f.borrow().is_some()) {
        return vec![(0, "Test camera".to_owned())];
    }
    let mut devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(index) = name
                .to_str()
                .and_then(|n| n.strip_prefix("video"))
                .and_then(|n| n.parse().ok())
            else {
                continue;
            };
            if open_camera(index).is_ok_and(|file| {
                // SAFETY: the adapter only queries the live fd.
                unsafe { sitting_camera_supported(file.as_raw_fd()) != 0 }
            }) {
                let label = std::fs::read_to_string(entry.path().join("name")).unwrap_or_default();
                devices.push((
                    index,
                    label.trim().chars().filter(|c| !c.is_control()).collect(),
                ));
            }
        }
    }
    devices.sort_by_key(|d| d.0);
    devices
}

pub(crate) fn camera(index: usize) -> Result<Prepared> {
    #[cfg(test)]
    if let Some(frame) = FAKE_CAMERA.with(|f| f.borrow().clone()) {
        return Prepared::try_new(Source::Fake(frame), 16);
    }
    let file = open_camera(index)
        .map_err(|_| "Could not open the camera. Check its USB connection and permissions.")?;
    let mut fmt = CameraFormat::default();
    // SAFETY: the fd is live and out points at the matching C struct.
    if unsafe { sitting_camera_format(file.as_raw_fd(), &mut fmt) } != 0 {
        return Err("This camera needs an available MJPEG or YUYV capture mode.");
    }
    dimensions(fmt.width, fmt.height)?;
    let size = fmt.size as usize;
    if size == 0 || size > MAX_BYTES {
        return Err(LARGE);
    }
    Prepared::try_new(Source::Camera(file, fmt), size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};

    #[test]
    fn only_exact_ms1_counts_for_creator_verification() {
        let line = include_str!("../../../testdata/version-rule.tsv")
            .lines()
            .find(|line| line.starts_with("ms1-ok-entropy\t"))
            .unwrap();
        let plate = line.split('\t').nth(3).unwrap();
        let meta = r#"{"scope":"creator"}"#;
        let digest = crate::session::sha256_hex(meta.as_bytes());
        let part = format!("refugium-sheet-v1 {digest} 1/1\n{meta}");
        let read = |s: &str| {
            classify(vec![
                Zeroizing::new(part.as_bytes().to_vec()),
                Zeroizing::new(s.as_bytes().to_vec()),
            ])
            .unwrap()
        };
        let exact = read(plate);
        assert_eq!(exact.canonical_ms1, 1);
        assert_eq!(exact.creator_manifest().unwrap().as_str(), meta);
        // Whitespace is accepted by the text reader but is not an exact photo record.
        let padded = format!("{plate} ");
        assert!(crate::brought::parse(&padded).is_ok());
        let sheet = read(&padded);
        assert_eq!(sheet.canonical_ms1, 0);
        assert_eq!(sheet.seeds.len(), 1);
        assert_eq!(
            sheet.creator_manifest().unwrap_err(),
            "Unexpected QR record on the creator sheet."
        );
    }

    #[test]
    fn rotated_png_sheet_keeps_raw_entropy_and_merges_equivalent_codes() {
        let short = [0, 3, 13, 10, 27, 255, 1, 7, 14, 0, 80, 91, 12, 19, 0, 1];
        let long = [0xff; 32];
        let ms1 = mr_codec::root::entropy_plate_string(&short).unwrap();
        let mut img = GrayImage::from_pixel(560, 560, image::Luma([255]));
        for (i, data) in [short.as_slice(), &long, ms1.as_bytes(), b"irrelevant"]
            .iter()
            .enumerate()
        {
            let max = Version::new(10);
            let mut temp = vec![0; max.buffer_len()];
            let mut out = temp.clone();
            temp[..data.len()].copy_from_slice(data);
            let qr = QrCode::encode_binary(
                &mut temp,
                data.len(),
                &mut out,
                QrCodeEcc::Low,
                Version::MIN,
                max,
                None,
                true,
            )
            .unwrap();
            for y in 0..qr.size() * 5 {
                for x in 0..qr.size() * 5 {
                    if qr.get_module(x / 5, y / 5) {
                        img.put_pixel(
                            (i as u32 % 2) * 280 + 24 + x as u32,
                            (i as u32 / 2) * 280 + 24 + y as u32,
                            image::Luma([0]),
                        );
                    }
                }
            }
        }
        let mut png = Cursor::new(Vec::new());
        image::imageops::rotate90(&img)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let sheet = decode(grayscale(png.get_ref()).unwrap()).unwrap();
        assert_eq!(sheet.symbols, 4);
        assert_eq!(sheet.seeds.len(), 2);
        assert!(sheet.seeds.iter().any(|s| s.as_slice() == short));
        assert!(sheet.seeds.iter().any(|s| s.as_slice() == long));
    }

    /// The read's thread has ended, and its pixels are wiped (right after its last code).
    fn read_ended() {
        for _ in 0..1000 {
            if !READING.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("still reading");
    }

    /// Black and white noise of one pixel: one scan of it takes many times a sheet's.
    fn noise(side: u32) -> GrayImage {
        let mut x = 1u64;
        GrayImage::from_fn(side, side, |_, _| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            image::Luma([if x >> 63 == 0 { 0 } else { 255 }])
        })
    }

    /// A photo with one QR code of `text`.
    fn one_code(text: &str) -> GrayImage {
        let mut out = vec![0; Version::MAX.buffer_len()];
        let mut tmp = vec![0; Version::MAX.buffer_len()];
        let qr = QrCode::encode_text(
            text,
            &mut tmp,
            &mut out,
            QrCodeEcc::Medium,
            Version::MIN,
            Version::MAX,
            None,
            true,
        )
        .unwrap();
        let side = u32::try_from(qr.size()).unwrap() + 8;
        GrayImage::from_fn(side * 6, side * 6, |x, y| {
            let at = |v: u32| i32::try_from(v / 6).unwrap() - 4;
            image::Luma([if qr.get_module(at(x), at(y)) { 0 } else { 255 }])
        })
    }

    /// E-SIT-94: a photo that keeps the library busy is given up at the limit.
    #[test]
    fn ms_photo_read_ends_at_its_limit() {
        let _one = one_read();
        let (tx, rx) = mpsc::channel();
        let read = std::thread::spawn(move || {
            let _ = tx.send(decode_within(noise(1000), Duration::from_millis(50)).err());
        });
        let e = rx.recv_timeout(Duration::from_secs(2)).expect("it waited");
        assert_eq!(e, Some(TOO_LONG));
        read.join().unwrap();
    }

    /// E-SIT-94: the scans stop when they are told to, and what they found is kept.
    #[test]
    fn ms_photo_read_keeps_what_was_found() {
        let text = mr_codec::root::entropy_plate_string(&[7; 32]).unwrap();
        let image = one_code(&text);
        let (w, h) = image.dimensions();
        let quit = AtomicBool::new(false);
        let mut found = Vec::new();
        scan_all(&image.into_raw(), w, h, &quit, &mut |code| {
            quit.store(true, Ordering::Release);
            found.push(code);
        });
        assert_eq!(found.len(), 1, "one scan's");
        assert_eq!(found[0].as_slice(), text.as_bytes());
    }

    /// E-SIT-94: while a photo is still being read, no second one is.
    #[test]
    fn ms_second_photo_waits_for_the_first() {
        let _one = one_read();
        let text = mr_codec::root::entropy_plate_string(&[7; 32]).unwrap();
        READING.store(true, Ordering::Release);
        let e = decode_within(one_code(&text), Duration::from_millis(50)).err();
        assert_eq!(e, Some(STILL_READING));
        READING.store(false, Ordering::Release);
        assert_eq!(decode(one_code(&text)).unwrap().symbols, 1);
        read_ended();
    }

    /// E-SIT-94: with no thread the photo is read as before.
    #[test]
    fn ms_photo_read_without_a_thread() {
        let _one = one_read();
        let text = mr_codec::root::entropy_plate_string(&[7; 32]).unwrap();
        NO_THREAD.store(true, Ordering::SeqCst);
        let sheet = decode(one_code(&text));
        NO_THREAD.store(false, Ordering::SeqCst);
        assert_eq!(sheet.unwrap().seeds[0].as_slice(), [7; 32]);
        read_ended();
    }

    /// E-SIT-94: a panic inside the reading library ends that read only; the panic hook of the
    /// full screen does nothing for it, so the screen and the hidden input stay.
    #[test]
    fn ms_photo_read_survives_a_panic() {
        static LEFT: AtomicBool = AtomicBool::new(false);
        let _one = one_read();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(crate::tui::leave_on_panic(Box::new(|_| {
            LEFT.store(true, Ordering::SeqCst);
        }))));
        PANICS.store(true, Ordering::SeqCst);
        let e = decode(noise(100)).err();
        PANICS.store(false, Ordering::SeqCst);
        let left = LEFT.load(Ordering::SeqCst);
        // Any other panic leaves the full screen, as before.
        let _ = std::thread::spawn(|| panic!("another thread's")).join();
        std::panic::set_hook(before);
        assert!(
            e.is_some_and(|e| e.starts_with("No QR codes could be read.")),
            "{e:?}"
        );
        assert!(!left, "the full screen was left");
        assert!(LEFT.load(Ordering::SeqCst));
        read_ended();
    }

    /// E-SIT-94: an end of the program waits for a photo that is still being read, and knows
    /// whether its pixels were wiped.
    #[test]
    fn ms_photo_still_read_is_not_called_wiped() {
        let _one = one_read();
        hold_a_read();
        assert!(!crate::wipe::settle(), "the pixels were called wiped");
        let_go();
        assert!(crate::wipe::settle());
    }

    #[test]
    fn creator_manifest_refuses_missing_conflicting_or_malformed_parts() {
        let first = "{\"scope\":";
        let last = "\"creator\"}";
        let digest = crate::session::sha256_hex(format!("{first}{last}").as_bytes());
        let part = |index: &str, text: &str| format!("refugium-sheet-v1 {digest} {index}\n{text}");
        let manifest = |parts: &[String]| {
            let sheet = Sheet {
                seeds: Vec::new(),
                symbols: parts.len(),
                public: Vec::new(),
                unrecognized: 0,
                canonical_ms1: 0,
                creator_parts: parts
                    .iter()
                    .map(|s| Zeroizing::new(s.as_bytes().to_vec()))
                    .collect(),
            };
            sheet.creator_manifest()
        };
        let a = part("1/2", first);
        let b = part("2/2", last);
        assert_eq!(
            manifest(&[b.clone(), a.clone()]).unwrap().as_str(),
            format!("{first}{last}")
        );
        assert!(manifest(std::slice::from_ref(&a)).is_err());
        for invalid in [
            a.clone(),
            part("0/2", last),
            part("00/2", last),
            part("8/2", last),
            part("2/3", last),
            part("2/2", "changed"),
            part("2/2", ""),
            b.replace(&digest, &"0".repeat(64)),
            part("999999999999999999999999/2", last),
        ] {
            assert!(manifest(&[a.clone(), invalid]).is_err());
        }
    }

    #[test]
    fn scanner_batch_accepts_unordered_quick_scans_and_rejects_missing_or_foreign_records() {
        let a = mr_codec::root::entropy_plate_string(&[0x12; 16]).unwrap();
        let b = mr_codec::root::entropy_plate_string(&[0x23; 32]).unwrap();
        let c = mr_codec::root::entropy_plate_string(&[0x34; 32]).unwrap();
        let ids = [&a, &b]
            .map(|s| serde_json::json!({"ms1_sha256":crate::session::sha256_hex(s.as_bytes())}));
        for scope in ["seed-stage", "creator", "holder"] {
            let raw = serde_json::json!({"scope":scope,"seeds":ids}).to_string();
            let digest = crate::session::sha256_hex(raw.as_bytes());
            let (first, second) = raw.split_at(raw.len() / 2);
            let h1 = format!("refugium-sheet-v1 {digest} 1/2");
            let h2 = format!("refugium-sheet-v1 {digest} 2/2");
            let text = format!(
                "\r{b}\r\n{h2}\r{second}\r\n\r\n{a}\n{a}\n{h1}\n{first}\r\n{h2}\r\n{second}\r"
            );
            let whole = scanner_batch(&text).unwrap();
            assert_eq!(whole.symbols, 4);
            assert_eq!(whole.seeds.len(), 2);
            assert_eq!(whole.creator_manifest().unwrap().as_str(), raw);
            for bad in [
                text.replace(&a, ""),
                text.replace(&b, &c),
                format!("{text}\r{c}"),
                text.replace(&h1, &h2),
                format!("{text}{h1}"),
                text.replace(second, &format!("{second}changed")),
                text.replace(&digest, &"f".repeat(64)),
            ] {
                assert!(scanner_batch(&bad).is_err());
            }
        }
        let just_seeds = scanner_batch(&format!("{a}\r{b}\r\n{a}\n\n{b}")).unwrap();
        assert!(!just_seeds.has_creator_parts());
        assert_eq!(just_seeds.symbols, 2);
        for bad in [
            "",
            "raw32",
            "0123456789abcdef",
            &a[..a.len() - 1],
            &b.to_uppercase(),
            &format!("{a}\rforeign QR"),
            &"x".repeat(MAX_SCANNER_BATCH + 1),
        ] {
            assert!(scanner_batch(bad).is_err());
        }
    }

    #[test]
    fn a_plate_of_every_seed_length_reads_and_is_kept_in_a_photo() {
        for n in [16usize, 20, 24, 28, 32] {
            let ms = mr_codec::root::entropy_plate_string(&vec![0x5a; n]).unwrap();
            let read = scanner_batch(&ms).unwrap_or_else(|e| panic!("{n} bytes: {e}"));
            assert_eq!(read.seeds[0].as_slice(), vec![0x5a; n]);
            let words = mr_codec::seeds::Seed::from_entropy(
                mr_codec::seeds::SeedLanguage::English,
                &vec![0x5a; n],
                "",
            )
            .unwrap()
            .words_text();
            assert_eq!(
                scanner_batch(&words).unwrap().seeds[0].as_slice(),
                vec![0x5a; n]
            );
            // A photo keeps an intact plate as a seed and a cut one for the editor.
            let photo = classify(vec![Zeroizing::new(ms.clone().into_bytes())]).unwrap();
            assert_eq!((photo.seeds.len(), photo.unrecognized), (1, 0));
            let cut = classify(vec![Zeroizing::new(ms.as_bytes()[..ms.len() - 4].to_vec())]);
            assert_eq!(cut.unwrap().public.len(), 1);
        }
    }

    /// The `?` advice is given only with a manifest, against whose hashes a
    /// marked symbol is filled in; without one, following it gave the same
    /// refusal again.
    #[test]
    fn a_damaged_plate_gets_the_question_mark_advice_only_with_a_manifest() {
        for n in [16usize, 20, 24, 28, 32] {
            let ms = mr_codec::root::entropy_plate_string(&vec![0x5a; n]).unwrap();
            let marked = format!("{}??{}", &ms[..20], &ms[22..]);
            let e = scanner_batch(&marked).err().unwrap();
            assert!(!e.contains('?'), "{e}");
            assert!(e.contains("`ms repair --ms1 -`"), "{e}");
        }
        let e = scanner_batch("no such code").err().unwrap();
        assert!(!e.contains('?') && !e.contains("ms repair"), "{e}");
        // With a manifest: the advice, and followed, the seed is read.
        let ms = mr_codec::root::entropy_plate_string(&[0x5a; 32]).unwrap();
        let meta = serde_json::json!({"scope":"creator","seeds":[{"slot":"key F","ms1_sha256":crate::session::sha256_hex(ms.as_bytes())}]}).to_string();
        let header = format!(
            "refugium-sheet-v1 {} 1/1\n{meta}\n",
            crate::session::sha256_hex(meta.as_bytes())
        );
        let e = scanner_batch(&format!("{header}ms1 unread")).err().unwrap();
        assert!(e.contains("mark up to four missing symbols with ?"), "{e}");
        let marked = format!("{header}{}????{}", &ms[..20], &ms[24..]);
        let e = scanner_batch(&marked).err().unwrap();
        assert!(e.contains("CORRECTION NEEDED: key F"), "{e}");
    }

    #[test]
    fn an_intact_plate_in_another_word_list_is_not_called_damaged() {
        let ms = ms_codec::encode(
            ms_codec::Tag::ENTR,
            &ms_codec::Payload::Mnem {
                language: 1,
                entropy: vec![0x5a; 32],
            },
        )
        .unwrap();
        mr_codec::seeds::read_ms1(1, &ms).expect("a plate that `mr` reads");
        let e = scanner_batch(&ms).err().unwrap();
        assert!(e.contains("is intact") && e.contains("`mr export`"), "{e}");
    }

    /// A plate typed as it is engraved, in groups or in capitals, is not said
    /// to hold a seed in another word list: the line says how to type it, and
    /// typed so it is read.
    #[test]
    fn an_english_plate_typed_in_groups_or_capitals_is_told_how_to_type_it() {
        for n in [16usize, 20, 24, 28, 32] {
            let ms = mr_codec::root::entropy_plate_string(&vec![0x5a; n]).unwrap();
            let group = |size: usize, sep: &str| {
                let c: Vec<char> = ms.chars().collect();
                c.chunks(size)
                    .map(|g| g.iter().collect::<String>())
                    .collect::<Vec<_>>()
                    .join(sep)
            };
            let mut typed = vec![ms.to_ascii_uppercase()];
            for size in 3..=10 {
                typed.extend([group(size, " "), group(size, "-")]);
            }
            for line in typed {
                mr_codec::seeds::read_ms1(1, &line).expect("a plate that `mr` reads");
                match scanner_batch(&line) {
                    Ok(read) => assert_eq!(read.seeds.len(), 1, "{line}"),
                    Err(e) => assert!(
                        e.contains("is intact")
                            && e.contains("small letters, with no spaces or hyphens")
                            && !e.contains("word list"),
                        "{line}: {e}"
                    ),
                }
            }
            assert_eq!(scanner_batch(&ms).unwrap().seeds.len(), 1);
        }
    }

    #[test]
    fn photo_with_short_seed_preserves_partial_input_and_repairs_against_metadata() {
        let ms = mr_codec::root::entropy_plate_string(&[48; 32]).unwrap();
        let meta = serde_json::json!({"scope":"creator","seeds":[{"slot":"key B","ms1_sha256":crate::session::sha256_hex(ms.as_bytes())}]}).to_string();
        let mut cut = ms.clone();
        cut.drain(13..17);
        let payload = |s: &str| Zeroizing::new(s.as_bytes().to_vec());
        let partial = classify(vec![payload(&cut)]).unwrap().resolve_photo();
        assert!(partial.needs_more());
        assert!(partial.scanner_text().unwrap().contains(&cut));
        let header = format!(
            "refugium-sheet-v1 {} 1/1\n{}",
            crate::session::sha256_hex(meta.as_bytes()),
            meta
        );
        let complete = classify(vec![payload(&header), payload(&cut), payload(&cut)])
            .unwrap()
            .resolve_photo();
        assert!(complete.needs_more());
        let mut input = complete.scanner_text().unwrap();
        assert!(
            scanner_batch(&input)
                .err()
                .unwrap()
                .contains("CORRECTION NEEDED")
        );
        input.push_str(&ms);
        let verified = scanner_batch(&input).unwrap();
        assert_eq!(verified.seeds[0].as_slice(), &[48; 32]);
        assert_eq!(*verified.creator_manifest().unwrap(), meta);
    }

    #[test]
    fn declined_memory_consent_precedes_photo_and_camera_input() {
        use std::io::Seek;
        let file = File::open("/proc/self/exe").unwrap();
        let mut observer = file.try_clone().unwrap();
        let denied = Prepared::new(Source::Photo(file), 16).read_after(|| Err("declined"));
        assert!(matches!(denied, Err("declined")));
        assert_eq!(observer.stream_position().unwrap(), 0);

        let camera = || Source::Camera(File::open("/dev/null").unwrap(), CameraFormat::default());
        let denied = Prepared::new(camera(), 16).read_after(|| Err("declined"));
        assert!(matches!(denied, Err("declined")));
        let allowed = Prepared::new(camera(), 16).read_after(|| Ok::<(), ()>(()));
        assert!(matches!(allowed, Ok(Err(message)) if message.contains("Camera capture failed")));
    }

    /// Build one of the C fixtures under `tests/fixtures` and run it.
    fn run_camera_fixture(name: &str) {
        use std::process::Command;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        let executable = std::env::current_exe()
            .unwrap()
            .with_file_name(format!("{name}-test-{}", std::process::id()));
        let built = Command::new("cc")
            .arg(fixture)
            .arg("-o")
            .arg(&executable)
            .status()
            .unwrap();
        assert!(built.success());
        let result = Command::new(&executable).status();
        std::fs::remove_file(executable).unwrap();
        assert!(result.unwrap().success());
    }

    #[test]
    fn camera_stream_handles_warmup_and_driver_failures() {
        run_camera_fixture("camera-stream.c");
    }

    /// Triage mrc-4: a failed munmap must not free the stream's tracking struct, so that
    /// the retry the holder is told to make ("Reconnect it and retry.") reaches the map.
    /// The C fixture is the whole row: a Rust-level row would need `munmap` to fail inside
    /// the C adapter, which no small test-only hook reaches.
    #[test]
    fn camera_stop_keeps_the_stream_when_unmap_fails() {
        run_camera_fixture("camera-teardown.c");
    }

    #[test]
    fn short_camera_stride_is_rejected_even_with_a_full_buffer() {
        let fmt = CameraFormat {
            width: 2,
            height: 2,
            stride: 3,
            ..Default::default()
        };
        assert!(fmt.image(&[0; 8]).is_err());
    }

    #[test]
    fn malformed_and_driver_flagged_frames_share_a_retry_limit_until_a_good_frame() {
        let mut jpeg = Cursor::new(Vec::new());
        GrayImage::new(2, 2)
            .write_to(&mut jpeg, ImageFormat::Jpeg)
            .unwrap();
        let yuyv = [12, 0, 34, 0, 56, 0, 78, 0];
        for (is_jpeg, good) in [(1, jpeg.get_ref().as_slice()), (0, yuyv.as_slice())] {
            let fmt = CameraFormat {
                width: 2,
                height: 2,
                stride: 4,
                jpeg: is_jpeg,
                ..Default::default()
            };
            let mut streak = 0;
            // An idle poll does not interrupt a sequence of unusable frames.
            for count in [1, -2, 0, 1] {
                assert!(
                    fmt.capture_result(count, &[0xff], &mut streak)
                        .unwrap()
                        .is_none()
                );
            }
            assert_eq!(streak, 3, "an idle poll keeps the streak");
            let recovered = fmt
                .capture_result(good.len() as i32, good, &mut streak)
                .unwrap()
                .unwrap();
            assert_eq!(recovered.dimensions(), (2, 2));
            assert_eq!(streak, 0);
            for count in [-2, 1, -2] {
                assert!(
                    fmt.capture_result(count, &[0xff], &mut streak)
                        .unwrap()
                        .is_none()
                );
            }
            assert!(fmt.capture_result(1, &[0xff], &mut streak).is_err());
            assert_eq!(
                fmt.capture_result(-1, &[], &mut 0).unwrap_err(),
                CAPTURE_FAILED
            );
        }
    }

    /// Photo input table: every refusal text, by file shape.
    #[test]
    fn photo_input_refusals_by_file_shape() {
        use std::io::Write;
        fn outcome(path: &Path) -> String {
            match photo(path) {
                Err(m) => m.to_owned(),
                Ok(p) => match p.read_after(|| Ok::<(), ()>(())) {
                    Ok(Ok(s)) => format!("ok {}", s.symbols),
                    Ok(Err(m)) => m.to_owned(),
                    Err(()) => unreachable!(),
                },
            }
        }
        let d = std::env::temp_dir().join(format!("mr-photo-table-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |n: &str, b: &[u8]| {
            let p = d.join(n);
            std::fs::File::create(&p).unwrap().write_all(b).unwrap();
            p
        };
        let mut png = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 48, image::Rgb([9, 9, 9]))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let with_dims = |w: u32, h: u32| {
            let mut b = png.clone();
            b[16..20].copy_from_slice(&w.to_be_bytes());
            b[20..24].copy_from_slice(&h.to_be_bytes());
            let mut crc = 0xffff_ffffu32;
            for &x in &b[12..29] {
                crc ^= u32::from(x);
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            b[29..33].copy_from_slice(&(!crc).to_be_bytes());
            b
        };
        // A file that grew after its size was taken.
        let grown = File::open(put("grown", &png)).unwrap();
        let grown =
            Prepared::new(Source::Photo(grown), png.len() - 1).read_after(|| Ok::<(), ()>(()));
        assert!(matches!(
            grown,
            Ok(Err("Photo size changed. Select it again."))
        ));
        let big = d.join("big");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(MAX_BYTES as u64 + 1)
            .unwrap();
        let fifo = d.join("fifo");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: a live NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let regular = "Choose a regular JPEG or PNG file.";
        for (what, got, want) in [
            (
                "missing",
                outcome(&d.join("none")),
                "Could not open the photo. Check its path and read permission.",
            ),
            ("directory", outcome(&d), regular),
            ("fifo", outcome(&fifo), regular),
            ("zero-byte", outcome(&put("zero", b"")), BAD_IMAGE),
            ("text", outcome(&put("text", b"not an image")), BAD_IMAGE),
            (
                "gif",
                outcome(&put("gif", b"GIF89a\x01\0\x01\0\0\0\0;")),
                BAD_IMAGE,
            ),
            (
                "png truncated",
                outcome(&put("trunc", &png[..png.len() / 2])),
                BAD_IMAGE,
            ),
            ("over 32 MiB", outcome(&big), LARGE),
            (
                "png 100000x100000",
                outcome(&put("huge", &with_dims(100_000, 100_000))),
                LARGE,
            ),
            (
                "png 6000x5000 (30 MP)",
                outcome(&put("30mp", &with_dims(6000, 5000))),
                LARGE,
            ),
        ] {
            assert_eq!(got, want, "{what}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_non_images_oversized_and_blank_sheets() {
        assert!(grayscale(b"invalid photo").is_err());
        assert!(dimensions(6000, 5000).is_err());
        assert!(decode(GrayImage::new(240, 320)).is_err());
        assert!(photo(Path::new("/dev/zero")).is_err());
    }

    /// Locked memory (`VmLck`, KiB) of this process.
    fn vmlck_kib() -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status.lines().find(|l| l.starts_with("VmLck:")).unwrap();
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    }

    /// The decode is a heavy allocation: the valve must fire before the
    /// consent gate, never after it (review mr#274 s1 I1). A 12 MP phone-size
    /// colour sheet photo is decoded under the common 8 MiB lock limit with
    /// one malloc arena (what `main` sets), and the gate must already see the
    /// valve fired. The body runs in a child process: `MALLOC_ARENA_MAX` is
    /// read at process start, and a test thread's own arena would otherwise
    /// hide the limit.
    #[test]
    fn rv274_photo_decode_does_not_unlock_memory_after_consent() {
        const PATH: &str = "MR274_PHOTO_PATH";
        if let Some(path) = std::env::var_os(PATH) {
            let limit = (vmlck_kib() + 8192) * 1024;
            let mut r = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: r is a live rlimit.
            assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut r) }, 0);
            r.rlim_cur = limit.min(r.rlim_max);
            // SAFETY: r is a live rlimit.
            assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &r) }, 0);
            // SAFETY: plain flags; locks future mappings only as they are touched.
            let all = libc::MCL_FUTURE | libc::MCL_ONFAULT;
            assert_eq!(unsafe { libc::mlockall(all) }, 0);
            crate::valve::set_best_effort();
            let prepared = photo(Path::new(&path)).unwrap();
            let mut at_gate = None;
            let read = prepared.read_after(|| {
                at_gate = Some(crate::valve::fired());
                Ok::<(), ()>(())
            });
            assert!(read.is_ok());
            let after = crate::valve::fired();
            assert!(
                !after || at_gate == Some(true),
                "valve fired after the consent gate (gate saw {at_gate:?}, after {after})"
            );
            return;
        }
        let path = std::env::temp_dir().join(format!("mr274-sheet12mp-{}.jpg", std::process::id()));
        let rgb = image::RgbImage::from_pixel(4000, 3000, image::Rgb([250, 250, 250]));
        rgb.save_with_format(&path, ImageFormat::Jpeg).unwrap();
        drop(rgb);
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "sheet::tests::rv274_photo_decode_does_not_unlock_memory_after_consent",
                "--nocapture",
            ])
            .env("MALLOC_ARENA_MAX", "1")
            .env(PATH, &path)
            .output()
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Child-process body shared by the F1 rows: one explicitly locked buffer
    /// stands for an existing secret; RLIMIT_MEMLOCK leaves 8 MiB over what is
    /// locked; `mlockall(MCL_FUTURE | MCL_ONFAULT)` as `main` sets it. Returns
    /// the buffer (kept live by the caller) and the VmLck (KiB) before the
    /// sheet's preparation.
    fn f1_child_setup() -> (Vec<u8>, u64) {
        let secret = vec![0xA5u8; 4096 * 4];
        // SAFETY: a live buffer.
        assert_eq!(
            unsafe { libc::mlock(secret.as_ptr().cast(), secret.len()) },
            0
        );
        let limit = (vmlck_kib() + 8192) * 1024;
        let mut r = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: r is a live rlimit.
        assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut r) }, 0);
        r.rlim_cur = limit.min(r.rlim_max);
        // SAFETY: r is a live rlimit.
        assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &r) }, 0);
        // SAFETY: plain flags.
        let all = libc::MCL_FUTURE | libc::MCL_ONFAULT;
        assert_eq!(unsafe { libc::mlockall(all) }, 0);
        let before = vmlck_kib();
        assert!(before >= 16, "setup: VmLck {before}");
        (secret, before)
    }

    /// Run the named test again as a child with one malloc arena.
    fn f1_run_child(name: &str, env: &str) {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env("MALLOC_ARENA_MAX", "1")
            .env(env, "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// F1 (triage1205-f1, Codex 2026-12-05 finding 2): a holder who declines
    /// the consent must keep the lock on the secrets already in memory. The
    /// reserve that `Prepared::new` makes before consent must not run the
    /// valve's `munlockall`.
    #[test]
    fn triage_f1_decline_keeps_lock_on_existing_secrets() {
        const CHILD: &str = "TRIAGE_F1_DECLINE";
        if std::env::var_os(CHILD).is_some() {
            let (mut secret, before) = f1_child_setup();
            // The read buffer is as large as the file, over the lock limit left.
            let file = File::open("/proc/self/exe").unwrap();
            let len = file.metadata().unwrap().len() as usize;
            assert!(len > 8 << 20, "setup: executable of {len} bytes");
            let denied = Prepared::new(Source::Photo(file), len).read_after(|| Err("declined"));
            assert!(matches!(denied, Err("declined")));
            let camera = Source::Camera(File::open("/dev/null").unwrap(), CameraFormat::default());
            let denied = Prepared::new(camera, len).read_after(|| Err("declined"));
            assert!(matches!(denied, Err("declined")));
            let after = vmlck_kib();
            secret[0] = 1;
            assert!(
                after == before,
                "declined holder lost the lock: VmLck {before} -> {after} KiB"
            );
            assert!(
                !crate::valve::fired(),
                "a declined holder leaves the valve fired"
            );
            return;
        }
        f1_run_child(
            "sheet::tests::triage_f1_decline_keeps_lock_on_existing_secrets",
            CHILD,
        );
    }

    /// F1, the consented path: the budget is refused, the gate (the holder's
    /// consent) still sees the locks in place and the valve fired; only after
    /// the consent is the memory unlocked (spec section 3.3 step 4: the
    /// holder agrees to go on unlocked), ST-HARD-01 is reported once, and the
    /// acquisition goes on to read the file (here a failing read of a
    /// small text file that is no image: the existing BAD_IMAGE-class text, not
    /// a new one).
    #[test]
    fn triage_f1_consent_then_budget_refused_unlocks_after_consent() {
        const CHILD: &str = "TRIAGE_F1_CONSENT";
        if std::env::var_os(CHILD).is_some() {
            let (mut secret, before) = f1_child_setup();
            // A small file: only the probe's refusal can leave memory unlocked
            // after the gate, never the read buffer's own failed allocation.
            let file = File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
            let len = file.metadata().unwrap().len() as usize;
            assert!(len < 1 << 20, "setup: small file of {len} bytes");
            let mut seen = None;
            let read = Prepared::new(Source::Photo(file), len).read_after(|| {
                seen = Some((vmlck_kib(), crate::valve::fired()));
                Ok::<(), ()>(())
            });
            secret[0] = 1;
            assert_eq!(
                seen,
                Some((before, true)),
                "at the gate: locks in place and the valve fired"
            );
            assert!(matches!(read, Ok(Err(_))), "Cargo.toml is no sheet image");
            assert_eq!(vmlck_kib(), 0, "the consented unlock was not carried out");
            let report = crate::valve::take_report().expect("ST-HARD-01 once");
            assert!(
                report.contains("warning: mr-sitting's memory is no longer locked in RAM ("),
                "{report}"
            );
            assert!(crate::valve::take_report().is_none());
            return;
        }
        f1_run_child(
            "sheet::tests::triage_f1_consent_then_budget_refused_unlocks_after_consent",
            CHILD,
        );
    }
}
