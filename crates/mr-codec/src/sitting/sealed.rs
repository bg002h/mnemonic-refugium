//! The plates file sealed in mnemonic-engrave's systemwide container (W1T
//! §T19.6, §T19.8): OS-free (the words, salt and iv are arguments), the
//! words drawn from bits, the key, `seal` and `open`.

use zeroize::Zeroizing;

use sha2::{Digest, Sha256};

/// The PBKDF2 iteration count the writer fixes (W1T §T19.6).
pub const PLATES_ITERATIONS: u32 = 600_000;

/// Why `open` refused a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealedError {
    /// Shorter than the 52-byte header.
    Short,
    /// The magic is not `MNEMSYSW`.
    Magic,
    /// The version byte is not 1.
    Version,
    /// A section is over 32,734 bytes.
    SectionSize,
    /// Shorter than the header, public section and ciphertext say.
    Truncated,
    /// The public section is not one `text:` record of lower-case hex of UTF-8.
    Public,
    /// `pack_public` was given no record, or `open_public` found none.
    NoRecords,
    /// `pack_public`'s record `i` (from 0) is empty or holds a CR or LF.
    BadRecord(usize),
    /// `open_public` was given a container with an encrypted section.
    Sealed,
    /// `open_public` found a header field set that an unsealed container zeroes.
    UnsealedField,
}

const MAGIC: &[u8; 8] = b"MNEMSYSW";
/// The length of the fixed header, before the public section.
const HEADER: usize = 52;
/// The most bytes me allows one section.
const SECTION_MAX: usize = 32_734;

/// me's `normalise` of a password: split on whitespace, lower-case, join by
/// one space.
fn normalise(words: &str) -> Zeroizing<String> {
    // One buffer sized for the worst case (a lower-cased char is at most
    // three times its upper-case spelling's bytes), and each char lower-cased
    // straight into it, so no intermediate copy of the words is left in freed
    // memory and the buffer never reallocates.
    let mut out = Zeroizing::new(String::with_capacity(words.len() * 3 + 1));
    for w in words.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        // Char by char into `out`, which already has room: `str::to_lowercase`
        // builds a plain String that grows (and frees its old block unwiped)
        // for a character whose lower case is longer (`İ`).
        for c in w.chars() {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// The first `11 * n` bits of `bits`, 11 at a time, most significant bit
/// first, as BIP-39 English words joined by one space; no checksum. `n` is
/// 6 to 12 and `bits` holds at least `11 * n` bits: a call outside that
/// panics (the caller fixes `n`).
pub fn words_from_bits(bits: &[u8], n: usize) -> Zeroizing<String> {
    assert!((6..=12).contains(&n), "words_from_bits: n is 6 to 12");
    assert!(
        bits.len() * 8 >= 11 * n,
        "words_from_bits: fewer than 11n bits"
    );
    let list = bip39::Language::English.word_list();
    let mut out = Zeroizing::new(String::new());
    for k in 0..n {
        let mut idx = 0usize;
        for b in 11 * k..11 * (k + 1) {
            idx = (idx << 1) | usize::from((bits[b / 8] >> (7 - b % 8)) & 1);
        }
        if k > 0 {
            out.push(' ');
        }
        out.push_str(list[idx]);
    }
    out
}

/// The two 1-based positions a < b the check asks for (§T9.2 step 5): `h`
/// is the SHA-256 of the normalised words, `a' = 1 + h[0] mod n`, `b' = 1 +
/// h[1] mod (n - 1)`, plus 1 if `b' >= a'`; ascending.
pub fn check_positions(words: &str) -> (usize, usize) {
    let p = normalise(words);
    let n = p.split(' ').count();
    let h = Sha256::digest(p.as_bytes());
    let a = 1 + usize::from(h[0]) % n;
    let mut b = 1 + usize::from(h[1]) % (n - 1);
    if b >= a {
        b += 1;
    }
    (a.min(b), a.max(b))
}

/// PBKDF2-HMAC-SHA256 of the normalised words (split on whitespace,
/// lower-cased, joined by one space), `salt`, `iterations`, 32 bytes.
pub fn plates_key(words: &str, salt: &[u8; 16], iterations: u32) -> Zeroizing<[u8; 32]> {
    let p = normalise(words);
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::pbkdf2_hmac::<Sha256>(p.as_bytes(), salt, iterations, key.as_mut());
    key
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// mnemonic-engrave's `public_data_hash` (W1T §T19.8): the first 16 bytes
/// of SHA-256 of `MNEMSYSW/pub/v1`, a 0 byte, 1 if `sealed` else 0, the
/// number of records mod 256, and the records joined by one LF.
pub fn public_data_hash(records: &[&str], sealed: bool) -> [u8; 16] {
    let mut h = Sha256::new();
    h.update(b"MNEMSYSW/pub/v1");
    h.update([0u8, u8::from(sealed), records.len() as u8]);
    h.update(records.join("\n").as_bytes());
    let d = h.finalize();
    d[..16].try_into().expect("16 bytes")
}

/// A hash as 32 lower-case hex digits in eight groups of 4 joined by one space.
pub fn format_hash(h: &[u8; 16]) -> String {
    hex(h)
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("hex"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The unsealed systemwide container of S1 section 5 for `records`, byte for
/// byte as `me sysw pack --no-passphrase`: the 52-byte header (`MNEMSYSW`,
/// version 1, every other field zero but `pub_len`) and the records joined by
/// one LF. Refuses no record, a record with a line feed or carriage return,
/// an empty record, and a public section over 32,734 bytes.
pub fn pack_public(records: &[&str]) -> Result<Vec<u8>, SealedError> {
    if records.is_empty() {
        return Err(SealedError::NoRecords);
    }
    for (i, r) in records.iter().enumerate() {
        if r.is_empty() || r.contains(['\n', '\r']) {
            return Err(SealedError::BadRecord(i));
        }
    }
    let body = records.join("\n");
    if body.len() > SECTION_MAX {
        return Err(SealedError::SectionSize);
    }
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(MAGIC);
    out.push(1);
    out.resize(44, 0);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(body.as_bytes());
    Ok(out)
}

/// The records of an unsealed systemwide container, in order. Bytes past the
/// public section are ignored, so a padded region image reads too.
pub fn open_public(bytes: &[u8]) -> Result<Vec<String>, SealedError> {
    if bytes.len() < HEADER {
        return Err(SealedError::Short);
    }
    if &bytes[..8] != MAGIC {
        return Err(SealedError::Magic);
    }
    if bytes[8] != 1 {
        return Err(SealedError::Version);
    }
    let be = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    let (pub_len, ct_len) = (be(44) as usize, be(48) as usize);
    if pub_len > SECTION_MAX || ct_len > SECTION_MAX {
        return Err(SealedError::SectionSize);
    }
    if ct_len != 0 {
        return Err(SealedError::Sealed);
    }
    if bytes[9..44].iter().any(|b| *b != 0) {
        return Err(SealedError::UnsealedField);
    }
    if bytes.len() < HEADER + pub_len {
        return Err(SealedError::Truncated);
    }
    let body =
        std::str::from_utf8(&bytes[HEADER..HEADER + pub_len]).map_err(|_| SealedError::Public)?;
    if body.is_empty() {
        return Err(SealedError::NoRecords);
    }
    Ok(body.split('\n').map(str::to_owned).collect())
}

#[test]
fn normalise_uses_context_free_sigma() {
    assert_eq!(normalise(" ΑΣ  Σ ").as_str(), "ασ σ");
}
