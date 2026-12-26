//! Helpers shared by the M10a test files (seeds, the hot seat, seating,
//! kits), and the **independent oracles** they check the code under test
//! against:
//!
//! - BIP-39 seeds by PBKDF2-HMAC-SHA512 over the NFKD sentence (the `pbkdf2`,
//!   `hmac` and `sha2` crates, not the bip39 crate mr derives with);
//! - published reference vectors: Trezor's `python-mnemonic` `vectors.json`
//!   (passphrase `TREZOR`; the Japanese, Spanish and Chinese entries, fetched
//!   from `trezor/python-mnemonic` master), BIP-85's own BIP39-application
//!   vectors and BIP-93's codex32 vectors (bitcoin/bips master);
//! - BIP-85 children letters of the synthetic test seeds, computed by an
//!   independent Python implementation (BIP-39 PBKDF2, BIP-32 hardened CKDpriv
//!   and BIP-85's HMAC in `hashlib`/`hmac`), which reproduces BIP-85's
//!   published vectors; see `design/agent-reports/m10a-external-facts.md`.
//!
//! The synthetic test seeds are public test data: their entropy is
//! `SHA-256("mr-m10a-test-seed/" ‖ letter ‖ tag)` with the top nibble set to
//! the letter.
#![allow(dead_code)]

use std::collections::BTreeSet;

use hmac::{Hmac, Mac};
use mr_codec::seeds::{Seed, SeedLanguage, SeedOptions, SeedSet, read_seeds};
use sha2::{Digest, Sha256, Sha512};
use unicode_normalization::UnicodeNormalization;

/// Trezor's reference vectors use this passphrase.
pub const TREZOR: &str = "TREZOR";

/// Trezor `vectors.json` `japanese[23]`: entropy, mnemonic (U+3000-joined as
/// published), seed with passphrase TREZOR, and the master xprv.
pub const JA_ENTROPY: &str = "f585c11aec520db57dd353c69554b21a89b20fb0650966fa0a9d6f74fd989d8f";
/// See [`JA_ENTROPY`].
pub const JA_WORDS: &str = "よゆう\u{3000}かんけい\u{3000}けぶかい\u{3000}へいこう\u{3000}おかず\u{3000}べんごし\u{3000}りえき\u{3000}じゆう\u{3000}はんい\u{3000}ともる\u{3000}かほご\u{3000}きぬごし\u{3000}つみき\u{3000}いきる\u{3000}はかる\u{3000}てふだ\u{3000}しほう\u{3000}ひろう\u{3000}とくてん\u{3000}ほったん\u{3000}こさめ\u{3000}ひつじゅひん\u{3000}せつぞく\u{3000}めんどう";
/// See [`JA_ENTROPY`].
pub const JA_SEED: &str = "909c8c992019adde332a11f0ebd1b0c0fbc9dd96e4d3d30ca4ecb0d06f743841cd25380f87b3a538f46dfa3fb3a5ab330487f99d128b1c6bcdbe476d3bbe2af2";
/// See [`JA_ENTROPY`].
pub const JA_XPRV: &str = "xprv9s21ZrQH143K3a5iyuaeKiPGQbhQLUaBhzfd7inUA5ndrmcYEc7zZzTLGM37Du2M11nXChrzXyZ8ZYtH2dG1CkWE39R749XhcKUcVs9avTR";

/// Trezor `vectors.json` `spanish[23]` (the same entropy as [`JA_ENTROPY`]).
pub const ES_WORDS: &str = "vampiro célula dos simio bono sondeo vencer haz remar papel castor codo nivel alarma rapaz ofensa gripe sagaz otro tabaco esfuerzo rojizo jinete traje";
/// See [`ES_WORDS`].
pub const ES_SEED: &str = "c87970357a0faf4ebf604d9c486726e1af8d2874d40f3ba30e5774d615c6eb7ecc6cc04d85d6be4e3e36cf4771f8e15350152351f918bf4a555a33d57f90d61c";
/// See [`ES_WORDS`].
pub const ES_XPRV: &str = "xprv9s21ZrQH143K4UfkWbEcDPVrme1ea7d9BcQR6XtJ1VJucg1haNWCKCxqkXBshF3QkTSq3HHX2V3qiZmob9bJTnnj6ny5SbvwMp26v6HwxTd";
/// [`ES_WORDS`] typed without accents and cut to 4 letters (spec §5c r34
/// M-6): "dos" and "haz" have 3 letters and are typed whole.
pub const ES_TYPED: &str = "vamp celu dos simi bono sond venc haz rema pape cast codo nive alar rapa ofen grip saga otro taba esfu roji jine traj";

/// Trezor `vectors.json` `english[23]` (the same entropy again).
pub const EN_WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";
/// See [`EN_WORDS`].
pub const EN_SEED: &str = "01f5bced59dec48e362f2c45b5de68b9fd6c92c6634f44d6d40aab69056506f0e35524a518034ddc1192e1dacd32c1ed3eaa3c3b131c88ed8e7e54c49a5d0998";

/// Trezor `chinese_simplified[0]` = `chinese_traditional[0]`: every word is
/// one of the 1,275 the two lists share at the same index, so both readings
/// give one sentence and one seed (the seed with passphrase TREZOR).
pub const ZH_WORDS: &str = "的 的 的 的 的 的 的 的 的 的 的 在";
/// See [`ZH_WORDS`].
pub const ZH_SEED: &str = "7f7c7f91ef81f0fb6a3b95b346c50e6472c1d554f8ba90637bad8afce4a4de87c322c1acafa2f6f5e9a8f9b2d2c40e9d389efdc2adbe4445c21a0939fb39e91f";

/// Trezor `english[0]` (12 words); its seed is with passphrase TREZOR, as
/// every Trezor vector's.
pub const EN12_WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// See [`EN12_WORDS`].
pub const EN12_SEED: &str = "c55257c360c07c72029aebc1b53c05ed0362ada38ead3e3e9efa3708e53495531f09a6987599d18264c1e1c92f2cf141630c7a3c4ab7c81b2f001698e7463b04";

/// BIP-85's test master key (every published vector derives from it).
pub const BIP85_XPRV: &str = "xprv9s21ZrQH143K2LBWUUQRFXhucrQqBpKdRRxNVq2zBqsx8HVqFk2uYo8kmbaLLHRdqtQpUm98uKfu3vca1LqdGhUtyoFnCNkfmXRyPXLjbKb";

/// BIP-93 test vector 1: a 16-byte master seed, id `test` (bitcoin/bips
/// `bip-0093.mediawiki`).
pub const BIP93_VEC1: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
/// BIP-93 test vector 3's secret (threshold 3, id `cash`, index `s`).
pub const BIP93_VEC3: &str = "ms13cashsllhdmn9m42vcsamx24zrxgs3qqjzqud4m0d6nln";
/// BIP-93 test vector 4's secret (a 32-byte seed, id `leet`).
pub const BIP93_VEC4: &str =
    "ms10leetsllhdmn9m42vcsamx24zrxgs3qrl7ahwvhw4fnzrhve25gvezzyqqtum9pgv99ycma";

/// Hex to bytes.
pub fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Bytes to hex.
pub fn to_hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// A synthetic test seed's entropy: `SHA-256("mr-m10a-test-seed/" ‖ letter
/// ‖ tag)`, the first `bytes` bytes, the top nibble set to `letter`.
pub fn test_entropy(letter: u8, tag: &str, bytes: usize) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(b"mr-m10a-test-seed/");
    h.update([letter]);
    h.update(tag.as_bytes());
    let mut e = h.finalize()[..bytes].to_vec();
    e[0] = (letter << 4) | (e[0] & 0x0f);
    e
}

/// The independent BIP-39 seed: PBKDF2-HMAC-SHA512(NFKD(words),
/// "mnemonic" ‖ NFKD(passphrase), 2048).
pub fn oracle_seed(words: &str, passphrase: &str) -> [u8; 64] {
    let sentence: String = words.nfkd().collect();
    let salt: String = format!("mnemonic{passphrase}").nfkd().collect();
    let mut out = [0u8; 64];
    pbkdf2::pbkdf2_hmac::<Sha512>(sentence.as_bytes(), salt.as_bytes(), 2048, &mut out);
    out
}

/// The independent BIP-39 mnemonic of `entropy` in a list: the 11-bit groups
/// of entropy ‖ SHA-256 checksum bits, joined by U+0020.
pub fn oracle_words(entropy: &[u8], list: &[&str; 2048]) -> String {
    let check = Sha256::digest(entropy);
    let mut bits: Vec<bool> = Vec::new();
    for b in entropy {
        for i in (0..8).rev() {
            bits.push((b >> i) & 1 == 1);
        }
    }
    for i in 0..entropy.len() / 4 {
        bits.push((check[i / 8] >> (7 - i % 8)) & 1 == 1);
    }
    bits.chunks(11)
        .map(|c| list[c.iter().fold(0usize, |a, &b| a * 2 + usize::from(b))])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The independent BIP-85 HMAC: `HMAC-SHA512(key = "bip-entropy-from-k", k)`.
pub fn oracle_bip85_hmac(k: &[u8; 32]) -> [u8; 64] {
    let mut mac = Hmac::<Sha512>::new_from_slice(b"bip-entropy-from-k").unwrap();
    mac.update(k);
    mac.finalize().into_bytes().into()
}

/// An ms1 `0x00` plate of `entropy` (ms-codec's encoder).
pub fn plate00(entropy: &[u8]) -> String {
    ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(entropy.to_vec()),
    )
    .unwrap()
}

/// An ms1 `0x02` plate of `entropy` in the language with ms-codec byte
/// `language`.
pub fn plate02(language: u8, entropy: &[u8]) -> String {
    ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Mnem {
            language,
            entropy: entropy.to_vec(),
        },
    )
    .unwrap()
}

/// English words of a synthetic test seed.
pub fn test_words(letter: u8, tag: &str) -> String {
    oracle_words(
        &test_entropy(letter, tag, 32),
        bip39::Language::English.word_list(),
    )
}

/// A synthetic seed (no passphrase, English, 24 words), outside any run.
pub fn test_seed(letter: u8, tag: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, &test_entropy(letter, tag, 32), "").unwrap()
}

/// Reads `inputs` with default (recovery) options.
pub fn read(inputs: &[&str]) -> SeedSet {
    read_seeds(inputs, &SeedOptions::default()).unwrap()
}

/// A set of letters.
pub fn letters(l: &[u8]) -> BTreeSet<u8> {
    l.iter().copied().collect()
}

/// The synthetic parents the Python oracle found (tag, 24-word child letters
/// at index 0 and 1): child 24/0 of `A13` has letter K; `A139`'s children
/// 24/0 and 24/1 have B and K; `A214`'s have A (the parent's own) and K;
/// `A32`'s 24/0 has H; `A2`'s 24/1 has H.
pub const A_C0K: &str = "A13";
/// See [`A_C0K`].
pub const A_C0B_C1K: &str = "A139";
/// See [`A_C0K`].
pub const A_C0A_C1K: &str = "A214";
/// See [`A_C0K`].
pub const A_C0H: &str = "A32";
/// See [`A_C0K`].
pub const A_C1H: &str = "A2";

/// The committed vector `name`.
pub fn committed(name: &str) -> serde_json::Value {
    let path = format!("{}/tests/vectors/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(!text.contains('\r'), "{name}: CRLF in a committed vector");
    serde_json::from_str(&text).unwrap()
}

/// The committed manifest traces vector `name` to `row`.
pub fn manifest_traces(name: &str, row: &str) {
    let path = format!("{}/tests/vectors/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let entry = m["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("manifest has no vector {name}"));
    assert!(
        entry["trace_rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == row),
        "{name} traces to {row}"
    );
}

/// The key plates of `case` as a run with every seat's key judges them, and
/// the wallet that its owners' keys make.
pub fn judged(case: &mr_codec::corpus_m10a::SeatCase) -> (mr_codec::ties::Judged, [u8; 4]) {
    let card = case.card().expect("the card");
    let paths = card.paths().expect("the paths").to_vec();
    let keys: Vec<_> = (0u8..)
        .zip(&case.owners)
        .map(|(i, o)| {
            card.keyed_xpub(i).or_else(|| {
                let seed = o.seed().expect("a seed");
                Some(
                    seed.xpub_at(&paths[usize::from(i)], case.network)
                        .expect("an xpub"),
                )
            })
        })
        .collect();
    let inputs = case.key_inputs().expect("the keys");
    let mut j = mr_codec::ties::Judged::new(&inputs, &[]);
    j.add_card(
        &mr_codec::ties::CardKeys {
            card: 0,
            digest: None,
            shapes: vec![(&card.descriptor, (0..keys.len() as u8).collect())],
            paths,
            keys,
        },
        &inputs,
    )
    .expect("the ties");
    let t = j.shapes[0].tie.known().expect("a tie");
    (j, t)
}
