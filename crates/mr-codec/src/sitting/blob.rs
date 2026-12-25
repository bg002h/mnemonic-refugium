//! MNEMBLOB v2, the sealed seed payload of a kit day (spec S3 K4.3, K4.4;
//! `me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf` section 14): the
//! sealed blob of every steel-set plate of a sitting, its titles record, the
//! split rule and the region image.

use std::ops::Range;

use aes_gcm::aead::{Aead, KeyInit, Payload as AeadPayload};
use aes_gcm::{Aes256Gcm, Nonce};
use zeroize::Zeroizing;

use super::sealed::{PLATES_ITERATIONS, plates_key};

const MAGIC: &[u8; 8] = b"MNEMBLOB";
/// The fixed header's length.
const HEADER: usize = 52;
/// The most bytes one section may hold (S1b section 6.2).
const SECTION_MAX: usize = 8191;
/// The tag AES-GCM appends.
const TAG: usize = 16;
/// The titles block's most bytes (S1b section 14.3).
const BLOCK_MAX: usize = 253;
/// The most seed records one payload holds (S1b section 14.3).
const RECORDS_MAX: usize = 23;

/// The length of a sealed region image (the NOR region the SeedHammer reads).
pub const REGION_LEN: usize = 65_536;

/// One plate of a payload: its title and its ms1 string.
pub struct SealPlate {
    /// The plate's title (one of S1b section 14.4's 33).
    pub title: String,
    /// The plate's ms1 string, bare.
    pub ms1: Zeroizing<String>,
}

/// Why S1b section 14.4's titles rule refuses a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitlesError {
    /// More than one titles record.
    Duplicate,
    /// The titles record is not the last record.
    NotLast,
    /// The record is not `text:` and lower-case hex of UTF-8.
    NotHex,
    /// The block does not end with a line feed.
    NoFinalLf,
    /// Line 1 is not `refugium-plates 2`.
    Magic,
    /// Line `n` (1-based) is not a title line.
    Line(usize),
    /// No title line.
    Empty,
    /// Secret record `i` (from 0) is not an ms1 entr record.
    NonMs1Secret(usize),
    /// The title count differs from the seed record count.
    Count {
        /// Title lines.
        titles: usize,
        /// Seed records.
        secrets: usize,
    },
    /// A lettered title differs from its seed's letter.
    Letter {
        /// The seed record's index (from 0).
        index: usize,
        /// The title.
        title: String,
        /// The seed's letter.
        letter: char,
    },
}

impl std::fmt::Display for TitlesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TitlesError::Duplicate => {
                f.write_str("the encrypted section holds more than one titles record")
            }
            TitlesError::NotLast => {
                f.write_str("the titles record must be the last record of the encrypted section")
            }
            TitlesError::NotHex => {
                f.write_str("the titles record is not text: followed by lower-case hex of UTF-8")
            }
            TitlesError::NoFinalLf => f.write_str("the titles block must end with a line feed"),
            TitlesError::Magic => {
                f.write_str("the titles block must start with the line refugium-plates 2")
            }
            TitlesError::Line(n) => write!(
                f,
                "titles block line {n} is not title SEED <A-P>: DEVICE, title HOT SEED <A-P>, title ROOT <1-9>: OFFLINE PC, title ROOT: OFFLINE PC, title SEED <A-P> or title KEEP; DO NOT LOAD"
            ),
            TitlesError::Empty => f.write_str("the titles block names no plate"),
            TitlesError::NonMs1Secret(i) => write!(
                f,
                "titles apply only to ms1 entr records; secret record {i} (records count from 0) is not one"
            ),
            TitlesError::Count { titles, secrets } => write!(
                f,
                "the titles block names {titles} plates but the encrypted section holds {secrets} seed records"
            ),
            TitlesError::Letter {
                index,
                title,
                letter,
            } => write!(
                f,
                "secret record {index} (records count from 0) is titled {title} but its seed letter is {letter}"
            ),
        }
    }
}

/// Why `seal` or `open` refused (RED stub: only the variants the rows name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobError {
    /// The plates do not fit one payload (S1b section 14.3).
    Budget {
        /// Seed records.
        records: usize,
        /// The titles block's length in bytes.
        block_len: usize,
    },
    /// The titles rule refused.
    Titles(TitlesError),
    /// A version other than 2.
    Version(u8),
    /// A password form byte other than 0 or 6 to 12.
    PwForm(u8),
    /// Shorter than the 52-byte header.
    Short,
    /// The magic is not `MNEMBLOB`.
    Magic,
    /// A section is over 32,734 bytes.
    SectionSize,
    /// The KDF byte is not PBKDF2-SHA256.
    Kdf,
    /// The AEAD byte is not AES-256-GCM.
    Aead,
    /// The iterations are outside 100,000 ..= 2,000,000.
    Iterations(u32),
    /// A 6 to 12 word password with fewer than 600,000 iterations.
    PwFormIterations(u32),
    /// `ct_len` is 0: nothing is sealed.
    NotSealed,
    /// Shorter than the header, public section and ciphertext say.
    Truncated,
    /// This reader opens a blob with no public section only.
    PublicSection,
    /// The password has `got` words, the payload's has `want`.
    PasswordWordCount {
        /// Words given.
        got: usize,
        /// Words the header asks for.
        want: usize,
    },
    /// Password word `n` (from 1) is not on the BIP-39 English list.
    PasswordWord(usize),
    /// A pw_form 0 password that is not a checksum-valid mnemonic.
    Passphrase,
    /// The tag does not verify.
    Authentication,
    /// A record that is not an ms1, md1 or mk1 string.
    Record {
        /// The record's index (from 0).
        index: usize,
        /// Why.
        reason: String,
    },
}

impl std::fmt::Display for BlobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlobError::Budget { records, block_len } => write!(
                f,
                "{records} seed records with a {block_len}-byte titles block do not fit one payload (at most 23 and 253)"
            ),
            BlobError::Titles(e) => e.fmt(f),
            BlobError::Version(v) => write!(f, "unsupported format version {v}"),
            BlobError::PwForm(b) => {
                write!(f, "password form byte must be 0 or 6 to 12, got {b}")
            }
            BlobError::Short => f.write_str("shorter than the 52-byte header"),
            BlobError::Magic => f.write_str("the magic is not MNEMBLOB"),
            BlobError::SectionSize => write!(f, "a section is over {SECTION_MAX} bytes"),
            BlobError::Kdf => f.write_str("the KDF byte is not PBKDF2-SHA256"),
            BlobError::Aead => f.write_str("the AEAD byte is not AES-256-GCM"),
            BlobError::Iterations(n) => {
                write!(f, "iteration count {n} out of range [100000, 2000000]")
            }
            BlobError::PwFormIterations(n) => write!(
                f,
                "iteration count {n} out of range [600000, 2000000] for a 6 to 12 word password"
            ),
            BlobError::NotSealed => f.write_str("nothing is encrypted in this payload"),
            BlobError::Truncated => {
                f.write_str("shorter than the header, public section and ciphertext say")
            }
            BlobError::PublicSection => {
                f.write_str("this reader opens a payload with no public section only")
            }
            BlobError::PasswordWordCount { got, want } => write!(
                f,
                "the password has {got} words; this payload's password has {want}"
            ),
            BlobError::PasswordWord(n) => {
                write!(f, "password word {n} is not on the BIP-39 English list")
            }
            BlobError::Passphrase => {
                f.write_str("passphrase is not a checksum-valid BIP-39 mnemonic")
            }
            BlobError::Authentication => {
                f.write_str("wrong password, or this payload has been altered")
            }
            BlobError::Record { index, reason } => write!(
                f,
                "record {index} (records count from 0) is not valid: {reason}"
            ),
        }
    }
}

impl std::error::Error for BlobError {}

/// What `open` returns (tests only).
#[derive(Debug)]
pub struct Opened {
    /// The header's password form byte.
    pub pw_form: u8,
    /// The encrypted section's records but the titles record, in order.
    pub secret: Zeroizing<Vec<String>>,
    /// The titles, when the payload holds the titles record.
    pub titles: Option<Vec<String>>,
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0
        || s.is_empty()
        || !s
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok())
        .collect()
}

/// `18 + sum (7 + len(T))`: the titles block's length in bytes.
pub fn titles_block_len(titles: &[&str]) -> usize {
    18 + titles.iter().map(|t| 7 + t.len()).sum::<usize>()
}

/// A lettered title's letter, `None` for any other string: `SEED <L>`, `SEED <L>: DEVICE`
/// (E-SIT-83) or `HOT SEED <L>`.
fn title_letter(t: &str) -> Option<char> {
    let l = if let Some(r) = t.strip_prefix("SEED ") {
        r.strip_suffix(": DEVICE").unwrap_or(r)
    } else {
        t.strip_prefix("HOT SEED ")?
    };
    let mut cs = l.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) if ('A'..='P').contains(&c) => Some(c),
        _ => None,
    }
}

/// Whether `t` is a root's short title (E-SIT-83): `ROOT <n>: OFFLINE PC` for n of 1 to 9, or
/// `ROOT: OFFLINE PC` for a root numbered 10 or more.
fn root_short_title(t: &str) -> bool {
    if t == "ROOT: OFFLINE PC" {
        return true;
    }
    t.strip_prefix("ROOT ")
        .and_then(|r| r.strip_suffix(": OFFLINE PC"))
        .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
}

/// Whether `t` is one of the titles of S1b section 14.4 (the 33 of a stick written before
/// E-SIT-83) or one of E-SIT-83's short forms.
fn title_ok(t: &str) -> bool {
    t == "KEEP; DO NOT LOAD" || root_short_title(t) || title_letter(t).is_some()
}

/// The seed letter of an ms1 entr string: `A` plus the top four bits of its
/// first entropy byte; `None` when it is not an unshared entr string.
fn ms1_letter(ms1: &str) -> Option<char> {
    match &ms_codec::decode(ms1) {
        Ok((_, ms_codec::Payload::Entr(e))) if !e.is_empty() => {
            Some(char::from(b'A' + (e[0] >> 4)))
        }
        _ => None,
    }
}

fn header(pw_form: u8, iterations: u32, salt: &[u8; 16], iv: &[u8; 12], ct_len: usize) -> Vec<u8> {
    let mut h = Vec::with_capacity(HEADER);
    h.extend_from_slice(MAGIC);
    h.extend_from_slice(&[2, 1, 1, pw_form]);
    h.extend_from_slice(&iterations.to_be_bytes());
    h.extend_from_slice(salt);
    h.extend_from_slice(iv);
    h.extend_from_slice(&0u32.to_be_bytes());
    h.extend_from_slice(&(ct_len as u32).to_be_bytes());
    h
}

/// The MNEMBLOB v2 blob of `plates` (K4.4): their ms1 strings in order, then
/// the titles record last, sealed under `key` with the header as the
/// associated data. Refuses before returning anything.
pub fn seal(
    plates: &[SealPlate],
    key: &[u8; 32],
    salt: &[u8; 16],
    iv: &[u8; 12],
    pw_form: u8,
) -> Result<Vec<u8>, BlobError> {
    let titles: Vec<&str> = plates.iter().map(|p| p.title.as_str()).collect();
    let block_len = titles_block_len(&titles);
    if plates.len() > RECORDS_MAX || block_len > BLOCK_MAX {
        return Err(BlobError::Budget {
            records: plates.len(),
            block_len,
        });
    }
    // S1b section 14.4 checks 6 to 10, in order.
    for (i, t) in titles.iter().enumerate() {
        if !title_ok(t) {
            return Err(BlobError::Titles(TitlesError::Line(i + 2)));
        }
    }
    if plates.is_empty() {
        return Err(BlobError::Titles(TitlesError::Empty));
    }
    let mut letters = Vec::with_capacity(plates.len());
    for (i, p) in plates.iter().enumerate() {
        match ms1_letter(&p.ms1) {
            Some(l) => letters.push(l),
            None => return Err(BlobError::Titles(TitlesError::NonMs1Secret(i))),
        }
    }
    for (i, (t, l)) in titles.iter().zip(&letters).enumerate() {
        if title_letter(t).is_some_and(|tl| tl != *l) {
            return Err(BlobError::Titles(TitlesError::Letter {
                index: i,
                title: (*t).to_string(),
                letter: *l,
            }));
        }
    }
    if !(6..=12).contains(&pw_form) {
        return Err(BlobError::PwForm(pw_form));
    }
    let mut block = String::with_capacity(block_len);
    block.push_str("refugium-plates 2\n");
    for t in &titles {
        block.push_str("title ");
        block.push_str(t);
        block.push('\n');
    }
    let size = plates.iter().map(|p| p.ms1.len() + 1).sum::<usize>() + 5 + 2 * block.len();
    let mut plain: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(size));
    for p in plates {
        plain.extend_from_slice(p.ms1.as_bytes());
        plain.push(b'\n');
    }
    plain.extend_from_slice(b"text:");
    plain.extend_from_slice(hex(block.as_bytes()).as_bytes());
    let head = header(pw_form, PLATES_ITERATIONS, salt, iv, plain.len());
    let cipher = Aes256Gcm::new(key.into());
    let sealed = cipher
        .encrypt(
            Nonce::from_slice(iv),
            AeadPayload {
                msg: &plain,
                aad: &head,
            },
        )
        .expect("AES-GCM encrypts a short message");
    let mut out = head;
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens a blob with the password words (tests only): S1b section 14.2's
/// header checks in its order, section 14.5's word checks before the KDF, the
/// tag, then section 14.4's titles rule.
pub fn open(bytes: &[u8], words: &str) -> Result<Opened, BlobError> {
    if bytes.len() < HEADER {
        return Err(BlobError::Short);
    }
    if &bytes[..8] != MAGIC {
        return Err(BlobError::Magic);
    }
    if bytes[8] != 2 {
        return Err(BlobError::Version(bytes[8]));
    }
    let be = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    let (pub_len, ct_len) = (be(44) as usize, be(48) as usize);
    if pub_len > SECTION_MAX || ct_len > SECTION_MAX {
        return Err(BlobError::SectionSize);
    }
    if ct_len == 0 {
        return Err(BlobError::NotSealed);
    }
    if bytes[9] != 1 {
        return Err(BlobError::Kdf);
    }
    if bytes[10] != 1 {
        return Err(BlobError::Aead);
    }
    let iterations = be(12);
    if !(100_000..=2_000_000).contains(&iterations) {
        return Err(BlobError::Iterations(iterations));
    }
    let pw_form = bytes[11];
    if pw_form != 0 && !(6..=12).contains(&pw_form) {
        return Err(BlobError::PwForm(pw_form));
    }
    if pw_form != 0 && iterations < 600_000 {
        return Err(BlobError::PwFormIterations(iterations));
    }
    if bytes.len() < HEADER + pub_len + ct_len + TAG {
        return Err(BlobError::Truncated);
    }
    if pub_len != 0 {
        return Err(BlobError::PublicSection);
    }
    let given: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let want = if pw_form == 0 {
        12
    } else {
        usize::from(pw_form)
    };
    if given.len() != want {
        return Err(BlobError::PasswordWordCount {
            got: given.len(),
            want,
        });
    }
    for (i, w) in given.iter().enumerate() {
        if bip39::Language::English.find_word(w).is_none() {
            return Err(BlobError::PasswordWord(i + 1));
        }
    }
    if pw_form == 0
        && bip39::Mnemonic::parse_in_normalized(bip39::Language::English, &given.join(" ")).is_err()
    {
        return Err(BlobError::Passphrase);
    }
    let salt: [u8; 16] = bytes[16..32].try_into().expect("16 bytes");
    let key = plates_key(words, &salt, iterations);
    let cipher = Aes256Gcm::new((&*key).into());
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&bytes[32..44]),
            AeadPayload {
                msg: &bytes[HEADER..HEADER + ct_len + TAG],
                aad: &bytes[..HEADER],
            },
        )
        .map_err(|_| BlobError::Authentication)?;
    let plain = Zeroizing::new(plain);
    let text = std::str::from_utf8(&plain).map_err(|_| BlobError::Record {
        index: 0,
        reason: "not UTF-8".into(),
    })?;
    let records: Vec<&str> = text.split('\n').collect();
    // Section 14.4 checks 1 and 2.
    let titles_at: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.starts_with("text:"))
        .map(|(i, _)| i)
        .collect();
    if titles_at.len() > 1 {
        return Err(BlobError::Titles(TitlesError::Duplicate));
    }
    if titles_at.first().is_some_and(|&at| at + 1 != records.len()) {
        return Err(BlobError::Titles(TitlesError::NotLast));
    }
    let mut secret = Vec::new();
    for (i, r) in records.iter().enumerate() {
        if titles_at.contains(&i) {
            continue;
        }
        if !(r.starts_with("ms1") || r.starts_with("md1") || r.starts_with("mk1")) {
            return Err(BlobError::Record {
                index: i,
                reason: "not an ms1, md1 or mk1 string".into(),
            });
        }
        if r.starts_with("ms1") {
            secret.push((*r).to_string());
        }
    }
    let titles = match titles_at.first() {
        None => None,
        Some(&at) => Some(read_titles(&records[at][5..], &secret)?),
    };
    Ok(Opened {
        pw_form,
        secret: Zeroizing::new(secret),
        titles,
    })
}

/// Section 14.4 checks 3 to 10 on the titles record's hex, against the seed
/// records.
fn read_titles(hexed: &str, secret: &[String]) -> Result<Vec<String>, BlobError> {
    let t = |e: TitlesError| BlobError::Titles(e);
    let block = unhex(hexed)
        .and_then(|b| String::from_utf8(b).ok())
        .ok_or(t(TitlesError::NotHex))?;
    if !block.ends_with('\n') {
        return Err(t(TitlesError::NoFinalLf));
    }
    let mut lines = block[..block.len() - 1].split('\n');
    if lines.next() != Some("refugium-plates 2") {
        return Err(t(TitlesError::Magic));
    }
    let mut ts = Vec::new();
    for (n, l) in lines.enumerate() {
        match l.strip_prefix("title ") {
            Some(x) if title_ok(x) => ts.push(x.to_string()),
            _ => return Err(t(TitlesError::Line(n + 2))),
        }
    }
    if ts.is_empty() {
        return Err(t(TitlesError::Empty));
    }
    let mut letters = Vec::new();
    for (i, s) in secret.iter().enumerate() {
        match ms1_letter(s) {
            Some(l) => letters.push(l),
            None => return Err(t(TitlesError::NonMs1Secret(i))),
        }
    }
    if ts.len() != secret.len() {
        return Err(t(TitlesError::Count {
            titles: ts.len(),
            secrets: secret.len(),
        }));
    }
    for (i, (title, l)) in ts.iter().zip(&letters).enumerate() {
        if title_letter(title).is_some_and(|tl| tl != *l) {
            return Err(t(TitlesError::Letter {
                index: i,
                title: title.clone(),
                letter: *l,
            }));
        }
    }
    Ok(ts)
}

/// The payloads of K4.2: ranges of `titles`, in order, greedily; a payload
/// takes the next plate while at most 23 records and 253 bytes of titles
/// block hold.
pub fn split(titles: &[&str]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < titles.len() {
        let mut end = start + 1;
        while end < titles.len()
            && end + 1 - start <= RECORDS_MAX
            && titles_block_len(&titles[start..=end]) <= BLOCK_MAX
        {
            end += 1;
        }
        out.push(start..end);
        start = end;
    }
    out
}

/// `blob` then `0xFF` to exactly [`REGION_LEN`] bytes; panics when `blob` is
/// longer (no blob of K4.2's limits is: 16,450 bytes at most).
pub fn region_image(blob: &[u8]) -> Vec<u8> {
    assert!(
        blob.len() <= REGION_LEN,
        "a blob of {} bytes does not fit a region",
        blob.len()
    );
    let mut img = vec![0xffu8; REGION_LEN];
    img[..blob.len()].copy_from_slice(blob);
    img
}
