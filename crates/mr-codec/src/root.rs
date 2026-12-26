//! Root mode's root (spec §5c *Root mode*): the sources a root is made
//! from, the raw-input checks, T4, T4m and the published-tail refusal, and
//! the root's two forms (24 English words, or one ms1 string).
//!
//! A root's entropy (spec §5c, the letter mask):
//!
//! ```text
//! root entropy (256 bits) := letter A (4 bits, 0000)
//!                          ‖ mask (15 bits, B … P, B first)
//!                          ‖ 237 random bits
//! ```
//!
//! `mr` never draws randomness: it only arranges the draws the owner
//! brings. Every value here is a secret but the mask and the fingerprints.

use bitcoin::bip32::Xpriv;
use bitcoin::hashes::{Hash, sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::bip85::PUBLISHED_TEST_TAILS;
use crate::header::letter_char;
use crate::seeds::{PlateKind, SeedLanguage, letter_of, mask_of, match_word};
use crate::{Error, Network};

/// Where a root's 237 random bits come from (spec §5c *Root mode*:
/// "coin flips, dice or Entropia pills").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Exactly 237 flips, H or T (or 1 or 0); H = 1, T = 0, in order.
    Coins,
    /// At least 92 rolls, 1 to 6; the random bits are the first 237 bits
    /// of SHA-256 of the rolls as ASCII digits, no separators.
    Dice,
    /// Exactly 22 BIP-39 English words, one pill tossed per draw; the
    /// random bits are the first 237 of their 11-bit indexes.
    Pills,
}

/// The random bits a root carries (spec §5c: "237 random bits").
pub const TAIL_BITS: usize = 237;
/// The fewest dice rolls `mr root` takes (log2 6 · 92 = 237.8 bits).
pub const DICE_MIN: usize = 92;
/// The pill draws `mr root` takes.
pub const PILLS: usize = 22;

/// A root's entropy from `source`'s `input` and `mask` (spec §5c *Root
/// mode*): T4m (`mask` empty), then [`draws_entropy`]'s checks, then the
/// published input and tail ([`crate::bip85::PUBLISHED_TEST_TAILS`],
/// whatever the mask). `mr root` makes one root, root 1.
pub fn root_from_draws(
    source: Source,
    input: &str,
    mask: u16,
) -> Result<Zeroizing<[u8; 32]>, Error> {
    let e = draws_entropy(source, input, mask)?;
    let typed = canonical(source, input);
    let input_listed = PUBLISHED_TEST_TAILS.iter().any(|p| {
        p.input
            .is_some_and(|(s, i)| s == source && *canonical(s, i) == *typed)
    });
    if input_listed || tail_published(&e) {
        return Err(Error::RootPublished(1));
    }
    Ok(e)
}

/// The entropy `source`'s `input` gives under `mask`, after the raw-input
/// checks (count, characters, all-equal) and before the published-input
/// and published-tail check of [`root_from_draws`]. Whitespace in the
/// input is ignored; nothing is padded.
pub fn draws_entropy(source: Source, input: &str, mask: u16) -> Result<Zeroizing<[u8; 32]>, Error> {
    if mask > 0x7fff {
        return Err(Error::Bip85(
            "a letter mask has 15 bits, one per letter B to P".into(),
        ));
    }
    let tail: Zeroizing<Vec<bool>> = match source {
        Source::Coins => {
            // Sized up front, as in `canonical`.
            let mut flips: Zeroizing<Vec<char>> = Zeroizing::new(Vec::with_capacity(input.len()));
            flips.extend(input.chars().filter(|c| !c.is_whitespace()));
            if flips.len() != TAIL_BITS {
                return Err(Error::RootCoinsCount(flips.len()));
            }
            if let Some(i) = flips.iter().position(|c| !"HT10".contains(*c)) {
                return Err(Error::RootCoinsCharacter(i + 1));
            }
            Zeroizing::new(flips.iter().map(|c| *c == 'H' || *c == '1').collect())
        }
        Source::Dice => {
            // Sized up front, as in `canonical`.
            let mut rolls = Zeroizing::new(String::with_capacity(input.len()));
            rolls.extend(input.chars().filter(|c| !c.is_whitespace()));
            let n = rolls.chars().count();
            if n < DICE_MIN {
                return Err(Error::RootDiceCount(n));
            }
            if let Some(i) = rolls.chars().position(|c| !('1'..='6').contains(&c)) {
                return Err(Error::RootDiceCharacter(i + 1));
            }
            // All one digit, checked on the raw rolls, before hashing.
            if rolls.bytes().all(|b| b == rolls.as_bytes()[0]) {
                return Err(Error::RootDrawsNotMixed);
            }
            let h = Zeroizing::new(sha256::Hash::hash(rolls.as_bytes()).to_byte_array());
            Zeroizing::new(bits(&h[..]).iter().copied().take(TAIL_BITS).collect())
        }
        Source::Pills => {
            let draws: Vec<&str> = input.split_whitespace().collect();
            if draws.len() != PILLS {
                return Err(Error::RootPillsCount(draws.len()));
            }
            let mut ix = Zeroizing::new(Vec::with_capacity(PILLS));
            for (i, w) in draws.iter().enumerate() {
                ix.push(match_word(SeedLanguage::English, w).ok_or(Error::RootPillsWord(i + 1))?);
            }
            if ix.iter().all(|x| *x == ix[0]) {
                return Err(Error::RootDrawsNotMixed);
            }
            Zeroizing::new(
                ix.iter()
                    .flat_map(|x| (0..11).rev().map(move |b| (x >> b) & 1 == 1))
                    .take(TAIL_BITS)
                    .collect(),
            )
        }
    };
    if tail.iter().all(|b| *b == tail[0]) {
        return Err(Error::RootDrawsNotMixed);
    }
    let mut e = Zeroizing::new([0u8; 32]);
    let mut set = |i: usize| e[i / 8] |= 1 << (7 - i % 8);
    for l in 1..=15usize {
        if mask & (1 << (15 - l)) != 0 {
            set(3 + l);
        }
    }
    for (i, b) in tail.iter().enumerate() {
        if *b {
            set(19 + i);
        }
    }
    Ok(e)
}

/// Root `n` read from its 24 English words or its ms1 string (spec §5c
/// *Root mode*, the root plate's form; the input may span lines), then
/// the published-tail refusal on the decoded entropy. A letter other than
/// A is no refusal (W-14 stage 3, G10a): the caller takes the plate's
/// letters and G10a's warning from [`plate_letters`].
pub fn read_root(n: usize, text: &str) -> Result<Zeroizing<[u8; 32]>, Error> {
    let e = read_root_form(n, text)?;
    check_root(n, &e)?;
    Ok(e)
}

/// The root form alone: one `0x00` ms1 string of 32 bytes (read as
/// `--seeds` reads an ms1 plate, codex32 checksum checked), or 24 English
/// words; anything else is the root-form refusal.
fn read_root_form(n: usize, text: &str) -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut e = Zeroizing::new([0u8; 32]);
    if crate::seeds::is_ms1(text) {
        match crate::seeds::read_ms1(n, text) {
            Ok(plate) if plate.kind() == PlateKind::Entropy && plate.entropy().len() == 32 => {
                e.copy_from_slice(plate.entropy());
                Ok(e)
            }
            Err(Error::SeedMs1 { reason, .. } | Error::SeedMs1Unread { reason, .. }) => {
                Err(Error::RootMs1 { root: n, reason })
            }
            _ => Err(Error::RootForm(n)),
        }
    } else {
        match words_entropy(text) {
            Some(w) if w.len() == 32 => {
                e.copy_from_slice(&w);
                Ok(e)
            }
            _ => Err(Error::RootForm(n)),
        }
    }
}

/// The published-tail refusal on root `n`'s entropy (W-14 stage 3: T4 is
/// the warning G10a of [`plate_letters`], T4m is gone).
pub fn check_root(n: usize, entropy: &[u8; 32]) -> Result<(), Error> {
    if tail_published(entropy) {
        return Err(Error::RootPublished(n));
    }
    Ok(())
}

/// The letters root `n`'s plate names, as a mask, and G10a's warning (W-14
/// stage 3, sections 3.2 and 4.2-4.3): a letter-A plate names the mask of
/// its words 1-2 and has no warning; a plate of any other letter names no
/// letter (mask 0) and has the warning, which the caller prints on stderr.
pub fn plate_letters(n: usize, entropy: &[u8; 32]) -> (u16, Option<String>) {
    match letter_of(entropy) {
        0 => (mask_of(entropy), None),
        l => (0, Some(crate::error::g10a_warning(n, letter_char(l)))),
    }
}

/// The entropy of English BIP-39 words (12 to 24, checksum checked, each
/// read as `mr` reads a typed word), whitespace between them ignored;
/// `None` when they are not.
pub fn words_entropy(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if !matches!(words.len(), 12 | 15 | 18 | 21 | 24) {
        return None;
    }
    let mut ix = Zeroizing::new(Vec::with_capacity(words.len()));
    for w in &words {
        ix.push(match_word(SeedLanguage::English, w)?);
    }
    let all: Zeroizing<Vec<bool>> = Zeroizing::new(
        ix.iter()
            .flat_map(|x| (0..11).rev().map(move |b| (x >> b) & 1 == 1))
            .collect(),
    );
    let ent_bits = words.len() * 32 / 3;
    let e: Zeroizing<Vec<u8>> = Zeroizing::new(
        all[..ent_bits]
            .chunks(8)
            .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | u8::from(*b)))
            .collect(),
    );
    let check = sha256::Hash::hash(&e).to_byte_array()[0];
    let cs = words.len() / 3;
    let typed = all[ent_bits..]
        .iter()
        .fold(0u8, |a, b| (a << 1) | u8::from(*b));
    (check >> (8 - cs) == typed).then_some(e)
}

/// The root plate's ms1 string (spec §5c: `ms_codec::encode(Tag::ENTR,
/// &Payload::Entr(entropy))`, 32-byte entropy, the English `0x00` form).
pub fn root_plate_string(entropy: &[u8; 32]) -> Result<String, Error> {
    entropy_plate_string(entropy)
}

/// The ms1 string of English entropy (the `0x00` form, the form ms-cli
/// writes for an English phrase): a root's, a root child's or the hot
/// child's plate (spec §5c *Root mode*).
///
/// Explicitly scrub entropy while supporting the previous codec pin.
/// The returned string is private. Callers hold it in `Zeroizing`.
pub fn entropy_plate_string(entropy: &[u8]) -> Result<String, Error> {
    let mut payload = ms_codec::Payload::Entr(entropy.to_vec());
    let out = ms_codec::encode(ms_codec::Tag::ENTR, &payload);
    if let ms_codec::Payload::Entr(copy) = &mut payload {
        copy.zeroize();
    }
    out.map_err(|e| Error::Derivation(e.to_string()))
}

/// A root master key whose secret key and chain code are scrubbed on drop
/// (best effort: a copy taken through `Deref` is the caller's to scrub).
pub struct RootMaster(Xpriv);

impl std::ops::Deref for RootMaster {
    type Target = Xpriv;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for RootMaster {
    fn drop(&mut self) {
        crate::seeds::erase(&mut self.0);
    }
}

/// The root's BIP-32 master key with `passphrase` (BIP-39's seed of its
/// words; the chain depends on the passphrase).
pub fn root_master(entropy: &[u8; 32], passphrase: &str) -> Result<RootMaster, Error> {
    let m = bip39::Mnemonic::from_entropy_in(bip39::Language::English, entropy)
        .map_err(|e| Error::Derivation(e.to_string()))?;
    let seed = Zeroizing::new(m.to_seed(passphrase));
    Xpriv::new_master(bitcoin::NetworkKind::Main, &seed[..])
        .map(RootMaster)
        .map_err(|e| Error::Derivation(e.to_string()))
}

/// Walk 2b's coin for `network` (spec §5c *Walk 2b*: coin 0 for mainnet,
/// coin 1 for signet, testnet and regtest).
pub fn coin(network: Network) -> u32 {
    network.coin_type()
}

/// The first index of `coin`'s window, `BASE(coin) = 270028 + 4096·coin`.
pub fn base(coin: u32) -> u32 {
    crate::bip85::GROWN_BASE + crate::bip85::GROWN_WINDOW * coin
}

/// Whether the 237-bit tail of `entropy` is a published one.
fn tail_published(entropy: &[u8; 32]) -> bool {
    let t = tail_hex(entropy);
    PUBLISHED_TEST_TAILS.iter().any(|p| *p.tail == **t)
}

/// A root's tail (entropy bits 19–255) as 60 hex digits, the form
/// [`crate::bip85::PUBLISHED_TEST_TAILS`] lists.
fn tail_hex(entropy: &[u8; 32]) -> Zeroizing<String> {
    let b = bits(entropy);
    let mut v = Zeroizing::new([0u8; 30]);
    for (i, bit) in b[19..256].iter().enumerate() {
        if *bit {
            let j = 3 + i;
            v[j / 8] |= 1 << (7 - j % 8);
        }
    }
    let mut s = Zeroizing::new(String::with_capacity(60));
    for x in v.iter() {
        s.push(char::from_digit(u32::from(x >> 4), 16).unwrap_or('0'));
        s.push(char::from_digit(u32::from(x & 0x0f), 16).unwrap_or('0'));
    }
    s
}

/// The bits of `bytes`, most significant first.
fn bits(bytes: &[u8]) -> Zeroizing<Vec<bool>> {
    Zeroizing::new(
        bytes
            .iter()
            .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1 == 1))
            .collect(),
    )
}

/// A source input in the form two inputs are compared in: coins as `1`/`0`,
/// dice as their digits, pills as their list indexes; whitespace dropped.
fn canonical(source: Source, input: &str) -> Zeroizing<String> {
    use std::fmt::Write as _;
    // Sized up front (a pill's index has at most 4 digits, its word at least
    // 3 letters), so no growth frees a copy of the draws unwiped.
    let mut s = Zeroizing::new(String::with_capacity(input.len() * 2 + 4));
    match source {
        Source::Coins => {
            s.extend(
                input
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .map(|c| match c {
                        'H' => '1',
                        'T' => '0',
                        c => c,
                    }),
            );
        }
        Source::Dice => s.extend(input.chars().filter(|c| !c.is_whitespace())),
        Source::Pills => {
            for (n, w) in input.split_whitespace().enumerate() {
                if n > 0 {
                    s.push(' ');
                }
                match match_word(SeedLanguage::English, w) {
                    Some(i) => {
                        let _ = write!(*s, "{i}");
                    }
                    None => s.push('?'),
                }
            }
        }
    }
    s
}
