//! BIP-85 BIP-39 children, hand-rolled on `bitcoin::bip32` and
//! `hashes::hmac<sha512>` (plan D5; spec §1a "BIP-85 convention").
//!
//! BIP-85 (bitcoin/bips `bip-0085.mediawiki`): "a unique private key is
//! derived from the BIP32 master root key using a fully hardened derivation
//! path. The resulting private key (k) is then processed with HMAC-SHA512,
//! where the key is "bip-entropy-from-k", and the message payload is the
//! private key k"; the BIP39 application's path is
//! `m/83696968'/39'/{language}'/{words}'/{index}'` and it "Truncate\[s\]
//! trailing (least significant) bytes of the entropy to the number of bits
//! required to map to the relevant word length". A Refugium bundle uses only
//! English (`0'`) at 12 and 24 words (spec §1a), and reserves indexes
//! 0 … 15 of a cold seed for the hot seat.
//!
//! The derived `k` and the 64-byte HMAC output are secrets: the output is
//! returned in a [`Zeroizing`] buffer and the intermediate key is erased.

use std::collections::BTreeSet;

use bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv};
use bitcoin::hashes::{Hash, HashEngine, hmac, sha512};
use zeroize::Zeroizing;

use crate::Error;
use crate::header::ChildLength;
use crate::root::Source;
use crate::seeds::Seed;

/// BIP-85's purpose, `83696968'` ("SEED" in ASCII decimal pairs).
pub const BIP85_PURPOSE: u32 = 83_696_968;
/// The BIP39 application number, `39'`.
pub const APP_BIP39: u32 = 39;
/// BIP-85's English language code, `0'`: the only one a Refugium bundle uses
/// (spec §1a "(English)").
pub const LANGUAGE_ENGLISH: u32 = 0;
/// The HMAC key (BIP-85: "the key is "bip-entropy-from-k"").
pub const HMAC_KEY: &[u8] = b"bip-entropy-from-k";
/// Indexes `0 … HOT_RESERVED - 1` of a cold seed's children, of either
/// length, are the hot seat's (spec §1a: "i = 0 … 15").
pub const HOT_RESERVED: u32 = 16;

/// The BIP39 application's path for `words` English words at `index`:
/// `m/83696968'/39'/0'/{words}'/{index}'`.
pub fn bip39_path(words: u32, index: u32) -> Result<DerivationPath, Error> {
    if !matches!(words, 12 | 18 | 24) {
        return Err(Error::Bip85(format!(
            "the BIP39 application has no {words}-word mnemonic"
        )));
    }
    let h = |i: u32| {
        ChildNumber::from_hardened_idx(i)
            .map_err(|_| Error::Bip85(format!("index {i} cannot be hardened")))
    };
    Ok(DerivationPath::from(vec![
        h(BIP85_PURPOSE)?,
        h(APP_BIP39)?,
        h(LANGUAGE_ENGLISH)?,
        h(words)?,
        h(index)?,
    ]))
}

/// BIP-85's derived entropy at a fully hardened `path` of `master`:
/// `HMAC-SHA512(key = "bip-entropy-from-k", msg = k)`, 64 bytes.
pub fn derive_entropy(master: &Xpriv, path: &DerivationPath) -> Result<Zeroizing<[u8; 64]>, Error> {
    if path.into_iter().any(|c| c.is_normal()) {
        return Err(Error::Bip85("the path is not fully hardened".into()));
    }
    let mut child = master
        .derive_priv(crate::seeds::secp(), path)
        .map_err(|e| Error::Bip85(e.to_string()))?;
    let k = Zeroizing::new(child.private_key.secret_bytes());
    crate::seeds::erase(&mut child);
    let mut engine = hmac::HmacEngine::<sha512::Hash>::new(HMAC_KEY);
    engine.input(&k[..]);
    Ok(Zeroizing::new(
        hmac::Hmac::<sha512::Hash>::from_engine(engine).to_byte_array(),
    ))
}

/// The BIP39 application's entropy for `words` English words at `index`:
/// [`derive_entropy`] truncated to `words · 4 / 3` bytes.
pub fn bip39_entropy(master: &Xpriv, words: u32, index: u32) -> Result<Zeroizing<Vec<u8>>, Error> {
    let full = derive_entropy(master, &bip39_path(words, index)?)?;
    Ok(Zeroizing::new(full[..(words as usize) * 4 / 3].to_vec()))
}

/// The most indexes [`first_free_from_16`] tries: 16 + 4096. Once some
/// letter is free, each index's child has it with probability at least
/// 1/16, so the expected number of tries is at most 16 and 4096 misses in a
/// row have probability below 2^-380; the bound only turns a search that
/// cannot end into a refusal.
pub const FREE_SEARCH_LIMIT: u32 = HOT_RESERVED + 4096;

/// The first index from 16 on whose child of `length` has a letter not in
/// `taken` (spec §1a: "take the **first index from 16 on whose child's letter
/// is free** by the hot seat's rule (not the parent's letter, and no seat of
/// the card, the hot seat included, and no other lettered bundle entry uses
/// it)"): the parent's own letter is always taken. Returns the index and the
/// child. Refused ([`Error::ReservedChildNoFreeLetter`]) at once when every
/// letter is taken, and after [`FREE_SEARCH_LIMIT`] indexes otherwise.
pub fn first_free_from_16(
    parent: &Seed,
    length: ChildLength,
    taken: &BTreeSet<u8>,
) -> Result<(u32, Seed), Error> {
    let own = parent.letter();
    let mut used: BTreeSet<u8> = taken.iter().copied().filter(|l| *l < 16).collect();
    used.insert(own);
    let refuse = || Error::ReservedChildNoFreeLetter {
        parent: crate::header::letter_char(own),
        taken: used.len(),
    };
    // Every letter taken: no child can have a free one (the M10a fold, AB
    // I-1).
    if used.len() >= 16 {
        return Err(refuse());
    }
    for index in HOT_RESERVED..FREE_SEARCH_LIMIT {
        let child = parent.bip85_child(length, index)?;
        let l = child.letter();
        if !used.contains(&l) {
            return Ok((index, child));
        }
    }
    Err(refuse())
}

/// Walk 2b's base (spec §5c *Root mode*, *Walk 2b*: `GROWN_BASE = 270028`,
/// mr's purpose number): the first index of coin 0's window.
pub const GROWN_BASE: u32 = 270_028;
/// The indexes of one coin's window (`BASE(coin) … BASE(coin) + 4095`,
/// `BASE(coin) = GROWN_BASE + GROWN_WINDOW·coin`).
pub const GROWN_WINDOW: u32 = 4096;

/// One root child: the child walk 2b gives for one mask letter.
pub struct ChainLink {
    /// The letter, 1 (B) … 15 (P).
    pub letter: u8,
    /// Its BIP-85 index.
    pub index: u32,
    /// The child's 24 English words.
    pub words: Zeroizing<String>,
    /// The child's master fingerprint (no passphrase of its own).
    pub fingerprint: bitcoin::bip32::Fingerprint,
}

impl std::fmt::Debug for ChainLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChainLink")
            .field("letter", &self.letter)
            .field("index", &self.index)
            .field("words", &"[REDACTED]")
            .field("fingerprint", &self.fingerprint)
            .finish()
    }
}

/// Walk 2b (spec §5c *Root mode*, *Walk 2b*): the root's child for one
/// letter `letter` (1 = B … 15 = P) on `coin`, the first index from
/// `BASE(coin)` whose child has that letter. Every letter's search starts at
/// `BASE(coin)`, so the letters of one root share no counter. G18 for a coin
/// above 1; T3g when no index of the window has the letter.
pub fn grown(root: &Xpriv, coin: u32, letter: u8) -> Result<ChainLink, Error> {
    grown_probe(root, coin, letter, GROWN_WINDOW, &|_| None)
}

/// A miss walk 2b's loop skips (spec §5c *Root mode*, *Walk 2b*): an invalid
/// `k` (BIP-32 L81), or a child whose own BIP-39 seed gives an invalid
/// master key (BIP-32 L152). A miss spends its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrownMiss {
    /// `k` is not a valid private key.
    KeyInvalid,
    /// The child's master key is invalid.
    MasterInvalid,
}

/// [`grown`] over a window of `window` indexes, with `miss(i)` naming an
/// index whose key or child master is to be read as invalid. Every build
/// calls it with [`GROWN_WINDOW`] and no miss; the probe lets a test reach
/// T3g and the two miss rules, neither of which occurs in practice. A letter
/// outside 1 … 15 or a window of 0 is refused (`Error::Bip85`).
#[doc(hidden)]
pub fn grown_probe(
    root: &Xpriv,
    coin: u32,
    letter: u8,
    window: u32,
    miss: &dyn Fn(u32) -> Option<GrownMiss>,
) -> Result<ChainLink, Error> {
    if coin > 1 {
        return Err(Error::GrownCoin(coin));
    }
    if !(1..=15).contains(&letter) || window == 0 {
        return Err(Error::Bip85(
            "a grown letter is B to P (1 to 15), and a window at least one index".into(),
        ));
    }
    let base = GROWN_BASE + GROWN_WINDOW * coin;
    let last = base
        .checked_add(window - 1)
        .filter(|e| *e < 1 << 31)
        .ok_or_else(|| Error::Bip85(format!("a window of {window} indexes passes 2^31")))?;
    // prefix = root / 83696968' / 39' / 0' / 24'. An invalid prefix key
    // refuses the root (T3g's class).
    let mut key = root.private_key;
    let mut code = Zeroizing::new(root.chain_code.to_bytes());
    for i in [BIP85_PURPOSE, APP_BIP39, LANGUAGE_ENGLISH, 24] {
        let (k, c) = ckd_hardened(&key, &code, i).ok_or_else(|| {
            Error::Bip85("the root's grown prefix key is invalid (BIP-32)".into())
        })?;
        key.non_secure_erase();
        key = k;
        code = c;
    }
    // Every letter's search starts at BASE(coin).
    for index in base..=last {
        let injected = miss(index);
        // A miss: k invalid (BIP-32 L81) ...
        if injected == Some(GrownMiss::KeyInvalid) {
            continue;
        }
        let Some((mut k, _)) = ckd_hardened(&key, &code, index) else {
            continue;
        };
        let mut engine = hmac::HmacEngine::<sha512::Hash>::new(HMAC_KEY);
        engine.input(&Zeroizing::new(k.secret_bytes())[..]);
        k.non_secure_erase();
        let ent = Zeroizing::new(hmac::Hmac::<sha512::Hash>::from_engine(engine).to_byte_array());
        if ent[0] >> 4 != letter {
            continue;
        }
        // ... or the child's own BIP-39 seed gives an invalid master key
        // (BIP-32 L152).
        if injected == Some(GrownMiss::MasterInvalid) {
            continue;
        }
        let Ok(child) = Seed::from_entropy(crate::seeds::SeedLanguage::English, &ent[..32], "")
        else {
            continue;
        };
        key.non_secure_erase();
        return Ok(ChainLink {
            letter,
            index,
            words: child.words_text(),
            fingerprint: child.master_fingerprint(),
        });
    }
    key.non_secure_erase();
    Err(Error::GrownWindowExhausted {
        root: 1,
        last,
        letter: crate::header::letter_char(letter),
    })
}

/// BIP-32's hardened private child `i` of (`key`, `code`), or `None` when
/// the child key is invalid (BIP-32: "In case parse256(IL) ≥ n or ki = 0,
/// the resulting key is invalid").
fn ckd_hardened(
    key: &bitcoin::secp256k1::SecretKey,
    code: &[u8; 32],
    i: u32,
) -> Option<(bitcoin::secp256k1::SecretKey, Zeroizing<[u8; 32]>)> {
    let n = ChildNumber::from_hardened_idx(i).ok()?;
    let mut engine = hmac::HmacEngine::<sha512::Hash>::new(code);
    engine.input(&[0u8]);
    engine.input(&Zeroizing::new(key.secret_bytes())[..]);
    engine.input(&u32::from(n).to_be_bytes());
    let h = Zeroizing::new(hmac::Hmac::<sha512::Hash>::from_engine(engine).to_byte_array());
    let il = bitcoin::secp256k1::SecretKey::from_slice(&h[..32]).ok()?;
    let k = il.add_tweak(&(*key).into()).ok()?;
    let mut c = Zeroizing::new([0u8; 32]);
    c.copy_from_slice(&h[32..]);
    Some((k, c))
}

/// A published root's tail and raw source input (spec §5c *Root mode*).
#[derive(Debug, Clone, Copy)]
pub struct PublishedTail {
    /// Where it is published.
    pub name: &'static str,
    /// The 237-bit tail (entropy bits 19–255), as 60 hex digits.
    pub tail: &'static str,
    /// The raw source input, where one is printed.
    pub input: Option<(Source, &'static str)>,
}

/// Every published root (spec §5c *Root mode*: "every root vector printed
/// in the spec, quoted in TRACE, or shown as an example in the toolkit
/// manual"): the spec's eight, and the five pre-fold letter-A test seeds
/// of the m10a corpus vectors (plan D10, a widening of the spec's list).
/// `mr root` compares the raw input and the tail, `create --root` and `mr
/// child` the tail, whatever the mask.
pub const PUBLISHED_TEST_TAILS: &[PublishedTail] = &[
    // Spec §5c, walk 2b unit vector (2): `abandon ×23 art`, mask 0.
    PublishedTail {
        name: "spec walk 2b vector (2), abandon x23 art",
        tail: "000000000000000000000000000000000000000000000000000000000000",
        input: None,
    },
    // Spec §5c, the three zero-tail mask-reading vectors.
    PublishedTail {
        name: "spec mask-reading vector {B, D}",
        tail: "000000000000000000000000000000000000000000000000000000000000",
        input: None,
    },
    PublishedTail {
        name: "spec mask-reading vector {B ... H}",
        tail: "000000000000000000000000000000000000000000000000000000000000",
        input: None,
    },
    PublishedTail {
        name: "spec mask-reading vector {B ... P}",
        tail: "000000000000000000000000000000000000000000000000000000000000",
        input: None,
    },
    // Spec §5c, the source vectors (mask {B, D}).
    PublishedTail {
        name: "spec coins vector",
        tail: "0aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        input: Some((
            Source::Coins,
            "THTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHTHT",
        )),
    },
    PublishedTail {
        name: "spec dice vector (also the TREZOR vector)",
        tail: "0ab11a6c617a33ec6eb6f7b2448af5e69d538e9e0100eacd439f011c88bb",
        input: Some((
            Source::Dice,
            "123456123456123456123456123456123456123456123456123456123456123456123456123456123456123456123456123",
        )),
    },
    PublishedTail {
        name: "spec pills vector",
        tail: "0000008020060100280600e0200480a0160300680e01e040088120260500",
        input: Some((Source::Pills, PILLS_VECTOR)),
    },
    // Spec §5c, the pills root with `--letters B,C,D,E,F,G,H`: the same
    // draws.
    PublishedTail {
        name: "spec pills vector, letters B to H",
        tail: "0000008020060100280600e0200480a0160300680e01e040088120260500",
        input: Some((Source::Pills, PILLS_VECTOR)),
    },
    // Pre-fold letter-A test seeds (plan D10), one per tail; each names its
    // vector file(s) in `crates/mr-codec/tests/vectors/`.
    // m10a_refuse_passphrase_letter.json, m10a_refuse_passphrase_twice.json
    PublishedTail {
        name: "m10a_refuse_passphrase_letter.json, m10a_refuse_passphrase_twice.json",
        tail: "00ef53a02ec4305c3f3f919c8a890a7499fc418e644fdee07728f09bd819",
        input: None,
    },
    // m10a_refuse_passphrase_letter.json
    PublishedTail {
        name: "m10a_refuse_passphrase_letter.json",
        tail: "12ce5935a0cc481ce7d928edac386c3fc0f42a45a7a21dd3ff1cae6fec7c",
        input: None,
    },
    // m10a_refuse_seed_count.json
    PublishedTail {
        name: "m10a_refuse_seed_count.json",
        tail: "03d0e0a499866cfaf756b7fb2d9630c651b3bf53a383c5ec140cc4087873",
        input: None,
    },
    // m10a_refuse_seed_count.json
    PublishedTail {
        name: "m10a_refuse_seed_count.json",
        tail: "0b890786e525c77b08db91f25f0a0a0f5495eb64bd166dd696cc519aa936",
        input: None,
    },
    // m10a_refuse_seed_count.json
    PublishedTail {
        name: "m10a_refuse_seed_count.json",
        tail: "1fd7a181e907770e970d325371638a8c1134473456eb8bde9c779531230d",
        input: None,
    },
];

/// The spec's pills vector: the list's first 22 words.
const PILLS_VECTOR: &str = "abandon ability able about above absent absorb abstract absurd abuse access accident account accuse achieve acid acoustic acquire across act action actor";
